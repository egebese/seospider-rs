//! Behavioural gate, part 5: hreflang, AMP, and the render-only JavaScript family.
//!
//! hreflang and AMP are HTTP fixtures. The JavaScript group compares served HTML against the
//! rendered DOM, so it injects a `JsInfo` — the struct the CDP renderer fills — instead of
//! launching Chrome for every case.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, JsInfo, Page};
use std::collections::HashMap;
use std::sync::Arc;

type Site = Vec<(&'static str, &'static str, String)>;

async fn serve(site: Site) -> String {
    let table: Arc<HashMap<String, (&'static str, String)>> = Arc::new(
        site.into_iter()
            .map(|(p, ct, body)| (p.to_string(), (ct, body)))
            .collect(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .fallback(move |req: axum::extract::Request| {
            let table = table.clone();
            async move {
                let path = req.uri().path().to_string();
                let base = format!(
                    "http://{}",
                    req.headers()
                        .get("host")
                        .and_then(|h| h.to_str().ok())
                        .unwrap_or("127.0.0.1")
                );
                match table.get(&path) {
                    Some((ct, body)) => axum::response::Response::builder()
                        .header("content-type", *ct)
                        .body(axum::body::Body::from(body.replace("BASE", &base)))
                        .unwrap(),
                    None => axum::response::Response::builder()
                        .status(404)
                        .header("content-type", "text/html")
                        .body(axum::body::Body::from(
                            "<html><head><title>Not found</title></head><body><h1>Not found</h1></body></html>"
                                .to_string(),
                        ))
                        .unwrap(),
                }
            }
        })
        .with_state(());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

async fn crawl_site_with(site: Site, tweak: impl FnOnce(&mut SpiderConfig)) -> (Crawl, String) {
    let base = serve(site).await;
    let mut cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    (crawl::run(cfg, CrawlMode::Spider, None).await, base)
}

async fn crawl_site(site: Site) -> (Crawl, String) {
    crawl_site_with(site, |_| {}).await
}

const COPY: &str = "<p>This paragraph exists so the page has enough words to clear the low \
content filter, and it says nothing interesting about anything at all.</p>";

fn clean() -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/clean"></head><body><h1>Fixture page</h1>{COPY}
<a href="BASE/">Home</a></body></html>"#
    )
}

// ------------------------------------------------------------------ hreflang

#[tokio::test]
async fn hreflang_annotation_families_fire() {
    let (crawl, base) = crawl_site_with(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/no-self">No self</a><a href="BASE/bad-code">Bad code</a>
<a href="BASE/multi-entry">Multiple</a><a href="BASE/broken">Non 200</a>
<a href="BASE/unlinked">Unlinked</a><a href="BASE/mismatch">Mismatch</a>
<a href="BASE/no-xdefault">No x-default</a>
<a href="BASE/clean">Clean</a></body></html>"#
                .to_string(),
        ),
        (
            "/no-self",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose hreflang set omits itself</title>
<meta name="description" content="Declares only a German alternate and not itself.">
<link rel="canonical" href="BASE/no-self">
<link rel="alternate" hreflang="de" href="BASE/no-self-de">
<link rel="alternate" hreflang="x-default" href="BASE/no-self-de">
</head><body><h1>No self</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/bad-code",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with an invalid hreflang code</title>
<meta name="description" content="Declares hreflang "english", which is not a language tag.">
<link rel="canonical" href="BASE/bad-code">
<link rel="alternate" hreflang="english" href="BASE/bad-code">
<link rel="alternate" hreflang="x-default" href="BASE/bad-code">
</head><body><h1>Bad code</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/multi-entry",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page declaring the same hreflang twice</title>
<meta name="description" content="Declares hreflang de twice with different targets.">
<link rel="canonical" href="BASE/multi-entry">
<link rel="alternate" hreflang="en" href="BASE/multi-entry">
<link rel="alternate" hreflang="de" href="BASE/multi-de1">
<link rel="alternate" hreflang="de" href="BASE/multi-de2">
<link rel="alternate" hreflang="x-default" href="BASE/multi-entry">
</head><body><h1>Multiple</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/broken",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose hreflang target does not exist</title>
<meta name="description" content="The German alternate returns a 404.">
<link rel="canonical" href="BASE/broken">
<link rel="alternate" hreflang="en" href="BASE/broken">
<link rel="alternate" hreflang="de" href="BASE/gone-forever">
<link rel="alternate" hreflang="x-default" href="BASE/broken">
</head><body><h1>Broken</h1><a href="BASE/gone-forever">Gone</a>{COPY}</body></html>"#
            ),
        ),
        (
            "/unlinked",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose hreflang target is never linked</title>
<meta name="description" content="The alternate URL is annotated but not linked in the body.">
<link rel="canonical" href="BASE/unlinked">
<link rel="alternate" hreflang="en" href="BASE/unlinked">
<link rel="alternate" hreflang="de" href="BASE/never-linked">
<link rel="alternate" hreflang="x-default" href="BASE/unlinked">
</head><body><h1>Unlinked</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/mismatch",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose html lang disagrees with hreflang</title>
<meta name="description" content="The document declares lang=en but annotates itself as French.">
<link rel="canonical" href="BASE/mismatch">
<link rel="alternate" hreflang="fr" href="BASE/mismatch">
<link rel="alternate" hreflang="x-default" href="BASE/mismatch">
</head><body><h1>Mismatch</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/no-xdefault",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with no x-default hreflang</title>
<meta name="description" content="Declares self and a German alternate but no x-default.">
<link rel="canonical" href="BASE/no-xdefault">
<link rel="alternate" hreflang="en" href="BASE/no-xdefault">
<link rel="alternate" hreflang="de" href="BASE/no-xdefault-de">
</head><body><h1>No x-default</h1>{COPY}</body></html>"#
            ),
        ),
        ("/clean", "text/html", clean()),
    ], |cfg| {
        cfg.crawl_hreflang = true;
    })
    .await;

    crate::proves!(crawl, base;
        "/no-self" => "HREFLANG_MISSING_SELF_REFERENCE",
        "/bad-code" => "HREFLANG_INCORRECT_LANGUAGE_CODES",
        "/multi-entry" => "HREFLANG_MULTIPLE_ENTRIES",
        "/broken" => "HREFLANG_NON_200_HREFLANG_URLS",
        "/unlinked" => "HREFLANG_UNLINKED_HREFLANG_URLS",
        "/mismatch" => "HREFLANG_HTML_LANG_MISMATCH",
        "/no-xdefault" => "HREFLANG_MISSING_XDEFAULT",
    );
}

