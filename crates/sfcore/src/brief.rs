//! The "copy brief": a complete, deterministic prompt an AI agent can act on, built from
//! the crawl itself, plus a structured JSON form for tooling.

use crate::config::SpiderConfig;
use crate::dashboard;
use crate::model::{ContentKind, Crawl, Indexability};
use crate::spec;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Brief {
    pub markdown: String,
    pub json: serde_json::Value,
}

struct IssueGroup {
    name: String,
    tab: String,
    severity: String,
    priority: String,
    count: u32,
    pct: f64,
    description: String,
    tip: String,
    examples: Vec<String>,
}

fn issue_groups(crawl: &Crawl, cfg: &SpiderConfig) -> Vec<IssueGroup> {
    let total = crawl.pages.len().max(1) as f64;
    let mut groups: Vec<IssueGroup> = crawl
        .issue_counts_for(cfg)
        .into_iter()
        .filter_map(|(key, count)| {
            let info = spec::issue(&key)?;
            let examples = crawl
                .pages
                .iter()
                .filter(|p| p.issues.iter().any(|i| i == &key))
                .take(3)
                .map(|p| p.address.clone())
                .collect();
            Some(IssueGroup {
                name: spec::issue_label(&key, Some(cfg)),
                tab: info.tab.clone(),
                severity: cfg.issue_severity(&key, &info.severity).to_string(),
                priority: cfg.issue_priority(&key, &info.priority).to_string(),
                count,
                pct: count as f64 / total * 100.0,
                description: info.description.clone(),
                tip: info.tip.clone(),
                examples,
            })
        })
        .collect();
    groups.sort_by(|a, b| {
        rank(&b.priority)
            .cmp(&rank(&a.priority))
            .then(b.count.cmp(&a.count))
    });
    groups
}

fn rank(p: &str) -> u8 {
    match p {
        "HIGH" => 3,
        "MEDIUM" => 2,
        "LOW" => 1,
        _ => 0,
    }
}

