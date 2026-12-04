//! The desktop interface: a local server plus a single-page UI that mirrors the Spider's
//! window — the tab strip, the per-tab filter list, the URL grid, and the detail panel.
//!
//! The original is a Swing application; this serves the same information from the same crawl
//! engine over `127.0.0.1`, which keeps the analysis single-sourced and lets the UI be
//! inspected from a browser. Nothing here re-implements a filter: every number the panel
//! shows comes from `sfcore`.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use sfcore::{
    config::SpiderConfig,
    crawl::{self, CrawlMode},
    model::Crawl,
    spec,
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// Crawls the UI has opened, plus the one currently running.
#[derive(Default)]
pub struct AppState {
    /// The live crawl, if a crawl is running or has finished.
    crawl: Option<Crawl>,
    /// Status line shown in the footer.
    status: String,
    /// The configuration the current crawl used, so the header can show the start URL.
    start_url: String,
    /// A saved crawl loaded from disk, if any.
    loaded_from: Option<PathBuf>,
}

pub type Shared = Arc<Mutex<AppState>>;

pub fn new_state() -> Shared {
    Arc::new(Mutex::new(AppState {
        status: "Ready".into(),
        ..AppState::default()
    }))
}

/// Start the UI server. Returns once the listener is bound so the caller can print the URL.
pub async fn serve(state: Shared, port: u16) -> Result<(), String> {
    let app = Router::new()
        .route("/", get(index))
        .route("/api/state", get(api_state))
        .route("/api/tabs", get(api_tabs))
        .route("/api/tab", get(api_tab))
        .route("/api/page", get(api_page))
        .route("/api/spec/summary", get(api_spec_summary))
        .route("/api/crawl", post(api_crawl))
        .route("/api/open", post(api_open))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|e| format!("cannot bind 127.0.0.1:{port}: {e}"))?;
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {e}"))
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

// ------------------------------------------------------------------ read endpoints

#[derive(serde::Serialize)]
struct StateView {
    status: String,
    start_url: String,
    has_crawl: bool,
    urls: usize,
    issues: usize,
    loaded_from: Option<String>,
    tabs: Vec<TabView>,
    summary: serde_json::Value,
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
    count: usize,
}

async fn api_state(State(state): State<Shared>) -> Response {
    let guard = match state.lock() {
        Ok(g) => g,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Some(crawl) = guard.crawl.as_ref() else {
        return Json(StateView {
            status: guard.status.clone(),
            start_url: guard.start_url.clone(),
            has_crawl: false,
            urls: 0,
            issues: 0,
            loaded_from: guard.loaded_from.as_ref().map(|p| p.display().to_string()),
            tabs: Vec::new(),
            summary: serde_json::json!({}),
        })
        .into_response();
    };

    let counts = filter_counts(crawl);
    let tabs = spec::tabs()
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
                    count: sfcore::exports::find_filter_key(&t.name, &f.key)
                        .map(|k| {
                            // The Sitemaps tab's file filters have no page tag to count, so
                            // they would always read zero.
                            if t.name == "sitemaps"
                                && !sfcore::exports::sitemap_filter_selects_pages(&k)
                            {
                                sfcore::exports::sitemap_files_for_filter(crawl, Some(&k)).len()
                            } else if sfcore::exports::is_tab_population_filter(&k) {
                                // A whole-tab filter has no tag on any page either: counting
                                // tags read `0` while its grid listed the whole tab
                                // (Validation, Mobile and AI all showed 0 against 3 rows).
                                // Ask the grid's own rule instead.
                                sfcore::exports::rows_for_filter(crawl, &t.name, Some(&k)).len()
                            } else {
                                counts.get(&k).copied().unwrap_or(0)
                            }
                        })
                        .unwrap_or(0),
                })
                .collect(),
        })
        .collect();

    let json = serde_json::to_value(sfcore::dashboard::report_json(
        crawl,
        &SpiderConfig::default(),
        "",
    ))
    .unwrap_or(serde_json::json!({}));

    Json(StateView {
        status: guard.status.clone(),
        start_url: guard.start_url.clone(),
        has_crawl: true,
        urls: crawl.pages.len(),
        issues: crawl.pages.iter().filter(|p| !p.issues.is_empty()).count(),
        loaded_from: guard.loaded_from.as_ref().map(|p| p.display().to_string()),
        tabs,
        summary: json,
    })
    .into_response()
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
    limit: Option<usize>,
    search: Option<String>,
}

