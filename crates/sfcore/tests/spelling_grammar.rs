//! End-to-end behavioural tests for spelling & grammar checking.
//!
//! Verifies that spelling & grammar checking:
//! - is off by default (making zero LanguageTool requests),
//! - fails closed when enabled without a LanguageTool server or when the server errors
//!   (never silently falling back to heuristics or reporting pages clean),
//! - integrates end-to-end with a LanguageTool `/v2/check` server across `AUTO`/`MANUAL`
//!   language modes (including non-English languages), independent spell/grammar toggles,
//!   `ignoreWords` case rules, `disabledGrammarRules`, Content tab columns, bulk exports
//!   and reports, and
//! - keeps the built-in English-only heuristic strictly opt-in (`SF_SPELLING_HEURISTIC=1`)
//!   with an explicit error on non-English languages.

use axum::extract::Form;
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::{get, post};
use axum::{Json, Router};
use sfcore::config::{SpellingGrammarMode, SpiderConfig};
use sfcore::crawl::{self, CrawlMode};
use sfcore::exports::{self, OutFormat};
use sfcore::model::LanguageErrorKind;
use sfcore::reports;
use sfcore::tempdir::TempDir;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

async fn serve(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    format!("http://{addr}")
}

/// Local LanguageTool `/v2/check` test double that honours `text`, `language`, and
/// `disabledRules` and returns genuine LanguageTool JSON match payloads.
fn mock_languagetool_app(seen: Arc<Mutex<Vec<HashMap<String, String>>>>) -> Router {
    Router::new().route(
        "/v2/check",
        post(move |Form(params): Form<HashMap<String, String>>| {
            let seen = seen.clone();
            async move {
                let text = params.get("text").cloned().unwrap_or_default();
                let language = params
                    .get("language")
                    .cloned()
                    .unwrap_or_else(|| "en-US".into());
                let disabled: Vec<String> = params
                    .get("disabledRules")
                    .map(|s| {
                        s.split(',')
                            .map(str::trim)
                            .filter(|r| !r.is_empty())
                            .map(ToOwned::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                seen.lock().unwrap().push(params);

                let is_disabled =
                    |rule_id: &str| disabled.iter().any(|r| r.eq_ignore_ascii_case(rule_id));

                let mut matches = Vec::new();

                let push_all = |matches: &mut Vec<serde_json::Value>,
                                needle: &str,
                                rule_id: &str,
                                issue_type: &str,
                                category_id: &str,
                                message: &str,
                                replacement: &str| {
                    if is_disabled(rule_id) {
                        return;
                    }
                    let mut search_from = 0usize;
                    while let Some(rel) = text[search_from..].find(needle) {
                        let byte_pos = search_from + rel;
                        let char_offset = text[..byte_pos].chars().count();
                        matches.push(serde_json::json!({
                            "message": message,
                            "offset": char_offset,
                            "length": needle.chars().count(),
                            "replacements": [{ "value": replacement }],
                            "rule": {
                                "id": rule_id,
                                "issueType": issue_type,
                                "category": { "id": category_id }
                            }
                        }));
                        search_from = byte_pos + needle.len();
                    }
                };

                if language.eq_ignore_ascii_case("en-US") {
                    for (bad, good) in [
                        ("Welcme", "Welcome"),
                        ("recieve", "receive"),
                        ("Recieve", "Receive"),
                        ("artical", "article"),
                        ("seperate", "separate"),
                        ("Seperate", "Separate"),
                        ("occured", "occurred"),
                        ("favourite", "favorite"),
                        ("colour", "color"),
                    ] {
                        push_all(
                            &mut matches,
                            bad,
                            "MORFOLOGIK_RULE_EN_US",
                            "misspelling",
                            "TYPOS",
                            "Possible spelling mistake found.",
                            good,
                        );
                    }
                    push_all(
                        &mut matches,
                        "a apple",
                        "EN_A_VS_AN",
                        "misspelling_no",
                        "MISC",
                        "Use 'an' instead of 'a' if the following word starts with a vowel sound.",
                        "an apple",
                    );
                    push_all(
                        &mut matches,
                        "the the",
                        "ENGLISH_WORD_REPEAT_RULE",
                        "duplication",
                        "MISC",
                        "Possible typo: you repeated a word",
                        "the",
                    );
                    push_all(
                        &mut matches,
                        "should of",
                        "SHOULD_OF",
                        "grammar",
                        "GRAMMAR",
                        "Did you mean 'should have'?",
                        "should have",
                    );
                } else if language.eq_ignore_ascii_case("en-GB") {
                    push_all(
                        &mut matches,
                        "optimize",
                        "OXFORD_SPELLING_Z_NOT_S",
                        "misspelling",
                        "TYPOS",
                        "British English uses '-ise' rather than '-ize'.",
                        "optimise",
                    );
                } else if language.eq_ignore_ascii_case("fr-FR") {
                    push_all(
                        &mut matches,
                        "bonjoru",
                        "HUNSPELL_RULE_FR",
                        "misspelling",
                        "TYPOS",
                        "Faute de frappe possible.",
                        "bonjour",
                    );
                }

                Json(serde_json::json!({ "matches": matches }))
            }
        }),
    )
}

fn fixture_app() -> Router {
    Router::new()
        .route(
            "/",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-US"><head>
<title>Home Page</title>
<meta name="description" content="Clean overview page linking to test fixtures.">
</head><body>
<h1>Home</h1>
<p>Welcome to our website. Every link below leads to a fixture page.</p>
<a href="/clean">Clean</a>
<a href="/misspelt">Spelling</a>
<a href="/grammar">Grammar</a>
</body></html>"#,
                )
            }),
        )
        .route(
            "/clean",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-US"><head>
<title>Clean Technical Guide</title>
<meta name="description" content="A well-written description for modern engineering teams.">
</head><body>
<h1>Clean Guide</h1>
<p>Welcome to our guide. We build fast, reliable software with clear documentation and an HTML layout.</p>
</body></html>"#,
                )
            }),
        )
        .route(
            "/misspelt",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-US"><head>
<title>Welcme to Our Guide</title>
<meta name="description" content="We recieve orders every day.">
</head><body>
<h1>Overview</h1>
<p>This artical describes seperate events that occured yesterday.</p>
</body></html>"#,
                )
            }),
        )
        .route(
            "/grammar",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-US"><head>
<title>Grammar Check Page</title>
<meta name="description" content="This page contains deliberate grammatical issues.">
</head><body>
<h1>Grammar Examples</h1>
<p>We saw a apple on the the table. We should of checked earlier.</p>
</body></html>"#,
                )
            }),
        )
}

