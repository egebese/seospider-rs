//! JavaScript rendering through a headless Chrome/Chromium binary.
//!
//! The Spider renders internal pages with its embedded Chromium. This port drives any
//! installed Chrome (`--headless=new --dump-dom`), so rendering, rendered-HTML
//! comparisons and screenshots work without bundling a browser.

use crate::config::SpiderConfig;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone, Default)]
pub struct RenderResult {
    pub html: String,
    pub console: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
    pub debug: Vec<String>,
    pub screenshot: Option<Vec<u8>>,
    pub error: Option<String>,
    /// One value per configured custom JavaScript extractor, keyed by the column it belongs to.
    ///
    /// The Spider's Custom JavaScript tab runs a snippet per URL and reports what it returns;
    /// there is no way to produce those values without executing them, so they are read from the
    /// live page rather than invented.
    pub custom_js: std::collections::BTreeMap<String, String>,
    /// What the page itself observed, read from its own runtime after the render.
    ///
    /// This is what the document laid itself out in. A page's own script runs during the load,
    /// which is *before* `resizeToContent`, so the rendered markup cannot show the resized height -
    /// only this can.
    ///
    /// Every field is read from the page, because the alternative was observably wrong: reporting
    /// a `Viewport` meant inventing `deviceScaleFactor` from `cssVisualViewport.scale` (the
    /// pinch-zoom scale, always 1) and hardcoding `mobile`/`touch` to false, so a 390x844 @3x
    /// mobile render reported `dsf=1, touch=false` while the page saw `dpr=3, touch=true`.
    pub observed: Option<ObservedViewport>,
}

/// Wrap a configured snippet so Chrome evaluates exactly what the user typed.
///
/// The snippet arrives as a JSON string literal, so no character in it needs escaping here. It is
/// tried as an expression first (`document.title`, `document.querySelectorAll('a').length`) and
/// as a function body second, which is what a snippet containing `return` needs.
fn custom_js_expression(code: &str) -> String {
    let src = serde_json::to_string(code).unwrap_or_else(|_| "\"\"".to_string());
    // The distribution's snippets record their result through a small API rather than returning
    // it: `seoSpider.data(value)` for the column, `seoSpider.error(message)` for a failure. That
    // object is provided here, on `window` as well as in scope, so a snippet written either way
    // produces the same column.
    format!(
        r#"(function(){{
  var __data = [], __errors = [];
  var seoSpider = {{
    data: function(){{ for (var i = 0; i < arguments.length; i++) __data.push(arguments[i]); }},
    error: function(m){{ __errors.push(String(m)); }},
    saveText: function(){{}}, saveUrls: function(){{}}, loadScript: function(){{}}
  }};
  var prev = window.__seoSpider;
  window.__seoSpider = seoSpider;
  var s = {src};
  try {{
    var r = new Function('seoSpider', s)(seoSpider);
    if (r !== undefined && r !== null) {{ return r; }}
  }} catch (e) {{
    if (!__errors.length) {{ __errors.push((e && e.message) || String(e)); }}
  }} finally {{
    if (prev === undefined) {{ delete window.__seoSpider; }} else {{ window.__seoSpider = prev; }}
  }}
  if (__errors.length) {{ return 'ERROR: ' + __errors.join('; '); }}
  if (!__data.length) {{ return ''; }}
  return __data.length === 1 ? __data[0] : JSON.stringify(__data);
}})()"#
    )
}

/// A CDP result as the text a column shows: strings as-is, numbers and booleans plainly, and
/// anything structured as JSON.
fn cdp_value_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Candidate browser binaries, in preference order.
pub fn find_browser() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SF_CHROME") {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }
    let candidates = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome-stable",
        "/snap/bin/chromium",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return Some(PathBuf::from(c));
        }
    }
    for name in ["google-chrome", "chromium", "chrome", "msedge"] {
        if let Ok(path) = which(name) {
            return Some(path);
        }
    }
    None
}

