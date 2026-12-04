//! Behavioural gate, part 2: the remaining crawl-data families.
//!
//! Companion to `issue_behaviour.rs`. Each test serves a site that contains one specific
//! defect and asserts the corresponding filter fires, plus a clean sibling that must not.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::Crawl;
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

async fn crawl_site(site: Site, tweak: impl FnOnce(&mut SpiderConfig)) -> (Crawl, String) {
    let base = serve(site).await;
    let mut cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
    (crawl, base)
}

fn has(crawl: &Crawl, url: &str, issue: &str) -> bool {
    crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == issue))
        .unwrap_or(false)
}

const COPY: &str =
    "<p>This paragraph exists so the page has enough words to clear the low content \
filter, and it says nothing interesting about anything at all.</p>";

const CLEAN: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/clean"></head><body><h1>Fixture page</h1>
<p>This paragraph exists so the page has enough words to clear the low content filter, and it says nothing interesting about anything at all.</p>
<a href="BASE/">Home</a></body></html>"#;

// ------------------------------------------------------------------ URL family

#[tokio::test]
async fn url_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="/UPPER_Case">Upper and underscore</a>
<a href="/a//b">Double slash</a>
<a href="/space%20in%20name">Space</a>
<a href="/with?utm_source=x">Param</a>
<a href="/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/clean",
                "text/html",
                CLEAN.to_string(),
            ),
            (
                "/UPPER_Case",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/UPPER_Case"),
            ),
            (
                "/a//b",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/a//b"),
            ),
            (
                "/space in name",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/space in name"),
            ),
            (
                "/with?utm_source=x",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/with"),
            ),
        ],
        |_| {},
    )
    .await;

    support::fires(&crawl, &format!("{base}/UPPER_Case"), "URL_UPPERCASE");
    support::fires(&crawl, &format!("{base}/UPPER_Case"), "URL_UNDERSCORES");
    support::fires(&crawl, &format!("{base}/a//b"), "URL_MULTIPLE_SLASHES");
    support::fires(
        &crawl,
        &format!("{base}/with?utm_source=x"),
        "URL_GA_TRACKING_PARAMETERS",
    );
    support::fires(
        &crawl,
        &format!("{base}/with?utm_source=x"),
        "URL_PARAMETERS",
    );
    // The crawler stores the percent-encoded URL it requested.
    let space_url = crawl
        .pages
        .iter()
        .map(|p| p.address.clone())
        .find(|a| a.contains("space"))
        .expect("space URL crawled");
    assert!(
        crawl
            .by_url(&space_url)
            .map(|p| p.issues.iter().any(|i| i == "URL_CONTAINS_SPACE"))
            .unwrap_or(false),
        "URL_CONTAINS_SPACE did not fire on {space_url}"
    );
}

// ------------------------------------------------------------------ canonical family

#[tokio::test]
async fn canonical_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/missing-canon">Missing</a>
<a href="BASE/multi-canon">Multiple</a>
<a href="BASE/relative-canon">Relative</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/missing-canon",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with no canonical element for the fixture</title>
<meta name="description" content="No canonical link element at all, so the missing canonical filter must fire.">
</head><body><h1>Missing</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/multi-canon",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with two conflicting canonical elements</title>
<meta name="description" content="Two canonical link elements pointing at different URLs.">
<link rel="canonical" href="BASE/multi-canon">
<link rel="canonical" href="BASE/clean">
</head><body><h1>Multiple</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/relative-canon",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose canonical is a relative URL</title>
<meta name="description" content="The canonical is declared as a path rather than an absolute URL.">
<link rel="canonical" href="/relative-canon">
</head><body><h1>Relative</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    let base_url = |p: &str| format!("{base}{p}");
    support::fires(&crawl, &base_url("/missing-canon"), "CANONICALS_MISSING");
    support::fires(&crawl, &base_url("/multi-canon"), "CANONICALS_MULTIPLE");
    support::fires(
        &crawl,
        &base_url("/multi-canon"),
        "CANONICALS_MULTIPLE_CONFLICTING",
    );
    support::fires(
        &crawl,
        &base_url("/relative-canon"),
        "CANONICALS_CANONICAL_IS_RELATIVE",
    );
}

// ------------------------------------------------------------------ directives family