#[tokio::test]
async fn spelling_and_grammar_is_off_by_default_and_fires_via_languagetool() {
    let base = serve(fixture_app()).await;
    let seen: Arc<Mutex<Vec<HashMap<String, String>>>> = Arc::new(Mutex::new(Vec::new()));
    let lt_url = serve(mock_languagetool_app(seen.clone())).await;

    // 1. Default config: spelling & grammar checking is off -> zero LT requests, zero errors.
    let mut off_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        ..Default::default()
    };
    off_cfg.language_tool_config.server_url = Some(lt_url.clone());
    let off_crawl = crawl::run(off_cfg, CrawlMode::Spider, None).await;
    assert!(
        seen.lock().unwrap().is_empty(),
        "disabled spelling/grammar must not contact LanguageTool"
    );
    assert!(
        off_crawl.errors.is_empty(),
        "errors: {:?}",
        off_crawl.errors
    );
    for page in &off_crawl.pages {
        assert_eq!(page.spelling_errors, None);
        assert_eq!(page.grammar_errors, None);
        assert_eq!(page.total_language_errors, None);
        assert_eq!(page.language_check_error, None);
        assert!(!page
            .issues
            .iter()
            .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
        assert!(!page
            .issues
            .iter()
            .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));
    }

    // 2. Enabled via spellingAndGrammarMode = Auto against LanguageTool server.
    let mut on_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    on_cfg.language_tool_config.server_url = Some(lt_url);
    let on_crawl = crawl::run(on_cfg.clone(), CrawlMode::Spider, None).await;
    assert!(on_crawl.errors.is_empty(), "errors: {:?}", on_crawl.errors);
    assert!(
        !seen.lock().unwrap().is_empty(),
        "enabled crawl must query LanguageTool /v2/check"
    );

    let clean = on_crawl
        .by_url(&format!("{base}/clean"))
        .expect("clean page");
    assert_eq!(clean.spelling_errors, Some(0));
    assert_eq!(clean.grammar_errors, Some(0));
    assert_eq!(clean.language_check_error, None);

    let misspelt = on_crawl
        .by_url(&format!("{base}/misspelt"))
        .expect("misspelt page");
    assert_eq!(
        misspelt.spelling_errors,
        Some(5),
        "expected Welcme + recieve + artical + seperate + occured: {:?}",
        misspelt.language_errors
    );
    assert_eq!(misspelt.grammar_errors, Some(0));
    assert_eq!(misspelt.total_language_errors, Some(5));
    assert!(misspelt
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
    let sources: Vec<&str> = misspelt
        .language_errors
        .iter()
        .map(|e| e.source.as_str())
        .collect();
    assert!(sources.contains(&"Title"));
    assert!(sources.contains(&"Meta Description"));
    assert!(sources.contains(&"Content"));

    let grammar = on_crawl
        .by_url(&format!("{base}/grammar"))
        .expect("grammar page");
    assert_eq!(grammar.spelling_errors, Some(0));
    assert_eq!(
        grammar.grammar_errors,
        Some(3),
        "expected a apple + the the + should of: {:?}",
        grammar.language_errors
    );
    assert_eq!(grammar.total_language_errors, Some(3));
    assert!(grammar
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));

    // 3. Verify Content tab columns, bulk exports and Spelling & Grammar reports populate.
    let (_, content_cols, content_rows) =
        exports::tab_rows(&on_crawl, &on_cfg, "content", "All").expect("content tab");
    let addr_i = content_cols.iter().position(|c| c == "Address").unwrap();
    let spell_i = content_cols
        .iter()
        .position(|c| c == "Spelling Errors")
        .unwrap();
    let gram_i = content_cols
        .iter()
        .position(|c| c == "Grammar Errors")
        .unwrap();
    let tot_i = content_cols
        .iter()
        .position(|c| c == "Total Language Errors")
        .unwrap();
    let misspelt_row = content_rows
        .iter()
        .find(|r| r[addr_i] == format!("{base}/misspelt"))
        .expect("misspelt row in content tab");
    assert_eq!(misspelt_row[spell_i], "5");
    assert_eq!(misspelt_row[gram_i], "0");
    assert_eq!(misspelt_row[tot_i], "5");

    let (_, _, spell_bulk) =
        exports::bulk_rows(&on_crawl, &on_cfg, "all_spelling_errors").expect("all_spelling_errors");
    assert_eq!(spell_bulk.len(), 1);
    assert_eq!(spell_bulk[0][0], format!("{base}/misspelt"));
    assert_eq!(spell_bulk[0][1], "5");
    assert!(spell_bulk[0][3].contains("recieve -> receive"));

    let (_, _, gram_bulk) =
        exports::bulk_rows(&on_crawl, &on_cfg, "all_grammar_errors").expect("all_grammar_errors");
    assert_eq!(gram_bulk.len(), 1);
    assert_eq!(gram_bulk[0][0], format!("{base}/grammar"));
    assert_eq!(gram_bulk[0][1], "3");
    assert!(gram_bulk[0][3].contains("EN_A_VS_AN"));

    let tmp = TempDir::new("sf-spelling-reports");
    let err_path = reports::generate(
        &on_crawl,
        &on_cfg,
        "language_error",
        OutFormat::Csv,
        tmp.path(),
    )
    .expect("language_error report");
    let err_csv = std::fs::read_to_string(&err_path).expect("read language_error csv");
    assert!(err_csv.contains(&format!("{base}/misspelt")));
    assert!(err_csv.contains(&format!("{base}/grammar")));
    assert!(!err_csv.contains(&format!("{base}/clean")));

    let sum_path = reports::generate(
        &on_crawl,
        &on_cfg,
        "language_error_summary",
        OutFormat::Csv,
        tmp.path(),
    )
    .expect("language_error_summary report");
    let sum_csv = std::fs::read_to_string(&sum_path).expect("read summary csv");
    assert!(
        sum_csv.contains("en-US,4,2,5,3"),
        "unexpected summary csv:\n{sum_csv}"
    );
}

