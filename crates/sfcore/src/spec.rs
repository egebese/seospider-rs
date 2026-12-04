//! The reverse-engineered specification, extracted from the Screaming Frog SEO Spider
//! 25.2.0 distribution (`translations/SeoSpider_en.properties`, the `SeoElementFilterKey`
//! enum and the `au.a` issue registry). Everything the tool exposes — tabs, filters,
//! issue severities and priorities, report names, columns, link types, CLI help and the
//! MCP tool surface — is read from these files at build time, so the port cannot silently
//! drift from the original's vocabulary.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const FILTERS_JSON: &str = include_str!("../../../spec/filters.json");
pub const ISSUE_REGISTRY_JSON: &str = include_str!("../../../spec/issue_registry.json");
pub const ISSUES_JSON: &str = include_str!("../../../spec/issues.json");
pub const TABS_JSON: &str = include_str!("../../../spec/tabs.json");
pub const REPORTS_JSON: &str = include_str!("../../../spec/reports.json");
pub const COLUMNS_JSON: &str = include_str!("../../../spec/columns.json");
pub const LINK_TYPES_JSON: &str = include_str!("../../../spec/link_types.json");
pub const MCP_TOOLS_JSON: &str = include_str!("../../../spec/mcp_tools.json");
pub const CLI_JSON: &str = include_str!("../../../spec/cli.json");
pub const CONFIG_JSON: &str = include_str!("../../../spec/config.json");
pub const AXE_RULES_JSON: &str = include_str!("../../../spec/axe_rules.json");
pub const REPORT_LAYOUTS_JSON: &str = include_str!("../../../spec/report_layouts.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueInfo {
    #[serde(rename = "type")]
    pub severity: String,
    pub priority: String,
    #[serde(default)]
    pub description_key: String,
    #[serde(default)]
    pub tip_key: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tip: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterSpec {
    pub filter_key: String,
    pub tab: String,
    pub tab_enum: String,
    pub idx: i32,
    pub label_key: String,
    pub label: String,
    pub kind: String,
    pub stat: String,
    #[serde(default)]
    pub issue: Option<IssueInfo>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedIssue {
    pub filter_key: String,
    pub tab: String,
    pub label: String,
    #[serde(rename = "type")]
    pub severity: String,
    pub priority: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tip: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabFilter {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSpec {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub filters: Vec<TabFilter>,
    /// The columns this tab registers, extracted from the shipped tab classes
    /// (`uk.co.screamingfrog.seospider.q.a.*`, each `new <column>()` in its registration
    /// chain). Empty for tabs whose column list the extractor could not recover.
    #[serde(default)]
    pub columns: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReportSpec {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub properties: BTreeMap<String, McpProperty>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct McpProperty {
    #[serde(rename = "type")]
    pub prop_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CliSpec {
    pub key: String,
    pub text: String,
}

pub static FILTERS: LazyLock<Vec<FilterSpec>> =
    LazyLock::new(|| serde_json::from_str(FILTERS_JSON).expect("filters.json"));
pub static ISSUE_REGISTRY: LazyLock<Vec<ResolvedIssue>> =
    LazyLock::new(|| serde_json::from_str(ISSUE_REGISTRY_JSON).expect("issue_registry.json"));
pub static ISSUE_TEXTS: LazyLock<BTreeMap<String, BTreeMap<String, String>>> =
    LazyLock::new(|| serde_json::from_str(ISSUES_JSON).expect("issues.json"));
pub static TABS: LazyLock<Vec<TabSpec>> =
    LazyLock::new(|| serde_json::from_str(TABS_JSON).expect("tabs.json"));
pub static REPORTS: LazyLock<Vec<ReportSpec>> =
    LazyLock::new(|| serde_json::from_str(REPORTS_JSON).expect("reports.json"));
pub static COLUMNS: LazyLock<Vec<String>> =
    LazyLock::new(|| serde_json::from_str(COLUMNS_JSON).expect("columns.json"));
pub static LINK_TYPES: LazyLock<Vec<TabFilter>> =
    LazyLock::new(|| serde_json::from_str(LINK_TYPES_JSON).expect("link_types.json"));
pub static MCP_TOOLS: LazyLock<Vec<McpToolSpec>> =
    LazyLock::new(|| serde_json::from_str(MCP_TOOLS_JSON).expect("mcp_tools.json"));
pub static CLI: LazyLock<Vec<CliSpec>> =
    LazyLock::new(|| serde_json::from_str(CLI_JSON).expect("cli.json"));
pub static CONFIG_SCHEMA: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(CONFIG_JSON).expect("config.json"));

pub fn tabs() -> &'static [TabSpec] {
    &TABS
}

pub fn tab(name: &str) -> Option<&'static TabSpec> {
    TABS.iter().find(|t| t.name == name)
}

pub fn filters_for_tab(tab: &str) -> Vec<&'static FilterSpec> {
    let mut v: Vec<&FilterSpec> = FILTERS.iter().filter(|f| f.tab == tab).collect();
    v.sort_by_key(|f| f.idx);
    v
}

pub fn filter_by_label_key(label_key: &str) -> Option<&'static FilterSpec> {
    FILTERS
        .iter()
        .find(|f| f.label_key.eq_ignore_ascii_case(label_key))
}

pub fn filter(key: &str) -> Option<&'static FilterSpec> {
    FILTERS.iter().find(|f| f.filter_key == key)
}

/// Every configuration key the distribution's own config classes declare.
///
/// Taken from the `@JsonProperty` names in `seo.spider.config`, so it is the authority for what a
/// saved profile may contain. A key absent from this list and from the CLI help is invented.
pub static CONFIG_KEYS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let spec: serde_json::Value = serde_json::from_str(CONFIG_JSON).expect("config.json parses");
    let mut keys: Vec<String> = spec
        .as_object()
        .map(|classes| {
            classes
                .values()
                .filter_map(|v| v.as_array())
                .flatten()
                .filter_map(|e| e.get("key").and_then(|k| k.as_str()))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    keys.sort();
    keys.dedup();
    keys
});

pub fn issue(filter_key: &str) -> Option<&'static ResolvedIssue> {
    ISSUE_REGISTRY.iter().find(|i| i.filter_key == filter_key)
}

