# MCP server

`sf-mcp` exposes crawl data to AI agents. Tool names, arguments and semantics mirror the
SEO Spider 25.2.0 inbuilt MCP server; six extras are added for agent ergonomics.

## Transports

```sh
# stdio (Claude Code, Codex, Cursor, Gemini CLI, OpenCode)
sf-mcp --transport stdio --allowed-directory ~/audits

# streamable HTTP (POST JSON-RPC to /mcp, GET /mcp for server info, GET /health)
sf-mcp --transport http --port 11435 --allowed-directory ~/audits
```

Client config:

```json
{
  "mcpServers": {
    "seo-spider": {
      "command": "/absolute/path/to/sf-mcp",
      "args": ["--transport", "stdio", "--allowed-directory", "/Users/me/audits"]
    }
  }
}
```

## Protocol

JSON-RPC 2.0, protocol version `2024-11-05`. Supported methods: `initialize`,
`notifications/initialized`, `ping`, `tools/list`, `tools/call`, `resources/list`,
`prompts/list`. stdio is newline-delimited JSON; HTTP returns the JSON-RPC response body.

```sh
printf '%s\n' \
 '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
 '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
 '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"sf_crawl","arguments":{"url":"https://example.com/"}}}' \
 | sf-mcp --transport stdio
```

## Tool map

| Intent | Tools |
|---|---|
| Start work | `sf_crawl`, `sf_crawl_from_list`, `sf_set_crawl_mode`, `sf_crawl_progress`, `sf_pause_crawl`, `sf_resume_crawl`, `sf_cancel_task`, `sf_task_status` |
| Existing crawls | `sf_list_crawls`, `sf_load_crawl`, `sf_clear_crawl`, `sf_crawl_summary` |
| Read a URL | `sf_url_info`, `sf_url_links`, `sf_url_content`, `sf_get_url_screenshot` |
| Query | `sf_query` (`[Column] CONTAINS "x" AND [Other] > 3`), `sf_list_segment_query_columns` |
| Vocabularies | `sf_list_issue_filter_keys`, `sf_list_filters_for_seo_element`, `sf_list_fields_for_seo_element_filter`, `sf_list_config_categories`, `sf_get_config_sub_schema`, `sf_list_reports`, `sf_list_bulk_exports`, `sf_list_ai_prompt_targets` |
| Export | `sf_export_crawl`, `sf_export_seo_element_urls`, `sf_generate_bulk_export`, `sf_bulk_export_page_content`, `sf_export_embeddings` |
| Report | `sf_generate_report`, `sf_report_html`, `sf_brief` |
| Config | `sf_get_config_spider`, `sf_set_config_spider` |
| APIs | `sf_list_api_connections`, `sf_connect_api`, `sf_disconnect_api`, `sf_psi_analyze`, `sf_semantic_search` |
| Files | `sf_allowed_base_directory`, `sf_create_directory`, `sf_list_directories`, `sf_read_text_file`, `sf_write_text_file` |
| Misc | `sf_open_url_in_browser`, `sf_run_node_script`, `sf_npm_install`, `sf_check_faq_before_answering` |

Full argument lists: `skill/references/mcp-tools.md` or `sf spec mcp`.

## Recommended agent loop

```mermaid
sequenceDiagram
  participant A as Agent
  participant M as sf-mcp
  participant S as Crawl store
  A->>M: sf_crawl {url}
  loop until done
    A->>M: sf_crawl_progress
  end
  A->>M: sf_crawl_summary
  A->>M: sf_brief
  A->>M: sf_query [Indexability] = "Non-Indexable"
  A->>M: sf_url_links {url, links_direction: "inlinks"}
  A->>M: sf_export_seo_element_urls {seo_element: "Page Titles", filter_name: "Duplicate"}
  Note over A,M: the export runs in the background; poll until it succeeds
  loop until status is succeeded
    A->>M: sf_task_status
  end
  A->>M: sf_report_html {output_path: "audit.html"}
  M->>S: read/write crawl, exports, report
```

## Security

- Every path argument is resolved inside `--allowed-directory` and rejected otherwise.
- The server never accepts API keys over MCP; credentials come from the configuration file
  or the environment (`PSI_API_KEY`, `OPENAI_API_KEY`, `GSC_ACCESS_TOKEN`, …).
- `sf_run_node_script` and `sf_npm_install` execute local processes inside the allowed
  directory; do not expose the HTTP transport to untrusted networks.
- The HTTP transport binds `127.0.0.1` only.
