//! The desktop interface: a local server plus a single-page UI over the crawl engine.
//!
//! The original is a Swing application; this serves the same information from the same crawl
//! engine over HTTP, which keeps the analysis single-sourced and lets the UI be inspected from
//! a browser. Nothing here re-implements a filter, a column or an export: the grid is the rows
//! the tab export writes, and every number the UI shows comes from `sfcore`.
//!
//! The page itself is `assets/index.html`, built from `ui/` (React + shadcn/ui) into one
//! self-contained file so the binary needs nothing beside it.

use axum::{
    extract::{Path as UrlPath, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use sfcore::{
    config::SpiderConfig,
    crawl::{self, CrawlMode, Progress},
    exports::{self, OutFormat},
    model::{Crawl, LinkRow, Page},
    reports::{self, Coverage},
    spec,
    store::Store,
};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering as Atomic},
        Arc, Mutex, MutexGuard,
    },
    time::Instant,
};

const INDEX_HTML: &str = include_str!("../assets/index.html");

/// Rows a grid request returns when it does not ask for a size.
const DEFAULT_PAGE: usize = 200;
/// The most rows one grid request may return.
const MAX_PAGE: usize = 5000;
/// Link rows listed per direction in the detail panel; the total is reported beside them.
const LINK_ROWS: usize = 500;
/// The formats the window offers. `gsheet` is left out: it writes to Google Drive, not to a file.
const FORMATS: [&str; 5] = ["csv", "xlsx", "xls", "json", "ndjson"];

/// The crawl the window is showing, plus the one currently running.
#[derive(Default)]
pub struct AppState {
    /// The crawl on screen. Shared so a handler can work on it without holding the lock.
    crawl: Option<Arc<Crawl>>,
    /// The configuration that crawl ran with; labels and exports depend on it.
    cfg: Arc<SpiderConfig>,
    /// Bumped whenever `crawl` is replaced, so the UI knows its cached answers are stale.
    version: u64,
    status: String,
    start_url: String,
    loaded_from: Option<PathBuf>,
    progress: Progress,
    started: Option<Instant>,
    /// Duration of the last crawl, frozen when it ended.
    elapsed_ms: u64,
    /// Set to stop the running crawl.
    stop: Option<Arc<AtomicBool>>,
    /// The last grid built, so paging, sorting and searching do not rebuild every row.
    grid: Option<Arc<Grid>>,
}

