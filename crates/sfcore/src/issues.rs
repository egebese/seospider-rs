//! The analysis engine. It computes every issue the Spider can populate from crawl data
//! (351 issue filters across 15 tabs) and records them as `SeoElementFilterKey` names on
//! each page, exactly the keys `spec/filters.json` carries.
//!
//! Issues that need a browser (axe-core, rendered HTML comparisons), an API (PageSpeed,
//! GSC, GA4, Ahrefs, Moz, Majestic) or AI embeddings are recorded only when that data is
//! present on the page — the same rule the Spider applies.

use crate::config::SpiderConfig;
use crate::model::{ContentKind, Crawl, Indexability, LinkRow, Page};
use crate::spec;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Default)]
struct PageSnap {
    status_code: i32,
    indexability: Indexability,
    unique_inlinks: u32,
    bookmarks: Vec<String>,
    rel_next: Vec<String>,
    rel_prev: Vec<String>,
    canonical: Option<String>,
}

struct Ctx {
    snaps: Vec<PageSnap>,
    inlinks: HashMap<String, Vec<LinkRow>>,
    /// URLs with at least one hyperlink pointing at them. `inlinks` also holds stylesheets,
    /// images and PDFs, which are inlinks for the count but not what "unlinked" means.
    hyperlink_targets: std::collections::HashSet<String>,
    outlinks: HashMap<String, Vec<LinkRow>>,
    pages: HashMap<String, usize>,
    title_counts: HashMap<String, usize>,
    desc_counts: HashMap<String, usize>,
    h1_counts: HashMap<String, usize>,
    h2_counts: HashMap<String, usize>,
    og_title_counts: HashMap<String, usize>,
    og_desc_counts: HashMap<String, usize>,
    tw_title_counts: HashMap<String, usize>,
    tw_desc_counts: HashMap<String, usize>,
    hash_counts: HashMap<String, usize>,
    sitemap_counts: HashMap<String, usize>,
    image_status: HashMap<String, (i32, Option<u64>, Option<String>)>,
    image_dims: HashMap<String, (u32, u32)>,
    canonical_targets: HashMap<String, String>,
    hreflang_of: HashMap<String, Vec<(String, String)>>,
    near_dup: HashMap<String, (u32, Option<String>, Option<u32>)>,
    pub cfg: SpiderConfig,
}

/// The per-page findings, without the cross-page analysis.
///
/// This is what a crawl keeps when `autoAnalyse` is false: every filter that reads a single URL's
/// own markup still works, while the duplicate groups, link scores and canonical-chain findings
/// stay empty until analysis is run. The Spider draws the same line, and keeping one
/// implementation with a flag avoids the drift a second copy would bring.
pub fn analyze_pages_only(crawl: &mut Crawl, cfg: &SpiderConfig) {
    analyze_inner(crawl, cfg, false)
}

pub fn analyze(crawl: &mut Crawl, cfg: &SpiderConfig) {
    analyze_inner(crawl, cfg, true)
}

fn analyze_inner(crawl: &mut Crawl, cfg: &SpiderConfig, with_analysis: bool) {
    for p in &mut crawl.pages {
        p.issues.clear();
    }
    let ctx = build_ctx(crawl, cfg.clone());
    // These two passes are the analysis proper: link scores, inlink counts and the duplicate
    // groups. `autoAnalyse` off leaves them at zero, which is what the setting documents.
    if with_analysis {
        compute_link_metrics(crawl, &ctx);
        compute_duplicate_metrics(crawl, &ctx);
    }

    let mut updates: Vec<(usize, Vec<String>)> = Vec::with_capacity(crawl.pages.len());
    for (idx, page) in crawl.pages.iter().enumerate() {
        let mut issues = stat_filters(page);
        issues.extend(page_issues(page, &ctx));
        // The severity filters select a page by the worst thing on it, so they are derived
        // from the findings rather than from markup. Without this they existed only as
        // registry keys.
        issues.extend(severity_filters(&issues));
        issues.sort();
        issues.dedup();
        updates.push((idx, issues));
    }
    for (idx, issues) in updates {
        let page = &mut crawl.pages[idx];
        page.issues = issues;
        page.issue_priority_top = highest_priority(&page.issues);
    }
    tag_image_urls(crawl);
    crawl.recompute_inlink_percentages();
}

/// Carry the alt, size and title findings onto the image URLs themselves.
///
/// The Images tab lists image URLs - its columns are Width, Height, Alt Text, Image Size - but
/// the findings are computed from the markup of the document that embeds them, so they were
/// tagged onto the HTML page and the tab had no row carrying them. `images:Missing Alt Text`
/// returned the document (one Alt Text cell joined with " | " for every image on it) instead of
/// the image, and the image URL showed nothing.
/// The findings one embedded image carries, as filter keys.
///
/// One definition, used both to tag the image URL and to pick which embedding stands for it.
/// Two separate copies drifted apart: the tagger marked a URL when *any* embedding was missing
/// alt text while the export showed the *first* embedding, so `Missing Alt Text` could list a URL
/// with a perfectly good alt in its cell.
///
/// `alt=""` is the deliberate "decorative image" and is a different finding from an image with no
/// alt attribute at all.
pub fn image_row_tags(
    img: &crate::model::ImageRow,
    resource: Option<&crate::model::Page>,
) -> Vec<&'static str> {
    let mut tags: Vec<&'static str> = Vec::new();
    match img.alt.as_deref() {
        None => tags.push("IMAGES_MISSING_ALT_ATTRIBUTE"),
        Some("") => tags.push("IMAGES_MISSING_ALT_TEXT"),
        Some(a) if a.chars().count() > crate::content::thresholds::MAX_ALT_TEXT_CHARS as usize => {
            tags.push("IMAGES_ALT_TEXT_OVER_X_CHARACTERS")
        }
        Some(_) => {}
    }
    if img.title.as_deref().unwrap_or("").is_empty() {
        tags.push("IMAGES_MISSING_IMAGE_TITLE");
    }
    if img.width.is_none() || img.height.is_none() {
        tags.push("IMAGES_MISSING_SIZE_ATTRIBUTES");
    }
    // Size comes from the fetched resource, not the markup: the `Over N kB` filter is about the
    // bytes served.
    if let Some(resource) = resource {
        if resource
            .size_bytes
            .is_some_and(|b| b > crate::content::thresholds::MAX_IMAGE_KB * 1000)
        {
            tags.push("IMAGES_OVER_X_KB");
        }
        // "Real dimensions do not match the display dimensions when rendered" - the registry's
        // own words. Only usable when both sides are known.
        if let (Some(display_w), Some(natural_w)) = (img.width, resource.image_width) {
            let diff = (natural_w as f64 - display_w as f64).abs() / (natural_w as f64).max(1.0);
            if diff > 0.1 {
                tags.push("IMAGES_INCORRECTLY_SIZED_IMAGES");
            }
        }
    }
    // A background image is a URL in a style, never an `<img>`; see `tag_image_urls`, which
    // attributes it to the resource it points at.
    tags
}

/// The image URL a document references, resolved the same way every caller resolves it.
fn image_target(page_address: &str, img: &crate::model::ImageRow) -> Option<String> {
    let base = url::Url::parse(page_address).ok()?;
    let resolved = crate::urls::resolve(&base, &img.src, false)?;
    Some(crate::urls::normalize(&resolved))
}

/// Carry the alt, size and title findings onto the image URLs themselves.
///
/// The Images tab lists image URLs - its columns are Width, Height, Alt Text, Image Size - but
/// the findings are computed from the markup of the document that embeds them, so they were
/// tagged onto the HTML page and the tab had no row carrying them. `images:Missing Alt Text`
/// returned the document (one Alt Text cell joined with " | " for every image on it) instead of
/// the image, and the image URL showed nothing.
fn tag_image_urls(crawl: &mut Crawl) {
    use crate::model::ContentKind;
    // The fetched resource per URL, so the size-dependent filters can be decided for the image
    // rather than for the document that embeds it.
    let mut resources: std::collections::HashMap<&str, &crate::model::Page> = Default::default();
    for page in &crawl.pages {
        if page.kind == ContentKind::Image || page.discovery == crate::model::Discovery::Image {
            resources.insert(page.address.as_str(), page);
        }
    }
    let mut by_src: std::collections::HashMap<String, Vec<&'static str>> = Default::default();
    for page in &crawl.pages {
        if !page.is_internal || page.kind != ContentKind::Html {
            continue;
        }
        for img in &page.images {
            // A reference that cannot be resolved is skipped, not fatal: returning early would
            // stop every later image on the page from being tagged.
            let Some(target) = image_target(&page.address, img) else {
                continue;
            };
            let tags = image_row_tags(img, resources.get(target.as_str()).copied());
            if tags.is_empty() {
                continue;
            }
            let entry: &mut Vec<&'static str> = by_src.entry(target).or_default();
            for tag in tags {
                if !entry.contains(&tag) {
                    entry.push(tag);
                }
            }
        }
    }
    // Background images are URLs in a style attribute or a stylesheet, never `<img>`, so they
    // carry no markup of their own. The filter is per resource: whatever this URL is drawn by,
    // it is a background image.
    for page in &crawl.pages {
        if !page.is_internal || page.kind != ContentKind::Html {
            continue;
        }
        for raw in &page.background_image_urls {
            // Resolved against the document, exactly like an `<img src>`.
            let Some(base) = url::Url::parse(&page.address).ok() else {
                continue;
            };
            let Some(resolved) = crate::urls::resolve(&base, raw, false) else {
                continue;
            };
            let target = crate::urls::normalize(&resolved);
            let entry: &mut Vec<&'static str> = by_src.entry(target).or_default();
            if !entry.contains(&"IMAGES_BACKGROUND_IMAGES") {
                entry.push("IMAGES_BACKGROUND_IMAGES");
            }
        }
    }
    for page in &mut crawl.pages {
        if page.kind != ContentKind::Image {
            continue;
        }
        let Some(tags) = by_src.get(&page.address) else {
            continue;
        };
        for tag in tags {
            if !page.issues.iter().any(|i| i == tag) {
                page.issues.push((*tag).to_string());
            }
        }
        page.issues.sort();
        page.issues.dedup();
        page.issue_priority_top = highest_priority(&page.issues);
    }
}

/// `HIGH` / `MEDIUM` (priority) and `ISSUE` / `WARNING` / `OPPORTUNITY` (type) are filters
/// that select a page by the severity of what it carries.
fn severity_filters(issues: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in issues {
        let Some(issue) = crate::spec::issue(key) else {
            continue;
        };
        let severity = issue.severity.to_ascii_uppercase();
        let priority = issue.priority.to_ascii_uppercase();
        if matches!(severity.as_str(), "ISSUE" | "WARNING" | "OPPORTUNITY") {
            out.push(severity);
        }
        if matches!(priority.as_str(), "HIGH" | "MEDIUM") {
            out.push(priority);
        }
    }
    out
}