#[tokio::test]
async fn missing_or_failing_languagetool_surfaces_error_without_silent_fallback() {
    let base = serve(fixture_app()).await;

    // 1. No LanguageTool server configured -> must mark page failed (None counts, NOT 0),
    // record the error, render "Error" in tab columns, and refuse spelling/grammar exports & reports.
    let missing_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/misspelt")],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    let missing_crawl = crawl::run(missing_cfg.clone(), CrawlMode::Spider, None).await;
    assert!(
        missing_crawl
            .errors
            .iter()
            .any(|e| e.contains("SF_LANGUAGETOOL_URL")),
        "missing LanguageTool server must be recorded in crawl.errors, got: {:?}",
        missing_crawl.errors
    );
    let page = missing_crawl
        .by_url(&format!("{base}/misspelt"))
        .expect("page crawled");
    assert_eq!(
        page.spelling_errors, None,
        "failed check must leave spelling_errors unavailable (None), not 0"
    );
    assert_eq!(page.grammar_errors, None);
    assert_eq!(page.total_language_errors, None);
    assert!(
        page.language_check_error
            .as_deref()
            .is_some_and(|e| e.contains("SF_LANGUAGETOOL_URL")),
        "page must carry language_check_error, got: {:?}",
        page.language_check_error
    );
    let (_, cols, rows) =
        exports::tab_rows(&missing_crawl, &missing_cfg, "content", "All").expect("content tab");
    let spell_i = cols.iter().position(|c| c == "Spelling Errors").unwrap();
    let gram_i = cols.iter().position(|c| c == "Grammar Errors").unwrap();
    let tot_i = cols
        .iter()
        .position(|c| c == "Total Language Errors")
        .unwrap();
    assert_eq!(rows[0][spell_i], "Error");
    assert_eq!(rows[0][gram_i], "Error");
    assert_eq!(rows[0][tot_i], "Error");

    assert!(
        exports::bulk_rows(&missing_crawl, &missing_cfg, "all_spelling_errors").is_err(),
        "all_spelling_errors bulk export must fail closed on missing LanguageTool"
    );
    assert!(
        exports::bulk_rows(&missing_crawl, &missing_cfg, "all_grammar_errors").is_err(),
        "all_grammar_errors bulk export must fail closed on missing LanguageTool"
    );
    let tmp_missing = TempDir::new("sf-spelling-missing-reports");
    assert!(
        reports::generate(
            &missing_crawl,
            &missing_cfg,
            "language_error",
            OutFormat::Csv,
            tmp_missing.path(),
        )
        .is_err(),
        "language_error report must fail closed on missing LanguageTool"
    );
    assert!(
        reports::generate(
            &missing_crawl,
            &missing_cfg,
            "language_error_summary",
            OutFormat::Csv,
            tmp_missing.path(),
        )
        .is_err(),
        "language_error_summary report must fail closed on missing LanguageTool"
    );
    assert!(
        !tmp_missing.path().join("language_error.csv").exists()
            && !tmp_missing
                .path()
                .join("language_error_summary.csv")
                .exists(),
        "no 0-error language report files may be written on failure"
    );

    // 2. LanguageTool server returning HTTP 500 -> must fail closed, NEVER fall back, and refuse reports.
    let broken_lt = serve(Router::new().route(
        "/v2/check",
        post(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "service unavailable") }),
    ))
    .await;
    let mut failing_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/misspelt")],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    failing_cfg.language_tool_config.server_url = Some(broken_lt.clone());
    let failing_crawl = crawl::run(failing_cfg.clone(), CrawlMode::Spider, None).await;
    assert!(
        failing_crawl
            .errors
            .iter()
            .any(|e| e.contains("LanguageTool HTTP 500")),
        "LanguageTool HTTP 500 must surface in crawl.errors, got: {:?}",
        failing_crawl.errors
    );
    let failing_page = failing_crawl
        .by_url(&format!("{base}/misspelt"))
        .expect("page crawled");
    assert_eq!(
        failing_page.spelling_errors, None,
        "failed LanguageTool check must leave spelling_errors unavailable (None), not 0"
    );
    assert_eq!(failing_page.grammar_errors, None);
    assert_eq!(failing_page.total_language_errors, None);
    assert!(
        failing_page
            .language_check_error
            .as_deref()
            .is_some_and(|e| e.contains("500")),
        "page must carry HTTP 500 language_check_error, got: {:?}",
        failing_page.language_check_error
    );
    assert!(
        exports::bulk_rows(&failing_crawl, &failing_cfg, "all_spelling_errors").is_err(),
        "all_spelling_errors must refuse HTTP 500 crawl"
    );
    assert!(
        exports::bulk_rows(&failing_crawl, &failing_cfg, "all_grammar_errors").is_err(),
        "all_grammar_errors must refuse HTTP 500 crawl"
    );
    let tmp_500 = TempDir::new("sf-spelling-500-reports");
    assert!(
        reports::generate(
            &failing_crawl,
            &failing_cfg,
            "language_error",
            OutFormat::Csv,
            tmp_500.path(),
        )
        .is_err(),
        "language_error report must fail closed on HTTP 500"
    );
    assert!(
        reports::generate(
            &failing_crawl,
            &failing_cfg,
            "language_error_summary",
            OutFormat::Csv,
            tmp_500.path(),
        )
        .is_err(),
        "language_error_summary report must fail closed on HTTP 500"
    );
    assert!(
        !tmp_500.path().join("language_error.csv").exists()
            && !tmp_500.path().join("language_error_summary.csv").exists(),
        "no 0-error language report files may be written on HTTP 500"
    );

    // Even with allow_heuristic=true, an explicitly configured failing LanguageTool server
    // must still return Err instead of silently masking the service failure.
    let err = sfcore::spelling::check_page_with_options(
        &["Welcme Home".into()],
        &[],
        "We recieve orders every day.",
        Some("en-US"),
        &failing_cfg,
        Some(&broken_lt),
        true,
    )
    .await
    .expect_err("failing LanguageTool server must never fall back to heuristics");
    assert!(err.contains("500"), "unexpected error: {err}");
}

