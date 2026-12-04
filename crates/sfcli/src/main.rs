//! `sf` — the command line interface. Flags mirror the SEO Spider CLI; subcommands add
//! the agent-facing flows (report, brief, query, spec, mcp) and the desktop interface.

mod gui;

use clap::{ArgAction, Parser, Subcommand};
use sfcore::{
    brief, config::SpiderConfig, crawl, dashboard, exports, model::Crawl, reports, spec, store,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(
    name = "sf",
    version,
    about = "SEO Spider — a Rust port of the Screaming Frog SEO Spider crawler",
    long_about = "Crawl a site, analyse every SEO element, export tabs, run reports and hand \
                  the results to an AI agent. Flags match the Screaming Frog CLI."
)]
struct Args {
    // ---- crawl mode ----
    #[arg(long, value_name = "url", help = "Start crawling the supplied URL")]
    crawl: Option<String>,
    #[arg(
        long = "crawl-list",
        value_name = "list file",
        help = "Crawl URLs from a list file"
    )]
    crawl_list: Option<String>,
    #[arg(
        long = "crawl-sitemap",
        value_name = "sitemap url",
        help = "Crawl URLs from a sitemap"
    )]
    crawl_sitemap: Option<String>,
    #[arg(long = "crawl-sitemap-list", value_name = "sitemap list file")]
    crawl_sitemap_list: Option<String>,
    #[arg(
        long = "crawl-google-sheet",
        value_name = "account sheet url",
        num_args = 2
    )]
    crawl_google_sheet: Vec<String>,
    #[arg(
        long = "crawl-comparison",
        value_name = "Database Id Database Id",
        num_args = 2
    )]
    crawl_comparison: Vec<String>,
    #[arg(long = "arg-file", value_name = "path to file")]
    arg_file: Option<PathBuf>,
    #[arg(long = "task-name", value_name = "task name")]
    task_name: Option<String>,
    #[arg(long = "project-name", value_name = "project name")]
    project_name: Option<String>,
    #[arg(long = "google-drive-account", value_name = "account")]
    google_drive_account: Option<String>,
    #[arg(long = "append-output")]
    append_output: bool,
    #[arg(long = "complete-post-crawl-actions")]
    complete_post_crawl_actions: bool,
    #[arg(long = "use-previous-args")]
    use_previous_args: bool,
    #[arg(long = "email-on-complete", value_name = "email addresses")]
    email_on_complete: Option<String>,
    #[arg(long = "email-attachments", value_name = "spreadsheets")]
    email_attachments: Option<String>,
    #[arg(long = "save-logs")]
    save_logs: bool,
    #[arg(long = "use-google-analytics")]
    use_ga_deprecated: bool,
    #[arg(long, value_name = "config", help = "JSON config file")]
    config: Option<PathBuf>,
    #[arg(long = "auth-config", value_name = "auth-config")]
    auth_config: Option<PathBuf>,
    #[arg(long, value_name = "urls", action = ArgAction::Append, help = "Extra start URL (repeatable)")]
    url: Vec<String>,

    // ---- output ----
    #[arg(long = "output-folder", value_name = "output")]
    output_folder: Option<PathBuf>,
    #[arg(
        long = "export-format",
        value_name = "csv|xlsx|json|ndjson|html|gsheet"
    )]
    export_format: Option<String>,
    #[arg(long, help = "Overwrite files in the output folder")]
    overwrite: bool,
    #[arg(long = "timestamped-output")]
    timestamped: bool,
    #[arg(long = "filename-pattern", value_name = "pattern")]
    filename_pattern: Option<String>,
    #[arg(long = "save-crawl")]
    save_crawl: bool,
    #[arg(long = "export-tabs", value_name = "tab:filter[,tab:filter]")]
    export_tabs: Option<String>,
    #[arg(long = "bulk-export", value_name = "export[,export]")]
    bulk_export: Option<String>,
    #[arg(long = "save-report", value_name = "report[,report]")]
    save_report: Option<String>,
    #[arg(long = "create-sitemap")]
    create_sitemap: bool,
    #[arg(long = "create-images-sitemap")]
    create_images_sitemap: bool,
    #[arg(long = "export-custom-summary", value_name = "column[,column]")]
    export_custom_summary: Option<String>,
    #[arg(long = "skip-empty")]
    skip_empty: bool,
    #[arg(long = "consolidate-spreadsheets")]
    consolidate: bool,
    #[arg(long, help = "Print the crawl summary as JSON")]
    json: bool,
    #[arg(long, help = "Quiet progress output")]
    quiet: bool,

    // ---- crawl behaviour ----
    #[arg(
        long = "headless",
        help = "Run in silent mode without a user interface"
    )]
    headless: bool,
    #[arg(long = "render", help = "JavaScript rendering (headless Chrome)")]
    render: bool,
    #[arg(long = "limit", value_name = "n", help = "Limit crawl total")]
    limit: Option<u32>,
    #[arg(long = "depth", value_name = "n", help = "Limit crawl depth")]
    depth: Option<u32>,
    #[arg(long = "threads", value_name = "n")]
    threads: Option<u32>,
    #[arg(long = "user-agent", value_name = "ua")]
    user_agent: Option<String>,
    #[arg(long = "include", value_name = "regex", action = ArgAction::Append)]
    include: Vec<String>,
    #[arg(long = "exclude", value_name = "regex", action = ArgAction::Append)]
    exclude_url: Vec<String>,
    #[arg(long = "segment", value_name = "name=query", action = ArgAction::Append)]
    segment: Vec<String>,
    #[arg(long = "respect-noindex")]
    respect_noindex: bool,
    #[arg(long = "respect-canonicals")]
    respect_canonicals: bool,
    #[arg(long = "ignore-robots")]
    ignore_robots: bool,
    #[arg(long = "near-duplicates")]
    near_duplicates: bool,
    #[arg(long = "readability")]
    readability: bool,
    #[arg(
        long = "spelling",
        help = "Enable spelling & grammar checks (requires a dictionary tool)"
    )]
    spelling: bool,
    #[arg(
        long = "extract-accessibility",
        help = "Run axe-core accessibility tests in headless Chrome"
    )]
    extract_accessibility: bool,
    #[arg(
        long = "no-axe",
        help = "Keep --extract-accessibility's static checks but skip axe-core"
    )]
    no_axe: bool,

    // ---- APIs ----
    #[arg(long = "use-pagespeed")]
    use_pagespeed: bool,
    #[arg(long = "psi-key", value_name = "key")]
    psi_key: Option<String>,
    #[arg(long = "psi-strategy", value_name = "mobile|desktop")]
    psi_strategy: Option<String>,
    #[arg(long = "use-google-search-console")]
    use_gsc: bool,
    #[arg(long = "use-google-analytics-4")]
    use_ga4: bool,
    #[arg(long = "use-ahrefs")]
    use_ahrefs: bool,
    #[arg(long = "use-mozscape")]
    use_moz: bool,
    #[arg(long = "use-majestic")]
    use_majestic: bool,
    #[arg(long = "use-openai")]
    use_openai: bool,
    #[arg(long = "use-gemini")]
    use_gemini: bool,
    #[arg(long = "use-anthropic")]
    use_anthropic: bool,
    #[arg(long = "use-ollama")]
    use_ollama: bool,
    #[arg(long = "ai-prompt", value_name = "prompt")]
    ai_prompt: Option<String>,
    #[arg(long = "ai-target", value_name = "TARGET")]
    ai_target: Option<String>,
    #[arg(
        long = "embeddings",
        help = "Embed pages and compute semantic similarity"
    )]
    embeddings: bool,
    #[arg(long = "semantic-search", value_name = "query")]
    semantic_search: Option<String>,

    // ---- stored crawls ----
    #[arg(long = "load-crawl", value_name = "crawl file | Database Id")]
    load_crawl: Option<String>,
    #[arg(long = "resume-crawl", value_name = "crawl file | Database Id")]
    resume_crawl: Option<String>,
    #[arg(long = "list-crawls")]
    list_crawls: bool,
    #[arg(long = "pause-crawl", value_name = "Database Id")]
    pause_crawl: Option<i64>,
    #[arg(long = "project-crawl-comparison", value_name = "project name")]
    project_crawl_comparison: Option<String>,
    #[arg(long = "delete-crawl", value_name = "Database Id")]
    delete_crawl: Option<i64>,
    #[arg(long = "rename-crawl", value_name = "Id name", num_args = 2)]
    rename_crawl: Vec<String>,
    #[arg(long = "move-crawl", value_name = "Id project", num_args = 2)]
    move_crawl: Vec<String>,
    #[arg(long = "create-project", value_name = "project")]
    create_project: Option<String>,
    #[arg(long = "rename-project", value_name = "old new", num_args = 2)]
    rename_project: Vec<String>,
    #[arg(long = "delete-project", value_name = "project")]
    delete_project: Option<String>,

    // ---- MCP ----
    #[arg(long = "mcp-stdio-server")]
    mcp_stdio: bool,
    #[arg(long = "mcp-streamable-http-server")]
    mcp_http: bool,
    #[arg(long = "port", value_name = "port", default_value = "11435")]
    port: u16,
    #[arg(long = "allowed-directory", value_name = "dir")]
    allowed_directory: Option<PathBuf>,

    // ---- reports / brief ----
    #[arg(long = "report", value_name = "crawl path | Id")]
    report: Option<String>,
    #[arg(long = "report-format", value_name = "html|json|csv")]
    report_format: Option<String>,
    #[arg(long = "brief", value_name = "crawl path | Id")]
    brief: Option<String>,
    #[arg(long = "out", value_name = "file")]
    out: Option<PathBuf>,

    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Crawl a site (flags are the same as the top-level form)
    Crawl {
        url: String,
        #[arg(long)]
        max_urls: Option<u32>,
        #[arg(long)]
        render: bool,
    },
    /// Generate a report from a saved crawl
    Report {
        crawl: String,
        #[arg(long, default_value = "html")]
        format: String,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, default_value = "crawloverview")]
        name: String,
    },
    /// Build the AI brief for a saved crawl
    Brief {
        crawl: String,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// List the tabs, filters, issues, reports and CLI options in the spec
    Spec {
        /// summary | tabs | filters | issues | reports | mcp | cli | columns
        #[arg(default_value = "summary")]
        what: String,
        #[arg(long)]
        tab: Option<String>,
    },
    /// Query a saved crawl with a segment expression
    Query {
        crawl: String,
        #[arg(long)]
        where_clause: String,
        #[arg(long, default_value = "10")]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// URL detail for one URL in a saved crawl
    Url {
        crawl: String,
        url: String,
        #[arg(long)]
        json: bool,
    },
    /// Run the MCP server
    Mcp {
        #[arg(long, default_value = "stdio")]
        transport: String,
        #[arg(long, default_value = "11435")]
        port: u16,
        #[arg(long)]
        allowed_directory: Option<PathBuf>,
    },
    /// List or test API connections
    Api {
        #[arg(long)]
        list: bool,
    },
    /// Render a URL with headless Chrome and print the rendered HTML
    Render {
        url: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Print every bulk export name
    BulkExports,
    /// Open the desktop interface (a local window over the crawl engine)
    Gui {
        #[arg(long, default_value = "8053")]
        port: u16,
    },
    /// Serve the desktop interface without opening a browser
    Ui {
        /// The address to listen on. The interface has no login, so anything other than the
        /// loopback address hands the crawler to whoever can reach this machine.
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value = "8053")]
        port: u16,
    },
}

