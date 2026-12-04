---
name: seo-spider
description: Crawl a website and analyse every SEO element like Screaming Frog SEO Spider (page titles, meta descriptions, headings, canonicals, hreflang, directives, images, links, pagination, security, structured data, sitemaps, content quality, PageSpeed, AI). Use for SEO audits, crawl comparisons, orphan/redirect/canonical chain checks, sitemap generation, or when an agent needs per-URL crawl data over MCP. Outputs CSV/XLSX/JSON/NDJSON, a single-file visual report, an AI brief and an MCP server.
---

# SEO Spider (Screaming Frog-compatible crawl analysis)

A Rust crawl engine with the Screaming Frog SEO Spider 25.2.0 vocabulary: 35 tabs, 1205
filter keys, all 351 issue filters (type + priority), 95 axe-core rules, 112 export
columns, 62 report names and 44 MCP tools with the original's names. Works headless, in CI,
and over MCP.

## When to use

- "Audit this site", "why isn't this page indexed", "find broken links / redirect chains /
  canonical chains / orphan pages".
- "Check titles, meta descriptions, H1/H2, hreflang, canonicals, structured data, sitemaps".
- "Compare two crawls and tell me what changed".
- "Give me crawl data as JSON/NDJSON for an LLM", "generate a report for a client".
- "Wire crawl data into my agent" (MCP).

Not for: rendering-heavy SPAs without Chrome installed, or server logs (use log analysis).

## Install / build

```sh
cargo build --release
# binaries: target/release/sf  (CLI)  and  target/release/sf-mcp (MCP server)
```

## The 60-second flow

```sh
# 1. Crawl, export tabs, write the visual report + AI brief (always written)
sf --crawl https://example.com/ --output-folder ./audit \
   --export-tabs "Internal:All,Page Titles:All,Meta Description:All,H1:All,Canonicals:All,Hreflang:All,Links:All,Images:All,Security:All,Response Codes:All,Sitemaps:All" \
   --export-format csv --save-crawl --create-sitemap \
   --bulk-export all_issues,orphan_pages,redirect_chains

# 2. Read the brief (markdown, agent-ready) and open the report
cat audit/brief.md
open audit/report.html        # single file, offline, printable

# 3. Ask questions of the crawl without re-crawling
sf query audit/crawl.json.gz --where-clause '[Indexability] = "Non-Indexable" AND [Unique Inlinks] > 0' --limit 50
sf url  audit/crawl.json.gz https://example.com/pricing --json
```

## Modes

| Mode | Flag | Notes |
|---|---|---|
| Spider | `--crawl <url>` | follows internal links, respects robots.txt, crawls sitemaps |
| List | `--crawl-list urls.txt` | one URL per line, depth 0, still applies every check |
| Sitemap | `--crawl-sitemap <sitemap url>` | `--crawl-sitemap-list` for a file of sitemaps |

Multiple start URLs: repeat `--url`. Limit scope with `--limit`, `--depth`,
`--include`/`--exclude` (regex), `--respect-noindex`, `--ignore-robots`.

## What you get per URL

- **Response**: status code/status, content type, size, transferred bytes, response time,
  HTTP version, headers, cookies, last-modified.
- **Indexability**: Indexable / Non-Indexable with reason (No Response, Redirected,
  Client Error, Server Error, Blocked by robots.txt, Max Page Size Exceeded, noindex,
  Canonicalised, Paginated, Unavailable After, Self Referencing Meta refresh).
- **Elements**: every title/description/H1/H2 (counts, lengths, pixel widths,
  occurrences), meta keywords, meta robots, X-Robots-Tag, canonical (HTML + HTTP),
  hreflang, rel next/prev, amphtml, mobile alternate, Open Graph, X cards, structured
  data types + Google rich-result features, forms, images (alt, title, dimensions,
  status, bytes), PDF properties.
