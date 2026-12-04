//! Parity gate: every command line option the original Screaming Frog SEO Spider 25.2.0
//! advertises must exist here, and the extracted spec counts must match the binary.

use std::process::Command;

const ORIGINAL_HELP: &str = include_str!("../../../docs/original-cli-help.txt");

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_sf")
}

#[test]
fn every_original_cli_flag_exists() {
    let help = Command::new(binary())
        .arg("--help")
        .output()
        .expect("run sf --help");
    let ours = String::from_utf8_lossy(&help.stdout).to_string();
    assert!(
        help.status.success(),
        "sf --help failed: {}",
        String::from_utf8_lossy(&help.stderr)
    );

    let mut missing: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for token in ORIGINAL_HELP.split_whitespace() {
        let cleaned: String = token
            .split([',', '='])
            .next()
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if let Some(flag) = (!cleaned.is_empty()).then_some(cleaned) {
            if flag.starts_with("--") && flag.len() > 2 && !seen.contains(&flag) {
                seen.push(flag.clone());
                if !ours.contains(&flag) {
                    missing.push(flag.clone());
                }
            }
        }
    }
    assert!(
        seen.len() >= 50,
        "parsed only {} flags from the original help",
        seen.len()
    );
    assert!(
        missing.is_empty(),
        "flags missing from `sf --help`: {missing:?}"
    );
}

#[test]
fn spec_counts_match_the_extraction() {
    let out = Command::new(binary())
        .args(["spec", "summary"])
        .output()
        .expect("run sf spec summary");
    assert!(out.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("spec summary is JSON");
    assert_eq!(value["tabs"], 35);
    assert_eq!(value["filters"], 1205);
    assert_eq!(value["issues"], 351);
    assert_eq!(value["reports"], 62);
    assert_eq!(value["axeRules"], 95);
    assert_eq!(value["reportLayouts"], 40);
    assert_eq!(value["columns"], 112);
    assert_eq!(value["linkTypes"], 31);
}

#[test]
fn mcp_tool_surface_includes_every_original_tool() {
    let out = Command::new(binary())
        .args(["spec", "mcp"])
        .output()
        .expect("run sf spec mcp");
    let text = String::from_utf8_lossy(&out.stdout);
    // The original's 44 tool names, as extracted from the jar.
    let expected = [
        "sf_allowed_base_directory",
        "sf_bulk_export_page_content",
        "sf_cancel_task",
        "sf_check_faq_before_answering",
        "sf_clear_crawl",
        "sf_connect_api",
        "sf_crawl",
        "sf_crawl_from_list",
        "sf_crawl_progress",
        "sf_create_directory",
        "sf_disconnect_api",
        "sf_export_crawl",
        "sf_export_embeddings",
        "sf_export_seo_element_urls",
        "sf_generate_bulk_export",
        "sf_generate_report",
        "sf_get_config_spider",
        "sf_get_config_sub_schema",
        "sf_get_url_screenshot",
        "sf_list_ai_prompt_targets",
        "sf_list_api_connections",
        "sf_list_bulk_exports",
        "sf_list_config_categories",
        "sf_list_crawls",
        "sf_list_directories",
        "sf_list_fields_for_seo_element_filter",
        "sf_list_filters_for_seo_element",
        "sf_list_issue_filter_keys",
        "sf_list_reports",
        "sf_list_segment_query_columns",
        "sf_load_crawl",
        "sf_npm_install",
        "sf_open_url_in_browser",
        "sf_pause_crawl",
        "sf_read_text_file",
        "sf_resume_crawl",
        "sf_run_node_script",
        "sf_set_config_spider",
        "sf_set_crawl_mode",
        "sf_task_status",
        "sf_url_content",
        "sf_url_info",
        "sf_url_links",
        "sf_write_text_file",
    ];
    for tool in expected {
        assert!(text.contains(tool), "tool missing from sf spec mcp: {tool}");
    }
}

/// `--skip-empty` must delete a header-only export and keep a populated one.
///
/// The flag was accepted and parsed but never read, so it silently did nothing.
#[test]
fn skip_empty_removes_only_exports_without_rows() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    // A one-page fixture with no images, so the Images tab has a header and no rows.
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let body = concat!(
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">",
                "<title>A fixture page with a title that is long enough to be analysed</title>",
                "<meta name=\"description\" content=\"A description that sits comfortably inside the pixel limits used by the crawler.\">",
                "</head><body><h1>Fixture</h1><p>Text.</p></body></html>"
            );
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
        }
    });

    // Each case gets its own directory, removed by the guard even if an assertion fails. These
    // used to be three hardcoded `/tmp/sf-skip-empty-*` paths shared with every other run.
    let off = sfcore::tempdir::TempDir::new("skip-empty-off");
    let on = sfcore::tempdir::TempDir::new("skip-empty-on");
    let keep = sfcore::tempdir::TempDir::new("skip-empty-keep");

    let run = |dir: &str, extra: &[&str]| {
        let url = format!("http://127.0.0.1:{port}/");
        let mut cmd = Command::new(binary());
        cmd.args([
            "--crawl",
            &url,
            "--output-folder",
            dir,
            "--export-tabs",
            "images:All",
            "--quiet",
        ])
        .args(extra);
        let out = cmd.output().expect("run sf");
        assert!(
            out.status.success(),
            "sf failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::read_dir(dir)
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.ends_with(".csv"))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    // A populated tab, for the "must not be deleted" half of the assertion below.
    let run_with_tab = |dir: &str, tab: &str, extra: &[&str]| {
        let url = format!("http://127.0.0.1:{port}/");
        let mut cmd = Command::new(binary());
        cmd.args([
            "--crawl",
            &url,
            "--output-folder",
            dir,
            "--export-tabs",
            tab,
            "--quiet",
        ])
        .args(extra);
        let out = cmd.output().expect("run sf");
        assert!(
            out.status.success(),
            "sf failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::read_dir(dir)
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.ends_with(".csv"))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    let without = run(&off.path().to_string_lossy(), &[]);
    assert!(
        without.iter().any(|n| n.contains("images")),
        "without --skip-empty the empty export must still be written, got {without:?}"
    );

    let with = run(&on.path().to_string_lossy(), &["--skip-empty"]);
    assert!(
        !with.iter().any(|n| n.contains("images")),
        "--skip-empty must delete the header-only export, got {with:?}"
    );

    // And a populated export survives the same flag: the check is "no rows", not "no export".
    let populated = run_with_tab(
        &keep.path().to_string_lossy(),
        "internal:All",
        &["--skip-empty"],
    );
    assert!(
        populated.iter().any(|n| n.contains("internal")),
        "--skip-empty must keep an export that has rows, got {populated:?}"
    );
}

/// A one-page site on a background thread, so the test needs no runtime.
fn serve_one_page() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let body = "<!doctype html><html><head><title>A title for the silent mode \
                        fixture</title></head><body><h1>Heading</h1><p>enough words to be a \
                        page</p><a href=\"/b.html\">b</a></body></html>";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://{addr}/")
}

