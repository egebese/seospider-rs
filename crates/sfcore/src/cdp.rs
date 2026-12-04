//! Browser automation over the Chrome DevTools Protocol.
//!
//! The original renders pages in a bundled Chromium and runs axe-core inside the page
//! (`seo/spider/spider/b/a/id556384947` injects `/axe-core/axe.min.js` then calls
//! `axe.run({runOnly: rules})`). This module does the same against an installed Chrome:
//! launch headless, open a target, navigate, inject, evaluate, screenshot.

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone, Default)]
pub struct Rendered {
    pub html: String,
    pub console: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
    pub debug: Vec<String>,
    pub screenshot: Option<Vec<u8>>,
    pub error: Option<String>,
}

/// Resolve the `SF_CHROME` override.
///
/// Returns `Some(Some(path))` when the override names an existing binary, `Some(None)` when
/// the override is set but points nowhere — that is "there is no browser", not "look
/// elsewhere" — and `None` when the override is unset or empty, so the caller falls back to
/// the other environment variables and the platform candidates.
///
/// Kept pure so the decision can be tested without mutating process environment.
fn resolve_chrome_override(value: &str) -> Option<Option<PathBuf>> {
    if value.trim().is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    Some(if path.exists() { Some(path) } else { None })
}

pub fn find_chrome() -> Option<PathBuf> {
    // `SF_CHROME` is this project's explicit override, so it is authoritative: if it is set
    // to a path that does not exist, that is "there is no browser", not "look elsewhere".
    // Falling through here used to make a broken override silently pick up whatever Chrome
    // happened to be installed, which hid the failure and made the skip path untestable.
    if let Ok(p) = std::env::var("SF_CHROME") {
        if let Some(resolved) = resolve_chrome_override(&p) {
            return resolved;
        }
    }
    // Then the variables the common CI actions set: browser-actions/setup-chrome exports
    // CHROME_PATH and installs under the toolcache, and Puppeteer/Playwright export
    // GOOGLE_CHROME_BIN / CHROME_BIN. Without these the CI matrix test would find no browser
    // and skip, leaving a green build that proves nothing.
    for key in [
        "CHROME_PATH",
        "GOOGLE_CHROME_BIN",
        "CHROME_BIN",
        "CHROMIUM_BIN",
    ] {
        if let Ok(p) = std::env::var(key) {
            let path = PathBuf::from(p);
            if path.exists() {
                return Some(path);
            }
        }
    }
    for candidate in [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome-stable",
        "/snap/bin/chromium",
    ] {
        if Path::new(candidate).exists() {
            return Some(PathBuf::from(candidate));
        }
    }
    None
}

fn free_port() -> Option<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    drop(listener);
    Some(port)
}

/// A headless Chrome process driven over CDP. Drop kills it and removes the profile.
pub struct Browser {
    child: Option<tokio::process::Child>,
    pub http_base: String,
    user_data: PathBuf,
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
            // Chrome keeps writing into its profile directory while it shuts down, so removing it
            // straight after the signal leaves a partly deleted tree behind - that is where the
            // stray `sf-cdp-*` directories came from. Wait for the process to go, then remove
            // what is left, retrying briefly because the last handles close just after exit.
            let _ = child.try_wait();
            for _ in 0..20 {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            for attempt in 0..10 {
                match std::fs::remove_dir_all(&self.user_data) {
                    Ok(()) => break,
                    Err(_) if attempt < 9 => {
                        std::thread::sleep(std::time::Duration::from_millis(50))
                    }
                    Err(_) => break,
                }
            }
        }
    }
}

/// The profile directory name a launch uses, exposed for the uniqueness test.
pub fn launch_profile_name_for_test() -> String {
    profile_name()
}

/// Whether a launch failure is the port race a fresh port fixes, exposed for the retry test.
pub fn is_port_race_for_test(message: &str) -> bool {
    is_port_race(message)
}

