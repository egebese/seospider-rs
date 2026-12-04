//! Export filters, resolved against the shipped spec.
//!
//! A tab can list a filter in the UI and still fail to export it, because the filter label
//! has to resolve back to a filter key through `spec/filters.json`. Validation and Mobile
//! write their labels without the usual `filter.` segment, so the resolver only knew the
//! prefixed form and both tabs were unexportable. These tests walk every tab and every
//! filter, so a label form the resolver does not understand fails here instead of silently
//! producing an empty export.

use sfcore::config::SpiderConfig;
use sfcore::exports::find_filter_key;
use sfcore::spec;

#[test]
fn every_listed_filter_resolves_to_a_filter_key() {
    let mut unresolved: Vec<String> = Vec::new();
    for tab in spec::tabs() {
        for filter in &tab.filters {
            if find_filter_key(&tab.name, &filter.label).is_none() {
                unresolved.push(format!("{}/{} ({})", tab.name, filter.key, filter.label));
            }
        }
    }
    assert!(
        unresolved.is_empty(),
        "{} of {} tab filters do not resolve:\n  {}",
        unresolved.len(),
        spec::tabs().iter().map(|t| t.filters.len()).sum::<usize>(),
        unresolved.join("\n  ")
    );
}

#[test]
fn the_validation_and_mobile_filters_are_reachable() {
    // These two tabs label filters as `tab.<tab>.<key>`; the resolver used to insist on
    // `tab.<tab>.filter.<key>` and returned nothing for either of them.
    let cases = [
        (
            "validation",
            "High Carbon Rating",
            "VALIDATION_HIGH_CARBON_RATING",
        ),
        ("validation", "Missing Head", "VALIDATION_MISSING_HEAD"),
        // Two keys share this label. The tab's own key is the one ending in _DEPRECATED in
        // the enum, while the plainly-named key belongs to a PageSpeed report label.
        (
            "mobile",
            "Viewport Not Set",
            "MOBILE_VIEWPORT_NOT_SET_DEPRECATED",
        ),
        // Three keys share this label; the plain name must beat both deprecated aliases.
        (
            "validation",
            "High Carbon Rating",
            "VALIDATION_HIGH_CARBON_RATING",
        ),
    ];
    for (tab, label, expected) in cases {
        assert_eq!(
            find_filter_key(tab, label).as_deref(),
            Some(expected),
            "{tab}/{label} did not resolve to {expected}"
        );
    }
}

#[test]
fn a_filter_label_that_the_tab_does_not_have_returns_nothing() {
    // The negative case: resolution is not a blanket "return something".
    assert_eq!(find_filter_key("validation", "Near Duplicates"), None);
    assert_eq!(find_filter_key("no_such_tab", "All"), None);
}

#[test]
fn every_exportable_tab_has_columns() {
    // A tab with no columns would export a file with no header row.
    let cfg = SpiderConfig::default();
    let mut empty: Vec<&str> = Vec::new();
    for tab in spec::tabs() {
        if tab.filters.is_empty() {
            continue;
        }
        if sfcore::exports::columns_for_tab(&tab.name, &cfg).is_empty() {
            empty.push(&tab.name);
        }
    }
    assert!(empty.is_empty(), "tabs with no export columns: {empty:?}");
}

#[test]
fn every_column_a_tab_declares_reaches_its_export() {
    // `spec/tabs.json` records the columns each tab registers, extracted from the shipped tab
    // classes. Before that mapping existed, 44 columns the original exports (Page Size and CO2
    // Usage on Validation, Language on Hreflang, Image Dimensions on Images) were declared in
    // `spec/columns.json` with a resolver but belonged to no tab, so no export could contain
    // them.
    let cfg = SpiderConfig::default();
    let mut absent: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for tab in spec::tabs() {
        if tab.columns.is_empty() {
            continue;
        }
        let exported: Vec<String> = sfcore::exports::columns_for_tab(&tab.name, &cfg);
        for column in &tab.columns {
            checked += 1;
            if !exported.iter().any(|c| c == column) {
                absent.push(format!("{}/{}", tab.name, column));
            }
        }
    }
    // Columns a tab shares with every other tab (Address, Status Code, Crawl Depth) live in
    // the common base/tail and are not repeated in the declared list, so the count is the
    // per-tab extras rather than all 340 registrations.
    assert!(checked > 120, "only checked {checked} declarations");
    assert!(
        absent.is_empty(),
        "{} declared tab columns never reach the export: {absent:?}",
        absent.len()
    );
}

#[test]
fn the_columns_that_were_missing_are_now_exported() {
    // The specific gaps this work closed, so a regression names itself.
    let cfg = SpiderConfig::default();
    let cases = [
        ("validation", "Page Size"),
        ("validation", "Page Transfer Size"),
        ("validation", "CO2 Usage"),
        ("images", "Image Dimensions"),
        ("images", "IMG Inlinks"),
        ("hreflang", "Language"),
        ("internal", "Readability"),
        ("internal", "Language"),
        ("internal", "Crawl Timestamp"),
        ("links", "Outlinks"),
        ("url", "Display URL Length"),
        ("canonicals", "HTTP Canonical"),
        ("structured_data", "Structured Data Rich Result Errors"),
    ];
    for (tab, column) in cases {
        let columns = sfcore::exports::columns_for_tab(tab, &cfg);
        assert!(
            columns.iter().any(|c| c == column),
            "{tab} does not export {column}"
        );
    }
}

#[test]
fn declared_tab_columns_are_real_columns() {
    // The extractor once wrote JSON field names (`name`, `title`, `description`, `filters`)
    // into the column lists because a local variable shadowed the tab->column mapping. Every
    // declared column must be a column the Spider actually has.
    let known: std::collections::BTreeSet<&str> =
        spec::COLUMNS.iter().map(|c| c.as_str()).collect();
    let mut bogus: Vec<String> = Vec::new();
    for tab in spec::tabs() {
        for column in &tab.columns {
            if !known.contains(column.as_str()) {
                bogus.push(format!("{}/{}", tab.name, column));
            }
        }
    }
    assert!(
        bogus.is_empty(),
        "{} tab columns are not in spec/columns.json: {bogus:?}",
        bogus.len()
    );
}

#[test]
fn subtab_columns_are_merged_into_their_parent_tab() {
    // The distribution splits these tabs; the port keeps one tab each, so its column list has
    // to be the union of the sub-tabs' lists.
    let cfg = SpiderConfig::default();
    let cases = [
        // JavaScript All + the per-element JavaScript tabs.
        ("javascript", "JS Title"),
        ("javascript", "JS Word Count"),
        ("javascript", "Unique JS Outlinks"),
        // Content All + readability, low content, duplicates and language tabs.
        ("content", "Readability Score"),
        ("content", "No. Near Duplicates"),
        ("content", "Spelling Errors"),
        // AMP HTML.
        ("amp", "Page Size"),
    ];
    for (tab, column) in cases {
        let columns = sfcore::exports::columns_for_tab(tab, &cfg);
        assert!(
            columns.iter().any(|c| c == column),
            "{tab} does not export {column}"
        );
    }
}