#[tokio::test]
async fn directives_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/nosnippet">Nosnippet</a>
<a href="BASE/noimageindex">Noimageindex</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/nosnippet",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="nosnippet,notranslate">
<title>A page carrying nosnippet and notranslate directives</title>
<meta name="description" content="Declares nosnippet and notranslate so the directive filters fire.">
<link rel="canonical" href="BASE/nosnippet">
</head><body><h1>Nosnippet</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/noimageindex",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="noimageindex">
<title>A page carrying the noimageindex directive</title>
<meta name="description" content="Declares noimageindex so that directive filter fires.">
<link rel="canonical" href="BASE/noimageindex">
</head><body><h1>Noimageindex</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    let nosnippet = format!("{base}/nosnippet");
    support::fires(&crawl, &nosnippet, "DIRECTIVES_NOSNIPPET");
    support::fires(&crawl, &nosnippet, "DIRECTIVES_NOTRANSLATE");
    support::fires(
        &crawl,
        &format!("{base}/noimageindex"),
        "DIRECTIVES_NOIMAGEINDEX",
    );
}

// ------------------------------------------------------------------ pagination family

#[tokio::test]
async fn pagination_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/page2">Page 2</a> <a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            // rel=next with no matching rel=prev on the target: a sequence error
            (
                "/page2",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>The second page of a paginated sequence for the fixture</title>
<meta name="description" content="Declares rel=next pointing at a URL that does not link back.">
<link rel="canonical" href="BASE/page2">
<link rel="next" href="BASE/page3">
<link rel="next" href="BASE/page4">
</head><body><h1>Page 2</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/page3",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>The third page of a paginated sequence for the fixture</title>
<meta name="description" content="Points back with rel=next rather than rel=prev, which breaks the sequence.">
<link rel="canonical" href="BASE/page3">
</head><body><h1>Page 3</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |cfg| {
            cfg.crawl_rel_next_prev = true;
        },
    )
    .await;

    let page2 = format!("{base}/page2");
    support::fires(&crawl, &page2, "PAGINATION_MULTIPLE_PAGINATION_URLS");
    support::fires(&crawl, &page2, "PAGINATION_SEQUENCE_ERROR");
    support::fires(&crawl, &page2, "PAGINATION_PAGINATION_NOT_IN_ANCHOR");
}

// ------------------------------------------------------------------ validation family

#[tokio::test]
async fn validation_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/no-head">No head</a>
<a href="BASE/bad-head">Bad head</a>
<a href="BASE/two-heads">Two heads</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/no-head",
                "text/html",
                "<!doctype html><html lang=\"en\"><body><h1>No head</h1><p>This page has no head element at all, which the validation tab reports with enough words in the body to pass the content filter.</p></body></html>".to_string(),
            ),
            (
                "/bad-head",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with an invalid element inside head</title>
<meta name="description" content="Has a div inside head, which is invalid HTML.">
<link rel="canonical" href="BASE/bad-head">
<div>not allowed here</div>
</head><body><h1>Bad head</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/two-heads",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with two head elements for the fixture</title>
<meta name="description" content="Two head elements, which is invalid HTML.">
<link rel="canonical" href="BASE/two-heads">
</head><head><meta name="x" content="y"></head><body><h1>Two heads</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    support::fires(
        &crawl,
        &format!("{base}/no-head"),
        "VALIDATION_MISSING_HEAD",
    );
    support::fires(
        &crawl,
        &format!("{base}/bad-head"),
        "VALIDATION_INVALID_ELEMENTS_IN_HEAD",
    );
    support::fires(
        &crawl,
        &format!("{base}/two-heads"),
        "VALIDATION_MULTIPLE_HEADS",
    );
}

// ------------------------------------------------------------------ content family

#[tokio::test]
async fn content_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/dup1">Dup 1</a> <a href="BASE/dup2">Dup 2</a>
<a href="BASE/lorem">Lorem</a> <a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            // Byte-identical bodies: the canonical would differ, so omit it for both and
            // let the crawler's exact-duplicate check compare MD5s of the served bytes.
            (
                "/dup1",
                "text/html",
                format!(
                    "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Identical page for the duplicate check</title><meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\"></head><body><h1>Same</h1>{COPY}</body></html>"
                ),
            ),
            (
                "/dup2",
                "text/html",
                format!(
                    "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Identical page for the duplicate check</title><meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\"></head><body><h1>Same</h1>{COPY}</body></html>"
                ),
            ),
            (
                "/lorem",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page using lorem ipsum placeholder copy</title>
<meta name="description" content="Contains lorem ipsum, which the content tab flags.">
<link rel="canonical" href="BASE/lorem">
</head><body><h1>Lorem</h1>
<p>Lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    let dup1 = format!("{base}/dup1");
    let dup2 = format!("{base}/dup2");
    let flagged =
        has(&crawl, &dup1, "CONTENT_DUPLICATES") || has(&crawl, &dup2, "CONTENT_DUPLICATES");
    assert!(
        flagged,
        "exact duplicate did not fire on either page: {:?} / {:?}",
        crawl.by_url(&dup1).map(|p| &p.hash),
        crawl.by_url(&dup2).map(|p| &p.hash)
    );
    support::fires(
        &crawl,
        &format!("{base}/lorem"),
        "CONTENT_LOREM_IPSUM_PLACEHOLDER",
    );
}

