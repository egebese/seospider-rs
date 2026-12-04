//! MCP server for the SEO Spider port.
//!
//! Tool names, arguments and semantics mirror the SEO Spider 25.2.0 inbuilt MCP server
//! (`sf_*`), so an agent written against the original works here. Transports: stdio
//! (newline-delimited JSON-RPC) and streamable HTTP (POST /mcp).

use clap::Parser;
use serde_json::{json, Value};
use sfcore::{
    brief, config::SpiderConfig, crawl, dashboard, exports, model::Crawl, psi, reports, spec, store,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Parser, Debug)]
#[command(name = "sf-mcp", version, about = "MCP server for the SEO Spider port")]
struct Args {
    #[arg(long, default_value = "stdio")]
    transport: String,
    #[arg(long, default_value = "11435")]
    port: u16,
    #[arg(long)]
    allowed_directory: Option<PathBuf>,
}

#[derive(Default)]
struct State {
    cfg: SpiderConfig,
    crawl: Option<Crawl>,
    mode: String,
    progress: ProgressState,
    task: TaskState,
    /// Set when the current background write is cancelled. The writer checks it before
    /// committing, so a cancel is observed rather than overwritten by `succeeded`.
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Default, Clone)]
struct ProgressState {
    running: bool,
    paused: bool,
    cancelled: bool,
    done: u32,
    queued: u32,
    current: String,
    phase: String,
    issues: u32,
}

#[derive(Default, Clone)]
struct TaskState {
    id: String,
    kind: String,
    status: String,
    result: Option<Value>,
    error: Option<String>,
    started: String,
}

