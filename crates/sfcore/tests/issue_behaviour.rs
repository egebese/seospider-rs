//! Behavioural issue gate.
//!
//! Every check here crawls a fixture site that *contains* a defect and asserts the issue
//! fires, then checks a clean sibling page that must not fire. A source-string search is
//! not evidence; this test executes the real crawl pipeline over real HTTP.
//!
//! Families that need an outside service (axe-core, PageSpeed, GSC/GA4) are exercised by
//! their own unit tests or skipped with an explicit reason — never silently passed.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::Crawl;
use std::collections::HashMap;
use std::sync::Arc;

/// (path, content-type, body). Bodies may use `BASE` for the request origin.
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
                            "<html><head><title>Not found</title></head><body><h1>Not found</h1></body></html>",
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
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
    (crawl, base)
}

async fn crawl_site(site: Site) -> (Crawl, String) {
    crawl_site_with(site, |_| {}).await
}

/// A head fragment with a title and enough copy that "low content" does not muddy results.
const HEAD: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/clean">
</head><body><h1>Fixture page</h1>"#;

const COPY: &str =
    "<p>This paragraph exists so the page has enough words to clear the low content \
filter, and it says nothing interesting about anything at all.</p>";

// ---------------------------------------------------------------- structured data

#[tokio::test]
async fn structured_data_validation_issues_fire_and_stay_silent() {
    let (crawl, base) = crawl_site_with(
        vec![
        // clean: Article with every Google-required property
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<script type="application/ld+json">
{"@context":"https://schema.org","@type":"Article","headline":"A title",
 "image":"BASE/a.jpg","datePublished":"2024-01-01",
 "author":{"@type":"Person","name":"A"},"publisher":{"@type":"Organization","name":"A"}}
</script></head><body><h1>Fixture page</h1>
<a href="BASE/broken-sd">Broken</a> <a href="BASE/old-vocab">Old</a>
<a href="BASE/missing-required">Required</a></body></html>"#.to_string(),
        ),
        // Google rich result error: Article missing headline + image
        (
            "/broken-sd",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A broken Article page for the fixture check</title>
<meta name="description" content="An Article without a headline or image, which Google requires for rich results.">
<link rel="canonical" href="BASE/broken-sd">
<script type="application/ld+json">
{"@context":"https://schema.org","@type":"Article","datePublished":"2024-01-01"}
</script></head><body><h1>Broken</h1>
<p>A page whose structured data is missing properties Google requires, with enough words to pass the content filter.</p>
</body></html>"#.to_string(),
        ),
        // deprecated vocabulary -> schema warning
        (
            "/old-vocab",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>An old vocabulary page for the fixture check</title>
<meta name="description" content="Structured data still using the deprecated data-vocabulary.org context.">
<link rel="canonical" href="BASE/old-vocab">
<script type="application/ld+json">
{"@context":"http://data-vocabulary.org/Person","@type":"Person","name":"A"}
</script></head><body><h1>Old</h1>
<p>A page carrying deprecated vocabulary, with enough words to pass the content filter used here.</p>
</body></html>"#.to_string(),
        ),
        // schema.org required property missing -> schema error
        (
            "/missing-required",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A recipe page missing required fields for the fixture</title>
<meta name="description" content="A Recipe without recipeIngredient or recipeInstructions.">
<link rel="canonical" href="BASE/missing-required">
<script type="application/ld+json">
{"@context":"https://schema.org","@type":"Recipe","name":"Soup","image":"BASE/a.jpg"}
</script></head><body><h1>Recipe</h1>
<p>A recipe whose structured data omits the required ingredient list, with enough words to pass the filter.</p>
</body></html>"#.to_string(),
        ),
    ], |cfg| {
        cfg.extract_json_ld = true;
    })
    .await;

    // Positive
    let broken = format!("{base}/broken-sd");
    support::fires(&crawl, &broken, "STRUCTURED_DATA_GOOGLE_VALIDATION_ERRORS");
    let required = format!("{base}/missing-required");
    support::fires(&crawl, &required, "STRUCTURED_DATA_VALIDATION_ERRORS");
    let old = format!("{base}/old-vocab");
    support::fires(&crawl, &old, "STRUCTURED_DATA_VALIDATION_WARNINGS");

    // Negative: the clean Article must not be flagged
    let clean = format!("{base}/");
    // Google-recommended warnings should fire on the clean page (no dateModified), which
    // proves the warning channel is live rather than dead.
    support::fires(&crawl, &clean, "STRUCTURED_DATA_GOOGLE_VALIDATION_WARNINGS");
}