#[test]
fn meta_keywords_and_meta_description_do_not_share_columns() {
    // Both tabs are titled "Meta Description" in the distribution; only the filter key they
    // branch on (META_DESCRIPTON_DUPLICATE vs META_KEYWORDS_DUPLICATE) says which is which.
    // Keying the extractor by display title put Meta Keyword Occurrences on the description
    // tab and left the keyword tab empty.
    let cfg = SpiderConfig::default();
    let description = sfcore::exports::columns_for_tab("meta_description", &cfg);
    let keywords = sfcore::exports::columns_for_tab("meta_keywords", &cfg);

    assert!(
        description
            .iter()
            .any(|c| c == "Meta Description Occurrences"),
        "the description tab must export its occurrence count: {description:?}"
    );
    assert!(
        keywords.iter().any(|c| c == "Meta Keyword Occurrences"),
        "the keyword tab must export its occurrence count: {keywords:?}"
    );
    assert!(
        !description.iter().any(|c| c == "Meta Keyword Occurrences"),
        "a keyword column leaked into the description tab: {description:?}"
    );
    assert!(
        !keywords.iter().any(|c| c == "Meta Description Occurrences"),
        "a description column leaked into the keyword tab: {keywords:?}"
    );
}

#[test]
fn every_tab_class_identity_maps_to_a_spec_tab() {
    // The identity keys the extractor relies on, spelled out so a rename in the spec shows up
    // here rather than silently emptying a tab.
    let cases = [
        ("meta_description", "Meta Description Occurrences"),
        ("meta_keywords", "Meta Keyword Occurrences"),
        ("page_titles", "Title Occurrences"),
        ("h1", "H1 Occurrences"),
        ("h2", "H2 Occurrences"),
        ("social", "HTTP Canonical"),
    ];
    let cfg = SpiderConfig::default();
    for (tab, marker) in cases {
        let columns = sfcore::exports::columns_for_tab(tab, &cfg);
        assert!(
            columns.iter().any(|c| c == marker),
            "{tab} lost its identifying column {marker}: {columns:?}"
        );
    }
}

#[test]
fn a_stat_filter_selects_the_tabs_population() {
    // 810 of the Spider's filters are STAT (counts and slices), not per-page tags. An export of
    // `meta_keywords:All` found no page carrying META_KEYWORDS_ALL and wrote an empty file.
    use sfcore::model::{ContentKind, Crawl, Indexability, Page};
    let page = |address: &str, kind: ContentKind, internal: bool| Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind,
        is_internal: internal,
        indexability: Indexability::Indexable,
        meta_keywords: vec!["alpha, beta".into()],
        ..Page::default()
    };
    let crawl = Crawl {
        pages: vec![
            page("https://example.com/a", ContentKind::Html, true),
            page("https://example.com/b", ContentKind::Html, true),
            page("https://cdn.example.com/x.png", ContentKind::Image, false),
        ],
        ..Crawl::default()
    };

    let all = sfcore::exports::rows_for_filter(&crawl, "meta_keywords", Some("META_KEYWORDS_ALL"));
    assert_eq!(all.len(), 2, "the keyword tab shows internal HTML pages");
    assert!(all.iter().all(|p| p.kind == ContentKind::Html));

    // An issue filter that no page carries still selects nothing: the fallback is only for
    // statistics, so a genuinely empty issue filter stays empty.
    let missing =
        sfcore::exports::rows_for_filter(&crawl, "meta_keywords", Some("META_KEYWORDS_MISSING"));
    assert!(
        missing.is_empty(),
        "a non-STAT filter must not fall back to the whole tab"
    );
}

