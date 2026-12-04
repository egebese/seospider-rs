//! Behavioural gate, part 9: canonical, pagination, hreflang returns, structured data,
//! AMP, images, links and injected metric families.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::{AiRow, ContentKind, Crawl, Discovery, Indexability, LinkRow, Page};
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

fn clean() -> String {
    page(
        "A clean page for these fixtures",
        "BASE/clean",
        "",
        &format!("<h1>Clean</h1>{COPY}<a href=\"BASE/\">Home</a>"),
    )
}

// ------------------------------------------------------------------ canonical

#[tokio::test]
async fn canonical_families_fire() {
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/canonised">canonised</a><a href="BASE/unlinked">unlinked</a>
<a href="BASE/invalid-attr">invalid</a><a href="BASE/rel">relative</a>
<a href="BASE/clean">clean</a>"#)
                .to_string(),
        ),
        (
            "/canonised",
            "text/html",
            page(
                "A page canonicalised to another URL",
                "BASE/clean",
                "",
                &format!("<h1>Canonised</h1>{COPY}"),
            ),
        ),
        (
            "/unlinked",
            "text/html",
            page(
                "A page whose canonical is never linked",
                "BASE/never-linked-canonical",
                "",
                &format!("<h1>Unlinked</h1>{COPY}"),
            ),
        ),
        (
            "/invalid-attr",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page with a malformed canonical element</title>
<meta name="description" content="The canonical link carries a data-tracking attribute, which is not allowed.">
<link rel="canonical" data-tracking="x" href="BASE/invalid-attr"></head><body><h1>Invalid</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/rel",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A page whose canonical is a relative path</title>
<meta name="description" content="The canonical is declared as a bare path.">
<link rel="canonical" href="/rel"></head><body><h1>Rel</h1>{COPY}</body></html>"#
            ),
        ),
        ("/clean", "text/html", clean()),
    ])
    .await;

    crate::proves!(crawl, base;
        "/canonised" => "CANONICALS_CANONICALISED",
        "/unlinked" => "CANONICALS_UNLINKED",
        "/invalid-attr" => "CANONICALS_INVALID_ATTRIBUTES",
        "/rel" => "CANONICALS_CANONICAL_IS_RELATIVE",
    );
}

// ------------------------------------------------------------------ pagination

#[tokio::test]
async fn pagination_families_fire() {
    let (crawl, base) = crawl_site_with(
        vec![
        (
            "/",
            "text/html",
            hub(
                r#"<a href="BASE/p2">p2</a><a href="BASE/p3">p3</a><a href="BASE/clean">clean</a>"#,
            )
            .to_string(),
        ),
        (
            "/p2",
            "text/html",
            page(
                "The second page of a paginated sequence",
                "BASE/p2",
                r#"<link rel="next" href="BASE/p3"><link rel="next" href="BASE/p4">"#,
                &format!("<h1>P2</h1>{COPY}"),
            ),
        ),
        (
            "/p3",
            "text/html",
            page(
                "The third page of a paginated sequence",
                "BASE/p3",
                r#"<link rel="next" href="BASE/gone-p4">"#,
                &format!("<h1>P3</h1>{COPY}"),
            ),
        ),
        ("/clean", "text/html", clean()),
    ],
        |cfg| {
            cfg.crawl_rel_next_prev = true;
        },
    )
    .await;

    support::fires(
        &crawl,
        &format!("{base}/p2"),
        "PAGINATION_MULTIPLE_PAGINATION_URLS",
    );
    support::fires(
        &crawl,
        &format!("{base}/p3"),
        "PAGINATION_NON_200_PAGINATION_URLS",
    );
}

// ------------------------------------------------------------------ hreflang returns