// ------------------------------------------------------------------ security family

#[tokio::test]
async fn security_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/form">Form</a> <a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/form",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with an insecure form action for the fixture</title>
<meta name="description" content="The form posts over HTTP, which the security tab flags.">
<link rel="canonical" href="BASE/form">
</head><body><h1>Form</h1>
<form action="http://insecure.example.com/post" method="post">
<input type="password" name="p">
</form>
<p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    // The fixture server is plain HTTP, so every page is an HTTP URL.
    let home = format!("{base}/");
    support::fires(&crawl, &home, "SECURITY_HTTP");
    let form = format!("{base}/form");
    support::fires(&crawl, &form, "SECURITY_FORM_URL_INSECURE");
    support::fires(&crawl, &form, "SECURITY_FORM_ON_HTTP_PAGE");
}

// ------------------------------------------------------------------ sitemap family

#[tokio::test]
async fn sitemap_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/not-in-sitemap">Not in sitemap</a></body></html>"#
                    .to_string(),
            ),
            (
                "/not-in-sitemap",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/not-in-sitemap"),
            ),
            (
                "/robots.txt",
                "text/plain",
                "User-agent: *\nSitemap: BASE/sitemap.xml\n".to_string(),
            ),
            (
                "/sitemap.xml",
                "application/xml",
                r#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
<url><loc>BASE/</loc></url>
<url><loc>BASE/orphan-only</loc></url></urlset>"#
                    .to_string(),
            ),
            (
                "/orphan-only",
                "text/html",
                CLEAN.replace("BASE/clean", "BASE/orphan-only"),
            ),
        ],
        |cfg| {
            cfg.crawl_sitemaps = true;
        },
    )
    .await;

    // A sitemap was discovered and parsed.
    assert!(
        !crawl.sitemaps.is_empty(),
        "sitemap not discovered from robots.txt"
    );
    let orphan = format!("{base}/orphan-only");
    support::fires(&crawl, &orphan, "SITEMAPS_ORPHAN_URL");
    let not_in = format!("{base}/not-in-sitemap");
    support::fires(&crawl, &not_in, "SITEMAPS_NOT_IN_SITEMAP");
}

// ------------------------------------------------------------------ response codes

#[tokio::test]
async fn response_code_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/missing">404</a> <a href="BASE/redir">Redirect</a>
<a href="BASE/loop">Loop</a> <a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |_| {},
    )
    .await;

    let home = format!("{base}/");
    support::fires(
        &crawl,
        &format!("{base}/missing"),
        "RESPONSE_CODE_INTERNAL_CLIENT_ERROR",
    );
    support::silent(&crawl, &home, "RESPONSE_CODE_INTERNAL_CLIENT_ERROR");
}

// ------------------------------------------------------------------ social family

#[tokio::test]
async fn social_family_fires() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<meta property="og:url" content="BASE/">
<meta property="og:title" content="Only a title">
</head><body><h1>Fixture page</h1>
<a href="BASE/complete">Complete</a> <a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            // incomplete OG (no description/image) and no X card at all
            (
                "/complete",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with complete Open Graph tags for the fixture</title>
<meta name="description" content="Has every basic OG tag plus X card tags.">
<link rel="canonical" href="BASE/complete">
<meta property="og:url" content="BASE/complete">
<meta property="og:title" content="Complete">
<meta property="og:description" content="Complete description.">
<meta property="og:image" content="BASE/og.jpg">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="Complete">
<meta name="twitter:description" content="Complete description.">
<meta name="twitter:image" content="BASE/og.jpg">
</head><body><h1>Complete</h1><p>This paragraph exists so the page has enough words to clear the low content filter.</p></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
            ("/og.jpg", "image/jpeg", "jpeg".to_string()),
        ],
        |_| {},
    )
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "SOCIAL_OG_INCOMPLETE");
    support::fires(&crawl, &home, "SOCIAL_X_MISSING");
    let complete = format!("{base}/complete");
    support::silent(&crawl, &complete, "SOCIAL_OG_INCOMPLETE");
    support::silent(&crawl, &complete, "SOCIAL_X_MISSING");
}

// ------------------------------------------------------------------ javascript family

#[tokio::test]
async fn javascript_link_and_scheme_issues_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="javascript:void(0)">JS link</a>
<div onclick="location.href=BASE/onclick">Click</div>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", CLEAN.to_string()),
        ],
        |cfg| {
            cfg.store_uncrawlable_links = true;
        },
    )
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "JAVASCRIPT_CONTAINS_JS_LINKS");
    support::fires(&crawl, &home, "LINKS_CONTAINS_UNCRAWLABLE");
}