/// The profile directory name for one launch: unique per launch, not per moment.
fn profile_name() -> String {
    format!(
        "sf-cdp-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0),
        LAUNCH_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

/// Whether a launch failure is the port race a fresh port fixes.
///
/// The endpoint not coming up is the shape of that race: Chrome lost the bind. A browser that
/// could not be spawned, or a path that is not a browser, fails before any port matters and
/// would only burn the timeout again.
fn is_port_race(message: &str) -> bool {
    message.contains("DevTools endpoint did not start")
        || message.contains("Address already in use")
        || message.contains("bind")
}

/// Distinguishes concurrent launches inside one process.
static LAUNCH_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn read_stderr_tail(path: &Path) -> String {
    let tail = std::fs::read_to_string(path).unwrap_or_default();
    let tail: Vec<&str> = tail.lines().rev().take(8).collect();
    let tail: Vec<&str> = tail.into_iter().rev().collect();
    tail.join("\n")
}

impl Browser {
    pub async fn launch() -> Result<Browser, String> {
        // Retry only the race that a fresh port can fix. `free_port` closes its probe socket
        // before Chrome binds, so two crawls starting at the same moment can pick the same port,
        // and that is not a test artefact: a caller running two crawls hits it too.
        //
        // Everything else is retried only if it is cheap to redo. Retrying an unusable browser
        // path, or a Chrome that exits immediately, spent the full endpoint timeout three times
        // over - up to 90s to report a fault that was already certain.
        let mut last = String::new();
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(100 * attempt as u64)).await;
            }
            match Self::launch_once().await {
                Ok(browser) => return Ok(browser),
                Err(e) => {
                    let retryable = is_port_race(&e);
                    last = e;
                    if !retryable {
                        return Err(last);
                    }
                }
            }
        }
        Err(last)
    }

    async fn launch_once() -> Result<Browser, String> {
        let chrome = find_chrome().ok_or_else(|| {
            "no Chrome/Chromium found; install Google Chrome or set SF_CHROME".to_string()
        })?;
        let port = free_port().ok_or_else(|| "no free TCP port".to_string())?;
        // The name must be unique per launch, not per moment. `{pid}-{millis}` collided for
        // every concurrent launch in one process: measured, 200 simultaneous calls produced 199
        // duplicate names, so the second Chrome was handed the first one's profile directory and
        // refused to start. An atomic counter cannot collide, and the timestamp keeps two
        // processes with the same pid apart across a reboot.
        let user_data = std::env::temp_dir().join(profile_name());
        let _ = std::fs::create_dir_all(&user_data);
        // Keep Chrome's stderr: when the endpoint never comes up, "did not start" alone is
        // useless. The tail of this file is included in the error.
        let stderr_path = user_data.join("chrome-stderr.log");
        let stderr_file = std::fs::File::create(&stderr_path).ok();
        let no_sandbox = no_sandbox_requested();
        if no_sandbox {
            eprintln!(
                "warning: Chrome sandbox disabled by SF_CHROME_NO_SANDBOX; use this only in a \
                 container or CI, never while crawling untrusted sites"
            );
        }
        let child = tokio::process::Command::new(&chrome)
            .args(chrome_args(port, &user_data, no_sandbox))
            .stdout(Stdio::null())
            .stderr(match stderr_file {
                Some(f) => Stdio::from(f),
                None => Stdio::null(),
            })
            .spawn()
            .map_err(|e| format!("launch {}: {e}", chrome.display()))?;
        let mut browser = Browser {
            child: Some(child),
            http_base: format!("http://127.0.0.1:{port}"),
            user_data,
        };
        // A cold CI runner needs far longer than a warm laptop; 30s is still bounded.
        for _ in 0..600 {
            if devtools_ready(&browser.http_base).await {
                return Ok(browser);
            }
            if let Some(child) = browser.child.as_mut() {
                if let Ok(Some(status)) = child.try_wait() {
                    let tail = read_stderr_tail(&stderr_path);
                    return Err(format!(
                        "{} exited with {status} before DevTools started; said:\n{tail}",
                        chrome.display(),
                    ));
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let tail = read_stderr_tail(&stderr_path);
        Err(format!(
            "Chrome DevTools endpoint did not start on port {port}; {} said:\n{tail}",
            chrome.display(),
        ))
    }

    pub async fn open(&self, url: &str) -> Result<Target, String> {
        let encoded =
            percent_encoding::utf8_percent_encode(url, percent_encoding::NON_ALPHANUMERIC);
        let body = reqwest::Client::new()
            .put(format!("{}/json/new?{encoded}", self.http_base))
            .send()
            .await
            .map_err(|e| format!("create target: {e}"))?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_str(&body).map_err(|e| format!("bad target: {e}"))?;
        let ws = value
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "target had no webSocketDebuggerUrl".to_string())?
            .to_string();
        Target::connect(&ws).await
    }
}

async fn devtools_ready(base: &str) -> bool {
    reqwest::Client::new()
        .get(format!("{base}/json/version"))
        .timeout(Duration::from_millis(500))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// One CDP connection to one page target.
pub struct Target {
    ws: Ws,
    next_id: u32,
    events: Vec<Value>,
}

impl Target {
    async fn connect(ws_url: &str) -> Result<Target, String> {
        let (ws, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| format!("cdp connect: {e}"))?;
        Ok(Target {
            ws,
            next_id: 1,
            events: Vec::new(),
        })
    }

    async fn read_frame(&mut self, timeout: Duration) -> Result<Value, String> {
        let frame = tokio::time::timeout(timeout, self.ws.next())
            .await
            .map_err(|_| "cdp timeout".to_string())?
            .ok_or_else(|| "cdp socket closed".to_string())?
            .map_err(|e| format!("cdp frame: {e}"))?;
        match frame {
            Message::Text(t) => serde_json::from_str(&t).map_err(|e| format!("cdp json: {e}")),
            Message::Close(_) => Err("cdp closed".into()),
            _ => Err("cdp non-text frame".into()),
        }
    }

    /// Send a command and wait for its reply, buffering any events that arrive first.
    pub async fn send(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let message = serde_json::json!({"id": id, "method": method, "params": params});
        self.ws
            .send(Message::Text(message.to_string()))
            .await
            .map_err(|e| format!("cdp send: {e}"))?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(format!("cdp timeout waiting for {method}"));
            }
            let value = self.read_frame(remaining).await?;
            if value.get("id").and_then(|v| v.as_u64()) == Some(id as u64) {
                if let Some(err) = value.get("error") {
                    return Err(format!("cdp {method}: {err}"));
                }
                return Ok(value.get("result").cloned().unwrap_or(Value::Null));
            }
            self.events.push(value);
        }
    }

    /// Evaluate a page expression (awaiting promises) and return its value.
    pub async fn evaluate(&mut self, expression: &str) -> Result<Value, String> {
        let result = self
            .send(
                "Runtime.evaluate",
                serde_json::json!({
                    "expression": expression,
                    "awaitPromise": true,
                    "returnByValue": true,
                    "userGesture": true,
                    "timeout": 90_000
                }),
            )
            .await?;
        if let Some(exc) = result.get("exceptionDetails") {
            let text = exc
                .pointer("/exception/description")
                .and_then(|v| v.as_str())
                .or_else(|| exc.get("text").and_then(|v| v.as_str()))
                .unwrap_or("page threw");
            return Err(format!("page error: {text}"));
        }
        Ok(result
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null))
    }

    /// Navigate and wait for the load event, then settle for `settle_ms`.
    pub async fn goto(&mut self, url: &str, settle_ms: u64) -> Result<(), String> {
        self.send("Page.enable", Value::Null).await?;
        self.send("Runtime.enable", Value::Null).await?;
        self.send("Log.enable", Value::Null).await.ok();
        // `Page.navigate` answers with `errorText` when it could not reach the URL. Ignoring it
        // made an unreachable host look like a successful render: Chrome then shows its own
        // "this site cannot be reached" page, and that became the page's DOM with no error, so a
        // broken crawl reported clean HTML.
        let navigation = self
            .send("Page.navigate", serde_json::json!({"url": url}))
            .await?;
        if let Some(error) = navigation.get("errorText").and_then(|v| v.as_str()) {
            return Err(format!("navigation failed: {error}"));
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(45);
        loop {
            if let Some(pos) = self.events.iter().position(|e| {
                e.get("method").and_then(|m| m.as_str()) == Some("Page.loadEventFired")
            }) {
                self.events.remove(pos);
                break;
            }
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let value = self
                .read_frame(remaining.min(Duration::from_millis(250)))
                .await;
            match value {
                Ok(v) => self.events.push(v),
                Err(e) if e.starts_with("cdp timeout") => continue,
                Err(e) => return Err(e),
            }
        }
        if settle_ms > 0 {
            tokio::time::sleep(Duration::from_millis(settle_ms)).await;
        }
        Ok(())
    }

    pub async fn html(&mut self) -> String {
        self.evaluate("document.documentElement.outerHTML")
            .await
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    pub async fn screenshot(&mut self) -> Result<Vec<u8>, String> {
        let result = self
            .send(
                "Page.captureScreenshot",
                serde_json::json!({"format": "png", "captureBeyondViewport": true}),
            )
            .await?;
        let data = result
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "no screenshot data".to_string())?;
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| e.to_string())
    }

    /// Console messages and uncaught exceptions, in arrival order.
    pub fn console_messages(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for event in &self.events {
            match event.get("method").and_then(|m| m.as_str()) {
                Some("Runtime.consoleAPICalled") => {
                    let level = event
                        .pointer("/params/type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("log")
                        .to_string();
                    let text = event
                        .pointer("/params/args")
                        .and_then(|a| a.as_array())
                        .map(|args| {
                            args.iter()
                                .map(|a| {
                                    a.get("value")
                                        .map(|v| {
                                            v.as_str()
                                                .map(|s| s.to_string())
                                                .unwrap_or_else(|| v.to_string())
                                        })
                                        .or_else(|| {
                                            a.get("description")
                                                .and_then(|d| d.as_str())
                                                .map(|s| s.to_string())
                                        })
                                        .unwrap_or_default()
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    out.push((level, text));
                }
                Some("Runtime.exceptionThrown") => {
                    let text = event
                        .pointer("/params/exceptionDetails/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("exception");
                    let desc = event
                        .pointer("/params/exceptionDetails/exception/description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    out.push(("error".into(), format!("{text} {desc}").trim().to_string()));
                }
                Some("Log.entryAdded") => {
                    let level = event
                        .pointer("/params/entry/level")
                        .and_then(|v| v.as_str())
                        .unwrap_or("info")
                        .to_string();
                    let text = event
                        .pointer("/params/entry/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    out.push((level, text));
                }
                _ => {}
            }
        }
        out
    }

    pub async fn close(mut self) {
        let _ = self.send("Page.close", Value::Null).await;
    }
}

/// Inject axe-core and run `rule_ids` over the document.
/// Returns `ruleId -> target selectors` for every violation.
pub async fn run_axe(
    target: &mut Target,
    axe_source: &str,
    rule_ids: &[String],
) -> Result<HashMap<String, Vec<String>>, String> {
    // Inject once per page; guard against re-definition when several pages share a target.
    if target
        .evaluate("typeof axe === 'undefined'")
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
    {
        target.evaluate(axe_source).await?;
    }
    let rules_json = serde_json::to_string(rule_ids).unwrap_or_else(|_| "[]".into());
    let script = format!(
        r#"(async function(){{
  const rules = {rules_json};
  // Four of the Spider's mapped rules ship as `enabled: false` in axe (colour-contrast-
  // enhanced, meta-refresh-no-exceptions, identical-links-same-purpose, landmark-
  // complementary-is-top-level). `runOnly` keeps them in the run but does not switch them on,
  // so they would never report. Enabling them here is what makes those filters reachable.
  const config = {{runOnly: {{type: 'rule', values: rules}}, rules: {{}}}};
  for (const id of rules) {{ config.rules[id] = {{enabled: true}}; }}
  const result = await axe.run(document, config);
  const out = {{}};
  for (const v of result.violations) {{
    out[v.id] = v.nodes.slice(0, 50).map(function(n) {{
      return (n.target && n.target.join(' ')) || '';
    }});
  }}
  return JSON.stringify(out);
}})()"#
    );
    let value = target.evaluate(&script).await?;
    let text = value.as_str().unwrap_or("{}");
    let parsed: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    if let Some(map) = parsed.as_object() {
        for (rule, targets) in map {
            out.insert(
                rule.clone(),
                targets
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
            );
        }
    }
    Ok(out)
}

/// Render a URL: HTML, console output, optional screenshot.
pub async fn render_page(
    browser: &Browser,
    url: &str,
    wait_ms: u64,
    screenshot: bool,
    console: bool,
) -> Result<Rendered, String> {
    let mut target = browser.open(url).await?;
    target.goto(url, wait_ms).await?;
    let mut out = Rendered {
        html: target.html().await,
        ..Default::default()
    };
    if console {
        for (level, text) in target.console_messages() {
            match level.as_str() {
                "error" | "assert" => out.errors.push(text),
                "warning" | "warn" => out.warnings.push(text),
                "info" => out.info.push(text),
                "debug" => out.debug.push(text),
                _ => out.console.push(text),
            }
        }
    }
    if screenshot {
        out.screenshot = target.screenshot().await.ok();
    }
    target.close().await;
    Ok(out)
}

/// Convenience for one-off renders (launches its own browser).
pub async fn render_once(url: &str, wait_ms: u64) -> Result<Rendered, String> {
    let browser = Browser::launch().await?;
    render_page(&browser, url, wait_ms, false, true).await
}

pub async fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|e| e.to_string())?;
    file.write_all(bytes).await.map_err(|e| e.to_string())
}

pub async fn read_text(path: &Path) -> Result<String, String> {
    tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Treat an environment value as an explicit boolean opt-in.
/// Whether `SF_CHROME_NO_SANDBOX` asks for Chrome's sandbox to be turned off.
///
/// Both browser paths read it: the DevTools one and the one-shot `--dump-dom` render. It was
/// only consulted on the CDP path, so a container that cannot initialise the sandbox rendered
/// nothing on the other path - and RENDER mode fell back to the served bytes.
pub fn no_sandbox_requested() -> bool {
    env_truthy(std::env::var("SF_CHROME_NO_SANDBOX").ok().as_deref())
}

fn env_truthy(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim),
        Some("1") | Some("true") | Some("TRUE") | Some("yes") | Some("YES")
    )
}

/// Headless Chrome arguments.
///
/// The renderer sandbox is the main barrier between a hostile page and the machine, so it
/// stays on by default. Some container runtimes cannot initialise the user-namespace sandbox
/// and the DevTools port then never opens; that case must opt in explicitly, and only the
/// accessibility CI job does.
///
/// Pure so both paths can be asserted without launching anything.
fn chrome_args(port: u16, user_data: &std::path::Path, no_sandbox: bool) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--headless=new".into(),
        "--disable-gpu".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-dev-shm-usage".into(),
        "--disable-extensions".into(),
        "--mute-audio".into(),
        "--hide-scrollbars".into(),
    ];
    if no_sandbox {
        args.push("--no-sandbox".into());
        args.push("--disable-setuid-sandbox".into());
    }
    args.push(format!("--remote-debugging-port={port}"));
    args.push(format!("--user-data-dir={}", user_data.display()));
    args.push("about:blank".into());
    args
}