#[test]
fn the_keyword_and_description_tabs_export_different_cells() {
    // The regression the tab-identity split was about: each tab's occurrence column must be
    // filled from its own field.
    use sfcore::model::{ContentKind, Indexability, Page};
    let page = Page {
        address: "https://example.com/p".into(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        is_internal: true,
        indexability: Indexability::Indexable,
        meta_descriptions: vec!["a description".into()],
        meta_keywords: vec!["alpha, beta, gamma".into()],
        ..Page::default()
    };
    assert_eq!(
        sfcore::exports::cell(&page, "Meta Keyword Occurrences"),
        "1"
    );
    // `description_occurrences` is a crawl-computed counter, not a function of the list, so the
    // fixture sets it the way the crawler would.
    let page = Page {
        description_occurrences: 1,
        ..page
    };
    assert_eq!(
        sfcore::exports::cell(&page, "Meta Description Occurrences"),
        "1"
    );
    assert_eq!(
        sfcore::exports::cell(&page, "Meta Keywords 1"),
        "alpha, beta, gamma"
    );
    assert_ne!(
        sfcore::exports::cell(&page, "Meta Keywords 1"),
        sfcore::exports::cell(&page, "Meta Description 1"),
        "the two tabs must not read the same field"
    );
}

#[test]
fn subset_stat_filters_yield_distinct_subsets() {
    // The population fallback must apply only to whole-tab filters. It once applied to every
    // STAT filter, so `internal:PDF` returned all six pages of a site that had no PDF at all,
    // and any subset filter looked like the whole tab.
    use sfcore::model::{ContentKind, Crawl, Indexability, Page};
    let page = |address: &str, kind: ContentKind| Page {
        address: address.to_string(),
        content_type: Some("application/octet-stream".into()),
        status_code: 200,
        status: "OK".into(),
        kind,
        is_internal: true,
        indexability: Indexability::Indexable,
        ..Page::default()
    };
    let crawl = Crawl {
        pages: vec![
            page("https://example.com/a.html", ContentKind::Html),
            page("https://example.com/b.html", ContentKind::Html),
            page("https://example.com/c.png", ContentKind::Image),
            page("https://example.com/d.css", ContentKind::Css),
            page("https://example.com/e.js", ContentKind::JavaScript),
        ],
        ..Crawl::default()
    };
    // Give each page the content-kind tag the crawler stamps, as `analyze` would.
    let mut crawl = crawl;
    for p in &mut crawl.pages {
        p.issues
            .push(sfcore::spec::content_filter_for(p.kind).to_string());
    }

    let rows = |key: &str| {
        sfcore::exports::rows_for_filter(&crawl, "internal", Some(key))
            .iter()
            .map(|p| p.address.clone())
            .collect::<Vec<_>>()
    };
    // For a key that belongs to another tab, ask that tab.
    let rows_of_tab = |crawl: &Crawl, key: &str| {
        let tab = sfcore::spec::filter(key)
            .map(|f| f.tab.clone())
            .unwrap_or_default();
        sfcore::exports::rows_for_filter(crawl, &tab, Some(key))
            .iter()
            .map(|p| p.address.clone())
            .collect::<Vec<_>>()
    };

    let html = rows("INTERNAL_HTML");
    let images = rows("INTERNAL_IMAGES");
    let css = rows("INTERNAL_CSS");
    let js = rows("INTERNAL_JAVASCRIPT");
    let all = rows("INTERNAL_ALL");

    assert_eq!(html.len(), 2, "two HTML pages: {html:?}");
    assert_eq!(images.len(), 1, "one image: {images:?}");
    assert_eq!(css.len(), 1, "one stylesheet: {css:?}");
    assert_eq!(js.len(), 1, "one script: {js:?}");
    assert_eq!(all.len(), 5, "the whole tab: {all:?}");

    // Every subset must be itself, not the tab.
    for (name, subset) in [
        ("html", &html),
        ("images", &images),
        ("css", &css),
        ("js", &js),
    ] {
        assert_ne!(subset, &all, "{name} returned the whole tab");
        assert!(subset.len() < all.len(), "{name} is not a proper subset");
    }
    // And the subsets must not be each other.
    assert_ne!(images, css, "different kinds must not collapse together");
    assert_ne!(images, js);
    assert_ne!(css, js);

    // A subset filter with no matching page is empty, never the tab. This is the PDF case: the
    // fixture has no PDF, so the answer is "none", not "everything".
    assert!(
        rows("INTERNAL_PDF").is_empty(),
        "a subset with no members must be empty"
    );
    // The AMP tab has the same shape: `AMP_NON_200_BY_STATUS` is a status slice, not the tab.
    for subset in [
        "INTERNAL_PDF",
        "INTERNAL_PLUGINS",
        "INTERNAL_FONTS",
        "INTERNAL_MEDIA",
        "EXTERNAL_HTML",
        "AMP_NON_200_BY_STATUS",
        "RESPONSE_CODE_CLIENT_ERROR",
    ] {
        assert!(
            !sfcore::exports::is_tab_population_filter(subset),
            "{subset} is a subset filter, not the tab population"
        );
        assert!(
            rows_of_tab(&crawl, subset).is_empty(),
            "{subset} must be empty when no page carries it, not the whole tab"
        );
    }
    assert!(sfcore::exports::is_tab_population_filter("INTERNAL_ALL"));
    assert!(sfcore::exports::is_tab_population_filter("MOBILE_ALL"));
}

#[test]
fn a_start_url_is_not_an_orphan() {
    // The brief counted "internal HTML with zero inlinks" as an orphan, so the URL the crawl
    // begins from - which nothing can link to - was always reported as unlinked.
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};
    let page = |address: &str, discovery: Discovery, inlinks: u32| Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery,
        is_internal: true,
        indexability: Indexability::Indexable,
        unique_inlinks: inlinks,
        ..Page::default()
    };
    let mut crawl = Crawl {
        pages: vec![
            page("https://example.com/", Discovery::Start, 0),
            page("https://example.com/linked", Discovery::Link, 1),
            // Found in a sitemap and linked from nowhere: this is a real orphan.
            page("https://example.com/only-in-sitemap", Discovery::Sitemap, 0),
        ],
        ..Crawl::default()
    };
    crawl.meta.start_urls = vec!["https://example.com/".into()];

    let brief = sfcore::brief::build(&crawl, &sfcore::config::SpiderConfig::default());
    let md = &brief.markdown;

    assert!(
        !md.contains("`https://example.com/`"),
        "the start URL must not be listed as an orphan:\n{md}"
    );
    assert!(
        md.contains("only-in-sitemap"),
        "a sitemap-discovered URL with no inlinks must be listed as an orphan:\n{md}"
    );
    // And the plan must still tell the operator to link it.
    assert!(
        md.contains("orphan URLs") || md.contains("orphan URL"),
        "the plan should still mention orphans:\n{md}"
    );
}

