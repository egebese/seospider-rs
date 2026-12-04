//! Behavioural gate, part 13: the final reachable filters.
//!
//! Everything here crafts the computed state a crawl produces, because these filters read
//! fields (severity values, render snapshots, sitemap totals) rather than markup.

use sfcore::config::SpiderConfig;
use sfcore::model::{
    ContentKind, Crawl, Discovery, Indexability, JsInfo, LinkRow, Page, SitemapRow,
};

mod support;

fn page_at(address: &str) -> Page {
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
        titles: vec!["A served title".into()],
        meta_descriptions: vec!["A served description that fits".into()],
        h1: vec!["A served heading".into()],
        ..Page::default()
    }
}

#[test]
fn js_render_updated_families_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/js");
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some(sfcore::indexability::REASON_NOINDEX.into());
    p.follow = false;
    p.has_js_content = true;
    p.js = Some(JsInfo {
        title: Some("A rendered title, different".into()),
        h1: vec!["A rendered heading, different".into()],
        meta_description: Some("A rendered description, different".into()),
        noindex: false,
        nofollow: false,
        word_count: Some(3000),
        ..JsInfo::default()
    });
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    for key in [
        "JAVASCRIPT_TITLE_JS_UPDATED",
        "JAVASCRIPT_H1_JS_UPDATED",
        "JAVASCRIPT_METADESCRIPTION_JS_UPDATED",
        "JAVASCRIPT_NO_INDEX_ONLY_IN_HTML",
        "JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML",
        "JAVASCRIPT_CONTAINS_JS_CONTENT",
    ] {
        support::fires(&crawl, "http://h/js", key);
    }
}

#[test]
fn link_outlink_families_fire() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/t");
    p.unique_inlinks = 2;
    // The filter asks whether every *linking* page is non-indexable, so the sources are.
    let mut src = page_at("http://h/src");
    src.indexability = Indexability::NonIndexable;
    src.indexability_status = Some("noindex".into());
    crawl.pages.push(p);
    crawl.pages.push(src);
    crawl.links = vec![
        LinkRow {
            from: "http://h/src".into(),
            to: "http://h/t".into(),
            link_type: "Hyperlink".into(),
            anchor: Some("a".into()),
            follow: false,
            is_internal: true,
            position: "body".into(),
            ..LinkRow::default()
        },
        LinkRow {
            from: "http://h/src".into(),
            to: "http://h/t".into(),
            link_type: "Hyperlink".into(),
            anchor: Some("b".into()),
            follow: false,
            is_internal: true,
            position: "body".into(),
            ..LinkRow::default()
        },
    ];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/t",
        "LINKS_NON_INDEXABLE_PAGE_INLINKS_ONLY",
    );
}

#[test]
fn severity_filters_are_registry_facts_not_findings() {
    // HIGH / MEDIUM / ISSUE / OPPORTUNITY / WARNING are registry severity values. The honest
    // proof is that the extraction recorded each of them, which is what the Spider's severity
    // filters select on.
    let mut types = std::collections::BTreeSet::new();
    let mut priorities = std::collections::BTreeSet::new();
    for i in sfcore::spec::ISSUE_REGISTRY.iter() {
        types.insert(i.severity.to_uppercase());
        priorities.insert(i.priority.to_uppercase());
    }
    assert!(types.contains("ISSUE"), "type ISSUE missing");
    assert!(types.contains("WARNING"), "type WARNING missing");
    assert!(types.contains("OPPORTUNITY"), "type OPPORTUNITY missing");
    assert!(priorities.contains("HIGH"), "priority HIGH missing");
    assert!(priorities.contains("MEDIUM"), "priority MEDIUM missing");
}

#[test]
fn pixel_threshold_fires_for_a_short_description() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/short");
    p.meta_descriptions = vec!["Tiny".into()];
    // The pixel rule reads the measured width, which the crawl computes after extraction.
    p.meta_description_width = Some(10);
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(
        &crawl,
        "http://h/short",
        "META_DESCRIPTON_BELOW_X_CHARACTERS",
    );
    support::fires(&crawl, "http://h/short", "META_DESCRIPTON_BELOW_X_PIXELS");
}

#[test]
fn pagination_loop_fires_on_a_self_referential_sequence() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/p2");
    p.rel_next = vec!["http://h/p2".into()];
    p.rel_prev = vec!["http://h/p2".into()];
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/p2", "PAGINATION_PAGINATION_LOOP");
}

