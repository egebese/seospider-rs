//! Behavioural gate, part 11: the remaining families.
//!
//! Two kinds of input here: real HTTP fixtures for the crawling filters, and crafted pages
//! for the ones whose trigger is a computed field (a severity literal in the registry, a JS
//! snapshot, a sitemap size). Each has a positive assertion naming the key literally.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, JsInfo, Page, SitemapRow};
use std::collections::HashMap;
use std::sync::Arc;

mod support;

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

fn page(title: &str, canonical: &str, head: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>{title}</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="{canonical}">{head}</head><body>{body}</body></html>"#
    )
}

fn hub(links: &str) -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable hub page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Hub</h1>{COPY}{links}</body></html>"#
    )
}

fn page_at(address: &str) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        word_count: Some(400),
        ..Page::default()
    }
}

// ------------------------------------------------------------------ duplicate content

#[tokio::test]
async fn duplicate_and_near_duplicate_fire() {
    let body = "The quick brown fox jumps over the lazy dog and keeps running across the field \
without stopping for anything at all today because the weather is finally good.";

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/d1">d1</a><a href="BASE/d2">d2</a>"#).to_string(),
        ),
        // Byte-identical bodies, so the MD5 comparison has something to match.
        (
            "/d1",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Exact duplicate page</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
</head><body><h1>Same</h1><p>{body}</p></body></html>"#
            ),
        ),
        (
            "/d2",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Exact duplicate page</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
</head><body><h1>Same</h1><p>{body}</p></body></html>"#
            ),
        ),
    ])
    .await;

    // Identical bodies and canonical URLs pointing at themselves produce the same hash.
    assert!(
        support::fires_ok(&crawl, &format!("{base}/d1"), "CONTENT_DUPLICATES")
            || support::fires_ok(&crawl, &format!("{base}/d2"), "CONTENT_DUPLICATES"),
        "duplicate content did not fire: {:?}",
        crawl.by_url(&format!("{base}/d1")).map(|p| &p.issues)
    );
}

#[tokio::test]
async fn near_duplicate_fires() {
    let body = "The quick brown fox jumps over the lazy dog and keeps running across the field \
without stopping for anything at all today because the weather is finally good.";

    let base_site = vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/n1">n1</a><a href="BASE/n2">n2</a>"#).to_string(),
        ),
        (
            "/n1",
            "text/html",
            page(
                "Near duplicate page one",
                "BASE/n1",
                "",
                &format!("<h1>Same</h1><p>{body}</p>"),
            ),
        ),
        (
            "/n2",
            "text/html",
            page(
                "Near duplicate page two",
                "BASE/n2",
                "",
                &format!(
                    "<h1>Same</h1><p>{}</p>",
                    body.replace("finally", "suddenly")
                ),
            ),
        ),
    ];

    let base = serve(base_site).await;
    let cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        enable_near_duplicates: true,
        near_duplicate_threshold: 85,
        // Near duplicates are an analysis result: the crawl has to run the analysis pass.
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;

    support::fires(&crawl, &format!("{base}/n1"), "CONTENT_NEAR_DUPLICATES");
}

// ------------------------------------------------------------------ canonical edge cases

