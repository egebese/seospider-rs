//! The configuration keys that used to be parsed and then ignored.
//!
//! Each test crawls the same site twice, once with the key on and once with it off, and asserts
//! the crawl actually differs. A key that is accepted but never read fails here.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::model::Crawl;
use std::collections::HashMap;
use std::sync::Arc;

type Site = Vec<(&'static str, &'static str, Vec<u8>)>;

async fn serve(site: Site) -> String {
    let table: Arc<HashMap<String, (&'static str, Vec<u8>)>> = Arc::new(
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
                match table.get(&path) {
                    Some((ct, body)) => axum::response::Response::builder()
                        .header("content-type", *ct)
                        .body(axum::body::Body::from(body.clone()))
                        .unwrap(),
                    None => axum::response::Response::builder()
                        .status(404)
                        .header("content-type", "text/html")
                        .body(axum::body::Body::from("<html><body>404</body></html>"))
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

async fn crawl_with(site: Site, tweak: impl FnOnce(&mut SpiderConfig)) -> (Crawl, String) {
    crawl_with_threads(site, 4, tweak).await
}

/// As `crawl_with`, with an explicit worker count. A single worker makes the order in which
/// sibling pages offer the same target deterministic, which is what a duplicate-admission test
/// needs: with several workers the target is `seen` before the second parent is fetched, and the
/// duplicate never forms.
async fn crawl_with_threads(
    site: Site,
    threads: u32,
    tweak: impl FnOnce(&mut SpiderConfig),
) -> (Crawl, String) {
    let base = serve(site).await;
    let mut cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads,
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    tweak(&mut cfg);
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
    (crawl, base)
}

trait StartPrefix {
    fn start_url_prefix(&self) -> String;
}

impl StartPrefix for Crawl {
    fn start_url_prefix(&self) -> String {
        self.meta
            .start_urls
            .first()
            .and_then(|u| u.split("://").nth(1))
            .and_then(|rest| rest.find('/').map(|i| format!("http://{}", &rest[..i])))
            .unwrap_or_default()
    }
}

fn page_text<'a>(crawl: &'a Crawl, path: &str) -> Option<&'a sfcore::model::Page> {
    crawl.pages.iter().find(|p| p.address.ends_with(path))
}

const HEAD: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>A perfectly reasonable page title for the fixture</title>
</head><body><h1>Fixture page</h1>"#;

/// `extractJsonLd`, `extractMicrodata` and `extractRdfa` decide which structured data is read.
#[tokio::test]
async fn the_structured_data_keys_decide_what_is_extracted() {
    let body = format!(
        r#"{HEAD}
<script type="application/ld+json">{{"@context":"https://schema.org","@type":"Article"}}</script>
<div itemscope itemtype="https://schema.org/Product"><span itemprop="name">Widget</span></div>
<div vocab="https://schema.org/" typeof="BreadcrumbList"></div>
</body></html>"#
    );
    let site = || vec![("/", "text/html", body.clone().into_bytes())];

    let (all_on, _) = crawl_with(site(), |c| {
        c.extract_json_ld = true;
        c.extract_microdata = true;
        c.extract_rdfa = true;
    })
    .await;
    let page = page_text(&all_on, "/").expect("the page was crawled");
    assert!(
        page.structured_data_types
            .iter()
            .any(|t| t.contains("Article")),
        "the JSON-LD type was not read: {:?}",
        page.structured_data_types
    );
    assert_eq!(
        page.structured_data_types.len(),
        3,
        "expected the three types, got {:?}",
        page.structured_data_types
    );

    let (all_off, _) = crawl_with(site(), |c| {
        c.extract_json_ld = false;
        c.extract_microdata = false;
        c.extract_rdfa = false;
    })
    .await;
    let page = page_text(&all_off, "/").expect("the page was crawled");
    assert!(
        page.structured_data_types.is_empty(),
        "structured data was read with every key off: {:?}",
        page.structured_data_types
    );
}

/// `crawlMetaRefresh` follows a refresh target that nothing links to.
#[tokio::test]
async fn a_meta_refresh_target_is_followed_only_when_the_key_is_on() {
    let site = || {
        vec![
            (
                "/",
                "text/html",
                format!(
                    r#"{HEAD}<meta http-equiv="refresh" content="0; url=/refresh-only.html"></body></html>"#
                )
                .into_bytes(),
            ),
            (
                "/refresh-only.html",
                "text/html",
                format!("{HEAD}<p>only reachable through the refresh</p></body></html>")
                    .into_bytes(),
            ),
        ]
    };

    let (on, _) = crawl_with(site(), |c| c.crawl_meta_refresh = true).await;
    assert!(
        page_text(&on, "/refresh-only.html").is_some(),
        "the refresh target was not crawled; pages: {:?}",
        on.pages.iter().map(|p| &p.address).collect::<Vec<_>>()
    );

    let (off, _) = crawl_with(site(), |c| c.crawl_meta_refresh = false).await;
    assert!(
        page_text(&off, "/refresh-only.html").is_none(),
        "the refresh target was crawled with crawlMetaRefresh off"
    );
}

/// `showInternalBlockedByRobots` decides whether a blocked URL appears at all.
#[tokio::test]
async fn a_robots_blocked_url_appears_only_when_the_show_key_is_on() {
    let site = || {
        vec![
            (
                "/",
                "text/html",
                format!("{HEAD}<a href=\"/hidden.html\">hidden</a></body></html>").into_bytes(),
            ),
            (
                "/hidden.html",
                "text/html",
                format!("{HEAD}<p>hidden</p></body></html>").into_bytes(),
            ),
            (
                "/robots.txt",
                "text/plain",
                b"User-agent: *\nDisallow: /hidden.html\n".to_vec(),
            ),
        ]
    };

    let (shown, _) = crawl_with(site(), |c| {
        c.show_internal_blocked_by_robots = true;
    })
    .await;
    assert!(
        page_text(&shown, "/hidden.html").is_some(),
        "the blocked URL was hidden even with the key on"
    );

    let (hidden, _) = crawl_with(site(), |c| {
        c.show_internal_blocked_by_robots = false;
    })
    .await;
    assert!(
        page_text(&hidden, "/hidden.html").is_none(),
        "the blocked URL appeared with showInternalBlockedByRobots off: {:?}",
        hidden.pages.iter().map(|p| &p.address).collect::<Vec<_>>()
    );
}

/// A minimal two-page PDF with a populated Info dictionary.
fn pdf() -> Vec<u8> {
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".into(),
    ];
    for i in 0..2 {
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {} 0 R >>",
            4 + i * 2
        ));
        let stream = format!("BT /F1 12 Tf 72 720 Td (analysis page {}) Tj ET", i + 1);
        objs.push(format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ));
    }
    objs.push(
        "<< /Subject (Quarterly report) /Author (Ada Lovelace) \
         /CreationDate (D:20240115093000) /ModDate (D:20240220171245) >>"
            .into(),
    );
    let info = objs.len();
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (n, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", n + 1));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objs.len() + 1
    ));
    for off in offsets {
        out.push_str(&format!("{off:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    ));
    out.into_bytes()
}

/// `extractPDFInfo` and `storePDF` fill the PDF columns; they were always empty before.
#[tokio::test]
async fn the_pdf_keys_fill_the_pdf_columns() {
    let body = format!("{HEAD}<a href=\"/doc.pdf\">the report</a></body></html>");
    let site = || {
        vec![
            ("/", "text/html", body.clone().into_bytes()),
            ("/doc.pdf", "application/pdf", pdf()),
        ]
    };

    let (on, _) = crawl_with(site(), |c| {
        c.extract_pdf_info = true;
        c.store_pdf = true;
    })
    .await;
    let page = page_text(&on, "/doc.pdf").expect("the PDF was crawled");
    let info = page.pdf.as_ref().expect("no PDF info was read");
    assert_eq!(info.page_count, Some(2), "page count");
    assert_eq!(info.subject.as_deref(), Some("Quarterly report"), "subject");
    assert_eq!(info.author.as_deref(), Some("Ada Lovelace"), "author");
    assert_eq!(
        info.created.as_deref(),
        Some("2024-01-15 09:30:00"),
        "creation date"
    );
    assert_eq!(
        info.modified.as_deref(),
        Some("2024-02-20 17:12:45"),
        "modification date"
    );
    assert!(
        page.word_count.unwrap_or(0) > 0,
        "storePDF did not produce a word count"
    );

    let (off, _) = crawl_with(site(), |c| {
        c.extract_pdf_info = false;
        c.store_pdf = false;
    })
    .await;
    let page = page_text(&off, "/doc.pdf").expect("the PDF was still crawled");
    assert!(
        page.pdf.is_none(),
        "PDF info was read with extractPDFInfo off: {:?}",
        page.pdf
    );
    assert!(
        page.word_count.is_none(),
        "storePDF off still set a word count"
    );
}

/// `crawlFragmentIdentifiers` decides whether `page#a` and `page#b` are separate URLs.
#[tokio::test]
async fn fragment_identifiers_are_kept_only_when_the_key_is_on() {
    let site = || {
        vec![
            (
                "/",
                "text/html",
                format!(
                    r#"{HEAD}<a href="/a.html#one">one</a><a href="/a.html#two">two</a>\
<a href="/a.html#!ajax">ajax</a></body></html>"#
                )
                .into_bytes(),
            ),
            (
                "/a.html",
                "text/html",
                format!(r#"{HEAD}<h2 id="one">one</h2><h2 id="two">two</h2></body></html>"#)
                    .into_bytes(),
            ),
        ]
    };

    let (on, _) = crawl_with(site(), |c| c.crawl_fragment_identifiers = true).await;
    let targets: Vec<String> = on
        .links
        .iter()
        .filter(|l| l.link_type == "Hyperlink")
        .map(|l| l.to.replace(&on.start_url_prefix(), ""))
        .collect();
    assert!(
        targets.contains(&"/a.html#one".to_string())
            && targets.contains(&"/a.html#two".to_string()),
        "the fragments were dropped with crawlFragmentIdentifiers on: {targets:?}"
    );

    let (off, _) = crawl_with(site(), |c| c.crawl_fragment_identifiers = false).await;
    let targets: Vec<String> = off
        .links
        .iter()
        .filter(|l| l.link_type == "Hyperlink")
        .map(|l| l.to.replace(&off.start_url_prefix(), ""))
        .collect();
    assert!(
        !targets
            .iter()
            .any(|t| t.contains("#one") || t.contains("#two")),
        "a fragment other than an AJAX one survived with the key off: {targets:?}"
    );
    assert!(
        targets.iter().any(|t| t.contains("#!ajax")),
        "the AJAX fragment was dropped with the key off: {targets:?}"
    );
}

/// `limitCrawlPerDepth` caps how many URLs are crawled at each depth.
#[tokio::test]
async fn the_per_depth_limit_caps_each_level() {
    let site = || {
        let mut pages: Site = vec![(
            "/",
            "text/html",
            format!(
                "{HEAD}{}</body></html>",
                (0..8)
                    .map(|i| format!(r#"<a href="/c{i}.html">c{i}</a>"#))
                    .collect::<String>()
            )
            .into_bytes(),
        )];
        for i in 0..8 {
            pages.push((
                Box::leak(format!("/c{i}.html").into_boxed_str()),
                "text/html",
                format!("{HEAD}<p>child {i}</p></body></html>").into_bytes(),
            ));
        }
        pages
    };

    let (unlimited, _) = crawl_with(site(), |c| c.limit_crawl_per_depth = false).await;
    assert_eq!(
        unlimited.pages.len(),
        9,
        "the fixture should offer nine pages, got {:?}",
        unlimited.pages.len()
    );

    let (limited, _) = crawl_with(site(), |c| {
        c.limit_crawl_per_depth = true;
        c.crawl_per_depth_limit = 3;
    })
    .await;
    assert_eq!(
        limited.pages.len(),
        4,
        "the root plus three children should be crawled, got {}",
        limited.pages.len()
    );
}

/// `limitPerSubdomain` caps how many URLs are crawled from one host.
#[tokio::test]
async fn the_per_subdomain_limit_caps_one_host() {
    let site = || {
        let mut pages: Site = vec![(
            "/",
            "text/html",
            format!(
                "{HEAD}{}</body></html>",
                (0..8)
                    .map(|i| format!(r#"<a href="/s{i}.html">s{i}</a>"#))
                    .collect::<String>()
            )
            .into_bytes(),
        )];
        for i in 0..8 {
            pages.push((
                Box::leak(format!("/s{i}.html").into_boxed_str()),
                "text/html",
                format!("{HEAD}<p>child {i}</p></body></html>").into_bytes(),
            ));
        }
        pages
    };

    let (unlimited, _) = crawl_with(site(), |c| c.limit_per_subdomain = false).await;
    assert_eq!(
        unlimited.pages.len(),
        9,
        "the fixture should offer nine pages"
    );

    let (limited, _) = crawl_with(site(), |c| {
        c.limit_per_subdomain = true;
        c.per_subdomain_limit = 2;
    })
    .await;
    assert_eq!(
        limited.pages.len(),
        3,
        "the start URL plus two more should be crawled, got {}",
        limited.pages.len()
    );
}

/// `limitPerSubdomain` counts *admitted* URLs, not queue attempts.
///
/// The page below links `/x.html` twice and then two more leaves. With a limit of three, the
/// three distinct targets must all be crawled; counting the duplicate would spend the budget on
/// `/x.html` twice and drop `/c.html`.
#[tokio::test]
async fn a_duplicate_link_does_not_spend_the_subdomain_budget_twice() {
    let site = || {
        vec![
            (
                "/",
                "text/html",
                format!(
                    r#"{HEAD}<a href="/x.html">x one</a><a href="/x.html">x again</a>\
<a href="/c.html">c</a><a href="/d.html">d</a></body></html>"#
                )
                .into_bytes(),
            ),
            (
                "/x.html",
                "text/html",
                format!("{HEAD}<p>x</p></body></html>").into_bytes(),
            ),
            (
                "/c.html",
                "text/html",
                format!("{HEAD}<p>c</p></body></html>").into_bytes(),
            ),
            (
                "/d.html",
                "text/html",
                format!("{HEAD}<p>d</p></body></html>").into_bytes(),
            ),
        ]
    };

    let (crawl, _) = crawl_with_threads(site(), 1, |c| {
        c.limit_per_subdomain = true;
        c.per_subdomain_limit = 3;
    })
    .await;
    let crawled: Vec<&str> = crawl
        .pages
        .iter()
        .map(|p| p.address.rsplit('/').next().unwrap_or(""))
        .collect();
    assert_eq!(
        crawl.pages.len(),
        4,
        "the start URL plus three distinct targets should be crawled, got {crawled:?}"
    );
    assert!(
        crawled.contains(&"c.html"),
        "the duplicate link spent the budget and dropped c.html: {crawled:?}"
    );
}

/// A diamond graph must not exhaust the per-depth budget either.
///
/// `root -> a,b,c,d`, then `a` and `b` both link `shared`, and each also links one leaf. Depth 2
/// therefore has three distinct URLs (`shared`, `e`, `f`) offered as four queue attempts, because
/// `shared` arrives from two parents at the same level. A budget of three has to admit all
/// three; counting `shared` twice would drop `f`.
#[tokio::test]
async fn a_diamond_leaf_counts_once_towards_the_depth_budget() {
    let page = |links: &str| format!("{HEAD}{links}</body></html>").into_bytes();
    let site = || {
        vec![
            (
                "/",
                "text/html",
                page(
                    r#"<a href="/a.html">a</a><a href="/b.html">b</a>
<a href="/c.html">c</a><a href="/d.html">d</a>"#,
                ),
            ),
            (
                "/a.html",
                "text/html",
                page(r#"<a href="/shared.html">s</a><a href="/e.html">e</a>"#),
            ),
            (
                "/b.html",
                "text/html",
                page(r#"<a href="/shared.html">s</a><a href="/f.html">f</a>"#),
            ),
            ("/c.html", "text/html", page("<p>c</p>")),
            ("/d.html", "text/html", page("<p>d</p>")),
            ("/shared.html", "text/html", page("<p>shared</p>")),
            ("/e.html", "text/html", page("<p>e</p>")),
            ("/f.html", "text/html", page("<p>f</p>")),
        ]
    };

    let (crawl, _) = crawl_with_threads(site(), 1, |c| {
        c.limit_crawl_per_depth = true;
        c.crawl_per_depth_limit = 3;
    })
    .await;
    let crawled: Vec<&str> = crawl
        .pages
        .iter()
        .map(|p| p.address.rsplit('/').next().unwrap_or(""))
        .collect();
    assert_eq!(
        crawl.pages.len(),
        7,
        "the start URL, three branches and the three distinct depth-2 URLs should be crawled, got {crawled:?}"
    );
    for leaf in ["shared.html", "e.html", "f.html"] {
        assert!(
            crawled.contains(&leaf),
            "{leaf} was dropped: the shared leaf spent the budget twice: {crawled:?}"
        );
    }
}

/// `storeMetaRefresh` decides whether the refresh directive is kept and reported.
#[tokio::test]
async fn the_stored_meta_refresh_follows_its_key() {
    let site =
        || {
            vec![
            (
                "/",
                "text/html",
                format!(
                    r#"{HEAD}<meta http-equiv="refresh" content="0; url=/next.html"></body></html>"#
                )
                .into_bytes(),
            ),
            ("/next.html", "text/html", format!("{HEAD}<p>next</p></body></html>").into_bytes()),
        ]
        };

    let (on, _) = crawl_with(site(), |c| {
        c.store_meta_refresh = true;
        c.crawl_meta_refresh = false;
    })
    .await;
    let page = page_text(&on, "/").expect("the page was crawled");
    assert!(
        page.meta_refresh.is_some(),
        "storeMetaRefresh on did not keep the refresh"
    );
    assert!(
        page.issues.iter().any(|i| i == "DIRECTIVES_REFRESH"),
        "the Refresh directive did not fire: {:?}",
        page.issues
    );

    let (off, _) = crawl_with(site(), |c| {
        c.store_meta_refresh = false;
        c.crawl_meta_refresh = false;
    })
    .await;
    let page = page_text(&off, "/").expect("the page was crawled");
    assert!(
        page.meta_refresh.is_none(),
        "storeMetaRefresh off still kept the refresh"
    );
    assert!(
        !page.issues.iter().any(|i| i == "DIRECTIVES_REFRESH"),
        "the Refresh directive fired with the refresh not stored: {:?}",
        page.issues
    );
}

/// `flattenIframes` inlines an `srcdoc` frame so its links are extracted from the parent.
///
/// A frame loaded by `src` contributes no markup to the parent document, so the element stays
/// either way; an `srcdoc` frame carries its child document as an attribute and is the case the
/// flattening exists for. The previous implementation deleted the element outright, which is the
/// opposite of inlining.
#[test]
fn flatten_iframes_inlines_an_srcdoc_frame() {
    let html = r#"<html><body><p>before</p><iframe srcdoc="<a href=&quot;/inside.html&quot;>in frame</a>"></iframe><p>after</p></body></html>"#;

    let flattened = sfcore::render::flatten_iframes(html, 1);
    assert!(
        flattened.contains("/inside.html"),
        "the srcdoc frame's content was not inlined: {flattened}"
    );
    assert!(
        !flattened.contains("<iframe"),
        "the frame element survived flattening: {flattened}"
    );
    assert!(
        flattened.contains("before") && flattened.contains("after"),
        "the surrounding markup was lost: {flattened}"
    );

    assert_eq!(
        sfcore::render::flatten_iframes(html, 0),
        html,
        "depth 0 must leave the markup alone"
    );
}

/// A frame loaded by `src` is left in place: its markup is not part of this document.
#[test]
fn flatten_iframes_leaves_a_src_frame_alone() {
    let html = r#"<html><body><iframe src="/child.html"></iframe></body></html>"#;
    let out = sfcore::render::flatten_iframes(html, 1);
    assert!(
        out.contains("/child.html"),
        "the src frame was removed rather than left in place: {out}"
    );
}

/// `autoThrottleEnabled` decides whether a 429 is retried.
///
/// The fixture answers 429 once per path and then 200. With the key on, the page is crawled and
/// ends at 200; with it off, the 429 is reported as it came back.
#[tokio::test]
async fn auto_throttle_controls_whether_a_429_is_retried() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static HITS: AtomicU32 = AtomicU32::new(0);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| async move {
        let path = req.uri().path().to_string();
        if path == "/robots.txt" {
            return axum::response::Response::builder()
                .header("content-type", "text/plain")
                .body(axum::body::Body::from("User-agent: *\\n"))
                .unwrap();
        }
        if HITS.fetch_add(1, Ordering::SeqCst) == 0 {
            return axum::response::Response::builder()
                .status(429)
                .header("retry-after", "0")
                .body(axum::body::Body::from("slow down"))
                .unwrap();
        }
        axum::response::Response::builder()
            .header("content-type", "text/html")
            .body(axum::body::Body::from(format!(
                "{HEAD}<p>throttled then served</p></body></html>"
            )))
            .unwrap()
    });
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let base = format!("http://{addr}");

    let mut on = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 1,
        auto_throttle_enabled: true,
        rate_limit_retries: 2,
        ..SpiderConfig::default()
    };
    on.crawl_analysis = true;
    HITS.store(0, Ordering::SeqCst);
    let crawl = crawl::run(on, CrawlMode::Spider, None).await;
    let page = page_text(&crawl, "/").expect("the page was not crawled");
    assert_eq!(
        page.status_code, 200,
        "the 429 was not retried with autoThrottleEnabled on"
    );

    let mut off = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 1,
        auto_throttle_enabled: false,
        rate_limit_retries: 2,
        ..SpiderConfig::default()
    };
    off.crawl_analysis = true;
    HITS.store(0, Ordering::SeqCst);
    let crawl = crawl::run(off, CrawlMode::Spider, None).await;
    let page = page_text(&crawl, "/").expect("the page was not recorded");
    assert_eq!(
        page.status_code, 429,
        "the 429 was retried with autoThrottleEnabled off"
    );

    server.abort();
}

/// `autoThrottleEnabled` slows the whole host, not just the retry of the URL that was refused.
///
/// The root links two leaves. The first answers 429 with `Retry-After: 1` and is never retried
/// (`rateLimitRetries: 0`), so the only thing that can delay the second leaf is a per-host
/// backoff recorded from the 429. A single worker keeps the order deterministic.
#[tokio::test]
async fn a_429_backs_off_the_whole_host_not_only_the_retry() {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;
    static LEAF_HITS: AtomicU32 = AtomicU32::new(0);
    static FIRST_LEAF_AT: AtomicU32 = AtomicU32::new(0);
    static SECOND_LEAF_AT: AtomicU32 = AtomicU32::new(0);

    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    fn ms(t: Instant) -> u32 {
        t.duration_since(*ORIGIN.get_or_init(Instant::now))
            .as_millis() as u32
    }

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| async move {
        let path = req.uri().path().to_string();
        match path.as_str() {
            "/robots.txt" => axum::response::Response::builder()
                .header("content-type", "text/plain")
                .body(axum::body::Body::from("User-agent: *\\n"))
                .unwrap(),
            // The first leaf is refused once, and never retried.
            "/first" => {
                let n = LEAF_HITS.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    FIRST_LEAF_AT.store(ms(Instant::now()), Ordering::SeqCst);
                    return axum::response::Response::builder()
                        .status(429)
                        .header("retry-after", "1")
                        .body(axum::body::Body::from("slow down"))
                        .unwrap();
                }
                SECOND_LEAF_AT.store(ms(Instant::now()), Ordering::SeqCst);
                axum::response::Response::builder()
                    .header("content-type", "text/html")
                    .body(axum::body::Body::from(format!(
                        "{HEAD}<p>first</p></body></html>"
                    )))
                    .unwrap()
            }
            "/second" => {
                let n = LEAF_HITS.fetch_add(1, Ordering::SeqCst);
                if n == 1 {
                    SECOND_LEAF_AT.store(ms(Instant::now()), Ordering::SeqCst);
                }
                axum::response::Response::builder()
                    .header("content-type", "text/html")
                    .body(axum::body::Body::from(format!(
                        "{HEAD}<p>second</p></body></html>"
                    )))
                    .unwrap()
            }
            "/" => axum::response::Response::builder()
                .header("content-type", "text/html")
                .body(axum::body::Body::from(format!(
                    r#"{HEAD}<a href="/first">first</a><a href="/second">second</a></body></html>"#
                )))
                .unwrap(),
            _ => axum::response::Response::builder()
                .status(404)
                .body(axum::body::Body::from("no"))
                .unwrap(),
        }
    });
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let mut cfg = SpiderConfig {
        start_urls: vec![format!("http://{addr}/")],
        threads: 1,
        crawl_analysis: true,
        auto_throttle_enabled: true,
        rate_limit_retries: 0,
        ..SpiderConfig::default()
    };
    cfg.auto_throttle_enabled = true;
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;

    let first = page_text(&crawl, "/first").expect("the refused URL was not recorded");
    assert_eq!(
        first.status_code, 429,
        "the 429 should be recorded, not retried"
    );
    let refused_at = FIRST_LEAF_AT.load(Ordering::SeqCst);
    let served_at = SECOND_LEAF_AT.load(Ordering::SeqCst);
    assert!(
        served_at > refused_at + 700,
        "the second URL was fetched {} ms after the 429, so the host was not backed off",
        served_at.saturating_sub(refused_at)
    );

    server.abort();
}

/// A date-valued `Retry-After` backs the host off, through the real fetch path.
///
/// The unit tests cover `parse_retry_after` directly, so they pass even if the fetch path stops
/// calling it. This one goes over HTTP with an IMF-fixdate header and requires the second URL to
/// wait, which only happens when the header was parsed.
#[tokio::test]
async fn a_date_valued_retry_after_backs_off_the_host() {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;
    static REFUSED_AT: AtomicU32 = AtomicU32::new(0);
    static SERVED_AT: AtomicU32 = AtomicU32::new(0);
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    fn ms(t: Instant) -> u32 {
        t.duration_since(*ORIGIN.get_or_init(Instant::now))
            .as_millis() as u32
    }
    let _ = ORIGIN.get_or_init(Instant::now);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app =
        axum::Router::new().fallback(move |req: axum::extract::Request| async move {
            match req.uri().path() {
            "/robots.txt" => axum::response::Response::builder()
                .header("content-type", "text/plain")
                .body(axum::body::Body::from("User-agent: *\n"))
                .unwrap(),
            "/first" => {
                REFUSED_AT.store(ms(Instant::now()), Ordering::SeqCst);
                // Three seconds ahead: the header has second resolution, so the actual wait is
                // between two and three seconds.
                let at = (chrono::Utc::now() + chrono::Duration::seconds(3))
                    .format("%a, %d %b %Y %H:%M:%S GMT")
                    .to_string();
                axum::response::Response::builder()
                    .status(429)
                    .header("retry-after", at)
                    .body(axum::body::Body::from("slow down"))
                    .unwrap()
            }
            "/second" => {
                SERVED_AT.store(ms(Instant::now()), Ordering::SeqCst);
                axum::response::Response::builder()
                    .header("content-type", "text/html")
                    .body(axum::body::Body::from(format!("{HEAD}<p>second</p></body></html>")))
                    .unwrap()
            }
            "/" => axum::response::Response::builder()
                .header("content-type", "text/html")
                .body(axum::body::Body::from(format!(
                    r#"{HEAD}<a href="/first">first</a><a href="/second">second</a></body></html>"#
                )))
                .unwrap(),
            _ => axum::response::Response::builder()
                .status(404)
                .body(axum::body::Body::from("no"))
                .unwrap(),
        }
        });
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let cfg = SpiderConfig {
        start_urls: vec![format!("http://{addr}/")],
        threads: 1,
        crawl_analysis: true,
        auto_throttle_enabled: true,
        rate_limit_retries: 0,
        ..SpiderConfig::default()
    };
    let _ = crawl::run(cfg, CrawlMode::Spider, None).await;

    let refused = REFUSED_AT.load(Ordering::SeqCst);
    let served = SERVED_AT.load(Ordering::SeqCst);
    assert!(
        served > refused + 1900,
        "the second URL was fetched {} ms after the 429: the date-valued Retry-After was ignored (a 3s date means ~2-3s of wait)",
        served.saturating_sub(refused)
    );

    server.abort();
}

/// `extractPDFLinks` makes a PDF's own hyperlinks crawlable; without it they are ignored.
#[tokio::test]
async fn a_pdf_link_is_crawled_only_when_the_key_is_on() {
    let host = std::sync::Arc::new(std::sync::Mutex::new(String::new()));

    // The PDF's /URI has to point at this fixture, whose address is only known after binding,
    // so the body is built per request from the bound origin.
    let pdf_for = |origin: &str| {
        let link = format!(
            "<< /Type /Annot /Subtype /Link /Contents (the target) /A << /S /URI \
             /URI ({origin}/from-pdf.html) >> /Rect [0 0 10 10] >>"
        );
        let objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>".to_vec(),
            link.into_bytes(),
        ];
        let mut body = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::new();
        for (n, o) in objs.iter().enumerate() {
            offs.push(body.len());
            body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
            body.extend_from_slice(o);
            body.extend_from_slice(b"\nendobj\n");
        }
        let xref = body.len();
        body.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes(),
        );
        for o in offs {
            body.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        body.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        body
    };

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let origin = format!("http://{addr}");
    *host.lock().unwrap() = origin.clone();
    let pdf = pdf_for(&origin);
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        let pdf = pdf.clone();
        async move {
            match req.uri().path() {
                "/doc.pdf" => axum::response::Response::builder()
                    .header("content-type", "application/pdf")
                    .body(axum::body::Body::from(pdf))
                    .unwrap(),
                "/from-pdf.html" => axum::response::Response::builder()
                    .header("content-type", "text/html")
                    .body(axum::body::Body::from(format!(
                        "{HEAD}<p>reached from the pdf</p></body></html>"
                    )))
                    .unwrap(),
                _ => axum::response::Response::builder()
                    .header("content-type", "text/html")
                    .body(axum::body::Body::from(format!(
                        r#"{HEAD}<a href="/doc.pdf">the pdf</a></body></html>"#
                    )))
                    .unwrap(),
            }
        }
    });
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let run = |cfg_fn: fn(&mut SpiderConfig)| {
        let origin = origin.clone();
        async move {
            let mut cfg = SpiderConfig {
                start_urls: vec![format!("{origin}/")],
                threads: 1,
                crawl_analysis: true,
                ..SpiderConfig::default()
            };
            cfg_fn(&mut cfg);
            crawl::run(cfg, CrawlMode::Spider, None).await
        }
    };

    let on = run(|c| {
        c.extract_pdf_links = true;
        c.extract_pdf_link_text = true;
    })
    .await;
    assert!(
        page_text(&on, "/from-pdf.html").is_some(),
        "the PDF's link was not crawled: {:?}",
        on.pages.iter().map(|p| &p.address).collect::<Vec<_>>()
    );

    let off = run(|c| c.extract_pdf_links = false).await;
    assert!(
        page_text(&off, "/from-pdf.html").is_none(),
        "the PDF's link was crawled with extractPDFLinks off"
    );

    server.abort();
}

