# SEO Spider — a Rust port of the Screaming Frog SEO Spider crawler

Crawl a site, analyse every SEO element, export what an AI agent needs, and hand over a
single-file visual report. Headless CLI, MCP server, and the original's vocabulary
throughout: **35 tabs, 1205 filters, 351 issue filters, 95 axe-core rules, 112 export
columns, 62 report names, 57 CLI flags, 44 MCP tools**.

> **This is not 1:1 parity and the project does not claim it.** The registry is fully ported
> as data; **335 of 351 issue filters (95%) have a gate-enforced behavioural assertion**. The connectors
> are tested against populated fields but not the live APIs, and 89 axe rules are exercised in
> Chrome rather than asserted per rule. The desktop interface (`sf gui`) is a local web window
> over the same engine, not a native Swing shell. The measured state and every remaining gap
> are in [`docs/PARITY.md`](docs/PARITY.md).

[![ci](https://github.com/egebese/seospider-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/egebese/seospider-rs/actions/workflows/ci.yml)
[![licence](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue)](#licence)

![Desktop interface](docs/assets/gui.png)

![Report overview](docs/assets/report-overview.png)

```sh
sf --crawl https://example.com/ --output-folder ./audit \
  --export-tabs "Internal:All,Page Titles:All,Canonicals:All,Hreflang:All,Response Codes:All" \
  --export-format csv --save-crawl --create-sitemap --bulk-export all_issues,orphan_pages
open audit/report.html     # visual report
cat audit/brief.md         # AI brief with plan
sf gui                     # desktop interface (local window in your browser)
sf-mcp --transport stdio   # 44 MCP tools for agents
```

## What it does

| Area | Implemented |
|---|---|
| Crawling | Spider / List / Sitemap modes, BFS with depth, per-host limits, include/exclude regex, custom UA/headers/auth/cookies/proxy, rate limiting, retries, timeouts, manual redirect chains (`Too Many Redirects`, loops), robots.txt (Google semantics), sitemap discovery + index recursion + gzip + image/hreflang extensions, HSTS policy, JS rendering via headless Chrome |
| Extraction | Every title/description/H1/H2, meta keywords/robots, X-Robots-Tag, canonical (HTML + HTTP, relative, fragment, invalid attributes), hreflang, rel next/prev, amphtml, mobile alternate, Open Graph, X cards, JSON-LD/microdata/RDFa + Google rich-result features, images (alt/title/dimensions/bytes/status), forms, PDF properties, HTTP headers, cookies, HTML structure (head/body counts, invalid head elements), security headers, mixed content |
| Content | Word count, text/code ratio, Flesch readability, sentences, MD5 exact duplicates, MinHash near duplicates, carbon grams and the A+–F rating, lorem ipsum, spelling/grammar counters, custom search |
| Link analysis | Unique inlinks/outlinks (incl. JS), external outlinks, link score, non-descriptive anchor text, empty anchors, uncrawlable links, localhost links, orphan detection |
| Analysis | Indexability + 10 reasons and all 351 issue filters across 24 tabs. **335 of 351 (95%) are gate-enforced behaviourally verified** by fixture tests; see `docs/PARITY.md` for the remaining 16 axe rules. |
| Exports | Tab exports (csv/xlsx/json/ndjson/html), 43 bulk exports, custom summary, XML + image sitemap, crawl diff, Google Sheets (consolidated tabs, append mode) and Google Drive upload |
| Reports | Single-file HTML dashboard (KPIs, charts, issue explorer, URL explorer, link graph, sitemaps, AI brief with copy-to-clipboard), JSON report, and **all 62 report names** routed: 55 dedicated tables with the report's own columns, 3 dashboard forms, 1 two-crawl comparison |
| Desktop interface | `sf gui`: a React + shadcn/ui window served by the `sf` binary itself. Start, watch and stop a crawl (live speed chart), overview charts, every tab and filter as a sortable, searchable, paged grid of the tab's export columns, a per-URL panel (issues, inlinks, outlinks, images, every field), the issue list with descriptions and fixes, all reports and bulk exports as downloads, saved crawls, ⌘K navigation, light and dark themes |
| Agents | MCP server (stdio + streamable HTTP) with the original's 44 `sf_*` tools plus 6 ergonomic extras; NDJSON exports; `brief.md` + `sf brief --json` |
| Integrations | PageSpeed Insights (Lighthouse scores, CWV, opportunities), Search Console (search analytics + optional URL Inspection fields), GA4, Ahrefs, Moz, Majestic, OpenAI/Gemini/Anthropic/Ollama (prompts + embeddings + semantic search) |

## Build

Requires Rust 1.80+.

```sh
cargo build --release
./target/release/sf --help
```

Two binaries:

- `sf` — CLI (Screaming Frog flags plus `report`, `brief`, `query`, `url`, `spec`, `mcp`, `gui`).
- `sf-mcp` — MCP server (`--transport stdio|http`, `--port`, `--allowed-directory`).

## Desktop interface

```sh
sf gui                 # serves on http://127.0.0.1:8053/ and opens it
sf ui --port 9000      # the same, without opening a browser
```

The window is one HTML file embedded in the `sf` binary, so there is nothing to install beside
it and `cargo build` needs no Node toolchain. It talks to the engine over a local JSON API
(`crates/sfcli/src/gui.rs`) and computes nothing itself: the grid is the rows the tab's export
writes, the counts are the engine's, and a download is the same file the CLI produces.

`sf ui` listens on `127.0.0.1` unless `--host` says otherwise. The interface has no login, so
binding it to another address gives everyone who can reach the machine a crawler.

The source is in `ui/` (Vite, React, Tailwind, shadcn/ui). To change it:

```sh
sf ui &                         # the API the dev server proxies to
cd ui && bun install && bun run dev
bun run build                   # writes crates/sfcli/assets/index.html, which is committed
```

## CLI

Flags mirror the original (`docs/original-cli-help.txt`, verified by
`crates/sfcli/tests/cli_parity.rs`), including `--crawl`, `--crawl-list`,
`--crawl-sitemap`, `--config`, `--auth-config`, `--export-tabs`, `--bulk-export`,
`--save-report`, `--create-sitemap`, `--save-crawl`, `--load-crawl`, `--list-crawls`,
`--crawl-comparison`, `--project-crawl-comparison`, `--use-pagespeed`, … and the whole
`--use-*` API family.

```sh
sf --crawl https://example.com/ --limit 500 --depth 5 --render \
   --export-tabs "Internal:All,JavaScript:All,PageSpeed:All" \
   --bulk-export all_issues,redirect_chains,all_near_duplicates \
   --use-pagespeed --save-report crawloverview --report-format html

sf --load-crawl 7 --save-report crawloverview,crawloverview --report-format json
sf query ./audit/crawl.json.gz --where-clause '[Word Count] < 200 AND [Indexability] = "Indexable"'
sf url   ./audit/crawl.json.gz https://example.com/pricing --json
sf brief ./audit/crawl.json.gz --json
sf spec issues | head
```

## MCP

```sh
sf-mcp --transport stdio --allowed-directory ~/audits
```

```json
{
  "mcpServers": {
    "seo-spider": {
      "command": "/path/to/sf-mcp",
      "args": ["--transport", "stdio", "--allowed-directory", "/Users/me/audits"]
    }
  }
}
```

Tools (all 44 from the original plus extras): `sf_crawl`, `sf_crawl_from_list`,
`sf_crawl_progress`, `sf_load_crawl`, `sf_list_crawls`, `sf_export_crawl`, `sf_url_info`,
`sf_url_links`, `sf_url_content`, `sf_query`, `sf_brief`, `sf_get_config_spider`,
`sf_set_config_spider`, `sf_list_reports`, `sf_generate_report`, `sf_list_bulk_exports`,
`sf_generate_bulk_export`, `sf_export_seo_element_urls`, `sf_list_filters_for_seo_element`,
`sf_list_issue_filter_keys`, `sf_list_segment_query_columns`, `sf_psi_analyze`,
`sf_report_html`, `sf_semantic_search`, file tools confined to `--allowed-directory`.
See `skill/references/mcp-tools.md`.

## Architecture

```mermaid
flowchart LR
  CLI[sf CLI] --> C[crawl engine]
  MCP[sf-mcp] --> C
  C --> F[fetcher<br/>redirects, retries, robots]
  C --> X[extraction<br/>HTML, structured data]
  C --> R[renderer<br/>headless Chrome]
  C --> S[(SQLite + crawl.json.gz)]
  C --> A[analysis<br/>indexability + issues]
  A --> E[exports<br/>tabs, bulk, sitemaps]
  A --> P[reports<br/>HTML dashboard, JSON]
  A --> B[brief<br/>AI prompt]
  A --> PSI[PageSpeed / GSC / GA4 / AI]
```

Crates:

- `crates/sfcore` — config, model, URL utilities, robots, sitemap, fetcher, extraction,
  content metrics, renderer, indexability, issues, crawl, store, exports, reports,
  dashboard, brief, PSI, AI, APIs, segments, diff. `spec/` is embedded at build time.
- `crates/sfcli` — the `sf` binary.
- `crates/sfmcp` — the `sf-mcp` binary (JSON-RPC over stdio + axum HTTP).

## How it was built (reverse engineering)

See [docs/REA.md](docs/REA.md) for the full trail. Short version:

1. Decompiled `Screaming Frog SEO Spider 25.2.0` (`ScreamingFrogSEOSpider.jar`, 6439 class
   files) with jadx into 5934 sources.
2. Extracted the vocabulary mechanically, not by guesswork:
   - `translations/SeoSpider_en.properties` → tab titles/filters, issue descriptions and
     fix tips, report names, link types, CLI text, configuration descriptions.
   - `seo/spider/seoelements/SeoElementFilterKey` → 1205 filter keys with tab, order and
     kind.
   - `uk/co/screamingfrog/seospider/au/a/id` → 351 issue filters with type
     (ISSUE/WARNING/OPPORTUNITY) and priority (HIGH/MEDIUM/LOW).
   - `seo/spider/config/SpiderCrawlConfig` → camelCase configuration keys + descriptions.
   - `uk/co/screamingfrog/seospider/mcp/**` → 44 MCP tool names, descriptions and schemas.
   - `sf --help` (licence-free) → 57 CLI flags, kept as `docs/original-cli-help.txt`.
3. Ran `rust-anything analyze --whole-app --lang java` over the decompiled tree
   (5934 files, 336k lines, 456 units) and `rust-anything obligations` to enumerate the
   original's exports and error paths — see `docs/rust-anything-plan.md`.
4. Implemented the port against that spec, and pinned the spec with tests:
   `sf spec summary` must report the same counts, and every original CLI flag must exist.

The original refuses to crawl without a licence file, so behavioural recording
(`rust-anything app record`) could only capture the licence-free surface; that surface is
the recorded help text the CLI parity test gates on.

## Verification

```sh
cargo test --workspace         # unit + integration (in-process site) + CLI parity
cargo clippy --workspace --all-targets
cargo fmt --check
cd ui && bun run lint && bun run build   # the interface; the build output is committed
```

The integration test starts a real HTTP server in-process, crawls it, and asserts:
indexability reasons, duplicate titles, canonicalised pages, robots-blocked rows, sitemap
orphans, hreflang return-link issues, image alt issues, export row counts, report/brief
generation.

## Scope

Everything the crawler, analyser, exporter, reporter and MCP server do is implemented and
gated by tests. See [docs/PARITY.md](docs/PARITY.md) for the per-tab numbers.

- **Accessibility**: axe-core runs in headless Chrome over every internal HTML page
  (`--extract-accessibility`), all 95 rules mapped to their filters. Verified against a page
  with deliberate violations (7 found) and clean pages (only real landmark issues).
- **Behavioural proof**: 442 tests (392 integration, 50 unit). 24 serve fixture sites over
  HTTP; 9 populate
  the `page.psi` / `page.extraction` fields the PageSpeed, GA4 and GSC connectors write. A
  filter pinned to a literal fails the build (`no_issue_predicate_is_hardcoded_dead`), and
  verified coverage is a tracked floor that can only rise.
- **Mobile**: viewport/target-size/content-width/font-size come from PageSpeed mobile
  audits, exactly as the original sources them; structural checks run without PSI.
- **Sheets/Drive**: real Sheets v4 and Drive v3 REST calls, with consolidated tabs and
  `--append-output`. Without an OAuth token the same data is written as CSV and the reason
  is printed.
- **Desktop interface**: `sf gui` is a web window served from the binary, not a Swing
  application. A test loads the embedded page in headless Chrome and reads the crawl's rows
  back from it, so a bundle that does not boot fails the build.
- Email uses a local `sendmail` binary, else writes `email.eml`.

## Legal

Reverse engineered for interoperability and reimplementation. This repository contains no
Screaming Frog code or assets; it contains extracted *facts* (names, counts, vocabularies)
needed for compatible behaviour. Screaming Frog SEO Spider is a trademark of its owner.

## Licence

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
`vendor/axe.min.js` is Mozilla Public License 2.0 from Deque Systems; see
[THIRD-PARTY.md](THIRD-PARTY.md).

Not affiliated with Screaming Frog Ltd. See [CONTRIBUTING.md](CONTRIBUTING.md) for the rule
that matters: no filter is called implemented without a test that proves it fires.