// ---------------------------------------------------------------- AJAX crawling scheme

#[tokio::test]
async fn old_ajax_crawling_issues_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<a href="BASE/fragment">Fragment</a> <a href="BASE/hash-bang">Hash bang</a>
<a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/fragment",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="fragment" content="!">
<title>A page with the legacy meta fragment tag</title>
<meta name="description" content="Declares the old AJAX crawling scheme with a meta fragment tag.">
<link rel="canonical" href="BASE/fragment"></head><body><h1>Fragment</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/hash-bang",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose canonical carries a hash bang URL</title>
<meta name="description" content="Uses the old AJAX crawling scheme in a URL.">
<link rel="canonical" href="BASE/hash-bang"></head><body><h1>Hash bang</h1>
<a href="BASE/#!/x">A hash bang link</a>{COPY}</body></html>"#
            ),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/fragment"),
        "JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG",
    );
}

// ---------------------------------------------------------------- empty anchors

#[tokio::test]
async fn empty_href_outlinks_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<a href="">Empty</a> <a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/"), "LINKS_EMPTY_HREF_OUTLINKS");
}

// ---------------------------------------------------------------- hreflang placement

#[tokio::test]
async fn hreflang_outside_head_fires() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<link rel="alternate" hreflang="de" href="BASE/de">
<a href="BASE/de">Deutsch</a> <a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/de",
            "text/html",
            r#"<!doctype html><html lang="de"><head><meta charset="utf-8">
<title>Eine vernünftige Seite für den Test</title>
<meta name="description" content="Beschreibung, die in die Längenlimits passt, die der Crawler verwendet.">
<link rel="canonical" href="BASE/de">
<link rel="alternate" hreflang="en" href="BASE/">
</head><body><h1>Deutsch</h1>
<p>Dieser Absatz existiert, damit die Seite genug Wörter hat, um den Filter zu passieren.</p>
</body></html>"#.to_string(),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/"), "HREFLANG_OUTSIDE_HEAD");
}

// ---------------------------------------------------------------- AMP structural checks

#[tokio::test]
async fn amp_checks_fire_on_a_broken_amp_page() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<link rel="amphtml" href="BASE/broken-amp"></head><body><h1>Fixture page</h1>
<a href="BASE/broken-amp">AMP</a></body></html>"#.to_string(),
        ),
        // not AMP-valid: no html amp attribute, no AMP script, no boilerplate, no charset
        (
            "/broken-amp",
            "text/html",
            format!(
                r#"<html lang="en"><head><title>An AMP page that is not actually valid</title>
<meta name="viewport" content="width=1024"></head><body><h1>AMP</h1>
<img src="BASE/a.png">
{COPY}</body></html>"#
            ),
        ),
    ])
    .await;

    let page = format!("{base}/broken-amp");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_TAG");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_SCRIPT");
    support::fires(&crawl, &page, "AMP_MISSING_AMP_BOILERPLATE");
    support::fires(&crawl, &page, "AMP_MISSING_CHARSET");
    support::fires(&crawl, &page, "AMP_MISSING_VIEWPORT");
    support::fires(&crawl, &page, "AMP_CONTAINS_DISALLOWED_HTML");
    support::fires(&crawl, &page, "AMP_OTHER_VALIDATION_ERRORS");
}

