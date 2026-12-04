//! The three custom rule sets the distribution keeps beside `crawlConfig`.
//!
//! They live in their own config objects (`customExtractionConfig.filters`,
//! `customSearchConfig.searches`, `customJavaScriptConfig.jsSnippets`), not as flat crawl keys, so
//! reading only `crawlConfig` left every rule silently unconfigured: no error, no values.

use sfcore::config::{SearchMode, SearchScope, SnippetType, SpiderConfig};

fn profile(json: &str) -> SpiderConfig {
    let value: serde_json::Value = serde_json::from_str(json).expect("json");
    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file("profile.json", &value)
        .expect("merge");
    cfg
}

#[test]
fn the_three_custom_sections_load_from_a_profile() {
    let cfg = profile(
        r#"{
      "configVersion": "25.2.0",
      "crawlConfig": {"crawlerMode": "RENDER"},
      "customExtractionConfig": {"filters": [
        {"name": "Price", "extractionType": "CSSPATH", "expression": ".price"},
        {"name": "Bad", "extractionType": "XPATH", "expression": "//h1"}
      ]},
      "customSearchConfig": {"searches": [
        {"name": "Hrefs", "mode": "REGEX", "query": "href=", "scope": "HTML"},
        {"name": "Plain", "mode": "TEXT", "query": "sale", "caseSensitiveTextSearch": true}
      ]},
      "customJavaScriptConfig": {"jsSnippets": [
        {"type": "EXTRACTION", "javascript": "return document.title;"},
        {"type": "ACTION", "javascript": "document.body.click();"}
      ]}
    }"#,
    );
    assert_eq!(cfg.crawler_mode, sfcore::config::CrawlerMode::Render);
    assert_eq!(cfg.custom_extraction.len(), 2, "both extractors");
    assert_eq!(cfg.custom_extraction[0].name, "Price");
    assert_eq!(
        cfg.custom_extraction[0].extraction_type,
        sfcore::config::ExtractionType::CssPath,
        "the distribution spells a CSS selector CSSPATH"
    );
    assert_eq!(
        cfg.custom_extraction[1].extraction_type,
        sfcore::config::ExtractionType::Xpath
    );

    assert_eq!(cfg.custom_search.len(), 2);
    assert_eq!(
        cfg.custom_search[0].query, "href=",
        "the pattern is `query`"
    );
    assert_eq!(cfg.custom_search[0].mode, SearchMode::Regex);
    assert_eq!(cfg.custom_search[0].scope, SearchScope::Html);
    assert_eq!(cfg.custom_search[1].mode, SearchMode::Text);
    assert!(cfg.custom_search[1].case_sensitive);

    assert_eq!(cfg.custom_javascript.len(), 2);
    assert_eq!(cfg.custom_javascript[0].kind, SnippetType::Extraction);
    assert_eq!(
        cfg.custom_javascript[0].javascript,
        "return document.title;"
    );
    assert!(cfg.custom_javascript[0].enabled);
    assert_eq!(cfg.custom_javascript[1].kind, SnippetType::Action);
}

/// A profile that configures only custom rules is still a profile.
#[test]
fn a_profile_with_only_custom_sections_is_accepted() {
    let cfg = profile(
        r#"{"customSearchConfig": {"searches": [{"name": "X", "mode": "TEXT", "query": "a"}]}}"#,
    );
    assert_eq!(cfg.custom_search.len(), 1);
    assert_eq!(cfg.custom_search[0].query, "a");
}

/// A snippet without a name still gets its own column, and an action gets none.
#[test]
fn unnamed_snippets_get_numbered_columns_and_actions_get_none() {
    let cfg = profile(
        r#"{"customJavaScriptConfig": {"jsSnippets": [
          {"type": "EXTRACTION", "javascript": "return 1;"},
          {"type": "ACTION", "javascript": "void 0;"},
          {"type": "EXTRACTION", "javascript": "return 2;"}
        ]}}"#,
    );
    let columns = sfcore::exports::columns_for_tab("custom_javascript", &cfg);
    assert!(
        columns.iter().any(|c| c == "Custom JS 1"),
        "the first snippet's column: {columns:?}"
    );
    assert!(
        columns.iter().any(|c| c == "Custom JS 3"),
        "the third slot keeps its number: {columns:?}"
    );
    assert!(
        !columns.iter().any(|c| c.starts_with("Custom JS 2")),
        "an ACTION snippet has no column: {columns:?}"
    );
}