#[derive(serde::Serialize)]
struct Row {
    address: String,
    content_kind: String,
    unique_inlinks: u32,
    content_type: Option<String>,
    status_code: i32,
    status: String,
    indexability: String,
    indexability_status: Option<String>,
    crawl_depth: i32,
    title: Option<String>,
    word_count: Option<u32>,
    issues: Vec<String>,
}

/// The page's findings, without the tab-population tags.
///
/// `page.issues` doubles as the tab-filter tag store, so it carries `INTERNAL_ALL`,
/// `RESPONSE_CODE_ALL` and `URL_ALL`; the detail panel listed all thirteen of them as issues.
/// `Crawl::issue_counts` has always filtered to registered issues, and this is the same rule.
fn real_issues(page: &sfcore::model::Page) -> Vec<String> {
    page.issues
        .iter()
        .filter(|key| sfcore::spec::issue(key).is_some())
        .cloned()
        .collect()
}

async fn api_tab(State(state): State<Shared>, Query(q): Query<TabQuery>) -> Response {
    let guard = match state.lock() {
        Ok(g) => g,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Some(crawl) = guard.crawl.as_ref() else {
        return fail(StatusCode::CONFLICT, "no crawl loaded");
    };

    let tab = q.tab.clone().unwrap_or_else(|| "internal".into());
    let want_filter = q.filter.clone().filter(|f| !f.is_empty());
    // The same resolver the CLI uses for `--export-tabs`: it knows the enum keys, the tab's
    // labels and the label-key slugs. The GUI's own copy knew only the last two, so a tab whose
    // "All" filter is registered under a key it did not derive showed an empty grid.
    let page_filter_key = want_filter
        .as_deref()
        .map(|f| sfcore::exports::find_filter_key(&tab, f));
    let needle = q.search.unwrap_or_default().to_lowercase();
    let limit = q.limit.unwrap_or(1000);

    // One selection rule, shared with the exports. The GUI used to carry its own copy, which
    // lacked the tab-population fallback: `images:All` looked for an `IMAGES_ALL` tag that no
    // page carries, so a crawl with an image in it showed an empty Images tab while the CSV
    // export listed it.
    //
    // The Sitemaps tab holds two kinds of row: `All` and the two limit filters select sitemap
    // files, everything else selects the URLs inside them. Selecting pages for all of it made
    // those three show an empty tab.
    let sitemap_files = tab == "sitemaps"
        && match &page_filter_key {
            None => true,
            Some(Some(key)) => !sfcore::exports::sitemap_filter_selects_pages(key),
            Some(None) => false,
        };
    if sitemap_files {
        // An unresolved filter selects nothing rather than every file.
        let key = page_filter_key.clone().flatten();
        let rows: Vec<Row> = sfcore::exports::sitemap_files_for_filter(crawl, key.as_deref())
            .into_iter()
            .filter(|sm| needle.is_empty() || sm.url.to_lowercase().contains(&needle))
            .take(limit)
            .map(|sm| Row {
                address: sm.url.clone(),
                content_type: Some(if sm.is_index {
                    "Sitemap Index".to_string()
                } else {
                    "XML Sitemap".to_string()
                }),
                status_code: sm.status_code,
                status: sfcore::fetch::reason_phrase(sm.status_code.max(0) as u16),
                indexability: if sm.status_code == 200 {
                    "Indexable".to_string()
                } else {
                    "Non-Indexable".to_string()
                },
                indexability_status: None,
                crawl_depth: 0,
                title: None,
                word_count: None,
                issues: Vec::new(),
                content_kind: if sm.is_index {
                    "Sitemap Index".to_string()
                } else {
                    "XML Sitemap".to_string()
                },
                unique_inlinks: 0,
            })
            .collect();
        return Json(serde_json::json!({
            "tab": tab,
            "filter": want_filter,
            "count": rows.len(),
            "rows": rows,
        }))
        .into_response();
    }
    let selected: Vec<&sfcore::model::Page> = match &page_filter_key {
        // An unresolved filter selects nothing rather than everything: showing the whole tab
        // for a filter that does not exist would be a lie.
        Some(None) => Vec::new(),
        Some(Some(key)) => sfcore::exports::rows_for_filter(crawl, &tab, Some(key)),
        None => sfcore::exports::rows_for_filter(crawl, &tab, None),
    };

    let rows: Vec<Row> = selected
        .into_iter()
        .filter(|p| needle.is_empty() || p.address.to_lowercase().contains(&needle))
        .take(limit)
        .map(|p| Row {
            address: p.address.clone(),
            content_type: p.content_type.clone(),
            status_code: p.status_code,
            status: p.status.clone(),
            indexability: p.indexability.label().to_string(),
            indexability_status: p.indexability_status.clone(),
            crawl_depth: p.crawl_depth,
            title: p.titles.first().cloned(),
            word_count: p.word_count,
            issues: real_issues(p),
            content_kind: p.kind.label().to_string(),
            unique_inlinks: p.unique_inlinks,
        })
        .collect();

    Json(serde_json::json!({
        "tab": tab,
        "filter": want_filter,
        "count": rows.len(),
        "rows": rows,
    }))
    .into_response()
}

async fn api_page(State(state): State<Shared>, Query(q): Query<PageQuery>) -> Response {
    let guard = match state.lock() {
        Ok(g) => g,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Some(crawl) = guard.crawl.as_ref() else {
        return fail(StatusCode::CONFLICT, "no crawl loaded");
    };
    let Some(page) = crawl.by_url(&q.url) else {
        return fail(StatusCode::NOT_FOUND, "URL not in this crawl");
    };
    Json(serde_json::json!({
        "address": page.address,
        "final_url": page.final_url,
        "status_code": page.status_code,
        "status": page.status,
        "indexability": page.indexability.label(),
        "indexability_status": page.indexability_status,
        "content_type": page.content_type,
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
        "hreflang": page.hreflang.iter().map(|h| serde_json::json!({
            "lang": h.lang, "url": h.url, "source": h.source
        })).collect::<Vec<_>>(),
        "unique_inlinks": page.unique_inlinks,
        "unique_outlinks": page.unique_outlinks,
        "external_outlinks": page.external_outlinks,
        "link_score": page.link_score,
        "issues": real_issues(page),
        "images": page.images.iter().map(|i| serde_json::json!({
            "src": i.src, "alt": i.alt, "width": i.width, "height": i.height
        })).collect::<Vec<_>>(),
        "structured_data_types": page.structured_data_types,
        "readability": page.readability,
        "carbon_rating": page.carbon_rating,
    }))
    .into_response()
}

#[derive(serde::Deserialize)]
struct PageQuery {
    url: String,
}

async fn api_spec_summary() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "tabs": sfcore::spec::TABS.len(),
        "filters": sfcore::spec::FILTERS.len(),
        "issues": sfcore::spec::ISSUE_REGISTRY.len(),
        "reports": sfcore::spec::REPORTS.len(),
        "columns": sfcore::spec::COLUMNS.len(),
        "mcpTools": sfcore::spec::MCP_TOOLS.len(),
    }))
}