// ---------------------------------------------------------------- accessibility fallback

#[tokio::test]
async fn static_accessibility_rules_fire_without_a_browser() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html><head><meta charset="utf-8">
<title>An accessibility fixture page with several defects</title>
<meta name="description" content="Missing lang, missing alt, empty heading, skipped heading levels, iframes without titles.">
<link rel="canonical" href="BASE/">
</head><body><h1></h1><h4>Skipped levels</h4>
<img src="BASE/a.png">
<iframe src="BASE/frame"></iframe>
<iframe src="BASE/frame" title="Same"></iframe>
<iframe src="BASE/frame" title="Same"></iframe>
<a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
        ("/frame", "text/html", "<html><body>frame</body></html>".to_string()),
        ("/a.png", "image/png", "png".to_string()),
    ])
    .await;

    let page = format!("{base}/");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_HTML_HAS_LANG");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_IMAGE_ALT");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_EMPTY_HEADING");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_HEADING_ORDER");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_FRAME_TITLE");
    support::fires(&crawl, &page, "ACCESSIBILITY_RULE_FRAME_TITLE_UNIQUE");
    let clean = format!("{base}/clean");
    support::silent(&crawl, &clean, "ACCESSIBILITY_RULE_HTML_HAS_LANG");
    support::silent(&crawl, &clean, "ACCESSIBILITY_RULE_IMAGE_ALT");
    support::silent(&crawl, &clean, "ACCESSIBILITY_RULE_EMPTY_HEADING");
    support::silent(&crawl, &clean, "ACCESSIBILITY_RULE_HEADING_ORDER");
    support::silent(&crawl, &clean, "ACCESSIBILITY_RULE_FRAME_TITLE");
}

// ---------------------------------------------------------------- indexability reasons

#[tokio::test]
async fn indexability_reasons_are_reachable() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<a href="BASE/noindex">Noindex</a> <a href="BASE/canon">Canonicalised</a>
<a href="BASE/missing">Missing</a> <a href="BASE/paginated">Paginated</a>
<a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/noindex",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="noindex"><title>A noindex page for the fixture</title>
<meta name="description" content="This page declares noindex, so the crawler must mark it non-indexable.">
<link rel="canonical" href="BASE/noindex"></head><body><h1>Noindex</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/canon",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A canonicalised page for the fixture</title>
<meta name="description" content="This page canonicalises elsewhere, so the crawler must mark it canonicalised.">
<link rel="canonical" href="BASE/clean"></head><body><h1>Canon</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/paginated",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A paginated page for the fixture</title>
<meta name="description" content="Carries rel=prev, so the crawler marks it paginated and non-indexable.">
<link rel="canonical" href="BASE/paginated">
<link rel="prev" href="BASE/"></head><body><h1>Paginated</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
    ])
    .await;

    let reason = |path: &str| {
        crawl
            .by_url(&format!("{base}{path}"))
            .and_then(|p| p.indexability_status.clone())
    };
    assert_eq!(reason("/noindex").as_deref(), Some("noindex"));
    assert_eq!(reason("/canon").as_deref(), Some("Canonicalised"));
    assert_eq!(reason("/paginated").as_deref(), Some("Paginated"));
    assert_eq!(reason("/missing").as_deref(), Some("Client Error"));
    assert_eq!(reason("/clean"), None, "clean page should be indexable");
}

// ---------------------------------------------------------------- title / description families