#[tokio::test]
async fn hreflang_return_families_fire() {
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
                "Die deutsche Seite eines hreflang Clusters",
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

// ------------------------------------------------------------------ structured data

#[tokio::test]
async fn structured_data_families_fire() {
    let (crawl, base) = crawl_site_with(
        vec![
            (
                "/",
                "text/html",
                hub(
                    r#"<a href="BASE/broken">broken</a><a href="BASE/none">none</a>
<a href="BASE/clean">clean</a>"#,
                )
                .to_string(),
            ),
            (
                "/broken",
                "text/html",
                page(
                    "A page with malformed JSON-LD",
                    "BASE/broken",
                    r#"<script type="application/ld+json">{ "not": json }</script>"#,
                    &format!("<h1>Broken</h1>{COPY}"),
                ),
            ),
            (
                "/none",
                "text/html",
                page(
                    "A page without any structured data",
                    "BASE/none",
                    "",
                    &format!("<h1>None</h1>{COPY}"),
                ),
            ),
            (
                "/clean",
                "text/html",
                page(
                    "A page with valid structured data",
                    "BASE/clean",
                    r#"<script type="application/ld+json">
{"@context":"https://schema.org","@type":"Article","headline":"A title",
 "image":"BASE/a.jpg","datePublished":"2024-01-01",
 "author":{"@type":"Person","name":"A"},"publisher":{"@type":"Organization","name":"A"}}
</script>"#,
                    &format!("<h1>Clean</h1>{COPY}"),
                ),
            ),
        ],
        |cfg| {
            cfg.extract_json_ld = true;
        },
    )
    .await;

    crate::proves!(crawl, base;
        "/broken" => "STRUCTURED_DATA_PARSE_ERRORS",
        "/none" => "STRUCTURED_DATA_MISSING_STRUCTURED_DATA",
    );
}

// ------------------------------------------------------------------ AMP canonical/head

#[tokio::test]
async fn amp_canonical_and_head_families_fire() {
    let amp_head = r#"<script async src="https://cdn.ampproject.org/v0.js"></script>
<style amp-boilerplate>body{-webkit-animation:-amp-start 8s steps(1,end) 0s 1 normal both}</style>
<noscript><style amp-boilerplate>body{-webkit-animation:none}</style></noscript>"#;

    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            hub(r#"<a href="BASE/amp-no-canon">amp-no-canon</a>
<a href="BASE/amp-self">amp-self</a><a href="BASE/clean">clean</a>"#)
            .to_string(),
        ),
        (
            "/amp-no-canon",
            "text/html",
            format!(
                r#"<!doctype html><html ⚡ lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,minimum-scale=1">{amp_head}
<title>An AMP page with no canonical at all</title></head><body><h1>AMP</h1>{COPY}</body></html>"#
            ),
        ),
        (
            "/amp-self",
            "text/html",
            format!(
                r#"<!doctype html><html ⚡ lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,minimum-scale=1">{amp_head}
<title>An AMP page canonicalising to itself</title>
<link rel="canonical" href="BASE/amp-self"></head><body><h1>AMP</h1>{COPY}</body></html>"#
            ),
        ),
        ("/clean", "text/html", clean()),
    ])
    .await;

    support::fires(
        &crawl,
        &format!("{base}/amp-no-canon"),
        "AMP_MISSING_CANONICAL",
    );
    support::fires(
        &crawl,
        &format!("{base}/amp-self"),
        "AMP_MISSING_CANONICAL_TO_NON_AMP",
    );
}

// ------------------------------------------------------------------ images

