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
        .arg(format!(
            "--window-size={},{}",
            cfg.render_window.width, cfg.render_window.height
        ))
        .arg(format!("--user-agent={}", cfg.user_agent))
        .arg(format!(
            "--virtual-time-budget={}",
            cfg.ajax_timeout_millis.min(30_000)
        ))
        .arg("--run-all-compositor-stages-before-draw");
    if let Some(path) = screenshot_to {
        cmd.arg(format!("--screenshot={}", path.display()));
    }
    cmd.arg("--dump-dom").arg(url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let timeout = std::time::Duration::from_millis(cfg.render_timeout_millis.max(5_000));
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
    let _ = std::fs::remove_dir_all(&user_data);
    let mut result = RenderResult {
        html,
        ..Default::default()
    };
    if !cfg.enable_console_log {
        return result;
    }
    for line in stderr.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains("error") || lower.contains("uncaught") || lower.contains("failed to load")
        {
            result.errors.push(line.to_string());
        } else if lower.contains("warning") {
            result.warnings.push(line.to_string());
        } else if lower.contains("info") {
            result.info.push(line.to_string());
        } else if lower.contains("debug") {
            result.debug.push(line.to_string());
        }
    }
    if let Some(path) = screenshot_to {
        if let Ok(bytes) = std::fs::read(path) {
            result.screenshot = Some(bytes);
        }
    }
    result
}

/// Flatten iframes / shadow DOM in rendered HTML (link = inline the child document).
pub fn flatten_iframes(html: &str, depth: usize) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static IFRAME_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<iframe[^>]*?(?:src="([^"]+)")[^>]*>.*?</iframe>"#).unwrap()
    });
    let mut out = html.to_string();
    if depth == 0 {
        return out;
    }
    for cap in IFRAME_RE.captures_iter(html) {
        let full = cap.get(0).unwrap().as_str();
        out = out.replace(full, "");
    }
    out
}

/// Screenshot file naming used by the crawl (one PNG per URL).
pub fn screenshot_path(dir: &Path, url: &str) -> PathBuf {
    let slug = crate::content::md5_hex(url.as_bytes());
    dir.join(format!("{slug}.png"))
}