// ------------------------------------------------------------------ AMP

#[tokio::test]
async fn amp_structure_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<link rel="amphtml" href="BASE/broken-amp"></head><body><h1>Fixture page</h1>
<a href="BASE/broken-amp">AMP</a></body></html>"#
                .to_string(),
        ),
        // No AMP runtime script, no boilerplate, no charset, no doctype, and an <img>
        // where AMP requires <amp-img>.
        (
            "/broken-amp",
            "text/html",
            format!(
                r#"<html lang="en"><head><title>An AMP document that gets nothing right</title>
<meta name="viewport" content="width=device-width"></head><body><h1>AMP</h1>
<img src="BASE/a.png">{COPY}</body></html>"#
            ),
        ),
        ("/a.png", "image/png", "png".to_string()),
    ])
    .await;

    let page = format!("{base}/broken-amp");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_TAG");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_SCRIPT");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_BOILERPLATE");
    support::fires(&crawl, &page, "AMP_CONTAINS_DISALLOWED_HTML");
    support::fires(&crawl, &page, "AMP_MISSING_CANONICAL");
    support::fires(&crawl, &page, "AMP_MISSING_DOCTYPE");
}

#[tokio::test]
async fn amp_page_missing_a_body_fires() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<link rel="amphtml" href="BASE/no-body-amp"></head><body><h1>Fixture page</h1>
<a href="BASE/no-body-amp">AMP</a></body></html>"#
                .to_string(),
        ),
        (
            "/no-body-amp",
            "text/html",
            r#"<!doctype html><html ⚡ lang="en"><head><meta charset="utf-8">
<script async src="https://cdn.ampproject.org/v0.js"></script>
<style amp-boilerplate>body{-webkit-animation:-amp-start 8s steps(1,end) 0s 1 normal both}</style>
<noscript><style amp-boilerplate>body{-webkit-animation:none}</style></noscript>
<title>A valid AMP head with no body element</title>
<link rel="canonical" href="BASE/"></head></html>"#
                .to_string(),
        ),
    ])
    .await;

    let page = format!("{base}/no-body-amp");
    support::fires(&crawl, &page, "AMP_MISSING_BODY");
}

// ------------------------------------------------------------------ JavaScript (render vs served)