fn which(name: &str) -> Result<PathBuf, ()> {
    let path = std::env::var("PATH").map_err(|_| ())?;
    for dir in path.split(':') {
        let candidate = Path::new(dir).join(name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(())
}

pub fn available() -> bool {
    find_browser().is_some()
}

/// Render one URL. `screenshot_to` writes a PNG when set.
pub async fn render(cfg: &SpiderConfig, url: &str, screenshot_to: Option<&Path>) -> RenderResult {
    let Some(browser) = find_browser() else {
        return RenderResult {
            error: Some("no Chrome/Chromium binary found (set SF_CHROME)".into()),
            ..Default::default()
        };
    };
    let user_data = std::env::temp_dir().join(format!(
        "sf-render-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let _ = std::fs::create_dir_all(&user_data);
    let mut cmd = Command::new(&browser);
    cmd.arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-dev-shm-usage")
        .arg("--hide-scrollbars")
        .arg("--mute-audio")
        .arg(format!("--user-data-dir={}", user_data.display()))
        // The configured viewport. This path cannot emulate touch or set a device scale factor
        // (`--window-size` is a window, not an emulated device), which is why a crawl that needs
        // those goes through `render_over_devtools`; the size at least is honoured here.
        .arg(format!(
            "--window-size={},{}",
            cfg.render_window.width, cfg.render_window.height
        ))
        .arg(format!(
            "--force-device-scale-factor={}",
            cfg.render_window.scaling_factor
        ))
        .arg(format!("--user-agent={}", cfg.user_agent))
        .args(wait_mode_args(cfg))
        .arg("--run-all-compositor-stages-before-draw");
    // The same switch the DevTools path uses. A container cannot initialise Chrome's sandbox,
    // so without this the render produced nothing and RENDER mode fell back to the served
    // bytes - silently, which is the fault this project calls "gated = faked".
    if crate::cdp::no_sandbox_requested() {
        cmd.arg("--no-sandbox");
    }
    // `flattenShadowDomHtml` has no effect on this path: measured against Chrome, `--dump-dom`
    // already serialises open shadow roots whether or not the key is set
    // (`--dump-dom-includes-shadow-tree` is not a real switch and is ignored). The key therefore
    // cannot change what is extracted here, and passing a fake flag to look like it does would
    // be the "parsed and ignored" fault this project is auditing for. The value is only
    // meaningful for a CDP capture that reads the accessibility or DOM tree itself.
    if cfg.render_window.resize_to_content {
        // `resizeToContent` needs the content height, which only the page can report, so the
        // resize happens over DevTools after navigation (see `resize_to_content`).
        cmd.arg("--force-device-scale-factor=1");
    }
    if let Some(path) = screenshot_to {
        cmd.arg(format!("--screenshot={}", path.display()));
    }
    cmd.arg("--dump-dom").arg(url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let timeout = std::time::Duration::from_millis(
        crate::content::thresholds::RENDER_TIMEOUT_MILLIS.max(5_000),
    );
    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            return RenderResult {
                error: Some(format!("browser failed: {e}")),
                ..Default::default()
            }
        }
        Err(_) => {
            return RenderResult {
                error: Some("render timed out".into()),
                ..Default::default()
            }
        }
    };
    let html = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    // `--dump-dom` makes Chrome the child of this process, but a helper it spawned can still be
    // writing into the profile when `cmd.output()` returns: measured, one `sf-render-*` tree
    // survived every run with a `Default` profile inside it, which is a partial delete rather
    // than a refusal. Give the helpers a moment, then retry a bounded number of times.
    for attempt in 0..40 {
        match std::fs::remove_dir_all(&user_data) {
            Ok(()) => break,
            Err(e) => {
                if attempt == 39 {
                    eprintln!(
                        "warning: could not remove the browser profile {}: {e}",
                        user_data.display()
                    );
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    let mut result = RenderResult {
        html,
        ..Default::default()
    };
    // Chrome exiting without a DOM is a failed render, not an empty page. Reporting nothing made
    // RENDER mode look like it had rendered: the page kept the served bytes' hash and carried no
    // JS error, so "rendered" and "never rendered" were indistinguishable in the exports.
    if result.html.trim().is_empty() {
        let tail: String = stderr
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        result.error = Some(if tail.is_empty() {
            format!(
                "browser produced no markup (exit {:?})",
                output.status.code()
            )
        } else {
            format!("browser produced no markup: {tail}")
        });
        return result;
    }
    // `--dump-dom` serialises the page and exits; it cannot evaluate a snippet. The custom
    // JavaScript extractors need a live page, so they run in a second DevTools visit. Doing
    // nothing here left the Custom JavaScript columns empty with no error, which reads like a
    // clean result.
    let extractors: Vec<&crate::config::CustomJavascript> = cfg
        .custom_javascript
        .iter()
        .filter(|cj| {
            cj.enabled
                && cj.kind == crate::config::SnippetType::Extraction
                && !cj.javascript.trim().is_empty()
        })
        .take(100)
        .collect();
    if !extractors.is_empty() {
        match crate::cdp::Browser::launch().await {
            Ok(browser) => {
                match browser.open(url).await {
                    Ok(mut target) => {
                        if let Err(e) = target.goto(url, 0).await {
                            result
                                .errors
                                .push(format!("custom JavaScript: navigation failed: {e}"));
                        } else {
                            for (slot, cj) in extractors.iter().enumerate() {
                                let column = if cj.name.is_empty() {
                                    format!("Custom JS {}", slot + 1)
                                } else {
                                    cj.name.clone()
                                };
                                let value = match target
                                    .evaluate(&custom_js_expression(&cj.javascript))
                                    .await
                                {
                                    Ok(v) => cdp_value_to_string(&v),
                                    Err(e) => {
                                        result
                                            .errors
                                            .push(format!("custom JavaScript '{column}': {e}"));
                                        String::new()
                                    }
                                };
                                result.custom_js.insert(column, value);
                            }
                        }
                        target.close().await;
                    }
                    Err(e) => result
                        .errors
                        .push(format!("custom JavaScript: could not open a target: {e}")),
                }
                //  kills its child on drop; there is nothing else to close.
            }
            Err(e) => result
                .errors
                .push(format!("custom JavaScript: no browser: {e}")),
        }
    }

    if !cfg.enable_console_log {
        return result;
    }
    // Chrome's own process stderr is not the page's console. A headless macOS Chrome prints
    // `CVDisplayLinkCreateWithCGDisplay failed` and similar diagnostics no page can influence;
    // counting them as JavaScript errors flagged `JAVASCRIPT_PAGES_WITH_JS_ERRORS` on a page
    // that contains no script at all. A page's own output arrives over DevTools
    // (`Runtime.consoleAPICalled`), which is the `render_page` path. Anything matched here is
    // reported as a render note, never as a page error.
    for line in stderr.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // Everything on this stream is the browser process talking, so none of it becomes a
        // page error or warning. The classification is kept only to place the line in a
        // category; the page's own output comes from DevTools.
        let lower = line.to_ascii_lowercase();
        if lower.contains("error") || lower.contains("uncaught") || lower.contains("failed to load")
        {
            result.console.push(line.to_string());
        } else if lower.contains("warning") {
            result.warnings.push(line.to_string());
        } else if lower.contains("info") {
            result.info.push(line.to_string());
        } else if lower.contains("debug") {
            result.debug.push(line.to_string());
        }
    }
    result
}

/// Flatten iframes in rendered HTML: replace each `srcdoc` frame with the document it carries.
///
/// A frame loaded by `src` contributes no markup to this document - the renderer keeps its
/// content in a separate document - so that element stays as it is. An `srcdoc` frame carries its
/// child document as an attribute, which is the case flattening exists for. The previous
/// implementation *deleted* the element, which is the opposite of flattening and lost every link
/// inside the frame.
///
/// Parsed rather than pattern-matched: `srcdoc` values routinely contain the same quote character
/// the attribute is delimited with, once escaped, and a regular expression over the raw tag gets
/// that wrong.
pub fn flatten_iframes(html: &str, depth: usize) -> String {
    if depth == 0 || !html.contains("<iframe") {
        return html.to_string();
    }
    splice_srcdoc(html)
}

/// Replace every `<iframe ... srcdoc="...">` with the decoded document it carries.
fn splice_srcdoc(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find("<iframe") {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        // Find the end of the opening tag, honouring a quoted attribute value.
        let mut i = from.len().min(7);
        let bytes = from.as_bytes();
        let mut quote: Option<u8> = None;
        let mut tag_end = None;
        while i < bytes.len() {
            match (quote, bytes[i]) {
                (Some(q), b) if b == q => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(bytes[i]),
                (None, b'>') => {
                    tag_end = Some(i + 1);
                    break;
                }
                (None, _) => {}
            }
            i += 1;
        }
        let Some(tag_end) = tag_end else {
            out.push_str(from);
            return out;
        };
        let tag = &from[..tag_end];
        let srcdoc = attribute_value(tag, "srcdoc");
        // Skip a closing tag if the frame has one.
        let mut consumed = tag_end;
        if from[consumed..].trim_start().starts_with("</iframe>") {
            let trimmed = from[consumed..].trim_start();
            consumed += from[consumed..].len() - trimmed.len() + "</iframe>".len();
        }
        match srcdoc {
            Some(doc) => {
                out.push_str("<div data-flattened-iframe>");
                out.push_str(&doc);
                out.push_str("</div>");
            }
            None => out.push_str(tag),
        }
        rest = &from[consumed..];
    }
    out.push_str(rest);
    out
}

/// The decoded value of `name` in an opening tag.
fn attribute_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(name)?;
    let after = &tag[at + name.len()..];
    let after = after.trim_start().strip_prefix('=')?.trim_start();
    let (quote, body) = match after.chars().next()? {
        q @ ('"' | '\'') => (q, &after[1..]),
        _ => ('"', after),
    };
    let end = if quote == '"' {
        body.find('"')?
    } else {
        body.find('\'')?
    };
    Some(unescape_html(&body[..end]))
}

fn unescape_html(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Screenshot file naming used by the crawl (one PNG per URL).
pub fn screenshot_path(dir: &Path, url: &str) -> PathBuf {
    let slug = crate::content::md5_hex(url.as_bytes());
    dir.join(format!("{slug}.png"))
}

/// Render with a browser we control, so the viewport can be resized to the content.
///
/// The one-shot `--dump-dom` path cannot do this: Chrome sizes the screenshot to the window, so a
/// page taller than the window is cut (measured: an 8000 px page in a 720 px window produced a
/// 1280x720 screenshot). With `resizeToContent` the page's measured height becomes the viewport,
/// and the screenshot then covers the whole document.
/// Render over DevTools: the DOM, optionally a screenshot, optionally a resized viewport.
///
/// `--dump-dom` cannot capture a screenshot in the same invocation, so a screenshot always comes
/// through here. The resize is a separate decision: `resizeToContent` changes viewport-relative
/// CSS and lazy-loading thresholds, so turning screenshots on must not turn it on. Measured
/// before the split, the same page reported a 500x645 viewport with screenshots off and 756x469
/// with them on, while `resizeToContent` was false in both.
pub async fn render_over_devtools(
    cfg: &crate::config::SpiderConfig,
    url: &str,
    screenshot_to: Option<&Path>,
) -> RenderResult {
    let browser = match crate::cdp::Browser::launch().await {
        Ok(b) => b,
        Err(e) => {
            return RenderResult {
                error: Some(e),
                ..Default::default()
            }
        }
    };
    let mut target = match browser.open(url).await {
        Ok(t) => t,
        Err(e) => {
            return RenderResult {
                error: Some(e),
                ..Default::default()
            };
        }
    };
    let settle = match cfg.render_wait_mode {
        crate::config::RenderWaitMode::PageLoad => 0,
        crate::config::RenderWaitMode::FixedTimeout
        | crate::config::RenderWaitMode::NetworkIdle => cfg.ajax_timeout_millis.min(30_000),
    };
    // The viewport goes on before navigation. Applied afterwards it is too late: a page's own
    // script has already run against the old metrics, which is why a configured 500x645 reported
    // `inner=756x469` while the emulation itself had worked. `isMobile`, `touchEnabled` and
    // `deviceScaleFactor` belong to the viewport too; they were read from the profile and never
    // applied, so a mobile crawl rendered at the desktop defaults.
    let configured = Viewport::from_config(cfg);
    if let Err(e) = apply_viewport(&mut target, &configured).await {
        // A viewport that cannot be set is worth reporting: the page then renders at whatever
        // the browser chose, and a layout-dependent finding would be about that instead.
        target.close().await;
        return RenderResult {
            error: Some(format!("viewport: {e}")),
            ..Default::default()
        };
    }
    if let Err(e) = target.goto(url, settle).await {
        target.close().await;
        return RenderResult {
            error: Some(e),
            ..Default::default()
        };
    }
    // `resizeToContent` is the only thing that changes the height, and it needs the parsed
    // document, so it runs after the load. The capture is unaffected either way, because
    // `Page.captureScreenshot` already passes `captureBeyondViewport: true`; what changes is the
    // layout metrics the page reports (viewport-relative CSS, lazy-loading thresholds).
    if cfg.render_window.resize_to_content {
        // A resize that fails is a setting that did not take effect. Swallowing it here left
        // `resizeToContent` silently faked: measured with a forced failure, the result carried no
        // error and the engine viewport stayed at the configured 500x645, which reads exactly
        // like a render where the setting was honoured on a short page.
        if let Err(e) = resize_checked(&mut target, &configured).await {
            let html = target.html().await;
            target.close().await;
            return after_resize(html, Err(e));
        }
    }
    let observed_viewport = read_observed_viewport(&mut target).await;
    let mut result = RenderResult {
        html: target.html().await,
        observed: observed_viewport,
        ..Default::default()
    };
    if let Some(path) = screenshot_to {
        if let Ok(bytes) = target.screenshot().await {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, &bytes);
            result.screenshot = Some(bytes);
        }
    }
    if cfg.enable_console_log {
        for (level, text) in target.console_messages() {
            match level.as_str() {
                "error" | "assert" => result.errors.push(text),
                "warning" | "warn" => result.warnings.push(text),
                "info" => result.info.push(text),
                "debug" => result.debug.push(text),
                _ => result.console.push(text),
            }
        }
    }
    target.close().await;
    // `Browser` kills its child on drop; keeping the binding alive until here is what stops the
    // browser being torn down before the target is read.
    drop(browser);
    result
}

/// What a rendered page observed about its own viewport.
///
/// Read from the document's runtime (`innerWidth`, `devicePixelRatio`, touch support) rather than
/// inferred from DevTools metrics, so each field is something the page itself could have branched
/// on. There is deliberately no `mobile` field: DevTools exposes no way to read an emulated mobile
/// flag back, and reporting the configured value would just restate the input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObservedViewport {
    pub width: u32,
    pub height: u32,
    pub device_pixel_ratio: f32,
    /// Whether the document has touch support, which is what `touchEnabled` emulation produces.
    pub touch: bool,
}

/// The viewport a crawl configured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub device_scale_factor: f32,
    pub mobile: bool,
    pub touch: bool,
}

impl Viewport {
    pub fn from_config(cfg: &crate::config::SpiderConfig) -> Viewport {
        let w = &cfg.render_window;
        Viewport {
            width: w.width,
            height: w.height,
            device_scale_factor: w.scaling_factor,
            mobile: w.mobile,
            touch: w.touch,
        }
    }
}

/// Apply the configured viewport, leaving it at the configured size.
pub async fn apply_viewport(
    target: &mut crate::cdp::Target,
    viewport: &Viewport,
) -> Result<(), String> {
    target
        .send(
            "Emulation.setDeviceMetricsOverride",
            serde_json::json!({
                "width": viewport.width,
                "height": viewport.height,
                "deviceScaleFactor": viewport.device_scale_factor,
                "mobile": viewport.mobile,
            }),
        )
        .await?;
    target
        .send(
            "Emulation.setTouchEmulationEnabled",
            serde_json::json!({"enabled": viewport.touch}),
        )
        .await?;
    Ok(())
}

/// The render result that follows a `resizeToContent` attempt.
///
/// This was an inline `let _ =` and the failure vanished; it is a named function now so the
/// branch is assertable without a browser that can be made to fail - Chrome always reports a
/// content height, so a live render never reaches it.
pub fn after_resize(html: String, outcome: Result<u32, String>) -> RenderResult {
    match outcome {
        Ok(_height) => RenderResult {
            html,
            ..Default::default()
        },
        Err(e) => RenderResult {
            html,
            error: Some(e),
            ..Default::default()
        },
    }
}

/// Resize, mapping a failure to the message the render reports.
///
/// This is the branch that used to discard the error. It is one function so the failure mapping
/// is not buried in the middle of `render_over_devtools`, where a live browser can never reach it.
pub async fn resize_checked(
    target: &mut crate::cdp::Target,
    viewport: &Viewport,
) -> Result<u32, String> {
    resize_to_content_with(target, viewport, viewport.width)
        .await
        .map_err(|e| resize_error(&e))
}

/// The message a failed `resizeToContent` becomes.
///
/// Named and separated so the mapping is assertable: a discarded failure made the setting
/// silently faked, and the branch that produces it cannot be reached from a live browser.
pub fn resize_error(cause: &str) -> String {
    format!("resizeToContent: {cause}")
}

/// Read back the viewport the engine is using.
///
/// `Page.getLayoutMetrics` reports it from the renderer's point of view, so it reflects an
/// emulation override whether the override came from the configured size or from a resize.
/// Read the viewport the document itself observed.
///
/// The page is asked rather than the DevTools metrics being reinterpreted: `cssVisualViewport`
/// carries the pinch-zoom scale, not the device pixel ratio, and has no notion of touch. Asking
/// the document is also the only way to see what its own script saw.
pub async fn read_observed_viewport(target: &mut crate::cdp::Target) -> Option<ObservedViewport> {
    let value = target
        .evaluate(
            "({w: innerWidth, h: innerHeight, d: devicePixelRatio, t: 'ontouchstart' in window})",
        )
        .await
        .ok()?;
    Some(ObservedViewport {
        width: value.get("w")?.as_f64()? as u32,
        height: value.get("h")?.as_f64()? as u32,
        device_pixel_ratio: value.get("d")?.as_f64()? as f32,
        touch: value.get("t")?.as_bool()?,
    })
}

/// Resize the viewport to the document's full height, as `resizeToContent` asks.
///
/// Chrome's `--dump-dom` one-shot mode cannot do this: the height is only known once the
/// document has been parsed. This runs over an open DevTools target instead.
pub async fn resize_to_content_with(
    target: &mut crate::cdp::Target,
    viewport: &Viewport,
    width: u32,
) -> Result<u32, String> {
    let metrics = target
        .send("Page.getLayoutMetrics", serde_json::json!({}))
        .await?;
    let height = metrics
        .get("cssContentSize")
        .or_else(|| metrics.get("contentSize"))
        .and_then(|v| v.get("height"))
        .and_then(|v| v.as_f64())
        .map(|h| h.ceil() as u32)
        .unwrap_or(0);
    if height == 0 {
        return Err("the page reported no content height".into());
    }
    target
        .send(
            "Emulation.setDeviceMetricsOverride",
            serde_json::json!({
                "width": width,
                "height": height,
                "deviceScaleFactor": viewport.device_scale_factor,
                "mobile": viewport.mobile,
            }),
        )
        .await?;
    Ok(height)
}

/// The Chrome switches implied by `renderWaitMode` and `resizeToContent`.
///
/// FIXED_TIMEOUT and NETWORK_IDLE give the page `ajaxTimeoutMillis` to settle, which is what
/// Chrome's virtual time budget means. PAGE_LOAD must not pass the switch at all: a budget of 0
/// does not mean "capture at the load event", it parks the renderer and the whole capture times
/// out. `resizeToContent` keeps the device scale at 1 so the measured content height is the
/// pixel height; the resize itself needs the measured height and runs over DevTools.
pub fn wait_mode_args(cfg: &crate::config::SpiderConfig) -> Vec<String> {
    let mut args = Vec::new();
    match cfg.render_wait_mode {
        crate::config::RenderWaitMode::PageLoad => {}
        crate::config::RenderWaitMode::FixedTimeout
        | crate::config::RenderWaitMode::NetworkIdle => {
            args.push(format!(
                "--virtual-time-budget={}",
                cfg.ajax_timeout_millis.min(30_000)
            ));
        }
    }
    if cfg.render_window.resize_to_content {
        args.push("--force-device-scale-factor=1".into());
    }
    args
}

#[cfg(test)]
mod wait_mode_tests {
    use super::*;
    use crate::config::{RenderWaitMode, SpiderConfig};

    #[test]
    fn page_load_passes_no_virtual_time_budget() {
        let cfg = SpiderConfig {
            render_wait_mode: RenderWaitMode::PageLoad,
            ..SpiderConfig::default()
        };
        let args = wait_mode_args(&cfg);
        assert!(
            !args.iter().any(|a| a.starts_with("--virtual-time-budget")),
            "PAGE_LOAD passed a virtual time budget: {args:?}"
        );
    }

    #[test]
    fn the_timed_modes_pass_the_configured_budget() {
        for mode in [RenderWaitMode::FixedTimeout, RenderWaitMode::NetworkIdle] {
            let cfg = SpiderConfig {
                render_wait_mode: mode,
                ajax_timeout_millis: 2_500,
                ..SpiderConfig::default()
            };
            assert!(
                wait_mode_args(&cfg).contains(&"--virtual-time-budget=2500".to_string()),
                "{mode:?} did not pass its budget"
            );
        }
    }

    #[test]
    fn resize_to_content_pins_the_device_scale() {
        let mut cfg = SpiderConfig::default();
        // `RenderWindow::default()` matches `RenderWindowSize.GOOGLEBOT_MOBILE`
        // (`resizeToContent = true`); verify toggling it off drops the flag and turning it on
        // restores `--force-device-scale-factor=1`.
        cfg.render_window.resize_to_content = false;
        assert!(!wait_mode_args(&cfg)
            .iter()
            .any(|a| a.contains("device-scale-factor")));
        cfg.render_window.resize_to_content = true;
        assert!(
            wait_mode_args(&cfg).contains(&"--force-device-scale-factor=1".to_string()),
            "resizeToContent did not pin the scale"
        );
    }
}