/// `storeUncrawlableLinks` decides whether links search engines do not follow are stored.
///
/// "Stores URLs found where search engines do not follow links: href on elements other than a,
/// area, link and base, onclick navigation, Angular routerLink, and URLs inside javascript:
/// hrefs. The Links filter Pages With Uncrawlable Internal Outlinks needs it."
#[tokio::test]
async fn store_uncrawlable_links_decides_whether_uncrawlable_links_are_stored() {
    let site: Site = vec![(
        "/",
        "text/html",
        format!("{HEAD}<div onclick=\"location.href='/next'\">go</div></body></html>").into_bytes(),
    )];
    let uncrawlable = |c: &Crawl| {
        c.links
            .iter()
            .filter(|l| l.link_type == "Uncrawlable")
            .count()
    };
    let (on, base) = crawl_with(site.clone(), |c| c.store_uncrawlable_links = true).await;
    let (off, _) = crawl_with(site, |c| c.store_uncrawlable_links = false).await;
    assert!(
        uncrawlable(&on) >= 1,
        "with storeUncrawlableLinks on, the onclick target must be a stored link: {:?}",
        on.links
            .iter()
            .map(|l| (&l.to, &l.link_type))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        uncrawlable(&off),
        0,
        "with storeUncrawlableLinks off, nothing search engines skip may be stored (site {base})"
    );
}

