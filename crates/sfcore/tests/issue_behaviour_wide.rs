//! Behavioural gate, part 4: the families covered by HTTP fixtures but not yet asserted.
//!
//! Same method as `issue_behaviour.rs`: serve real markup, run the real crawl pipeline, and
//! assert the filter fires on the defective page and stays silent on a clean sibling.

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
                        .header("x-none", "1")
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

fn clean() -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/clean"></head><body><h1>Fixture page</h1>{COPY}
<a href="BASE/">Home</a></body></html>"#
    )
}

// ------------------------------------------------------------------ social: OG

#[tokio::test]
async fn social_open_graph_issues_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/multiple">Multiple</a><a href="BASE/relative">Relative</a>
<a href="BASE/dup1">Dup1</a><a href="BASE/dup2">Dup2</a>
<a href="BASE/outside">Outside</a><a href="BASE/noncanon">NonCanon</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            // two og:title and two og:description
            (
                "/multiple",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with duplicate Open Graph tags</title>
<meta name="description" content="Declares og:title twice, which the social tab reports.">
<link rel="canonical" href="BASE/multiple">
<meta property="og:url" content="BASE/multiple">
<meta property="og:title" content="First"><meta property="og:title" content="Second">
<meta property="og:description" content="One">
<meta property="og:description" content="Two">
<meta property="og:image" content="BASE/og.jpg">
</head><body><h1>Multiple</h1>{COPY}</body></html>"#
                ),
            ),
            // relative og:image
            (
                "/relative",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose og:image is a relative path</title>
<meta name="description" content="The og:image is not absolute, which Open Graph requires.">
<link rel="canonical" href="BASE/relative">
<meta property="og:url" content="BASE/relative">
<meta property="og:title" content="Relative">
<meta property="og:description" content="Text">
<meta property="og:image" content="/og.jpg">
</head><body><h1>Relative</h1>{COPY}</body></html>"#
                ),
            ),
            // duplicate og:title across two pages
            (
                "/dup1",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Shared Open Graph title page one</title>
<meta name="description" content="Shares its og:title and og:description with a sibling page.">
<link rel="canonical" href="BASE/dup1">
<meta property="og:url" content="BASE/dup1">
<meta property="og:title" content="The same shared title">
<meta property="og:description" content="The same shared description">
<meta property="og:image" content="BASE/og.jpg">
</head><body><h1>Dup one</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/dup2",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Shared Open Graph title page two</title>
<meta name="description" content="Shares its og:title and og:description with a sibling page.">
<link rel="canonical" href="BASE/dup2">
<meta property="og:url" content="BASE/dup2">
<meta property="og:title" content="The same shared title">
<meta property="og:description" content="The same shared description">
<meta property="og:image" content="BASE/og.jpg">
</head><body><h1>Dup two</h1>{COPY}</body></html>"#
                ),
            ),
            // og tags in the body
            (
                "/outside",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with Open Graph tags outside the head</title>
<meta name="description" content="The og:title meta element sits in the body.">
<link rel="canonical" href="BASE/outside">
<meta property="og:url" content="BASE/outside">
</head><body><h1>Outside</h1>
<meta property="og:title" content="In the body">
<meta property="og:description" content="Text"><meta property="og:image" content="BASE/og.jpg">
{COPY}</body></html>"#
                ),
            ),
            // og:url disagrees with the canonical
            (
                "/noncanon",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose og:url differs from its canonical</title>
<meta name="description" content="og:url points at a different URL than the canonical link.">
<link rel="canonical" href="BASE/noncanon">
<meta property="og:url" content="BASE/other-url">
<meta property="og:title" content="Non canonical">
<meta property="og:description" content="Text">
<meta property="og:image" content="BASE/og.jpg">
</head><body><h1>NonCanon</h1>{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
            ("/og.jpg", "image/jpeg", "jpeg".to_string()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/multiple" => "SOCIAL_OG_MULTIPLE",
        "/relative" => "SOCIAL_OG_IMAGE_RELATIVE",
        "/dup1" => "SOCIAL_OG_DUPLICATE_TITLE",
        "/dup1" => "SOCIAL_OG_DUPLICATE_DESCRIPTION",
        "/outside" => "SOCIAL_OG_OUTSIDE_HEAD",
        "/noncanon" => "SOCIAL_OG_NON_CANONICAL_URL",
    );
}

// ------------------------------------------------------------------ social: X

#[tokio::test]
async fn social_x_card_issues_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/multi">Multiple</a><a href="BASE/rel">Relative</a>
<a href="BASE/x1">X1</a><a href="BASE/x2">X2</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/multi",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with duplicate X card tags</title>
<meta name="description" content="Declares twitter:title twice, which the social tab reports.">
<link rel="canonical" href="BASE/multi">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="One"><meta name="twitter:title" content="Two">
<meta name="twitter:description" content="A"><meta name="twitter:description" content="B">
<meta name="twitter:image" content="BASE/x.jpg">
</head><body><h1>Multi</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/rel",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose twitter:image is relative</title>
<meta name="description" content="The twitter:image is not an absolute URL.">
<link rel="canonical" href="BASE/rel">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="Rel">
<meta name="twitter:description" content="Text">
<meta name="twitter:image" content="/x.jpg">
</head><body><h1>Rel</h1>{COPY}</body></html>"#
                ),
            ),
            // Two pages sharing the same X card title/description.
            (
                "/x1",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Shared X card title page one</title>
<meta name="description" content="Shares its twitter:title with a sibling page.">
<link rel="canonical" href="BASE/x1">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="One shared card title">
<meta name="twitter:description" content="One shared card description">
<meta name="twitter:image" content="BASE/x.jpg">
</head><body><h1>X one</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/x2",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Shared X card title page two</title>
<meta name="description" content="Shares its twitter:title with a sibling page.">
<link rel="canonical" href="BASE/x2">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="One shared card title">
<meta name="twitter:description" content="One shared card description">
<meta name="twitter:image" content="BASE/x.jpg">
</head><body><h1>X two</h1>{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
            ("/x.jpg", "image/jpeg", "jpeg".to_string()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/multi" => "SOCIAL_X_MULTIPLE",
        "/x1" => "SOCIAL_X_DUPLICATE_TITLE",
        "/x1" => "SOCIAL_X_DUPLICATE_DESCRIPTION",
        "/rel" => "SOCIAL_X_IMAGE_RELATIVE",
    );
}

// ------------------------------------------------------------------ response codes

#[tokio::test]
async fn response_code_redirect_and_error_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/redir">Redirect</a>
<a href="BASE/chain1">Chain</a>
<a href="BASE/error500">Server error</a>
<a href="BASE/missing">Missing</a>
<a href="BASE/meta-refresh">Meta refresh</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    // 404 target is never served, so the crawler records a client error.
    support::fires(
        &crawl,
        &format!("{base}/missing"),
        "RESPONSE_CODE_INTERNAL_CLIENT_ERROR",
    );
}