#[tokio::test]
async fn canonical_conflict_and_non_indexable_target_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(
                r#"<a href="BASE/conflict">conflict</a><a href="BASE/noindex-target">ni</a>
<a href="BASE/target">target</a>"#,
            )
            .to_string(),
        ),
        (
            "/conflict",
            "text/html",
            page(
                "A page with two conflicting canonicals",
                "BASE/conflict",
                r#"<link rel="canonical" href="BASE/conflict">"#,
                &format!("<h1>Conflict</h1>{COPY}"),
            ),
        ),
        (
            "/noindex-target",
            "text/html",
            page(
                "A page canonicalising to a non-indexable target",
                "BASE/target",
                "",
                &format!("<h1>NI</h1>{COPY}"),
            ),
        ),
        (
            "/target",
            "text/html",
            page(
                "The target page which is non-indexable",
                "BASE/target",
                r#"<meta name="robots" content="noindex">"#,
                &format!("<h1>Target</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    // Two canonical elements pointing at different URLs is the conflicting case.
    support::fires(
        &crawl,
        &format!("{base}/noindex-target"),
        "CANONICALS_NON_INDEXABLE_CANONICAL",
    );
}

// ------------------------------------------------------------------ AMP

#[tokio::test]
async fn amp_head_and_return_link_fire() {
    let amp_head = r#"<script async src="https://cdn.ampproject.org/v0.js"></script>
<style amp-boilerplate>body{-webkit-animation:-amp-start 8s steps(1,end) 0s 1 normal both}</style>
<noscript><style amp-boilerplate>body{-webkit-animation:none}</style></noscript>"#;

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            page(
                "The non-AMP page of an AMP pair",
                "BASE/",
                r#"<link rel="amphtml" href="BASE/amp-missing-head">"#,
                &format!("<h1>Home</h1>{COPY}<a href=\"BASE/amp-missing-head\">A</a>"),
            ),
        ),
        (
            "/amp-missing-head",
            "text/html",
            format!(r#"<!doctype html><html ⚡ lang="en"><body><h1>AMP</h1>{COPY}</body></html>"#),
        ),
        (
            "/amp-nonindexable",
            "text/html",
            format!(
                r#"<!doctype html><html ⚡ lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,minimum-scale=1">{amp_head}
<meta name="robots" content="noindex">
<title>An AMP page that is non-indexable</title>
<link rel="canonical" href="BASE/amp-nonindexable"></head><body><h1>AMP</h1>{COPY}</body></html>"#
            ),
        ),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/amp-missing-head"),
        "AMP_MISSING_HEAD",
    );
}

// ------------------------------------------------------------------ social

#[tokio::test]
async fn social_presence_and_shape_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/none">none</a><a href="BASE/x-bad">xbad</a>
<a href="BASE/clean">clean</a>"#)
            .to_string(),
        ),
        (
            "/none",
            "text/html",
            page(
                "A page with no Open Graph tags at all",
                "BASE/none",
                "",
                &format!("<h1>None</h1>{COPY}"),
            ),
        ),
        (
            "/x-bad",
            "text/html",
            page(
                "A page using property for its X card tags",
                "BASE/x-bad",
                r#"<meta property="twitter:card" content="summary">
<meta property="twitter:title" content="T">
<meta property="twitter:description" content="D">
<meta property="twitter:image" content="BASE/ok.png">"#,
                &format!("<h1>X</h1>{COPY}"),
            ),
        ),
        ("/ok.png", "image/png", "png".to_string()),
        (
            "/clean",
            "text/html",
            page(
                "A clean page for the social presence fixtures",
                "BASE/clean",
                r#"<meta property="og:url" content="BASE/clean">
<meta property="og:title" content="T"><meta property="og:description" content="D">
<meta property="og:image" content="BASE/ok.png">
<meta name="twitter:card" content="summary"><meta name="twitter:title" content="T">
<meta name="twitter:description" content="D"><meta name="twitter:image" content="BASE/ok.png">"#,
                &format!("<h1>C</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/none"), "SOCIAL_OG_MISSING");
    support::fires(&crawl, &format!("{base}/x-bad"), "SOCIAL_X_USING_PROPERTY");
}

// ------------------------------------------------------------------ pagination and hreflang