// ------------------------------------------------------------------ hreflang return links

#[tokio::test]
async fn hreflang_return_link_issues_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<link rel="alternate" hreflang="de" href="BASE/de">
<link rel="alternate" hreflang="en" href="BASE/">
</head><body><h1>Fixture page</h1><a href="BASE/de">Deutsch</a></body></html>"#
                    .to_string(),
            ),
            // declares en back but no de, so the pair is inconsistent and missing returns
            (
                "/de",
                "text/html",
                r#"<!doctype html><html lang="de"><head><meta charset="utf-8">
<title>Eine Seite ohne korrekte Rückverweise für den Test</title>
<meta name="description" content="Diese Seite verweist nur auf sich selbst, nicht auf die englische Variante.">
<link rel="canonical" href="BASE/de">
<link rel="alternate" hreflang="de" href="BASE/de">
</head><body><h1>Deutsch</h1>
<p>Dieser Absatz existiert, damit die Seite genug Wörter hat, um den Filter zu passieren.</p></body></html>"#
                    .to_string(),
            ),
        ],
        |_| {},
    )
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "HREFLANG_MISSING_RETURN_LINKS");
    support::fires(
        &crawl,
        &format!("{base}/de"),
        "HREFLANG_SELF_REFERENCE_ONLY",
    );
}

// ------------------------------------------------------------------ near duplicates

#[tokio::test]
async fn near_duplicate_family_fires() {
    // Shingles are whitespace-separated words, so a page's fingerprint is the set of its
    // words. Distinct numbered tokens make the Jaccard similarity of these fixtures exact
    // and independent of word order.
    let words = |range: std::ops::RangeInclusive<u32>| {
        range
            .map(|n| format!("token{n:04}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let body_a = words(1..=120);
    // One word replaced: Jaccard is 119 / 121 = 0.983. Bit agreement is 0.5 + 0.5*J, and the
    // score undoes that offset, so the Spider reports roughly 100*J. On this 256-bit pairing
    // the estimate comes out at 98, which is what the assertion below allows for.
    let body_b = format!("{} replaced0120", words(1..=119));
    // Shares half the vocabulary: Jaccard is 60 / 180 = 0.33, far below the 90 threshold.
    let body_c = format!("{} {}", words(1..=60), words(201..=260));
    assert_ne!(
        body_a, body_b,
        "bodies must differ for a near-duplicate test"
    );

    let page = |body: &str, title: &str, canonical: &str, robots: &str| {
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title>{robots}<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\"><link rel=\"canonical\" href={canonical}></head><body><h1>Same body</h1><p>{body}</p><a href=\"BASE/\">Home</a></body></html>"
        )
    };
    let noindex = "<meta name=\"robots\" content=\"noindex\">";
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/n1">N1</a> <a href="BASE/n2">N2</a> <a href="BASE/n3">N3</a> <a href="BASE/n4">N4</a></body></html>"#
                    .to_string(),
            ),
            ("/n1", "text/html", page(&body_a, "Near duplicate page one", "BASE/n1", "")),
            ("/n2", "text/html", page(&body_b, "Near duplicate page two", "BASE/n2", "")),
            ("/n3", "text/html", page(&body_c, "Half overlapping page three", "BASE/n3", "")),
            // Identical copy, but non-indexable: left out of the comparison by
            // onlyIndexableForDuplicates, which defaults to true.
            ("/n4", "text/html", page(&body_a, "Noindex duplicate page four", "BASE/n4", noindex)),
        ],
        |cfg| {
            cfg.enable_near_duplicates = true;
            // Near duplicates are an analysis result, so the crawl has to run the analysis pass.
            cfg.crawl_analysis = true;
        },
    )
    .await;

    let url = |n: &str| format!("{base}/{n}");
    let (n1, n2, n3, n4) = (url("n1"), url("n2"), url("n3"), url("n4"));
    let count = |u: &str| {
        crawl
            .by_url(u)
            .map(|p| p.near_duplicates_count)
            .unwrap_or(0)
    };
    // Vacuous assertions are the easiest way to fake this test, so pin presence first.
    for n in ["n1", "n2", "n3", "n4"] {
        assert!(crawl.by_url(&url(n)).is_some(), "{n} must be crawled");
    }

    assert_eq!(
        count(&n1),
        1,
        "n1 must pair with n2 only (n3 differs, n4 is noindex)"
    );
    assert_eq!(count(&n2), 1, "n2 must pair with n1 only");
    assert_eq!(
        count(&n3),
        0,
        "a half-overlapping page is not a near duplicate"
    );
    assert_eq!(
        count(&n4),
        0,
        "a non-indexable page is excluded from the comparison"
    );

    assert!(
        has(&crawl, &n1, "CONTENT_NEAR_DUPLICATES") && has(&crawl, &n2, "CONTENT_NEAR_DUPLICATES"),
        "the near duplicate issue must fire on both members of the pair"
    );
    assert!(
        !has(&crawl, &n3, "CONTENT_NEAR_DUPLICATES"),
        "n3 must not be flagged"
    );

    let sim = crawl
        .by_url(&n1)
        .and_then(|p| p.near_duplicate_similarity)
        .expect("n1 must record a similarity");
    // ~98 by construction. The 256-bit estimate is within a percent or so. The score is
    // 100*J, so the default threshold of 90 means J roughly 0.90.
    assert!(
        (94..=100).contains(&sim),
        "similarity should sit near 97, was {sim}"
    );
    assert_eq!(
        crawl
            .by_url(&n1)
            .and_then(|p| p.closest_near_duplicate.clone()),
        Some(n2.clone()),
        "the closest match must be recorded"
    );
}