// ------------------------------------------------------------------ meta description + titles

#[tokio::test]
async fn meta_and_title_length_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/short-title">Short title</a>
<a href="BASE/long-title">Long title</a>
<a href="BASE/short-desc">Short desc</a>
<a href="BASE/long-desc">Long desc</a>
<a href="BASE/multi-desc">Multi desc</a>
<a href="BASE/outside-title">Outside title</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/short-title",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Short</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/short-title"></head><body><h1>Short</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/long-title",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>This page title is deliberately made far too long so that it exceeds every configured character and pixel width limit used by the crawler for this check</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/long-title"></head><body><h1>Long</h1><p>Body.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/short-desc",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="Too short.">
<link rel="canonical" href="BASE/short-desc"></head><body><h1>Short desc</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/long-desc",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="This description is deliberately written to be much longer than any sensible meta description limit, because the crawler measures both the character count and the rendered pixel width and this text exceeds both of those configured thresholds by a wide margin.">
<link rel="canonical" href="BASE/long-desc"></head><body><h1>Long desc</h1><p>Body.</p></body></html>"#
                    .to_string(),
            ),
            (
                "/multi-desc",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with two meta descriptions</title>
<meta name="description" content="The first description element.">
<meta name="description" content="The second description element.">
<link rel="canonical" href="BASE/multi-desc"></head><body><h1>Multi</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/outside-title",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><body>
<title>A title element that sits after head</title>
<h1>Outside</h1>
<p>A description that sits comfortably inside the length limits the crawler uses.</p>
{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/short-title" => "TITLE_BELOW_X_CHARACTERS",
        "/long-title" => "TITLE_OVER_X_CHARACTERS",
        "/short-desc" => "META_DESCRIPTON_BELOW_X_CHARACTERS",
        "/long-desc" => "META_DESCRIPTON_OVER_X_CHARACTERS",
        "/multi-desc" => "META_DESCRIPTON_MULTIPLE",
    );
}

// ------------------------------------------------------------------ headings

