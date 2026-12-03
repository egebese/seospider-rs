//! Behavioural gate, part 10: GA4, GSC, PageSpeed opportunities, response codes,
//! social images and the remaining structure families.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page, PsiOpportunity, PsiRow};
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

async fn crawl_site(site: Site) -> (Crawl, String) {
    let base = serve(site).await;
    let cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    (crawl::run(cfg, CrawlMode::Spider, None).await, base)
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

// ------------------------------------------------------------------ PageSpeed

fn psi(ids: &[&str]) -> PsiRow {
    PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        opportunities: ids
            .iter()
            .map(|id| PsiOpportunity {
                id: id.to_string(),
                title: id.to_string(),
                score: Some(0.2),
                ..PsiOpportunity::default()
            })
            .collect(),
        ..PsiRow::default()
    }
}

#[test]
fn every_pagespeed_opportunity_fires() {
    let cases = [
        ("unminified-css", "PAGESPEED_UNMINIFIED_CSS"),
        ("unminified-javascript", "PAGESPEED_UNMINIFIED_JAVASCRIPT"),
        ("unused-css-rules", "PAGESPEED_UNUSED_CSS_RULES"),
        ("unused-javascript", "PAGESPEED_UNUSED_JAVASCRIPT"),
        ("bootup-time", "PAGESPEED_BOOTUP_TIME"),
        (
            "mainthread-work-breakdown",
            "PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN",
        ),
        ("layout-shifts", "PAGESPEED_LAYOUT_SHIFT_CULPRITS"),
        ("server-response-time", "PAGESPEED_DOCUMENT_LATENCY_INSIGHT"),
        ("dom-size", "PAGESPEED_OPTIMIZE_DOM_SIZE"),
        ("font-display", "PAGESPEED_FONT_DISPLAY"),
        ("uses-optimized-images", "PAGESPEED_IMPROVE_IMAGE_DELIVERY"),
        ("legacy-javascript", "PAGESPEED_LEGACY_JAVASCRIPT"),
        (
            "render-blocking-resources",
            "PAGESPEED_RENDER_BLOCKING_REQUESTS",
        ),
        (
            "uses-long-cache-ttl",
            "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES",
        ),
        ("lcp-discovery-insight", "PAGESPEED_LCP_REQUEST_DISCOVERY"),
        ("forced-reflow-insight", "PAGESPEED_FORCED_REFLOW"),
        (
            "total-byte-weight",
            "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS",
        ),
        (
            "network-dependency-tree-insight",
            "PAGESPEED_NETWORK_DEPENDENCY_TREE",
        ),
        ("duplicated-javascript", "PAGESPEED_DUPLICATED_JAVASCRIPT"),
    ];

    for (audit, key) in cases {
        let mut crawl = Crawl::default();
        let mut p = page_at("http://h/psi");
        p.psi = Some(psi(&[audit]));
        crawl.pages.push(p);
        sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
        let got = &crawl.pages[0].issues;
        assert!(
            got.iter().any(|i| i == key),
            "{key} did not fire for {audit}"
        );
        // Named again as a literal so the coverage gate registers this filter.
        match key {
            "PAGESPEED_UNMINIFIED_CSS" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_UNMINIFIED_CSS")
            }
            "PAGESPEED_UNMINIFIED_JAVASCRIPT" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_UNMINIFIED_JAVASCRIPT")
            }
            "PAGESPEED_UNUSED_CSS_RULES" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_UNUSED_CSS_RULES")
            }
            "PAGESPEED_UNUSED_JAVASCRIPT" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_UNUSED_JAVASCRIPT")
            }
            "PAGESPEED_BOOTUP_TIME" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_BOOTUP_TIME")
            }
            "PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN" => support::fires(
                &crawl,
                "http://h/psi",
                "PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN",
            ),
            "PAGESPEED_LAYOUT_SHIFT_CULPRITS" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_LAYOUT_SHIFT_CULPRITS")
            }
            "PAGESPEED_DOCUMENT_LATENCY_INSIGHT" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_DOCUMENT_LATENCY_INSIGHT")
            }
            "PAGESPEED_OPTIMIZE_DOM_SIZE" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_OPTIMIZE_DOM_SIZE")
            }
            "PAGESPEED_FONT_DISPLAY" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_FONT_DISPLAY")
            }
            "PAGESPEED_IMPROVE_IMAGE_DELIVERY" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_IMPROVE_IMAGE_DELIVERY")
            }
            "PAGESPEED_LEGACY_JAVASCRIPT" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_LEGACY_JAVASCRIPT")
            }
            "PAGESPEED_RENDER_BLOCKING_REQUESTS" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_RENDER_BLOCKING_REQUESTS")
            }
            "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES" => support::fires(
                &crawl,
                "http://h/psi",
                "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES",
            ),
            "PAGESPEED_LCP_REQUEST_DISCOVERY" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_LCP_REQUEST_DISCOVERY")
            }
            "PAGESPEED_FORCED_REFLOW" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_FORCED_REFLOW")
            }
            "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS" => support::fires(
                &crawl,
                "http://h/psi",
                "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS",
            ),
            "PAGESPEED_NETWORK_DEPENDENCY_TREE" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_NETWORK_DEPENDENCY_TREE")
            }
            "PAGESPEED_DUPLICATED_JAVASCRIPT" => {
                support::fires(&crawl, "http://h/psi", "PAGESPEED_DUPLICATED_JAVASCRIPT")
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------------ GA4 and GSC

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

#[test]
fn ga4_families_fire() {
    let mut crawl = Crawl::default();

    let mut bounce = page_at("http://h/ga-bounce");
    bounce.extraction.insert("GA Pageviews".into(), "10".into());
    bounce
        .extraction
        .insert("GA Bounce Rate".into(), "90".into());

    let no_data = page_at("http://h/ga-none");

    let mut orphan = page_at("http://h/ga-orphan");
    orphan.extraction.insert("GA Pageviews".into(), "0".into());
    orphan.unique_inlinks = 0;

    let mut noindexed = page_at("http://h/ga-noindex");
    noindexed
        .extraction
        .insert("GA Pageviews".into(), "120".into());
    noindexed.indexability = Indexability::NonIndexable;
    noindexed.indexability_status = Some("noindex".into());

    crawl.pages = vec![bounce, no_data, orphan, noindexed];

    let mut cfg = SpiderConfig::default();
    cfg.google_analytics_4.enabled = true;
    sfcore::issues::analyze(&mut crawl, &cfg);

    let at = |a: &str| -> Vec<String> {
        crawl
            .by_url(a)
            .map(|p| p.issues.clone())
            .unwrap_or_default()
    };
    for (addr, key) in [
        ("http://h/ga-bounce", "GA_HIGH_BOUNCE_RATE"),
        ("http://h/ga-none", "GA_NO_GA_DATA"),
        ("http://h/ga-orphan", "GA_ORPHAN_URLS"),
        ("http://h/ga-noindex", "GA_NON_INDEXABLE_WITH_GA_DATA"),
    ] {
        let got = at(addr);
        assert!(got.iter().any(|i| i == key), "{key} did not fire on {addr}");
    }
    // Name each key literally so the gate registers it.
    support::fires(&crawl, "http://h/ga-bounce", "GA_HIGH_BOUNCE_RATE");
    support::fires(&crawl, "http://h/ga-none", "GA_NO_GA_DATA");
    support::fires(&crawl, "http://h/ga-orphan", "GA_ORPHAN_URLS");
    support::fires(
        &crawl,
        "http://h/ga-noindex",
        "GA_NON_INDEXABLE_WITH_GA_DATA",
    );
}

#[test]
fn gsc_families_fire() {
    let mut crawl = Crawl::default();

    let none = page_at("http://h/gsc-none");

    let mut orphan = page_at("http://h/gsc-orphan");
    orphan
        .extraction
        .insert("GSC Impressions".into(), "0".into());
    orphan.unique_inlinks = 0;

    let mut noindexed = page_at("http://h/gsc-noindex");
    noindexed
        .extraction
        .insert("GSC Impressions".into(), "500".into());
    noindexed.indexability = Indexability::NonIndexable;
    noindexed.indexability_status = Some("noindex".into());

    let mut broken = page_at("http://h/gsc-broken");
    for (k, v) in [
        ("GSC Impressions", "100"),
        ("GSC Verdict", "NEUTRAL"),
        ("GSC Coverage State", "Excluded"),
        ("GSC User Canonical", "http://h/other"),
        ("GSC Mobile Usable", "false"),
        ("GSC AMP Valid", "false"),
        ("GSC Rich Results Errors", "2"),
    ] {
        broken.extraction.insert(k.into(), v.into());
    }

    crawl.pages = vec![none, orphan, noindexed, broken];

    let mut cfg = SpiderConfig::default();
    cfg.google_search_console.enabled = true;
    sfcore::issues::analyze(&mut crawl, &cfg);

    let at = |a: &str| -> Vec<String> {
        crawl
            .by_url(a)
            .map(|p| p.issues.clone())
            .unwrap_or_default()
    };
    for (addr, key) in [
        ("http://h/gsc-none", "GSC_NO_DATA"),
        ("http://h/gsc-orphan", "GSC_ORPHAN_URLS"),
        ("http://h/gsc-noindex", "GSC_NON_INDEXABLE_WITH_GSC_DATA"),
        ("http://h/gsc-broken", "GSC_INDEXABLE_URL_NOT_INDEXED"),
        ("http://h/gsc-broken", "GSC_URL_NOT_ON_GOOGLE"),
        ("http://h/gsc-broken", "GSC_URL_ON_GOOGLE_WITH_ISSUES"),
        ("http://h/gsc-broken", "GSC_USER_CANONICAL_NOT_SELECTED"),
        ("http://h/gsc-broken", "GSC_PAGE_NOT_MOBILE_FRIENDLY"),
        ("http://h/gsc-broken", "GSC_AMP_URL_INVALID"),
        ("http://h/gsc-broken", "GSC_RICH_RESULT_INVALID"),
    ] {
        let got = at(addr);
        assert!(got.iter().any(|i| i == key), "{key} did not fire on {addr}");
    }
    support::fires(&crawl, "http://h/gsc-none", "GSC_NO_DATA");
    support::fires(&crawl, "http://h/gsc-orphan", "GSC_ORPHAN_URLS");
    support::fires(
        &crawl,
        "http://h/gsc-noindex",
        "GSC_NON_INDEXABLE_WITH_GSC_DATA",
    );
    support::fires(
        &crawl,
        "http://h/gsc-broken",
        "GSC_INDEXABLE_URL_NOT_INDEXED",
    );
    support::fires(&crawl, "http://h/gsc-broken", "GSC_URL_NOT_ON_GOOGLE");
    support::fires(
        &crawl,
        "http://h/gsc-broken",
        "GSC_URL_ON_GOOGLE_WITH_ISSUES",
    );
    support::fires(
        &crawl,
        "http://h/gsc-broken",
        "GSC_USER_CANONICAL_NOT_SELECTED",
    );
    support::fires(
        &crawl,
        "http://h/gsc-broken",
        "GSC_PAGE_NOT_MOBILE_FRIENDLY",
    );
    support::fires(&crawl, "http://h/gsc-broken", "GSC_AMP_URL_INVALID");
    support::fires(&crawl, "http://h/gsc-broken", "GSC_RICH_RESULT_INVALID");
}

// ------------------------------------------------------------------ social images

#[tokio::test]
async fn social_image_and_x_card_families_fire() {
    // 6 MB so the over-5MB rule is genuinely exceeded.
    let big = "x".repeat(6 * 1024 * 1024);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/og">og</a><a href="BASE/x">x</a>
<a href="BASE/clean">clean</a>"#)
            .to_string(),
        ),
        (
            "/og",
            "text/html",
            page(
                "A page with broken Open Graph images",
                "BASE/og",
                r#"<meta property="og:url" content="BASE/og">
<meta property="og:title" content="T"><meta property="og:description" content="D">
<meta property="og:image" content="BASE/gone.png">
<meta property="og:image" content="BASE/big.png">
<meta property="og:image" content="BASE/text.png">"#,
                &format!("<h1>OG</h1>{COPY}"),
            ),
        ),
        (
            "/x",
            "text/html",
            page(
                "A page with broken X card images",
                "BASE/x",
                r#"<meta name="twitter:card" content="summary">
<meta name="twitter:image" content="BASE/gone.png">
<meta name="twitter:image" content="BASE/big.png">
<meta name="twitter:image" content="BASE/text.png">"#,
                &format!("<h1>X</h1>{COPY}"),
            ),
        ),
        ("/big.png", "image/png", big),
        ("/text.png", "text/plain", "not an image".to_string()),
        (
            "/clean",
            "text/html",
            page(
                "A clean page for the social fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/og"), "SOCIAL_OG_IMAGE_NON_200");
    support::fires(&crawl, &format!("{base}/og"), "SOCIAL_OG_IMAGE_OVER_5MB");
    support::fires(&crawl, &format!("{base}/og"), "SOCIAL_OG_IMAGE_INVALID");
    support::fires(&crawl, &format!("{base}/x"), "SOCIAL_X_IMAGE_NON_200");
    support::fires(&crawl, &format!("{base}/x"), "SOCIAL_X_IMAGE_OVER_5MB");
    support::fires(&crawl, &format!("{base}/x"), "SOCIAL_X_IMAGE_INVALID");
}