struct Grid {
    version: u64,
    tab: String,
    filter: String,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

pub type Shared = Arc<Mutex<AppState>>;

pub fn new_state() -> Shared {
    Arc::new(Mutex::new(AppState {
        status: "Ready".into(),
        ..AppState::default()
    }))
}

/// Serve the UI on a listener the caller has already bound.
///
/// Binding and serving are separate so a caller that needs a free port can ask the system for
/// one and keep it: picking a port number first and binding it later lets something else take
/// it in between, and the caller then talks to that other server without knowing.
pub async fn serve(state: Shared, listener: tokio::net::TcpListener) -> Result<(), String> {
    let app = Router::new()
        .route("/", get(index))
        .route("/api/state", get(api_state))
        .route("/api/progress", get(api_progress))
        .route("/api/tabs", get(api_tabs))
        .route("/api/tab", get(api_tab))
        .route("/api/page", get(api_page))
        .route("/api/overview", get(api_overview))
        .route("/api/spec/summary", get(api_spec_summary))
        .route("/api/config", get(api_config))
        .route("/api/crawl", post(api_crawl))
        .route("/api/stop", post(api_stop))
        .route("/api/open", post(api_open))
        .route("/api/crawls", get(api_crawls))
        .route("/api/crawls/save", post(api_crawls_save))
        .route("/api/crawls/load", post(api_crawls_load))
        .route("/api/crawls/:id", delete(api_crawls_delete))
        .route("/api/exports", get(api_exports))
        .route("/api/export/tab", get(api_export_tab))
        .route("/api/export/bulk", get(api_export_bulk))
        .route("/api/export/report", get(api_export_report))
        .route("/api/report.html", get(api_report_html))
        .route("/api/brief", get(api_brief))
        .with_state(state);

    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {e}"))
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

// ------------------------------------------------------------------ state access

/// A poisoned lock still holds a usable state: the handler that panicked wrote nothing partial.
fn lock(state: &Shared) -> MutexGuard<'_, AppState> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The crawl on screen, taken out of the lock so a slow answer does not block the progress poll.
struct Loaded {
    crawl: Arc<Crawl>,
    cfg: Arc<SpiderConfig>,
    version: u64,
}

fn loaded(state: &Shared) -> Option<Loaded> {
    let guard = lock(state);
    guard.crawl.as_ref().map(|crawl| Loaded {
        crawl: crawl.clone(),
        cfg: guard.cfg.clone(),
        version: guard.version,
    })
}

fn no_crawl() -> Response {
    fail(StatusCode::CONFLICT, "no crawl loaded")
}

/// Put a crawl on screen.
fn show(
    state: &Shared,
    crawl: Crawl,
    cfg: Arc<SpiderConfig>,
    status: String,
    loaded_from: Option<PathBuf>,
) {
    let mut guard = lock(state);
    guard.start_url = crawl
        .meta
        .start_urls
        .first()
        .or_else(|| crawl.pages.first().map(|p| &p.address))
        .cloned()
        .unwrap_or_default();
    guard.elapsed_ms = crawl.meta.duration_ms;
    guard.crawl = Some(Arc::new(crawl));
    guard.cfg = cfg;
    guard.version += 1;
    guard.status = status;
    guard.loaded_from = loaded_from;
    guard.progress = Progress::default();
    guard.started = None;
    guard.stop = None;
    guard.grid = None;
}

// ------------------------------------------------------------------ read endpoints

#[derive(serde::Serialize)]
struct StateView {
    status: String,
    start_url: String,
    has_crawl: bool,
    running: bool,
    version: u64,
    urls: usize,
    issues: usize,
    loaded_from: Option<String>,
    tabs: Vec<TabView>,
}

#[derive(serde::Serialize)]
struct TabView {
    key: String,
    label: String,
    filters: Vec<FilterView>,
}

#[derive(serde::Serialize)]
struct FilterView {
    key: String,
    label: String,
    /// The registry key the filter resolves to, which is what an issue names its filter by.
    id: Option<String>,
    count: usize,
}

async fn api_state(State(state): State<Shared>) -> Response {
    let snapshot = loaded(&state);
    let (tabs, urls, issues) = match &snapshot {
        Some(l) => (
            tab_views(&l.crawl, &l.cfg),
            l.crawl.pages.len(),
            pages_with_issues(&l.crawl),
        ),
        None => (Vec::new(), 0, 0),
    };
    let guard = lock(&state);
    Json(StateView {
        status: guard.status.clone(),
        start_url: guard.start_url.clone(),
        has_crawl: snapshot.is_some(),
        running: guard.progress.running,
        version: guard.version,
        urls,
        issues,
        loaded_from: guard.loaded_from.as_ref().map(|p| p.display().to_string()),
        tabs,
    })
    .into_response()
}

/// The cheap answer the UI polls while a crawl runs.
async fn api_progress(State(state): State<Shared>) -> Json<serde_json::Value> {
    let guard = lock(&state);
    let p = &guard.progress;
    let elapsed_ms = match (p.running, guard.started) {
        (true, Some(started)) => started.elapsed().as_millis() as u64,
        _ => guard.elapsed_ms,
    };
    Json(serde_json::json!({
        "running": p.running,
        "stopping": guard.stop.as_ref().is_some_and(|s| s.load(Atomic::Relaxed)),
        "phase": p.phase,
        "done": p.done,
        "queued": p.queued,
        "in_flight": p.in_flight,
        "current": p.current,
        "elapsed_ms": elapsed_ms,
        "status": guard.status,
        "start_url": guard.start_url,
        "has_crawl": guard.crawl.is_some(),
        "version": guard.version,
    }))
}

fn tab_views(crawl: &Crawl, cfg: &SpiderConfig) -> Vec<TabView> {
    let counts = filter_counts(crawl);
    spec::tabs()
        .iter()
        .map(|t| TabView {
            key: t.name.clone(),
            label: t.title.clone(),
            filters: t
                .filters
                .iter()
                .map(|f| {
                    let id = exports::find_filter_key(&t.name, &f.key);
                    FilterView {
                        key: f.key.clone(),
                        // The registry's label is a pattern for the filters with a threshold
                        // ("Over {0} Characters"); the number belongs in it.
                        label: match &id {
                            Some(key) if f.label.contains("{0}") => {
                                spec::issue_label(key, Some(cfg))
                            }
                            _ => f.label.clone(),
                        },
                        count: id
                            .as_ref()
                            .map(|k| {
                                // The Sitemaps tab's file filters have no page tag to count, so
                                // they would always read zero.
                                if t.name == "sitemaps" && !exports::sitemap_filter_selects_pages(k)
                                {
                                    exports::sitemap_files_for_filter(crawl, Some(k)).len()
                                } else if exports::is_tab_population_filter(k) {
                                    // A whole-tab filter has no tag on any page either: counting
                                    // tags read `0` while its grid listed the whole tab
                                    // (Validation, Mobile and AI all showed 0 against 3 rows).
                                    // Ask the grid's own rule instead.
                                    exports::rows_for_filter(crawl, &t.name, Some(k)).len()
                                } else {
                                    counts.get(k).copied().unwrap_or(0)
                                }
                            })
                            .unwrap_or(0),
                        id,
                    }
                })
                .collect(),
        })
        .collect()
}

async fn api_tabs() -> Json<Vec<TabView>> {
    Json(
        spec::tabs()
            .iter()
            .map(|t| TabView {
                key: t.name.clone(),
                label: t.title.clone(),
                filters: t
                    .filters
                    .iter()
                    .map(|f| FilterView {
                        key: f.key.clone(),
                        label: f.label.clone(),
                        id: exports::find_filter_key(&t.name, &f.key),
                        count: 0,
                    })
                    .collect(),
            })
            .collect(),
    )
}

#[derive(serde::Deserialize)]
struct TabQuery {
    tab: Option<String>,
    filter: Option<String>,
    search: Option<String>,
    /// Index of the column to sort by.
    sort: Option<usize>,
    desc: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
}

/// One page of a tab's grid: the columns and rows the tab's export writes.
///
/// The grid used to be a fixed set of twelve fields picked by this file, so a tab showed the
/// same columns whatever it was and the export of the same tab disagreed with the screen.
async fn api_tab(State(state): State<Shared>, Query(q): Query<TabQuery>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let tab = q.tab.unwrap_or_else(|| "internal".into());
    let filter = q
        .filter
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "all".into());

    let grid = match grid_for(&state, &l, &tab, &filter).await {
        Ok(grid) => grid,
        // A filter the tab does not have selects nothing rather than everything: showing the
        // whole tab for a filter that does not exist would be a lie.
        Err(error) => {
            return Json(serde_json::json!({
                "tab": tab,
                "filter": filter,
                "columns": [],
                "rows": [],
                "count": 0,
                "total": 0,
                "offset": 0,
                "error": error,
            }))
            .into_response()
        }
    };

    let needle = q.search.unwrap_or_default().to_lowercase();
    let mut picked: Vec<&Vec<String>> = grid
        .rows
        .iter()
        .filter(|row| {
            needle.is_empty() || row.iter().any(|cell| cell.to_lowercase().contains(&needle))
        })
        .collect();
    if let Some(column) = q.sort.filter(|c| *c < grid.columns.len()) {
        let desc = q.desc.unwrap_or(false);
        picked.sort_by(|a, b| compare_cells(cell_at(a, column), cell_at(b, column), desc));
    }
    let count = picked.len();
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(DEFAULT_PAGE).min(MAX_PAGE);
    let rows: Vec<&Vec<String>> = picked.into_iter().skip(offset).take(limit).collect();

    Json(serde_json::json!({
        "tab": tab,
        "filter": filter,
        "columns": grid.columns,
        "rows": rows,
        "count": count,
        "total": grid.rows.len(),
        "offset": offset,
    }))
    .into_response()
}

fn cell_at(row: &[String], column: usize) -> &str {
    row.get(column).map(String::as_str).unwrap_or("")
}

/// Order two cells: numbers by value, text without regard to case, and empty cells last in
/// either direction so a sort never opens on a page of blanks.
fn compare_cells(a: &str, b: &str, desc: bool) -> Ordering {
    let ordered = match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => match (a.parse::<f64>(), b.parse::<f64>()) {
            (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a
                .chars()
                .flat_map(char::to_lowercase)
                .cmp(b.chars().flat_map(char::to_lowercase)),
        },
    };
    if desc {
        ordered.reverse()
    } else {
        ordered
    }
}

/// The rows of one tab and filter, built once per crawl and reused while the user pages.
async fn grid_for(
    state: &Shared,
    l: &Loaded,
    tab: &str,
    filter: &str,
) -> Result<Arc<Grid>, String> {
    if let Some(grid) = lock(state).grid.clone() {
        if grid.version == l.version && grid.tab == tab && grid.filter == filter {
            return Ok(grid);
        }
    }
    let (crawl, cfg) = (l.crawl.clone(), l.cfg.clone());
    let (tab_name, filter_name) = (tab.to_string(), filter.to_string());
    let (_, columns, rows) = tokio::task::spawn_blocking(move || {
        exports::tab_rows(&crawl, &cfg, &tab_name, &filter_name)
    })
    .await
    .map_err(|e| e.to_string())??;
    let grid = Arc::new(Grid {
        version: l.version,
        tab: tab.to_string(),
        filter: filter.to_string(),
        columns,
        rows,
    });
    lock(state).grid = Some(grid.clone());
    Ok(grid)
}

/// The page's findings, without the tab-population tags.
///
/// `page.issues` doubles as the tab-filter tag store, so it carries `INTERNAL_ALL`,
/// `RESPONSE_CODE_ALL` and `URL_ALL`; the detail panel listed all thirteen of them as issues.
/// `Crawl::issue_counts` has always filtered to registered issues, and this is the same rule.
fn real_issues(page: &Page) -> Vec<String> {
    page.issues
        .iter()
        .filter(|key| spec::issue(key).is_some())
        .cloned()
        .collect()
}

/// Pages carrying at least one finding. Counting pages with any tag counted every page, since
/// each one carries its tab-population tags.
fn pages_with_issues(crawl: &Crawl) -> usize {
    crawl
        .pages
        .iter()
        .filter(|p| p.issues.iter().any(|key| spec::issue(key).is_some()))
        .count()
}

fn link_json(link: &LinkRow) -> serde_json::Value {
    serde_json::json!({
        "from": link.from,
        "to": link.to,
        "type": link.link_type,
        "anchor": link.anchor,
        "alt": link.alt,
        "rel": link.rel,
        "target": link.target,
        "follow": link.follow,
        "position": link.position,
    })
}

async fn api_page(State(state): State<Shared>, Query(q): Query<PageQuery>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let (crawl, cfg) = (&l.crawl, &l.cfg);
    let Some(page) = crawl.by_url(&q.url) else {
        return fail(StatusCode::NOT_FOUND, "URL not in this crawl");
    };

    let (mut inlinks, mut outlinks) = (Vec::new(), Vec::new());
    let (mut inlink_total, mut outlink_total) = (0usize, 0usize);
    for link in &crawl.links {
        if link.to == page.address {
            inlink_total += 1;
            if inlinks.len() < LINK_ROWS {
                inlinks.push(link_json(link));
            }
        }
        if link.from == page.address {
            outlink_total += 1;
            if outlinks.len() < LINK_ROWS {
                outlinks.push(link_json(link));
            }
        }
    }

    let issues = real_issues(page);
    let issue_details: Vec<serde_json::Value> = issues
        .iter()
        .filter_map(|key| {
            let info = spec::issue(key)?;
            Some(serde_json::json!({
                "key": key,
                "label": spec::issue_label(key, Some(cfg)),
                "tab": info.tab,
                "tab_title": spec::tab_title(&info.tab),
                "severity": cfg.issue_severity(key, &info.severity),
                "priority": cfg.issue_priority(key, &info.priority),
                "description": info.description,
                "tip": info.tip,
            }))
        })
        .collect();

    // Every column the Internal tab exports for this URL, so the panel can show the whole
    // record without this file choosing which fields matter.
    let fields: Vec<[String; 2]> = exports::columns_for_tab("internal", cfg)
        .into_iter()
        .filter_map(|column| {
            let value = exports::cell(page, &column);
            (!value.is_empty()).then_some([column, value])
        })
        .collect();

    Json(serde_json::json!({
        "address": page.address,
        "final_url": page.final_url,
        "status_code": page.status_code,
        "status": page.status,
        "indexability": page.indexability.label(),
        "indexability_status": page.indexability_status,
        "content_type": page.content_type,
        "content_kind": page.kind.label(),
        "content_length": page.size_bytes,
        "word_count": page.word_count,
        "response_time_ms": page.response_time_ms,
        "crawl_depth": page.crawl_depth,
        "folder_depth": page.folder_depth,
        "titles": page.titles,
        "meta_descriptions": page.meta_descriptions,
        "h1": page.h1,
        "h2": page.h2,
        "canonical": page.canonical_html.clone(),
        "meta_robots": page.meta_robots,
        "redirect_url": page.redirect_url,
        "redirect_chain": page.redirect_chain,
        "hreflang": page.hreflang.iter().map(|h| serde_json::json!({
            "lang": h.lang, "url": h.url, "source": h.source
        })).collect::<Vec<_>>(),
        "unique_inlinks": page.unique_inlinks,
        "unique_outlinks": page.unique_outlinks,
        "external_outlinks": page.external_outlinks,
        "link_score": page.link_score,
        "issues": issues,
        "issue_details": issue_details,
        "images": page.images.iter().map(|i| serde_json::json!({
            "src": i.src, "alt": i.alt, "width": i.width, "height": i.height
        })).collect::<Vec<_>>(),
        "structured_data_types": page.structured_data_types,
        "readability": page.readability,
        "carbon_rating": page.carbon_rating,
        "inlinks": { "total": inlink_total, "rows": inlinks },
        "outlinks": { "total": outlink_total, "rows": outlinks },
        "fields": fields,
        "screenshot": page.js.as_ref().and_then(|js| js.screenshot.clone()),
        "console_errors": page.js.as_ref().map(|js| js.errors.clone()).unwrap_or_default(),
    }))
    .into_response()
}

#[derive(serde::Deserialize)]
struct PageQuery {
    url: String,
}

async fn api_overview(State(state): State<Shared>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let mut overview = sfcore::dashboard::overview_json(&l.crawl, &l.cfg);
    let timed: Vec<u64> = l
        .crawl
        .pages
        .iter()
        .filter_map(|p| p.response_time_ms)
        .collect();
    if let Some(map) = overview.as_object_mut() {
        map.insert("urls".into(), serde_json::json!(l.crawl.pages.len()));
        map.insert(
            "urlsWithIssues".into(),
            serde_json::json!(pages_with_issues(&l.crawl)),
        );
        map.insert(
            "avgResponseMs".into(),
            match timed.len() as u64 {
                0 => serde_json::Value::Null,
                n => serde_json::json!(timed.iter().sum::<u64>() / n),
            },
        );
        map.insert("links".into(), serde_json::json!(l.crawl.links.len()));
        map.insert("sitemaps".into(), serde_json::json!(l.crawl.sitemaps.len()));
    }
    Json(overview).into_response()
}

async fn api_spec_summary() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "version": sfcore::config::VERSION,
        "tabs": spec::TABS.len(),
        "filters": spec::FILTERS.len(),
        "issues": spec::ISSUE_REGISTRY.len(),
        "reports": spec::REPORTS.len(),
        "columns": spec::COLUMNS.len(),
        "mcpTools": spec::MCP_TOOLS.len(),
    }))
}

