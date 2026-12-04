//! Behavioural gate, part 6: families whose inputs are computed fields rather than markup.
//!
//! PageSpeed opportunities, readability/spelling/grammar metrics, AI relevance, structured
//! data parse errors and mobile audits all arrive as computed values. Crafting the page with
//! those values set exercises exactly the predicate the crawl evaluates afterwards.

mod support;

use sfcore::config::SpiderConfig;
use sfcore::issues;
use sfcore::model::{
    AiRow, ContentKind, Crawl, Discovery, Indexability, LinkRow, Page, PsiOpportunity, PsiRow,
};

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
        word_count: Some(400),
        ..Page::default()
    }
}

fn crawl_of(pages: Vec<Page>) -> Crawl {
    Crawl {
        pages,
        ..Crawl::default()
    }
}

fn issues(p: &Page) -> &[String] {
    &p.issues
}

fn fires(p: &Page, key: &str) -> bool {
    p.issues.iter().any(|i| i == key)
}

fn opportunity(id: &str, score: Option<f64>) -> PsiOpportunity {
    PsiOpportunity {
        id: id.to_string(),
        title: id.to_string(),
        score,
        ..PsiOpportunity::default()
    }
}

// ------------------------------------------------------------------ PageSpeed

#[test]
fn every_pagespeed_opportunity_maps_to_a_filter() {
    // (PSI audit id, expected filter). Every id the Spider maps is exercised here, so the
    // mapping table cannot lose an entry silently.
    let cases = [
        ("unminified-css", "PAGESPEED_UNMINIFIED_CSS"),
        ("unminified-javascript", "PAGESPEED_UNMINIFIED_JAVASCRIPT"),
        ("unused-css-rules", "PAGESPEED_UNUSED_CSS_RULES"),
        ("unused-javascript", "PAGESPEED_UNUSED_JAVASCRIPT"),
        ("bootup-time", "PAGESPEED_BOOTUP_TIME"),
        (
            "mainthread-work-breakdown",
            "PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN",
        ),
        ("layout-shifts", "PAGESPEED_LAYOUT_SHIFT_CULPRITS"),
        ("server-response-time", "PAGESPEED_DOCUMENT_LATENCY_INSIGHT"),
        ("dom-size", "PAGESPEED_OPTIMIZE_DOM_SIZE"),
        ("font-display", "PAGESPEED_FONT_DISPLAY"),
        ("uses-optimized-images", "PAGESPEED_IMPROVE_IMAGE_DELIVERY"),
        ("legacy-javascript", "PAGESPEED_LEGACY_JAVASCRIPT"),
        (
            "render-blocking-resources",
            "PAGESPEED_RENDER_BLOCKING_REQUESTS",
        ),
        (
            "uses-long-cache-ttl",
            "PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES",
        ),
        ("lcp-discovery-insight", "PAGESPEED_LCP_REQUEST_DISCOVERY"),
        ("forced-reflow-insight", "PAGESPEED_FORCED_REFLOW"),
        (
            "total-byte-weight",
            "PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS",
        ),
        (
            "network-dependency-tree-insight",
            "PAGESPEED_NETWORK_DEPENDENCY_TREE",
        ),
        ("duplicated-javascript", "PAGESPEED_DUPLICATED_JAVASCRIPT"),
    ];
    for (id, expected) in cases {
        let mut p = page("http://h/psi");
        p.psi = Some(PsiRow {
            request_status: "OK".into(),
            strategy: "mobile".into(),
            opportunities: vec![opportunity(id, Some(0.2))],
            ..PsiRow::default()
        });
        let mut crawl = crawl_of(vec![p]);
        issues::analyze(&mut crawl, &SpiderConfig::default());
        assert!(
            fires(&crawl.pages[0], expected),
            "PSI audit {id} did not produce {expected}: {:?}",
            issues(&crawl.pages[0])
        );
    }
}