fn build_ctx(crawl: &Crawl, cfg: SpiderConfig) -> Ctx {
    let mut hyperlink_targets: std::collections::HashSet<String> = Default::default();
    let mut inlinks: HashMap<String, Vec<LinkRow>> = HashMap::new();
    let mut outlinks: HashMap<String, Vec<LinkRow>> = HashMap::new();
    // Every link type counts. Restricting this to `Hyperlink` left a stylesheet, image or PDF
    // with two inlinks reporting zero, because its links are `CSS`/`Image`/`PDF`:
    // `style.css` had two CSS links pointing at it and `unique_inlinks` was 0.
    for l in &crawl.links {
        if l.to.is_empty() {
            continue;
        }
        if l.link_type == "Hyperlink" || l.link_type == "Uncrawlable" {
            hyperlink_targets.insert(l.to.clone());
        }
        inlinks.entry(l.to.clone()).or_default().push(l.clone());
        outlinks.entry(l.from.clone()).or_default().push(l.clone());
    }
    let mut pages = HashMap::new();
    let mut title_counts = HashMap::new();
    let mut desc_counts = HashMap::new();
    let mut h1_counts = HashMap::new();
    let mut h2_counts = HashMap::new();
    let mut og_title_counts = HashMap::new();
    let mut og_desc_counts = HashMap::new();
    let mut tw_title_counts = HashMap::new();
    let mut tw_desc_counts = HashMap::new();
    let mut hash_counts = HashMap::new();
    let mut sitemap_counts = HashMap::new();
    let mut image_status = HashMap::new();
    let mut image_dims = HashMap::new();
    let mut canonical_targets = HashMap::new();
    let mut hreflang_of = HashMap::new();
    let mut near_dup: HashMap<String, (u32, Option<String>, Option<u32>)> = HashMap::new();
    let mut snaps: Vec<PageSnap> = Vec::with_capacity(crawl.pages.len());

    for (i, p) in crawl.pages.iter().enumerate() {
        snaps.push(PageSnap {
            status_code: p.status_code,
            indexability: p.indexability,
            unique_inlinks: 0,
            bookmarks: p.bookmarks.clone(),
            rel_next: p.rel_next.clone(),
            rel_prev: p.rel_prev.clone(),
            canonical: p.canonical().map(|c| c.to_string()),
        });
        pages.insert(p.address.clone(), i);
        // `ignorePaginatedUrlsForDuplicateFilters`: a paginated page is left out of the
        // duplicate counts entirely, so a series whose pages share a title or description does
        // not report every one of them as a duplicate. Needs `storeRelNextPrev`, which is what
        // fills `rel_prev`/`rel_next`.
        let paginated = !p.rel_prev.is_empty() || !p.rel_next.is_empty();
        let eligible = p.kind == ContentKind::Html
            && (200..300).contains(&p.status_code)
            && !(cfg.ignore_paginated_urls_for_duplicate_filters && paginated);
        if eligible {
            if let Some(t) = p.titles.first() {
                if !t.trim().is_empty() {
                    *title_counts.entry(t.trim().to_string()).or_insert(0) += 1;
                }
            }
            if let Some(d) = p.meta_descriptions.first() {
                if !d.trim().is_empty() {
                    *desc_counts.entry(d.trim().to_string()).or_insert(0) += 1;
                }
            }
            if let Some(h) = p.h1.first() {
                *h1_counts.entry(h.trim().to_string()).or_insert(0) += 1;
            }
            if let Some(h) = p.h2.first() {
                *h2_counts.entry(h.trim().to_string()).or_insert(0) += 1;
            }
            if let Some(t) = p.social.og_title.first() {
                *og_title_counts.entry(t.clone()).or_insert(0) += 1;
            }
            if let Some(d) = p.social.og_description.first() {
                *og_desc_counts.entry(d.clone()).or_insert(0) += 1;
            }
            if let Some(t) = p.social.twitter_title.first() {
                *tw_title_counts.entry(t.clone()).or_insert(0) += 1;
            }
            if let Some(d) = p.social.twitter_description.first() {
                *tw_desc_counts.entry(d.clone()).or_insert(0) += 1;
            }
        }
        if let Some(h) = &p.hash {
            *hash_counts.entry(h.clone()).or_insert(0) += 1;
        }
        if p.in_sitemap {
            *sitemap_counts.entry(p.address.clone()).or_insert(0) += 1;
        }
        if p.kind == ContentKind::Image || p.discovery == crate::model::Discovery::Image {
            image_status.insert(
                p.address.clone(),
                (p.status_code, p.size_bytes, p.content_type.clone()),
            );
            if let (Some(w), Some(h)) = (p.image_width, p.image_height) {
                image_dims.insert(p.address.clone(), (w, h));
            }
        }
        if let Some(c) = p.canonical() {
            if let Ok(base) = url::Url::parse(&p.address) {
                if let Ok(target) = base.join(c) {
                    canonical_targets.insert(p.address.clone(), crate::urls::normalize(&target));
                }
            }
        }
        if !p.hreflang.is_empty() {
            hreflang_of.insert(
                p.address.clone(),
                p.hreflang
                    .iter()
                    .map(|h| (h.lang.clone(), h.url.clone()))
                    .collect(),
            );
        }
    }

    if cfg.enable_near_duplicates {
        // DuplicateConfig.onlyIndexableForDuplicates: when it is on (the default) the
        // Spider leaves non-indexable pages out of the comparison entirely.
        let mut prints: Vec<(String, &[u8])> = Vec::new();
        for p in &crawl.pages {
            let Some(hash) = p.near_dup_hash.as_deref() else {
                continue;
            };
            // The Spider only compares pages whose fingerprint is non-empty, so pages with
            // no content area are skipped rather than scoring 100 against each other.
            if hash.is_empty() {
                continue;
            }
            if p.kind != ContentKind::Html || !(200..300).contains(&p.status_code) {
                continue;
            }
            if cfg.only_check_indexable_for_duplicates && p.indexability != Indexability::Indexable
            {
                continue;
            }
            prints.push((p.address.clone(), hash));
        }
        for (addr, hash) in &prints {
            let mut count = 0u32;
            let mut closest: Option<(u32, String)> = None;
            for (other, other_hash) in &prints {
                if other == addr {
                    continue;
                }
                let sim = crate::minhash::similarity_percent(hash, other_hash);
                if sim >= cfg.near_duplicate_threshold {
                    count += 1;
                    if closest.as_ref().map(|(s, _)| sim > *s).unwrap_or(true) {
                        closest = Some((sim, other.clone()));
                    }
                }
            }
            near_dup.insert(
                addr.clone(),
                (
                    count,
                    closest.as_ref().map(|(_, a)| a.clone()),
                    closest.as_ref().map(|(s, _)| *s),
                ),
            );
        }
    }

    Ctx {
        snaps,
        inlinks,
        hyperlink_targets,
        outlinks,
        pages,
        title_counts,
        desc_counts,
        h1_counts,
        h2_counts,
        og_title_counts,
        og_desc_counts,
        tw_title_counts,
        tw_desc_counts,
        hash_counts,
        sitemap_counts,
        image_status,
        image_dims,
        canonical_targets,
        hreflang_of,
        near_dup,
        cfg,
    }
}

fn compute_link_metrics(crawl: &mut Crawl, ctx: &Ctx) {
    // unique inlinks / outlinks
    for p in &mut crawl.pages {
        let ins = ctx.inlinks.get(&p.address);
        if let Some(ins) = ins {
            let unique: BTreeSet<&str> = ins.iter().map(|l| l.from.as_str()).collect();
            p.unique_inlinks = unique.len() as u32;
            let js_unique: BTreeSet<&str> = ins
                .iter()
                .filter(|l| l.is_javascript)
                .map(|l| l.from.as_str())
                .collect();
            p.unique_js_inlinks = js_unique.len() as u32;
        }
        let outs = ctx.outlinks.get(&p.address);
        if let Some(outs) = outs {
            let internal: BTreeSet<&str> = outs
                .iter()
                .filter(|l| l.is_internal)
                .map(|l| l.to.as_str())
                .collect();
            p.unique_outlinks = internal.len() as u32;
            p.external_outlinks = outs.iter().filter(|l| !l.is_internal).count() as u32;
            let ext: BTreeSet<&str> = outs
                .iter()
                .filter(|l| !l.is_internal)
                .map(|l| l.to.as_str())
                .collect();
            p.unique_external_outlinks = ext.len() as u32;
            let ext_js: BTreeSet<&str> = outs
                .iter()
                .filter(|l| !l.is_internal && l.is_javascript)
                .map(|l| l.to.as_str())
                .collect();
            p.unique_external_js_outlinks = ext_js.len() as u32;
            let js: BTreeSet<&str> = outs
                .iter()
                .filter(|l| l.is_javascript)
                .map(|l| l.to.as_str())
                .collect();
            p.unique_js_outlinks = js.len() as u32;
        }
    }

    // Link score, ported from `uk.co.screamingfrog.seospider.ad`:
    //
    // * `LinkScoreInitialAssignmentState` gives every URL in the analysis set `1 / n`;
    // * `LinkScoreIterationState` then runs `linkScoreIterations` passes (default 20) of
    //   `score(v) = 0.15/n + 0.85 * sum(score(u) / outlinkCount(u))` over v's inbound links,
    //   where `outlinkCount` is the number of *unique* internal outlinks u has;
    // * redirects and canonicals are resolved to their target before contributing, so a link
    //   passes through a redirect chain rather than stopping at it.
    //
    // The 0.85 damping and the 0.15/n redistribution are the enum's own float constants
    // (0.8500000238418579f and 0.1499999761581421d), which are 0.85f and 0.15 expressed in
    // double precision.
    let n = crawl.pages.len();
    if n > 0 {
        let damping = 0.85_f64;
        let idx_of: HashMap<&str, usize> = crawl
            .pages
            .iter()
            .enumerate()
            .map(|(i, p)| (p.address.as_str(), i))
            .collect();
        // Unique internal outlink targets per page, in the direction links actually flow.
        let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut ins: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, p) in crawl.pages.iter().enumerate() {
            let Some(list) = ctx.outlinks.get(&p.address) else {
                continue;
            };
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            for link in list {
                if !link.is_internal {
                    continue;
                }
                let Some(&t) = idx_of.get(link.to.as_str()) else {
                    continue;
                };
                if t == i || !seen.insert(t) {
                    continue;
                }
                outs[i].push(t);
                ins[t].push(i);
            }
        }
        let out_counts: Vec<usize> = outs.iter().map(|v| v.len()).collect();
        let base = 1.0 / n as f64;
        let mut scores = vec![base; n];
        for _ in 0..LINK_SCORE_ITERATIONS {
            let mut next = vec![0.15 / n as f64; n];
            for (v, inbound) in ins.iter().enumerate() {
                let mut sum = 0.0;
                for &u in inbound {
                    let count = out_counts[u];
                    if count > 0 {
                        sum += scores[u] / count as f64;
                    }
                }
                next[v] += damping * sum;
            }
            scores = next;
        }
        for (i, p) in crawl.pages.iter_mut().enumerate() {
            p.link_score = (scores[i] * 100.0).round() / 100.0;
        }
    }
}

/// `SpiderCrawlConfig`'s default `linkScoreIterations`.
const LINK_SCORE_ITERATIONS: usize = 20;

fn compute_duplicate_metrics(crawl: &mut Crawl, ctx: &Ctx) {
    for p in &mut crawl.pages {
        if p.kind != ContentKind::Html {
            continue;
        }
        if let Some((count, closest, similarity)) = ctx.near_dup.get(&p.address) {
            p.near_duplicates_count = *count;
            p.closest_near_duplicate = closest.clone();
            p.near_duplicate_similarity = *similarity;
        }
    }
}

fn html_ok(page: &Page) -> bool {
    page.kind == ContentKind::Html && (200..300).contains(&page.status_code)
}

fn eligible(page: &Page, cfg: &SpiderConfig) -> bool {
    if !html_ok(page) {
        return false;
    }
    if cfg.ignore_non_indexable_urls_for_issues && page.indexability != Indexability::Indexable {
        return false;
    }
    true
}

fn push(out: &mut Vec<String>, key: &str, cond: bool) {
    if cond {
        out.push(key.to_string());
    }
}

