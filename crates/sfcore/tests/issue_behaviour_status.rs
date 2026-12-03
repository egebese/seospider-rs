//! Behavioural gate, part 7: response codes, URL quality, meta placement, security headers,
//! AMP indexability and social images.
//!
//! The fixture server can answer with an arbitrary status and header set, which is what these
//! families actually depend on.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::Crawl;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
struct Route {
    status: u16,
    headers: Vec<(&'static str, &'static str)>,
    body: String,
}

fn ok(body: impl Into<String>) -> Route {
    Route {
        status: 200,
        headers: vec![("content-type", "text/html")],
        body: body.into(),
    }
}

fn html_with(ct: &'static str, body: impl Into<String>) -> Route {
    Route {
        status: 200,
        headers: vec![("content-type", ct)],
        body: body.into(),
    }
}

async fn serve(site: Vec<(&'static str, Route)>) -> String {
    let table: Arc<HashMap<String, Route>> =
        Arc::new(site.into_iter().map(|(p, r)| (p.to_string(), r)).collect());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .fallback(move |req: axum::extract::Request| {
            let table = table.clone();
            async move {
                let path = req.uri().path().to_string();
                let host = req
                    .headers()
                    .get("host")
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("127.0.0.1")
                    .to_string();
                let base = format!("http://{host}");
                match table.get(&path) {
                    Some(route) => {
                        let mut builder =
                            axum::response::Response::builder().status(route.status);
                        for (k, v) in &route.headers {
                            // Header values need the same origin substitution as bodies,
                            // otherwise a relative Location never resolves.
                            builder = builder.header(*k, v.replace("BASE", &base));
                        }
                        builder
                            .body(axum::body::Body::from(route.body.replace("BASE", &base)))
                            .unwrap()
                    }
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

async fn crawl_site(site: Vec<(&'static str, Route)>) -> (Crawl, String) {
    let base = serve(site).await;
    let cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    (crawl::run(cfg, CrawlMode::Spider, None).await, base)
}

fn has(crawl: &Crawl, url: &str, issue: &str) -> bool {
    crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == issue))
        .unwrap_or(false)
}

fn issues_of(crawl: &Crawl, url: &str) -> Vec<String> {
    crawl
        .by_url(url)
        .map(|p| p.issues.clone())
        .unwrap_or_default()
}

const COPY: &str = "<p>This paragraph exists so the page has enough words to clear the low \
content filter, and it says nothing interesting about anything at all.</p>";

fn doc(title: &str, canonical: &str, extra_head: &str, body: &str) -> String {
    doc_with_desc(
        title,
        canonical,
        "A description that sits comfortably inside the length limits the crawler uses.",
        extra_head,
        body,
    )
}

fn doc_with_desc(
    title: &str,
    canonical: &str,
    description: &str,
    extra_head: &str,
    body: &str,
) -> String {
    let desc = if description.is_empty() {
        String::new()
    } else {
        format!(r#"<meta name="description" content="{description}">"#)
    };
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>{title}</title>{desc}
<link rel="canonical" href="{canonical}">{extra_head}</head><body>{body}</body></html>"#
    )
}

fn clean() -> String {
    doc(
        "A perfectly reasonable page title for the fixture",
        "clean",
        "",
        &format!("<h1>Fixture page</h1>{COPY}<a href=\"BASE/\">Home</a>"),
    )
}

// ------------------------------------------------------------------ response codes

#[tokio::test]
async fn redirect_chain_and_loop_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/hop1">Chain</a><a href="BASE/loop1">Loop</a>
<a href="BASE/refresh">Meta refresh</a><a href="BASE/jsredirect">JS redirect</a>
<a href="BASE/clean">Clean</a></body></html>"#),
        ),
        (
            "/hop1",
            Route {
                status: 301,
                headers: vec![("location", "BASE/hop2")],
                body: String::new(),
            },
        ),
        (
            "/hop2",
            Route {
                status: 301,
                headers: vec![("location", "BASE/hop3")],
                body: String::new(),
            },
        ),
        (
            "/hop3",
            Route {
                status: 302,
                headers: vec![("location", "BASE/clean")],
                body: String::new(),
            },
        ),
        (
            "/loop1",
            Route {
                status: 301,
                headers: vec![("location", "BASE/loop2")],
                body: String::new(),
            },
        ),
        (
            "/loop2",
            Route {
                status: 301,
                headers: vec![("location", "BASE/loop1")],
                body: String::new(),
            },
        ),
        (
            "/refresh",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="refresh" content="0; url=BASE/clean">
<title>A page that redirects with a meta refresh</title>
<meta name="description" content="Uses meta refresh instead of a server redirect.">
<link rel="canonical" href="BASE/refresh"></head><body><h1>Refresh</h1></body></html>"#),
        ),
        (
            "/jsredirect",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page that redirects with JavaScript</title>
<meta name="description" content="Uses location.href rather than a server redirect.">
<link rel="canonical" href="BASE/jsredirect"></head><body><h1>JS</h1>
<script>location.href = "BASE/clean";</script></body></html>"#),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/hop1"),
        "RESPONSE_CODE_INTERNAL_REDIRECT_CHAIN",
    );
    assert!(
        has(
            &crawl,
            &format!("{base}/loop1"),
            "RESPONSE_CODE_INTERNAL_REDIRECT_LOOP"
        ) || has(
            &crawl,
            &format!("{base}/loop2"),
            "RESPONSE_CODE_INTERNAL_REDIRECT_LOOP"
        ),
        "redirect loop did not fire"
    );
    support::fires(
        &crawl,
        &format!("{base}/hop1"),
        "RESPONSE_CODE_INTERNAL_REDIRECTION",
    );
    support::fires(
        &crawl,
        &format!("{base}/refresh"),
        "RESPONSE_CODE_INTERNAL_REDIRECTION_META_REFRESH",
    );
}

#[tokio::test]
async fn server_and_client_errors_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/boom">Server error</a><a href="BASE/missing">Missing</a>
<a href="BASE/clean">Clean</a></body></html>"#),
        ),
        (
            "/boom",
            Route {
                status: 500,
                headers: vec![("content-type", "text/html")],
                body: "<html><head><title>Boom</title></head><body><h1>Boom</h1></body></html>"
                    .to_string(),
            },
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/boom"),
        "RESPONSE_CODE_INTERNAL_SERVER_ERROR",
    );
    support::fires(
        &crawl,
        &format!("{base}/missing"),
        "RESPONSE_CODE_INTERNAL_CLIENT_ERROR",
    );
}