/// Resolve symlinks through the nearest ancestor that exists, then re-append the rest.
///
/// `Path::canonicalize` fails on a path that is not there yet, which is the normal case for an
/// output file the caller is about to create. Falling back to the raw path compares a resolved
/// directory against an unresolved one and rejects a legitimate path.
fn canonicalise_existing_prefix(path: &std::path::Path) -> std::path::PathBuf {
    let mut existing = path.to_path_buf();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(resolved) = existing.canonicalize() {
            let mut out = resolved;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (
            existing.file_name().map(|n| n.to_os_string()),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                existing = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

struct Server {
    state: Arc<Mutex<State>>,
    allowed_dir: PathBuf,
}

type RpcResult = Result<Value, String>;

impl Server {
    /// Allocate a task id. Every task carries one, and a task only writes back while its id is
    /// still the current one, so a slower earlier task cannot overwrite a newer one's result.
    fn next_task_id(kind: &str) -> String {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        format!(
            "{kind}-{}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0),
            SEQ.fetch_add(1, Ordering::Relaxed),
        )
    }

    /// Record a finished task, so `sf_task_status` describes the last thing that ran rather than
    /// whatever ran before it. Returns the id it published.
    async fn record_task(&self, kind: &str, result: Value) -> String {
        let task_id = Self::next_task_id(kind);
        let mut st = self.state.lock().await;
        st.task = TaskState {
            id: task_id.clone(),
            kind: kind.into(),
            status: "succeeded".into(),
            started: chrono::Local::now().to_rfc3339(),
            result: Some(result),
            error: None,
        };
        st.cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        task_id
    }

    /// Write a payload in the background and return the metadata the tools promise: a task id,
    /// the row count and (for NDJSON) nothing else - the caller follows the task.
    ///
    /// The write is cancellable and id-guarded. It writes a sibling temporary file and only
    /// renames it into place after checking for cancellation, so a cancelled export leaves no
    /// partial output at the caller's path. It publishes its result only while its own id is
    /// still current, so an earlier task finishing late cannot overwrite a newer one's status.
    async fn spawn_write(
        &self,
        kind: &str,
        path: PathBuf,
        body: String,
        rows: Option<usize>,
    ) -> Value {
        let task_id = Self::next_task_id(kind);
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let state = self.state.clone();
        // The task is registered before the write starts, so a caller that polls straight away
        // sees `running` rather than the previous task.
        {
            let mut st = state.lock().await;
            st.task = TaskState {
                id: task_id.clone(),
                kind: kind.to_string(),
                status: "running".into(),
                started: chrono::Local::now().to_rfc3339(),
                ..TaskState::default()
            };
            st.cancel = cancel.clone();
        }

        let written = path.clone();
        let my_id = task_id.clone();
        let token = cancel.clone();
        tokio::spawn(async move {
            use std::sync::atomic::Ordering;
            // A sibling temporary file is renamed into place only on success, so a cancelled or
            // failed export never appears at the caller's path.
            let outcome = sfcore::background::write_atomically(&written, &body, &token).await;
            let mut st = state.lock().await;
            let cancelled = token.load(Ordering::SeqCst);
            // Only the current task publishes; a late finisher from before a newer task started
            // must not report its own outcome as that task's.
            let Some(status) =
                sfcore::background::publish(&st.task.id, &my_id, cancelled, &outcome)
            else {
                return;
            };
            st.task.status = status.to_string();
            match outcome {
                sfcore::background::WriteResult::Committed => {
                    st.task.result = Some(json!({
                        "exported": written.display().to_string(),
                        "rows": rows,
                    }));
                }
                sfcore::background::WriteResult::Cancelled => {
                    st.task.result = None;
                    st.task.error = None;
                }
                sfcore::background::WriteResult::Failed(e) => {
                    st.task.result = None;
                    st.task.error = Some(e);
                }
            }
        });

        json!({
            "taskId": task_id,
            "status": "running",
            "exported": path.display().to_string(),
            "rows": rows,
        })
    }

    fn new(allowed_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&allowed_dir);
        Server {
            state: Arc::new(Mutex::new(State {
                cfg: SpiderConfig::default(),
                mode: "SPIDER".into(),
                ..Default::default()
            })),
            allowed_dir,
        }
    }

    fn resolve_path(&self, path: &str) -> Result<PathBuf, String> {
        let p = PathBuf::from(path);
        let absolute = if p.is_absolute() {
            p
        } else {
            self.allowed_dir.join(p)
        };
        // Canonicalise both sides through their nearest existing ancestor. A write target does
        // not exist yet, so `canonicalize` on it fails and the comparison would be made between
        // an unresolved path and a resolved one: on macOS `/tmp` is a symlink to `/private/tmp`,
        // so `/tmp/x/out.csv` was rejected as "outside" a permitted `/tmp/x`.
        let canonical_dir = canonicalise_existing_prefix(&self.allowed_dir);
        let canonical = canonicalise_existing_prefix(&absolute);
        if !canonical.starts_with(&canonical_dir) && canonical != canonical_dir {
            return Err(format!(
                "path '{}' is outside the allowed directory {}",
                canonical.display(),
                canonical_dir.display()
            ));
        }
        Ok(canonical)
    }

    /// Apply the original's `config_path` / `auth_config_path` arguments to a configuration.
    ///
    /// `sf_crawl` and `sf_crawl_from_list` document both: a crawl config saved from
    /// "Configuration > Profiles" (`config_path`) and the credentials export (`auth_config_path`).
    fn apply_file_args(&self, cfg: &mut SpiderConfig, args: &Value) -> Result<(), String> {
        // Both paths are caller supplied, so they go through `resolve_path` like every other
        // path this server reads. Reading them directly let a client name any JSON file on the
        // machine and then read its values back through `sf_get_config_spider`.
        if let Some(path) = args.get("config_path").and_then(Value::as_str) {
            let resolved = self.resolve_path(path)?;
            let name = resolved.display().to_string();
            let text = std::fs::read_to_string(&resolved).map_err(|e| format!("{name}: {e}"))?;
            let value: Value = serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            cfg.merge_config_file(&name, &value)?;
        }
        if let Some(path) = args.get("auth_config_path").and_then(Value::as_str) {
            let resolved = self.resolve_path(path)?;
            let name = resolved.display().to_string();
            let text = std::fs::read_to_string(&resolved).map_err(|e| format!("{name}: {e}"))?;
            let value: Value = serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            cfg.merge_json(&value)?;
        }
        if let Some(name) = args.get("project_name").and_then(Value::as_str) {
            cfg.project_name = name.to_string();
        }
        if let Some(name) = args.get("crawl_name").and_then(Value::as_str) {
            cfg.task_name = name.to_string();
        }
        Ok(())
    }

    async fn call(&self, name: &str, args: &Value) -> RpcResult {
        let arg = |k: &str| {
            args.get(k).and_then(|v| {
                v.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| v.as_i64().map(|n| n.to_string()))
            })
        };
        let arg_i64 = |k: &str| {
            args.get(k).and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            })
        };
        match name {
            // ---------------- crawl lifecycle ----------------
            "sf_list_crawls" => {
                let limit = arg_i64("limit").unwrap_or(10).max(1) as u32;
                let cfg = self.state.lock().await.cfg.clone();
                let store = store::Store::open_for_config(&cfg)?;
                let crawls = store.list_crawls(limit)?;
                if crawls.is_empty() {
                    return Err("No crawls are available on the SEO Spider".into());
                }
                Ok(json!(crawls
                    .iter()
                    .map(|c| c.to_json())
                    .collect::<Vec<_>>()))
            }
            "sf_load_crawl" => {
                // A path is confined to `--allowed-directory` like every write tool: the
                // confinement was applied to exports only, so `sf_load_crawl` could read any
                // file the server could see.
                let crawl = if let Some(path) = arg("path") {
                    let resolved = self.resolve_path(&path)?;
                    store::load_crawl_file(&resolved)?
                } else {
                    let arg = arg("database_id")
                        .or_else(|| arg("crawl_id"))
                        .ok_or_else(|| "sf_load_crawl needs database_id or path".to_string())?;
                    store::resolve_crawl(&arg)?
                };
                let summary = {
                    let mut state = self.state.lock().await;
                    let summary = crawl_summary(&crawl, &state.cfg);
                    state.crawls_len_update(&crawl);
                    state.crawl = Some(crawl);
                    summary
                };
                let task_id = self
                    .record_task("load_crawl", json!({"loaded": true}))
                    .await;
                Ok(json!({
                    "taskId": task_id,
                    "status": "succeeded",
                    "loaded": true,
                    "summary": summary,
                }))
            }
            "sf_export_crawl" => {
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                let mode = arg("mode").unwrap_or_else(|| "csv".into());
                let format = exports::OutFormat::parse(&mode)
                    .ok_or_else(|| format!("unknown export mode '{mode}'"))?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let cfg = state.cfg.clone();
                let tab = arg("tab").unwrap_or_else(|| "Internal".into());
                let filter = arg("filter").unwrap_or_else(|| "All".into());
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let out_dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
                let written = exports::export_tab(crawl, &cfg, &tab, &filter, format, &out_dir)?;
                Ok(
                    json!({"exported": written.display().to_string(), "tab": tab, "filter": filter, "format": mode}),
                )
            }
            "sf_set_crawl_mode" => {
                let mode = arg("mode")
                    .unwrap_or_else(|| "SPIDER".into())
                    .to_uppercase();
                if !matches!(mode.as_str(), "SPIDER" | "LIST" | "SITEMAP") {
                    return Err(format!("mode must be SPIDER, LIST or SITEMAP (got {mode})"));
                }
                let mut state = self.state.lock().await;
                state.mode = mode.clone();
                Ok(
                    json!({"crawlMode": mode, "keptPerMode": ["startUrls", "listModeFile", "listModeUrls", "sitemapUrls"]}),
                )
            }
            "sf_crawl" => {
                let url = arg("url")
                    .or_else(|| arg("crawl_url"))
                    .ok_or("url is required")?;
                let mut state = self.state.lock().await;
                if state.mode != "SPIDER" {
                    return Err(format!(
                        "sf_crawl is refused in {} mode: call sf_set_crawl_mode SPIDER first",
                        state.mode
                    ));
                }
                if let Some(cfg_json) = args.get("config") {
                    state.cfg.merge_json(cfg_json)?;
                }
                self.apply_file_args(&mut state.cfg, args)?;
                let mut cfg = state.cfg.clone();
                cfg.start_urls = vec![url.clone()];
                state.progress = ProgressState {
                    running: true,
                    phase: "Starting".into(),
                    ..Default::default()
                };
                state.task = TaskState {
                    id: format!("crawl-{}", chrono::Utc::now().timestamp_millis()),
                    kind: "crawl".into(),
                    status: "running".into(),
                    started: chrono::Local::now().to_rfc3339(),
                    ..Default::default()
                };
                drop(state);
                let handle = tokio::spawn(run_crawl_task(cfg.clone(), crawl::CrawlMode::Spider));
                let server_state = self_progress_handle(&self.state);
                tokio::spawn(monitor(handle, server_state));
                Ok(
                    json!({"started": true, "url": url, "crawlMode": "SPIDER", "note": "poll sf_crawl_progress"}),
                )
            }
            "sf_crawl_from_list" => {
                let urls: Vec<String> = args
                    .get("list_mode_urls")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                // The core reads this file from disk, so a caller-supplied path goes through the
                // directory gate first; the resolved path is what the crawl is given.
                let file = match arg("list_mode_file") {
                    Some(path) => Some(self.resolve_path(&path)?.display().to_string()),
                    None => None,
                };
                if urls.is_empty() && file.is_none() {
                    return Err("provide list_mode_urls or list_mode_file".into());
                }
                let mut state = self.state.lock().await;
                self.apply_file_args(&mut state.cfg, args)?;
                let mut cfg = state.cfg.clone();
                cfg.list_mode_urls = urls.clone();
                cfg.list_mode_file = file.clone().unwrap_or_default();
                if let Some(s) = urls.first() {
                    cfg.start_urls = vec![s.clone()];
                } else if let Some(f) = file.as_ref() {
                    cfg.start_urls = vec![format!("file://{f}")];
                }
                state.progress = ProgressState {
                    running: true,
                    phase: "Starting".into(),
                    ..Default::default()
                };
                state.task = TaskState {
                    id: format!("list-{}", chrono::Utc::now().timestamp_millis()),
                    kind: "crawl_from_list".into(),
                    status: "running".into(),
                    started: chrono::Local::now().to_rfc3339(),
                    ..Default::default()
                };
                drop(state);
                let handle = tokio::spawn(run_crawl_task(cfg, crawl::CrawlMode::List));
                let server_state = self_progress_handle(&self.state);
                tokio::spawn(monitor(handle, server_state));
                Ok(json!({"started": true, "urls": urls.len(), "crawlMode": "LIST"}))
            }
            "sf_pause_crawl" => {
                let mut state = self.state.lock().await;
                state.progress.paused = true;
                Ok(json!({"paused": true}))
            }
            "sf_resume_crawl" => {
                let mut state = self.state.lock().await;
                state.progress.paused = false;
                Ok(json!({"resumed": true, "running": state.progress.running}))
            }
            "sf_crawl_progress" => {
                let state = self.state.lock().await;
                let p = &state.progress;
                let issues = state
                    .crawl
                    .as_ref()
                    .map(|c| c.issue_counts_for(&state.cfg).values().sum::<u32>())
                    .unwrap_or(0);
                Ok(json!({
                    "crawlRunning": p.running,
                    "paused": p.paused,
                    "done": p.done,
                    "queued": p.queued,
                    "current": p.current,
                    "phase": p.phase,
                    "issues": issues,
                    "crawledUrls": state.crawl.as_ref().map(|c| c.pages.len()).unwrap_or(0),
                }))
            }
            "sf_clear_crawl" => {
                let mut state = self.state.lock().await;
                state.crawl = None;
                Ok(json!({"cleared": true}))
            }
            "sf_task_status" => {
                let state = self.state.lock().await;
                Ok(json!({
                    "taskId": state.task.id,
                    "kind": state.task.kind,
                    "status": state.task.status,
                    "started": state.task.started,
                    "result": state.task.result,
                    "error": state.task.error,
                }))
            }
            "sf_cancel_task" => {
                let mut state = self.state.lock().await;
                state.progress.cancelled = true;
                state.progress.running = false;
                // Flip the token the writer is watching. Setting the status here alone was not a
                // cancel: the write carried on, kept its partial file, and then overwrote
                // `cancelled` with `succeeded` when it finished.
                let was_running = state.task.status == "running";
                state
                    .cancel
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                let task_id = state.task.id.clone();
                if was_running {
                    state.task.status = "cancelling".into();
                }
                Ok(json!({
                    "cancelled": was_running,
                    "taskId": task_id,
                    "status": state.task.status,
                }))
            }

            // ---------------- URL data ----------------
            "sf_url_info" => {
                let url = arg("url").ok_or("url is required")?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let page = find_page(crawl, &url)?;
                Ok(serde_json::to_value(page).unwrap_or_default())
            }
            "sf_url_links" => {
                let url = arg("url").ok_or("url is required")?;
                let direction = arg("links_direction").unwrap_or_else(|| "inlinks".into());
                let limit = arg_i64("limit").unwrap_or(500).max(1) as usize;
                let link_type = arg("link_type");
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let page = find_page(crawl, &url)?;
                let rows: Vec<Value> = match direction.to_ascii_lowercase().as_str() {
                    "outlinks" => crawl
                        .links
                        .iter()
                        .filter(|l| l.from == page.address)
                        .filter(|l| {
                            link_type
                                .as_deref()
                                .map(|t| l.link_type.eq_ignore_ascii_case(t))
                                .unwrap_or(true)
                        })
                        .take(limit)
                        .map(|l| serde_json::to_value(l).unwrap_or_default())
                        .collect(),
                    _ => crawl
                        .links
                        .iter()
                        .filter(|l| l.to == page.address)
                        .filter(|l| {
                            link_type
                                .as_deref()
                                .map(|t| l.link_type.eq_ignore_ascii_case(t))
                                .unwrap_or(true)
                        })
                        .take(limit)
                        .map(|l| serde_json::to_value(l).unwrap_or_default())
                        .collect(),
                };
                Ok(
                    json!({"url": page.address, "direction": direction, "count": rows.len(), "links": rows}),
                )
            }
            "sf_url_content" => {
                let url = arg("url").ok_or("url is required")?;
                let format = arg("format").unwrap_or_else(|| "text".into());
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let page = find_page(crawl, &url)?;
                let content = match format.as_str() {
                    "html" | "source" => page.html.clone().unwrap_or_default(),
                    "rendered" => page.rendered_html.clone().unwrap_or_default(),
                    "markdown" => format!(
                        "# {}\n\n{}\n\n{}\n",
                        page.title().unwrap_or(""),
                        page.h1.join("\n"),
                        page.meta_descriptions.first().cloned().unwrap_or_default()
                    ),
                    _ => format!(
                        "Title: {}\nDescription: {}\nH1: {}\nH2: {}\nWords: {}\nCanonical: {}\n",
                        page.title().unwrap_or(""),
                        page.meta_descriptions.first().cloned().unwrap_or_default(),
                        page.h1.join(" | "),
                        page.h2.join(" | "),
                        page.word_count.unwrap_or(0),
                        page.canonical().unwrap_or("")
                    ),
                };
                Ok(json!({"url": page.address, "format": format, "content": content}))
            }
            "sf_get_url_screenshot" => {
                let url = arg("url").ok_or("url is required")?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let page = find_page(crawl, &url)?;
                let shot =
                    page.js.as_ref().and_then(|j| j.screenshot.clone()).ok_or(
                        "no screenshot stored for this URL (enable rendering screenshots)",
                    )?;
                if let Some(path) = arg("file_path") {
                    let p = self.resolve_path(&path)?;
                    let bytes = base64_decode(&shot)?;
                    std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
                    Ok(json!({"saved": p.display().to_string()}))
                } else {
                    Ok(json!({"url": page.address, "image": shot, "encoding": "base64"}))
                }
            }

            // ---------------- filters / exports ----------------
            "sf_list_filters_for_seo_element" => {
                let element = arg("seo_element").ok_or("seo_element is required")?;
                let tab = exports::tab_from_title(&element)
                    .unwrap_or_else(|| element.to_ascii_lowercase());
                let filters = spec::filters_for_tab(&tab);
                Ok(json!(filters
                    .iter()
                    .map(|f| json!({"name": f.label, "filterKey": f.filter_key, "kind": f.kind}))
                    .collect::<Vec<_>>()))
            }
            "sf_list_fields_for_seo_element_filter" => {
                let element = arg("seo_element").ok_or("seo_element is required")?;
                let tab = exports::tab_from_title(&element)
                    .unwrap_or_else(|| element.to_ascii_lowercase());
                let state = self.state.lock().await;
                let columns = exports::columns_for_tab(&tab, &state.cfg);
                Ok(json!(columns
                    .iter()
                    .map(|c| json!({"field": c}))
                    .collect::<Vec<_>>()))
            }
            "sf_list_issue_filter_keys" => Ok(json!(spec::issues()
                .iter()
                .map(|i| json!({
                    "filterKey": i.filter_key,
                    "name": i.label,
                    "tab": i.tab,
                    "type": i.severity,
                    "priority": i.priority,
                }))
                .collect::<Vec<_>>())),
            "sf_list_segment_query_columns" => Ok(json!(sfcore::segments::columns()
                .iter()
                .map(|(c, l)| json!({"column": c, "label": l}))
                .collect::<Vec<_>>())),
            "sf_export_seo_element_urls" => {
                let element = arg("seo_element").ok_or("seo_element is required")?;
                let filter = arg("filter_name").unwrap_or_else(|| "All".into());
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                let max_rows = args
                    .get("max_rows")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize);
                let fields: Vec<String> = args
                    .get("data_fields")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();

                let (lines, total, sample) = {
                    let state = self.state.lock().await;
                    let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                    let cfg = state.cfg.clone();
                    let tab = exports::tab_from_title(&element).unwrap_or(element.clone());
                    let fields = if fields.is_empty() {
                        exports::columns_for_tab(&tab, &cfg)
                    } else {
                        fields.clone()
                    };
                    // Through `tab_rows`, so the tab decides what a row is: the Sitemaps tab
                    // mixes sitemap files with the URLs inside them, and `rows_for` only ever
                    // produced pages, so the file filters exported nothing.
                    // Built only as far as `max_rows` needs: building everything and slicing
                    // made a three-row export cost the same as a full one.
                    let (_, columns, all_rows) = exports::tab_rows(crawl, &cfg, &tab, &filter)?;
                    let rows: Vec<Vec<String>> = match max_rows {
                        Some(limit) => exports::page_rows(
                            crawl,
                            &exports::tab_from_title(&element).unwrap_or(element.clone()),
                            exports::find_filter_key(&tab, &filter).as_deref(),
                            &columns,
                            Some(limit),
                        ),
                        None => all_rows,
                    };
                    let positions: Vec<Option<usize>> = fields
                        .iter()
                        .map(|f| columns.iter().position(|c| c == f))
                        .collect();
                    let wants_content = fields.iter().any(|f| f.eq_ignore_ascii_case("urlContent"));
                    let address_at = columns.iter().position(|c| c == "Address");
                    let take = max_rows.unwrap_or(rows.len()).min(rows.len());

                    let mut out = String::new();
                    let mut sample: Option<Value> = None;
                    for row in rows.iter().take(take) {
                        let mut obj = serde_json::Map::new();
                        for (field, pos) in fields.iter().zip(&positions) {
                            obj.insert(
                                field.clone(),
                                Value::String(
                                    pos.and_then(|i| row.get(i)).cloned().unwrap_or_default(),
                                ),
                            );
                        }
                        if wants_content {
                            // The visible text of an HTML page. The distribution also puts image
                            // bytes here; this crawler does not retain resource bodies, so an
                            // image URL gets null rather than an invented value.
                            let content = address_at
                                .and_then(|i| row.get(i))
                                .and_then(|address| crawl.by_url(address))
                                .and_then(|p| p.html.as_deref())
                                .map(sfcore::extract::visible_text);
                            obj.insert(
                                "urlContent".into(),
                                content.map(Value::String).unwrap_or(Value::Null),
                            );
                        }
                        if sample.is_none() {
                            sample = Some(Value::Object(obj.clone()));
                        }
                        out.push_str(&serde_json::to_string(&obj).unwrap_or_default());
                        out.push('\n');
                    }
                    (out, take, sample)
                };

                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                // The export is written in the background and the caller follows it through
                // `sf_task_status`, which is what this tool's description promises.
                let mut meta = self
                    .spawn_write("export_seo_element_urls", path, lines, Some(total))
                    .await;
                if let Some(obj) = meta.as_object_mut() {
                    obj.insert("sample".into(), sample.unwrap_or(Value::Null));
                }
                Ok(meta)
            }
            "sf_list_bulk_exports" => Ok(json!(exports::bulk_export_names()
                .iter()
                .map(|n| json!({"name": n}))
                .collect::<Vec<_>>())),
            "sf_generate_bulk_export" => {
                let name = arg("export_type")
                    .or_else(|| arg("bulk_export"))
                    .or_else(|| arg("name"))
                    .ok_or("export_type is required")?;
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                // Dropped before `record_task` locks the state again.
                let written = {
                    let state = self.state.lock().await;
                    let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                    let cfg = state.cfg.clone();
                    let out_dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
                    exports::run_bulk_export(
                        crawl,
                        &cfg,
                        &name,
                        exports::OutFormat::Ndjson,
                        &out_dir,
                    )?
                    .display()
                    .to_string()
                };
                let task_id = self
                    .record_task(
                        "generate_bulk_export",
                        json!({"name": name, "exported": written}),
                    )
                    .await;
                Ok(json!({
                    "taskId": task_id,
                    "status": "succeeded",
                    "exported": written,
                    "name": name,
                }))
            }
            "sf_bulk_export_page_content" => {
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let mut out = String::new();
                let mut rows = 0usize;
                for p in crawl
                    .pages
                    .iter()
                    .filter(|p| p.kind == sfcore::model::ContentKind::Html)
                {
                    let row = json!({
                        "Address": p.address,
                        "Title": p.title(),
                        "MetaDescription": p.meta_descriptions.first(),
                        "H1": p.h1,
                        "H2": p.h2,
                        "WordCount": p.word_count,
                        "TextRatio": p.text_ratio,
                        "Canonical": p.canonical(),
                        "Hash": p.hash,
                    });
                    rows += 1;
                    out.push_str(&serde_json::to_string(&row).unwrap_or_default());
                    out.push('\n');
                }
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                drop(state);
                Ok(self
                    .spawn_write("bulk_export_page_content", path, out, Some(rows))
                    .await)
            }
            "sf_list_reports" => Ok(json!(reports::available_reports()
                .iter()
                .map(|r| {
                    let coverage = match r.coverage {
                        reports::Coverage::Table => "table",
                        reports::Coverage::Bulk => "bulk",
                        reports::Coverage::Overview => "dashboard",
                        reports::Coverage::Gated(why) => why,
                    };
                    json!({"name": r.key, "label": r.label, "coverage": coverage})
                })
                .collect::<Vec<_>>())),
            "sf_generate_report" => {
                let name = arg("report_type")
                    .or_else(|| arg("report"))
                    .ok_or("report_type is required")?;
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                // The guard is dropped before `record_task`, which locks the same state: holding
                // both deadlocked the server.
                let written = {
                    let state = self.state.lock().await;
                    let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                    let cfg = state.cfg.clone();
                    let out_dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
                    reports::generate(crawl, &cfg, &name, exports::OutFormat::Csv, &out_dir)?
                        .display()
                        .to_string()
                };
                let task_id = self
                    .record_task(
                        "generate_report",
                        json!({"report": name, "written": written}),
                    )
                    .await;
                Ok(json!({
                    "taskId": task_id,
                    "status": "succeeded",
                    "report": name,
                    "written": written,
                }))
            }

            // ---------------- configuration ----------------
            "sf_get_config_spider" => {
                let state = self.state.lock().await;
                let category = arg("category");
                Ok(state.cfg.to_json(category.as_deref()))
            }
            "sf_set_config_spider" => {
                let config = args.get("config").cloned().unwrap_or_else(|| args.clone());
                let mut state = self.state.lock().await;
                state.cfg.merge_config_file("config", &config)?;
                Ok(json!({"updated": true, "categories": sfcore::config::CONFIG_CATEGORIES}))
            }
            "sf_list_config_categories" => Ok(json!(sfcore::config::CONFIG_CATEGORIES
                .iter()
                .map(|c| json!({"name": c}))
                .collect::<Vec<_>>())),
            "sf_get_config_sub_schema" => {
                let category = arg("category").ok_or("category is required")?;
                let keys = sfcore::config::category_keys(&category);
                let default = SpiderConfig::default().to_json(Some(&category));
                Ok(json!({
                    "category": category,
                    "type": "object",
                    "properties": default,
                    "keys": keys,
                }))
            }

            // ---------------- APIs ----------------
            "sf_list_api_connections" => {
                let state = self.state.lock().await;
                Ok(sfcore::apis::list_connections(&state.cfg))
            }
            "sf_connect_api" => {
                let api = arg("api_name")
                    .or_else(|| arg("api"))
                    .ok_or("api_name is required")?;
                let mut state = self.state.lock().await;
                match api.to_ascii_lowercase().as_str() {
                    "pagespeed" => state.cfg.pagespeed.enabled = true,
                    "ahrefs" => state.cfg.ahrefs.enabled = true,
                    "moz" | "mozscape" => state.cfg.moz.enabled = true,
                    "majestic" => state.cfg.majestic.enabled = true,
                    "gsc" | "googlesearchconsole" | "google_search_console" => {
                        state.cfg.google_search_console.enabled = true
                    }
                    "ga4" | "googleanalytics4" => state.cfg.google_analytics_4.enabled = true,
                    "googlesheets" | "sheets" | "gsheet" => state.cfg.google_sheets.enabled = true,
                    "openai" => state.cfg.openai.enabled = true,
                    "gemini" => state.cfg.gemini.enabled = true,
                    "anthropic" => state.cfg.anthropic.enabled = true,
                    "ollama" => state.cfg.ollama.enabled = true,
                    other => return Err(format!("unknown API '{other}'")),
                }
                Ok(
                    json!({"connected": api, "note": "credentials come from config or environment, never MCP"}),
                )
            }
            "sf_disconnect_api" => {
                let api = arg("api_name")
                    .or_else(|| arg("api"))
                    .ok_or("api_name is required")?;
                let mut state = self.state.lock().await;
                match api.to_ascii_lowercase().as_str() {
                    "pagespeed" => state.cfg.pagespeed.enabled = false,
                    "ahrefs" => state.cfg.ahrefs.enabled = false,
                    "moz" | "mozscape" => state.cfg.moz.enabled = false,
                    "majestic" => state.cfg.majestic.enabled = false,
                    "gsc" | "googlesearchconsole" => {
                        state.cfg.google_search_console.enabled = false
                    }
                    "ga4" => state.cfg.google_analytics_4.enabled = false,
                    "googlesheets" | "sheets" | "gsheet" => state.cfg.google_sheets.enabled = false,
                    "openai" => state.cfg.openai.enabled = false,
                    "gemini" => state.cfg.gemini.enabled = false,
                    "anthropic" => state.cfg.anthropic.enabled = false,
                    "ollama" => state.cfg.ollama.enabled = false,
                    other => return Err(format!("unknown API '{other}'")),
                }
                Ok(json!({"disconnected": api}))
            }
            "sf_list_ai_prompt_targets" => Ok(json!(sfcore::ai::PROMPT_TARGETS
                .iter()
                .map(|(k, d)| json!({"promptTarget": k, "description": d}))
                .collect::<Vec<_>>())),
            "sf_export_embeddings" => {
                let output = arg("output_path").ok_or("output_path is required")?;
                let path = self.resolve_path(&output)?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let mut out = String::from("Address,Embedding\n");
                for p in &crawl.pages {
                    if let Some(ai) = &p.ai {
                        if let Some(e) = &ai.embedding {
                            let joined: Vec<String> = e.iter().map(|v| format!("{v:.6}")).collect();
                            out.push_str(&format!(
                                "\"{}\",\"{}\"\n",
                                p.address.replace('"', "\"\""),
                                joined.join(" ")
                            ));
                        }
                    }
                }
                drop(state);
                Ok(self.spawn_write("export_embeddings", path, out, None).await)
            }

            // ---------------- files / system ----------------
            "sf_allowed_base_directory" => {
                Ok(json!({"directory": self.allowed_dir.display().to_string()}))
            }
            "sf_create_directory" => {
                let path = arg("path").ok_or("path is required")?;
                let p = self.resolve_path(&path)?;
                std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
                Ok(json!({"created": p.display().to_string()}))
            }
            "sf_list_directories" => {
                let path = arg("path").unwrap_or_else(|| ".".into());
                let p = self.resolve_path(&path)?;
                let mut entries = Vec::new();
                for entry in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                    let entry = entry.map_err(|e| e.to_string())?;
                    let meta = entry.metadata().map_err(|e| e.to_string())?;
                    entries.push(json!({
                        "name": entry.file_name().to_string_lossy(),
                        "type": if meta.is_dir() { "DIR" } else { "FILE" },
                        "size": meta.len(),
                    }));
                }
                entries.sort_by(|a, b| {
                    a["name"]
                        .as_str()
                        .unwrap_or("")
                        .cmp(b["name"].as_str().unwrap_or(""))
                });
                Ok(json!({"path": p.display().to_string(), "entries": entries}))
            }
            "sf_read_text_file" => {
                let path = arg("path").ok_or("path is required")?;
                let p = self.resolve_path(&path)?;
                let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
                if meta.len() > 4 * 1024 * 1024 {
                    return Err(format!(
                        "file is {} bytes, over the 4MB response limit",
                        meta.len()
                    ));
                }
                let text = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
                Ok(json!({"path": p.display().to_string(), "content": text}))
            }
            "sf_write_text_file" => {
                let path = arg("path").ok_or("path is required")?;
                let content = arg("content").unwrap_or_default();
                let p = self.resolve_path(&path)?;
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&p, content).map_err(|e| e.to_string())?;
                Ok(json!({"written": p.display().to_string()}))
            }
            "sf_open_url_in_browser" => {
                let url = arg("url")
                    .or_else(|| arg("path"))
                    .ok_or("url is required")?;
                open_in_browser(&url)?;
                Ok(json!({"opened": url}))
            }
            "sf_run_node_script" => {
                let script = arg("script_path").ok_or("script_path is required")?;
                let p = self.resolve_path(&script)?;
                let mut cmd = tokio::process::Command::new("node");
                cmd.arg(&p);
                if let Some(arr) = args.get("args").and_then(|v| v.as_array()) {
                    for a in arr {
                        if let Some(s) = a.as_str() {
                            cmd.arg(s);
                        }
                    }
                }
                let out = cmd.output().await.map_err(|e| e.to_string())?;
                Ok(json!({
                    "exitCode": out.status.code(),
                    "stdout": String::from_utf8_lossy(&out.stdout),
                    "stderr": String::from_utf8_lossy(&out.stderr),
                }))
            }
            "sf_npm_install" => {
                let dependency = arg("dependency").ok_or("dependency is required")?;
                if dependency.starts_with('-') {
                    return Err("dependency must be a package name".into());
                }
                let out = tokio::process::Command::new("npm")
                    .arg("install")
                    .arg(&dependency)
                    .current_dir(&self.allowed_dir)
                    .output()
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(json!({
                    "exitCode": out.status.code(),
                    "stdout": String::from_utf8_lossy(&out.stdout),
                    "stderr": String::from_utf8_lossy(&out.stderr),
                }))
            }
            "sf_check_faq_before_answering" => Ok(json!({
                "note": "This port implements the SEO Spider 25.2.0 crawl model: tabs are filters, indexability is computed from status, directives, canonicals and pagination, and issue severities/priorities come from the original's registry.",
                "facts": [
                    "Tabs are filters: a URL can be in many tabs. Internal > HTML contains 200 HTML internal URLs.",
                    "Indexability status values: No Response, Redirected, Client Error, Server Error, Blocked by robots.txt, Max Page Size Exceeded, noindex, Canonicalised, Paginated.",
                    "Page titles are measured in characters and pixels with the Spider's defaults (60 chars / 561px).",
                    "Bulk export names match the UI's Bulk Export menu and are listed by sf_list_bulk_exports.",
                    "The MCP server never accepts API keys; credentials live in the configuration or environment.",
                ]
            })),

            // ---------------- extras (agent ergonomics) ----------------
            "sf_crawl_summary" => {
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                Ok(crawl_summary(crawl, &state.cfg))
            }
            "sf_brief" => {
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let b = brief::build(crawl, &state.cfg);
                Ok(json!({"markdown": b.markdown, "json": b.json}))
            }
            "sf_query" => {
                let query = arg("query").ok_or("query is required")?;
                let limit = arg_i64("limit").unwrap_or(50).max(1) as usize;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let seg = sfcore::segments::Segment::parse(&query)?;
                let rows: Vec<Value> = crawl
                    .pages
                    .iter()
                    .filter(|p| seg.matches(p))
                    .take(limit)
                    .map(|p| {
                        json!({
                            "Address": p.address,
                            "Status Code": p.status_code,
                            "Indexability": p.indexability.label(),
                            "Indexability Status": p.indexability_status,
                            "Title 1": p.title(),
                            "H1-1": p.h1.first(),
                            "Unique Inlinks": p.unique_inlinks,
                            "Crawl Depth": p.crawl_depth,
                        })
                    })
                    .collect();
                Ok(json!({"query": query, "count": rows.len(), "rows": rows}))
            }
            "sf_report_html" => {
                let output = arg("output_path").unwrap_or_else(|| "report.html".into());
                let path = self.resolve_path(&output)?;
                let state = self.state.lock().await;
                let crawl = state.crawl.as_ref().ok_or("no crawl loaded")?;
                let b = brief::build(crawl, &state.cfg);
                let html = dashboard::render_html(crawl, &state.cfg, &b.markdown);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&path, html).map_err(|e| e.to_string())?;
                Ok(json!({"report": path.display().to_string()}))
            }
            "sf_semantic_search" => {
                let query = arg("query").ok_or("query is required")?;
                let mut state = self.state.lock().await;
                let cfg = state.cfg.clone();
                let crawl = state.crawl.take().ok_or("no crawl loaded")?;
                drop(state);
                let results = sfcore::ai::semantic_search(&crawl, &cfg, &query, 10).await;
                let mut state = self.state.lock().await;
                state.crawl = Some(crawl);
                drop(state);
                Ok(json!(results?
                    .iter()
                    .map(|(u, s)| json!({"url": u, "score": s}))
                    .collect::<Vec<_>>()))
            }
            "sf_psi_analyze" => {
                let mut state = self.state.lock().await;
                let cfg = state.cfg.clone();
                let mut crawl = state.crawl.take().ok_or("no crawl loaded")?;
                drop(state);
                let result = psi::analyze_crawl(&mut crawl, &cfg, None).await;
                let mut state = self.state.lock().await;
                state.crawl = Some(crawl);
                drop(state);
                Ok(json!({"analyzed": result?}))
            }
            other => Err(format!("unknown tool '{other}'")),
        }
    }
}

