//! URL normalisation and the URL quality checks the URL tab reports.

use percent_encoding::{percent_decode_str, percent_encode, AsciiSet, CONTROLS};
use std::collections::BTreeMap;
use url::Url;

const FRAGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'`')
    .add(b'#')
    .add(b'?')
    .add(b'{')
    .add(b'}');

const PATH_SAFE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'|')
    .add(b'\\')
    .add(b'^');

/// Resolve `href` against `base`, dropping the fragment unless requested.
/// True for the schemes the Spider never requests, whatever `crawlInvalidLinks` says.
///
/// "A link with a known non-HTTP scheme such as tel: is dropped either way." A scheme that is
/// simply misspelt - `hppt://example.com` - is not one of these, which is why the two cases have
/// to be told apart.
pub fn has_non_crawlable_scheme(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    [
        "javascript:",
        "mailto:",
        "tel:",
        "data:",
        "sms:",
        "callto:",
        "skype:",
        "whatsapp:",
        "file:",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
}

pub fn resolve(base: &Url, href: &str, keep_fragment: bool) -> Option<Url> {
    let href = href.trim();
    if href.is_empty() {
        return None;
    }
    if has_non_crawlable_scheme(href) {
        return None;
    }
    let joined = match base.join(href) {
        Ok(u) => u,
        Err(_) => return None,
    };
    if joined.scheme() != "http" && joined.scheme() != "https" {
        return None;
    }
    let mut u = joined;
    if !keep_fragment {
        u.set_fragment(None);
    }
    Some(u)
}

/// A normalised absolute URL string (lowercased host, no default port, no fragment).
pub fn normalize(url: &Url) -> String {
    let mut u = url.clone();
    if !u.has_host() {
        return u.to_string();
    }
    u.set_fragment(None);
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    let default_port = (u.scheme() == "http" && u.port() == Some(80))
        || (u.scheme() == "https" && u.port() == Some(443));
    if default_port {
        let _ = u.set_port(None);
    }
    let host_part = if let Some(port) = u.port() {
        format!("{host}:{port}")
    } else {
        host
    };
    let path = if u.path().is_empty() { "/" } else { u.path() };
    match u.query() {
        Some(q) => format!("{}://{}{}?{}", u.scheme(), host_part, path, q),
        None => format!("{}://{}{}", u.scheme(), host_part, path),
    }
}

pub fn encode_path(u: &Url) -> String {
    let encoded = percent_encode(u.path().as_bytes(), PATH_SAFE);
    encoded.to_string()
}

pub fn encode_full(url: &str) -> String {
    percent_encode(url.as_bytes(), FRAGMENT).to_string()
}

pub fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
        .unwrap_or_default()
}

pub fn path_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .map(|u| u.path().to_string())
        .unwrap_or_default()
}

/// Folder depth as the Spider calculates it: `/a/b/` and `/a/b/page.html` are 2.
pub fn folder_depth(url: &str) -> i32 {
    let path = path_of(url);
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return 0;
    }
    let segments: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    let mut depth = segments.len() as i32;
    if path.ends_with('/') || segments.last().map(|s| !s.contains('.')).unwrap_or(false) {
        depth -= 1;
    }
    depth.max(0)
}

pub fn query_count(url: &str) -> u32 {
    Url::parse(url)
        .ok()
        .and_then(|u| {
            u.query()
                .map(|q| q.split('&').filter(|p| !p.is_empty()).count() as u32)
        })
        .unwrap_or(0)
}

pub fn is_start_folder(url: &str, start: &str) -> bool {
    let sp = path_of(start);
    let up = path_of(url);
    let start_dir = match sp.rfind('/') {
        Some(i) => sp[..=i].to_string(),
        None => "/".into(),
    };
    up.starts_with(&start_dir)
}

/// Non-descriptive / tracking query parameters that create duplicate URLs.
pub const GA_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "gclid",
    "gclsrc",
    "dclid",
    "fbclid",
    "msclkid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "_ga",
    "_gl",
    "yclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
];

