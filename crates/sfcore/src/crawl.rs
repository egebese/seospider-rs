//! The crawl engine: frontier, scope, limits, robots, sitemaps, redirects, resources,
//! rendering and post-crawl analysis.

use crate::config::{CrawlerMode, RobotsTxtMode, SpiderConfig, VERSION};
use crate::extract::{self, ExtractedLink, Extraction};
use crate::fetch::{FetchResult, Fetcher};
use crate::indexability;
use crate::issues;
use crate::model::*;
use crate::render;
use crate::robots::RobotsTxt;
use crate::sitemap;
use crate::spec;
use crate::urls;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use tokio::task::JoinSet;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrawlMode {
    Spider,
    List,
    Sitemap,
}

impl CrawlMode {
    pub fn label(&self) -> &'static str {
        match self {
            CrawlMode::Spider => "SPIDER",
            CrawlMode::List => "LIST",
            CrawlMode::Sitemap => "SITEMAP",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub done: u32,
    pub queued: u32,
    pub in_flight: u32,
    pub current: String,
    pub running: bool,
    pub phase: String,
}

pub type ProgressFn = Arc<dyn Fn(&Progress) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaskKind {
    Document,
    Resource(ContentKind),
}

#[derive(Debug, Clone)]
struct Task {
    url: String,
    depth: i32,
    discovery: Discovery,
    kind: TaskKind,
    blocked: bool,
}

impl Task {
    fn new(url: &str, depth: i32, discovery: Discovery, kind: TaskKind) -> Self {
        Task {
            url: url.to_string(),
            depth,
            discovery,
            kind,
            blocked: false,
        }
    }
}

struct State {
    pages: HashMap<String, Page>,
    order: Vec<String>,
    links: Vec<LinkRow>,
    sitemaps: Vec<SitemapRow>,
    sitemap_urls: HashMap<String, u32>,
    robots: HashMap<String, Arc<RobotsTxt>>,
    seen: HashSet<String>,
    /// URLs already in the queue or being fetched. `seen` alone is not enough: the worker
    /// inserts a URL only when it dequeues it, so a page linking the same target twice, or two
    /// parents linking it before either is dequeued, would admit it more than once.
    queued_urls: HashSet<String>,
    queued: VecDeque<Task>,
    pending_sitemaps: VecDeque<String>,
    redirect_parent: HashMap<String, String>,
    /// URLs queued at each depth, for `limitCrawlPerDepth`.
    depth_counts: HashMap<i32, u32>,
    /// URLs queued per host, for `limitPerSubdomain`.
    subdomain_counts: HashMap<String, u32>,
    errors: Vec<String>,
    mode: CrawlMode,
    /// URLs the user asked for by name: the start URLs, the list, the entries of a sitemap in
    /// Sitemap mode, and whatever one of those redirects to. Their links are in scope whatever
    /// their host. "Internal" cannot stand in for this, because it is measured against the
    /// first start URL alone: in a list spanning two sites the second site is external.
    supplied: HashSet<String>,
}

pub async fn run(cfg: SpiderConfig, mode: CrawlMode, progress: Option<ProgressFn>) -> Crawl {
    run_until(cfg, mode, progress, Arc::new(AtomicBool::new(false))).await
}

/// A crawl that can be asked to stop.
///
/// Once `stop` is set no further URL is requested: the queue is dropped, the requests already in
/// flight finish, and the pages crawled so far go through the same analysis as a completed crawl.
/// Aborting the task instead would throw those pages away.
pub async fn run_until(
    cfg: SpiderConfig,
    mode: CrawlMode,
    progress: Option<ProgressFn>,
    stop: Arc<AtomicBool>,
) -> Crawl {
    let started = std::time::Instant::now();
    let started_at = chrono::Local::now().to_rfc3339();
    let cfg = Arc::new(cfg);
    let cfg_json = cfg.to_json(None);
    let fetcher = match Fetcher::new(cfg.clone()) {
        Ok(f) => f,
        Err(e) => {
            let mut crawl = Crawl::default();
            crawl.errors.push(format!("client error: {e}"));
            crawl.meta.config = cfg_json;
            crawl.meta.version = VERSION.into();
            return crawl;
        }
    };
    let mut state = State {
        pages: HashMap::new(),
        order: Vec::new(),
        links: Vec::new(),
        sitemaps: Vec::new(),
        sitemap_urls: HashMap::new(),
        robots: HashMap::new(),
        seen: HashSet::new(),
        queued_urls: HashSet::new(),
        queued: VecDeque::new(),
        pending_sitemaps: VecDeque::new(),
        redirect_parent: HashMap::new(),
        depth_counts: HashMap::new(),
        subdomain_counts: HashMap::new(),
        errors: Vec::new(),
        mode,
        supplied: HashSet::new(),
    };

    let report = |p: Progress| {
        if let Some(cb) = &progress {
            cb(&p);
        }
    };

    // ---------- start URLs ----------
    let start_hosts = collect_start_urls(cfg.as_ref(), mode, &mut state).await;

    if std::env::var("SF_DEBUG").is_ok() {
        eprintln!("[sf] start origins: {:?}", start_hosts);
        eprintln!(
            "[sf] robots mode: {:?}, auto sitemaps: {}, crawl sitemaps: {}",
            cfg.robots_txt_mode, cfg.auto_discover_sitemaps, cfg.crawl_sitemaps
        );
    }
    // ---------- robots.txt for the start hosts ----------
    if cfg.robots_txt_mode != RobotsTxtMode::Ignore {
        for host in &start_hosts {
            let robots = fetch_robots(&fetcher, host).await;
            if std::env::var("SF_DEBUG").is_ok() {
                eprintln!(
                    "[sf] robots {} fetched={} status={} sitemaps={:?}",
                    host, robots.fetched, robots.status_code, robots.sitemaps
                );
            }
            if cfg.auto_discover_sitemaps && cfg.crawl_sitemaps {
                for sitemap_url in robots.sitemaps.clone() {
                    enqueue_sitemap(&mut state, &sitemap_url, &cfg);
                }
            }
            let host_name = urls::host_of(host);
            fetcher.set_robots_delay(
                &host_name,
                robots.decision_for(&cfg.user_agent, "/").crawl_delay,
            );
            state.robots.insert(host_name, Arc::new(robots));
        }
    }
    // explicit sitemaps
    if cfg.crawl_specified_sitemaps && cfg.crawl_sitemaps {
        for s in &cfg.sitemap_urls {
            enqueue_sitemap(&mut state, s, &cfg);
        }
    }

    // ---------- crawl loop ----------
    let done = Arc::new(AtomicU32::new(0));
    let mut in_flight: JoinSet<(Task, FetchResult, Option<Extraction>)> = JoinSet::new();
    let mut sitemap_in_flight: JoinSet<(String, FetchResult)> = JoinSet::new();
    let concurrency = cfg.threads.max(1) as usize;
    let mut sitemap_budget = 200u32;
    let mut processed_sitemaps = 0u32;

    loop {
        if stop.load(Ordering::Relaxed) {
            // Cleared on every pass: a response that arrives after the stop still discovers
            // links, and those must not restart the crawl.
            state.queued.clear();
            state.pending_sitemaps.clear();
        }
        while !state.queued.is_empty()
            && in_flight.len() < concurrency
            && !(cfg.limit_crawl_total && state.seen.len() as u32 >= cfg.crawl_total_limit)
        {
            let Some(task) = state.queued.pop_front() else {
                break;
            };
            if !state.seen.insert(task.url.clone()) {
                continue;
            }
            let fetcher = fetcher.clone();
            let cfg = cfg.clone();
            in_flight.spawn(async move {
                let keep_body = match task.kind {
                    TaskKind::Document => true,
                    TaskKind::Resource(_) => true,
                };
                let result = fetcher.fetch_one(&task.url, keep_body).await;
                let extraction = if task.kind == TaskKind::Document
                    && (200..300).contains(&result.status_code)
                {
                    if let Some(body) = &result.body {
                        let kind = classify(&result.content_type, &task.url, cfg.assume_html);
                        if kind == ContentKind::Html {
                            let base = Url::parse(&task.url).ok();
                            if let Some(base) = base {
                                let html = String::from_utf8_lossy(body).to_string();
                                let mut ex = extract::parse(&html, &base, &cfg);
                                apply_custom(&cfg, &html, &mut ex);
                                let mut rendered_ex: Option<extract::Extraction> = None;
                                if cfg.crawler_mode == CrawlerMode::Render {
                                    // One directory per crawl. A fixed `sf-rendered` shared by
                                    // every run meant two crawls of the same URL wrote the same
                                    // `<md5(url)>.png` and each overwrote the other's screenshot.
                                    let dir = render_dir(&cfg);
                                    // The directory only exists when there is a screenshot to
                                    // write: creating it unconditionally left an empty
                                    // `sf-rendered-*` behind on every crawl.
                                    let shot = if cfg.enable_screenshots {
                                        let _ = std::fs::create_dir_all(&dir);
                                        Some(render::screenshot_path(&dir, &task.url))
                                    } else {
                                        None
                                    };
                                    // One render path, so the viewport means the same thing
                                    // everywhere. `--dump-dom` cannot emulate a device: it
                                    // reported 500x645 as 500x558 (Chrome's own window chrome) and
                                    // ignored touch and `deviceScaleFactor`, and it cannot capture a
                                    // screenshot in the same invocation as the DOM dump. DevTools
                                    // applies the viewport before navigation, so the page's own
                                    // script sees the configured metrics.
                                    let mut rendered = render::render_over_devtools(
                                        &cfg,
                                        &task.url,
                                        shot.as_deref(),
                                    )
                                    .await;
                                    // `flattenIframes` inlines the child documents' markup; with
                                    // it off the iframe stays an element and its content is not
                                    // extracted here. The function existed and was never called.
                                    // `flattenIframeHtml` only applies while `flattenShadowDomHtml`
                                    // is on, which is what the distribution documents.
                                    if cfg.flatten_shadow_dom_html
                                        && cfg.flatten_iframes
                                        && !rendered.html.is_empty()
                                    {
                                        rendered.html = render::flatten_iframes(&rendered.html, 1);
                                    }
                                    // A render that produced nothing is not a clean page. The
                                    // error is reported outside the "we got markup" branch,
                                    // because that is exactly the case where there is none.
                                    if let Some(e) = rendered.error.clone() {
                                        let mut js = ex.js.clone().unwrap_or_default();
                                        js.errors.push(format!("render: {e}"));
                                        ex.set_js(js);
                                    }
                                    if !rendered.html.is_empty() {
                                        let rendered_base =
                                            Url::parse(&task.url).ok().unwrap_or(base.clone());
                                        let rex =
                                            extract::parse(&rendered.html, &rendered_base, &cfg);
                                        let mut js = JsInfo {
                                            title: rex.titles.first().cloned(),
                                            h1: rex.h1.clone(),
                                            meta_description: rex
                                                .meta_descriptions
                                                .first()
                                                .cloned(),
                                            canonical: rex.canonical_html.first().cloned(),
                                            noindex: rex.meta_robots.iter().any(|d| {
                                                d.to_ascii_lowercase().contains("noindex")
                                            }),
                                            nofollow: rex.meta_robots.iter().any(|d| {
                                                d.to_ascii_lowercase().contains("nofollow")
                                            }),
                                            word_count: Some(crate::content::word_count(&rex.text)),
                                            errors: rendered.errors,
                                            warnings: rendered.warnings,
                                            info: rendered.info,
                                            debug: rendered.debug,
                                            ..Default::default()
                                        };
                                        if cfg.enable_screenshots {
                                            if let Some(bytes) = rendered.screenshot {
                                                js.screenshot = Some(base64_encode(&bytes));
                                            }
                                        }

                                        // Keep the rendered markup on the extraction so the page
                                        // can store it and hash it; without this the Markdown and
                                        // the `extractHashValue` MD5 both used the served bytes.
                                        ex.rendered_html = Some(rendered.html.clone());
                                        // The custom JavaScript extractors ran against the live
                                        // page; their values belong to this page's columns.
                                        for (k, v) in &rendered.custom_js {
                                            ex.custom_js.insert(k.clone(), v.clone());
                                        }
                                        if cfg.store_rendered_html {
                                            ex.text = rex.text.clone();
                                        }
                                        ex.set_js(js);
                                        rendered_ex = Some(rex);
                                    }
                                }
                                if cfg.spelling_and_grammar_active() {
                                    // In RENDER mode, spelling & grammar inspect the rendered
                                    // title, meta description, content area and lang attribute
                                    // independently of `storeRenderedHtml`.
                                    let lang_src = rendered_ex.as_ref().unwrap_or(&ex);
                                    match crate::spelling::check_page(
                                        &lang_src.titles,
                                        &lang_src.meta_descriptions,
                                        &lang_src.text,
                                        lang_src.html_lang.as_deref().or(ex.html_lang.as_deref()),
                                        &cfg,
                                    )
                                    .await
                                    {
                                        Ok(outcome) => {
                                            ex.spelling_errors = cfg
                                                .spell_check_active()
                                                .then_some(outcome.spelling_errors);
                                            ex.grammar_errors = cfg
                                                .grammar_check_active()
                                                .then_some(outcome.grammar_errors);
                                            ex.language_errors = outcome.errors;
                                            ex.checked_language = Some(outcome.language);
                                        }
                                        Err(err) => {
                                            ex.spelling_errors = None;
                                            ex.grammar_errors = None;
                                            ex.language_check_error = Some(err);
                                        }
                                    }
                                }
                                Some(ex)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                (task, result, extraction)
            });
        }
        while !state.pending_sitemaps.is_empty() && sitemap_in_flight.len() < 4 {
            let Some(url) = state.pending_sitemaps.pop_front() else {
                break;
            };
            let fetcher = fetcher.clone();
            sitemap_in_flight.spawn(async move {
                let result = fetcher.fetch_one(&url, true).await;
                (url, result)
            });
        }
        if in_flight.is_empty() && sitemap_in_flight.is_empty() {
            break;
        }

        tokio::select! {
            Some(joined) = in_flight.join_next() => {
                match joined {
                    Ok((task, result, extraction)) => {
                        let completed = done.fetch_add(1, Ordering::SeqCst) + 1;
                        report(Progress {
                            done: completed,
                            queued: state.queued.len() as u32,
                            in_flight: in_flight.len() as u32,
                            current: task.url.clone(),
                            running: true,
                            phase: "Crawl".into(),
                        });
                        handle_result(&cfg, &mut state, task, result, extraction);
                    }
                    Err(e) => state.errors.push(format!("task failed: {e}")),
                }
            }
            Some(joined) = sitemap_in_flight.join_next(), if !sitemap_in_flight.is_empty() => {
                match joined {
                    Ok((url, result)) => {
                        processed_sitemaps += 1;
                        handle_sitemap(&cfg, &mut state, &url, result, &mut sitemap_in_flight, &mut sitemap_budget);
                    }
                    Err(e) => state.errors.push(format!("sitemap task failed: {e}")),
                }
            }
        }
    }
    let _ = processed_sitemaps;

    report(Progress {
        done: done.load(Ordering::SeqCst),
        queued: 0,
        in_flight: 0,
        current: String::new(),
        running: true,
        phase: "Analysis".into(),
    });

    // ---------- build the crawl ----------
    let mut crawl = Crawl {
        meta: CrawlMeta {
            name: if cfg.task_name.is_empty() {
                cfg.start_url()
                    .map(urls::host_of)
                    .unwrap_or_else(|| "crawl".into())
            } else {
                cfg.task_name.clone()
            },
            project: cfg.project_name.clone(),
            mode: mode.label().to_string(),
            start_urls: start_urls(cfg.as_ref(), mode),
            started_at,
            duration_ms: started.elapsed().as_millis() as u64,
            config: cfg_json,
            version: VERSION.into(),
            viewport: format!(
                "{}x{}{}",
                cfg.render_window.width,
                cfg.render_window.height,
                if cfg.render_window.mobile {
                    " mobile"
                } else {
                    ""
                }
            ),
            ..Default::default()
        },
        pages: state
            .order
            .iter()
            .filter_map(|u| state.pages.remove(u))
            .collect(),
        links: state.links,
        sitemaps: state.sitemaps,
        sitemap_locations: state
            .sitemap_urls
            .iter()
            .filter(|(k, _)| !k.starts_with("img:"))
            .map(|(k, v)| (k.clone(), *v))
            .collect(),
        errors: state.errors,
    };
    finalize(&mut crawl, cfg.as_ref());
    // The renderer writes its screenshots to a scratch directory, and the crawl already keeps
    // each one on its page as base64. Removing the directory here means a run leaves nothing
    // behind, which the previous fixed `sf-rendered` directory never did.
    if cfg.crawler_mode == CrawlerMode::Render && cfg.enable_screenshots {
        let _ = std::fs::remove_dir_all(render_dir(cfg.as_ref()));
    }
    crawl.meta.finished_at = Some(chrono::Local::now().to_rfc3339());
    crawl.meta.duration_ms = started.elapsed().as_millis() as u64;
    report(Progress {
        done: done.load(Ordering::SeqCst),
        queued: 0,
        in_flight: 0,
        current: String::new(),
        running: false,
        phase: "Complete".into(),
    });
    crawl
}

fn base64_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn hashes(cfg: &SpiderConfig) -> bool {
    cfg.extract_hash_value
}

fn apply_custom(cfg: &SpiderConfig, html: &str, ex: &mut Extraction) {
    // custom extraction: CSS selectors or regexes over the served HTML
    for ce in &cfg.custom_extraction {
        let value = match ce.extraction_type {
            crate::config::ExtractionType::CssPath => {
                if let Ok(selector) = scraper::Selector::parse(&ce.expression) {
                    let doc = scraper::Html::parse_document(html);
                    let mut out = Vec::new();
                    for el in doc.select(&selector) {
                        if ce.extract_text {
                            out.push(el.text().collect::<Vec<_>>().join(" ").trim().to_string());
                        } else if let Some(v) = el
                            .value()
                            .attr("content")
                            .or_else(|| el.value().attr("href"))
                        {
                            out.push(v.to_string());
                        }
                    }
                    out.join(" | ")
                } else {
                    String::new()
                }
            }
            crate::config::ExtractionType::Regex => regex::Regex::new(&ce.expression)
                .map(|re| {
                    re.captures_iter(html)
                        .filter_map(|c| {
                            c.get(1)
                                .or_else(|| c.get(0))
                                .map(|m| m.as_str().to_string())
                        })
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .unwrap_or_default(),
            crate::config::ExtractionType::Xpath => String::new(),
        };
        ex.custom.insert(
            if ce.name.is_empty() {
                ce.expression.clone()
            } else {
                ce.name.clone()
            },
            value,
        );
    }
    for cs in &cfg.custom_search {
        if cs.query.is_empty() {
            continue;
        }
        // `scope` decides what is searched. HTML is the page source the crawler fetched,
        // PAGE_TEXT the visible text; the default was the visible text for every rule, so a rule
        // written against the markup counted nothing.
        let haystack: &str = match cs.scope {
            crate::config::SearchScope::Html => html,
            _ => &ex.text,
        };
        let count = if cs.mode == crate::config::SearchMode::Regex {
            regex::Regex::new(&cs.query)
                .map(|re| re.find_iter(haystack).count() as u32)
                .unwrap_or(0)
        } else if cs.case_sensitive {
            haystack.matches(&cs.query).count() as u32
        } else {
            haystack
                .to_ascii_lowercase()
                .matches(&cs.query.to_ascii_lowercase())
                .count() as u32
        };
        ex.custom_search.insert(
            if cs.name.is_empty() {
                cs.query.clone()
            } else {
                cs.name.clone()
            },
            count,
        );
    }
}

async fn collect_start_urls(cfg: &SpiderConfig, mode: CrawlMode, state: &mut State) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    let push = |state: &mut State,
                raw: &str,
                depth: i32,
                discovery: Discovery,
                hosts: &mut Vec<String>| {
        if let Ok(u) = Url::parse(raw) {
            let norm = urls::normalize(&u);
            let origin = match u.port() {
                Some(p) => format!("{}://{}:{}", u.scheme(), u.host_str().unwrap_or(""), p),
                None => format!("{}://{}", u.scheme(), u.host_str().unwrap_or("")),
            };
            if !hosts.contains(&origin) {
                hosts.push(origin);
            }
            state.supplied.insert(norm.clone());
            if !state.seen.contains(&norm) {
                state
                    .queued
                    .push_back(Task::new(&norm, depth, discovery, TaskKind::Document));
            }
        }
    };
    match mode {
        CrawlMode::Spider | CrawlMode::Sitemap => {
            for s in &cfg.start_urls {
                push(state, s, 0, Discovery::Start, &mut hosts);
            }
        }
        CrawlMode::List => {
            let mut list: Vec<String> = cfg.list_mode_urls.clone();
            if list.is_empty() && !cfg.list_mode_file.is_empty() {
                if let Ok(content) = tokio::fs::read_to_string(&cfg.list_mode_file).await {
                    list.extend(
                        content
                            .lines()
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty() && !l.starts_with('#')),
                    );
                }
            }
            list.extend(cfg.start_urls.clone());
            for s in list {
                let rewritten = urls::rewrite(&s, &cfg.url_rewriting);
                push(state, &rewritten, 0, Discovery::List, &mut hosts);
            }
        }
    }
    hosts
}

fn start_urls(cfg: &SpiderConfig, mode: CrawlMode) -> Vec<String> {
    let mut v = cfg.start_urls.clone();
    if mode == CrawlMode::List {
        v.extend(cfg.list_mode_urls.clone());
    }
    v
}

async fn fetch_robots(fetcher: &Fetcher, origin: &str) -> RobotsTxt {
    let origin = origin.trim_end_matches('/');
    let mut url = format!("{origin}/robots.txt");
    let mut res = fetcher.fetch_one(&url, true).await;
    if !(200..300).contains(&res.status_code) {
        let alt = if origin.starts_with("https://") {
            origin.replacen("https://", "http://", 1)
        } else {
            origin.replacen("http://", "https://", 1)
        };
        url = format!("{alt}/robots.txt");
        res = fetcher.fetch_one(&url, true).await;
    }
    if std::env::var("SF_DEBUG").is_ok() {
        eprintln!(
            "[sf] robots request {} -> status {} err {:?}",
            url, res.status_code, res.error
        );
    }
    if (200..300).contains(&res.status_code) {
        let text = res
            .body
            .as_ref()
            .map(|b| String::from_utf8_lossy(b).to_string())
            .unwrap_or_default();
        let mut r = RobotsTxt::parse(&text);
        r.status_code = res.status_code;
        r
    } else {
        RobotsTxt {
            fetched: false,
            status_code: res.status_code,
            ..Default::default()
        }
    }
}

fn enqueue_sitemap(state: &mut State, url: &str, cfg: &SpiderConfig) {
    let resolved = if url.starts_with("http") {
        url.to_string()
    } else if let Some(start) = cfg.start_url() {
        Url::parse(start)
            .ok()
            .and_then(|b| b.join(url).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| url.to_string())
    } else {
        url.to_string()
    };
    if state.sitemaps.iter().any(|s| s.url == resolved) {
        return;
    }
    state.sitemaps.push(SitemapRow {
        url: resolved.clone(),
        ..Default::default()
    });
    state.pending_sitemaps.push_back(resolved);
}

fn handle_sitemap(
    cfg: &SpiderConfig,
    state: &mut State,
    url: &str,
    result: FetchResult,
    in_flight: &mut JoinSet<(String, FetchResult)>,
    budget: &mut u32,
) {
    let bytes = result.body.clone().unwrap_or_default();
    let parsed = sitemap::parse(&bytes, url, result.status_code, false);
    for row in state.sitemaps.iter_mut() {
        if row.url == url {
            *row = parsed.row.clone();
            break;
        }
    }
    if parsed.is_index {
        if *budget > 0 {
            for child in parsed.children {
                *budget -= 1;
                if !state.sitemaps.iter().any(|s| s.url == child) {
                    state.sitemaps.push(SitemapRow {
                        url: child.clone(),
                        ..Default::default()
                    });
                    state.pending_sitemaps.push_back(child);
                }
            }
        }
    } else {
        for u in &parsed.urls {
            let loc = urls::rewrite(&u.loc, &cfg.url_rewriting);
            *state.sitemap_urls.entry(loc.clone()).or_insert(0) += 1;
            if state.mode == CrawlMode::Sitemap {
                state.supplied.insert(loc.clone());
            }
            if cfg.crawl_sitemaps && !state.seen.contains(&loc) {
                let mut t = Task::new(&loc, 1, Discovery::Sitemap, TaskKind::Document);
                if let Some(host) = Url::parse(&loc)
                    .ok()
                    .and_then(|x| x.host_str().map(|h| h.to_string()))
                {
                    if let Some(robots) = state.robots.get(&host) {
                        let decision = robots.decision_for(&cfg.user_agent, &path_of(&loc));
                        if !decision.allowed {
                            t.blocked = cfg.robots_txt_mode != RobotsTxtMode::Ignore;
                        }
                    }
                }
                state.queued.push_back(t);
            }
        }
    }
    let _ = in_flight;
}

/// The content kind of a response.
///
/// `assumeHtml` is the Spider's escape hatch for servers that declare nothing: "Treats a
/// response as HTML when neither its Content-Type header nor a meta tag in it gives a type. A
/// declared type is never overridden." A declared type always wins, so this only widens the
/// last resort, where we currently guess from the URL extension.
/// The directory a crawl keeps its rendered screenshots in.
///
/// Named after the crawl's own output folder, so two crawls never share a file: the screenshot
/// name is the hash of the URL, and a shared directory made that hash collide across runs.
fn render_dir(cfg: &SpiderConfig) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cfg.output_folder.hash(&mut hasher);
    cfg.start_urls.hash(&mut hasher);
    std::env::temp_dir().join(format!("sf-rendered-{:x}", hasher.finish()))
}

fn classify(content_type: &Option<String>, url: &str, assume_html: bool) -> ContentKind {
    if let Some(ct) = content_type {
        let ct = ct.to_ascii_lowercase();
        if ct.contains("text/html") || ct.contains("application/xhtml") {
            return ContentKind::Html;
        }
        if ct.contains("text/css") {
            return ContentKind::Css;
        }
        if ct.contains("javascript") || ct.contains("ecmascript") {
            return ContentKind::JavaScript;
        }
        if ct.starts_with("image/") {
            return ContentKind::Image;
        }
        if ct.contains("application/pdf") {
            return ContentKind::Pdf;
        }
        if ct.contains("xml") {
            return ContentKind::Xml;
        }
        if ct.starts_with("video/") || ct.starts_with("audio/") {
            return ContentKind::Media;
        }
        if ct.contains("font")
            || ct.contains("woff")
            || ct.contains("truetype")
            || ct.contains("opentype")
        {
            return ContentKind::Font;
        }
        if ct.contains("application/json") || ct.contains("text/plain") {
            return ContentKind::Other;
        }
    }
    let path = urls::path_of(url).to_ascii_lowercase();
    let ext = path.rsplit('.').next().unwrap_or("");
    match ext {
        "html" | "htm" | "xhtml" | "php" | "asp" | "aspx" | "jsp" | "shtml" => ContentKind::Html,
        "css" => ContentKind::Css,
        "js" | "mjs" => ContentKind::JavaScript,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "ico" | "bmp" => {
            ContentKind::Image
        }
        "pdf" => ContentKind::Pdf,
        "xml" => ContentKind::Xml,
        "mp4" | "webm" | "ogg" | "mp3" | "wav" | "m4a" | "mov" => ContentKind::Media,
        "woff" | "woff2" | "ttf" | "otf" | "eot" => ContentKind::Font,
        "swf" => ContentKind::Plugin,
        "" => ContentKind::Html,
        // An extension we do not recognise is "no type given".
        _ if assume_html => ContentKind::Html,
        _ => ContentKind::Other,
    }
}

fn page_from(task: &Task, res: &FetchResult, cfg: &SpiderConfig) -> Page {
    let mut page = Page::new(&res.url);
    page.final_url = Some(res.final_url.clone());
    page.status_code = res.status_code;
    page.status = if res.status_text.is_empty() {
        crate::fetch::reason_phrase(res.status_code as u16)
    } else {
        res.status_text.clone()
    };
    page.content_type = res.content_type.clone();
    page.kind = classify(&res.content_type, &res.url, cfg.assume_html);
    if page.kind == ContentKind::Unknown {
        page.kind = match task.kind {
            TaskKind::Resource(k) => k,
            TaskKind::Document => ContentKind::Html,
        };
    }
    page.discovery = task.discovery;
    page.crawl_depth = task.depth;
    page.folder_depth = urls::folder_depth(&res.final_url);
    page.http_version = Some(res.http_version.clone());
    page.size_bytes = Some(res.body_len);
    page.transferred_bytes = Some(res.content_length_header.unwrap_or(res.body_len));
    // `extractResponseTime`: the Response Time column and the crawl-speed panel read this.
    page.response_time_ms = if cfg.extract_response_time {
        Some(res.response_time_ms)
    } else {
        None
    };
    page.is_https = res.url.starts_with("https://");
    let host = urls::host_of(&res.url);
    page.is_internal = cfg
        .start_url()
        .map(|s| {
            let start_host = urls::host_of(s);
            cfg.is_internal(
                &Url::parse(&res.url).unwrap_or_else(|_| Url::parse("http://invalid").unwrap()),
                &start_host,
            ) || host == start_host
        })
        .unwrap_or(true);
    if res.error.as_deref() == Some("Max Page Size Exceeded") {
        page.status = "Max Page Size Exceeded".into();
    }
    if cfg.extract_http_header {
        page.http_headers = res.headers.clone();
    }
    if cfg.extract_cookies {
        page.cookies = res
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
            .map(|(_, v)| v.split(';').next().unwrap_or("").to_string())
            .collect();
    }
    if cfg.extract_last_modified {
        page.last_modified = res.header("last-modified").map(|s| s.to_string());
    }
    let h = |name: &str| res.header(name).unwrap_or("").to_ascii_lowercase();
    if page.kind == ContentKind::Html {
        page.missing_hsts = page.is_https && h("strict-transport-security").is_empty();
        page.missing_csp = h("content-security-policy").is_empty();
        page.missing_x_content_type = !h("x-content-type-options").contains("nosniff");
        let xfo = h("x-frame-options");
        page.missing_x_frame = !(xfo.contains("deny") || xfo.contains("sameorigin"));
        let rp = h("referrer-policy");
        page.missing_referrer_policy = !(rp.contains("no-referrer-when-downgrade")
            || rp.contains("strict-origin-when-cross-origin")
            || rp.contains("no-referrer")
            || rp.contains("strict-origin"));
    }
    if page.kind == ContentKind::Image {
        if let Some(body) = &res.body {
            if let Some((w, h)) = crate::content::image_dimensions(body) {
                page.image_width = Some(w);
                page.image_height = Some(h);
            }
        }
    }
    if page.kind == ContentKind::Pdf {
        // `extractPDFInfo` fills the PDF columns; `storePDF` keeps the text, which is what the
        // word count and readability of a PDF are measured from. Both were parsed into nothing
        // before: the columns existed and were always empty.
        if let Some(body) = &res.body {
            if cfg.extract_pdf_info {
                page.pdf = crate::pdf::info(body);
            }
            if cfg.store_pdf {
                if let Some(text) = crate::pdf::text(body) {
                    page.pdf_text = Some(text.clone());
                    if cfg.extract_word_count {
                        page.word_count = Some(crate::content::word_count(&text));
                    }
                }
            }
            // `extractPDFLinks` reports and crawls the links inside a PDF. Without it the file is
            // still requested and reports a response code, but its links are ignored.
            if cfg.extract_pdf_links {
                page.pdf_links = crate::pdf::links(body, cfg.extract_pdf_link_text);
            }
        }
    }
    // The Spider sets the carbon figure only when it is extracting page size
    // (`crawlConfig.extractPageSize`), and it measures the transferred bytes of the HTML
    // document, not the decoded body length.
    if cfg.extract_page_size {
        let transferred = page.transferred_bytes.unwrap_or(res.body_len);
        let (grams, rating) = crate::content::carbon(transferred, cfg.green_web_host);
        page.carbon_grams = Some(grams);
        page.carbon_rating = Some(rating.to_string());
    }
    // HTTP Refresh header behaves like a meta refresh redirect
    if let Some(refresh) = res.header("refresh") {
        if let Some(target) = refresh.to_ascii_lowercase().split("url=").nth(1) {
            page.redirect_url = Some(target.trim().to_string());
            page.redirect_type = Some("HTTP Refresh".into());
        }
    }
    if task.kind == TaskKind::Document && (300..400).contains(&res.status_code) {
        page.redirect_url = res.header("location").map(|s| s.to_string());
        page.redirect_type = Some("HTTP".into());
    }
    if res.too_many_redirects {
        // A loop and a chain that is merely too long are different filters, so keep the
        // distinction the fetcher already made instead of flattening both to one status.
        let looped = res.status_text.eq_ignore_ascii_case("Redirect Loop");
        page.status = if looped {
            "Redirect Loop".into()
        } else {
            "Too Many Redirects".into()
        };
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(page.status.clone());
    }
    if res.hsts_redirect {
        page.status = "HSTS Policy".into();
        page.redirect_url = Some(res.final_url.clone());
        page.redirect_type = Some("HSTS".into());
        page.status_code = 307;
    }
    page
}

fn handle_result(
    cfg: &Arc<SpiderConfig>,
    state: &mut State,
    task: Task,
    res: FetchResult,
    extraction: Option<Extraction>,
) {
    let mut page = page_from(&task, &res, cfg);
    let blocked = task.blocked
        || state
            .robots
            .get(&urls::host_of(&res.url))
            .map(|r| !r.decision_for(&cfg.user_agent, &path_of(&res.url)).allowed)
            .unwrap_or(false);
    if blocked && cfg.robots_txt_mode != RobotsTxtMode::Ignore {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(indexability::REASON_BLOCKED.into());
    }
    // robots.txt blocking also affects whether a response was even requested
    if blocked && cfg.robots_txt_mode == RobotsTxtMode::Respect {
        // A blocked document has no response, and it is still an HTML document: without the
        // kind the blocked filters cannot tell an HTML block from a blocked resource.
        page.kind = match task.kind {
            TaskKind::Resource(k) => k,
            TaskKind::Document => ContentKind::Html,
        };
        page.status_code = 0;
        page.status = "Blocked by robots.txt".into();
    }

    let mut discovered_links: Vec<ExtractedLink> = Vec::new();
    if let Some(ex) = extraction {
        if let Some(err) = ex.language_check_error.clone() {
            let msg = format!("spelling/grammar: {err}");
            if !state.errors.contains(&msg) {
                state.errors.push(msg);
            }
        }
        discovered_links = apply_extraction(&mut page, &res, ex, cfg);
        if let Some(js) = page.js.as_ref() {
            let served_text_len = page.word_count.unwrap_or(0);
            page.has_js_content = js.word_count.unwrap_or(0) > served_text_len + 20;
        }
    }

    // a redirect: queue the target hop
    if (300..400).contains(&page.status_code) {
        if let Some(location) = page.redirect_url.clone() {
            if let Ok(base) = Url::parse(&res.url) {
                if let Ok(target) = base.join(&location) {
                    let target = urls::rewrite(&urls::normalize(&target), &cfg.url_rewriting);
                    page.redirect_url = Some(target.clone());
                    let hops = redirect_hops(state, &res.url);
                    if hops >= cfg.max_redirects_to_follow {
                        page.status = "Too Many Redirects".into();
                        page.indexability = Indexability::NonIndexable;
                        page.indexability_status = Some("Too Many Redirects".into());
                    } else {
                        state
                            .redirect_parent
                            .insert(target.clone(), res.url.clone());
                        if !state.seen.contains(&target) {
                            state.queued.push_back(Task {
                                url: target,
                                depth: task.depth + 1,
                                discovery: Discovery::Redirect,
                                kind: TaskKind::Document,
                                blocked: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // A supplied URL that redirects, by header or by meta refresh, is still the URL the user
    // asked about when it arrives.
    let supplied = state.supplied.contains(&task.url);
    if supplied {
        if let Some(target) = &page.redirect_url {
            state.supplied.insert(target.clone());
        }
    }

    let start_host = cfg
        .start_url()
        .and_then(|s| Url::parse(s).ok())
        .and_then(|u| u.host_str().map(str::to_string));

    // record & queue discovered links
    //
    // Only for a page in scope: an internal one, or one the user supplied. A URL the crawl found
    // on another site is requested so its response can be reported ("Check External Links"),
    // and the crawl does not continue from it. Without the check its scripts and links were
    // queued like any internal page's, and every external page reached that way queued its own,
    // so a crawl walked off the site it was asked to audit.
    let in_scope = page.is_internal || supplied;
    if in_scope && page.kind == ContentKind::Html && (200..300).contains(&page.status_code) {
        // `maxLinks`: "Most links read from one page, counting every type: hyperlinks, head
        // links, images, CSS, JavaScript, iframes. Links past it are neither stored nor crawled."
        if cfg.max_links_per_url > 0 && discovered_links.len() > cfg.max_links_per_url as usize {
            discovered_links.truncate(cfg.max_links_per_url as usize);
        }
        let rewriting = cfg.url_rewriting.is_active();
        for mut link in discovered_links {
            if rewriting {
                link.to = urls::rewrite(&link.to, &cfg.url_rewriting);
            }
            if let (Some(sh), Ok(parsed)) = (start_host.as_deref(), Url::parse(&link.to)) {
                link.is_internal = cfg.is_internal(&parsed, sh);
            }
            let discovery = discovery_for(&link);
            let store = should_store_link(cfg, &link, &page);
            if store {
                state.links.push(LinkRow {
                    from: page.address.clone(),
                    to: link.to.clone(),
                    link_type: link.link_type.clone(),
                    anchor: link.anchor.clone(),
                    alt: link.alt.clone(),
                    rel: link.rel.clone(),
                    target: link.target.clone(),
                    follow: link.follow,
                    is_internal: link.is_internal,
                    is_javascript: link.is_javascript,
                    position: link.position.clone(),
                    fragment: link.fragment.clone(),
                });
            }
            if let Some(kind) = should_crawl_link(cfg, &link, &page, state) {
                queue_link(cfg, state, &link, kind, discovery, task.depth + 1);
            }
        }
    }

    // `extractPDFLinks`: a PDF's own hyperlinks are outlinks of that URL, so they are stored and
    // crawled like any other. They arrive here rather than through `discovered_links` because
    // that path is the markup extractor, which only runs for HTML.
    if in_scope && !page.pdf_links.is_empty() {
        for l in page.pdf_links.clone() {
            let resolved = Url::parse(&page.address)
                .ok()
                .and_then(|b| crate::urls::resolve(&b, &l.target, false));
            let Some(target) =
                resolved.map(|u| urls::rewrite(&crate::urls::normalize(&u), &cfg.url_rewriting))
            else {
                continue;
            };
            let internal = match (start_host.as_deref(), Url::parse(&target)) {
                (Some(sh), Ok(parsed)) => cfg.is_internal(&parsed, sh),
                _ => false,
            };
            state.links.push(LinkRow {
                from: page.address.clone(),
                to: target.clone(),
                link_type: "PDF Link".into(),
                anchor: l.text.clone(),
                alt: None,
                rel: None,
                target: None,
                follow: true,
                is_internal: internal,
                is_javascript: false,
                position: "pdf".into(),
                fragment: None,
            });
            if internal && cfg.crawl_internal_links || !internal && cfg.crawl_external_links {
                let link = ExtractedLink {
                    to: target,
                    link_type: "Hyperlink".into(),
                    follow: true,
                    is_internal: internal,
                    ..Default::default()
                };
                queue_link(
                    cfg,
                    state,
                    &link,
                    TaskKind::Document,
                    Discovery::Link,
                    task.depth + 1,
                );
            }
        }
    }

    if page.kind == ContentKind::Html && (200..300).contains(&page.status_code) {
        // A meta refresh is followed like a redirect: its target is visited even when no link
        // points at it. `crawlMetaRefresh` decides whether it is followed at all.
        if let Some(target) = page.redirect_url.clone() {
            if page.redirect_type.as_deref() == Some("Meta Refresh") {
                queue_meta_refresh_target(cfg, state, &page, &target, task.depth + 1);
            }
        }
    }

    state.order.push(page.address.clone());
    state.pages.insert(page.address.clone(), page);
}

fn discovery_for(link: &ExtractedLink) -> Discovery {
    match link.link_type.as_str() {
        "Image" => Discovery::Image,
        "CSS" | "JavaScript" | "Font" | "Media" | "Video" | "Audio" | "SWF" => Discovery::Resource,
        "Iframe" => Discovery::Iframe,
        "HTML Canonical" => Discovery::Canonical,
        "HTML Hreflang" => Discovery::Hreflang,
        "HTML Rel Next" => Discovery::Pagination,
        "AMPHTML" => Discovery::Amp,
        "Uncrawlable" => Discovery::JavaScript,
        _ => Discovery::Link,
    }
}

fn should_store_link(cfg: &SpiderConfig, link: &ExtractedLink, page: &Page) -> bool {
    match link.link_type.as_str() {
        "Hyperlink" => {
            if link.is_internal {
                cfg.store_internal_links
            } else {
                cfg.store_external_links
            }
        }
        "Image" => cfg.store_images,
        "CSS" => cfg.store_css,
        "JavaScript" => cfg.store_javascript,
        "Media" | "Video" | "Audio" => cfg.store_media,
        "Iframe" => cfg.store_iframes,
        "SWF" => cfg.store_swf,
        "HTML Canonical" => cfg.store_canonicals,
        "HTML Hreflang" => cfg.store_hreflang,
        "HTML Rel Next" => cfg.store_rel_next_prev,
        "AMPHTML" => cfg.store_amp,
        // `storeUncrawlableLinks`: "Stores URLs found where search engines do not follow links".
        // The "Pages With Uncrawlable Internal Outlinks" filter reads these rows, so turning it
        // off empties that filter - which is what the key is documented to do.
        "Uncrawlable" => cfg.store_uncrawlable_links,
        _ => {
            let _ = page;
            true
        }
    }
}

fn should_crawl_link(
    cfg: &SpiderConfig,
    link: &ExtractedLink,
    page: &Page,
    state: &State,
) -> Option<TaskKind> {
    if !page.follow && !link.is_internal {
        return None;
    }
    match link.link_type.as_str() {
        "Hyperlink" => {
            if link.is_internal {
                if !cfg.crawl_internal_links {
                    return None;
                }
                if !link.follow && !cfg.follow_internal_no_follow {
                    return None;
                }
                Some(TaskKind::Document)
            } else {
                if !cfg.crawl_external_links {
                    return None;
                }
                if !link.follow && !cfg.follow_external_no_follow {
                    return None;
                }
                Some(TaskKind::Document)
            }
        }
        "Image" => cfg
            .crawl_images
            .then_some(TaskKind::Resource(ContentKind::Image)),
        "CSS" | "Font" => cfg
            .crawl_css
            .then_some(TaskKind::Resource(ContentKind::Css)),
        "JavaScript" => cfg
            .crawl_javascript
            .then_some(TaskKind::Resource(ContentKind::JavaScript)),
        "Media" | "Video" | "Audio" => cfg
            .crawl_media
            .then_some(TaskKind::Resource(ContentKind::Media)),
        "Iframe" => cfg
            .crawl_iframes
            .then_some(TaskKind::Resource(ContentKind::Html)),
        "SWF" => cfg
            .crawl_swf
            .then_some(TaskKind::Resource(ContentKind::Plugin)),
        // A PDF linked from a page is a document the Spider follows like any other URL: the
        // Internal tab has a PDF filter (`INTERNAL_PDF`), so it has to appear there. There is
        // no separate PDF crawl flag - `extract.rs` tags the link `PDF`, and without an arm
        // here it fell into the catch-all and was never requested, which left that filter
        // permanently empty.
        "PDF" => {
            if link.is_internal {
                cfg.crawl_internal_links.then_some(TaskKind::Document)
            } else {
                cfg.crawl_external_links.then_some(TaskKind::Document)
            }
        }
        "HTML Canonical" => cfg.crawl_canonicals.then_some(TaskKind::Document),
        "HTML Hreflang" => cfg.crawl_hreflang.then_some(TaskKind::Document),
        "HTML Rel Next" => cfg.crawl_rel_next_prev.then_some(TaskKind::Document),
        "AMPHTML" => cfg.crawl_amp.then_some(TaskKind::Document),
        "Uncrawlable" => None,
        _ => {
            let _ = state;
            None
        }
    }
}

/// Queue a URL discovered outside the markup's links: the target of a meta refresh.
///
/// The Spider follows a meta refresh as a redirect, so the target is crawled even when nothing
/// links to it. Only the gates in `queue_link` apply; there is no `ExtractedLink` to inspect.
fn queue_meta_refresh_target(
    cfg: &SpiderConfig,
    state: &mut State,
    page: &Page,
    target: &str,
    depth: i32,
) {
    if target.is_empty() || !cfg.crawl_meta_refresh {
        return;
    }
    let target = urls::rewrite(target, &cfg.url_rewriting);
    let target = target.as_str();
    if state.seen.contains(target) || state.queued_urls.contains(target) {
        return;
    }
    let internal = match (
        cfg.start_url()
            .and_then(|s| Url::parse(s).ok())
            .and_then(|u| u.host_str().map(str::to_string)),
        Url::parse(target),
    ) {
        (Some(sh), Ok(parsed)) => cfg.is_internal(&parsed, &sh),
        _ => true,
    };
    if !internal {
        return;
    }
    if !cfg.should_include_url(target) {
        return;
    }
    if !cfg.crawl_outside_start_folder {
        let start = cfg.start_url().unwrap_or("");
        if !start.is_empty()
            && !urls::is_start_folder(target, start)
            && !cfg.check_links_outside_folder
        {
            return;
        }
    }
    if let Some(robots) = Url::parse(target)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .and_then(|host| state.robots.get(&host))
    {
        if !robots
            .decision_for(&cfg.user_agent, &path_of(target))
            .allowed
        {
            return;
        }
    }
    // `seen` is *not* touched here: the worker loop inserts the URL when it dequeues the task,
    // and inserting it twice made the loop skip the task as already handled.
    state.queued_urls.insert(target.to_string());
    state.queued.push_back(Task::new(
        target,
        depth,
        Discovery::MetaRefresh,
        TaskKind::Document,
    ));
    let _ = page;
}

fn queue_link(
    cfg: &SpiderConfig,
    state: &mut State,
    link: &ExtractedLink,
    kind: TaskKind,
    discovery: Discovery,
    depth: i32,
) {
    let url = link.to.clone();
    if url.is_empty() || state.seen.contains(&url) || state.queued_urls.contains(&url) {
        return;
    }
    if url.chars().count() > cfg.max_url_length as usize {
        return;
    }
    if cfg.limit_max_folder_depth && urls::folder_depth(&url) > cfg.max_folder_depth as i32 {
        return;
    }
    if cfg.limit_max_num_query_strings && urls::query_count(&url) > cfg.max_num_query_strings {
        return;
    }
    if cfg.limit_search_depth && depth > cfg.search_depth_limit as i32 && kind == TaskKind::Document
    {
        return;
    }
    if cfg.limit_crawl_total && (state.seen.len() as u32) >= cfg.crawl_total_limit {
        return;
    }
    // The two limits count *admitted* URLs. Checking them against a set that still contains
    // duplicates (a page linking a target twice, or two parents linking it before either is
    // dequeued) exhausted the budget early and dropped a URL that should have been crawled.
    if cfg.limit_crawl_per_depth
        && state.depth_counts.get(&depth).copied().unwrap_or(0) >= cfg.crawl_per_depth_limit
    {
        return;
    }
    if cfg.limit_per_subdomain && per_subdomain_count(state, &url) >= cfg.per_subdomain_limit {
        return;
    }
    if !cfg.should_include_url(&url) {
        return;
    }
    let internal = link.is_internal;
    if !internal && !cfg.crawl_external_links {
        return;
    }
    if internal && !cfg.crawl_outside_start_folder {
        let start = cfg.start_url().unwrap_or("");
        if !start.is_empty()
            && !urls::is_start_folder(&url, start)
            && !cfg.check_links_outside_folder
        {
            return;
        }
    }
    let mut task = Task::new(&url, depth, discovery, kind);
    if let Some(host) = Url::parse(&url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
    {
        if let Some(robots) = state.robots.get(&host) {
            let decision = robots.decision_for(&cfg.user_agent, &path_of(&url));
            if !decision.allowed {
                match cfg.robots_txt_mode {
                    RobotsTxtMode::Respect => {
                        // record a blocked row without requesting it
                        let mut page = Page::new(&url);
                        // A blocked document is still an HTML document. Without the kind the
                        // blocked-vs-blocked-resource filters cannot be told apart.
                        page.kind = match kind {
                            TaskKind::Resource(k) => k,
                            TaskKind::Document => ContentKind::Html,
                        };
                        if matches!(kind, TaskKind::Document) {
                            page.content_type = Some("text/html".into());
                        }
                        page.status_code = 0;
                        page.status = "Blocked by robots.txt".into();
                        page.indexability = Indexability::NonIndexable;
                        page.indexability_status = Some(indexability::REASON_BLOCKED.into());
                        page.discovery = discovery;
                        page.crawl_depth = depth;
                        page.is_internal = internal;
                        page.matched_robots_line = decision.matched_line.clone();
                        // `showInternalBlockedByRobots` / `showExternalBlockedByRobots`: false
                        // leaves a blocked URL out of every tab. It is still marked seen, or it
                        // would be queued again from the next page that links to it.
                        let visible = if internal {
                            cfg.show_internal_blocked_by_robots
                        } else {
                            cfg.show_external_blocked_by_robots
                        };
                        if visible {
                            state.order.push(page.address.clone());
                            state.pages.insert(page.address.clone(), page);
                        }
                        state.seen.insert(url);
                        return;
                    }
                    RobotsTxtMode::IgnoreAndReport => task.blocked = true,
                    RobotsTxtMode::Ignore => {}
                }
            } else if let Some(delay) = decision.crawl_delay {
                // handled by the fetcher's per-host delay registration
                let _ = delay;
            }
        }
    }
    // One admission, counted once. Every gate above has passed and `queued_urls` guarantees
    // this URL was not already admitted, so the counters describe distinct URLs.
    if state.queued_urls.insert(url.clone()) {
        *state.depth_counts.entry(depth).or_insert(0) += 1;
        *state
            .subdomain_counts
            .entry(urls::host_of(&url))
            .or_insert(0) += 1;
    }
    state.queued.push_back(task);
}

fn per_subdomain_count(state: &State, url: &str) -> u32 {
    state
        .subdomain_counts
        .get(&urls::host_of(url))
        .copied()
        .unwrap_or(0)
}

fn path_of(url: &str) -> String {
    let path = urls::path_of(url);
    if path.is_empty() {
        "/".into()
    } else {
        path
    }
}

fn redirect_hops(state: &State, url: &str) -> u32 {
    let mut hops = 0;
    let mut current = url.to_string();
    let mut seen = HashSet::new();
    while let Some(parent) = state.redirect_parent.get(&current) {
        if !seen.insert(parent.clone()) {
            break;
        }
        hops += 1;
        current = parent.clone();
        if hops > 50 {
            break;
        }
    }
    hops
}

/// True when the served markup contained an opening tag for `tag`.
fn source_has_element(ex: &Extraction, tag: &str) -> bool {
    !ex.source_missing.iter().any(|t| t == tag)
}

fn apply_extraction(
    page: &mut Page,
    res: &FetchResult,
    ex: Extraction,
    cfg: &SpiderConfig,
) -> Vec<ExtractedLink> {
    if cfg.extract_page_title {
        page.titles = ex.titles.clone();
        page.title_width = ex.titles.first().map(|t| urls::title_pixel_width(t));
        page.title_outside_head = ex.title_outside_head;
    }
    if cfg.extract_meta_description {
        page.meta_descriptions = ex.meta_descriptions.clone();
        page.meta_description_width = ex
            .meta_descriptions
            .first()
            .map(|d| urls::description_pixel_width(d));
        page.description_outside_head = ex.meta_description_outside_head;
    }
    if cfg.extract_meta_keywords {
        page.meta_keywords = ex.meta_keywords.clone();
    }
    if cfg.extract_h1 {
        page.h1 = ex.h1.clone();
        page.h1_alt_text = ex.alt_text_in_h1;
        page.h1_non_sequential = ex.h1_non_sequential;
    }
    if cfg.extract_h2 {
        page.h2 = ex.h2.clone();
        page.h2_non_sequential = ex.h2_non_sequential;
    }
    if cfg.extract_meta_robots {
        page.meta_robots = ex.meta_robots.clone();
    }
    if cfg.extract_x_robots_tag {
        page.x_robots = res
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("x-robots-tag"))
            .map(|(_, v)| v.clone())
            .collect();
    }
    page.canonical_html = ex.canonical_html.clone();
    page.canonical_http = res
        .headers
        .iter()
        .filter(|(k, v)| {
            k.eq_ignore_ascii_case("link") && v.to_ascii_lowercase().contains("rel=\"canonical\"")
        })
        .filter_map(|(_, v)| {
            let lower = v.to_ascii_lowercase();
            let start = lower.find("rel=\"canonical\"")?;
            let rest = &v[start..];
            let after = rest.split('>').next()?;
            let href_start = after.find('<')?;
            Some(after[href_start + 1..].to_string())
        })
        .collect();
    page.canonical_is_relative = ex.canonical_relative;
    page.canonical_outside_head = ex.canonical_outside_head;
    page.canonical_invalid_attributes = ex.canonical_invalid_attributes;
    // `storeHreflang`: "The Hreflang tab needs it". There is no separate extract switch in the
    // distribution's configuration; the key that fills the tab is this one.
    if cfg.store_hreflang {
        page.hreflang = ex.hreflang.clone();
    }
    page.amphtml = ex.amphtml.clone();
    // `storeMobileAltLinks`: "The Mobile Alternate Link filter needs it."
    if cfg.store_mobile_alternate {
        page.mobile_alternate = ex.mobile_alternate.clone();
    }
    // `storeRelNextPrev` has to gate the page fields, not just the link rows: the extracted
    // description says "The Pagination tab, respectRelNextPrev and
    // ignorePaginatedUrlsForDuplicateFilters need it." Copying them unconditionally meant
    // turning the option off left the Pagination tab populated and both dependent options
    // still working.
    if cfg.store_rel_next_prev {
        page.rel_next = ex.rel_next.clone();
        page.rel_prev = ex.rel_prev.clone();
    }
    // `storeMetaRefresh` decides whether the refresh is kept on the page. The redirect it
    // describes is still reported: that comes from the same element, and losing it would hide
    // a redirection the Response Codes tab has to show.
    let refresh = ex.meta_refresh.clone();
    page.meta_refresh = if cfg.store_meta_refresh {
        refresh.clone()
    } else {
        None
    };
    // A meta refresh or a script-based redirect is a redirection the response-code tab
    // reports, distinct from a 3xx. HTTP redirects already set their own type above.
    if !res.is_redirect() {
        let base = url::Url::parse(&page.address).ok();
        // The refresh is always recorded as the redirect it is, which is what the Redirect Type
        // and Redirect URL columns report. Whether the target is *followed* is
        // `crawlMetaRefresh`, applied where the target is queued.
        if let Some(refresh) = refresh.clone() {
            page.redirect_type = Some("Meta Refresh".into());
            page.redirect_url = crate::indexability::meta_refresh_target(&refresh)
                .and_then(|t| {
                    base.as_ref()
                        .and_then(|b| crate::urls::resolve(b, &t, false))
                })
                .map(|u| crate::urls::normalize(&u))
                .or_else(|| page.redirect_url.clone());
        } else if let Some(target) = ex.js_redirect.clone() {
            page.redirect_type = Some("JavaScript".into());
            page.redirect_url = base
                .as_ref()
                .and_then(|b| crate::urls::resolve(b, &target, false))
                .map(|u| crate::urls::normalize(&u));
        }
    }
    page.html_lang = ex.html_lang.clone();
    page.meta_fragment_tag = ex.meta_fragment;
    page.hreflang_outside_head = ex.hreflang_outside_head;
    page.viewport = ex.viewport.clone();
    if cfg.extract_social_meta_tags {
        page.social = ex.social.clone();
    }
    page.meta_robots_outside_head = ex.meta_robots_outside_head;
    page.structured_data_types = ex.structured_data_types.clone();
    page.structured_data_raw = ex.structured_data_raw.clone();
    page.sd_parse_errors = ex.sd_parse_errors;
    page.sd_microdata = ex.microdata.clone();
    page.sd_rdfa = ex.sd_rdfa;
    let sd = crate::sd_validate::evaluate(&ex.structured_data_raw, &ex.microdata);
    page.sd_schema_errors = sd.schema_errors;
    page.sd_schema_warnings = sd.schema_warnings;
    page.sd_google_errors = sd.google_errors;
    page.sd_google_warnings = sd.google_warnings;
    page.sd_google_features = ex.sd_google_features.clone();
    page.images = ex.images.clone();
    page.images_count = ex.images_count;
    page.background_images = ex.background_images;
    page.background_image_urls = ex.background_image_urls.clone();
    page.has_object_embed = ex.has_object_embed;
    page.doctype_ok = ex.doctype_ok;
    page.html_amp_attr = ex.html_amp_attr;
    page.has_amp_script = ex.has_amp_script;
    page.has_amp_boilerplate = ex.has_amp_boilerplate;
    page.has_meta_charset = ex.has_meta_charset;
    page.amp_disallowed = ex.amp_disallowed.clone();
    page.forms = ex.forms.clone();
    // `extractForms`: the Security filters on forms (`SECURITY_FORM_URL_INSECURE`,
    // `SECURITY_FORM_ON_HTTP_PAGE`) need the form count. It defaulted to true and was never
    // read, so turning it off did nothing.
    page.forms_count = if cfg.extract_forms {
        ex.forms.len() as u32
    } else {
        0
    };
    page.empty_anchor_tags = ex.empty_anchor_tags;
    page.has_js_links = ex.has_js_links;
    page.js_count = ex.js_count;
    page.iframe_count = ex.iframe_count;
    page.iframes_missing_title = ex.iframes_missing_title;
    page.iframe_titles = ex.iframe_titles.clone();
    page.js_count = ex.js_count;
    page.css_count = ex.css_count;
    page.mixed_content = ex.mixed_content;
    page.insecure_form_url = ex.insecure_form_url;
    page.unsafe_cross_origin_links = ex.unsafe_cross_origin_links;
    page.protocol_relative_links = ex.protocol_relative;
    // Browsers and the HTML parser insert an implied <head>, so the parsed tree always
    // has one. The Spider reports what the *served* markup contained, so check the source.
    page.missing_head = !source_has_element(&ex, "head");
    page.missing_body = !source_has_element(&ex, "body");
    page.multiple_heads = ex.source_head_count > 1;
    page.head_not_first = ex.head_not_first;
    page.multiple_bodies = ex.source_body_count > 1;
    page.invalid_head_elements = ex.invalid_head_elements.clone();
    page.bookmarks = ex.bookmarks.clone();
    if cfg.extract_word_count {
        page.word_count = Some(crate::content::word_count(&ex.text));
    }
    if cfg.extract_text_to_code_ratio {
        page.text_ratio = Some(crate::content::text_to_code_ratio(ex.text_len, ex.html_len));
    }
    if cfg.extract_readability {
        let score = crate::content::flesch_reading_ease(&ex.text);
        page.readability = Some(score);
        page.sentences = Some(crate::content::sentence_count(&ex.text));
        let words = page.word_count.unwrap_or(1).max(1) as f64;
        page.words_per_sentence = Some(words / crate::content::sentence_count(&ex.text) as f64);
    }
    page.lorem_ipsum_count = crate::content::lorem_ipsum_count(&ex.text);
    page.spelling_errors = ex.spelling_errors;
    page.grammar_errors = ex.grammar_errors;
    page.total_language_errors = match (ex.spelling_errors, ex.grammar_errors) {
        (Some(s), Some(g)) => Some(s.saturating_add(g)),
        (Some(s), None) => Some(s),
        (None, Some(g)) => Some(g),
        (None, None) => None,
    };
    page.language_errors = ex.language_errors.clone();
    page.language_check_error = ex.language_check_error.clone();
    page.language = Some(
        ex.html_lang
            .clone()
            .or_else(|| ex.checked_language.clone())
            .unwrap_or_else(|| "unknown".to_string()),
    );
    if hashes(cfg) || cfg.enable_near_duplicates {
        // `extractHashValue` is "an MD5 of each page, of its rendered HTML when crawlerMode is
        // RENDER". Hashing the served body always made the two modes produce the same hash, so
        // a page whose DOM JavaScript rewrites compared equal to its unrendered self.
        let source: Option<Vec<u8>> = match (cfg.crawler_mode, &ex.rendered_html) {
            (crate::config::CrawlerMode::Render, Some(rendered)) => {
                Some(rendered.as_bytes().to_vec())
            }
            _ => res.body.clone(),
        };
        if let Some(bytes) = source {
            page.hash = Some(crate::content::md5_hex(&bytes));
        }
    }
    if cfg.enable_near_duplicates {
        page.near_dup_hash = Some(crate::minhash::signature(ex.text.trim()));
    }
    if cfg.store_html {
        if let Some(body) = &res.body {
            page.html = Some(String::from_utf8_lossy(body).to_string());
        }
    }
    if let Some(rendered) = &ex.rendered_html {
        page.rendered_html = Some(rendered.clone());
    }
    page.extraction = ex.custom.clone();
    page.custom_search_counts = ex.custom_search.clone();
    page.custom_js = ex.custom_js.clone();
    page.heading_sequence = ex.heading_sequence.clone();
    page.js = ex.js.clone();
    if cfg.store_rendered_html {
        // rendered HTML is stored by the renderer when configured
    }
    ex.links
}

fn finalize(crawl: &mut Crawl, cfg: &SpiderConfig) {
    // indexability (needs extracted directives & canonicals)
    let mut by_url: HashMap<String, usize> = HashMap::new();
    for (i, p) in crawl.pages.iter().enumerate() {
        by_url.insert(p.address.clone(), i);
    }
    // redirect chains: follow redirect_url only, so a self-canonical never looks like a loop
    for i in 0..crawl.pages.len() {
        let address = crawl.pages[i].address.clone();
        let mut chain = vec![address.clone()];
        let mut cursor = address.clone();
        let mut seen = HashSet::new();
        while let Some(next) = crawl
            .pages
            .iter()
            .find(|p| p.address == cursor)
            .and_then(|p| p.redirect_url.clone())
        {
            let next = resolve(&cursor, &next);
            if !seen.insert(next.clone()) || chain.len() > 20 {
                chain.push(next);
                break;
            }
            chain.push(next.clone());
            cursor = next.clone();
            if !by_url.contains_key(&cursor) {
                break;
            }
        }
        crawl.pages[i].redirect_chain = chain;
    }

    // sitemap membership
    for p in &mut crawl.pages {
        p.sitemap_count = crawl
            .sitemap_locations
            .get(&p.address)
            .copied()
            .unwrap_or(0);
        p.in_sitemap = p.sitemap_count > 0;
    }

    // image statuses
    let mut image_status: HashMap<String, (i32, Option<u64>, Option<String>)> = HashMap::new();
    for p in &crawl.pages {
        if p.kind == ContentKind::Image {
            image_status.insert(
                p.address.clone(),
                (p.status_code, p.size_bytes, p.content_type.clone()),
            );
        }
    }
    for p in &mut crawl.pages {
        for img in &mut p.images {
            if let Some((status, size, ct)) = image_status.get(&img.src) {
                img.status_code = Some(*status);
                img.size_bytes = *size;
                img.content_type = ct.clone();
            }
        }
    }

    for p in &mut crawl.pages {
        p.crawl_timestamp = crawl.meta.started_at.clone();
    }

    // occurrence counts for the title/description/heading tabs
    let mut title_counts: HashMap<String, u32> = HashMap::new();
    let mut desc_counts: HashMap<String, u32> = HashMap::new();
    let mut h1_counts: HashMap<String, u32> = HashMap::new();
    let mut h2_counts: HashMap<String, u32> = HashMap::new();
    for p in &crawl.pages {
        if p.kind != ContentKind::Html {
            continue;
        }
        if let Some(t) = p.titles.first() {
            *title_counts.entry(t.clone()).or_insert(0) += 1;
        }
        if let Some(d) = p.meta_descriptions.first() {
            *desc_counts.entry(d.clone()).or_insert(0) += 1;
        }
        if let Some(h) = p.h1.first() {
            *h1_counts.entry(h.clone()).or_insert(0) += 1;
        }
        if let Some(h) = p.h2.first() {
            *h2_counts.entry(h.clone()).or_insert(0) += 1;
        }
    }
    for p in &mut crawl.pages {
        p.title_occurrences = p
            .titles
            .first()
            .and_then(|t| title_counts.get(t))
            .copied()
            .unwrap_or(0);
        p.description_occurrences = p
            .meta_descriptions
            .first()
            .and_then(|d| desc_counts.get(d))
            .copied()
            .unwrap_or(0);
        p.h1_occurrences =
            p.h1.first()
                .and_then(|h| h1_counts.get(h))
                .copied()
                .unwrap_or(0);
        p.h2_occurrences =
            p.h2.first()
                .and_then(|h| h2_counts.get(h))
                .copied()
                .unwrap_or(0);
    }

    // indexability after everything is known
    for p in &mut crawl.pages {
        let blocked = p.indexability_status.as_deref() == Some(indexability::REASON_BLOCKED);
        let address = p.address.clone();
        indexability::apply(p, cfg, blocked, &address);
    }

    // hreflang return links
    let hreflang_map: HashMap<String, Vec<(String, String)>> = crawl
        .pages
        .iter()
        .filter(|p| !p.hreflang.is_empty())
        .map(|p| {
            (
                p.address.clone(),
                p.hreflang
                    .iter()
                    .map(|h| (h.lang.clone(), h.url.clone()))
                    .collect(),
            )
        })
        .collect();
    for i in 0..crawl.pages.len() {
        let address = crawl.pages[i].address.clone();
        let mut returns = Vec::new();
        for (other, entries) in &hreflang_map {
            if other == &address {
                continue;
            }
            if entries.iter().any(|(_, u)| resolve(other, u) == address) {
                returns.push(other.clone());
            }
        }
        crawl.pages[i].hreflang_return_links = returns;
    }

    // `autoAnalyse` is "When true, crawl analysis runs automatically at the end of a crawl. When
    // false (the default) the filters and columns it populates stay empty until someone starts
    // analysis". Nothing read the flag and the field defaulted to `true`, so the setting could
    // never turn analysis off.
    //
    // The issue tags a *page* carries are what the Spider's per-URL filters read; the analysis
    // pass is what fills in the cross-page findings and the duplicate groups. Without it those
    // columns and filters are empty, exactly as the description says.
    if cfg.crawl_analysis {
        issues::analyze(crawl, cfg);
    } else {
        issues::analyze_pages_only(crawl, cfg);
    }

    // respect noindex / canonicals / rel=prev like the Spider's advanced options.
    //
    // `respectRelNextPrev` is documented as "as respectNoindex, for URLs with a rel=\"prev\",
    // that is every paginated page but the first. Needs storeRelNextPrev." It was declared in
    // the config and never read, so the option did nothing.
    if cfg.respect_noindex || cfg.respect_canonicals || cfg.respect_rel_next_prev {
        crawl.pages.retain(|p| {
            let reason = p.indexability_status.as_deref();
            if cfg.respect_noindex && reason == Some(indexability::REASON_NOINDEX) {
                return false;
            }
            if cfg.respect_canonicals && reason == Some(indexability::REASON_CANONICALISED) {
                return false;
            }
            if cfg.respect_rel_next_prev && !p.rel_prev.is_empty() {
                return false;
            }
            true
        });
        let alive: HashSet<String> = crawl.pages.iter().map(|p| p.address.clone()).collect();
        crawl
            .links
            .retain(|l| alive.contains(&l.from) && (alive.contains(&l.to) || !l.is_internal));
    }

    // overview numbers
    let internal: Vec<&Page> = crawl.pages.iter().filter(|p| p.is_internal).collect();
    crawl.meta.urls_encountered = crawl.pages.len() as u32;
    crawl.meta.urls_crawled = crawl.pages.iter().filter(|p| p.status_code > 0).count() as u32;
    crawl.meta.internal_urls = internal.len() as u32;
    crawl.meta.external_urls = crawl.pages.iter().filter(|p| !p.is_internal).count() as u32;
    // Indexability is an HTML question: a stylesheet, a script or an image is not "indexable",
    // and the Spider leaves that column empty for resources. Counting every internal page made
    // the report's KPI read "6 indexable, 1 non-indexable" on a site with three HTML pages,
    // while the indexability chart beside it showed 2 and 1 from the HTML set.
    crawl.meta.indexable_urls = internal
        .iter()
        .filter(|p| p.indexability == Indexability::Indexable)
        .count() as u32;
    crawl.meta.non_indexable_urls = internal
        .iter()
        .filter(|p| p.indexability == Indexability::NonIndexable)
        .count() as u32;
    crawl.meta.total_size_bytes = crawl.pages.iter().filter_map(|p| p.size_bytes).sum();
    crawl.meta.blocked_internal = internal
        .iter()
        .filter(|p| p.indexability_status.as_deref() == Some(indexability::REASON_BLOCKED))
        .count() as u32;
    crawl.meta.blocked_external = crawl
        .pages
        .iter()
        .filter(|p| {
            !p.is_internal && p.indexability_status.as_deref() == Some(indexability::REASON_BLOCKED)
        })
        .count() as u32;

    let _ = spec::spec_summary();
}

fn resolve(base: &str, href: &str) -> String {
    Url::parse(base)
        .ok()
        .and_then(|b| b.join(href).ok())
        .map(|u| urls::normalize(&u))
        .unwrap_or_else(|| href.to_string())
}

/// Summary used by the CLI progress line and the MCP crawl-progress tool.
pub fn summary_line(crawl: &Crawl) -> String {
    let issues = crawl.issue_counts();
    let high = issues
        .iter()
        .filter(|(k, _)| {
            spec::issue(k)
                .map(|i| i.priority == "HIGH")
                .unwrap_or(false)
        })
        .count();
    format!(
        "{} URLs, {} internal, {} indexable, {} issues ({} high priority)",
        crawl.meta.urls_encountered,
        crawl.meta.internal_urls,
        crawl.meta.indexable_urls,
        issues.len(),
        high
    )
}

/// Issue counts for the dashboard.
pub fn issue_summary(crawl: &Crawl) -> BTreeMap<String, u32> {
    crawl.issue_counts()
}