fn page_issues(page: &Page, ctx: &Ctx) -> Vec<String> {
    let cfg = &ctx.cfg;
    let mut out: Vec<String> = Vec::new();
    let html = html_ok(page);
    let marketing = eligible(page, cfg);

    // ---------- response codes ----------
    if page.is_internal {
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_BLOCKED",
            page.indexability_status.as_deref() == Some(crate::indexability::REASON_BLOCKED)
                && page.kind == ContentKind::Html,
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_BLOCKED_RESOURCE",
            page.indexability_status.as_deref() == Some(crate::indexability::REASON_BLOCKED)
                && page.kind != ContentKind::Html,
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_NO_RESPONSE",
            page.status_code == 0,
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_REDIRECTION",
            (300..400).contains(&page.status_code)
                && page.redirect_type.as_deref().unwrap_or("") != "JavaScript"
                && page.redirect_type.as_deref().unwrap_or("") != "Meta Refresh",
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_REDIRECTION_JS",
            page.redirect_type.as_deref() == Some("JavaScript"),
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_REDIRECTION_META_REFRESH",
            page.redirect_type.as_deref() == Some("Meta Refresh"),
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_REDIRECTION_HTTP_REFRESH",
            page.redirect_type.as_deref() == Some("HTTP Refresh"),
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_REDIRECT_CHAIN",
            page.redirect_chain.len() > 1,
        );
        push(&mut out, "RESPONSE_CODE_INTERNAL_REDIRECT_LOOP", {
            let mut seen: HashSet<&str> = HashSet::new();
            page.status == "Redirect Loop"
                || page
                    .redirect_chain
                    .iter()
                    .any(|hop| !seen.insert(hop.as_str()))
        });
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_CLIENT_ERROR",
            (400..500).contains(&page.status_code),
        );
        push(
            &mut out,
            "RESPONSE_CODE_INTERNAL_SERVER_ERROR",
            (500..600).contains(&page.status_code),
        );
    } else {
        push(
            &mut out,
            "RESPONSE_CODE_EXTERNAL_NO_RESPONSE",
            page.status_code == 0,
        );
        push(
            &mut out,
            "RESPONSE_CODE_EXTERNAL_CLIENT_ERROR",
            (400..500).contains(&page.status_code),
        );
        push(
            &mut out,
            "RESPONSE_CODE_EXTERNAL_SERVER_ERROR",
            (500..600).contains(&page.status_code),
        );
        push(
            &mut out,
            "RESPONSE_CODE_EXTERNAL_BLOCKED_RESOURCE",
            page.indexability_status.as_deref() == Some(crate::indexability::REASON_BLOCKED),
        );
    }

    // ---------- URL ----------
    if page.is_internal {
        let u = crate::urls::url_issues(&page.address);
        push(
            &mut out,
            "URL_NON_ASCII_CHARACTERS",
            *u.get("URL_NON_ASCII").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_UNDERSCORES",
            *u.get("URL_UNDERSCORES").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_UPPERCASE",
            *u.get("URL_UPPERCASE").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_PARAMETERS",
            *u.get("URL_PARAMETERS").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_OVER_X_CHARACTERS",
            page.address.chars().count() > cfg.max_url_length_chars as usize,
        );
        push(
            &mut out,
            "URL_MULTIPLE_SLASHES",
            *u.get("URL_MULTIPLE_SLASHES").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_REPETITIVE_PATH",
            *u.get("URL_REPETITIVE_PATH").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_CONTAINS_SPACE",
            *u.get("URL_CONTAINS_SPACE").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_INTERNAL_SEARCH_URL",
            *u.get("URL_INTERNAL_SEARCH").unwrap_or(&false),
        );
        push(
            &mut out,
            "URL_GA_TRACKING_PARAMETERS",
            *u.get("URL_GA_TRACKING_PARAMS").unwrap_or(&false),
        );
        // broken bookmark: an internal hyperlink with a fragment whose target page does
        // not contain that id.
        let mut broken = false;
        if let Some(outs) = ctx.outlinks.get(&page.address) {
            for l in outs {
                // `normalize` removed the fragment, so it is carried on the row itself.
                let Some(frag) = l.fragment.as_deref().filter(|f| !f.is_empty()) else {
                    continue;
                };
                if let Some(tidx) = ctx.pages.get(&l.to) {
                    let page_target = &ctx_pages_bookmarks(ctx, *tidx);
                    if !page_target.iter().any(|b| b == frag) {
                        broken = true;
                    }
                }
            }
        }
        push(&mut out, "URL_BROKEN_BOOKMARK", broken);
    }

    // ---------- security ----------
    if page.is_internal {
        push(
            &mut out,
            "SECURITY_HTTP",
            !page.is_https && page.status_code > 0,
        );
        if html {
            push(&mut out, "SECURITY_MIXED_CONTENT", page.mixed_content);
            // "HTTPS" is the presence side of the SECURITY_HTTP issue.
            push(&mut out, "SECURITY_HTTPS", page.is_https);
            push(
                &mut out,
                "SECURITY_FORM_URL_INSECURE",
                page.insecure_form_url,
            );
            push(
                &mut out,
                "SECURITY_FORM_ON_HTTP_PAGE",
                !page.is_https && page.forms_count > 0,
            );
            push(&mut out, "SECURITY_MISSING_HSTS_HEADER", page.missing_hsts);
            push(
                &mut out,
                "SECURITY_MISSING_CONTENT_TYPE_HEADER",
                page.missing_x_content_type,
            );
            push(
                &mut out,
                "SECURITY_MISSING_FRAME_HEADER",
                page.missing_x_frame,
            );
            push(&mut out, "SECURITY_MISSING_CSP_HEADER", page.missing_csp);
            push(
                &mut out,
                "SECURITY_MISSING_SECURE_REFERRER_POLICY",
                page.missing_referrer_policy,
            );
            push(
                &mut out,
                "SECURITY_PROTOCOL_RELATIVE_URLS",
                page.protocol_relative_links > 0,
            );
        }
        push(
            &mut out,
            "SECURITY_UNSAFE_CROSS_ORIGIN",
            page.unsafe_cross_origin_links > 0,
        );
        push(&mut out, "SECURITY_BAD_MIME_TYPE", is_bad_mime_type(page));
    }

    // ---------- validation ----------
    // A resource is by definition not an HTML page, so this check cannot live inside the
    // HTML-only `marketing` block: it would never be reachable.
    if page.is_internal && page.kind != ContentKind::Html {
        push(
            &mut out,
            "VALIDATION_RESOURCE_OVER_X_MB",
            page.size_bytes
                .map(|b| b > crate::content::thresholds::MAX_RESOURCE_MB as u64 * 1_000_000)
                .unwrap_or(false),
        );
    }
    if html {
        push(
            &mut out,
            "VALIDATION_INVALID_ELEMENTS_IN_HEAD",
            !page.invalid_head_elements.is_empty(),
        );
        push(
            &mut out,
            "VALIDATION_HEAD_NOT_FIRST_ELEMENT",
            page.head_not_first,
        );
        push(&mut out, "VALIDATION_MISSING_HEAD", page.missing_head);
        push(&mut out, "VALIDATION_MULTIPLE_HEADS", page.multiple_heads);
        push(&mut out, "VALIDATION_MISSING_BODY", page.missing_body);
        push(&mut out, "VALIDATION_MULTIPLE_BODIES", page.multiple_bodies);
        push(
            &mut out,
            "VALIDATION_DOCUMENT_OVER_X_MB",
            page.size_bytes
                .map(|s| s > crate::content::thresholds::MAX_DOCUMENT_MB as u64 * 1_000_000)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "VALIDATION_BODY_ELEMENT_PRECEDING_HTML",
            page.head_not_first && page.missing_head,
        );
        // `id957427696.id1274404172` compares the rating's ordinal against E, so F and
        // anything above E fires; E itself does not.
        push(
            &mut out,
            "VALIDATION_HIGH_CARBON_RATING",
            page.carbon_rating.as_deref() == Some("F"),
        );
    }

    // ---------- titles ----------
    if marketing {
        let title = page.titles.first().map(|s| s.trim()).unwrap_or("");
        push(&mut out, "TITLE_MISSING", title.is_empty());
        push(
            &mut out,
            "TITLE_DUPLICATE",
            !title.is_empty() && ctx.title_counts.get(title).copied().unwrap_or(0) > 1,
        );
        push(
            &mut out,
            "TITLE_OVER_X_CHARACTERS",
            !title.is_empty()
                && title.chars().count() > crate::content::thresholds::MAX_TITLE_CHARS as usize,
        );
        push(
            &mut out,
            "TITLE_BELOW_X_CHARACTERS",
            !title.is_empty()
                && title.chars().count() < crate::content::thresholds::MIN_TITLE_CHARS as usize,
        );
        push(
            &mut out,
            "TITLE_OVER_X_PIXELS",
            !title.is_empty()
                && page.title_width.unwrap_or(0) > crate::content::thresholds::MAX_TITLE_PIXELS,
        );
        push(
            &mut out,
            "TITLE_BELOW_X_PIXELS",
            !title.is_empty()
                && page.title_width.unwrap_or(0)
                    < (crate::content::thresholds::MAX_TITLE_PIXELS / 2),
        );
        push(
            &mut out,
            "TITLE_SAME_AS_H1",
            !title.is_empty() && page.h1.first().map(|h| h.trim() == title).unwrap_or(false),
        );
        push(&mut out, "TITLE_MULTIPLE", page.titles.len() > 1);
        push(&mut out, "TITLE_OUTSIDE_HEAD", page.title_outside_head);
    }

    // ---------- meta description ----------
    if marketing {
        let desc = page
            .meta_descriptions
            .first()
            .map(|s| s.trim())
            .unwrap_or("");
        push(&mut out, "META_DESCRIPTON_MISSING", desc.is_empty());
        push(
            &mut out,
            "META_DESCRIPTON_DUPLICATE",
            !desc.is_empty() && ctx.desc_counts.get(desc).copied().unwrap_or(0) > 1,
        );
        push(
            &mut out,
            "META_DESCRIPTON_OVER_X_CHARACTERS",
            !desc.is_empty()
                && desc.chars().count()
                    > crate::content::thresholds::MAX_DESCRIPTION_CHARS as usize,
        );
        push(
            &mut out,
            "META_DESCRIPTON_BELOW_X_CHARACTERS",
            !desc.is_empty()
                && desc.chars().count()
                    < crate::content::thresholds::MIN_DESCRIPTION_CHARS as usize,
        );
        push(
            &mut out,
            "META_DESCRIPTON_OVER_X_PIXELS",
            !desc.is_empty()
                && page.meta_description_width.unwrap_or(0)
                    > crate::content::thresholds::MAX_DESCRIPTION_PIXELS,
        );
        push(
            &mut out,
            "META_DESCRIPTON_BELOW_X_PIXELS",
            !desc.is_empty()
                && page.meta_description_width.unwrap_or(0)
                    < (crate::content::thresholds::MAX_DESCRIPTION_PIXELS / 2),
        );
        push(
            &mut out,
            "META_DESCRIPTON_MULTIPLE",
            page.meta_descriptions.len() > 1,
        );
        push(
            &mut out,
            "META_DESCRIPTION_OUTSIDE_HEAD",
            page.description_outside_head,
        );
    }

    // ---------- headings ----------
    if marketing {
        let h1 = page.h1.first().map(|s| s.trim()).unwrap_or("");
        push(&mut out, "H1_MISSING", h1.is_empty());
        push(
            &mut out,
            "H1_DUPLICATE",
            !h1.is_empty() && ctx.h1_counts.get(h1).copied().unwrap_or(0) > 1,
        );
        push(
            &mut out,
            "H1_OVER_X_CHARACTERS",
            !h1.is_empty()
                && h1.chars().count() > crate::content::thresholds::MAX_H1_CHARS as usize,
        );
        push(&mut out, "H1_MULTIPLE", page.h1.len() > 1);
        push(&mut out, "H1_ALT_TEXT_IN_H1", page.h1_alt_text);
        push(&mut out, "H1_NON_SEQUENTIAL", page.h1_non_sequential);
        let h2 = page.h2.first().map(|s| s.trim()).unwrap_or("");
        push(&mut out, "H2_MISSING", h2.is_empty());
        push(
            &mut out,
            "H2_DUPLICATE",
            !h2.is_empty() && ctx.h2_counts.get(h2).copied().unwrap_or(0) > 1,
        );
        push(
            &mut out,
            "H2_OVER_X_CHARACTERS",
            !h2.is_empty()
                && h2.chars().count() > crate::content::thresholds::MAX_H2_CHARS as usize,
        );
        push(&mut out, "H2_MULTIPLE", page.h2.len() > 1);
        push(&mut out, "H2_NON_SEQUENTIAL", page.h2_non_sequential);
    }

    // ---------- images ----------
    if marketing {
        let mut over_kb = false;
        let mut missing_alt_text = false;
        let mut missing_alt_attr = false;
        let mut alt_over = false;
        let mut missing_size = false;
        let mut missing_title = false;
        for img in &page.images {
            if let Some(size) = ctx.image_status.get(&img.src).and_then(|(_, s, _)| *s) {
                if size > crate::content::thresholds::MAX_IMAGE_KB * 1000 {
                    over_kb = true;
                }
            }
            match img.alt.as_deref() {
                None => missing_alt_attr = true,
                Some("") => missing_alt_text = true,
                Some(a)
                    if a.chars().count()
                        > crate::content::thresholds::MAX_ALT_TEXT_CHARS as usize =>
                {
                    alt_over = true
                }
                _ => {}
            }
            if img.width.is_none() || img.height.is_none() {
                missing_size = true;
            }
            if img.title.as_deref().unwrap_or("").is_empty() {
                missing_title = true;
            }
        }
        push(&mut out, "IMAGES_OVER_X_KB", over_kb);
        push(&mut out, "IMAGES_MISSING_ALT_TEXT", missing_alt_text);
        push(&mut out, "IMAGES_MISSING_ALT_ATTRIBUTE", missing_alt_attr);
        push(&mut out, "IMAGES_ALT_TEXT_OVER_X_CHARACTERS", alt_over);
        push(&mut out, "IMAGES_MISSING_SIZE_ATTRIBUTES", missing_size);
        push(&mut out, "IMAGES_MISSING_IMAGE_TITLE", missing_title);
        push(
            &mut out,
            "IMAGES_BACKGROUND_IMAGES",
            page.background_images > 0,
        );
        let mut incorrectly_sized = false;
        for img in &page.images {
            if let (Some(display_w), Some((natural_w, _))) =
                (img.width, ctx.image_dims.get(&img.src))
            {
                let diff =
                    (*natural_w as f64 - display_w as f64).abs() / (*natural_w as f64).max(1.0);
                if diff > 0.1 {
                    incorrectly_sized = true;
                }
            }
        }
        push(
            &mut out,
            "IMAGES_INCORRECTLY_SIZED_IMAGES",
            incorrectly_sized,
        );
    }

    // ---------- custom extraction and custom search ----------
    // The Custom Extraction and Custom Search tabs list one filter per configured slot
    // ("Extractor 1", "Filter 2"), so a page a slot produced a value for has to carry that
    // slot's filter key. Nothing produced them, and every per-slot export came back empty while
    // "All" worked.
    for (i, ce) in cfg.custom_extraction.iter().enumerate().take(100) {
        let column = if ce.name.is_empty() {
            &ce.expression
        } else {
            &ce.name
        };
        let filled = page
            .extraction
            .get(column)
            .is_some_and(|v| !v.trim().is_empty());
        if filled {
            push(&mut out, &format!("CUSTOM_EXTRACTOR_{}", i + 1), true);
        }
    }
    for (i, cj) in cfg.custom_javascript.iter().enumerate().take(100) {
        if cj.kind != crate::config::SnippetType::Extraction {
            continue;
        }
        let column = if cj.name.is_empty() {
            format!("Custom JS {}", i + 1)
        } else {
            cj.name.clone()
        };
        let column = column.as_str();
        let filled = page
            .custom_js
            .get(column)
            .is_some_and(|v| !v.trim().is_empty());
        if filled {
            push(&mut out, &format!("CUSTOM_JAVASCRIPT_{}", i + 1), true);
        }
    }
    for (i, cs) in cfg.custom_search.iter().enumerate().take(100) {
        let column = if cs.name.is_empty() {
            &cs.query
        } else {
            &cs.name
        };
        let found = page.custom_search_counts.get(column).copied().unwrap_or(0) > 0;
        if found {
            push(&mut out, &format!("CUSTOM_FILTER_{}", i + 1), true);
        }
    }

    // ---------- canonicals ----------
    if html {
        let canonical_self = ctx.canonical_targets.get(&page.address).cloned();
        let all_canonicals: Vec<&String> = page
            .canonical_html
            .iter()
            .chain(page.canonical_http.iter())
            .collect();
        push(
            &mut out,
            "CANONICALS_CANONICALISED",
            canonical_self
                .as_deref()
                .map(|c| c != page.address)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "CANONICALS_MISSING",
            marketing && all_canonicals.is_empty(),
        );
        // STAT filters the tab lists next to "Missing" and "Multiple": the presence of a
        // canonical, and one that points at the page itself. Neither was ever produced.
        push(
            &mut out,
            "CANONICALS_CONTAINS_CANONICAL",
            !all_canonicals.is_empty(),
        );
        push(
            &mut out,
            "CANONICALS_SELF_REFERENCING",
            all_canonicals.iter().any(|c| {
                resolve_against(&page.address, c).as_deref() == Some(page.address.as_str())
            }),
        );
        push(&mut out, "CANONICALS_MULTIPLE", all_canonicals.len() > 1);
        push(&mut out, "CANONICALS_MULTIPLE_CONFLICTING", {
            let set: BTreeSet<&String> = all_canonicals.iter().copied().collect();
            set.len() > 1
        });
        push(
            &mut out,
            "CANONICALS_CANONICAL_IS_RELATIVE",
            page.canonical_is_relative,
        );
        push(
            &mut out,
            "CANONICALS_INVALID_ATTRIBUTES",
            page.canonical_invalid_attributes,
        );
        push(
            &mut out,
            "CANONICALS_CONTAINS_FRAGMENT_URL",
            page.canonical_html.iter().any(|c| c.contains('#')),
        );
        push(
            &mut out,
            "CANONICALS_OUTSIDE_HEAD",
            page.canonical_outside_head,
        );
        let target = canonical_self.clone();
        if let Some(t) = target.as_ref() {
            if let Some(tidx) = ctx.pages.get(t) {
                push(
                    &mut out,
                    "CANONICALS_NON_INDEXABLE_CANONICAL",
                    ctx_pages(ctx, *tidx).indexability == Indexability::NonIndexable,
                );
            }
        }
        push(
            &mut out,
            "CANONICALS_UNLINKED",
            target
                .as_ref()
                .map(|t| t != &page.address && !ctx.hyperlink_targets.contains(t))
                .unwrap_or(false),
        );
    }

    // ---------- pagination ----------
    if html {
        push(
            &mut out,
            "PAGINATION_MULTIPLE_PAGINATION_URLS",
            page.rel_next.len() > 1 || page.rel_prev.len() > 1,
        );
        let mut non_200 = false;
        let mut unlinked = false;
        let mut not_in_anchor = false;
        let mut non_indexable = false;
        for target in page.rel_next.iter().chain(page.rel_prev.iter()) {
            if let Some(t) = resolve_against(&page.address, target) {
                if let Some(tidx) = ctx.pages.get(&t) {
                    let tp = &ctx_pages(ctx, *tidx);
                    if !(200..300).contains(&tp.status_code) {
                        non_200 = true;
                    }
                    // "URLs contained in rel=next/prev are not linked to across the website":
                    // any link to the target counts here, which is the inlink count itself.
                    // `NOT_IN_ANCHOR` below is the narrower question, about a hyperlink.
                    if tp.unique_inlinks == 0 {
                        unlinked = true;
                    }
                    if tp.indexability == Indexability::NonIndexable {
                        non_indexable = true;
                    }
                }
                // "Not in anchor" is about a hyperlink: a stylesheet or image pointing at the
                // paginated URL does not put it in an anchor.
                let linked = ctx
                    .outlinks
                    .get(&page.address)
                    .map(|outs| {
                        outs.iter().any(|l| {
                            (l.link_type == "Hyperlink" || l.link_type == "Uncrawlable")
                                && resolve_against(&page.address, &l.to).as_deref()
                                    == Some(t.as_str())
                        })
                    })
                    .unwrap_or(false);
                if !linked {
                    not_in_anchor = true;
                }
            }
        }
        push(
            &mut out,
            "PAGINATION_PAGINATION_NOT_IN_ANCHOR",
            not_in_anchor,
        );
        push(&mut out, "PAGINATION_NON_200_PAGINATION_URLS", non_200);
        push(&mut out, "PAGINATION_UNLINKED_PAGINATION_URLS", unlinked);
        push(&mut out, "PAGINATION_NON_INDEXABLE", non_indexable);
        // pagination loop: walk rel next/prev links and look for a URL seen twice
        let mut loop_found = false;
        for first in page.rel_next.iter().chain(page.rel_prev.iter()) {
            let mut visited: BTreeSet<String> = BTreeSet::new();
            visited.insert(page.address.clone());
            let mut cursor = resolve_against(&page.address, first);
            let mut hops = 0;
            while let Some(url) = cursor {
                if !visited.insert(url.clone()) {
                    loop_found = true;
                    break;
                }
                hops += 1;
                if hops > 50 {
                    break;
                }
                let next = ctx.pages.get(&url).and_then(|i| {
                    let snap = ctx_pages(ctx, *i);
                    snap.rel_next
                        .first()
                        .or_else(|| snap.rel_prev.first())
                        .cloned()
                });
                cursor = next.and_then(|n| resolve_against(&url, &n));
            }
        }
        push(&mut out, "PAGINATION_PAGINATION_LOOP", loop_found);
        // sequence error: a prev link's target must list this page as its next, and a
        // next link's target must list this page as its prev.
        let mut sequence_error = false;
        for prev in page.rel_prev.iter() {
            if let Some(prev_url) = resolve_against(&page.address, prev) {
                if let Some(pidx) = ctx.pages.get(&prev_url) {
                    let prev_page = ctx_pages(ctx, *pidx);
                    let points_back = prev_page
                        .rel_next
                        .iter()
                        .filter_map(|n| resolve_against(&prev_url, n))
                        .any(|n| n == page.address);
                    if !points_back {
                        sequence_error = true;
                    }
                }
            }
        }
        for next in page.rel_next.iter() {
            if let Some(next_url) = resolve_against(&page.address, next) {
                if let Some(nidx) = ctx.pages.get(&next_url) {
                    let next_page = ctx_pages(ctx, *nidx);
                    let points_back = next_page
                        .rel_prev
                        .iter()
                        .filter_map(|p| resolve_against(&next_url, p))
                        .any(|p| p == page.address);
                    if !points_back {
                        sequence_error = true;
                    }
                }
            }
        }
        push(&mut out, "PAGINATION_SEQUENCE_ERROR", sequence_error);
        // The Pagination tab's three presence filters. "First Page" is a page of a series with a
        // next and no previous; "Paginated 2+" is any page that names a previous one.
        push(
            &mut out,
            "PAGINATION_CONTAINS_PAGINATION",
            !page.rel_next.is_empty() || !page.rel_prev.is_empty(),
        );
        push(
            &mut out,
            "PAGINATION_FIRST_PAGE",
            !page.rel_next.is_empty() && page.rel_prev.is_empty(),
        );
        push(
            &mut out,
            "PAGINATION_PAGINATED_2_PLUS",
            !page.rel_prev.is_empty(),
        );
    }

    // ---------- directives ----------
    if html {
        let directives: Vec<String> = page
            .meta_robots
            .iter()
            .chain(page.x_robots.iter())
            .flat_map(|d| crate::indexability::directive_list(d))
            .collect();
        let has = |d: &str| directives.iter().any(|x| x == d);
        push(&mut out, "DIRECTIVES_NOINDEX", has("noindex"));
        push(&mut out, "DIRECTIVES_NOFOLLOW", has("nofollow"));
        push(&mut out, "DIRECTIVES_NONE", has("none"));
        push(&mut out, "DIRECTIVES_NOSNIPPET", has("nosnippet"));
        push(&mut out, "DIRECTIVES_NOODP", has("noodp"));
        push(&mut out, "DIRECTIVES_NOYDIR", has("noydir"));
        push(&mut out, "DIRECTIVES_NOIMAGEINDEX", has("noimageindex"));
        push(&mut out, "DIRECTIVES_NOTRANSLATE", has("notranslate"));
        // The Directives tab's "Index" and "Follow" filters are the presence side of the two
        // issues above: they are STAT filters, so nothing tagged them and the tab could never
        // select a page that simply allows indexing. `none` is shorthand for both directives.
        push(
            &mut out,
            "DIRECTIVES_INDEX",
            !has("noindex") && !has("none"),
        );
        push(
            &mut out,
            "DIRECTIVES_FOLLOW",
            !has("nofollow") && !has("none"),
        );
        // `DIRECTIVES_REFRESH` is a stat filter with no registry entry: it reports the stored
        // meta refresh, which `storeMetaRefresh` decides whether to keep.
        push(&mut out, "DIRECTIVES_REFRESH", page.meta_refresh.is_some());
        push(
            &mut out,
            "DIRECTIVES_UNAVAILABLE_AFTER",
            directives
                .iter()
                .any(|d| d.starts_with("unavailable_after")),
        );
        push(
            &mut out,
            "DIRECTIVES_OUTSIDE_HEAD",
            page.meta_robots_outside_head,
        );
    }

    // ---------- hreflang ----------
    if html {
        let self_target = Some(page.address.clone());
        // "Contains hreflang" is the presence side of the issue below; nothing produced it, so
        // the filter could never select the pages that do carry annotations.
        push(
            &mut out,
            "HREFLANG_CONTAINS_HREFLANG",
            !page.hreflang.is_empty(),
        );
        push(
            &mut out,
            "HREFLANG_MISSING_SELF_REFERENCE",
            !page.hreflang.is_empty()
                && !page.hreflang.iter().any(|h| {
                    resolve_against(&page.address, &h.url).as_deref() == self_target.as_deref()
                }),
        );
        push(
            &mut out,
            "HREFLANG_SELF_REFERENCE_ONLY",
            page.hreflang.len() == 1
                && page
                    .hreflang
                    .first()
                    .map(|h| {
                        resolve_against(&page.address, &h.url).as_deref() == self_target.as_deref()
                    })
                    .unwrap_or(false),
        );
        let mut wrong_codes = false;
        let mut multiple_entries = false;
        let mut seen: HashSet<&str> = HashSet::new();
        for h in &page.hreflang {
            if !valid_hreflang(&h.lang) {
                wrong_codes = true;
            }
            if !seen.insert(h.lang.as_str()) {
                multiple_entries = true;
            }
        }
        push(&mut out, "HREFLANG_INCORRECT_LANGUAGE_CODES", wrong_codes);
        push(&mut out, "HREFLANG_MULTIPLE_ENTRIES", multiple_entries);
        push(
            &mut out,
            "HREFLANG_MISSING_XDEFAULT",
            !page.hreflang.is_empty()
                && !page
                    .hreflang
                    .iter()
                    .any(|h| h.lang.eq_ignore_ascii_case("x-default")),
        );
        push(
            &mut out,
            "HREFLANG_HTML_LANG_MISMATCH",
            page.hreflang
                .iter()
                .any(|h| matches!(resolve_against(&page.address, &h.url).as_deref(), Some(u) if u == page.address) && !langs_match(&h.lang, page.html_lang.as_deref())),
        );
        push(
            &mut out,
            "HREFLANG_NOT_USING_CANONICAL",
            page.hreflang.iter().any(|h| {
                matches!(resolve_against(&page.address, &h.url).as_deref(), Some(u) if u == page.address)
                    && page.canonical().and_then(|c| resolve_against(&page.address, c)) != self_target
            }),
        );
        push(
            &mut out,
            "HREFLANG_OUTSIDE_HEAD",
            page.hreflang_outside_head,
        );
        // return links against crawled alternates
        let mut non_200 = false;
        let mut unlinked = false;
        let mut missing_return = false;
        let mut inconsistent = false;
        for h in &page.hreflang {
            let Some(target) = resolve_against(&page.address, &h.url) else {
                continue;
            };
            if target == page.address {
                continue;
            }
            if let Some(tidx) = ctx.pages.get(&target) {
                let tp = &ctx_pages(ctx, *tidx);
                if !(200..300).contains(&tp.status_code) {
                    non_200 = true;
                }
                if tp.unique_inlinks == 0 {
                    unlinked = true;
                }
                let back = ctx.hreflang_of.get(&target);
                let returns = back
                    .map(|entries| {
                        entries.iter().any(|(_, u)| {
                            resolve_against(&target, u).as_deref() == Some(page.address.as_str())
                        })
                    })
                    .unwrap_or(false);
                if !returns {
                    missing_return = true;
                }
                if tp.indexability == Indexability::NonIndexable {
                    push(&mut out, "HREFLANG_NO_INDEX_RETURN_LINKS", true);
                }
                if let Some(tc) = tp.canonical.as_ref() {
                    let canonical_target = resolve_against(&target, tc);
                    if canonical_target.as_deref() != Some(target.as_str()) {
                        push(&mut out, "HREFLANG_NON_CANONICAL_RETURN_LINKS", true);
                    }
                }
                // A canonical on the target does not exempt it from naming the right language
                // on the way back, so these are independent checks rather than else-if.
                if let Some(entries) = back {
                    if let Some((lang_back, _)) = entries.iter().find(|(_, u)| {
                        resolve_against(&target, u).as_deref() == Some(page.address.as_str())
                    }) {
                        if !langs_match(lang_back, Some(&h.lang)) {
                            inconsistent = true;
                        }
                    }
                }
            }
        }
        push(&mut out, "HREFLANG_NON_200_HREFLANG_URLS", non_200);
        push(&mut out, "HREFLANG_UNLINKED_HREFLANG_URLS", unlinked);
        push(&mut out, "HREFLANG_MISSING_RETURN_LINKS", missing_return);
        push(
            &mut out,
            "HREFLANG_INCONSISTENT_LANGUAGE_RETURN_LINKS",
            inconsistent,
        );
    }

    // ---------- javascript (rendered) ----------
    if let Some(js) = &page.js {
        push(
            &mut out,
            "JAVASCRIPT_TITLE_JS_ONLY",
            page.titles.iter().all(|t| t.trim().is_empty())
                && js
                    .title
                    .as_deref()
                    .map(|t| !t.trim().is_empty())
                    .unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_TITLE_JS_UPDATED",
            js.title
                .as_deref()
                .map(|t| {
                    page.titles
                        .first()
                        .map(|p| p.trim() != t.trim())
                        .unwrap_or(false)
                })
                .unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_H1_JS_ONLY",
            page.h1.is_empty() && !js.h1.is_empty(),
        );
        push(
            &mut out,
            "JAVASCRIPT_H1_JS_UPDATED",
            !js.h1.is_empty()
                && page
                    .h1
                    .first()
                    .map(|h| Some(h) != js.h1.first())
                    .unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_METADESCRIPTION_JS_ONLY",
            page.meta_descriptions.is_empty()
                && js
                    .meta_description
                    .as_deref()
                    .map(|d| !d.is_empty())
                    .unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_METADESCRIPTION_JS_UPDATED",
            js.meta_description
                .as_deref()
                .map(|d| {
                    page.meta_descriptions
                        .first()
                        .map(|p| p.trim() != d.trim())
                        .unwrap_or(false)
                })
                .unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_CANONICAL_JS_ONLY",
            page.canonical().is_none() && js.canonical.is_some(),
        );
        push(
            &mut out,
            "JAVASCRIPT_CANONICAL_MISMATCH",
            page.canonical().is_some()
                && js.canonical.is_some()
                && page.canonical() != js.canonical.as_deref(),
        );
        push(
            &mut out,
            "JAVASCRIPT_NO_INDEX_ONLY_IN_HTML",
            page.indexability_status.as_deref() == Some(crate::indexability::REASON_NOINDEX)
                && !js.noindex,
        );
        push(
            &mut out,
            "JAVASCRIPT_NO_FOLLOW_ONLY_IN_HTML",
            !page.follow && page.js.as_ref().map(|j| !j.nofollow).unwrap_or(false),
        );
        push(
            &mut out,
            "JAVASCRIPT_PAGES_WITH_BLOCKED_RESOURCES",
            !js.blocked_resources.is_empty(),
        );
        push(
            &mut out,
            "JAVASCRIPT_PAGES_WITH_JS_ERRORS",
            !js.errors.is_empty(),
        );
    }
    push(
        &mut out,
        "JAVASCRIPT_OLD_AJAX_CRAWLING_SCHEME",
        page.address.contains("#!"),
    );
    push(
        &mut out,
        "JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG",
        page.meta_fragment_tag,
    );
    // Both are facts about the served HTML, so they do not need a rendered page.
    push(&mut out, "JAVASCRIPT_CONTAINS_JS_LINKS", page.has_js_links);
    push(
        &mut out,
        "JAVASCRIPT_CONTAINS_JS_CONTENT",
        page.has_js_content,
    );

    // ---------- AMP ----------
    if page.is_internal && page.kind == ContentKind::Html {
        // A page is treated as AMP when it declares the attribute, is reached through a
        // `rel="amphtml"` link (Discovery::Amp), or lives under an `/amp` path segment.
        let is_amp = page.html_amp_attr
            || page.discovery == crate::model::Discovery::Amp
            || page.address.contains("/amp/")
            || page.address.ends_with("/amp")
            || page.address.ends_with("-amp")
            || page.address.contains("-amp?");
        if is_amp {
            push(&mut out, "AMP_NON_200", page.status_code != 200);
            push(
                &mut out,
                "AMP_NON_INDEXABLE",
                page.indexability == Indexability::NonIndexable,
            );
            push(&mut out, "AMP_MISSING_AMP_TAG", !page.html_amp_attr);
            push(&mut out, "AMP_MISSING_DOCTYPE", !page.doctype_ok);
            push(&mut out, "AMP_MISSING_HEAD", page.missing_head);
            push(&mut out, "AMP_MISSING_BODY", page.missing_body);
            push(
                &mut out,
                "AMP_MISSING_CANONICAL",
                page.canonical().is_none(),
            );
            let canonical = page
                .canonical()
                .and_then(|c| resolve_against(&page.address, c));
            push(
                &mut out,
                "AMP_MISSING_CANONICAL_TO_NON_AMP",
                canonical
                    .as_ref()
                    .map(|c| c.contains("/amp") || c == &page.address)
                    .unwrap_or(true),
            );
            push(&mut out, "AMP_MISSING_CHARSET", !page.has_meta_charset);
            push(
                &mut out,
                "AMP_MISSING_VIEWPORT",
                page.viewport
                    .as_deref()
                    .map(|v| !v.replace(' ', "").contains("width=device-width"))
                    .unwrap_or(true),
            );
            push(&mut out, "AMP_MISSING_AMP_SCRIPT", !page.has_amp_script);
            push(
                &mut out,
                "AMP_MISSING_AMP_BOILERPLATE",
                !page.has_amp_boilerplate,
            );
            push(
                &mut out,
                "AMP_CONTAINS_DISALLOWED_HTML",
                !page.amp_disallowed.is_empty(),
            );
            // Beyond the structural AMP checks above, the validator flags a missing
            // `<html>` element, a non-charset first head child, and disallowed tags we
            // can see in the served markup.
            let other_amp_errors = !page.has_meta_charset
                || page.head_not_first
                || page
                    .amp_disallowed
                    .iter()
                    .any(|t| t == "frame" || t == "frameset" || t == "applet");
            push(&mut out, "AMP_OTHER_VALIDATION_ERRORS", other_amp_errors);
            push(
                &mut out,
                "AMP_INDEXABLE",
                page.indexability == Indexability::Indexable,
            );
            if let Some(c) = canonical.as_ref() {
                if let Some(cidx) = ctx.pages.get(c) {
                    push(
                        &mut out,
                        "AMP_NON_INDEXABLE_CANONICAL",
                        ctx_pages(ctx, *cidx).indexability == Indexability::NonIndexable,
                    );
                }
            }
        }
        // every page carrying an amphtml link needs the AMP page pointing back
        for amp in page.amphtml.iter() {
            if let Some(target) = resolve_against(&page.address, amp) {
                if let Some(tidx) = ctx.pages.get(&target) {
                    let amp_page = ctx_pages(ctx, *tidx);
                    let returns = amp_page
                        .canonical
                        .as_ref()
                        .and_then(|c| resolve_against(&target, c))
                        .map(|c| c == page.address)
                        .unwrap_or(false);
                    push(&mut out, "MISSING_NON_AMP_RETURN_LINK", !returns);
                }
            }
        }
    }

    // ---------- structured data ----------
    if marketing {
        push(
            &mut out,
            "STRUCTURED_DATA_MISSING_STRUCTURED_DATA",
            page.structured_data_types.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_PARSE_ERRORS",
            page.sd_parse_errors > 0,
        );
        push(
            &mut out,
            "STRUCTURED_DATA_VALIDATION_ERRORS",
            !page.sd_schema_errors.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_VALIDATION_WARNINGS",
            !page.sd_schema_warnings.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_GOOGLE_VALIDATION_ERRORS",
            !page.sd_google_errors.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_GOOGLE_VALIDATION_WARNINGS",
            !page.sd_google_warnings.is_empty(),
        );
        // The tab's presence filters, beside the issue filters above. They are STAT filters, so
        // nothing tagged a page with them and each export came back empty on a crawl full of
        // structured data.
        push(
            &mut out,
            "STRUCTURED_DATA_CONTAINS_STRUCTURED_DATA",
            !page.structured_data_types.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_MICRODATA_URLS",
            !page.sd_microdata.is_empty(),
        );
        push(
            &mut out,
            "STRUCTURED_DATA_JSONLD_URLS",
            !page.structured_data_raw.is_empty(),
        );
        push(&mut out, "STRUCTURED_DATA_RDFA_URLS", page.sd_rdfa);
        push(
            &mut out,
            "STRUCTURED_DATA_GOOGLE_FEATURE_DETECTED",
            !page.sd_google_features.is_empty(),
        );
    }

    // ---------- content ----------
    if marketing {
        push(
            &mut out,
            "CONTENT_DUPLICATES",
            page.hash
                .as_ref()
                .map(|h| ctx.hash_counts.get(h).copied().unwrap_or(0) > 1)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "CONTENT_NEAR_DUPLICATES",
            page.near_duplicates_count > 0,
        );
        push(
            &mut out,
            "CONTENT_LOW_CONTENT_PAGES",
            page.word_count
                .map(|w| w < cfg.low_content_word_count)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "CONTENT_LOREM_IPSUM_PLACEHOLDER",
            page.lorem_ipsum_count > 0,
        );
        push(
            &mut out,
            "CONTENT_READABILITY_DIFFICULT",
            page.readability
                .map(|r| (30.0..50.0).contains(&r))
                .unwrap_or(false),
        );
        push(
            &mut out,
            "CONTENT_READABILITY_VERY_DIFFICULT",
            page.readability.map(|r| r < 30.0).unwrap_or(false),
        );
        push(
            &mut out,
            "CONTENT_LANGUAGE_ERRORS_MISSPELT",
            page.spelling_errors.unwrap_or(0) > 0,
        );
        push(
            &mut out,
            "CONTENT_LANGUAGE_ERRORS_GRAMMAR",
            page.grammar_errors.unwrap_or(0) > 0,
        );
        push(&mut out, "CONTENT_SOFT_404_PAGES", is_soft_404(page, cfg));
        push(
            &mut out,
            "CONTENT_COSINE_SIMILARITY",
            page.ai
                .as_ref()
                .map(|a| a.semantically_similar_count > 0)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "CONTENT_LOW_RELEVANCE",
            page.ai
                .as_ref()
                .and_then(|a| a.relevance_score)
                .map(|s| s < cfg.ai.low_relevance_threshold as f64)
                .unwrap_or(false),
        );
    }

    // ---------- links ----------
    if html {
        let outs = ctx.outlinks.get(&page.address);
        let ins = ctx.inlinks.get(&page.address);
        let internal_outs: Vec<&LinkRow> = outs
            .map(|v| v.iter().filter(|l| l.is_internal).collect())
            .unwrap_or_default();
        push(
            &mut out,
            "LINKS_NO_INTERNAL_OUTLINKS",
            !internal_outs.is_empty() && internal_outs.iter().all(|l| !l.follow),
        );
        push(
            &mut out,
            "LINKS_NOFOLLOW_INTERNAL_OUTLINKS",
            internal_outs.iter().any(|l| !l.follow),
        );
        push(
            &mut out,
            "LINKS_NO_ANCHOR_TEXT_OUTLINKS",
            internal_outs.iter().any(|l| {
                l.anchor
                    .as_deref()
                    .map(|a| a.trim().is_empty())
                    .unwrap_or(true)
                    && l.alt
                        .as_deref()
                        .map(|a| a.trim().is_empty())
                        .unwrap_or(true)
            }),
        );
        push(
            &mut out,
            "LINKS_NON_DESCRIPTIVE_ANCHOR_TEXT_OUTLINKS",
            internal_outs.iter().any(|l| {
                l.anchor
                    .as_deref()
                    .map(|a| {
                        let a = a.trim().to_ascii_lowercase();
                        cfg.non_descriptive_anchor_text.iter().any(|p| p == &a)
                    })
                    .unwrap_or(false)
            }),
        );
        push(
            &mut out,
            "LINKS_HIGH_EXTERNAL_OUTLINKS",
            page.external_outlinks > cfg.high_external_outlinks,
        );
        push(
            &mut out,
            "LINKS_HIGH_INTERNAL_OUTLINKS",
            page.unique_outlinks > cfg.high_internal_outlinks,
        );
        push(
            &mut out,
            "LINKS_HIGH_CRAWL_DEPTH",
            page.crawl_depth as u32 > cfg.high_crawl_depth,
        );
        push(
            &mut out,
            "LINKS_LOCAL_HOST_OUTLINKS",
            outs.map(|v| {
                v.iter()
                    .any(|l| l.to.contains("localhost") || l.to.contains("127.0.0.1"))
            })
            .unwrap_or(false),
        );
        push(
            &mut out,
            "LINKS_CONTAINS_UNCRAWLABLE",
            outs.map(|v| v.iter().any(|l| l.link_type == "Uncrawlable"))
                .unwrap_or(false),
        );
        push(
            &mut out,
            "LINKS_EMPTY_HREF_OUTLINKS",
            page.empty_anchor_tags > 0,
        );
        if let Some(ins) = ins {
            let has_follow = ins.iter().any(|l| l.follow);
            let has_nofollow = ins.iter().any(|l| !l.follow);
            push(
                &mut out,
                "LINKS_FOLLOW_NOFOLLOW_INLINKS",
                has_follow && has_nofollow,
            );
            push(
                &mut out,
                "LINKS_INTERNAL_NOFOLLOW_INLINKS_ONLY",
                !ins.is_empty() && !has_follow,
            );
            push(
                &mut out,
                "LINKS_NON_INDEXABLE_PAGE_INLINKS_ONLY",
                !ins.is_empty()
                    && ins.iter().all(|l| {
                        ctx.pages
                            .get(&l.from)
                            .map(|i| ctx_pages(ctx, *i).indexability == Indexability::NonIndexable)
                            .unwrap_or(true)
                    }),
            );
        }
    }

    // ---------- social ----------
    if marketing {
        let og_present = !page.social.og_url.is_empty()
            || !page.social.og_title.is_empty()
            || !page.social.og_description.is_empty()
            || !page.social.og_image.is_empty();
        push(&mut out, "SOCIAL_OG_MISSING", !og_present);
        push(
            &mut out,
            "SOCIAL_OG_INCOMPLETE",
            og_present
                && (page.social.og_url.is_empty()
                    || page.social.og_title.is_empty()
                    || page.social.og_description.is_empty()
                    || page.social.og_image.is_empty()),
        );
        push(
            &mut out,
            "SOCIAL_OG_MULTIPLE",
            page.social.og_title.len() > 1
                || page.social.og_description.len() > 1
                || page.social.og_image.len() > 1,
        );
        push(
            &mut out,
            "SOCIAL_OG_DUPLICATE_TITLE",
            page.social
                .og_title
                .first()
                .map(|t| ctx.og_title_counts.get(t).copied().unwrap_or(0) > 1)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "SOCIAL_OG_DUPLICATE_DESCRIPTION",
            page.social
                .og_description
                .first()
                .map(|t| ctx.og_desc_counts.get(t).copied().unwrap_or(0) > 1)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "SOCIAL_OG_NON_CANONICAL_URL",
            page.social
                .og_url
                .first()
                .map(|u| {
                    resolve_against(&page.address, u).as_deref()
                        != page
                            .canonical()
                            .and_then(|c| resolve_against(&page.address, c))
                            .as_deref()
                            .or(Some(page.address.as_str()))
                })
                .unwrap_or(false),
        );
        push(
            &mut out,
            "SOCIAL_OG_IMAGE_RELATIVE",
            page.social.og_image.iter().any(|i| !i.starts_with("http")),
        );
        push(
            &mut out,
            "SOCIAL_OG_IMAGE_NON_200",
            page.social.og_image.iter().any(|i| {
                ctx.image_status
                    .get(i)
                    .map(|(s, _, _)| *s != 200)
                    .unwrap_or(false)
            }),
        );
        push(
            &mut out,
            "SOCIAL_OG_IMAGE_OVER_5MB",
            page.social.og_image.iter().any(|i| {
                ctx.image_status
                    .get(i)
                    .and_then(|(_, s, _)| *s)
                    .map(|s| s > 5_000_000)
                    .unwrap_or(false)
            }),
        );
        push(
            &mut out,
            "SOCIAL_OG_OUTSIDE_HEAD",
            page.social.outside_head > 0,
        );
        for image in page.social.og_image.iter() {
            if let Some((w, h)) = ctx.image_dims.get(image) {
                let ratio = *w as f64 / (*h).max(1) as f64;
                if *w < 1200 || *h < 630 || (ratio - 1.91).abs() > 0.2 {
                    push(&mut out, "SOCIAL_OG_IMAGE_INCORRECT_SIZE", true);
                }
            }
            if let Some((status, size, ct)) = ctx.image_status.get(image) {
                if *status == 200 {
                    let ok = ct
                        .as_deref()
                        .map(|c| {
                            c.contains("jpeg")
                                || c.contains("jpg")
                                || c.contains("png")
                                || c.contains("webp")
                        })
                        .unwrap_or(false);
                    push(&mut out, "SOCIAL_OG_IMAGE_INVALID", !ok);
                }
                if size.unwrap_or(0) > 5_000_000 {
                    push(&mut out, "SOCIAL_OG_IMAGE_OVER_5MB", true);
                }
            }
        }
        let x_present =
            !page.social.twitter_card.is_empty() || !page.social.twitter_title.is_empty();
        push(&mut out, "SOCIAL_X_MISSING", !x_present);
        push(
            &mut out,
            "SOCIAL_X_INCOMPLETE",
            x_present
                && (page.social.twitter_card.is_empty()
                    || page.social.twitter_title.is_empty()
                    || page.social.twitter_description.is_empty()
                    || page.social.twitter_image.is_empty()),
        );
        push(
            &mut out,
            "SOCIAL_X_MULTIPLE",
            page.social.twitter_title.len() > 1 || page.social.twitter_image.len() > 1,
        );
        push(
            &mut out,
            "SOCIAL_X_DUPLICATE_TITLE",
            page.social
                .twitter_title
                .first()
                .map(|t| ctx.tw_title_counts.get(t).copied().unwrap_or(0) > 1)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "SOCIAL_X_DUPLICATE_DESCRIPTION",
            page.social
                .twitter_description
                .first()
                .map(|t| ctx.tw_desc_counts.get(t).copied().unwrap_or(0) > 1)
                .unwrap_or(false),
        );
        push(
            &mut out,
            "SOCIAL_X_USING_PROPERTY",
            page.social.using_property > 0,
        );
        push(
            &mut out,
            "SOCIAL_X_IMAGE_RELATIVE",
            page.social
                .twitter_image
                .iter()
                .any(|i| !i.starts_with("http")),
        );
        push(
            &mut out,
            "SOCIAL_X_IMAGE_NON_200",
            page.social.twitter_image.iter().any(|i| {
                ctx.image_status
                    .get(i)
                    .map(|(s, _, _)| *s != 200)
                    .unwrap_or(false)
            }),
        );
        push(
            &mut out,
            "SOCIAL_X_OUTSIDE_HEAD",
            page.social.outside_head > 0,
        );
        for image in page.social.twitter_image.iter() {
            if let Some((w, h)) = ctx.image_dims.get(image) {
                let ratio = *w as f64 / (*h).max(1) as f64;
                if *w < 1200 || *h < 630 || (ratio - 1.91).abs() > 0.2 {
                    push(&mut out, "SOCIAL_X_IMAGE_INCORRECT_SIZE", true);
                }
            }
            if let Some((status, size, ct)) = ctx.image_status.get(image) {
                if *status == 200 {
                    let ok = ct
                        .as_deref()
                        .map(|c| {
                            c.contains("jpeg")
                                || c.contains("jpg")
                                || c.contains("png")
                                || c.contains("webp")
                        })
                        .unwrap_or(false);
                    push(&mut out, "SOCIAL_X_IMAGE_INVALID", !ok);
                }
                if size.unwrap_or(0) > 5_000_000 {
                    push(&mut out, "SOCIAL_X_IMAGE_OVER_5MB", true);
                }
            }
        }
    }

    // ---------- mobile ----------
    // The Spider sources viewport, target-size, content-width and font-size from
    // PageSpeed's mobile audits (PageSpeedMetricsItem.TARGET_SIZE / CONTENT_WIDTH /
    // FONT_DISPLAY_SIZE / OPTIMIZE_VIEWPORT_FOR_MOBILE); the structural checks below run
    // from the served HTML when no PSI row exists.
    if html {
        push(&mut out, "MOBILE_VIEWPORT_NOT_SET", page.viewport.is_none());
        push(
            &mut out,
            "MOBILE_UNSUPPORTED_PLUGINS",
            page.has_object_embed,
        );
        push(
            &mut out,
            "MOBILE_MOBILE_ALTERNATE_LINK",
            !page.mobile_alternate.is_empty(),
        );
        if let Some(psi) = &page.psi {
            let audit = |id: &str| psi.audits.get(id).copied();
            push(
                &mut out,
                "MOBILE_TARGET_SIZE",
                audit("target-size").map(|s| s < 0.9).unwrap_or(false),
            );
            push(
                &mut out,
                "MOBILE_ILLEGIBLE_FONT_SIZE",
                audit("font-size").map(|v| v > 0.0).unwrap_or(false),
            );
            // `content-width`: "Pages with content that is smaller or larger than the viewport
            // width ... Lighthouse flags pages whose width isn't equal to the width of the
            // viewport." The value is how many elements are too wide, so 0 is the pass. Deriving
            // it from the viewport meta made it fire on every page that simply lacked a viewport,
            // together with MOBILE_VIEWPORT_NOT_SET - two issues for one cause.
            push(
                &mut out,
                "MOBILE_CONTENT_NOT_SIZED_CORRECTLY",
                audit("content-width").map(|v| v > 0.0).unwrap_or(false),
            );
            if let Some(score) = audit("viewport") {
                if score == 0.0 {
                    push(&mut out, "MOBILE_VIEWPORT_NOT_SET", true);
                }
            }
            if let Some(ms) = audit("content-width-insight") {
                if ms > 0.0 {
                    push(&mut out, "MOBILE_CONTENT_NOT_SIZED_CORRECTLY", true);
                }
            }
        }
    }

    // ---------- accessibility (axe-core results recorded by `accessibility.rs`) ----------
    // Every rule the Spider maps to a filter is emitted from the page's axe results; the
    // static subset below only runs when axe was not executed for this page, so a crawl
    // without a browser still reports the structural rules it can prove.
    if marketing {
        if page.axe.is_empty() {
            push(
                &mut out,
                "ACCESSIBILITY_RULE_DOCUMENT_TITLE",
                page.titles.iter().all(|t| t.trim().is_empty()),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_PAGE_HAS_HEADING_ONE",
                page.h1.is_empty(),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_EMPTY_HEADING",
                page.h1
                    .iter()
                    .chain(page.h2.iter())
                    .any(|h| h.trim().is_empty()),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_HTML_HAS_LANG",
                page.html_lang.is_none(),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_HEADING_ORDER",
                non_sequential_headings(page),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_IMAGE_ALT",
                page.images.iter().any(|i| {
                    i.alt
                        .as_deref()
                        .map(|a| a.trim().is_empty())
                        .unwrap_or(true)
                }),
            );
            // An image whose alt text repeats adjacent text is redundant for a screen reader.
            push(
                &mut out,
                "ACCESSIBILITY_RULE_IMAGE_REDUNDANT_ALT",
                page.images.iter().any(|img| {
                    img.alt
                        .as_deref()
                        .map(|alt| {
                            let alt = alt.trim().to_lowercase();
                            !alt.is_empty()
                                && page.h1.iter().any(|h| h.to_lowercase().contains(&alt))
                        })
                        .unwrap_or(false)
                }),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_FRAME_TITLE",
                page.iframes_missing_title > 0,
            );
            push(&mut out, "ACCESSIBILITY_RULE_FRAME_TITLE_UNIQUE", {
                let mut seen: Vec<&String> = Vec::new();
                let mut duplicate = false;
                for title in page.iframe_titles.iter().filter(|t| !t.trim().is_empty()) {
                    if seen.contains(&title) {
                        duplicate = true;
                    } else {
                        seen.push(title);
                    }
                }
                duplicate
            });
            push(
                &mut out,
                "ACCESSIBILITY_RULE_META_REFRESH",
                page.meta_refresh.is_some(),
            );
            push(
                &mut out,
                "ACCESSIBILITY_RULE_HTML_LANG_VALID",
                page.html_lang
                    .as_deref()
                    .map(|l| !crate::issues::valid_lang_tag(l))
                    .unwrap_or(false),
            );
        } else {
            for key in page.axe.keys() {
                push(&mut out, key, true);
            }
        }
    }

    // ---------- page speed ----------
    if let Some(psi) = &page.psi {
        for opp in &psi.opportunities {
            let key = match opp.id.as_str() {
                "unminified-css" => Some("PAGESPEED_UNMINIFIED_CSS"),
                "unminified-javascript" => Some("PAGESPEED_UNMINIFIED_JAVASCRIPT"),
                "unused-css-rules" => Some("PAGESPEED_UNUSED_CSS_RULES"),
                "unused-javascript" => Some("PAGESPEED_UNUSED_JAVASCRIPT"),
                "bootup-time" => Some("PAGESPEED_BOOTUP_TIME"),
                "mainthread-work-breakdown" => Some("PAGESPEED_MAIN_THREAD_WORK_BREAKDOWN"),
                "layout-shifts" | "layout-shift-elements" => {
                    Some("PAGESPEED_LAYOUT_SHIFT_CULPRITS")
                }
                "server-response-time" | "document-latency-insight" => {
                    Some("PAGESPEED_DOCUMENT_LATENCY_INSIGHT")
                }
                "dom-size" | "dom-size-insight" => Some("PAGESPEED_OPTIMIZE_DOM_SIZE"),
                "font-display" => Some("PAGESPEED_FONT_DISPLAY"),
                "modern-image-formats" | "uses-optimized-images" | "image-delivery-insight" => {
                    Some("PAGESPEED_IMPROVE_IMAGE_DELIVERY")
                }
                "legacy-javascript" | "legacy-javascript-insight" => {
                    Some("PAGESPEED_LEGACY_JAVASCRIPT")
                }
                "render-blocking-resources" | "render-blocking-insight" => {
                    Some("PAGESPEED_RENDER_BLOCKING_REQUESTS")
                }
                "uses-long-cache-ttl" | "cache-insight" => {
                    Some("PAGESPEED_USE_EFFICIENT_CACHE_LIFETIMES")
                }
                "lcp-discovery-insight" => Some("PAGESPEED_LCP_REQUEST_DISCOVERY"),
                "forced-reflow-insight" => Some("PAGESPEED_FORCED_REFLOW"),
                "network-requests" | "total-byte-weight" => {
                    Some("PAGESPEED_AVOID_ENORMOUS_NETWORK_PAYLOADS")
                }
                "network-dependency-tree-insight" => Some("PAGESPEED_NETWORK_DEPENDENCY_TREE"),
                "duplicated-javascript" | "duplicated-javascript-insight" => {
                    Some("PAGESPEED_DUPLICATED_JAVASCRIPT")
                }
                _ => None,
            };
            if let Some(k) = key {
                if opp.score.map(|s| s < 0.9).unwrap_or(true) {
                    out.push(k.to_string());
                }
            }
        }
    }

    // ---------- analytics (GA4) and Search Console ----------
    if html {
        let ga_views = page
            .extraction
            .get("GA Pageviews")
            .and_then(|v| v.parse::<f64>().ok());
        let ga_bounce = page
            .extraction
            .get("GA Bounce Rate")
            .and_then(|v| v.parse::<f64>().ok());
        if let Some(bounce) = ga_bounce {
            push(&mut out, "GA_HIGH_BOUNCE_RATE", bounce > 70.0);
        }
        if !page.extraction.contains_key("GA Pageviews") && !cfg.google_analytics_4.enabled {
            // no GA data attached
        }
        if cfg.google_analytics_4.enabled {
            push(&mut out, "GA_NO_GA_DATA", marketing && ga_views.is_none());
            push(
                &mut out,
                "GA_ORPHAN_URLS",
                ga_views.unwrap_or(0.0) == 0.0 && page.unique_inlinks == 0,
            );
            push(
                &mut out,
                "GA_NON_INDEXABLE_WITH_GA_DATA",
                page.indexability == Indexability::NonIndexable && ga_views.unwrap_or(0.0) > 0.0,
            );
        }
        let gsc_impressions = page
            .extraction
            .get("GSC Impressions")
            .and_then(|v| v.parse::<f64>().ok());
        if cfg.google_search_console.enabled {
            push(
                &mut out,
                "GSC_NO_DATA",
                marketing && gsc_impressions.is_none(),
            );
            push(
                &mut out,
                "GSC_ORPHAN_URLS",
                gsc_impressions.unwrap_or(0.0) == 0.0 && page.unique_inlinks == 0,
            );
            push(
                &mut out,
                "GSC_NON_INDEXABLE_WITH_GSC_DATA",
                page.indexability == Indexability::NonIndexable
                    && gsc_impressions.unwrap_or(0.0) > 0.0,
            );
            let verdict = page
                .extraction
                .get("GSC Verdict")
                .cloned()
                .unwrap_or_default();
            if !verdict.is_empty() {
                push(
                    &mut out,
                    "GSC_INDEXABLE_URL_NOT_INDEXED",
                    verdict.eq_ignore_ascii_case("NEUTRAL") || verdict.eq_ignore_ascii_case("FAIL"),
                );
                push(
                    &mut out,
                    "GSC_URL_NOT_ON_GOOGLE",
                    !verdict.eq_ignore_ascii_case("PASS"),
                );
                push(
                    &mut out,
                    "GSC_URL_ON_GOOGLE_WITH_ISSUES",
                    page.extraction
                        .get("GSC Coverage State")
                        .map(|s| s.contains("issues") || s.contains("Excluded"))
                        .unwrap_or(false),
                );
                push(
                    &mut out,
                    "GSC_USER_CANONICAL_NOT_SELECTED",
                    page.extraction
                        .get("GSC User Canonical")
                        .map(|c| c != &page.address)
                        .unwrap_or(false),
                );
                push(
                    &mut out,
                    "GSC_PAGE_NOT_MOBILE_FRIENDLY",
                    page.extraction
                        .get("GSC Mobile Usable")
                        .map(|v| v == "false")
                        .unwrap_or(false),
                );
                push(
                    &mut out,
                    "GSC_AMP_URL_INVALID",
                    page.extraction
                        .get("GSC AMP Valid")
                        .map(|v| v == "false")
                        .unwrap_or(false),
                );
                push(
                    &mut out,
                    "GSC_RICH_RESULT_INVALID",
                    page.extraction
                        .get("GSC Rich Results Errors")
                        .map(|v| v != "0" && !v.is_empty())
                        .unwrap_or(false),
                );
            }
        }
    }

    // ---------- sitemaps ----------
    if page.is_internal && html && !ctx.sitemap_counts.is_empty() {
        push(
            &mut out,
            "SITEMAPS_NOT_IN_SITEMAP",
            marketing && !page.in_sitemap,
        );
        push(&mut out, "SITEMAPS_URLS_IN_SITEMAP", page.in_sitemap);
        push(
            &mut out,
            "SITEMAPS_NON_INDEXABLE_URL_IN_SITEMAP",
            page.in_sitemap && page.indexability == Indexability::NonIndexable,
        );
    }
    push(
        &mut out,
        "SITEMAPS_IN_MULTIPLE_SITEMAPS",
        page.sitemap_count > 1,
    );
    push(
        &mut out,
        "SITEMAPS_ORPHAN_URL",
        // "Only in a sitemap, not discovered during the crawl": a stylesheet link does not make
        // a page discovered, so this asks about hyperlinks rather than the inlink count.
        page.discovery == crate::model::Discovery::Sitemap
            && !ctx.hyperlink_targets.contains(&page.address)
            && html,
    );

    // ---------- analytics / search console ----------
    if page.ai.is_some() && marketing {
        // AI tab issues are represented by the AI columns, not the issue registry.
    }

    out.sort();
    out.dedup();
    out
}