pub const SEARCH_PARAMS: &[&str] = &[
    "q",
    "s",
    "search",
    "query",
    "keyword",
    "keywords",
    "searchterm",
    "search_term",
    "searchquery",
    "term",
    "p",
    "cat",
    "category",
];

/// URL-level issue flags. Keys are `SeoElementFilterKey` names from the Spider.
pub fn url_issues(url: &str) -> BTreeMap<String, bool> {
    let mut m = BTreeMap::new();
    let path = path_of(url);
    let raw_path = Url::parse(url)
        .map(|u| u.path().to_string())
        .unwrap_or(path.clone());
    let q = Url::parse(url).ok();
    m.insert("URL_UNDERSCORES".into(), raw_path.contains('_'));
    m.insert(
        "URL_UPPERCASE".into(),
        raw_path.chars().any(|c| c.is_ascii_uppercase()),
    );
    m.insert(
        "URL_MULTIPLE_SLASHES".into(),
        raw_path.contains("//") && raw_path.len() > 1,
    );
    m.insert("URL_REPETITIVE_PATH".into(), is_repetitive_path(&raw_path));
    m.insert(
        "URL_CONTAINS_SPACE".into(),
        url.contains(' ') || url.contains("%20"),
    );
    // The crawler stores a percent-encoded URL, so `is_ascii()` would always be true.
    // Decode the path first: only characters that had to be encoded count as non-ASCII.
    let decoded = percent_decode_str(raw_path.as_str())
        .decode_utf8_lossy()
        .to_string();
    m.insert(
        "URL_NON_ASCII".into(),
        !decoded.is_ascii() || raw_path.contains('%'),
    );
    m.insert("URL_PARAMETERS".into(), query_count(url) > 0);
    m.insert(
        "URL_GA_TRACKING_PARAMS".into(),
        q.as_ref()
            .and_then(|u| u.query())
            .map(|query| {
                query
                    .split('&')
                    .any(|p| GA_PARAMS.contains(&p.split('=').next().unwrap_or("")))
            })
            .unwrap_or(false),
    );
    m.insert(
        "URL_INTERNAL_SEARCH".into(),
        q.as_ref()
            .and_then(|u| u.query())
            .map(|query| {
                query
                    .split('&')
                    .any(|p| SEARCH_PARAMS.contains(&p.split('=').next().unwrap_or("")))
            })
            .unwrap_or(false),
    );
    m
}

fn is_repetitive_path(path: &str) -> bool {
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() < 3 {
        return false;
    }
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    for s in &segs {
        *seen.entry(s).or_insert(0) += 1;
    }
    seen.values().any(|c| *c >= 3)
}

pub fn is_pretty(url: &str) -> bool {
    let path = path_of(url);
    query_count(url) == 0
        && !path.contains("index.")
        && !path.contains(".php")
        && !path.contains(".asp")
}

/// Rough dry-run of the Spider's pixel width estimate for a string, based on the
/// average glyph width of the fonts search results use (~7.2px at 20px for titles).
pub fn estimate_pixels(text: &str, per_char: f32) -> u32 {
    let mut width = 0.0;
    for c in text.chars() {
        width += match c {
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => per_char * 0.42,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' => per_char * 0.62,
            'm' | 'w' | 'M' | 'W' | '@' => per_char * 1.42,
            c if c.is_uppercase() => per_char * 1.12,
            c if c.is_ascii_digit() => per_char * 0.92,
            ' ' => per_char * 0.5,
            _ => per_char,
        };
    }
    width.round() as u32
}

/// Title width, measured with the font the original ships.
pub fn title_pixel_width(title: &str) -> u32 {
    crate::fontmetrics::title_pixel_width(title)
}

/// Meta-description width, measured with the font the original ships.
pub fn description_pixel_width(desc: &str) -> u32 {
    crate::fontmetrics::description_pixel_width(desc)
}

pub fn truncate(s: &str, n: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= n {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

pub fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}
