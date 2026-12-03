//! Parity gate: every command line option the original Screaming Frog SEO Spider 25.2.0
//! advertises must exist here, and the extracted spec counts must match the binary.

use std::process::Command;

const ORIGINAL_HELP: &str = include_str!("../../../docs/original-cli-help.txt");

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_sf")
}

#[test]
fn every_original_cli_flag_exists() {
    let help = Command::new(binary())
        .arg("--help")
        .output()
        .expect("run sf --help");
    let ours = String::from_utf8_lossy(&help.stdout).to_string();
    assert!(
        help.status.success(),
        "sf --help failed: {}",
        String::from_utf8_lossy(&help.stderr)
    );

    let mut missing: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for token in ORIGINAL_HELP.split_whitespace() {
        let cleaned: String = token
            .split([',', '='])
            .next()
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if let Some(flag) = (!cleaned.is_empty()).then_some(cleaned) {
            if flag.starts_with("--") && flag.len() > 2 && !seen.contains(&flag) {
                seen.push(flag.clone());
                if !ours.contains(&flag) {
                    missing.push(flag.clone());
                }
            }
        }
    }
    assert!(
        seen.len() >= 50,
        "parsed only {} flags from the original help",
        seen.len()
    );
    assert!(
        missing.is_empty(),
        "flags missing from `sf --help`: {missing:?}"
    );
}

#[test]
fn spec_counts_match_the_extraction() {
    let out = Command::new(binary())
        .args(["spec", "summary"])
        .output()
        .expect("run sf spec summary");
    assert!(out.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("spec summary is JSON");
    assert_eq!(value["tabs"], 35);
    assert_eq!(value["filters"], 1205);
    assert_eq!(value["issues"], 351);
    assert_eq!(value["reports"], 62);
    assert_eq!(value["axeRules"], 95);
    assert_eq!(value["reportLayouts"], 40);
    assert_eq!(value["columns"], 108);
    assert_eq!(value["linkTypes"], 31);
}

#[test]
fn mcp_tool_surface_includes_every_original_tool() {
    let out = Command::new(binary())
        .args(["spec", "mcp"])
        .output()
        .expect("run sf spec mcp");
    let text = String::from_utf8_lossy(&out.stdout);
    // The original's 44 tool names, as extracted from the jar.
    let expected = [
        "sf_allowed_base_directory",
        "sf_bulk_export_page_content",
        "sf_cancel_task",
        "sf_check_faq_before_answering",
        "sf_clear_crawl",
        "sf_connect_api",
        "sf_crawl",
        "sf_crawl_from_list",
        "sf_crawl_progress",
        "sf_create_directory",
        "sf_disconnect_api",
        "sf_export_crawl",
        "sf_export_embeddings",
        "sf_export_seo_element_urls",
        "sf_generate_bulk_export",
        "sf_generate_report",
        "sf_get_config_spider",
        "sf_get_config_sub_schema",
        "sf_get_url_screenshot",
        "sf_list_ai_prompt_targets",
        "sf_list_api_connections",
        "sf_list_bulk_exports",
        "sf_list_config_categories",
        "sf_list_crawls",
        "sf_list_directories",
        "sf_list_fields_for_seo_element_filter",
        "sf_list_filters_for_seo_element",
        "sf_list_issue_filter_keys",
        "sf_list_reports",
        "sf_list_segment_query_columns",
        "sf_load_crawl",
        "sf_npm_install",
        "sf_open_url_in_browser",
        "sf_pause_crawl",
        "sf_read_text_file",
        "sf_resume_crawl",
        "sf_run_node_script",
        "sf_set_config_spider",
        "sf_set_crawl_mode",
        "sf_task_status",
        "sf_url_content",
        "sf_url_info",
        "sf_url_links",
        "sf_write_text_file",
    ];
    for tool in expected {
        assert!(text.contains(tool), "tool missing from sf spec mcp: {tool}");
    }
}