/// Every issue (not stat) filter, tab by tab, in the Spider's order.
pub fn issues() -> Vec<&'static ResolvedIssue> {
    let mut out: Vec<&ResolvedIssue> = ISSUE_REGISTRY.iter().collect();
    out.sort_by(|a, b| {
        let ai = filter(&a.filter_key).map(|f| f.idx).unwrap_or(0);
        let bi = filter(&b.filter_key).map(|f| f.idx).unwrap_or(0);
        (a.tab.as_str(), ai).cmp(&(b.tab.as_str(), bi))
    });
    out
}

/// Issue filter keys grouped by tab.
pub fn issue_keys_by_tab() -> BTreeMap<String, Vec<&'static ResolvedIssue>> {
    let mut map: BTreeMap<String, Vec<&ResolvedIssue>> = BTreeMap::new();
    for i in issues() {
        map.entry(i.tab.clone()).or_default().push(i);
    }
    map
}

pub fn columns() -> &'static [String] {
    &COLUMNS
}

pub fn link_types() -> &'static [TabFilter] {
    &LINK_TYPES
}

pub fn mcp_tools() -> &'static [McpToolSpec] {
    &MCP_TOOLS
}

pub fn cli_options() -> &'static [CliSpec] {
    &CLI
}

pub fn config_schema() -> &'static serde_json::Value {
    &CONFIG_SCHEMA
}