/// The default configuration, so the settings form shows the engine's values rather than a
/// second copy of them, and the configuration of the crawl on screen.
async fn api_config(State(state): State<Shared>) -> Json<serde_json::Value> {
    let current = lock(&state).cfg.clone();
    Json(serde_json::json!({
        "defaults": SpiderConfig::default().to_json(None),
        "current": current.to_json(None),
    }))
}

// ------------------------------------------------------------------ crawling

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CrawlRequest {
    /// The start URL of a spider crawl.
    url: Option<String>,
    /// The URLs of a list crawl; when present the crawl is in list mode.
    #[serde(default)]
    urls: Vec<String>,
    /// A partial configuration in the profile's own key names, merged over the defaults.
    config: Option<serde_json::Value>,
}

fn is_http(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

async fn api_crawl(State(state): State<Shared>, Json(req): Json<CrawlRequest>) -> Response {
    let mut cfg = SpiderConfig::default();
    if let Some(patch) = &req.config {
        if let Err(e) = cfg.merge_json(patch) {
            return fail(
                StatusCode::BAD_REQUEST,
                &format!("invalid configuration: {e}"),
            );
        }
    }
    let (mode, label) = if req.urls.is_empty() {
        let Some(url) = req.url.filter(|u| is_http(u)) else {
            return fail(
                StatusCode::BAD_REQUEST,
                "URL must start with http:// or https://",
            );
        };
        cfg.start_urls = vec![url.clone()];
        (CrawlMode::Spider, url)
    } else {
        if let Some(bad) = req.urls.iter().find(|u| !is_http(u)) {
            return fail(
                StatusCode::BAD_REQUEST,
                &format!("'{bad}' must start with http:// or https://"),
            );
        }
        let label = format!("{} URLs", req.urls.len());
        cfg.list_mode_urls = req.urls;
        (CrawlMode::List, label)
    };

    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut guard = lock(&state);
        if guard.progress.running {
            return fail(StatusCode::CONFLICT, "a crawl is already running");
        }
        guard.status = format!("Crawling {label}");
        guard.start_url = label.clone();
        guard.progress = Progress {
            running: true,
            phase: "Starting".into(),
            ..Progress::default()
        };
        guard.started = Some(Instant::now());
        guard.stop = Some(stop.clone());
    }

    // The crawl runs off the request so the UI can poll its progress.
    let shared = state.clone();
    let progress_state = state.clone();
    let on_progress: crawl::ProgressFn = Arc::new(move |p: &Progress| {
        // The crawl reports `running: false` when its own work ends, but the enrichment below
        // is still to come and the crawl is not on screen yet. The window is only told the
        // crawl is over in the same step that shows it.
        lock(&progress_state).progress = Progress {
            running: true,
            ..p.clone()
        };
    });
    tokio::spawn(async move {
        let mut crawled =
            crawl::run_until(cfg.clone(), mode, Some(on_progress), stop.clone()).await;
        enrich(&shared, &mut crawled, &cfg).await;
        let stopped = stop.load(Atomic::Relaxed);
        let status = format!(
            "Crawl {} · {} URLs crawled · {} carry at least one issue",
            if stopped { "stopped" } else { "finished" },
            crawled.pages.len(),
            pages_with_issues(&crawled)
        );
        show(&shared, crawled, Arc::new(cfg), status, None);
    });

    Json(serde_json::json!({ "started": true, "url": label, "mode": mode.label() })).into_response()
}

