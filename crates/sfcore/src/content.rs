//! Content measurements: MD5, word count, text/code ratio, readability and the
//! similarity hash used for near-duplicate detection.

use md5::{Digest, Md5};
use std::collections::BTreeSet;

pub fn md5_hex(bytes: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn word_count(text: &str) -> u32 {
    text.split(|c: char| c.is_whitespace() || c == '\u{00a0}')
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count() as u32
}

pub fn sentence_count(text: &str) -> u32 {
    let mut n = 0u32;
    for c in text.chars() {
        if matches!(c, '.' | '!' | '?') {
            n += 1;
        }
    }
    n.max(1)
}

pub fn syllable_count(word: &str) -> u32 {
    let lower = word.to_ascii_lowercase();
    let mut count = 0u32;
    let mut prev_vowel = false;
    for c in lower.chars() {
        let is_vowel = matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
        if is_vowel && !prev_vowel {
            count += 1;
        }
        prev_vowel = is_vowel;
    }
    if lower.ends_with('e') && count > 1 {
        count -= 1;
    }
    count.max(1)
}

/// Flesch reading ease, scored as English (the Spider does the same).
pub fn flesch_reading_ease(text: &str) -> f64 {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .collect();
    if words.is_empty() {
        return 0.0;
    }
    let sentences = sentence_count(text) as f64;
    let syllables: u32 = words.iter().map(|w| syllable_count(w)).sum();
    let asl = words.len() as f64 / sentences;
    let asw = syllables as f64 / words.len() as f64;
    206.835 - (1.015 * asl) - (84.6 * asw)
}

/// The Spider's readability band, from `uk.co.screamingfrog.seospider.id1302500759`.
///
/// This is the `Readability` column (`uk.co.screamingfrog.seospider.data.id2064368223`), a
/// seven-value label. It is a separate column from `Flesch Reading Ease Score`, which carries
/// the number itself; conflating the two left `Readability` empty because it was read from a
/// numeric field the crawl only fills when readability extraction is enabled.
///
/// Bands, from the shipped thresholds: `[0,30)` Very Hard, `[30,50)` Hard, `[50,60)` Fairly
/// Hard, `[60,70)` Normal, `[70,80)` Fairly Easy, `[80,90)` Easy, `[90,100]` Very Easy.
pub fn readability_band(score: f64) -> &'static str {
    if score < 30.0 {
        "Very Hard"
    } else if score < 50.0 {
        "Hard"
    } else if score < 60.0 {
        "Fairly Hard"
    } else if score < 70.0 {
        "Normal"
    } else if score < 80.0 {
        "Fairly Easy"
    } else if score < 90.0 {
        "Easy"
    } else {
        "Very Easy"
    }
}

pub fn readability_label(score: f64) -> &'static str {
    if score >= 90.0 {
        "Very Easy"
    } else if score >= 80.0 {
        "Easy"
    } else if score >= 70.0 {
        "Fairly Easy"
    } else if score >= 60.0 {
        "Standard"
    } else if score >= 50.0 {
        "Fairly Difficult"
    } else if score >= 30.0 {
        "Difficult"
    } else {
        "Very Difficult"
    }
}

/// Visible text to code ratio, as a percentage.
pub fn text_to_code_ratio(text_len: usize, html_len: usize) -> f64 {
    if html_len == 0 {
        return 0.0;
    }
    (text_len as f64 / html_len as f64) * 100.0
}

pub fn lorem_ipsum_count(text: &str) -> u32 {
    let lower = text.to_ascii_lowercase();
    lower.matches("lorem ipsum").count() as u32
}

/// Very small keyword frequency helper for the content tab word clouds and N-grams.
pub fn top_words(text: &str, limit: usize) -> Vec<(String, u32)> {
    const STOP: &[&str] = &[
        "the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "had", "her", "was",
        "one", "our", "out", "day", "get", "has", "him", "his", "how", "man", "new", "now", "old",
        "see", "two", "way", "who", "boy", "did", "its", "let", "put", "say", "she", "too", "use",
        "that", "with", "have", "this", "will", "your", "from", "they", "know", "want", "been",
        "good", "much", "some", "time", "very", "when", "come", "here", "just", "like", "long",
        "make", "many", "more", "only", "over", "such", "take", "than", "them", "well", "were",
        "what", "into", "also", "about", "which", "there", "their", "would", "could", "should",
        "these", "those", "other", "after", "being", "where",
    ];
    let stop: BTreeSet<&str> = STOP.iter().copied().collect();
    let mut counts: std::collections::BTreeMap<String, u32> = Default::default();
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        let w = raw.to_ascii_lowercase();
        if w.len() < 3 || stop.contains(w.as_str()) {
            continue;
        }
        *counts.entry(w).or_insert(0) += 1;
    }
    let mut v: Vec<(String, u32)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(limit);
    v
}

