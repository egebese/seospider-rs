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
