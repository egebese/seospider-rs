//! Tab exports, bulk exports, custom summaries and sitemap creation, in the Spider's
//! column vocabulary (CSV, XLSX, JSON, NDJSON, HTML).

use crate::config::SpiderConfig;
use crate::content;
use crate::model::{ContentKind, Crawl, ImageRow, Indexability, Page};
use crate::spec;
use crate::urls;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn tab_file_name(tab: &str) -> &'static str {
    match tab {
        "responsecode" => "response_codes",
        "page_titles" => "page_titles",
        "meta_description" => "meta_description",
        "link_metrics" => "link_metrics",
        "search_console" => "search_console",
        "custom_extraction" => "custom_extraction",
        "custom_search" => "custom_search",
        "custom_javascript" => "custom_javascript",
        "page_speed" => "page_speed",
        "structured_data" => "structured_data",
        "internal" => "internal",
        "external" => "external",
        "canonicals" => "canonicals",
        "directives" => "directives",
        "hreflang" => "hreflang",
        "images" => "images",
        "pagination" => "pagination",
        "security" => "security",
        "validation" => "validation",
        "content" => "content",
        "links" => "links",
        "social" => "social",
        "mobile" => "mobile",
        "url" => "url",
        "javascript" => "javascript",
        "amp" => "amp",
        "sitemaps" => "sitemaps",
        "analytics" => "analytics",
        "ai" => "ai",
        "accessibility" => "accessibility",
        "parity" => "change_detection",
        "h1" => "h1",
        "h2" => "h2",
        "meta_keywords" => "meta_keywords",
        "dashboard" => "dashboard",
        _ => "export",
    }
}

/// Resolve the tab title (`Internal`, `Response Codes`, ...) to the spec tab name.
pub fn tab_from_title(title: &str) -> Option<String> {
    let needle = title.trim().to_ascii_lowercase();
    if let Some(t) = spec::tabs().iter().find(|t| {
        t.title.eq_ignore_ascii_case(title.trim())
            || t.name.eq_ignore_ascii_case(&needle.replace(' ', "_"))
    }) {
        return Some(t.name.clone());
    }
    let alias = match needle.as_str() {
        "response codes" | "responsecode" | "response_codes" => "responsecode",
        "page titles" | "page_titles" => "page_titles",
        "meta description" | "meta descriptions" => "meta_description",
        "meta keywords" | "meta keyword" => "meta_keywords",
        "h1" => "h1",
        "h2" => "h2",
        "canonicals" | "canonical" => "canonicals",
        "directives" => "directives",
        "hreflang" => "hreflang",
        "images" => "images",
        "pagination" => "pagination",
        "security" => "security",
        "validation" => "validation",
        "content" => "content",
        "links" => "links",
        "social" => "social",
        "mobile" => "mobile",
        "structured data" => "structured_data",
        "url" => "url",
        "javascript" => "javascript",
        "amp" => "amp",
        "pagespeed" | "page speed" => "page_speed",
        "sitemaps" | "xml sitemaps" => "sitemaps",
        "change detection" | "parity" => "parity",
        "custom extraction" => "custom_extraction",
        "custom search" => "custom_search",
        "custom javascript" => "custom_javascript",
        "analytics" => "analytics",
        "search console" => "search_console",
        "ai" => "ai",
        "accessibility" => "accessibility",
        "link metrics" => "link_metrics",
        "dashboard" => "dashboard",
        "internal" => "internal",
        "external" => "external",
        _ => return None,
    };
    Some(alias.to_string())
}

/// The filter key for a tab + filter label (e.g. `Internal` + `All` -> `INTERNAL_ALL`).
pub fn find_filter_key(tab: &str, filter_label: &str) -> Option<String> {
    let t = spec::tab(tab)?;
    let needle = filter_label.trim().to_ascii_lowercase();
    let needle_us = needle.replace(' ', "_");
    // A caller names a filter one of two ways: by the enum key `sf spec filters` prints
    // (`TITLE_DUPLICATE`), or by what the tab itself lists - its label ("Duplicate") or the
    // slug from the label key ("duplicate"). The tab's own list holds slugs, so matching the
    // enum key against it directly never worked: exporting `page_titles:TITLE_DUPLICATE` was
    // refused even though the tab had just advertised that filter.
    if let Some(direct) = spec::FILTERS.iter().find(|fs| {
        fs.tab == tab
            && (fs.filter_key.eq_ignore_ascii_case(&needle)
                || fs.filter_key.eq_ignore_ascii_case(&needle_us))
    }) {
        return Some(direct.filter_key.clone());
    }
    // Otherwise the caller gave a label or slug; find the tab entry it denotes.
    let by_label = t
        .filters
        .iter()
        .find(|f| f.label.to_ascii_lowercase() == needle || f.key.eq_ignore_ascii_case(&needle));
    let f = match by_label {
        Some(f) => f,
        None => {
            // A label key's last segment is the slug the tab lists.
            let slug = spec::FILTERS
                .iter()
                .filter(|fs| fs.tab == tab)
                .find_map(|fs| {
                    let last = fs.label_key.rsplit('.').next()?;
                    (last.eq_ignore_ascii_case(&needle_us)
                        || last.eq_ignore_ascii_case(&needle)
                        || fs.label.eq_ignore_ascii_case(&needle))
                    .then(|| last.to_ascii_lowercase())
                })?;
            t.filters.iter().find(|f| f.key == slug)?
        }
    };
    // Map the slug back to the enum key. Several labels map to more than one filter key; the
    // one in this tab's own label namespace wins, then a key that is not a deprecated alias,
    // then the lowest enum index. Mobile's live key is itself `_DEPRECATED`, so the namespace
    // has to decide first.
    let slug = f.key.to_ascii_lowercase();
    spec::FILTERS
        .iter()
        .filter(|fs| {
            fs.tab == tab
                && (fs
                    .label_key
                    .to_ascii_lowercase()
                    .ends_with(&format!(".{slug}"))
                    || fs.filter_key.eq_ignore_ascii_case(&f.key))
        })
        .min_by_key(|fs| {
            let own_tab = fs
                .label_key
                .to_ascii_lowercase()
                .starts_with(&format!("tab.{tab}."));
            let deprecated = fs.filter_key.contains("DEPRECATED");
            (!own_tab, deprecated, fs.idx)
        })
        .map(|fs| fs.filter_key.clone())
        .or(Some(f.key.clone()))
}

/// Pages in a tab + filter.
pub fn rows_for<'a>(crawl: &'a Crawl, tab: &str, filter_key: Option<&str>) -> Vec<&'a Page> {
    crawl
        .pages
        .iter()
        .filter(|p| {
            // A tab only shows the population it accepts. Without this the Images tab exported
            // the page that carries the images - `images:Missing Alt Text` returned the HTML
            // document, with an Alt Text cell holding every alt on it joined by " | " - while
            // the image URL itself, which is the row the original lists, was never selected.
            if !tab_accepts(tab, p) {
                return false;
            }
            match filter_key {
                Some(k) => p.issues.iter().any(|i| i == k),
                None => true,
            }
        })
        .collect()
}

/// The pages a tab shows when the filter selects a *statistic* rather than an issue.
///
/// Most of the Spider's filters are per-page issue tags, but 810 of them are `STAT` filters:
/// `META_KEYWORDS_ALL`, `INTERNAL_HTML`, `AMP_NON_200_BY_STATUS`, and so on. They are counts
/// and slices of a tab, not tags a page carries, so `rows_for` finds no page for them and an
/// export of, say, `meta_keywords:All` produced an empty file.
///
/// A tab whose filter is a stat therefore gets its own page set: internal HTML pages for the
/// keyword tab, and so on. Where the Spider has a genuine per-page predicate the issue tag
/// already exists and takes precedence.
pub fn rows_for_filter<'a>(crawl: &'a Crawl, tab: &str, filter_key: Option<&str>) -> Vec<&'a Page> {
    let tagged = rows_for(crawl, tab, filter_key);
    if !tagged.is_empty() || filter_key.is_none() {
        return tagged;
    }
    // Only the `*_ALL` filters are the tab's whole population. Every other STAT filter names a
    // subset - `INTERNAL_PDF`, `INTERNAL_IMAGES`, `AMP_NON_200_BY_STATUS` - and returning the
    // whole tab for those is simply wrong: a PDF export listed every page on the site. A subset
    // filter with no matching page is an empty export, which is the truth.
    if !filter_key.is_some_and(is_tab_population_filter) {
        return tagged;
    }
    crawl.pages.iter().filter(|p| tab_accepts(tab, p)).collect()
}

/// Whether a filter selects the tab's whole population rather than a subset of it.
///
/// The Spider names those `TAB_ALL` (`INTERNAL_ALL`, `META_KEYWORDS_ALL`, `EXTERNAL_ALL`); the
/// `stat` column alone is not enough, because 774 of the 810 STAT filters name a subset.
pub fn is_tab_population_filter(filter_key: &str) -> bool {
    if !filter_key.ends_with("_ALL") {
        return false;
    }
    // `TITLE_ALL`, `H1_ALL` and friends are also whole-tab, and end in `_ALL` too.
    crate::spec::filter(filter_key)
        .map(|f| f.stat.eq_ignore_ascii_case("STAT") || f.kind.eq_ignore_ascii_case("NORMAL"))
        .unwrap_or(false)
}

/// Whether a page belongs in a tab at all, independent of any filter.
pub fn tab_accepts(tab: &str, page: &crate::model::Page) -> bool {
    use crate::model::ContentKind;
    match tab {
        "internal" => page.is_internal,
        "external" => !page.is_internal,
        "meta_keywords" | "meta_description" | "page_titles" | "h1" | "h2" | "content"
        | "canonicals" | "directives" | "hreflang" | "pagination" | "security" | "javascript"
        | "amp" | "structured_data" | "validation" => {
            page.is_internal && page.kind == ContentKind::Html
        }
        // An Image row is an image URL; its alt, size and title come from the document that
        // embedded it.
        "images" => page.kind == ContentKind::Image,
        "sitemaps" => true,
        _ => true,
    }
}

