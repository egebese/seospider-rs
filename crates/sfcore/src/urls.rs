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

/// Apply `SpiderURLReWritingConfig` steps in the exact order documented by the distribution:
/// 1. `convertToHttps`
/// 2. `wwwMode`
/// 3. `trailingSlashMode`
/// 4. `convertToLowercase`
/// 5. `percentEncodingMode`
/// 6. parameter removal (`removeAllParameters` / `removeParameters`)
/// 7. `regexRules`
pub fn rewrite(raw: &str, cfg: &crate::config::UrlRewritingConfig) -> String {
    use crate::config::{AddRemoveMode, PercentEncodingMode};
    if !cfg.is_active() {
        return raw.to_string();
    }
    let mut current = raw.to_string();

    if cfg.convert_to_https
        || cfg.www_mode != AddRemoveMode::AsLinked
        || cfg.trailing_slash_mode != AddRemoveMode::AsLinked
    {
        if let Ok(mut u) = Url::parse(&current) {
            // 1. convertToHttps
            if cfg.convert_to_https && u.scheme() == "http" {
                let _ = u.set_scheme("https");
            }

            // 2. wwwMode
            if let Some(host) = u.host_str().map(str::to_string) {
                match cfg.www_mode {
                    AddRemoveMode::AsLinked => {}
                    AddRemoveMode::Add => {
                        let lower = host.to_ascii_lowercase();
                        if !lower.starts_with("www.")
                            && !lower.contains(':')
                            && lower.parse::<std::net::IpAddr>().is_err()
                            && crate::config::base_domain(&lower).as_deref() == Some(lower.as_str())
                        {
                            let _ = u.set_host(Some(&format!("www.{host}")));
                        }
                    }
                    AddRemoveMode::Remove => {
                        if host.len() > 4 && host[..4].eq_ignore_ascii_case("www.") {
                            let _ = u.set_host(Some(&host[4..]));
                        }
                    }
                }
            }

            // 3. trailingSlashMode
            let path = u.path().to_string();
            match cfg.trailing_slash_mode {
                AddRemoveMode::AsLinked => {}
                AddRemoveMode::Add => {
                    if !path.ends_with('/') {
                        let last = path.rsplit('/').next().unwrap_or("");
                        if !last.contains('.') {
                            u.set_path(&format!("{path}/"));
                        }
                    }
                }
                AddRemoveMode::Remove => {
                    if path.len() > 1 && path.ends_with('/') {
                        u.set_path(&path[..path.len() - 1]);
                    }
                }
            }

            current = u.to_string();
        }
    }

    // 4. convertToLowercase
    if cfg.convert_to_lowercase {
        current = current.to_lowercase();
    }

    // 5. percentEncodingMode
    if cfg.percent_encoding_mode == PercentEncodingMode::Upper && current.contains('%') {
        current = uppercase_percent_escapes(&current);
    }

    // 6. parameter removal (from query and `;name=value` path segments)
    if cfg.remove_all_parameters || !cfg.remove_parameters.is_empty() {
        if let Ok(mut u) = Url::parse(&current) {
            // Strip `;name=value` path parameters
            let old_path = u.path().to_string();
            if old_path.contains(';') {
                let new_path: String = old_path
                    .split('/')
                    .map(|seg| {
                        if !seg.contains(';') {
                            return seg.to_string();
                        }
                        let mut parts = seg.split(';');
                        let base = parts.next().unwrap_or("");
                        if cfg.remove_all_parameters {
                            return base.to_string();
                        }
                        let kept: Vec<&str> = parts
                            .filter(|p| {
                                let key = p.split('=').next().unwrap_or("");
                                !cfg.remove_parameters.iter().any(|r| r == key)
                            })
                            .collect();
                        if kept.is_empty() {
                            base.to_string()
                        } else {
                            format!("{base};{}", kept.join(";"))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                u.set_path(&new_path);
            }

            if cfg.remove_all_parameters {
                u.set_query(None);
            } else if let Some(q) = u.query().map(str::to_string) {
                let kept: Vec<&str> = q
                    .split('&')
                    .filter(|pair| !pair.is_empty())
                    .filter(|pair| {
                        let key = pair.split('=').next().unwrap_or("");
                        !cfg.remove_parameters.iter().any(|r| r == key)
                    })
                    .collect();
                if kept.is_empty() {
                    u.set_query(None);
                } else {
                    u.set_query(Some(&kept.join("&")));
                }
            }
            current = u.to_string();
            if cfg.percent_encoding_mode == PercentEncodingMode::Upper && current.contains('%') {
                current = uppercase_percent_escapes(&current);
            }
        }
    }

    // 7. regexRules (in list order, each on the previous one's output)
    for rule in &cfg.regex_rules {
        if rule.regex.is_empty() {
            continue;
        }
        if let Ok(re) = regex::Regex::new(&rule.regex) {
            current = re.replace_all(&current, rule.replace.as_str()).into_owned();
        }
    }

    current
}

fn uppercase_percent_escapes(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push('%');
            out.push((bytes[i + 1] as char).to_ascii_uppercase());
            out.push((bytes[i + 2] as char).to_ascii_uppercase());
            i += 3;
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}