#[test]
fn pagespeed_families_stay_silent_without_a_psi_row() {
    let mut crawl = crawl_of(vec![page("http://h/psi")]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    // `PAGESPEED_ALL` is the tab's stat filter, not an audit finding.
    let findings: Vec<&String> = crawl.pages[0]
        .issues
        .iter()
        .filter(|i| i.starts_with("PAGESPEED_") && i.as_str() != "PAGESPEED_ALL")
        .collect();
    assert!(
        findings.is_empty(),
        "PageSpeed findings fired without a PSI row: {findings:?}"
    );
}

// ------------------------------------------------------------------ content metrics

#[test]
fn readability_content_metrics_fire() {
    let mut difficult = page("http://h/difficult");
    difficult.readability = Some(40.0);
    let mut very = page("http://h/very");
    very.readability = Some(12.0);
    let mut crawl = crawl_of(vec![difficult, very]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(fires(&crawl.pages[0], "CONTENT_READABILITY_DIFFICULT"));
    assert!(fires(&crawl.pages[1], "CONTENT_READABILITY_VERY_DIFFICULT"));
    assert!(
        !fires(&crawl.pages[0], "CONTENT_READABILITY_VERY_DIFFICULT"),
        "a merely difficult page was reported as very difficult"
    );
}

#[test]
fn spelling_and_grammar_content_metrics_fire() {
    let mut p = page("http://h/lang");
    p.spelling_errors = Some(3);
    p.grammar_errors = Some(1);
    let mut crawl = crawl_of(vec![p]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(fires(&crawl.pages[0], "CONTENT_LANGUAGE_ERRORS_MISSPELT"));
    assert!(fires(&crawl.pages[0], "CONTENT_LANGUAGE_ERRORS_GRAMMAR"));
}

#[test]
fn ai_relevance_and_similarity_fire() {
    let mut p = page("http://h/ai");
    p.ai = Some(AiRow {
        semantically_similar_count: 2,
        relevance_score: Some(0.1),
        ..AiRow::default()
    });
    let mut cfg = SpiderConfig::default();
    cfg.ai.low_relevance_threshold = 0.5;
    let mut crawl = crawl_of(vec![p]);
    issues::analyze(&mut crawl, &cfg);
    assert!(fires(&crawl.pages[0], "CONTENT_COSINE_SIMILARITY"));
    assert!(fires(&crawl.pages[0], "CONTENT_LOW_RELEVANCE"));
}

#[test]
fn soft_404_detection_fires_on_a_not_found_page_served_as_200() {
    let mut p = page("http://h/soft404");
    p.titles = vec!["404 Not Found".into()];
    p.h1 = vec!["Page not found".into()];
    let mut crawl = crawl_of(vec![p]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        fires(&crawl.pages[0], "CONTENT_SOFT_404_PAGES"),
        "soft 404 did not fire: {:?}",
        issues(&crawl.pages[0])
    );
}

// ------------------------------------------------------------------ structured data

#[test]
fn structured_data_missing_and_parse_errors_fire() {
    let missing = page("http://h/none");
    let mut broken = page("http://h/broken");
    broken.sd_parse_errors = 2;
    broken.structured_data_types = vec!["Article".into()];
    broken.structured_data_raw = vec!["{not json".into()];
    let mut crawl = crawl_of(vec![missing, broken]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        fires(&crawl.pages[0], "STRUCTURED_DATA_MISSING_STRUCTURED_DATA"),
        "missing structured data did not fire"
    );
    assert!(
        fires(&crawl.pages[1], "STRUCTURED_DATA_PARSE_ERRORS"),
        "parse errors did not fire"
    );
}

// ------------------------------------------------------------------ mobile audits

#[test]
fn mobile_alternate_link_and_plugins_fire() {
    let mut with_alt = page("http://h/mobile");
    with_alt.mobile_alternate = vec!["http://m.h/mobile".into()];
    let mut with_plugins = page("http://h/plugins");
    with_plugins.has_object_embed = true;
    let mut crawl = crawl_of(vec![with_alt, with_plugins]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        fires(&crawl.pages[0], "MOBILE_MOBILE_ALTERNATE_LINK"),
        "mobile alternate link did not fire: {:?}",
        issues(&crawl.pages[0])
    );
    assert!(
        fires(&crawl.pages[1], "MOBILE_UNSUPPORTED_PLUGINS"),
        "unsupported plugins did not fire: {:?}",
        issues(&crawl.pages[1])
    );
}

#[test]
fn mobile_target_size_fires_from_the_psi_audit() {
    let mut p = page("http://h/target");
    let mut audits = std::collections::BTreeMap::new();
    audits.insert("target-size".to_string(), 0.2);
    p.psi = Some(PsiRow {
        request_status: "OK".into(),
        strategy: "mobile".into(),
        audits,
        ..PsiRow::default()
    });
    let mut crawl = crawl_of(vec![p]);
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        fires(&crawl.pages[0], "MOBILE_TARGET_SIZE"),
        "target-size audit did not fire: {:?}",
        issues(&crawl.pages[0])
    );
}

// ------------------------------------------------------------------ links metrics

#[test]
fn link_volume_and_depth_families_fire() {
    let mut deep = page("http://h/deep");
    deep.crawl_depth = 30;
    deep.unique_outlinks = 1005;
    deep.external_outlinks = 300;
    let mut crawl = crawl_of(vec![deep]);
    issues::analyze(&mut crawl, &SpiderConfig::default());

    assert!(
        fires(&crawl.pages[0], "LINKS_HIGH_CRAWL_DEPTH"),
        "LINKS_HIGH_CRAWL_DEPTH did not fire"
    );
    assert!(
        fires(&crawl.pages[0], "LINKS_HIGH_INTERNAL_OUTLINKS"),
        "LINKS_HIGH_INTERNAL_OUTLINKS did not fire"
    );
    assert!(
        fires(&crawl.pages[0], "LINKS_HIGH_EXTERNAL_OUTLINKS"),
        "LINKS_HIGH_EXTERNAL_OUTLINKS did not fire"
    );
}

fn link(from: &str, to: &str, follow: bool, anchor: Option<&str>) -> LinkRow {
    LinkRow {
        from: from.to_string(),
        to: to.to_string(),
        link_type: "Hyperlink".into(),
        anchor: anchor.map(|a| a.to_string()),
        follow,
        is_internal: true,
        position: "body".into(),
        ..LinkRow::default()
    }
}

#[test]
fn inlink_and_anchor_text_families_fire() {
    // /target has one follow and one nofollow inlink, and no anchor text on its outlinks.
    let mut target = page("http://h/target");
    target.unique_inlinks = 2;
    let mut crawl = crawl_of(vec![target]);
    crawl.links = vec![
        link("http://h/a", "http://h/target", true, Some("a")),
        link("http://h/b", "http://h/target", false, Some("b")),
        link("http://h/target", "http://h/c", true, None),
    ];
    issues::analyze(&mut crawl, &SpiderConfig::default());

    assert!(
        fires(&crawl.pages[0], "LINKS_FOLLOW_NOFOLLOW_INLINKS"),
        "LINKS_FOLLOW_NOFOLLOW_INLINKS did not fire"
    );
    assert!(
        fires(&crawl.pages[0], "LINKS_NO_ANCHOR_TEXT_OUTLINKS"),
        "LINKS_NO_ANCHOR_TEXT_OUTLINKS did not fire"
    );
}

#[test]
fn nofollow_only_inlinks_fire() {
    let mut p = page("http://h/nofollow");
    p.unique_inlinks = 2;
    let mut crawl = crawl_of(vec![p]);
    crawl.links = vec![
        link("http://h/a", "http://h/nofollow", false, Some("a")),
        link("http://h/b", "http://h/nofollow", false, Some("b")),
    ];
    issues::analyze(&mut crawl, &SpiderConfig::default());
    assert!(
        fires(&crawl.pages[0], "LINKS_INTERNAL_NOFOLLOW_INLINKS_ONLY"),
        "nofollow-only inlinks did not fire: {:?}",
        issues(&crawl.pages[0])
    );
}

// ------------------------------------------------------------------ near duplicates

#[test]
fn near_duplicates_skip_pages_with_no_fingerprint() {
    let cfg = SpiderConfig {
        enable_near_duplicates: true,
        ..SpiderConfig::default()
    };

    let with = |address: &str, hash: Vec<u8>| Page {
        near_dup_hash: Some(hash),
        ..page(address)
    };

    // The Spider only compares when both fingerprints are non-empty, so two pages with no
    // content area must not score 100 against each other.
    let mut crawl = crawl_of(vec![
        with("https://example.com/a", Vec::new()),
        with("https://example.com/b", Vec::new()),
    ]);
    issues::analyze(&mut crawl, &cfg);
    for p in &crawl.pages {
        assert_eq!(p.near_duplicates_count, 0, "{}", p.address);
        assert!(!fires(p, "CONTENT_NEAR_DUPLICATES"), "{}", p.address);
    }

    // Control: identical non-empty fingerprints do pair, so the assertion above is not
    // passing because the comparison never runs at all.
    let sig = sfcore::minhash::signature("identical body text for the control case");
    let mut crawl = crawl_of(vec![
        with("https://example.com/c", sig.clone()),
        with("https://example.com/d", sig),
    ]);
    issues::analyze(&mut crawl, &cfg);
    for p in &crawl.pages {
        assert_eq!(p.near_duplicates_count, 1, "{}", p.address);
        assert!(fires(p, "CONTENT_NEAR_DUPLICATES"), "{}", p.address);
    }
}

// ------------------------------------------------------------------ link score

#[test]
fn link_score_matches_the_originals_damped_iteration() {
    // The Spider assigns 1/n to every URL, then runs 20 passes of
    //     score(v) = 0.15/n + 0.85 * sum(score(u) / uniqueOutlinks(u))
    // over v's inbound links (LinkScoreInitialAssignmentState / LinkScoreIterationState).
    //
    // Topology: A -> B, A -> C, B -> A, C -> A, C -> B, so unique outlink counts are
    // 2, 1, 2. The expected values were computed independently with the formula alone.
    let p = |address: &str| Page {
        address: address.to_string(),
        ..page(address)
    };
    let a = "https://example.com/a";
    let b = "https://example.com/b";
    let c = "https://example.com/c";
    // analyze() indexes only hyperlink rows, so the fixture has to say so.
    let link = |from: &str, to: &str| LinkRow {
        from: from.to_string(),
        to: to.to_string(),
        link_type: "Hyperlink".into(),
        is_internal: true,
        follow: true,
        ..LinkRow::default()
    };
    let mut crawl = crawl_of(vec![p(a), p(b), p(c)]);
    crawl.links = vec![link(a, b), link(a, c), link(b, a), link(c, a), link(c, b)];

    // analyze() rebuilds the inlink/outlink index from crawl.links, which is what the crawl
    // pipeline does too.
    let cfg = SpiderConfig::default();
    issues::analyze(&mut crawl, &cfg);

    let score = |u: &str| crawl.by_url(u).map(|p| p.link_score).unwrap_or(-1.0);
    // The previous depth-flow model started start URLs at 10, so any score above 1 would
    // mean the old model is still in place.
    let total: f64 = crawl.pages.iter().map(|p| p.link_score).sum();
    assert!(
        total < 1.5,
        "link scores must stay normalised around 1, total was {total}"
    );
    assert!(
        (score(a) - 0.43).abs() < 1e-9,
        "A should be 0.43, was {}",
        score(a)
    );
    assert!(
        (score(b) - 0.33).abs() < 1e-9,
        "B should be 0.33, was {}",
        score(b)
    );
    assert!(
        (score(c) - 0.23).abs() < 1e-9,
        "C should be 0.23, was {}",
        score(c)
    );
}