- **Content**: word count, text/code ratio, Flesch readability, sentences, MD5 hash,
  MinHash near-duplicate similarity (byte-exact port of the Spider's minhash 0.5.0), lorem ipsum, spelling/grammar counts, carbon rating.
- **Accessibility**: axe-core violations per rule (`--extract-accessibility`), with the
  offending selectors, in the Accessibility tab and report.
- **Links**: unique inlinks/outlinks (incl. JS), external outlinks, link score, segments.
- **Optional**: rendered HTML + console errors + screenshots (`--render`), PageSpeed
  (`--use-pagespeed`), GSC/GA4 (`--use-google-search-console`, `--use-google-analytics-4`),
  Ahrefs/Moz/Majestic, AI prompts (`--ai-prompt`) and embeddings (`--embeddings`).

## Agent workflows

### 1. Audit and triage
1. Crawl with all tabs (above).
2. Read `brief.md` → it already ranks high-priority issues with counts, examples, fix text
   and a step-by-step plan.
3. Drill into a specific issue: `sf query crawl.json.gz --where-clause '[Page Titles] ...'`
   (any column name works; see `sf spec columns`).
4. For a single URL: `sf url crawl.json.gz <url> --json` shows every field + inlinks.

### 2. Fix and prove it
```sh
sf --crawl https://example.com/ --output-folder ./after --save-crawl
sf --crawl-comparison <beforeDbId> <afterDbId> --output-folder ./diff
# or: sf --project-crawl-comparison "project name" --output-folder ./diff
```
`crawl_comparison.csv` lists New / Missing / Changed with the fields that changed.

### 3. Sitemap and orphan checks
- `--create-sitemap` writes a sitemap of indexable 200 HTML URLs.
- `--bulk-export orphan_pages` lists URLs with zero inlinks (including sitemap-only pages).
- `sf query ... --where-clause '[Sitemap URLs] = "0"'` finds indexable pages missing from
  the sitemap.

### 4. Hreflang / canonical / redirect chains
- `--bulk-export all_hreflang` gives every annotation with target status + indexability.
- `sf query ... --where-clause '[Indexability Status] = "Canonicalised"'`.
- `--bulk-export redirect_chains` and `canonical_chains` (chains longer than 2 hops).

### 5. PageSpeed and Core Web Vitals
```sh
PSI_API_KEY=... sf --crawl https://example.com/ --use-pagespeed --psi-strategy mobile \
  --export-tabs "PageSpeed:All" --bulk-export page_speed_opportunities
```

### 6. AI tab and semantic search
```sh
OPENAI_API_KEY=... sf --crawl https://example.com/ --use-openai \
  --ai-prompt "Classify search intent in one word" --ai-target TEXT --embeddings
sf --semantic-search "refund policy" --load-crawl ./audit/crawl.json.gz
```

## MCP

```sh
sf-mcp --transport stdio                     # for Claude Code / Codex / Cursor
sf-mcp --transport http --port 11435         # POST JSON-RPC to /mcp
```

Register (Claude Code / Codex / Cursor style):

```json
{
  "mcpServers": {
    "seo-spider": {
      "command": "/absolute/path/to/sf-mcp",
      "args": ["--transport", "stdio", "--allowed-directory", "/absolute/path/to/audits"]
    }
  }
}
```

Fast agent loop over MCP:

1. `sf_crawl {url}` → `sf_crawl_progress` until `crawlRunning=false`.
2. `sf_crawl_summary` → KPI shape; `sf_list_issue_filter_keys` for the vocabulary.
3. `sf_brief` → markdown + machine JSON with the plan.
4. `sf_url_info`, `sf_url_links`, `sf_query [Column] OP "value"` for evidence.
5. `sf_export_seo_element_urls` / `sf_generate_bulk_export` → NDJSON for bulk reasoning.
6. `sf_report_html` → the single-file visual report to show a human.

All file tools are confined to `--allowed-directory`.

## Configuration

`sf --config cfg.json` (or `sf_set_config_spider` over MCP) merges a partial JSON document.
Names are the Spider's camelCase keys: `crawlImages`, `respectNoindex`, `maxPageSizeKb`,
`nearDuplicateThreshold`, `customExtraction`, `pagespeed.apiKey`, … Full list:
`sf spec config` or `references/config.md`.

CLI shortcuts for the common ones: `--threads`, `--limit`, `--depth`, `--include`,
`--exclude`, `--user-agent`, `--render`, `--near-duplicates`, `--readability`,
`--respect-noindex`, `--respect-canonicals`.

## Output formats

| Output | Flag | Notes |
|---|---|---|
| Tab exports | `--export-tabs "Tab:Filter,..."` | csv, xlsx, json, ndjson, html |
| Bulk exports | `--bulk-export name,...` | `sf bulk-exports` lists every name |
| Reports | `--save-report crawloverview,...` | `crawloverview` + `--report-format html` = dashboard |
| Custom summary | `--export-custom-summary "Address,Status Code,..."` | any column |
| Crawl file | `--save-crawl` | `crawl.json.gz` + row in `~/.seospider/seospider.db` |
| Sitemap | `--create-sitemap`, `--create-images-sitemap` | indexable URLs only |
| Brief | always written (`brief.md`), `sf brief` | markdown + prompt |
| Report | always written (`report.html`), `sf report` | single-file visual report |

## Verification commands (run these, don't trust claims)

```sh
cargo test --workspace   # unit + behaviour + gates: unit + behavioural fixtures + spec gates
cargo clippy --workspace --all-targets
sf spec summary          # 35 tabs, 1205 filters, 351 issues, 62 reports, 112 columns, 95 axe rules
sf spec mcp              # 44 original tools + 6 extras
sf spec reports          # per-report coverage: table / dashboard / n-a
```

The behavioural suites (`crates/sfcore/tests/issue_behaviour*.rs`) serve a fixture site over
HTTP; `connector_behaviour.rs` populates the `page.psi` / `page.extraction` fields that the
PageSpeed, GA4 and GSC connectors write. A filter pinned to a literal fails
`no_issue_predicate_is_hardcoded_dead`.

**Coverage is partial: 335 of 351 issue filters have a gate-enforced behavioural assertion
(95%).** Do not tell a user this
tool matches Screaming Frog feature-for-feature. `docs/PARITY.md` lists the gaps, including
that the desktop interface is a served web window rather than the native one and that the 89 axe rules are exercised rather than asserted.

## Requirements and limits

- JavaScript rendering and axe-core drive an installed Chrome/Chromium (set `SF_CHROME`).
  Without a browser those two families are skipped and the reason is printed.
- PageSpeed families (19 opportunities + 3 mobile rules) need a PSI key or quota.
- GSC and GA4 families need OAuth tokens; URL Inspection fields need the Inspection API.
- Google Sheets/Drive need an OAuth access token; otherwise CSV/XLSX is written locally.
- `--email-on-complete` uses a local `sendmail` binary, otherwise writes `email.eml`.
- No Swing GUI: `sf gui` serves a web interface on `127.0.0.1`; `--headless` is always the
  mode for the crawl flags.

## References

- `references/cli.md` — every flag + the recorded original help.
- `references/mcp-tools.md` — all MCP tools and arguments.
- `references/issues.md` — 351 issue filters with tab/severity/priority.
- `references/tabs.md` — 34 tabs and their filters.
- `references/reports.md` — 360 report names.
- `references/columns.md` — 112 export columns + 31 link types.
- `references/config.md` — crawl configuration keys with descriptions.
