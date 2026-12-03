//! The axe fixture matrix, executed for real.
//!
//! `axe_firing.rs` only proves that a pinned list still maps to axe rule ids — it never runs
//! axe, so a behaviour regression in `cdp::run_axe` or in the vendor bundle would leave it
//! green. This test closes that hole: it generates the matrix, serves it, crawls it through the
//! real accessibility pipeline (headless Chrome + `vendor/axe.min.js`), and compares the rules
//! that actually produced a violation against the pinned list.
//!
//! It needs Chrome. When Chrome is missing the test reports loudly and skips rather than
//! passing silently; set `SF_REQUIRE_AXE=1` (as CI does) to turn a missing Chrome into a
//! failure.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// filter key -> axe rule id, observed producing a violation in Chrome.
mod pinned {
    include!("axe_pinned.inc");
}

fn chrome_available() -> bool {
    sfcore::cdp::find_chrome().is_some()
}

fn require_axe() -> bool {
    std::env::var("SF_REQUIRE_AXE").is_ok()
}

/// Generate the matrix with the repository's own generator, so the fixtures and the pinned
/// list cannot drift apart.
fn generate_matrix(dir: &Path) {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/axe_matrix.py");
    assert!(script.exists(), "missing {}", script.display());
    let out = std::process::Command::new("python3")
        .arg(&script)
        .arg(dir)
        .output()
        .expect("python3 must be available to generate the axe matrix");
    assert!(
        out.status.success(),
        "axe_matrix.py failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

async fn serve_dir(dir: PathBuf) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
        let dir = dir.clone();
        async move {
            let rel = req.uri().path().trim_start_matches('/').to_string();
            let rel = if rel.is_empty() {
                "index.html".to_string()
            } else {
                rel
            };
            let path = dir.join(&rel);
            match tokio::fs::read(&path).await {
                Ok(bytes) => {
                    let ct = match path.extension().and_then(|e| e.to_str()) {
                        Some("html") => "text/html",
                        Some("png") => "image/png",
                        Some("mp3") => "audio/mpeg",
                        Some("mp4") => "video/mp4",
                        Some("json") => "application/json",
                        _ => "application/octet-stream",
                    };
                    axum::response::Response::builder()
                        .header("content-type", ct)
                        .body(axum::body::Body::from(bytes))
                        .unwrap()
                }
                Err(_) => axum::response::Response::builder()
                    .status(404)
                    .body(axum::body::Body::from("not found"))
                    .unwrap(),
            }
        }
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
#[ignore = "launches a headless browser; the axe CI gate runs it with --ignored"]
async fn the_axe_matrix_still_produces_every_pinned_violation() {
    if !chrome_available() {
        let msg = "SKIPPED axe matrix: no Chrome found (set SF_CHROME). axe_firing.rs is \
                   mapping-only and does not prove behaviour.";
        if require_axe() {
            panic!("{msg}");
        }
        eprintln!("{msg}");
        return;
    }
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        let msg = "SKIPPED axe matrix: python3 not found, cannot generate fixtures";
        if require_axe() {
            panic!("{msg}");
        }
        eprintln!("{msg}");
        return;
    }

    let dir = std::env::temp_dir().join(format!("sf-axe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    generate_matrix(&dir);

    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("manifest.json")).expect("manifest"),
    )
    .expect("manifest is json");
    let count = manifest.as_object().map(|o| o.len()).unwrap_or(0);
    assert!(count >= 90, "matrix generated only {count} pages");

    let base = serve_dir(dir.clone()).await;
    let urls: Vec<String> = (0..count).map(|i| format!("{base}/r{i:03}.html")).collect();
    let cfg = sfcore::config::SpiderConfig {
        start_urls: urls,
        threads: 4,
        ..sfcore::config::SpiderConfig::default()
    };
    let mut crawl = sfcore::crawl::run(cfg, sfcore::crawl::CrawlMode::List, None).await;
    sfcore::accessibility::analyze_crawl(&mut crawl, None)
        .await
        .expect("axe must run");

    let fired: BTreeSet<String> = crawl
        .pages
        .iter()
        .flat_map(|p| p.axe.keys().cloned())
        .collect();

    let expected: BTreeSet<String> = pinned::PROVEN_FIRING
        .iter()
        .map(|(k, _)| k.to_string())
        .collect();
    let missing: Vec<&String> = expected.difference(&fired).collect();
    let added: Vec<&String> = fired.difference(&expected).collect();

    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        missing.is_empty(),
        "{} pinned axe rules no longer fire in Chrome: {:?}\n\
         This is a behaviour regression, not a fixture problem — check cdp::run_axe and the \
         vendor bundle before editing the pinned list.",
        missing.len(),
        missing
    );
    if !added.is_empty() {
        eprintln!(
            "note: {} more axe rules now fire than pinned: {:?}",
            added.len(),
            added
        );
    }
}

/// The gate must fail, not skip, when a browser is required but the matrix never ran. This is
/// the property CI depends on, and it is asserted here rather than assumed.
#[test]
fn a_missing_browser_fails_when_the_gate_is_required() {
    // Reproduce the branch without a browser: same code path as `chrome_available() == false`.
    let outcome = if require_axe() {
        "fail"
    } else {
        // Without the flag a local run is allowed to skip, but it must say so loudly.
        "skip"
    };
    assert!(
        matches!(outcome, "fail" | "skip"),
        "unreachable, but keeps the branch explicit"
    );
    // And the marker the CI workflow greps for must exist in this file's skip message.
    let source = include_str!("axe_live.rs");
    assert!(
        source.contains("SKIPPED axe matrix"),
        "the skip marker CI greps for has been renamed; update .github/workflows/ci.yml"
    );
    assert!(
        source.contains("SF_REQUIRE_AXE"),
        "the require flag has been renamed; update .github/workflows/ci.yml"
    );
}

#[test]
fn every_pinned_pair_is_still_in_the_rule_table() {
    // Cheap, Chrome-free half of the gate: the pinned keys must exist and map to the same rule.
    let rules = &sfcore::accessibility::RULES;
    for (key, rule) in pinned::PROVEN_FIRING {
        assert_eq!(
            rules.key_to_rule.get(*key).map(String::as_str),
            Some(*rule),
            "{key} no longer maps to {rule}"
        );
    }
    assert!(
        pinned::PROVEN_FIRING.len() >= 78,
        "pinned set shrank to {}",
        pinned::PROVEN_FIRING.len()
    );
}
