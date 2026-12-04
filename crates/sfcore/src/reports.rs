//! Named reports. Every name in `spec/reports.json` resolves here: either to a dedicated
//! table (with the headings the Spider's report uses, from `spec/report_layouts.json`) or
//! to the bulk exporter that produces the same data.

use crate::config::SpiderConfig;
use crate::dashboard;
use crate::exports::{self, OutFormat};
use crate::model::{ContentKind, Crawl, Indexability, Page};
use crate::spec;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// A dedicated table with the report's own columns.
    Table,
    /// Produced by the bulk exporter of the same name.
    Bulk,
    /// The HTML dashboard / JSON overview.
    Overview,
    /// Cannot be produced from crawl data alone (browser layout, OAuth-only APIs).
    Gated(&'static str),
}

pub struct ReportInfo {
    pub key: String,
    pub label: String,
    pub coverage: Coverage,
}

type Rows = (Vec<String>, Vec<Vec<String>>);

/// Every report name, with what this port does for it.
pub fn available_reports() -> Vec<ReportInfo> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for r in spec::REPORTS.iter() {
        seen.entry(r.key.clone()).or_insert(r.label.clone());
    }
    seen.into_iter()
        .map(|(key, label)| {
            let coverage = coverage_for(&key);
            ReportInfo {
                key,
                label,
                coverage,
            }
        })
        .collect()
}

pub fn coverage_for(key: &str) -> Coverage {
    match key {
        // dedicated tables below
        "crawloverview" | "crawldiffoverview" | "custom_summary_report" => Coverage::Overview,
        "issues_overview" | "issues_bulk_export" | "issues_diff_summary" => Coverage::Table,
        "coverage" => Coverage::Table,
        "path_type" => Coverage::Table,
        "crawl_path" => Coverage::Table,
        "queued_urls" => Coverage::Table,
        "redirects" | "allredirects" | "redirects_error" => Coverage::Table,
        "redirect_chains"
        | "canonical_chains"
        | "redirect_and_canonical_chains"
        | "chains_reports" => Coverage::Table,
        "all_hreflang" | "hreflang" => Coverage::Table,
        "hreflang_inconsistent_links"
        | "hreflang_missing_links"
        | "hreflang_no_index_return_links"
        | "hreflang_non_canonical_links" => Coverage::Table,
        "images_missing_alt_text"
        | "images_missing_alt_attribute"
        | "combined_images_missing_alt"
        | "images_missing_image_title"
        | "oversized_images"
        | "alt_text_too_long"
        | "incorrectly_sized_images" => Coverage::Table,
        "insecure_form_urls" => Coverage::Table,
        "cookies" => Coverage::Table,
        "http_headers" => Coverage::Table,
        "custom_extraction" => Coverage::Table,
        "segments" => Coverage::Table,
        "semantic_similarity" => Coverage::Table,
        "orphan_pages" => Coverage::Table,
        "serp_summary" => Coverage::Table,
        "language_error" | "language_error_summary" | "language_errors" => Coverage::Table,
        "duplicate_content" | "near_duplicates" => Coverage::Table,
        "accessibility" => Coverage::Table,
        "javascript_error_summary" | "javascript_error_reporting" => Coverage::Table,
        "structured_data" | "structured_data_detailed" => Coverage::Table,
        "structured_data_google_features" | "structured_data_google_features_summary" => {
            Coverage::Table
        }
        "structured_data_error" | "structured_data_error_summary" => Coverage::Table,
        "page_speed" | "pagespeed" | "pagespeed_opportunities" => Coverage::Table,
        "url_inspection" => Coverage::Table,
        "links" => Coverage::Table,
        "redirect_to_error" => Coverage::Table,
        "canonicals" => Coverage::Table,
        // exporter-only names
        "progress" | "exporting" | "failure" | "writing_report_to_file" => {
            Coverage::Gated("progress/error output, not a data report")
        }
        _ => Coverage::Bulk,
    }
}

