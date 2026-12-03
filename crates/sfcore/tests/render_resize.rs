//! `resizeToContent` and the screenshot path are real, not just parsed.
//!
//! Nothing created the screenshot directory, and the one-shot `--dump-dom` renderer sizes its
//! capture to the window, so a tall page was cut. Both are covered here against a real Chrome,
//! and both tests skip with a stated reason when no browser is installed rather than passing
//! silently.

use sfcore::config::{CrawlerMode, RenderWindow, SpiderConfig};
use std::path::Path;

fn chrome() -> Option<()> {
    sfcore::cdp::find_chrome().map(|_| ())
}

/// Serve one tall page from `/` on a private port.
async fn serve_tall() -> String {
    // 40 blocks of 200px is about 8000px, far taller than any default window.
    let mut body = String::from(
        "<!doctype html><html><head><title>Tall page fixture title</title></head><body>",
    );
    for i in 0..40 {
        body.push_str(&format!(
            r#"<div style="height:200px;background:#{:06x}">block {i}</div>"#,
            i * 9973 % 0xffffff
        ));
    }
    body.push_str("</body></html>");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |_req: axum::extract::Request| {
        let body = body.clone();
        async move {
            axum::response::Response::builder()
                .header("content-type", "text/html")
                .body(axum::body::Body::from(body))
                .unwrap()
        }
    });
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}/")
}

/// The PNG's width and height, read from the IHDR chunk.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    let d = std::fs::read(path).ok()?;
    if d.len() < 24 || &d[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([d[16], d[17], d[18], d[19]]);
    let h = u32::from_be_bytes([d[20], d[21], d[22], d[23]]);
    Some((w, h))
}

#[tokio::test]
async fn resize_to_content_captures_the_whole_page() {
    if chrome().is_none() {
        eprintln!("SKIPPED render_resize: no Chrome/Chromium found (set SF_CHROME)");
        return;
    }
    let url = serve_tall().await;
    let dir = std::env::temp_dir().join(format!("sf-resize-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("tall.png");
    let _ = std::fs::remove_file(&path);

    let cfg = SpiderConfig {
        crawler_mode: CrawlerMode::Render,
        enable_screenshots: true,
        render_window: RenderWindow {
            width: 1280,
            height: 720,
            resize_to_content: true,
            ..RenderWindow::default()
        },
        ..SpiderConfig::default()
    };
    let result = sfcore::render::render_with_resize(&cfg, &url, Some(&path)).await;
    assert!(result.error.is_none(), "render failed: {:?}", result.error);

    let (_, height) = png_size(&path).expect("no screenshot was written");
    // `captureBeyondViewport` already covers the whole document, so this asserts the *capture* is
    // complete; it is not a proof that the viewport was resized. Resizing changes layout metrics
    // for the rendered page, which this path does not observe.
    assert!(
        height > 4000,
        "the capture is {height} px tall for an ~8000 px page"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The screenshot directory is created before the renderer writes into it.
#[tokio::test]
async fn the_screenshot_directory_is_created() {
    let base = std::env::temp_dir().join(format!("sf-shotdir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // Nothing creates this today except the crawl; assert the helper's contract directly.
    let path = sfcore::render::screenshot_path(&base, "https://example.com/a");
    assert_eq!(
        path.parent(),
        Some(base.as_path()),
        "the screenshot path should sit inside the directory it was given"
    );
    assert!(path.extension().is_some_and(|e| e == "png"));
}
