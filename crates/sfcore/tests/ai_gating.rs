//! An AI provider with no credential must refuse locally, not make a request.
//!
//! `AiClient::from_config` defaulted the provider to `openai` with an empty key, so
//! `sf_semantic_search` (and any other AI call) sent a real Bearer request and reported the
//! 401: an outbound call the user never asked for, and an error that reads like a rejected key
//! rather than a missing one. Ollama runs locally and takes no key.

use sfcore::ai::{semantic_search, AiClient};
use sfcore::config::SpiderConfig;

#[test]
fn a_cloud_provider_without_a_credential_is_refused() {
    let cfg = SpiderConfig::default();
    // `.err()` rather than `expect_err`: `AiClient` deliberately has no `Debug`, because it holds
    // the key.
    let err = AiClient::from_config(&cfg, None)
        .err()
        .expect("a client was built with no key");
    assert!(
        err.contains("is not connected"),
        "the error should say the provider is not connected, was: {err}"
    );
    assert!(
        !err.contains("401"),
        "a missing credential must not be reported as a rejected one: {err}"
    );
}

#[test]
fn each_named_provider_reports_its_own_missing_credential() {
    for provider in ["openai", "gemini", "anthropic"] {
        let mut cfg = SpiderConfig::default();
        cfg.ai.provider = provider.into();
        let err = AiClient::from_config(&cfg, None)
            .err()
            .unwrap_or_else(|| panic!("{provider} built a client with no key"));
        assert!(
            err.contains(provider),
            "the error for {provider} should name it: {err}"
        );
    }
}

#[test]
fn ollama_needs_no_key() {
    let mut cfg = SpiderConfig::default();
    cfg.ai.provider = "ollama".into();
    cfg.ollama.enabled = true;
    AiClient::from_config(&cfg, None).expect("a local provider should not require a key");
}

#[test]
fn a_configured_key_is_accepted() {
    let mut cfg = SpiderConfig::default();
    cfg.ai.provider = "openai".into();
    cfg.ai.api_key = "sk-test".into();
    AiClient::from_config(&cfg, None).expect("a configured key was refused");
}

/// The tool path refuses too, before it can reach the network.
#[tokio::test]
async fn semantic_search_refuses_without_a_credential() {
    let cfg = SpiderConfig::default();
    let crawl = sfcore::model::Crawl::default();
    let err = semantic_search(&crawl, &cfg, "anything", 10)
        .await
        .expect_err("semantic search ran with no credential");
    assert!(err.contains("is not connected"), "was: {err}");
}
