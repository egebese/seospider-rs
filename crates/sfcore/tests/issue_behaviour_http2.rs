//! Behavioural gate, part 8: response codes, URL quality, titles, meta, validation, sitemaps.
//!
//! The fixture server answers with arbitrary statuses, headers and redirect hops, which is
//! exactly what these families observe.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::Crawl;
use std::collections::HashMap;
use std::sync::Arc;

mod support;

#[derive(Clone)]
struct Route {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: String,
}

fn ok(body: impl Into<String>) -> Route {
    Route {
        status: 200,
        headers: vec![("content-type", "text/html".to_string())],
        body: body.into(),
    }
}

fn status(code: u16, body: impl Into<String>) -> Route {
    Route {
        status: code,
        headers: vec![("content-type", "text/html".to_string())],
        body: body.into(),
    }
}

fn redirect(code: u16, to: &'static str) -> Route {
    Route {
        status: code,
        headers: vec![("location", to.to_string())],
        body: String::new(),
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
                let base = format!(
                    "http://{}",
                    req.headers()
                        .get("host")
                        .and_then(|h| h.to_str().ok())
                        .unwrap_or("127.0.0.1")
                );
                match table.get(&path) {
                    Some(route) => {
                        let mut b = axum::response::Response::builder().status(route.status);
                        for (k, v) in &route.headers {
                            b = b.header(*k, v.replace("BASE", &base));
                        }
                        b.body(axum::body::Body::from(route.body.replace("BASE", &base)))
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

async fn crawl_site_with(
    site: Vec<(&'static str, Route)>,
    tweak: impl FnOnce(&mut SpiderConfig),
) -> (Crawl, String) {
    let base = serve(site).await;
    let mut cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    (crawl::run(cfg, CrawlMode::Spider, None).await, base)
}

async fn crawl_site(site: Vec<(&'static str, Route)>) -> (Crawl, String) {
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

#[tokio::test]
async fn response_code_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/r301">r301</a><a href="BASE/boom">boom</a>
<a href="BASE/gone">gone</a><a href="BASE/meta">meta</a><a href="BASE/js">js</a>
<a href="BASE/clean">clean</a>"#,
            )),
        ),
        ("/r301", redirect(301, "BASE/clean")),
        (
            "/boom",
            status(
                500,
                "<html><head><title>Boom</title></head><body><h1>Boom</h1></body></html>",
            ),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the response fixtures",
                "BASE/clean",
                "",
                &format!("<h1>Clean</h1>{COPY}"),
            )),
        ),
        (
            "/meta",
            ok(page(
                "A page that redirects with a meta refresh",
                "BASE/meta",
                r#"<meta http-equiv="refresh" content="0; url=BASE/clean">"#,
                "<h1>Meta</h1>",
            )),
        ),
        (
            "/js",
            ok(page(
                "A page that redirects with JavaScript",
                "BASE/js",
                "",
                r#"<h1>JS</h1><script>window.location.href = "BASE/clean";</script>"#,
            )),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/r301" => "RESPONSE_CODE_INTERNAL_REDIRECTION",
        "/boom" => "RESPONSE_CODE_INTERNAL_SERVER_ERROR",
        "/gone" => "RESPONSE_CODE_INTERNAL_CLIENT_ERROR",
        "/meta" => "RESPONSE_CODE_INTERNAL_REDIRECTION_META_REFRESH",
        "/js" => "RESPONSE_CODE_INTERNAL_REDIRECTION_JS",
    );
}

#[tokio::test]
async fn redirect_loop_and_http_refresh_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/loop1">loop</a><a href="BASE/refresh">refresh</a>
<a href="BASE/clean">clean</a>"#,
            )),
        ),
        ("/loop1", redirect(301, "BASE/loop2")),
        ("/loop2", redirect(301, "BASE/loop1")),
        (
            "/refresh",
            Route {
                status: 200,
                headers: vec![
                    ("content-type", "text/html".to_string()),
                    ("refresh", "0;url=BASE/clean".to_string()),
                ],
                body: page(
                    "A page that redirects with an HTTP Refresh header",
                    "BASE/refresh",
                    "",
                    "<h1>Refresh</h1>",
                ),
            },
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the loop fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/loop1"),
        "RESPONSE_CODE_INTERNAL_REDIRECT_LOOP",
    );
    support::fires(
        &crawl,
        &format!("{base}/loop1"),
        "RESPONSE_CODE_INTERNAL_REDIRECT_CHAIN",
    );
    support::fires(
        &crawl,
        &format!("{base}/refresh"),
        "RESPONSE_CODE_INTERNAL_REDIRECTION_HTTP_REFRESH",
    );
}