impl State {
    fn crawls_len_update(&mut self, _crawl: &Crawl) {}
}

fn find_page<'a>(crawl: &'a Crawl, url: &str) -> Result<&'a sfcore::model::Page, String> {
    crawl
        .by_url(url)
        .or_else(|| crawl.pages.iter().find(|p| p.address.contains(url)))
        .ok_or_else(|| format!("URL not found in the loaded crawl: {url}"))
}

fn crawl_summary(crawl: &Crawl, cfg: &SpiderConfig) -> Value {
    let counts = crawl.issue_counts_for(cfg);
    let by_priority = |p: &str| -> u32 {
        counts
            .iter()
            .filter(|(k, _)| {
                let def = spec::issue(k).map(|i| i.priority.as_str()).unwrap_or("");
                cfg.issue_priority(k, def) == p
            })
            .map(|(_, v)| *v)
            .sum()
    };
    json!({
        "name": crawl.meta.name,
        "project": crawl.meta.project,
        "mode": crawl.meta.mode,
        "startUrls": crawl.meta.start_urls,
        "startedAt": crawl.meta.started_at,
        "finishedAt": crawl.meta.finished_at,
        "durationMs": crawl.meta.duration_ms,
        "urls": crawl.meta.urls_encountered,
        "internalUrls": crawl.meta.internal_urls,
        "externalUrls": crawl.meta.external_urls,
        "indexable": crawl.meta.indexable_urls,
        "nonIndexable": crawl.meta.non_indexable_urls,
        "issueTypes": counts.len(),
        "issueHits": counts.values().sum::<u32>(),
        "highPriorityHits": by_priority("HIGH"),
        "mediumPriorityHits": by_priority("MEDIUM"),
        "lowPriorityHits": by_priority("LOW"),
        "sitemaps": crawl.sitemaps.len(),
        "topIssues": counts.iter().take(10).map(|(k, v)| {
            let def_sev = spec::issue(k).map(|i| i.severity.as_str()).unwrap_or("");
            let def_pri = spec::issue(k).map(|i| i.priority.as_str()).unwrap_or("");
            json!({
                "issue": spec::filter_label(k),
                "key": k,
                "urls": v,
                "type": cfg.issue_severity(k, def_sev),
                "priority": cfg.issue_priority(k, def_pri),
            })
        }).collect::<Vec<_>>(),
    })
}

fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD.decode(s).map_err(|e| e.to_string())
}

fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("cmd");
    #[cfg(target_os = "windows")]
    cmd.arg("/C").arg("start");
    cmd.arg(url);
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

async fn run_crawl_task(cfg: SpiderConfig, mode: crawl::CrawlMode) -> Crawl {
    crawl::run(cfg, mode, None).await
}

fn self_progress_handle(state: &Arc<Mutex<State>>) -> Arc<Mutex<State>> {
    state.clone()
}

async fn monitor(handle: tokio::task::JoinHandle<Crawl>, state: Arc<Mutex<State>>) {
    match handle.await {
        Ok(crawl) => {
            let mut st = state.lock().await;
            let summary = crawl_summary(&crawl, &st.cfg);
            st.progress.running = false;
            st.progress.phase = "Complete".into();
            st.progress.done = crawl.pages.len() as u32;
            st.progress.issues = crawl.issue_counts_for(&st.cfg).values().sum();
            if st.cfg.spelling_and_grammar_active() {
                if let Some(err) = crawl.language_check_failure() {
                    st.task.status = "failed".into();
                    st.task.error = Some(format!("spelling/grammar check failed: {err}"));
                    st.task.result = None;
                    st.crawl = Some(crawl);
                    return;
                }
            }
            st.task.status = "succeeded".into();
            st.task.result = Some(summary);
            st.crawl = Some(crawl);
        }
        Err(e) => {
            let mut st = state.lock().await;
            st.progress.running = false;
            st.task.status = "failed".into();
            st.task.error = Some(format!("crawl task failed: {e}"));
        }
    }
}