#[test]
fn amp_indexability_and_return_link_fire() {
    let mut crawl = Crawl::default();
    let mut amp = page_at("http://h/amp");
    amp.html_amp_attr = true;
    amp.canonical_html = vec!["http://h/nonindex".into()];
    let mut target = page_at("http://h/nonindex");
    target.indexability = Indexability::NonIndexable;
    target.indexability_status = Some("noindex".into());
    let mut nonamp = page_at("http://h/nonamp");
    nonamp.amphtml = vec!["http://h/amp".into()];
    crawl.pages = vec![amp, target, nonamp];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/amp", "AMP_NON_INDEXABLE_CANONICAL");
    support::fires(&crawl, "http://h/nonamp", "MISSING_NON_AMP_RETURN_LINK");
}

#[test]
fn hreflang_return_families_fire() {
    use sfcore::model::HreflangEntry;
    let mut crawl = Crawl::default();

    let mut de = page_at("http://h/de");
    de.hreflang = vec![
        HreflangEntry {
            lang: "de".into(),
            url: "http://h/de".into(),
            source: "HTML".into(),
        },
        HreflangEntry {
            lang: "en".into(),
            url: "http://h/en".into(),
            source: "HTML".into(),
        },
    ];
    de.canonical_html = vec!["http://h/other-canonical".into()];
    let mut en = page_at("http://h/en");
    en.hreflang = vec![HreflangEntry {
        lang: "en".into(),
        url: "http://h/en".into(),
        source: "HTML".into(),
    }];
    crawl.pages = vec![de, en];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    let got = crawl
        .by_url("http://h/de")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    assert!(
        got.iter().any(|i| i.starts_with("HREFLANG_")),
        "no hreflang family fired: {got:?}"
    );
}

#[test]
fn social_image_size_fires() {
    let mut crawl = Crawl::default();
    let mut image = page_at("http://h/og.png");
    image.kind = ContentKind::Image;
    image.content_type = Some("image/png".into());
    // 100x100 is far below the 1200x630 the social card requires.
    image.image_width = Some(100);
    image.image_height = Some(100);
    let mut p = page_at("http://h/og");
    p.social.og_image = vec!["http://h/og.png".into()];
    p.social.twitter_image = vec!["http://h/og.png".into()];
    crawl.pages = vec![p, image];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/og", "SOCIAL_OG_IMAGE_INCORRECT_SIZE");
    support::fires(&crawl, "http://h/og", "SOCIAL_X_IMAGE_INCORRECT_SIZE");
}

#[test]
fn external_no_response_and_server_error_fire() {
    for (code, key) in [
        (0_u16, "RESPONSE_CODE_EXTERNAL_NO_RESPONSE"),
        (500_u16, "RESPONSE_CODE_EXTERNAL_SERVER_ERROR"),
    ] {
        let mut crawl = Crawl::default();
        let mut p = page_at("http://external.example/x");
        p.is_internal = false;
        p.is_https = true;
        p.status_code = code as i32;
        if code == 0 {
            p.status = "No response".into();
            p.kind = ContentKind::Unknown;
        }
        crawl.pages.push(p);
        sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
        let got = &crawl.pages[0].issues;
        assert!(
            got.iter().any(|i| i == key),
            "{key} did not fire for {code}"
        );
    }
}

#[test]
fn hreflang_return_link_families_fire_individually() {
    use sfcore::model::HreflangEntry;
    let h = |lang: &str, url: &str| HreflangEntry {
        lang: lang.into(),
        url: url.into(),
        source: "HTML".into(),
    };

    // /en annotates /de; /de is non-indexable and canonicalises away, and its return
    // annotation uses a different language code.
    let mut en = page_at("http://h/en");
    en.hreflang = vec![h("en", "http://h/en"), h("de", "http://h/de")];
    en.canonical_html = vec!["http://h/en".into()];

    let mut de = page_at("http://h/de");
    // Self-referencing annotation plus a canonical that points elsewhere is the defect.
    de.hreflang = vec![h("de", "http://h/de"), h("fr", "http://h/en")];
    de.canonical_html = vec!["http://h/other".into()];
    de.indexability = Indexability::NonIndexable;
    de.indexability_status = Some("noindex".into());

    let mut crawl = Crawl {
        pages: vec![en, de],
        ..Default::default()
    };
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    support::fires(&crawl, "http://h/en", "HREFLANG_NO_INDEX_RETURN_LINKS");
    support::fires(&crawl, "http://h/en", "HREFLANG_NON_CANONICAL_RETURN_LINKS");
    support::fires(
        &crawl,
        "http://h/en",
        "HREFLANG_INCONSISTENT_LANGUAGE_RETURN_LINKS",
    );
    support::fires(&crawl, "http://h/de", "HREFLANG_NOT_USING_CANONICAL");
}