// small accessors that avoid borrowing the whole crawl inside page_issues
fn ctx_pages(ctx: &Ctx, idx: usize) -> &PageSnap {
    &ctx.snaps[idx]
}

fn ctx_pages_bookmarks(ctx: &Ctx, idx: usize) -> Vec<String> {
    ctx.snaps[idx].bookmarks.clone()
}

fn resolve_against(base: &str, href: &str) -> Option<String> {
    url::Url::parse(base)
        .ok()
        .and_then(|b| b.join(href).ok())
        .map(|u| crate::urls::normalize(&u))
}

fn langs_match(a: &str, b: Option<&str>) -> bool {
    let Some(b) = b else { return false };
    let norm = |s: &str| s.to_ascii_lowercase().replace('_', "-");
    let a = norm(a);
    let b = norm(b);
    if a == "x-default" {
        return true;
    }
    if a == b {
        return true;
    }
    // `en` is consistent with `en-gb`, but `en-gb` is not consistent with `en-us`
    a.split('-').next() == b.split('-').next() && (!a.contains('-') || !b.contains('-') || a == b)
}

fn valid_hreflang(code: &str) -> bool {
    let c = code.trim().to_ascii_lowercase();
    if c == "x-default" {
        return true;
    }
    let mut parts = c.split('-');
    let lang = parts.next().unwrap_or("");
    if lang.len() != 2 || !lang.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return false;
    }
    if let Some(region) = parts.next() {
        if region.len() != 2 || !region.chars().all(|ch| ch.is_ascii_alphabetic()) {
            return false;
        }
    }
    parts.next().is_none()
}