// ------------------------------------------------------------------ PDF links

#[tokio::test]
async fn a_linked_pdf_is_crawled_and_lands_in_the_pdf_filter() {
    // `extract.rs` tags an `.pdf` href as a `PDF` link, but `should_crawl_link` had no arm for
    // that type, so the link fell into the catch-all and was never requested. The Internal
    // tab's PDF filter could therefore never list anything.
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page that links to a PDF document in the same folder</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Index</h1>
<a href="BASE/doc.pdf">the document</a></body></html>"#
                    .to_string(),
            ),
            ("/doc.pdf", "application/pdf", "%PDF-1.4\n".to_string()),
        ],
        |_cfg| {},
    )
    .await;

    let pdf = format!("{base}/doc.pdf");
    let page = crawl
        .by_url(&pdf)
        .unwrap_or_else(|| panic!("the PDF was not crawled; pages: {:?}", crawl.pages.len()));
    assert_eq!(page.kind, sfcore::model::ContentKind::Pdf, "wrong kind");
    assert!(
        page.issues.iter().any(|i| i == "INTERNAL_PDF"),
        "the PDF filter tag is missing: {:?}",
        page.issues
    );
    // It belongs to the Internal tab, so the tab's own filter must find it.
    let rows = sfcore::exports::rows_for_filter(&crawl, "internal", Some("INTERNAL_PDF"));
    assert_eq!(rows.len(), 1, "the PDF filter must list exactly the PDF");
    assert_eq!(rows[0].address, pdf);
}

#[tokio::test]
async fn respect_rel_next_prev_drops_paginated_pages() {
    // `respectRelNextPrev` is documented as "as respectNoindex, for URLs with a rel=\"prev\",
    // that is every paginated page but the first". It was parsed and never read.
    let page = |n: u32, prev: bool| {
        let rel = if prev {
            "<link rel=\"prev\" href=\"BASE/page1\">".to_string()
        } else {
            String::new()
        };
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">
<title>Paginated page {n} with a title long enough to be analysed</title>
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">
<link rel=\"canonical\" href=\"BASE/page{n}\">{rel}</head><body><h1>Page {n}</h1>
<a href=\"BASE/page1\">first</a> <a href=\"BASE/page2\">second</a> <a href=\"BASE/page3\">third</a></body></html>"
        )
    };
    let site = || {
        vec![
            (
                "/",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A root page that links to the three paginated pages below</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Root</h1>\
<a href=\"BASE/page1\">one</a> <a href=\"BASE/page2\">two</a> <a href=\"BASE/page3\">three</a>\
</body></html>"
                    .to_string(),
            ),
            ("/page1", "text/html", page(1, false)),
            ("/page2", "text/html", page(2, true)),
            ("/page3", "text/html", page(3, true)),
        ]
    };

    // Without the option every page survives.
    // `crawl_site` starts at "/" and follows the links to the three pages.
    let (crawl, base) = crawl_site(site(), |_cfg| {}).await;
    // The root plus the three paginated pages.
    assert_eq!(
        crawl.pages.len(),
        4,
        "the root and all three pages should be kept"
    );
    assert!(crawl.by_url(&format!("{base}/page2")).is_some());

    // With it, the two pages carrying rel="prev" are dropped.
    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.store_rel_next_prev = true;
        cfg.respect_rel_next_prev = true;
    })
    .await;
    let kept: Vec<String> = crawl.pages.iter().map(|p| p.address.clone()).collect();
    assert!(
        crawl.by_url(&format!("{base}/page1")).is_some(),
        "the first page has no rel=prev and must stay; kept {kept:?}"
    );
    assert!(
        crawl.by_url(&format!("{base}/page2")).is_none(),
        "a page with rel=prev must be dropped; kept {kept:?}"
    );
    assert!(
        crawl.by_url(&format!("{base}/page3")).is_none(),
        "a page with rel=prev must be dropped; kept {kept:?}"
    );
    assert!(
        crawl.by_url(&format!("{base}/")).is_some(),
        "the root has no rel=prev and must stay"
    );
}