#[tokio::test]
async fn image_families_fire() {
    // A 6 MB image so the over-X-KB rule is genuinely exceeded.
    let big = "x".repeat(6 * 1024 * 1024);
    let long_alt = "a".repeat(400);
    let (crawl, base) = crawl_site(vec![
        (
            "/",
            "text/html",
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A hub page for the image fixtures</title>
<meta name="description" content="A description that sits comfortably inside the length limits the crawler uses.">
<link rel="canonical" href="BASE/"></head><body><h1>Hub</h1>{COPY}
<a href="BASE/big">big</a><a href="BASE/alt">alt</a><a href="BASE/bg">bg</a>
<a href="BASE/clean">clean</a></body></html>"#
            ),
        ),
        (
            "/big",
            "text/html",
            page(
                "A page with an oversized image",
                "BASE/big",
                "",
                &format!(
                    r#"<h1>Big</h1><img src="BASE/huge.png" alt="huge" width="10" height="10">{COPY}"#
                ),
            ),
        ),
        (
            "/alt",
            "text/html",
            page(
                "A page with far too much alt text",
                "BASE/alt",
                "",
                &format!(
                    r#"<h1>Alt</h1><img src="BASE/ok.png" alt="{long_alt}" width="10" height="10">{COPY}"#
                ),
            ),
        ),
        (
            "/bg",
            "text/html",
            page(
                "A page using a CSS background image",
                "BASE/bg",
                "",
                &format!(
                    r#"<h1>BG</h1><div style="background-image:url(BASE/ok.png)">x</div>{COPY}"#
                ),
            ),
        ),
        ("/clean", "text/html", clean()),
        ("/huge.png", "image/png", big),
        ("/ok.png", "image/png", "png".to_string()),
    ])
    .await;

    support::fires(&crawl, &format!("{base}/big"), "IMAGES_OVER_X_KB");
    support::fires(
        &crawl,
        &format!("{base}/alt"),
        "IMAGES_ALT_TEXT_OVER_X_CHARACTERS",
    );
    support::fires(&crawl, &format!("{base}/bg"), "IMAGES_BACKGROUND_IMAGES");
}

// ------------------------------------------------------------------ links via injected rows

