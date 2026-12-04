# Parity status

**This port is not 1:1 complete, and this document does not claim it is.**

The registry (351 issue filters, 35 tabs, 62 reports, 112 columns) is fully ported as
*data*. What varies is how much of it is *behaviourally verified*, and one surface — the
Swing GUI — is not ported at all.

## The number that matters

```
gate-enforced behavioural proof: 335/351 (95%)
```

Produced by `proven_filter_count_is_measured_from_assertions`, which counts a filter only when
it is the literal third argument of `support::fires(crawl, url, "KEY")` — a call that asserts
that exact issue is present on a named page. A key in a comment, in a negative assertion, or
in one branch of an `||` cannot be counted.

An earlier revision of this file reported 195/351 (55%) from a gate that merely searched for
quoted keys. That was wrong: it counted keys named in comments, in negative checks, and in
OR-chains where only one branch is proven. The 195 figure is withdrawn.

Assertions are counted in one of four recognised shapes, each of which proves exactly one
filter: `support::fires(crawl, url, "KEY")`, `crate::proves!(crawl, base; "/p" => "KEY")`,
`assert!(flagged(…, "KEY"))`, and `assert!(got.iter().any(|i| i == "KEY"))`. Comments,
negations (`!flagged`, `!…any(`), and `||` chains are excluded, and a self-test
(`the_proven_counter_ignores_comments_negatives_and_ors`) verifies that exclusion.

| Measure | Value | Meaning |
|---|---:|---|
| Issue filters in registry | 351 | extracted from the 25.2.0 jar |
| Gate-enforced behavioural proof | 335 (95%) | dedicated assertion per key; cannot be gamed by comments or ORs |
| axe mapping asserted | 95 rules | two-way filter ↔ rule manifest; the rules need a browser to execute |
| Asserted via table loops, not registered | ~45 | real assertions whose key is not a literal at the call site |
| Predicate implemented, unasserted | 16 | 11 axe rules that axe reports as "incomplete", never a violation, plus 6 that need a condition a fixture cannot create |
| axe rules | 95 mapped, 78 firing-gated | 78 are re-verified on every run: `axe_live.rs` generates the matrix, crawls it through real Chrome and fails if any pinned rule stops firing. 11 are incomplete-only by axe design; 6 need conditions a fixture cannot create |
| GUI | served, not native | `sf gui`: a web window over the same engine; no Swing shell |

## What is proven

Eight gates, deliberately separated:

1. **Structure** (`spec_coverage.rs`) — every export column resolves, every report routes,
   no issue predicate is pinned to a literal, and the proven-filter count cannot silently
   drop.
2. **Crawl fixtures** (`issue_behaviour.rs` and its `_more`/`_wide`/`_render`/`_status`/
   `_http2`…`_http7` companions) — a real HTTP server, the real crawl pipeline, a positive
   assertion per filter and a clean sibling that must stay silent.
3. **Computed fields** (`issue_behaviour_injected.rs`) — PageSpeed opportunities,
   readability/spelling/grammar, AI relevance, link metrics.
4. **Connector fields** (`connector_behaviour.rs`) — the `page.psi` / `page.extraction`
   values the GA4, GSC and PageSpeed clients write.
5. **Connector requests** (`connector_http.rs`) — GSC and GA4 against a local server: the URL,
   the bearer token, the body, and the field mapping.
6. **axe mapping** (`axe_manifest.rs`) — all 95 filter → rule pairs, asserted in both
   directions.
7. **axe behaviour** (`axe_live.rs`, CI only) — generates the matrix, crawls it in headless
   Chrome and fails if a pinned rule stops producing a violation.
8. **MCP surface** (`mcp_surface.rs`) — spawns the server and asserts that every tool in
   `spec/mcp_tools.json` is advertised and every advertised tool dispatches.

## What is not done

| Gap | Detail |
|---|---|
| GUI is a local web window, not Swing | `sf gui` serves a React + shadcn/ui interface from the binary on `127.0.0.1`: crawl control with live progress and stop, overview charts, every tab and filter as a grid of the tab's export columns, the per-URL panel, the issue list, report and bulk-export downloads and the saved crawls. It is not a native Swing window: no dock icon, no native menus, no right-click tree, and rows appear when a crawl ends rather than while it runs. The crawl settings it offers are 18 of the profile's keys; the rest need a configuration file on the command line. |
| An issue's count and its tab can disagree | The issue list counts every URL carrying a filter's tag (`Crawl::issue_counts`), while a tab lists only the URLs that tab accepts. `Security: HTTP URLs` read 37 in the issue list and 32 rows in the Security tab on the same crawl, because the tag is also written on resources the tab does not list. The window shows both numbers as the engine gives them. |
| `Blocked by Robots.txt` (Response Codes) is never tagged | A blocked internal URL carries `RESPONSE_CODE_INTERNAL_BLOCKED`, and nothing writes the tab's general `RESPONSE_CODE_BLOCKED`, so that filter reads 0 beside `Internal Blocked by Robots.txt: 1`. |
| 17 axe rules not firing-verified | 78 of 95 produce a violation in real Chrome over a generated fixture matrix, and `axe_live.rs` re-runs that matrix in CI on every push. The other 17 break down as 11 that axe only ever reports as "incomplete" (its `reviewOnFail`/`isViolation:false` design, e.g. video captions, server-side image maps) and 6 for which no fixture produced anything but a pass. |
| Connector clients verified without credentials | PSI is pinned against a captured 429 and a real success payload. GSC and GA4 are verified against a local server for URL, bearer token, request body, field mapping and the refresh-token exchange, and the unconnected path is asserted to make no request at all. What no test covers is a successful round trip against Google itself, which needs a real client. |
| Storage | SQLite + `crawl.json.gz`, not the embedded Derby database the original uses. |
| Bundled LanguageTool jars | The distribution ships embedded Java LanguageTool jars; this port talks to any LanguageTool `/v2/check` server via `SF_LANGUAGETOOL_URL` and fails closed when enabled without one (or when the server errors). An explicitly non-parity English-only (`en-*`) heuristic is available only via opt-in `SF_SPELLING_HEURISTIC=1`. |

## Bugs found by decompiling the distribution

These were not discoverable from the CLI surface; they needed the shipped bytecode.

1. **Meta description pixel budget was 990, the Spider's own constant is 985**
   (`seo.spider.h.id1274404172`), so the over-length filter fired late.
2. **Text width was a glyph approximation.** The distribution bundles
   `SfRoboto-Regular.ttf` and measures with Java `FontMetrics.stringWidth`; a typical title
   was off by +37 px and a wide one by −27 px, enough to flip the 561 px filter.
   `fontmetrics.rs` is generated from the shipped font by `tools/font_metrics.py`.
3. **Near duplicates were a hand-rolled SimHash.** The app ships `minhash-0.5.0.jar`, and
   `NearDuplicateCrawlAnalysisRunTask` uses whitespace-word shingles, 128 murmur3_128
   functions, the low 2 bits of each minimum, and
   `round(200 × (clamp(similarity, 0.5, 1) − 0.5))` scoring — so the default 90% threshold
   0.5 + 0.5·J, so the remap makes the score `≈ 100·J` and the default threshold of 90 means
   J ≈ 0.90. `minhash.rs` is byte-exact.
4. **Carbon used the wrong model and the wrong scale.** `utils.co2.id` is a seven-band enum
   (A+ ≤ 95 g, A ≤ 186, B ≤ 341, C ≤ 493, D ≤ 656, E ≤ 846, else F) and
   `HostGreenType` gives 1.482E-7 (or 1.2103E-7 green) g per transferred byte × 1000; there
   is no kWh-per-GB step. The figure is also gated on `extractPageSize`.
5. **Link Score was a documented guess.** The real one is `1/n` then 20 passes of
   `0.15/n + 0.85 × Σ(score(u) / uniqueOutlinks(u))`, and it does not start URLs at 10.
6. **`onlyIndexableForDuplicates` defaults to true**, so non-indexable pages are excluded
   from both duplicate checks; the port included them.
7. **Validation and Mobile had no exportable filters at all.** The extractor only matched
   `filter.`-prefixed labels; those two tabs write bare `tab.<tab>.<key>` labels, and
   Accessibility writes `tab.accessibility.rule.<key>`. `find_filter_key` also only knew the
   `filter.` form, and three Response Code labels (`...error`) are not filters at all.
   455 tab filters now resolve, up from 357.

8. **Tab columns were partly unreachable.** `spec/columns.json` lists 112 columns with a
   resolver each, but the per-tab lists in `columns_for_tab` were hand-written and covered
   only some of them: 44 columns the original exports (Page Size and CO2 Usage on Validation,
   Page Transfer Size and Image Dimensions on Images, Language on Hreflang, Readability and
   Crawl Timestamp on Internal) belonged to no tab, so no export could contain them. The
   mapping is now extracted from the shipped tab classes by `tools/tab_columns.py`, stored as
   `columns` in `spec/tabs.json`, and merged in `columns_for_tab`.
9. **`Readability` was wired to the wrong field.** The original has two columns:
   `Flesch Reading Ease Score` (the number) and `Readability` (a seven-value band, Very Hard
   to Very Easy). Both resolved to the score, so the band column showed a number, and empty
   whenever readability extraction was off. `content::readability_band` now reproduces the
   band thresholds from `seo.spider.id1302500759`.
10. **The column gate was a string search.** It asked whether a column name appeared anywhere
    in `exports.rs`, so a name in a comment or a shared match pattern satisfied it. It now
    requires an actual `"<column>" =>` resolver arm, and was proven to fail by removing the
    Page Size arm while leaving the string in a comment.

11. **The Meta Keywords tab was permanently empty.** Its filters are `ISSUE` in the enum but
    the distribution registers no severity for them and has no `issue.*keyword*` text, so no
    page could ever carry the tag. Separately, 810 of the 1205 filters are `STAT` (counts and
    slices) rather than per-page tags, and `rows_for` looked for the tag anyway: an export of
    `meta_keywords:All` fell through to no pages at all, and `images:All` had the same shape.
    Exports now fall back to the tab's population for a STAT filter.
12. **`meta_keywords` had no export at all.** It resolved as a tab and produced a file of
    Address/Status named `export_all.csv`, because `columns_for_tab` and `tab_file_name` had no
    arm for it. Both are now present, and a tab that would export only the generic six columns
    is refused instead of writing an export that looks complete.
13. **The extractor keyed tabs by display title.** Two tab classes are both titled "Meta
    Description"; only the filter key they branch on (`META_DESCRIPTON_DUPLICATE` vs
    `META_KEYWORDS_DUPLICATE`) tells them apart, so the keyword tab's column list landed on the
    description tab. Identity now comes from `id850912242()`.

14. **`--skip-empty` did nothing.** It was declared and parsed but never read, so every export
    was written even when it contained only a header. It now deletes header-only exports and
    keeps populated ones, and the test asserts both halves.

15. **The STAT fallback returned the whole tab for every subset filter.** Restricting exports
    to the tab population fixed `meta_keywords:All`, but it applied to all 810 STAT filters, so
    `internal:PDF` on a site with no PDF listed every page. Only a `*_ALL` filter selects the
    tab; a subset with no members is an empty export.
16. **PDFs were never crawled.** `extract.rs` tags an `.pdf` href as a `PDF` link and
    `INTERNAL_PDF` is an Internal-tab filter, but `should_crawl_link` had no `PDF` arm, so the
    link fell into the catch-all and was never requested - the filter could never list
    anything.