// ---------------- MCP protocol ----------------

fn tools_spec() -> Vec<Value> {
    let mut tools: Vec<Value> = spec::mcp_tools()
        .iter()
        .map(|t| {
            let mut props = serde_json::Map::new();
            for (name, p) in &t.properties {
                props.insert(name.clone(), json!({"type": p.prop_type}));
            }
            if props.is_empty() {
                props.insert("note".into(), json!({"type": "string"}));
            }
            json!({
                "name": t.name,
                "description": t.description,
                "inputSchema": {"type": "object", "properties": props}
            })
        })
        .collect();
    // refine the schemas the extraction could not infer, and add the extras
    let overrides: &[(&str, &str, Value)] = &[
        ("sf_crawl", "Start a SPIDER crawl of one URL. Returns as soon as the crawl starts; poll sf_crawl_progress.", json!({"crawl_url": {"type": "string"}, "config_path": {"type": "string", "description": "A crawl config file saved from Configuration > Profiles."}, "auth_config_path": {"type": "string", "description": "An auth config file exported from Configuration > Authentication."}, "project_name": {"type": "string"}, "crawl_name": {"type": "string"}, "url": {"type": "string", "description": "Alias for crawl_url."}, "config": {"type": "object", "description": "Inline configuration; merged before config_path."}})),
        ("sf_crawl_from_list", "Crawl URLs from a list file or inline array.", json!({"list_mode_file": {"type": "string"}, "list_mode_urls": {"type": "array", "items": {"type": "string"}}, "config_path": {"type": "string"}, "auth_config_path": {"type": "string"}, "project_name": {"type": "string"}, "crawl_name": {"type": "string"}})),
        ("sf_crawl_progress", "Progress of the running crawl; poll until crawlRunning is false.", json!({})),
        ("sf_load_crawl", "Load a crawl by Database Id or file path.", json!({"database_id": {"type": "integer"}, "path": {"type": "string"}})),
        ("sf_export_crawl", "Export the loaded crawl as a tab export.", json!({"output_path": {"type": "string"}, "tab": {"type": "string"}, "filter": {"type": "string"}, "mode": {"type": "string", "enum": ["csv", "xlsx", "json", "ndjson", "html"]}})),
        ("sf_url_info", "Every stored field for one URL.", json!({"url": {"type": "string"}})),
        ("sf_url_links", "Inlinks or outlinks for one URL.", json!({"url": {"type": "string"}, "links_direction": {"type": "string", "enum": ["inlinks", "outlinks"]}, "link_type": {"type": "string"}, "limit": {"type": "integer"}})),
        ("sf_url_content", "Page content in text, markdown, html or rendered form.", json!({"url": {"type": "string"}, "format": {"type": "string"}})),
        ("sf_get_url_screenshot", "Screenshot of a rendered page, inline or saved.", json!({"url": {"type": "string"}, "file_path": {"type": "string"}})),
        ("sf_export_seo_element_urls", "Export URLs in one tab filter as NDJSON.", json!({"seo_element": {"type": "string"}, "filter_name": {"type": "string"}, "data_fields": {"type": "array", "items": {"type": "string"}}, "output_path": {"type": "string"}})),
        ("sf_list_filters_for_seo_element", "Filters of one tab.", json!({"seo_element": {"type": "string"}})),
        ("sf_generate_bulk_export", "Run one bulk export to a file.", json!({"export_type": {"type": "string"}, "output_path": {"type": "string"}})),
        ("sf_bulk_export_page_content", "NDJSON page content for all HTML URLs.", json!({"output_path": {"type": "string"}})),
        ("sf_generate_report", "Run one report to a file.", json!({"report_type": {"type": "string"}, "output_path": {"type": "string"}})),
        ("sf_get_config_spider", "Current crawl configuration, optionally one category.", json!({"category": {"type": "string"}})),
        ("sf_set_config_spider", "Merge a partial JSON configuration.", json!({"config": {"type": "object"}})),
        ("sf_get_config_sub_schema", "Schema for one configuration category.", json!({"category": {"type": "string"}})),
        ("sf_connect_api", "Enable an API connection using saved credentials.", json!({"api_name": {"type": "string"}})),
        ("sf_disconnect_api", "Disable an API connection.", json!({"api_name": {"type": "string"}})),
        ("sf_set_crawl_mode", "SPIDER, LIST or SITEMAP.", json!({"mode": {"type": "string", "enum": ["SPIDER", "LIST", "SITEMAP"]}})),
        ("sf_export_embeddings", "CSV of URL embeddings.", json!({"output_path": {"type": "string"}})),
        ("sf_create_directory", "Create a directory inside the allowed base directory.", json!({"path": {"type": "string"}})),
        ("sf_list_directories", "List files and directories.", json!({"path": {"type": "string"}})),
        ("sf_read_text_file", "Read a UTF-8 text file.", json!({"path": {"type": "string"}})),
        ("sf_write_text_file", "Write UTF-8 text to a file.", json!({"path": {"type": "string"}, "content": {"type": "string"}})),
        ("sf_open_url_in_browser", "Open a URL or file in the default browser.", json!({"url": {"type": "string"}})),
        ("sf_run_node_script", "Run a Node.js script.", json!({"script_path": {"type": "string"}, "args": {"type": "array", "items": {"type": "string"}}})),
        ("sf_npm_install", "npm install a package.", json!({"dependency": {"type": "string"}})),
        ("sf_check_faq_before_answering", "Facts about this Spider's behaviour.", json!({"question": {"type": "string"}})),
        ("sf_brief", "The AI brief and machine JSON for the loaded crawl.", json!({})),
        ("sf_query", "Segment query over the loaded crawl.", json!({"query": {"type": "string"}, "limit": {"type": "integer"}})),
        ("sf_report_html", "Write the visual HTML report.", json!({"output_path": {"type": "string"}})),
        ("sf_crawl_summary", "Summary of the loaded crawl.", json!({})),
        ("sf_semantic_search", "Semantic search over embedded pages.", json!({"query": {"type": "string"}})),
        ("sf_psi_analyze", "Run PageSpeed Insights over loaded pages.", json!({})),
    ];
    for (name, description, schema) in overrides {
        if let Some(existing) = tools.iter_mut().find(|t| t["name"] == *name) {
            existing["description"] = json!(description);
            existing["inputSchema"] = json!({"type": "object", "properties": schema});
        } else {
            tools.push(json!({
                "name": name,
                "description": description,
                "inputSchema": {"type": "object", "properties": schema}
            }));
        }
    }
    tools
}