#[tokio::test]
async fn external_response_codes_fire() {
    // The external host is this same server but not the start URL, so it counts as external.
    let (crawl, _base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="http://other.invalid/ext-missing">Ext</a>
<a href="BASE/clean">Clean</a></body></html>"#),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    // An unresolvable external host yields status 0, which is the "no response" filter.
    let external = "http://other.invalid/ext-missing";
    assert!(
        has(&crawl, external, "RESPONSE_CODE_EXTERNAL_NO_RESPONSE")
            || has(&crawl, external, "RESPONSE_CODE_EXTERNAL_CLIENT_ERROR"),
        "external failure did not fire: {:?}",
        issues_of(&crawl, external)
    );
}

// ------------------------------------------------------------------ URL quality

#[tokio::test]
async fn url_quality_families_fire() {
    let long = "a".repeat(300);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="/n%C3%BCrnberg">Non ascii</a>
<a href="/{long}">Long</a>
<a href="/a/a/a/a/a">Repetitive</a>
<a href="/search?q=shoes">Search</a>
<a href="/clean#section">Bookmark</a>
<a href="/clean">Clean</a></body></html>"#
            )),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    let by_prefix = |needle: &str| -> String {
        crawl
            .pages
            .iter()
            .map(|p| p.address.clone())
            .find(|a| a.contains(needle))
            .unwrap_or_default()
    };

    let non_ascii = by_prefix("n%C3%BCrnberg");
    support::fires(&crawl, &non_ascii, "URL_NON_ASCII_CHARACTERS");
    let long_url = by_prefix(&long[..40]);
    support::fires(&crawl, &long_url, "URL_OVER_X_CHARACTERS");
    let repetitive = by_prefix("/a/a/a/a/a");
    support::fires(&crawl, &repetitive, "URL_REPETITIVE_PATH");
    let search = by_prefix("?q=shoes");
    support::fires(&crawl, &search, "URL_INTERNAL_SEARCH_URL");
    support::fires(&crawl, &format!("{base}/"), "URL_BROKEN_BOOKMARK");
}