pub fn build(crawl: &Crawl, cfg: &SpiderConfig) -> Brief {
    let site = crawl
        .meta
        .start_urls
        .first()
        .cloned()
        .unwrap_or_else(|| crawl.meta.name.clone());
    let groups = issue_groups(crawl, cfg);
    let total_issues: u32 = crawl.issue_counts_for(cfg).values().sum();
    let html_pages: Vec<_> = crawl
        .pages
        .iter()
        .filter(|p| p.kind == ContentKind::Html && p.is_internal)
        .collect();
    let indexable = html_pages
        .iter()
        .filter(|p| p.indexability == Indexability::Indexable)
        .count();
    let non_indexable = html_pages
        .iter()
        .filter(|p| p.indexability == Indexability::NonIndexable)
        .count();
    let mut status_buckets: BTreeMap<String, u32> = BTreeMap::new();
    for p in &crawl.pages {
        let key = if p.status_code == 0 {
            "No Response".to_string()
        } else {
            format!("{}xx", p.status_code / 100)
        };
        *status_buckets.entry(key).or_insert(0) += 1;
    }
    let dup_groups = dashboard::duplicate_groups(crawl);
    // An orphan is a URL the crawl reached without a link to it - from a sitemap, or from a
    // canonical, hreflang or pagination annotation - so nothing on the site points at it.
    //
    // Counting "zero inlinks" alone made every start URL an orphan, since nothing links to the
    // URL the crawl begins from. It also ignored how the page was found, so a start URL passed
    // on the command line was reported as unlinked.
    let orphans: Vec<&crate::model::Page> = crawl
        .pages
        .iter()
        .filter(|p| {
            p.is_internal
                && p.kind == ContentKind::Html
                && p.unique_inlinks == 0
                && matches!(
                    p.discovery,
                    crate::model::Discovery::Sitemap
                        | crate::model::Discovery::Canonical
                        | crate::model::Discovery::Hreflang
                        | crate::model::Discovery::Pagination
                        | crate::model::Discovery::Amp
                        | crate::model::Discovery::Robots
                )
        })
        .collect();
    let missing_title = groups
        .iter()
        .find(|g| g.name == "Missing" && g.tab == "page_titles");
    let deep: Vec<_> = crawl
        .pages
        .iter()
        .filter(|p| p.is_internal && p.crawl_depth > cfg.high_crawl_depth as i32)
        .collect();
    let (words, bytes) = dashboard::content_totals(crawl);
    let top_words = dashboard::keyword_cloud(crawl, 12);
    let avg_words = if html_pages.is_empty() {
        0.0
    } else {
        html_pages
            .iter()
            .map(|p| p.word_count.unwrap_or(0) as f64)
            .sum::<f64>()
            / html_pages.len() as f64
    };

    let mut md = String::new();
    let _ = writeln!(md, "# SEO Crawl Brief — {site}");
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "Crawl of **{site}** in **{}** mode, started {}, finished {} ({} s). {} URLs encountered, {} internal, {} external.",
        crawl.meta.mode,
        crawl.meta.started_at,
        crawl.meta.finished_at.clone().unwrap_or_else(|| "—".into()),
        crawl.meta.duration_ms / 1000,
        crawl.meta.urls_encountered,
        crawl.meta.internal_urls,
        crawl.meta.external_urls
    );
    let _ = writeln!(md);

    // ---------- headline ----------
    let _ = writeln!(md, "## Headline");
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "- **HTML pages**: {} ({} indexable, {} non-indexable)",
        html_pages.len(),
        indexable,
        non_indexable
    );
    let high_count = groups.iter().filter(|g| g.priority == "HIGH").count();
    let _ = writeln!(
        md,
        "- **Issues found**: {} URL hits across {} issue types ({} high priority types)",
        total_issues,
        groups.len(),
        high_count
    );
    let _ = writeln!(
        md,
        "- **Response codes**: {}",
        status_buckets
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        md,
        "- **Content**: {} words across HTML pages (avg {:.0} words/page), {:.1} MB HTML transferred",
        words,
        avg_words,
        bytes as f64 / 1_000_000.0
    );
    let _ = writeln!(
        md,
        "- **Internal linking**: {} URLs with zero inlinks, {} URLs deeper than {} clicks",
        orphans.len(),
        deep.len(),
        cfg.high_crawl_depth
    );
    let _ = writeln!(
        md,
        "- **Duplicates**: {} exact duplicate groups, {} near-duplicate URLs",
        dup_groups.len(),
        crawl
            .pages
            .iter()
            .filter(|p| p.near_duplicates_count > 0)
            .count()
    );
    if let Some(mt) = missing_title {
        let _ = writeln!(
            md,
            "- **Missing titles**: {} pages ({:.1}% of the crawl)",
            mt.count, mt.pct
        );
    }
    let _ = writeln!(md);

    // ---------- priority issues ----------
    let _ = writeln!(md, "## Priority issues");
    let _ = writeln!(md);
    let mut written = 0;
    for g in groups.iter().filter(|g| g.priority == "HIGH") {
        if written >= 12 {
            break;
        }
        written += 1;
        let _ = writeln!(md, "### {} — {} URLs ({:.1}%)", g.name, g.count, g.pct);
        let _ = writeln!(
            md,
            "`{}` · {} tab · {}",
            severity_code(&g.severity),
            g.tab,
            g.priority
        );
        let _ = writeln!(md);
        if !g.description.is_empty() {
            let _ = writeln!(md, "{}", first_sentences(&g.description, 2));
            let _ = writeln!(md);
        }
        if !g.examples.is_empty() {
            let _ = writeln!(md, "Examples:");
            for e in &g.examples {
                let _ = writeln!(md, "- `{e}`");
            }
            let _ = writeln!(md);
        }
        if !g.tip.is_empty() {
            let _ = writeln!(md, "**Fix**: {}", first_sentences(&g.tip, 2));
            let _ = writeln!(md);
        }
    }
    if written == 0 {
        let _ = writeln!(md, "No high-priority issues were found in this crawl.");
        let _ = writeln!(md);
    }

    // ---------- medium / opportunity ----------
    let med: Vec<&IssueGroup> = groups
        .iter()
        .filter(|g| g.priority == "MEDIUM" || g.severity == "WARNING")
        .take(10)
        .collect();
    if !med.is_empty() {
        let _ = writeln!(md, "## Warnings worth fixing");
        let _ = writeln!(md);
        let _ = writeln!(md, "| Issue | Tab | URLs | % |");
        let _ = writeln!(md, "|---|---|---|---|");
        for g in med {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {:.1}% |",
                g.name, g.tab, g.count, g.pct
            );
        }
        let _ = writeln!(md);
    }

    // ---------- structure ----------
    let _ = writeln!(md, "## Site structure");
    let _ = writeln!(md);
    let mut depths: BTreeMap<i32, u32> = BTreeMap::new();
    for p in &html_pages {
        *depths.entry(p.crawl_depth).or_insert(0) += 1;
    }
    let _ = writeln!(
        md,
        "- Depth distribution: {}",
        depths
            .iter()
            .map(|(d, c)| format!("{d}: {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if !orphans.is_empty() {
        let _ = writeln!(md, "- Orphan / unlinked URLs ({}):", orphans.len());
        for p in orphans.iter().take(10) {
            let _ = writeln!(md, "  - `{}`", p.address);
        }
    }
    let _ = writeln!(
        md,
        "- Top terms in titles and H1s: {}",
        top_words
            .iter()
            .map(|(w, c)| format!("{w} ({c})"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(md);

    // ---------- sitemaps & canonical ----------
    let _ = writeln!(md, "## Canonicals, sitemaps and indexation");
    let _ = writeln!(md);
    let canon_missing = html_pages
        .iter()
        .filter(|p| p.canonical().is_none())
        .count();
    let canonicalised = html_pages
        .iter()
        .filter(|p| p.indexability_status.as_deref() == Some("Canonicalised"))
        .count();
    let noindex = html_pages
        .iter()
        .filter(|p| p.indexability_status.as_deref() == Some("noindex"))
        .count();
    let in_sitemap = html_pages.iter().filter(|p| p.in_sitemap).count();
    let _ = writeln!(md, "- Pages without a canonical: {canon_missing}");
    let _ = writeln!(md, "- Canonicalised to another URL: {canonicalised}");
    let _ = writeln!(md, "- Noindex: {noindex}");
    let _ = writeln!(md, "- Indexable pages present in a sitemap: {in_sitemap}");
    let _ = writeln!(md, "- Sitemaps crawled: {}", crawl.sitemaps.len());
    let _ = writeln!(md);

    // ---------- pagespeed ----------
    let psi_pages: Vec<_> = crawl.pages.iter().filter(|p| p.psi.is_some()).collect();
    if !psi_pages.is_empty() {
        let _ = writeln!(md, "## PageSpeed");
        let _ = writeln!(md);
        let mut scores: Vec<f64> = psi_pages
            .iter()
            .filter_map(|p| p.psi.as_ref().and_then(|s| s.performance_score))
            .collect();
        scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median = if scores.is_empty() {
            0.0
        } else {
            scores[scores.len() / 2]
        };
        let _ = writeln!(
            md,
            "- {} URLs tested, median performance score {:.0}",
            psi_pages.len(),
            median
        );
        let failed: Vec<_> = psi_pages
            .iter()
            .filter(|p| {
                p.psi
                    .as_ref()
                    .map(|s| s.cwv_assessment.clone())
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .contains("fail")
            })
            .collect();
        let _ = writeln!(md, "- {} URLs fail Core Web Vitals", failed.len());
        let _ = writeln!(md);
    }

    // ---------- plan ----------
    let _ = writeln!(md, "## Recommended plan (agent-ready)");
    let _ = writeln!(md);
    let mut step = 1;
    for g in groups.iter().filter(|g| g.priority == "HIGH").take(8) {
        let _ = writeln!(
            md,
            "{}. Fix **{}** ({} URLs). {}",
            step,
            g.name,
            g.count,
            if g.tip.is_empty() {
                String::new()
            } else {
                first_sentences(&g.tip, 1)
            }
        );
        step += 1;
    }
    if !orphans.is_empty() {
        let _ = writeln!(
            md,
            "{}. Link the {} orphan URLs from relevant hub pages or add them to navigation.",
            step,
            orphans.len()
        );
        step += 1;
    }
    if canon_missing > 0 {
        let _ = writeln!(
            md,
            "{step}. Add self-referencing canonicals to {canon_missing} pages."
        );
        step += 1;
    }
    if !dup_groups.is_empty() {
        let _ = writeln!(
            md,
            "{step}. Resolve {} duplicate content groups (canonicalise, merge or rewrite).",
            dup_groups.len()
        );
        step += 1;
    }
    let _ = writeln!(
        md,
        "{step}. Re-crawl and diff against this crawl to confirm each fix changed what it should."
    );
    let _ = writeln!(md);

    // ---------- copy prompt ----------
    let _ = writeln!(md, "## Prompt");
    let _ = writeln!(md);
    let _ = writeln!(md, "```text");
    let _ = writeln!(
        md,
        "You are an SEO engineer. Below is a crawl brief for {site}. Work through the priority issues in order, propose concrete page-level or template-level fixes, and state how to verify each one. Do not invent metrics: everything you need is in this brief. If you need per-URL data, ask for the NDJSON export of the relevant tab (Internal, Links, Canonicals, Hreflang) or call the MCP tools sf_url_info / sf_url_links / sf_export_seo_element_urls."
    );
    let _ = writeln!(md, "```");
    let _ = writeln!(md);

    // ---------- machine block ----------
    let json = serde_json::json!({
        "site": site,
        "mode": crawl.meta.mode,
        "startedAt": crawl.meta.started_at,
        "finishedAt": crawl.meta.finished_at,
        "urls": crawl.meta.urls_encountered,
        "internalUrls": crawl.meta.internal_urls,
        "externalUrls": crawl.meta.external_urls,
        "indexable": indexable,
        "nonIndexable": non_indexable,
        "issues": groups.iter().map(|g| serde_json::json!({
            "name": g.name,
            "tab": g.tab,
            "severity": g.severity,
            "priority": g.priority,
            "urls": g.count,
            "pct": g.pct,
            "description": g.description,
            "tip": g.tip,
            "examples": g.examples,
        })).collect::<Vec<_>>(),
        "statusBuckets": status_buckets,
        "orphans": orphans.iter().take(50).map(|p| p.address.clone()).collect::<Vec<_>>(),
        "duplicateGroups": dup_groups.len(),
        "sitemaps": crawl.sitemaps.len(),
        "pagespeed": {
            "tested": psi_pages.len(),
        },
        "prompt": format!("You are an SEO engineer. Fix the priority issues in this crawl brief for {site} in order, with concrete page-level or template-level changes and a verification step for each. Source data: this brief and the crawl exports (Internal, Links, Canonicals, Hreflang). Tools: sf_url_info, sf_url_links, sf_export_seo_element_urls."),
    });

    Brief { markdown: md, json }
}

fn severity_code(s: &str) -> &'static str {
    match s {
        "ISSUE" => "ERROR",
        "WARNING" => "WARNING",
        "OPPORTUNITY" => "OPPORTUNITY",
        _ => "INFO",
    }
}

fn first_sentences(text: &str, n: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    for ch in text.chars() {
        out.push(ch);
        if ch == '.' || ch == '!' || ch == '?' {
            count += 1;
            if count >= n {
                break;
            }
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() {
        text.chars().take(200).collect()
    } else {
        trimmed
    }
}

pub fn to_json(brief: &Brief) -> serde_json::Value {
    brief.json.clone()
}
