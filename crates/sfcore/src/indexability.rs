//! Indexability: the Spider's indexable / non-indexable decision and its reason.

use crate::config::{RobotsTxtMode, SpiderConfig};
use crate::model::{ContentKind, Indexability, Page};

pub const REASON_NOT_CRAWLED: &str = "Not crawled";
pub const REASON_MAX_PAGE_SIZE: &str = "Max Page Size Exceeded";
pub const REASON_BLOCKED: &str = "Blocked by robots.txt";
pub const REASON_NO_RESPONSE: &str = "No Response";
pub const REASON_REDIRECTED: &str = "Redirected";
pub const REASON_SELF_META_REFRESH: &str = "Self Referencing Meta refresh";
pub const REASON_CLIENT_ERROR: &str = "Client Error";
pub const REASON_SERVER_ERROR: &str = "Server Error";
pub const REASON_CANONICALISED: &str = "Canonicalised";
pub const REASON_NOINDEX: &str = "noindex";
pub const REASON_UNAVAILABLE_AFTER: &str = "Unavailable After";
pub const REASON_PAGINATED: &str = "Paginated";

/// Set `indexability` and `indexability_status` on a page.
/// `self_canonical` is the normalised page URL; `blocked` is the robots.txt decision.
pub fn apply(page: &mut Page, cfg: &SpiderConfig, blocked: bool, self_url: &str) {
    page.follow = !page
        .meta_robots
        .iter()
        .chain(page.x_robots.iter())
        .any(|d| {
            directive_list(d)
                .iter()
                .any(|x| *x == "nofollow" || *x == "none")
        });

    if blocked {
        match cfg.robots_txt_mode {
            RobotsTxtMode::Ignore => {}
            _ => {
                page.indexability = Indexability::NonIndexable;
                page.indexability_status = Some(REASON_BLOCKED.into());
                return;
            }
        }
    }

    let code = page.status_code;
    if code == 0 {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_NO_RESPONSE.into());
        return;
    }
    if (300..400).contains(&code) {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_REDIRECTED.into());
        return;
    }
    if (400..500).contains(&code) {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_CLIENT_ERROR.into());
        return;
    }
    if (500..600).contains(&code) {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_SERVER_ERROR.into());
        return;
    }
    if page.status == REASON_MAX_PAGE_SIZE
        || page
            .size_bytes
            .map(|s| s > cfg.max_page_size_kb * 1024)
            .unwrap_or(false)
    {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_MAX_PAGE_SIZE.into());
        return;
    }
    if page.indexability_status.as_deref() == Some(REASON_MAX_PAGE_SIZE) {
        return;
    }

    if page.kind != ContentKind::Html {
        // Resources (images, CSS, JS, PDFs, XML) have no on-page directives; a 2xx
        // response makes them indexable, while the HTML checks below do not apply.
        page.indexability = Indexability::Indexable;
        page.indexability_status = None;
        return;
    }

    let directives = page
        .meta_robots
        .iter()
        .chain(page.x_robots.iter())
        .flat_map(|d| directive_list(d))
        .collect::<Vec<_>>();

    if directives.iter().any(|d| *d == "noindex" || *d == "none") {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_NOINDEX.into());
        return;
    }
    if let Some(unavailable) = directives
        .iter()
        .find_map(|d| d.strip_prefix("unavailable_after:"))
    {
        if unavailable_after_passed(unavailable.trim()) {
            page.indexability = Indexability::NonIndexable;
            page.indexability_status = Some(REASON_UNAVAILABLE_AFTER.into());
            return;
        }
    }
    if let Some(canonical) = page.canonical() {
        let normalised = normalise_ref(canonical, self_url);
        if normalised != self_url {
            page.indexability = Indexability::NonIndexable;
            page.indexability_status = Some(REASON_CANONICALISED.into());
            return;
        }
    }
    if !page.rel_prev.is_empty() {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_PAGINATED.into());
        return;
    }
    if cfg.respect_self_referencing_meta_refresh {
        if let Some(refresh) = page.meta_refresh.clone() {
            if let Some(target) = meta_refresh_target(&refresh) {
                if normalise_ref(&target, self_url) == self_url {
                    page.indexability = Indexability::NonIndexable;
                    page.indexability_status = Some(REASON_SELF_META_REFRESH.into());
                    return;
                }
            }
        }
    }

    page.indexability = Indexability::Indexable;
    page.indexability_status = None;
}

pub fn directive_list(value: &str) -> Vec<String> {
    value
        .split([',', ';'])
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn meta_refresh_target(content: &str) -> Option<String> {
    let idx = content.to_ascii_lowercase().find("url=")?;
    let rest = content[idx + 4..].trim();
    let target = rest.trim_matches(|c| c == '\'' || c == '"' || c == ' ');
    if target.is_empty() {
        None
    } else {
        Some(target.to_string())
    }
}

fn normalise_ref(href: &str, base: &str) -> String {
    match url::Url::parse(base).and_then(|b| b.join(href)) {
        Ok(u) => crate::urls::normalize(&u),
        Err(_) => href.to_string(),
    }
}

fn unavailable_after_passed(value: &str) -> bool {
    // RFC 850 / ISO-8601 style dates; fall back to "already passed" only when parseable.
    for fmt in ["%A, %d-%b-%y %H:%M:%S GMT", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(value, fmt) {
            return dt.and_utc() < chrono::Utc::now();
        }
    }
    for fmt in ["%Y-%m-%d", "%d %b %Y"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(value, fmt) {
            return d.and_hms_opt(0, 0, 0).unwrap().and_utc() < chrono::Utc::now();
        }
    }
    false
}

/// Robots-blocked resources still get a row, but never get parsed.
pub fn resource_indexability(page: &mut Page, blocked: bool) {
    if blocked {
        page.indexability = Indexability::NonIndexable;
        page.indexability_status = Some(REASON_BLOCKED.into());
    } else if (200..300).contains(&page.status_code) {
        page.indexability = Indexability::Indexable;
        page.indexability_status = None;
    }
}