#[tokio::test]
async fn languagetool_profile_toggles_spell_and_grammar_independently() {
    let base = serve(fixture_app()).await;
    let lt_url = serve(mock_languagetool_app(Arc::new(Mutex::new(Vec::new())))).await;

    // Spell-only profile (SpiderConfigPersistableState shape)
    let mut spell_only = SpiderConfig::default();
    spell_only
        .merge_config_file(
            "spell-only.seospiderconfig",
            &serde_json::json!({
                "configVersion": 1,
                "languageToolConfig": {
                    "spellCheckEnabled": true,
                    "grammarCheckEnabled": false
                }
            }),
        )
        .expect("load spell-only profile");
    spell_only.start_urls = vec![base.clone()];
    spell_only.language_tool_config.server_url = Some(lt_url.clone());
    let c1 = crawl::run(spell_only, CrawlMode::Spider, None).await;
    assert!(c1.errors.is_empty(), "errors: {:?}", c1.errors);
    assert!(
        c1.by_url(&format!("{base}/misspelt"))
            .unwrap()
            .spelling_errors
            .unwrap_or(0)
            > 0
    );
    assert_eq!(
        c1.by_url(&format!("{base}/grammar"))
            .unwrap()
            .grammar_errors,
        None
    );

    // Grammar-only profile
    let mut grammar_only = SpiderConfig::default();
    grammar_only
        .merge_config_file(
            "grammar-only.seospiderconfig",
            &serde_json::json!({
                "configVersion": 1,
                "languageToolConfig": {
                    "spellCheckEnabled": false,
                    "grammarCheckEnabled": true
                }
            }),
        )
        .expect("load grammar-only profile");
    grammar_only.start_urls = vec![base.clone()];
    grammar_only.language_tool_config.server_url = Some(lt_url);
    let c2 = crawl::run(grammar_only, CrawlMode::Spider, None).await;
    assert!(c2.errors.is_empty(), "errors: {:?}", c2.errors);
    assert_eq!(
        c2.by_url(&format!("{base}/misspelt"))
            .unwrap()
            .spelling_errors,
        None
    );
    assert!(
        c2.by_url(&format!("{base}/grammar"))
            .unwrap()
            .grammar_errors
            .unwrap_or(0)
            > 0
    );
}

#[tokio::test]
async fn ignore_words_and_disabled_grammar_rules_work_in_real_crawl() {
    let app = Router::new()
        .route(
            "/",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-US"><head><title>Ignore Test</title></head>
<body>
<p>We recieve updates. Recieve them now. Seperate paths remain seperate.</p>
<p>We saw a apple on the the desk.</p>
<a href="/gb">British page</a>
</body></html>"#,
                )
            }),
        )
        .route(
            "/gb",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-GB"><head><title>British Page</title></head>
<body><p>We optimize our colour palette for clarity.</p></body></html>"#,
                )
            }),
        );
    let base = serve(app).await;
    let lt_url = serve(mock_languagetool_app(Arc::new(Mutex::new(Vec::new())))).await;

    // Lowercase "recieve" ignores both "recieve" and "Recieve".
    // Capitalised "Seperate" ignores only "Seperate", NOT lowercase "seperate".
    // Disabling EN_A_VS_AN suppresses "a apple" while "the the" still fires.
    // Default en-GB disabledGrammarRules contains OXFORD_SPELLING_Z_NOT_S so "optimize" is clean.
    let mut cfg = SpiderConfig::default();
    cfg.merge_config_file(
        "rules.seospiderconfig",
        &serde_json::json!({
            "configVersion": 1,
            "languageToolConfig": {
                "spellCheckEnabled": true,
                "grammarCheckEnabled": true,
                "ignoreWords": {
                    "ignoreWords": {
                        "en-US": "recieve\nSeperate"
                    }
                },
                "disabledGrammarRules": {
                    "en-US": ["EN_A_VS_AN"]
                }
            }
        }),
    )
    .expect("load profile");
    cfg.start_urls = vec![base.clone()];
    cfg.language_tool_config.server_url = Some(lt_url.clone());
    let c = crawl::run(cfg, CrawlMode::Spider, None).await;
    assert!(c.errors.is_empty(), "errors: {:?}", c.errors);

    let home = c.by_url(&format!("{base}/")).expect("home");
    assert_eq!(
        home.spelling_errors,
        Some(1),
        "only lowercase 'seperate' should fire: {:?}",
        home.language_errors
    );
    assert_eq!(
        home.language_errors
            .iter()
            .find(|e| e.kind == LanguageErrorKind::Spelling)
            .unwrap()
            .text,
        "seperate"
    );
    assert_eq!(
        home.grammar_errors,
        Some(1),
        "EN_A_VS_AN disabled so only repeat rule fires: {:?}",
        home.language_errors
    );
    assert_eq!(
        home.language_errors
            .iter()
            .find(|e| e.kind == LanguageErrorKind::Grammar)
            .unwrap()
            .rule_id,
        "ENGLISH_WORD_REPEAT_RULE"
    );

    let gb = c.by_url(&format!("{base}/gb")).expect("gb");
    assert_eq!(
        gb.spelling_errors,
        Some(0),
        "en-GB accepts 'colour' and disables OXFORD_SPELLING_Z_NOT_S by default: {:?}",
        gb.language_errors
    );

    // Clearing en-GB's disabledGrammarRules enables OXFORD_SPELLING_Z_NOT_S on "optimize".
    let mut oxford_cfg = SpiderConfig::default();
    oxford_cfg
        .merge_config_file(
            "oxford.seospiderconfig",
            &serde_json::json!({
                "configVersion": 1,
                "languageToolConfig": {
                    "spellCheckEnabled": true,
                    "grammarCheckEnabled": false,
                    "disabledGrammarRules": {
                        "en-GB": []
                    }
                }
            }),
        )
        .expect("load oxford profile");
    oxford_cfg.start_urls = vec![format!("{base}/gb")];
    oxford_cfg.language_tool_config.server_url = Some(lt_url);
    let c_ox = crawl::run(oxford_cfg, CrawlMode::Spider, None).await;
    assert!(c_ox.errors.is_empty(), "errors: {:?}", c_ox.errors);
    let gb_ox = c_ox.by_url(&format!("{base}/gb")).expect("gb");
    assert_eq!(gb_ox.spelling_errors, Some(1));
    assert_eq!(gb_ox.language_errors[0].rule_id, "OXFORD_SPELLING_Z_NOT_S");
}