/// `crawlMobileAltLinks` decides whether the mobile annotation is collected.
#[test]
fn crawl_mobile_alternate_decides_whether_the_mobile_annotation_is_recorded() {
    let html = "<html><head><link rel=\"alternate\" media=\"screen and (max-width: 640px)\" \
                href=\"/mobile\"></head><body>hi</body></html>";
    let base = url::Url::parse("http://example.com/").unwrap();
    let on = sfcore::extract::parse(
        html,
        &base,
        &SpiderConfig {
            crawl_mobile_alternate: true,
            ..SpiderConfig::default()
        },
    );
    let off = sfcore::extract::parse(
        html,
        &base,
        &SpiderConfig {
            crawl_mobile_alternate: false,
            ..SpiderConfig::default()
        },
    );
    assert_eq!(
        on.mobile_alternate,
        vec!["/mobile".to_string()],
        "with crawlMobileAltLinks on the annotation is recorded"
    );
    assert!(
        off.mobile_alternate.is_empty(),
        "with crawlMobileAltLinks off the annotation is dropped"
    );
}

/// `extractImgSrcSet` decides whether every srcset candidate becomes an image link.
///
/// "When false, only crawlerMode RENDER reads any, and only those Chrome loads."
#[test]
fn extract_img_srcset_decides_whether_srcset_candidates_are_image_links() {
    let html = "<html><body><img src=\"/a.png\" srcset=\"/b.png 2x, /c.png 3x\" alt=\"x\">\
                </body></html>";
    let base = url::Url::parse("http://example.com/").unwrap();
    let candidates = |cfg: &SpiderConfig| {
        sfcore::extract::parse(html, &base, cfg)
            .images
            .iter()
            .filter(|i| i.from_srcset)
            .count()
    };
    let cfg = |on: bool, mode| SpiderConfig {
        extract_img_srcset: on,
        crawler_mode: mode,
        ..SpiderConfig::default()
    };
    assert_eq!(
        candidates(&cfg(false, sfcore::config::CrawlerMode::Standard)),
        0,
        "with extractImgSrcSet off and STANDARD mode, srcset is not read"
    );
    assert_eq!(
        candidates(&cfg(true, sfcore::config::CrawlerMode::Standard)),
        2,
        "with extractImgSrcSet on, both candidates are image links"
    );
    assert_eq!(
        candidates(&cfg(false, sfcore::config::CrawlerMode::Render)),
        2,
        "RENDER reads srcset regardless: that markup is what Chrome loaded"
    );
}