/// The work the command line does after a crawl, for the settings that ask for it.
///
/// A step that cannot run is recorded on the crawl, never dropped: a crawl whose accessibility
/// audit failed to start must not look like a crawl with no accessibility problems.
async fn enrich(state: &Shared, crawl: &mut Crawl, cfg: &SpiderConfig) {
    let phase = |name: &str| lock(state).progress.phase = name.to_string();
    if cfg.spelling_and_grammar_active() {
        if let Some(e) = crawl.language_check_failure() {
            crawl
                .errors
                .push(format!("spelling/grammar check failed: {e}"));
        }
    }
    if cfg.pagespeed.enabled {
        phase("PageSpeed");
        if let Err(e) = sfcore::psi::analyze_crawl(crawl, cfg, None).await {
            crawl.errors.push(format!("PageSpeed skipped: {e}"));
        }
    }
    if cfg.google_search_console.enabled {
        phase("Search Console");
        if let Err(e) = sfcore::apis::enrich_gsc(crawl, cfg).await {
            crawl.errors.push(format!("Search Console skipped: {e}"));
        }
    }
    if cfg.google_analytics_4.enabled {
        phase("Analytics");
        if let Err(e) = sfcore::apis::enrich_ga4(crawl, cfg).await {
            crawl.errors.push(format!("GA4 skipped: {e}"));
        }
    }
    if cfg.extract_accessibility {
        phase("Accessibility");
        if let Err(e) = sfcore::accessibility::analyze_crawl(crawl, None).await {
            crawl.errors.push(format!("Accessibility skipped: {e}"));
        }
    }
    if cfg.ai.enabled && !cfg.ai.prompt.is_empty() {
        phase("AI");
        if let Err(e) = sfcore::ai::analyze_crawl(crawl, cfg, None, None, None).await {
            crawl.errors.push(format!("AI skipped: {e}"));
        }
    }
    if cfg.ai.embeddings_enabled {
        phase("Embeddings");
        if let Err(e) = sfcore::ai::embed_crawl(crawl, cfg, None).await {
            crawl.errors.push(format!("Embeddings skipped: {e}"));
        }
    }
    // A second pass over the enriched crawl, for the data a fetch could not know.
    phase("Analysis");
    if cfg.crawl_analysis {
        sfcore::issues::analyze(crawl, cfg);
    } else {
        sfcore::issues::analyze_pages_only(crawl, cfg);
    }
}