17. **Two advanced options were parsed and ignored.** `respectRelNextPrev` and
    `ignorePaginatedUrlsForDuplicateFilters` were in the config, documented in the
    distribution, and never read: the first should drop pages carrying `rel="prev"` the way
    `respectNoindex` drops noindexed ones, the second should leave paginated pages out of the
    duplicate counts. Both now do that, each with a fixture that fails if the wiring is removed.
18. **The four `*PDF*` config keys were nearly deleted as invented.** A snake_case search for
    "pdf" found `extract_pdf_info` etc. unreferenced and the spec lookup said they were absent -
    because the distribution spells them `extractPDFInfo`, `extractPDFLinks`,
    `extractPDFLinkText` and `storePDF`, with the acronym capitalised. They are real, and now
    carry the distribution's exact JSON names as serde renames so a config file round-trips.

19. **Three more crawl options were parsed and ignored.** `extractForms` (the Security
    filters on forms need the count), `extractResponseTime` (the Response Time column and the
    speed panel) and `assumeHtml` ("treats a response as HTML when neither its Content-Type
    header nor a meta tag gives a type; a declared type is never overridden"). All three now
    behave, each proven by a fixture that fails when the wiring is removed.

20. **`storeRelNextPrev` gated only the link rows.** The extracted description says "The
    Pagination tab, respectRelNextPrev and ignorePaginatedUrlsForDuplicateFilters need it", but
    the page fields were copied unconditionally, so turning storage off left the Pagination tab
    populated and both dependent options still working. The fields are now gated, and the
    false-case test asserts that nothing is carried and that `respectRelNextPrev` consequently
    drops nothing.

21. **`storeMobileAltLinks` gated nothing, and two of its keys were misspelled.** The page
    field was copied unconditionally, so the Mobile Alternate Link column and filter were
    populated with storage off. Ours also emitted `storeMobileAlternate` / `crawlMobileAlternate`
    where the distribution says `storeMobileAltLinks` / `crawlMobileAltLinks`, so a config file
    written for the original did not apply. `storeMetaRefresh` is left ungated on purpose: the
    page field drives self-referencing-meta-refresh indexability, which the original computes
    during the crawl rather than from storage, and gating it would change indexability.

22. **Six config keys differed from the distribution only in capitalisation.** The Spider
    spells acronyms in capitals (`crawlCSS`, `crawlJavaScript`, `crawlSWF`, `storeCSS`,
    `storeJavaScript`, `storeSWF`); ours emitted `crawlCss`, `crawlJavaScript`, `crawlSwf` and
    so on, so a config file written for the original silently did not apply. A gate now rejects
    any emitted key that matches a distribution key case-insensitively but not exactly, while
    still allowing keys of our own that the distribution has no equivalent for.

23. **Every start URL was reported as an orphan.** The brief counted "internal HTML with zero
    inlinks" as an orphan, and nothing links to the URL a crawl begins from, so every brief
    opened by telling the operator to link its own start page. An orphan is a URL the crawl
    reached *without* a link - from a sitemap, or a canonical, hreflang or pagination
    annotation - so the check now requires one of those discovery sources and excludes `Start`.
    On a fixture of seven URLs the brief went from "1 orphan: index.html" to no orphan at all.

24. **The report showed indexability twice, with different totals.** The KPI card counted
    every internal URL while the donut beside it counted only HTML pages, so a site with three
    HTML pages and four resources read "6 indexable, 1 non-indexable" next to a chart of three
    slices. Resources do carry indexability in the Spider - a 2xx stylesheet is Indexable - so
    the chart now counts the same population as the card.

25. **The URL explorer opened on a tab filter and showed nothing.** The first `<option>` of a
    `<select>` is its default, and the list began with the spec's first tab (`javascript`), whose
    filter no page of an ordinary crawl carries, so a fresh report read "0 URLs" with an empty
    table. The select now starts with "All URLs".
26. **The layout graph threw before it drew.** It called `step()`, which does not exist, and
    published `{tx, ty}` from outside the function that declares them, so the script raised two
    `ReferenceError`s. The projection is now published inside `draw()`, the dead call is gone,
    and the caption no longer promises drag-to-pan and scroll-to-zoom that nothing implements.

27. **The MCP path confinement rejected valid writes.** A target file does not exist yet, so
    `Path::canonicalize` failed on it and the check compared a resolved directory against an
    unresolved path. On macOS `/tmp` is a symlink to `/private/tmp`, so `/tmp/x/out.csv` inside
    a permitted `/tmp/x` was refused as "outside the allowed directory". Both sides are now
    resolved through their nearest existing ancestor, and an escape attempt is still refused.
28. **Two MCP tests shared one store.** `a_saved_crawl_can_be_loaded_and_queried_through_mcp`
    and the new confinement test both pointed `SEO_SPIDER_HOME` at their own directory on the
    same thread pool, so one saw "No crawls are available" and the other "database is locked".
    They now hold a mutex, which took 12 consecutive runs to confirm stable.

29. **Four Sitemaps filters could never list a page.** The tab mixes file filters (`All`,
    `URLs in Sitemap`) with page filters (`Orphan URLs`, `URLs not in Sitemap`,
    `Non-Indexable URLs in Sitemap`, `URLs in Multiple Sitemaps`), and the export returned
    `crawl.sitemaps` for every filter. So `Sitemaps:Orphan URL` listed sitemap.xml while two
    genuinely orphaned pages went unreported. Page filters now select pages; the file filters
    still list the sitemap files.

30. **GSC and GA4 could not use the OAuth setup the Spider stores.** Both accepted only a
    ready access token, so a user with a client id, secret and refresh token was told "not
    connected" forever - and any access token they pasted expired within the hour. `sheets.rs`
    already exchanged a refresh token; the same exchange now runs for both, with
    `SF_OAUTH_TOKEN_URL` as the seam so it can be driven against a local server.
31. **A configured refresh token was used as a bearer token.** With a client id set, `token`
    holds the refresh token; passing it to the API produced a 401 and skipped the exchange
    entirely. It is now treated as a refresh token whenever a client id is present.

32. **Sheets had the same refresh-token fault.** With a client id configured, `token` holds
    the refresh token, but `access_token()` returned it as a bearer token, so the exchange never
    ran and Google answered 401. `SF_SHEETS_API_BASE` was added alongside the other base seams
    so the whole upload can be driven against a local server; the test asserts the exchange
    happens and that the Sheets call carries the refreshed token.

33. **The confinement guard had no symlink test.** The existing-prefix canonicaliser is the
    security-critical part of `--allowed-directory`, and the only escape case covered was a
    plain `../outside`. A symlink inside the permitted directory pointing out of it, with a leaf
    that does not exist yet, is the case where resolving the *ancestor* matters. Measured on
    macOS: refused, and nothing is written outside. The test now covers it, and a naive guard
    that compares paths as written fails with "a symlink escape was not refused".

34. **The desktop window selected pages with its own copy of the rule.** `api_tab` reimplemented
    the filter that `exports::rows_for_filter` owns, and the copy lacked the tab-population
    fallback. Opening a crawl with an image in it showed an empty Images tab while the CSV
    export listed the image, because the GUI looked for an `IMAGES_ALL` tag no page carries.
    The handler now calls the shared function, so the grid and the export cannot disagree.

35. **Five configuration keys were parsed and never read.** `extractJsonLd`, `extractMicrodata`
    and `extractRdfa` did not gate their own extraction; `crawlMetaRefresh` did not gate the
    follow; `extractPDFInfo` and `storePDF` did nothing at all, so every PDF column was blank.
    All six now carry a test that crawls the same site twice and requires the crawl to differ.
36. **A meta refresh target was never followed.** The refresh was parsed and reported in the
    Redirect Type column, but nothing queued its target, so a page reachable only through a
    refresh was never visited. It is queued now, and `crawlMetaRefresh` is applied in exactly
    one place: two gates guarded it and each masked the other, leaving one effectively dead.
37. **`showInternalBlockedByRobots` / `showExternalBlockedByRobots` did not hide anything.** A
    URL blocked by robots.txt was always recorded. With the key off it is now left out of every
    tab, while still marked seen so the next page that links to it does not re-queue it.
38. **PDF metadata was never parsed.** The `PDF Subject`, `PDF Author`, `PDF Created`,
    `PDF Modified` and `PDF Page Count` columns existed and were always empty, because nothing
    read the body. `pdf.rs` now reads the Info dictionary and the page tree, and `storePDF` also
    produces the text and word count.

39. **`crawlFragmentIdentifiers` did nothing.** Every link was normalised with the fragment
    stripped, so `page#a` and `page#b` collapsed into one URL whatever the key said. With the key
    on they are separate URLs now; AJAX `#!` URLs keep their fragment either way.
40. **`limitCrawlPerDepth` and `limitPerSubdomain` did nothing.** Both were deserialised and
    never consulted, so a crawl ran to the total limit regardless. Measured on a fixture that
    fans out to eight children: unlimited crawls 9 pages, a depth limit of 3 crawls 4, a
    per-subdomain limit of 2 crawls 3.
41. **`crawlInvalidLinks` needs no crawl-side code.** An `<a href>` that does not resolve is
    already recorded in the link table exactly as written (`hppt://example.com/x`), because
    extraction stores the raw href before resolving it. Adding a branch for the key produced no
    observable difference, so it was removed rather than left as a dead special case.

42. **The PDF reader applied lossy-decode offsets to the raw buffer.** `info_object` and
    `object_body` searched `String::from_utf8_lossy(bytes)` and then sliced `bytes` with the
    offsets it returned. Every invalid byte becomes a three-byte replacement character, so all
    offsets after the first one shift: a PDF whose only sin was a binary comment lost its
    `/Subject` (`None` instead of `"Report"` on the fixture), and a slice could cross a
    character boundary. All searches now run over raw bytes; `pdf_read.rs` builds fixtures with
    invalid UTF-8, a zlib-compressed content stream and a 4 KB binary blob before the Info
    dictionary, and asserts the offset shift itself before asserting the metadata.

43. **The limit counters counted queue attempts, not admitted URLs.** `queue_link` bailed only
    on `seen`, and the worker inserts a URL into `seen` when it *dequeues* it. A page linking a
    target twice, or two parents linking it before either was dequeued, therefore passed every
    gate twice and incremented `depth_counts` / `subdomain_counts` twice. With a per-subdomain
    limit of 3 on a page linking `x`, `x`, `c`, `d`, `c.html` was dropped. Admission is now
    guarded by `queued_urls` and the counters move only for a URL admitted once. The tests use a
    single worker: with several, the target is `seen` before the second parent is fetched and the
    duplicate never forms, so a multi-threaded test passes either way.
44. **PDF text was never read from a compressed content stream.** `pdf::text` scanned raw bytes
    for `Tj`/`TJ`, but page content is almost always Flate-compressed, so `storePDF` produced no
    word count on any real PDF. Content streams are now inflated (zlib, with a raw-deflate
    fallback) before the operators are read. The fixture had to be made genuinely compressible
    first: a 33-byte payload compresses to a deflate *stored* block that keeps the plain bytes in
    the file, so the original test asserted nothing.

45. **`autoThrottleEnabled` was parsed and ignored.** A 429 was retried unconditionally, so the
    key could not turn throttling off, and `Retry-After` was never read. Both are honoured now:
    on, a 429 is retried (honouring `Retry-After`) and ends at 200; off, the 429 is reported.
46. **`renderWaitMode` was parsed and ignored, and PAGE_LOAD hung.** The renderer always passed
    `--virtual-time-budget=<ajaxTimeout>`. A budget of `0` does not mean "capture at the load
    event": it parks the renderer, so PAGE_LOAD timed out on every page. PAGE_LOAD now omits the
    switch entirely, and the timed modes pass the configured budget.
47. **`flattenIframes` was never called, and flattened the wrong way.** The function existed with
    no caller, and it *deleted* the iframe element rather than inlining it. It now replaces an
    `srcdoc` frame with the document it carries and leaves a `src` frame alone, and the crawl
    calls it before extraction.
48. **`storeMetaRefresh` was parsed and ignored.** The refresh was always kept, and
    `DIRECTIVES_REFRESH` - a stat filter with no registry entry - never fired at all. Both follow
    the key now.
49. **`flattenShadowDomHtml` cannot be honoured on this path, and is documented as such.**
    Measured against Chrome, `--dump-dom` already serialises open shadow roots with or without
    the key (`--dump-dom-includes-shadow-tree` is not a real switch, it is ignored). Passing a
    flag to look like the key works would be the exact fault this section is made of, so no flag
    is passed.

50. **PDF inflation was unbounded on untrusted bytes.** `inflate` called `read_to_end` on a
    crawled body with no cap. Deflate reaches about 1000:1, so a 379 KB file asked for 200 MB,
    and the crawl had already accepted the body as a page. A single stream is now decoded through
    `Read::take(cap + 1)` and truncated at `MAX_STREAM_BYTES` (8 MiB), and a document may not
    decode more than `MAX_DOCUMENT_BYTES` (32 MiB) across all its streams. Measured on the same
    bomb: 208 ms before, 8 ms after, and `decoded_bytes` reports exactly the cap instead of
    33,554,432. The two bounds are tested separately - a stream four times the cap for the first,
    and 32 streams of 2 MiB (each far under the per-stream cap) for the second - after the first
    attempt at each test failed to bite because the fixture could not violate the bound it named.

51. **`autoThrottleEnabled` only delayed the retry of the refused URL.** The key is documented
    as slowing requests *to a host* that returns 429 or 503, but nothing was recorded per host,
    so every other URL to it went out at full speed. Measured on a fixture whose first leaf is
    refused with `Retry-After: 2`: with the key on the second leaf goes out at 2.004 s, with it
    off at 0.003 s. A per-host `host_backoff` map now records the wait and both fetch paths
    honour it before their next request.
52. **A date-valued `Retry-After` was ignored.** RFC 7231 allows delta-seconds or an HTTP-date,
    and only the integer form was parsed, so a CDN's date header fell through to a one-second
    default. Both forms are parsed now, with a past date meaning "retry now".
    The end-to-end test initially passed with the parsing removed, because the fallback was a
    full second; the fallback is now a 100 ms politeness pause, and removing the parser makes the
    second URL go out at 103 ms instead of ~2.5 s.

53. **The PDF caps only applied to a successful inflate.** The two `data.to_vec()` paths - an
    uncompressed stream, and a `/FlateDecode` stream whose decompression failed - copied the
    bytes as they stood, so one large raw stream allocated however much the file held and the
    document budget was charged only afterwards. Measured on a 67 MB uncompressed stream:
    `decoded_bytes` was 67108865 with a 32 MiB budget; both paths copy through `copy_capped` now
    and it is 8388608, the per-stream cap. Two tests cover it, one per path, and each fails when
    its own cap is removed.

54. **Gzip sitemaps were decompressed without a bound.** `sitemap::decompress` called
    `read_to_end` on a `.gz` fetched from whatever host the crawl reached, exactly the primitive
    the PDF reader had. Measured: a 407 KB gzip expanded to 419 MB in memory. The decoder is
    stopped at 64 MiB now, and the uncompressed path is truncated at the same cap. The cap is a
    parameter internally so the tests drive it with a 4 KiB limit and a 1 KiB fixture; asserting
    against the real 64 MiB cap needs a fixture larger than it, and what such a test measures is
    the allocator.
55. **The PDF cap claim had no invariant test.** Each path had its own test, but nothing asserted
    the property over a document mixing all of them. `no_stream_path_can_exceed_the_document_budget`
    builds one with an oversized uncompressed stream, an oversized compressed one and a
    `/FlateDecode` stream that is not valid zlib, and fails if any path escapes its cap.

56. **Nothing created the screenshot directory.** `render::screenshot_path` returns a path
    inside `<temp>/sf-rendered`, and no code created that directory, so every screenshot write
    failed silently and `enableScreenshots` produced no files at all. The crawl creates it before
    rendering now.
57. **`resizeToContent` had no caller**, and is documented as approximate. The helper existed
    unused; it is now called from a DevTools render used when the key is set. The honest limit:
    `Page.captureScreenshot` already passes `captureBeyondViewport: true`, so the PNG is the full
    document either way - measured at ~8016 px for an 8000 px page both with and without the
    resize. What the key changes is the viewport the page lays out against, not the capture size,
    so no test claims otherwise.

58. **A crawl file was decompressed without a bound.** `store::load_crawl_file` called
    `read_to_end` on a `.json.gz`, and that function is reached from the desktop window's
    `/api/open`, the MCP `sf_load_crawl(path)` tool and the CLI's `--load-crawl`: the bytes are
    whatever the user pointed at. A bomb there is a 1000:1 expansion of a few hundred kilobytes.
    Both the file and the database blob now go through `decode_crawl_json`, bounded at
    `MAX_CRAWL_JSON_BYTES` (1 GiB, generous for a few hundred thousand URLs) with the decoder read
    through `take(cap + 1)`, so the allocation is bounded rather than the returned length.
59. **The MCP confinement applied to writes only.** `--allowed-directory` was checked for every
    tool that writes, but `sf_load_crawl(path)` handed its path straight to `load_crawl_file`, so
    a path outside the directory was still read. It goes through `resolve_path` now, and a test
    loads one crawl inside and one outside: the first succeeds, the second is refused with the
    directory named. Removing the check fails it with "a crawl outside the allowed directory was
    read".

60. **`resolve_crawl` could not load a directory.** Its first branch was `path.exists()`, which a
    directory also satisfies, so a directory was handed to `load_crawl_file` and failed with
    "Is a directory (os error 21)" before the candidate search below it could run. That branch
    was unreachable. The order is now `is_file` → directory candidates → database id, and both
    the compressed and the plain form are tested, each failing when the first check is reverted.

61. **An AI provider with no credential made a real request.** `AiClient::from_config` defaulted
    to `openai` with an empty key, so `sf_semantic_search` sent a live Bearer request and reported
    the 401 - an outbound call the user never asked for, and an error that reads like a rejected
    key rather than a missing one. A cloud provider now refuses locally before any request, naming
    itself; Ollama, which runs locally, still builds without a key. Removing the guard fails five
    tests with "a client was built with no key".

62. **`--export-format xls` was rejected.** The original offers `csv|xls|xlsx|gsheet`, and `xls`
    is its own format - a BIFF8 workbook with `*.xls` and the "old Excel workbook" label, written
    through POI's `HSSFWorkbook` with 256-column and 65,536-row limits. Only `xlsx` existed here,
    so a config written for the Spider failed on a format flag. `xls` now writes a real CFB/BIFF8
    container through `easyexcel-xls`, verified by reading it back: the header row and both page
    addresses survive the round trip, the file starts with the OLE2 magic, and an export past 256
    columns is refused with a message naming the limit instead of being silently truncated.

63. **The AI gating tests were environment-dependent.** `AiClient::from_config` reads
    `OPENAI_API_KEY`, `GEMINI_API_KEY` and `ANTHROPIC_API_KEY`, so on a developer machine with a
    real key exported the three "missing credential" tests failed - the guard was absent and the
    green run in CI was an accident of CI having no keys. Measured both ways: without the guard,
    3 of 5 fail with keys exported and 5 of 5 pass without. A serialised guard now clears the
    three keys and restores them on drop (so a panicking assertion does not strip the process for
    later tests), and the whole workspace passes 326/326 with the keys exported or not.

64. **The XLS column-limit test did not prove refusal.** It routed through `export_tab` and its
    success branch accepted any non-empty file, so the explicit BIFF8 guard could be removed
    without the test noticing. The writer is a public `write_xls` now, and both limits are
    exercised directly: 257 columns and 65,537 rows (the header counts) each return our own
    `Err` naming the limit and the format, and the refused path writes no file. Removing either
    guard fails the corresponding test.

65. **`extractPDFLinks` and `extractPDFLinkText` were parsed and ignored.** Nothing read a
    PDF's own hyperlinks, so a link inside a PDF was never reported or crawled - the key is
    documented as doing exactly that. `pdf::links` now reads `/Link` annotations with a `/URI`
    action, and the crawl stores them as `PDF Link` rows and queues the internal targets. Measured
    on a fixture whose PDF links a local page: `on` crawls 3 URLs, `off` crawls 2.
    Two bugs in the reader were found by testing it rather than by reading it: the search loop
    stopped on `/S /URI` and never reached the value, and the annotation-dictionary walk ran back
    into the *previous* objects and returned the catalogue (span (17, 50)) instead of the
    annotation. Both are fixed and covered.

66. **`pdf::links` reported any `/URI`, not only link annotations.** It scanned raw `/URI` and
    never checked `/Subtype`, so a document-level `/OpenAction << /S /URI ... >>` was reported as
    a hyperlink and its URL was crawled - a URL no link on the page contains. Two negative
    fixtures now pin it: `/OpenAction` on the catalogue and a `/Subtype /Screen` annotation with a
    `/URI` action both yield no links, while a real `/Subtype /Link` still does. Removing the gate
    fails both with "was reported as a hyperlink".

67. **The link text was the annotation's `/Contents`, not the visible text.** `extractPDFLinkText`
    asks for each link's text; `/Contents` is an optional annotation description and is absent on
    normal links, so the reader reported a field that usually does not exist and was wrong when it
    did. The text now comes from the page's content stream: the operators that place and show text
    (`Tm`, `Td`, `TD`, `T*`, `Tj`, `TJ`, `'`, `"`) are interpreted to get each run's origin, and the
    runs whose origin falls inside the link's `/Rect` are joined. Two links over two lines get
    their own line, an annotation description is not used, and a link over empty space reports no
    text rather than a guess. The limits are documented in the module: without font metrics the
    advance width is estimated, so two links sharing one line may be attributed imperfectly, and
    rotated text is not handled.

68. **The crawl emitted a link type the distribution does not declare.** `<video>` and `<audio>`
    both became `Media`, which is not one of the 31 types in `spec/link_types.json`; the declared
    types are `Video` and `Audio` separately, so a filter or export asking for either matched
    nothing. Measured on a fixture with both elements: the outlink export now carries
    `Video,clip.mp4` and `Audio,sound.mp3`. A second test asserts the stronger property - every
    link type a mixed crawl emits is one the distribution declares - so a future invented type
    fails rather than quietly joining the set.

69. **The link-text reader reopened the PDF allocation hole.** `stream_body`, added for
    `extractPDFLinkText`, copied the page content stream whole on both raw paths - uncompressed
    and failed-inflate - exactly the bypass closed in #53, and `maxPageSizeKb` can be raised so the
    file's own size is not a bound. Measured: a 33 MB uncompressed stream produced a 33,554,432
    byte link text with the cap at 8 MiB. Both paths go through `copy_capped` now, against a
    budget shared across the whole document (the same `MAX_DOCUMENT_BYTES` the content-stream
    reader uses), and the decoded length is asserted directly on `stream_body`: going through
    `links` cannot distinguish "capped" from "truncated mid-operator, so no text", and both yield
    `None` for an oversized stream.

70. **`Tm` read the wrong operands.** `a b c d e f Tm` puts the text origin at `e f`, but the
    operands were collected in reverse and indexes 4/5 read `b` and `a`. Text positioned with
    `Tm` - how most pages place it - never matched its link rect, so a link reported no text. The
    operands are collected in document order now and the origin is the last two. A fixture using
    `1 0 0 1 72 700 Tm` gets its text; the same operator at (2000, 2000) gets none.
71. **Only the first `/Contents` stream was read.** A page's `/Contents` is an array when the
    writer splits it, which is common, and the reader parsed the first reference only. Every
    reference is decoded and concatenated under the shared budget now, so a link whose glyphs are
    in the second stream gets its text. Fixture: `[/Contents [4 0 R 5 0 R]]` with the run only in
    object 5.

72. **Inlinks counted hyperlinks only.** `build_ctx` put a link in the inlink map only when its
    type was `Hyperlink` or `Uncrawlable`, so a stylesheet with two CSS links pointing at it
    reported `Unique Inlinks = 0`, and every `unique_inlinks == 0` predicate inherited the error.
    Measured: `style.css` had two `CSS` links to it and reported 0. Every link type counts now.
    Two predicates that mean "no *hyperlink* points here" - `CANONICALS_UNLINKED` and
    `PAGINATION_PAGINATION_NOT_IN_ANCHOR` - read a separate hyperlink set, so widening the count
    did not change what those questions ask. `PAGINATION_UNLINKED_PAGINATION_URLS` keeps using the
    count, which is what its registry description defines ("URLs contained in rel=next/prev are
    not linked to across the website").

73. **The page stream was decoded and charged once per link.** `links()` called the text reader
    for every `/URI`, and that re-decoded the page's whole `/Contents` and subtracted its size
    again. A page with twenty links and a 2 MiB stream therefore spent 40 MiB of a 32 MiB budget:
    measured, only 16 of 20 links reported text, and the work was O(links x page-size) (577 ms for
    16 links, 1126 ms for 32). Each page is decoded once now, cached by its annotation objects,
    and every rect is matched against the cached runs: 20/20 and 32/32 get text, in ~55 ms
    regardless of link count.

74. **`extractHashValue` hashed the served bytes in RENDER mode too.** The key is documented as
    "an MD5 of each page, of its rendered HTML when crawlerMode is RENDER", but the code always
    hashed `res.body`. Measured on a page whose script rewrites the DOM: STANDARD and RENDER
    produced the same hash (`c2e5ad0d...`), so a page JavaScript transforms compared equal to its
    unrendered self and the Exact Duplicates filter could not see the difference. The rendered
    markup is kept on the extraction and on the page now, and RENDER hashes it: `54eb60f4...`
    against `c2e5ad0d...` for the same document. Reverting fails with "RENDER hashed the served
    bytes, so a page JavaScript rewrites compares equal to its unrendered self".

75. **The page-text cache stored one copy of the runs per annotation.** Decoding once per page
    fixed the budget and the time, but the runs were then cloned into the map for every link
    annotation, so memory was O(annotations x runs) and the 32 MiB decode cap bounded nothing.
    Measured on one page with 20,000 text runs: 562 MB peak RSS at 400 links, 146 MB at 100, 22 MB
    at 10 - linear in link count, and 453 ms. The runs are now stored once per page and each
    annotation holds an index: 12 MB at 400 links, flat across 10/100/400, 333 ms. The regression
    test asserts the storage itself (`pages.len() == 1`, every annotation resolving to the same
    slice); cloning per annotation fails with "the single page must be decoded once: left 300,
    right 1".

76. **Five flags were accepted and never read, and six config keys were unreachable.** An audit
    of the fields nothing outside `config.rs` mentions found `crawlMobileAltLinks`,
    `extractImgSrcSet`, `storeUncrawlableLinks`, `crawlInvalidLinks` and an invented
    `extractPagination` that does not exist in the distribution at all - all parsed, all inert.
    Two were unreachable a second way: the fields were named `crawl_uncrawlable_links` and
    `extract_images_from_srcset` with no `serde` rename, so a real configuration file's
    `storeUncrawlableLinks` / `extractImgSrcSet` keys were silently ignored. Now:

    - `storeUncrawlableLinks` gates the stored `Uncrawlable` link rows, which is what
      "Pages With Uncrawlable Internal Outlinks" reads.
    - `crawlMobileAltLinks` gates the mobile annotation collected from
      `<link rel="alternate" media="...max-width...">`.
    - `extractImgSrcSet` gates srcset candidates outside RENDER; RENDER keeps them, because that
      markup is what Chrome loaded.
    - `crawlInvalidLinks` was not only ignored, the behaviour was inverted: a `hppt://` link was
      kept and requested even with the flag off, and `tel:` / `mailto:` links were stored although
      the key says "dropped either way". A misspelt scheme is now dropped unless the flag is on,
      and a known non-HTTP scheme is dropped always.
    - `extractPagination` is gone: the distribution has no such key.

    Each gate has a test that flips it and asserts the crawl or the extraction actually differs;
    re-adding the old code fails all four (`with crawlInvalidLinks off the invalid link is
    dropped`, `with storeUncrawlableLinks off, nothing search engines skip may be stored`, and
    so on).

77. **`--config` could not read a file the original had saved, and never refused a junk one.**
    A configuration saved from "Configuration > Profiles" is a `SpiderConfigPersistableState`:
    a state object whose crawl settings live under `crawlConfig`, next to `internalUrlConfig`,
    the exclude managers and the connector sections. `--config` deserialised the document as a
    flat crawl config, so every key of a real profile file was silently ignored and the crawl
    ran on defaults - measured: a profile with `crawlerMode: RENDER` crawled in SPIDER mode.
    The original instead refuses such a file with `cli.error.invalid_config` ("... isn't a crawl
    config file. You can create config files by starting the SEO Spider ... saving the config
    from the 'Configuration > Profiles' menu"), which this port never printed for `{"hello":1}`
    either. Both shapes load now and anything else is refused with that exact text; the test
    compares the message against `spec/cli.json` rather than a copy of it, and end to end a
    profile with `extractH1: false` leaves the H1 column empty where the default run shows the
    heading.

78. **`--headless` was parsed and never read.** `cli.headless` is "Run in silent mode without a
    user interface". An audit of the arguments nothing reads outside their declaration found it;
    the help text even said "always true in this port", which was not the reason - the value was
    simply discarded. There is no window to hide here, so the silent half of the contract is
    what it now means: `--headless` implies `--quiet`, and the per-file "exported ..." lines go
    away while the crawl still writes every export. Removing the one-line mapping makes the new
    CLI test fail with `--headless must be silent about the files it writes`.

79. **`sf_crawl` did not take the arguments the original documents.** The distribution builds each
    MCP tool's input schema from a `%s` template, so the spec extractor recorded no properties at
    all and nothing compared them. Reconstructing one tool's schema shows `sf_crawl` takes
    `crawl_url`, `config_path`, `auth_config_path`, `project_name` and `crawl_name`; this port
    advertised `url` and `config`, and silently ignored `config_path` - an agent written against
    the original would have had its crawl configuration dropped. Both crawl tools now accept the
    documented names (`url` stays as an alias), `config_path` goes through the same reader as
    `--config`, and the test proves the file is read *and* applied: a non-config file is refused
    with the distribution's message, and a profile with an invalid `crawlerMode` fails at the
    loader rather than being ignored.

80. **Two "extract" switches existed only here.** `extractCanonicals` and `extractHreflang` are
    not keys of the distribution's configuration - it has `crawlCanonicals`/`storeCanonicals` and
    `crawlHreflang`/`storeHreflang`, and `storeHreflang` is documented as "The Hreflang tab needs
    it". `extract_canonicals` was read nowhere at all, and `extract_hreflang` was the only thing
    filling `page.hreflang`, so the documented key controlled the link rows but not the tab they
    are read from. Both invented switches are gone; `storeHreflang` fills the field, and the test
    fails with "with storeHreflang off the Hreflang tab has nothing to show" if the gate is
    removed.

81. **`--export-tabs` refused a filter the tab itself lists.** `find_filter_key` derived the
    filter's label key from its *name*, so it only resolved filters whose label matched their key.
    `page_titles:TITLE_DUPLICATE` failed with "'TITLE_DUPLICATE' is not a filter of the 'Page
    Titles' tab" although `sf spec filters --tab page_titles` prints exactly that key: the tab
    lists the slug (`duplicate`) and the label key is `tab.page_titles.filter.duplicate`. Both
    naming styles resolve now, and an empty result can no longer come back for a filter the tab
    advertises: a new gate walks every tab's filters and resolves each by key and by label,
    failing with the full list of non-resolving ones.

82. **The mobile "Content Not Sized Correctly" issue fired for every page without a viewport.**
    Its predicate read the viewport meta, which is `MOBILE_VIEWPORT_NOT_SET`'s condition, so a
    single missing tag produced two high-priority issues on every page - measured on a five-page
    fixture: "Viewport Not Set 5" and "Content Not Sized Correctly 5" side by side. The
    distribution's description is Lighthouse's `content-width` result ("Lighthouse flags pages
    whose width isn't equal to the width of the viewport"), so the issue now reads that audit and
    stays silent without a PageSpeed row. Reverting fails with "without a content-width
    measurement the sizing issue must stay silent".

83. **The Images tab listed pages, not images, and merged every alt into one cell.** `rows_for`
    filtered only by issue tag, never by whether the page belonged to the tab, so
    `images:Missing Alt Text` returned the *document* that embedded the image - one row per page,
    with the Alt Text cell holding every alt on that page joined by " | " - while the image URL,
    which is the row the original lists, was never selected. `alt=""` and no `alt` attribute were
    also collapsed: the findings were computed per document, so both appeared as the same page.
    Rows now respect the tab's population, every embedded image is tagged on its own URL
    (`IMAGES_MISSING_ALT_TEXT` for `alt=""`, `IMAGES_MISSING_ALT_ATTRIBUTE` for no attribute,
    plus title and size findings), and an Images row carries that image's own alt and dimensions.
    Measured on a three-image fixture: `Missing Alt Attribute` returns `absent.png`,
    `Missing Alt Text` returns `empty.png`, and `good.png` lists its own description. Removing
    the population check or reading the page-level alt fails the test with "the HTML page must
    not be an Images row" and "the image's own alt, not the page's concatenation".

    Two follow-ups, found by reading the fix against a URL embedded twice: the *findings* were one
    definition and the *cell values* another, so the tagger marked a URL when any embedding lacked
    alt text while the export showed the first embedding - `Missing Alt Text` could list a URL
    whose cell held a perfectly good alt. Rows now pick an embedding that matches the active
    filter (`image_row_for` takes the filter key), the two copies of the findings are one function
    (`issues::image_row_tags`), and the `?` in both loops became `continue`: one unresolvable
    `src` used to abort the whole scan, leaving every later image untagged and the row empty.

84. **`config_path` and `auth_config_path` bypassed `--allowed-directory`.** The two arguments
    the crawl tools take were read straight from the caller's string, while every other path this
    server touches goes through `resolve_path`. A client could therefore name any JSON file on the
    machine and read its values back through `sf_get_config_spider`: measured with a file outside
    the permitted directory, `threads` went 5 -> 7 and `maxTitleLengthChars` 60 -> 11, and the
    crawl was accepted. Both paths are resolved now, `sf_crawl` and `sf_crawl_from_list` refuse
    with "path '...' is outside the allowed directory ...", the configuration is unchanged after
    a refusal, and a file inside the directory still applies. Restoring the direct read fails the
    test with "sf_crawl accepted a path outside the allowed directory".
    A static gate now walks the server's own source for every `arg("...path...")` and requires
    `resolve_path` within the next few lines; it immediately found a second case,
    `sf_crawl_from_list`'s `list_mode_file`, which the crawl core reads from disk itself.

85. **A failed render was reported as a successful one.** Chrome ran in a container that cannot
    initialise its sandbox, because `SF_CHROME_NO_SANDBOX` was honoured only on the DevTools path
    and not on the one-shot `--dump-dom` render this mode uses. Chrome exited with no DOM, and
    `render()` returned an empty result with **no error**, so RENDER mode hashed the served bytes
    and left the page looking rendered - "gated = faked" in its worst form, where the failure was
    invisible in every export. Three faults, all now fixed: the sandbox switch is one function
    read by both browser paths, an empty render is an error carrying Chrome's stderr tail, and the
    error is written to the page's JS errors from outside the "we got markup" branch (the only
    branch that used to report it, and the one that cannot run when there is no markup). Measured
    in CI before: `render_mode_hashes_the_rendered_html` failed inside 1.27 s with the served
    bytes' own hash.

86. **CI installed Chrome after the test step.** The RENDER-mode tests need a real browser, so on
    a clean runner they failed rather than skipped - the push build for `6cca82c` failed while the
    `workflow_dispatch` run of the same commit passed, because that one found a cached Chrome. The
    setup step now runs before the tests and the test step pins `SF_CHROME` and
    `SF_CHROME_NO_SANDBOX`, so the lookup cannot silently fall back.

87. **Four of the Images tab's eight issue filters could never select a row.** `image_row_tags`
    covered only alt-text, title and size-attribute findings, so `Over N kB`,
    `Alt Text Over N Characters`, `Background Images` and `Incorrectly Sized Images` stayed tagged
    on the HTML document. Once the tab admitted only image resources, those four exports came back
    empty - measured: all four returned 0 rows on a page that carried each finding. Now the tag
    function takes the configuration and the fetched resource: byte size decides `Over N kB`,
    `maxImageAltText` decides the alt length, display-versus-natural width decides
    `Incorrectly Sized`, and background images are extracted as URLs (`extracted from` style
    attributes and `<style>` blocks), emitted as image links so the resource is actually fetched,
    and tagged on the URL they point at. The gate is exhaustive rather than sampled: it enumerates
    the tab's eight issue filters from `spec/filters.json` and requires each to select a row,
    failing with "Images filters that select no image URL: [...]" when any of the four is untagged.

88. **Every `url()` in a stylesheet was treated as a background image.** `css_urls` scanned the
    whole `<style>` block and every `style` attribute, so `@font-face src:url(font.woff2)`,
    `cursor:url(pointer.cur)`, `list-style-image` and `mask-image` all became background images -
    and, because background images are emitted as image links so the resource is fetched, the font
    and the cursor file were *requested as images* and listed in the Images tab. Measured on a page
    with one `@font-face`, one `list-style-image` and one `background-image`: the crawl fetched
    `font.woff2`, `bullet.png` and `bg.png` and tagged all three `Background Images`. The
    declaration now decides: `css_background_urls` reads only `background` / `background-image`
    values, ends them at a `;` or `}` outside parentheses so `url(data:image/png;base64,..)` is not
    cut, and the same page now fetches and tags only `bg.png`. Untagging by reverting to the
    blanket scan fails with "/font.woff2 is not a background image".

89. **Eight structural filters could never select a page.** The Directives, Canonicals, Hreflang
    and Pagination tabs each list a *presence* filter beside their issue filters - `Index`,
    `Follow`, `Contains Canonical`, `Self Referencing`, `Contains hreflang`,
    `Contains Pagination`, `First Page`, `Paginated 2+ Pages`. They are `STAT` filters, so the
    analyser never tagged a page with them and each export came back empty even when the crawl had
    exactly what they name: measured on a page with a self canonical, an hreflang annotation and a
    `rel=next`, all eight returned nothing while `DIRECTIVES_NOINDEX` and friends worked. Each is
    derived now from the fields the issue filters beside it already read (`meta_robots`/`X-Robots-Tag`
    for Index and Follow, the canonical list for the two canonical filters, `hreflang`, and
    `rel_next`/`rel_prev`). The regression asserts the exact page set for all eight, and disabling
    any single one fails naming that key ("assertion `left == right` failed: PAGINATION_FIRST_PAGE").

90. **Eight more presence filters were never produced.** The same class as the entry above, found
    by enumerating every `STAT` filter whose tab shows an issue list: `STRUCTURED_DATA_CONTAINS_
    STRUCTURED_DATA`, `_MICRODATA_URLS`, `_JSONLD_URLS`, `_RDFA_URLS`, `_GOOGLE_FEATURE_DETECTED`,
    `SECURITY_HTTPS`, `AMP_NON_INDEXABLE` and `SITEMAPS_URLS_IN_SITEMAP`. All eight returned
    nothing on a crawl carrying exactly what they name. RDFa needed a field of its own - its types
    join the shared type list, so the format could not be told apart - which the extraction now
    records. Each of the eight is asserted against an exact page set, and disabling any one fails
    naming that key.

91. **The Custom Extraction and Custom Search tabs could not filter by slot.** Each lists one
    filter per configured slot ("Extractor 1", "Filter 2"), but nothing produced
    `CUSTOM_EXTRACTOR_N` or `CUSTOM_FILTER_N`, so every per-slot export came back empty while
    `All` listed the pages. A page now carries the key of each slot whose extractor produced a
    non-empty value (or whose search term matched at least once), named by the same column the
    export uses. The regression builds two extractors and two searches and asserts the exact page
    set per slot; removing either loop fails naming its key.

92. **The three custom rule sets were never configurable.** The distribution keeps them beside
    `crawlConfig` in their own objects - `customExtractionConfig.filters`,
    `customSearchConfig.searches`, `customJavaScriptConfig.jsSnippets` - but `merge_config_file`
    read only `crawlConfig`, so a profile's custom extraction, search and JavaScript rules were
    silently dropped, and a profile that configured *only* custom rules was refused as "not a
    crawl config file". Three further mismatches sat behind that: a CSS selector is `CSSPATH` (not
    our invented `css`), a search rule names its pattern `query` and its kind `mode` (`TEXT` or
    `REGEX`), and a snippet's body is `javascript` with `type` deciding whether it produces a
    column. With those fixed, Custom JavaScript extraction is **implemented** rather than absent:
    the snippets run against the live page over DevTools, `seoSpider.data(...)` fills the column
    and `seoSpider.error(...)` reports a failure, an ACTION snippet gets no column, and unnamed
    snippets are numbered so two of them cannot overwrite one cell. Verified end to end in Chrome:
    `3`, the page title, a `window` value the served HTML does not contain, and
    `ERROR: deliberate failure`.

93. **`performanceConfig` and `duplicateConfig` were read as nothing.** They are profile sections of
    their own, so a profile that set a rate limit or a duplicate threshold was treated as if it had
    said nothing and the crawl ran at the defaults. Both are read now, with the distribution's own
    key names mapped onto ours (`urlRequestsPerSecond`, `similarityThreshold`, `autoAnalyse`), and
    an explicit `crawlConfig` value still wins over the section. The rate became a decimal: the
    original stores 2.5 requests per second, and this port's `u32` made the whole profile fail to
    load.

94. **`contentConfig` was read as nothing, and `includeHiddenContent` did nothing.** The section
    holds `soft404Phrases` and `includeHiddenContent`, both settings this port already had as fields
    but never filled: a profile's soft-404 phrases were ignored, and the hidden-content switch was
    inert because `visible_text` skipped `hidden` elements unconditionally. The switch is honoured
    now - attribute only, so a class or a `data-` attribute named `hidden` is not one - and both
    keys are read from the section. A file that configured only this section was also refused as
    "not a crawl config file", because the emptiness check looked at the flow keys and the custom
    lists but not the section values.

95. **`autoAnalyse` could never turn analysis off, and its default was wrong.** The flag gated
    nothing - `finalize` always ran the analysis pass - and the field defaulted to `true` where the
    distribution documents `false`. A crawl therefore always paid for the cross-page analysis and
    always had duplicate groups and link scores, whatever the profile said. The pass now runs only
    when the flag is set, and the default matches: the per-URL findings (title, description, alt,
    response code, indexability) still describe every page, while the duplicate groups, link scores
    and canonical-chain findings stay empty until analysis runs, which is exactly how the setting
    is described. Two fixtures that need those findings now ask for the analysis explicitly.

    The CLI ran a *second* analysis pass unconditionally after connector enrichment, which made
    the setting meaningless for every command-line crawl regardless of the core fix: measured,
    `linkScore` was 0.08 with and without it. That pass honours the flag now, and the CLI test
    asserts `0.0` by default and a positive score with `duplicateConfig.autoAnalyse` set.

## Bugs the behavioural tests found

Each of these passed a string-presence check while being dead, or was wrong in a way only
a fixture exposed:

1. `URL_GA_TRACKING_PARAMETERS` read `URL_GA_TRACKING`; the producer wrote
   `URL_GA_TRACKING_PARAMS`. Silent `false` forever.
2. `LINKS_EMPTY_HREF_OUTLINKS` used `forms_count > 0 && false`, and the selector only
   matched `a[href]`, so href-less anchors were never counted.
3. `JAVASCRIPT_CONTAINS_JS_LINKS` / `_JS_CONTENT` sat in the render-only branch despite
   being served-HTML facts.
4. `HREFLANG_OUTSIDE_HEAD` compared `h.source == "HTML" && false`.
5. `JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG` was a literal `false`.
6. Four `STRUCTURED_DATA_*` issues were literals and **no validator existed**; `sd_validate.rs`
   now checks schema.org required/recommended properties and Google rich-result rules for 29 types.
7. `AMP_OTHER_VALIDATION_ERRORS` was a literal `false`.
8. `ACCESSIBILITY_RULE_IMAGE_REDUNDANT_ALT` and `_FRAME_TITLE` were literals.
9. `near_duplicate_similarity` was never written, so the column was always empty.
10. `missing_head` / `multiple_heads` / `head_not_first` read the parsed DOM, which the
    HTML parser repairs; they now read the served markup.
11. Near duplicates used a hand-rolled SimHash. Decompiling
    `org.codelibs.minhash` 0.5.0 and `NearDuplicateCrawlAnalysisRunTask` gave the exact
    algorithm: whitespace-word shingles, 128 murmur3_128 functions × 2 bits, bit-agreement
    similarity, and `round(200 × (clamp(sim, 0.5, 1) − 0.5))` scoring. `minhash.rs` now
    reproduces it byte for byte, pinned against an independent reference implementation.
12. `URL_NON_ASCII_CHARACTERS` tested `is_ascii()` on a percent-encoded URL, which is
    always true; it now decodes the path first.
13. `URL_BROKEN_BOOKMARK` could never fire because `normalize` strips fragments; the
    fragment is now carried on the link row.
14. `SECURITY_BAD_MIME_TYPE` compared the served type to the kind derived from that same
    type — tautologically equal. It now compares against the URL extension.
15. `SOCIAL_*_IMAGE_*` could never fire because `og:image` / `twitter:image` were never
    fetched. They are now queued as image resources.
16. A broken image (404 served as HTML) was invisible to the social image checks because
    `image_status` only indexed pages whose kind was `Image`.
17. `RESPONSE_CODE_INTERNAL_REDIRECT_LOOP` never matched: the crawler overwrote the
    fetcher’s "Redirect Loop" status, and the predicate is now chain-based.
18. Meta-refresh and script redirects never set `redirect_type`, so those two response-code
    filters were dead.
19. The URL tab's `All` filter was emitted only for internal **non-HTML** pages, so
    `URL: All` exported images and PDFs and nothing else.
20. A robots-blocked page was created without a content kind, so
    `RESPONSE_CODE_INTERNAL_BLOCKED` could never fire — every blocked page looked like a
    blocked resource.
21. `h2_non_sequential` compared the headings *before* the first H2, a set that cannot
    contain an H2, so the filter was unreachable. It now looks for a skipped level after the
    first H2.
22. `VALIDATION_RESOURCE_OVER_X_MB` required a non-HTML page but lived inside the HTML-only
    block, so it was unreachable. It now runs for every internal non-HTML resource.
23. The PSI parser stored only `numericValue`, but the mobile audits (`target-size`,
    `viewport`, `font-size`) carry only a `score`, so every mobile filter was unreachable on
    real PageSpeed data. It now falls back to the score.
24. `JAVASCRIPT_CONTAINS_JS_LINKS` and `_JS_CONTENT` were pushed twice, once inside the
    render block and once outside it. Now pushed once.
25. `HREFLANG_INCONSISTENT_LANGUAGE_RETURN_LINKS` sat in an `else if` after the canonical
    check, so any alternate whose target carried a canonical was never checked for a
    mismatched return language. The two checks are now independent.
26. Four mapped rules ship as `enabled:false` in axe (`color-contrast-enhanced`,
    `meta-refresh-no-exceptions`, `identical-links-same-purpose`,
    `landmark-complementary-is-top-level`). `runOnly` keeps them in the run but does not switch
    them on, so those four filters could never report. `run_axe` now sets `enabled:true`.
27. The HIGH / MEDIUM / ISSUE / WARNING / OPPORTUNITY filters existed only as registry keys:
    nothing ever put them into a page's issue list, so the Spider's severity filters showed no
    URLs. They are now derived from the findings a page carries.
28. The axe manifest parser split rustfmt's multi-line tuples on commas, so 25 of the 73
    proven-firing rules were silently dropped from the count.
31. The meta-description pixel budget defaulted to 990; the Spider's own constant is 985, so
    the over-pixel filter fired late. Title pixel widths also came from a per-character glyph
    model that was off by up to 37px on ordinary copy. Both now use the advance table of the
    bundled `SfRoboto-Regular` at 20px/14px, generated by `tools/font_metrics.py`.
32. `urlencoding` used `NON_ALPHANUMERIC`, which also encodes `-`, `.`, `_` and `~`, so a
    Search Console site became `example%2Ecom`. Legal but rejected by stricter proxies; the
    unreserved set is now preserved.
31. The coverage gate itself under-counted: its argument splitter treated the trailing comma
    that rustfmt writes as a fourth empty argument, so every multi-line `support::fires(…)`
    call was skipped. Correcting it moved the measured figure from 201 to 225 without adding
    a single test — the tests already existed.

33. The Sitemaps tab routed filters to the wrong kind of row. `SITEMAPS_URLS_IN_SITEMAP`
    is a `STAT` filter, and routing keyed on `stat` sent it to the sitemap *file* list, so it
    exported the file instead of the URLs inside it. The same rule went the other way for
    `SITEMAPS_OVER_50K_URLS` and `SITEMAPS_OVER_50_MB`: they are issue filters about the file,
    so they were routed to pages and could never select anything. The key decides now, and the
    two limit filters apply their own predicate. Measured on a fixture whose sitemap lists two
    of three pages: `URLs in Sitemap` went from `sitemap.xml` to `index.html`,
    `sitemap-only.html`, and the two limit filters went from "every file" to the file that is
    actually over the limit. The MCP exporter and the CSV path also built sitemap rows with
    separate copies of the same mapping, and the MCP one filled five columns against the other's
    ten; both reach `sitemap_file_rows` now. `sf_export_seo_element_urls` goes through
    `tab_rows`, so the tab decides what a row is for MCP too. The desktop interface carried its
    own selection rule and its own label resolver: it selected pages for every Sitemaps filter,
    so `All` showed an empty grid and a zero count while the CSV export listed the file. It uses
    `find_filter_key` and `sitemap_files_for_filter` now, and the file filters count the files.
    The tab counters were also raw issue-tag counts, which made them disagree with the grids the
    same window shows: `Validation`, `Mobile` and `AI` read `0` against three rows because their
    `All` filter has no tag, and `Missing Alt Text` read `2` against one image row because the
    analyser writes that tag on the embedding page too, while `HTTP` read `10` against seven
    because it is written on resources the Security tab never lists. The counters now ask the
    grid's own rule and respect tab membership, and a test asserts counter == rows for every
    filter of every tab.

34. `--output-folder` was ignored by the `report` subcommand. It defaulted to the working
    directory, so `sf --output-folder out report crawl.json.gz` wrote `crawloverview.html` into
    whatever directory the caller was in and printed a relative path. It now honours the flag.

35. The report's URL explorer applied a hardcoded one-key-per-tab filter, and any tab without
    an entry in that map (Sitemaps) fell through to every URL: picking Sitemaps listed the whole
    crawl, and picking Images listed the embedding HTML page as well as the image. Each page now
    carries the tabs it belongs to, computed with the same rule the exports use, and the explorer
    filters on that.

36. The URL detail panel listed the tab-filter tag store as findings. `page.issues` carries
    `INTERNAL_ALL`, `RESPONSE_CODE_ALL`, `URL_ALL`, and the severity words `HIGH`, `ISSUE` and
    `OPPORTUNITY` that the type filters select on, so one image page reported thirteen problems
    where it had four. The panel filters to registered issues now, the same rule
    `Crawl::issue_counts` has always used.

37. `sf_export_seo_element_urls` did not do what its own description promises. The contract the
    distribution publishes says the tool writes the file in the background and returns export
    metadata with one sample row, that `max_rows` limits the export, and that `urlContent` is
    added only when named in `data_fields`. It wrote every row synchronously, returned no task id
    and no sample, and ignored both arguments, so a caller following the description polled
    `sf_task_status` for a task that never existed. It does all four now; image bytes are not
    retained by this crawler, so `urlContent` is null for an image rather than invented.
    `sf_bulk_export_page_content` and `sf_export_embeddings` write in the background too, and
    `sf_generate_report`, `sf_generate_bulk_export` and `sf_load_crawl` record their task, so
    `sf_task_status` never reports an unrelated earlier task. Those three still return after the
    write rather than before it: the file is ready when the call returns, and the status says
    `succeeded`.

38. Rendering ignored the distribution's own key names. `allowRenderScreenShots`,
    `storeChromeConsoleLog`, `flattenShadowDomHtml` and `flattenIframeHtml` were spelled
    `enableScreenshots` / `enableConsoleLog` / `flattenShadowDom` / `flattenIframes`, so a real
    profile's screenshot and console settings were dropped without a word: measured, a RENDER
    crawl with `allowRenderScreenShots` produced no screenshot at all. The names match now, and
    `flattenIframeHtml` only applies while `flattenShadowDomHtml` is on, as documented.

39. A screenshot requested with `allowRenderScreenShots` produced nothing even with the key
    read, because it went down the one-shot `--dump-dom` path. Measured: Chrome asked for both
    `--dump-dom` and `--screenshot` in one invocation returns no DOM and no PNG. A screenshot now
    uses the DevTools path, which returns both from one visit; measured after the fix, 9 KB of
    PNG and the rendered HTML.

40. Chrome's own process stderr was collected as the page's JavaScript errors. A headless
    macOS Chrome prints `CVDisplayLinkCreateWithCGDisplay failed`, so a page containing no script
    at all carried four "JavaScript errors" and fired `JAVASCRIPT_PAGES_WITH_JS_ERRORS`. Stderr
    describes the browser process and stays out of `errors`; the page's own output arrives over
    DevTools.

41. Every rendered crawl left scratch directories behind, one `sf-rendered-*` per crawl, and
    a fixed `sf-rendered` before that. The screenshot path is the hash of the URL, so two crawls of
    the same URL overwrote each other's capture. The directory is now per crawl, created only when
    a screenshot is wanted, and removed when the crawl finishes. Measured after the fix: zero
    directories left by a full suite, and the screenshot still stored on the page.

42. `sf_cancel_task` did not cancel anything. It set a status string while the write carried
    on; the partial file stayed at the caller's path, and the writer then overwrote `cancelled`
    with `succeeded` when it finished. A write is now chunked and cancellable between chunks,
    goes to a `<path>.part` sibling that is renamed into place only after the last cancellation
    check, and a cancelled write leaves nothing behind. Measured with a 60,000-page crawl:
    `running` -> `cancelling` -> `cancelled`, and no file at the requested path.

43. A late-finishing older export could publish over a newer task. Task ids were generated
    but never compared, so the state was written unconditionally; measured, a 103 MB export
    finishing after a three-row one reported its own row count and path on the newer task's id.
    A write now publishes only while its own id is still current, and the rule is a pure
    function so it is pinned without a timing race.

44. `max_rows` built every row and then sliced. Asking for three rows of a 60,000-row crawl
    cost the same as asking for all of them, which is why two overlapping exports finished at
    almost the same moment instead of racing. The limit is applied while the rows are built.

45. Chrome's profile directory was deleted immediately after the kill signal, while Chrome was
    still writing into it, so `remove_dir_all` failed part-way and left an `sf-cdp-*` tree behind
    on every CDP render. The drop waits for the process, then retries the removal; measured, the
    render tests now leave zero directories.

46. Turning screenshots on silently turned `resizeToContent` on. `allowRenderScreenShots`
    routed through `render_with_resize`, which resized unconditionally and discarded the result.
    Measured on one page with `resizeToContent` false in both runs: a 500x645 viewport with
    screenshots off and 756x469 with them on.

47. `renderWindowConfig` was never read. The distribution nests it inside `crawlConfig` with
    `width`, `height`, `deviceScaleFactor`, `isMobile`, `touchEnabled` and `resizeToContent`;
    this port looked for a sibling `renderConfig`, so a profile's viewport had no effect at all.
    All six are read now, and the mobile and touch settings, which had never been applied
    anywhere, reach the browser.

48. The DevTools path set the viewport after navigation. A page's own script had already run
    against the browser's default metrics: a configured 500x645 reported `inner=756x469` even
    though the emulation call had succeeded. The viewport is applied before `Page.navigate`.

49. Two render paths disagreed about the viewport. `--dump-dom` cannot emulate a device - it
    reported 500x645 as 500x558 (its own window chrome) and ignored touch and
    `deviceScaleFactor` - so a crawl's metrics depended on which path it happened to take.
    RENDER now has one path, DevTools, so the viewport means the same thing everywhere.

50. No test could tell a resized render from an un-resized one, because the rendered markup
    cannot show the resize: a page's own script runs during the load, which is before
    `resizeToContent`. `RenderResult` now reports the viewport read back from the browser, and the
    screenshot test asserts the configured 500x645 is unchanged with screenshots on and off while
    `resizeToContent` grows a 4,000 px page to 500x4016. Injecting "a screenshot implies a resize"
    fails it with `(500, 4016, true)`.

51. The one-shot `--dump-dom` path had the same profile-directory race as the CDP path: it
    removed the tree while Chrome was still closing into it, leaving an `sf-render-*` directory
    behind. It retries the removal briefly now.

52. A failed `resizeToContent` was discarded. With the failure forced, the render reported no
    error and the engine viewport stayed at the configured 500x645 - the same evidence a resize
    that worked on a short page leaves, so the setting could be faked silently. It is a render
    error now, naming the setting.

53. A navigation that could not be reached was reported as a successful render. `Page.navigate`
    answers with `errorText` when it cannot reach the URL; that was ignored, so Chrome's own
    "this site cannot be reached" page became the page's DOM with no error. Measured against the
    discard port: `error: None`, 185 KB of HTML, and the configured viewport. The crawl now
    records the failure.

54. The screenshot test's short page could not prove the resize ran. Measured, a short page
    reports 500x645 with `resizeToContent` both on and off; only a tall one differs (500x4016).
    The test uses a 4,000 px fixture and asserts the unresized run stays short; injecting a short
    page fails it with `did not grow the viewport on a 4,000 px page: (500, 645, true)`.

55. A resize that ran but did not fit the page was invisible. A first attempt compared the
    resulting height against the configured one and called it a failure, which was wrong: a short
    page legitimately stays at the configured height, measured 500x645 with `resizeToContent` both
    on and off. That heuristic is gone. What replaced it is a named branch, `after_resize`, whose
    failure case is asserted directly, plus the measured fact that `resize_checked` against a dead
    browser returns an error instead of a clean result.

56. The reported viewport claimed things it had not observed. It returned a `Viewport` built
    from `Page.getLayoutMetrics`: `deviceScaleFactor` came from `cssVisualViewport.scale` (the
    pinch-zoom scale, always 1) and `mobile`/`touch` were hardcoded false. Measured on a 390x844,
    three-times-scale mobile profile, the page saw `dpr=3, touch=true` while the result said
    `dsf=1, touch=false`. The result is an `ObservedViewport` read from the page's own runtime,
    with no `mobile` field, because DevTools cannot read that flag back.

57. Two render tests launching Chrome at once could pick the same port. `free_port` closes its
    probe socket before Chrome binds, so a parallel crawl loses the race with `Chrome DevTools
    endpoint did not start on port ...`. Launch retries with a fresh port, which is what a caller
    running two crawls needs anyway.

58. Concurrent Chrome launches shared a profile directory. The name was
    `sf-cdp-{pid}-{millis}`, and launches in one process share both: measured, 500
    simultaneous calls produced 2 unique names. The second Chrome was handed the first one's
    profile, refused to start, and the launch then waited out the full endpoint timeout before
    retrying - which is why `render_viewport` took ~32s in parallel and ~1.2s with
    `--test-threads=1`. An atomic sequence in the name fixed it: the suite's render time went
    from 32s to 1.2s.

59. The launch retry was unconditional. A missing or unusable browser cannot be fixed by a
    different port, but every failure was retried three times, so a certain fault could take up
    to 90s to report. Only an endpoint that did not come up, or an explicit bind failure, is
    retried now; a missing browser is reported in under a millisecond.

60. Thirteen settings were accepted that the distribution has no setting for. No class in
    `seo.spider.config` declares a `@JsonProperty` for `maxTitleLengthChars`,
    `maxMetaDescriptionLength`, `maxH1Length`, `maxImageAltText`, `maxImageSizeKb`,
    `maxValidDocumentSize`, `maxValidResourceSize`, `renderTimeoutMillis` or their siblings, and
    the CLI has no flag either, so a profile could set them and the original would ignore them.
    They are `content::thresholds` constants now: the filters fire at exactly the same values
    (30-60 characters and 561 px for a title, 70-155 and 985 px for a description, 100 kB, 2 MB,
    30 s), and the config no longer claims to configure them. The count went from 187 keys to
    174, and `the_thresholds_with_no_setting_are_not_config_keys` fails if one comes back.

61. Twenty-two distribution keys were misnamed, three unused keys were invented, `merge_json`
    failed on aliases, and ten profile sections were unread. Keys like `maxThreads`,
    `urlRequestsPerSecond`, `maxURLLength`, `maxPageSizeBytes`, `maxLinks`, `maxRedirects`,
    `max5xxRetries`, `perDepthCrawlLimit`, `respectCanonical`, `respectHsts`,
    `respectSelfRefMetaRefresh`, `crawlAmpHtmlLinks`, `storeAmpHtmlLinks`, `extractPageTitles`,
    `extractXRobots`, `calculateReadability`, `inspectAccessibility`, `storeOriginalHtml`,
    `isGreenWebHost`, `nearDuplicateChecking`, `onlyIndexableForDuplicates`,
    `searchAllSubdomains` and `uriMaxCharacters` now serialize under the distribution's own
    names with legacy aliases normalised before merge (previously `merge_json` inserted both the
    canonical key and the alias and failed serde with `duplicate field`). Three invented unused
    keys (`confirmDirectives`, `issueSettings`, `crawlSubdomains`) are gone, `category_keys`
    tracks the renamed keys, and `merge_config_file` now reads `crawlAnalysisConfig`,
    `spiderStructuredDataConfig`, `userAgentConfig`, `excludeManager`, `customHttpHeadersConfig`,
    `issueOverridesConfig`, `filterWatermarkConfig`, `linksFilterConfig`, `urlRewritingConfig`
    and `internalUrlConfig.{crawlOutsideStartFolder,rawInternalString}`.

62. `maxLinks` (`max_links_per_url`) was never enforced. A page with more links than `maxLinks`
    stored and queued every one of them; `crawl.rs` now truncates discovered links per page to
    `maxLinks` before storing or crawling.

63. `searchAllSubdomains` did not classify subdomain links as internal. `extract.rs` marked
    links internal only on exact host equality and `crawl.rs` never recomputed `link.is_internal`
    against `cfg.is_internal`, so with `crawlExternalLinks` off sibling subdomains were dropped
    and link rows were recorded as external. HTML links, PDF links and meta refresh targets now
    use `cfg.is_internal`.

64. `urlRewritingConfig` (previously `urlRewritingRules`) was parsed and never applied.
    `urls::rewrite` now runs the seven distribution steps in exact order (`convertToHttps`,
    `wwwMode`, `trailingSlashMode`, `convertToLowercase`, `percentEncodingMode`, parameter
    removal from query and `;name=value` path segments, then chained `regexRules`) across list
    URLs, discovered links, redirects, meta refreshes and sitemap entries.

65. `issueOverrides` was parsed and never applied, and used invented field names (`enabled`,
    `type`, `priority`) instead of the distribution's `disabled`, `typeOverride` and
    `priorityOverride`. Disabled issues are now omitted from Issues Overview, crawl summaries,
    briefs and dashboards while remaining in their tab filters, and type/priority overrides apply
    everywhere issues are summarized.

66. Omitted CLI boolean flags clobbered `true` values from `--config`, and `databasePath` was
    never read. `sfcli` assigned `cfg.respect_noindex = args.respect_noindex` (and likewise for
    `respect_canonicals`, `save_crawl`, `overwrite_output`, `timestamped_output`, sitemaps,
    connectors and embeddings) unconditionally, resetting profile settings back to `false`, and
    always opened the default SQLite path. Flags now only override when passed, and
    `Store::open_for_config` honours `databasePath`.

67. `Browser::launch_once` polled DevTools for the full 30-second timeout even after the child
    process had already exited, and `Browser::launch` retried that timeout three times (90+
    seconds for a broken `SF_CHROME` or immediate startup crash). `launch_once` now checks
    `child.try_wait()` on each poll tick and returns the process exit status and stderr tail
    immediately, retrying only when stderr indicates a bind conflict (`hash_rendered` dropped
    from ~96s to ~1.4s).

68. Exhaustive constructor-default parity audit across all 25.2.0 config classes
    (`SpiderCrawlConfig`, `SpiderInternalURLConfig`, `SpiderPerformanceConfig`,
    `SpiderFilterWatermarkConfig`, `DuplicateConfig`, `SpiderStructuredDataConfig`,
    `ContentConfig`, `SpiderRenderWindowConfig` / `RenderWindowSize.GOOGLEBOT_MOBILE`,
    `CrawlAnalysisConfig`, `SpiderURLReWritingConfig`). `SpiderConfig::default()` and
    `RenderWindow::default()` now match every mapped constructor default (including `crawlSWF` /
    `storeSWF = true`, `checkLinksOutsideFolder = true`, `crawlOutsideStartFolder = true`,
    `searchDepthLimit = 0`, `maxNumQueryStrings = 5`, `limitCrawlTotal = true` /
    `crawlTotalLimit = 5_000_000`, `perDepthCrawlLimit = 1_000`, `maxURLLength = 10_000`,
    `maxPageSizeBytes = 50_000_000`, `maxRedirects = 10`, `max5xxRetries = 0`,
    `autoThrottleEnabled = true`, `crawlRelNextPrev = false`, `crawlHreflang = false`,
    `crawlSitemaps` / `crawlSpecifiedSitemaps = false`, `crawlAmpHtmlLinks` /
    `storeAmpHtmlLinks = false`, `crawlMobileAltLinks` / `storeMobileAltLinks = false`,
    `storeUncrawlableLinks = false`, `ignoreNonIndexableUrlsForIssues = true`,
    `ignorePaginatedUrlsForDuplicateFilters = true`, `extractHttpHeader` / `extractCookies = false`,
    `calculateReadability = true`, `extractPDFLinks = true`, `extractJsonLd` / `extractMicrodata` /
    `extractRdfa = false`, `cookieStorage = SESSION`, `allowRenderScreenShots` /
    `flattenShadowDomHtml` / `flattenIframeHtml = true`, `renderWindowConfig = 411x731 @ 1.0
    resizeToContent=true`, `highCrawlDepth = 3`, `highInternalOutlinks = 1_000`,
    `highExternalOutlinks = 10`, `includeHiddenContent = true`).
    `spider_config_defaults_match_distribution_constructors` pins every mapped default in one
    table.
69. Aligning the constructor defaults uncovered two runtime parity bugs that had been masked by the
    old defaults:
    - `ignoreNonIndexableUrlsForIssues` in `issues.rs` previously gated *every* HTML issue block
      through `eligible()`, suppressing non-indexable-specific checks (`DIRECTIVES_*`,
      `CANONICALS_CANONICALISED`, `CANONICALS_NON_INDEXABLE_CANONICAL`, `PAGINATION_*`,
      `HREFLANG_*`, `LINKS_*`, `SECURITY_*`, `SITEMAPS_NON_INDEXABLE_URL_IN_SITEMAP`,
      `GA_NON_INDEXABLE_WITH_GA_DATA`, `GSC_NON_INDEXABLE_WITH_GSC_DATA`) whenever the flag was
      true. It now gates only the on-page issue families (`TITLE_*`, `META_DESCRIPTON_*`, `H1_*`,
      `H2_*`, `CANONICALS_MISSING`, `CONTENT_*`, `SOCIAL_*`, `STRUCTURED_DATA_*`, `GA_NO_GA_DATA`,
      `GSC_NO_DATA`, `SITEMAPS_NOT_IN_SITEMAP`), matching the original tab evaluators.
      `ignore_non_indexable_urls_gates_only_on_page_filters` proves the split.
    - `extract.rs` only read `<link rel="alternate" media="...max-width...">` when
      `crawlMobileAltLinks` was true, so `storeMobileAltLinks = true` with
      `crawlMobileAltLinks = false` dropped the link. Extraction now runs when either
      `crawlMobileAltLinks` or `storeMobileAltLinks` is true, with `storeMobileAltLinks` deciding
      whether it is recorded on the page row.
70. Implemented LanguageTool-backed spelling and grammar checking (`crates/sfcore/src/spelling.rs`),
    wiring config, crawl execution, issues, exports and reports end-to-end:
    - Added `LanguageToolConfig`, `IgnoreWordsConfig` and `LanguageModeData` to `SpiderConfig`
      (`languageToolConfig` in `SpiderConfigPersistableState`, matching `LanguageToolConfig.java`
      defaults including `spellCheckEnabled = false`, `grammarCheckEnabled = false`, and
      `disabledGrammarRules["en-GB"] = ["OXFORD_SPELLING_GRAM", "OXFORD_SPELLING_Z_NOT_S"]`).
    - Wired checking into `crawl.rs` over each HTML page's extracted content area, primary meta
      description (`meta_descriptions.first()`, matching `id1170731297.id(...)`) and primary title
      (`titles.first()`, matching `id1220036145.id523839099()`) — using the rendered DOM's title,
      meta description, content area and `lang` attribute whenever `RENDER` mode succeeds,
      independently of `storeRenderedHtml` — populating `page.spelling_errors`,
      `page.grammar_errors`, `page.total_language_errors` and structured `page.language_errors`
      (`Content` -> `Meta Description` -> `Title` order matching `id704034140`, with each source
      segment capped independently at `MAX_LANGUAGE_ERRORS = 400` matching `id1274404172`, up to 1200
      per page), firing `CONTENT_LANGUAGE_ERRORS_MISSPELT` and `CONTENT_LANGUAGE_ERRORS_GRAMMAR`,
      and populating the Content tab columns, `all_spelling_errors` / `all_grammar_errors` bulk
      exports and `language_error` / `language_error_summary` reports.
    - Requires a LanguageTool `/v2/check` HTTP server (`SF_LANGUAGETOOL_URL`) when enabled and
      fails closed: failed/unavailable checks leave `page.{spelling,grammar,total_language}_errors`
      as `None` (never `0`), record `page.language_check_error` and `crawl.errors`, render
      `"Error"` in Content tab columns, refuse `all_spelling_errors` / `all_grammar_errors` bulk
      exports and `language_error` / `language_error_summary` reports, fail MCP crawl tasks, and
      cause `sf` to exit nonzero before writing exports or reports. An explicit non-parity opt-in
      (`SF_SPELLING_HEURISTIC=1`) runs an English-only (`en-*`) offline heuristic and errors on
      non-English languages instead of reporting them clean.
    - Verified end-to-end against a local LanguageTool `/v2/check` server and failure paths in
      `crates/sfcore/tests/spelling_grammar.rs` and
      `cli_spelling_flag_populates_language_errors_and_reports` in `crates/sfcli/tests/cli_parity.rs`.
71. Wired Custom JavaScript execution (`ACTION` and `EXTRACTION` snippets) into
    `render_over_devtools` (the active `RENDER` crawl path, which previously dropped all custom
    JavaScript snippets) and implemented the remaining `seoSpider` snippet APIs:
    - `ACTION` snippets now run on the live page before HTML capture, screenshots and
      `EXTRACTION` snippets (honouring optional `actionTimeoutSecs`, capped at 300 s).
    - `EXTRACTION` snippets now await returned `Promise`s and support `seoSpider.loadScript(src)`,
      `seoSpider.saveText(text, filePath, append)` and `seoSpider.saveUrls(urls, dirPath)`
      (resolving relative paths under `outputFolder`).
    - Verified end-to-end against real Chrome in `crates/sfcore/tests/custom_rules.rs`
      (`snippet_save_text_and_save_urls_write_files` and
      `devtools_render_and_crawl_run_custom_js_actions_promises_and_saves`).
72. Fixed `UrlRewritingConfig::is_active()` in `crates/sfcore/src/config.rs` to treat
    `percent_encoding_mode != PercentEncodingMode::None` as active (matching
    `SpiderURLReWritingConfig.java` line 156), and guarded steps 1–3 in
    `crates/sfcore/src/urls.rs::rewrite` so default `UPPER`-only mode uppercases percent-escapes
    (`%2f%2a` -> `%2F%2A`) without re-normalising unrelated URLs. Verified for both
    `UrlRewritingConfig::default()` directly and an end-to-end default crawl in
    `url_rewriting_transforms_urls_before_crawl` (`crates/sfcore/tests/config_honoured.rs`).
73. **An external URL was crawled, not just checked.** `crawlExternalLinks` is "Check External
    Links": the URL is requested so its response can be reported. The links and resources found
    on that external page were queued like any internal page's, so a crawl requested another
    site's scripts and continued from every external page it reached. Measured on a fixture: a
    page linking to one external URL also requested that URL's `/partner.js` and
    `/partner-deeper`. Links are now recorded and queued only for a page in scope
    (`an_external_page_is_checked_and_its_own_links_are_not_followed`); a `nofollow` external
    link was already left alone and the same test pins that.

    "In scope" is not "internal". The first version of this fix gated on `is_internal`, which
    is measured against the first start URL alone, so in a list of URLs on two sites the
    second site's URLs were external and lost the outlinks and resources the user had asked
    about; a second sitemap in Sitemap mode did the same. A page is in scope when it is
    internal *or* the user supplied it: a start URL, a list URL, an entry of a sitemap in
    Sitemap mode, or the page one of those redirects to. A sitemap entry on another site in a
    spider crawl is a URL the crawl found, and stays a dead end
    (`a_listed_url_on_another_site_keeps_its_links`,
    `a_supplied_sitemaps_url_on_another_site_keeps_its_links`).
74. **The desktop grid showed twelve fields this port chose, for every tab.** The export of the
    same tab wrote the tab's own columns, so the screen and the CSV disagreed. The grid is now
    `exports::tab_rows`, paged, sorted and searched on the server; numbers sort as numbers
    (a text sort put 100 before 9) and empty cells sort last in both directions.
75. **`sf ui --host` printed the address and bound another.** The flag defaulted to `0.0.0.0`,
    the banner repeated it, and the server always listened on `127.0.0.1`. The host is honoured
    now and defaults to the loopback address, because the interface has no login.
76. **"URLs with at least one issue" counted every URL.** The window's status line counted pages
    whose tag list was not empty, and every page carries its tab-population tags
    (`INTERNAL_ALL`, `RESPONSE_CODE_ALL`). It counts pages with a registered issue now.
77. **A crawl could not be stopped.** `crawl::run_until` takes a stop flag: once set, the queue
    is dropped, the requests in flight finish and the pages fetched so far are analysed like a
    complete crawl (`a_running_crawl_refuses_a_second_and_stops_on_request`).
78. **Two temporary directories with the same name were one directory.** `TempDir::new` named
    its directory after the caller's label and the process id, so two live values with one
    label shared a path and each removed it under the other: two tests using one helper, or
    two export downloads at once. Each value now has a path of its own.
79. **The desktop tests could drive each other's server.** Each test picked a free port number
    and let the server bind it afterwards; another test could take the port in between, and
    the first then read that test's crawl. The listener is bound once and handed to the server.

## Deliberate differences

- The GUI is served rather than native: `sf gui` opens a local window in your browser. The
  tabs, filters, columns and detail panel carry the original's information; the layout is its
  own (a sidebar of views rather than a tab strip over a lower window) and so is the chrome.
- CLI flags, filter keys, report names, column names and MCP tool names match the
  original, so scripts and agent integrations port unchanged.
- Spelling and grammar checking requires a LanguageTool `/v2/check` server configured via
  `SF_LANGUAGETOOL_URL` (this port does not bundle the distribution's Java LanguageTool jars).
  When spelling or grammar checking is enabled without a server — or when the configured server
  fails — the error is surfaced in `crawl.errors` and CLI stderr rather than silently falling back
  or reporting pages clean. Setting `SF_SPELLING_HEURISTIC=1` opts into a non-parity English-only
  (`en-*`) offline heuristic (which still rejects non-English languages and never masks failures of
  a configured LanguageTool server).
- Custom JavaScript snippets run over DevTools in RENDER mode only; a STANDARD crawl has no
  page to evaluate them against, so their columns stay empty there. Paths passed to
  `seoSpider.saveText` and `seoSpider.saveUrls` are confined beneath `outputFolder`
  (absolute paths, `..` traversal, symlinks, FIFOs/special files, and hard links beneath
  `outputFolder` are rejected; on Unix, directory traversal and file opens run relative to an
  opened `outputFolder` directory fd via `mkdirat` + `openat(..., O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK)`
  with `fstat` `S_IFREG` + `st_nlink <= 1` validation prior to `ftruncate` so symlink-swap TOCTOU
  races, blocking FIFOs, and pre-validation truncations cannot occur).
- `spec/mcp_tools.json` carries every tool's name and description but not its input schema: the
  distribution builds each schema from a `%s` template filled at run time, sometimes from
  expressions rather than literals, so a general extractor would guess. The argument names were
  read by hand where they matter and the two crawl tools are covered by a test (`crawl_url`,
  `config_path`, `auth_config_path`, `project_name`, `crawl_name`); the rest of the surface is
  this port's own. This is recorded rather than papered over with partial data.
## Why 95 axe rules cannot all be firing-verified

Eleven of the mapped rules are reported by axe as **incomplete**, never as a violation. Axe's
own metadata sets `reviewOnFail` or `isViolation:false` for them because they need human
judgement: a server-side image map may or may not be a problem, duplicate ids referenced by
ARIA need a person to confirm intent, a video without captions needs someone to check whether
captions exist elsewhere. Writing a fixture that "proves" one of them would require disabling
axe's own safety flag, which would prove nothing about the rule.

Six more (`aria-braille-equivalent`, `frame-focusable-content`, `color-contrast-enhanced`,
`skip-link`, `landmark-complementary-is-top-level`, `meta-refresh-no-exceptions`) returned
`pass` or `inapplicable` for every fixture attempted, so no evidence was obtained and none is
claimed.

Both groups are recorded here rather than counted as implemented.