// ------------------------------------------------------------------ meta description placement

#[tokio::test]
async fn meta_description_placement_and_pixels_fire() {
    let long_desc = "This description is far longer than any reasonable limit and keeps going \
so that it comfortably blows past both the character and pixel thresholds that the crawler \
measures for meta descriptions across every configured setting available to it today.";

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/none">None</a><a href="BASE/outside">Outside</a>
<a href="BASE/pixels">Pixels</a><a href="BASE/clean">Clean</a></body></html>"#),
        ),
        (
            "/none",
            ok(doc_with_desc(
                "A page with no meta description",
                "BASE/none",
                "",
                "",
                &format!("<h1>None</h1>{COPY}"),
            )),
        ),
        (
            "/outside",
            ok(format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose meta description sits in the body</title>
<link rel="canonical" href="BASE/outside"></head><body>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<h1>Outside</h1>{COPY}</body></html>"#
            )),
        ),
        (
            "/pixels",
            ok(doc_with_desc(
                "A page whose meta description is far too wide",
                "BASE/pixels",
                long_desc,
                "",
                "<h1>Pixels</h1><p>Body.</p>",
            )),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    crate::proves!(crawl, base;
        "/none" => "META_DESCRIPTON_MISSING",
        "/outside" => "META_DESCRIPTION_OUTSIDE_HEAD",
        "/pixels" => "META_DESCRIPTON_OVER_X_CHARACTERS",
        "/pixels" => "META_DESCRIPTON_OVER_X_PIXELS",
    );
}

// ------------------------------------------------------------------ security

#[tokio::test]
async fn security_content_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/mixed">Mixed</a><a href="BASE/proto">Protocol relative</a>
<a href="BASE/clean">Clean</a></body></html>"#),
        ),
        (
            "/mixed",
            ok(format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page loading insecure resources over HTTP</title>
<meta name="description" content="Loads a script and an image over plain HTTP.">
<link rel="canonical" href="BASE/mixed"></head><body><h1>Mixed</h1>
<script src="http://insecure.invalid/x.js"></script>
<img src="http://insecure.invalid/x.png" alt="x">{COPY}</body></html>"#
            )),
        ),
        (
            "/proto",
            ok(format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page using protocol relative URLs</title>
<meta name="description" content="Loads a script with a protocol relative URL.">
<link rel="canonical" href="BASE/proto"></head><body><h1>Proto</h1>
<script src="//cdn.invalid/x.js"></script>{COPY}</body></html>"#
            )),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    // A mixed-content finding requires an HTTPS origin, which the plain-HTTP fixture
    // server cannot provide, so that one predicate is exercised on a crafted page.
    let mut crafted = sfcore::model::Crawl::default();
    crafted.pages.push(sfcore::model::Page {
        address: "https://example.com/mixed".into(),
        is_https: true,
        mixed_content: true,
        content_type: Some("text/html".into()),
        status_code: 200,
        kind: sfcore::model::ContentKind::Html,
        is_internal: true,
        ..sfcore::model::Page::default()
    });
    sfcore::issues::analyze(&mut crafted, &SpiderConfig::default());
    assert!(
        crafted.pages[0]
            .issues
            .iter()
            .any(|i| i == "SECURITY_MIXED_CONTENT"),
        "mixed content did not fire: {:?}",
        crafted.pages[0].issues
    );
    let proto = format!("{base}/proto");
    support::fires(&crawl, &proto, "SECURITY_PROTOCOL_RELATIVE_URLS");
}

#[tokio::test]
async fn bad_mime_type_fires() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/style.css">CSS</a><a href="BASE/clean">Clean</a></body></html>"#),
        ),
        // a .css file served as text/html is a bad MIME type
        (
            "/style.css",
            html_with("text/html", "body { color: red; }"),
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/style.css"),
        "SECURITY_BAD_MIME_TYPE",
    );
}