async fn api_stop(State(state): State<Shared>) -> Response {
    let mut guard = lock(&state);
    let Some(stop) = guard.stop.clone().filter(|_| guard.progress.running) else {
        return fail(StatusCode::CONFLICT, "no crawl is running");
    };
    stop.store(true, Atomic::Relaxed);
    guard.status = "Stopping: finishing the requests in flight".into();
    Json(serde_json::json!({ "stopping": true })).into_response()
}

// ------------------------------------------------------------------ saved crawls

#[derive(serde::Deserialize)]
struct OpenRequest {
    path: String,
}

/// A crawl read from disk is analysed again: its tags are derived data, and the file may have
/// been written by an older build.
fn show_loaded(state: &Shared, mut crawl: Crawl, status: String, from: Option<PathBuf>) {
    let cfg = SpiderConfig::default();
    sfcore::issues::analyze(&mut crawl, &cfg);
    show(state, crawl, Arc::new(cfg), status, from);
}

async fn api_open(State(state): State<Shared>, Json(req): Json<OpenRequest>) -> Response {
    if lock(&state).progress.running {
        return fail(StatusCode::CONFLICT, "a crawl is running");
    }
    let path = PathBuf::from(&req.path);
    match sfcore::store::load_crawl_file(&path) {
        Ok(crawl) => {
            let status = format!("Loaded {}", path.display());
            show_loaded(&state, crawl, status, Some(path));
            Json(serde_json::json!({ "loaded": true })).into_response()
        }
        Err(e) => fail(StatusCode::BAD_REQUEST, &format!("cannot load crawl: {e}")),
    }
}

