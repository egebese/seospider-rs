# Contributing

## Ground rules

**Never claim a filter works without a test that proves it fires.** The repository enforces
this: `crates/sfcore/tests/spec_coverage.rs` counts a filter as behaviourally proven only when
an assertion names it as a literal in one of four recognised shapes.

```rust
support::fires(&crawl, &url, "TITLE_MISSING");                       // one key
crate::proves!(crawl, base; "/p" => "TITLE_MISSING");                // one key per pair
assert!(flagged(&crawl, "http://h/x", "GSC_NO_DATA"));               // one key
assert!(got.iter().any(|i| i == "H1_MISSING"));                      // one key
```

Excluded on purpose: comments, `!flagged`, `!…any(`, and `||` chains. One self-test
(`the_proven_counter_ignores_comments_negatives_and_ors`) checks that exclusion still works.

A predicate pinned to a literal (`push(&mut out, "X", false)`) fails
`no_issue_predicate_is_hardcoded_dead`.

## Adding a behavioural test

1. Pick a filter from `spec/issue_registry.json`.
2. Add an HTTP fixture in `crates/sfcore/tests/issue_behaviour_*.rs` that contains the defect.
3. Assert it fires with `support::fires`, and add a clean sibling asserted with
   `support::silent`.
4. Raise the floor in `proven_filter_count_is_measured_from_assertions` to the new count.
5. Update the number in `docs/PARITY.md`, `README.md` and `skill/SKILL.md`.

## Checks before a pull request

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Changing the desktop interface

The window's source is `ui/`; what the binary serves is `crates/sfcli/assets/index.html`, the
build output, which is committed so `cargo build` needs no Node toolchain. After a change:

```sh
cd ui && bun install --frozen-lockfile && bun run lint && bun run build
```

CI rebuilds the bundle and fails if the committed file differs, so a change to `ui/` that was
not built cannot ship. The window computes nothing: anything it shows comes from an endpoint
in `crates/sfcli/src/gui.rs`, which takes it from `sfcore`.

## Regenerating the spec

`spec/*.json` is generated from a local Screaming Frog install:

```sh
python3 tools/extract_spec.py --jar "/Applications/Screaming Frog SEO Spider.app/Contents/java/app/ScreamingFrogSEOSpider.jar" --jadx /tmp/jadxout --out spec
```

Do not hand-edit `spec/`; fix the extractor instead. The invariants are asserted by
`every_tab_filter_is_registered`.