/// `crawlInvalidLinks` decides whether a misspelt scheme is kept; a known scheme goes either way.
#[test]
fn crawl_invalid_links_decides_whether_a_misspelt_scheme_is_kept() {
    let html = "<html><body>\
        <a href=\"hppt://example.com/page\">bad scheme</a>\
        <a href=\"tel:+441234\">call</a>\
        <a href=\"mailto:a@b.c\">mail</a>\
        <a href=\"/ok\">fine</a>\
        </body></html>";
    let base = url::Url::parse("http://example.com/").unwrap();
    let targets = |cfg: &SpiderConfig| {
        sfcore::extract::parse(html, &base, cfg)
            .links
            .iter()
            .map(|l| l.to.clone())
            .collect::<Vec<_>>()
    };
    let off = targets(&SpiderConfig {
        crawl_invalid_links: false,
        ..SpiderConfig::default()
    });
    assert!(
        !off.iter().any(|t| t.starts_with("hppt:")),
        "with crawlInvalidLinks off the invalid link is dropped: {off:?}"
    );
    let on = targets(&SpiderConfig {
        crawl_invalid_links: true,
        ..SpiderConfig::default()
    });
    assert!(
        on.iter().any(|t| t.starts_with("hppt://example.com/page")),
        "with crawlInvalidLinks on the invalid link is kept as written: {on:?}"
    );
    for list in [&off, &on] {
        assert!(
            !list
                .iter()
                .any(|t| t.starts_with("tel:") || t.starts_with("mailto:")),
            "a known non-HTTP scheme is dropped either way: {list:?}"
        );
        assert!(
            list.iter().any(|t| t == "http://example.com/ok"),
            "a valid link survives: {list:?}"
        );
    }
}

/// A profile file saved by the original sets the settings in its `crawlConfig` section.
#[test]
fn a_profile_file_from_the_original_sets_its_crawl_section() {
    // The shape of `SpiderConfigPersistableState`: the crawl settings sit under `crawlConfig`,
    // the scope widening under `internalUrlConfig`.
    let file = serde_json::json!({
        "configVersion": "25.2.0",
        "crawlConfig": {"crawlerMode": "RENDER", "extractH1": false, "threads": 3},
        "internalUrlConfig": {"searchAllSubdomains": true}
    });
    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file("profile.json", &file).unwrap();
    assert_eq!(cfg.crawler_mode, sfcore::config::CrawlerMode::Render);
    assert!(!cfg.extract_h1, "extractH1 from the profile must apply");
    assert_eq!(cfg.threads, 3, "threads from the profile must apply");
    assert!(
        cfg.crawl_all_subdomains,
        "internalUrlConfig.searchAllSubdomains must widen the scope"
    );
}

/// A file that is not a crawl config is refused with the original's message.
#[test]
fn a_file_that_is_not_a_crawl_config_is_refused_with_the_distributed_message() {
    let expected = sfcore::spec::cli_options()
        .iter()
        .find(|o| o.key == "cli.error.invalid_config")
        .map(|o| o.text.replace("{0}", "notes.json"))
        .expect("cli.error.invalid_config in the spec");
    let mut cfg = SpiderConfig::default();
    let err = cfg
        .merge_config_file("notes.json", &serde_json::json!({"hello": 1}))
        .unwrap_err();
    assert_eq!(
        err, expected,
        "the refusal must use the distribution's text"
    );
    assert_eq!(
        cfg.threads,
        SpiderConfig::default().threads,
        "a refused file must not change the configuration"
    );
}

/// The port's own flat form still loads, so `--config` remains usable for its output.
#[test]
fn the_flat_form_still_loads() {
    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file("flat.json", &serde_json::json!({"crawlerMode": "AJAX"}))
        .unwrap();
    assert_eq!(cfg.crawler_mode, sfcore::config::CrawlerMode::Ajax);
}

/// `storeHreflang` is "The Hreflang tab needs it": there is no separate extract switch in the
/// distribution's configuration, and inventing one left the documented key gating only link rows.
#[tokio::test]
async fn store_hreflang_decides_whether_the_hreflang_annotations_are_kept() {
    let site: Site = vec![(
        "/",
        "text/html",
        format!(
            "{HEAD}<link rel=\"alternate\" hreflang=\"de\" href=\"/de\"></head><body>hi</body></html>"
        )
        .into_bytes(),
    )];
    let hreflang = |c: &Crawl| {
        c.pages
            .iter()
            .find(|p| p.address.ends_with('/'))
            .map(|p| p.hreflang.len())
            .unwrap_or(0)
    };
    let (on, _) = crawl_with(site.clone(), |c| c.store_hreflang = true).await;
    let (off, _) = crawl_with(site, |c| c.store_hreflang = false).await;
    assert!(
        hreflang(&on) >= 1,
        "with storeHreflang on the annotation is kept"
    );
    assert_eq!(
        hreflang(&off),
        0,
        "with storeHreflang off the Hreflang tab has nothing to show"
    );
}

/// "Unique Inlinks % of Total" is this URL's share of the crawl's unique inlinks.
///
/// The share, not the page's own unique/total row ratio: `/target` is linked from three pages
/// but four times, so a row ratio would say 75% where the column means 50% (3 of the 6 unique
/// inlinks in the crawl).
#[tokio::test]
async fn unique_inlink_percent_is_the_share_of_the_crawl_total() {
    let page = |links: &str| format!("{HEAD}{links}</body></html>").into_bytes();
    let site: Site = vec![
        (
            "/",
            "text/html",
            page("<a href=\"/a\">a</a><a href=\"/b\">b</a><a href=\"/c\">c</a>"),
        ),
        (
            "/a",
            "text/html",
            page("<a href=\"/target\">1</a><a href=\"/target\">2</a>"),
        ),
        ("/b", "text/html", page("<a href=\"/target\">t</a>")),
        ("/c", "text/html", page("<a href=\"/target\">t</a>")),
        (
            "/target",
            "text/html",
            page("<p>target page with some words in it</p>"),
        ),
    ];
    let (crawl, _) = crawl_with(site, |_| {}).await;
    let target = crawl
        .pages
        .iter()
        .find(|p| p.address.ends_with("/target"))
        .expect("target crawled");
    assert_eq!(target.unique_inlinks, 3, "three distinct sources");
    let rows = crawl
        .links
        .iter()
        .filter(|l| l.to.ends_with("/target"))
        .count();
    assert_eq!(rows, 4, "four link rows point at the target");
    let total: u32 = crawl
        .pages
        .iter()
        .filter(|p| p.is_internal && p.kind == sfcore::model::ContentKind::Html)
        .map(|p| p.unique_inlinks)
        .sum();
    assert_eq!(total, 6, "a, b and c carry one each, the target three");
    assert!(
        (target.inlink_pct - 50.0).abs() < 0.01,
        "3 of 6 is 50%, got {}",
        target.inlink_pct
    );
}