async fn api_crawls() -> Response {
    let listed = Store::open_default().and_then(|store| store.list_crawls(500));
    match listed {
        Ok(crawls) => Json(serde_json::json!({
            "store": sfcore::store::default_db_path().display().to_string(),
            "crawls": crawls.iter().map(|c| c.to_json()).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}

async fn api_crawls_save(State(state): State<Shared>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let saved = tokio::task::spawn_blocking(move || {
        Store::open_default().and_then(|mut store| store.save_crawl(&l.crawl, None))
    })
    .await;
    match saved {
        Ok(Ok(id)) => Json(serde_json::json!({ "saved": true, "databaseId": id })).into_response(),
        Ok(Err(e)) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

#[derive(serde::Deserialize)]
struct LoadRequest {
    id: i64,
}

async fn api_crawls_load(State(state): State<Shared>, Json(req): Json<LoadRequest>) -> Response {
    if lock(&state).progress.running {
        return fail(StatusCode::CONFLICT, "a crawl is running");
    }
    let found = tokio::task::spawn_blocking(move || {
        Store::open_default().and_then(|store| store.load_crawl_data(req.id))
    })
    .await;
    match found {
        Ok(Ok(crawl)) => {
            let status = format!("Loaded saved crawl {}", req.id);
            show_loaded(&state, crawl, status, None);
            Json(serde_json::json!({ "loaded": true })).into_response()
        }
        Ok(Err(e)) => fail(StatusCode::NOT_FOUND, &format!("cannot load crawl: {e}")),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn api_crawls_delete(UrlPath(id): UrlPath<i64>) -> Response {
    match Store::open_default().and_then(|store| store.delete_crawl(id)) {
        Ok(()) => Json(serde_json::json!({ "deleted": true })).into_response(),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}

// ------------------------------------------------------------------ exports

/// What can be downloaded: the formats, every report with what this port does for it, and the
/// bulk export names.
async fn api_exports() -> Json<serde_json::Value> {
    let reports: Vec<serde_json::Value> = reports::available_reports()
        .into_iter()
        .map(|r| {
            let (coverage, note) = match r.coverage {
                Coverage::Table => ("table", ""),
                Coverage::Bulk => ("bulk", ""),
                Coverage::Overview => ("overview", ""),
                Coverage::Gated(reason) => ("unavailable", reason),
            };
            serde_json::json!({
                "key": r.key,
                "label": r.label,
                "coverage": coverage,
                "note": note,
            })
        })
        .collect();
    Json(serde_json::json!({
        "formats": FORMATS,
        "reports": reports,
        "bulk": exports::bulk_export_names(),
    }))
}

#[derive(serde::Deserialize)]
struct ExportQuery {
    tab: Option<String>,
    filter: Option<String>,
    name: Option<String>,
    format: Option<String>,
}

/// Run one of the engine's exporters into a scratch directory and hand the file back.
async fn download<F>(state: &Shared, format: Option<String>, export: F) -> Response
where
    F: FnOnce(&Crawl, &SpiderConfig, OutFormat, &Path) -> Result<PathBuf, String> + Send + 'static,
{
    let Some(l) = loaded(state) else {
        return no_crawl();
    };
    let format = format.unwrap_or_else(|| "csv".into());
    let Some(parsed) = FORMATS
        .contains(&format.as_str())
        .then(|| OutFormat::parse(&format))
        .flatten()
    else {
        return fail(
            StatusCode::BAD_REQUEST,
            &format!("format must be one of: {}", FORMATS.join(", ")),
        );
    };
    let written = tokio::task::spawn_blocking(move || {
        let dir = sfcore::tempdir::TempDir::new("gui-export");
        let path = export(&l.crawl, &l.cfg, parsed, dir.path())?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok::<_, String>((path, bytes))
    })
    .await;
    match written {
        Ok(Ok((path, bytes))) => attachment(&path, bytes),
        Ok(Err(e)) => fail(StatusCode::UNPROCESSABLE_ENTITY, &e),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

fn attachment(path: &Path, bytes: Vec<u8>) -> Response {
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "csv" => "text/csv; charset=utf-8",
        "json" => "application/json",
        "ndjson" => "application/x-ndjson",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xls" => "application/vnd.ms-excel",
        "html" => "text/html; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    };
    // The name goes into a quoted header value, so anything that could end the quote or the
    // header is replaced.
    let name: String = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    (
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        bytes,
    )
        .into_response()
}

async fn api_export_tab(State(state): State<Shared>, Query(q): Query<ExportQuery>) -> Response {
    let tab = q.tab.unwrap_or_else(|| "internal".into());
    let filter = q
        .filter
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "all".into());
    download(&state, q.format, move |crawl, cfg, format, dir| {
        exports::export_tab(crawl, cfg, &tab, &filter, format, dir)
    })
    .await
}

async fn api_export_bulk(State(state): State<Shared>, Query(q): Query<ExportQuery>) -> Response {
    let Some(name) = q.name else {
        return fail(StatusCode::BAD_REQUEST, "name is required");
    };
    download(&state, q.format, move |crawl, cfg, format, dir| {
        exports::run_bulk_export(crawl, cfg, &name, format, dir)
    })
    .await
}

async fn api_export_report(State(state): State<Shared>, Query(q): Query<ExportQuery>) -> Response {
    let Some(name) = q.name else {
        return fail(StatusCode::BAD_REQUEST, "name is required");
    };
    download(&state, q.format, move |crawl, cfg, format, dir| {
        reports::generate(crawl, cfg, &name, format, dir)
    })
    .await
}

/// The self-contained visual report, the same document `sf report` writes.
async fn api_report_html(State(state): State<Shared>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let html = tokio::task::spawn_blocking(move || {
        let brief = sfcore::brief::build(&l.crawl, &l.cfg);
        sfcore::dashboard::render_html(&l.crawl, &l.cfg, &brief.markdown)
    })
    .await;
    match html {
        Ok(html) => Html(html).into_response(),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// The agent brief: the crawl's findings as Markdown with a prompt to hand to a model.
async fn api_brief(State(state): State<Shared>) -> Response {
    let Some(l) = loaded(&state) else {
        return no_crawl();
    };
    let brief = tokio::task::spawn_blocking(move || sfcore::brief::build(&l.crawl, &l.cfg)).await;
    match brief {
        Ok(brief) => Json(serde_json::json!({ "markdown": brief.markdown })).into_response(),
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ------------------------------------------------------------------ helpers

/// Count how many pages carry each resolved filter key.
fn filter_counts(crawl: &Crawl) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for page in &crawl.pages {
        for key in &page.issues {
            // A tag is a row only in the tab that owns it, and only when that tab accepts the
            // page. `IMAGES_MISSING_ALT_TEXT` is written on the embedding HTML page as well as on
            // the image page, and `SECURITY_HTTP` on resources the Security tab never lists, so
            // counting raw tags read `2` against a one-row Images grid and `10` against seven.
            let Some(filter) = spec::filter(key) else {
                continue;
            };
            if !exports::tab_accepts(&filter.tab, page) {
                continue;
            }
            *counts.entry(key.clone()).or_insert(0) += 1;
        }
    }
    counts
}

fn fail(code: StatusCode, message: &str) -> Response {
    (code, Json(serde_json::json!({ "error": message }))).into_response()
}