fn expand_arg_file(argv: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    let mut injected = false;
    while i < argv.len() {
        let a = &argv[i];
        out.push(a.clone());
        if a == "--arg-file" && i + 1 < argv.len() && !injected {
            let path = &argv[i + 1];
            out.push(path.clone());
            if let Ok(text) = std::fs::read_to_string(path) {
                for line in text.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    for token in line.split_whitespace() {
                        out.push(token.to_string());
                    }
                }
            }
            injected = true;
            i += 2;
            continue;
        }
        i += 1;
    }
    out
}

/// Open a URL in the user's default browser. Best effort: a failure is not fatal, the
/// printed URL still works.
async fn bind_ui(host: &str, port: u16) -> Result<tokio::net::TcpListener, String> {
    tokio::net::TcpListener::bind((host, port))
        .await
        .map_err(|e| format!("cannot bind {host}:{port}: {e}"))
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let cmd = ("open", vec![url]);
    #[cfg(target_os = "windows")]
    let cmd = ("cmd", vec!["/C", "start", "", url]);
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = ("xdg-open", vec![url]);
    let _ = std::process::Command::new(cmd.0)
        .args(cmd.1)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[tokio::main]
async fn main() {
    let mut args = Args::parse_from(expand_arg_file(std::env::args().collect()));
    // `cli.headless`: "Run in silent mode without a user interface". There is no window to hide
    // here, so the silent half of that contract is what the flag means.
    args.quiet |= args.headless;
    if let Err(e) = run(args).await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn load_config_file(path: &PathBuf) -> Result<SpiderConfig, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file(&path.display().to_string(), &value)?;
    Ok(cfg)
}

fn build_config(args: &Args) -> Result<SpiderConfig, String> {
    let mut cfg = match &args.config {
        Some(path) => load_config_file(path)?,
        None => SpiderConfig::default(),
    };
    if let Some(auth) = &args.auth_config {
        let text = std::fs::read_to_string(auth).map_err(|e| e.to_string())?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        cfg.merge_json(&value)?;
    }
    if let Some(u) = &args.crawl {
        cfg.start_urls = vec![u.clone()];
    }
    for u in &args.url {
        if !cfg.start_urls.contains(u) {
            cfg.start_urls.push(u.clone());
        }
    }
    if let Some(list) = &args.crawl_list {
        cfg.list_mode_file = list.clone();
    }
    if let Some(sm) = &args.crawl_sitemap {
        cfg.sitemap_urls.push(sm.clone());
        cfg.start_urls.push(sm.clone());
    }
    if let Some(list) = &args.crawl_sitemap_list {
        let text = std::fs::read_to_string(list).map_err(|e| e.to_string())?;
        for line in text.lines() {
            let line = line.trim();
            if !line.is_empty() {
                cfg.sitemap_urls.push(line.to_string());
            }
        }
        if let Some(first) = cfg.sitemap_urls.first() {
            cfg.start_urls.push(first.clone());
        }
    }
    if let Some(out) = &args.output_folder {
        cfg.output_folder = out.clone();
    }
    if let Some(name) = &args.task_name {
        cfg.task_name = name.clone();
    }
    if let Some(name) = &args.project_name {
        cfg.project_name = name.clone();
    }
    if args.append_output && cfg.export_format != "gsheet" {
        return Err("--append-output can only be used with the 'gsheet' export format".into());
    }
    if let Some(f) = &args.export_format {
        if exports::OutFormat::parse(f).is_none() {
            return Err(format!(
                "--export-format needs one of: csv, xlsx, json, ndjson, html, gsheet (got '{f}')"
            ));
        }
        cfg.export_format = f.clone();
    }
    if args.overwrite {
        cfg.overwrite_output = true;
    }
    if args.timestamped {
        cfg.timestamped_output = true;
    }
    if let Some(p) = &args.filename_pattern {
        cfg.filename_pattern = p.clone();
    }
    if args.save_crawl {
        cfg.save_crawl = true;
    }
    if let Some(t) = &args.export_tabs {
        cfg.export_tabs = t.split(',').map(|s| s.trim().to_string()).collect();
    }
    if let Some(t) = &args.bulk_export {
        cfg.bulk_exports = t.split(',').map(|s| s.trim().to_string()).collect();
    }
    if let Some(t) = &args.save_report {
        cfg.save_reports = t.split(',').map(|s| s.trim().to_string()).collect();
    }
    if args.create_sitemap {
        cfg.create_sitemap = true;
    }
    if args.create_images_sitemap {
        cfg.create_images_sitemap = true;
    }
    if args.render {
        cfg.crawler_mode = sfcore::config::CrawlerMode::Render;
    }
    if let Some(n) = args.limit {
        cfg.limit_crawl_total = true;
        cfg.crawl_total_limit = n;
    }
    if let Some(n) = args.depth {
        cfg.limit_search_depth = true;
        cfg.search_depth_limit = n;
    }
    if let Some(n) = args.threads {
        cfg.threads = n.max(1);
    }
    if let Some(ua) = &args.user_agent {
        cfg.user_agent = ua.clone();
    }
    if !args.include.is_empty() {
        cfg.include_urls = args.include.clone();
    }
    if !args.exclude_url.is_empty() {
        cfg.exclude_urls = args.exclude_url.clone();
    }
    if args.respect_noindex {
        cfg.respect_noindex = true;
    }
    if args.respect_canonicals {
        cfg.respect_canonicals = true;
    }
    if args.ignore_robots {
        cfg.robots_txt_mode = sfcore::config::RobotsTxtMode::Ignore;
    }
    if args.near_duplicates {
        cfg.enable_near_duplicates = true;
    }
    if args.readability {
        cfg.extract_readability = true;
    }
    if args.spelling {
        cfg.spelling_and_grammar_mode = sfcore::config::SpellingGrammarMode::Auto;
    }
    if args.extract_accessibility {
        cfg.extract_accessibility = true;
    }
    if args.use_pagespeed || args.psi_key.is_some() {
        cfg.pagespeed.enabled = true;
        if let Some(k) = &args.psi_key {
            cfg.pagespeed.api_key = k.clone();
        }
    }
    if let Some(s) = &args.psi_strategy {
        cfg.pagespeed.strategy = s.clone();
    }
    if args.use_gsc {
        cfg.google_search_console.enabled = true;
    }
    if args.use_ga4 {
        cfg.google_analytics_4.enabled = true;
    }
    if args.use_ahrefs {
        cfg.ahrefs.enabled = true;
    }
    if args.use_moz {
        cfg.moz.enabled = true;
    }
    if args.use_majestic {
        cfg.majestic.enabled = true;
    }
    if args.use_openai {
        cfg.openai.enabled = true;
    }
    if args.use_gemini {
        cfg.gemini.enabled = true;
    }
    if args.use_anthropic {
        cfg.anthropic.enabled = true;
    }
    if args.use_ollama {
        cfg.ollama.enabled = true;
    }
    if args.use_openai {
        cfg.ai.provider = "openai".into();
    } else if args.use_gemini {
        cfg.ai.provider = "gemini".into();
    } else if args.use_anthropic {
        cfg.ai.provider = "anthropic".into();
    } else if args.use_ollama {
        cfg.ai.provider = "ollama".into();
    }
    if let Some(p) = &args.ai_prompt {
        cfg.ai.enabled = true;
        cfg.ai.prompt = p.clone();
    }
    if let Some(t) = &args.ai_target {
        cfg.ai.prompt_target = t.clone();
    }
    if args.embeddings {
        cfg.ai.embeddings_enabled = true;
    }
    Ok(cfg)
}

async fn run(args: Args) -> Result<(), String> {
    if let Some(cmd) = &args.cmd {
        return run_cmd(cmd, &args).await;
    }
    if args.list_crawls {
        let store = store::Store::open_default()?;
        let crawls = store.list_crawls(50)?;
        println!(
            "{:<6} {:<28} {:<18} {:<8} {:>8} {:>7}",
            "ID", "NAME", "START URL", "MODE", "URLS", "ISSUES"
        );
        for c in crawls {
            println!(
                "{:<6} {:<28} {:<18} {:<8} {:>8} {:>7}",
                c.id,
                truncate(&c.name, 28),
                truncate(&url_host(&c.start_url), 18),
                c.mode,
                c.urls,
                c.issues
            );
        }
        return Ok(());
    }
    if let Some(id) = args.pause_crawl {
        let store = store::Store::open_default()?;
        let crawls = store.list_crawls(1000)?;
        if !crawls.iter().any(|c| c.id == id) {
            return Err(format!("No crawl found with Database Id '{id}'"));
        }
        return Err(format!(
            "The crawl with Database Id '{id}' is not running in another instance, so there is nothing to pause"
        ));
    }
    if let Some(project) = &args.project_crawl_comparison {
        let store = store::Store::open_default()?;
        let crawls: Vec<store::StoredCrawl> = store
            .list_crawls(1000)?
            .into_iter()
            .filter(|c| &c.project == project)
            .collect();
        if crawls.len() < 2 {
            return Err(format!(
                "project '{project}' needs at least two crawls to compare"
            ));
        }
        let current = store.load_crawl_data(crawls[0].id)?;
        let previous = store.load_crawl_data(crawls[1].id)?;
        let diff = sfcore::diff::compare(&previous, &current);
        let out_dir = args
            .output_folder
            .clone()
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let (columns, rows) = diff.rows();
        let path = out_dir.join("project_crawl_comparison.csv");
        exports::write_rows(&path, &columns, &rows, exports::OutFormat::Csv)?;
        // Same report as `--crawl-comparison`, so a project comparison is not CSV-only.
        let report = sfcore::reports::crawl_diff(&previous, &current, &out_dir)?;
        println!(
            "{} -> {} and {}",
            sfcore::diff::summary_text(&diff),
            path.display(),
            report.display()
        );
        return Ok(());
    }
    if let Some(id) = args.delete_crawl {
        let store = store::Store::open_default()?;
        store.delete_crawl(id)?;
        println!("Deleted crawl {id}");
        return Ok(());
    }
    if args.rename_crawl.len() == 2 {
        let id: i64 = args.rename_crawl[0]
            .parse()
            .map_err(|_| "invalid Database Id")?;
        let store = store::Store::open_default()?;
        store.rename_crawl(id, &args.rename_crawl[1])?;
        println!("Renamed crawl {id}");
        return Ok(());
    }
    if args.move_crawl.len() == 2 {
        let id: i64 = args.move_crawl[0]
            .parse()
            .map_err(|_| "invalid Database Id")?;
        let store = store::Store::open_default()?;
        store.create_project(&args.move_crawl[1])?;
        store.move_crawl(id, &args.move_crawl[1])?;
        println!("Moved crawl {id}");
        return Ok(());
    }
    if let Some(p) = &args.create_project {
        let store = store::Store::open_default()?;
        store.create_project(p)?;
        println!("Created project '{p}'");
        return Ok(());
    }
    if args.rename_project.len() == 2 {
        let store = store::Store::open_default()?;
        store.rename_project(&args.rename_project[0], &args.rename_project[1])?;
        println!("Renamed project");
        return Ok(());
    }
    if let Some(p) = &args.delete_project {
        let store = store::Store::open_default()?;
        store.delete_project(p)?;
        println!("Deleted project '{p}'");
        return Ok(());
    }
    if args.crawl_comparison.len() == 2 {
        let store = store::Store::open_default()?;
        let a: i64 = args.crawl_comparison[0]
            .parse()
            .map_err(|_| "invalid Database Id")?;
        let b: i64 = args.crawl_comparison[1]
            .parse()
            .map_err(|_| "invalid Database Id")?;
        let left = store.load_crawl_data(a)?;
        let right = store.load_crawl_data(b)?;
        let diff = sfcore::diff::compare(&left, &right);
        let out_dir = args
            .output_folder
            .clone()
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let (columns, rows) = diff.rows();
        let path = out_dir.join("crawl_comparison.csv");
        exports::write_rows(&path, &columns, &rows, exports::OutFormat::Csv)?;
        // The comparison also has a report of its own; producing only the CSV left
        // `crawldiffoverview` as the one report that could never be generated.
        let report = sfcore::reports::crawl_diff(&left, &right, &out_dir)?;
        println!(
            "{} -> {} and {}",
            sfcore::diff::summary_text(&diff),
            path.display(),
            report.display()
        );
        return Ok(());
    }
    if !args.crawl_google_sheet.is_empty() {
        return Err(
            "--crawl-google-sheet needs an authorised Google Drive account; \
use --crawl-list with a CSV export of the sheet instead"
                .into(),
        );
    }
    if args.use_ga_deprecated {
        eprintln!("warning: --use-google-analytics (Universal Analytics) is deprecated and ignored; use --use-google-analytics-4");
    }
    if args.complete_post_crawl_actions {
        eprintln!("note: --complete-post-crawl-actions has no effect without a paused crawl");
    }
    if args.use_previous_args {
        eprintln!(
            "note: --use-previous-args is accepted; resume always reuses the saved configuration"
        );
    }
    if args.mcp_stdio || args.mcp_http {
        let transport = if args.mcp_http { "http" } else { "stdio" };
        return run_mcp(transport, args.port, args.allowed_directory.clone());
    }
    if let Some(path) = &args.brief {
        let crawl = store::resolve_crawl(path)?;
        let cfg = build_config(&args)?;
        let b = brief::build(&crawl, &cfg);
        write_or_print(
            args.out.clone(),
            if args.json {
                b.json.to_string()
            } else {
                b.markdown.clone()
            },
        )?;
        return Ok(());
    }
    if let Some(path) = &args.report {
        let crawl = store::resolve_crawl(path)?;
        let cfg = build_config(&args)?;
        let format = exports::OutFormat::parse(args.report_format.as_deref().unwrap_or("html"))
            .ok_or("invalid --report-format")?;
        let out_dir = args
            .out
            .clone()
            .or_else(|| args.output_folder.clone())
            .unwrap_or_else(|| PathBuf::from("."));
        let out_dir = if out_dir.extension().is_some() {
            out_dir
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            out_dir
        };
        let path = reports::generate(&crawl, &cfg, "crawloverview", format, &out_dir)?;
        println!("{}", path.display());
        return Ok(());
    }
    if let Some(q) = &args.semantic_search {
        let path = args
            .load_crawl
            .clone()
            .ok_or("--semantic-search needs --load-crawl")?;
        let mut crawl = store::resolve_crawl(&path)?;
        let cfg = build_config(&args)?;
        sfcore::ai::embed_crawl(&mut crawl, &cfg, None).await?;
        let results = sfcore::ai::semantic_search(&crawl, &cfg, q, 10).await?;
        for (url, score) in results {
            println!("{:.3}\t{url}", score);
        }
        return Ok(());
    }

    // ---------- a real crawl ----------
    let mode = if args.crawl_list.is_some() {
        crawl::CrawlMode::List
    } else if args.crawl_sitemap.is_some() || args.crawl_sitemap_list.is_some() {
        crawl::CrawlMode::Sitemap
    } else {
        crawl::CrawlMode::Spider
    };
    let mut cfg = build_config(&args)?;
    if cfg.start_urls.is_empty() && cfg.list_mode_file.is_empty() {
        return Err("please supply a URL (--crawl <url>), a list (--crawl-list) or a sitemap (--crawl-sitemap)".into());
    }
    sfcore::spelling::validate_configuration(&cfg)?;
    if args.load_crawl.is_some() || args.resume_crawl.is_some() {
        let path = args
            .load_crawl
            .clone()
            .or_else(|| args.resume_crawl.clone())
            .unwrap();
        let mut existing = store::resolve_crawl(&path)?;
        if args.resume_crawl.is_some() {
            println!(
                "Resuming crawl {} ({} URLs already crawled)",
                existing.meta.name, existing.meta.urls_crawled
            );
            cfg.start_urls = existing.meta.start_urls.clone();
        }
        let progress = if args.quiet {
            None
        } else {
            Some(progress_printer())
        };
        let mut fresh = crawl::run(cfg.clone(), mode, progress).await;
        if args.resume_crawl.is_some() {
            merge_crawl(&mut existing, &mut fresh);
        }
        return finish(&args, &cfg, fresh, mode).await;
    }
    let progress = if args.quiet {
        None
    } else {
        Some(progress_printer())
    };
    let crawl = crawl::run(cfg.clone(), mode, progress).await;
    finish(&args, &cfg, crawl, mode).await
}

fn merge_crawl(existing: &mut Crawl, fresh: &mut Crawl) {
    let known: std::collections::HashSet<String> =
        existing.pages.iter().map(|p| p.address.clone()).collect();
    for page in fresh.pages.drain(..) {
        if !known.contains(&page.address) {
            existing.pages.push(page);
        }
    }
    existing.links.append(&mut fresh.links);
    existing.meta.finished_at = fresh.meta.finished_at.clone();
    existing.meta.urls_encountered = existing.pages.len() as u32;
}

fn progress_printer() -> Arc<dyn Fn(&crawl::Progress) + Send + Sync> {
    Arc::new(|p: &crawl::Progress| {
        if p.running {
            eprint!(
                "\r\u{1b}[2K  {:<12} {:>6} done  {:>6} queued  {:>4} in flight  {:<60}",
                p.phase,
                p.done,
                p.queued,
                p.in_flight,
                truncate(&p.current, 60)
            );
        } else {
            eprintln!("\r\u{1b}[2K  {} complete", p.phase);
        }
    })
}

async fn finish(
    args: &Args,
    cfg: &SpiderConfig,
    crawl: Crawl,
    mode: crawl::CrawlMode,
) -> Result<(), String> {
    let mut crawl = crawl;
    if cfg.spelling_and_grammar_active() {
        if let Some(err) = crawl.language_check_failure() {
            return Err(format!("spelling/grammar check failed: {err}"));
        }
    }
    // post-crawl API work
    if cfg.pagespeed.enabled || args.use_pagespeed {
        match sfcore::psi::analyze_crawl(&mut crawl, cfg, None).await {
            Ok(n) => {
                if !args.quiet {
                    eprintln!("PageSpeed: {} URLs analysed", n);
                }
            }
            Err(e) => eprintln!("PageSpeed skipped: {e}"),
        }
    }
    if cfg.google_search_console.enabled {
        match sfcore::apis::enrich_gsc(&mut crawl, cfg).await {
            Ok(n) => eprintln!("Search Console: {n} URLs enriched"),
            Err(e) => eprintln!("Search Console skipped: {e}"),
        }
    }
    if cfg.google_analytics_4.enabled {
        match sfcore::apis::enrich_ga4(&mut crawl, cfg).await {
            Ok(n) => eprintln!("GA4: {n} URLs enriched"),
            Err(e) => eprintln!("GA4 skipped: {e}"),
        }
    }
    if cfg.extract_accessibility && !args.no_axe {
        match sfcore::accessibility::analyze_crawl(&mut crawl, None).await {
            Ok(n) => eprintln!("Accessibility: {n} pages analysed with axe-core"),
            Err(e) => eprintln!("Accessibility skipped: {e}"),
        }
    }
    if cfg.ai.enabled && !cfg.ai.prompt.is_empty() {
        match sfcore::ai::analyze_crawl(&mut crawl, cfg, None, None, None).await {
            Ok(n) => eprintln!("AI: {n} prompts completed"),
            Err(e) => eprintln!("AI skipped: {e}"),
        }
    }
    if cfg.ai.embeddings_enabled {
        match sfcore::ai::embed_crawl(&mut crawl, cfg, None).await {
            Ok(n) => eprintln!("Embeddings: {n} pages"),
            Err(e) => eprintln!("Embeddings skipped: {e}"),
        }
    }
    for seg in &args.segment {
        if let Some((name, query)) = seg.split_once('=') {
            match sfcore::segments::apply(&mut crawl, name, query) {
                Ok(n) => eprintln!("Segment '{name}': {n} URLs"),
                Err(e) => eprintln!("Segment '{name}' failed: {e}"),
            }
        }
    }
    // A second pass over the enriched crawl, for the connector data a fetch could not know.
    // It honours `autoAnalyse` like the pass inside the crawl: running it unconditionally made
    // the setting meaningless for every CLI crawl.
    let mut base_cfg = cfg.clone();
    base_cfg.issue_overrides = cfg.issue_overrides.clone();
    if base_cfg.crawl_analysis {
        sfcore::issues::analyze(&mut crawl, &base_cfg);
    } else {
        sfcore::issues::analyze_pages_only(&mut crawl, &base_cfg);
    }

    let out_dir = cfg.output_dir(&crawl.meta.name);
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    // save crawl
    if cfg.save_crawl || cfg.storage_mode == sfcore::config::StorageMode::Database {
        let file = out_dir.join("crawl.json.gz");
        store::save_crawl_file(&crawl, &file)?;
        let mut db = store::Store::open_for_config(cfg)?;
        let id = db.save_crawl(&crawl, None)?;
        crawl.meta.id = id;
        if !args.quiet {
            eprintln!("Saved crawl to {} (Database Id {})", file.display(), id);
        }
    }

    // exports
    let format = exports::OutFormat::parse(&cfg.export_format).unwrap_or(exports::OutFormat::Csv);
    for spec in &cfg.export_tabs {
        let (tab, filter) = spec
            .split_once(':')
            .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
            .unwrap_or_else(|| (spec.trim().to_string(), "All".to_string()));
        match exports::export_tab(&crawl, cfg, &tab, &filter, format, &out_dir) {
            Ok(path) => {
                // `--skip-empty`: an export with no rows is deleted rather than left as a
                // header-only file. The flag was accepted and never read, so it did nothing.
                if args.skip_empty {
                    let rows = std::fs::read_to_string(&path)
                        .map(|t| t.lines().count().saturating_sub(1))
                        .unwrap_or(0);
                    if rows == 0 {
                        let _ = std::fs::remove_file(&path);
                        if !args.quiet {
                            println!("skipped {} (no rows)", path.display());
                        }
                        continue;
                    }
                }
                if !args.quiet {
                    println!("exported {}", path.display());
                }
            }
            Err(e) => eprintln!("export '{spec}' failed: {e}"),
        }
    }
    for name in &cfg.bulk_exports {
        match exports::run_bulk_export(&crawl, cfg, name, format, &out_dir) {
            Ok(path) => {
                if !args.quiet {
                    println!("exported {}", path.display());
                }
            }
            Err(e) => eprintln!("bulk export '{name}' failed: {e}"),
        }
    }
    for name in &cfg.save_reports {
        match reports::generate(&crawl, cfg, name, format, &out_dir) {
            Ok(path) => {
                if !args.quiet {
                    println!("report {}", path.display());
                }
            }
            Err(e) => eprintln!("report '{name}' failed: {e}"),
        }
    }
    if cfg.create_sitemap {
        match exports::create_sitemap(&crawl, cfg, &out_dir, false) {
            Ok(p) => println!("sitemap {}", p.display()),
            Err(e) => eprintln!("sitemap failed: {e}"),
        }
    }
    if cfg.create_images_sitemap {
        match exports::create_sitemap(&crawl, cfg, &out_dir, true) {
            Ok(p) => println!("images sitemap {}", p.display()),
            Err(e) => eprintln!("images sitemap failed: {e}"),
        }
    }
    if let Some(cols) = &args.export_custom_summary {
        let columns: Vec<String> = cols.split(',').map(|s| s.trim().to_string()).collect();
        match exports::export_custom_summary(&crawl, cfg, &columns, format, &out_dir) {
            Ok(p) => println!("custom summary {}", p.display()),
            Err(e) => eprintln!("custom summary failed: {e}"),
        }
    }
    if cfg.export_format.eq_ignore_ascii_case("gsheet") {
        if sfcore::sheets::configured(cfg) {
            let sheets =
                sfcore::sheets::sheets_for(&crawl, cfg, &cfg.export_tabs, &cfg.bulk_exports);
            if sheets.is_empty() {
                eprintln!("gsheet: nothing to upload (use --export-tabs or --bulk-export)");
            } else {
                match sfcore::sheets::upload_sheets(
                    cfg,
                    &sheets,
                    args.consolidate,
                    args.append_output,
                )
                .await
                {
                    Ok(url) => println!("google sheet {url}"),
                    Err(e) => eprintln!("gsheet failed: {e}"),
                }
            }
        } else {
            eprintln!(
                "gsheet: Google Sheets is not connected; wrote CSV files instead ({} files)",
                cfg.export_tabs.len() + cfg.bulk_exports.len()
            );
        }
    }
    if let Some(account) = &args.google_drive_account {
        if sfcore::sheets::configured(cfg) {
            let folder = if cfg.project_name.is_empty() {
                String::new()
            } else {
                sfcore::sheets::create_folder(cfg, &cfg.project_name)
                    .await
                    .unwrap_or_default()
            };
            let mut uploaded = 0;
            if let Ok(entries) = std::fs::read_dir(&out_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        match sfcore::sheets::upload_drive(cfg, &path, &folder).await {
                            Ok(url) => {
                                uploaded += 1;
                                if !args.quiet {
                                    println!("drive {url}");
                                }
                            }
                            Err(e) => {
                                eprintln!("drive upload failed for {}: {e}", path.display());
                                break;
                            }
                        }
                    }
                }
            }
            eprintln!("drive: {uploaded} files uploaded for account {account}");
        } else {
            eprintln!("drive: Google Drive is not connected; set GDRIVE_ACCESS_TOKEN");
        }
    }

    // always write the brief and the visual report unless quiet+no output folder
    let b = brief::build(&crawl, cfg);
    let brief_path = out_dir.join("brief.md");
    std::fs::write(&brief_path, &b.markdown).map_err(|e| e.to_string())?;
    let dash = dashboard::render_html(&crawl, cfg, &b.markdown);
    let dash_path = out_dir.join("report.html");
    std::fs::write(&dash_path, dash).map_err(|e| e.to_string())?;

    if args.save_logs {
        let mut log = String::new();
        log.push_str(&format!(
            "SEO Spider Rust port {}\n",
            sfcore::config::VERSION
        ));
        log.push_str(&format!("crawl: {}\n", out_dir.display()));
        log.push_str(&format!(
            "config: {}\n",
            serde_json::to_string_pretty(cfg).unwrap_or_default()
        ));
        log.push_str(&format!(
            "issues: {}\n",
            serde_json::to_string(&crawl.issue_counts_for(cfg)).unwrap_or_default()
        ));
        log.push_str(&format!("errors: {:?}\n", crawl.errors));
        let path = out_dir.join("sf-logs.txt");
        std::fs::write(&path, log).map_err(|e| e.to_string())?;
        println!("logs {}", path.display());
    }
    if let Some(emails) = &args.email_on_complete {
        let subject = format!("SEO Spider crawl complete: {}", crawl.meta.name);
        let body = format!(
            "{}\n\n{} URLs, {} indexable, {} issue types.\nOutput: {}",
            crawl.meta.name,
            crawl.meta.urls_encountered,
            crawl.meta.indexable_urls,
            crawl.issue_counts_for(cfg).len(),
            out_dir.display()
        );
        match send_mail(
            emails,
            &subject,
            &body,
            args.email_attachments.as_deref(),
            &out_dir,
        ) {
            Ok(how) => eprintln!("email: {how}"),
            Err(e) => eprintln!("email failed: {e}"),
        }
    }
    for err in &crawl.errors {
        eprintln!("crawl error: {err}");
    }
    // console report
    if args.json {
        let value = serde_json::json!({
            "meta": crawl.meta,
            "issues": crawl.issue_counts_for(cfg),
            "errors": crawl.errors,
            "exports": out_dir.display().to_string(),
            "brief": b.markdown,
            "report": dash_path.display().to_string(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        );
    } else {
        print_summary(&crawl, cfg, &out_dir, mode, &dash_path);
    }
    Ok(())
}

fn print_summary(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    out_dir: &std::path::Path,
    mode: crawl::CrawlMode,
    report: &std::path::Path,
) {
    let m = &crawl.meta;
    let counts = crawl.issue_counts_for(cfg);
    println!();
    println!(
        "  \u{1b}[1mSEO Spider crawl complete\u{1b}[0m  ({})",
        mode.label()
    );
    println!("  ─────────────────────────────────────────────────────────────");
    println!("  URLs encountered   {:>8}", m.urls_encountered);
    println!(
        "  Internal / external {:>7} / {}",
        m.internal_urls, m.external_urls
    );
    println!("  Indexable          {:>8}", m.indexable_urls);
    println!("  Non-indexable      {:>8}", m.non_indexable_urls);
    println!("  Issue types        {:>8}", counts.len());
    println!(
        "  Duration           {:>7.1}s",
        m.duration_ms as f64 / 1000.0
    );
    println!();
    let mut top: Vec<(String, u32)> = counts.into_iter().collect();
    top.sort_by_key(|row| std::cmp::Reverse(row.1));
    if !top.is_empty() {
        println!("  \u{1b}[1mTop issues\u{1b}[0m");
        for (key, count) in top.iter().take(12) {
            let info = spec::issue(key);
            let sev = info.map(|i| i.severity.as_str()).unwrap_or("-");
            let prio = info.map(|i| i.priority.as_str()).unwrap_or("-");
            println!(
                "  {:<10} {:<7} {:>6}  {}",
                sev,
                prio,
                count,
                spec::issue_label(key, Some(cfg))
            );
        }
        println!();
    }
    println!("  Output   {}", out_dir.display());
    println!("  Report   {}", report.display());
    println!("  Brief    {}", out_dir.join("brief.md").display());
}

fn run_mcp(transport: &str, port: u16, allowed: Option<PathBuf>) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mcp_bin = exe
        .parent()
        .map(|p| p.join("sf-mcp"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("sf-mcp"));
    let mut cmd = std::process::Command::new(mcp_bin);
    cmd.arg("--transport")
        .arg(transport)
        .arg("--port")
        .arg(port.to_string());
    if let Some(dir) = allowed {
        cmd.arg("--allowed-directory").arg(dir);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to start sf-mcp: {e}"))?;
    if !status.success() {
        return Err(format!("sf-mcp exited with {status}"));
    }
    Ok(())
}

async fn run_cmd(cmd: &Cmd, args: &Args) -> Result<(), String> {
    match cmd {
        Cmd::Crawl {
            url,
            max_urls,
            render,
        } => {
            let mut cfg = build_config(args)?;
            cfg.start_urls = vec![url.clone()];
            if *render {
                cfg.crawler_mode = sfcore::config::CrawlerMode::Render;
            }
            if let Some(n) = max_urls {
                cfg.limit_crawl_total = true;
                cfg.crawl_total_limit = *n;
            }
            sfcore::spelling::validate_configuration(&cfg)?;
            let c = crawl::run(
                cfg.clone(),
                crawl::CrawlMode::Spider,
                Some(progress_printer()),
            )
            .await;
            finish(args, &cfg, c, crawl::CrawlMode::Spider).await
        }
        Cmd::Report {
            crawl,
            format,
            out,
            name,
        } => {
            let c = store::resolve_crawl(crawl)?;
            let cfg = build_config(args)?;
            let fmt = exports::OutFormat::parse(format).ok_or("invalid format")?;
            // The global `--output-folder` applies here like it does to a crawl: it used to be
            // parsed and then ignored, so `--output-folder x report ...` wrote into the working
            // directory instead of `x`.
            let dir = out.clone().unwrap_or_else(|| cfg.output_dir(&c.meta.name));
            let path = reports::generate(&c, &cfg, name, fmt, &dir)?;
            println!("{}", path.display());
            Ok(())
        }
        Cmd::Brief { crawl, out, json } => {
            let c = store::resolve_crawl(crawl)?;
            let cfg = build_config(args)?;
            let b = brief::build(&c, &cfg);
            write_or_print(
                out.clone(),
                if *json {
                    b.json.to_string()
                } else {
                    b.markdown.clone()
                },
            )
        }
        Cmd::Spec { what, tab } => {
            match what.as_str() {
                "summary" => println!(
                    "{}",
                    serde_json::to_string_pretty(&spec::spec_summary()).unwrap()
                ),
                "tabs" => {
                    for t in spec::tabs() {
                        println!("{:<20} {:<22} {} filters", t.name, t.title, t.filters.len());
                    }
                }
                "filters" => {
                    if let Some(t) = tab {
                        for f in spec::filters_for_tab(t) {
                            println!("{:<46} {:<14} {}", f.filter_key, f.label, f.kind);
                        }
                    } else {
                        for f in spec::FILTERS.iter() {
                            println!("{:<46} {:<14} {}", f.filter_key, f.tab, f.label);
                        }
                    }
                }
                "issues" => {
                    for i in spec::issues() {
                        println!(
                            "{:<46} {:<12} {:<6} {:<20} {}",
                            i.filter_key, i.tab, i.severity, i.priority, i.label
                        );
                    }
                }
                "reports" => {
                    let mut counts: std::collections::BTreeMap<&str, u32> = Default::default();
                    for r in reports::available_reports() {
                        let tag = match r.coverage {
                            reports::Coverage::Table => "table",
                            reports::Coverage::Bulk => "bulk",
                            reports::Coverage::Overview => "dashboard",
                            reports::Coverage::Gated(_) => "n/a",
                        };
                        *counts.entry(tag).or_insert(0) += 1;
                        println!("{:<32} {:<10} {}", r.key, tag, r.label);
                    }
                    eprintln!("coverage: {counts:?}");
                }
                "mcp" => {
                    for t in spec::mcp_tools() {
                        println!(
                            "{:<34} {}",
                            t.name,
                            t.description.chars().take(100).collect::<String>()
                        );
                    }
                }
                "cli" => {
                    for c in spec::cli_options() {
                        println!(
                            "{:<46} {}",
                            c.key,
                            c.text.chars().take(110).collect::<String>()
                        );
                    }
                }
                "columns" => {
                    for c in spec::columns() {
                        println!("{c}");
                    }
                }
                other => return Err(format!("unknown spec section '{other}'")),
            }
            Ok(())
        }
        Cmd::Query {
            crawl,
            where_clause,
            limit,
            json,
        } => {
            let c = store::resolve_crawl(crawl)?;
            let seg = sfcore::segments::Segment::parse(where_clause)?;
            let matches: Vec<&sfcore::model::Page> =
                c.pages.iter().filter(|p| seg.matches(p)).collect();
            if *json {
                let rows: Vec<serde_json::Value> = matches
                    .iter()
                    .take(*limit)
                    .map(|p| serde_json::to_value(p).unwrap_or_default())
                    .collect();
                println!("{}", serde_json::to_string_pretty(&rows).unwrap());
            } else {
                println!(
                    "{:<70} {:>6} {:>12} {:>8}",
                    "Address", "Status", "Indexability", "Inlinks"
                );
                for p in matches.iter().take(*limit) {
                    println!(
                        "{:<70} {:>6} {:>12} {:>8}",
                        truncate(&p.address, 70),
                        p.status_code,
                        p.indexability.label(),
                        p.unique_inlinks
                    );
                }
                println!("\n{} matching URLs", matches.len());
            }
            Ok(())
        }
        Cmd::Url { crawl, url, json } => {
            let c = store::resolve_crawl(crawl)?;
            let page = c
                .by_url(url)
                .or_else(|| c.pages.iter().find(|p| p.address.contains(url.as_str())))
                .ok_or_else(|| format!("URL not found in crawl: {url}"))?;
            if *json {
                println!("{}", serde_json::to_string_pretty(page).unwrap_or_default());
            } else {
                println!("{}", url_detail(page, &c));
            }
            Ok(())
        }
        Cmd::Mcp {
            transport,
            port,
            allowed_directory,
        } => run_mcp(transport, *port, allowed_directory.clone()),
        Cmd::Api { .. } => {
            let cfg = build_config(args)?;
            println!("{}", sfcore::apis::status_text(&cfg));
            Ok(())
        }
        Cmd::Render { url, out } => {
            let cfg = build_config(args)?;
            let result = sfcore::render::render(&cfg, url, None).await;
            if let Some(e) = &result.error {
                return Err(e.clone());
            }
            write_or_print(out.clone(), result.html)
        }
        Cmd::Gui { port } => {
            let port = *port;
            let state = gui::new_state();
            let url = format!("http://127.0.0.1:{port}/");
            // Bound before the browser is opened, so the page it loads is this server's.
            let listener = bind_ui("127.0.0.1", port).await?;
            println!("Desktop interface on {url}");
            open_browser(&url);
            gui::serve(state, listener).await
        }
        Cmd::Ui { host, port } => {
            let listener = bind_ui(host, *port).await?;
            println!("Desktop interface on http://{host}:{port}/");
            gui::serve(gui::new_state(), listener).await
        }
        Cmd::BulkExports => {
            for name in exports::bulk_export_names() {
                println!("{name}");
            }
            Ok(())
        }
    }
}

fn url_detail(page: &sfcore::model::Page, crawl: &Crawl) -> String {
    let mut out = String::new();
    use std::fmt::Write;
    let _ = writeln!(out, "Address          {}", page.address);
    let _ = writeln!(out, "Status           {} {}", page.status_code, page.status);
    let _ = writeln!(
        out,
        "Indexability     {}{}",
        page.indexability.label(),
        page.indexability_status
            .clone()
            .map(|s| format!(" ({s})"))
            .unwrap_or_default()
    );
    let _ = writeln!(
        out,
        "Content type     {}",
        page.content_type.clone().unwrap_or_default()
    );
    let _ = writeln!(
        out,
        "Crawl depth      {}   folder depth {}",
        page.crawl_depth, page.folder_depth
    );
    let _ = writeln!(
        out,
        "Link score       {:.2}   inlinks {} / outlinks {}",
        page.link_score, page.unique_inlinks, page.unique_outlinks
    );
    let _ = writeln!(
        out,
        "Title            {}",
        page.titles.first().cloned().unwrap_or_default()
    );
    let _ = writeln!(
        out,
        "Meta description {}",
        page.meta_descriptions.first().cloned().unwrap_or_default()
    );
    let _ = writeln!(out, "H1               {}", page.h1.join(" | "));
    let _ = writeln!(out, "H2               {}", page.h2.join(" | "));
    let _ = writeln!(out, "Canonical        {}", page.canonical().unwrap_or(""));
    let _ = writeln!(out, "Word count       {}", page.word_count.unwrap_or(0));
    if !page.hreflang.is_empty() {
        let _ = writeln!(out, "Hreflang:");
        for h in &page.hreflang {
            let _ = writeln!(out, "  {:<8} {}", h.lang, h.url);
        }
    }
    let issues: Vec<String> = page.issues.iter().map(|i| spec::filter_label(i)).collect();
    if !issues.is_empty() {
        let _ = writeln!(out, "Issues           {}", issues.join(", "));
    }
    let inlinks: Vec<&sfcore::model::LinkRow> = crawl
        .links
        .iter()
        .filter(|l| l.to == page.address)
        .collect();
    if !inlinks.is_empty() {
        let _ = writeln!(out, "Inlinks ({}):", inlinks.len());
        for l in inlinks.iter().take(20) {
            let _ = writeln!(
                out,
                "  {}  ({}{})",
                l.from,
                l.link_type,
                if l.follow { "" } else { ", nofollow" }
            );
        }
    }
    out
}

fn send_mail(
    to: &str,
    subject: &str,
    body: &str,
    attachments: Option<&str>,
    out_dir: &std::path::Path,
) -> Result<String, String> {
    let mut message = format!("To: {to}\nSubject: {subject}\nMIME-Version: 1.0\nContent-Type: text/plain; charset=utf-8\n\n{body}\n");
    if let Some(list) = attachments {
        for name in list.split(',') {
            let file = out_dir.join(name.trim());
            if let Ok(text) = std::fs::read_to_string(&file) {
                message.push_str(&format!("\n--- {} ---\n{}\n", file.display(), text));
            }
        }
    }
    for sendmail in ["/usr/sbin/sendmail", "/usr/lib/sendmail"] {
        if std::path::Path::new(sendmail).exists() {
            use std::io::Write;
            let mut child = std::process::Command::new(sendmail)
                .arg("-t")
                .stdin(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;
            if let Some(stdin) = child.stdin.as_mut() {
                stdin
                    .write_all(message.as_bytes())
                    .map_err(|e| e.to_string())?;
            }
            let status = child.wait().map_err(|e| e.to_string())?;
            return Ok(format!("sent via {sendmail} ({status})"));
        }
    }
    let path = out_dir.join("email.eml");
    std::fs::write(&path, message).map_err(|e| e.to_string())?;
    Ok(format!(
        "no sendmail binary found; wrote {} for delivery",
        path.display()
    ))
}

fn write_or_print(out: Option<PathBuf>, content: String) -> Result<(), String> {
    match out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, content).map_err(|e| e.to_string())?;
            println!("{}", path.display());
        }
        None => println!("{content}"),
    }
    Ok(())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n.saturating_sub(1)).collect::<String>() + "…"
    }
}

fn url_host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| url.to_string())
}