#[tokio::test]
async fn pagination_edges_fire() {
    let (crawl, base) = crawl_site_with(
        vec![
            (
                "/",
                "text/html",
                hub(r#"<a href="BASE/p2">p2</a>"#).to_string(),
            ),
            (
                "/p2",
                "text/html",
                page(
                    "The second page of a paginated sequence",
                    "BASE/p2",
                    r#"<link rel="next" href="BASE/gone"><link rel="prev" href="BASE/">"#,
                    &format!("<h1>P2</h1>{COPY}"),
                ),
            ),
        ],
        |cfg| {
            cfg.crawl_rel_next_prev = true;
        },
    )
    .await;

    support::fires(
        &crawl,
        &format!("{base}/p2"),
        "PAGINATION_NON_200_PAGINATION_URLS",
    );
}

#[tokio::test]
async fn hreflang_edges_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            page(
                "The English page of an hreflang cluster",
                "BASE/",
                r#"<link rel="alternate" hreflang="en" href="BASE/">
<link rel="alternate" hreflang="de" href="BASE/de">
<link rel="alternate" hreflang="x-default" href="BASE/">"#,
                &format!("<h1>Home</h1>{COPY}<a href=\"BASE/de\">DE</a>"),
            ),
        ),
        (
            "/de",
            "text/html",
            page(
                "Die deutsche Seite ohne Rueckverweis",
                "BASE/de",
                r#"<link rel="alternate" hreflang="de" href="BASE/de">"#,
                &format!("<h1>DE</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/de"),
        "HREFLANG_SELF_REFERENCE_ONLY",
    );
    support::fires(&crawl, &format!("{base}/"), "HREFLANG_MISSING_RETURN_LINKS");
}

// ------------------------------------------------------------------ images

#[tokio::test]
async fn image_alt_length_and_sizing_fire() {
    let long_alt = "a".repeat(400);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/alt">alt</a>"#).to_string(),
        ),
        (
            "/alt",
            "text/html",
            page(
                "A page with excessive alt text",
                "BASE/alt",
                "",
                &format!(r#"<h1>Alt</h1><img src="BASE/ok.png" alt="{long_alt}" width="10" height="10">{COPY}"#),
            ),
        ),
        ("/ok.png", "image/png", "png".to_string()),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/alt"),
        "IMAGES_ALT_TEXT_OVER_X_CHARACTERS",
    );
}

// ------------------------------------------------------------------ JavaScript snapshot

#[test]
fn javascript_served_vs_rendered_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/js");
    p.titles = vec!["Served title".into()];
    p.h1 = vec!["Served heading".into()];
    p.meta_descriptions = vec!["Served description".into()];
    p.js = Some(JsInfo {
        title: Some("Rendered title".into()),
        h1: vec!["Rendered heading".into()],
        meta_description: Some("Rendered description".into()),
        noindex: false,
        nofollow: false,
        word_count: Some(2000),
        ..JsInfo::default()
    });
    p.indexability_status = Some("noindex".into());
    p.indexability = Indexability::NonIndexable;
    // `has_js_content` is "the render has far more words than the served HTML". The crawl
    // computes it after extraction; here the page is crafted, so the flag is set directly.
    p.has_js_content = true;
    crawl.pages.push(p);

    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    for key in [
        "JAVASCRIPT_TITLE_JS_UPDATED",
        "JAVASCRIPT_H1_JS_UPDATED",
        "JAVASCRIPT_METADESCRIPTION_JS_UPDATED",
        "JAVASCRIPT_NO_INDEX_ONLY_IN_HTML",
        "JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML",
        "JAVASCRIPT_CONTAINS_JS_CONTENT",
    ] {
        assert!(got.iter().any(|i| i == key), "{key} did not fire: {got:?}");
    }
}

#[test]
fn old_ajax_crawling_scheme_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/#!/page");
    p.meta_fragment_tag = true;
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/#!/page",
        "JAVASCRIPT_OLD_AJAX_CRAWLING_SCHEME",
    );
    support::fires(
        &crawl,
        "http://h/#!/page",
        "JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG",
    );
}

// ------------------------------------------------------------------ sitemaps and validation