#[tokio::test]
async fn auto_vs_manual_language_mode_respects_html_lang_and_dialect() {
    let app = Router::new()
        .route(
            "/",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="en-GB"><head><title>UK Colour Guide</title></head>
<body>
<p>Our favourite colour scheme is clean.</p>
<a href="/fr">French</a>
</body></html>"#,
                )
            }),
        )
        .route(
            "/fr",
            get(|| async {
                Html(
                    r#"<!doctype html><html lang="fr"><head><title>Bonjour</title></head>
<body><p>Dire bonjoru sur notre site web.</p></body></html>"#,
                )
            }),
        );
    let base = serve(app).await;
    let lt_url = serve(mock_languagetool_app(Arc::new(Mutex::new(Vec::new())))).await;

    // AUTO: en-GB page accepts favourite & colour; French page is sent to LanguageTool as fr-FR
    // and catches the French misspelling "bonjoru".
    let mut auto_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    auto_cfg.language_tool_config.server_url = Some(lt_url.clone());
    let c_auto = crawl::run(auto_cfg, CrawlMode::Spider, None).await;
    assert!(c_auto.errors.is_empty(), "errors: {:?}", c_auto.errors);
    assert_eq!(
        c_auto.by_url(&format!("{base}/")).unwrap().spelling_errors,
        Some(0)
    );
    let fr = c_auto.by_url(&format!("{base}/fr")).unwrap();
    assert_eq!(
        fr.spelling_errors,
        Some(1),
        "errors: {:?}",
        fr.language_errors
    );
    assert_eq!(fr.language_errors[0].text, "bonjoru");

    // MANUAL with en-US: UK page is checked in en-US and flags favourite + colour.
    let mut manual_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        spelling_and_grammar_mode: SpellingGrammarMode::Manual,
        spelling_and_grammar_language: "en-US".into(),
        ..Default::default()
    };
    manual_cfg.language_tool_config.server_url = Some(lt_url);
    let c_manual = crawl::run(manual_cfg, CrawlMode::Spider, None).await;
    assert!(c_manual.errors.is_empty(), "errors: {:?}", c_manual.errors);
    let uk_as_us = c_manual.by_url(&format!("{base}/")).unwrap();
    assert!(
        uk_as_us.spelling_errors.unwrap_or(0) >= 2,
        "en-US manual mode should flag UK spellings: {:?}",
        uk_as_us.language_errors
    );
}

#[tokio::test]
async fn external_languagetool_http_endpoint_integrates_end_to_end() {
    let seen: Arc<Mutex<Vec<HashMap<String, String>>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_cl = seen.clone();

    let lt_app = Router::new().route(
        "/v2/check",
        post(move |Form(params): Form<HashMap<String, String>>| {
            let seen_cl = seen_cl.clone();
            async move {
                let text = params.get("text").cloned().unwrap_or_default();
                seen_cl.lock().unwrap().push(params);
                let mut matches = Vec::new();
                if let Some(pos) = text.find("baddword") {
                    matches.push(serde_json::json!({
                        "message": "Possible spelling mistake found.",
                        "offset": pos,
                        "length": "baddword".len(),
                        "replacements": [{ "value": "bad word" }],
                        "rule": {
                            "id": "MORFOLOGIK_RULE_EN_US",
                            "issueType": "misspelling",
                            "category": { "id": "TYPOS" }
                        }
                    }));
                }
                if let Some(pos) = text.find("ignoreme") {
                    matches.push(serde_json::json!({
                        "message": "Possible spelling mistake found.",
                        "offset": pos,
                        "length": "ignoreme".len(),
                        "replacements": [{ "value": "ignore me" }],
                        "rule": {
                            "id": "MORFOLOGIK_RULE_EN_US",
                            "issueType": "misspelling",
                            "category": { "id": "TYPOS" }
                        }
                    }));
                }
                if let Some(pos) = text.find("an dog") {
                    matches.push(serde_json::json!({
                        "message": "Use 'a' instead of 'an'.",
                        "offset": pos,
                        "length": "an dog".len(),
                        "replacements": [{ "value": "a dog" }],
                        "rule": {
                            "id": "EN_A_VS_AN",
                            "issueType": "misspelling_no",
                            "category": { "id": "MISC" }
                        }
                    }));
                }
                Json(serde_json::json!({ "matches": matches }))
            }
        }),
    );
    let lt_url = serve(lt_app).await;

    let mut cfg = SpiderConfig::default();
    cfg.language_tool_config.spell_check_enabled = true;
    cfg.language_tool_config.grammar_check_enabled = true;
    cfg.language_tool_config
        .ignore_words
        .ignore_words
        .insert("en-US".into(), "ignoreme".into());
    cfg.language_tool_config
        .disabled_grammar_rules
        .insert("en-US".into(), vec!["SOME_DISABLED_RULE".into()]);

    let outcome = sfcore::spelling::check_page_with_endpoint(
        &["Title with baddword".into()],
        &[],
        "Body mentions ignoreme and an dog.",
        Some("en-US"),
        &cfg,
        Some(&lt_url),
    )
    .await
    .expect("LanguageTool request succeeds");

    assert_eq!(outcome.spelling_errors, 1, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.grammar_errors, 1, "errors: {:?}", outcome.errors);
    // Order matches id704034140: Content -> Meta Description -> Title.
    assert_eq!(outcome.errors[0].text, "an dog");
    assert_eq!(outcome.errors[0].rule_id, "EN_A_VS_AN");
    assert_eq!(outcome.errors[0].source, "Content");
    assert_eq!(outcome.errors[1].text, "baddword");
    assert_eq!(outcome.errors[1].source, "Title");
    assert_eq!(outcome.errors[1].suggestion.as_deref(), Some("bad word"));

    let recorded = seen.lock().unwrap();
    assert_eq!(recorded.len(), 2);
    assert_eq!(
        recorded[0].get("language").map(String::as_str),
        Some("en-US")
    );
    assert_eq!(
        recorded[0].get("disabledRules").map(String::as_str),
        Some("SOME_DISABLED_RULE")
    );
}