#[tokio::test]
async fn ignore_paginated_urls_excludes_them_from_duplicate_filters() {
    // `ignorePaginatedUrlsForDuplicateFilters` was parsed and never read, so a paginated series
    // whose pages share a title reported every one of them as a duplicate.
    let page = |n: u32, prev: bool| {
        let rel = if prev {
            "<link rel=\"prev\" href=\"BASE/p1\">".to_string()
        } else {
            "<link rel=\"next\" href=\"BASE/p2\">".to_string()
        };
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">
<title>Shared title across the paginated series</title>
<meta name=\"description\" content=\"A shared description that sits inside the length limits the crawler uses.\">
<link rel=\"canonical\" href=\"BASE/p{n}\">{rel}</head><body><h1>Part {n}</h1>
<a href=\"BASE/p1\">one</a> <a href=\"BASE/p2\">two</a></body></html>"
        )
    };
    let site = || {
        vec![
            (
                "/",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A root page that links to the paginated series</title>\
<meta name=\"description\" content=\"A distinct description for the root page of this fixture.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Root</h1>\
<a href=\"BASE/p1\">one</a> <a href=\"BASE/p2\">two</a></body></html>"
                    .to_string(),
            ),
            ("/p1", "text/html", page(1, false)),
            ("/p2", "text/html", page(2, true)),
        ]
    };

    // With the option off: both paginated pages share a title, so both are flagged.
    // Disable `ignore_non_indexable_urls_for_issues` in both runs to isolate
    // `ignore_paginated_urls_for_duplicate_filters` (since `rel="prev"` marks p2 Paginated).
    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.store_rel_next_prev = true;
        cfg.ignore_non_indexable_urls_for_issues = false;
        cfg.ignore_paginated_urls_for_duplicate_filters = false;
    })
    .await;
    let flagged = |c: &Crawl, n: &str| has(c, &format!("{base}/{n}"), "TITLE_DUPLICATE");
    assert!(
        flagged(&crawl, "p1"),
        "p1 should be flagged when ignorePaginatedUrlsForDuplicateFilters is false"
    );
    assert!(
        flagged(&crawl, "p2"),
        "p2 should be flagged when ignorePaginatedUrlsForDuplicateFilters is false"
    );

    // By default (`ignorePaginatedUrlsForDuplicateFilters = true`), paginated pages are left out
    // of the duplicate counts, so neither is flagged.
    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.store_rel_next_prev = true;
        cfg.ignore_non_indexable_urls_for_issues = false;
        assert!(cfg.ignore_paginated_urls_for_duplicate_filters);
    })
    .await;
    assert!(
        !has(&crawl, &format!("{base}/p1"), "TITLE_DUPLICATE"),
        "p1 is paginated and must not be a duplicate"
    );
    assert!(
        !has(&crawl, &format!("{base}/p2"), "TITLE_DUPLICATE"),
        "p2 is paginated and must not be a duplicate"
    );
}

// ------------------------------------------------- three advanced crawl options

#[tokio::test]
async fn extract_forms_and_response_time_follow_their_switches() {
    // Both defaulted to true and were never read, so turning either off did nothing.
    let site = || {
        vec![(
            "/",
            "text/html",
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A page with a form so the form counter has something to count</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Form</h1>\
<form action=\"BASE/post\" method=\"post\"><input name=\"q\"></form></body></html>"
                .to_string(),
        )]
    };
    let page = |crawl: &Crawl| crawl.pages.first().cloned().expect("one page");

    let (crawl, _) = crawl_site(site(), |_cfg| {}).await;
    let p = page(&crawl);
    assert_eq!(p.forms_count, 1, "the form should be counted by default");
    assert!(
        p.response_time_ms.is_some(),
        "response time should be recorded by default"
    );

    let (crawl, _) = crawl_site(site(), |cfg| {
        cfg.extract_forms = false;
        cfg.extract_response_time = false;
    })
    .await;
    let p = page(&crawl);
    assert_eq!(p.forms_count, 0, "extractForms=false must not count forms");
    assert!(
        p.response_time_ms.is_none(),
        "extractResponseTime=false must not record a time"
    );
}