// ------------------------------------------------------------------ write endpoints

#[derive(serde::Deserialize)]
struct CrawlRequest {
    url: String,
    threads: Option<usize>,
    render: Option<bool>,
}

async fn api_crawl(State(state): State<Shared>, Json(req): Json<CrawlRequest>) -> Response {
    if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
        return fail(
            StatusCode::BAD_REQUEST,
            "URL must start with http:// or https://",
        );
    }
    {
        let mut guard = match state.lock() {
            Ok(g) => g,
            Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
        guard.status = format!("Crawling {}", req.url);
        guard.start_url = req.url.clone();
        guard.loaded_from = None;
    }

    let cfg = SpiderConfig {
        start_urls: vec![req.url.clone()],
        threads: req.threads.unwrap_or(5).clamp(1, 32) as u32,
        ..SpiderConfig::default()
    };

    // Run the crawl off the request thread so the UI can keep polling for progress.
    let shared = state.clone();
    tokio::spawn(async move {
        let mut crawler = crawl::run(cfg.clone(), CrawlMode::Spider, None).await;
        if let Some(true) = req.render {
            let _ = sfcore::accessibility::analyze_crawl(&mut crawler, None).await;
        }
        let issues: usize = crawler
            .pages
            .iter()
            .filter(|p| !p.issues.is_empty())
            .count();
        if let Ok(mut g) = shared.lock() {
            g.status = format!(
                "Crawl finished · {} URLs crawled · {} carry at least one issue",
                crawler.pages.len(),
                issues
            );
            g.crawl = Some(crawler);
        }
    });

    Json(serde_json::json!({ "started": true, "url": req.url })).into_response()
}

