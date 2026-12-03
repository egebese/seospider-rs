//! Axe rules proven to fire in a real browser.
//!
//! This file is the *mapping* half. The behavioural half is `axe_live.rs`, which re-runs the
//! matrix in Chrome and fails if a pinned rule stops firing; CI runs it with a real browser.
//!
//! These 78 rules were each observed firing against a dedicated fixture page, crawled with the
//! real axe-core 4.14.1 in headless Chrome (`--extract-accessibility`). The list is the
//! evidence: a rule is here only because it was seen in the export, not because a mapping
//! exists. Of the remaining 17, eleven are reported by axe as "incomplete" rather than
//! "violation" by design — they need human review (a server-side image map, a bypass
//! mechanism, duplicate ids referenced by aria, a video without captions). Axe's own
//! `isViolation` option is false for them, so no page can make them violate. The other six
//! need conditions a headless fixture cannot reliably create. `docs/PARITY.md` explains both.
//!
//! Regenerate the matrix with `tools/axe_matrix.py`, crawl it with
//! `--extract-accessibility`, and compare `accessibility_all.csv` against this list.

use std::collections::BTreeSet;

include!("axe_pinned.inc");

#[test]
fn every_proven_rule_still_exists_in_the_mapping() {
    let rules = &sfcore::accessibility::RULES;
    for (key, rule) in PROVEN_FIRING {
        assert_eq!(
            rules.key_to_rule.get(*key).map(String::as_str),
            Some(*rule),
            "{key} no longer maps to {rule}"
        );
    }
}

#[test]
fn the_proven_set_does_not_regress() {
    // The floor is the count observed in a real Chrome run. It can only rise.
    let distinct: BTreeSet<&str> = PROVEN_FIRING.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        distinct.len(),
        PROVEN_FIRING.len(),
        "a filter key is listed twice"
    );
    assert!(
        distinct.len() >= 78,
        "the proven-firing set dropped to {}; regenerate the matrix and investigate",
        distinct.len()
    );
    // NOTE: this file only proves the mapping. That the rules still *fire* is proven by
    // axe_live.rs, which crawls the matrix through real Chrome.
}