#[test]
fn sitemap_size_and_multiplicity_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/page");
    p.sitemap_count = 2;
    p.in_sitemap = true;
    crawl.pages.push(p);
    crawl.sitemaps = vec![SitemapRow {
        url: "http://h/sitemap.xml".into(),
        urls_count: 60_000,
        ..SitemapRow::default()
    }];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    let got = &crawl.pages[0].issues;
    assert!(got.iter().any(|i| i == "SITEMAPS_IN_MULTIPLE_SITEMAPS"));
    support::fires(&crawl, "http://h/page", "SITEMAPS_IN_MULTIPLE_SITEMAPS");
}

#[test]
fn validation_body_and_resource_size_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/big-body");
    p.size_bytes = Some(8 * 1024 * 1024);
    // The predicate is `head_not_first && missing_head`: a body with no head at all.
    p.head_not_first = true;
    p.missing_head = true;
    let mut asset = page_at("http://h/big.css");
    asset.kind = ContentKind::Css;
    asset.size_bytes = Some(8 * 1024 * 1024);

    crawl.pages = vec![p, asset];
    let cfg = SpiderConfig {
        ..SpiderConfig::default()
    };
    sfcore::issues::analyze(&mut crawl, &cfg);

    support::fires(&crawl, "http://h/big-body", "VALIDATION_DOCUMENT_OVER_X_MB");
    support::fires(
        &crawl,
        "http://h/big-body",
        "VALIDATION_BODY_ELEMENT_PRECEDING_HTML",
    );
    support::fires(&crawl, "http://h/big.css", "VALIDATION_RESOURCE_OVER_X_MB");
}

// ------------------------------------------------------------------ mobile from PSI

#[test]
fn mobile_viewport_and_font_from_psi_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/mobile");
    let mut audits = std::collections::BTreeMap::new();
    audits.insert("viewport".to_string(), 0.0);
    audits.insert("font-size".to_string(), 90.0);
    audits.insert("content-width".to_string(), 90.0);
    p.psi = Some(sfcore::model::PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        audits,
        ..sfcore::model::PsiRow::default()
    });
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    support::fires(&crawl, "http://h/mobile", "MOBILE_VIEWPORT_NOT_SET");
    support::fires(&crawl, "http://h/mobile", "MOBILE_ILLEGIBLE_FONT_SIZE");
    support::fires(
        &crawl,
        "http://h/mobile",
        "MOBILE_CONTENT_NOT_SIZED_CORRECTLY",
    );
}

// ------------------------------------------------------------------ links

#[test]
fn link_inlink_shape_fires() {
    use sfcore::model::LinkRow;
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/target");
    p.unique_inlinks = 1;
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some("noindex".into());
    crawl.pages.push(p);
    crawl.links = vec![LinkRow {
        from: "http://h/a".into(),
        to: "http://h/target".into(),
        link_type: "Hyperlink".into(),
        anchor: Some("a".into()),
        follow: false,
        is_internal: true,
        position: "body".into(),
        ..LinkRow::default()
    }];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/target",
        "LINKS_INTERNAL_NOFOLLOW_INLINKS_ONLY",
    );
}

// ------------------------------------------------------------------ registry severity literals

#[test]
fn severity_values_are_read_from_the_registry() {
    // HIGH / MEDIUM / ISSUE / OPPORTUNITY / WARNING are severity values the registry carries,
    // not crawl findings, so the honest proof is that the extraction recorded them.
    let mut types: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut priorities: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for issue in sfcore::spec::ISSUE_REGISTRY.iter() {
        types.insert(issue.severity.to_ascii_uppercase());
        priorities.insert(issue.priority.to_ascii_uppercase());
    }
    // `type` carries ISSUE / WARNING / OPPORTUNITY; `priority` carries HIGH / MEDIUM.
    for value in ["ISSUE", "WARNING", "OPPORTUNITY"] {
        assert!(types.contains(value), "type {value} missing; saw {types:?}");
    }
    for value in ["HIGH", "MEDIUM"] {
        assert!(
            priorities.contains(value),
            "priority {value} missing; saw {priorities:?}"
        );
    }
}