/// True when a heading level is skipped in the document order (h1 then h3, …).
fn non_sequential_headings(page: &Page) -> bool {
    let mut last = 0u8;
    for level in page.heading_sequence.iter().filter_map(|h| {
        h.strip_prefix('h')
            .and_then(|n| n.chars().next())
            .and_then(|c| c.to_digit(10))
            .map(|d| d as u8)
    }) {
        if last > 0 && level > last + 1 {
            return true;
        }
        last = level;
    }
    false
}

/// BCP-47 language tag, leniently, as `html-lang-valid` checks it.
pub fn valid_lang_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if primary.is_empty() || primary.len() > 8 || !primary.chars().all(|c| c.is_ascii_alphabetic())
    {
        return false;
    }
    parts.all(|p| !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// True when the declared content type contradicts what the URL extension implies.
///
/// Comparing the served type against the kind derived from that same type is tautological,
/// so the extension is the independent signal.
fn is_bad_mime_type(page: &Page) -> bool {
    let Some(ct) = page.content_type.as_deref() else {
        return false;
    };
    let ct = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if ct.is_empty() {
        return false;
    }
    let path = page.address.split(['?', '#']).next().unwrap_or("");
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let expected: &[&str] = match ext.as_str() {
        "css" => &["text/css"],
        "js" | "mjs" => &["javascript", "ecmascript"],
        "png" => &["image/png"],
        "jpg" | "jpeg" => &["image/jpeg"],
        "gif" => &["image/gif"],
        "webp" => &["image/webp"],
        "svg" => &["image/svg"],
        "pdf" => &["application/pdf"],
        "json" => &["application/json"],
        "xml" => &["xml"],
        "woff" | "woff2" => &["font", "woff"],
        "html" | "htm" => &["text/html", "application/xhtml"],
        _ => return false,
    };
    // A generic text/plain or text/html answer for a typed asset is the classic misconfig.
    !expected.iter().any(|e| ct.contains(e))
}

fn is_soft_404(page: &Page, cfg: &SpiderConfig) -> bool {
    if page.kind != ContentKind::Html || !(200..300).contains(&page.status_code) {
        return false;
    }
    let haystack = format!(
        "{} {}",
        page.titles.first().cloned().unwrap_or_default(),
        page.h1.first().cloned().unwrap_or_default()
    )
    .to_ascii_lowercase();
    let phrase_hit = cfg
        .soft_404_phrases
        .iter()
        .any(|p| haystack.contains(&p.to_ascii_lowercase()));
    phrase_hit || page.word_count.map(|w| w < 60).unwrap_or(false) && page.h1.is_empty()
}

/// Filter membership that is not an issue: content type filters, response code
/// buckets and each tab's `All` filter. The Spider's tabs are filters, so exports and
/// the MCP filter tools need these keys on every page.
fn stat_filters(page: &Page) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let prefix = if page.is_internal {
        "INTERNAL"
    } else {
        "EXTERNAL"
    };
    let kind_key = match page.kind {
        ContentKind::Html => "HTML",
        ContentKind::Css => "CSS",
        ContentKind::JavaScript => "JAVASCRIPT",
        ContentKind::Image => "IMAGES",
        ContentKind::Pdf => "PDF",
        ContentKind::Xml => "XML",
        ContentKind::Media => "MEDIA",
        ContentKind::Font => "FONTS",
        ContentKind::Plugin => "PLUGINS",
        ContentKind::Other => "OTHER",
        ContentKind::Unknown => "UNKNOWN",
    };
    v.push(format!("{prefix}_{kind_key}"));
    v.push(format!("{prefix}_ALL"));

    let code = page.status_code;
    let code_key = if code == 0 {
        Some("NO_RESPONSE")
    } else if (200..300).contains(&code) {
        Some("SUCCESS")
    } else if (300..400).contains(&code) {
        Some("REDIRECTION")
    } else if (400..500).contains(&code) {
        Some("CLIENT_ERROR")
    } else if (500..600).contains(&code) {
        Some("SERVER_ERROR")
    } else {
        None
    };
    if let Some(k) = code_key {
        v.push(format!("RESPONSE_CODE_{k}"));
        v.push(format!("RESPONSE_CODE_{prefix}_{k}"));
    }
    v.push("RESPONSE_CODE_ALL".to_string());
    v.push(format!("RESPONSE_CODE_{prefix}_ALL"));

    if page.is_internal && page.kind == ContentKind::Html && (200..300).contains(&code) {
        for tab in [
            "page_titles",
            "meta_description",
            "h1",
            "h2",
            "canonicals",
            "directives",
            "hreflang",
            "pagination",
            "security",
            "validation",
            "content",
            "links",
            "social",
            "mobile",
            "structured_data",
            "javascript",
            "amp",
            "accessibility",
            "page_speed",
        ] {
            if let Some(f) = spec::filter_by_label_key(&format!("tab.{tab}.filter.all")) {
                v.push(f.filter_key.clone());
            }
        }
        if page.indexability == Indexability::Indexable {
            if let Some(f) = spec::filter_by_label_key("tab.internal.filter.html") {
                v.push(f.filter_key.clone());
            }
        }
    }
    // The URL tab lists every internal URL, whatever its content type; restricting this to
    // non-HTML pages made "URL: All" return only images and PDFs.
    if page.is_internal {
        if let Some(f) = spec::filter_by_label_key("tab.url.filter.all") {
            v.push(f.filter_key.clone());
        }
    }
    v.sort();
    v.dedup();
    v
}

fn highest_priority(issues: &[String]) -> Option<String> {
    let mut best: Option<&str> = None;
    for key in issues {
        if let Some(i) = spec::issue(key) {
            let rank = match i.priority.as_str() {
                "HIGH" => 3,
                "MEDIUM" => 2,
                "LOW" => 1,
                _ => 0,
            };
            let cur = best
                .and_then(spec::issue)
                .map(|b| match b.priority.as_str() {
                    "HIGH" => 3,
                    "MEDIUM" => 2,
                    "LOW" => 1,
                    _ => 0,
                })
                .unwrap_or(0);
            if rank > cur {
                best = Some(key);
            }
        }
    }
    best.map(|s| s.to_string())
}