#[tokio::test]
async fn assume_html_only_affects_undeclared_types() {
    // "Treats a response as HTML when neither its Content-Type header nor a meta tag in it
    // gives a type. A declared type is never overridden."
    let site = || {
        vec![
            (
                "/",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A root page linking to two files with and without a declared type</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Root</h1>\
<a href=\"BASE/undeclared.weird\">odd</a> <a href=\"BASE/declared.weird\">odd but typed</a></body></html>"
                    .to_string(),
            ),
            // No Content-Type header and an extension we do not recognise.
            ("/undeclared.weird", "application/octet-stream", "<html><body>hi</body></html>".to_string()),
            // A declared type must win even with the same extension.
            ("/declared.weird", "text/plain", "just text".to_string()),
        ]
    };

    let kind_of = |crawl: &Crawl, base: &str, n: &str| {
        crawl
            .by_url(&format!("{base}/{n}"))
            .map(|p| p.kind)
            .unwrap_or(sfcore::model::ContentKind::Unknown)
    };

    // Without the option an undeclared response is classed from its extension; `.weird` is
    // not recognised, so it is Other.
    let (crawl, base) = crawl_site(site(), |_cfg| {}).await;
    assert_eq!(
        kind_of(&crawl, &base, "undeclared.weird"),
        sfcore::model::ContentKind::Other,
        "without assumeHtml an unknown extension is Other"
    );
    assert_eq!(
        kind_of(&crawl, &base, "declared.weird"),
        sfcore::model::ContentKind::Other,
        "a declared text/plain must stay Other"
    );

    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.assume_html = true;
    })
    .await;
    assert_eq!(
        kind_of(&crawl, &base, "undeclared.weird"),
        sfcore::model::ContentKind::Html,
        "assumeHtml must treat an undeclared response as HTML"
    );
    assert_eq!(
        kind_of(&crawl, &base, "declared.weird"),
        sfcore::model::ContentKind::Other,
        "assumeHtml must never override a declared type"
    );
}

#[tokio::test]
async fn store_rel_next_prev_gates_the_pagination_data() {
    // "The Pagination tab, respectRelNextPrev and ignorePaginatedUrlsForDuplicateFilters need
    // it." The page fields were copied unconditionally, so turning storage off changed nothing
    // except the link rows.
    let page = |n: u32| {
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">
<title>Paginated page {n} with a title long enough to be analysed</title>
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">
<link rel=\"canonical\" href=\"BASE/p{n}\">
<link rel=\"prev\" href=\"BASE/p1\"><link rel=\"next\" href=\"BASE/p3\">
</head><body><h1>Part {n}</h1>
<a href=\"BASE/p1\">one</a> <a href=\"BASE/p2\">two</a> <a href=\"BASE/p3\">three</a></body></html>"
        )
    };
    let site = || {
        vec![
            (
                "/",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A root page that links to the paginated series</title>\
<meta name=\"description\" content=\"A distinct description for the root page of this fixture.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Root</h1>\
<a href=\"BASE/p1\">one</a> <a href=\"BASE/p2\">two</a> <a href=\"BASE/p3\">three</a></body></html>"
                    .to_string(),
            ),
            ("/p1", "text/html", page(1)),
            ("/p2", "text/html", page(2)),
            ("/p3", "text/html", page(3)),
        ]
    };
    let rel_counts = |crawl: &Crawl, base: &str| {
        let mut total = 0;
        for n in ["p1", "p2", "p3"] {
            if let Some(p) = crawl.by_url(&format!("{base}/{n}")) {
                total += p.rel_next.len() + p.rel_prev.len();
            }
        }
        total
    };

    // Stored (the default): the pagination data is on the pages.
    let (crawl, base) = crawl_site(site(), |_cfg| {}).await;
    assert!(
        sfcore::config::SpiderConfig::default().store_rel_next_prev,
        "the default must be on for this test to mean anything"
    );
    assert!(
        rel_counts(&crawl, &base) > 0,
        "with storage on, the pages must carry rel=next/prev"
    );

    // Storage off: no page carries it, so the Pagination tab and both dependent options have
    // nothing to work with.
    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.store_rel_next_prev = false;
    })
    .await;
    assert_eq!(
        rel_counts(&crawl, &base),
        0,
        "with storage off, no page may carry rel=next/prev"
    );
    // And the dependent option consequently cannot drop anything.
    let (crawl, base) = crawl_site(site(), |cfg| {
        cfg.store_rel_next_prev = false;
        cfg.respect_rel_next_prev = true;
    })
    .await;
    assert!(
        crawl.by_url(&format!("{base}/p2")).is_some(),
        "respectRelNextPrev needs storeRelNextPrev, so nothing may be dropped"
    );
}