/// Real distribution profile keys and sections all land in `SpiderConfig`, and `merge_json`
/// accepts every legacy alias without failing with `duplicate field`.
#[test]
fn distribution_config_keys_sections_and_aliases_all_land() {
    let profile = serde_json::json!({
        "configVersion": 1,
        "crawlConfig": {
            "maxThreads": 12,
            "max5xxRetries": 4,
            "maxRedirects": 7,
            "maxURLLength": 2048,
            "maxPageSizeBytes": 1234567,
            "maxLinks": 42,
            "perDepthCrawlLimit": 55,
            "crawlAmpHtmlLinks": false,
            "storeAmpHtmlLinks": false,
            "respectCanonical": true,
            "respectHsts": true,
            "respectSelfRefMetaRefresh": true,
            "extractPageTitles": false,
            "extractXRobots": false,
            "calculateReadability": true,
            "inspectAccessibility": true,
            "storeOriginalHtml": true,
            "isGreenWebHost": true
        },
        "performanceConfig": {
            "urlRequestsPerSecond": 3.5,
            "autoThrottleEnabled": true,
            "rateLimitRetries": 5
        },
        "duplicateConfig": {
            "nearDuplicateChecking": true,
            "nearDuplicateThreshold": 85,
            "onlyIndexableForDuplicates": false
        },
        "crawlAnalysisConfig": {
            "autoAnalyse": true
        },
        "internalUrlConfig": {
            "searchAllSubdomains": true,
            "crawlOutsideStartFolder": true,
            "rawInternalString": "https://example\\.com/blog/.*\nhttps://example\\.com/docs/.*"
        },
        "spiderStructuredDataConfig": {
            "extractJsonLd": false,
            "extractMicrodata": false,
            "extractRdfa": false
        },
        "userAgentConfig": {
            "userAgent": "CustomBot/1.0"
        },
        "excludeManager": {
            "rawExcludeListString": ".*\\.pdf$\n.*/admin/.*"
        },
        "customHttpHeadersConfig": {
            "httpHeaders": [{"name": "X-Test", "value": "42"}]
        },
        "issueOverridesConfig": {
            "overrides": {
                "TITLE_MISSING": {
                    "disabled": true,
                    "typeOverride": "OPPORTUNITY",
                    "priorityOverride": "LOW"
                }
            }
        },
        "filterWatermarkConfig": {
            "uriMaxCharacters": 95,
            "lowContentWordCount": 350,
            "highCrawlDepth": 6,
            "highInternalOutlinks": 80,
            "highExternalOutlinks": 25
        },
        "linksFilterConfig": {
            "nonDescriptiveAnchorText": ["tap here"]
        },
        "urlRewritingConfig": {
            "convertToHttps": true,
            "wwwMode": "REMOVE",
            "trailingSlashMode": "REMOVE",
            "convertToLowercase": true,
            "percentEncodingMode": "UPPER",
            "removeParameters": ["utm_source"],
            "removeAllParameters": false,
            "regexRules": [{"regex": "/old/", "replace": "/new/"}]
        }
    });

    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file("profile.seospiderconfig", &profile)
        .expect("real profile loads");

    assert_eq!(cfg.threads, 12);
    assert_eq!(cfg.five_xx_response_retries, 4);
    assert_eq!(cfg.max_redirects_to_follow, 7);
    assert_eq!(cfg.max_url_length, 2048);
    assert_eq!(cfg.max_page_size_bytes, 1_234_567);
    assert_eq!(cfg.max_links_per_url, 42);
    assert_eq!(cfg.crawl_per_depth_limit, 55);
    assert!(!cfg.crawl_amp);
    assert!(!cfg.store_amp);
    assert!(cfg.respect_canonicals);
    assert!(cfg.respect_hsts_policy);
    assert!(cfg.respect_self_referencing_meta_refresh);
    assert!(!cfg.extract_page_title);
    assert!(!cfg.extract_x_robots_tag);
    assert!(cfg.extract_readability);
    assert!(cfg.extract_accessibility);
    assert!(cfg.store_html);
    assert!(cfg.green_web_host);
    assert!((cfg.urls_per_second - 3.5).abs() < 1e-6);
    assert!(cfg.auto_throttle_enabled);
    assert_eq!(cfg.rate_limit_retries, 5);
    assert!(cfg.enable_near_duplicates);
    assert_eq!(cfg.near_duplicate_threshold, 85);
    assert!(!cfg.only_check_indexable_for_duplicates);
    assert!(cfg.crawl_analysis);
    assert!(cfg.crawl_all_subdomains);
    assert!(cfg.crawl_outside_start_folder);
    assert_eq!(cfg.include_urls.len(), 2);
    assert!(!cfg.extract_json_ld && !cfg.extract_microdata && !cfg.extract_rdfa);
    assert_eq!(cfg.user_agent, "CustomBot/1.0");
    assert_eq!(cfg.exclude_urls, vec![".*\\.pdf$", ".*/admin/.*"]);
    assert_eq!(
        cfg.custom_http_headers,
        vec![("X-Test".to_string(), "42".to_string())]
    );
    assert!(cfg.issue_disabled("TITLE_MISSING"));
    assert_eq!(cfg.issue_severity("TITLE_MISSING", "ISSUE"), "OPPORTUNITY");
    assert_eq!(cfg.issue_priority("TITLE_MISSING", "HIGH"), "LOW");
    assert_eq!(cfg.max_url_length_chars, 95);
    assert_eq!(cfg.low_content_word_count, 350);
    assert_eq!(cfg.high_crawl_depth, 6);
    assert_eq!(cfg.high_internal_outlinks, 80);
    assert_eq!(cfg.high_external_outlinks, 25);
    assert_eq!(cfg.non_descriptive_anchor_text, vec!["tap here"]);
    assert!(cfg.url_rewriting.convert_to_https);
    assert_eq!(cfg.url_rewriting.remove_parameters, vec!["utm_source"]);
    assert_eq!(cfg.url_rewriting.regex_rules.len(), 1);

    // Every legacy alias must merge cleanly without colliding with the canonical key.
    let mut legacy = SpiderConfig::default();
    legacy
        .merge_json(&serde_json::json!({
            "threads": 9,
            "urlsPerSecond": 2.25,
            "fiveXxResponseRetries": 3,
            "maxRedirectsToFollow": 4,
            "maxUrlLength": 900,
            "maxPageSizeKb": 2500,
            "maxLinksPerUrl": 17,
            "crawlPerDepthLimit": 33,
            "crawlAmp": false,
            "storeAmp": false,
            "respectCanonicals": true,
            "respectHstsPolicy": true,
            "respectSelfReferencingMetaRefresh": true,
            "extractPageTitle": false,
            "extractXRobotsTag": false,
            "extractReadability": true,
            "extractAccessibility": true,
            "storeHtml": true,
            "greenWebHost": true,
            "enableNearDuplicates": true,
            "onlyCheckIndexableForDuplicates": false,
            "crawlAllSubdomains": true,
            "maxUrlLengthChars": 88,
            "urlRewritingRules": ["/foo/=>/bar/"],
            "issueOverrides": {
                "H1_MISSING": {"enabled": false, "type": "WARNING", "priority": "LOW"}
            }
        }))
        .expect("legacy aliases merge without duplicate-field errors");
    assert_eq!(legacy.threads, 9);
    assert!((legacy.urls_per_second - 2.25).abs() < 1e-6);
    assert_eq!(legacy.max_page_size_bytes, 2_500_000);
    assert_eq!(legacy.max_links_per_url, 17);
    assert!(legacy.green_web_host);
    assert!(legacy.crawl_all_subdomains);
    assert_eq!(legacy.max_url_length_chars, 88);
    assert_eq!(legacy.url_rewriting.regex_rules.len(), 1);
    assert_eq!(legacy.url_rewriting.regex_rules[0].replace, "/bar/");
    assert!(legacy.issue_disabled("H1_MISSING"));
    assert_eq!(legacy.issue_severity("H1_MISSING", "ISSUE"), "WARNING");
    assert_eq!(legacy.issue_priority("H1_MISSING", "HIGH"), "LOW");

    // Category views must include the renamed distribution keys, not stale old names.
    let rendering = sfcore::config::category_keys("rendering");
    assert!(rendering.iter().any(|k| k == "allowRenderScreenShots"));
    assert!(rendering.iter().any(|k| k == "storeChromeConsoleLog"));
    let extraction = sfcore::config::category_keys("extraction");
    assert!(extraction.iter().any(|k| k == "storePDF"));
    assert!(extraction.iter().any(|k| k == "storeOriginalHtml"));
    let limits = sfcore::config::category_keys("limits");
    assert!(limits.iter().any(|k| k == "maxLinks"));
    assert!(limits.iter().any(|k| k == "maxThreads"));
    assert!(limits.iter().any(|k| k == "urlRequestsPerSecond"));
}

/// `maxLinks` caps the number of links stored and crawled from any single page.
#[tokio::test]
async fn max_links_caps_links_stored_and_crawled_per_page() {
    let mut anchors = String::new();
    let mut site: Site = Vec::new();
    for i in 1..=8 {
        anchors.push_str(&format!("<a href=\"/p{i}\">Page {i}</a>"));
        site.push((
            match i {
                1 => "/p1",
                2 => "/p2",
                3 => "/p3",
                4 => "/p4",
                5 => "/p5",
                6 => "/p6",
                7 => "/p7",
                _ => "/p8",
            },
            "text/html",
            format!("{HEAD}<p>Page {i}</p></body></html>").into_bytes(),
        ));
    }
    site.insert(
        0,
        (
            "/",
            "text/html",
            format!("{HEAD}{anchors}</body></html>").into_bytes(),
        ),
    );

    let (capped, _) = crawl_with(site.clone(), |c| c.max_links_per_url = 3).await;
    let (uncapped, _) = crawl_with(site, |c| c.max_links_per_url = 10_000).await;

    assert_eq!(
        capped.links.len(),
        3,
        "maxLinks=3 must store at most 3 links, got {}",
        capped.links.len()
    );
    assert_eq!(
        capped.pages.len(),
        4,
        "root + 3 linked pages, got {}",
        capped.pages.len()
    );
    assert_eq!(uncapped.links.len(), 8);
    assert_eq!(uncapped.pages.len(), 9);
}