pub fn generate(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    name: &str,
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let key = name.trim().to_ascii_lowercase();
    match key.as_str() {
        "progress" | "exporting" | "failure" | "writing_report_to_file" => {
            return Err(format!(
                "report '{name}' is progress output, not a data report"
            ))
        }
        _ => {}
    }
    if key == "crawloverview" {
        return overview(crawl, cfg, name, format, out_dir);
    }
    if key == "crawldiffoverview" {
        // Reached by `sf report` on a single crawl; the comparison path renders this report
        // directly through `crawl_diff`.
        return Err(
            "crawldiffoverview needs two crawls: use `sf --crawl-comparison <id> <id> --output-folder <dir>`"
                .into(),
        );
    }
    let (columns, rows) = match key.as_str() {
        "custom_summary_report" => return custom_summary(crawl, cfg, format, out_dir),
        "issues_overview" | "issues_bulk_export" | "issues_diff_summary" => issue_table(crawl, cfg),
        "coverage" => coverage_table(crawl),
        "path_type" => path_type_table(crawl),
        "crawl_path" => crawl_path_table(crawl),
        "queued_urls" => queued_urls_table(crawl),
        "redirects" | "allredirects" => redirects_table(crawl, false),
        "redirects_error" => redirects_table(crawl, true),
        "redirect_chains"
        | "canonical_chains"
        | "redirect_and_canonical_chains"
        | "chains_reports" => chains_table(crawl),
        "all_hreflang" | "hreflang" => hreflang_table(crawl, HreflangFilter::All),
        "hreflang_missing_links" => hreflang_table(crawl, HreflangFilter::MissingReturn),
        "hreflang_inconsistent_links" => hreflang_table(crawl, HreflangFilter::InconsistentReturn),
        "hreflang_no_index_return_links" => hreflang_table(crawl, HreflangFilter::NoindexReturn),
        "hreflang_non_canonical_links" => hreflang_table(crawl, HreflangFilter::NonCanonicalReturn),
        "images_missing_alt_text" => image_table(crawl, ImageProblem::MissingAltText),
        "images_missing_alt_attribute" => image_table(crawl, ImageProblem::MissingAltAttribute),
        "combined_images_missing_alt" => image_table(crawl, ImageProblem::MissingEither),
        "images_missing_image_title" => image_table(crawl, ImageProblem::MissingTitle),
        "oversized_images" => image_table(crawl, ImageProblem::Oversized),
        "alt_text_too_long" => image_table(crawl, ImageProblem::AltTooLong),
        "incorrectly_sized_images" => image_table(crawl, ImageProblem::IncorrectlySized),
        "insecure_form_urls" => insecure_forms_table(crawl),
        "cookies" => cookies_table(crawl),
        "http_headers" => headers_table(crawl),
        "custom_extraction" => custom_extraction_table(crawl, cfg),
        "segments" => segments_table(crawl),
        "semantic_similarity" => semantic_similarity_table(crawl),
        "orphan_pages" => orphan_table(crawl),
        "serp_summary" => serp_table(crawl),
        "language_error" | "language_errors" => {
            if let Some(err) = crawl.language_check_failure() {
                return Err(format!("spelling/grammar check failed: {err}"));
            }
            language_errors_table(crawl)
        }
        "language_error_summary" => {
            if let Some(err) = crawl.language_check_failure() {
                return Err(format!("spelling/grammar check failed: {err}"));
            }
            language_summary_table(crawl)
        }
        "duplicate_content" => duplicate_table(crawl),
        "near_duplicates" => near_duplicate_table(crawl),
        "accessibility" => accessibility_table(crawl),
        "javascript_error_summary" | "javascript_error_reporting" => javascript_errors_table(crawl),
        "structured_data" | "structured_data_detailed" => structured_data_table(crawl, true),
        "structured_data_google_features" | "structured_data_google_features_summary" => {
            structured_data_table(crawl, false)
        }
        "structured_data_error" | "structured_data_error_summary" => {
            structured_data_errors_table(crawl)
        }
        "page_speed" | "pagespeed" | "pagespeed_opportunities" => pagespeed_table(crawl),
        "url_inspection" => url_inspection_table(crawl),
        "links" => links_table(crawl),
        "redirect_to_error" => redirects_table(crawl, true),
        "canonicals" => canonicals_table(crawl),
        _ => {
            let stem = key.replace('/', "_");
            return exports::run_bulk_export(crawl, cfg, &stem, format, out_dir);
        }
    };
    let file = exports::filename(cfg, crawl, &key, format.extension());
    exports::write_rows(&out_dir.join(file), &columns, &rows, format)
}

fn overview(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    name: &str,
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    if format == OutFormat::Html {
        let brief = crate::brief::build(crawl, cfg);
        let html = dashboard::render_html(crawl, cfg, &brief.markdown);
        let file = exports::filename(cfg, crawl, "crawloverview", "html");
        let path = out_dir.join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, html).map_err(|e| e.to_string())?;
        return Ok(path);
    }
    if format == OutFormat::Json {
        let brief = crate::brief::build(crawl, cfg);
        let value = dashboard::report_json(crawl, cfg, &brief.markdown);
        let file = exports::filename(cfg, crawl, name, "json");
        let path = out_dir.join(file);
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&value).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
        return Ok(path);
    }
    let (columns, rows) = overview_rows(crawl, cfg);
    let file = exports::filename(cfg, crawl, name, format.extension());
    exports::write_rows(&out_dir.join(file), &columns, &rows, format)
}

fn custom_summary(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    format: OutFormat,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let columns = exports::custom_summary_columns();
    exports::export_custom_summary(crawl, cfg, &columns, format, out_dir)
}