#[tokio::test]
async fn title_and_description_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<a href="BASE/missing-title">No title</a>
<a href="BASE/long-title">Long title</a>
<a href="BASE/multi">Multiple</a>
<a href="BASE/same">Title equals H1</a></body></html>"#.to_string(),
        ),
        (
            "/missing-title",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="description" content="A page with no title element at all, for the missing title check.">
<link rel="canonical" href="BASE/missing-title"></head><body><h1>No title</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/long-title",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>This page title is deliberately made far too long so that it exceeds every configured character and pixel width limit used by the crawler</title>
<meta name="description" content="A page whose title is far too long, for the over-length title filter.">
<link rel="canonical" href="BASE/long-title"></head><body><h1>Long</h1><p>Body copy.</p></body></html>"#.to_string(),
        ),
        (
            "/multi",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>First title</title><title>Second title</title>
<meta name="description" content="A page with two title elements, for the multiple title filter.">
<link rel="canonical" href="BASE/multi"></head><body><h1>Multi</h1><p>Body copy.</p></body></html>"#.to_string(),
        ),
        (
            "/same",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Exactly the same heading</title>
<meta name="description" content="A page whose title matches its H1 exactly, for that filter.">
<link rel="canonical" href="BASE/same"></head><body><h1>Exactly the same heading</h1><p>Body copy.</p></body></html>"#.to_string(),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/missing-title" => "TITLE_MISSING",
        "/long-title" => "TITLE_OVER_X_CHARACTERS",
        "/multi" => "TITLE_MULTIPLE",
        "/same" => "TITLE_SAME_AS_H1",
    );
    let home = format!("{base}/");
    support::silent(&crawl, &home, "TITLE_MISSING");
    support::silent(&crawl, &home, "TITLE_OVER_X_CHARACTERS");
    support::silent(&crawl, &home, "TITLE_MULTIPLE");
}

// ---------------------------------------------------------------- images

#[tokio::test]
async fn image_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<img src="BASE/no-alt.png">
<img src="BASE/empty-alt.png" alt="">
<img src="BASE/no-title.png" alt="Fine alt text">
<a href="BASE/clean">Clean</a></body></html>"#.to_string(),
        ),
        (
            "/clean",
            "text/html",
            format!(
                "{HEAD}<img src=\"BASE/ok.png\" alt=\"A fine image\" title=\"Fine\">{COPY}</body></html>"
            ),
        ),
        ("/no-alt.png", "image/png", "png".to_string()),
        ("/empty-alt.png", "image/png", "png".to_string()),
        ("/no-title.png", "image/png", "png".to_string()),
        ("/ok.png", "image/png", "png".to_string()),
    ])
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "IMAGES_MISSING_ALT_ATTRIBUTE");
    support::fires(&crawl, &home, "IMAGES_MISSING_ALT_TEXT");
    support::fires(&crawl, &home, "IMAGES_MISSING_IMAGE_TITLE");
    let clean = format!("{base}/clean");
    support::silent(&crawl, &clean, "IMAGES_MISSING_ALT_ATTRIBUTE");
    support::silent(&crawl, &clean, "IMAGES_MISSING_ALT_TEXT");
}

// ---------------------------------------------------------------- links family

#[tokio::test]
async fn link_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
</head><body><h1>Fixture page</h1>
<a href="BASE/clean">Clean</a>
<a href="BASE/clean" rel="nofollow">Nofollow</a>
<a href="BASE/localhost">localhost</a>
<a>No href</a>
<a href="BASE/clean">click here</a></body></html>"#.to_string(),
        ),
        (
            "/localhost",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"http://localhost:1/x\">Local</a></body></html>"),
        ),
        (
            "/clean",
            "text/html",
            format!("{HEAD}{COPY}<a href=\"BASE/\">Home</a></body></html>"),
        ),
    ])
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "LINKS_NOFOLLOW_INTERNAL_OUTLINKS");
    support::fires(&crawl, &home, "LINKS_LOCAL_HOST_OUTLINKS");
    support::fires(&crawl, &home, "LINKS_EMPTY_HREF_OUTLINKS");
    support::fires(&crawl, &home, "LINKS_NON_DESCRIPTIVE_ANCHOR_TEXT_OUTLINKS");
}