#[derive(serde::Deserialize)]
struct OpenRequest {
    path: String,
}

async fn api_open(State(state): State<Shared>, Json(req): Json<OpenRequest>) -> Response {
    let path = PathBuf::from(&req.path);
    match sfcore::store::load_crawl_file(&path) {
        Ok(mut crawl) => {
            sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
            let mut guard = match state.lock() {
                Ok(g) => g,
                Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            };
            guard.status = format!("Loaded {}", path.display());
            guard.start_url = crawl
                .pages
                .first()
                .map(|p| p.address.clone())
                .unwrap_or_default();
            guard.loaded_from = Some(path);
            guard.crawl = Some(crawl);
            Json(serde_json::json!({ "loaded": true })).into_response()
        }
        Err(e) => fail(StatusCode::BAD_REQUEST, &format!("cannot load crawl: {e}")),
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
            if !sfcore::exports::tab_accepts(&filter.tab, page) {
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

// ------------------------------------------------------------------ the window

const INDEX_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>SEO Spider</title>
<style>
:root{--bg:#0f1115;--panel:#171a21;--line:#252a34;--fg:#e6e9ef;--muted:#8b93a1;
--accent:#4c8dff;--ok:#3fb950;--warn:#d29922;--err:#f85149}
*{box-sizing:border-box}
html,body{height:100%;margin:0}
body{font:13px/1.45 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;
background:var(--bg);color:var(--fg);display:flex;flex-direction:column;overflow:hidden}
header{display:flex;gap:10px;align-items:center;padding:8px 12px;background:var(--panel);
border-bottom:1px solid var(--line);flex:none}
header input[type=text]{flex:1;background:var(--bg);border:1px solid var(--line);color:var(--fg);
padding:6px 9px;border-radius:5px;font-size:13px}
header input[type=number]{width:64px;background:var(--bg);border:1px solid var(--line);
color:var(--fg);padding:6px;border-radius:5px}
button{background:var(--accent);color:#fff;border:0;padding:6px 14px;border-radius:5px;
font-size:13px;cursor:pointer;font-weight:500}
button.ghost{background:transparent;border:1px solid var(--line);color:var(--muted)}
button:disabled{opacity:.5;cursor:default}
#main{display:flex;flex:1;min-height:0;overflow:hidden}
#tabs{width:190px;background:var(--panel);border-right:1px solid var(--line);overflow-y:auto;
flex:none;padding-bottom:10px;scrollbar-width:thin;scrollbar-color:#39404d transparent;
mask-image:linear-gradient(to bottom, #000 calc(100% - 14px), transparent 100%)}
#tabs:hover{mask-image:none}
#tabs::-webkit-scrollbar,#filters::-webkit-scrollbar,#grid::-webkit-scrollbar,#detail::-webkit-scrollbar{width:9px;height:9px}
#tabs::-webkit-scrollbar-track,#filters::-webkit-scrollbar-track,#grid::-webkit-scrollbar-track,#detail::-webkit-scrollbar-track{background:transparent}
#tabs::-webkit-scrollbar-thumb,#filters::-webkit-scrollbar-thumb,#grid::-webkit-scrollbar-thumb,#detail::-webkit-scrollbar-thumb{background:#39404d;border-radius:5px;border:2px solid var(--bg)}
#tabs .tab{padding:4px 10px;cursor:pointer;border-left:2px solid transparent;color:var(--muted);
display:flex;justify-content:space-between;gap:6px;align-items:baseline}
#tabs .tab:hover{background:#1d2129;color:var(--fg)}
#tabs .tab.on{border-left-color:var(--accent);color:var(--fg);background:#1d2129}
#tabs .n{font-variant-numeric:tabular-nums;color:var(--muted);font-size:11px;line-height:1.45;align-self:center}
#filters{width:250px;background:var(--panel);border-right:1px solid var(--line);
overflow-y:auto;flex:none;padding:6px 0;
mask-image:linear-gradient(to bottom, #000 calc(100% - 14px), transparent 100%)}
#filters:hover{mask-image:none}
#filters .f{padding:4px 10px;cursor:pointer;display:flex;justify-content:space-between;gap:8px;
color:var(--muted)}
#filters .f:hover{background:#1d2129;color:var(--fg)}
#filters .f.on{color:#fff;background:#243049;font-weight:600;border-left:2px solid var(--accent)}
#filters .f .c{font-variant-numeric:tabular-nums;font-size:11px;color:#525a68}
#filters .f .c:not(:empty){min-width:16px;text-align:right}
#filters .f.on .c{color:#9aa4b5}
#center{flex:1;display:flex;flex-direction:column;min-width:0}
#grid{flex:1;overflow:auto}
table{border-collapse:collapse;width:100%;font-size:12px;table-layout:fixed}
td:last-child,th:last-child{padding-right:14px}
th{position:sticky;top:0;background:#1d2129;text-align:left;padding:6px 9px;
border-bottom:1px solid var(--line);color:var(--muted);font-weight:500;white-space:nowrap;z-index:1}
td{padding:5px 9px;border-bottom:1px solid #1b1f27;white-space:nowrap;
overflow:hidden;text-overflow:ellipsis}
td:nth-child(5){text-overflow:ellipsis}
tr:hover td{background:#1a1e26;cursor:pointer}
tr.on td{background:#1e2633}
.url{color:var(--accent)}
.sc{font-variant-numeric:tabular-nums}
.s2{color:var(--ok)}.s3{color:var(--warn)}.s4{color:var(--err)}
#detail{width:400px;background:var(--panel);border-left:1px solid var(--line);
overflow-y:auto;flex:none;padding:12px;display:none}
#detail.on{display:block}
#detail h3{font-size:12px;text-transform:uppercase;letter-spacing:.04em;color:var(--muted);
margin:14px 0 6px;font-weight:600}
#detail h3:first-child{margin-top:0}
#detail dl{display:grid;grid-template-columns:110px 1fr;gap:4px 10px;margin:0;font-size:12px}
#detail dt{color:var(--muted)}
#detail dd{margin:0;overflow-wrap:anywhere}
#detail .pill{display:inline-block;background:#242a35;border-radius:10px;padding:1px 7px;
margin:0 4px 4px 0;font-size:11px;color:var(--muted)}
footer{padding:5px 12px;background:var(--panel);border-top:1px solid var(--line);
color:var(--muted);font-size:11px;flex:none;display:flex;gap:14px}
.spin{display:inline-block;width:10px;height:10px;border:2px solid var(--line);
border-top-color:var(--accent);border-radius:50%;animation:sp .7s linear infinite;
vertical-align:-1px;margin-right:6px}
@keyframes sp{to{transform:rotate(360deg)}}
.empty{padding:26px;color:var(--muted);text-align:center}
</style></head><body>
<header>
  <strong style="color:var(--accent)">SEO Spider</strong>
  <input id="url" type="text" placeholder="https://example.com/" value="">
  <label for="threads" style="color:var(--muted);font-size:11px">Threads</label>
  <input id="threads" type="number" min="1" max="32" value="5" title="Threads">
  <button id="go">Crawl</button>
  <button id="open" class="ghost" title="Open a saved crawl.json.gz path">Open…</button>
</header>
<div id="main">
  <div id="tabs"></div>
  <div id="filters"><div class="empty">Select a tab</div></div>
  <div id="center">
    <div id="grid"><div class="empty">Enter a URL and press Crawl.</div></div>
  </div>
  <div id="detail"></div>
</div>
<footer><span id="status">Ready</span></footer>
<script>
const $=s=>document.querySelector(s);
let state=null, tab=null, filter=null, selected=null, busy=false, poll=null;

async function j(url,opt){const r=await fetch(url,opt);return r.json()}

async function refresh(){
  state=await j('/api/state');
  $('#status').textContent=state.status||'Ready';

  if(state.start_url && !$('#url').value) $('#url').value=state.start_url;
  // A crawl without a selected tab looks like an empty window, so pick the first tab that
  // actually has rows as soon as results arrive.
  if(state.has_crawl && !tab){
    const withRows=(state.tabs||[]).find(t=>tabCount(t)>0);
    const first=(state.tabs||[]).find(t=>t.key==='internal');
    tab=(withRows||first||{}).key||null;
    if(tab){filter=null;}
  }
  drawTabs();
  drawFilters();
  const running=/^Crawling/.test(state.status||'');
  $('#go').disabled=running;
  if(running && !poll) poll=setInterval(refresh,900);
  if(!running && poll){clearInterval(poll);poll=null;}
  if(!running && state.has_crawl && tab) await loadTab();
}

function tabCount(t){
  // The tab badge is the count of its "All" filter. Summing every filter double-counts a page
  // that appears under several of them.
  const all=(t.filters||[]).find(f=>f.key==='all');
  return all?all.count:0;
}

function drawTabs(){
  const el=$('#tabs'); const tabs=state.tabs||[];
  if(!tabs.length){el.innerHTML='<div class="empty">—</div>';return}
  el.innerHTML=tabs.map(t=>{
    const n=tabCount(t);
    return `<div class="tab ${t.key===tab?'on':''}" data-k="${t.key}">
      <span>${esc(t.label)}</span><span class="n">${n}</span></div>`}).join('');
  el.querySelectorAll('.tab').forEach(d=>d.onclick=()=>{tab=d.dataset.k;filter=null;drawTabs();drawFilters();loadTab()});
}

function drawFilters(){
  const t=(state.tabs||[]).find(x=>x.key===tab);
  const el=$('#filters');
  if(!t){el.innerHTML='<div class="empty">Select a tab</div>';return}
  const active=filter||'all';
  el.innerHTML=t.filters.map(f=>`<div class="f ${f.key===active?'on':''}" data-k="${f.key}">
    <span>${esc(f.label)}</span><span class="c">${f.count??''}</span></div>`).join('');
  el.querySelectorAll('.f').forEach(d=>d.onclick=()=>{
    filter=filter===d.dataset.k?null:d.dataset.k;drawFilters();loadTab()});
}

async function loadTab(){
  if(!state||!state.has_crawl||!tab){
    $('#grid').innerHTML='<div class="empty">Enter a URL and press Crawl.</div>';return}
  const q=new URLSearchParams({tab,limit:'2000',filter:filter||'all'});
  const data=await j('/api/tab?'+q);
  const rows=data.rows||[];
  if(!rows.length){
    const t2=(state.tabs||[]).find(x=>x.key===tab);
    const label=(t2&&(t2.filters.find(f=>f.key===(filter||'all'))||{}).label)||'this view';
    $('#grid').innerHTML=`<div class="empty">No URLs match <strong>${esc(label)}</strong>.</div>`;
    return}
  $('#grid').innerHTML=`<table><thead><tr>
    <th style="width:30%">Address</th><th style="width:72px">Status</th>
    <th style="width:104px">Indexability</th><th style="width:84px">Type</th>
    <th>Title</th><th style="width:60px;text-align:right">Inlinks</th>
    <th style="width:60px;text-align:right">Words</th></tr></thead>
    <tbody>${rows.map(r=>`<tr data-u="${esc(r.address)}" class="${r.address===selected?'on':''}">
      <td class="url">${esc(r.address)}</td>
      <td class="sc s${String(r.status_code)[0]}">${r.status_code}</td>
      <td>${esc(r.indexability)}</td>
      <td style="color:var(--muted)">${esc(r.content_kind||'')}</td>
      <td>${esc(r.title||'')}</td>
      <td class="sc" style="text-align:right">${r.unique_inlinks??''}</td>
      <td class="sc" style="text-align:right">${r.word_count??''}</td></tr>`).join('')}</tbody></table>`;
  $('#grid').querySelectorAll('tr[data-u]').forEach(tr=>tr.onclick=()=>{
    selected=tr.dataset.u;
    $('#grid').querySelectorAll('tr').forEach(x=>x.classList.remove('on'));
    tr.classList.add('on');
    showPage(selected)});
}

async function showPage(u){
  const p=await j('/api/page?url='+encodeURIComponent(u));
  if(p.error){return}
  const kv=(k,v)=>v===null||v===undefined||v===''?'':
    `<dt>${k}</dt><dd>${esc(String(v))}</dd>`;
  const issues=(p.issues||[]).length
    ? (p.issues||[]).map(i=>`<span class="pill">${esc(i)}</span>`).join('')
    : '<span style="color:var(--muted)">none</span>';
  $('#detail').classList.add('on');
  $('#detail').innerHTML=`
    <h3>Overview</h3><dl>
      ${kv('URL',p.address)}
      ${kv('Final URL',p.final_url)}
      ${kv('Status',p.status_code+' '+p.status)}
      ${kv('Indexability',p.indexability+(p.indexability_status?' — '+p.indexability_status:''))}
      ${kv('Content type',p.content_type)}
      ${kv('Size',p.content_length)}
      ${kv('Words',p.word_count)}
      ${kv('Response ms',p.response_time_ms)}
      ${kv('Depth',p.crawl_depth)}
      ${kv('Inlinks',p.unique_inlinks)}
      ${kv('Outlinks',p.unique_outlinks)}
      ${kv('Link score',p.link_score)}
    </dl>
    <h3>On-page</h3><dl>
      ${kv('Title',(p.titles||[]).join(' | '))}
      ${kv('Description',(p.meta_descriptions||[]).join(' | '))}
      ${kv('H1',(p.h1||[]).join(' | '))}
      ${kv('H2',(p.h2||[]).slice(0,5).join(' | '))}
      ${kv('Canonical',(p.canonical||[]).join(' | '))}
      ${kv('Robots',p.meta_robots)}
      ${kv('Readability',p.readability)}
      ${kv('Carbon',p.carbon_rating)}
      ${kv('Structured data',(p.structured_data_types||[]).join(', '))}
    </dl>
    <h3>Issues (${(p.issues||[]).length})</h3><div>${issues}</div>
    <h3>Hreflang</h3><div>${(p.hreflang||[]).length
      ? p.hreflang.map(h=>`<span class="pill">${esc(h.lang)} → ${esc(h.url)}</span>`).join('')
      : '<span style="color:var(--muted)">none</span>'}</div>
    <h3>Images (${(p.images||[]).length})</h3><div>${(p.images||[]).slice(0,12).map(i=>
      `<span class="pill" title="${esc(i.src)}">${esc((i.alt||'(no alt)').slice(0,24))}</span>`).join('')
      || '<span style="color:var(--muted)">none</span>'}</div>`;
}

function esc(s){return String(s??'').replace(/[&<>"']/g,c=>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))}

$('#go').onclick=async()=>{
  const url=$('#url').value.trim();
  if(!url) return;
  const threads=Number($('#threads').value)||5;
  $('#go').disabled=true;
  await j('/api/crawl',{method:'POST',headers:{'content-type':'application/json'},
    body:JSON.stringify({url,threads})});
  await refresh();
};

$('#open').onclick=async()=>{
  const path=prompt('Path to a crawl.json.gz saved by --save-crawl');
  if(!path) return;
  const r=await j('/api/open',{method:'POST',headers:{'content-type':'application/json'},
    body:JSON.stringify({path})});
  if(r.error){alert(r.error);return}
  await refresh();
};

refresh();
</script></body></html>"#;