/// `searchAllSubdomains` treats sibling subdomains as internal (both for link classification and
/// for crawling even when external links are off).
#[tokio::test]
async fn search_all_subdomains_crawls_and_marks_subdomains_internal() {
    // Local HTTP proxy answering for two subdomains without touching external DNS.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(|req: axum::extract::Request| async move {
        let host = req
            .headers()
            .get("host")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let path = req.uri().path().to_string();
        let body = if host.starts_with("www.site.test") && path == "/" {
            format!("{HEAD}<a href=\"http://blog.site.test/post\">Blog post</a></body></html>")
        } else if host.starts_with("blog.site.test") && path == "/post" {
            format!("{HEAD}<p>Subdomain article content here.</p></body></html>")
        } else {
            return axum::response::Response::builder()
                .status(404)
                .body(axum::body::Body::from("not found"))
                .unwrap();
        };
        axum::response::Response::builder()
            .header("content-type", "text/html")
            .body(axum::body::Body::from(body))
            .unwrap()
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let proxy = format!("http://{addr}");
    let run = |all_subdomains: bool| {
        let proxy = proxy.clone();
        async move {
            let cfg = SpiderConfig {
                start_urls: vec!["http://www.site.test/".into()],
                proxy,
                crawl_all_subdomains: all_subdomains,
                crawl_external_links: false,
                robots_txt_mode: sfcore::config::RobotsTxtMode::Ignore,
                threads: 2,
                ..SpiderConfig::default()
            };
            crawl::run(cfg, CrawlMode::Spider, None).await
        }
    };

    let off = run(false).await;
    let on = run(true).await;

    assert!(
        !off.pages
            .iter()
            .any(|p| p.address == "http://blog.site.test/post"),
        "with searchAllSubdomains off and crawlExternalLinks off, subdomain must not be crawled"
    );
    let sub_page = on
        .pages
        .iter()
        .find(|p| p.address == "http://blog.site.test/post")
        .expect("with searchAllSubdomains on, subdomain must be crawled even with crawlExternalLinks off");
    assert!(
        sub_page.is_internal,
        "subdomain page must be marked internal"
    );
    let sub_link = on
        .links
        .iter()
        .find(|l| l.to == "http://blog.site.test/post")
        .expect("subdomain link recorded");
    assert!(
        sub_link.is_internal,
        "subdomain link must be recorded as internal"
    );
}

/// `urlRewritingConfig` rewrites discovered URLs before requesting them, in the documented order.
#[tokio::test]
async fn url_rewriting_transforms_urls_before_crawl() {
    use sfcore::config::{AddRemoveMode, PercentEncodingMode, UrlRegexRule, UrlRewritingConfig};

    // Pure ordering check across all 7 steps.
    let rw = UrlRewritingConfig {
        convert_to_https: true,
        www_mode: AddRemoveMode::Add,
        trailing_slash_mode: AddRemoveMode::Remove,
        convert_to_lowercase: true,
        percent_encoding_mode: PercentEncodingMode::Upper,
        remove_parameters: vec!["utm_source".into(), "sid".into()],
        remove_all_parameters: false,
        regex_rules: vec![UrlRegexRule {
            regex: "/old/".into(),
            replace: "/new/".into(),
        }],
    };
    let got = sfcore::urls::rewrite(
        "http://example.com/OLD/Item%2f%2a;sid=99/?UTM_SOURCE=x&keep=1",
        &rw,
    );
    assert_eq!(got, "https://www.example.com/new/item%2F%2A?keep=1");

    // Default `UrlRewritingConfig` has `percentEncodingMode = UPPER`, so it is active
    // even when every other rewriting step is left at its default (matching
    // `SpiderURLReWritingConfig.java` line 156).
    let default_rw = UrlRewritingConfig::default();
    assert!(default_rw.is_active());
    assert_eq!(
        sfcore::urls::rewrite("http://example.com/item/%2f%2a?q=%3a", &default_rw),
        "http://example.com/item/%2F%2A?q=%3A"
    );
    let inactive_rw = UrlRewritingConfig {
        percent_encoding_mode: PercentEncodingMode::None,
        ..UrlRewritingConfig::default()
    };
    assert!(!inactive_rw.is_active());
    assert_eq!(
        sfcore::urls::rewrite("http://example.com/item/%2f%2a?q=%3a", &inactive_rw),
        "http://example.com/item/%2f%2a?q=%3a"
    );

    // `percentEncodingMode = NONE` leaves lowercase percent-escapes untouched.
    let keep_pct = UrlRewritingConfig {
        convert_to_lowercase: true,
        percent_encoding_mode: PercentEncodingMode::None,
        ..UrlRewritingConfig::default()
    };
    assert_eq!(
        sfcore::urls::rewrite("http://example.com/Item%2fA", &keep_pct),
        "http://example.com/item%2fa"
    );

    // End-to-end crawl: links with uppercase, tracking params, and `/old/` must be requested
    // solely under their rewritten URLs.
    let site: Site = vec![
        (
            "/",
            "text/html",
            format!("{HEAD}<a href=\"/OLD/Page?utm_source=ads&id=7\">Rewritten</a></body></html>")
                .into_bytes(),
        ),
        (
            "/new/page",
            "text/html",
            format!("{HEAD}<p>Landed on rewritten target.</p></body></html>").into_bytes(),
        ),
    ];
    let (crawl, _) = crawl_with(site, |c| {
        c.url_rewriting.convert_to_lowercase = true;
        c.url_rewriting.remove_parameters = vec!["utm_source".into()];
        c.url_rewriting.regex_rules = vec![UrlRegexRule {
            regex: "/old/".into(),
            replace: "/new/".into(),
        }];
    })
    .await;

    assert!(
        crawl
            .pages
            .iter()
            .any(|p| p.address.ends_with("/new/page?id=7")),
        "expected rewritten URL /new/page?id=7 in crawl, got {:?}",
        crawl.pages.iter().map(|p| &p.address).collect::<Vec<_>>()
    );
    assert!(
        !crawl
            .pages
            .iter()
            .any(|p| p.address.contains("utm_source") || p.address.contains("/OLD/")),
        "unrewritten URL must never be crawled"
    );

    // End-to-end crawl with completely default `UrlRewritingConfig`: lowercase percent-escapes
    // must still be uppercased because `percentEncodingMode` defaults to `UPPER`.
    let pct_site: Site = vec![
        (
            "/",
            "text/html",
            format!("{HEAD}<a href=\"/item/%2f%2a\">Escaped</a></body></html>").into_bytes(),
        ),
        (
            "/item/%2F%2A",
            "text/html",
            format!("{HEAD}<p>Uppercased escape target.</p></body></html>").into_bytes(),
        ),
    ];
    let (pct_crawl, _) = crawl_with(pct_site, |_| {}).await;
    assert!(
        pct_crawl
            .pages
            .iter()
            .any(|p| p.address.ends_with("/item/%2F%2A")),
        "default config must rewrite /item/%2f%2a to /item/%2F%2A, got {:?}",
        pct_crawl
            .pages
            .iter()
            .map(|p| &p.address)
            .collect::<Vec<_>>()
    );
    assert!(
        !pct_crawl
            .pages
            .iter()
            .any(|p| p.address.contains("%2f") || p.address.contains("%2a")),
        "lowercase percent-escapes must not survive default URL rewriting"
    );
}

