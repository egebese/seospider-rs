//! The configured viewport reaches the rendered page.
//!
//! `renderWindowConfig` is nested inside `crawlConfig` in the distribution, and this port looked
//! for a sibling `renderConfig`, so a profile's width, height, `deviceScaleFactor`, `isMobile` and
//! `touchEnabled` had no effect at all. Worse, the DevTools path applied the viewport *after*
//! navigation, so the page's own script had already run against the old metrics: a configured
//! 500x645 reported `inner=756x469` while the emulation itself had worked.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};

/// A one-page site, served on an ephemeral port.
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

fn load(json: &str) -> SpiderConfig {
    let mut cfg = SpiderConfig::default();
    let value: serde_json::Value = serde_json::from_str(json).expect("json");
    cfg.merge_config_file("fixture", &value).expect("merge");
    cfg
}

#[test]
fn a_render_window_config_is_read_from_inside_crawl_config() {
    let cfg = load(
        r#"{"crawlConfig":{"crawlerMode":"RENDER","renderWindowConfig":{
             "width":390,"height":844,"deviceScaleFactor":3,
             "isMobile":true,"touchEnabled":true,"resizeToContent":false}}}"#,
    );
    let w = &cfg.render_window;
    assert_eq!((w.width, w.height), (390, 844), "the size was dropped");
    assert_eq!(w.scaling_factor, 3.0, "deviceScaleFactor was dropped");
    assert!(w.mobile, "isMobile was dropped");
    assert!(w.touch, "touchEnabled was dropped");
    assert!(!w.resize_to_content, "resizeToContent was dropped");
}

#[test]
fn the_screenshot_switch_does_not_change_the_viewport() {
    // The exact regression the advisory named: turning screenshots on used to route through a
    // path that resized the window, so viewport-dependent rendering changed with it.
    let off = load(
        r#"{"crawlConfig":{"crawlerMode":"RENDER","allowRenderScreenShots":false,
             "renderWindowConfig":{"width":500,"height":645,"resizeToContent":false}}}"#,
    );
    let on = load(
        r#"{"crawlConfig":{"crawlerMode":"RENDER","allowRenderScreenShots":true,
             "renderWindowConfig":{"width":500,"height":645,"resizeToContent":false}}}"#,
    );
    assert!(
        !off.enable_screenshots && on.enable_screenshots,
        "the switch"
    );
    assert_eq!(
        off.render_window.width, on.render_window.width,
        "the screenshot switch changed the width"
    );
    assert_eq!(
        off.render_window.height, on.render_window.height,
        "the screenshot switch changed the height"
    );
    assert_eq!(
        off.render_window.resize_to_content, on.render_window.resize_to_content,
        "the screenshot switch turned resizeToContent on"
    );
}

/// The rendered page reports the configured viewport, with screenshots on and off.
#[tokio::test]
async fn the_rendered_page_reports_the_configured_viewport() {
    if sfcore::render::find_browser().is_none() {
        eprintln!("SKIPPED: no Chrome/Chromium binary");
        return;
    }
    // A page that records the metrics its own script saw, which is only right when the viewport
    // is applied before navigation.
    const PROBE: &str = "<!doctype html><html><head><title>Viewport probe</title>\
                <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head>\
                <body><p id=\"o\">pending</p><script>\
                document.getElementById('o').textContent='inner='+innerWidth+'x'+innerHeight\
                +' dpr='+devicePixelRatio;</script></body></html>";
    let url = serve(PROBE).await;

    for screenshots in [false, true] {
        let mut cfg = SpiderConfig {
            start_urls: vec![url.clone()],
            threads: 1,
            crawler_mode: sfcore::config::CrawlerMode::Render,
            enable_screenshots: screenshots,
            ..SpiderConfig::default()
        };
        cfg.render_window.width = 500;
        cfg.render_window.height = 645;
        cfg.render_window.scaling_factor = 1.0;
        cfg.render_window.mobile = false;
        cfg.render_window.resize_to_content = false;

        let crawl = crawl::run(cfg, CrawlMode::Spider, None).await;
        let page = crawl.pages.first().expect("a page");
        let rendered = page.rendered_html.as_deref().unwrap_or_default();
        assert!(
            rendered.contains("inner=500x645"),
            "screenshots={screenshots}: the page saw a different viewport: {}",
            rendered.chars().take(200).collect::<String>()
        );
        assert_eq!(
            page.js
                .as_ref()
                .map(|j| j.screenshot.is_some())
                .unwrap_or(false),
            screenshots,
            "the screenshot presence does not follow the switch"
        );
    }
}