/// The custom JavaScript extractors run against the live page, and `seoSpider` works.
///
/// This is the only proof that the tab produces real values: the snippets are executed in Chrome
/// and their results must be the page's own, including the error channel the distribution's API
/// provides. Skipped only when no browser is installed.
#[tokio::test]
async fn custom_javascript_extractors_return_the_pages_own_values() {
    if sfcore::cdp::find_chrome().is_none() {
        eprintln!("SKIPPED custom_rules: no Chrome/Chromium found (set SF_CHROME)");
        return;
    }
    let body = r#"<!doctype html><html><head><title>Custom JS fixture title</title></head><body>
<a href="/a">1</a><a href="/b">2</a><a href="/c">3</a>
<script>window.__marker = 'runtime-value';</script>
</body></html>"#;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(move |_r: axum::extract::Request| async move {
        axum::response::Response::builder()
            .header("content-type", "text/html")
            .body(axum::body::Body::from(body))
            .unwrap()
    });
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let cfg = profile(
        r#"{"customJavaScriptConfig": {"jsSnippets": [
          {"type": "EXTRACTION", "javascript": "return seoSpider.data(document.querySelectorAll('a').length);"},
          {"type": "EXTRACTION", "javascript": "return document.title;"},
          {"type": "EXTRACTION", "javascript": "return seoSpider.data(window.__marker);"},
          {"type": "EXTRACTION", "javascript": "seoSpider.error('deliberate failure');"},
          {"type": "ACTION", "javascript": "document.body.dataset.acted = 'yes';"}
        ]}}"#,
    );
    let url = format!("http://{addr}/");
    let rendered = sfcore::render::render(&cfg, &url, None).await;
    assert!(
        rendered.error.is_none(),
        "the render itself failed: {:?}",
        rendered.error
    );

    let got = |k: &str| rendered.custom_js.get(k).cloned().unwrap_or_default();
    assert_eq!(got("Custom JS 1"), "3", "seoSpider.data carried the count");
    assert_eq!(got("Custom JS 2"), "Custom JS fixture title");
    assert_eq!(got("Custom JS 3"), "runtime-value");
    assert_eq!(
        got("Custom JS 4"),
        "ERROR: deliberate failure",
        "seoSpider.error is reported, not swallowed"
    );
    assert!(
        !rendered.custom_js.contains_key("Custom JS 5"),
        "an ACTION snippet has no column: {:?}",
        rendered.custom_js.keys().collect::<Vec<_>>()
    );
}

/// `performanceConfig` and `duplicateConfig` are sections of their own, not crawl keys.
///
/// A profile that set a rate limit or a duplicate threshold was read as if it had said nothing,
/// so the crawl ran at the defaults. The rate is a decimal: 2.5 requests per second is a rate a
/// profile can ask for, and rounding it to 2 would silently change the throttle.
#[test]
fn the_performance_and_duplicate_sections_apply() {
    let cfg = profile(
        r#"{
      "configVersion": "25.2.0",
      "crawlConfig": {"threads": 3},
      "performanceConfig": {
        "limitPerformance": true,
        "urlRequestsPerSecond": 2.5,
        "autoThrottleEnabled": false
      },
      "duplicateConfig": {"similarityThreshold": 92, "autoAnalyse": false}
    }"#,
    );
    assert_eq!(cfg.threads, 3, "crawlConfig still applies");
    assert_eq!(
        cfg.urls_per_second, 2.5,
        "the rate is a decimal, not rounded"
    );
    assert!(!cfg.auto_throttle_enabled);
    assert_eq!(cfg.near_duplicate_threshold, 92);
    assert!(!cfg.crawl_analysis, "autoAnalyse is the analysis switch");
}

/// A `crawlConfig` entry wins over the same setting in a section.
#[test]
fn an_explicit_crawl_setting_beats_the_section() {
    let cfg = profile(
        r#"{
      "crawlConfig": {"urlsPerSecond": 9},
      "performanceConfig": {"urlRequestsPerSecond": 1}
    }"#,
    );
    assert_eq!(
        cfg.urls_per_second, 9.0,
        "the explicit crawl setting is the one the user made"
    );
}

