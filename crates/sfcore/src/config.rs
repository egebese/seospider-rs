//! Crawl configuration.
//!
//! Field names mirror the SEO Spider JSON configuration (`camelCase`), so a partial
//! configuration produced by `sf_set_config_spider` (MCP) or a `--config` file keeps
//! its meaning. Unknown keys are ignored, missing keys take the documented default.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const VERSION: &str = "25.2.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CrawlerMode {
    #[default]
    Standard,
    Render,
    Ajax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RobotsTxtMode {
    #[default]
    Respect,
    Ignore,
    IgnoreAndReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RenderWaitMode {
    #[default]
    PageLoad,
    FixedTimeout,
    NetworkIdle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CookieStorage {
    None,
    Session,
    #[default]
    Persistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpellingGrammarMode {
    #[default]
    Disabled,
    Auto,
    Manual,
}

/// `IgnoreWordsConfig`: words and phrases the spell check accepts, one per line,
/// keyed by the language code a page is checked in (`languageModeData`).
/// Case-sensitive, except that a lowercase word also accepts its capitalised form.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgnoreWordsConfig {
    #[serde(rename = "ignoreWords")]
    pub ignore_words: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for IgnoreWordsConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        match value {
            serde_json::Value::Object(obj) => {
                // Distribution shape: `{"ignoreWords": {"en-US": "foo\nbar"}}` (or `"ignore_words"`).
                let inner = obj
                    .get("ignoreWords")
                    .or_else(|| obj.get("ignore_words"))
                    .and_then(|v| v.as_object());
                let source = inner.unwrap_or(&obj);
                for (lang, val) in source {
                    if let Some(s) = val.as_str() {
                        map.insert(lang.clone(), s.to_string());
                    } else if let Some(arr) = val.as_array() {
                        let joined = arr
                            .iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        map.insert(lang.clone(), joined);
                    }
                }
            }
            serde_json::Value::Array(arr) => {
                let joined = arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                if !joined.is_empty() {
                    map.insert("*".into(), joined);
                }
            }
            serde_json::Value::String(s) if !s.is_empty() => {
                map.insert("*".into(), s);
            }
            _ => {}
        }
        Ok(Self { ignore_words: map })
    }
}

impl IgnoreWordsConfig {
    /// True if `word` is accepted for `language`.
    ///
    /// Matches `IgnoreWordsConfig.java`: case-sensitive, except that an all-lowercase
    /// entry also accepts its capitalised form (first character uppercased).
    pub fn ignores(&self, language: &str, word: &str) -> bool {
        if self.ignore_words.is_empty() || word.is_empty() {
            return false;
        }
        let lang_lower = language.to_ascii_lowercase().replace('_', "-");
        let base_lang = lang_lower.split('-').next().unwrap_or(&lang_lower);
        for (key, lines) in &self.ignore_words {
            let key_norm = key.to_ascii_lowercase().replace('_', "-");
            let applies = key == "*" || key_norm == lang_lower || key_norm == base_lang;
            if !applies {
                continue;
            }
            for entry in lines.lines().map(str::trim).filter(|l| !l.is_empty()) {
                if word == entry {
                    return true;
                }
                if entry.chars().all(|c| !c.is_uppercase()) && is_capitalised_form(word, entry) {
                    return true;
                }
            }
        }
        false
    }
}

fn is_capitalised_form(word: &str, lower_entry: &str) -> bool {
    let mut w_chars = word.chars();
    let mut e_chars = lower_entry.chars();
    let (Some(wf), Some(ef)) = (w_chars.next(), e_chars.next()) else {
        return false;
    };
    let expected_first: String = ef.to_uppercase().collect();
    if wf.to_string() != expected_first {
        return false;
    }
    w_chars.as_str() == e_chars.as_str()
}

/// `LanguageModeData`: `AUTO` uses each page's `<html lang>` (falling back to `languageCode`);
/// `MANUAL` checks every page in `languageCode`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LanguageModeData {
    pub language_mode: SpellingGrammarMode,
    pub language_code: String,
}

impl Default for LanguageModeData {
    fn default() -> Self {
        Self {
            language_mode: SpellingGrammarMode::Auto,
            language_code: "en-US".into(),
        }
    }
}

/// `LanguageToolConfig`: spelling and grammar settings (`languageToolConfig`).
/// Both `spellCheckEnabled` and `grammarCheckEnabled` are off by default.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LanguageToolConfig {
    pub spell_check_enabled: bool,
    pub grammar_check_enabled: bool,
    pub ignore_words: IgnoreWordsConfig,
    pub disabled_grammar_rules: BTreeMap<String, Vec<String>>,
    pub language_mode_data: LanguageModeData,
    /// Optional runtime override for the LanguageTool HTTP server base URL
    /// (equivalent to `SF_LANGUAGETOOL_URL`). Not part of Screaming Frog's
    /// serialized `.seospiderconfig` schema.
    #[serde(skip)]
    pub server_url: Option<String>,
}

impl Default for LanguageToolConfig {
    fn default() -> Self {
        let mut disabled = BTreeMap::new();
        disabled.insert(
            "en-GB".into(),
            vec![
                "OXFORD_SPELLING_GRAM".into(),
                "OXFORD_SPELLING_Z_NOT_S".into(),
            ],
        );
        Self {
            spell_check_enabled: false,
            grammar_check_enabled: false,
            ignore_words: IgnoreWordsConfig::default(),
            disabled_grammar_rules: disabled,
            language_mode_data: LanguageModeData::default(),
            server_url: None,
        }
    }
}

impl LanguageToolConfig {
    /// True if `rule_id` is disabled for `language` (checks exact language, base language, and `*`).
    pub fn is_rule_disabled(&self, language: &str, rule_id: &str) -> bool {
        let lang_lower = language.to_ascii_lowercase().replace('_', "-");
        let base_lang = lang_lower.split('-').next().unwrap_or(&lang_lower);
        for (key, rules) in &self.disabled_grammar_rules {
            let key_norm = key.to_ascii_lowercase().replace('_', "-");
            if (key == "*" || key_norm == lang_lower || key_norm == base_lang)
                && rules.iter().any(|r| r.eq_ignore_ascii_case(rule_id))
            {
                return true;
            }
        }
        false
    }