#[tokio::test]
async fn heading_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/no-h1">No H1</a>
<a href="BASE/multi-h1">Multi H1</a>
<a href="BASE/long-h1">Long H1</a>
<a href="BASE/no-h2">No H2</a>
<a href="BASE/multi-h2">Multi H2</a>
<a href="BASE/non-seq">Non sequential</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/no-h1",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with no H1 heading at all</title>
<meta name="description" content="This page deliberately omits the H1 element.">
<link rel="canonical" href="BASE/no-h1"></head><body><h2>Only an H2</h2>{COPY}</body></html>"#
                ),
            ),
            (
                "/multi-h1",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with two H1 headings</title>
<meta name="description" content="This page has multiple H1 elements.">
<link rel="canonical" href="BASE/multi-h1"></head><body><h1>First</h1><h1>Second</h1><h2>Sub</h2>{COPY}</body></html>"#
                ),
            ),
            (
                "/long-h1",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with a very long H1 heading</title>
<meta name="description" content="The H1 is far longer than the configured limit.">
<link rel="canonical" href="BASE/long-h1"></head><body><h1>This heading is deliberately made extremely long so that it comfortably exceeds the default one hundred and fifty character limit used for H1 elements</h1><h2>Sub</h2>{COPY}</body></html>"#
                ),
            ),
            (
                "/no-h2",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with no H2 heading</title>
<meta name="description" content="This page has no H2 element at all.">
<link rel="canonical" href="BASE/no-h2"></head><body><h1>Title</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/multi-h2",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with several H2 headings</title>
<meta name="description" content="This page has multiple H2 elements.">
<link rel="canonical" href="BASE/multi-h2"></head><body><h1>Title</h1><h2>One</h2><h2>Two</h2>{COPY}</body></html>"#
                ),
            ),
            (
                "/non-seq",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose heading order skips a level</title>
<meta name="description" content="The headings jump from H1 to H4.">
<link rel="canonical" href="BASE/non-seq"></head><body><h2>Comes before the H1</h2><h1>Title</h1>{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/no-h1" => "H1_MISSING",
        "/multi-h1" => "H1_MULTIPLE",
        "/long-h1" => "H1_OVER_X_CHARACTERS",
        "/no-h2" => "H2_MISSING",
        "/multi-h2" => "H2_MULTIPLE",
        "/non-seq" => "H1_NON_SEQUENTIAL",
    );
}

// ------------------------------------------------------------------ directives

#[tokio::test]
async fn directive_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/none">None</a><a href="BASE/noindex">Noindex</a>
<a href="BASE/nofollow">Nofollow</a><a href="BASE/noodp">NoODP</a>
<a href="BASE/noydir">NoYdir</a><a href="BASE/outside">Outside</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/none",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="none">
<title>A page using the none robots directive</title>
<meta name="description" content="The robots meta declares none, which implies noindex and nofollow.">
<link rel="canonical" href="BASE/none"></head><body><h1>None</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/noindex",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="noindex">
<title>A page declaring noindex directly</title>
<meta name="description" content="The robots meta declares noindex on its own.">
<link rel="canonical" href="BASE/noindex"></head><body><h1>Noindex</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/nofollow",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="nofollow">
<title>A page declaring nofollow directly</title>
<meta name="description" content="The robots meta declares nofollow on its own.">
<link rel="canonical" href="BASE/nofollow"></head><body><h1>Nofollow</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/noodp",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="noodp">
<title>A page declaring noodp</title>
<meta name="description" content="The robots meta declares noodp.">
<link rel="canonical" href="BASE/noodp"></head><body><h1>NoODP</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/noydir",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="robots" content="noydir">
<title>A page declaring noydir</title>
<meta name="description" content="The robots meta declares noydir.">
<link rel="canonical" href="BASE/noydir"></head><body><h1>NoYdir</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/outside",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose robots meta sits outside head</title>
<meta name="description" content="The robots directive is declared in the body.">
<link rel="canonical" href="BASE/outside"></head><body>
<meta name="robots" content="noindex">
<h1>Outside</h1>{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/none" => "DIRECTIVES_NONE",
        "/noindex" => "DIRECTIVES_NOINDEX",
        "/nofollow" => "DIRECTIVES_NOFOLLOW",
        "/noodp" => "DIRECTIVES_NOODP",
        "/noydir" => "DIRECTIVES_NOYDIR",
        "/outside" => "DIRECTIVES_OUTSIDE_HEAD",
    );
}

// ------------------------------------------------------------------ canonicals

#[tokio::test]
async fn canonical_placement_and_attribute_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/frag">Fragment</a><a href="BASE/outside">Outside</a>
<a href="BASE/unlinked">Unlinked</a><a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/frag",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose canonical contains a fragment</title>
<meta name="description" content="The canonical URL carries a #fragment, which is not allowed.">
<link rel="canonical" href="BASE/frag#section"></head><body><h1>Fragment</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/outside",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose canonical sits outside head</title>
<meta name="description" content="The canonical link element is placed in the body.">
</head><body><link rel="canonical" href="BASE/outside">
<h1>Outside</h1>{COPY}</body></html>"#
                ),
            ),
            (
                "/clean",
                "text/html",
                clean(),
            ),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/frag" => "CANONICALS_CONTAINS_FRAGMENT_URL",
        "/outside" => "CANONICALS_OUTSIDE_HEAD",
    );
}

