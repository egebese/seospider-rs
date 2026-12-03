//! An AI provider with no credential must refuse locally, not make a request.
//!
//! `AiClient::from_config` defaulted the provider to `openai` with an empty key, so
//! `sf_semantic_search` (and any other AI call) sent a real Bearer request and reported the
//! 401: an outbound call the user never asked for, and an error that reads like a rejected key
//! rather than a missing one. Ollama runs locally and takes no key.

use sfcore::ai::{semantic_search, AiClient};
use sfcore::config::SpiderConfig;

/// The provider keys the client reads from the environment.
const KEYS: [&str; 3] = ["OPENAI_API_KEY", "GEMINI_API_KEY", "ANTHROPIC_API_KEY"];

/// These tests assert that a *missing* credential is refused, so a developer machine with a real
/// key exported would make them pass the wrong check - or reach a later path and hit the network.
/// The guard clears the three keys and restores them on drop, and serialises the tests because
/// the environment is process-global.
///
/// Restoring in `Drop` matters: an assertion that panics would otherwise leave the process
/// without keys for every later test in this binary.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct NoCredentials {
    saved: [(&'static str, Option<String>); 3],
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl NoCredentials {
    fn new() -> Self {
        // `unwrap_or_else` on a poisoned lock: a failing test must not cascade into the rest.
        let lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = KEYS.map(|k| (k, std::env::var(k).ok()));
        for k in KEYS {
            std::env::remove_var(k);
        }
        NoCredentials { saved, _lock: lock }
    }
}

impl Drop for NoCredentials {
    fn drop(&mut self) {
        for (key, value) in &self.saved {
            match value {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

#[test]
fn a_cloud_provider_without_a_credential_is_refused() {
    let _no_creds = NoCredentials::new();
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
    let _no_creds = NoCredentials::new();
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
    let _no_creds = NoCredentials::new();
    let cfg = SpiderConfig::default();
    let crawl = sfcore::model::Crawl::default();
    let err = semantic_search(&crawl, &cfg, "anything", 10)
        .await
        .expect_err("semantic search ran with no credential");
    assert!(err.contains("is not connected"), "was: {err}");
}