fn js_page(address: &str) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        canonical_html: vec![address.to_string()],
        ..Page::default()
    }
}

fn rendered() -> JsInfo {
    JsInfo {
        title: Some("Rendered title".into()),
        meta_description: Some("Rendered description".into()),
        h1: vec!["Rendered heading".into()],
        canonical: Some("http://h/rendered-canonical".into()),
        noindex: false,
        nofollow: false,
        word_count: Some(400),
        ..JsInfo::default()
    }
}

#[test]
fn javascript_render_only_families_fire() {
    // Served HTML carries none of these; the rendered DOM carries all of them.
    let mut crawl = Crawl::default();
    let mut page = js_page("http://h/js");
    page.titles = vec![String::new()];
    page.h1.clear();
    page.meta_descriptions.clear();
    page.canonical_html.clear();
    page.canonical_http.clear();
    page.js = Some(rendered());
    crawl.pages.push(page);

    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    assert!(
        got.iter().any(|i| i == "JAVASCRIPT_TITLE_JS_ONLY"),
        "JAVASCRIPT_TITLE_JS_ONLY did not fire: {got:?}"
    );
    assert!(
        got.iter().any(|i| i == "JAVASCRIPT_H1_JS_ONLY"),
        "JAVASCRIPT_H1_JS_ONLY did not fire: {got:?}"
    );
    assert!(
        got.iter()
            .any(|i| i == "JAVASCRIPT_METADESCRIPTION_JS_ONLY"),
        "JAVASCRIPT_METADESCRIPTION_JS_ONLY did not fire: {got:?}"
    );
    assert!(
        got.iter().any(|i| i == "JAVASCRIPT_CANONICAL_JS_ONLY"),
        "JAVASCRIPT_CANONICAL_JS_ONLY did not fire: {got:?}"
    );
}

#[test]
fn javascript_canonical_mismatch_fires() {
    let mut crawl = Crawl::default();
    let mut page = js_page("http://h/js");
    page.canonical_html = vec!["http://h/served-canonical".into()];
    page.js = Some(rendered());
    crawl.pages.push(page);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        crawl.pages[0]
            .issues
            .iter()
            .any(|i| i == "JAVASCRIPT_CANONICAL_MISMATCH"),
        "canonical mismatch did not fire: {:?}",
        crawl.pages[0].issues
    );
}

#[test]
fn javascript_errors_and_blocked_resources_fire() {
    let mut crawl = Crawl::default();
    let mut page = js_page("http://h/js");
    let mut js = rendered();
    js.errors = vec!["Uncaught TypeError: x is not a function".into()];
    js.blocked_resources = vec!["http://h/tracker.js".into()];
    page.js = Some(js);
    crawl.pages.push(page);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    assert!(
        got.iter().any(|i| i == "JAVASCRIPT_PAGES_WITH_JS_ERRORS"),
        "JAVASCRIPT_PAGES_WITH_JS_ERRORS did not fire: {got:?}"
    );
    assert!(
        got.iter()
            .any(|i| i == "JAVASCRIPT_PAGES_WITH_BLOCKED_RESOURCES"),
        "JAVASCRIPT_PAGES_WITH_BLOCKED_RESOURCES did not fire: {got:?}"
    );
}

#[test]
fn javascript_families_stay_silent_without_a_render() {
    // No `page.js` means the crawl never rendered, so none of these may fire.
    let mut crawl = Crawl::default();
    let mut page = js_page("http://h/norender");
    page.titles = vec!["Served title".into()];
    page.h1 = vec!["Served heading".into()];
    crawl.pages.push(page);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    assert!(
        !got.iter().any(|i| i == "JAVASCRIPT_TITLE_JS_ONLY"),
        "JAVASCRIPT_TITLE_JS_ONLY fired without a render: {got:?}"
    );
    assert!(
        !got.iter().any(|i| i == "JAVASCRIPT_H1_JS_ONLY"),
        "JAVASCRIPT_H1_JS_ONLY fired without a render: {got:?}"
    );
    assert!(
        !got.iter().any(|i| i == "JAVASCRIPT_CANONICAL_MISMATCH"),
        "JAVASCRIPT_CANONICAL_MISMATCH fired without a render: {got:?}"
    );
    assert!(
        !got.iter().any(|i| i == "JAVASCRIPT_PAGES_WITH_JS_ERRORS"),
        "JAVASCRIPT_PAGES_WITH_JS_ERRORS fired without a render: {got:?}"
    );
}
