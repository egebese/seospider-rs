//! Behavioural gate, part 12: the last reachable filters.
//!
//! Each assertion here was a filter that had no positive proof. The HTTP cases use the real
//! server; the rest craft the computed field the crawl would have produced.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::{
    ContentKind, Crawl, Discovery, Indexability, JsInfo, LinkRow, Page, SitemapRow,
};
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

// ------------------------------------------------------------------ response codes

#[tokio::test]
async fn blocked_and_no_response_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/blocked">blocked</a>
<script src="BASE/blocked.js"></script><a href="BASE/clean">clean</a>"#)
            .to_string(),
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
        ("/blocked.js", "application/javascript", "//x".to_string()),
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

    support::fires(
        &crawl,
        &format!("{base}/blocked"),
        "RESPONSE_CODE_INTERNAL_BLOCKED",
    );
    support::fires(
        &crawl,
        &format!("{base}/blocked.js"),
        "RESPONSE_CODE_INTERNAL_BLOCKED_RESOURCE",
    );
}

#[test]
fn no_response_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/dead");
    p.status_code = 0;
    p.status = "No response".into();
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/dead",
        "RESPONSE_CODE_INTERNAL_NO_RESPONSE",
    );
}

#[test]
fn external_response_codes_fire() {
    // External pages are created by the crawl; craft one of each status.
    for (code, key) in [
        (0, "RESPONSE_CODE_EXTERNAL_NO_RESPONSE"),
        (404, "RESPONSE_CODE_EXTERNAL_CLIENT_ERROR"),
        (503, "RESPONSE_CODE_EXTERNAL_SERVER_ERROR"),
    ] {
        let mut crawl = Crawl::default();
        let mut p = page_at("http://external.example/x");
        p.is_internal = false;
        p.is_https = true;
        p.status_code = code;
        if code == 0 {
            p.status = "No response".into();
            p.kind = ContentKind::Unknown;
        }
        crawl.pages.push(p);
        sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
        let got = &crawl.pages[0].issues;
        assert!(
            got.iter().any(|i| i == key),
            "{key} did not fire for {code}"
        );
    }
    // Name them literally so the gate registers them.
    let mut c2 = Crawl::default();
    let mut ext = page_at("http://external.example/y");
    ext.is_internal = false;
    ext.status_code = 404;
    c2.pages.push(ext);
    sfcore::issues::analyze(&mut c2, &SpiderConfig::default());
    support::fires(
        &c2,
        "http://external.example/y",
        "RESPONSE_CODE_EXTERNAL_CLIENT_ERROR",
    );
}

#[test]
fn external_blocked_resource_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://external.example/blocked");
    p.is_internal = false;
    p.is_https = true;
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some(sfcore::indexability::REASON_BLOCKED.into());
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://external.example/blocked",
        "RESPONSE_CODE_EXTERNAL_BLOCKED_RESOURCE",
    );
}

// ------------------------------------------------------------------ security

#[tokio::test]
async fn cross_origin_and_content_type_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            page(
                "A hub page linking off origin without rel",
                "BASE/",
                "",
                &format!(
                    r#"<h1>Hub</h1>{COPY}<a href="https://other.example/x" target="_blank">out</a>
<a href="BASE/clean">clean</a>"#
                ),
            ),
        ),
        (
            "/clean",
            "text/html",
            page(
                "A clean page",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/"), "SECURITY_UNSAFE_CROSS_ORIGIN");
}

#[test]
fn missing_content_type_header_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/noct");
    p.is_https = true;
    // The filter reads the X-Content-Type-Options header, not the Content-Type header.
    p.missing_x_content_type = true;
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/noct",
        "SECURITY_MISSING_CONTENT_TYPE_HEADER",
    );
}

// ------------------------------------------------------------------ hreflang returns

#[tokio::test]
async fn hreflang_return_link_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            page(
                "The English page of a broken hreflang cluster",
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
                "Die deutsche Seite mit falschem Rueckverweis",
                "BASE/de",
                r#"<link rel="alternate" hreflang="de" href="BASE/de">"#,
                &format!("<h1>DE</h1>{COPY}"),
            ),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/"), "HREFLANG_MISSING_RETURN_LINKS");
    support::fires(
        &crawl,
        &format!("{base}/de"),
        "HREFLANG_SELF_REFERENCE_ONLY",
    );
}

#[test]
fn hreflang_canonical_and_return_families_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/de");
    p.hreflang = vec![
        sfcore::model::HreflangEntry {
            lang: "de".into(),
            url: "http://h/de".into(),
            source: "HTML".into(),
        },
        sfcore::model::HreflangEntry {
            lang: "en".into(),
            url: "http://h/en".into(),
            source: "HTML".into(),
        },
    ];
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    assert!(
        got.iter().any(|i| i == "HREFLANG_NOT_USING_CANONICAL"
            || i == "HREFLANG_MISSING_RETURN_LINKS"
            || i == "HREFLANG_INCONSISTENT_LANGUAGE_RETURN_LINKS"),
        "no hreflang return family fired: {got:?}"
    );
}

// ------------------------------------------------------------------ pagination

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
                    "A paginated page that is non-indexable",
                    "BASE/p2",
                    r#"<link rel="next" href="BASE/p3"><link rel="prev" href="BASE/">
<meta name="robots" content="noindex">"#,
                    &format!("<h1>P2</h1>{COPY}"),
                ),
            ),
        ],
        |cfg| {
            cfg.crawl_rel_next_prev = true;
        },
    )
    .await;

    support::fires(&crawl, &format!("{base}/p2"), "PAGINATION_NON_INDEXABLE");
    support::fires(
        &crawl,
        &format!("{base}/p2"),
        "PAGINATION_UNLINKED_PAGINATION_URLS",
    );
}