/// `issueOverrides` suppresses disabled issues and replaces type/priority in reports, brief and
/// dashboard while keeping the underlying URLs in their tab filters.
#[tokio::test]
async fn issue_overrides_control_reports_and_brief_without_hiding_tab_rows() {
    let dir = sfcore::tempdir::TempDir::new("issue-overrides");
    let site: Site = vec![(
        "/",
        "text/html",
        b"<!doctype html><html><head></head><body><h1>No title here</h1></body></html>".to_vec(),
    )];
    let (crawl, _) = crawl_with(site, |_| {}).await;
    assert!(
        crawl.issue_counts().contains_key("TITLE_MISSING"),
        "fixture must trigger TITLE_MISSING"
    );

    let label = sfcore::spec::filter_label("TITLE_MISSING");
    let baseline = sfcore::reports::generate(
        &crawl,
        &SpiderConfig::default(),
        "issues_overview",
        sfcore::exports::OutFormat::Csv,
        dir.path(),
    )
    .expect("generate baseline issues overview");
    let baseline_csv = std::fs::read_to_string(&baseline).unwrap();
    let is_title_missing = |l: &str| {
        (l.starts_with(&label) || l.starts_with(&format!("\"{label}\"")))
            && l.ends_with(",page_titles")
    };
    let baseline_line = baseline_csv
        .lines()
        .find(|l| is_title_missing(l))
        .expect("baseline report must contain TITLE_MISSING row");
    assert!(
        baseline_line.contains("ISSUE") && baseline_line.contains("HIGH"),
        "baseline row should have built-in ISSUE/HIGH: {baseline_line}"
    );

    // 1. Disabling TITLE_MISSING hides it from Issues Overview and brief, but NOT from Page Titles: Missing.
    let mut disabled_cfg = SpiderConfig::default();
    disabled_cfg.issue_overrides.insert(
        "TITLE_MISSING".into(),
        sfcore::config::IssueOverride {
            disabled: true,
            type_override: None,
            priority_override: None,
        },
    );
    let report = sfcore::reports::generate(
        &crawl,
        &disabled_cfg,
        "issues_overview",
        sfcore::exports::OutFormat::Csv,
        dir.path(),
    )
    .expect("generate issues overview");
    let csv = std::fs::read_to_string(&report).unwrap();
    assert!(
        !csv.lines().any(is_title_missing),
        "disabled issue must be omitted from Issues Overview:\n{csv}"
    );
    let brief_label = sfcore::spec::issue_label("TITLE_MISSING", Some(&disabled_cfg));
    let has_brief_title_missing = |b: &sfcore::brief::Brief| {
        b.json["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["tab"] == "page_titles" && i["name"] == brief_label)
    };
    let brief_baseline = sfcore::brief::build(&crawl, &SpiderConfig::default());
    assert!(
        has_brief_title_missing(&brief_baseline),
        "baseline brief must list page_titles / {brief_label}"
    );
    let brief = sfcore::brief::build(&crawl, &disabled_cfg);
    assert!(
        !has_brief_title_missing(&brief),
        "disabled issue must be omitted from brief"
    );
    let (_, _, tab_rows) =
        sfcore::exports::tab_rows(&crawl, &disabled_cfg, "page_titles", "Missing")
            .expect("tab rows");
    assert_eq!(
        tab_rows.len(),
        1,
        "disabled issue must keep its URLs in the tab filter"
    );

    // 2. Overriding type and priority updates Issues Overview and brief.
    let mut relabel_cfg = SpiderConfig::default();
    relabel_cfg.issue_overrides.insert(
        "TITLE_MISSING".into(),
        sfcore::config::IssueOverride {
            disabled: false,
            type_override: Some("OPPORTUNITY".into()),
            priority_override: Some("LOW".into()),
        },
    );
    let report2 = sfcore::reports::generate(
        &crawl,
        &relabel_cfg,
        "issues_overview",
        sfcore::exports::OutFormat::Csv,
        dir.path(),
    )
    .expect("generate relabelled issues overview");
    let csv2 = std::fs::read_to_string(&report2).unwrap();
    let line = csv2
        .lines()
        .find(|l| is_title_missing(l))
        .expect("TITLE_MISSING present when not disabled");
    assert!(
        line.contains("OPPORTUNITY") && line.contains("LOW"),
        "override type/priority not reflected in report row: {line}"
    );
}

#[test]
fn spider_config_defaults_match_distribution_constructors() {
    use sfcore::config::{
        AddRemoveMode, CookieStorage, CrawlerMode, PercentEncodingMode, RenderWaitMode,
        RobotsTxtMode,
    };

    // Exhaustive constructor-default parity table against Screaming Frog SEO Spider 25.2.0
    // (`SpiderCrawlConfig`, `SpiderInternalURLConfig`, `SpiderPerformanceConfig`,
    // `SpiderFilterWatermarkConfig`, `DuplicateConfig`, `SpiderStructuredDataConfig`,
    // `ContentConfig`, `SpiderRenderWindowConfig` / `RenderWindowSize.GOOGLEBOT_MOBILE`,
    // `CrawlAnalysisConfig`, `SpiderURLReWritingConfig`).
    let d = SpiderConfig::default();

    // --- SpiderCrawlConfig (crawl / store pairs) ---
    assert_eq!(d.crawler_mode, CrawlerMode::Standard);
    assert!(d.crawl_images);
    assert!(d.store_images);
    assert!(!d.crawl_media);
    assert!(!d.store_media);
    assert!(d.crawl_css);
    assert!(d.store_css);
    assert!(d.crawl_javascript);
    assert!(d.store_javascript);
    assert!(d.crawl_swf);
    assert!(d.store_swf);
    assert!(d.crawl_internal_links);
    assert!(d.store_internal_links);
    assert!(d.crawl_external_links);
    assert!(d.store_external_links);
    assert!(!d.follow_internal_no_follow);
    assert!(!d.follow_external_no_follow);
    assert!(d.crawl_canonicals);
    assert!(d.store_canonicals);
    assert!(!d.crawl_hreflang);
    assert!(d.store_hreflang);
    assert!(!d.crawl_amp);
    assert!(!d.store_amp);
    assert!(!d.crawl_rel_next_prev);
    assert!(d.store_rel_next_prev);
    assert!(d.crawl_iframes);
    assert!(d.store_iframes);
    assert!(d.crawl_meta_refresh);
    assert!(d.store_meta_refresh);
    assert!(!d.crawl_mobile_alternate);
    assert!(!d.store_mobile_alternate);
    assert!(!d.crawl_sitemaps);
    assert!(d.auto_discover_sitemaps);
    assert!(!d.crawl_specified_sitemaps);
    assert!(!d.crawl_invalid_links);
    assert!(!d.crawl_fragment_identifiers);
    assert!(!d.extract_img_srcset);
    assert!(!d.store_uncrawlable_links);

    // --- SpiderInternalURLConfig & folder scope ---
    assert!(d.crawl_outside_start_folder);
    assert!(d.check_links_outside_folder);
    assert!(!d.crawl_all_subdomains);

    // --- SpiderCrawlConfig limits & retries (licensed defaults) ---
    assert!(!d.limit_search_depth);
    assert_eq!(d.search_depth_limit, 0);
    assert!(!d.limit_max_folder_depth);
    assert_eq!(d.max_folder_depth, 5);
    assert!(!d.limit_max_num_query_strings);
    assert_eq!(d.max_num_query_strings, 5);
    assert!(d.limit_crawl_total);
    assert_eq!(d.crawl_total_limit, 5_000_000);
    assert!(!d.limit_crawl_per_depth);
    assert_eq!(d.crawl_per_depth_limit, 1_000);
    assert!(!d.limit_per_subdomain);
    assert_eq!(d.per_subdomain_limit, 1_000);
    assert_eq!(d.max_url_length, 10_000);
    assert_eq!(d.max_page_size_bytes, 50_000_000);
    assert_eq!(d.max_redirects_to_follow, 10);
    assert_eq!(d.max_links_per_url, 10_000);
    assert_eq!(d.threads, 5);
    assert_eq!(d.response_timeout_in_seconds, 20);
    assert_eq!(d.connection_failure_retries, 2);
    assert_eq!(d.five_xx_response_retries, 0);

    // --- SpiderPerformanceConfig ---
    // `mLimitPerformance = false` -> unthrottled (`urls_per_second == 0.0`).
    assert_eq!(d.urls_per_second, 0.0);
    assert!(d.auto_throttle_enabled);
    assert_eq!(d.rate_limit_retries, 3);

    // --- SpiderCrawlConfig directives, robots & issue scoping ---
    assert_eq!(d.robots_txt_mode, RobotsTxtMode::Respect);
    assert!(!d.respect_noindex);
    assert!(!d.respect_canonicals);
    assert!(!d.respect_rel_next_prev);
    assert!(!d.respect_hsts_policy);
    assert!(!d.respect_self_referencing_meta_refresh);
    assert!(d.ignore_non_indexable_urls_for_issues);
    assert!(d.ignore_paginated_urls_for_duplicate_filters);
    assert!(d.show_internal_blocked_by_robots);
    assert!(d.show_external_blocked_by_robots);
    assert!(!d.assume_html);

    // --- SpiderCrawlConfig & SpiderStructuredDataConfig extraction / storage ---
    assert!(d.extract_page_title);
    assert!(d.extract_meta_description);
    assert!(d.extract_h1);
    assert!(d.extract_h2);
    assert!(d.extract_meta_keywords);
    assert!(d.extract_meta_robots);
    assert!(d.extract_x_robots_tag);
    assert!(d.extract_social_meta_tags);
    assert!(!d.extract_http_header);
    assert!(!d.extract_cookies);
    assert!(d.extract_forms);
    assert!(d.extract_readability);
    assert!(d.extract_word_count);
    assert!(d.extract_text_to_code_ratio);
    assert!(d.extract_hash_value);
    assert!(d.extract_page_size);
    assert!(d.extract_response_time);
    assert!(d.extract_last_modified);
    assert!(!d.extract_json_ld);
    assert!(!d.extract_microdata);
    assert!(!d.extract_rdfa);
    assert!(!d.extract_accessibility);
    assert!(!d.extract_pdf_info);
    assert!(d.extract_pdf_links);
    assert!(!d.extract_pdf_link_text);
    assert!(!d.store_html);
    assert!(!d.store_rendered_html);
    assert!(!d.store_pdf);
    assert_eq!(d.cookie_storage, CookieStorage::Session);

    // --- Rendering & SpiderRenderWindowConfig (RenderWindowSize.GOOGLEBOT_MOBILE) ---
    assert_eq!(d.render_wait_mode, RenderWaitMode::PageLoad);
    assert_eq!(d.ajax_timeout_millis, 5_000);
    assert!(d.enable_screenshots);
    assert!(!d.enable_console_log);
    assert!(d.flatten_shadow_dom_html);
    assert!(d.flatten_iframes);
    assert_eq!(d.render_window.width, 411);
    assert_eq!(d.render_window.height, 731);
    assert!(d.render_window.mobile);
    assert!(d.render_window.touch);
    assert!((d.render_window.scaling_factor - 1.0).abs() < f32::EPSILON);
    assert!(d.render_window.resize_to_content);
    assert!(!d.render_window.rotate);

    // --- DuplicateConfig & CrawlAnalysisConfig ---
    assert!(!d.enable_near_duplicates);
    assert_eq!(d.near_duplicate_threshold, 90);
    assert!(d.only_check_indexable_for_duplicates);
    assert!(!d.green_web_host);
    assert!(!d.crawl_analysis);

    // --- SpiderFilterWatermarkConfig & ContentConfig ---
    assert_eq!(d.max_url_length_chars, 115);
    assert_eq!(d.low_content_word_count, 200);
    assert_eq!(d.high_crawl_depth, 3);
    assert_eq!(d.high_internal_outlinks, 1_000);
    assert_eq!(d.high_external_outlinks, 10);
    assert!(d.include_hidden_content);

    // --- SpiderURLReWritingConfig ---
    assert!(!d.url_rewriting.convert_to_lowercase);
    assert_eq!(
        d.url_rewriting.percent_encoding_mode,
        PercentEncodingMode::Upper
    );
    assert!(!d.url_rewriting.remove_all_parameters);
    assert!(d.url_rewriting.remove_parameters.is_empty());
    assert!(d.url_rewriting.regex_rules.is_empty());
    assert!(!d.url_rewriting.convert_to_https);
    assert_eq!(d.url_rewriting.www_mode, AddRemoveMode::AsLinked);
    assert_eq!(d.url_rewriting.trailing_slash_mode, AddRemoveMode::AsLinked);

    // --- LanguageToolConfig ---
    assert!(!d.language_tool_config.spell_check_enabled);
    assert!(!d.language_tool_config.grammar_check_enabled);
    assert!(!d.spelling_and_grammar_active());
    assert!(d.language_tool_config.ignore_words.ignore_words.is_empty());
    assert_eq!(
        d.language_tool_config.disabled_grammar_rules.get("en-GB"),
        Some(&vec![
            "OXFORD_SPELLING_GRAM".to_string(),
            "OXFORD_SPELLING_Z_NOT_S".to_string(),
        ])
    );
    assert_eq!(
        d.language_tool_config.language_mode_data.language_mode,
        sfcore::config::SpellingGrammarMode::Auto
    );
    assert_eq!(
        d.language_tool_config.language_mode_data.language_code,
        "en-US"
    );
}

#[test]
fn ignore_non_indexable_urls_gates_only_on_page_filters() {
    let mut crawl = sfcore::model::Crawl::default();
    let page = sfcore::model::Page {
        address: "https://example.com/noindex".into(),
        is_internal: true,
        is_https: true,
        status_code: 200,
        kind: sfcore::model::ContentKind::Html,
        indexability: sfcore::model::Indexability::NonIndexable,
        indexability_status: Some("noindex".into()),
        meta_robots: vec!["noindex".into()],
        canonical_html: vec!["https://example.com/other".into()],
        mixed_content: true,
        in_sitemap: true,
        ..Default::default()
    };
    crawl.pages.push(page);
    crawl.sitemaps.push(sfcore::model::SitemapRow {
        url: "https://example.com/sitemap.xml".into(),
        urls_count: 1,
        status_code: 200,
        ..Default::default()
    });

    // Default (`ignoreNonIndexableUrlsForIssues = true`): on-page issues like TITLE_MISSING and
    // H1_MISSING are suppressed, while directive/canonical/security/sitemap non-indexable checks
    // still fire.
    let cfg_default = SpiderConfig::default();
    assert!(cfg_default.ignore_non_indexable_urls_for_issues);
    sfcore::issues::analyze(&mut crawl, &cfg_default);
    let issues_on = &crawl.pages[0].issues;
    assert!(!issues_on.iter().any(|i| i == "TITLE_MISSING"));
    assert!(!issues_on.iter().any(|i| i == "H1_MISSING"));
    assert!(!issues_on.iter().any(|i| i == "META_DESCRIPTON_MISSING"));
    assert!(issues_on.iter().any(|i| i == "DIRECTIVES_NOINDEX"));
    assert!(issues_on.iter().any(|i| i == "CANONICALS_CANONICALISED"));
    assert!(issues_on.iter().any(|i| i == "SECURITY_MIXED_CONTENT"));
    assert!(issues_on
        .iter()
        .any(|i| i == "SITEMAPS_NON_INDEXABLE_URL_IN_SITEMAP"));

    // With `ignoreNonIndexableUrlsForIssues = false`, on-page issues fire on the same page too.
    let cfg_off = SpiderConfig {
        ignore_non_indexable_urls_for_issues: false,
        ..SpiderConfig::default()
    };
    sfcore::issues::analyze(&mut crawl, &cfg_off);
    let issues_off = &crawl.pages[0].issues;
    assert!(issues_off.iter().any(|i| i == "TITLE_MISSING"));
    assert!(issues_off.iter().any(|i| i == "H1_MISSING"));
    assert!(issues_off.iter().any(|i| i == "META_DESCRIPTON_MISSING"));
}

/// An external URL is checked, not crawled.
///
/// `crawlExternalLinks` is "Check External Links": the URL a page links to on another site is
/// requested so its response code can be reported, and that is where it ends. The links and
/// resources of that external page were queued like any internal page's, so a crawl requested
/// another site's scripts and walked on from there through every site it reached. A `nofollow`
/// external link is not requested at all unless `followExternalNoFollow` asks for it.
#[tokio::test]
async fn an_external_page_is_checked_and_its_own_links_are_not_followed() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // The same server under two names: `127.0.0.1` is the site, `localhost` is another site.
    let (site, other) = (
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
    );
    let pages: HashMap<&'static str, String> = HashMap::from([
        (
            "/",
            format!(
                r#"{HEAD}<a href="{other}/partner">Partner</a>
<a rel="nofollow" href="{other}/sponsored">Sponsored</a>
<a href="/inside">Inside</a></body></html>"#
            ),
        ),
        ("/inside", format!("{HEAD}</body></html>")),
        (
            "/partner",
            format!(
                r#"{HEAD}<script src="/partner.js"></script>
<a href="/partner-deeper">Deeper</a></body></html>"#
            ),
        ),
        ("/partner-deeper", format!("{HEAD}</body></html>")),
        ("/sponsored", format!("{HEAD}</body></html>")),
    ]);
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        use axum::response::IntoResponse;
        let body = pages.get(req.uri().path()).cloned();
        async move {
            match body {
                Some(body) => axum::response::Html(body).into_response(),
                None if req.uri().path().ends_with(".js") => (
                    [("content-type", "text/javascript")],
                    "console.log('partner')",
                )
                    .into_response(),
                None => axum::http::StatusCode::NOT_FOUND.into_response(),
            }
        }
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let crawl = crawl::run(
        SpiderConfig {
            start_urls: vec![format!("{site}/")],
            ..SpiderConfig::default()
        },
        CrawlMode::Spider,
        None,
    )
    .await;
    let mut requested: Vec<&str> = crawl.pages.iter().map(|p| p.address.as_str()).collect();
    requested.sort_unstable();

    let partner = crawl
        .by_url(&format!("{other}/partner"))
        .unwrap_or_else(|| panic!("the external link was not checked; crawled {requested:?}"));
    assert_eq!(partner.status_code, 200);
    assert!(!partner.is_internal);
    assert!(
        crawl.by_url(&format!("{site}/inside")).is_some(),
        "the internal link was not followed; crawled {requested:?}"
    );

    for beyond in ["/partner-deeper", "/partner.js"] {
        assert!(
            crawl.by_url(&format!("{other}{beyond}")).is_none(),
            "{beyond} is linked only from the external page and was requested; crawled {requested:?}"
        );
    }
    assert!(
        crawl.by_url(&format!("{other}/sponsored")).is_none(),
        "a nofollow external link was requested; crawled {requested:?}"
    );
}