/// `contentConfig` is a section of its own, and `includeHiddenContent` changes the page text.
#[test]
fn the_content_section_applies_and_hidden_text_follows_it() {
    let html = r#"<html><body><p>visible words here</p>
        <div hidden>hidden words here</div>
        <span class="hidden">class name is not the attribute</span>
        <a data-hidden="x">data attribute is not the attribute</a></body></html>"#;
    let base = url::Url::parse("https://example.com/").unwrap();

    let without = sfcore::config::SpiderConfig {
        include_hidden_content: false,
        ..sfcore::config::SpiderConfig::default()
    };
    let ex = sfcore::extract::parse(html, &base, &without);
    assert!(
        !ex.text.contains("hidden words here"),
        "a hidden element is excluded when includeHiddenContent is false: {:?}",
        ex.text
    );
    assert!(
        ex.text.contains("class name is not the attribute"),
        "a class named hidden is not the attribute: {:?}",
        ex.text
    );
    assert!(
        ex.text.contains("data attribute is not the attribute"),
        "a data attribute is not the attribute: {:?}",
        ex.text
    );

    // `ContentConfig` defaults `mIncludeHiddenContent = true`.
    let with = sfcore::config::SpiderConfig::default();
    assert!(with.include_hidden_content);
    let ex = sfcore::extract::parse(html, &base, &with);
    assert!(
        ex.text.contains("hidden words here"),
        "includeHiddenContent keeps the hidden text: {:?}",
        ex.text
    );
}

#[test]
fn the_content_section_is_read_from_a_profile() {
    let cfg = profile(
        r#"{
      "contentConfig": {
        "includeHiddenContent": true,
        "soft404Phrases": ["out of stock", "page not found"]
      }
    }"#,
    );
    assert!(cfg.include_hidden_content);
    assert_eq!(cfg.soft_404_phrases, vec!["out of stock", "page not found"]);
}

/// `autoAnalyse` decides whether the cross-page analysis runs at all.
///
/// It is documented as "When true, crawl analysis runs automatically at the end of a crawl. When
/// false (the default) the filters and columns it populates stay empty". Nothing read the flag and
/// the field defaulted to `true`, so the setting could never turn analysis off.
#[tokio::test]
async fn auto_analyse_decides_whether_cross_page_findings_exist() {
    let body = "The quick brown fox jumps over the lazy dog and keeps running across the field \
                without stopping for anything at all today because the weather is finally good.";
    let site = || {
        vec![
            (
                "/",
                "text/html",
                format!(
                    "<!doctype html><html><head><title>Hub page for the analysis fixture</title>\
                     </head><body><h1>Hub</h1><p>{body}</p>\
                     <a href=\"/n1\">n1</a><a href=\"/n2\">n2</a></body></html>"
                ),
            ),
            (
                "/n1",
                "text/html",
                format!(
                    "<!doctype html><html><head><title>Near duplicate one for the fixture</title>\
                     </head><body><h1>Same</h1><p>{body}</p></body></html>"
                ),
            ),
            (
                "/n2",
                "text/html",
                format!(
                    "<!doctype html><html><head><title>Near duplicate two for the fixture</title>\
                     </head><body><h1>Same</h1><p>{}</p></body></html>",
                    body.replace("finally", "suddenly")
                ),
            ),
        ]
    };

    let crawl_with = |analysis: bool| {
        let site = site();
        async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let table = std::sync::Arc::new(
                site.into_iter()
                    .map(|(p, ct, b)| (p.to_string(), (ct.to_string(), b.into_bytes())))
                    .collect::<std::collections::HashMap<_, _>>(),
            );
            let app = axum::Router::new().fallback(move |req: axum::extract::Request| {
                let table = table.clone();
                async move {
                    let path = req.uri().path().to_string();
                    match table.get(&path) {
                        Some((ct, b)) => axum::response::Response::builder()
                            .header("content-type", ct.clone())
                            .body(axum::body::Body::from(b.clone()))
                            .unwrap(),
                        None => axum::response::Response::builder()
                            .status(404)
                            .body(axum::body::Body::from("missing"))
                            .unwrap(),
                    }
                }
            });
            tokio::spawn(async move {
                let _ = axum::serve(listener, app).await;
            });
            let cfg = sfcore::config::SpiderConfig {
                start_urls: vec![format!("http://{addr}/")],
                threads: 2,
                enable_near_duplicates: true,
                near_duplicate_threshold: 85,
                crawl_analysis: analysis,
                ..sfcore::config::SpiderConfig::default()
            };
            sfcore::crawl::run(cfg, sfcore::crawl::CrawlMode::Spider, None).await
        }
    };

    let with = crawl_with(true).await;
    let n1 = with
        .pages
        .iter()
        .find(|p| p.address.ends_with("/n1"))
        .expect("n1 crawled");
    assert!(
        n1.issues.iter().any(|i| i == "CONTENT_NEAR_DUPLICATES"),
        "analysis on finds the near duplicate: {:?}",
        n1.issues
    );
    assert!(n1.link_score > 0.0, "analysis on scores the links");

    let without = crawl_with(false).await;
    let n1 = without
        .pages
        .iter()
        .find(|p| p.address.ends_with("/n1"))
        .expect("n1 crawled");
    assert!(
        !n1.issues.iter().any(|i| i == "CONTENT_NEAR_DUPLICATES"),
        "analysis off leaves the duplicate groups empty: {:?}",
        n1.issues
    );
    assert_eq!(
        n1.link_score, 0.0,
        "analysis off leaves the link score at zero"
    );
    // The single-URL findings are not analysis: they still describe the page.
    assert!(
        !n1.titles.is_empty(),
        "the page's own markup is still extracted"
    );
}