#[cfg(test)]
mod chrome_tests {
    use super::resolve_chrome_override;
    use std::path::PathBuf;

    #[test]
    fn the_sandbox_stays_on_by_default() {
        let args = super::chrome_args(9222, std::path::Path::new("/tmp/p"), false);
        assert!(
            !args.iter().any(|a| a == "--no-sandbox"),
            "the renderer sandbox must stay enabled: {args:?}"
        );
        assert!(
            !args.iter().any(|a| a == "--disable-setuid-sandbox"),
            "the setuid sandbox must stay enabled: {args:?}"
        );
        assert!(args.iter().any(|a| a == "--headless=new"));
        assert!(args.iter().any(|a| a == "--remote-debugging-port=9222"));
        assert!(args.iter().any(|a| a == "--user-data-dir=/tmp/p"));
        assert_eq!(args.last().map(String::as_str), Some("about:blank"));
    }

    #[test]
    fn the_sandbox_is_disabled_only_on_explicit_opt_in() {
        let args = super::chrome_args(9222, std::path::Path::new("/tmp/p"), true);
        assert!(args.iter().any(|a| a == "--no-sandbox"));
        assert!(args.iter().any(|a| a == "--disable-setuid-sandbox"));
    }

    #[test]
    fn the_opt_in_accepts_only_explicit_true_values() {
        for yes in ["1", "true", "TRUE", "yes", "YES", " true "] {
            assert!(
                super::env_truthy(Some(yes)),
                "{yes} should enable the opt-in"
            );
        }
        for no in ["", "0", "false", "no", "off", "trueish"] {
            assert!(!super::env_truthy(Some(no)), "{no} must not enable it");
        }
        assert!(!super::env_truthy(None));
    }

    #[test]
    fn an_empty_override_falls_through() {
        assert_eq!(resolve_chrome_override(""), None);
        assert_eq!(resolve_chrome_override("   "), None);
    }

    #[test]
    fn an_existing_override_wins() {
        let exe = std::env::current_exe().expect("current exe");
        let resolved = resolve_chrome_override(exe.to_str().unwrap());
        assert_eq!(resolved, Some(Some(exe)));
    }

    #[test]
    fn a_broken_override_means_no_browser_instead_of_looking_elsewhere() {
        // The regression this locks: a broken override used to fall through to whatever
        // Chrome happened to be installed, which hid the misconfiguration and made the CI
        // skip path impossible to exercise.
        let missing = PathBuf::from("/nonexistent/definitely-not-chrome");
        assert_eq!(
            resolve_chrome_override("/nonexistent/definitely-not-chrome"),
            Some(None)
        );
        assert!(!missing.exists());
    }
}