/// A filter label with `{0}` placeholders filled from the configuration, the way the
/// Spider's UI shows "Over 60 Characters".
pub fn issue_label(key: &str, cfg: Option<&crate::config::SpiderConfig>) -> String {
    let label = filter_label(key);
    if !label.contains("{0}") {
        return label;
    }
    let Some(cfg) = cfg else {
        return label.replace("{0}", "X");
    };
    let value = match key {
        "TITLE_OVER_X_CHARACTERS" => crate::content::thresholds::MAX_TITLE_CHARS,
        "TITLE_BELOW_X_CHARACTERS" => crate::content::thresholds::MIN_TITLE_CHARS,
        "TITLE_OVER_X_PIXELS" => crate::content::thresholds::MAX_TITLE_PIXELS,
        "TITLE_BELOW_X_PIXELS" => crate::content::thresholds::MAX_TITLE_PIXELS / 2,
        "META_DESCRIPTON_OVER_X_CHARACTERS" => crate::content::thresholds::MAX_DESCRIPTION_CHARS,
        "META_DESCRIPTON_BELOW_X_CHARACTERS" => crate::content::thresholds::MIN_DESCRIPTION_CHARS,
        "META_DESCRIPTON_OVER_X_PIXELS" => crate::content::thresholds::MAX_DESCRIPTION_PIXELS,
        "META_DESCRIPTON_BELOW_X_PIXELS" => crate::content::thresholds::MAX_DESCRIPTION_PIXELS / 2,
        "H1_OVER_X_CHARACTERS" => crate::content::thresholds::MAX_H1_CHARS,
        "H2_OVER_X_CHARACTERS" => crate::content::thresholds::MAX_H2_CHARS,
        "IMAGES_OVER_X_KB" => crate::content::thresholds::MAX_IMAGE_KB as u32,
        "IMAGES_ALT_TEXT_OVER_X_CHARACTERS" => crate::content::thresholds::MAX_ALT_TEXT_CHARS,
        "URL_OVER_X_CHARACTERS" => cfg.max_url_length_chars,
        "VALIDATION_DOCUMENT_OVER_X_MB" => crate::content::thresholds::MAX_DOCUMENT_MB,
        "VALIDATION_RESOURCE_OVER_X_MB" => crate::content::thresholds::MAX_RESOURCE_MB,
        "LINKS_HIGH_CRAWL_DEPTH" => cfg.high_crawl_depth,
        "GA_HIGH_BOUNCE_RATE" => 70,
        _ => 0,
    };
    label.replace("{0}", &value.to_string())
}

/// Short human label for a filter key (falls back to the key itself).
pub fn filter_label(filter_key: &str) -> String {
    filter(filter_key)
        .map(|f| f.label.clone())
        .or_else(|| issue(filter_key).map(|i| i.label.clone()))
        .unwrap_or_else(|| filter_key.to_string())
}

pub fn tab_title(tab_name: &str) -> String {
    tab(tab_name)
        .map(|t| t.title.clone())
        .unwrap_or_else(|| tab_name.to_string())
}

/// Maps a content kind + link kind to the `Internal` tab's content type filters.
pub fn content_filter_for(kind: crate::model::ContentKind) -> &'static str {
    match kind {
        crate::model::ContentKind::Html => "INTERNAL_HTML",
        crate::model::ContentKind::Css => "INTERNAL_CSS",
        crate::model::ContentKind::JavaScript => "INTERNAL_JAVASCRIPT",
        crate::model::ContentKind::Image => "INTERNAL_IMAGES",
        crate::model::ContentKind::Pdf => "INTERNAL_PDF",
        crate::model::ContentKind::Xml => "INTERNAL_XML",
        crate::model::ContentKind::Media => "INTERNAL_MEDIA",
        crate::model::ContentKind::Font => "INTERNAL_FONTS",
        crate::model::ContentKind::Plugin => "INTERNAL_PLUGINS",
        crate::model::ContentKind::Other => "INTERNAL_OTHER",
        crate::model::ContentKind::Unknown => "INTERNAL_UNKNOWN",
    }
}

pub fn spec_summary() -> serde_json::Value {
    let axe = serde_json::from_str::<Vec<serde_json::Value>>(AXE_RULES_JSON)
        .map(|v| v.len())
        .unwrap_or(0);
    let report_layouts =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(REPORT_LAYOUTS_JSON)
            .map(|m| m.len())
            .unwrap_or(0);
    serde_json::json!({
        "source": "Screaming Frog SEO Spider 25.2.0",
        "tabs": TABS.len(),
        "filters": FILTERS.len(),
        "issues": ISSUE_REGISTRY.len(),
        "issueTexts": ISSUE_TEXTS.len(),
        "reports": REPORTS.len(),
        "columns": COLUMNS.len(),
        "linkTypes": LINK_TYPES.len(),
        "mcpTools": MCP_TOOLS.len(),
        "cliOptions": CLI.len(),
        "axeRules": axe,
        "reportLayouts": report_layouts,
    })
}