// ------------------------------------------------------------------ AMP indexability

#[tokio::test]
async fn amp_indexability_families_fire() {
    let amp_valid_head = r#"<script async src="https://cdn.ampproject.org/v0.js"></script>
<style amp-boilerplate>body{-webkit-animation:-amp-start 8s steps(1,end) 0s 1 normal both}</style>
<noscript><style amp-boilerplate>body{-webkit-animation:none}</style></noscript>"#;

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/">
<link rel="amphtml" href="BASE/good-amp"><link rel="amphtml" href="BASE/gone-amp">
</head><body><h1>Fixture page</h1>
<a href="BASE/good-amp">AMP</a><a href="BASE/gone-amp">Gone AMP</a></body></html>"#),
        ),
        (
            "/good-amp",
            ok(format!(
                r#"<!doctype html><html ⚡ lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,minimum-scale=1">{amp_valid_head}
<title>A valid AMP document for the fixture</title>
<link rel="canonical" href="BASE/good-amp"></head><body><h1>AMP</h1>{COPY}</body></html>"#
            )),
        ),
        (
            "/gone-amp",
            Route {
                status: 404,
                headers: vec![("content-type", "text/html")],
                body: "<html><head><title>Gone</title></head><body><h1>Gone</h1></body></html>"
                    .to_string(),
            },
        ),
        ("/clean", ok(clean())),
    ])
    .await;

    let good = format!("{base}/good-amp");
    support::fires(&crawl, &good, "AMP_INDEXABLE");
    let gone = format!("{base}/gone-amp");
    support::fires(&crawl, &gone, "AMP_NON_200");
    let home = format!("{base}/");
    assert!(
        has(&crawl, &home, "AMP_MISSING_CANONICAL_TO_NON_AMP")
            || has(&crawl, &good, "AMP_MISSING_CANONICAL_TO_NON_AMP"),
        "AMP canonical-to-non-AMP did not fire"
    );
}

// ------------------------------------------------------------------ social images

#[tokio::test]
async fn social_image_families_fire() {
    // 6 MB of bytes so the over-5MB rule is genuinely exceeded.
    let big = "x".repeat(6 * 1024 * 1024);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/social">Social</a><a href="BASE/clean">Clean</a></body></html>"#),
        ),
        (
            "/social",
            ok(doc(
                "A page whose social images are all broken",
                "BASE/social",
                r#"<meta property="og:url" content="BASE/social">
<meta property="og:title" content="Broken images"><meta property="og:description" content="x">
<meta property="og:image" content="BASE/gone.png">
<meta property="og:image" content="BASE/big.png">
<meta property="og:image" content="BASE/text.png">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="Broken"><meta name="twitter:description" content="x">
<meta name="twitter:image" content="BASE/gone.png">"#,
                &format!("<h1>Social</h1>{COPY}"),
            )),
        ),
        ("/big.png", html_with("image/png", big)),
        ("/text.png", html_with("text/plain", "not an image")),
        ("/clean", ok(clean())),
    ])
    .await;

    let social = format!("{base}/social");
    let got = issues_of(&crawl, &social);
    assert!(
        got.iter().any(|i| i == "SOCIAL_OG_IMAGE_NON_200"),
        "SOCIAL_OG_IMAGE_NON_200 did not fire; got {got:?}"
    );
    assert!(
        got.iter().any(|i| i == "SOCIAL_OG_IMAGE_OVER_5MB"),
        "SOCIAL_OG_IMAGE_OVER_5MB did not fire; got {got:?}"
    );
    assert!(
        got.iter().any(|i| i == "SOCIAL_OG_IMAGE_INVALID"),
        "SOCIAL_OG_IMAGE_INVALID did not fire; got {got:?}"
    );
    assert!(
        got.iter().any(|i| i == "SOCIAL_X_IMAGE_NON_200"),
        "SOCIAL_X_IMAGE_NON_200 did not fire; got {got:?}"
    );
}