#[tokio::test]
async fn render_mode_language_check_uses_rendered_title_meta_and_content_without_storing_html() {
    if sfcore::cdp::find_chrome().is_none() {
        eprintln!("SKIPPED render-mode spelling test: no Chrome/Chromium found");
        return;
    }

    // Served markup has one set of typos (`seperate`, `occured`, `favourite`); client-side JS
    // replaces all three (title, meta description, body) with a completely different set
    // (`Welcme`, `recieve`, `artical` + `a apple`).
    let app = Router::new().route(
        "/",
        get(|| async {
            Html(
                r#"<!doctype html><html lang="en-US"><head>
<title>Seperate Served Title</title>
<meta name="description" content="An error occured in served markup.">
</head><body>
<p id="copy">Served favourite paragraph.</p>
<script>
document.title = "Welcme Rendered Title";
document.querySelector('meta[name="description"]').setAttribute("content", "We recieve rendered orders.");
document.getElementById("copy").textContent = "This artical describes a apple.";
</script>
</body></html>"#,
            )
        }),
    );
    let base = serve(app).await;
    let lt_url = serve(mock_languagetool_app(Arc::new(Mutex::new(Vec::new())))).await;

    // 1. STANDARD mode inspects served markup -> flags served typos only.
    let mut std_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        store_rendered_html: false,
        ..Default::default()
    };
    std_cfg.language_tool_config.server_url = Some(lt_url.clone());
    let std_crawl = crawl::run(std_cfg, CrawlMode::Spider, None).await;
    assert!(
        std_crawl.errors.is_empty(),
        "errors: {:?}",
        std_crawl.errors
    );
    let std_page = std_crawl.by_url(&format!("{base}/")).expect("served page");
    assert_eq!(std_page.spelling_errors, Some(3));
    assert_eq!(std_page.grammar_errors, Some(0));
    let std_words: Vec<&str> = std_page
        .language_errors
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    assert!(std_words.contains(&"Seperate"), "{std_words:?}");
    assert!(std_words.contains(&"occured"), "{std_words:?}");
    assert!(std_words.contains(&"favourite"), "{std_words:?}");

    // 2. RENDER mode with `store_rendered_html = false` (default) must inspect the rendered
    // title, meta description, and content area -> catches all 3 rendered sources and none
    // of the overwritten served typos.
    let mut render_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        crawler_mode: sfcore::config::CrawlerMode::Render,
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        store_rendered_html: false,
        enable_screenshots: false,
        ..Default::default()
    };
    render_cfg.language_tool_config.server_url = Some(lt_url);
    let render_crawl = crawl::run(render_cfg, CrawlMode::Spider, None).await;
    assert!(
        render_crawl.errors.is_empty(),
        "errors: {:?}",
        render_crawl.errors
    );
    let page = render_crawl
        .by_url(&format!("{base}/"))
        .expect("rendered page");
    assert_eq!(
        page.spelling_errors,
        Some(3),
        "expected rendered Welcme (Title), recieve (Meta Description), artical (Content): {:?}",
        page.language_errors
    );
    assert_eq!(
        page.grammar_errors,
        Some(1),
        "expected rendered 'a apple' (Content): {:?}",
        page.language_errors
    );
    let rendered_words: Vec<&str> = page
        .language_errors
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    assert!(rendered_words.contains(&"Welcme"), "{rendered_words:?}");
    assert!(rendered_words.contains(&"recieve"), "{rendered_words:?}");
    assert!(rendered_words.contains(&"artical"), "{rendered_words:?}");
    assert!(rendered_words.contains(&"a apple"), "{rendered_words:?}");
    for stale in ["Seperate", "occured", "favourite"] {
        assert!(
            !rendered_words.contains(&stale),
            "served typo `{stale}` leaked into RENDER-mode language check: {rendered_words:?}"
        );
    }
    let sources: Vec<&str> = page
        .language_errors
        .iter()
        .map(|e| e.source.as_str())
        .collect();
    assert!(sources.contains(&"Title"), "missing Title: {sources:?}");
    assert!(
        sources.contains(&"Meta Description"),
        "missing Meta Description: {sources:?}"
    );
    assert!(sources.contains(&"Content"), "missing Content: {sources:?}");
}