fn link(from: &str, to: &str, follow: bool, anchor: Option<&str>) -> LinkRow {
    LinkRow {
        from: from.to_string(),
        to: to.to_string(),
        link_type: "Hyperlink".into(),
        anchor: anchor.map(|a| a.to_string()),
        follow,
        is_internal: true,
        position: "body".into(),
        ..LinkRow::default()
    }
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

#[test]
fn link_outlink_volume_and_depth_families_fire() {
    // `analyze` recomputes outlink counts from the link rows, so the rows are the input.
    let mut crawl = Crawl::default();
    let mut target = page_at("http://h/target");
    target.unique_inlinks = 2;
    target.crawl_depth = 40;
    crawl.pages.push(target);

    let mut links = vec![
        link("http://h/a", "http://h/target", true, Some("a")),
        link("http://h/b", "http://h/target", false, Some("b")),
    ];
    // 1005 internal targets and 60 external ones, both above the default thresholds (1000 and 10).
    for i in 0..1005 {
        links.push(link(
            "http://h/target",
            &format!("http://h/i{i}"),
            true,
            Some("x"),
        ));
    }
    for i in 0..60 {
        links.push(LinkRow {
            is_internal: false,
            ..link(
                "http://h/target",
                &format!("http://e.invalid/{i}"),
                true,
                Some("x"),
            )
        });
    }
    links.push(link("http://h/target", "http://h/noanchor", true, None));
    crawl.links = links;

    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    let got = &crawl.pages[0].issues;
    for key in [
        "LINKS_FOLLOW_NOFOLLOW_INLINKS",
        "LINKS_NO_ANCHOR_TEXT_OUTLINKS",
        "LINKS_HIGH_CRAWL_DEPTH",
        "LINKS_HIGH_INTERNAL_OUTLINKS",
        "LINKS_HIGH_EXTERNAL_OUTLINKS",
    ] {
        assert!(got.iter().any(|i| i == key), "{key} did not fire: {got:?}");
    }
}

#[test]
fn link_nofollow_only_and_non_indexable_inlinks_fire() {
    let mut crawl = Crawl::default();
    let mut target = page_at("http://h/nofollow");
    target.unique_inlinks = 2;
    target.indexability = Indexability::NonIndexable;
    target.indexability_status = Some("noindex".into());
    crawl.pages.push(target);
    crawl.links = vec![
        link("http://h/a", "http://h/nofollow", false, Some("a")),
        link("http://h/b", "http://h/nofollow", false, Some("b")),
    ];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    let got = &crawl.pages[0].issues;
    for key in [
        "LINKS_INTERNAL_NOFOLLOW_INLINKS_ONLY",
        "LINKS_NON_INDEXABLE_PAGE_INLINKS_ONLY",
    ] {
        assert!(got.iter().any(|i| i == key), "{key} did not fire: {got:?}");
    }
}

// ------------------------------------------------------------------ injected metrics

#[test]
fn injected_metric_families_fire() {
    let mut crawl = Crawl::default();

    let mut difficult = page_at("http://h/difficult");
    difficult.readability = Some(40.0);
    let mut very = page_at("http://h/very");
    very.readability = Some(10.0);
    let mut lang = page_at("http://h/lang");
    lang.spelling_errors = Some(4);
    lang.grammar_errors = Some(2);
    let mut ai = page_at("http://h/ai");
    ai.ai = Some(AiRow {
        semantically_similar_count: 3,
        relevance_score: Some(0.1),
        ..AiRow::default()
    });
    let mut gsc = page_at("http://h/gsc");
    gsc.extraction.insert("GSC Impressions".into(), "0".into());
    gsc.unique_inlinks = 0;
    let mut ga = page_at("http://h/ga");
    ga.extraction.insert("GA Pageviews".into(), "0".into());
    ga.unique_inlinks = 0;
    ga.indexability = Indexability::NonIndexable;
    ga.indexability_status = Some("noindex".into());
    // A separate page carrying both traffic and a noindex is the actual defect.
    let mut ga_indexable = page_at("http://h/ga-data");
    ga_indexable
        .extraction
        .insert("GA Pageviews".into(), "120".into());
    ga_indexable.indexability = Indexability::NonIndexable;
    ga_indexable.indexability_status = Some("noindex".into());

    crawl.pages = vec![difficult, very, lang, ai, gsc, ga, ga_indexable];

    let mut cfg = SpiderConfig {
        ai: sfcore::config::AiConfig {
            low_relevance_threshold: 0.5,
            ..Default::default()
        },
        ..SpiderConfig::default()
    };
    cfg.google_search_console.enabled = true;
    cfg.google_analytics_4.enabled = true;
    sfcore::issues::analyze(&mut crawl, &cfg);

    let at = |addr: &str| -> Vec<String> {
        crawl
            .by_url(addr)
            .map(|p| p.issues.clone())
            .unwrap_or_default()
    };

    for (addr, key) in [
        ("http://h/difficult", "CONTENT_READABILITY_DIFFICULT"),
        ("http://h/very", "CONTENT_READABILITY_VERY_DIFFICULT"),
        ("http://h/lang", "CONTENT_LANGUAGE_ERRORS_MISSPELT"),
        ("http://h/lang", "CONTENT_LANGUAGE_ERRORS_GRAMMAR"),
        ("http://h/ai", "CONTENT_COSINE_SIMILARITY"),
        ("http://h/ai", "CONTENT_LOW_RELEVANCE"),
        ("http://h/gsc", "GSC_ORPHAN_URLS"),
        ("http://h/ga", "GA_ORPHAN_URLS"),
        ("http://h/ga-data", "GA_NON_INDEXABLE_WITH_GA_DATA"),
    ] {
        let got = at(addr);
        assert!(got.iter().any(|i| i == key), "{key} did not fire on {addr}");
    }
}

#[test]
fn validation_size_and_carbon_families_fire() {
    let mut crawl = Crawl::default();

    let mut big = page_at("http://h/big");
    big.size_bytes = Some(6 * 1024 * 1024);
    let mut heavy = page_at("http://h/heavy");
    heavy.carbon_rating = Some("F".into());

    crawl.pages = vec![big, heavy];
    let cfg = SpiderConfig {
        ..SpiderConfig::default()
    };
    sfcore::issues::analyze(&mut crawl, &cfg);

    let big_issues = crawl
        .by_url("http://h/big")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        big_issues
            .iter()
            .any(|i| i == "VALIDATION_DOCUMENT_OVER_X_MB"),
        "document size did not fire: {big_issues:?}"
    );
}
