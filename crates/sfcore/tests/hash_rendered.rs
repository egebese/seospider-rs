//! `extractHashValue` is "an MD5 of each page, of its rendered HTML when crawlerMode is RENDER".
//!
//! Hashing the served body in both modes made a page whose DOM JavaScript rewrites compare equal
//! to its unrendered self, so the Exact Duplicates filter could not see the difference.

use sfcore::config::{CrawlerMode, SpiderConfig};
use sfcore::crawl::{self, CrawlMode};

fn chrome() -> bool {
    sfcore::cdp::find_chrome().is_some()
}

async fn serve(body: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |_req: axum::extract::Request| async move {
        axum::response::Response::builder()
            .header("content-type", "text/html")
            .body(axum::body::Body::from(body))
            .unwrap()
    });
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}/")
}

const PAGE: &str = r#"<!doctype html><html><head><title>Hash fixture page title</title></head><body>
<div id="x">served text</div>
<script>document.getElementById('x').textContent = 'REWRITTEN_BY_JAVASCRIPT_SO_THE_DOM_DIFFERS';</script>
</body></html>"#;

#[tokio::test]
async fn standard_mode_hashes_the_served_bytes() {
    let url = serve(PAGE).await;
    let cfg = SpiderConfig {
        start_urls: vec![url],
        threads: 1,
        crawler_mode: CrawlerMode::Standard,
        extract_hash_value: true,
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
    let page = crawl.pages.first().expect("no page");
    assert_eq!(
        page.hash.as_deref(),
        Some(sfcore::content::md5_hex(PAGE.as_bytes()).as_str()),
        "STANDARD should hash the bytes that were served"
    );
}

#[tokio::test]
async fn render_mode_hashes_the_rendered_html() {
    if !chrome() {
        eprintln!("SKIPPED hash_rendered: no Chrome/Chromium found (set SF_CHROME)");
        return;
    }
    let url = serve(PAGE).await;
    let cfg = SpiderConfig {
        start_urls: vec![url],
        threads: 1,
        crawler_mode: CrawlerMode::Render,
        extract_hash_value: true,
        crawl_analysis: true,
        ..SpiderConfig::default()
    };
    let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
    let page = crawl.pages.first().expect("no page");
    let hash = page.hash.as_deref().expect("no hash");
    assert_ne!(
        hash,
        sfcore::content::md5_hex(PAGE.as_bytes()),
        "RENDER hashed the served bytes, so a page JavaScript rewrites compares equal to its \
         unrendered self"
    );
    assert!(
        page.rendered_html
            .as_deref()
            .is_some_and(|h| h.contains("REWRITTEN_BY_JAVASCRIPT_SO_THE_DOM_DIFFERS")),
        "the rendered markup was not stored on the page"
    );
    assert_eq!(
        hash,
        sfcore::content::md5_hex(page.rendered_html.as_deref().unwrap_or_default().as_bytes()),
        "the hash should be the MD5 of the rendered markup"
    );
}