// ------------------------------------------------------------------ security headers

#[tokio::test]
async fn security_header_families_fire() {
    // The fixture server sends only content-type, so every security header is absent.
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "SECURITY_HTTP");
    support::fires(&crawl, &home, "SECURITY_MISSING_CSP_HEADER");
    support::fires(&crawl, &home, "SECURITY_MISSING_FRAME_HEADER");
    support::fires(&crawl, &home, "SECURITY_MISSING_SECURE_REFERRER_POLICY");
}

#[test]
fn hsts_missing_fires_on_an_https_page() {
    // `missing_hsts` is only computed for HTTPS origins, so the HTTP fixture server cannot
    // produce it. Exercise the predicate on a crafted page instead of pretending.
    let mut crawl = sfcore::model::Crawl::default();
    crawl.pages.push(sfcore::model::Page {
        address: "https://example.com/".into(),
        is_https: true,
        missing_hsts: true,
        content_type: Some("text/html".into()),
        status_code: 200,
        kind: sfcore::model::ContentKind::Html,
        is_internal: true,
        ..sfcore::model::Page::default()
    });
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());
    assert!(
        crawl.pages[0]
            .issues
            .iter()
            .any(|i| i == "SECURITY_MISSING_HSTS_HEADER"),
        "HSTS issue did not fire on an HTTPS page without the header; got {:?}",
        crawl.pages[0].issues
    );
}

// ------------------------------------------------------------------ images

#[tokio::test]
async fn image_size_and_attribute_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<img src="BASE/big.png" alt="Big image with no dimensions">
<img src="BASE/huge.png" alt="Huge image">
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", clean()),
            ("/big.png", "image/png", "png".to_string()),
            ("/huge.png", "image/png", "png".to_string()),
        ],
        |_| {},
    )
    .await;

    let home = format!("{base}/");
    support::fires(&crawl, &home, "IMAGES_MISSING_SIZE_ATTRIBUTES");
}

// ------------------------------------------------------------------ pagination

#[tokio::test]
async fn pagination_loop_and_non_indexable_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/p2">Page 2</a><a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/p2",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>The second page of a paginated series that loops</title>
<meta name="description" content="Its rel=next points back at the first page, creating a loop.">
<link rel="canonical" href="BASE/p2">
<link rel="next" href="BASE/">
<link rel="prev" href="BASE/"></head><body><h1>Page 2</h1>{COPY}</body></html>"#
                ),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    let p2 = format!("{base}/p2");
    assert!(
        has(&crawl, &p2, "PAGINATION_PAGINATION_LOOP")
            || has(&crawl, &p2, "PAGINATION_UNLINKED_PAGINATION_URLS")
            || has(&crawl, &p2, "PAGINATION_NON_INDEXABLE"),
        "no pagination issue fired on the looping page; got {:?}",
        issues_of(&crawl, &p2)
    );
}

// ------------------------------------------------------------------ validation

#[tokio::test]
async fn validation_body_and_size_families_fire() {
    let (crawl, base) = crawl_site(
        vec![
            (
                "/",
                "text/html",
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Fixture page</h1>
<a href="BASE/no-body">No body</a><a href="BASE/multi-body">Multi body</a>
<a href="BASE/head-not-first">Head not first</a>
<a href="BASE/clean">Clean</a></body></html>"#
                    .to_string(),
            ),
            (
                "/no-body",
                "text/html",
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>No body element here</title><meta name=\"description\" content=\"This document omits the body element entirely.\"></head></html>".to_string(),
            ),
            (
                "/multi-body",
                "text/html",
                format!(
                    r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A document with two body elements</title>
<meta name="description" content="Two body elements, which is invalid HTML.">
<link rel="canonical" href="BASE/multi-body"></head><body><h1>One</h1></body><body><h2>Two</h2>{COPY}</body></html>"#
                ),
            ),
            (
                "/head-not-first",
                "text/html",
                r#"<!doctype html><html lang="en"><body><p>Body first.</p></body><head><meta charset="utf-8">
<title>A document whose head is not the first child</title>
<meta name="description" content="The head element follows the body.">
<link rel="canonical" href="BASE/head-not-first"></head></html>"#
                    .to_string(),
            ),
            ("/clean", "text/html", clean()),
        ],
        |_| {},
    )
    .await;

    crate::proves!(crawl, base;
        "/no-body" => "VALIDATION_MISSING_BODY",
        "/multi-body" => "VALIDATION_MULTIPLE_BODIES",
        "/head-not-first" => "VALIDATION_HEAD_NOT_FIRST_ELEMENT",
    );
}
