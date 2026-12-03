//! Pixel measurement, checked against the font the original ships.
//!
//! The numbers below were produced independently of this crate: `tools/font_metrics.py` reads
//! `fonts/SfRoboto-Regular.ttf` and the expected widths were computed by summing that font's
//! `hmtx` advances. A regression in the table, the size, or the rounding shows up here as a
//! specific wrong number rather than a vague "title too long".

use sfcore::fontmetrics::{
    description_pixel_width, text_width, title_pixel_width, DEFAULT_DESCRIPTION_MAX_PIXELS,
    DEFAULT_TITLE_MAX_PIXELS, DESCRIPTION_FONT_SIZE, TITLE_FONT_SIZE,
};

#[test]
fn the_defaults_match_the_originals_thresholds() {
    // seo.spider.h.id1274404172 holds {561, 340, 985}; the third entry is the description
    // budget. These were previously 561/990, so the description filter fired late.
    assert_eq!(title_pixel_width(""), 0);
    assert_eq!(DEFAULT_TITLE_MAX_PIXELS, 561);
    assert_eq!(DEFAULT_DESCRIPTION_MAX_PIXELS, 985);
    assert_eq!(TITLE_FONT_SIZE, 20);
    assert_eq!(DESCRIPTION_FONT_SIZE, 14);
}

#[test]
fn widths_match_the_shipped_font() {
    // Expected values from the font's advance table, at the sizes the Spider uses.
    let cases: &[(&str, u32, u32)] = &[
        // (text, title width @20, description width @14)
        ("Short title", 85, 60),
        ("A fairly typical SEO page title about something", 409, 286),
        ("WWW MMM III wide", 178, 124),
        ("i", 4, 3),
        ("W", 17, 12),
    ];
    for (text, title, desc) in cases {
        assert_eq!(
            title_pixel_width(text),
            *title,
            "title width of {text:?} does not match the shipped font"
        );
        assert_eq!(
            description_pixel_width(text),
            *desc,
            "description width of {text:?} does not match the shipped font"
        );
    }
}

#[test]
fn narrow_characters_are_narrower_than_wide_ones() {
    // A glyph model got this wrong by tens of pixels; the real metrics cannot.
    let narrow = title_pixel_width("iiiiiiiiii");
    let wide = title_pixel_width("WWWWWWWWWW");
    assert!(
        wide > narrow * 3,
        "wide characters must be much wider: {narrow} vs {wide}"
    );
}

#[test]
fn width_is_monotonic_in_length_and_size() {
    let short = text_width("abcd", 14);
    let long = text_width("abcdefgh", 14);
    assert!(long > short, "longer text must be wider");
    assert!(
        text_width("abcd", 20) > text_width("abcd", 14),
        "larger size must be wider"
    );
}

#[test]
fn characters_outside_ascii_use_the_notdef_advance() {
    // No guesswork on CJK or emoji: they take the .notdef width (908/2048 em), as the font
    // does. Truncating division means two of them are not exactly twice one, so compare
    // against the measured value instead of multiplying.
    assert_eq!(text_width("\u{4e00}", 20), 8);
    assert_eq!(text_width("\u{4e00}\u{4e00}", 20), 17);
    assert!(
        text_width("\u{4e00}", 20) > 0,
        "an unmapped character must still take space"
    );
}

#[test]
fn rounding_is_truncating_like_javas_stringwidth() {
    // Java's FontMetrics.stringWidth returns an int, so the accumulated advance truncates.
    // Asserting exact integers rather than a range keeps a float rewrite from sneaking in.
    let w = title_pixel_width("Screaming Frog SEO Spider title test");
    assert_eq!(w, 321);
}