async fn handle_request(server: &Server, request: &Value) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let is_notification = id.is_none();
    let respond = |result: Value| -> Option<Value> {
        if is_notification {
            None
        } else {
            Some(json!({"jsonrpc": "2.0", "id": id.clone(), "result": result}))
        }
    };
    let error = |code: i64, message: String| -> Option<Value> {
        if is_notification {
            None
        } else {
            Some(
                json!({"jsonrpc": "2.0", "id": id.clone(), "error": {"code": code, "message": message}}),
            )
        }
    };
    match method {
        "initialize" => respond(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "sf-mcp", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "SEO Spider crawl data for AI agents. Load a crawl (sf_load_crawl) or start one (sf_crawl), then read sf_url_info, sf_url_links and sf_brief. The report and exports are written inside the allowed base directory (sf_allowed_base_directory)."
        })),
        "notifications/initialized" | "initialized" => None,
        "ping" => respond(json!({})),
        "tools/list" => respond(json!({"tools": tools_spec()})),
        "tools/call" | "tools/execute" => {
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match server.call(name, &args).await {
                Ok(value) => respond(json!({
                    "content": [{"type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default()}],
                    "isError": false
                })),
                Err(e) => respond(json!({
                    "content": [{"type": "text", "text": e}],
                    "isError": true
                })),
            }
        }
        "resources/list" => respond(json!({"resources": []})),
        "prompts/list" => respond(json!({"prompts": []})),
        other => error(-32601, format!("method not found: {other}")),
    }
}