/// The tab's columns: the hand-written list below, then anything `spec/tabs.json` declares
/// that the list does not already have.
///
/// The declared list comes from the shipped tab classes, so a column the original registers
/// (Page Size on Validation, CO2 Usage on Internal, Language on Hreflang) is exported here
/// without waiting for someone to notice it was missing.
fn merge_spec_columns(tab: &str, columns: &mut Vec<String>) {
    let Some(spec) = crate::spec::tab(tab) else {
        return;
    };
    for column in &spec.columns {
        if !columns.iter().any(|c| c == column) {
            columns.push(column.clone());
        }
    }
}

pub fn columns_for_tab(tab: &str, cfg: &SpiderConfig) -> Vec<String> {
    let base = vec![
        "Address",
        "Content Type",
        "Status Code",
        "Status",
        "Indexability",
        "Indexability Status",
    ];
    let common_tail = vec![
        "Crawl Depth",
        "Folder Depth",
        "Unique Inlinks",
        "Unique Outlinks",
        "Link Score",
    ];
    let mut cols: Vec<String> = base.into_iter().map(String::from).collect();
    let mut push = |v: &[&str]| {
        for c in v {
            cols.push((*c).to_string());
        }
    };
    match tab {
        "page_titles" => push(&[
            "Title 1",
            "Title 1 Length",
            "Title 1 Pixel Width",
            "Title Occurrences",
        ]),
        "meta_description" => push(&[
            "Meta Description 1",
            "Meta Description 1 Length",
            "Meta Description 1 Pixel Width",
            "Meta Description Occurrences",
        ]),
        // The keyword tab registers the same shape as the description tab: the values, their
        // lengths and the occurrence count (`id1980069457`, "Meta Keywords %d").
        "meta_keywords" => push(&[
            "Meta Keywords 1",
            "Meta Keywords 2",
            "Meta Keyword Length",
            "Meta Keyword Occurrences",
        ]),
        "h1" => push(&["H1-1", "H1-2", "H1 Length", "H1 Occurrences"]),
        "h2" => push(&["H2-1", "H2-2", "H2 Length", "H2 Occurrences"]),
        "canonicals" => push(&[
            "Canonical Link Element 1",
            "Canonical Link Element 2",
            "Canonical HTTP Header",
            "Canonical Is Relative",
            "Canonical Count",
        ]),
        "directives" => push(&[
            "Meta Robots 1",
            "Meta Robots 2",
            "X-Robots-Tag 1",
            "X-Robots-Tag 2",
        ]),
        "hreflang" => push(&[
            "Hreflang",
            "Hreflang URL",
            "Hreflang Source",
            "Hreflang Count",
        ]),
        "images" => push(&[
            "Image Size",
            "Alt Text",
            "Image Title",
            "Width",
            "Height",
            "Inlinks",
        ]),
        "pagination" => push(&["Rel Next", "Rel Prev", "Pagination Count"]),
        "security" => push(&[
            "HTTP Version",
            "HSTS Header",
            "Content-Security-Policy Header",
            "X-Frame-Options Header",
            "X-Content-Type-Options Header",
            "Referrer-Policy Header",
        ]),
        // `uk.co.screamingfrog.seospider.q.a.id70930359` is the Validation tab, and the last
        // column it registers is the carbon rating (`n.b.id780357196`).
        "validation" => push(&[
            "Invalid Elements in Head",
            "Head Count",
            "Body Count",
            "Carbon Rating",
        ]),
        "content" => push(&[
            "Word Count",
            "Text Ratio",
            "Readability Score",
            "Sentence Count",
            "Average Words Per Sentence",
            "Hash",
            "No. Near Duplicates",
            "Closest Near Duplicate Match",
            "Lorem Ipsum Occurrences",
        ]),
        "links" => push(&[
            "Unique Inlinks",
            "Unique JS Inlinks",
            "Unique Outlinks",
            "Unique JS Outlinks",
            "External Outlinks",
            "Unique External Outlinks",
            "Link Score",
        ]),
        "social" => push(&[
            "OG URL",
            "OG Title",
            "OG Description",
            "OG Image",
            "X Card",
            "X Title",
            "X Description",
            "X Image",
        ]),
        "structured_data" => push(&[
            "Structured Data Total Types",
            "Structured Data Unique Types",
            "Structured Data Errors",
            "Structured Data Warnings",
            "Structured Data Rich Result Features",
        ]),
        "url" => push(&["URL Encoded Address", "URL Length", "Pretty URL"]),
        "javascript" => push(&[
            "JS Title",
            "JS H1",
            "JS Meta Description",
            "JS Canonical",
            "JS Word Count",
            "JS Error",
            "JS Warning",
            "JS Info",
        ]),
        "page_speed" => push(&[
            "PageSpeed Request Status",
            "Performance Score",
            "Accessibility Score",
            "LCP (ms)",
            "CLS",
            "Total Page Size",
            "Core Web Vitals Assessment",
        ]),
        "sitemaps" => push(&[
            "Sitemap URLs",
            "Sitemap Images",
            "Sitemap Size",
            "Sitemap Type",
        ]),
        "custom_extraction" => {
            for ce in &cfg.custom_extraction {
                cols.push(if ce.name.is_empty() {
                    ce.expression.clone()
                } else {
                    ce.name.clone()
                });
            }
        }
        "custom_search" => {
            for cs in &cfg.custom_search {
                cols.push(if cs.name.is_empty() {
                    cs.query.clone()
                } else {
                    cs.name.clone()
                });
            }
        }
        "custom_javascript" => {
            // Only EXTRACTION snippets give a page a column; an ACTION snippet acts on the page
            // and has none.
            for (i, cj) in cfg.custom_javascript.iter().enumerate() {
                if cj.kind != crate::config::SnippetType::Extraction {
                    continue;
                }
                cols.push(if cj.name.is_empty() {
                    format!("Custom JS {}", i + 1)
                } else {
                    cj.name.clone()
                });
            }
        }
        "ai" => push(&[
            "AI Prompt Request Status",
            "AI Response",
            "Semantic Similarity Score",
            "No. Semantically Similar",
            "Semantic Relevance Score",
        ]),
        "accessibility" => push(&["All Violations", "Violations"]),
        "parity" => push(&["Parity Change", "Parity Change %"]),
        "link_metrics" => push(&[
            "Ahrefs Request Status",
            "Majestic Request Status",
            "Moz Request Status",
        ]),
        "analytics" => push(&["GSC Clicks", "GSC Impressions", "GSC CTR", "GSC Position"]),
        "search_console" => push(&["GSC Clicks", "GSC Impressions", "GSC CTR", "GSC Position"]),
        "amp" => push(&["amphtml Link Element", "AMP Canonical", "AMP Indexability"]),
        _ => {
            push(&[
                "Title 1",
                "Title 1 Length",
                "Title 1 Pixel Width",
                "Meta Description 1",
                "Meta Description 1 Length",
                "Meta Description 1 Pixel Width",
                "H1-1",
                "H1-2",
                "H2-1",
                "H2-2",
                "Meta Keywords 1",
                "Canonical Link Element 1",
                "Canonical Link Element 2",
                "Canonical HTTP Header",
                "Size (Bytes)",
                "Transferred (Bytes)",
                "Word Count",
                "Text Ratio",
                "Hash",
                "Response Time",
                "Last Modified",
                "Redirect URL",
                "Redirect Type",
                "Cookies",
                "HTTP Headers",
                "Follow",
            ]);
        }
    }
    if !matches!(tab, "links" | "page_speed" | "sitemaps") {
        for c in &common_tail {
            if !cols.iter().any(|x| x == c) {
                cols.push((*c).to_string());
            }
        }
    }
    merge_spec_columns(tab, &mut cols);
    cols
}

pub fn cell(page: &Page, column: &str) -> String {
    cell_for_row(page, column, None)
}

