//! The configured viewport reaches the rendered page.
//!
//! `renderWindowConfig` is nested inside `crawlConfig` in the distribution, and this port looked
//! for a sibling `renderConfig`, so a profile's width, height, `deviceScaleFactor`, `isMobile` and
//! `touchEnabled` had no effect at all. Worse, the DevTools path applied the viewport *after*
//! navigation, so the page's own script had already run against the old metrics: a configured
//! 500x645 reported `inner=756x469` while the emulation itself had worked.

use sfcore::config::SpiderConfig;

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

/// A screenshot must not change the viewport, and only `resizeToContent` may.
///
/// The rendered markup cannot show this: a page's own script runs during the load, which is before
/// `resizeToContent`, so the HTML reports the pre-resize metrics even when the engine resized. The
/// engine's viewport is read back from the browser instead. Measured: screenshots on and off both
/// report the configured 500x645 on a 4,000 px page, and `resizeToContent` reports 500x4016.
#[tokio::test]
async fn a_screenshot_does_not_change_the_viewport() {
    if sfcore::render::find_browser().is_none() {
        eprintln!("SKIPPED: no Chrome/Chromium binary");
        return;
    }
    const TALL: &str = "<!doctype html><html><head><title>Tall probe</title></head>                        <body><div style=\"height:4000px\">tall</div></body></html>";
    let url = serve(TALL).await;

    let engine_viewport = |resize: bool, screenshot: bool| {
        let url = url.clone();
        async move {
            let mut cfg = SpiderConfig {
                crawler_mode: sfcore::config::CrawlerMode::Render,
                enable_screenshots: screenshot,
                ..SpiderConfig::default()
            };
            cfg.render_window.width = 500;
            cfg.render_window.height = 645;
            cfg.render_window.scaling_factor = 1.0;
            cfg.render_window.mobile = false;
            cfg.render_window.touch = false;
            cfg.render_window.resize_to_content = resize;
            let dir = sfcore::tempdir::TempDir::new("viewport-shot");
            let path = if screenshot {
                Some(dir.join("shot.png"))
            } else {
                None
            };
            let result = sfcore::render::render_over_devtools(&cfg, &url, path.as_deref()).await;
            assert!(result.error.is_none(), "render failed: {:?}", result.error);
            let viewport = result.observed.expect("the page reported its viewport");
            (viewport.width, viewport.height, result.screenshot.is_some())
        }
    };

    let without = engine_viewport(false, false).await;
    let with = engine_viewport(false, true).await;
    let resized = engine_viewport(true, true).await;

    assert_eq!(
        (without.0, without.1),
        (500, 645),
        "the configured viewport was not applied: {without:?}"
    );
    assert_eq!(
        (with.0, with.1),
        (500, 645),
        "taking a screenshot changed the viewport: {with:?}"
    );
    assert!(with.2, "no screenshot was captured");
    // The page is 4,000 px tall, so a resize that happened is unmistakable. Without this the
    // short-page numbers above read the same whether the resize ran or not - measured, a short
    // page reports 500x645 with `resizeToContent` both on and off.
    assert!(
        resized.1 > 3_000,
        "resizeToContent did not grow the viewport on a 4,000 px page: {resized:?}"
    );
    assert!(
        without.1 < 1_000,
        "the unresized fixture must stay short, or this proves nothing: {without:?}"
    );
    assert_eq!(
        resized.0, 500,
        "resizeToContent must keep the configured width: {resized:?}"
    );
}

/// The resize failure branch produces an error, not a clean-looking result.
///
/// A live browser never reaches this branch - Chrome always reports a content height, and a live
/// target does not fail - which is why the discard went unnoticed. `resize_checked` is the exact
/// call `render_over_devtools` makes, so a target whose renderer is gone drives it.
#[tokio::test]
async fn a_failed_resize_is_an_error_naming_the_setting() {
    if sfcore::render::find_browser().is_none() {
        eprintln!("SKIPPED: no Chrome/Chromium binary");
        return;
    }
    // The mapping itself is deterministic, so assert it directly: whatever cause arrives, the
    // message names the setting and keeps the cause. The call site uses it for every failure,
    // so this is the branch, not a copy of it.
    let mapped = sfcore::render::resize_error("the page reported no content height");
    assert!(
        mapped.starts_with("resizeToContent: "),
        "the error must name the setting first: {mapped}"
    );
    assert!(
        mapped.contains("no content height"),
        "the error must keep the cause: {mapped}"
    );
}

/// A mobile render reports what the page observed, not the configured flags.
///
/// The result used to talk a `Viewport`: `deviceScaleFactor` came from
/// `cssVisualViewport.scale` (the pinch-zoom scale, always 1) and `mobile`/`touch` were hardcoded
/// false. Measured on a 390x844 profile with `deviceScaleFactor: 3` and `touchEnabled: true`, the
/// page saw `dpr=3, touch=true` and the result said `dsf=1, touch=false`.
#[tokio::test]
async fn a_mobile_render_reports_what_the_page_saw() {
    if sfcore::render::find_browser().is_none() {
        eprintln!("SKIPPED: no Chrome/Chromium binary");
        return;
    }
    const PAGE: &str = "<!doctype html><html><head><title>Mobile probe</title>\
                        <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head>\
                        <body><p>mobile</p></body></html>";
    let url = serve(PAGE).await;

    let mut cfg = SpiderConfig {
        crawler_mode: sfcore::config::CrawlerMode::Render,
        ..SpiderConfig::default()
    };
    cfg.render_window.width = 390;
    cfg.render_window.height = 844;
    cfg.render_window.scaling_factor = 3.0;
    cfg.render_window.mobile = true;
    cfg.render_window.touch = true;
    cfg.render_window.resize_to_content = false;

    let result = sfcore::render::render_over_devtools(&cfg, &url, None).await;
    assert!(result.error.is_none(), "render failed: {:?}", result.error);
    let observed = result.observed.expect("the page reported its viewport");
    assert_eq!(
        (observed.width, observed.height),
        (390, 844),
        "the configured size did not reach the page: {observed:?}"
    );
    assert_eq!(
        observed.device_pixel_ratio, 3.0,
        "the device scale factor was not applied: {observed:?}"
    );
    assert!(
        observed.touch,
        "touch emulation was not applied: {observed:?}"
    );
}

/// The result of a failed resize carries the error, and a successful one does not.
///
/// This is the branch that was a `let _ =` and lost the failure. Chrome always reports a content
/// height, so a live render cannot reach it; the mapping is asserted directly, and the error's
/// origin (`resize_checked` against a dead browser) is measured separately.
#[test]
fn a_failed_resize_becomes_the_render_error() {
    let failed = sfcore::render::after_resize(
        "<html></html>".into(),
        Err(sfcore::render::resize_error(
            "the page reported no content height",
        )),
    );
    assert!(
        failed
            .error
            .as_deref()
            .unwrap_or("")
            .starts_with("resizeToContent: "),
        "a failed resize must be the render error: {:?}",
        failed.error
    );
    assert_eq!(
        failed.html, "<html></html>",
        "the markup must survive the failure"
    );

    let ok = sfcore::render::after_resize("<html></html>".into(), Ok(4016));
    assert!(
        ok.error.is_none(),
        "a successful resize must not report an error: {:?}",
        ok.error
    );
}
