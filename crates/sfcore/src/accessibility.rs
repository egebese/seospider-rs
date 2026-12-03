//! Accessibility: axe-core in a real browser, mapped to the Spider's rule filters.
//!
//! The original injects `/axe-core/axe.min.js`, runs `axe.run(document, {runOnly: rules})`
//! with every non-experimental, non-deprecated rule, then maps each `ruleId` to an
//! `ACCESSIBILITY_RULE_*` filter through `uk/co/screamingfrog/seospider/c/id523839099`.
//! `spec/axe_rules.json` is that mapping, extracted from the jar.

use crate::cdp::{self, Browser};
use crate::model::{ContentKind, Crawl};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// `filterKey -> axeRuleId`, plus the reverse map.
pub struct RuleMap {
    pub key_to_rule: BTreeMap<String, String>,
    pub rule_to_key: BTreeMap<String, String>,
    pub rule_ids: Vec<String>,
}

pub static RULES: LazyLock<RuleMap> = LazyLock::new(|| {
    let raw: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../spec/axe_rules.json")).expect("axe_rules.json");
    let mut key_to_rule = BTreeMap::new();
    let mut rule_to_key = BTreeMap::new();
    let mut rule_ids = Vec::new();
    for item in raw {
        let Some(key) = item.get("filterKey").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(rule) = item.get("axeRuleId").and_then(|v| v.as_str()) else {
            continue;
        };
        key_to_rule.insert(key.to_string(), rule.to_string());
        rule_to_key.insert(rule.to_string(), key.to_string());
        rule_ids.push(rule.to_string());
    }
    RuleMap {
        key_to_rule,
        rule_to_key,
        rule_ids,
    }
});

/// Where axe-core's script comes from: the bundled copy if the jar is unpacked, else the
/// vendored one, else `SF_AXE_PATH`.
pub fn axe_source() -> Result<String, String> {
    let candidates = [
        std::env::var("SF_AXE_PATH").unwrap_or_default(),
        "/tmp/sfjar/axe-core/axe.min.js".to_string(),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/axe.min.js")
            .display()
            .to_string(),
    ];
    for path in candidates.iter().filter(|p| !p.is_empty()) {
        if let Ok(text) = std::fs::read_to_string(path) {
            return Ok(text);
        }
    }
    Err(
        "axe-core not found: run tools/decompile.sh, place vendor/axe.min.js, or set SF_AXE_PATH"
            .into(),
    )
}

pub fn available() -> bool {
    axe_source().is_ok() && cdp::find_chrome().is_some()
}

/// Run axe over every internal HTML page of a crawl and record the results.
pub async fn analyze_crawl(
    crawl: &mut Crawl,
    progress: Option<std::sync::Arc<dyn Fn(u32, u32) + Send + Sync>>,
) -> Result<u32, String> {
    let axe = axe_source()?;
    let browser = Browser::launch().await?;
    let targets: Vec<usize> = crawl
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.is_internal && p.kind == ContentKind::Html && (200..300).contains(&p.status_code)
        })
        .map(|(i, _)| i)
        .collect();
    let total = targets.len() as u32;
    let mut done = 0;
    for idx in targets {
        let url = crawl.pages[idx].address.clone();
        let mut target = match browser.open(&url).await {
            Ok(t) => t,
            Err(_) => continue,
        };
        if target.goto(&url, 500).await.is_err() {
            target.close().await;
            continue;
        }
        if let Ok(violations) = cdp::run_axe(&mut target, &axe, &RULES.rule_ids).await {
            let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for (rule, selectors) in violations {
                if let Some(key) = RULES.rule_to_key.get(&rule) {
                    map.entry(key.clone()).or_default().extend(selectors);
                }
            }
            crawl.pages[idx].axe = map;
            done += 1;
        }
        target.close().await;
        if let Some(cb) = &progress {
            cb(done, total);
        }
    }
    if done == 0 {
        return Err("axe-core produced no result (no page rendered)".into());
    }
    Ok(done)
}

/// Rule label for a filter key, as the Accessibility tab names it.
pub fn rule_label(filter_key: &str) -> String {
    crate::spec::filter_label(filter_key)
}

pub fn axe_rule_id(filter_key: &str) -> Option<&'static str> {
    RULES.key_to_rule.get(filter_key).map(|s| s.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_covers_every_accessibility_rule() {
        let registry: Vec<crate::spec::ResolvedIssue> = crate::spec::ISSUE_REGISTRY
            .iter()
            .filter(|i| i.filter_key.starts_with("ACCESSIBILITY_RULE_"))
            .cloned()
            .collect();
        assert_eq!(registry.len(), RULES.key_to_rule.len().max(registry.len()));
        let missing: Vec<&str> = registry
            .iter()
            .map(|i| i.filter_key.as_str())
            .filter(|k| !RULES.key_to_rule.contains_key(*k))
            .collect();
        assert!(missing.is_empty(), "rules without an axe id: {missing:?}");
        assert_eq!(RULES.rule_ids.len(), RULES.rule_to_key.len());
        assert!(RULES.rule_ids.iter().any(|r| r == "image-alt"));
        assert_eq!(
            axe_rule_id("ACCESSIBILITY_RULE_IMAGE_ALT"),
            Some("image-alt")
        );
    }
}