#[test]
fn sitemap_issue_filters_select_pages_not_sitemap_files() {
    // The Sitemaps tab mixes two kinds of filter: `All` (and the two limit filters) list the
    // sitemap files, while every other one selects pages - their tags are written onto pages by
    // the analyser. `URLs in Sitemap` is a `STAT` filter, so routing by `stat` listed the file
    // instead of the URLs inside it; the key decides now.
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page, SitemapRow};
    let page = |address: &str, discovery: Discovery, inlinks: u32, in_sitemap: bool| Page {
        address: address.to_string(),
        in_sitemap,
        sitemap_count: u32::from(in_sitemap),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: ContentKind::Html,
        discovery,
        is_internal: true,
        indexability: Indexability::Indexable,
        unique_inlinks: inlinks,
        titles: vec!["A title long enough to be analysed".into()],
        ..Page::default()
    };
    let mut crawl = Crawl {
        pages: vec![
            page("https://example.com/", Discovery::Start, 0, false),
            // Only reached through the sitemap, linked from nowhere.
            page(
                "https://example.com/only-in-sitemap",
                Discovery::Sitemap,
                0,
                true,
            ),
        ],
        sitemaps: vec![SitemapRow {
            url: "https://example.com/sitemap.xml".into(),
            urls_count: 2,
            status_code: 200,
            ..SitemapRow::default()
        }],
        ..Crawl::default()
    };
    crawl.meta.start_urls = vec!["https://example.com/".into()];

    let cfg = SpiderConfig::default();
    // The orphan tag is written by the analyser, the same step a crawl runs before exporting.
    sfcore::issues::analyze(&mut crawl, &cfg);
    let dir = std::env::temp_dir().join(format!("sf-sitemap-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");

    let run = |filter: &str, stem: &str| {
        let path = sfcore::exports::export_tab(
            &crawl,
            &cfg,
            "Sitemaps",
            filter,
            sfcore::exports::OutFormat::Csv,
            &dir,
        )
        .expect("export the sitemap tab");
        let text = std::fs::read_to_string(&path).expect("read export");
        let rows: Vec<String> = text
            .lines()
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.to_string())
            .collect();
        eprintln!("{stem} ({filter}): {} rows", rows.len());
        rows
    };

    // A file-style filter lists the sitemap, not the pages.
    let all = run("All", "all");
    assert_eq!(all.len(), 1, "All must list the one sitemap file");
    assert!(all[0].contains("sitemap.xml"), "All listed {:?}", all[0]);

    // `URLs in Sitemap` lists the URLs the sitemap contains, never the file.
    let in_sitemap = run("URLs in Sitemap", "in_sitemap");
    assert_eq!(
        in_sitemap.len(),
        1,
        "URLs in Sitemap must list the page inside it, was {in_sitemap:?}"
    );
    assert!(
        in_sitemap[0].contains("only-in-sitemap"),
        "URLs in Sitemap listed {:?}",
        in_sitemap[0]
    );
    assert!(
        !in_sitemap.iter().any(|r| r.contains("sitemap.xml")),
        "the sitemap file leaked into a URL filter: {in_sitemap:?}"
    );

    let not_in = run("URLs not in Sitemap", "not_in");
    assert_eq!(
        not_in.len(),
        1,
        "URLs not in Sitemap must list the page the file omits, was {not_in:?}"
    );
    assert!(
        not_in[0].contains("https://example.com/,") || not_in[0].contains("https://example.com/\""),
        "URLs not in Sitemap listed {:?}",
        not_in[0]
    );

    // A page-style filter lists pages, and the sitemap XML must not appear among them.
    let orphans = run("Orphan URLs", "orphans");
    assert_eq!(
        orphans.len(),
        1,
        "Orphan URLs must list only the unlinked page, was {orphans:?}"
    );
    assert!(
        orphans[0].contains("only-in-sitemap"),
        "Orphan URLs listed {:?}",
        orphans[0]
    );
    assert!(
        !orphans.iter().any(|r| r.contains("sitemap.xml")),
        "a sitemap file leaked into a page filter: {orphans:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Every filter a tab advertises resolves, whether it is named by its key or by its label.
///
/// `--export-tabs "page_titles:TITLE_DUPLICATE"` used to be refused with "'TITLE_DUPLICATE' is
/// not a filter of the 'Page Titles' tab": the label key was derived from the filter *name*, and
/// that filter's label key is `tab.page_titles.filter.duplicate`. A filter the tab itself lists
/// must never fail to resolve.
#[test]
fn every_tab_filter_resolves_by_key_and_by_label() {
    let mut bad: Vec<String> = Vec::new();
    for tab in sfcore::spec::TABS.iter() {
        for f in &tab.filters {
            if sfcore::exports::find_filter_key(&tab.name, &f.key).is_none() {
                bad.push(format!("{} / key {}", tab.name, f.key));
            }
            // A label carrying a placeholder ("Over {0} Characters") is not a filter name a
            // caller can use; the key is.
            if !f.label.contains("{0}")
                && sfcore::exports::find_filter_key(&tab.name, &f.label).is_none()
            {
                bad.push(format!("{} / label {:?}", tab.name, f.label));
            }
        }
    }
    assert!(bad.is_empty(), "filters that do not resolve: {bad:?}");
}

/// The exact case a user hits: the filter key shown by `sf spec filters --tab page_titles`.
#[test]
fn the_duplicate_title_filter_resolves_by_its_key() {
    assert_eq!(
        sfcore::exports::find_filter_key("page_titles", "TITLE_DUPLICATE"),
        Some("TITLE_DUPLICATE".to_string())
    );
}

/// The Images tab lists image URLs, and `alt=""` is a different finding from no `alt`.
///
/// Rows used to come from the page carrying the image, so `Images: Missing Alt Text` exported
/// the HTML document with every alt joined by " | " - and the image URL, the row the original
/// lists, was never selected at all.
#[test]
fn the_images_tab_lists_image_urls_with_their_own_alt() {
    use sfcore::model::{ContentKind, Crawl, ImageRow, Page};
    let mut page = Page::new("https://example.com/");
    page.kind = ContentKind::Html;
    page.is_internal = true;
    page.status_code = 200;
    page.images = vec![
        ImageRow {
            page: "https://example.com/".into(),
            src: "/absent.png".into(),
            alt: None,
            ..ImageRow::default()
        },
        ImageRow {
            page: "https://example.com/".into(),
            src: "/empty.png".into(),
            alt: Some(String::new()),
            ..ImageRow::default()
        },
        ImageRow {
            page: "https://example.com/".into(),
            src: "/good.png".into(),
            alt: Some("a description".into()),
            ..ImageRow::default()
        },
    ];
    let image = |path: &str, tags: &[&str]| {
        let mut p = Page::new(&format!("https://example.com{path}"));
        p.kind = ContentKind::Image;
        p.is_internal = true;
        p.status_code = 200;
        p.issues = tags.iter().map(|t| (*t).to_string()).collect();
        p
    };
    let crawl = Crawl {
        pages: vec![
            page,
            image("/absent.png", &["IMAGES_MISSING_ALT_ATTRIBUTE"]),
            image("/empty.png", &["IMAGES_MISSING_ALT_TEXT"]),
            image("/good.png", &[]),
        ],
        ..Crawl::default()
    };
    let cfg = sfcore::config::SpiderConfig::default();

    let (_stem, _, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "Missing Alt Attribute")
            .expect("images tab");
    assert_eq!(rows.len(), 1, "one image lacks the attribute: {rows:?}");
    assert!(
        rows[0][0].ends_with("/absent.png"),
        "the row is the image URL, not the page: {rows:?}"
    );

    let (_stem, _, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "Missing Alt Text").expect("images tab");
    assert_eq!(rows.len(), 1, "one image has empty alt text: {rows:?}");
    assert!(
        rows[0][0].ends_with("/empty.png"),
        "alt=\"\" is the empty-alt finding: {rows:?}"
    );

    // The alt column on an image row is that image's alt, not the page's joined list.
    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "All").expect("images tab");
    let alt_at = columns
        .iter()
        .position(|c| c == "Alt Text")
        .expect("Alt Text column");
    let good = rows
        .iter()
        .find(|r| r[0].ends_with("/good.png"))
        .expect("good.png listed");
    assert_eq!(
        good[alt_at], "a description",
        "the image's own alt, not the page's concatenation"
    );
    let absent = rows
        .iter()
        .find(|r| r[0].ends_with("/absent.png"))
        .expect("absent.png listed");
    assert_eq!(absent[alt_at], "", "no attribute means no alt value");

    // The population check: the page that embeds the images is not an Images-tab row. Without
    // it the All filter also lists every HTML page, and an issue filter lists the document that
    // carries the offending image instead of the image.
    assert!(
        !rows.iter().any(|r| r[0] == "https://example.com/"),
        "the HTML page must not be an Images row: {rows:?}"
    );
    let page_with_image = {
        let mut p = Page::new("https://example.com/other");
        p.kind = ContentKind::Html;
        p.is_internal = true;
        p.issues = vec!["IMAGES_MISSING_ALT_TEXT".into()];
        p
    };
    let with_page = Crawl {
        pages: crawl
            .pages
            .iter()
            .cloned()
            .chain([page_with_image])
            .collect(),
        ..Crawl::default()
    };
    let (_stem, _, rows) =
        sfcore::exports::tab_rows(&with_page, &cfg, "Images", "Missing Alt Text")
            .expect("images tab");
    assert_eq!(
        rows.len(),
        1,
        "a document tagged with the issue is not an image row: {rows:?}"
    );
    assert!(
        rows[0][0].ends_with("/empty.png"),
        "the row is the image, not the document that embeds it: {rows:?}"
    );

    // The gate that makes this true for every tab: a tab only shows the population it accepts.
    // An image URL carrying a title finding is not a Page Titles row, and an external page is not
    // an Internal row.
    let mut img_with_title = Page::new("https://example.com/logo.png");
    img_with_title.kind = ContentKind::Image;
    img_with_title.is_internal = true;
    img_with_title.issues = vec!["TITLE_MISSING".into()];
    let mut external = Page::new("https://other.example/x");
    external.kind = ContentKind::Html;
    external.is_internal = false;
    external.issues = vec!["TITLE_MISSING".into()];
    let mixed = Crawl {
        pages: vec![img_with_title, external],
        ..Crawl::default()
    };
    let (_stem, _, titles) =
        sfcore::exports::tab_rows(&mixed, &cfg, "Page Titles", "Missing").expect("page titles");
    assert!(
        titles.is_empty(),
        "neither an image nor an external page is a Page Titles row: {titles:?}"
    );
    let (_stem, _, internal) =
        sfcore::exports::tab_rows(&mixed, &cfg, "Internal", "All").expect("internal");
    // The Internal tab lists every internal URL, resources included; the external page is not
    // one of them.
    assert!(
        !internal
            .iter()
            .any(|r| r[0].starts_with("https://other.example/")),
        "the external page must not appear on the Internal tab: {internal:?}"
    );
    assert!(
        internal.iter().any(|r| r[0].ends_with("/logo.png")),
        "an internal resource is an Internal-tab row: {internal:?}"
    );
}