#[tokio::test]
async fn languagetool_caps_each_source_segment_at_max_in_content_meta_title_order() {
    use sfcore::spelling::MAX_LANGUAGE_ERRORS;

    fn make_segment_and_matches(
        prefix: &str,
        tokens: &[(String, bool, Option<&str>)],
    ) -> (String, Vec<serde_json::Value>) {
        let mut text = String::new();
        let mut matches = Vec::new();
        for (idx, (word, is_spelling, custom_rule)) in tokens.iter().enumerate() {
            if idx > 0 {
                text.push(' ');
            }
            let offset = text.chars().count();
            text.push_str(word);
            let length = word.chars().count();
            let rule = if *is_spelling {
                serde_json::json!({
                    "id": custom_rule.unwrap_or("MORFOLOGIK_RULE_EN_US"),
                    "issueType": "misspelling",
                    "category": { "id": "TYPOS" }
                })
            } else {
                serde_json::json!({
                    "id": custom_rule.unwrap_or("EN_A_VS_AN"),
                    "issueType": "grammar",
                    "category": { "id": "GRAMMAR" }
                })
            };
            matches.push(serde_json::json!({
                "message": format!("{prefix} issue {idx}"),
                "offset": offset,
                "length": length,
                "replacements": [{ "value": format!("fix_{word}") }],
                "rule": rule
            }));
        }
        (text, matches)
    }

    // 1. Per-segment 400 cap in id704034140 order (Content -> Meta Description -> Title):
    //    Each source exceeds 400 matches (plus ignored words / disabled rules at the front).
    //    Every source must be requested (reaching 400 in Content must NOT skip Meta or Title),
    //    each is independently capped at 400, yielding 1200 errors total in
    //    Content (0..400) -> Meta Description (400..800) -> Title (800..1200) order.
    let mut content_tokens = Vec::with_capacity(460);
    for _ in 0..10 {
        content_tokens.push(("ignoreme".to_string(), true, None));
    }
    for i in 0..450 {
        // Alternating spelling/grammar -> 200 spelling + 200 grammar in first 400.
        content_tokens.push((format!("content{i}"), i % 2 == 0, None));
    }

    let mut meta_tokens = Vec::with_capacity(455);
    for _ in 0..5 {
        meta_tokens.push((
            "disabledmeta".to_string(),
            false,
            Some("SOME_DISABLED_RULE"),
        ));
    }
    for i in 0..450 {
        // All grammar -> 0 spelling + 400 grammar in first 400.
        meta_tokens.push((format!("meta{i}"), false, None));
    }

    let mut title_tokens = Vec::with_capacity(455);
    for _ in 0..5 {
        title_tokens.push(("ignoreme".to_string(), true, None));
    }
    for i in 0..450 {
        // All spelling -> 400 spelling + 0 grammar in first 400.
        title_tokens.push((format!("title{i}"), true, None));
    }

    let (content_text, content_matches) = make_segment_and_matches("content", &content_tokens);
    let (meta_text, meta_matches) = make_segment_and_matches("meta", &meta_tokens);
    let (title_text, title_matches) = make_segment_and_matches("title", &title_tokens);

    let content_key = content_text.clone();
    let meta_key = meta_text.clone();
    let title_key = title_text.clone();
    let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let requests_cl = requests.clone();

    let lt_app = Router::new().route(
        "/v2/check",
        post(move |Form(params): Form<HashMap<String, String>>| {
            let requests_cl = requests_cl.clone();
            let content_key = content_key.clone();
            let meta_key = meta_key.clone();
            let title_key = title_key.clone();
            let content_matches = content_matches.clone();
            let meta_matches = meta_matches.clone();
            let title_matches = title_matches.clone();
            async move {
                let text = params.get("text").cloned().unwrap_or_default();
                requests_cl.lock().unwrap().push(text.clone());
                let matches = if text == content_key {
                    content_matches
                } else if text == meta_key {
                    meta_matches
                } else if text == title_key {
                    title_matches
                } else {
                    Vec::new()
                };
                Json(serde_json::json!({ "matches": matches }))
            }
        }),
    );
    let lt_url = serve(lt_app).await;

    let mut cfg = SpiderConfig::default();
    cfg.language_tool_config.spell_check_enabled = true;
    cfg.language_tool_config.grammar_check_enabled = true;
    cfg.language_tool_config
        .ignore_words
        .ignore_words
        .insert("en-US".into(), "ignoreme".into());
    cfg.language_tool_config
        .disabled_grammar_rules
        .insert("en-US".into(), vec!["SOME_DISABLED_RULE".into()]);

    let outcome = sfcore::spelling::check_page_with_endpoint(
        std::slice::from_ref(&title_text),
        std::slice::from_ref(&meta_text),
        &content_text,
        Some("en-US"),
        &cfg,
        Some(&lt_url),
    )
    .await
    .expect("LanguageTool request succeeds");

    // All three sources must be queried in Content -> Meta Description -> Title order.
    {
        let seen_requests = requests.lock().unwrap();
        assert_eq!(seen_requests.len(), 3);
        assert_eq!(seen_requests[0], content_text);
        assert_eq!(seen_requests[1], meta_text);
        assert_eq!(seen_requests[2], title_text);
    }

    // 400 per segment * 3 segments = 1200 total errors.
    assert_eq!(outcome.errors.len(), 3 * MAX_LANGUAGE_ERRORS);
    assert_eq!(
        (outcome.spelling_errors + outcome.grammar_errors) as usize,
        3 * MAX_LANGUAGE_ERRORS
    );
    // Content: 200 spelling + 200 grammar; Meta: 0 spelling + 400 grammar; Title: 400 spelling + 0 grammar.
    assert_eq!(outcome.spelling_errors, 200 + 400);
    assert_eq!(outcome.grammar_errors, 200 + 400);

    // Source order strictly preserved: Content (0..400), Meta Description (400..800), Title (800..1200).
    assert!(outcome.errors[0..400].iter().all(|e| e.source == "Content"));
    assert!(outcome.errors[400..800]
        .iter()
        .all(|e| e.source == "Meta Description"));
    assert!(outcome.errors[800..1200]
        .iter()
        .all(|e| e.source == "Title"));
    assert_eq!(outcome.errors[0].text, "content0");
    assert_eq!(outcome.errors[399].text, "content399");
    assert_eq!(outcome.errors[400].text, "meta0");
    assert_eq!(outcome.errors[799].text, "meta399");
    assert_eq!(outcome.errors[800].text, "title0");
    assert_eq!(outcome.errors[1199].text, "title399");
    assert!(outcome.errors.iter().all(|e| e.text != "ignoreme"));
    assert!(outcome
        .errors
        .iter()
        .all(|e| e.rule_id != "SOME_DISABLED_RULE"));

    // 2. Opt-in offline heuristic respects the exact same per-segment 400 cap and source order.
    let many_content_typos = std::iter::repeat_n("seperate", 450)
        .collect::<Vec<_>>()
        .join(" ");
    let many_meta_typos = std::iter::repeat_n("occured", 450)
        .collect::<Vec<_>>()
        .join(" ");
    let offline_outcome = sfcore::spelling::check_page_with_options(
        &["recieve".into()],
        &[many_meta_typos],
        &many_content_typos,
        Some("en-US"),
        &cfg,
        None,
        true,
    )
    .await
    .expect("opt-in heuristic succeeds for en-US");
    assert_eq!(offline_outcome.errors.len(), 2 * MAX_LANGUAGE_ERRORS + 1);
    assert_eq!(
        (offline_outcome.spelling_errors + offline_outcome.grammar_errors) as usize,
        2 * MAX_LANGUAGE_ERRORS + 1
    );
    assert!(offline_outcome.errors[0..400]
        .iter()
        .all(|e| e.source == "Content" && e.text == "seperate"));
    assert!(offline_outcome.errors[400..800]
        .iter()
        .all(|e| e.source == "Meta Description" && e.text == "occured"));
    assert_eq!(offline_outcome.errors[800].source, "Title");
    assert_eq!(offline_outcome.errors[800].text, "recieve");
}