/// Width and height from the image's own header bytes (PNG, JPEG, GIF, WebP, BMP).
pub fn image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() > 24 && bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return Some((w, h));
    }
    if bytes.len() > 10 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        let w = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
        let h = u16::from_le_bytes([bytes[8], bytes[9]]) as u32;
        return Some((w, h));
    }
    if bytes.len() > 30 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        // VP8X: 24-bit dimensions at offset 24; VP8 (lossy) frame header differs.
        if &bytes[12..16] == b"VP8X" {
            let w = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
            let h = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
            return Some((w, h));
        }
        if &bytes[12..16] == b"VP8 " && bytes.len() > 30 {
            let w = u16::from_le_bytes([bytes[26], bytes[27]]) as u32 & 0x3fff;
            let h = u16::from_le_bytes([bytes[28], bytes[29]]) as u32 & 0x3fff;
            return Some((w, h));
        }
    }
    if bytes.starts_with(b"BM") && bytes.len() > 26 {
        let w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        return Some((w.unsigned_abs(), h.unsigned_abs()));
    }
    if bytes.len() > 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC
            {
                let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
                return Some((w, h));
            }
            let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if len < 2 {
                break;
            }
            i += 2 + len;
        }
    }
    None
}

/// Grammes of CO2 per transferred byte, from `uk.co.screamingfrog.utils.co2.HostGreenType`.
pub const GRAMS_PER_BYTE_GREEN: f64 = 1.2103E-7;
/// The same for a host that is not green.
pub const GRAMS_PER_BYTE_DEFAULT: f64 = 1.482E-7;

/// The Spider's carbon rating bands, from `uk.co.screamingfrog.utils.co2.id`.
///
/// Each entry is `(label, upper bound in grammes)`, tested in order with `<=`, so anything
/// above the last bound is F. Note this is a seven-band scale and the first band is `A+`,
/// not a six-band A–F one.
pub const CARBON_RATINGS: &[(&str, f64)] = &[
    ("A+", 95.0),
    ("A", 186.0),
    ("B", 341.0),
    ("C", 493.0),
    ("D", 656.0),
    ("E", 846.0),
    ("F", 847.0),
];

/// `uk.co.screamingfrog.utils.co2.id1595569444.id1595569444`: first band whose bound is not
/// exceeded, F beyond all of them.
pub fn carbon_rating(grams: f64) -> &'static str {
    for (label, bound) in CARBON_RATINGS {
        if grams <= *bound {
            return label;
        }
    }
    "F"
}

/// Grammes of CO2 for a transferred byte count.
///
/// The Spider computes `(green ? 1.2103E-7 : 1.482E-7) * bytes * 1000` — the ×1000 is in
/// `PageData.id398034486`, so the constants are per byte and there is no energy model step.
pub fn carbon(transferred_bytes: u64, green_web_host: bool) -> (f64, &'static str) {
    let per_byte = if green_web_host {
        GRAMS_PER_BYTE_GREEN
    } else {
        GRAMS_PER_BYTE_DEFAULT
    };
    let grams = per_byte * transferred_bytes as f64 * 1000.0;
    (grams, carbon_rating(grams))
}