/// One server under two names, so a fixture can have "another site" without DNS: `127.0.0.1`
/// and `localhost`. `/r` redirects to `/r-final`; every other path is looked up in `pages`.
async fn two_host_site(pages: fn(&str, &str) -> Vec<(&'static str, String)>) -> (String, String) {
    use axum::response::IntoResponse;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (site, other) = (
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
    );
    let table: HashMap<&'static str, String> = pages(&site, &other).into_iter().collect();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        let path = req.uri().path().to_string();
        let body = table.get(path.as_str()).cloned();
        async move {
            match body {
                Some(body) if path.ends_with(".xml") => {
                    ([("content-type", "application/xml")], body).into_response()
                }
                Some(body) => axum::response::Html(body).into_response(),
                None if path == "/r" => axum::response::Redirect::to("/r-final").into_response(),
                None if path.ends_with(".js") => {
                    ([("content-type", "text/javascript")], "console.log(1)").into_response()
                }
                None => axum::http::StatusCode::NOT_FOUND.into_response(),
            }
        }
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (site, other)
}

fn links_from<'a>(crawl: &'a Crawl, from: &str) -> Vec<&'a str> {
    let mut to: Vec<&str> = crawl
        .links
        .iter()
        .filter(|l| l.from == from)
        .map(|l| l.to.as_str())
        .collect();
    to.sort_unstable();
    to
}

/// A URL the user supplied is in scope whatever its host.
///
/// "Internal" is measured against the first start URL only, so in a list of URLs on several
/// sites every URL after the first site is external by that measure. Stopping the crawl at
/// external pages therefore dropped the outlinks and resources of URLs the user had asked for by
/// name. What must stop is the walk from a page the crawl *found* off the site: a supplied URL,
/// and the page a supplied URL redirects to, keep their links.
#[tokio::test]
async fn a_listed_url_on_another_site_keeps_its_links() {
    let (site, other) = two_host_site(|_, _| {
        vec![
            (
                "/a",
                format!(r#"{HEAD}<a href="/a-next">next</a></body></html>"#),
            ),
            ("/a-next", format!("{HEAD}</body></html>")),
            (
                "/b",
                format!(
                    r#"{HEAD}<script src="/b.js"></script><a href="/b-next">next</a></body></html>"#
                ),
            ),
            (
                "/b-next",
                format!(r#"{HEAD}<a href="/b-deeper">deeper</a></body></html>"#),
            ),
            ("/b-deeper", format!("{HEAD}</body></html>")),
            (
                "/r-final",
                format!(r#"{HEAD}<a href="/r-linked">linked</a></body></html>"#),
            ),
            ("/r-linked", format!("{HEAD}</body></html>")),
        ]
    })
    .await;

    let crawl = crawl::run(
        SpiderConfig {
            start_urls: vec![format!("{site}/a")],
            list_mode_urls: vec![format!("{other}/b"), format!("{other}/r")],
            ..SpiderConfig::default()
        },
        CrawlMode::List,
        None,
    )
    .await;
    let mut requested: Vec<&str> = crawl.pages.iter().map(|p| p.address.as_str()).collect();
    requested.sort_unstable();

    assert_eq!(
        links_from(&crawl, &format!("{other}/b")),
        [format!("{other}/b-next"), format!("{other}/b.js")],
        "the listed URL on the second site lost its outlinks; crawled {requested:?}"
    );
    assert!(
        crawl.by_url(&format!("{other}/b.js")).is_some(),
        "the listed URL's script was not requested; crawled {requested:?}"
    );
    assert_eq!(
        links_from(&crawl, &format!("{other}/r-final")),
        [format!("{other}/r-linked")],
        "the page a listed URL redirects to lost its outlinks; crawled {requested:?}"
    );

    // The pages those links lead to were found, not supplied: checked, and no further.
    assert!(
        crawl.by_url(&format!("{other}/b-next")).is_some(),
        "the listed URL's link was not checked; crawled {requested:?}"
    );
    assert!(
        crawl.by_url(&format!("{other}/b-deeper")).is_none(),
        "the crawl walked on from a page it found off the site; crawled {requested:?}"
    );
}

/// The URLs of a sitemap the user supplied are supplied URLs; the URLs of a sitemap the crawl
/// came across are not.
///
/// Sitemap mode measures "internal" against the first sitemap's host, so a second sitemap on
/// another site listed only "external" URLs, and they lost their links. In a spider crawl the
/// same sitemap entry is a URL found off the site, and the crawl must not continue from it.
#[tokio::test]
async fn a_supplied_sitemaps_url_on_another_site_keeps_its_links() {
    let pages = |_: &str, other: &str| {
        vec![
            ("/", format!("{HEAD}</body></html>")),
            (
                "/sitemap.xml",
                format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>{other}/listed</loc></url></urlset>"#
                ),
            ),
            (
                "/listed",
                format!(r#"{HEAD}<a href="/listed-next">next</a></body></html>"#),
            ),
            ("/listed-next", format!("{HEAD}</body></html>")),
        ]
    };

    let (site, other) = two_host_site(pages).await;
    let sitemap_mode = crawl::run(
        SpiderConfig {
            start_urls: vec![format!("{site}/sitemap.xml")],
            sitemap_urls: vec![format!("{site}/sitemap.xml")],
            crawl_sitemaps: true,
            crawl_specified_sitemaps: true,
            ..SpiderConfig::default()
        },
        CrawlMode::Sitemap,
        None,
    )
    .await;
    assert_eq!(
        links_from(&sitemap_mode, &format!("{other}/listed")),
        [format!("{other}/listed-next")],
        "a URL from the supplied sitemap lost its outlinks; crawled {:?}",
        sitemap_mode
            .pages
            .iter()
            .map(|p| &p.address)
            .collect::<Vec<_>>()
    );

    let (site, other) = two_host_site(pages).await;
    let spider = crawl::run(
        SpiderConfig {
            start_urls: vec![format!("{site}/")],
            sitemap_urls: vec![format!("{site}/sitemap.xml")],
            crawl_sitemaps: true,
            crawl_specified_sitemaps: true,
            ..SpiderConfig::default()
        },
        CrawlMode::Spider,
        None,
    )
    .await;
    assert!(
        spider.by_url(&format!("{other}/listed")).is_some(),
        "the sitemap's URL was not requested in the spider crawl"
    );
    assert!(
        links_from(&spider, &format!("{other}/listed")).is_empty()
            && spider.by_url(&format!("{other}/listed-next")).is_none(),
        "a spider crawl continued from a URL on another site that a sitemap listed"
    );
}