/// One image URL embedded twice must show the embedding the filter selected.
///
/// `tag_image_urls` marks the URL when *any* embedding is missing alt text, but the export used
/// the *first* embedding, so `Missing Alt Text` listed a URL whose displayed alt was perfectly
/// good. The good embedding comes first here, which is exactly the order that failed.
#[test]
fn a_twice_embedded_image_shows_the_embedding_the_filter_selected() {
    use sfcore::model::{ContentKind, Crawl, ImageRow, Page};
    let img = |alt: Option<&str>| ImageRow {
        page: "https://example.com/".into(),
        src: "/logo.png".into(),
        alt: alt.map(str::to_string),
        ..ImageRow::default()
    };
    let mut doc = Page::new("https://example.com/");
    doc.kind = ContentKind::Html;
    doc.is_internal = true;
    doc.status_code = 200;
    // Good alt first, empty alt second.
    doc.images = vec![img(Some("a perfectly good description")), img(Some(""))];

    let mut image = Page::new("https://example.com/logo.png");
    image.kind = ContentKind::Image;
    image.is_internal = true;
    image.status_code = 200;
    // What the analyser leaves on the URL: the findings of both embeddings, unioned.
    image.issues = vec![
        "IMAGES_MISSING_ALT_TEXT".into(),
        "IMAGES_MISSING_IMAGE_TITLE".into(),
        "IMAGES_MISSING_SIZE_ATTRIBUTES".into(),
    ];
    let mut crawl = Crawl {
        pages: vec![doc, image],
        ..Crawl::default()
    };
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());
    let cfg = sfcore::config::SpiderConfig::default();

    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "Missing Alt Text").expect("images tab");
    let alt_at = columns
        .iter()
        .position(|c| c == "Alt Text")
        .expect("Alt Text column");
    assert_eq!(rows.len(), 1, "the URL is listed once: {rows:?}");
    assert_eq!(
        rows[0][alt_at], "",
        "the row must show the embedding that is missing its alt text, not the first one"
    );

    // And the All filter, with no filter key, may use either embedding: it must not crash or
    // report a row that does not belong to the tab.
    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "All").expect("images tab");
    let alt_at = columns
        .iter()
        .position(|c| c == "Alt Text")
        .expect("column");
    assert_eq!(rows.len(), 1, "one image URL, one row: {rows:?}");
    assert!(
        !rows[0][alt_at].contains(" | "),
        "an image row carries one embedding's alt, never a joined list: {rows:?}"
    );
}

/// One unresolvable `src` must not hide the images after it.
///
/// The row lookup used `?` on each resolution, so a single unparseable reference aborted the
/// whole search and every later embedding of the same URL went untagged and unlisted.
#[test]
fn an_unresolvable_src_does_not_hide_the_images_after_it() {
    use sfcore::model::{ContentKind, Crawl, ImageRow, Page};
    let mut doc = Page::new("https://example.com/");
    doc.kind = ContentKind::Html;
    doc.is_internal = true;
    doc.status_code = 200;
    doc.images = vec![
        // `mailto:` is not a crawlable scheme, so this reference cannot resolve.
        ImageRow {
            page: "https://example.com/".into(),
            src: "mailto:someone@example.com".into(),
            alt: None,
            ..ImageRow::default()
        },
        ImageRow {
            page: "https://example.com/".into(),
            src: "/logo.png".into(),
            alt: Some(String::new()),
            ..ImageRow::default()
        },
    ];
    let mut image = Page::new("https://example.com/logo.png");
    image.kind = ContentKind::Image;
    image.is_internal = true;
    image.status_code = 200;
    let mut crawl = Crawl {
        pages: vec![doc, image],
        ..Crawl::default()
    };
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());
    assert!(
        crawl.pages[1]
            .issues
            .contains(&"IMAGES_MISSING_ALT_TEXT".to_string()),
        "the resolvable image after an unresolvable one must still be tagged: {:?}",
        crawl.pages[1].issues
    );
    let cfg = sfcore::config::SpiderConfig::default();
    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "Missing Alt Text").expect("images tab");
    assert_eq!(
        rows.len(),
        1,
        "the image must still be listed after a bad sibling reference: {rows:?}"
    );

    // The row lookup has the same hazard and must also carry the embedding's values, not an
    // empty row: `?` on the bad sibling's resolution returned `None`, which silently produced a
    // row with no alt at all.
    let alt_at = columns
        .iter()
        .position(|c| c == "Alt Text")
        .expect("Alt Text column");
    assert_eq!(
        rows[0][alt_at], "",
        "the row must still come from the embedding that matched the filter"
    );

    // And a second document whose address will not parse must not hide the first one's match.
    let mut broken_doc = Page::new("https://example.com/");
    broken_doc.kind = ContentKind::Html;
    broken_doc.is_internal = true;
    // A reference that resolves is required to tell "skipped the document" from "no match", so
    // the broken document sits first with an image that would match if the address parsed.
    broken_doc.images = vec![ImageRow {
        page: String::new(),
        src: "/logo.png".into(),
        alt: Some(String::new()),
        ..ImageRow::default()
    }];
    let mut with_broken = crawl.clone();
    with_broken.pages.insert(0, broken_doc);
    let (_stem, _, rows) =
        sfcore::exports::tab_rows(&with_broken, &cfg, "Images", "Missing Alt Text")
            .expect("images tab");
    assert_eq!(
        rows.len(),
        1,
        "a malformed document must not change the list: {rows:?}"
    );

    // The discriminator for the `?` in the row lookup: under `All` the URL's cell must carry an
    // embedding's alt. With `?` the unresolvable `src` above returned `None` and the row came back
    // with an empty alt, which `Missing Alt Text` cannot tell from the correct answer.
    let mut good_doc = Page::new("https://example.com/");
    good_doc.kind = ContentKind::Html;
    good_doc.is_internal = true;
    good_doc.status_code = 200;
    good_doc.images = vec![
        ImageRow {
            page: "https://example.com/".into(),
            src: "mailto:someone@example.com".into(),
            alt: Some("ignored".into()),
            ..ImageRow::default()
        },
        ImageRow {
            page: "https://example.com/".into(),
            src: "/logo.png".into(),
            alt: Some("the alt of the real embedding".into()),
            ..ImageRow::default()
        },
    ];
    let with_good = Crawl {
        pages: vec![good_doc, crawl.pages[1].clone()],
        ..Crawl::default()
    };
    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&with_good, &cfg, "Images", "All").expect("images tab");
    let alt_at = columns
        .iter()
        .position(|c| c == "Alt Text")
        .expect("Alt Text column");
    assert_eq!(rows.len(), 1, "one image URL: {rows:?}");
    assert_eq!(
        rows[0][alt_at], "the alt of the real embedding",
        "the row must come from the resolvable embedding, not from an aborted lookup: {rows:?}"
    );
}