// ---------------- dedicated tables ----------------

fn issue_table(crawl: &Crawl, cfg: &SpiderConfig) -> Rows {
    let columns = vec![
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
        .map(|(key, count)| {
            let info = spec::issue(&key);
            let default_sev = info.map(|i| i.severity.as_str()).unwrap_or("");
            let default_pri = info.map(|i| i.priority.as_str()).unwrap_or("");
            vec![
                spec::filter_label(&key),
                cfg.issue_severity(&key, default_sev).to_string(),
                cfg.issue_priority(&key, default_pri).to_string(),
                count.to_string(),
                format!("{:.2}", count as f64 / total * 100.0),
                info.map(|i| i.tab.clone()).unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn coverage_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "In Sitemap".into(),
        "Indexability".into(),
        "Indexability Status".into(),
        "Unique Inlinks".into(),
        "Discovery".into(),
        "Crawl Depth".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.is_internal)
        .map(|p| {
            vec![
                p.address.clone(),
                if p.in_sitemap { "True" } else { "False" }.into(),
                p.indexability.label().to_string(),
                p.indexability_status.clone().unwrap_or_default(),
                p.unique_inlinks.to_string(),
                p.discovery.label().to_string(),
                p.crawl_depth.to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn path_type_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Path Type".into(),
        "Folder Depth".into(),
        "Contains Query".into(),
        "Pretty URL".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.is_internal)
        .map(|p| {
            let path = crate::urls::path_of(&p.address);
            let kind = if path.is_empty() || path.ends_with('/') {
                "Directory"
            } else if path.rsplit('/').next().unwrap_or("").contains('.') {
                "File"
            } else {
                "Extensionless"
            };
            vec![
                p.address.clone(),
                kind.to_string(),
                p.folder_depth.to_string(),
                if crate::urls::query_count(&p.address) > 0 {
                    "True"
                } else {
                    "False"
                }
                .into(),
                if crate::urls::is_pretty(&p.address) {
                    "True"
                } else {
                    "False"
                }
                .into(),
            ]
        })
        .collect();
    (columns, rows)
}

fn crawl_path_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Crawl Depth".into(),
        "Link Score".into(),
        "Unique Inlinks".into(),
        "Unique Outlinks".into(),
        "Discovery".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .map(|p| {
            vec![
                p.address.clone(),
                p.crawl_depth.to_string(),
                format!("{:.2}", p.link_score),
                p.unique_inlinks.to_string(),
                p.unique_outlinks.to_string(),
                p.discovery.label().to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn queued_urls_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Status".into(),
        "Crawl Depth".into(),
        "Discovery".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.status_code == 0)
        .map(|p| {
            vec![
                p.address.clone(),
                p.status.clone(),
                p.crawl_depth.to_string(),
                p.discovery.label().to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn redirects_table(crawl: &Crawl, to_error: bool) -> Rows {
    let columns = vec![
        "Address".into(),
        "Status Code".into(),
        "Redirect URL".into(),
        "Redirect Type".into(),
        "Redirect URL Status".into(),
        "Redirect URL Indexability".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.redirect_url.is_some())
        .filter(|p| {
            if !to_error {
                return true;
            }
            p.redirect_url
                .as_ref()
                .and_then(|t| crawl.by_url(t))
                .map(|t| !(200..300).contains(&t.status_code))
                .unwrap_or(true)
        })
        .map(|p| {
            let target = p.redirect_url.as_ref().and_then(|t| crawl.by_url(t));
            vec![
                p.address.clone(),
                p.status_code.to_string(),
                p.redirect_url.clone().unwrap_or_default(),
                p.redirect_type.clone().unwrap_or_default(),
                target
                    .map(|t| t.status_code.to_string())
                    .unwrap_or_default(),
                target
                    .map(|t| t.indexability.label().to_string())
                    .unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn chains_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Chain".into(),
        "Length".into(),
        "Final URL".into(),
        "Final Status".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.redirect_chain.len() > 2)
        .map(|p| {
            let final_url = p.redirect_chain.last().cloned().unwrap_or_default();
            let target = crawl.by_url(&final_url);
            vec![
                p.address.clone(),
                p.redirect_chain.join(" -> "),
                p.redirect_chain.len().to_string(),
                final_url,
                target
                    .map(|t| t.status_code.to_string())
                    .unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

enum HreflangFilter {
    All,
    MissingReturn,
    InconsistentReturn,
    NoindexReturn,
    NonCanonicalReturn,
}

fn hreflang_table(crawl: &Crawl, filter: HreflangFilter) -> Rows {
    let columns = vec![
        "Address".into(),
        "Hreflang".into(),
        "Hreflang URL".into(),
        "Hreflang Source".into(),
        "Return Links".into(),
        "Target Status".into(),
        "Target Indexability".into(),
        "Target Canonical".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for h in &p.hreflang {
            let target = crawl.by_url(&h.url);
            let returns = target
                .map(|t| {
                    t.hreflang.iter().any(|back| {
                        back.url == p.address
                            || back.url.trim_end_matches('/') == p.address.trim_end_matches('/')
                    })
                })
                .unwrap_or(false);
            let include = match filter {
                HreflangFilter::All => true,
                HreflangFilter::MissingReturn => !returns,
                HreflangFilter::InconsistentReturn => {
                    returns && !target_lang_matches(target, p, &h.lang)
                }
                HreflangFilter::NoindexReturn => target
                    .map(|t| t.indexability == Indexability::NonIndexable)
                    .unwrap_or(false),
                HreflangFilter::NonCanonicalReturn => target
                    .map(|t| t.canonical().map(|c| c != t.address).unwrap_or(false))
                    .unwrap_or(false),
            };
            if !include {
                continue;
            }
            rows.push(vec![
                p.address.clone(),
                h.lang.clone(),
                h.url.clone(),
                h.source.clone(),
                if returns { "True" } else { "False" }.into(),
                target
                    .map(|t| t.status_code.to_string())
                    .unwrap_or_default(),
                target
                    .map(|t| t.indexability.label().to_string())
                    .unwrap_or_default(),
                target
                    .and_then(|t| t.canonical().map(|c| c.to_string()))
                    .unwrap_or_default(),
            ]);
        }
    }
    (columns, rows)
}

fn target_lang_matches(target: Option<&Page>, source: &Page, lang: &str) -> bool {
    let Some(target) = target else { return false };
    target
        .hreflang
        .iter()
        .find(|h| h.url == source.address)
        .map(|h| h.lang.eq_ignore_ascii_case(lang))
        .unwrap_or(false)
}

enum ImageProblem {
    MissingAltText,
    MissingAltAttribute,
    MissingEither,
    MissingTitle,
    Oversized,
    AltTooLong,
    IncorrectlySized,
}

fn image_table(crawl: &Crawl, problem: ImageProblem) -> Rows {
    let columns = vec![
        "Address".into(),
        "Image URL".into(),
        "Alt Text".into(),
        "Image Title".into(),
        "Status Code".into(),
        "Size (Bytes)".into(),
        "Width".into(),
        "Height".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for img in &p.images {
            let include = match problem {
                ImageProblem::MissingAltText => img
                    .alt
                    .as_deref()
                    .map(|a| a.trim().is_empty())
                    .unwrap_or(false),
                ImageProblem::MissingAltAttribute => img.alt.is_none(),
                ImageProblem::MissingEither => img
                    .alt
                    .as_deref()
                    .map(|a| a.trim().is_empty())
                    .unwrap_or(true),
                ImageProblem::MissingTitle => img
                    .title
                    .as_deref()
                    .map(|t| t.trim().is_empty())
                    .unwrap_or(true),
                ImageProblem::Oversized => img.size_bytes.unwrap_or(0) > 100_000,
                ImageProblem::AltTooLong => {
                    img.alt.as_deref().map(|a| a.chars().count()).unwrap_or(0) > 100
                }
                ImageProblem::IncorrectlySized => match (img.width, img.display_width) {
                    (Some(w), Some(d)) => w != d,
                    _ => false,
                },
            };
            if !include {
                continue;
            }
            let page = crawl.by_url(&img.src);
            rows.push(vec![
                p.address.clone(),
                img.src.clone(),
                img.alt.clone().unwrap_or_default(),
                img.title.clone().unwrap_or_default(),
                img.status_code
                    .or_else(|| page.map(|x| x.status_code))
                    .map(|s| s.to_string())
                    .unwrap_or_default(),
                img.size_bytes
                    .or_else(|| page.and_then(|x| x.size_bytes))
                    .map(|s| s.to_string())
                    .unwrap_or_default(),
                img.width.map(|w| w.to_string()).unwrap_or_default(),
                img.height.map(|h| h.to_string()).unwrap_or_default(),
            ]);
        }
    }
    (columns, rows)
}

fn insecure_forms_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Form Action".into(),
        "Method".into(),
        "Has Password".into(),
        "Inputs".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for f in &p.forms {
            if !f.insecure && p.is_https {
                continue;
            }
            rows.push(vec![
                p.address.clone(),
                f.action.clone(),
                f.method.clone(),
                if f.has_password { "True" } else { "False" }.into(),
                f.inputs.to_string(),
            ]);
        }
    }
    (columns, rows)
}

fn cookies_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Cookie".into(),
        "Name".into(),
        "Value".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for c in &p.cookies {
            let (name, value) = c.split_once('=').unwrap_or((c.as_str(), ""));
            rows.push(vec![
                p.address.clone(),
                c.clone(),
                name.trim().to_string(),
                value.trim().to_string(),
            ]);
        }
    }
    (columns, rows)
}

fn headers_table(crawl: &Crawl) -> Rows {
    let columns = vec!["Address".into(), "Header".into(), "Value".into()];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for (k, v) in &p.http_headers {
            rows.push(vec![p.address.clone(), k.clone(), v.clone()]);
        }
    }
    (columns, rows)
}

fn custom_extraction_table(crawl: &Crawl, cfg: &SpiderConfig) -> Rows {
    let mut columns = vec!["Address".into()];
    for ce in &cfg.custom_extraction {
        columns.push(if ce.name.is_empty() {
            ce.expression.clone()
        } else {
            ce.name.clone()
        });
    }
    let mut rows = Vec::new();
    for p in crawl.pages.iter().filter(|p| p.kind == ContentKind::Html) {
        let mut row = vec![p.address.clone()];
        for ce in &cfg.custom_extraction {
            let key = if ce.name.is_empty() {
                ce.expression.clone()
            } else {
                ce.name.clone()
            };
            row.push(p.extraction.get(&key).cloned().unwrap_or_default());
        }
        rows.push(row);
    }
    (columns, rows)
}

fn segments_table(crawl: &Crawl) -> Rows {
    let mut names: BTreeSet<&str> = BTreeSet::new();
    for p in &crawl.pages {
        for s in &p.segments {
            names.insert(s.as_str());
        }
    }
    let mut columns = vec!["Address".into()];
    for n in &names {
        columns.push((*n).to_string());
    }
    let rows = crawl
        .pages
        .iter()
        .filter(|p| !p.segments.is_empty())
        .map(|p| {
            let mut row = vec![p.address.clone()];
            for n in &names {
                row.push(if p.segments.iter().any(|s| s == n) {
                    "True".to_string()
                } else {
                    "False".to_string()
                });
            }
            row
        })
        .collect();
    (columns, rows)
}

fn semantic_similarity_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Semantic Similarity Score".into(),
        "Closest Semantically Similar Address".into(),
        "No. Semantically Similar".into(),
        "Semantic Relevance Score".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter_map(|p| p.ai.as_ref().map(|a| (p, a)))
        .map(|(p, a)| {
            vec![
                p.address.clone(),
                a.semantic_similarity
                    .map(|s| format!("{s:.4}"))
                    .unwrap_or_default(),
                a.closest_similar.clone().unwrap_or_default(),
                a.semantically_similar_count.to_string(),
                a.relevance_score
                    .map(|s| format!("{s:.4}"))
                    .unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn orphan_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Source".into(),
        "Crawl Depth".into(),
        "Indexability".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| {
            p.is_internal
                && p.kind == ContentKind::Html
                && p.unique_inlinks == 0
                && p.discovery != crate::model::Discovery::Start
        })
        .map(|p| {
            vec![
                p.address.clone(),
                p.discovery.label().to_string(),
                p.crawl_depth.to_string(),
                p.indexability.label().to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn serp_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Title".into(),
        "Title Length".into(),
        "Title Pixel Width".into(),
        "Meta Description".into(),
        "Meta Description Length".into(),
        "Meta Description Pixel Width".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.kind == ContentKind::Html)
        .map(|p| {
            let title = p.title().unwrap_or("");
            let desc = p
                .meta_descriptions
                .first()
                .map(|d| d.as_str())
                .unwrap_or("");
            vec![
                p.address.clone(),
                title.to_string(),
                title.chars().count().to_string(),
                p.title_width.map(|w| w.to_string()).unwrap_or_default(),
                desc.to_string(),
                desc.chars().count().to_string(),
                p.meta_description_width
                    .map(|w| w.to_string())
                    .unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn language_errors_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Spelling Errors".into(),
        "Grammar Errors".into(),
        "Total Language Errors".into(),
        "Language".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.spelling_errors.unwrap_or(0) + p.grammar_errors.unwrap_or(0) > 0)
        .map(|p| {
            let spelling = p.spelling_errors.unwrap_or(0);
            let grammar = p.grammar_errors.unwrap_or(0);
            let total = p
                .total_language_errors
                .unwrap_or_else(|| spelling.saturating_add(grammar));
            vec![
                p.address.clone(),
                spelling.to_string(),
                grammar.to_string(),
                total.to_string(),
                p.language.clone().unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn language_summary_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Language".into(),
        "URLs".into(),
        "Pages With Errors".into(),
        "Spelling Errors".into(),
        "Grammar Errors".into(),
    ];
    let mut by_lang: BTreeMap<String, (u32, u32, u32, u32)> = BTreeMap::new();
    for p in crawl.pages.iter().filter(|p| p.kind == ContentKind::Html) {
        let lang = p.language.clone().unwrap_or_else(|| "unknown".into());
        let entry = by_lang.entry(lang).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        let spelling = p.spelling_errors.unwrap_or(0);
        let grammar = p.grammar_errors.unwrap_or(0);
        if spelling + grammar > 0 {
            entry.1 += 1;
        }
        entry.2 += spelling;
        entry.3 += grammar;
    }
    let rows = by_lang
        .into_iter()
        .map(|(lang, (urls, with_errors, spelling, grammar))| {
            vec![
                lang,
                urls.to_string(),
                with_errors.to_string(),
                spelling.to_string(),
                grammar.to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn duplicate_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Duplicate Group".into(),
        "Address".into(),
        "Hash".into(),
        "Word Count".into(),
        "Title 1".into(),
    ];
    let mut rows = Vec::new();
    for (i, (hash, urls)) in dashboard::duplicate_groups(crawl).iter().enumerate() {
        for url in urls {
            let page = crawl.by_url(url);
            rows.push(vec![
                (i + 1).to_string(),
                url.clone(),
                hash.clone(),
                page.and_then(|p| p.word_count)
                    .map(|w| w.to_string())
                    .unwrap_or_default(),
                page.and_then(|p| p.title().map(|t| t.to_string()))
                    .unwrap_or_default(),
            ]);
        }
    }
    (columns, rows)
}

fn near_duplicate_table(crawl: &Crawl) -> Rows {
    let columns = vec![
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
    (columns, rows)
}

fn accessibility_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Violation".into(),
        "Axe Rule".into(),
        "Priority".into(),
        "Affected Elements".into(),
        "Count".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        for (key, selectors) in &p.axe {
            let info = spec::issue(key);
            rows.push(vec![
                p.address.clone(),
                spec::filter_label(key),
                crate::accessibility::axe_rule_id(key)
                    .unwrap_or("")
                    .to_string(),
                info.map(|i| i.priority.clone()).unwrap_or_default(),
                selectors.join(" | "),
                selectors.len().to_string(),
            ]);
        }
    }
    (columns, rows)
}

fn javascript_errors_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Errors".into(),
        "Warnings".into(),
        "Info".into(),
        "Error Count".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter_map(|p| p.js.as_ref().map(|j| (p, j)))
        .filter(|(_, j)| !j.errors.is_empty() || !j.warnings.is_empty())
        .map(|(p, j)| {
            vec![
                p.address.clone(),
                j.errors.join(" | "),
                j.warnings.join(" | "),
                j.info.join(" | "),
                j.errors.len().to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn structured_data_table(crawl: &Crawl, detailed: bool) -> Rows {
    let columns = if detailed {
        vec![
            "Address".into(),
            "Types".into(),
            "Rich Result Features".into(),
            "Parse Errors".into(),
            "Raw Blocks".into(),
        ]
    } else {
        vec![
            "Address".into(),
            "Types".into(),
            "Rich Result Features".into(),
        ]
    };
    let rows = crawl
        .pages
        .iter()
        .filter(|p| !p.structured_data_types.is_empty())
        .map(|p| {
            let mut row = vec![
                p.address.clone(),
                p.structured_data_types.join(", "),
                p.sd_google_features.join(", "),
            ];
            if detailed {
                row.push(p.sd_parse_errors.to_string());
                row.push(p.structured_data_raw.len().to_string());
            }
            row
        })
        .collect();
    (columns, rows)
}

fn structured_data_errors_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Parse Errors".into(),
        "Types".into(),
        "Raw Blocks".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.sd_parse_errors > 0)
        .map(|p| {
            vec![
                p.address.clone(),
                p.sd_parse_errors.to_string(),
                p.structured_data_types.join(", "),
                p.structured_data_raw.len().to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

fn pagespeed_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Opportunity".into(),
        "Audit ID".into(),
        "Display Value".into(),
        "Score".into(),
        "Savings (ms)".into(),
        "Savings (bytes)".into(),
    ];
    let mut rows = Vec::new();
    for p in &crawl.pages {
        let Some(psi) = p.psi.as_ref() else { continue };
        for opp in &psi.opportunities {
            rows.push(vec![
                p.address.clone(),
                opp.title.clone(),
                opp.id.clone(),
                opp.display_value.clone().unwrap_or_default(),
                opp.score.map(|s| format!("{s:.2}")).unwrap_or_default(),
                opp.savings_ms
                    .map(|s| format!("{s:.0}"))
                    .unwrap_or_default(),
                opp.savings_bytes
                    .map(|s| format!("{s:.0}"))
                    .unwrap_or_default(),
            ]);
        }
    }
    (columns, rows)
}

fn url_inspection_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Verdict".into(),
        "Coverage State".into(),
        "Google Canonical".into(),
        "User Canonical".into(),
        "Crawled As".into(),
        "Last Crawl".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| {
            p.extraction.contains_key("GSC Coverage State")
                || p.extraction.contains_key("GSC Verdict")
        })
        .map(|p| {
            vec![
                p.address.clone(),
                p.extraction.get("GSC Verdict").cloned().unwrap_or_default(),
                p.extraction
                    .get("GSC Coverage State")
                    .cloned()
                    .unwrap_or_default(),
                p.extraction
                    .get("GSC Google Canonical")
                    .cloned()
                    .unwrap_or_default(),
                p.extraction
                    .get("GSC User Canonical")
                    .cloned()
                    .unwrap_or_default(),
                p.extraction
                    .get("GSC Crawled As")
                    .cloned()
                    .unwrap_or_default(),
                p.extraction
                    .get("GSC Last Crawl")
                    .cloned()
                    .unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn links_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Type".into(),
        "From".into(),
        "To".into(),
        "Anchor Text".into(),
        "Alt Text".into(),
        "Status Code".into(),
        "Follow".into(),
        "Target".into(),
        "Rel".into(),
    ];
    let rows = crawl
        .links
        .iter()
        .map(|l| {
            let target = crawl.by_url(&l.to);
            vec![
                l.link_type.clone(),
                l.from.clone(),
                l.to.clone(),
                l.anchor.clone().unwrap_or_default(),
                l.alt.clone().unwrap_or_default(),
                target
                    .map(|p| p.status_code.to_string())
                    .unwrap_or_default(),
                if l.follow { "True" } else { "False" }.into(),
                l.target.clone().unwrap_or_default(),
                l.rel.clone().unwrap_or_default(),
            ]
        })
        .collect();
    (columns, rows)
}

fn canonicals_table(crawl: &Crawl) -> Rows {
    let columns = vec![
        "Address".into(),
        "Canonical".into(),
        "Indexability".into(),
        "Indexability Status".into(),
        "Canonical Status".into(),
        "Unique Inlinks".into(),
    ];
    let rows = crawl
        .pages
        .iter()
        .filter(|p| p.canonical().is_some())
        .map(|p| {
            let canonical = p.canonical().unwrap_or("");
            let target = crawl.by_url(canonical);
            vec![
                p.address.clone(),
                canonical.to_string(),
                p.indexability.label().to_string(),
                p.indexability_status.clone().unwrap_or_default(),
                target
                    .map(|t| t.status_code.to_string())
                    .unwrap_or_default(),
                p.unique_inlinks.to_string(),
            ]
        })
        .collect();
    (columns, rows)
}

/// The comparison overview: a side-by-side page for the two crawls a link comparison needs.
///
/// `crawldiffoverview` is the Spider's report for `--crawl-comparison`, so it takes both
/// crawls rather than one. It lists the metrics an operator checks after a change (URLs,
/// issues by severity) next to each other with the delta, and then the per-URL rows from the
/// comparison itself.
pub fn crawl_diff(previous: &Crawl, current: &Crawl, out_dir: &Path) -> Result<PathBuf, String> {
    let diff = crate::diff::compare(previous, current);
    let file = out_dir.join("crawl_diff_overview.html");

    let esc = |v: &str| {
        v.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };

    let metric = |label: &str, before: u64, after: u64| {
        let delta = after as i64 - before as i64;
        format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"{}\">{:+}</td></tr>",
            esc(label),
            before,
            after,
            if delta == 0 {
                "same"
            } else if delta > 0 {
                "up"
            } else {
                "down"
            },
            delta
        )
    };

    let issues = |c: &Crawl| c.issue_counts().values().sum::<u32>() as u64;
    let severity = |c: &Crawl, level: &str| {
        c.issue_counts()
            .iter()
            .filter(|(k, _)| {
                crate::spec::issue(k)
                    .map(|i| i.priority.eq_ignore_ascii_case(level))
                    .unwrap_or(false)
            })
            .map(|(_, v)| *v as u64)
            .sum::<u64>()
    };

    let mut rows = String::new();
    rows += &metric(
        "URLs",
        previous.pages.len() as u64,
        current.pages.len() as u64,
    );
    rows += &metric("Issues", issues(previous), issues(current));
    rows += &metric(
        "High priority",
        severity(previous, "HIGH"),
        severity(current, "HIGH"),
    );
    rows += &metric(
        "Medium priority",
        severity(previous, "MEDIUM"),
        severity(current, "MEDIUM"),
    );
    rows += &metric(
        "Low priority",
        severity(previous, "LOW"),
        severity(current, "LOW"),
    );
    rows += &metric("URLs added", 0, diff.added.len() as u64);
    rows += &metric("URLs removed", 0, diff.removed.len() as u64);
    rows += &metric("URLs changed", 0, diff.changed.len() as u64);

    let mut url_rows = String::new();
    for a in &diff.added {
        url_rows += &format!(
            "<tr class=\"added\"><td>Added</td><td colspan=\"3\">{}</td></tr>",
            esc(a)
        );
    }
    for r in &diff.removed {
        url_rows += &format!(
            "<tr class=\"removed\"><td>Removed</td><td colspan=\"3\">{}</td></tr>",
            esc(r)
        );
    }
    for c in &diff.changed {
        url_rows += &format!(
            "<tr class=\"changed\"><td>Changed</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&c.address),
            // The status change reads better inline as "before → after".
            esc(&format!("{} &rarr; {}", c.status_before, c.status_after)),
            esc(&c.fields.join(", "))
        );
    }

    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Crawl comparison</title>
<style>
body{{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;margin:2rem;color:#1f2933}}
h1{{font-size:1.5rem;margin:0 0 .25rem}}p.meta{{color:#616e7c;margin:0 0 1.5rem}}
table{{border-collapse:collapse;width:100%;margin-bottom:2rem}}
th,td{{text-align:left;padding:.5rem .75rem;border-bottom:1px solid #e4e7eb}}
th{{background:#f5f7fa;font-weight:600}}
.up{{color:#b44d12}}.down{{color:#1a7f5a}}.same{{color:#616e7c}}
tr.added td:first-child{{color:#1a7f5a}}tr.removed td:first-child{{color:#b42318}}
</style></head><body>
<h1>Crawl comparison</h1>
<p class=\"meta\">Previous: {} &middot; Current: {} &middot; {} unchanged</p>
<table><thead><tr><th>Metric</th><th>Previous</th><th>Current</th><th>Change</th></tr></thead>
<tbody>{}</tbody></table>
<h2>URL differences</h2>
<table><thead><tr><th>Change</th><th>Address</th><th>Status before</th><th>Status after / fields</th></tr></thead>
<tbody>{}</tbody></table>
</body></html>",
        esc(&diff.previous_started),
        esc(&diff.current_started),
        diff.unchanged,
        rows,
        url_rows
    );
    std::fs::write(&file, html).map_err(|e| e.to_string())?;
    Ok(file)
}

fn overview_rows(crawl: &Crawl, cfg: &SpiderConfig) -> Rows {
    let columns = vec!["Metric".to_string(), "Value".to_string()];
    let m = &crawl.meta;
    let counts = crawl.issue_counts_for(cfg);
    let total_issues: u32 = counts.values().sum();
    let rows = vec![
        vec!["Start URLs".into(), m.start_urls.join(", ")],
        vec!["Mode".into(), m.mode.clone()],
        vec!["Started".into(), m.started_at.clone()],
        vec!["Finished".into(), m.finished_at.clone().unwrap_or_default()],
        vec!["Duration (ms)".into(), m.duration_ms.to_string()],
        vec!["URLs Encountered".into(), m.urls_encountered.to_string()],
        vec!["URLs Crawled".into(), m.urls_crawled.to_string()],
        vec!["Internal URLs".into(), m.internal_urls.to_string()],
        vec!["External URLs".into(), m.external_urls.to_string()],
        vec!["Indexable URLs".into(), m.indexable_urls.to_string()],
        vec![
            "Non-Indexable URLs".into(),
            m.non_indexable_urls.to_string(),
        ],
        vec!["Blocked Internal".into(), m.blocked_internal.to_string()],
        vec!["Blocked External".into(), m.blocked_external.to_string()],
        vec!["Total Size (bytes)".into(), m.total_size_bytes.to_string()],
        vec!["Issues (URL hits)".into(), total_issues.to_string()],
        vec!["Issue Types".into(), counts.len().to_string()],
        vec![
            "HTML Pages".into(),
            crawl
                .pages
                .iter()
                .filter(|p| p.kind == ContentKind::Html)
                .count()
                .to_string(),
        ],
        vec!["Sitemaps".into(), crawl.sitemaps.len().to_string()],
        vec!["Viewport".into(), m.viewport.clone()],
        vec!["Tool Version".into(), m.version.clone()],
    ];
    (columns, rows)
}

pub fn generate_many(
    crawl: &Crawl,
    cfg: &SpiderConfig,
    names: &[String],
    format: OutFormat,
    out_dir: &Path,
) -> Vec<(String, Result<PathBuf, String>)> {
    names
        .iter()
        .map(|n| (n.clone(), generate(crawl, cfg, n, format, out_dir)))
        .collect()
}

pub fn visual_report(crawl: &Crawl, cfg: &SpiderConfig, out_dir: &Path) -> Result<PathBuf, String> {
    generate(crawl, cfg, "crawloverview", OutFormat::Html, out_dir)
}