async fn stdio_loop(server: Server) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();
    while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}});
                stdout
                    .write_all(resp.to_string().as_bytes())
                    .await
                    .map_err(|e| e.to_string())?;
                stdout.write_all(b"\n").await.map_err(|e| e.to_string())?;
                stdout.flush().await.map_err(|e| e.to_string())?;
                continue;
            }
        };
        if let Some(response) = handle_request(&server, &request).await {
            stdout
                .write_all(response.to_string().as_bytes())
                .await
                .map_err(|e| e.to_string())?;
            stdout.write_all(b"\n").await.map_err(|e| e.to_string())?;
            stdout.flush().await.map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

async fn http_loop(server: Server, port: u16) -> Result<(), String> {
    use axum::extract::State as AxumState;
    use axum::response::IntoResponse;
    use axum::routing::{get, post};
    let shared = Arc::new(server);
    let app = axum::Router::new()
        .route(
            "/mcp",
            post(
                |AxumState(state): AxumState<Arc<Server>>, body: String| async move {
                    let request: Value = match serde_json::from_str(&body) {
                        Ok(v) => v,
                        Err(e) => {
                            return (
                                axum::http::StatusCode::BAD_REQUEST,
                                axum::Json(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}})),
                            )
                                .into_response()
                        }
                    };
                    match handle_request(&state, &request).await {
                        Some(resp) => (axum::http::StatusCode::OK, axum::Json(resp)).into_response(),
                        None => axum::http::StatusCode::ACCEPTED.into_response(),
                    }
                },
            ),
        )
        .route(
            "/mcp",
            get(|AxumState(state): AxumState<Arc<Server>>| async move {
                let _ = state;
                axum::Json(json!({
                    "name": "sf-mcp",
                    "transport": "streamable-http",
                    "protocolVersion": "2024-11-05",
                    "tools": tools_spec().len(),
                    "hint": "POST JSON-RPC to /mcp"
                }))
            }),
        )
        .route("/health", get(|| async { axum::Json(json!({"ok": true})) }))
        .with_state(shared);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind {addr}: {e}"))?;
    eprintln!("sf-mcp listening on http://{addr}/mcp");
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let allowed = args
        .allowed_directory
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let server = Server::new(allowed);
    let result = match args.transport.as_str() {
        "stdio" => stdio_loop(server).await,
        "http" | "streamable-http" | "sse" => http_loop(server, args.port).await,
        other => Err(format!("unknown transport '{other}' (stdio|http)")),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
