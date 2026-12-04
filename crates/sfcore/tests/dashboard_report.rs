//! The single-file visual report, checked for the faults a browser found.
//!
//! Opening the generated `report.html` and clicking through it exposed three things a
//! structural test would have missed: the URL explorer defaulted to a tab filter and showed
//! "0 URLs" on a seven-URL crawl, the indexability chart disagreed with the KPI beside it, and
//! the script threw `ReferenceError` twice before the layout graph finished. Each is now pinned
//! here so a regression fails the build rather than a reader's eyes.

use sfcore::config::SpiderConfig;
use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};

fn page(address: &str, kind: ContentKind, indexability: Indexability) -> Page {
    Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind,
        discovery: Discovery::Link,
        is_internal: true,
        indexability,
        titles: vec!["A page title that is long enough to be useful".into()],
        ..Page::default()
    }
}

fn sample() -> Crawl {
    let mut crawl = Crawl {
        pages: vec![
            page(
                "https://example.com/",
                ContentKind::Html,
                Indexability::Indexable,
            ),
            page(
                "https://example.com/b",
                ContentKind::Html,
                Indexability::Indexable,
            ),
            page(
                "https://example.com/s.css",
                ContentKind::Css,
                Indexability::Indexable,
            ),
            page(
                "https://example.com/p.png",
                ContentKind::Image,
                Indexability::Indexable,
            ),
            page(
                "https://example.com/gone",
                ContentKind::Html,
                Indexability::NonIndexable,
            ),
        ],
        ..Crawl::default()
    };
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    crawl.meta.indexable_urls = 4;
    crawl.meta.non_indexable_urls = 1;
    crawl
}

fn render() -> String {
    let crawl = sample();
    let cfg = SpiderConfig::default();
    let brief = sfcore::brief::build(&crawl, &cfg);
    sfcore::dashboard::render_html(&crawl, &cfg, &brief.markdown)
}

#[test]
fn the_url_explorer_opens_on_every_url() {
    // The first option of a <select> is the default selection, and the list started with the
    // spec's first tab (`javascript`), whose filter no page of a normal crawl carries. A fresh
    // report therefore read "0 URLs" with the table empty.
    let html = render();
    let select = html
        .split("<select id=\"urlTab\">")
        .nth(1)
        .expect("the urlTab select is present");
    let first_option = select
        .split("</option>")
        .next()
        .expect("at least one option");
    assert!(
        first_option.contains("value=\"\"") && first_option.contains("All URLs"),
        "the first option must be the unfiltered one, was: {first_option}"
    );
}

#[test]
fn the_indexability_chart_and_kpi_agree() {
    // Both are rendered from the same crawl: the KPI card from the meta counters, the chart
    // from `indexability_counts`. They disagreed by the number of resources.
    let crawl = sample();
    let cfg = SpiderConfig::default();
    let brief = sfcore::brief::build(&crawl, &cfg);
    let json = sfcore::dashboard::report_json(&crawl, &cfg, &brief.markdown);

    let chart_total: u64 = json["indexability"]
        .as_object()
        .expect("indexability object")
        .values()
        .map(|v| v.as_u64().unwrap_or(0))
        .sum();
    let kpi_total = json["meta"]["indexableUrls"].as_u64().unwrap_or(0)
        + json["meta"]["nonIndexableUrls"].as_u64().unwrap_or(0);

    assert_eq!(
        chart_total, kpi_total,
        "the chart shows {chart_total} slices-worth of URLs, the KPI {kpi_total}"
    );
    assert_eq!(
        chart_total,
        crawl.pages.iter().filter(|p| p.is_internal).count() as u64,
        "indexability covers every internal URL, resources included"
    );
}

#[test]
fn the_report_script_has_no_calls_to_undefined_helpers() {
    // The layout graph called `step()` and published `{tx, ty}` - both out of scope - so the
    // script threw before the graph was usable. Assert the shapes that caused it are gone, and
    // that the caption no longer promises interactions the canvas does not implement.
    let html = render();
    assert!(
        !html.contains("step();"),
        "the report still calls the undefined step()"
    );
    assert!(
        !html.contains("c._transform = {tx, ty};"),
        "the report still publishes tx/ty from outside their scope"
    );
    assert!(
        !html.contains("Drag to pan, scroll to zoom"),
        "the caption promises pan and zoom, which the canvas does not implement"
    );
    assert!(
        html.contains("Hover a node"),
        "the caption should describe what the graph actually does"
    );
    // The graph must publish its projection from inside the drawing function.
    assert!(
        html.contains("c._transform = { tx, ty };"),
        "the graph no longer publishes its projection, so hover would be dead"
    );
}

/// The report's URL explorer must list a tab's pages, not every page.
///
/// It used a hardcoded one-key-per-tab map, applied that one filter, and let any tab without an
/// entry (Sitemaps) fall through to every URL. Membership comes from the same rule the exports
/// use now.
#[test]
fn the_report_explorer_knows_which_tabs_each_page_belongs_to() {
    use sfcore::model::{ContentKind, Crawl, Indexability, Page};

    let page = |address: &str, kind: ContentKind, content_type: &str| Page {
        address: address.to_string(),
        content_type: Some(content_type.to_string()),
        status_code: 200,
        status: "OK".into(),
        kind,
        is_internal: true,
        indexability: Indexability::Indexable,
        titles: vec!["A title long enough to be analysed".into()],
        ..Page::default()
    };
    let mut crawl = Crawl {
        pages: vec![
            page("https://example.com/", ContentKind::Html, "text/html"),
            page("https://example.com/x.png", ContentKind::Image, "image/png"),
        ],
        ..Crawl::default()
    };
    crawl.meta.name = "fixture".into();
    let cfg = sfcore::config::SpiderConfig::default();
    sfcore::issues::analyze(&mut crawl, &cfg);

    let report = sfcore::dashboard::report_json(&crawl, &cfg, "");
    let pages = report["pages"].as_array().expect("pages");
    let tabs_of = |suffix: &str| -> Vec<String> {
        let p = pages
            .iter()
            .find(|p| p["u"].as_str().unwrap_or("").ends_with(suffix))
            .expect(suffix);
        p["tabs"]
            .as_array()
            .expect("tabs")
            .iter()
            .filter_map(|t| t.as_str().map(String::from))
            .collect()
    };

    let html = tabs_of("example.com/");
    assert!(
        html.contains(&"security".to_string()),
        "HTML page tabs: {html:?}"
    );
    assert!(
        html.contains(&"page_titles".to_string()),
        "HTML page tabs: {html:?}"
    );

    let image = tabs_of("x.png");
    assert!(
        image.contains(&"images".to_string()),
        "the image page must be in the Images tab: {image:?}"
    );
    assert!(
        !image.contains(&"security".to_string()),
        "the image page must not be in the Security tab: {image:?}"
    );
}