#[tokio::test]
async fn snippet_save_text_and_save_urls_write_files() {
    let dir = sfcore::tempdir::TempDir::new("sf-snippet-io");
    let canonical_root = dir.path().canonicalize().expect("canonical root");
    // Overwrite then append with relative path (resolved under output_folder).
    let p1 = sfcore::render::execute_save_text(dir.path(), "first\n", "notes/out.txt", false)
        .expect("saveText overwrite");
    assert_eq!(p1, canonical_root.join("notes/out.txt"));
    assert_eq!(std::fs::read_to_string(&p1).unwrap(), "first\n");

    sfcore::render::execute_save_text(dir.path(), "second\n", "notes/out.txt", true)
        .expect("saveText append");
    assert_eq!(std::fs::read_to_string(&p1).unwrap(), "first\nsecond\n");

    // Overwriting an existing longer regular file must truncate via post-fstat ftruncate.
    sfcore::render::execute_save_text(dir.path(), "short", "notes/out.txt", false)
        .expect("saveText overwrite shorter");
    assert_eq!(std::fs::read_to_string(&p1).unwrap(), "short");

    // Non-existent output_folder root should also work via nearest-existing-ancestor canonicalization.
    let nested_root = dir.path().join("future-root");
    let p2 = sfcore::render::execute_save_text(&nested_root, "nested", "a/b.txt", false)
        .expect("saveText into non-existent root");
    assert_eq!(std::fs::read_to_string(&p2).unwrap(), "nested");
    assert!(p2.starts_with(canonical_root.join("future-root")));

    // Download two files (including a filename collision) from a local HTTP server.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/a/asset.txt",
            axum::routing::get(|| async { "alpha-body" }),
        )
        .route("/b/asset.txt", axum::routing::get(|| async { "beta-body" }));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let urls = vec![
        format!("http://{addr}/a/asset.txt"),
        format!("http://{addr}/b/asset.txt"),
    ];
    let written = sfcore::render::execute_save_urls(dir.path(), &urls, "downloads")
        .await
        .expect("saveUrls");
    assert_eq!(written.len(), 2);
    assert_eq!(std::fs::read_to_string(&written[0]).unwrap(), "alpha-body");
    assert_eq!(std::fs::read_to_string(&written[1]).unwrap(), "beta-body");
    assert_ne!(
        written[0], written[1],
        "colliding basenames must deduplicate"
    );
}

