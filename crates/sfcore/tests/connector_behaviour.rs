//! Behavioural gate, part 3: the connector-fed families.
//!
//! `page_speed`, `analytics` (GA4) and `search_console` read fields that a connector writes:
//! `page.psi` for PageSpeed and `page.extraction` for GA4/GSC. Earlier revisions called these
//! "gated on outside services" and left them untested, which is not acceptable — the
//! predicates themselves can be exercised by populating the exact fields the connector
//! writes, which is what the real connector does after a successful API call.
//!
//! These tests prove the predicate logic fires and stays silent. They do **not** prove the
//! API client works; that needs a key and the live service.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::issues;
use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page, PsiOpportunity, PsiRow};
use std::collections::BTreeMap;

fn page(address: &str) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        ..Page::default()
    }
}

fn crawl_of(pages: Vec<Page>) -> Crawl {
    Crawl {
        pages,
        ..Crawl::default()
    }
}

fn flagged(crawl: &Crawl, url: &str, issue: &str) -> bool {
    crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == issue))
        .unwrap_or(false)
}

fn opportunity(id: &str, score: Option<f64>) -> PsiOpportunity {
    PsiOpportunity {
        id: id.to_string(),
        title: id.to_string(),
        score,
        display_value: None,
        savings_ms: Some(500.0),
        savings_bytes: Some(1000.0),
    }
}

// ------------------------------------------------------------------ PageSpeed

#[test]
fn pagespeed_opportunities_map_to_their_filters() {
    let mut crawl = crawl_of(vec![page("http://h/bad"), page("http://h/clean")]);
    crawl.pages[0].psi = Some(PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        performance_score: Some(31.0),
        opportunities: vec![
            ("unminified-css", Some(0.2)),
            ("unminified-javascript", Some(0.4)),
            ("unused-css-rules", Some(0.1)),
            ("bootup-time", Some(0.3)),
            ("font-display", Some(0.5)),
            ("legacy-javascript", Some(0.25)),
            ("render-blocking-resources", Some(0.15)),
            ("uses-long-cache-ttl", Some(0.05)),
            ("total-byte-weight", Some(0.1)),
        ]
        .into_iter()
        .map(|(id, score)| opportunity(id, score))
        .collect(),
        ..PsiRow::default()
    });

    issues::analyze(&mut crawl, &SpiderConfig::default());

    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_UNMINIFIED_CSS"),
        "PAGESPEED_UNMINIFIED_CSS did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_UNMINIFIED_CSS"),
        "PAGESPEED_UNMINIFIED_CSS fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_UNMINIFIED_JAVASCRIPT"),
        "PAGESPEED_UNMINIFIED_JAVASCRIPT did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_UNMINIFIED_JAVASCRIPT"),
        "PAGESPEED_UNMINIFIED_JAVASCRIPT fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_UNUSED_CSS_RULES"),
        "PAGESPEED_UNUSED_CSS_RULES did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_UNUSED_CSS_RULES"),
        "PAGESPEED_UNUSED_CSS_RULES fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_BOOTUP_TIME"),
        "PAGESPEED_BOOTUP_TIME did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_BOOTUP_TIME"),
        "PAGESPEED_BOOTUP_TIME fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_FONT_DISPLAY"),
        "PAGESPEED_FONT_DISPLAY did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_FONT_DISPLAY"),
        "PAGESPEED_FONT_DISPLAY fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_LEGACY_JAVASCRIPT"),
        "PAGESPEED_LEGACY_JAVASCRIPT did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/clean", "PAGESPEED_LEGACY_JAVASCRIPT"),
        "PAGESPEED_LEGACY_JAVASCRIPT fired where it must not"
    );
    assert!(
        flagged(&crawl, "http://h/bad", "PAGESPEED_RENDER_BLOCKING_REQUESTS"),
        "PAGESPEED_RENDER_BLOCKING_REQUESTS did not fire"
    );
    assert!(
        !flagged(
            &crawl,
            "http://h/clean",
            "PAGESPEED_RENDER_BLOCKING_REQUESTS"
        ),
        "PAGESPEED_RENDER_BLOCKING_REQUESTS fired where it must not"
    );
    assert!(
        flagged(
            &crawl,
            "http://h/bad",
            "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES"
        ),
        "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES did not fire"
    );
    assert!(
        !flagged(
            &crawl,
            "http://h/clean",
            "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES"
        ),
        "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES fired where it must not"
    );
    assert!(
        flagged(
            &crawl,
            "http://h/bad",
            "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS"
        ),
        "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS did not fire"
    );
    assert!(
        !flagged(
            &crawl,
            "http://h/clean",
            "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS"
        ),
        "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS fired where it must not"
    );
}