#[tokio::test]
async fn url_quality_families_fire() {
    let long = "a".repeat(400);
    let links = format!(
        r#"<a href="/n%C3%BCrnberg">non ascii</a>
<a href="/{long}">long</a>
<a href="/a/a/a/a/a">repetitive</a>
<a href="/search?q=shoes">search</a>
<a href="/clean#missing-anchor">bookmark</a>
<a href="/clean?utm_source=x">ga</a>"#
    );
    let (crawl, base) = crawl_site(vec![
        ("/", ok(hub(&links))),
        (
            "/clean",
            ok(page(
                "A clean page for the URL fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    let find = |needle: &str| -> String {
        crawl
            .pages
            .iter()
            .map(|p| p.address.clone())
            .find(|a| a.contains(needle))
            .unwrap_or_default()
    };

    support::fires(&crawl, &find("n%C3%BCrnberg"), "URL_NON_ASCII_CHARACTERS");
    support::fires(&crawl, &find(&"a".repeat(60)), "URL_OVER_X_CHARACTERS");
    support::fires(&crawl, &find("/a/a/a/a/a"), "URL_REPETITIVE_PATH");
    support::fires(&crawl, &find("?q=shoes"), "URL_INTERNAL_SEARCH_URL");
    support::fires(&crawl, &find("utm_source"), "URL_GA_TRACKING_PARAMETERS");
    support::fires(&crawl, &find("utm_source"), "URL_PARAMETERS");
    support::fires(&crawl, &format!("{base}/"), "URL_BROKEN_BOOKMARK");
}

#[tokio::test]
async fn title_pixel_and_placement_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(r#"<a href="BASE/wide">wide</a><a href="BASE/narrow">narrow</a>
<a href="BASE/outside">outside</a><a href="BASE/dup1">dup1</a>
<a href="BASE/dup2">dup2</a><a href="BASE/clean">clean</a>"#)),
        ),
        (
            "/wide",
            ok(page(
                "This title is deliberately written to be so wide that it will certainly exceed any reasonable pixel budget measured by the crawler here",
                "BASE/wide",
                "",
                "<h1>Wide</h1>",
            )),
        ),
        (
            "/narrow",
            ok(page("Ok", "BASE/narrow", "", "<h1>Narrow</h1>")),
        ),
        (
            "/outside",
            ok(r#"<!doctype html><html lang="en"><body><title>A title element placed after head</title>
<h1>Outside</h1><p>A description that sits comfortably inside the length limits used by the crawler.</p>
<p>Enough words to clear the low content filter comfortably here.</p></body></html>"#),
        ),
        (
            "/dup1",
            ok(page(
                "The very same duplicated title text",
                "BASE/dup1",
                "",
                "<h1>D1</h1>",
            )),
        ),
        (
            "/dup2",
            ok(page(
                "The very same duplicated title text",
                "BASE/dup2",
                "",
                "<h1>D2</h1>",
            )),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the title fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/wide" => "TITLE_OVER_X_PIXELS",
        "/narrow" => "TITLE_BELOW_X_PIXELS",
        "/outside" => "TITLE_OUTSIDE_HEAD",
        "/dup1" => "TITLE_DUPLICATE",
    );
}

#[tokio::test]
async fn meta_description_dedup_and_pixels_fire() {
    // Character and pixel budgets are independent: to exceed the pixel budget as well, the
    // text has to be roughly twice the character limit.
    let wide = "This meta description is written to be extremely wide indeed. ".repeat(6);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(r#"<a href="BASE/wide">wide</a><a href="BASE/d1">d1</a>
<a href="BASE/d2">d2</a><a href="BASE/clean">clean</a>"#)),
        ),
        (
            "/wide",
            ok(format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with a very wide meta description</title>
<meta name="description" content="{wide}">
<link rel="canonical" href="BASE/wide"></head><body><h1>Wide</h1>{COPY}</body></html>"#
            )),
        ),
        (
            "/d1",
            ok(page(
                "First duplicate description page",
                "BASE/d1",
                "",
                "<h1>D1</h1>",
            )),
        ),
        (
            "/d2",
            ok(page(
                "Second duplicate description page",
                "BASE/d2",
                "",
                "<h1>D2</h1>",
            )),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the description fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/wide" => "META_DESCRIPTON_OVER_X_PIXELS",
        "/d1" => "META_DESCRIPTON_DUPLICATE",
    );
}

#[tokio::test]
async fn validation_structure_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(r#"<a href="BASE/no-head">no head</a><a href="BASE/two-heads">two heads</a>
<a href="BASE/bad-head">bad head</a><a href="BASE/body-first">body first</a>
<a href="BASE/clean">clean</a>"#)),
        ),
        (
            "/no-head",
            ok("<html lang=\"en\"><body><h1>No head</h1><p>This page has no head element and enough words to clear the content filter comfortably.</p></body></html>"),
        ),
        (
            "/two-heads",
            ok(page(
                "A document with two head elements",
                "BASE/two-heads",
                "</head><head><meta name=\"x\" content=\"y\">",
                "<h1>Two</h1>",
            )),
        ),
        (
            "/bad-head",
            ok(page(
                "A document with a div inside head",
                "BASE/bad-head",
                "<div>not allowed in head</div>",
                "<h1>Bad</h1>",
            )),
        ),
        (
            "/body-first",
            ok("<html lang=\"en\"><body><h1>Body first</h1><p>Enough words to clear the low content filter comfortably, no problem at all.</p></body><head><meta charset=\"utf-8\"><title>Body before head</title></head></html>"),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the validation fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/no-head" => "VALIDATION_MISSING_HEAD",
        "/two-heads" => "VALIDATION_MULTIPLE_HEADS",
        "/bad-head" => "VALIDATION_INVALID_ELEMENTS_IN_HEAD",
        "/body-first" => "VALIDATION_HEAD_NOT_FIRST_ELEMENT",
    );
}

#[tokio::test]
async fn sitemap_families_fire() {
    let (crawl, base) = crawl_site_with(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/not-listed">not listed</a><a href="BASE/clean">clean</a>"#,
            )),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the sitemap fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
        (
            "/not-listed",
            ok(page(
                "A page missing from the sitemap",
                "BASE/not-listed",
                "",
                &format!("<h1>N</h1>{COPY}"),
            )),
        ),
        (
            "/robots.txt",
            Route {
                status: 200,
                headers: vec![("content-type", "text/plain".to_string())],
                body: "User-agent: *\nSitemap: BASE/sitemap.xml\n".to_string(),
            },
        ),
        (
            "/sitemap.xml",
            Route {
                status: 200,
                headers: vec![("content-type", "application/xml".to_string())],
                body: r#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
<url><loc>BASE/clean</loc></url><url><loc>BASE/orphan</loc></url></urlset>"#
                    .to_string(),
            },
        ),
        (
            "/orphan",
            ok(page(
                "An orphan URL that only the sitemap knows",
                "BASE/orphan",
                "",
                &format!("<h1>O</h1>{COPY}"),
            )),
        ),
    ], |cfg| {
        cfg.crawl_sitemaps = true;
    })
    .await;

    support::fires(&crawl, &format!("{base}/orphan"), "SITEMAPS_ORPHAN_URL");
    support::fires(
        &crawl,
        &format!("{base}/not-listed"),
        "SITEMAPS_NOT_IN_SITEMAP",
    );
    assert!(!crawl.sitemaps.is_empty(), "sitemap not discovered");
}

