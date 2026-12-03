//! Axe rules proven to fire in a real browser.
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

/// (filter key, axe rule id) pairs observed firing on the fixture matrix.
const PROVEN_FIRING: &[(&str, &str)] = &[
    (
        "ACCESSIBILITY_RULE_ARIA_INPUT_FIELD_NAME",
        "aria-input-field-name",
    ),
    (
        "ACCESSIBILITY_RULE_LANDMARK_BANNER_IS_TOP_LEVEL",
        "landmark-banner-is-top-level",
    ),
    ("ACCESSIBILITY_RULE_EMPTY_HEADING", "empty-heading"),
    (
        "ACCESSIBILITY_RULE_ARIA_REQUIRED_PARENT",
        "aria-required-parent",
    ),
    (
        "ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_CONTENTINFO",
        "landmark-no-duplicate-contentinfo",
    ),
    ("ACCESSIBILITY_RULE_INPUT_IMAGE_ALT", "input-image-alt"),
    (
        "ACCESSIBILITY_RULE_ARIA_CONDITIONAL_ATTR",
        "aria-conditional-attr",
    ),
    ("ACCESSIBILITY_RULE_META_VIEWPORT", "meta-viewport"),
    ("ACCESSIBILITY_RULE_ARIA_DIALOG_NAME", "aria-dialog-name"),
    ("ACCESSIBILITY_RULE_FRAME_TITLE", "frame-title"),
    (
        "ACCESSIBILITY_RULE_LANDMARK_MAIN_IS_TOP_LEVEL",
        "landmark-main-is-top-level",
    ),
    ("ACCESSIBILITY_RULE_ARIA_TEXT", "aria-text"),
    (
        "ACCESSIBILITY_RULE_LINK_IN_TEXT_BLOCK",
        "link-in-text-block",
    ),
    ("ACCESSIBILITY_RULE_META_REFRESH", "meta-refresh"),
    ("ACCESSIBILITY_RULE_MARQUEE", "marquee"),
    (
        "ACCESSIBILITY_RULE_TABLE_DUPLICATE_NAME",
        "table-duplicate-name",
    ),
    ("ACCESSIBILITY_RULE_ARIA_HIDDEN_BODY", "aria-hidden-body"),
    ("ACCESSIBILITY_RULE_HTML_LANG_VALID", "html-lang-valid"),
    (
        "ACCESSIBILITY_RULE_ARIA_PROGRESSBAR_NAME",
        "aria-progressbar-name",
    ),
    (
        "ACCESSIBILITY_RULE_PAGE_HAS_HEADING_ONE",
        "page-has-heading-one",
    ),
    ("ACCESSIBILITY_RULE_LINK_NAME", "link-name"),
    (
        "ACCESSIBILITY_RULE_ARIA_VALID_ATTR_VALUE",
        "aria-valid-attr-value",
    ),
    (
        "ACCESSIBILITY_RULE_LANDMARK_CONTENTINFO_IS_TOP_LEVEL",
        "landmark-contentinfo-is-top-level",
    ),
    ("ACCESSIBILITY_RULE_ARIA_ROLES", "aria-roles"),
    (
        "ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_BANNER",
        "landmark-no-duplicate-banner",
    ),
    (
        "ACCESSIBILITY_RULE_AVOID_INLINE_SPACING",
        "avoid-inline-spacing",
    ),
    (
        "ACCESSIBILITY_RULE_PRESENTATION_ROLE_CONFLICT",
        "presentation-role-conflict",
    ),
    (
        "ACCESSIBILITY_RULE_HTML_XML_LANG_MISMATCH",
        "html-xml-lang-mismatch",
    ),
    ("ACCESSIBILITY_RULE_TARGET_SIZE", "target-size"),
    (
        "ACCESSIBILITY_RULE_NESTED_INTERACTIVE",
        "nested-interactive",
    ),
    ("ACCESSIBILITY_RULE_HEADING_ORDER", "heading-order"),
    ("ACCESSIBILITY_RULE_BUTTON_NAME", "button-name"),
    ("ACCESSIBILITY_RULE_ARIA_ALLOWED_ATTR", "aria-allowed-attr"),
    ("ACCESSIBILITY_RULE_SVG_IMG_ALT", "svg-img-alt"),
    ("ACCESSIBILITY_RULE_INPUT_BUTTON_NAME", "input-button-name"),
    ("ACCESSIBILITY_RULE_COLOR_CONTRAST", "color-contrast"),
    ("ACCESSIBILITY_RULE_ARIA_METER_NAME", "aria-meter-name"),
    ("ACCESSIBILITY_RULE_SUMMARY_NAME", "summary-name"),
    ("ACCESSIBILITY_RULE_DOCUMENT_TITLE", "document-title"),
    ("ACCESSIBILITY_RULE_ARIA_HIDDEN_FOCUS", "aria-hidden-focus"),
    ("ACCESSIBILITY_RULE_TABINDEX", "tabindex"),
    (
        "ACCESSIBILITY_RULE_ARIA_TREEITEM_NAME",
        "aria-treeitem-name",
    ),
    ("ACCESSIBILITY_RULE_SCOPE_ATTR_VALID", "scope-attr-valid"),
    ("ACCESSIBILITY_RULE_VALID_LANG", "valid-lang"),
    ("ACCESSIBILITY_RULE_ARIA_VALID_ATTR", "aria-valid-attr"),
    ("ACCESSIBILITY_RULE_ARIA_TOOLTIP_NAME", "aria-tooltip-name"),
    (
        "ACCESSIBILITY_RULE_ARIA_DEPRECATED_ROLE",
        "aria-deprecated-role",
    ),
    ("ACCESSIBILITY_RULE_LISTITEM", "listitem"),
    (
        "ACCESSIBILITY_RULE_LANDMARK_NO_DUPLICATE_MAIN",
        "landmark-no-duplicate-main",
    ),
    (
        "ACCESSIBILITY_RULE_IMAGE_REDUNDANT_ALT",
        "image-redundant-alt",
    ),
    ("ACCESSIBILITY_RULE_LIST", "list"),
    ("ACCESSIBILITY_RULE_HTML_HAS_LANG", "html-has-lang"),
    ("ACCESSIBILITY_RULE_ROLE_IMG_ALT", "role-img-alt"),
    ("ACCESSIBILITY_RULE_OBJECT_ALT", "object-alt"),
    ("ACCESSIBILITY_RULE_IMAGE_ALT", "image-alt"),
    (
        "ACCESSIBILITY_RULE_ARIA_REQUIRED_ATTR",
        "aria-required-attr",
    ),
    ("ACCESSIBILITY_RULE_ACCESSKEYS", "accesskeys"),
    (
        "ACCESSIBILITY_RULE_ARIA_REQUIRED_CHILDREN",
        "aria-required-children",
    ),
    ("ACCESSIBILITY_RULE_AREA_ALT", "area-alt"),
    ("ACCESSIBILITY_RULE_ARIA_COMMAND_NAME", "aria-command-name"),
    ("ACCESSIBILITY_RULE_TD_HEADERS_ATTR", "td-headers-attr"),
    ("ACCESSIBILITY_RULE_DEFINITION_LIST", "definition-list"),
    ("ACCESSIBILITY_RULE_SELECT_NAME", "select-name"),
    (
        "ACCESSIBILITY_RULE_SCROLLABLE_REGION_FOCUSABLE",
        "scrollable-region-focusable",
    ),
    (
        "ACCESSIBILITY_RULE_META_VIEWPORT_LARGE",
        "meta-viewport-large",
    ),
    (
        "ACCESSIBILITY_RULE_AUTOCOMPLETE_VALID",
        "autocomplete-valid",
    ),
    ("ACCESSIBILITY_RULE_LABEL", "label"),
    ("ACCESSIBILITY_RULE_REGION", "region"),
    ("ACCESSIBILITY_RULE_BLINK", "blink"),
    (
        "ACCESSIBILITY_RULE_EMPTY_TABLE_HEADER",
        "empty-table-header",
    ),
    ("ACCESSIBILITY_RULE_LANDMARK_UNIQUE", "landmark-unique"),
    ("ACCESSIBILITY_RULE_ARIA_ALLOWED_ROLE", "aria-allowed-role"),
    ("ACCESSIBILITY_RULE_DLITEM", "dlitem"),
    ("ACCESSIBILITY_RULE_LANDMARK_ONE_MAIN", "landmark-one-main"),
    ("ACCESSIBILITY_RULE_LABEL_TITLE_ONLY", "label-title-only"),
    (
        "ACCESSIBILITY_RULE_ARIA_TOGGLE_FIELD_NAME",
        "aria-toggle-field-name",
    ),
    ("ACCESSIBILITY_RULE_ARIA_TAB_NAME", "aria-tab-name"),
    (
        "ACCESSIBILITY_RULE_LABEL_CONTENT_NAME_MISMATCH",
        "label-content-name-mismatch",
    ),
];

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
}
