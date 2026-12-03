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

/// 64-bit SimHash over character 4-grams.
///
/// Word shingles collapse on short pages (a 30-word page has 28 shingles, so a single
/// changed character flips whole shingles and destroys the estimate). Character 4-grams
/// keep a stable signal: a one-character edit moved the estimate from 96.9% to 75% against
/// unrelated text on the fixture corpus, instead of 81% vs 81%.
pub fn simhash(text: &str) -> u64 {
    let normalized: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let chars: Vec<char> = normalized.chars().collect();
    if chars.is_empty() {
        return 0;
    }
    const N: usize = 4;
    let mut bits = [0i32; 64];
    let emit = |shingle: &str, bits: &mut [i32; 64]| {
        let h = fnv1a64(shingle);
        for (i, bit) in bits.iter_mut().enumerate() {
            if (h >> i) & 1 == 1 {
                *bit += 1;
            } else {
                *bit -= 1;
            }
        }
    };
    if chars.len() < N {
        let s: String = chars.iter().collect();
        emit(&s, &mut bits);
    } else {
        for window in chars.windows(N) {
            let s: String = window.iter().collect();
            emit(&s, &mut bits);
        }
    }
    let mut out = 0u64;
    for (i, bit) in bits.iter().enumerate() {
        if *bit > 0 {
            out |= 1 << i;
        }
    }
    out
}

pub fn simhash_similarity(a: u64, b: u64) -> f64 {
    let distance = (a ^ b).count_ones();
    100.0 - (distance as f64 / 64.0 * 100.0)
}

fn fnv1a64(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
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

/// Digital carbon estimate and the A-F rating (Sustainable Web Design model, as the
/// Spider's Carbon Rating uses).
pub fn carbon(bytes: u64, green_hosting: bool) -> (f64, char) {
    let gb = bytes as f64 / 1_000_000_000.0;
    let energy = gb * 0.81; // kWh per GB, SWD model
    let mut grams = energy * 442.0;
    if green_hosting {
        grams *= 0.2;
    }
    let rating = if grams <= 0.095 {
        'A'
    } else if grams <= 0.186 {
        'B'
    } else if grams <= 0.341 {
        'C'
    } else if grams <= 0.543 {
        'D'
    } else if grams <= 0.849 {
        'E'
    } else {
        'F'
    };
    (grams, rating)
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
    fn simhash_identical_is_100() {
        let a = simhash("the quick brown fox jumps over the lazy dog every single day");
        assert_eq!(simhash_similarity(a, a), 100.0);
    }

    #[test]
    fn readability_of_short_sentence_is_high() {
        let score = flesch_reading_ease("The cat sat on the mat. The dog ran.");
        assert!(score > 80.0, "score was {score}");
    }
}