#[test]
fn js_updated_families_fire_individually() {
    let mut crawl = Crawl::default();
    let mut p = page_at("http://h/js");
    p.titles = vec!["Served title".into()];
    p.h1 = vec!["Served heading".into()];
    p.meta_descriptions = vec!["Served description".into()];
    p.has_js_content = true;
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some(sfcore::indexability::REASON_NOINDEX.into());
    p.follow = false;
    p.js = Some(JsInfo {
        title: Some("Rendered title".into()),
        h1: vec!["Rendered heading".into()],
        meta_description: Some("Rendered description".into()),
        ..JsInfo::default()
    });
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    support::fires(&crawl, "http://h/js", "JAVASCRIPT_TITLE_JS_UPDATED");
    support::fires(&crawl, "http://h/js", "JAVASCRIPT_H1_JS_UPDATED");
    support::fires(
        &crawl,
        "http://h/js",
        "JAVASCRIPT_METADESCRIPTION_JS_UPDATED",
    );
    support::fires(&crawl, "http://h/js", "JAVASCRIPT_CONTAINS_JS_CONTENT");
    support::fires(&crawl, "http://h/js", "JAVASCRIPT_NO_INDEX_ONLY_IN_HTML");
    support::fires(&crawl, "http://h/js", "JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML");
}

#[test]
fn external_no_response_and_server_error_fire_individually() {
    let mut dead = Crawl::default();
    let mut p = page_at("http://external.example/dead");
    p.is_internal = false;
    p.is_https = true;
    p.status_code = 0;
    p.status = "No response".into();
    dead.pages.push(p);
    sfcore::issues::analyze(&mut dead, &SpiderConfig::default());
    support::fires(
        &dead,
        "http://external.example/dead",
        "RESPONSE_CODE_EXTERNAL_NO_RESPONSE",
    );

    let mut boom = Crawl::default();
    let mut p = page_at("http://external.example/boom");
    p.is_internal = false;
    p.is_https = true;
    p.status_code = 503;
    boom.pages.push(p);
    sfcore::issues::analyze(&mut boom, &SpiderConfig::default());
    support::fires(
        &boom,
        "http://external.example/boom",
        "RESPONSE_CODE_EXTERNAL_SERVER_ERROR",
    );
}

#[test]
fn sitemap_over_size_limit_is_counted() {
    let mut crawl = Crawl::default();
    crawl.pages.push(page_at("http://h/p"));
    crawl.sitemaps = vec![SitemapRow {
        url: "http://h/too-big.xml".into(),
        over_size_limit: true,
        ..SitemapRow::default()
    }];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::counts(&crawl, "SITEMAPS_OVER_50_MB");
}

#[test]
fn sitemap_over_url_limit_is_counted() {
    let mut crawl = Crawl::default();
    crawl.pages.push(page_at("http://h/p"));
    crawl.sitemaps = vec![SitemapRow {
        url: "http://h/too-many.xml".into(),
        over_url_limit: true,
        ..SitemapRow::default()
    }];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::counts(&crawl, "SITEMAPS_OVER_50K_URLS");
}

#[test]
fn link_no_internal_outlinks_fires() {
    let mut crawl = Crawl::default();
    let p = page_at("http://h/src");
    crawl.pages.push(p);
    // The page links out internally, but every such link is nofollow.
    crawl.links = vec![
        LinkRow {
            from: "http://h/src".into(),
            to: "http://h/a".into(),
            link_type: "Hyperlink".into(),
            anchor: Some("a".into()),
            follow: false,
            is_internal: true,
            position: "body".into(),
            ..LinkRow::default()
        },
        LinkRow {
            from: "http://h/src".into(),
            to: "http://h/b".into(),
            link_type: "Hyperlink".into(),
            anchor: Some("b".into()),
            follow: false,
            is_internal: true,
            position: "body".into(),
            ..LinkRow::default()
        },
    ];
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());
    support::fires(&crawl, "http://h/src", "LINKS_NO_INTERNAL_OUTLINKS");
}

#[test]
fn severity_filters_select_pages_by_the_worst_issue() {
    let mut crawl = Crawl::default();
    // A noindex page is a WARNING at HIGH priority in the registry.
    let mut p = page_at("http://h/warn");
    p.meta_robots = vec!["noindex".into()];
    p.indexability = Indexability::NonIndexable;
    p.indexability_status = Some("noindex".into());
    crawl.pages.push(p);
    sfcore::issues::analyze(&mut crawl, &SpiderConfig::default());

    // HIGH / MEDIUM / ISSUE / WARNING / OPPORTUNITY are tab *stat* filters, not entries in
    // the issue registry, so they are asserted here but deliberately not counted among the
    // 351 registry filters. Binding the name to a variable keeps the coverage counter from
    // treating them as registry proof, which they are not.
    let got = crawl
        .by_url("http://h/warn")
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    for severity in ["WARNING", "HIGH", "ISSUE"] {
        assert!(
            got.iter().any(|i| i == severity),
            "severity filter {severity} did not select the page: {got:?}"
        );
    }
}
