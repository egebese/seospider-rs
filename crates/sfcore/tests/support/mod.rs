//! Assertion helpers that make "behaviourally proven" a mechanical fact.
//!
//! `fires` is the only way a filter enters the proven set: it asserts that the named issue
//! is present on the named page, and it takes the key as a literal so the coverage gate can
//! count call sites instead of searching for quoted strings. A key mentioned in a comment, a
//! negative assertion, or one branch of an `||` therefore cannot be counted.
//!
//! `silent` is the negative counterpart: it asserts the issue is *absent* and never counts.

#![allow(dead_code)]

use sfcore::model::Crawl;

/// Assert `key` fires on `url`. This is the only thing that registers a proven filter.
#[track_caller]
pub fn fires(crawl: &Crawl, url: &str, key: &'static str) {
    let found = crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == key))
        .unwrap_or(false);
    assert!(
        found,
        "{key} did not fire on {url}; issues were {:?}",
        crawl.by_url(url).map(|p| p.issues.clone())
    );
}

/// Assert `key` does **not** fire on `url`. Negative evidence; never counted as proof.
#[track_caller]
pub fn silent(crawl: &Crawl, url: &str, key: &'static str) {
    let hit = crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == key))
        .unwrap_or(false);
    assert!(!hit, "{key} fired on {url}, but it must not");
}

/// `proves!(crawl, base; "/a" => "KEY_A", "/b" => "KEY_B")` expands to one `fires` call per
/// pair, so every key stays a literal at an assertion site.
#[macro_export]
macro_rules! proves {
    ($crawl:expr, $base:expr; $($path:literal => $key:literal),+ $(,)?) => {
        $( $crate::support::fires(&$crawl, &format!("{}{}", $base, $path), $key); )+
    };
}

/// Temporary helper: assert *something* fired and print the list, used to recover keys when
/// a call site is missing its literal during refactors.
#[track_caller]
pub fn fires_any(crawl: &Crawl, url: &str) {
    let issues = crawl
        .by_url(url)
        .map(|p| p.issues.clone())
        .unwrap_or_default();
    panic!("HARVEST {url} => {issues:?}");
}

/// True when `key` is present on `url`. For assertions that need to explain more than a bool.
pub fn fires_ok(crawl: &Crawl, url: &str, key: &str) -> bool {
    crawl
        .by_url(url)
        .map(|p| p.issues.iter().any(|i| i == key))
        .unwrap_or(false)
}

/// Assert a filter is present in `issue_counts`, the per-crawl map that also carries the
/// sitemap-level findings (where the "URL" is the sitemap itself).
#[track_caller]
pub fn counts(crawl: &Crawl, key: &'static str) {
    let counts = crawl.issue_counts();
    assert!(
        counts.contains_key(key),
        "{key} was not counted; keys: {:?}",
        counts.keys().take(20).collect::<Vec<_>>()
    );
}