    /// All disabled rule IDs applicable to `language`.
    pub fn disabled_rules_for(&self, language: &str) -> Vec<String> {
        let lang_lower = language.to_ascii_lowercase().replace('_', "-");
        let base_lang = lang_lower.split('-').next().unwrap_or(&lang_lower);
        let mut out = Vec::new();
        for (key, rules) in &self.disabled_grammar_rules {
            let key_norm = key.to_ascii_lowercase().replace('_', "-");
            if key == "*" || key_norm == lang_lower || key_norm == base_lang {
                for r in rules {
                    if !out.contains(r) {
                        out.push(r.clone());
                    }
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StorageMode {
    #[default]
    Memory,
    Database,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExtractionType {
    /// The distribution calls a CSS selector `CSSPATH`; `css` was an invented spelling, so a
    /// configuration file written for the original failed to parse as one.
    #[default]
    #[serde(rename = "CSSPATH", alias = "css", alias = "CSS")]
    CssPath,
    #[serde(rename = "XPATH")]
    Xpath,
    #[serde(rename = "REGEX")]
    Regex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExtractorSource {
    #[default]
    Html,
    Rendered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomExtraction {
    pub name: String,
    pub extraction_type: ExtractionType,
    pub expression: String,
    pub extractor: ExtractorSource,
    pub extract_text: bool,
}

impl Default for CustomExtraction {
    fn default() -> Self {
        Self {
            name: String::new(),
            extraction_type: ExtractionType::CssPath,
            expression: String::new(),
            extractor: ExtractorSource::Html,
            extract_text: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct CustomSearch {
    pub name: String,
    /// The pattern. The distribution calls it `query`; `term` is the older spelling here.
    #[serde(alias = "term")]
    pub query: String,
    /// `mode` in the distribution: `REGEX` or `TEXT`.
    #[serde(alias = "isRegex")]
    pub mode: SearchMode,
    /// What the query is matched against: the page source (`HTML`, the default), the visible
    /// text (`PAGE_TEXT`), or one of the narrower scopes.
    #[serde(default)]
    pub scope: SearchScope,
    /// `caseSensitiveTextSearch` in the distribution: only the TEXT mode uses it.
    #[serde(alias = "caseSensitiveTextSearch", default)]
    pub case_sensitive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SearchScope {
    #[default]
    #[serde(rename = "HTML")]
    Html,
    #[serde(rename = "PAGE_TEXT")]
    PageText,
    #[serde(rename = "PAGE_TEXT_NO_ANCHORS")]
    PageTextNoAnchors,
    #[serde(rename = "HTML_HEAD")]
    HtmlHead,
    #[serde(rename = "HTML_BODY")]
    HtmlBody,
    #[serde(rename = "XPATH")]
    XPath,
    #[serde(rename = "CONTENT_AREA")]
    ContentArea,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SearchMode {
    #[default]
    #[serde(rename = "TEXT")]
    Text,
    #[serde(rename = "REGEX")]
    Regex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomJavascript {
    /// The column name. The distribution derives it from the snippet itself, so it may be empty.
    #[serde(default)]
    pub name: String,
    /// `javascript` in the distribution: the body of a plain function run in the page.
    #[serde(alias = "code")]
    pub javascript: String,
    /// `EXTRACTION` gives the page a value in a column; `ACTION` only acts on the page.
    #[serde(rename = "type", default)]
    pub kind: SnippetType,
    /// `actionTimeoutSecs`: seconds an `ACTION` snippet waits after starting.
    #[serde(default, rename = "actionTimeoutSecs")]
    pub action_timeout_secs: Option<u32>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SnippetType {
    #[default]
    #[serde(rename = "EXTRACTION")]
    Extraction,
    #[serde(rename = "ACTION")]
    Action,
}

impl Default for CustomJavascript {
    fn default() -> Self {
        Self {
            name: String::new(),
            javascript: String::new(),
            kind: SnippetType::Extraction,
            action_timeout_secs: None,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct HttpAuth {
    pub host: String,
    pub username: String,
    pub password: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderWindow {
    pub width: u32,
    pub height: u32,
    #[serde(rename = "isMobile")]
    pub mobile: bool,
    #[serde(rename = "touchEnabled")]
    pub touch: bool,
    #[serde(rename = "deviceScaleFactor")]
    pub scaling_factor: f32,
    pub resize_to_content: bool,
    pub rotate: bool,
}

impl Default for RenderWindow {
    fn default() -> Self {
        // `SpiderCrawlConfig` defaults `mRenderWindowConfig` to `RenderWindowSize.GOOGLEBOT_MOBILE`
        // (411x731, scale 1.0, mobile + touch, resizeToContent = true).
        Self {
            width: 411,
            height: 731,
            mobile: true,
            touch: true,
            scaling_factor: 1.0,
            resize_to_content: true,
            rotate: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PageSpeedConfig {
    pub enabled: bool,
    pub api_key: String,
    pub strategy: String,
    pub categories: Vec<String>,
    pub max_urls: u32,
}

impl Default for PageSpeedConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key: String::new(),
            strategy: "mobile".into(),
            categories: vec!["performance".into()],
            max_urls: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub prompt_target: String,
    pub prompt: String,
    pub max_tokens: u32,
    pub temperature: f32,
    pub embedding_model: String,
    pub embeddings_enabled: bool,
    pub semantic_similarity_threshold: f32,
    pub low_relevance_threshold: f32,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "openai".into(),
            model: String::new(),
            api_key: String::new(),
            base_url: String::new(),
            prompt_target: "TEXT".into(),
            prompt: String::new(),
            max_tokens: 1000,
            temperature: 0.0,
            embedding_model: String::new(),
            embeddings_enabled: false,
            semantic_similarity_threshold: 0.85,
            low_relevance_threshold: 0.25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct ApiCredentials {
    pub enabled: bool,
    pub token: String,
    pub secret: String,
    pub account: String,
    pub property: String,
    pub website: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AddRemoveMode {
    #[default]
    AsLinked,
    Add,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PercentEncodingMode {
    #[default]
    Upper,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UrlRegexRule {
    pub regex: String,
    pub replace: String,
}

/// URL rewriting (`SpiderURLReWritingConfig`): rewrites discovered URLs (links, redirects,
/// sitemap entries) and list-mode URLs before they are requested.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct UrlRewritingConfig {
    pub convert_to_https: bool,
    pub www_mode: AddRemoveMode,
    pub trailing_slash_mode: AddRemoveMode,
    pub convert_to_lowercase: bool,
    pub percent_encoding_mode: PercentEncodingMode,
    pub remove_parameters: Vec<String>,
    pub remove_all_parameters: bool,
    pub regex_rules: Vec<UrlRegexRule>,
}

impl Default for UrlRewritingConfig {
    fn default() -> Self {
        Self {
            convert_to_https: false,
            www_mode: AddRemoveMode::AsLinked,
            trailing_slash_mode: AddRemoveMode::AsLinked,
            convert_to_lowercase: false,
            percent_encoding_mode: PercentEncodingMode::Upper,
            remove_parameters: Vec::new(),
            remove_all_parameters: false,
            regex_rules: Vec::new(),
        }
    }
}

impl UrlRewritingConfig {
    /// True when any active rewriting step could change a URL.
    pub fn is_active(&self) -> bool {
        self.convert_to_https
            || self.www_mode != AddRemoveMode::AsLinked
            || self.trailing_slash_mode != AddRemoveMode::AsLinked
            || self.convert_to_lowercase
            || self.remove_all_parameters
            || !self.remove_parameters.is_empty()
            || !self.regex_rules.is_empty()
            || self.percent_encoding_mode != PercentEncodingMode::None
    }
}

/// Per-issue overrides (`IssueOverride`): hides disabled issues from the Issues overview,
/// summary and reports, or replaces their built-in type/priority, without changing what is
/// crawled or which URLs appear under a tab filter.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct IssueOverride {
    pub disabled: bool,
    #[serde(rename = "typeOverride", alias = "type")]
    pub type_override: Option<String>,
    #[serde(rename = "priorityOverride", alias = "priority")]
    pub priority_override: Option<String>,
}

/// The crawl configuration. One flat object; `category_names` groups it the way the
/// UI does for `sf_list_config_categories` / `sf_get_config_sub_schema`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpiderConfig {
    // ---------- start / mode ----------
    pub start_urls: Vec<String>,
    pub list_mode_file: String,
    pub list_mode_urls: Vec<String>,
    pub sitemap_urls: Vec<String>,
    pub crawler_mode: CrawlerMode,

    // ---------- which links are requested (crawl) and kept (store) ----------
    pub crawl_images: bool,
    pub store_images: bool,
    pub crawl_media: bool,
    pub store_media: bool,
    #[serde(rename = "crawlCSS")]
    pub crawl_css: bool,
    #[serde(rename = "storeCSS")]
    pub store_css: bool,
    #[serde(rename = "crawlJavaScript")]
    pub crawl_javascript: bool,
    #[serde(rename = "storeJavaScript")]
    pub store_javascript: bool,
    #[serde(rename = "crawlSWF")]
    pub crawl_swf: bool,
    #[serde(rename = "storeSWF")]
    pub store_swf: bool,
    pub crawl_internal_links: bool,
    pub store_internal_links: bool,
    pub crawl_external_links: bool,
    pub store_external_links: bool,
    pub follow_internal_no_follow: bool,
    pub follow_external_no_follow: bool,
    pub crawl_canonicals: bool,
    pub store_canonicals: bool,
    pub crawl_hreflang: bool,
    pub store_hreflang: bool,
    #[serde(rename = "crawlAmpHtmlLinks", alias = "crawlAmp")]
    pub crawl_amp: bool,
    #[serde(rename = "storeAmpHtmlLinks", alias = "storeAmp")]
    pub store_amp: bool,
    pub crawl_rel_next_prev: bool,
    pub store_rel_next_prev: bool,
    pub crawl_iframes: bool,
    pub store_iframes: bool,
    pub crawl_meta_refresh: bool,
    pub store_meta_refresh: bool,
    /// `crawlMobileAltLinks`: `<link rel="alternate">` whose media query targets screen at
    /// 640px or less - the annotation for a separate mobile URL.
    #[serde(rename = "crawlMobileAltLinks")]
    pub crawl_mobile_alternate: bool,
    /// `storeMobileAltLinks`: "The Mobile Alternate Link filter needs it."
    #[serde(rename = "storeMobileAltLinks")]
    pub store_mobile_alternate: bool,
    pub crawl_sitemaps: bool,
    pub auto_discover_sitemaps: bool,
    pub crawl_specified_sitemaps: bool,
    /// `crawlInvalidLinks`: "Crawls links that are not valid URLs, such as
    /// hppt://example.com, as written, rather than dropping them."
    #[serde(rename = "crawlInvalidLinks")]
    pub crawl_invalid_links: bool,
    pub crawl_fragment_identifiers: bool,
    /// `extractImgSrcSet`: "Reads every srcset candidate on <img> and
    /// <picture><source> as an image link. When false, only crawlerMode RENDER
    /// reads any, and only those Chrome loads."
    #[serde(rename = "extractImgSrcSet")]
    pub extract_img_srcset: bool,
    /// `storeUncrawlableLinks`: "Stores URLs found where search engines do not
    /// follow links: href on elements other than a, area, link and base, onclick
    /// navigation, Angular routerLink, and URLs inside javascript: hrefs. The
    /// Links filter Pages With Uncrawlable Internal Outlinks needs it."
    #[serde(rename = "storeUncrawlableLinks")]
    pub store_uncrawlable_links: bool,

    // ---------- scope ----------
    pub crawl_outside_start_folder: bool,
    pub check_links_outside_folder: bool,
    #[serde(
        rename = "searchAllSubdomains",
        alias = "crawlAllSubdomains",
        alias = "crawlSubdomains"
    )]
    pub crawl_all_subdomains: bool,

    // ---------- limits ----------
    pub limit_search_depth: bool,
    pub search_depth_limit: u32,
    pub limit_max_folder_depth: bool,
    pub max_folder_depth: u32,
    pub limit_max_num_query_strings: bool,
    pub max_num_query_strings: u32,
    pub limit_crawl_total: bool,
    pub crawl_total_limit: u32,
    pub limit_crawl_per_depth: bool,
    #[serde(rename = "perDepthCrawlLimit", alias = "crawlPerDepthLimit")]
    pub crawl_per_depth_limit: u32,
    pub limit_per_subdomain: bool,
    pub per_subdomain_limit: u32,
    #[serde(rename = "maxURLLength", alias = "maxUrlLength")]
    pub max_url_length: u32,
    #[serde(rename = "maxPageSizeBytes")]
    pub max_page_size_bytes: u64,
    #[serde(rename = "maxRedirects", alias = "maxRedirectsToFollow")]
    pub max_redirects_to_follow: u32,
    #[serde(rename = "maxLinks", alias = "maxLinksPerUrl")]
    pub max_links_per_url: u32,

    // ---------- performance ----------
    #[serde(rename = "maxThreads", alias = "threads")]
    pub threads: u32,
    pub response_timeout_in_seconds: u32,
    pub connection_failure_retries: u32,
    #[serde(rename = "max5xxRetries", alias = "fiveXxResponseRetries")]
    pub five_xx_response_retries: u32,
    /// `urlRequestsPerSecond` in the distribution, which is a decimal: 2.5 per second is a
    /// rate, and rounding it to 2 would change the throttle a profile asked for.
    #[serde(rename = "urlRequestsPerSecond", alias = "urlsPerSecond")]
    pub urls_per_second: f64,
    pub auto_throttle_enabled: bool,
    pub rate_limit_retries: u32,

    // ---------- robots / respect ----------
    pub robots_txt_mode: RobotsTxtMode,
    pub respect_noindex: bool,
    #[serde(rename = "respectCanonical", alias = "respectCanonicals")]
    pub respect_canonicals: bool,
    pub respect_rel_next_prev: bool,
    #[serde(rename = "respectHsts", alias = "respectHstsPolicy")]
    pub respect_hsts_policy: bool,
    #[serde(
        rename = "respectSelfRefMetaRefresh",
        alias = "respectSelfReferencingMetaRefresh"
    )]
    pub respect_self_referencing_meta_refresh: bool,
    pub ignore_non_indexable_urls_for_issues: bool,
    pub ignore_paginated_urls_for_duplicate_filters: bool,
    pub show_internal_blocked_by_robots: bool,
    pub show_external_blocked_by_robots: bool,
    pub assume_html: bool,

    // ---------- extraction ----------
    #[serde(rename = "extractPageTitles", alias = "extractPageTitle")]
    pub extract_page_title: bool,
    pub extract_meta_description: bool,
    pub extract_h1: bool,
    pub extract_h2: bool,
    pub extract_meta_keywords: bool,
    pub extract_meta_robots: bool,
    #[serde(rename = "extractXRobots", alias = "extractXRobotsTag")]
    pub extract_x_robots_tag: bool,
    pub extract_social_meta_tags: bool,
    pub extract_http_header: bool,
    pub extract_cookies: bool,
    pub extract_forms: bool,
    #[serde(rename = "calculateReadability", alias = "extractReadability")]
    pub extract_readability: bool,
    pub extract_word_count: bool,
    pub extract_text_to_code_ratio: bool,
    pub extract_hash_value: bool,
    pub extract_page_size: bool,
    pub extract_response_time: bool,
    pub extract_last_modified: bool,
    pub extract_json_ld: bool,
    pub extract_microdata: bool,
    pub extract_rdfa: bool,
    #[serde(rename = "inspectAccessibility", alias = "extractAccessibility")]
    pub extract_accessibility: bool,
    /// `extractPDFInfo` - a PDF's page count, subject, author and created/modified dates.
    /// The distribution spells the acronym in capitals, which is why a snake_case search for
    /// "pdf" missed these four and they looked invented.
    #[serde(rename = "extractPDFInfo")]
    pub extract_pdf_info: bool,
    /// `extractPDFLinks` - the outbound links inside a PDF.
    #[serde(rename = "extractPDFLinks")]
    pub extract_pdf_links: bool,
    /// `extractPDFLinkText` - the text of each PDF link; needs `extractPDFLinks`.
    #[serde(rename = "extractPDFLinkText")]
    pub extract_pdf_link_text: bool,
    #[serde(rename = "storeOriginalHtml", alias = "storeHtml")]
    pub store_html: bool,
    pub store_rendered_html: bool,
    /// `storePDF` - keep the PDF body.
    #[serde(rename = "storePDF")]
    pub store_pdf: bool,

    // ---------- rendering ----------
    pub render_wait_mode: RenderWaitMode,
    pub ajax_timeout_millis: u64,
    pub render_window: RenderWindow,
    /// `allowRenderScreenShots`: a screenshot of each rendered page, for the Rendered Page tab
    /// and `sf_get_url_screenshot`.
    #[serde(rename = "allowRenderScreenShots")]
    pub enable_screenshots: bool,
    /// `storeChromeConsoleLog`: Chrome's console messages and JavaScript errors per page.
    #[serde(rename = "storeChromeConsoleLog")]
    pub enable_console_log: bool,
    /// `flattenShadowDomHtml`: shadow DOM content joins the rendered HTML.
    #[serde(rename = "flattenShadowDomHtml")]
    pub flatten_shadow_dom_html: bool,
    /// `flattenIframeHtml`: inlines each iframe's document. The distribution applies it only
    /// while `flattenShadowDomHtml` is on, and so does this port.
    #[serde(rename = "flattenIframeHtml")]
    pub flatten_iframes: bool,

    // ---------- content ----------
    #[serde(rename = "nearDuplicateChecking", alias = "enableNearDuplicates")]
    pub enable_near_duplicates: bool,
    pub near_duplicate_threshold: u32,
    #[serde(
        rename = "onlyIndexableForDuplicates",
        alias = "onlyCheckIndexableForDuplicates"
    )]
    pub only_check_indexable_for_duplicates: bool,
    /// `crawlConfig.isGreenWebHost`: whether the host is served by green hosting, which
    /// switches the carbon model's per-byte constant (`HostGreenType.GREEN_TRUE`).
    #[serde(rename = "isGreenWebHost", alias = "greenWebHost")]
    pub green_web_host: bool,
    pub spelling_and_grammar_mode: SpellingGrammarMode,
    pub spelling_and_grammar_language: String,
    #[serde(rename = "languageToolConfig")]
    pub language_tool_config: LanguageToolConfig,

    // ---------- preferences ----------
    // Thresholds the distribution does not expose as settings live in
    // `crate::content::thresholds`, not here.
    #[serde(rename = "uriMaxCharacters", alias = "maxUrlLengthChars")]
    pub max_url_length_chars: u32,
    pub low_content_word_count: u32,
    pub high_crawl_depth: u32,
    pub high_internal_outlinks: u32,
    pub high_external_outlinks: u32,
    pub non_descriptive_anchor_text: Vec<String>,
    pub soft_404_phrases: Vec<String>,
    /// `contentConfig.includeHiddenContent`: whether elements with the HTML `hidden` attribute
    /// count as content.
    pub include_hidden_content: bool,

    // ---------- scope filters ----------
    pub include_urls: Vec<String>,
    pub exclude_urls: Vec<String>,
    #[serde(rename = "urlRewritingConfig", alias = "urlRewriting")]
    pub url_rewriting: UrlRewritingConfig,
    pub custom_extraction: Vec<CustomExtraction>,
    pub custom_search: Vec<CustomSearch>,
    pub custom_javascript: Vec<CustomJavascript>,

    // ---------- requests ----------
    pub user_agent: String,
    pub accept_language: String,
    pub custom_http_headers: Vec<(String, String)>,
    pub http_auth: Vec<HttpAuth>,
    pub cookies: Vec<String>,
    pub cookie_storage: CookieStorage,
    pub proxy: String,

    // ---------- APIs ----------
    pub pagespeed: PageSpeedConfig,
    pub ai: AiConfig,
    pub ahrefs: ApiCredentials,
    pub moz: ApiCredentials,
    pub majestic: ApiCredentials,
    pub google_search_console: ApiCredentials,
    pub google_analytics_4: ApiCredentials,
    pub google_sheets: ApiCredentials,
    pub openai: ApiCredentials,
    pub gemini: ApiCredentials,
    pub anthropic: ApiCredentials,
    pub ollama: ApiCredentials,

    // ---------- analysis ----------
    pub crawl_analysis: bool,
    pub segment: String,
    pub issue_overrides: BTreeMap<String, IssueOverride>,

    // ---------- storage / output ----------
    pub storage_mode: StorageMode,
    pub database_path: String,
    pub output_folder: PathBuf,
    pub export_format: String,
    pub timestamped_output: bool,
    pub overwrite_output: bool,
    pub filename_pattern: String,
    pub task_name: String,
    pub project_name: String,
    pub export_tabs: Vec<String>,
    pub bulk_exports: Vec<String>,
    pub save_reports: Vec<String>,
    pub create_sitemap: bool,
    pub create_images_sitemap: bool,
    pub save_crawl: bool,
}

impl Default for SpiderConfig {
    fn default() -> Self {
        Self {
            start_urls: Vec::new(),
            list_mode_file: String::new(),
            list_mode_urls: Vec::new(),
            sitemap_urls: Vec::new(),
            crawler_mode: CrawlerMode::Standard,

            crawl_images: true,
            store_images: true,
            crawl_media: false,
            store_media: false,
            crawl_css: true,
            store_css: true,
            crawl_javascript: true,
            store_javascript: true,
            crawl_swf: true,
            store_swf: true,
            crawl_internal_links: true,
            store_internal_links: true,
            crawl_external_links: true,
            store_external_links: true,
            follow_internal_no_follow: false,
            follow_external_no_follow: false,
            crawl_canonicals: true,
            store_canonicals: true,
            crawl_hreflang: false,
            store_hreflang: true,
            crawl_amp: false,
            store_amp: false,
            crawl_rel_next_prev: false,
            store_rel_next_prev: true,
            crawl_iframes: true,
            store_iframes: true,
            crawl_meta_refresh: true,
            store_meta_refresh: true,
            crawl_mobile_alternate: false,
            store_mobile_alternate: false,
            crawl_sitemaps: false,
            auto_discover_sitemaps: true,
            crawl_specified_sitemaps: false,
            crawl_invalid_links: false,
            crawl_fragment_identifiers: false,
            extract_img_srcset: false,
            store_uncrawlable_links: false,

            crawl_outside_start_folder: true,
            check_links_outside_folder: true,
            crawl_all_subdomains: false,

            limit_search_depth: false,
            search_depth_limit: 0,
            limit_max_folder_depth: false,
            max_folder_depth: 5,
            limit_max_num_query_strings: false,
            max_num_query_strings: 5,
            limit_crawl_total: true,
            crawl_total_limit: 5_000_000,
            limit_crawl_per_depth: false,
            crawl_per_depth_limit: 1_000,
            limit_per_subdomain: false,
            per_subdomain_limit: 1_000,
            // Constructor defaults in `SpiderCrawlConfig` (25.2.0): `mMaxURLLength = 10000`,
            // `mMaxPageSizeBytes = 50_000_000`, `mMaxRedirects = 10`, `mMaxLinks = 10000`.
            max_url_length: 10_000,
            max_page_size_bytes: 50_000_000,
            max_redirects_to_follow: 10,
            max_links_per_url: 10_000,

            threads: 5,
            response_timeout_in_seconds: 20,
            connection_failure_retries: 2,
            five_xx_response_retries: 0,
            // `SpiderPerformanceConfig` defaults `mLimitPerformance = false` (so unthrottled by
            // default, represented here as `0.0`), `mAutoThrottleEnabled = true`,
            // `mRateLimitRetries = 3`.
            urls_per_second: 0.0,
            auto_throttle_enabled: true,
            rate_limit_retries: 3,

            robots_txt_mode: RobotsTxtMode::Respect,
            respect_noindex: false,
            respect_canonicals: false,
            respect_rel_next_prev: false,
            respect_hsts_policy: false,
            respect_self_referencing_meta_refresh: false,
            ignore_non_indexable_urls_for_issues: true,
            ignore_paginated_urls_for_duplicate_filters: true,
            show_internal_blocked_by_robots: true,
            show_external_blocked_by_robots: true,
            assume_html: false,

            extract_page_title: true,
            extract_meta_description: true,
            extract_h1: true,
            extract_h2: true,
            extract_meta_keywords: true,
            extract_meta_robots: true,
            extract_x_robots_tag: true,
            extract_social_meta_tags: true,
            extract_http_header: false,
            extract_cookies: false,
            extract_forms: true,
            extract_readability: true,
            extract_word_count: true,
            extract_text_to_code_ratio: true,
            extract_hash_value: true,
            extract_page_size: true,
            extract_response_time: true,
            extract_last_modified: true,
            extract_json_ld: false,
            extract_microdata: false,
            extract_rdfa: false,
            extract_accessibility: false,
            extract_pdf_info: false,
            extract_pdf_links: true,
            extract_pdf_link_text: false,
            store_html: false,
            store_rendered_html: false,
            store_pdf: false,

            render_wait_mode: RenderWaitMode::PageLoad,
            ajax_timeout_millis: 5_000,
            render_window: RenderWindow::default(),
            enable_screenshots: true,
            enable_console_log: false,
            flatten_shadow_dom_html: true,
            flatten_iframes: true,

            enable_near_duplicates: false,
            near_duplicate_threshold: 90,
            only_check_indexable_for_duplicates: true,
            green_web_host: false,
            spelling_and_grammar_mode: SpellingGrammarMode::Disabled,
            spelling_and_grammar_language: "en".into(),
            language_tool_config: LanguageToolConfig::default(),

            max_url_length_chars: 115,
            low_content_word_count: 200,
            high_crawl_depth: 3,
            high_internal_outlinks: 1_000,
            high_external_outlinks: 10,
            non_descriptive_anchor_text: vec![
                "click here".into(),
                "here".into(),
                "this".into(),
                "learn more".into(),
                "more".into(),
                "read more".into(),
                "more info".into(),
                "more information".into(),
                "view more".into(),
                "see more".into(),
                "download".into(),
                "link".into(),
            ],
            include_hidden_content: true,
            soft_404_phrases: vec![
                "not found".into(),
                "404".into(),
                "page does not exist".into(),
                "page not found".into(),
                "no longer available".into(),
                "sorry".into(),
            ],

            include_urls: Vec::new(),
            exclude_urls: Vec::new(),
            url_rewriting: UrlRewritingConfig::default(),
            custom_extraction: Vec::new(),
            custom_search: Vec::new(),
            custom_javascript: Vec::new(),

            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/139.0.0.0 Safari/537.36".into(),
            accept_language: "en-US,en;q=0.9".into(),
            custom_http_headers: Vec::new(),
            http_auth: Vec::new(),
            cookies: Vec::new(),
            cookie_storage: CookieStorage::Session,
            proxy: String::new(),

            pagespeed: PageSpeedConfig::default(),
            ai: AiConfig::default(),
            ahrefs: ApiCredentials::default(),
            moz: ApiCredentials::default(),
            majestic: ApiCredentials::default(),
            google_search_console: ApiCredentials::default(),
            google_analytics_4: ApiCredentials::default(),
            google_sheets: ApiCredentials::default(),
            openai: ApiCredentials::default(),
            gemini: ApiCredentials::default(),
            anthropic: ApiCredentials::default(),
            ollama: ApiCredentials::default(),

            crawl_analysis: false,
            segment: String::new(),
            issue_overrides: BTreeMap::new(),

            storage_mode: StorageMode::Memory,
            database_path: String::new(),
            output_folder: PathBuf::from("."),
            export_format: "csv".into(),
            timestamped_output: false,
            overwrite_output: false,
            filename_pattern: String::new(),
            task_name: String::new(),
            project_name: String::new(),
            export_tabs: Vec::new(),
            bulk_exports: Vec::new(),
            save_reports: Vec::new(),
            create_sitemap: false,
            create_images_sitemap: false,
            save_crawl: false,
        }
    }
}

/// Names of the configuration categories, in the order the UI lists them.
pub const CONFIG_CATEGORIES: &[&str] = &[
    "crawl",
    "limits",
    "rendering",
    "extraction",
    "content",
    "preferences",
    "advanced",
    "includes",
    "excludes",
    "urlRewriting",
    "authentication",
    "customExtraction",
    "customSearch",
    "customJavaScript",
    "apis",
    "ai",
    "storage",
];

/// Legacy/alternative JSON keys mapped to their canonical (distribution) key names.
///
/// `merge_json` serialises the current config under canonical names before merging a patch.
/// Without rewriting alias keys first, a patch carrying an alias would produce both keys in the
/// same JSON object and fail `serde_json::from_value` with `duplicate field`.
const CONFIG_ALIASES: &[(&str, &str)] = &[
    ("crawlAmp", "crawlAmpHtmlLinks"),
    ("storeAmp", "storeAmpHtmlLinks"),
    ("crawlAllSubdomains", "searchAllSubdomains"),
    ("crawlSubdomains", "searchAllSubdomains"),
    ("crawlPerDepthLimit", "perDepthCrawlLimit"),
    ("maxUrlLength", "maxURLLength"),
    ("maxRedirectsToFollow", "maxRedirects"),
    ("maxLinksPerUrl", "maxLinks"),
    ("threads", "maxThreads"),
    ("fiveXxResponseRetries", "max5xxRetries"),
    ("urlsPerSecond", "urlRequestsPerSecond"),
    ("respectCanonicals", "respectCanonical"),
    ("respectHstsPolicy", "respectHsts"),
    (
        "respectSelfReferencingMetaRefresh",
        "respectSelfRefMetaRefresh",
    ),
    ("extractPageTitle", "extractPageTitles"),
    ("extractXRobotsTag", "extractXRobots"),
    ("extractReadability", "calculateReadability"),
    ("extractAccessibility", "inspectAccessibility"),
    ("storeHtml", "storeOriginalHtml"),
    ("greenWebHost", "isGreenWebHost"),
    ("enableNearDuplicates", "nearDuplicateChecking"),
    (
        "onlyCheckIndexableForDuplicates",
        "onlyIndexableForDuplicates",
    ),
    ("maxUrlLengthChars", "uriMaxCharacters"),
    ("urlRewriting", "urlRewritingConfig"),
    // Older flat names for the rendering booleans (before the distribution renames).
    ("enableScreenshots", "allowRenderScreenShots"),
    ("enableConsoleLog", "storeChromeConsoleLog"),
    ("flattenIframes", "flattenIframeHtml"),
];

fn canonical_key(key: &str) -> &str {
    CONFIG_ALIASES
        .iter()
        .find_map(|(alias, canon)| (*alias == key).then_some(*canon))
        .unwrap_or(key)
}

/// Prefixes of the keys that belong to each category (used for the category views).
pub fn category_keys(category: &str) -> Vec<String> {
    let prefixes: &[&str] = match category {
        "crawl" => &[
            "crawl",
            "store",
            "follow",
            "autoDiscover",
            "robotsTxtMode",
            "sitemap",
            "startUrls",
            "listMode",
            "crawlerMode",
            "respect",
            "show",
            "assume",
            "searchAllSubdomains",
            "checkLinksOutsideFolder",
            "isGreenWebHost",
        ],
        "limits" => &[
            "limit",
            "searchDepth",
            "maxFolderDepth",
            "maxNumQueryStrings",
            "crawlTotal",
            "perDepthCrawlLimit",
            "perSubdomain",
            "maxURLLength",
            "maxPageSize",
            "maxRedirects",
            "maxLinks",
            "maxThreads",
            "max5xxRetries",
            "responseTimeout",
            "connectionFailureRetries",
            "urlRequestsPerSecond",
            "autoThrottle",
            "rateLimitRetries",
        ],
        "rendering" => &[
            "render",
            "ajax",
            "flatten",
            "allowRenderScreenShots",
            "storeChromeConsoleLog",
            "window",
        ],
        "extraction" => &[
            "extract",
            "calculateReadability",
            "inspectAccessibility",
            "storeOriginalHtml",
            "storeRendered",
            "storePDF",
        ],
        "content" => &[
            "nearDuplicate",
            "onlyIndexableForDuplicates",
            "spelling",
            "languageToolConfig",
            "includeHiddenContent",
        ],
        "preferences" => &[
            "uriMaxCharacters",
            "lowContent",
            "highCrawl",
            "highInternal",
            "highExternal",
            "nonDescriptive",
            "soft404",
        ],
        "advanced" => &[
            "ignoreNonIndexable",
            "ignorePaginated",
            "respectHsts",
            "crawlFragment",
            "extractImgSrcSet",
            "crawlInvalid",
        ],
        "includes" => &["includeUrls"],
        "excludes" => &["excludeUrls"],
        "urlRewriting" => &["urlRewritingConfig"],
        "authentication" => &[
            "userAgent",
            "acceptLanguage",
            "customHttpHeaders",
            "httpAuth",
            "cookies",
            "cookieStorage",
            "proxy",
        ],
        "customExtraction" => &["customExtraction"],
        "customSearch" => &["customSearch"],
        "customJavaScript" => &["customJavaScript"],
        "apis" => &[
            "pagespeed",
            "ahrefs",
            "moz",
            "majestic",
            "googleSearchConsole",
            "googleAnalytics4",
            "googleSheets",
            "openai",
            "gemini",
            "anthropic",
            "ollama",
        ],
        "ai" => &["ai"],
        "storage" => &[
            "storageMode",
            "databasePath",
            "outputFolder",
            "exportFormat",
            "timestamped",
            "overwrite",
            "filenamePattern",
            "taskName",
            "projectName",
            "saveCrawl",
        ],
        "analysis" => &["crawlAnalysis", "segment", "issue"],
        _ => &[],
    };
    let mut out = Vec::new();
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(SpiderConfig::default()) {
        for (k, _) in map {
            if prefixes.iter().any(|p| k.starts_with(p)) {
                out.push(k);
            }
        }
    }
    out
}

impl SpiderConfig {
    /// The message the original prints for a file it cannot read as a crawl config.
    ///
    /// `cli.error.invalid_config`: "'{0}' isn't a crawl config file. You can create config files
    /// by starting the SEO Spider, configuring it as required, then saving the config from the
    /// 'Configuration > Profiles' menu".
    fn invalid_config_error(name: &str) -> String {
        format!(
            "'{name}' isn't a crawl config file. You can create config files by starting the SEO \
             Spider, configuring it as required, then saving the config from the 'Configuration > \
             Profiles' menu"
        )
    }

    /// Load a configuration file, in either shape the original accepts.
    ///
    /// A file saved from "Configuration > Profiles" is a state object: the crawl settings sit
    /// under `crawlConfig`, next to `internalUrlConfig`, the exclude managers and the connector
    /// sections (`SpiderConfigPersistableState`). This port's own output is the crawl section
    /// alone. The original refuses anything else with a documented message rather than crawling
    /// with defaults, which is what this used to do with every key silently ignored.
    pub fn merge_config_file(
        &mut self,
        name: &str,
        value: &serde_json::Value,
    ) -> Result<(), String> {
        let Some(map) = value.as_object() else {
            return Err(Self::invalid_config_error(name));
        };
        // A profile written by the original has a `configVersion` and one object per section.
        // Keying the shape off `crawlConfig` alone refused a file that configured only custom
        // rules or another section, and then read none of them.
        const SECTIONS: [&str; 18] = [
            "crawlConfig",
            "internalUrlConfig",
            "customExtractionConfig",
            "customSearchConfig",
            "customJavaScriptConfig",
            "performanceConfig",
            "duplicateConfig",
            "contentConfig",
            "crawlAnalysisConfig",
            "spiderStructuredDataConfig",
            "userAgentConfig",
            "excludeManager",
            "customHttpHeadersConfig",
            "issueOverridesConfig",
            "filterWatermarkConfig",
            "linksFilterConfig",
            "urlRewritingConfig",
            "languageToolConfig",
        ];
        let state =
            map.contains_key("configVersion") || SECTIONS.iter().any(|s| map.contains_key(*s));
        // The three custom rule sets are siblings of `crawlConfig`, each in its own object with
        // its own list key. They are not flat crawl settings, and reading only `crawlConfig` left
        // every custom extraction, search and JavaScript rule silently unconfigured.
        let custom_list = |object: &str, key: &str| -> Option<serde_json::Value> {
            map.get(object)
                .and_then(|o| o.get(key))
                .filter(|v| v.is_array())
                .cloned()
        };
        let mut section: serde_json::Map<String, serde_json::Value> = Default::default();
        if let Some(perf) = map.get("performanceConfig").and_then(|v| v.as_object()) {
            for (k, v) in perf {
                // `limitPerformance` needs no field here: a rate of zero already means "no
                // limit", which is the same statement. Inventing a second switch for it would
                // let the two disagree.
                if k == "limitPerformance" {
                    continue;
                }
                section.insert(canonical_key(k).to_string(), v.clone());
            }
        }
        if let Some(content) = map.get("contentConfig").and_then(|v| v.as_object()) {
            for (k, v) in content {
                // `checkAltText` and `markdown` change how the Spider builds its own content
                // view; they are read but have no field here yet, which is recorded in PARITY.
                let ours = match k.as_str() {
                    "soft404Phrases" => "soft404Phrases",
                    "includeHiddenContent" => "includeHiddenContent",
                    _ => continue,
                };
                section.insert(ours.to_string(), v.clone());
            }
        }
        if let Some(dup) = map.get("duplicateConfig").and_then(|v| v.as_object()) {
            for (k, v) in dup {
                let ours = match k.as_str() {
                    "similarityThreshold" => "nearDuplicateThreshold",
                    "autoAnalyse" => "crawlAnalysis",
                    other => canonical_key(other),
                };
                section.insert(ours.to_string(), v.clone());
            }
        }
        if let Some(analysis) = map.get("crawlAnalysisConfig").and_then(|v| v.as_object()) {
            if let Some(v) = analysis.get("autoAnalyse") {
                section.insert("crawlAnalysis".into(), v.clone());
            }
        }
        if let Some(sd) = map
            .get("spiderStructuredDataConfig")
            .and_then(|v| v.as_object())
        {
            for key in ["extractJsonLd", "extractMicrodata", "extractRdfa"] {
                if let Some(v) = sd.get(key) {
                    section.insert(key.into(), v.clone());
                }
            }
        }
        if let Some(ua) = map.get("userAgentConfig").and_then(|v| v.as_object()) {
            if let Some(v) = ua.get("userAgent") {
                section.insert("userAgent".into(), v.clone());
            }
        }
        if let Some(ex) = map.get("excludeManager").and_then(|v| v.as_object()) {
            if let Some(raw) = ex.get("rawExcludeListString").and_then(|v| v.as_str()) {
                let lines: Vec<serde_json::Value> = raw
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(|l| serde_json::Value::String(l.to_string()))
                    .collect();
                section.insert("excludeUrls".into(), serde_json::Value::Array(lines));
            }
        }
        if let Some(hdrs) = map
            .get("customHttpHeadersConfig")
            .and_then(|v| v.as_object())
        {
            if let Some(arr) = hdrs.get("httpHeaders").and_then(|v| v.as_array()) {
                let pairs: Vec<serde_json::Value> = arr
                    .iter()
                    .filter_map(|item| {
                        let o = item.as_object()?;
                        let name = o.get("name")?.as_str()?;
                        let val = o.get("value")?.as_str()?;
                        Some(serde_json::json!([name, val]))
                    })
                    .collect();
                section.insert("customHttpHeaders".into(), serde_json::Value::Array(pairs));
            }
        }
        if let Some(ov) = map
            .get("issueOverridesConfig")
            .and_then(|v| v.as_object())
            .and_then(|o| o.get("overrides"))
        {
            section.insert("issueOverrides".into(), ov.clone());
        }
        if let Some(wm) = map.get("filterWatermarkConfig").and_then(|v| v.as_object()) {
            for key in [
                "uriMaxCharacters",
                "lowContentWordCount",
                "highCrawlDepth",
                "highInternalOutlinks",
                "highExternalOutlinks",
            ] {
                if let Some(v) = wm.get(key) {
                    section.insert(key.into(), v.clone());
                }
            }
        }
        if let Some(lf) = map.get("linksFilterConfig").and_then(|v| v.as_object()) {
            if let Some(v) = lf.get("nonDescriptiveAnchorText") {
                section.insert("nonDescriptiveAnchorText".into(), v.clone());
            }
        }
        if let Some(rw) = map.get("urlRewritingConfig").and_then(|v| v.as_object()) {
            section.insert(
                "urlRewritingConfig".into(),
                serde_json::Value::Object(rw.clone()),
            );
        }
        if let Some(lt) = map.get("languageToolConfig").and_then(|v| v.as_object()) {
            section.insert(
                "languageToolConfig".into(),
                serde_json::Value::Object(lt.clone()),
            );
        }

        let mut custom: Vec<(&str, serde_json::Value)> = Vec::new();
        if let Some(v) = custom_list("customExtractionConfig", "filters") {
            custom.push(("customExtraction", v));
        }
        if let Some(v) = custom_list("customSearchConfig", "searches") {
            custom.push(("customSearch", v));
        }
        if let Some(v) = custom_list("customJavaScriptConfig", "jsSnippets") {
            custom.push(("customJavascript", v));
        }
        let mut flat = serde_json::Map::new();
        if state {
            if let Some(crawl) = map
                .get("crawlConfig")
                .and_then(serde_json::Value::as_object)
            {
                for (k, v) in crawl {
                    if k == "renderWindowConfig" {
                        // Its six settings are the render window's, not crawl settings: the
                        // distribution nests this object inside `crawlConfig`, and a profile
                        // that set the viewport had no effect at all here.
                        // `renderWindow` is a nested object, so the settings belong under it
                        // rather than flattened into the crawl keys.
                        section.insert("renderWindow".into(), v.clone());
                        continue;
                    }
                    flat.insert(canonical_key(k).to_string(), v.clone());
                }
            }
            if let Some(internal) = map
                .get("internalUrlConfig")
                .and_then(serde_json::Value::as_object)
            {
                // `SpiderInternalURLConfig`: subdomain scope, start-folder scope, and include
                // patterns (`rawInternalString`).
                if let Some(v) = internal.get("searchAllSubdomains") {
                    flat.insert("searchAllSubdomains".into(), v.clone());
                }
                if let Some(v) = internal.get("crawlOutsideStartFolder") {
                    flat.insert("crawlOutsideStartFolder".into(), v.clone());
                }
                if let Some(raw) = internal.get("rawInternalString").and_then(|v| v.as_str()) {
                    let lines: Vec<serde_json::Value> = raw
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(|l| serde_json::Value::String(l.to_string()))
                        .collect();
                    if !lines.is_empty() {
                        section.insert("includeUrls".into(), serde_json::Value::Array(lines));
                    }
                }
            }
            if flat.is_empty() && custom.is_empty() && section.is_empty() {
                return Err(Self::invalid_config_error(name));
            }
        } else {
            // Our own flat form: at least one key has to name a setting, or the file is not a
            // crawl config at all.
            let known = Self::known_keys();
            if !map.keys().any(|k| known.contains(k)) {
                return Err(Self::invalid_config_error(name));
            }
            for (k, v) in map {
                flat.insert(k.clone(), v.clone());
            }
        }
        // Section values are merged under the flat crawl keys, without overriding an explicit
        // `crawlConfig` entry for the same setting.
        for (k, v) in section {
            flat.entry(k).or_insert(v);
        }
        let mut flat = serde_json::Value::Object(flat);
        if let serde_json::Value::Object(map) = &mut flat {
            for (key, value) in custom {
                map.insert(key.to_string(), value);
            }
        }
        self.merge_json(&flat)
    }

    /// The JSON names of every setting, as this configuration serialises them, plus every
    /// accepted alias so a flat config file written with either spelling is recognised.
    fn known_keys() -> std::collections::BTreeSet<String> {
        let mut keys = match serde_json::to_value(SpiderConfig::default()) {
            Ok(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
            _ => std::collections::BTreeSet::new(),
        };
        for (alias, _) in CONFIG_ALIASES {
            keys.insert((*alias).to_string());
        }
        keys.insert("maxPageSizeKb".to_string());
        keys.insert("urlRewritingRules".to_string());
        keys
    }

    /// Merge a partial JSON configuration into this one (unknown keys are ignored).
    pub fn merge_json(&mut self, value: &serde_json::Value) -> Result<(), String> {
        let normalized = normalize_patch(value);
        let merged = {
            let mut base = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
            merge_values(&mut base, &normalized);
            base
        };
        match serde_json::from_value::<SpiderConfig>(merged) {
            Ok(cfg) => {
                *self = cfg;
                Ok(())
            }
            Err(e) => Err(format!("invalid configuration: {e}")),
        }
    }

    /// Whether spelling checking is enabled for crawled HTML pages.
    pub fn spell_check_active(&self) -> bool {
        if self.language_tool_config.spell_check_enabled
            || self.language_tool_config.grammar_check_enabled
        {
            self.language_tool_config.spell_check_enabled
        } else {
            self.spelling_and_grammar_mode != SpellingGrammarMode::Disabled
        }
    }

    /// Whether grammar checking is enabled for crawled HTML pages.
    pub fn grammar_check_active(&self) -> bool {
        if self.language_tool_config.spell_check_enabled
            || self.language_tool_config.grammar_check_enabled
        {
            self.language_tool_config.grammar_check_enabled
        } else {
            self.spelling_and_grammar_mode != SpellingGrammarMode::Disabled
        }
    }

    /// Whether either spelling or grammar checking is enabled.
    pub fn spelling_and_grammar_active(&self) -> bool {
        self.spell_check_active() || self.grammar_check_active()
    }

    /// Whether an issue filter key is suppressed by `issueOverrides`.
    pub fn issue_disabled(&self, key: &str) -> bool {
        self.issue_overrides
            .get(key)
            .map(|o| o.disabled)
            .unwrap_or(false)
    }

    /// Effective issue type (`ISSUE` / `WARNING` / `OPPORTUNITY`) after applying `issueOverrides`.
    pub fn issue_severity<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.issue_overrides
            .get(key)
            .and_then(|o| o.type_override.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(default)
    }

    /// Effective issue priority (`HIGH` / `MEDIUM` / `LOW`) after applying `issueOverrides`.
    pub fn issue_priority<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.issue_overrides
            .get(key)
            .and_then(|o| o.priority_override.as_deref())
            .filter(|s| !s.is_empty())
            .unwrap_or(default)
    }

    /// The configuration as JSON, optionally restricted to one category.
    pub fn to_json(&self, category: Option<&str>) -> serde_json::Value {
        let full = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
        match category {
            None => full,
            Some(cat) => {
                let keys = category_keys(cat);
                let mut out = serde_json::Map::new();
                if let serde_json::Value::Object(map) = full {
                    for k in keys {
                        if let Some(v) = map.get(&k) {
                            out.insert(k, v.clone());
                        }
                    }
                }
                serde_json::Value::Object(out)
            }
        }
    }

    pub fn is_internal(&self, url: &url::Url, start_host: &str) -> bool {
        let host = url.host_str().unwrap_or("");
        if host.eq_ignore_ascii_case(start_host) {
            return true;
        }
        if self.crawl_all_subdomains {
            if let Some(base) = base_domain(start_host) {
                return base_domain(host).as_deref() == Some(base.as_str());
            }
        }
        false
    }

    pub fn should_include_url(&self, url_str: &str) -> bool {
        if !self.include_urls.is_empty() {
            let matched = self.include_urls.iter().any(|p| {
                regex::Regex::new(p)
                    .map(|r| r.is_match(url_str))
                    .unwrap_or(false)
            });
            if !matched {
                return false;
            }
        }
        !self.exclude_urls.iter().any(|p| {
            regex::Regex::new(p)
                .map(|r| r.is_match(url_str))
                .unwrap_or(false)
        })
    }

    pub fn start_url(&self) -> Option<&str> {
        self.start_urls.first().map(|s| s.as_str())
    }

    pub fn output_dir(&self, crawl_name: &str) -> PathBuf {
        if self.timestamped_output {
            let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S").to_string();
            self.output_folder.join(format!("{stamp}_{crawl_name}"))
        } else {
            self.output_folder.clone()
        }
    }
}

fn normalize_patch(value: &serde_json::Value) -> serde_json::Value {
    let Some(map) = value.as_object() else {
        return value.clone();
    };
    let mut out = serde_json::Map::with_capacity(map.len());
    // First pass: copy canonical keys as-is so explicit canonical names take precedence over aliases.
    for (k, v) in map {
        if canonical_key(k) == k && k != "maxPageSizeKb" && k != "urlRewritingRules" {
            out.insert(k.clone(), v.clone());
        }
    }
    // Second pass: rewrite legacy aliases into their canonical slots.
    for (k, v) in map {
        if k == "maxPageSizeKb" {
            if !out.contains_key("maxPageSizeBytes") {
                if let Some(kb) = v.as_u64() {
                    out.insert(
                        "maxPageSizeBytes".into(),
                        serde_json::Value::from(kb.saturating_mul(1000)),
                    );
                }
            }
            continue;
        }
        if k == "urlRewritingRules" {
            if !out.contains_key("urlRewritingConfig") {
                if let Some(arr) = v.as_array() {
                    let rules: Vec<serde_json::Value> = arr
                        .iter()
                        .filter_map(|item| item.as_str())
                        .filter(|s| !s.is_empty())
                        .map(|s| {
                            let (regex, replace) = s.split_once("=>").unwrap_or((s, ""));
                            serde_json::json!({ "regex": regex, "replace": replace })
                        })
                        .collect();
                    out.insert(
                        "urlRewritingConfig".into(),
                        serde_json::json!({ "regexRules": rules }),
                    );
                }
            }
            continue;
        }
        let canon = canonical_key(k);
        if canon != k {
            out.entry(canon.to_string()).or_insert_with(|| v.clone());
        }
    }
    // Normalise legacy `IssueOverride` keys (`enabled`, `type`, `priority`) inside `issueOverrides`.
    if let Some(serde_json::Value::Object(ov_map)) = out.get_mut("issueOverrides") {
        for val in ov_map.values_mut() {
            if let Some(obj) = val.as_object_mut() {
                if let Some(enabled) = obj.remove("enabled").and_then(|v| v.as_bool()) {
                    obj.entry("disabled".to_string())
                        .or_insert_with(|| serde_json::Value::Bool(!enabled));
                }
                if let Some(t) = obj.remove("type") {
                    obj.entry("typeOverride".to_string()).or_insert(t);
                }
                if let Some(p) = obj.remove("priority") {
                    obj.entry("priorityOverride".to_string()).or_insert(p);
                }
            }
        }
    }
    serde_json::Value::Object(out)
}

fn merge_values(base: &mut serde_json::Value, patch: &serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                match b.get_mut(k) {
                    Some(existing) => merge_values(existing, v),
                    None => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, p) => *b = p.clone(),
    }
}

pub fn base_domain(host: &str) -> Option<String> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() <= 2 {
        return Some(host);
    }
    // naive public-suffix handling for the common two-level ccTLDs
    let two_level = [
        "co.uk", "com.au", "co.jp", "com.br", "co.nz", "com.tr", "com.mx", "co.in",
    ];
    let tail = parts[parts.len() - 2..].join(".");
    if two_level.contains(&tail.as_str()) {
        Some(parts[parts.len() - 3..].join("."))
    } else {
        Some(tail)
    }
}