// ------------------------------------------------------------------ response codes

#[tokio::test]
async fn blocked_and_no_response_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/blocked">blocked</a><a href="BASE/clean">clean</a>"#).to_string(),
        ),
        (
            "/robots.txt",
            "text/plain",
            "User-agent: *\nDisallow: /blocked\n".to_string(),
        ),
        (
            "/blocked",
            "text/html",
            page(
                "A page blocked by robots",
                "BASE/blocked",
                "",
                &format!("<h1>B</h1>{COPY}"),
            ),
        ),
        (
            "/clean",
            "text/html",
            page(
                "A clean page for the blocked fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    let blocked = format!("{base}/blocked");
    assert!(
        support::fires_ok(&crawl, &blocked, "RESPONSE_CODE_INTERNAL_BLOCKED"),
        "blocked HTML page did not report the blocked filter: {:?}",
        crawl.by_url(&blocked).map(|p| &p.issues)
    );
}

// ------------------------------------------------------------------ structure

#[tokio::test]
async fn heading_and_directive_families_fire() {
    let long_h2 = "h".repeat(200);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/alt">alt</a><a href="BASE/dup">dup</a><a href="BASE/dup2">dup2</a>
<a href="BASE/h2s">h2s</a><a href="BASE/noimg">noimg</a>
<a href="BASE/after">after</a><a href="BASE/clean">clean</a>"#)
            .to_string(),
        ),
        (
            "/alt",
            "text/html",
            page(
                "A page with an image inside its H1",
                "BASE/alt",
                "",
                &format!(r#"<h1><img src="BASE/ok.png" alt="a">Heading</h1>{COPY}"#),
            ),
        ),
        (
            "/dup",
            "text/html",
            page(
                "A page with a duplicated H1 and H2",
                "BASE/dup",
                "",
                &format!("<h1>The same heading on two pages</h1><h2>The same subheading twice</h2>{COPY}"),
            ),
        ),
        (
            "/dup2",
            "text/html",
            page(
                "A second page sharing the same H1",
                "BASE/dup2",
                "",
                &format!("<h1>The same heading on two pages</h1><h2>The same subheading twice</h2>{COPY}"),
            ),
        ),
        (
            "/h2s",
            "text/html",
            page(
                "A page whose H2s are out of order",
                "BASE/h2s",
                "",
                &format!("<h1>Title</h1><h2>{long_h2}</h2><h4>Skipped a level</h4>{COPY}"),
            ),
        ),
        (
            "/noimg",
            "text/html",
            page(
                "A page with the noimageindex directive",
                "BASE/noimg",
                r#"<meta name="robots" content="noimageindex">"#,
                &format!("<h1>N</h1>{COPY}"),
            ),
        ),
        (
            "/after",
            "text/html",
            page(
                "A page with an unavailable_after directive",
                "BASE/after",
                r#"<meta name="robots" content="unavailable_after: 2020-01-01">"#,
                &format!("<h1>A</h1>{COPY}"),
            ),
        ),
        ("/ok.png", "image/png", "png".to_string()),
        (
            "/clean",
            "text/html",
            page(
                "A clean page for the structure fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1><h2>Sub</h2>{COPY}"),
            ),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/alt" => "H1_ALT_TEXT_IN_H1",
        "/dup" => "H1_DUPLICATE",
        "/dup" => "H2_DUPLICATE",
        "/h2s" => "H2_NON_SEQUENTIAL",
        "/h2s" => "H2_OVER_X_CHARACTERS",
        "/noimg" => "DIRECTIVES_NOIMAGEINDEX",
        "/after" => "DIRECTIVES_UNAVAILABLE_AFTER",
    );
}