#[tokio::test]
async fn snippet_save_text_and_save_urls_reject_escapes() {
    let root = sfcore::tempdir::TempDir::new("sf-snippet-escape-root");
    let outside = sfcore::tempdir::TempDir::new("sf-snippet-escape-outside");
    let victim_file = outside.path().join("victim.txt");
    std::fs::write(&victim_file, "untouched").unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().route("/asset.txt", axum::routing::get(|| async { "pwned" }));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let urls = vec![format!("http://{addr}/asset.txt")];

    // 1. Absolute paths must be rejected for both saveText and saveUrls.
    let abs_file = outside.path().join("abs.txt").to_string_lossy().to_string();
    assert!(
        sfcore::render::execute_save_text(root.path(), "bad", &abs_file, false).is_err(),
        "saveText must reject absolute paths"
    );
    assert!(!outside.path().join("abs.txt").exists());

    let abs_dir = outside.path().to_string_lossy().to_string();
    assert!(
        sfcore::render::execute_save_urls(root.path(), &urls, &abs_dir)
            .await
            .is_err(),
        "saveUrls must reject absolute paths"
    );
    assert!(!outside.path().join("asset.txt").exists());

    // 2. Parent traversal (`..`) and empty/root-only targets must be rejected.
    for bad in ["../escape.txt", "nested/../../escape.txt", "..\\escape.txt"] {
        assert!(
            sfcore::render::execute_save_text(root.path(), "bad", bad, false).is_err(),
            "saveText must reject traversal path {bad}"
        );
        assert!(
            sfcore::render::execute_save_urls(root.path(), &urls, bad)
                .await
                .is_err(),
            "saveUrls must reject traversal path {bad}"
        );
    }
    assert!(
        sfcore::render::execute_save_text(root.path(), "bad", ".", false).is_err(),
        "saveText must reject root directory itself"
    );

    // 3. Directory, existing-file, and dangling symlink escapes must be rejected on Unix.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let dir_link = root.path().join("symdir");
        symlink(outside.path(), &dir_link).expect("symlink dir");
        assert!(
            sfcore::render::execute_save_text(root.path(), "bad", "symdir/pwn.txt", false).is_err(),
            "saveText must reject symlinked directory escape"
        );
        assert!(!outside.path().join("pwn.txt").exists());
        assert!(
            sfcore::render::execute_save_urls(root.path(), &urls, "symdir")
                .await
                .is_err(),
            "saveUrls must reject symlinked directory escape"
        );
        assert!(!outside.path().join("asset.txt").exists());

        let file_link = root.path().join("symfile.txt");
        symlink(&victim_file, &file_link).expect("symlink file");
        assert!(
            sfcore::render::execute_save_text(root.path(), "overwritten", "symfile.txt", false)
                .is_err(),
            "saveText must reject symlinked file escape"
        );
        assert_eq!(std::fs::read_to_string(&victim_file).unwrap(), "untouched");

        let dangling_target = outside.path().join("dangling-new.txt");
        let dangling_link = root.path().join("dangling.txt");
        symlink(&dangling_target, &dangling_link).expect("symlink dangling");
        assert!(
            sfcore::render::execute_save_text(root.path(), "bad", "dangling.txt", false).is_err(),
            "saveText must reject dangling symlink escape"
        );
        assert!(!dangling_target.exists());

        // Pre-existing file symlink at saveUrls download destination filename.
        let dl_dir = root.path().join("dl_trap");
        std::fs::create_dir_all(&dl_dir).unwrap();
        symlink(&victim_file, dl_dir.join("asset.txt")).expect("symlink download dest");
        assert!(
            sfcore::render::execute_save_urls(root.path(), &urls, "dl_trap")
                .await
                .is_err(),
            "saveUrls must reject symlinked file destination"
        );
        assert_eq!(std::fs::read_to_string(&victim_file).unwrap(), "untouched");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn snippet_confined_writes_survive_symlink_swap_races() {
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Barrier};

    let root = sfcore::tempdir::TempDir::new("sf-race-root");
    let outside = sfcore::tempdir::TempDir::new("sf-race-outside");
    let victim_file = outside.path().join("victim.txt");
    std::fs::write(&victim_file, "untouched").unwrap();

    // 1. Directory-swap TOCTOU race against `execute_save_text` (overwrite + append).
    {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let ready = Arc::new(Barrier::new(2));
        let ready_bg = ready.clone();
        let race_dir = root.path().join("race_dir");
        let outside_dir = outside.path().to_path_buf();
        let swapper = std::thread::spawn(move || {
            let _ = symlink(&outside_dir, &race_dir);
            ready_bg.wait();
            let mut toggle = true;
            while !stop_bg.load(Ordering::Relaxed) {
                toggle = !toggle;
                let _ = std::fs::remove_file(&race_dir);
                let _ = std::fs::remove_dir_all(&race_dir);
                if toggle {
                    let _ = symlink(&outside_dir, &race_dir);
                } else {
                    let _ = std::fs::create_dir_all(&race_dir);
                }
                std::thread::yield_now();
            }
        });

        ready.wait();
        let mut saw_err = 0usize;
        for i in 0..400usize {
            let res = sfcore::render::execute_save_text(
                root.path(),
                "pwned",
                "race_dir/pwn.txt",
                i % 2 == 1,
            );
            if res.is_err() {
                saw_err += 1;
            }
            if i % 8 == 0 {
                std::thread::yield_now();
            }
        }
        stop.store(true, Ordering::Relaxed);
        swapper.join().expect("dir swapper thread panicked");

        assert!(
            !outside.path().join("pwn.txt").exists(),
            "directory-swap race escaped into outside dir!"
        );
        assert!(
            saw_err > 0,
            "race test should have observed at least one rejected symlink state"
        );
    }

    // 2. Leaf-file-swap TOCTOU race against `execute_save_text` (overwrite + append).
    {
        let leaf_dir = root.path().join("leaf_dir");
        std::fs::create_dir_all(&leaf_dir).unwrap();
        let target = leaf_dir.join("target.txt");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let ready = Arc::new(Barrier::new(2));
        let ready_bg = ready.clone();
        let victim = victim_file.clone();
        let swapper = std::thread::spawn(move || {
            let _ = symlink(&victim, &target);
            ready_bg.wait();
            let mut toggle = true;
            while !stop_bg.load(Ordering::Relaxed) {
                toggle = !toggle;
                let _ = std::fs::remove_file(&target);
                if toggle {
                    let _ = symlink(&victim, &target);
                } else {
                    let _ = std::fs::write(&target, "safe");
                }
                std::thread::yield_now();
            }
        });

        ready.wait();
        let mut saw_err = 0usize;
        for i in 0..400usize {
            let res = sfcore::render::execute_save_text(
                root.path(),
                "OVERWRITTEN",
                "leaf_dir/target.txt",
                i % 2 == 1,
            );
            if res.is_err() {
                saw_err += 1;
            }
            if i % 8 == 0 {
                std::thread::yield_now();
            }
        }
        stop.store(true, Ordering::Relaxed);
        swapper.join().expect("leaf swapper thread panicked");

        assert_eq!(
            std::fs::read_to_string(&victim_file).unwrap(),
            "untouched",
            "leaf-file-swap race overwrote outside victim file!"
        );
        assert!(
            saw_err > 0,
            "leaf race test should have observed at least one rejected symlink state"
        );
    }

    // 3. In-flight directory + leaf symlink swap race against async `execute_save_urls`.
    {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = axum::Router::new().route(
            "/asset.txt",
            axum::routing::get(|| async {
                tokio::time::sleep(std::time::Duration::from_millis(2)).await;
                "downloaded-payload"
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let urls = vec![format!("http://{addr}/asset.txt")];
        let dl_dir = root.path().join("dl_race");
        let outside_dir = outside.path().to_path_buf();
        let victim = victim_file.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let ready = Arc::new(Barrier::new(2));
        let ready_bg = ready.clone();
        let swapper = std::thread::spawn(move || {
            ready_bg.wait();
            let mut step = 0u8;
            while !stop_bg.load(Ordering::Relaxed) {
                step = step.wrapping_add(1);
                match step % 3 {
                    0 => {
                        let _ = std::fs::remove_file(&dl_dir);
                        let _ = std::fs::remove_dir_all(&dl_dir);
                        let _ = symlink(&outside_dir, &dl_dir);
                    }
                    1 => {
                        let _ = std::fs::remove_file(&dl_dir);
                        let _ = std::fs::create_dir_all(&dl_dir);
                        let leaf = dl_dir.join("asset.txt");
                        let _ = std::fs::remove_file(&leaf);
                        let _ = symlink(&victim, &leaf);
                    }
                    _ => {
                        let _ = std::fs::remove_file(&dl_dir);
                        let _ = std::fs::create_dir_all(&dl_dir);
                        let _ = std::fs::remove_file(dl_dir.join("asset.txt"));
                    }
                }
                std::thread::yield_now();
            }
        });

        ready.wait();
        for _ in 0..40usize {
            let _ = sfcore::render::execute_save_urls(root.path(), &urls, "dl_race").await;
        }
        stop.store(true, Ordering::Relaxed);
        swapper.join().expect("dl swapper thread panicked");

        assert!(
            !outside.path().join("asset.txt").exists(),
            "saveUrls race escaped and created outside/asset.txt!"
        );
        assert_eq!(
            std::fs::read_to_string(&victim_file).unwrap(),
            "untouched",
            "saveUrls race overwrote outside victim file!"
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn snippet_confined_writes_reject_fifos_and_hardlinks() {
    use std::ffi::CString;
    use std::io::Read;
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::time::Duration;

    let root = sfcore::tempdir::TempDir::new("sf-fifo-root");
    let outside = sfcore::tempdir::TempDir::new("sf-fifo-outside");

    let mkfifo_at = |path: &std::path::Path| {
        let c_path = CString::new(path.as_os_str().as_bytes()).unwrap();
        let rc = unsafe { libc::mkfifo(c_path.as_ptr(), 0o644 as libc::mode_t) };
        assert_eq!(
            rc,
            0,
            "mkfifo({}) failed: {}",
            path.display(),
            std::io::Error::last_os_error()
        );
    };

    // 1. Pre-created FIFO with NO reader: `O_NONBLOCK` must make `openat` fail immediately
    // with ENXIO instead of hanging the crawl indefinitely.
    let no_reader_fifo = root.path().join("no_reader.fifo");
    mkfifo_at(&no_reader_fifo);

    for append in [false, true] {
        let root_path = root.path().to_path_buf();
        let res = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::task::spawn_blocking(move || {
                sfcore::render::execute_save_text(&root_path, "blocked?", "no_reader.fifo", append)
            }),
        )
        .await
        .expect("execute_save_text hung on a FIFO with no reader")
        .expect("spawn_blocking task panicked");
        assert!(
            res.is_err(),
            "execute_save_text(append={append}) must reject FIFO with no reader: {res:?}"
        );
    }

    // Same for `execute_save_urls` targeting a pre-created FIFO under `dl/asset.txt`.
    let dl_dir = root.path().join("dl");
    std::fs::create_dir_all(&dl_dir).unwrap();
    mkfifo_at(&dl_dir.join("asset.txt"));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().route("/asset.txt", axum::routing::get(|| async { "payload" }));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let urls = vec![format!("http://{addr}/asset.txt")];
    let save_urls_res = tokio::time::timeout(
        Duration::from_secs(2),
        sfcore::render::execute_save_urls(root.path(), &urls, "dl"),
    )
    .await
    .expect("execute_save_urls hung on a FIFO with no reader");
    assert!(
        save_urls_res.is_err(),
        "saveUrls must reject FIFO target instead of succeeding: {save_urls_res:?}"
    );

    // 2. Pre-created FIFO WITH an active reader: `openat(..., O_NONBLOCK)` succeeds and returns
    // a FIFO fd; `fstat` must reject non-`S_IFREG` before any truncation or write occurs.
    let live_fifo = root.path().join("live.fifo");
    mkfifo_at(&live_fifo);
    let c_live = CString::new(live_fifo.as_os_str().as_bytes()).unwrap();
    let rd_fd = unsafe {
        libc::open(
            c_live.as_ptr(),
            libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    assert!(
        rd_fd >= 0,
        "open live FIFO reader failed: {}",
        std::io::Error::last_os_error()
    );
    let mut reader = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(rd_fd) });

    for append in [false, true] {
        let err =
            sfcore::render::execute_save_text(root.path(), "must-not-write", "live.fifo", append)
                .expect_err("FIFO with active reader must be rejected by fstat S_IFREG check");
        assert!(
            err.contains("not a regular file"),
            "expected fstat non-regular-file rejection, got: {err}"
        );
    }
    let mut buf = [0u8; 64];
    match reader.read(&mut buf) {
        Ok(n) => assert_eq!(n, 0, "no bytes may be written to a rejected FIFO"),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Err(e) => panic!("unexpected FIFO read error: {e}"),
    }

    // 3. Hard-linked regular file pointing outside `outputFolder`: omitting `O_TRUNC` at
    // `openat` time ensures `fstat` rejects `st_nlink > 1` before truncating or overwriting.
    let outside_victim = outside.path().join("victim.txt");
    std::fs::write(&outside_victim, "original-outside-content").unwrap();
    std::fs::hard_link(&outside_victim, root.path().join("hardlink.txt")).unwrap();

    for append in [false, true] {
        let err =
            sfcore::render::execute_save_text(root.path(), "overwritten", "hardlink.txt", append)
                .expect_err("hard-linked target must be rejected");
        assert!(
            err.contains("hard-linked"),
            "expected hard-link rejection, got: {err}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(&outside_victim).unwrap(),
        "original-outside-content",
        "hard-linked outside file must neither be truncated nor modified"
    );
}

#[tokio::test]
async fn devtools_render_and_crawl_run_custom_js_actions_promises_and_saves() {
    if sfcore::cdp::find_chrome().is_none() {
        eprintln!("SKIPPED custom_rules devtools test: no Chrome/Chromium found");
        return;
    }
    let dir = sfcore::tempdir::TempDir::new("sf-devtools-cjs");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let asset_url = format!("http://{addr}/data/item.txt");
    let script_url = format!("http://{addr}/helper.js");

    let app = axum::Router::new()
        .route(
            "/",
            axum::routing::get(|| async {
                axum::response::Html(
                    r#"<!doctype html><html><head><title>DevTools Custom JS</title></head>
<body><p id="msg">initial</p></body></html>"#,
                )
            }),
        )
        .route(
            "/helper.js",
            axum::routing::get(|| async {
                axum::response::Response::builder()
                    .header("content-type", "application/javascript")
                    .body(axum::body::Body::from(
                        "window.__loadedFromScript = 'helper-ok';",
                    ))
                    .unwrap()
            }),
        )
        .route(
            "/data/item.txt",
            axum::routing::get(|| async { "downloaded-by-snippet" }),
        );
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let mut cfg = profile(&format!(
        r#"{{
          "crawlConfig": {{ "crawlerMode": "RENDER" }},
          "customJavaScriptConfig": {{ "jsSnippets": [
            {{"type": "ACTION", "javascript": "document.body.dataset.acted = 'yes'; document.getElementById('msg').textContent = 'mutated';"}},
            {{"name": "ActionSeen", "type": "EXTRACTION", "javascript": "return seoSpider.data(document.body.dataset.acted + ':' + document.getElementById('msg').textContent);"}},
            {{"name": "AsyncLoad", "type": "EXTRACTION", "javascript": "return seoSpider.loadScript('{script_url}').then(function(){{ return seoSpider.data(window.__loadedFromScript); }});"}},
            {{"name": "SaveBoth", "type": "EXTRACTION", "javascript": "seoSpider.saveText('hello-from-js', 'saved/out.txt', false); seoSpider.saveUrls(['{asset_url}'], 'saved/files'); return seoSpider.data('saved-ok');"}}
          ]}}
        }}"#
    ));
    cfg.start_urls = vec![format!("http://{addr}/")];
    cfg.output_folder = dir.path().to_path_buf();
    cfg.enable_screenshots = false;

    let crawl = sfcore::crawl::run(cfg, sfcore::crawl::CrawlMode::Spider, None).await;
    let page = crawl
        .by_url(&format!("http://{addr}/"))
        .expect("home crawled");
    assert_eq!(
        page.custom_js.get("ActionSeen").map(String::as_str),
        Some("yes:mutated"),
        "ACTION snippet must mutate DOM before EXTRACTION in real RENDER crawl: {:?}",
        page.custom_js
    );
    assert_eq!(
        page.custom_js.get("AsyncLoad").map(String::as_str),
        Some("helper-ok"),
        "loadScript + Promise resolution failed: {:?}",
        page.custom_js
    );
    assert_eq!(
        page.custom_js.get("SaveBoth").map(String::as_str),
        Some("saved-ok")
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("saved/out.txt")).expect("saveText file"),
        "hello-from-js"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("saved/files/item.txt")).expect("saveUrls file"),
        "downloaded-by-snippet"
    );
}
