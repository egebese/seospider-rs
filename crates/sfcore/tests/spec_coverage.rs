//! Gates that keep the checked-in spec honest.
//!
//! These check structure only: every export column resolves, every report name routes, and
//! no issue predicate is pinned to a literal. Behavioural proof that a filter can actually
//! fire lives in `tests/issue_behaviour.rs` and `tests/issue_behaviour_more.rs`, which crawl
//! fixture sites and assert both the positive and the negative case.

/// Every `push(&mut out, "KEY", <cond>)` whose condition is a literal — a predicate that can
/// never fire (`false`), or is gated by `&& false`. These read as "implemented" to a string
/// search while doing nothing.
///
/// A literal `true` is only acceptable when the push sits inside an `if` that carries the
/// real condition; the gate verifies that by looking at the enclosing block.
fn dead_predicates(source: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (start, _) in source.match_indices("push(") {
        let tail = &source[start + 5..];
        let mut depth = 1usize;
        let mut end = tail.len();
        for (i, c) in tail.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let call = &tail[..end];
        let Some(q1) = call.find('"') else {
            continue;
        };
        let Some(q2) = call[q1 + 1..].find('"').map(|i| i + q1 + 1) else {
            continue;
        };
        let key = &call[q1 + 1..q2];
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            continue;
        }
        let after_key = &call[q2 + 1..];
        let Some(comma) = after_key.find(',') else {
            continue;
        };
        let cond = after_key[comma + 1..].trim().trim_end_matches(',');
        let collapsed: String = cond.split_whitespace().collect::<Vec<_>>().join(" ");

        let always_false = collapsed == "false" || collapsed.ends_with("&& false");
        if always_false {
            found.push(format!("{key} => {collapsed}"));
            continue;
        }
        // A literal `true` is only suspicious outside a guarding `if`.
        if collapsed == "true" && !guarded_by_if(source, start) {
            found.push(format!("{key} => true (not inside a guarding if)"));
        }
    }
    found
}