#[tokio::test]
async fn store_mobile_alt_links_gates_the_mobile_alternate_column() {
    // "The Mobile Alternate Link filter needs it." The page field was copied unconditionally,
    // so turning storage off left the column and the filter populated.
    let site = || {
        vec![(
            "/",
            "text/html",
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A page declaring a separate mobile URL through rel=alternate</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/\">\
<link rel=\"alternate\" media=\"only screen and (max-width: 640px)\" href=\"BASE/m/\">\
</head><body><h1>Root</h1></body></html>"
                .to_string(),
        )]
    };
    let alternates = |crawl: &Crawl| {
        crawl
            .pages
            .first()
            .map(|p| p.mobile_alternate.len())
            .unwrap_or(0)
    };

    // `SpiderCrawlConfig` defaults `mStoreMobileAltLinks = false`.
    let (crawl, _) = crawl_site(site(), |cfg| {
        assert!(!cfg.store_mobile_alternate);
    })
    .await;
    assert_eq!(
        alternates(&crawl),
        0,
        "storeMobileAltLinks=false (default) must not record the mobile alternative"
    );

    let (crawl, _) = crawl_site(site(), |cfg| {
        cfg.store_mobile_alternate = true;
    })
    .await;
    assert_eq!(
        alternates(&crawl),
        1,
        "storeMobileAltLinks=true must record the mobile alternative"
    );
}

#[test]
fn the_mobile_alt_serde_keys_match_the_distribution() {
    // Ours were `storeMobileAlternate` / `crawlMobileAlternate`; the distribution says
    // `storeMobileAltLinks` / `crawlMobileAltLinks`, so a config file written for the original
    // did not apply.
    let cfg = sfcore::config::SpiderConfig::default();
    let json = serde_json::to_value(&cfg).expect("serialise");
    for key in [
        "storeMobileAltLinks",
        "crawlMobileAltLinks",
        "storeMetaRefresh",
    ] {
        assert!(
            json.get(key).is_some(),
            "the default config does not emit {key}"
        );
    }
    for key in ["storeMobileAlternate", "crawlMobileAlternate"] {
        assert!(
            json.get(key).is_none(),
            "the invented key {key} is still emitted"
        );
    }
}

#[tokio::test]
async fn the_indexability_kpi_and_chart_count_the_same_urls() {
    // The report shows indexability twice: a KPI card and a donut. The card counted every
    // internal URL, the donut only HTML pages, so on a site with three HTML pages and four
    // resources it read "6 indexable, 1 non-indexable" beside a chart of three slices.
    let site = || {
        vec![
            (
                "/",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A root page that links to one good page and one missing one</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/\"></head><body><h1>Root</h1>\
<a href=\"BASE/good\">good</a> <a href=\"BASE/gone\">gone</a>\
<link rel=\"stylesheet\" href=\"BASE/s.css\"><script src=\"BASE/a.js\"></script>\
<img src=\"BASE/p.png\" alt=\"p\"></body></html>"
                    .to_string(),
            ),
            (
                "/good",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>A good page with its own title and description</title>\
<meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\">\
<link rel=\"canonical\" href=\"BASE/good\"></head><body><h1>Good</h1></body></html>"
                    .to_string(),
            ),
            ("/s.css", "text/css", "body{color:#000}".to_string()),
            ("/a.js", "text/javascript", "var a=1;".to_string()),
            ("/p.png", "image/png", "notreallyapng".to_string()),
        ]
    };
    let (crawl, _base) = crawl_site(site(), |cfg| {
        cfg.crawl_css = true;
        cfg.store_css = true;
        cfg.crawl_javascript = true;
        cfg.store_javascript = true;
        cfg.crawl_images = true;
        cfg.store_images = true;
    })
    .await;

    let internal = crawl.pages.iter().filter(|p| p.is_internal).count() as u32;
    let kpi_total = crawl.meta.indexable_urls + crawl.meta.non_indexable_urls;

    // The chart's own source, through the same JSON the page embeds.
    let brief = sfcore::brief::build(&crawl, &sfcore::config::SpiderConfig::default());
    let report = sfcore::dashboard::report_json(
        &crawl,
        &sfcore::config::SpiderConfig::default(),
        &brief.markdown,
    );
    let chart_total: u32 = report["indexability"]
        .as_object()
        .expect("indexability object")
        .values()
        .map(|v| v.as_u64().unwrap_or(0) as u32)
        .sum();

    assert!(
        internal >= 5,
        "the fixture should have several internal URLs"
    );
    assert_eq!(
        kpi_total, internal,
        "the KPI must cover every internal URL ({} indexable + {} non-indexable vs {internal})",
        crawl.meta.indexable_urls, crawl.meta.non_indexable_urls
    );
    assert_eq!(
        chart_total, kpi_total,
        "the chart and the KPI must count the same URLs: chart {chart_total}, KPI {kpi_total}"
    );
}
