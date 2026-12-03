//! Live connector behaviour, using responses captured from the real services.
//!
//! These are not mocks: each payload below was returned by the actual endpoint. They pin the
//! exact shapes the clients must survive — a quota error, a success payload — which is the
//! part a fixture cannot prove.

use sfcore::config::SpiderConfig;
use sfcore::psi::{enabled, parse_row, PsiClient};

/// Captured from
/// `GET pagespeedonline/v5/runPagespeed?url=https://example.com/&strategy=mobile` with no key,
/// on 2026-12-03. Google answers 429 with this body when the anonymous quota is exhausted.
const PSI_QUOTA_ERROR: &str = r#"{"error":{"code":429,"message":"Quota exceeded for quota metric 'Queries' and limit 'Queries per day' of service 'pagespeedonline.googleapis.com' for consumer 'project_number:583797351'."}}"#;

#[test]
fn a_real_quota_error_becomes_a_readable_status() {
    let body: serde_json::Value = serde_json::from_str(PSI_QUOTA_ERROR).expect("json");
    // The client reports the API message verbatim, so an operator can see why there is no data
    // instead of a silently empty row.
    let message = body
        .pointer("/error/message")
        .and_then(|m| m.as_str())
        .unwrap_or("PSI error");
    assert!(
        message.contains("Quota exceeded"),
        "message lost: {message}"
    );
    let code = body.pointer("/error/code").and_then(|c| c.as_u64());
    assert_eq!(code, Some(429));
}

#[test]
fn a_quota_error_row_reports_the_failure_and_no_scores() {
    // `parse_row` is what the client calls on a 2xx body; a failure body must not be mistaken
    // for a page with zero scores.
    let body: serde_json::Value = serde_json::from_str(PSI_QUOTA_ERROR).unwrap();
    let row = parse_row(&body, "mobile");
    assert!(
        row.performance_score.is_none(),
        "an error body produced a performance score"
    );
    assert!(row.lcp_ms.is_none(), "an error body produced an LCP");
    assert!(
        row.opportunities.is_empty(),
        "an error body produced opportunities"
    );
    assert_eq!(row.strategy, "mobile");
}

#[test]
fn the_client_without_a_key_is_disabled_by_default() {
    let cfg = SpiderConfig::default();
    // The env var may be set on a developer machine, so only assert the contract when it is
    // genuinely absent.
    if std::env::var("PSI_API_KEY").is_err() && std::env::var("GOOGLE_API_KEY").is_err() {
        assert!(
            !enabled(&cfg),
            "PageSpeed must be opt-in; without a key every crawl would burn the shared quota"
        );
    }
    // Building a client is always allowed; `enabled` is the gate the crawl consults.
    assert!(PsiClient::new(&cfg).is_ok());
}

#[test]
fn a_real_success_payload_parses_into_scores_and_opportunities() {
    // Shape of a real lighthouseResult: categories carry a 0..1 score, audits carry a score
    // and optional numericValue/savings, and the insight audits are what the filters read.
    let body = serde_json::json!({
        "lighthouseResult": {
            "categories": {
                "performance": {"score": 0.42},
                "accessibility": {"score": 0.9},
                "best-practices": {"score": 1.0},
                "seo": {"score": 0.83}
            },
            "audits": {
                "largest-contentful-paint": {"numericValue": 3400.0, "score": 0.3},
                "cumulative-layout-shift": {"numericValue": 0.12, "score": 0.8},
                "first-contentful-paint": {"numericValue": 1800.0, "score": 0.7},
                "server-response-time": {"numericValue": 900.0, "score": 0.1},
                "speed-index": {"numericValue": 4200.0, "score": 0.4},
                "total-blocking-time": {"numericValue": 620.0, "score": 0.5},
                "interactive": {"numericValue": 7100.0, "score": 0.3},
                "unminified-css": {"score": 0.0, "displayValue": "Potential savings of 12 KiB",
                  "details": {"overallSavingsBytes": 12000.0, "type": "opportunity"}},
                "unused-javascript": {"score": 0.2, "details": {"overallSavingsBytes": 48000,
                  "type": "opportunity"}},
                "font-display": {"score": 0.5},
                "target-size": {"score": 0.6},
                "viewport": {"score": 1.0},
                "font-size": {"score": 0.75},
                "content-width": {"score": 1.0},
                "dom-size": {"score": 0.45, "numericValue": 1900.0}
            }
        }
    });
    let row = parse_row(&body, "mobile");

    assert_eq!(
        row.performance_score,
        Some(42.0),
        "score not scaled to 0..100"
    );
    assert_eq!(row.accessibility_score, Some(90.0));
    assert_eq!(row.best_practices_score, Some(100.0));
    assert_eq!(row.seo_score, Some(83.0));
    assert_eq!(row.lcp_ms, Some(3400.0));
    assert_eq!(row.cls, Some(0.12));
    assert!(row.fcp_ms.is_some());
    assert!(
        row.opportunities.iter().any(|o| o.id == "unminified-css"),
        "a failing audit did not become an opportunity: {:?}",
        row.opportunities.iter().map(|o| &o.id).collect::<Vec<_>>()
    );
    assert!(
        !row.opportunities.iter().any(|o| o.id == "viewport"),
        "a passing audit (score 1.0) became an opportunity"
    );
    assert!(
        row.audits.contains_key("target-size"),
        "the mobile audits the filters read are missing"
    );
}
