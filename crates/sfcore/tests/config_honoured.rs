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