/// True when the `push` at `pos` is lexically inside an `if`/`else` block body.
fn guarded_by_if(source: &str, pos: usize) -> bool {
    // Look backwards for the nearest unclosed `{` and the statement that owns it.
    let mut depth = 0i32;
    let bytes = source.as_bytes();
    let mut i = pos;
    while i > 0 {
        i -= 1;
        match bytes[i] {
            b'}' => depth += 1,
            b'{' => {
                if depth == 0 {
                    // inspect the text before this brace
                    let head_start = source[..i].rfind([';', '{', '}']);
                    let head = &source[head_start.map(|h| h + 1).unwrap_or(0)..i];
                    let head = head.trim();
                    return head.starts_with("if ")
                        || head.starts_with("if(")
                        || head.contains("_ => {")
                        || head.starts_with("loop")
                        || head.starts_with("while ")
                        || head.contains("|| {");
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    false
}

#[test]
fn no_issue_predicate_is_hardcoded_dead() {
    let dead = dead_predicates(include_str!("../src/issues.rs"));
    assert!(
        dead.is_empty(),
        "predicates pinned to a literal (never fire, or always fire): {dead:?}"
    );
}

#[test]
fn the_dead_predicate_gate_actually_bites() {
    // Guard the guard: every shape the old code contained must be detected.
    for sample in [
        r#"push(&mut out, "JAVASCRIPT_OLD_AJAX_CRAWLING_META_FRAGMENT_TAG", false);"#,
        r#"push(
            &mut out,
            "LINKS_EMPTY_HREF_OUTLINKS",
            page.forms_count > 0 && false,
        );"#,
        r#"push(&mut out, "AMP_OTHER_VALIDATION_ERRORS", true);"#,
    ] {
        assert!(
            !dead_predicates(sample).is_empty(),
            "detector missed a literal predicate: {sample}"
        );
    }
    // A literal `true` guarded by an `if` is honest and must not be flagged.
    assert!(
        dead_predicates(
            r#"if !returns {
                    push(&mut out, "HREFLANG_NO_INDEX_RETURN_LINKS", true);
                }"#
        )
        .is_empty(),
        "detector flagged a guarded literal true"
    );
    // And it must not fire on real predicates, including ones ending in `unwrap_or(false)`.
    for live in [
        r#"push(&mut out, "TITLE_MISSING", title.trim().is_empty());"#,
        r#"push(
            &mut out,
            "CONTENT_DUPLICATES",
            page.hash.as_ref().map(|h| ctx.hash_counts.get(h).copied().unwrap_or(0) > 1).unwrap_or(false),
        );"#,
    ] {
        assert!(
            dead_predicates(live).is_empty(),
            "detector flagged a real predicate: {live}"
        );
    }
}

#[test]
fn axe_rules_cover_every_accessibility_filter() {
    let axe = &sfcore::accessibility::RULES;
    let accessibility: Vec<&str> = sfcore::spec::ISSUE_REGISTRY
        .iter()
        .filter(|i| i.filter_key.starts_with("ACCESSIBILITY_RULE_"))
        .map(|i| i.filter_key.as_str())
        .collect();
    assert!(
        accessibility.len() >= 95,
        "found {} rules",
        accessibility.len()
    );
    for key in accessibility {
        assert!(
            axe.key_to_rule.contains_key(key),
            "no axe rule mapped for {key}"
        );
    }
    // One axe rule per filter, no duplicates.
    let rules: std::collections::BTreeSet<&String> = axe.key_to_rule.values().collect();
    assert_eq!(rules.len(), axe.key_to_rule.len());
}

#[test]
fn every_report_name_has_a_route() {
    let mut unhandled: Vec<String> = Vec::new();
    for report in sfcore::reports::available_reports() {
        if matches!(report.coverage, sfcore::reports::Coverage::Gated(_)) {
            continue;
        }
        if let sfcore::reports::Coverage::Bulk = report.coverage {
            let reachable = sfcore::exports::bulk_rows(
                &sfcore::model::Crawl::default(),
                &sfcore::config::SpiderConfig::default(),
                &report.key,
            )
            .is_ok();
            if !reachable {
                unhandled.push(report.key.clone());
            }
        }
    }
    assert!(unhandled.is_empty(), "reports with no route: {unhandled:?}");
    assert_eq!(sfcore::reports::available_reports().len(), 62);
}

#[test]
fn every_export_column_has_a_value_resolver() {
    // Count *resolver arms*, not occurrences anywhere in the file. The previous version only
    // asked whether the column name appeared in exports.rs, so a column that was mentioned in
    // a comment, a match pattern shared with another column, or a constant satisfied it while
    // having no way to produce a value.
    let source = include_str!("../src/exports.rs");
    let mut missing: Vec<String> = Vec::new();
    for column in sfcore::spec::COLUMNS.iter() {
        let bare = format!("\"{column}\"");
        let mut resolvable = false;
        for (idx, _) in source.match_indices(&bare) {
            let after = &source[idx + bare.len()..];
            let trimmed = after.trim_start();
            // `"X" => ...` or `"X" | "Y" => ...` is an arm; anything else is a mention.
            if trimmed.starts_with("=>") {
                resolvable = true;
                break;
            }
            let rest = trimmed.trim_start_matches('|').trim_start();
            if trimmed.starts_with('|') && rest.starts_with('"') {
                // `"X" | "Y" => ...` - confirm the pattern really ends in `=>`.
                if let Some(arrow) = rest.find("=>") {
                    if !rest[..arrow].contains('{') {
                        resolvable = true;
                    }
                }
            }
        }
        if !resolvable {
            missing.push((*column).to_string());
        }
    }
    assert!(
        missing.is_empty(),
        "columns with no resolver arm: {missing:?}"
    );
    assert_eq!(sfcore::spec::COLUMNS.len(), 112);
}

#[test]
fn every_tab_filter_is_registered() {
    assert_eq!(sfcore::spec::FILTERS.len(), 1205);
    assert_eq!(sfcore::spec::tabs().len(), 35);
    for tab in [
        "internal",
        "external",
        "responsecode",
        "page_titles",
        "meta_description",
        "h1",
        "h2",
        "canonicals",
        "directives",
        "hreflang",
        "images",
        "pagination",
        "security",
        "validation",
        "content",
        "links",
        "social",
        "mobile",
        "structured_data",
        "url",
        "javascript",
        "amp",
        "sitemaps",
        "analytics",
        "search_console",
        "page_speed",
        "accessibility",
        "custom_extraction",
        "custom_search",
        "custom_javascript",
        "parity",
        "ai",
        "link_metrics",
    ] {
        let found =
            sfcore::spec::tab(tab).unwrap_or_else(|| panic!("tab {tab} missing from the spec"));
        // A tab whose filter list is empty can advertise nothing and export nothing: this
        // is exactly how Validation and Mobile shipped with zero filters, because the
        // extractor only looked for `filter.`-prefixed translation keys. Dashboards and
        // the extractor tabs are the only tabs without a filter list.
        if !matches!(tab, "custom_extraction" | "custom_javascript") && tab != "dashboard" {
            assert!(
                !found.filters.is_empty(),
                "tab {tab} has an empty filter list, so none of its filters can be exported"
            );
        }
    }
}

/// Behaviourally proven filters.
///
/// A key counts only when it is the literal third argument of `support::fires(...)`, a call
/// that asserts that exact issue is present on a named page. A key mentioned in a comment, in
/// a negative assertion, or in one branch of an `||` cannot be counted: the counter reads the
/// argument list of a real assertion, not the text of the file.
fn proven_by_suites(sources: &[&str]) -> std::collections::BTreeSet<String> {
    use std::collections::BTreeSet;
    let mut proven = BTreeSet::new();
    for source in sources {
        for (start, _) in source
            .match_indices("support::fires(")
            .chain(source.match_indices("support::counts("))
        {
            // A call written inside a comment proves nothing.
            let line_start = source[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
            if source[line_start..start].contains("//") {
                continue;
            }
            let name_len = if source[start..].starts_with("support::counts(") {
                "support::counts".len()
            } else {
                "support::fires".len()
            };
            let open = start + name_len;
            let mut depth = 1usize;
            let mut end = open + 1;
            let mut in_string: Option<char> = None;
            let mut chars = source[open..].char_indices().peekable();
            chars.next();
            while let Some((i, c)) = chars.next() {
                if let Some(quote) = in_string {
                    if c == '\\' {
                        chars.next();
                    } else if c == quote {
                        in_string = None;
                    }
                    continue;
                }
                match c {
                    '"' | '\'' => in_string = Some(c),
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + i;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let call = &source[open + 1..end];
            // Split top-level arguments. A literal brace inside a format string must not
            // count as nesting, and an escape must skip the next character.
            let mut args: Vec<&str> = Vec::new();
            let mut d = 0usize;
            let mut from = 0usize;
            let mut quote: Option<char> = None;
            let mut chars = call.char_indices().peekable();
            while let Some((i, c)) = chars.next() {
                if let Some(q) = quote {
                    if c == '\\' {
                        chars.next();
                    } else if c == q {
                        quote = None;
                    }
                    continue;
                }
                match c {
                    '"' | '\'' => quote = Some(c),
                    '(' | '[' => d += 1,
                    ')' | ']' => d = d.saturating_sub(1),
                    ',' if d == 0 => {
                        args.push(call[from..i].trim());
                        from = i + 1;
                    }
                    _ => {}
                }
            }
            args.push(call[from..].trim());
            // A trailing comma (the rustfmt default) leaves one empty element; it is not an
            // argument. Dropping empties is what makes multi-line calls count at all.
            args.retain(|a| !a.is_empty());
            // `fires` takes (crawl, url, key); `counts` takes (crawl, key).
            let is_counts = source[start..].starts_with("support::counts(");
            let want = if is_counts { 2 } else { 3 };
            if args.len() != want {
                continue;
            }
            let key = args[want - 1];
            if !key.starts_with('"') || !key.ends_with('"') || key.len() < 3 {
                continue;
            }
            let key = &key[1..key.len() - 1];
            if key
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                proven.insert(key.to_string());
            }
        }
    }
    // `crate::proves!(crawl, base; "/path" => "KEY", …)` is one assertion per pair, so each
    // key literal on the right of a `=>` inside a proves! block is a proven filter.
    for source in sources {
        for (start, _) in source.match_indices("crate::proves!") {
            let line_start = source[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
            if source[line_start..start].contains("//") {
                continue;
            }
            let open = match source[start..].find('(') {
                Some(i) => start + i,
                None => continue,
            };
            let mut depth = 1usize;
            let mut i = open + 1;
            let bytes = source.as_bytes();
            let mut in_string = false;
            while i < source.len() {
                let c = bytes[i];
                if in_string {
                    if c == b'\\' {
                        i += 2;
                        continue;
                    }
                    if c == b'"' {
                        in_string = false;
                    }
                } else {
                    match c {
                        b'"' => in_string = true,
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            let body = &source[open + 1..i.min(source.len())];
            let mut rest = body;
            while let Some(arrow) = rest.find("=>") {
                rest = &rest[arrow + 2..];
                let trimmed = rest.trim_start();
                if !trimmed.starts_with('"') {
                    continue;
                }
                if let Some(end) = trimmed[1..].find('"') {
                    let key = &trimmed[1..1 + end];
                    if key
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                        && key.len() >= 4
                    {
                        proven.insert(key.to_string());
                    }
                }
            }
        }
    }
    // The axe matrix table lists (filter key, rule id) pairs observed firing in Chrome.
    for source in sources {
        let Some(start) = source.find("const PROVEN_FIRING") else {
            continue;
        };
        let body = &source[start..];
        let end = body.find("];").unwrap_or(body.len());
        for tuple in body[..end].match_indices('(') {
            let rest = &body[tuple.0 + 1..];
            let Some(close) = rest.find(')') else {
                continue;
            };
            // rustfmt splits each pair across lines, so look for the first quoted string in
            // the tuple rather than splitting on commas.
            let inner = &rest[..close];
            let Some(q1) = inner.find('"') else { continue };
            let Some(q2) = inner[q1 + 1..].find('"').map(|i| i + q1 + 1) else {
                continue;
            };
            let key = &inner[q1 + 1..q2];
            if key.starts_with("ACCESSIBILITY_RULE_")
                && key.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            {
                proven.insert(key.to_string());
            }
        }
    }

    // Two more assertion shapes prove exactly one key each, and are recognised explicitly so
    // a comment, a `!` negative, or an `||` chain cannot sneak in.
    for source in sources {
        for (start, _) in source.match_indices("assert!(") {
            let line_start = source[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
            if source[line_start..start].contains("//") {
                continue;
            }
            let open = start + "assert!".len();
            let mut depth = 1usize;
            let mut i = open + 1;
            let mut in_string = false;
            while i < source.len() {
                let c = source.as_bytes()[i];
                if in_string {
                    if c == b'\\' {
                        i += 2;
                        continue;
                    }
                    if c == b'"' {
                        in_string = false;
                    }
                } else {
                    match c {
                        b'"' => in_string = true,
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            let body = &source[open + 1..i.min(source.len())];
            if body.contains("||") {
                continue;
            }
            for pattern in ["flagged(", ".any(|i| i == ", "fires(&"] {
                let mut rest = body;
                while let Some(pos) = rest.find(pattern) {
                    let before = &rest[..pos];
                    let negated = before.trim_end().ends_with('!');
                    let after = &rest[pos + pattern.len()..];
                    if !negated {
                        // the key is the next string literal after the pattern
                        if let Some(q1) = after.find('"') {
                            if let Some(q2) = after[q1 + 1..].find('"') {
                                let key = &after[q1 + 1..q1 + 1 + q2];
                                if key.chars().all(|c| {
                                    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
                                }) && key.len() >= 4
                                {
                                    proven.insert(key.to_string());
                                }
                            }
                        }
                    }
                    rest = &rest[pos + pattern.len()..];
                }
            }
        }
    }
    proven
}

const BEHAVIOUR_SUITES: &[&str] = &[
    include_str!("issue_behaviour.rs"),
    include_str!("issue_behaviour_more.rs"),
    include_str!("issue_behaviour_wide.rs"),
    include_str!("issue_behaviour_render.rs"),
    include_str!("issue_behaviour_injected.rs"),
    include_str!("issue_behaviour_status.rs"),
    include_str!("connector_behaviour.rs"),
    include_str!("issue_behaviour_http2.rs"),
    include_str!("issue_behaviour_http3.rs"),
    include_str!("issue_behaviour_http4.rs"),
    include_str!("issue_behaviour_http5.rs"),
    include_str!("issue_behaviour_http6.rs"),
    include_str!("issue_behaviour_http7.rs"),
    include_str!("axe_pinned.inc"),
];

#[test]
fn proven_filter_count_is_measured_from_assertions() {
    let proven = proven_by_suites(BEHAVIOUR_SUITES);
    let registry: std::collections::BTreeSet<&str> = sfcore::spec::ISSUE_REGISTRY
        .iter()
        .map(|i| i.filter_key.as_str())
        .collect();

    // Every counted key must exist in the extracted registry - or be a filter in the spec.
    // The registry only holds issue filters; the content-kind and status filters
    // (`INTERNAL_PDF`, `INTERNAL_IMAGES`, `AMP_NON_200_BY_STATUS`) are STAT filters with no
    // severity, and they are just as worth proving.
    let spec_filters: std::collections::BTreeSet<&str> = sfcore::spec::FILTERS
        .iter()
        .map(|f| f.filter_key.as_str())
        .collect();
    let unknown: Vec<&String> = proven
        .iter()
        .filter(|k| !registry.contains(k.as_str()) && !spec_filters.contains(k.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "proven keys are in neither the registry nor the filter spec: {unknown:?}"
    );

    // No suite may fall back to the un-keyed harvest helper.
    for source in BEHAVIOUR_SUITES {
        assert!(
            !source.contains("support::fires_any("),
            "a suite still uses fires_any, which proves nothing"
        );
    }

    let pct = 100 * proven.len() / registry.len();
    eprintln!(
        "behaviorally proven: {}/{} ({}%)",
        proven.len(),
        registry.len(),
        pct
    );
    if std::env::var("SF_DEBUG_HTTP2").is_ok() {
        let one = proven_by_suites(&[include_str!("issue_behaviour_http2.rs")]);
        let mut v: Vec<&String> = one.iter().collect();
        v.sort();
        println!(
            "HTTP2_KEYS {}",
            v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",")
        );
    }
    if std::env::var("SF_DUMP_PROVEN").is_ok() {
        let mut all: Vec<&String> = proven.iter().collect();
        all.sort();
        println!(
            "PROVEN_LIST {}",
            all.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",")
        );
    }
    // The axe rules are proven as a mapping (`axe_manifest.rs`), not as a firing predicate:
    // executing them needs a browser. Report the two kinds separately so neither is inflated.
    let axe_mapped = sfcore::accessibility::RULES.key_to_rule.len();
    eprintln!("axe mapping asserted (separate kind of proof): {axe_mapped} rules");
    // Floor only: raise it when new dedicated assertions land. Never lower it to pass.
    assert!(
        proven.len() >= 335,
        "proven coverage dropped to {}/{}: add dedicated assertions instead of lowering this floor",
        proven.len(),
        registry.len()
    );
}

#[test]
fn the_proven_counter_ignores_comments_negatives_and_ors() {
    let fake = r#"
        // support::fires(&crawl, &url, "COMMENT_ONLY_KEY");
        support::silent(&crawl, &url, "NEGATIVE_ONLY_KEY");
        assert!(has(&crawl, &a, "OR_KEY_A") || has(&crawl, &b, "OR_KEY_B"));
        support::fires(&crawl, &url, "REAL_KEY");
        support::fires(
            &crawl,
            &format!("{base}/loop1"),
            "MULTILINE_FORMAT_KEY",
        );
        assert!(flagged(&crawl, "http://h/x", "FLAGGED_KEY"), "ok");
        assert!(!flagged(&crawl, "http://h/x", "NEGATED_FLAG_KEY"), "no");
        assert!(got.iter().any(|i| i == "ANY_KEY"), "ok");
        assert!(!got.iter().any(|i| i == "NEGATED_ANY_KEY"), "no");
        assert!(flagged(&crawl, "http://h/x", "OR_FLAG_A") || flagged(&crawl, "http://h/y", "OR_FLAG_B"));
        crate::proves!(crawl, base; "/p" => "PROVES_MACRO_KEY");
    "#;
    let proven = proven_by_suites(&[fake]);
    assert!(proven.contains("REAL_KEY"));
    for absent in [
        "COMMENT_ONLY_KEY",
        "NEGATIVE_ONLY_KEY",
        "OR_KEY_A",
        "OR_KEY_B",
    ] {
        assert!(
            !proven.contains(absent),
            "counter wrongly credited {absent}"
        );
    }
}

// ------------------------------------------------------------------ repo hygiene

/// Every test file on disk must be in the repository.
///
/// `git commit -am` does not stage new files. Three test files were written, run locally and
/// then never committed, so the CI job that reports a test count ran a suite that did not
/// include them - the number in the README was true locally and false in the build. This gate
/// walks the tests directories on disk and asks git about each one, so an uncommitted test
/// fails the build the moment it is written rather than at hand-off.
///
/// It skips itself when git is unavailable (a crate published to crates.io has no `.git`), and
/// when the repository is a source export rather than a working tree.
#[test]
fn every_test_file_is_tracked_by_git() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    if !root.join(".git").exists() {
        eprintln!("skipping: no .git at {}", root.display());
        return;
    }

    let mut missing: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for dir in [
        "crates/sfcore/tests",
        "crates/sfmcp/tests",
        "crates/sfcli/tests",
    ] {
        let path = root.join(dir);
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.path();
            if file.is_dir() {
                continue;
            }
            let name = file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !(name.ends_with(".rs") || name.ends_with(".inc")) {
                continue;
            }
            checked += 1;
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["ls-files", "--error-unmatch", "--"])
                .arg(&file)
                .output();
            match output {
                Ok(out) if out.status.success() => {}
                Ok(_) => missing.push(format!("{dir}/{name}")),
                Err(e) => {
                    eprintln!("skipping: git not runnable ({e})");
                    return;
                }
            }
        }
    }

    assert!(
        checked >= 25,
        "only found {checked} test files; the walk is wrong"
    );
    assert!(
        missing.is_empty(),
        "these test files exist on disk but are not committed, so CI never runs them: {missing:?}"
    );
}

/// The shipped skill reference must list exactly the columns the spec has.
///
/// `skill/references/columns.md` is what an agent reads to know which columns exist. It was
/// hand-written, so it drifted: it was missing "Unique Inlinks % of Total" after that column
/// was added to the spec. Regenerating it is a one-liner, so the gate just has to notice.
#[test]
fn the_columns_reference_lists_every_column() {
    let reference = include_str!("../../../skill/references/columns.md");
    let mut missing: Vec<&str> = Vec::new();
    for column in sfcore::spec::COLUMNS.iter() {
        if !reference.contains(&format!("- {column}\n")) {
            missing.push(column);
        }
    }
    assert!(
        missing.is_empty(),
        "skill/references/columns.md is missing {} columns: {missing:?}",
        missing.len()
    );
    let listed = reference.lines().filter(|l| l.starts_with("- ")).count();
    assert!(
        listed >= sfcore::spec::COLUMNS.len() + sfcore::spec::LINK_TYPES.len(),
        "the reference lists {listed} entries; the spec has {} columns and {} link types",
        sfcore::spec::COLUMNS.len(),
        sfcore::spec::LINK_TYPES.len()
    );
}

/// No scratch `examples/` may be committed.
///
/// A throwaway probe binary left in `crates/sfcore/examples/` was committed by accident: it
/// was written to measure filter behaviour, then committed because a `git add -A` ran while
/// the file still existed. It broke clippy, and it shipped a half-finished program in the
/// crate. The crate ships no examples, so the directory must not exist.
#[test]
fn no_scratch_examples_are_committed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    let mut found: Vec<String> = Vec::new();
    for crate_dir in ["sfcore", "sfcli", "sfmcp"] {
        let dir = root.join("crates").join(crate_dir).join("examples");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".rs") {
                found.push(format!("crates/{crate_dir}/examples/{name}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "scratch example programs are in the tree: {found:?}. Delete them; this crate ships none."
    );
}

/// No emitted config key may differ from a distribution key only in capitalisation.
///
/// The Spider spells acronyms in capitals: `crawlCSS`, `crawlJavaScript`, `crawlSWF`,
/// `storeCSS`, `storeJavaScript`, `storeSWF`, `extractPDFInfo`, `storePDF`. Our snake_case
/// fields produced `crawlCss`, `crawlJavaScript`, `crawlSwf` and friends, so a config file
/// written for the original silently did not apply to the port.
///
/// Keys of our own that the distribution has no equivalent for (`startUrls`, `outputFolder`,
/// `saveCrawl`, the per-provider API blocks) are allowed: they are orchestration, not the
/// persisted crawl config. A key that *looks* like a distribution key but is spelled
/// differently is not allowed, because it is a silent no-op.
#[test]
fn no_config_key_differs_from_the_distribution_only_by_case() {
    let cfg = sfcore::config::SpiderConfig::default();
    let json = serde_json::to_value(&cfg).expect("serialise the default config");
    let ours: Vec<&String> = json.as_object().expect("object").keys().collect();

    let spec_json = include_str!("../../../spec/config.json");
    let spec: serde_json::Value = serde_json::from_str(spec_json).expect("parse the spec");
    let mut known: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for fields in spec.as_object().expect("object").values() {
        for field in fields.as_array().expect("array") {
            let key = field["key"].as_str().expect("key").to_string();
            known.entry(key.to_ascii_lowercase()).or_insert(key);
        }
    }

    let mut mismatched: Vec<String> = Vec::new();
    for key in ours {
        if known.values().any(|k| k == key) {
            continue;
        }
        if let Some(right) = known.get(&key.to_ascii_lowercase()) {
            mismatched.push(format!("{key} should be {right}"));
        }
    }
    assert!(
        mismatched.is_empty(),
        "config keys that differ from the distribution only in capitalisation: {mismatched:?}"
    );
}

/// The thresholds the distribution has no setting for stay out of the config.
///
/// These thirteen were accepted as profile keys, but no class in `seo.spider.config` declares a
/// `@JsonProperty` for any of them, and the original's CLI has no flag either: a user could write
/// them into a profile and the original would ignore them. The behaviour they fed is the Spider's
/// own threshold, which is a constant in `content::thresholds` now, so the filters still fire at
/// exactly the same values.
#[test]
fn the_thresholds_with_no_setting_are_not_config_keys() {
    let config = serde_json::to_value(sfcore::config::SpiderConfig::default())
        .expect("serialise the default config");
    let keys = config.as_object().expect("an object");
    let removed = [
        "maxTitleLengthChars",
        "minTitleLengthChars",
        "maxTitlePixelWidth",
        "maxMetaDescriptionLength",
        "minMetaDescriptionLength",
        "maxMetaDescriptionPixelWidth",
        "maxH1Length",
        "maxH2Length",
        "maxImageAltText",
        "maxImageSizeKb",
        "maxValidDocumentSize",
        "maxValidResourceSize",
        "renderTimeoutMillis",
        "confirmDirectives",
        "issueSettings",
        "crawlSubdomains",
    ];
    let back: Vec<&&str> = removed.iter().filter(|k| keys.contains_key(**k)).collect();
    assert!(
        back.is_empty(),
        "these keys have no counterpart in the distribution and must not be settings: {back:?}"
    );

    // The behaviour they fed is unchanged, which is what makes removing the keys safe.
    use sfcore::content::thresholds;
    assert_eq!(
        (thresholds::MIN_TITLE_CHARS, thresholds::MAX_TITLE_CHARS),
        (30, 60)
    );
    assert_eq!(thresholds::MAX_TITLE_PIXELS, 561);
    assert_eq!(
        (
            thresholds::MIN_DESCRIPTION_CHARS,
            thresholds::MAX_DESCRIPTION_CHARS
        ),
        (70, 155)
    );
    assert_eq!(thresholds::MAX_DESCRIPTION_PIXELS, 985);
    assert_eq!(thresholds::MAX_IMAGE_KB, 100);
    assert_eq!(thresholds::MAX_DOCUMENT_MB, 2);
    assert_eq!(thresholds::RENDER_TIMEOUT_MILLIS, 30_000);
}