#[tokio::test]
async fn security_and_mime_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/style.css">css</a><a href="BASE/clean">clean</a>"#,
            )),
        ),
        (
            "/style.css",
            Route {
                status: 200,
                headers: vec![("content-type", "text/html".to_string())],
                body: "body { color: red }".to_string(),
            },
        ),
        (
            "/clean",
            Route {
                status: 200,
                headers: vec![
                    ("content-type", "text/html".to_string()),
                    ("content-security-policy", "default-src 'self'".to_string()),
                    ("x-frame-options", "SAMEORIGIN".to_string()),
                    ("referrer-policy", "no-referrer".to_string()),
                ],
                body: page(
                    "A clean page for the security fixtures",
                    "BASE/clean",
                    "",
                    &format!("<h1>C</h1>{COPY}"),
                ),
            },
        ),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/style.css"),
        "SECURITY_BAD_MIME_TYPE",
    );
    support::fires(&crawl, &format!("{base}/"), "SECURITY_HTTP");
    support::fires(&crawl, &format!("{base}/"), "SECURITY_MISSING_CSP_HEADER");
}

#[tokio::test]
async fn content_metric_families_fire() {
    let tiny = "<html lang=\"en\"><head><meta charset=\"utf-8\"><title>A page with almost no copy at all</title><meta name=\"description\" content=\"A description that sits comfortably inside the length limits the crawler uses.\"><link rel=\"canonical\" href=\"BASE/tiny\"></head><body><h1>Tiny</h1><p>One line.</p></body></html>";
    let lorem = page(
        "A page full of lorem ipsum placeholder copy",
        "BASE/lorem",
        "",
        "<h1>Lorem</h1><p>Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.</p>",
    );
    let soft = page(
        "404 Not Found",
        "BASE/soft",
        "",
        &format!("<h1>Page not found</h1>{COPY}"),
    );

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/tiny">tiny</a><a href="BASE/lorem">lorem</a>
<a href="BASE/soft">soft</a><a href="BASE/clean">clean</a>"#,
            )),
        ),
        ("/tiny", ok(tiny)),
        ("/lorem", ok(lorem)),
        ("/soft", ok(soft)),
        (
            "/clean",
            ok(page(
                "A clean page for the content fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ])
    .await;

    crate::proves!(crawl, base;
        "/tiny" => "CONTENT_LOW_CONTENT_PAGES",
        "/lorem" => "CONTENT_LOREM_IPSUM_PLACEHOLDER",
        "/soft" => "CONTENT_SOFT_404_PAGES",
    );
}

#[tokio::test]
async fn mobile_families_fire() {
    let (crawl, base) = crawl_site_with(vec![
        (
            "/",
            ok(hub(
                r#"<a href="BASE/mobile">mobile</a><a href="BASE/clean">clean</a>"#,
            )),
        ),
        (
            "/mobile",
            ok(page(
                "A page declaring a mobile alternate and an embed",
                "BASE/mobile",
                r#"<link rel="alternate" media="only screen and (max-width: 640px)" href="BASE/m">"#,
                &format!(r#"<h1>Mobile</h1><object data="BASE/x.swf"></object>{COPY}"#),
            )),
        ),
        (
            "/clean",
            ok(page(
                "A clean page for the mobile fixtures",
                "BASE/clean",
                "",
                &format!("<h1>C</h1>{COPY}"),
            )),
        ),
    ], |cfg| {
        cfg.store_mobile_alternate = true;
    })
    .await;

    support::fires(
        &crawl,
        &format!("{base}/mobile"),
        "MOBILE_MOBILE_ALTERNATE_LINK",
    );
    support::fires(
        &crawl,
        &format!("{base}/mobile"),
        "MOBILE_UNSUPPORTED_PLUGINS",
    );
}
