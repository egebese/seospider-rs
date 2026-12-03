# Reverse-engineering report

Target: **Screaming Frog SEO Spider 25.2.0** at `/Applications/Screaming Frog SEO Spider.app`.

Goal: recover the crawler's feature surface 1:1 and reimplement it in Rust so an agent can
run crawls, read results and produce reports.

## 1. The artefact

```
ScreamingFrogSEOSpider.app/Contents/
├── Java/ScreamingFrogSEOSpider.jar   16.0 MB, 6,439 class files, 321 resources
├── Java/lib/                         366 jars (JavaFX 25, Derby, Saxon, Jena, ChromeDevTools…)
├── jre/                              Temurin 25 runtime
└── MacOS/ScreamingFrogSEOSpiderLauncher
```

Notable resources: `translations/SeoSpider_{en,tr,de,…}.properties`, `visualisations/`
(d3 force graph, 3D graph, word cloud, embeddings), `dashboard/default_layout.json`,
`ai_presets/{openai,gemini,ollama,anthropic}/*.json`, `google_secrets/*.json`,
`lighthouse/`, `axe-core/`, `structured_data/`, `serp/`, `htmldiff/`.

## 2. Decompilation

Reproduce with `tools/decompile.sh --spec` (see [tools.md](tools.md)).


```sh
unzip -q ScreamingFrogSEOSpider.jar -d /tmp/sfjar
jadx -d /tmp/jadxout --no-res ScreamingFrogSEOSpider.jar
# → 5,934 Java sources, 32 MB, 3 decompiler errors
```

The classes are obfuscated (`id123…`), but the *strings* are not: property keys, JSON
property names, MCP schemas and log messages stay readable. That made a string-driven
extraction reliable.

## 3. What was extracted, and from where

| Spec file | Source | Count |
|---|---|---|
| `spec/tabs.json` | `translations/SeoSpider_en.properties` (`tab.<name>.title/description/filter.*`) | 34 tabs |
| `spec/filters.json` | `seo/spider/seoelements/SeoElementFilterKey` + tab titles | 1,205 filter keys |
| `spec/issue_registry.json` | `uk/co/screamingfrog/seospider/au/a/id` (filter → type, priority, description, tip) | 351 issue filters |
| `spec/issues.json` | `issue.*.description` / `.tip` in the same properties file | 351 issue texts |
| `spec/reports.json` | `report.*` | 360 names |
| `spec/columns.json` | field classes in `uk/co/screamingfrog/seospider/n/b/` (`new id780357196("…")`) | 112 column labels |
| `spec/link_types.json` | `linktype.*` | 31 types |
| `spec/cli.json` | `cli.*` | 165 help texts |
| `spec/config.json` | `seo/spider/config/*`: `@JsonProperty` + `@JsonPropertyDescription` (41 classes, `SpiderCrawlConfig` has 98) | crawl schema with descriptions |
| `spec/mcp_tools.json` | `uk/co/screamingfrog/seospider/mcp/a/*` (tool registry + JSON schema templates) | 44 tools |
| `docs/original-cli-help.txt` | running the original with `--help` (licence-free) | 57 flags |

The `au/a/id` registry is the authoritative severity source. Each entry looks like:

```java
id1595569444(enumMap, SeoElementFilterKey.TITLE_MISSING,
             id850207755.ISSUE, id850912242.HIGH,
             "issue.missing_title.description", "issue.missing_title.tip");
```

`SeoElementFilterKey` carries the tab, ordering and filter kind:

```java
INTERNAL_ALL(id1199809371.INTERNAL, 0, 0, "tab.internal.filter.all", null,
             FilterKeyType.NORMAL, id398034486.STAT),
TITLE_MISSING(id1199809371.PAGE_TITLES, …, "tab.page_titles.filter.missing", …),
```

Extraction is reproducible: `tools/extract_spec.py` regenerates every file byte-for-byte
from an unpacked jar + jadx tree.

```sh
SF_JAR_DIR=/tmp/sfjar JADX_DIR=/tmp/jadxout/sources python3 tools/extract_spec.py
```

## 4. Behaviour recovered from code

- **Indexability**: reason strings from `non_indexable_reason.*`
  (Not crawled, Max Page Size Exceeded, Blocked by robots.txt, No Response, Redirected,
  Self Referencing Meta refresh, Client Error, Server Error, Canonicalised, noindex,
  Unavailable After). Decision order implemented in `indexability.rs`.
- **Configuration semantics**: `SpiderCrawlConfig` description strings document every
  option (e.g. `crawlImages` and `followInternalNoFollow` interactions, `robotsTxtMode`
  RESPECT / IGNORE / IGNORE_AND_REPORT, redirect limits, HSTS). These are preserved as
  doc text in `spec/config.json` and mirrored in `config.rs` defaults (98 documented keys).
