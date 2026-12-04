//! Crawl data model: one `Page` per encountered URL, plus links, images, sitemaps and
//! the aggregation types used by exports, reports and the MCP tools.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash, PartialOrd, Ord, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Html,
    Css,
    JavaScript,
    Image,
    Pdf,
    Xml,
    Media,
    Font,
    Plugin,
    Other,
    #[default]
    Unknown,
}

impl ContentKind {
    pub fn label(&self) -> &'static str {
        match self {
            ContentKind::Html => "html",
            ContentKind::Css => "css",
            ContentKind::JavaScript => "javascript",
            ContentKind::Image => "images",
            ContentKind::Pdf => "pdf",
            ContentKind::Xml => "xml",
            ContentKind::Media => "media",
            ContentKind::Font => "fonts",
            ContentKind::Plugin => "plugins",
            ContentKind::Other => "other",
            ContentKind::Unknown => "unknown",
        }
    }

    pub fn is_parsable_html(&self) -> bool {
        matches!(self, ContentKind::Html)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Indexability {
    Indexable,
    NonIndexable,
    #[default]
    Unknown,
}

impl Indexability {
    pub fn label(&self) -> &'static str {
        match self {
            Indexability::Indexable => "Indexable",
            Indexability::NonIndexable => "Non-Indexable",
            Indexability::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Discovery {
    #[default]
    Start,
    List,
    Sitemap,
    Link,
    Redirect,
    Canonical,
    Hreflang,
    Pagination,
    Amp,
    Iframe,
    Image,
    Form,
    Resource,
    Robots,
    MetaRefresh,
    JavaScript,
    Custom,
}

impl Discovery {
    pub fn label(&self) -> &'static str {
        match self {
            Discovery::Start => "Start URL",
            Discovery::List => "List",
            Discovery::Sitemap => "XML Sitemap",
            Discovery::Link => "Hyperlink",
            Discovery::Redirect => "Redirect",
            Discovery::Canonical => "Canonical",
            Discovery::Hreflang => "Hreflang",
            Discovery::Pagination => "Pagination",
            Discovery::Amp => "AMP",
            Discovery::Iframe => "Iframe",
            Discovery::Image => "Image",
            Discovery::Form => "Form",
            Discovery::Resource => "Resource",
            Discovery::Robots => "Robots.txt",
            Discovery::MetaRefresh => "Meta Refresh",
            Discovery::JavaScript => "JavaScript",
            Discovery::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HreflangEntry {
    pub lang: String,
    pub url: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SocialMeta {
    pub og_url: Vec<String>,
    pub og_title: Vec<String>,
    pub og_description: Vec<String>,
    pub og_image: Vec<String>,
    pub og_type: Vec<String>,
    pub twitter_card: Vec<String>,
    pub twitter_site: Vec<String>,
    pub twitter_creator: Vec<String>,
    pub twitter_title: Vec<String>,
    pub twitter_description: Vec<String>,
    pub twitter_image: Vec<String>,
    pub outside_head: u32,
    pub using_property: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FormInfo {
    pub action: String,
    pub method: String,
    pub insecure: bool,
    pub has_password: bool,
    pub inputs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageRow {
    pub page: String,
    pub src: String,
    pub alt: Option<String>,
    pub title: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub natural_width: Option<u32>,
    pub natural_height: Option<u32>,
    pub display_width: Option<u32>,
    pub display_height: Option<u32>,
    pub status_code: Option<i32>,
    pub size_bytes: Option<u64>,
    pub content_type: Option<String>,
    pub from_srcset: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PdfInfo {
    pub subject: Option<String>,
    pub author: Option<String>,
    pub created: Option<String>,
    pub modified: Option<String>,
    pub page_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JsInfo {
    pub title: Option<String>,
    pub h1: Vec<String>,
    pub meta_description: Option<String>,
    pub canonical: Option<String>,
    pub noindex: bool,
    pub nofollow: bool,
    pub word_count: Option<u32>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
    pub debug: Vec<String>,
    pub blocked_resources: Vec<String>,
    pub screenshot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PsiRow {
    pub request_status: String,
    pub strategy: String,
    pub performance_score: Option<f64>,
    pub accessibility_score: Option<f64>,
    pub seo_score: Option<f64>,
    pub best_practices_score: Option<f64>,
    pub lcp_ms: Option<f64>,
    pub cls: Option<f64>,
    pub inp_ms: Option<f64>,
    pub fcp_ms: Option<f64>,
    pub ttfb_ms: Option<f64>,
    pub speed_index_ms: Option<f64>,
    pub total_byte_weight: Option<u64>,
    pub total_requests: Option<u64>,
    pub total_size_savings: Option<u64>,
    pub total_time_savings: Option<f64>,
    pub cwv_assessment: String,
    pub audits: BTreeMap<String, f64>,
    pub opportunities: Vec<PsiOpportunity>,
    pub json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PsiOpportunity {
    pub id: String,
    pub title: String,
    pub score: Option<f64>,
    pub display_value: Option<String>,
    pub savings_ms: Option<f64>,
    pub savings_bytes: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AiRow {
    pub request_status: String,
    pub provider: String,
    pub model: String,
    pub prompt_target: String,
    pub response: Option<String>,
    pub embedding: Option<Vec<f32>>,
    pub sentiment: Option<String>,
    pub intent: Option<String>,
    pub language: Option<String>,
    pub moderation: Option<String>,
    pub semantic_similarity: Option<f64>,
    pub closest_similar: Option<String>,
    pub semantically_similar_count: u32,
    pub relevance_score: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LanguageErrorKind {
    Spelling,
    Grammar,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanguageError {
    pub kind: LanguageErrorKind,
    pub rule_id: String,
    pub text: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// Page area where the error appeared: `"Title"`, `"Meta Description"`, or `"Content"`.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Page {
    // identity
    pub address: String,
    pub url_encoded_address: String,
    pub final_url: Option<String>,
    pub content_type: Option<String>,
    pub kind: ContentKind,
    pub discovery: Discovery,
    pub is_internal: bool,
    pub crawl_depth: i32,
    pub folder_depth: i32,
    pub crawl_timestamp: String,
    pub matched_robots_line: Option<String>,
    // response
    pub status_code: i32,
    pub status: String,
    pub http_version: Option<String>,
    pub size_bytes: Option<u64>,
    pub transferred_bytes: Option<u64>,
    pub response_time_ms: Option<u64>,
    pub last_modified: Option<String>,
    pub http_headers: Vec<(String, String)>,
    pub cookies: Vec<String>,
    // indexability
    pub indexability: Indexability,
    pub indexability_status: Option<String>,
    pub follow: bool,
    // seo elements
    pub titles: Vec<String>,
    pub title_width: Option<u32>,
    pub title_occurrences: u32,
    pub title_outside_head: bool,
    pub meta_descriptions: Vec<String>,
    pub meta_description_width: Option<u32>,
    pub description_occurrences: u32,
    pub description_outside_head: bool,
    pub meta_keywords: Vec<String>,
    pub h1: Vec<String>,
    pub h2: Vec<String>,
    pub h1_occurrences: u32,
    pub h2_occurrences: u32,
    pub h1_alt_text: bool,
    pub h1_non_sequential: bool,
    pub h2_non_sequential: bool,
    pub heading_sequence: Vec<String>,
    pub meta_robots: Vec<String>,
    pub meta_robots_outside_head: bool,
    pub x_robots: Vec<String>,
    pub canonical_html: Vec<String>,
    pub canonical_http: Vec<String>,
    pub canonical_is_relative: bool,
    pub canonical_outside_head: bool,
    pub canonical_invalid_attributes: bool,
    pub amphtml: Vec<String>,
    pub hreflang: Vec<HreflangEntry>,
    pub hreflang_outside_head: bool,
    pub rel_next: Vec<String>,
    pub rel_prev: Vec<String>,
    pub mobile_alternate: Vec<String>,
    pub meta_refresh: Option<String>,
    pub html_lang: Option<String>,
    pub meta_fragment_tag: bool,
    pub viewport: Option<String>,
    pub social: SocialMeta,
    // structured data
    pub structured_data_types: Vec<String>,
    pub structured_data_raw: Vec<String>,
    pub sd_parse_errors: u32,
    pub sd_schema_errors: Vec<String>,
    pub sd_schema_warnings: Vec<String>,
    pub sd_google_errors: Vec<String>,
    pub sd_google_warnings: Vec<String>,
    pub sd_microdata: Vec<(String, Vec<String>)>,
    pub sd_google_features: Vec<String>,
    /// Whether the page carried RDFa (`typeof`).
    pub sd_rdfa: bool,
    // content
    pub word_count: Option<u32>,
    pub text_ratio: Option<f64>,
    pub readability: Option<f64>,
    pub sentences: Option<u32>,
    pub words_per_sentence: Option<f64>,
    pub hash: Option<String>,
    /// 256-bit MinHash fingerprint of the content area, used for near duplicates.
    pub near_dup_hash: Option<Vec<u8>>,
    pub bookmarks: Vec<String>,
    pub in_sitemap: bool,
    pub sitemap_count: u32,
    pub hreflang_return_links: Vec<String>,
    pub lorem_ipsum_count: u32,
    #[serde(default)]
    pub spelling_errors: Option<u32>,
    #[serde(default)]
    pub grammar_errors: Option<u32>,
    #[serde(default)]
    pub total_language_errors: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub language_errors: Vec<LanguageError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_check_error: Option<String>,
    pub language: Option<String>,
    // links
    pub unique_inlinks: u32,
    pub unique_js_inlinks: u32,
    pub unique_outlinks: u32,
    pub unique_js_outlinks: u32,
    pub external_outlinks: u32,
    pub unique_external_outlinks: u32,
    pub unique_external_js_outlinks: u32,
    pub link_score: f64,
    pub inlink_pct: f64,
    pub segments: Vec<String>,
    // redirects
    pub redirect_url: Option<String>,
    pub redirect_type: Option<String>,
    pub redirect_chain: Vec<String>,
    // security
    pub is_https: bool,
    pub mixed_content: bool,
    pub insecure_form_url: bool,
    pub unsafe_cross_origin_links: u32,
    pub protocol_relative_links: u32,
    pub missing_hsts: bool,
    pub missing_csp: bool,
    pub missing_x_content_type: bool,
    pub missing_x_frame: bool,
    pub missing_referrer_policy: bool,
    // html structure
    pub missing_head: bool,
    pub multiple_heads: bool,
    pub head_not_first: bool,
    pub missing_body: bool,
    pub multiple_bodies: bool,
    pub invalid_head_elements: Vec<String>,
    // counts
    pub images_count: u32,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub carbon_grams: Option<f64>,
    pub carbon_rating: Option<String>,
    pub background_images: u32,
    /// Background image URLs from `style` attributes and `<style>` blocks.
    pub background_image_urls: Vec<String>,
    pub has_object_embed: bool,
    pub doctype_ok: bool,
    pub html_amp_attr: bool,
    pub has_amp_script: bool,
    pub has_amp_boilerplate: bool,
    pub has_meta_charset: bool,
    pub amp_disallowed: Vec<String>,
    pub js_count: u32,
    pub css_count: u32,
    pub forms_count: u32,
    pub empty_anchor_tags: u32,
    pub iframe_count: u32,
    pub iframes_missing_title: u32,
    pub iframe_titles: Vec<String>,
    pub has_js_links: bool,
    pub has_js_content: bool,
    // duplicates
    pub near_duplicate_similarity: Option<u32>,
    pub closest_near_duplicate: Option<String>,
    pub near_duplicates_count: u32,
    // rendering / external data
    pub js: Option<JsInfo>,
    pub psi: Option<PsiRow>,
    pub ai: Option<AiRow>,
    /// axe-core rule id -> offending selectors (accessibility tab).
    pub axe: BTreeMap<String, Vec<String>>,
    // extracted data
    pub images: Vec<ImageRow>,
    pub forms: Vec<FormInfo>,
    pub pdf: Option<PdfInfo>,
    /// The text read out of a PDF body, filled when `storePDF` is on.
    pub pdf_text: Option<String>,
    /// Hyperlinks found inside a PDF, filled when `extractPDFLinks` is on. They are carried on
    /// the page because the extractor runs where the page is built, while queuing happens later.
    #[serde(default)]
    pub pdf_links: Vec<crate::pdf::PdfLink>,
    pub extraction: BTreeMap<String, String>,
    pub custom_search_counts: BTreeMap<String, u32>,
    pub custom_js: BTreeMap<String, String>,
    pub html: Option<String>,
    pub rendered_html: Option<String>,
    // computed
    pub issues: Vec<String>,
    pub issue_priority_top: Option<String>,
}

impl Page {
    pub fn new(address: &str) -> Self {
        Page {
            address: address.to_string(),
            url_encoded_address: address.to_string(),
            final_url: None,
            content_type: None,
            kind: ContentKind::Unknown,
            discovery: Discovery::Start,
            is_internal: true,
            crawl_depth: 0,
            folder_depth: 0,
            crawl_timestamp: String::new(),
            matched_robots_line: None,
            status_code: 0,
            status: "No Response".into(),
            http_version: None,
            size_bytes: None,
            transferred_bytes: None,
            response_time_ms: None,
            last_modified: None,
            http_headers: Vec::new(),
            cookies: Vec::new(),
            indexability: Indexability::Unknown,
            indexability_status: None,
            follow: true,
            titles: Vec::new(),
            title_width: None,
            title_occurrences: 0,
            title_outside_head: false,
            meta_descriptions: Vec::new(),
            meta_description_width: None,
            description_occurrences: 0,
            description_outside_head: false,
            meta_keywords: Vec::new(),
            h1: Vec::new(),
            h2: Vec::new(),
            h1_occurrences: 0,
            h2_occurrences: 0,
            h1_alt_text: false,
            h1_non_sequential: false,
            h2_non_sequential: false,
            heading_sequence: Vec::new(),
            meta_robots: Vec::new(),
            meta_robots_outside_head: false,
            x_robots: Vec::new(),
            canonical_html: Vec::new(),
            canonical_http: Vec::new(),
            canonical_is_relative: false,
            canonical_outside_head: false,
            canonical_invalid_attributes: false,
            amphtml: Vec::new(),
            hreflang: Vec::new(),
            hreflang_outside_head: false,
            rel_next: Vec::new(),
            rel_prev: Vec::new(),
            mobile_alternate: Vec::new(),
            meta_refresh: None,
            html_lang: None,
            meta_fragment_tag: false,
            viewport: None,
            social: SocialMeta::default(),
            structured_data_types: Vec::new(),
            structured_data_raw: Vec::new(),
            sd_parse_errors: 0,
            sd_schema_errors: Vec::new(),
            sd_schema_warnings: Vec::new(),
            sd_google_errors: Vec::new(),
            sd_google_warnings: Vec::new(),
            sd_microdata: Vec::new(),
            sd_google_features: Vec::new(),
            sd_rdfa: false,
            word_count: None,
            text_ratio: None,
            readability: None,
            sentences: None,
            words_per_sentence: None,
            hash: None,
            near_dup_hash: None,
            bookmarks: Vec::new(),
            in_sitemap: false,
            sitemap_count: 0,
            hreflang_return_links: Vec::new(),
            lorem_ipsum_count: 0,
            spelling_errors: None,
            grammar_errors: None,
            total_language_errors: None,
            language_errors: Vec::new(),
            language_check_error: None,
            language: None,
            unique_inlinks: 0,
            unique_js_inlinks: 0,
            unique_outlinks: 0,
            unique_js_outlinks: 0,
            external_outlinks: 0,
            unique_external_outlinks: 0,
            unique_external_js_outlinks: 0,
            link_score: 0.0,
            inlink_pct: 0.0,
            segments: Vec::new(),
            redirect_url: None,
            redirect_type: None,
            redirect_chain: Vec::new(),
            is_https: address.starts_with("https://"),
            mixed_content: false,
            insecure_form_url: false,
            unsafe_cross_origin_links: 0,
            protocol_relative_links: 0,
            missing_hsts: false,
            missing_csp: false,
            missing_x_content_type: false,
            missing_x_frame: false,
            missing_referrer_policy: false,
            missing_head: false,
            multiple_heads: false,
            head_not_first: false,
            missing_body: false,
            multiple_bodies: false,
            invalid_head_elements: Vec::new(),
            images_count: 0,
            image_width: None,
            image_height: None,
            carbon_grams: None,
            carbon_rating: None,
            background_images: 0,
            background_image_urls: Vec::new(),
            has_object_embed: false,
            doctype_ok: true,
            html_amp_attr: false,
            has_amp_script: false,
            has_amp_boilerplate: false,
            has_meta_charset: false,
            amp_disallowed: Vec::new(),
            js_count: 0,
            css_count: 0,
            forms_count: 0,
            empty_anchor_tags: 0,
            iframe_count: 0,
            iframes_missing_title: 0,
            iframe_titles: Vec::new(),
            has_js_links: false,
            has_js_content: false,
            near_duplicate_similarity: None,
            closest_near_duplicate: None,
            near_duplicates_count: 0,
            js: None,
            psi: None,
            ai: None,
            axe: BTreeMap::new(),
            images: Vec::new(),
            forms: Vec::new(),
            pdf: None,
            pdf_text: None,
            pdf_links: Vec::new(),
            extraction: BTreeMap::new(),
            custom_search_counts: BTreeMap::new(),
            custom_js: BTreeMap::new(),
            html: None,
            rendered_html: None,
            issues: Vec::new(),
            issue_priority_top: None,
        }
    }

    pub fn title(&self) -> Option<&str> {
        self.titles.first().map(|s| s.as_str())
    }

    pub fn canonical(&self) -> Option<&str> {
        self.canonical_html
            .first()
            .or_else(|| self.canonical_http.first())
            .map(|s| s.as_str())
    }

    pub fn is_html_2xx(&self) -> bool {
        self.kind == ContentKind::Html && (200..300).contains(&self.status_code)
    }

    pub fn effective_status(&self) -> String {
        if self.status_code == 0 {
            "No Response".into()
        } else {
            format!("{} ({})", self.status, self.status_code)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LinkRow {
    pub from: String,
    pub to: String,
    pub link_type: String,
    pub anchor: Option<String>,
    pub alt: Option<String>,
    pub rel: Option<String>,
    pub target: Option<String>,
    pub follow: bool,
    pub is_internal: bool,
    pub is_javascript: bool,
    pub position: String,
    /// The `#fragment` of the original href, kept because `normalize` strips it.
    pub fragment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SitemapRow {
    pub url: String,
    pub is_index: bool,
    pub is_external: bool,
    pub status_code: i32,
    pub urls_count: u32,
    pub images_count: u32,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub carbon_grams: Option<f64>,
    pub carbon_rating: Option<String>,
    pub background_images: u32,
    pub has_object_embed: bool,
    pub doctype_ok: bool,
    pub html_amp_attr: bool,
    pub has_amp_script: bool,
    pub has_amp_boilerplate: bool,
    pub has_meta_charset: bool,
    pub amp_disallowed: Vec<String>,
    pub size_bytes: u64,
    pub last_modified: Option<String>,
    pub over_url_limit: bool,
    pub over_size_limit: bool,
    pub invalid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CrawlMeta {
    pub id: i64,
    pub name: String,
    pub project: String,
    pub mode: String,
    pub start_urls: Vec<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub duration_ms: u64,
    pub urls_encountered: u32,
    pub urls_crawled: u32,
    pub internal_urls: u32,
    pub external_urls: u32,
    pub indexable_urls: u32,
    pub non_indexable_urls: u32,
    pub blocked_internal: u32,
    pub blocked_external: u32,
    pub total_size_bytes: u64,
    pub viewport: String,
    pub config: serde_json::Value,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Crawl {
    pub meta: CrawlMeta,
    pub pages: Vec<Page>,
    pub links: Vec<LinkRow>,
    pub sitemaps: Vec<SitemapRow>,
    #[serde(default)]
    pub sitemap_locations: BTreeMap<String, u32>,
    pub errors: Vec<String>,
}

impl Crawl {
    pub fn by_url(&self, url: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.address == url)
    }

    pub fn by_url_mut(&mut self, url: &str) -> Option<&mut Page> {
        self.pages.iter_mut().find(|p| p.address == url)
    }

    pub fn internal(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().filter(|p| p.is_internal)
    }

    pub fn html_pages(&self) -> impl Iterator<Item = &Page> {
        self.pages
            .iter()
            .filter(|p| p.kind == ContentKind::Html && p.is_internal)
    }

    /// Issue filter key -> number of URLs carrying it (only real issues, never the
    /// tab/response-code filters that also live in `issues`).
    pub fn issue_counts(&self) -> BTreeMap<String, u32> {
        let mut out: BTreeMap<String, u32> = BTreeMap::new();
        for p in &self.pages {
            for i in &p.issues {
                if crate::spec::issue(i).is_some() {
                    *out.entry(i.clone()).or_insert(0) += 1;
                }
            }
        }
        // sitemap-level issues (the "URLs" are sitemaps)
        for s in &self.sitemaps {
            if s.over_url_limit {
                *out.entry("SITEMAPS_OVER_50K_URLS".to_string()).or_insert(0) += 1;
            }
            if s.over_size_limit {
                *out.entry("SITEMAPS_OVER_50_MB".to_string()).or_insert(0) += 1;
            }
        }
        out
    }

    /// Issue filter key -> number of URLs carrying it, respecting `cfg.issue_overrides`:
    /// disabled issues are omitted from summaries and reports while remaining in tab filters.
    pub fn issue_counts_for(&self, cfg: &crate::config::SpiderConfig) -> BTreeMap<String, u32> {
        let mut counts = self.issue_counts();
        if !cfg.issue_overrides.is_empty() {
            counts.retain(|k, _| !cfg.issue_disabled(k));
        }
        counts
    }

    /// Every filter key -> number of URLs, stats included (tab exports use this).
    pub fn filter_counts(&self) -> BTreeMap<String, u32> {
        let mut out: BTreeMap<String, u32> = BTreeMap::new();
        for p in &self.pages {
            for i in &p.issues {
                *out.entry(i.clone()).or_insert(0) += 1;
            }
        }
        out
    }

    /// Filter memberships (tab filter keys from `spec/filters.json`) -> URLs.
    pub fn filter_urls(&self, filter_key: &str) -> Vec<&Page> {
        self.pages
            .iter()
            .filter(|p| p.issues.iter().any(|i| i == filter_key))
            .collect()
    }

    /// First spelling/grammar check failure recorded on any page or in `crawl.errors`, if any.
    pub fn language_check_failure(&self) -> Option<String> {
        if let Some(page) = self.pages.iter().find(|p| p.language_check_error.is_some()) {
            return Some(format!(
                "{}: {}",
                page.address,
                page.language_check_error.as_deref().unwrap_or_default()
            ));
        }
        self.errors
            .iter()
            .find(|e| e.starts_with("spelling/grammar:"))
            .cloned()
    }

    pub fn recompute_inlink_percentages(&mut self) {
        let total: u32 = self
            .pages
            .iter()
            .filter(|p| p.is_internal && p.kind == ContentKind::Html)
            .map(|p| p.unique_inlinks)
            .sum();
        if total > 0 {
            for p in &mut self.pages {
                p.inlink_pct = (p.unique_inlinks as f64 / total as f64) * 100.0;
            }
        }
    }
}