/// As `cell`, for a row that represents one embedded image rather than the page.
pub fn cell_for_row(page: &Page, column: &str, row_image: Option<&ImageRow>) -> String {
    let c = column.trim();
    match c {
        "Address" => page.address.clone(),
        "URL Encoded Address" => urls::encode_full(&page.address),
        "Content Type" => page.content_type.clone().unwrap_or_default(),
        "Status Code" => {
            if page.status_code == 0 {
                String::new()
            } else {
                page.status_code.to_string()
            }
        }
        "Status" => page.status.clone(),
        "Indexability" => page.indexability.label().to_string(),
        "Indexability Status" => page.indexability_status.clone().unwrap_or_default(),
        "Follow" => bool_label(page.follow),
        "Crawl Depth" => page.crawl_depth.to_string(),
        "Folder Depth" => page.folder_depth.to_string(),
        "Link Score" => format!("{:.2}", page.link_score),
        "Unique Inlinks" | "Inlinks" => page.unique_inlinks.to_string(),
        "Unique JS Inlinks" => page.unique_js_inlinks.to_string(),
        "Unique Outlinks" | "Outlinks" => page.unique_outlinks.to_string(),
        "Unique JS Outlinks" => page.unique_js_outlinks.to_string(),
        "External Outlinks" => page.external_outlinks.to_string(),
        "Unique External Outlinks" => page.unique_external_outlinks.to_string(),
        "Unique External JS Outlinks" => page.unique_external_js_outlinks.to_string(),
        "Unique Inlinks % of Total" => format!("{:.2}", page.inlink_pct),
        "Title 1" => page.titles.first().cloned().unwrap_or_default(),
        "Title 2" => page.titles.get(1).cloned().unwrap_or_default(),
        "Title Occurrences" => page.title_occurrences.to_string(),
        "Meta Description Occurrences" => page.description_occurrences.to_string(),
        // `Meta Keyword Occurrences` already had a resolver further down (empty -> "0",
        // present -> "1"); adding a second arm made the first unreachable.
        "Meta Keyword Length" => page
            .meta_keywords
            .first()
            .map(|k| k.chars().count().to_string())
            .unwrap_or_default(),
        "H1 Occurrences" => page.h1_occurrences.to_string(),
        "H2 Occurrences" => page.h2_occurrences.to_string(),
        "Title 1 Length" | "Title Length" => page
            .titles
            .first()
            .map(|t| t.chars().count().to_string())
            .unwrap_or_default(),
        "Title 1 Pixel Width" => page.title_width.map(|w| w.to_string()).unwrap_or_default(),
        "Meta Description 1" => page.meta_descriptions.first().cloned().unwrap_or_default(),
        "Meta Description 1 Length" => page
            .meta_descriptions
            .first()
            .map(|d| d.chars().count().to_string())
            .unwrap_or_default(),
        "Meta Description 1 Pixel Width" => page
            .meta_description_width
            .map(|w| w.to_string())
            .unwrap_or_default(),
        "H1-1" | "H1 1" => page.h1.first().cloned().unwrap_or_default(),
        "H1-2" | "H1 2" => page.h1.get(1).cloned().unwrap_or_default(),
        "H2-1" | "H2 1" => page.h2.first().cloned().unwrap_or_default(),
        "H2-2" | "H2 2" => page.h2.get(1).cloned().unwrap_or_default(),
        "H1 Length" => page
            .h1
            .first()
            .map(|h| h.chars().count().to_string())
            .unwrap_or_default(),
        "H2 Length" => page
            .h2
            .first()
            .map(|h| h.chars().count().to_string())
            .unwrap_or_default(),
        "Meta Keywords 1" => page.meta_keywords.first().cloned().unwrap_or_default(),
        "Meta Keywords 2" => page.meta_keywords.get(1).cloned().unwrap_or_default(),
        "Meta Robots 1" => page.meta_robots.first().cloned().unwrap_or_default(),
        "Meta Robots 2" => page.meta_robots.get(1).cloned().unwrap_or_default(),
        "X-Robots-Tag 1" => page.x_robots.first().cloned().unwrap_or_default(),
        "X-Robots-Tag 2" => page.x_robots.get(1).cloned().unwrap_or_default(),
        "Canonical Link Element 1" => page.canonical_html.first().cloned().unwrap_or_default(),
        "Canonical Link Element 2" => page.canonical_html.get(1).cloned().unwrap_or_default(),
        "Canonical HTTP Header" => page.canonical_http.first().cloned().unwrap_or_default(),
        "Canonical Is Relative" => bool_label(page.canonical_is_relative),
        "Canonical Count" => (page.canonical_html.len() + page.canonical_http.len()).to_string(),
        "Hreflang" => page
            .hreflang
            .first()
            .map(|h| h.lang.clone())
            .unwrap_or_default(),
        "Hreflang URL" => page
            .hreflang
            .first()
            .map(|h| h.url.clone())
            .unwrap_or_default(),
        "Hreflang Source" => page
            .hreflang
            .first()
            .map(|h| h.source.clone())
            .unwrap_or_default(),
        "Hreflang Count" => page.hreflang.len().to_string(),
        "amphtml Link Element" => page.amphtml.first().cloned().unwrap_or_default(),
        "Rel Next" => page.rel_next.first().cloned().unwrap_or_default(),
        "Rel Prev" => page.rel_prev.first().cloned().unwrap_or_default(),
        "Pagination Count" => (page.rel_next.len() + page.rel_prev.len()).to_string(),
        "Size (Bytes)" => page.size_bytes.map(|s| s.to_string()).unwrap_or_default(),
        "Transferred (Bytes)" | "Page Transfer Size" | "Total Page Transfer Size" => page
            .transferred_bytes
            .map(|s| s.to_string())
            .unwrap_or_default(),
        "Page Size" | "Image Size" => page.size_bytes.map(|s| s.to_string()).unwrap_or_default(),
        "Word Count" => page.word_count.map(|w| w.to_string()).unwrap_or_default(),
        "Text Ratio" => page
            .text_ratio
            .map(|r| format!("{r:.2}"))
            .unwrap_or_default(),
        // `Readability` is the band label, not the score: the score has its own column
        // (`Flesch Reading Ease Score` on the original's grid).
        "Readability" => page
            .readability
            .map(|r| crate::content::readability_band(r).to_string())
            .unwrap_or_default(),
        "Readability Score" => page
            .readability
            .map(|r| format!("{r:.1}"))
            .unwrap_or_default(),
        "Sentence Count" => page.sentences.map(|s| s.to_string()).unwrap_or_default(),
        "Average Words Per Sentence" => page
            .words_per_sentence
            .map(|s| format!("{s:.2}"))
            .unwrap_or_default(),
        "Hash" => page.hash.clone().unwrap_or_default(),
        "No. Near Duplicates" => page.near_duplicates_count.to_string(),
        "Closest Near Duplicate Match" => page.closest_near_duplicate.clone().unwrap_or_default(),
        "Similarity Match %" => page
            .near_duplicate_similarity
            .map(|s| s.to_string())
            .unwrap_or_default(),
        "Lorem Ipsum Occurrences" => page.lorem_ipsum_count.to_string(),
        "Spelling Errors" => match (&page.language_check_error, page.spelling_errors) {
            (Some(_), _) => "Error".to_string(),
            (None, Some(n)) => n.to_string(),
            (None, None) => String::new(),
        },
        "Grammar Errors" => match (&page.language_check_error, page.grammar_errors) {
            (Some(_), _) => "Error".to_string(),
            (None, Some(n)) => n.to_string(),
            (None, None) => String::new(),
        },
        "Total Language Errors" => match (&page.language_check_error, page.total_language_errors) {
            (Some(_), _) => "Error".to_string(),
            (None, Some(n)) => n.to_string(),
            (None, None) => String::new(),
        },
        "Language" => page.language.clone().unwrap_or_default(),
        "Response Time" => page
            .response_time_ms
            .map(|t| t.to_string())
            .unwrap_or_default(),
        "Last Modified" => page.last_modified.clone().unwrap_or_default(),
        "Redirect URL" => page.redirect_url.clone().unwrap_or_default(),
        "Redirect Type" => page.redirect_type.clone().unwrap_or_default(),
        "HTTP Version" => page.http_version.clone().unwrap_or_default(),
        "Cookies" => page.cookies.join(" | "),
        "HTTP Headers" => page
            .http_headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(" | "),
        "HSTS Header" => page
            .http_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("strict-transport-security"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        "Content-Security-Policy Header" => page
            .http_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-security-policy"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        "X-Frame-Options Header" => page
            .http_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("x-frame-options"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        "X-Content-Type-Options Header" => page
            .http_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("x-content-type-options"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        "Referrer-Policy Header" => page
            .http_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("referrer-policy"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        "Invalid Elements in Head" => page.invalid_head_elements.join(", "),
        "Head Count" => {
            if page.missing_head {
                "0".into()
            } else if page.multiple_heads {
                "2+".into()
            } else {
                "1".into()
            }
        }
        "Body Count" => {
            if page.missing_body {
                "0".into()
            } else if page.multiple_bodies {
                "2+".into()
            } else {
                "1".into()
            }
        }
        "OG URL" => page.social.og_url.join(" | "),
        "OG Title" => page.social.og_title.join(" | "),
        "OG Description" => page.social.og_description.join(" | "),
        "OG Image" => page.social.og_image.join(" | "),
        "X Card" | "X Title" => page.social.twitter_card.join(" | "),
        "X Description" => page.social.twitter_description.join(" | "),
        "X Image" => page.social.twitter_image.join(" | "),
        "Structured Data Total Types" => page.structured_data_types.len().to_string(),
        "Structured Data Unique Types" => page.structured_data_types.len().to_string(),
        "Structured Data Errors" => page.sd_parse_errors.to_string(),
        "Structured Data Warnings" => "0".into(),
        "Structured Data Rich Result Features" => page.sd_google_features.join(", "),
        "Structured Data Rich Result Errors" => "0".into(),
        "Structured Data Rich Result Warnings" => "0".into(),
        "URL Length" => page.address.chars().count().to_string(),
        "Pretty URL" => bool_label(urls::is_pretty(&page.address)),
        "Ugly URL" => bool_label(!urls::is_pretty(&page.address)),
        // An Images-tab row is one image, so its alt and dimensions are that image's. On any
        // other tab these cells describe the page and join every image's values.
        "Alt Text" => match row_image {
            Some(img) => img.alt.clone().unwrap_or_default(),
            None => page
                .images
                .iter()
                .filter_map(|i| i.alt.clone())
                .collect::<Vec<_>>()
                .join(" | "),
        },
        "Image Title" => match row_image {
            Some(img) => img.title.clone().unwrap_or_default(),
            None => page
                .images
                .iter()
                .filter_map(|i| i.title.clone())
                .collect::<Vec<_>>()
                .join(" | "),
        },
        "Width" => match row_image {
            Some(img) => img.width.map(|w| w.to_string()).unwrap_or_default(),
            None => page
                .images
                .first()
                .and_then(|i| i.width)
                .map(|w| w.to_string())
                .unwrap_or_default(),
        },
        "Height" => match row_image {
            Some(img) => img.height.map(|h| h.to_string()).unwrap_or_default(),
            None => page
                .images
                .first()
                .and_then(|i| i.height)
                .map(|h| h.to_string())
                .unwrap_or_default(),
        },
        "Display Dimensions (WxH)" => page
            .images
            .first()
            .map(|i| format!("{:?}x{:?}", i.display_width, i.display_height))
            .unwrap_or_default(),
        "Real Dimensions (WxH)" => page
            .images
            .first()
            .map(|i| format!("{:?}x{:?}", i.natural_width, i.natural_height))
            .unwrap_or_default(),
        "JS Title" => page
            .js
            .as_ref()
            .and_then(|j| j.title.clone())
            .unwrap_or_default(),
        "JS H1" => page
            .js
            .as_ref()
            .map(|j| j.h1.join(" | "))
            .unwrap_or_default(),
        "JS Meta Description" => page
            .js
            .as_ref()
            .and_then(|j| j.meta_description.clone())
            .unwrap_or_default(),
        "JS Canonical" => page
            .js
            .as_ref()
            .and_then(|j| j.canonical.clone())
            .unwrap_or_default(),
        "JS Word Count" => page
            .js
            .as_ref()
            .and_then(|j| j.word_count)
            .map(|w| w.to_string())
            .unwrap_or_default(),
        "JS Error" => page
            .js
            .as_ref()
            .map(|j| j.errors.join(" | "))
            .unwrap_or_default(),
        "JS Warning" => page
            .js
            .as_ref()
            .map(|j| j.warnings.join(" | "))
            .unwrap_or_default(),
        "JS Info" => page
            .js
            .as_ref()
            .map(|j| j.info.join(" | "))
            .unwrap_or_default(),
        "JS Debug" => page
            .js
            .as_ref()
            .map(|j| j.debug.join(" | "))
            .unwrap_or_default(),
        "JS Issue" => page
            .js
            .as_ref()
            .map(|j| j.errors.join(" | "))
            .unwrap_or_default(),
        "PageSpeed Request Status" | "PSI Request Status" => page
            .psi
            .as_ref()
            .map(|p| p.request_status.clone())
            .unwrap_or_default(),
        "Performance Score" | "PageSpeed Performance Score" => page
            .psi
            .as_ref()
            .and_then(|p| p.performance_score)
            .map(|s| format!("{s:.0}"))
            .unwrap_or_default(),
        "Accessibility Score" => page
            .psi
            .as_ref()
            .and_then(|p| p.accessibility_score)
            .map(|s| format!("{s:.0}"))
            .unwrap_or_default(),
        "LCP (ms)" => page
            .psi
            .as_ref()
            .and_then(|p| p.lcp_ms)
            .map(|s| format!("{s:.0}"))
            .unwrap_or_default(),
        "CLS" => page
            .psi
            .as_ref()
            .and_then(|p| p.cls)
            .map(|s| format!("{s:.3}"))
            .unwrap_or_default(),
        "Total Page Size" => page
            .psi
            .as_ref()
            .and_then(|p| p.total_byte_weight)
            .map(|s| s.to_string())
            .unwrap_or_default(),
        "Core Web Vitals Assessment" => page
            .psi
            .as_ref()
            .map(|p| p.cwv_assessment.clone())
            .unwrap_or_default(),
        "Sitemap URLs" => page.sitemap_count.to_string(),
        "Sitemap Images" => page.images_count.to_string(),
        "Sitemap Size" => page.size_bytes.map(|s| s.to_string()).unwrap_or_default(),
        "Sitemap Type" => if page.sitemap_count > 0 { "XML" } else { "" }.to_string(),
        "AI Prompt Request Status" => page
            .ai
            .as_ref()
            .map(|a| a.request_status.clone())
            .unwrap_or_default(),
        "AI Response" => page
            .ai
            .as_ref()
            .and_then(|a| a.response.clone())
            .unwrap_or_default(),
        "Semantic Similarity Score" => page
            .ai
            .as_ref()
            .and_then(|a| a.semantic_similarity)
            .map(|s| format!("{s:.3}"))
            .unwrap_or_default(),
        "No. Semantically Similar" => page
            .ai
            .as_ref()
            .map(|a| a.semantically_similar_count.to_string())
            .unwrap_or_default(),
        "Semantic Relevance Score" => page
            .ai
            .as_ref()
            .and_then(|a| a.relevance_score)
            .map(|s| format!("{s:.3}"))
            .unwrap_or_default(),
        "All Violations" => page
            .issues
            .iter()
            .filter(|i| i.starts_with("ACCESSIBILITY_RULE_"))
            .count()
            .to_string(),
        "Violations" => page
            .issues
            .iter()
            .filter(|i| i.starts_with("ACCESSIBILITY_RULE_"))
            .cloned()
            .collect::<Vec<_>>()
            .join(" | "),
        "Parity Change" => "".into(),
        "Parity Change %" => "".into(),
        "Ahrefs Request Status" | "Majestic Request Status" | "Moz Request Status" => String::new(),
        "GSC Clicks" | "GSC Impressions" | "GSC CTR" | "GSC Position" => String::new(),
        "CO2 Usage" => page
            .carbon_grams
            .map(|g| format!("{g:.3} g"))
            .unwrap_or_default(),
        "Carbon Rating" => page.carbon_rating.clone().unwrap_or_default(),
        "Closest Semantically Similar Address" => page
            .ai
            .as_ref()
            .and_then(|a| a.closest_similar.clone())
            .unwrap_or_default(),
        "Crawl Timestamp" => page.crawl_timestamp.clone(),
        "Custom Search Occurrences" => page.custom_search_counts.values().sum::<u32>().to_string(),
        "Display URL Length" => page.address.chars().count().to_string(),
        "HTML Canonical" | "HTTP Canonical" => page
            .canonical_http
            .first()
            .cloned()
            .or_else(|| page.canonical_html.first().cloned())
            .unwrap_or_default(),
        "HTML Title" => page.title().unwrap_or("").to_string(),
        "HTML H1" => page.h1.first().cloned().unwrap_or_default(),
        "HTML Meta Description" => page.meta_descriptions.first().cloned().unwrap_or_default(),
        "HTML Word Count" => page.word_count.map(|w| w.to_string()).unwrap_or_default(),
        "Hreflang Occurrences" => page.hreflang.len().to_string(),
        "IMG Inlinks" => page.images_count.to_string(),
        "Image Dimensions" => match (page.image_width, page.image_height) {
            (Some(w), Some(h)) => format!("{w} x {h}"),
            _ => String::new(),
        },
        "Matched Robots.txt Line" => page.matched_robots_line.clone().unwrap_or_default(),
        "Meta Keyword Occurrences" => {
            if page.meta_keywords.is_empty() {
                "0".to_string()
            } else {
                "1".to_string()
            }
        }
        "Mobile Alternate Link" => page.mobile_alternate.first().cloned().unwrap_or_default(),
        "Mode Specific Canonical Occurrences" => "1".into(),
        "PDF Author" => page
            .pdf
            .as_ref()
            .and_then(|p| p.author.clone())
            .unwrap_or_default(),
        "PDF Created" => page
            .pdf
            .as_ref()
            .and_then(|p| p.created.clone())
            .unwrap_or_default(),
        "PDF Modified" => page
            .pdf
            .as_ref()
            .and_then(|p| p.modified.clone())
            .unwrap_or_default(),
        "PDF Page Count" => page
            .pdf
            .as_ref()
            .and_then(|p| p.page_count)
            .map(|c| c.to_string())
            .unwrap_or_default(),
        "PDF Subject" => page
            .pdf
            .as_ref()
            .and_then(|p| p.subject.clone())
            .unwrap_or_default(),
        "Robots Directives Occurrences" => {
            (page.meta_robots.len() + page.x_robots.len()).to_string()
        }
        "Word Count Change" | "Word Count Change Percentage" => String::new(),
        "Similarity Match Change %" => String::new(),

        "Occurrences" => page
            .title_occurrences
            .max(page.description_occurrences)
            .max(page.h1_occurrences)
            .max(page.h2_occurrences)
            .to_string(),
        "Segments" => page.segments.join(", "),
        other => {
            // custom extraction / custom search / custom JS columns
            if let Some(v) = page.extraction.get(other) {
                return v.clone();
            }
            if let Some(v) = page.custom_search_counts.get(other) {
                return v.to_string();
            }
            if let Some(v) = page.custom_js.get(other) {
                return v.clone();
            }
            String::new()
        }
    }
}

fn bool_label(v: bool) -> String {
    if v {
        "True".into()
    } else {
        "False".into()
    }
}

/// Write a legacy BIFF8 `.xls` workbook, enforcing the format's own limits.
///
/// Public so the limits can be tested directly: asserting them through `export_tab` means
/// constructing a whole crawl and a tab, and the branch then has enough moving parts that a test
/// can pass for the wrong reason.
pub fn write_xls(path: &Path, columns: &[String], rows: &[Vec<String>]) -> Result<(), String> {
    if columns.len() > XLS_MAX_COLUMNS {
        return Err(format!(
            "xls supports at most {XLS_MAX_COLUMNS} columns, this export has {}; use xlsx or csv",
            columns.len()
        ));
    }
    if rows.len() + 1 > XLS_MAX_ROWS {
        return Err(format!(
            "xls supports at most {XLS_MAX_ROWS} rows, this export has {}; use xlsx or csv",
            rows.len() + 1
        ));
    }
    use easyexcel_model::model::{CellValue, TabularCell, TabularDocument, TabularTable};
    let mut table = TabularTable::new("Export");
    table.push_row(
        columns
            .iter()
            .map(|c| TabularCell::header(CellValue::Text(c.clone())))
            .collect(),
    );
    for row in rows {
        table.push_row(
            row.iter()
                .map(|v| TabularCell::new(CellValue::Text(v.clone())))
                .collect(),
        );
    }
    let document = TabularDocument::from_tables(vec![table]);
    let workbook = document.to_workbook();
    easyexcel_xls::write_path(&workbook, path).map_err(|e| e.to_string())
}

/// BIFF8 (`.xls`) limits: 256 columns and 65,536 rows, which the Spider enforces the same way.
pub const XLS_MAX_COLUMNS: usize = 256;
pub const XLS_MAX_ROWS: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutFormat {
    Csv,
    /// Legacy BIFF8 `.xls`, which the Spider still offers as its own format (`*.xls`,
    /// "old Excel workbook"). It is not an alias for `xlsx`: it is a different container with
    /// 256-column and 65,536-row limits.
    Xls,
    Xlsx,
    Json,
    Ndjson,
    Html,
    Gsheet,
}

impl OutFormat {
    pub fn parse(s: &str) -> Option<OutFormat> {
        Some(match s.to_ascii_lowercase().as_str() {
            "csv" => OutFormat::Csv,
            "xls" => OutFormat::Xls,
            "xlsx" | "excel" => OutFormat::Xlsx,
            "json" => OutFormat::Json,
            "ndjson" | "jsonl" => OutFormat::Ndjson,
            "html" => OutFormat::Html,
            "gsheet" | "google-sheet" | "google_sheet" => OutFormat::Gsheet,
            _ => return None,
        })
    }

    pub fn extension(&self) -> &'static str {
        match self {
            OutFormat::Csv => "csv",
            OutFormat::Xls => "xls",
            OutFormat::Xlsx => "xlsx",
            OutFormat::Json => "json",
            OutFormat::Ndjson => "ndjson",
            OutFormat::Html => "html",
            OutFormat::Gsheet => "csv",
        }
    }
}

pub fn filename(cfg: &SpiderConfig, crawl: &Crawl, stem: &str, ext: &str) -> String {
    let pattern = cfg.filename_pattern.trim();
    let domain = crawl
        .meta
        .start_urls
        .first()
        .map(|u| urls::host_of(u))
        .unwrap_or_else(|| "crawl".into());
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let datetime = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let name = if pattern.is_empty() {
        format!("{stem}.{ext}")
    } else {
        pattern
            .replace("{date}", &date)
            .replace("{datetime}", &datetime)
            .replace("{domain}", &domain)
            .replace("{crawlname}", &crawl.meta.name)
            .replace("{project}", &crawl.meta.project)
            .replace("{report}", stem)
    };
    let name = if pattern.is_empty() {
        name
    } else if !name.contains('.') {
        format!("{name}.{ext}")
    } else {
        name
    };
    // strip path separators from the generated name
    name.replace(['/', '\\'], "_")
}

pub fn write_rows(
    path: &Path,
    columns: &[String],
    rows: &[Vec<String>],
    format: OutFormat,
) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    match format {
        OutFormat::Csv => {
            let mut wtr = csv::Writer::from_path(path).map_err(|e| e.to_string())?;
            wtr.write_record(columns).map_err(|e| e.to_string())?;
            for row in rows {
                wtr.write_record(row).map_err(|e| e.to_string())?;
            }
            wtr.flush().map_err(|e| e.to_string())?;
        }
        OutFormat::Xls => write_xls(path, columns, rows)?,
        OutFormat::Xlsx => {
            let mut workbook = rust_xlsxwriter::Workbook::new();
            let sheet = workbook.add_worksheet();
            sheet.set_name("Export").map_err(|e| e.to_string())?;
            for (c, name) in columns.iter().enumerate() {
                sheet
                    .write_string(0, c as u16, name)
                    .map_err(|e| e.to_string())?;
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, value) in row.iter().enumerate() {
                    sheet
                        .write_string((r + 1) as u32, c as u16, value)
                        .map_err(|e| e.to_string())?;
                }
            }
            workbook.save(path).map_err(|e| e.to_string())?;
        }
        OutFormat::Json => {
            let mut out = Vec::new();
            for row in rows {
                let mut obj = serde_json::Map::new();
                for (i, col) in columns.iter().enumerate() {
                    obj.insert(
                        col.clone(),
                        serde_json::Value::String(row.get(i).cloned().unwrap_or_default()),
                    );
                }
                out.push(serde_json::Value::Object(obj));
            }
            let json = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
            std::fs::write(path, json).map_err(|e| e.to_string())?;
        }
        OutFormat::Ndjson => {
            let mut out = String::new();
            for row in rows {
                let mut obj = serde_json::Map::new();
                for (i, col) in columns.iter().enumerate() {
                    obj.insert(
                        col.clone(),
                        serde_json::Value::String(row.get(i).cloned().unwrap_or_default()),
                    );
                }
                out.push_str(&serde_json::to_string(&obj).map_err(|e| e.to_string())?);
                out.push('\n');
            }
            std::fs::write(path, out).map_err(|e| e.to_string())?;
        }
        OutFormat::Html => {
            let mut html = String::from("<!doctype html><meta charset=\"utf-8\"><title>Export</title><style>body{font:13px -apple-system,system-ui,sans-serif;margin:16px}table{border-collapse:collapse}th,td{border:1px solid #ddd;padding:4px 8px;text-align:left;vertical-align:top}th{background:#f5f5f5;position:sticky;top:0}tr:nth-child(even){background:#fafafa}</style><table><thead><tr>");
            for c in columns {
                html.push_str(&format!("<th>{}</th>", html_escape::encode_text(c)));
            }
            html.push_str("</tr></thead><tbody>");
            for row in rows {
                html.push_str("<tr>");
                for v in row {
                    html.push_str(&format!("<td>{}</td>", html_escape::encode_text(v)));
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table>");
            std::fs::write(path, html).map_err(|e| e.to_string())?;
        }
        OutFormat::Gsheet => {
            // Google Sheets needs OAuth credentials; write the CSV a Sheet import uses.
            let mut wtr = csv::Writer::from_path(path).map_err(|e| e.to_string())?;
            wtr.write_record(columns).map_err(|e| e.to_string())?;
            for row in rows {
                wtr.write_record(row).map_err(|e| e.to_string())?;
            }
            wtr.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(path.to_path_buf())
}

/// Columns + rows for one tab/filter, without writing a file (used by Sheets export).
/// One row of the Sitemaps tab for a sitemap *file*.
///
/// Both `tab_rows` and `export_tab` reach this: they used to carry their own copy, and the one
/// behind the MCP and sheets paths filled five columns while the CSV path filled ten, so the same
/// tab exported different data depending on who asked.
fn sitemap_cells(sm: &crate::model::SitemapRow, columns: &[String]) -> Vec<String> {
    columns
        .iter()
        .map(|c| match c.as_str() {
            "Address" => sm.url.clone(),
            "Status Code" => sm.status_code.to_string(),
            "Status" => crate::fetch::reason_phrase(sm.status_code.max(0) as u16),
            "Content Type" => if sm.is_index {
                "Sitemap Index"
            } else {
                "XML Sitemap"
            }
            .to_string(),
            "Indexability" => if sm.status_code == 200 {
                "Indexable"
            } else {
                "Non-Indexable"
            }
            .to_string(),
            "Sitemap URLs" => sm.urls_count.to_string(),
            "Sitemap Images" => sm.images_count.to_string(),
            "Sitemap Size" => sm.size_bytes.to_string(),
            "Sitemap Type" => if sm.is_index { "Index" } else { "URL Set" }.to_string(),
            "Unique Inlinks" | "Unique Outlinks" | "Crawl Depth" | "Folder Depth"
            | "Link Score" => "0".to_string(),
            _ => String::new(),
        })
        .collect()
}

/// The sitemap file rows a Sitemaps filter selects.
fn sitemap_file_rows(
    crawl: &Crawl,
    filter_key: Option<&str>,
    columns: &[String],
) -> Vec<Vec<String>> {
    // The two limit filters are about the file: "XML Sitemap with over 50k URLs" selects the
    // sitemap that is over the limit, not every sitemap and not a page.
    sitemap_files_for_filter(crawl, filter_key)
        .into_iter()
        .map(|sm| sitemap_cells(sm, columns))
        .collect()
}

/// The Sitemaps filters that select sitemap *files* rather than pages.
///
/// Routing by `stat` got this wrong in both directions: `SITEMAPS_URLS_IN_SITEMAP` is a `STAT`
/// filter and listed the sitemap file instead of the URLs inside it, while
/// `SITEMAPS_OVER_50K_URLS` and `SITEMAPS_OVER_50_MB` are issue filters whose subject is the
/// file, so they were routed to pages and could never select anything. The key decides.
const SITEMAP_FILE_FILTERS: [&str; 3] = [
    "SITEMAPS_ALL",
    "SITEMAPS_OVER_50K_URLS",
    "SITEMAPS_OVER_50_MB",
];

pub fn sitemap_filter_selects_pages(filter_key: &str) -> bool {
    !SITEMAP_FILE_FILTERS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(filter_key))
}

/// The sitemap files a Sitemaps filter selects, for callers that render them their own way.
pub fn sitemap_files_for_filter<'a>(
    crawl: &'a Crawl,
    filter_key: Option<&str>,
) -> Vec<&'a crate::model::SitemapRow> {
    let wanted = |sm: &&crate::model::SitemapRow| match filter_key {
        Some(k) if k.eq_ignore_ascii_case("SITEMAPS_OVER_50K_URLS") => sm.over_url_limit,
        Some(k) if k.eq_ignore_ascii_case("SITEMAPS_OVER_50_MB") => sm.over_size_limit,
        _ => true,
    };
    crawl.sitemaps.iter().filter(wanted).collect()
}

pub fn tab_rows(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    tab_title: &str,
    filter_label: &str,
) -> Result<ReportRows, String> {
    let tab = tab_from_title(tab_title).ok_or_else(|| format!("unknown tab '{tab_title}'"))?;
    let filter_key = find_filter_key(&tab, filter_label);
    if filter_key.is_none() && !filter_label.eq_ignore_ascii_case("all") {
        return Err(format!(
            "'{filter_label}' is not a filter of the '{}' tab",
            spec::tab_title(&tab)
        ));
    }
    // `columns_for_tab` falls back to the generic base columns for a tab name it does not
    // know. That is how `meta_keywords:All` resolved, wrote a file of Address/Status only, and
    // named it `export_all.csv`: an export that looks complete and is not. A tab that exports
    // more than a handful of columns must therefore get a real list, unless it declares its own
    // columns in the spec.
    let columns = columns_for_tab(&tab, cfg);
    let declares = spec::tab(&tab)
        .map(|t| !t.columns.is_empty())
        .unwrap_or(false);
    if !declares && columns.len() <= 6 && !matches!(tab.as_str(), "dashboard") {
        return Err(format!(
            "export of the '{}' tab has no column list: add one to columns_for_tab or to spec/tabs.json",
            spec::tab_title(&tab)
        ));
    }
    let stem = format!(
        "{}_{}",
        tab_file_name(&tab),
        filter_label.to_ascii_lowercase().replace(' ', "_")
    );
    // The Sitemaps tab has two kinds of filter. `All` and `URLs in Sitemap` list the sitemap
    // files; the issue filters (`Orphan URLs`, `URLs not in Sitemap`, `Non-Indexable URLs in
    // Sitemap`, `URLs in Multiple Sitemaps`) select *pages*, and their tags are written onto
    // pages by the analyser. Listing sitemap files for every filter meant those four never
    // showed a page at all.
    let sitemap_filter_selects_pages = filter_key
        .as_deref()
        .map(sitemap_filter_selects_pages)
        .unwrap_or(false);
    if tab == "sitemaps" && !sitemap_filter_selects_pages {
        let rows = sitemap_file_rows(crawl, filter_key.as_deref(), &columns);
        return Ok((stem, columns, rows));
    }
    let rows = page_rows(crawl, &tab, filter_key.as_deref(), &columns, None);
    Ok((stem, columns, rows))
}

/// Build the rows for a tab, stopping after `limit` rows when one is given.
///
/// `limit` exists for the MCP `max_rows`, and it has to apply while the rows are built rather than
/// afterwards: the previous code built every row and then sliced, so asking for three rows of a
/// 60,000-row crawl cost the same as asking for all of them, and two overlapping exports finished
/// at almost the same moment instead of racing.
pub fn page_rows(
    crawl: &Crawl,
    tab: &str,
    filter_key: Option<&str>,
    columns: &[String],
    limit: Option<usize>,
) -> Vec<Vec<String>> {
    let pages = rows_for_filter(crawl, tab, filter_key);
    // The Images tab lists image URLs, and one URL can be embedded by several pages with
    // different alt text, so its row carries the values from the embedding that matched.
    if tab == "images" {
        return pages
            .iter()
            .filter(|p| p.kind == ContentKind::Image)
            .take(limit.unwrap_or(usize::MAX))
            .map(|p| {
                let embedding = image_row_for(crawl, p, filter_key);
                columns
                    .iter()
                    .map(|c| cell_for_row(p, c, embedding.as_ref()))
                    .collect()
            })
            .collect();
    }
    pages
        .iter()
        .take(limit.unwrap_or(usize::MAX))
        .map(|p| columns.iter().map(|c| cell(p, c)).collect())
        .collect()
}

/// The embedded-image row that points at `image` and matches `filter_key`.
///
/// A URL can be embedded by several documents with different alt text, so the row that stands for
/// it has to be an embedding the filter actually selected. Returning the first embedding showed a
/// good alt under `Missing Alt Text`: the tag came from one embedding and the cell from another.
/// `None` filter means no constraint (the `All` filter).
fn image_row_for(crawl: &Crawl, image: &Page, filter_key: Option<&str>) -> Option<ImageRow> {
    let matches = |img: &ImageRow| match filter_key {
        // `resource` is the image URL itself: the size and dimension findings are about the bytes
        // served, which only the fetched resource knows.
        Some(key) => crate::issues::image_row_tags(img, Some(image)).contains(&key),
        None => true,
    };
    let mut first_any: Option<ImageRow> = None;
    for page in &crawl.pages {
        if !page.is_internal || page.kind != crate::model::ContentKind::Html {
            continue;
        }
        // A document whose address will not parse is skipped; returning early here aborted the
        // search for every later document.
        let Ok(base) = url::Url::parse(&page.address) else {
            continue;
        };
        for img in &page.images {
            // Same: one unresolvable `src` must not hide the images after it.
            let Some(resolved) = crate::urls::resolve(&base, &img.src, false) else {
                continue;
            };
            if crate::urls::normalize(&resolved) != image.address {
                continue;
            }
            if matches(img) {
                return Some(img.clone());
            }
            if first_any.is_none() {
                first_any = Some(img.clone());
            }
        }
    }
    first_any
}

pub fn export_tab(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    tab_title: &str,
    filter_label: &str,
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let tab = tab_from_title(tab_title).ok_or_else(|| format!("unknown tab '{tab_title}'"))?;
    let filter_key = find_filter_key(&tab, filter_label);
    if filter_key.is_none() && !filter_label.eq_ignore_ascii_case("all") {
        return Err(format!(
            "'{filter_label}' is not a filter of the '{}' tab",
            spec::tab_title(&tab)
        ));
    }
    let columns = columns_for_tab(&tab, cfg);
    // See `tab_rows`: the Sitemaps issue filters select pages, not sitemap files.
    let sitemap_filter_selects_pages = filter_key
        .as_deref()
        .map(sitemap_filter_selects_pages)
        .unwrap_or(false);
    let rows: Vec<Vec<String>> = if tab == "sitemaps" && !sitemap_filter_selects_pages {
        sitemap_file_rows(crawl, filter_key.as_deref(), &columns)
    } else {
        page_rows(crawl, &tab, filter_key.as_deref(), &columns, None)
    };
    let stem = format!(
        "{}_{}",
        tab_file_name(&tab),
        filter_label
            .to_ascii_lowercase()
            .replace(' ', "_")
            .replace(['/', '<', '>'], "")
    );
    let name = filename(cfg, crawl, &stem, format.extension());
    let path = out_dir.join(name);
    write_rows(&path, &columns, &rows, format)
}

// ---------------- bulk exports ----------------

pub const BULK_EXPORTS: &[&str] = &[
    "all_inlinks",
    "all_outlinks",
    "all_images",
    "all_images_inlinks",
    "all_hreflang",
    "all_redirects",
    "all_canonicals",
    "all_issues",
    "all_page_content",
    "all_pdf_content",
    "all_ai_prompts",
    "all_custom_extraction",
    "all_custom_search",
    "all_custom_javascript",
    "all_accessibility",
    "all_cookies",
    "all_http_headers",
    "all_near_duplicates",
    "all_exact_duplicates",
    "all_spelling_errors",
    "all_grammar_errors",
    "all_lorem_ipsum",
    "all_structured_data",
    "all_security",
    "all_sitemaps",
    "images_missing_alt_text",
    "images_missing_alt_attribute",
    "combined_images_missing_alt",
    "images_missing_image_title",
    "oversized_images",
    "alt_text_too_long",
    "redirect_chains",
    "canonical_chains",
    "redirect_and_canonical_chains",
    "orphan_pages",
    "crawl_path",
    "issues_overview",
    "link_metrics",
    "page_speed_opportunities",
    "page_speed",
    "structured_data_detailed",
    "structured_data_google_features",
];

pub fn bulk_export_names() -> Vec<String> {
    let mut names: Vec<String> = BULK_EXPORTS.iter().map(|s| s.to_string()).collect();
    for i in spec::issues() {
        names.push(format!("issues/{}", i.filter_key.to_ascii_lowercase()));
    }
    names
}

pub fn run_bulk_export(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    name: &str,
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let (stem, columns, rows) = bulk_rows(crawl, cfg, name)?;
    let file = filename(cfg, crawl, &stem, format.extension());
    write_rows(&out_dir.join(file), &columns, &rows, format)
}

fn link_columns() -> Vec<String> {
    vec![
        "Type".into(),
        "From".into(),
        "To".into(),
        "Anchor Text".into(),
        "Alt Text".into(),
        "Status Code".into(),
        "Status".into(),
        "Follow".into(),
        "Target".into(),
        "Rel".into(),
        "Link Crawlability".into(),
    ]
}

fn link_row(crawl: &Crawl, l: &crate::model::LinkRow) -> Vec<String> {
    let target = crawl.by_url(&l.to);
    vec![
        l.link_type.clone(),
        l.from.clone(),
        l.to.clone(),
        l.anchor.clone().unwrap_or_default(),
        l.alt.clone().unwrap_or_default(),
        target
            .map(|p| {
                if p.status_code == 0 {
                    String::new()
                } else {
                    p.status_code.to_string()
                }
            })
            .unwrap_or_default(),
        target.map(|p| p.status.clone()).unwrap_or_default(),
        bool_label(l.follow),
        l.target.clone().unwrap_or_default(),
        l.rel.clone().unwrap_or_default(),
        if l.is_internal {
            "Internal"
        } else {
            "External"
        }
        .to_string(),
    ]
}

pub type ReportRows = (String, Vec<String>, Vec<Vec<String>>);

pub fn bulk_rows(crawl: &Crawl, cfg: &SpiderConfig, name: &str) -> Result<ReportRows, String> {
    let lower = name.to_ascii_lowercase();
    if let Some(filter_key) = lower.strip_prefix("issues/") {
        let key = filter_key.to_ascii_uppercase();
        let pages = rows_for(crawl, "internal", Some(&key));
        let columns = columns_for_tab("internal", cfg);
        let rows = pages
            .iter()
            .map(|p| columns.iter().map(|c| cell(p, c)).collect())
            .collect();
        return Ok((format!("issues_{filter_key}"), columns, rows));
    }
    let (columns, rows): (Vec<String>, Vec<Vec<String>>) = match lower.as_str() {
        "all_inlinks" => (
            link_columns(),
            crawl.links.iter().map(|l| link_row(crawl, l)).collect(),
        ),
        "all_outlinks" => (
            link_columns(),
            crawl.links.iter().map(|l| link_row(crawl, l)).collect(),
        ),
        "all_images" | "all_images_inlinks" => {
            let cols = vec![
                "Address".into(),
                "Content Type".into(),
                "Status Code".into(),
                "Size".into(),
                "Alt Text".into(),
                "Image Title".into(),
                "Width".into(),
                "Height".into(),
                "Inlinks".into(),
            ];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for img in &p.images {
                    let page = crawl.by_url(&img.src);
                    rows.push(vec![
                        img.src.clone(),
                        img.content_type
                            .clone()
                            .or_else(|| page.and_then(|p| p.content_type.clone()))
                            .unwrap_or_default(),
                        img.status_code.map(|s| s.to_string()).unwrap_or_default(),
                        img.size_bytes.map(|s| s.to_string()).unwrap_or_default(),
                        img.alt.clone().unwrap_or_default(),
                        img.title.clone().unwrap_or_default(),
                        img.width.map(|w| w.to_string()).unwrap_or_default(),
                        img.height.map(|h| h.to_string()).unwrap_or_default(),
                        page.map(|p| p.unique_inlinks.to_string())
                            .unwrap_or_default(),
                    ]);
                }
            }
            (cols, rows)
        }
        "all_hreflang" => {
            let cols = vec![
                "Address".into(),
                "Hreflang".into(),
                "Hreflang URL".into(),
                "Hreflang Source".into(),
                "Status Code".into(),
                "Indexability".into(),
            ];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for h in &p.hreflang {
                    let target = crawl.by_url(&h.url);
                    rows.push(vec![
                        p.address.clone(),
                        h.lang.clone(),
                        h.url.clone(),
                        h.source.clone(),
                        target
                            .map(|t| t.status_code.to_string())
                            .unwrap_or_default(),
                        target
                            .map(|t| t.indexability.label().to_string())
                            .unwrap_or_default(),
                    ]);
                }
            }
            (cols, rows)
        }
        "all_redirects" => {
            let cols = vec![
                "Address".into(),
                "Status Code".into(),
                "Redirect URL".into(),
                "Redirect Type".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.redirect_url.is_some())
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.status_code.to_string(),
                        p.redirect_url.clone().unwrap_or_default(),
                        p.redirect_type.clone().unwrap_or_default(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_canonicals" => {
            let cols = vec![
                "Address".into(),
                "Canonical".into(),
                "Indexability".into(),
                "Indexability Status".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.canonical().is_some())
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.canonical().unwrap_or_default().to_string(),
                        p.indexability.label().to_string(),
                        p.indexability_status.clone().unwrap_or_default(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_issues" => {
            let cols = vec![
                "Issue Name".into(),
                "Issue Type".into(),
                "Issue Priority".into(),
                "URLs".into(),
                "% of Total".into(),
                "Tab".into(),
            ];
            let total = crawl.pages.len().max(1) as f64;
            let rows = crawl
                .issue_counts_for(cfg)
                .into_iter()
                .map(|(k, count)| {
                    let info = spec::issue(&k);
                    let default_sev = info.map(|i| i.severity.as_str()).unwrap_or("");
                    let default_pri = info.map(|i| i.priority.as_str()).unwrap_or("");
                    vec![
                        spec::filter_label(&k),
                        cfg.issue_severity(&k, default_sev).to_string(),
                        cfg.issue_priority(&k, default_pri).to_string(),
                        count.to_string(),
                        format!("{:.2}", count as f64 / total * 100.0),
                        info.map(|i| i.tab.clone()).unwrap_or_default(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "issues_overview" => {
            let cols = vec![
                "Issue Name".into(),
                "Issue Type".into(),
                "Issue Priority".into(),
                "URLs".into(),
            ];
            let rows = crawl
                .issue_counts_for(cfg)
                .into_iter()
                .map(|(k, count)| {
                    let info = spec::issue(&k);
                    let default_sev = info.map(|i| i.severity.as_str()).unwrap_or("");
                    let default_pri = info.map(|i| i.priority.as_str()).unwrap_or("");
                    vec![
                        spec::filter_label(&k),
                        cfg.issue_severity(&k, default_sev).to_string(),
                        cfg.issue_priority(&k, default_pri).to_string(),
                        count.to_string(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_page_content" | "all_pdf_content" | "page_content" => {
            let cols = vec![
                "Address".into(),
                "Word Count".into(),
                "Text Ratio".into(),
                "Hash".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.kind == ContentKind::Html)
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.word_count.map(|w| w.to_string()).unwrap_or_default(),
                        p.text_ratio.map(|r| format!("{r:.2}")).unwrap_or_default(),
                        p.hash.clone().unwrap_or_default(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_http_headers" => {
            let cols = vec!["Address".into(), "Header".into(), "Value".into()];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for (k, v) in &p.http_headers {
                    rows.push(vec![p.address.clone(), k.clone(), v.clone()]);
                }
            }
            (cols, rows)
        }
        "all_cookies" => {
            let cols = vec!["Address".into(), "Cookie".into()];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for c in &p.cookies {
                    rows.push(vec![p.address.clone(), c.clone()]);
                }
            }
            (cols, rows)
        }
        "all_near_duplicates" | "near_duplicates" => {
            let cols = vec![
                "Address".into(),
                "No. Near Duplicates".into(),
                "Closest Near Duplicate Match".into(),
                "Word Count".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.near_duplicates_count > 0)
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.near_duplicates_count.to_string(),
                        p.closest_near_duplicate.clone().unwrap_or_default(),
                        p.word_count.map(|w| w.to_string()).unwrap_or_default(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_exact_duplicates" => {
            let mut groups: BTreeMap<String, Vec<&Page>> = BTreeMap::new();
            for p in &crawl.pages {
                if let Some(h) = &p.hash {
                    groups.entry(h.clone()).or_default().push(p);
                }
            }
            let cols = vec!["Address".into(), "Duplicate Address".into(), "Hash".into()];
            let mut rows = Vec::new();
            for (hash, pages) in groups.iter().filter(|(_, v)| v.len() > 1) {
                for p in pages {
                    for other in pages.iter().filter(|o| o.address != p.address) {
                        rows.push(vec![p.address.clone(), other.address.clone(), hash.clone()]);
                    }
                }
            }
            (cols, rows)
        }
        "all_lorem_ipsum" => {
            let cols = vec!["Address".into(), "Lorem Ipsum Occurrences".into()];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.lorem_ipsum_count > 0)
                .map(|p| vec![p.address.clone(), p.lorem_ipsum_count.to_string()])
                .collect();
            (cols, rows)
        }
        "all_spelling_errors" => {
            if let Some(err) = crawl.language_check_failure() {
                return Err(format!("spelling/grammar check failed: {err}"));
            }
            let cols = vec![
                "Address".into(),
                "Spelling Errors".into(),
                "Language".into(),
                "Errors".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.spelling_errors.unwrap_or(0) > 0)
                .map(|p| {
                    let details = p
                        .language_errors
                        .iter()
                        .filter(|e| e.kind == crate::model::LanguageErrorKind::Spelling)
                        .map(|e| match &e.suggestion {
                            Some(s) => format!("{} -> {} ({})", e.text, s, e.source),
                            None => format!("{} ({})", e.text, e.source),
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    vec![
                        p.address.clone(),
                        p.spelling_errors.unwrap_or(0).to_string(),
                        p.language.clone().unwrap_or_default(),
                        details,
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_grammar_errors" => {
            if let Some(err) = crawl.language_check_failure() {
                return Err(format!("spelling/grammar check failed: {err}"));
            }
            let cols = vec![
                "Address".into(),
                "Grammar Errors".into(),
                "Language".into(),
                "Errors".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.grammar_errors.unwrap_or(0) > 0)
                .map(|p| {
                    let details = p
                        .language_errors
                        .iter()
                        .filter(|e| e.kind == crate::model::LanguageErrorKind::Grammar)
                        .map(|e| match &e.suggestion {
                            Some(s) => {
                                format!("{} -> {} [{}] ({})", e.text, s, e.rule_id, e.source)
                            }
                            None => format!("{} [{}] ({})", e.text, e.rule_id, e.source),
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    vec![
                        p.address.clone(),
                        p.grammar_errors.unwrap_or(0).to_string(),
                        p.language.clone().unwrap_or_default(),
                        details,
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_structured_data" | "structured_data_detailed" => {
            let cols = vec![
                "Address".into(),
                "Types".into(),
                "Rich Result Features".into(),
                "Parse Errors".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| !p.structured_data_types.is_empty())
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.structured_data_types.join(", "),
                        p.sd_google_features.join(", "),
                        p.sd_parse_errors.to_string(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "structured_data_google_features" => {
            let cols = vec![
                "Address".into(),
                "Types".into(),
                "Rich Result Features".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| !p.sd_google_features.is_empty())
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.structured_data_types.join(", "),
                        p.sd_google_features.join(", "),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_security" => {
            let cols = vec![
                "Address".into(),
                "HTTP".into(),
                "Mixed Content".into(),
                "Missing HSTS".into(),
                "Missing CSP".into(),
                "Missing X-Content-Type-Options".into(),
                "Missing X-Frame-Options".into(),
                "Missing Referrer-Policy".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.kind == ContentKind::Html)
                .map(|p| {
                    vec![
                        p.address.clone(),
                        bool_label(!p.is_https),
                        bool_label(p.mixed_content),
                        bool_label(p.missing_hsts),
                        bool_label(p.missing_csp),
                        bool_label(p.missing_x_content_type),
                        bool_label(p.missing_x_frame),
                        bool_label(p.missing_referrer_policy),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "all_accessibility" => {
            let cols = vec!["Address".into(), "Violations".into()];
            let rows = crawl
                .pages
                .iter()
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.issues
                            .iter()
                            .filter(|i| i.starts_with("ACCESSIBILITY_RULE_"))
                            .map(|i| spec::filter_label(i))
                            .collect::<Vec<_>>()
                            .join(" | "),
                    ]
                })
                .filter(|r| !r[1].is_empty())
                .collect();
            (cols, rows)
        }
        "all_sitemaps" => {
            let cols = vec![
                "Address".into(),
                "Status Code".into(),
                "Index".into(),
                "URLs".into(),
                "Images".into(),
                "Size".into(),
                "Over URL Limit".into(),
                "Over Size Limit".into(),
            ];
            let rows = crawl
                .sitemaps
                .iter()
                .map(|s| {
                    vec![
                        s.url.clone(),
                        s.status_code.to_string(),
                        bool_label(s.is_index),
                        s.urls_count.to_string(),
                        s.images_count.to_string(),
                        s.size_bytes.to_string(),
                        bool_label(s.over_url_limit),
                        bool_label(s.over_size_limit),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "images_missing_alt_text" => images_export(crawl, true, false),
        "images_missing_alt_attribute" => images_export(crawl, false, true),
        "combined_images_missing_alt" => {
            let (cols, mut rows) = images_export(crawl, true, true);
            let (c2, r2) = images_export(crawl, false, true);
            let _ = c2;
            rows.extend(r2);
            (cols, rows)
        }
        "images_missing_image_title" => {
            let cols = vec!["Address".into(), "Image".into(), "Title".into()];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for img in &p.images {
                    if img.title.as_deref().unwrap_or("").is_empty() {
                        rows.push(vec![p.address.clone(), img.src.clone(), String::new()]);
                    }
                }
            }
            (cols, rows)
        }
        "oversized_images" => {
            let cols = vec!["Address".into(), "Image".into(), "Size".into()];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for img in &p.images {
                    if img.size_bytes.unwrap_or(0) > crate::content::thresholds::MAX_IMAGE_KB * 1000
                    {
                        rows.push(vec![
                            p.address.clone(),
                            img.src.clone(),
                            img.size_bytes.unwrap_or(0).to_string(),
                        ]);
                    }
                }
            }
            (cols, rows)
        }
        "alt_text_too_long" => {
            let cols = vec!["Address".into(), "Image".into(), "Alt Text".into()];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                for img in &p.images {
                    if img.alt.as_deref().map(|a| a.chars().count()).unwrap_or(0)
                        > crate::content::thresholds::MAX_ALT_TEXT_CHARS as usize
                    {
                        rows.push(vec![
                            p.address.clone(),
                            img.src.clone(),
                            img.alt.clone().unwrap_or_default(),
                        ]);
                    }
                }
            }
            (cols, rows)
        }
        "redirect_chains" | "redirect_and_canonical_chains" => {
            let cols = vec!["Address".into(), "Chain".into(), "Length".into()];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.redirect_chain.len() > 2)
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.redirect_chain.join(" -> "),
                        p.redirect_chain.len().to_string(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "canonical_chains" => {
            let cols = vec!["Address".into(), "Chain".into(), "Length".into()];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| p.redirect_chain.len() > 2)
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.redirect_chain.join(" -> "),
                        p.redirect_chain.len().to_string(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "orphan_pages" => {
            let cols = vec![
                "Address".into(),
                "Discovery".into(),
                "Unique Inlinks".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .filter(|p| {
                    p.is_internal
                        && p.unique_inlinks == 0
                        && p.discovery != crate::model::Discovery::Start
                })
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.discovery.label().to_string(),
                        p.unique_inlinks.to_string(),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "crawl_path" => {
            let cols = vec![
                "Address".into(),
                "Crawl Depth".into(),
                "Folder Depth".into(),
                "Link Score".into(),
            ];
            let rows = crawl
                .pages
                .iter()
                .map(|p| {
                    vec![
                        p.address.clone(),
                        p.crawl_depth.to_string(),
                        p.folder_depth.to_string(),
                        format!("{:.2}", p.link_score),
                    ]
                })
                .collect();
            (cols, rows)
        }
        "page_speed" | "page_speed_opportunities" => {
            let cols = vec![
                "Address".into(),
                "Opportunity".into(),
                "Display Value".into(),
                "Savings (ms)".into(),
                "Savings (bytes)".into(),
            ];
            let mut rows = Vec::new();
            for p in &crawl.pages {
                if let Some(psi) = &p.psi {
                    for opp in &psi.opportunities {
                        rows.push(vec![
                            p.address.clone(),
                            opp.title.clone(),
                            opp.display_value.clone().unwrap_or_default(),
                            opp.savings_ms
                                .map(|s| format!("{s:.0}"))
                                .unwrap_or_default(),
                            opp.savings_bytes
                                .map(|s| format!("{s:.0}"))
                                .unwrap_or_default(),
                        ]);
                    }
                }
            }
            (cols, rows)
        }
        other => {
            return Err(format!(
                "unknown bulk export '{other}'. Use sf_list_bulk_exports."
            ))
        }
    };
    let stem = lower.replace('/', "_");
    Ok((stem, columns, rows))
}

fn images_export(crawl: &Crawl, text: bool, attr: bool) -> (Vec<String>, Vec<Vec<String>>) {
    let cols = vec![
        "Address".into(),
        "Image".into(),
        "Alt Text".into(),
        "Status Code".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for img in &p.images {
            let missing = match img.alt.as_deref() {
                None => attr,
                Some(a) if a.trim().is_empty() => text,
                _ => false,
            };
            if missing {
                rows.push(vec![
                    p.address.clone(),
                    img.src.clone(),
                    img.alt.clone().unwrap_or_default(),
                    img.status_code.map(|s| s.to_string()).unwrap_or_default(),
                ]);
            }
        }
    }
    (cols, rows)
}

// ---------------- sitemap generation ----------------

pub fn create_sitemap(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    out_dir: &Path,
    images: bool,
) -> Result<PathBuf, String> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    if images {
        xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n");
    } else {
        xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    }
    let mut count = 0;
    for p in &crawl.pages {
        if !p.is_internal || p.kind != ContentKind::Html || !(200..300).contains(&p.status_code) {
            continue;
        }
        if p.indexability != Indexability::Indexable {
            continue;
        }
        xml.push_str(&format!(
            "  <url><loc>{}</loc>",
            html_escape::encode_text(&p.address)
        ));
        if let Some(lm) = &p.last_modified {
            xml.push_str(&format!(
                "<lastmod>{}</lastmod>",
                html_escape::encode_text(lm)
            ));
        }
        if images {
            for img in p.images.iter().take(1000) {
                xml.push_str(&format!(
                    "<image:image><image:loc>{}</image:loc>",
                    html_escape::encode_text(&img.src)
                ));
                if let Some(alt) = &img.alt {
                    xml.push_str(&format!(
                        "<image:title>{}</image:title>",
                        html_escape::encode_text(alt)
                    ));
                }
                xml.push_str("</image:image>");
            }
        }
        xml.push_str("</url>\n");
        count += 1;
    }
    xml.push_str("</urlset>\n");
    if count == 0 {
        return Err("no indexable URLs to put in a sitemap".into());
    }
    let name = if images {
        "sitemap_images.xml"
    } else {
        "sitemap.xml"
    };
    let name = if cfg.filename_pattern.trim().is_empty() {
        name.to_string()
    } else {
        filename(
            cfg,
            crawl,
            if images { "sitemap_images" } else { "sitemap" },
            "xml",
        )
    };
    let path = out_dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, xml).map_err(|e| e.to_string())?;
    Ok(path)
}

// ---------------- custom summary ----------------

/// The columns `--export-custom-summary` accepts.
pub fn custom_summary_columns() -> Vec<String> {
    let mut v: BTreeSet<String> = BTreeSet::new();
    for c in [
        "Address",
        "Content Type",
        "Status Code",
        "Status",
        "Indexability",
        "Indexability Status",
        "Title 1",
        "Meta Description 1",
        "H1-1",
        "H2-1",
        "Word Count",
        "Crawl Depth",
        "Folder Depth",
        "Unique Inlinks",
        "Unique Outlinks",
        "Link Score",
        "Size (Bytes)",
        "Response Time",
        "Redirect URL",
        "Canonical Link Element 1",
        "Hash",
    ] {
        v.insert(c.to_string());
    }
    for c in spec::columns() {
        v.insert(c.clone());
    }
    v.into_iter().collect()
}

pub fn export_custom_summary(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    columns: &[String],
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    for c in columns {
        if !custom_summary_columns()
            .iter()
            .any(|x| x.eq_ignore_ascii_case(c))
        {
            return Err(format!("'{c}' is not a valid column"));
        }
    }
    let rows: Vec<Vec<String>> = crawl
        .pages
        .iter()
        .filter(|p| p.is_internal)
        .map(|p| columns.iter().map(|c| cell(p, c)).collect())
        .collect();
    let name = filename(cfg, crawl, "custom_summary", format.extension());
    write_rows(&out_dir.join(name), columns, &rows, format)
}

/// Content statistics used by the dashboard.
pub fn content_stats(crawl: &Crawl) -> serde_json::Value {
    let mut words = 0u64;
    let mut pages = 0u64;
    let mut hashes: BTreeMap<String, u32> = BTreeMap::new();
    for p in &crawl.pages {
        if p.kind == ContentKind::Html {
            pages += 1;
            words += p.word_count.unwrap_or(0) as u64;
            if let Some(h) = &p.hash {
                *hashes.entry(h.clone()).or_insert(0) += 1;
            }
        }
    }
    serde_json::json!({
        "htmlPages": pages,
        "words": words,
        "averageWords": if pages > 0 { words as f64 / pages as f64 } else { 0.0 },
        "duplicateGroups": hashes.values().filter(|c| **c > 1).count(),
        "duplicatePages": hashes.values().filter(|c| **c > 1).sum::<u32>(),
        "topWords": content::top_words(
            &crawl.pages.iter().map(|p| p.titles.join(" ")).collect::<Vec<_>>().join(" "),
            20,
        ),
    })
}