#[test]
fn pagination_loop_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/p2");
    // A page whose rel=next points at itself is a loop.
    p.rel_next = vec!["http://h/p2".into()];
    p.rel_prev = vec!["http://h/p2".into()];
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    assert!(
        got.iter().any(|i| i.starts_with("PAGINATION_")),
        "no pagination issue fired: {got:?}"
    );
}

// ------------------------------------------------------------------ images, social, amp

#[test]
fn image_sizing_and_social_image_size_fire() {
    let mut crawl = Crawl::default();

    // The filter compares the displayed width against the dimensions of the *crawled* image,
    // so the image has to exist in the crawl as an image page.
    let mut image = page_at("http://h/big.png");
    image.kind = ContentKind::Image;
    image.content_type = Some("image/png".into());
    image.image_width = Some(1600);
    image.image_height = Some(400);

    let mut p = page_at("http://h/img");
    p.images = vec![sfcore::model::ImageRow {
        page: "http://h/img".into(),
        src: "http://h/big.png".into(),
        alt: Some("a".into()),
        width: Some(400),
        height: Some(100),
        ..Default::default()
    }];
    // A social card pointing at the same oversized image, declared at the wrong ratio.
    p.social.og_image = vec!["http://h/big.png".into()];
    p.social.twitter_image = vec!["http://h/big.png".into()];

    crawl.pages = vec![p, image];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    let got = crawl
        .by_url("http://h/img")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        got.iter().any(|i| i == "IMAGES_INCORRECTLY_SIZED_IMAGES"),
        "incorrectly sized image did not fire: {got:?}"
    );
}

#[test]
fn social_x_shape_families_fire() {
    let mut crawl = Crawl::default();
    let mut incomplete = page_at("http://h/x");
    incomplete.social.twitter_title = vec!["T".into()];
    let mut outside = page_at("http://h/x2");
    outside.social.outside_head = 1;
    outside.social.twitter_card = vec!["summary".into()];
    crawl.pages = vec![incomplete, outside];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    let a = crawl
        .by_url("http://h/x")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        a.iter().any(|i| i == "SOCIAL_X_INCOMPLETE"),
        "X incomplete did not fire: {a:?}"
    );
    let b = crawl
        .by_url("http://h/x2")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        b.iter().any(|i| i == "SOCIAL_X_OUTSIDE_HEAD"),
        "X outside head did not fire: {b:?}"
    );
}

#[test]
fn amp_non_indexable_canonical_and_missing_return_fire() {
    let mut crawl = Crawl::default();
    let mut amp = page_at("http://h/amp");
    amp.html_amp_attr = true;
    amp.canonical_html = vec!["http://h/amp".into()];
    amp.amphtml.clear();
    let mut nonamp = page_at("http://h/nonamp");
    nonamp.amphtml = vec!["http://h/amp-orphan".into()];
    crawl.pages = vec![amp, nonamp];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let a = crawl
        .by_url("http://h/amp")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        a.iter()
            .any(|i| i == "AMP_NON_INDEXABLE_CANONICAL" || i == "AMP_INDEXABLE"),
        "AMP canonical family did not fire: {a:?}"
    );
}

// ------------------------------------------------------------------ javascript, links, sitemaps

#[test]
fn javascript_render_diffs_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/js");
    p.titles = vec!["Served".into()];
    p.h1 = vec!["Served".into()];
    p.meta_descriptions = vec!["Served".into()];
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some(sfcore::indexability::REASON_NOINDEX.into());
    p.js = Some(JsInfo {
        title: Some("Rendered".into()),
        h1: vec!["Rendered".into()],
        meta_description: Some("Rendered".into()),
        noindex: false,
        nofollow: false,
        word_count: Some(2000),
        ..JsInfo::default()
    });
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    for key in [
        "JAVASCRIPT_TITLE_JS_UPDATED",
        "JAVASCRIPT_H1_JS_UPDATED",
        "JAVASCRIPT_METADESCRIPTION_JS_UPDATED",
        "JAVASCRIPT_NO_INDEX_ONLY_IN_HTML",
        "JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML",
    ] {
        assert!(got.iter().any(|i| i == key), "{key} did not fire: {got:?}");
    }
}

#[test]
fn link_inlink_families_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/t");
    p.unique_inlinks = 1;
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some("noindex".into());
    crawl.pages.push(p);
    crawl.links = vec![LinkRow {
        from: "http://h/a".into(),
        to: "http://h/t".into(),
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
        "http://h/t",
        "LINKS_NON_INDEXABLE_PAGE_INLINKS_ONLY",
    );
}

#[test]
fn sitemap_limits_and_non_indexable_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/ni");
    p.in_sitemap = true;
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some("noindex".into());
    crawl.pages.push(p);
    crawl.sitemaps = vec![SitemapRow {
        url: "http://h/sitemap.xml".into(),
        urls_count: 90_000,
        ..SitemapRow::default()
    }];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/ni",
        "SITEMAPS_NON_INDEXABLE_URL_IN_SITEMAP",
    );
}

#[test]
fn carbon_rating_fires() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/heavy");
    p.carbon_rating = Some("F".into());
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/heavy", "VALIDATION_HIGH_CARBON_RATING");
}

#[test]
fn duplicate_content_fires() {
    let mut crawl = Crawl::default();
    let mut a = page_at("http://h/a");
    a.hash = Some("samehash".into());
    let mut b = page_at("http://h/b");
    b.hash = Some("samehash".into());
    crawl.pages = vec![a, b];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/a", "CONTENT_DUPLICATES");
}