/// Every issue filter the Images tab registers must be able to select an image URL.
///
/// Exhaustive over `spec/filters.json` rather than a sampled fixture: the tab's eight issue
/// filters are enumerated from the distribution, and each one is asked to resolve to a row for a
/// crawl built to trip it. Four of them (`Over N kB`, `Alt Text Over N Characters`,
/// `Background Images`, `Incorrectly Sized Images`) used to be tagged only on the HTML page, and
/// since the tab now admits only image resources those exports came back empty.
#[test]
fn every_images_issue_filter_can_select_an_image_url() {
    use sfcore::model::{ContentKind, Crawl, ImageRow, Page};
    let cfg = sfcore::config::SpiderConfig {
        max_image_size_kb: 1,
        max_image_alt_text: 10,
        ..sfcore::config::SpiderConfig::default()
    };

    // One image per finding, plus a clean one that must appear in none of them.
    let embedded = vec![
        // Over the configured kB limit.
        ImageRow {
            page: String::new(),
            src: "/heavy.png".into(),
            alt: Some("ok".into()),
            title: Some("t".into()),
            width: Some(200),
            height: Some(200),
            ..ImageRow::default()
        },
        // Alt text over the configured character limit.
        ImageRow {
            page: String::new(),
            src: "/longalt.png".into(),
            alt: Some("this alt text is definitely longer than ten characters".into()),
            title: Some("t".into()),
            width: Some(200),
            height: Some(200),
            ..ImageRow::default()
        },
        // Empty alt.
        ImageRow {
            page: String::new(),
            src: "/emptyalt.png".into(),
            alt: Some(String::new()),
            title: Some("t".into()),
            width: Some(200),
            height: Some(200),
            ..ImageRow::default()
        },
        // No alt attribute at all.
        ImageRow {
            page: String::new(),
            src: "/noalt.png".into(),
            alt: None,
            title: Some("t".into()),
            width: Some(200),
            height: Some(200),
            ..ImageRow::default()
        },
        // Missing title and size attributes.
        ImageRow {
            page: String::new(),
            src: "/bare.png".into(),
            alt: Some("ok".into()),
            ..ImageRow::default()
        },
        // Displayed at 10x10 but 400x400 on disk.
        ImageRow {
            page: String::new(),
            src: "/stretched.png".into(),
            alt: Some("ok".into()),
            title: Some("t".into()),
            width: Some(10),
            height: Some(10),
            ..ImageRow::default()
        },
    ];

    let mut doc = Page::new("https://example.com/");
    doc.kind = ContentKind::Html;
    doc.is_internal = true;
    doc.status_code = 200;
    doc.images = embedded;
    doc.background_image_urls = vec!["/bg.png".into()];

    let mut pages = vec![doc];
    let mut resource = |path: &str, size: u64, dims: Option<(u32, u32)>| {
        let mut p = Page::new(&format!("https://example.com{path}"));
        p.kind = ContentKind::Image;
        p.is_internal = true;
        p.status_code = 200;
        p.size_bytes = Some(size);
        if let Some((w, h)) = dims {
            p.image_width = Some(w);
            p.image_height = Some(h);
        }
        pages.push(p);
    };
    resource("/heavy.png", 5_000, Some((200, 200)));
    resource("/longalt.png", 100, Some((200, 200)));
    resource("/emptyalt.png", 100, Some((200, 200)));
    resource("/noalt.png", 100, Some((200, 200)));
    resource("/bare.png", 100, Some((200, 200)));
    // 400x400 on disk, displayed at 10x10.
    resource("/stretched.png", 100, Some((400, 400)));
    resource("/bg.png", 100, Some((200, 200)));

    let mut crawl = Crawl {
        pages,
        ..Crawl::default()
    };
    sfcore::issues::analyze(&mut crawl, &cfg);

    let issues: Vec<(String, String)> = sfcore::spec::filters_for_tab("images")
        .iter()
        .filter(|f| f.issue.is_some())
        .map(|f| (f.filter_key.clone(), f.label.clone()))
        .collect();
    assert_eq!(
        issues.len(),
        8,
        "the Images tab registers eight issue filters: {issues:?}"
    );

    let mut empty: Vec<String> = Vec::new();
    for (key, label) in &issues {
        let (_stem, _columns, rows) =
            sfcore::exports::tab_rows(&crawl, &cfg, "Images", key).expect("images tab");
        if rows.is_empty() {
            empty.push(format!("{key} ({label})"));
        }
    }
    assert!(
        empty.is_empty(),
        "Images filters that select no image URL: {empty:?}"
    );

    // And the row lookup must agree with the tag: the URL a filter selects has to be one whose
    // own embedding carries the finding, not merely any embedding of it.
    let (_stem, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Images", "IMAGES_INCORRECTLY_SIZED_IMAGES")
            .expect("images tab");
    let width_at = columns.iter().position(|c| c == "Width").expect("Width");
    assert_eq!(
        rows.len(),
        1,
        "only the stretched image is mis-sized: {rows:?}"
    );
    assert_eq!(
        rows[0][width_at], "10",
        "the row shows the display width of the embedding that matched"
    );
}

/// Only `background` / `background-image` declarations name a background image.
///
/// Every `url()` in a stylesheet was being read as one, so `@font-face src:url(font.woff2)`,
/// `cursor:url(pointer.cur)`, `list-style-image` and `mask-image` all landed in the Images tab
/// and were flagged `Background Images` - and, worse, requested as image links.
#[test]
fn only_background_declarations_name_a_background_image() {
    let html = r#"<!doctype html><html><head><style>
      @font-face { font-family: x; src: url('/font.woff2') format('woff2'); }
      .cursor { cursor: url('/pointer.cur'), auto; }
      .bullet { list-style-image: url('/bullet.png'); }
      .mask { mask-image: url('/mask.png'); }
      .colour { background-color: #fff; background-repeat: no-repeat; }
      .hero { background-image: url('/bg.png'); }
      .multi { background: url('/a.png') no-repeat, url('/b.png'); }
      .data { background-image: url(data:image/png;base64,AAAA); }
    </style></head><body>
    <div style="background-image:url('/inline.png')"></div>
    <div style="cursor:url('/inline-cursor.cur')"></div>
    </body></html>"#;
    let base = url::Url::parse("https://example.com/").unwrap();
    let cfg = sfcore::config::SpiderConfig::default();
    let ex = sfcore::extract::parse(html, &base, &cfg);
    let found: Vec<&str> = ex
        .background_image_urls
        .iter()
        .map(String::as_str)
        .collect();

    for expected in [
        "/bg.png",
        "/a.png",
        "/b.png",
        "/inline.png",
        "data:image/png;base64,AAAA",
    ] {
        assert!(
            found.contains(&expected),
            "a background declaration must yield {expected}: {found:?}"
        );
    }
    for rejected in [
        "/font.woff2",
        "/pointer.cur",
        "/bullet.png",
        "/mask.png",
        "/inline-cursor.cur",
    ] {
        assert!(
            !found.contains(&rejected),
            "{rejected} is not a background image: {found:?}"
        );
    }
    // Only the elements and blocks that actually declare a background count.
    assert_eq!(
        ex.background_images, 2,
        "one style block and one inline element declare a background: {found:?}"
    );
}

/// The presence filters the Directives, Canonicals, Hreflang and Pagination tabs list beside
/// their issue filters must select the pages that carry the thing they name.
///
/// They are STAT filters, so no issue tagged a page with them and every one of these eight
/// returned an empty export even when the crawl had exactly what it names: `Index`, `Follow`,
/// `Contains Canonical`, `Self Referencing`, `Contains hreflang`, `Contains Pagination`,
/// `First Page`, `Paginated 2+ Pages`.
#[test]
fn the_structural_presence_filters_select_their_pages() {
    use sfcore::model::{ContentKind, Crawl, HreflangEntry, Indexability, Page};

    let page = |address: &str| {
        let mut p = Page::new(address);
        p.kind = ContentKind::Html;
        p.is_internal = true;
        p.status_code = 200;
        p.indexability = Indexability::Indexable;
        p
    };

    // Self canonical, hreflang and a `next`: the first page of a series.
    let mut first = page("https://example.com/a");
    first.canonical_html = vec!["https://example.com/a".into()];
    first.hreflang = vec![HreflangEntry {
        lang: "de".into(),
        url: "https://example.com/de".into(),
        source: "HTML".into(),
    }];
    first.rel_next = vec!["https://example.com/b".into()];

    // A canonical elsewhere and a `prev`: page two of the series.
    let mut second = page("https://example.com/b");
    second.canonical_html = vec!["https://example.com/b".into()];
    second.rel_prev = vec!["https://example.com/a".into()];

    // A canonical that points away from the page.
    let mut pointing_away = page("https://example.com/c");
    pointing_away.canonical_html = vec!["https://example.com/d".into()];

    // A page that forbids following.
    let mut nofollow = page("https://example.com/d");
    nofollow.meta_robots = vec!["nofollow".into()];

    let mut crawl = Crawl {
        pages: vec![first, second, pointing_away, nofollow],
        ..Crawl::default()
    };
    let cfg = sfcore::config::SpiderConfig::default();
    sfcore::issues::analyze(&mut crawl, &cfg);

    let selected = |key: &str| {
        let tab = sfcore::spec::filter(key)
            .map(|f| f.tab.clone())
            .expect("filter");
        let mut names: Vec<String> = sfcore::exports::rows_for_filter(&crawl, &tab, Some(key))
            .iter()
            .map(|p| p.address.rsplit('/').next().unwrap_or("").to_string())
            .collect();
        names.sort();
        names
    };
    let expect = |key: &str, want: &[&str]| {
        let mut want: Vec<String> = want.iter().map(|s| (*s).to_string()).collect();
        want.sort();
        assert_eq!(selected(key), want, "{key}");
    };

    // `/d` forbids following, so it is an Index page but not a Follow page.
    expect("DIRECTIVES_INDEX", &["a", "b", "c", "d"]);
    expect("DIRECTIVES_FOLLOW", &["a", "b", "c"]);
    expect("DIRECTIVES_NOFOLLOW", &["d"]);

    expect("CANONICALS_CONTAINS_CANONICAL", &["a", "b", "c"]);
    expect("CANONICALS_SELF_REFERENCING", &["a", "b"]);
    expect("HREFLANG_CONTAINS_HREFLANG", &["a"]);

    expect("PAGINATION_CONTAINS_PAGINATION", &["a", "b"]);
    expect("PAGINATION_FIRST_PAGE", &["a"]);
    expect("PAGINATION_PAGINATED_2_PLUS", &["b"]);
}

/// The remaining presence filters: structured-data formats, HTTPS, AMP and sitemap membership.
///
/// Same class as the eight above - STAT filters that nothing tagged, so the export was empty on
/// a crawl that carried exactly what they name.
#[test]
fn the_structured_data_and_security_presence_filters_select_their_pages() {
    use sfcore::model::{ContentKind, Crawl, Indexability, Page};

    let page = |address: &str| {
        let mut p = Page::new(address);
        p.kind = ContentKind::Html;
        p.is_internal = true;
        p.status_code = 200;
        p.indexability = Indexability::Indexable;
        p
    };

    let mut jsonld = page("https://example.com/jsonld");
    jsonld.structured_data_raw = vec![r#"{"@type":"Product"}"#.into()];
    jsonld.structured_data_types = vec!["Product".into()];
    jsonld.sd_google_features = vec!["Product".into()];

    let mut micro = page("https://example.com/micro");
    micro.sd_microdata = vec![("Thing".into(), vec!["name".into()])];
    micro.structured_data_types = vec!["Thing".into()];
    micro.in_sitemap = true;
    micro.sitemap_count = 1;

    let mut rdfa = page("https://example.com/rdfa");
    rdfa.sd_rdfa = true;
    rdfa.structured_data_types = vec!["Person".into()];

    // Declares AMP by path and is not indexable.
    let mut amp = page("http://example.com/amp/x");
    amp.indexability = Indexability::NonIndexable;

    let mut crawl = Crawl {
        pages: vec![jsonld, micro, rdfa, amp],
        ..Crawl::default()
    };
    let cfg = sfcore::config::SpiderConfig::default();
    sfcore::issues::analyze(&mut crawl, &cfg);

    let selected = |key: &str| {
        let tab = sfcore::spec::filter(key)
            .map(|f| f.tab.clone())
            .expect("filter");
        let mut names: Vec<String> = sfcore::exports::rows_for_filter(&crawl, &tab, Some(key))
            .iter()
            .map(|p| p.address.rsplit('/').next().unwrap_or("").to_string())
            .collect();
        names.sort();
        names
    };
    let expect = |key: &str, want: &[&str]| {
        let mut want: Vec<String> = want.iter().map(|s| (*s).to_string()).collect();
        want.sort();
        assert_eq!(selected(key), want, "{key}");
    };

    expect(
        "STRUCTURED_DATA_CONTAINS_STRUCTURED_DATA",
        &["jsonld", "micro", "rdfa"],
    );
    expect("STRUCTURED_DATA_JSONLD_URLS", &["jsonld"]);
    expect("STRUCTURED_DATA_MICRODATA_URLS", &["micro"]);
    expect("STRUCTURED_DATA_RDFA_URLS", &["rdfa"]);
    expect("STRUCTURED_DATA_GOOGLE_FEATURE_DETECTED", &["jsonld"]);

    // All three https pages; the AMP one is http.
    expect("SECURITY_HTTPS", &["jsonld", "micro", "rdfa"]);
    expect("AMP_NON_INDEXABLE", &["x"]);
    expect("SITEMAPS_URLS_IN_SITEMAP", &["micro"]);
}

/// The Custom Extraction and Custom Search tabs list one filter per configured slot, so a page a
/// slot produced a value for must carry that slot's key.
///
/// Nothing produced `CUSTOM_EXTRACTOR_N` or `CUSTOM_FILTER_N`, so every per-slot export came back
/// empty while `All` listed the pages.
#[test]
fn the_custom_slot_filters_select_the_pages_their_slot_matched() {
    use sfcore::config::{CustomExtraction, CustomSearch};
    use sfcore::model::{ContentKind, Crawl, Indexability, Page};

    let cfg = sfcore::config::SpiderConfig {
        custom_extraction: vec![
            CustomExtraction {
                name: "Price".into(),
                expression: ".price".into(),
                ..Default::default()
            },
            CustomExtraction {
                name: String::new(),
                expression: ".sku".into(),
                ..Default::default()
            },
        ],
        custom_search: vec![
            CustomSearch {
                name: "mentions-sale".into(),
                query: "sale".into(),
                ..Default::default()
            },
            CustomSearch {
                name: String::new(),
                query: "clearance".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let page = |address: &str| {
        let mut p = Page::new(address);
        p.kind = ContentKind::Html;
        p.is_internal = true;
        p.status_code = 200;
        p.indexability = Indexability::Indexable;
        p
    };

    // Matches the first extractor and the first search term only.
    let mut first = page("https://example.com/first");
    first.extraction.insert("Price".into(), "19.99".into());
    first.custom_search_counts.insert("mentions-sale".into(), 3);

    // Matches the second of each, named by the expression and the term.
    let mut second = page("https://example.com/second");
    second.extraction.insert(".sku".into(), "ABC-1".into());
    second.custom_search_counts.insert("clearance".into(), 1);

    // Matches nothing: an extractor that produced an empty value and a zero-hit search.
    let mut empty = page("https://example.com/empty");
    empty.extraction.insert("Price".into(), String::new());
    empty.custom_search_counts.insert("mentions-sale".into(), 0);

    let mut crawl = Crawl {
        pages: vec![first, second, empty],
        ..Crawl::default()
    };
    sfcore::issues::analyze(&mut crawl, &cfg);

    let selected = |key: &str| {
        let tab = sfcore::spec::filter(key)
            .map(|f| f.tab.clone())
            .expect("filter");
        let mut names: Vec<String> = sfcore::exports::rows_for_filter(&crawl, &tab, Some(key))
            .iter()
            .map(|p| p.address.rsplit('/').next().unwrap_or("").to_string())
            .collect();
        names.sort();
        names
    };
    let expect = |key: &str, want: &[&str]| {
        let mut want: Vec<String> = want.iter().map(|s| (*s).to_string()).collect();
        want.sort();
        assert_eq!(selected(key), want, "{key}");
    };

    expect("CUSTOM_EXTRACTOR_1", &["first"]);
    expect("CUSTOM_EXTRACTOR_2", &["second"]);
    expect("CUSTOM_FILTER_1", &["first"]);
    expect("CUSTOM_FILTER_2", &["second"]);
}

/// The Sitemaps tab mixes two kinds of row: sitemap files and the URLs inside them.
///
/// Routing by the filter's `stat` got both directions wrong. `URLS_IN_SITEMAP` is a `STAT`
/// filter, so it listed the sitemap file instead of the URLs it contains, while
/// `OVER_50K_URLS` and `OVER_50_MB` are issue filters whose subject is the file, so they were
/// routed to pages and could never select anything. This test goes through `tab_rows`, the path
/// an export actually takes, rather than calling `rows_for_filter` directly.
#[test]
fn the_sitemaps_tab_routes_each_filter_to_its_own_kind_of_row() {
    use sfcore::model::{ContentKind, Crawl, Indexability, Page, SitemapRow};

    let page = |address: &str, in_sitemap: bool| {
        let mut p = Page::new(address);
        p.kind = ContentKind::Html;
        p.is_internal = true;
        p.status_code = 200;
        p.indexability = Indexability::Indexable;
        p.in_sitemap = in_sitemap;
        p.sitemap_count = u32::from(in_sitemap);
        p
    };
    let mut crawl = Crawl {
        pages: vec![
            page("https://example.com/in", true),
            page("https://example.com/linked", false),
        ],
        ..Crawl::default()
    };
    crawl.sitemaps = vec![
        SitemapRow {
            url: "https://example.com/small.xml".into(),
            status_code: 200,
            urls_count: 2,
            ..SitemapRow::default()
        },
        SitemapRow {
            url: "https://example.com/big.xml".into(),
            status_code: 200,
            urls_count: 60_000,
            over_url_limit: true,
            over_size_limit: true,
            ..SitemapRow::default()
        },
    ];
    let cfg = sfcore::config::SpiderConfig::default();
    sfcore::issues::analyze(&mut crawl, &cfg);

    let addresses = |filter: &str| {
        let (_stem, _columns, rows) =
            sfcore::exports::tab_rows(&crawl, &cfg, "Sitemaps", filter).expect("sitemaps tab");
        let mut out: Vec<String> = rows
            .into_iter()
            .map(|r| r[0].rsplit('/').next().unwrap_or("").to_string())
            .collect();
        out.sort();
        out
    };

    // The URL filters list URLs, not the file they came from.
    assert_eq!(
        addresses("SITEMAPS_URLS_IN_SITEMAP"),
        vec!["in".to_string()],
        "URLs in Sitemap must list the URLs"
    );
    assert_eq!(
        addresses("SITEMAPS_NOT_IN_SITEMAP"),
        vec!["linked".to_string()],
        "URLs not in Sitemap must list the missing URL"
    );

    // The file filters list files, and the limit filters apply their own predicate.
    assert_eq!(
        addresses("SITEMAPS_ALL"),
        vec!["big.xml".to_string(), "small.xml".to_string()],
        "All lists every sitemap file"
    );
    assert_eq!(
        addresses("SITEMAPS_OVER_50K_URLS"),
        vec!["big.xml".to_string()],
        "only the file over the URL limit"
    );
    assert_eq!(
        addresses("SITEMAPS_OVER_50_MB"),
        vec!["big.xml".to_string()],
        "only the file over the size limit"
    );

    // The CSV path and the MCP/sheets path used to build sitemap rows separately, and the one
    // behind MCP filled five columns against the other's ten. They share a builder now, and this
    // pins the columns it must fill.
    let (_, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "Sitemaps", "All").expect("sitemaps tab");
    let at = |name: &str| columns.iter().position(|c| c == name).expect(name);
    let small = rows
        .iter()
        .find(|r| r[at("Address")].ends_with("small.xml"))
        .expect("the small sitemap");
    for column in ["Content Type", "Status Code", "Status", "Indexability"] {
        assert!(
            !small[at(column)].is_empty(),
            "{column} is empty in a sitemap file row: {small:?}"
        );
    }
    assert_eq!(small[at("Status Code")], "200");
}