/// `cli.headless`: "Run in silent mode without a user interface". The port has no window, so the
/// silent half is the contract: the work still happens, the per-file chatter does not.
#[test]
fn headless_runs_in_silent_mode_and_still_exports() {
    let base = serve_one_page();
    let dir = sfcore::tempdir::TempDir::new("headless");
    let quiet_dir = dir.join("headless");
    let loud_dir = dir.join("normal");

    let run = |out: &std::path::Path, headless: bool| {
        let mut cmd = Command::new(binary());
        if headless {
            cmd.arg("--headless");
        }
        cmd.arg("--output-folder")
            .arg(out)
            .arg("--export-tabs")
            .arg("internal")
            .arg("--export-format")
            .arg("csv")
            .arg("crawl")
            .arg(&base);
        let out = cmd.output().expect("run sf");
        (
            String::from_utf8_lossy(&out.stdout).to_string(),
            out.status.success(),
        )
    };

    let (loud, ok) = run(&loud_dir, false);
    assert!(ok, "the normal run must succeed");
    assert!(
        loud.contains("exported "),
        "without --headless the export is announced: {loud}"
    );

    let (quiet, ok) = run(&quiet_dir, true);
    assert!(ok, "the headless run must still succeed: {quiet}");
    assert!(
        !quiet.contains("exported "),
        "--headless must be silent about the files it writes: {quiet}"
    );
    assert!(
        quiet_dir.join("internal_all.csv").exists(),
        "--headless must still write the export, it only silences the output"
    );
}