- **MCP contract**: tool names, descriptions and JSON schemas from the `mcp/a` classes;
  `sf_load_crawl`, `sf_url_info`, `sf_export_seo_element_urls`, … same arguments.
- **CLI contract**: `--help` output is recorded verbatim and asserted by
  `crates/sfcli/tests/cli_parity.rs`.
- **Link model**: 31 link types and their discovery semantics, from `linktype.*` and the
  crawl config descriptions.
- **Rendering**: the app embeds Chromium through a forked ChromeDevTools client
  (`chromedevtools-client-4.0.0-sf1.jar`). The port drives an installed Chrome with
  `--headless=new --dump-dom`, which reproduces rendered-HTML comparisons, screenshots and
  console capture closely enough for the JavaScript tab.

## 5. rust-anything

The repository was analysed with [rust-anything](https://rustanything.ai) to plan the port
and enumerate what the original offers:

```sh
rust-anything analyze --whole-app --lang java /tmp/jadxout/sources -o docs/rust-anything-plan.md
rust-anything obligations /tmp/jadxout/sources
```

- `docs/rust-anything-plan.md`: 1 package, 5,934 files, 336,199 lines, 456 units;
  114 ready / 340 caution / 2 blocked, with per-unit bridge and risk notes.
- `obligations`: 1,491 export sites (partial: the Java detector lists public static methods;
  64 files had parse errors), 208 error paths, and explicit "not enumerated" notes.

`rust-anything app record` was not usable for the crawler because the original refuses to
run without `~/.ScreamingFrogSEOSpider/licence.txt` (it logs `Could not locate licence file`
and exits). The licence-free surface (help, usage, argument errors) was captured manually
as `docs/original-cli-help.txt` and is now a gate (`cli_parity.rs`), which is the same
contract `app record` would have pinned for commands.

## 6. From facts to code

- `spec/*.json` is embedded with `include_str!` in `crates/sfcore/src/spec.rs`; tabs,
  filters, issue severities and tool schemas are read from it at runtime.
- `sf spec summary` reports the extracted counts and the CLI parity test asserts them, so a
  spec regression fails the build.
- The crawl engine emits `SeoElementFilterKey` names as membership tags on every page
  (`page.issues`), which is exactly how the original's tabs work: a tab is a filter.

## 7. Deliberate approximations

| Area | Difference | Why |
|---|---|---|
| Crawl storage | SQLite + gzipped JSON | Derby has no Rust equivalent; the on-disk format is internal so nothing observable depends on it |
| axe-core delivery | vendored axe 4.14.1 injected over CDP into headless Chrome | the version can drift from the Spider's bundle; it is pinned in `vendor/axe.min.js` with its licence |
| axe rules | 78 of 95 proven to fire | 11 are incomplete-only by axe's own design, 6 produced no violation for any fixture (see PARITY.md) |

Link score is no longer approximated either: `issues.rs` ports the Spider's own state
machine — `1/n` for every URL, then 20 passes of
`score(v) = 0.15/n + 0.85 × Σ(score(u) / uniqueOutlinks(u))` over inbound links, damping
0.85 and the 0.15/n redistribution taken from the enum's constants
(`0.8500000238418579f`, `0.1499999761581421d`). Verified against an independently computed
three-page topology (A→B, A→C, B→A, C→A, C→B gives 0.43 / 0.33 / 0.23) both as a unit test
and through a real crawl export.

Carbon rating is no longer approximated either: `content.rs` uses the enum's own bands
(`A+` ≤ 95 g, `A` ≤ 186, `B` ≤ 341, `C` ≤ 493, `D` ≤ 656, `E` ≤ 846, else `F`) and the
distribution's per-byte constants (`HostGreenType`: 1.482E-7 g/byte, or 1.2103E-7 g/byte
for green hosting) multiplied by transferred bytes × 1000, gated on `extractPageSize`.

Near duplicates are no longer approximated: `crates/sfcore/src/minhash.rs` is a byte-exact
port of `org.codelibs.minhash` 0.5.0 as `DuplicateConfig` drives it — whitespace-word
shingles, 128 murmur3_128 hash functions, the low 2 bits of each minimum (256 bits), and the
Spider's `round(200 × (clamp(similarity, 0.5, 1) − 0.5))` remap, so the default threshold of
90 means J ≈ 0.90 — bit agreement is `0.5 + 0.5·J`, and the `200·(compare − 0.5)` remap
undoes that half-point offset, so the score is a Jaccard estimate in percent.
`onlyIndexableForDuplicates` (default true) excludes non-indexable pages from the comparison.

These are documented in [PARITY.md](PARITY.md) with the exact coverage numbers.
