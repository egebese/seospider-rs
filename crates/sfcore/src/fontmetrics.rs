//! Real text measurement, using the fonts the original ships.
//!
//! The Spider measures title and meta-description pixels with `FontMetrics.stringWidth` on
//! `SfRoboto-Regular` — size 20 for titles, size 14 for descriptions (`seo.spider.h.id1274404172`).
//! An earlier revision approximated this with a per-character glyph model, which was off by up
//! to 37px on ordinary copy: enough to flip a filter whose threshold is 561.
//!
//! The advance widths below were read from `fonts/SfRoboto-Regular.ttf` in the 25.2.0
//! distribution (unitsPerEm 2048) with `tools/font_metrics.py`, so they are the same numbers
//! Java's font engine uses. Regenerate the table with that script if the font ever changes.

/// Font units per em for SfRoboto-Regular.
const UNITS_PER_EM: u32 = 2048;

/// Advance width of the `.notdef` glyph, used for characters outside the table.
const NOTDEF: u32 = 908;

/// Advance widths for printable ASCII 0x20..=0x7E, in font units.
const ADVANCE: [u32; 95] = [
    507, 527, 655, 1261, 1150, 1500, 1273, 357, 700, 712, 882, 1161, 402, 565, 539, 844, 1150,
    1150, 1150, 1150, 1150, 1150, 1150, 1150, 1150, 1150, 496, 433, 1041, 1124, 1070, 967, 1839,
    1336, 1275, 1333, 1343, 1164, 1132, 1395, 1460, 557, 1130, 1284, 1102, 1788, 1460, 1408, 1292,
    1408, 1261, 1215, 1222, 1328, 1303, 1817, 1284, 1230, 1226, 543, 840, 543, 856, 924, 633, 1114,
    1149, 1072, 1155, 1085, 711, 1149, 1128, 497, 489, 1038, 497, 1795, 1130, 1168, 1149, 1164,
    693, 1056, 669, 1129, 992, 1539, 1015, 969, 1015, 693, 499, 693, 1393,
];

/// Title text is measured at 20px, descriptions at 14px, as the original does.
pub const TITLE_FONT_SIZE: u32 = 20;
pub const DESCRIPTION_FONT_SIZE: u32 = 14;

/// The Spider's own default thresholds, read from `seo.spider.h.id1274404172`:
/// `{561, 340, 985}` where the third entry is the description budget.
pub const DEFAULT_TITLE_MAX_PIXELS: u32 = 561;
pub const DEFAULT_DESCRIPTION_MAX_PIXELS: u32 = 985;

/// Advance width of one character, in font units.
fn advance(c: char) -> u32 {
    let cp = c as u32;
    if (0x20..0x7F).contains(&cp) {
        ADVANCE[(cp - 0x20) as usize]
    } else {
        NOTDEF
    }
}

/// Width of `text` at `size` pixels, rounded the way a pixel measurement is reported.
///
/// Java's `stringWidth` returns an int, truncating the accumulated advance. Integer
/// arithmetic here matches that exactly rather than approximating with floats.
pub fn text_width(text: &str, size: u32) -> u32 {
    let units: u64 = text.chars().map(|c| advance(c) as u64).sum();
    ((units * size as u64) / UNITS_PER_EM as u64) as u32
}

/// Width of a title as the Spider measures it.
pub fn title_pixel_width(title: &str) -> u32 {
    text_width(title, TITLE_FONT_SIZE)
}

/// Width of a meta description as the Spider measures it.
pub fn description_pixel_width(desc: &str) -> u32 {
    text_width(desc, DESCRIPTION_FONT_SIZE)
}
