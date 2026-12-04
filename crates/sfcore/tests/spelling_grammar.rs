//! End-to-end behavioural tests for spelling & grammar checking.
//!
//! Covers real HTTP crawls (disabled by default, enabled via `spellingAndGrammarMode`
//! and via `languageToolConfig` profiles), independent spell/grammar switches,
//! `ignoreWords` case rules, `disabledGrammarRules` (including the `en-GB` Oxford
//! default), `AUTO` vs `MANUAL` language resolution, reports/exports, and the
//! external LanguageTool `/v2/check` HTTP client.

use axum::extract::Form;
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
async fn spelling_and_grammar_is_off_by_default_and_fires_when_enabled() {
    let base = serve(fixture_app()).await;

    // 1. Default config: spelling & grammar checking is off -> zero errors, filters silent.
    let off_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        ..Default::default()
    };
    let off_crawl = crawl::run(off_cfg, CrawlMode::Spider, None).await;
    for page in &off_crawl.pages {
        assert_eq!(
            page.spelling_errors, 0,
            "default should not flag {}",
            page.address
        );
        assert_eq!(
            page.grammar_errors, 0,
            "default should not flag {}",
            page.address
        );
        assert_eq!(page.total_language_errors, 0);
        assert!(!page
            .issues
            .iter()
            .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
        assert!(!page
            .issues
            .iter()
            .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));
    }

    // 2. Enabled via spellingAndGrammarMode = Auto.
    let on_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    let on_crawl = crawl::run(on_cfg.clone(), CrawlMode::Spider, None).await;

    let clean = on_crawl
        .by_url(&format!("{base}/clean"))
        .expect("clean page");
    assert_eq!(
        clean.spelling_errors, 0,
        "clean errors: {:?}",
        clean.language_errors
    );
    assert_eq!(
        clean.grammar_errors, 0,
        "clean errors: {:?}",
        clean.language_errors
    );
    assert!(!clean
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
    assert!(!clean
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));

    let misspelt = on_crawl
        .by_url(&format!("{base}/misspelt"))
        .expect("misspelt page");
    assert_eq!(
        misspelt.spelling_errors, 5,
        "expected Welcme + recieve + artical + seperate + occured: {:?}",
        misspelt.language_errors
    );
    assert_eq!(misspelt.grammar_errors, 0);
    assert_eq!(misspelt.total_language_errors, 5);
    assert!(misspelt
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
    assert!(!misspelt
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));
    // Verify Title, Meta Description and Content were all checked (LanguageToolConfig scope).
    let sources: Vec<&str> = misspelt
        .language_errors
        .iter()
        .map(|e| e.source.as_str())
        .collect();
    assert!(
        sources.contains(&"Title"),
        "missing Title source: {sources:?}"
    );
    assert!(
        sources.contains(&"Meta Description"),
        "missing Meta Description source: {sources:?}"
    );
    assert!(
        sources.contains(&"Content"),
        "missing Content source: {sources:?}"
    );

    let grammar = on_crawl
        .by_url(&format!("{base}/grammar"))
        .expect("grammar page");
    assert_eq!(
        grammar.spelling_errors, 0,
        "grammar errors: {:?}",
        grammar.language_errors
    );
    assert_eq!(
        grammar.grammar_errors, 3,
        "expected a apple + the the + should of: {:?}",
        grammar.language_errors
    );
    assert_eq!(grammar.total_language_errors, 3);
    assert!(grammar
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));
    assert!(!grammar
        .issues
        .iter()
        .any(|i| i == "CONTENT_LANGUAGE_ERRORS_MISSPELT"));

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
async fn languagetool_profile_toggles_spell_and_grammar_independently() {
    let base = serve(fixture_app()).await;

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
    let c1 = crawl::run(spell_only, CrawlMode::Spider, None).await;
    assert!(
        c1.by_url(&format!("{base}/misspelt"))
            .unwrap()
            .spelling_errors
            > 0
    );
    assert_eq!(
        c1.by_url(&format!("{base}/grammar"))
            .unwrap()
            .grammar_errors,
        0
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
    let c2 = crawl::run(grammar_only, CrawlMode::Spider, None).await;
    assert_eq!(
        c2.by_url(&format!("{base}/misspelt"))
            .unwrap()
            .spelling_errors,
        0
    );
    assert!(
        c2.by_url(&format!("{base}/grammar"))
            .unwrap()
            .grammar_errors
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
    let c = crawl::run(cfg, CrawlMode::Spider, None).await;

    let home = c.by_url(&format!("{base}/")).expect("home");
    assert_eq!(
        home.spelling_errors, 1,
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
        home.grammar_errors, 1,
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
        gb.spelling_errors, 0,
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
    let c_ox = crawl::run(oxford_cfg, CrawlMode::Spider, None).await;
    let gb_ox = c_ox.by_url(&format!("{base}/gb")).expect("gb");
    assert_eq!(gb_ox.spelling_errors, 1);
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
<body><p>Bienvenue sur notre site web ; tout fonctionne bien !</p></body></html>"#,
                )
            }),
        );
    let base = serve(app).await;

    // AUTO: en-GB page accepts favourite & colour; French page accepts French punctuation spacing.
    let auto_cfg = SpiderConfig {
        start_urls: vec![base.clone()],
        spelling_and_grammar_mode: SpellingGrammarMode::Auto,
        ..Default::default()
    };
    let c_auto = crawl::run(auto_cfg, CrawlMode::Spider, None).await;
    assert_eq!(
        c_auto.by_url(&format!("{base}/")).unwrap().spelling_errors,
        0
    );
    assert_eq!(
        c_auto
            .by_url(&format!("{base}/fr"))
            .unwrap()
            .spelling_errors,
        0
    );
    assert_eq!(
        c_auto.by_url(&format!("{base}/fr")).unwrap().grammar_errors,
        0
    );

    // MANUAL with en-US: UK page is checked in en-US and flags favourite + colour.
    let manual_cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        spelling_and_grammar_mode: SpellingGrammarMode::Manual,
        spelling_and_grammar_language: "en-US".into(),
        ..Default::default()
    };
    let c_manual = crawl::run(manual_cfg, CrawlMode::Spider, None).await;
    let uk_as_us = c_manual.by_url(&format!("{base}/")).unwrap();
    assert!(
        uk_as_us.spelling_errors >= 2,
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
    .await;

    assert_eq!(outcome.spelling_errors, 1, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.grammar_errors, 1, "errors: {:?}", outcome.errors);
    assert_eq!(outcome.errors[0].text, "baddword");
    assert_eq!(outcome.errors[0].source, "Title");
    assert_eq!(outcome.errors[0].suggestion.as_deref(), Some("bad word"));
    assert_eq!(outcome.errors[1].text, "an dog");
    assert_eq!(outcome.errors[1].rule_id, "EN_A_VS_AN");
    assert_eq!(outcome.errors[1].source, "Content");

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