/// `autoAnalyse` decides whether a CLI crawl produces the cross-page findings.
///
/// The CLI ran a second analysis pass unconditionally after enrichment, so the setting was
/// meaningless for every command-line crawl: the link score and the duplicate groups were always
/// there whatever the profile said.
#[test]
fn auto_analyse_governs_the_cli_analysis_pass() {
    let base = serve_one_page();
    let dir = sfcore::tempdir::TempDir::new("autoanalyse");
    let profile = dir.join("analysis.json");
    std::fs::write(&profile, r#"{"duplicateConfig":{"autoAnalyse":true}}"#).expect("write");

    // Save into a folder each time and read the link score out of the crawl file.
    let read_score = |folder: &std::path::Path| -> f64 {
        let crawl = sfcore::store::resolve_crawl(&folder.join("crawl.json.gz").to_string_lossy())
            .expect("load crawl");
        crawl.pages.first().map(|p| p.link_score).unwrap_or(-1.0)
    };

    let off = dir.join("off");
    let mut cmd = Command::new(binary());
    cmd.arg("--output-folder")
        .arg(&off)
        .arg("--save-crawl")
        .arg("crawl")
        .arg(&base);
    assert!(cmd.output().expect("run").status.success());
    assert_eq!(read_score(&off), 0.0, "no analysis by default");

    let on = dir.join("on");
    let mut cmd = Command::new(binary());
    cmd.arg("--config")
        .arg(&profile)
        .arg("--output-folder")
        .arg(&on)
        .arg("--save-crawl")
        .arg("crawl")
        .arg(&base);
    assert!(cmd.output().expect("run").status.success());
    assert!(
        read_score(&on) > 0.0,
        "autoAnalyse on scores the links: {}",
        read_score(&on)
    );
}

/// `--output-folder` is the crawl's output directory, and `report` used to ignore it.
///
/// It defaulted to the working directory, so `--output-folder x report crawl.json.gz` printed a
/// path inside the repository and left a second `crawloverview.html` there.
#[test]
fn the_report_subcommand_writes_into_the_output_folder() {
    let dir = sfcore::tempdir::TempDir::new("report-out");

    let mut crawl = sfcore::model::Crawl {
        pages: vec![sfcore::model::Page {
            address: "https://example.com/".into(),
            content_type: Some("text/html".into()),
            status_code: 200,
            status: "OK".into(),
            kind: sfcore::model::ContentKind::Html,
            is_internal: true,
            indexability: sfcore::model::Indexability::Indexable,
            titles: vec!["A title long enough to be analysed".into()],
            ..sfcore::model::Page::default()
        }],
        ..sfcore::model::Crawl::default()
    };
    crawl.meta.name = "fixture".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&crawl, &file).expect("save crawl");

    let out = dir.join("reports");
    let run = Command::new(binary())
        .args([
            "--output-folder",
            &out.to_string_lossy(),
            "report",
            &file.to_string_lossy(),
        ])
        .output()
        .expect("run sf report");
    assert!(
        run.status.success(),
        "sf report failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    // The path it prints is the one it wrote, so it decides where the report went.
    let printed = String::from_utf8_lossy(&run.stdout).trim().to_string();
    let written = std::path::PathBuf::from(&printed);
    assert!(
        written.starts_with(&out),
        "the report did not land in --output-folder: printed {printed}, expected under {out:?}"
    );
    assert!(
        written.exists(),
        "the printed report does not exist: {printed}"
    );
}

fn serve_pages(pages: Vec<(&'static str, &'static str)>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or("/");
            let (status, body) = match pages.iter().find(|(p, _)| *p == path) {
                Some((_, b)) => ("200 OK", *b),
                None => ("404 Not Found", "not found"),
            };
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://{addr}/")
}

/// CLI boolean flags that were not passed must not clobber `true` values loaded from `--config`,
/// and `databasePath` from the config must be honoured when saving a crawl.
#[test]
fn cli_does_not_clobber_config_booleans_and_honours_database_path() {
    let dir = sfcore::tempdir::TempDir::new("cli-cfg-preserve");
    let db_path = dir.join("custom-crawls.sqlite");

    let base = serve_pages(vec![
        (
            "/",
            r#"<!doctype html><html><head><title>Home page title</title></head>
               <body><a href="/noindex">Noindex</a></body></html>"#,
        ),
        (
            "/noindex",
            r#"<!doctype html><html><head><title>Noindex page</title>
               <meta name="robots" content="noindex"></head>
               <body><a href="/behind">Behind</a></body></html>"#,
        ),
        (
            "/behind",
            r#"<!doctype html><html><head><title>Behind noindex</title></head>
               <body><p>Reachable only via /noindex</p></body></html>"#,
        ),
    ]);

    let profile = dir.join("profile.json");
    std::fs::write(
        &profile,
        serde_json::json!({
            "respectNoindex": true,
            "saveCrawl": true,
            "databasePath": db_path.to_string_lossy(),
        })
        .to_string(),
    )
    .expect("write profile");

    let out = dir.join("out");
    // Deliberately omit `--respect-noindex` and `--save-crawl`: the config file set both.
    let run = Command::new(binary())
        .args([
            "--config",
            &profile.to_string_lossy(),
            "--output-folder",
            &out.to_string_lossy(),
            "--crawl",
            &base,
        ])
        .output()
        .expect("run sf");
    assert!(
        run.status.success(),
        "sf failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        out.join("crawl.json.gz").exists(),
        "saveCrawl from --config was clobbered by omitted --save-crawl"
    );
    assert!(
        db_path.exists(),
        "databasePath from --config was ignored: {} does not exist",
        db_path.display()
    );
    let store = sfcore::store::Store::open(&db_path).expect("open custom db");
    let saved = store.list_crawls(10).expect("list crawls");
    assert_eq!(saved.len(), 1, "crawl must be saved to custom databasePath");
    let crawl = sfcore::store::load_crawl_file(&out.join("crawl.json.gz")).expect("load crawl");
    assert!(
        !crawl.pages.iter().any(|p| p.address.ends_with("/noindex")),
        "respectNoindex from --config was clobbered by omitted --respect-noindex"
    );
}

fn serve_mock_languagetool() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind lt");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let mut buf = [0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
            let text = body_str
                .split('&')
                .find_map(|pair| {
                    let (k, v) = pair.split_once('=')?;
                    (k == "text").then_some(v)
                })
                .unwrap_or("")
                .replace('+', " ")
                .replace("%20", " ");

            let mut matches = Vec::new();
            for (needle, rule_id, issue_type, cat, msg, repl) in [
                (
                    "Welcme",
                    "MORFOLOGIK_RULE_EN_US",
                    "misspelling",
                    "TYPOS",
                    "Possible spelling mistake found.",
                    "Welcome",
                ),
                (
                    "recieve",
                    "MORFOLOGIK_RULE_EN_US",
                    "misspelling",
                    "TYPOS",
                    "Possible spelling mistake found.",
                    "receive",
                ),
                (
                    "a apple",
                    "EN_A_VS_AN",
                    "misspelling_no",
                    "MISC",
                    "Use 'an' instead of 'a'.",
                    "an apple",
                ),
                (
                    "the the",
                    "ENGLISH_WORD_REPEAT_RULE",
                    "duplication",
                    "MISC",
                    "Repeated word.",
                    "the",
                ),
            ] {
                if let Some(pos) = text.find(needle) {
                    let char_offset = text[..pos].chars().count();
                    matches.push(serde_json::json!({
                        "message": msg,
                        "offset": char_offset,
                        "length": needle.chars().count(),
                        "replacements": [{ "value": repl }],
                        "rule": {
                            "id": rule_id,
                            "issueType": issue_type,
                            "category": { "id": cat }
                        }
                    }));
                }
            }
            let payload = serde_json::json!({ "matches": matches }).to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{payload}",
                payload.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://{addr}")
}

