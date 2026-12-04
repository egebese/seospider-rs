//! `extractHashValue` is "an MD5 of each page, of its rendered HTML when crawlerMode is RENDER".
//!
//! Hashing the served body in both modes made a page whose DOM JavaScript rewrites compare equal
//! to its unrendered self, so the Exact Duplicates filter could not see the difference.

use sfcore::config::{CrawlerMode, SpiderConfig};
use sfcore::crawl::{self, CrawlMode};

/// `SF_CHROME` is process-global, so a test that points it at a fake binary must not run beside
/// a test that needs the real one.
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
    let _serial = ENV_LOCK.lock().await;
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

/// A render that produces nothing must say so, not leave the page looking clean.
///
/// RENDER mode fell back to hashing the served bytes when Chrome returned no markup, so the
/// page carried a hash as if it had been rendered. With `SF_CHROME` pointing at a path that is
/// not a browser there is no render at all, and the failure has to appear on the page.
#[tokio::test]
async fn a_failed_render_is_reported_on_the_page() {
    let _serial = ENV_LOCK.lock().await;
    // A file that exists but is not a browser: `find_browser` accepts it, the run fails.
    let fake = std::env::temp_dir().join(format!("sf-not-a-browser-{}", std::process::id()));
    std::fs::write(&fake, b"not a browser").expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&fake).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&fake, perms).expect("chmod");
    }
    let previous = std::env::var("SF_CHROME").ok();
    std::env::set_var("SF_CHROME", &fake);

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
    match previous {
        Some(v) => std::env::set_var("SF_CHROME", v),
        None => std::env::remove_var("SF_CHROME"),
    }
    let _ = std::fs::remove_file(&fake);

    let page = crawl.pages.first().expect("no page");
    let errors = page
        .js
        .as_ref()
        .map(|j| j.errors.clone())
        .unwrap_or_default();
    assert!(
        errors.iter().any(|e| e.starts_with("render:")),
        "a failed render must be reported on the page, got JS errors: {errors:?}"
    );
}