#[tokio::test]
async fn duplicate_titles_and_meta_descriptions_only_check_primary_values() {
    let seen_texts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_cl = seen_texts.clone();

    let lt_app = Router::new().route(
        "/v2/check",
        post(move |Form(params): Form<HashMap<String, String>>| {
            let seen_cl = seen_cl.clone();
            async move {
                let text = params.get("text").cloned().unwrap_or_default();
                seen_cl.lock().unwrap().push(text.clone());
                let mut matches = Vec::new();
                for typo in [
                    "bodytypo",
                    "primarymetatypo",
                    "secondmetatypo",
                    "primarytitletypo",
                    "secondtitletypo",
                ] {
                    if let Some(pos) = text.find(typo) {
                        matches.push(serde_json::json!({
                            "message": "Possible spelling mistake found.",
                            "offset": pos,
                            "length": typo.len(),
                            "replacements": [{ "value": "fixed" }],
                            "rule": {
                                "id": "MORFOLOGIK_RULE_EN_US",
                                "issueType": "misspelling",
                                "category": { "id": "TYPOS" }
                            }
                        }));
                    }
                }
                Json(serde_json::json!({ "matches": matches }))
            }
        }),
    );
    let lt_url = serve(lt_app).await;

    let site_app = Router::new().route(
        "/",
        get(|| async {
            Html(
                r#"<!doctype html><html lang="en-US"><head>
<title>Primary primarytitletypo</title>
<title>Duplicate secondtitletypo</title>
<meta name="description" content="Primary primarymetatypo">
<meta name="description" content="Duplicate secondmetatypo">
</head><body>
<p>Clean paragraph with bodytypo inside.</p>
</body></html>"#,
            )
        }),
    );
    let base = serve(site_app).await;

    let mut cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        ..Default::default()
    };
    cfg.language_tool_config.spell_check_enabled = true;
    cfg.language_tool_config.grammar_check_enabled = false;
    cfg.language_tool_config.server_url = Some(lt_url);

    let c = crawl::run(cfg, CrawlMode::Spider, None).await;
    assert!(c.errors.is_empty(), "errors: {:?}", c.errors);
    let page = c.by_url(&format!("{base}/")).expect("home page");

    // Both duplicate tags must still be extracted on the page model.
    assert_eq!(page.titles.len(), 2);
    assert_eq!(page.meta_descriptions.len(), 2);

    // LanguageTool is called exactly once per segment (Content -> Meta Description -> Title),
    // using only the primary Meta Description and primary Title as in 25.2.0 (`id704034140`).
    let requests = seen_texts.lock().unwrap().clone();
    assert_eq!(
        requests.len(),
        3,
        "expected exactly 3 LanguageTool calls (Content, primary Meta, primary Title), got: {requests:?}"
    );
    assert!(requests[0].contains("bodytypo"));
    assert!(!requests[0].contains("secondtitletypo"));
    assert_eq!(requests[1], "Primary primarymetatypo");
    assert_eq!(requests[2], "Primary primarytitletypo");

    // Only errors from Content, primary Meta Description, and primary Title are counted.
    assert_eq!(page.spelling_errors, Some(3));
    assert_eq!(page.total_language_errors, Some(3));
    let sources_and_words: Vec<(&str, &str)> = page
        .language_errors
        .iter()
        .map(|e| (e.source.as_str(), e.text.as_str()))
        .collect();
    assert_eq!(
        sources_and_words,
        vec![
            ("Content", "bodytypo"),
            ("Meta Description", "primarymetatypo"),
            ("Title", "primarytitletypo"),
        ]
    );
}

#[tokio::test]
async fn languagetool_utf16_offsets_with_emojis_extract_exact_text_and_respect_ignore_words() {
    // LanguageTool's /v2/check serializes Java RuleMatch.getFromPos()/getToPos(),
    // which are UTF-16 code-unit offsets and lengths (each astral emoji = 2 units).
    let lt_app = Router::new().route(
        "/v2/check",
        post(|Form(params): Form<HashMap<String, String>>| async move {
            let text = params.get("text").cloned().unwrap_or_default();
            let mut matches = Vec::new();
            for (typo, replacement) in [("recieve", "receive"), ("seperate", "separate")] {
                if let Some(byte_pos) = text.find(typo) {
                    let utf16_offset = text[..byte_pos].encode_utf16().count();
                    let utf16_len = typo.encode_utf16().count();
                    matches.push(serde_json::json!({
                        "message": "Possible spelling mistake found.",
                        "offset": utf16_offset,
                        "length": utf16_len,
                        "replacements": [{ "value": replacement }],
                        "rule": {
                            "id": "MORFOLOGIK_RULE_EN_US",
                            "issueType": "misspelling",
                            "category": { "id": "TYPOS" }
                        }
                    }));
                }
            }
            Json(serde_json::json!({ "matches": matches }))
        }),
    );
    let lt_url = serve(lt_app).await;

    // Two astral emojis (🚀🔥 = 4 UTF-16 units, 2 Unicode scalars) precede both typos,
    // plus an astral emoji in the title. With scalar-based slicing, `recieve` would slice
    // two characters too far right ("cieve an"), breaking both `error.text` and `ignore_words`.
    let site_app = Router::new().route(
        "/",
        get(|| async {
            Html(
                r#"<!doctype html><html lang="en-US"><head>
<title>🎉 Launch recieve</title>
</head><body>
<p>🚀🔥 We recieve updates and keep seperate logs.</p>
</body></html>"#,
            )
        }),
    );
    let base = serve(site_app).await;

    let mut cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        ..Default::default()
    };
    cfg.language_tool_config.spell_check_enabled = true;
    cfg.language_tool_config.grammar_check_enabled = false;
    cfg.language_tool_config.server_url = Some(lt_url);
    cfg.language_tool_config
        .ignore_words
        .ignore_words
        .insert("en-US".into(), "recieve".into());

    let c = crawl::run(cfg, CrawlMode::Spider, None).await;
    assert!(c.errors.is_empty(), "errors: {:?}", c.errors);
    let page = c.by_url(&format!("{base}/")).expect("home page");

    // `recieve` after `🎉` (Title) and after `🚀🔥` (Content) must both be extracted as
    // `"recieve"` and suppressed by `ignore_words`; only `seperate` remains with exact text.
    assert_eq!(
        page.spelling_errors,
        Some(1),
        "errors: {:?}",
        page.language_errors
    );
    assert_eq!(page.total_language_errors, Some(1));
    assert_eq!(page.language_errors.len(), 1);
    assert_eq!(page.language_errors[0].source, "Content");
    assert_eq!(page.language_errors[0].text, "seperate");
    assert_eq!(
        page.language_errors[0].suggestion.as_deref(),
        Some("separate")
    );
}
