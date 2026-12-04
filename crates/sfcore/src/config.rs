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
        Self {
            width: 412,
            height: 732,
            mobile: true,
            touch: true,
            scaling_factor: 2.625,
            resize_to_content: false,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IssueOverride {
    pub enabled: bool,
    #[serde(rename = "type")]
    pub issue_type: String,
    pub priority: String,
}

impl Default for IssueOverride {
    fn default() -> Self {
        Self {
            enabled: true,
            issue_type: "ISSUE".into(),
            priority: "MEDIUM".into(),
        }
    }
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
    pub crawl_amp: bool,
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
    pub crawl_all_subdomains: bool,
    pub crawl_subdomains: bool,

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
    pub crawl_per_depth_limit: u32,
    pub limit_per_subdomain: bool,
    pub per_subdomain_limit: u32,
    pub max_url_length: u32,
    pub max_page_size_kb: u64,
    pub max_redirects_to_follow: u32,
    pub max_links_per_url: u32,

    // ---------- performance ----------
    pub threads: u32,
    pub response_timeout_in_seconds: u32,
    pub connection_failure_retries: u32,
    pub five_xx_response_retries: u32,
    /// `urlRequestsPerSecond` in the distribution, which is a decimal: 2.5 per second is a
    /// rate, and rounding it to 2 would change the throttle a profile asked for.
    pub urls_per_second: f64,
    pub auto_throttle_enabled: bool,
    pub rate_limit_retries: u32,

    // ---------- robots / respect ----------
    pub robots_txt_mode: RobotsTxtMode,
    pub respect_noindex: bool,
    pub respect_canonicals: bool,
    pub respect_rel_next_prev: bool,
    pub respect_hsts_policy: bool,
    pub respect_self_referencing_meta_refresh: bool,
    pub ignore_non_indexable_urls_for_issues: bool,
    pub ignore_paginated_urls_for_duplicate_filters: bool,
    pub show_internal_blocked_by_robots: bool,
    pub show_external_blocked_by_robots: bool,
    pub assume_html: bool,

    // ---------- extraction ----------
    pub extract_page_title: bool,
    pub extract_meta_description: bool,
    pub extract_h1: bool,
    pub extract_h2: bool,
    pub extract_meta_keywords: bool,
    pub extract_meta_robots: bool,
    pub extract_x_robots_tag: bool,
    pub extract_social_meta_tags: bool,
    pub extract_http_header: bool,
    pub extract_cookies: bool,
    pub extract_forms: bool,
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
    pub store_html: bool,
    pub store_rendered_html: bool,
    /// `storePDF` - keep the PDF body.
    #[serde(rename = "storePDF")]
    pub store_pdf: bool,
    pub confirm_directives: bool,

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
    pub render_timeout_millis: u64,

    // ---------- content ----------
    pub enable_near_duplicates: bool,
    pub near_duplicate_threshold: u32,
    pub only_check_indexable_for_duplicates: bool,
    /// `crawlConfig.isGreenWebHost`: whether the host is served by green hosting, which
    /// switches the carbon model's per-byte constant (`HostGreenType.GREEN_TRUE`).
    #[serde(alias = "isGreenWebHost")]
    pub green_web_host: bool,
    pub spelling_and_grammar_mode: SpellingGrammarMode,
    pub spelling_and_grammar_language: String,

    // ---------- preferences ----------
    pub max_title_length_chars: u32,
    pub min_title_length_chars: u32,
    pub max_title_pixel_width: u32,
    pub max_meta_description_length: u32,
    pub min_meta_description_length: u32,
    pub max_meta_description_pixel_width: u32,
    pub max_h1_length: u32,
    pub max_h2_length: u32,
    pub max_image_alt_text: u32,
    pub max_image_size_kb: u64,
    pub max_url_length_chars: u32,
    pub max_valid_document_size: u32,
    pub max_valid_resource_size: u32,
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
    pub url_rewriting_rules: Vec<String>,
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
    pub issue_settings: BTreeMap<String, bool>,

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
            crawl_swf: false,
            store_swf: false,
            crawl_internal_links: true,
            store_internal_links: true,
            crawl_external_links: true,
            store_external_links: true,
            follow_internal_no_follow: false,
            follow_external_no_follow: false,
            crawl_canonicals: true,
            store_canonicals: true,
            crawl_hreflang: true,
            store_hreflang: true,
            crawl_amp: true,
            store_amp: true,
            crawl_rel_next_prev: true,
            store_rel_next_prev: true,
            crawl_iframes: true,
            store_iframes: true,
            crawl_meta_refresh: true,
            store_meta_refresh: true,
            crawl_mobile_alternate: true,
            store_mobile_alternate: true,
            crawl_sitemaps: true,
            auto_discover_sitemaps: true,
            crawl_specified_sitemaps: true,
            crawl_invalid_links: false,
            crawl_fragment_identifiers: false,
            extract_img_srcset: false,
            store_uncrawlable_links: true,

            crawl_outside_start_folder: false,
            check_links_outside_folder: false,
            crawl_all_subdomains: false,
            crawl_subdomains: false,

            limit_search_depth: false,
            search_depth_limit: 5,
            limit_max_folder_depth: false,
            max_folder_depth: 5,
            limit_max_num_query_strings: false,
            max_num_query_strings: 3,
            limit_crawl_total: false,
            crawl_total_limit: 100_000,
            limit_crawl_per_depth: false,
            crawl_per_depth_limit: 10_000,
            limit_per_subdomain: false,
            per_subdomain_limit: 1_000,
            max_url_length: 5_000,
            max_page_size_kb: 5_000,
            max_redirects_to_follow: 5,
            max_links_per_url: 10_000,

            threads: 5,
            response_timeout_in_seconds: 20,
            connection_failure_retries: 2,
            five_xx_response_retries: 2,
            urls_per_second: 0.0,
            auto_throttle_enabled: false,
            rate_limit_retries: 3,

            robots_txt_mode: RobotsTxtMode::Respect,
            respect_noindex: false,
            respect_canonicals: false,
            respect_rel_next_prev: false,
            respect_hsts_policy: false,
            respect_self_referencing_meta_refresh: false,
            ignore_non_indexable_urls_for_issues: false,
            ignore_paginated_urls_for_duplicate_filters: false,
            show_internal_blocked_by_robots: true,
            show_external_blocked_by_robots: true,
            assume_html: false,

            extract_page_title: true,
            extract_meta_description: true,
            extract_h1: true,
            extract_h2: true,
            // `SpiderCrawlConfig` defaults this to true (`idVar.id1595569444("mExtractMetaKeywords", true)`),
            // so the Meta Keywords tab is populated without asking for it.
            extract_meta_keywords: true,
            extract_meta_robots: true,
            extract_x_robots_tag: true,
            extract_social_meta_tags: true,
            extract_http_header: true,
            extract_cookies: true,
            extract_forms: true,
            extract_readability: false,
            extract_word_count: true,
            extract_text_to_code_ratio: true,
            extract_hash_value: true,
            extract_page_size: true,
            extract_response_time: true,
            extract_last_modified: true,
            extract_json_ld: true,
            extract_microdata: true,
            extract_rdfa: true,
            extract_accessibility: false,
            extract_pdf_info: false,
            extract_pdf_links: false,
            extract_pdf_link_text: false,
            store_html: false,
            store_rendered_html: false,
            store_pdf: false,
            confirm_directives: true,

            render_wait_mode: RenderWaitMode::PageLoad,
            ajax_timeout_millis: 5_000,
            render_window: RenderWindow::default(),
            enable_screenshots: false,
            enable_console_log: false,
            flatten_shadow_dom_html: false,
            flatten_iframes: false,
            render_timeout_millis: 30_000,

            enable_near_duplicates: false,
            near_duplicate_threshold: 90,
            only_check_indexable_for_duplicates: true,
            green_web_host: false,
            spelling_and_grammar_mode: SpellingGrammarMode::Disabled,
            spelling_and_grammar_language: "en".into(),

            max_title_length_chars: 60,
            min_title_length_chars: 30,
            max_title_pixel_width: 561,
            max_meta_description_length: 155,
            min_meta_description_length: 70,
            max_meta_description_pixel_width: 985,
            max_h1_length: 70,
            max_h2_length: 70,
            max_image_alt_text: 100,
            max_image_size_kb: 100,
            max_url_length_chars: 115,
            max_valid_document_size: 2,
            max_valid_resource_size: 2,
            low_content_word_count: 200,
            high_crawl_depth: 10,
            high_internal_outlinks: 200,
            high_external_outlinks: 50,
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
            include_hidden_content: false,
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
            url_rewriting_rules: Vec::new(),
            custom_extraction: Vec::new(),
            custom_search: Vec::new(),
            custom_javascript: Vec::new(),

            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/139.0.0.0 Safari/537.36".into(),
            accept_language: "en-US,en;q=0.9".into(),
            custom_http_headers: Vec::new(),
            http_auth: Vec::new(),
            cookies: Vec::new(),
            cookie_storage: CookieStorage::Persistent,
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
            issue_settings: BTreeMap::new(),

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
            // SpiderCrawlConfig.isGreenWebHost: green hosting lowers the carbon figure.
            "greenWebHost",
        ],
        "limits" => &[
            "limit",
            "searchDepth",
            "maxFolderDepth",
            "maxNumQueryStrings",
            "crawlTotal",
            "crawlPerDepth",
            "perSubdomain",
            "maxUrlLength",
            "maxPageSize",
            "maxRedirects",
            "maxLinks",
        ],
        "rendering" => &[
            "render",
            "ajax",
            "flatten",
            "enableScreenshots",
            "enableConsoleLog",
            "window",
        ],
        "extraction" => &[
            "extract",
            "storeHtml",
            "storeRendered",
            "storePdf",
            "confirmDirectives",
            "maxValid",
        ],
        "content" => &[
            "enableNearDuplicates",
            "nearDuplicate",
            "onlyCheckIndexable",
            "spelling",
        ],
        "preferences" => &[
            "maxTitle",
            "minTitle",
            "maxMeta",
            "minMeta",
            "maxH1",
            "maxH2",
            "maxImage",
            "maxUrl",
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
            "extractImages",
            "crawlInvalid",
        ],
        "includes" => &["includeUrls"],
        "excludes" => &["excludeUrls"],
        "urlRewriting" => &["urlRewriting"],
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
        // rules, and then read none of them.
        const SECTIONS: [&str; 7] = [
            "crawlConfig",
            "customExtractionConfig",
            "customSearchConfig",
            "customJavaScriptConfig",
            "performanceConfig",
            "duplicateConfig",
            "contentConfig",
        ];
        let state = map.contains_key("configVersion")
            || SECTIONS.iter().any(|s| map.contains_key(*s))
            || map.contains_key("internalUrlConfig")
            || map.contains_key("performanceConfig")
            || map.contains_key("duplicateConfig")
            || map.contains_key("contentConfig");
        // The three custom rule sets are siblings of `crawlConfig`, each in its own object with
        // its own list key. They are not flat crawl settings, and reading only `crawlConfig` left
        // every custom extraction, search and JavaScript rule silently unconfigured.
        let custom_list = |object: &str, key: &str| -> Option<serde_json::Value> {
            map.get(object)
                .and_then(|o| o.get(key))
                .filter(|v| v.is_array())
                .cloned()
        };
        // Two more sections the original keeps apart from `crawlConfig`: the performance knobs
        // (`urlRequestsPerSecond`, `autoThrottleEnabled`, ...) and the duplicate settings
        // (`similarityThreshold`, `autoAnalyse`, ...). Reading only `crawlConfig` meant a profile
        // that set a rate limit silently crawled at the default speed.
        let mut section: serde_json::Map<String, serde_json::Value> = Default::default();
        if let Some(perf) = map.get("performanceConfig").and_then(|v| v.as_object()) {
            for (k, v) in perf {
                // `limitPerformance` needs no field here: a rate of zero already means "no
                // limit", which is the same statement. Inventing a second switch for it would
                // let the two disagree.
                let ours = match k.as_str() {
                    "urlRequestsPerSecond" => "urlsPerSecond",
                    "limitPerformance" => continue,
                    other => other,
                };
                section.insert(ours.to_string(), v.clone());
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
                    other => other,
                };
                section.insert(ours.to_string(), v.clone());
            }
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
                    flat.insert(k.clone(), v.clone());
                }
            }
            if let Some(internal) = map
                .get("internalUrlConfig")
                .and_then(serde_json::Value::as_object)
            {
                // `SpiderInternalURLConfig.searchAllSubdomains` widens the crawl to the whole
                // base domain.
                if let Some(v) = internal.get("searchAllSubdomains") {
                    flat.insert("crawlAllSubdomains".into(), v.clone());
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

    /// The JSON names of every setting, as this configuration serialises them.
    fn known_keys() -> std::collections::BTreeSet<String> {
        match serde_json::to_value(SpiderConfig::default()) {
            Ok(serde_json::Value::Object(map)) => map.keys().cloned().collect(),
            _ => Default::default(),
        }
    }

    /// Merge a partial JSON configuration into this one (unknown keys are ignored).
    pub fn merge_json(&mut self, value: &serde_json::Value) -> Result<(), String> {
        let merged = {
            let mut base = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
            merge_values(&mut base, value);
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
        if host == start_host {
            return true;
        }
        if self.crawl_all_subdomains || self.crawl_subdomains {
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