#[test]
fn cli_spelling_flag_populates_language_errors_and_reports() {
    let dir = sfcore::tempdir::TempDir::new("cli-spelling");
    let base = serve_pages(vec![
        (
            "/",
            r#"<!doctype html><html lang="en-US"><head><title>Home Page</title></head>
               <body><p>Welcome to our site.</p>
               <a href="/bad">Bad Page</a></body></html>"#,
        ),
        (
            "/bad",
            r#"<!doctype html><html lang="en-US"><head><title>Welcme Home</title></head>
               <body><p>We recieve orders and saw a apple on the the desk.</p></body></html>"#,
        ),
    ]);
    let lt_url = serve_mock_languagetool();

    let out = dir.join("out");
    let run = Command::new(binary())
        .env("SF_LANGUAGETOOL_URL", &lt_url)
        .env_remove("SF_SPELLING_HEURISTIC")
        .args([
            "--crawl",
            &base,
            "--spelling",
            "--save-crawl",
            "--output-folder",
            &out.to_string_lossy(),
            "--bulk-export",
            "all_spelling_errors,all_grammar_errors",
            "--save-report",
            "language_error",
        ])
        .output()
        .expect("run sf --spelling");
    assert!(
        run.status.success(),
        "sf --spelling failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );

    let crawl = sfcore::store::load_crawl_file(&out.join("crawl.json.gz")).expect("load crawl");
    assert!(crawl.errors.is_empty(), "errors: {:?}", crawl.errors);
    let bad = crawl
        .by_url(&format!("{base}bad"))
        .expect("/bad page must be crawled");
    assert_eq!(
        bad.spelling_errors,
        Some(2),
        "errors: {:?}",
        bad.language_errors
    );
    assert_eq!(
        bad.grammar_errors,
        Some(2),
        "errors: {:?}",
        bad.language_errors
    );
    assert!(bad
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
    assert!(bad
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));

    let spelling_csv = std::fs::read_to_string(out.join("all_spelling_errors.csv"))
        .expect("all_spelling_errors.csv");
    assert!(spelling_csv.contains("/bad"));
    assert!(spelling_csv.contains("recieve -> receive"));

    let grammar_csv = std::fs::read_to_string(out.join("all_grammar_errors.csv"))
        .expect("all_grammar_errors.csv");
    assert!(grammar_csv.contains("/bad"));
    assert!(grammar_csv.contains("EN_A_VS_AN"));

    let report_csv =
        std::fs::read_to_string(out.join("language_error.csv")).expect("language_error.csv");
    assert!(report_csv.contains(&format!("{base}bad,2,2,4,en-US")));

    // Without SF_LANGUAGETOOL_URL, --spelling must fail closed with nonzero exit status
    // and emit NO misleading "0 errors" reports, exports, or crawl files.
    let out_missing = dir.join("out-missing");
    let run_missing = Command::new(binary())
        .env_remove("SF_LANGUAGETOOL_URL")
        .env_remove("SF_SPELLING_HEURISTIC")
        .args([
            "--crawl",
            &base,
            "--spelling",
            "--save-crawl",
            "--output-folder",
            &out_missing.to_string_lossy(),
            "--bulk-export",
            "all_spelling_errors,all_grammar_errors",
            "--save-report",
            "language_error",
        ])
        .output()
        .expect("run sf --spelling without LT");
    assert!(
        !run_missing.status.success(),
        "sf --spelling without SF_LANGUAGETOOL_URL must exit nonzero"
    );
    let stderr_missing = String::from_utf8_lossy(&run_missing.stderr);
    assert!(
        stderr_missing.contains("SF_LANGUAGETOOL_URL"),
        "missing LanguageTool must be surfaced on stderr, got: {stderr_missing}"
    );
    for forbidden in [
        "crawl.json.gz",
        "language_error.csv",
        "all_spelling_errors.csv",
        "all_grammar_errors.csv",
        "report.html",
        "brief.md",
    ] {
        assert!(
            !out_missing.join(forbidden).exists(),
            "missing LanguageTool must not emit {forbidden}"
        );
    }

    // Against an HTTP 500 LanguageTool server, --spelling must ALSO exit nonzero
    // and abort before emitting any exports or "0 errors" reports.
    let broken_lt = serve_failing_languagetool();
    let out_500 = dir.join("out-500");
    let run_500 = Command::new(binary())
        .env("SF_LANGUAGETOOL_URL", &broken_lt)
        .env_remove("SF_SPELLING_HEURISTIC")
        .args([
            "--crawl",
            &base,
            "--spelling",
            "--save-crawl",
            "--output-folder",
            &out_500.to_string_lossy(),
            "--bulk-export",
            "all_spelling_errors,all_grammar_errors",
            "--save-report",
            "language_error",
        ])
        .output()
        .expect("run sf --spelling against 500 LT");
    assert!(
        !run_500.status.success(),
        "sf --spelling against failing LanguageTool must exit nonzero"
    );
    let stderr_500 = String::from_utf8_lossy(&run_500.stderr);
    assert!(
        stderr_500.contains("500"),
        "HTTP 500 LanguageTool failure must be surfaced on stderr, got: {stderr_500}"
    );
    for forbidden in [
        "crawl.json.gz",
        "language_error.csv",
        "all_spelling_errors.csv",
        "all_grammar_errors.csv",
        "report.html",
        "brief.md",
    ] {
        assert!(
            !out_500.join(forbidden).exists(),
            "failing LanguageTool must not emit {forbidden}"
        );
    }
}

fn serve_failing_languagetool() -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind failing LT");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let resp = "HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain\r\nContent-Length: 19\r\nConnection: close\r\n\r\nservice unavailable";
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://127.0.0.1:{port}")
}