#[test]
fn pagespeed_opportunity_above_the_score_cutoff_stays_silent() {
    // A passed audit (score >= 0.9) must not be reported as an opportunity.
    let mut crawl = crawl_of(vec![page("http://h/passed")]);
    crawl.pages[0].psi = Some(PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        opportunities: vec![opportunity("unminified-css", Some(0.95))],
        ..PsiRow::default()
    });
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        !flagged(&crawl, "http://h/passed", "PAGESPEED_UNMINIFIED_CSS"),
        "a passing audit was reported as an opportunity"
    );
}

#[test]
fn pagespeed_mobile_audits_feed_the_mobile_family() {
    let mut crawl = crawl_of(vec![page("http://h/mob")]);
    let mut audits = BTreeMap::new();
    audits.insert("viewport".to_string(), 0.0);
    audits.insert("font-size".to_string(), 1.0);
    audits.insert("content-width".to_string(), 120.0);
    crawl.pages[0].psi = Some(PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        audits,
        ..PsiRow::default()
    });
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        flagged(&crawl, "http://h/mob", "MOBILE_VIEWPORT_NOT_SET"),
        "viewport audit did not fire"
    );
    assert!(
        flagged(&crawl, "http://h/mob", "MOBILE_ILLEGIBLE_FONT_SIZE"),
        "font-size audit did not fire"
    );
    assert!(
        flagged(&crawl, "http://h/mob", "MOBILE_CONTENT_NOT_SIZED_CORRECTLY"),
        "content-width audit did not fire"
    );
}

/// A page with no viewport and no PageSpeed row is "viewport not set", not also "content not
/// sized correctly": the second is Lighthouse's `content-width` result, and without a PSI row
/// there is no measurement to report.
#[test]
fn a_missing_viewport_alone_does_not_claim_content_is_mis_sized() {
    let mut crawl = crawl_of(vec![page("http://h/mob")]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        flagged(&crawl, "http://h/mob", "MOBILE_VIEWPORT_NOT_SET"),
        "a page without a viewport is flagged for that"
    );
    assert!(
        !flagged(&crawl, "http://h/mob", "MOBILE_CONTENT_NOT_SIZED_CORRECTLY"),
        "without a content-width measurement the sizing issue must stay silent"
    );
}

// ------------------------------------------------------------------ GA4

#[test]
fn ga4_family_fires_when_enabled() {
    let mut crawl = crawl_of(vec![page("http://h/ga")]);
    let mut extraction = BTreeMap::new();
    extraction.insert("GA Pageviews".to_string(), "120".to_string());
    extraction.insert("GA Bounce Rate".to_string(), "85.5".to_string());
    crawl.pages[0].extraction = extraction;

    let mut cfg = SpiderConfig::default();
    cfg.google_analytics_4.enabled = true;
    issues::analyze(&mut crawl, &cfg);

    assert!(
        flagged(&crawl, "http://h/ga", "GA_HIGH_BOUNCE_RATE"),
        "high bounce rate did not fire"
    );
    assert!(
        !flagged(&crawl, "http://h/ga", "GA_NO_GA_DATA"),
        "page with GA data was reported as having none"
    );
}

#[test]
fn ga4_no_data_fires_for_a_page_without_rows() {
    let mut crawl = crawl_of(vec![page("http://h/noga")]);
    let mut cfg = SpiderConfig::default();
    cfg.google_analytics_4.enabled = true;
    issues::analyze(&mut crawl, &cfg);
    assert!(
        flagged(&crawl, "http://h/noga", "GA_NO_GA_DATA"),
        "missing GA data did not fire once GA4 is enabled"
    );
    assert!(
        !flagged(&crawl, "http://h/noga", "GA_HIGH_BOUNCE_RATE"),
        "bounce rate fired without data"
    );
}