pub fn cosine(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += (*x as f64) * (*y as f64);
        na += (*x as f64) * (*x as f64);
        nb += (*y as f64) * (*y as f64);
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    dot / (na.sqrt() * nb.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_known_value() {
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn counts_words_and_sentences() {
        assert_eq!(word_count("Hello there, world! This is a test."), 7);
        assert_eq!(sentence_count("One. Two! Three?"), 3);
    }

    #[test]
    fn carbon_uses_the_spiders_per_byte_constants() {
        // Expected values computed independently from the two constants in
        // uk.co.screamingfrog.utils.co2.HostGreenType and the formula in PageData.
        let cases = [
            (100_000u64, false, 14.82, "A+"),
            (500_000, false, 74.1, "A+"),
            (1_000_000, false, 148.2, "A"),
            (1_000_000, true, 121.03, "A"),
            (2_000_000, false, 296.4, "B"),
            (3_000_000, false, 444.6, "C"),
            (5_000_000, false, 741.0, "E"),
            (10_000_000, false, 1482.0, "F"),
        ];
        for (bytes, green, expected_grams, expected_rating) in cases {
            let (grams, rating) = carbon(bytes, green);
            assert!(
                (grams - expected_grams).abs() < 1e-9,
                "{bytes} bytes green={green}: grams were {grams}, expected {expected_grams}"
            );
            assert_eq!(rating, expected_rating, "{bytes} bytes green={green}");
        }
    }

    #[test]
    fn readability_bands_match_the_originals_thresholds() {
        // Bands from uk.co.screamingfrog.seospider.id1302500759: [0,30) Very Hard, [30,50)
        // Hard, [50,60) Fairly Hard, [60,70) Normal, [70,80) Fairly Easy, [80,90) Easy,
        // [90,100] Very Easy.
        let cases = [
            (0.0, "Very Hard"),
            (29.9, "Very Hard"),
            (30.0, "Hard"),
            (49.9, "Hard"),
            (50.0, "Fairly Hard"),
            (59.9, "Fairly Hard"),
            (60.0, "Normal"),
            (69.9, "Normal"),
            (70.0, "Fairly Easy"),
            (79.9, "Fairly Easy"),
            (80.0, "Easy"),
            (87.7, "Easy"),
            (89.9, "Easy"),
            (90.0, "Very Easy"),
            (98.0, "Very Easy"),
            (100.0, "Very Easy"),
        ];
        for (score, expected) in cases {
            assert_eq!(readability_band(score), expected, "score {score}");
        }
    }

    #[test]
    fn readability_of_short_sentence_is_high() {
        let score = flesch_reading_ease("The cat sat on the mat. The dog ran.");
        assert!(score > 80.0, "score was {score}");
    }
}

/// The Spider's content thresholds.
///
/// These are not settings in the distribution: no config class declares a `@JsonProperty` for any
/// of them, and the "Over 60 Characters" / "Over 561 Pixels" filters are `SeoElementFilterKey`
/// entries whose threshold lives in the interface, not in a saved profile. They shipped here as
/// config fields, so a profile could claim to set a value the original has no such setting for.
/// They are constants now: the behaviour is unchanged, and nothing pretends to configure it.
pub mod thresholds {
    /// `TITLE_OVER_X_CHARACTERS` / `TITLE_BELOW_X_CHARACTERS`.
    pub const MAX_TITLE_CHARS: u32 = 60;
    pub const MIN_TITLE_CHARS: u32 = 30;
    /// `TITLE_OVER_X_PIXELS`, and its "below half of it" counterpart.
    pub const MAX_TITLE_PIXELS: u32 = 561;
    /// `META_DESCRIPTON_OVER_X_CHARACTERS` / `..._BELOW_X_CHARACTERS`.
    pub const MAX_DESCRIPTION_CHARS: u32 = 155;
    pub const MIN_DESCRIPTION_CHARS: u32 = 70;
    /// `META_DESCRIPTON_OVER_X_PIXELS`.
    pub const MAX_DESCRIPTION_PIXELS: u32 = 985;
    /// `H1_OVER_X_CHARACTERS` / `H2_OVER_X_CHARACTERS`.
    pub const MAX_H1_CHARS: u32 = 70;
    pub const MAX_H2_CHARS: u32 = 70;
    /// `IMAGES_ALT_TEXT_OVER_X_CHARACTERS`.
    pub const MAX_ALT_TEXT_CHARS: u32 = 100;
    /// `IMAGES_OVER_X_KB`.
    pub const MAX_IMAGE_KB: u64 = 100;
    /// `VALIDATION_DOCUMENT_OVER_X_MB` / `..._RESOURCE_OVER_X_MB`.
    pub const MAX_DOCUMENT_MB: u32 = 2;
    pub const MAX_RESOURCE_MB: u32 = 2;
    /// How long a render may take before it is reported as timed out.
    pub const RENDER_TIMEOUT_MILLIS: u64 = 30_000;
}