#[test]
fn ga4_family_is_silent_when_disabled() {
    let mut crawl = crawl_of(vec![page("http://h/noga")]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        !flagged(&crawl, "http://h/noga", "GA_NO_GA_DATA"),
        "GA issue fired while GA4 is disabled"
    );
}

// ------------------------------------------------------------------ Search Console

#[test]
fn search_console_family_fires_when_enabled() {
    let mut crawl = crawl_of(vec![page("http://h/gsc")]);
    let mut extraction = BTreeMap::new();
    extraction.insert("GSC Impressions".to_string(), "0".to_string());
    extraction.insert("GSC Coverage State".to_string(), "Excluded".to_string());
    extraction.insert("GSC Verdict".to_string(), "NEUTRAL".to_string());
    extraction.insert("GSC Mobile Usable".to_string(), "false".to_string());
    extraction.insert("GSC AMP Valid".to_string(), "false".to_string());
    extraction.insert("GSC Rich Results Errors".to_string(), "3".to_string());
    extraction.insert(
        "GSC User Canonical".to_string(),
        "http://h/other".to_string(),
    );
    crawl.pages[0].extraction = extraction;

    let mut cfg = SpiderConfig::default();
    cfg.google_search_console.enabled = true;
    issues::analyze(&mut crawl, &cfg);

    for issue in [
        "GSC_INDEXABLE_URL_NOT_INDEXED",
        "GSC_URL_NOT_ON_GOOGLE",
        "GSC_URL_ON_GOOGLE_WITH_ISSUES",
        "GSC_USER_CANONICAL_NOT_SELECTED",
        "GSC_PAGE_NOT_MOBILE_FRIENDLY",
        "GSC_AMP_URL_INVALID",
        "GSC_RICH_RESULT_INVALID",
    ] {
        assert!(
            flagged(&crawl, "http://h/gsc", issue),
            "{issue} did not fire; got {:?}",
            crawl.by_url("http://h/gsc").map(|p| &p.issues)
        );
    }
}

#[test]
fn search_console_healthy_page_stays_silent() {
    let mut crawl = crawl_of(vec![page("http://h/ok")]);
    let mut extraction = BTreeMap::new();
    extraction.insert("GSC Impressions".to_string(), "900".to_string());
    extraction.insert("GSC Verdict".to_string(), "PASS".to_string());
    extraction.insert(
        "GSC Coverage State".to_string(),
        "Submitted and indexed".to_string(),
    );
    extraction.insert("GSC User Canonical".to_string(), "http://h/ok".to_string());
    extraction.insert("GSC Mobile Usable".to_string(), "true".to_string());
    extraction.insert("GSC AMP Valid".to_string(), "true".to_string());
    extraction.insert("GSC Rich Results Errors".to_string(), "0".to_string());
    crawl.pages[0].extraction = extraction;

    let mut cfg = SpiderConfig::default();
    cfg.google_search_console.enabled = true;
    issues::analyze(&mut crawl, &cfg);

    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_INDEXABLE_URL_NOT_INDEXED"),
        "GSC_INDEXABLE_URL_NOT_INDEXED fired on a healthy page"
    );
    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_URL_NOT_ON_GOOGLE"),
        "GSC_URL_NOT_ON_GOOGLE fired on a healthy page"
    );
    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_USER_CANONICAL_NOT_SELECTED"),
        "GSC_USER_CANONICAL_NOT_SELECTED fired on a healthy page"
    );
    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_PAGE_NOT_MOBILE_FRIENDLY"),
        "GSC_PAGE_NOT_MOBILE_FRIENDLY fired on a healthy page"
    );
    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_AMP_URL_INVALID"),
        "GSC_AMP_URL_INVALID fired on a healthy page"
    );
    assert!(
        !flagged(&crawl, "http://h/ok", "GSC_RICH_RESULT_INVALID"),
        "GSC_RICH_RESULT_INVALID fired on a healthy page"
    );
}

#[test]
fn search_console_family_is_silent_when_disabled() {
    let mut crawl = crawl_of(vec![page("http://h/gsc")]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        !flagged(&crawl, "http://h/gsc", "GSC_NO_DATA"),
        "GSC issue fired while Search Console is disabled"
    );
}
