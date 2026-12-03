//! Near-duplicate fingerprinting, ported from the two libraries the Spider uses.
//!
//! `seo.spider.h.id1274404172` compares pages with
//! `MinHash.calculate(MinHash.createAnalyzer(2, 0, 128), text)` from `org.codelibs.minhash`
//! 0.5.0 and scores them with `round(200 * (clamp(compare, 0.5, 1) - 0.5))`.
//!
//! Reproduced exactly here:
//!
//! * shingles are **whitespace-separated words** (`WhitespaceTokenizer`),
//! * 128 hash functions, `Hashing.murmur3_128(seed + i)` for `i` in `0..128`,
//! * each term is hashed as its UTF-16 code units (`putUnencodedChars`),
//! * the signature keeps the minimum per function and stores its **low 2 bits**, giving
//!   128 × 2 = 256 bits = 32 bytes,
//! * similarity is the fraction of **identical bits**.
//!
//! The scoring remap is not a detail, but read it carefully. `compare` is *bit agreement*,
//! and 2-bit b-MinHash agrees on a bit with probability `0.5 + 0.5·J`, so the observed
//! agreement sits in `[0.5, 1]` rather than `[0, 1]`. Subtracting 0.5 and doubling is exactly
//! what removes that offset: `200·(compare − 0.5) ≈ 100·J`. The user-facing score is
//! therefore a Jaccard estimate in percent, and the default threshold of 90 means J ≈ 0.90,
//! not 0.95.

const C1: u64 = 0x87C3_7B91_1142_53D5;
const C2: u64 = 0x4CF5_AD43_2745_937F;
const M: u64 = u64::MAX;

/// Number of hash functions the Spider asks for.
pub const HASH_FUNCTIONS: usize = 128;
/// Bits kept per hash function; 128 × 2 = 256 bits = 32 bytes.
pub const HASH_BIT: u32 = 2;
/// Seed the Spider passes (`createAnalyzer(2, 0, 128)`).
pub const SEED: u32 = 0;
/// Default threshold from `DuplicateConfig` (`nearDuplicateThreshold`).
pub const DEFAULT_THRESHOLD: u32 = 90;

#[inline]
fn fmix64(mut k: u64) -> u64 {
    k ^= k >> 33;
    k = k.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    k ^= k >> 33;
    k = k.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    k ^= k >> 33;
    k
}

#[inline]
fn mix_k1(mut k: u64) -> u64 {
    k = k.wrapping_mul(C1);
    k = k.rotate_left(31);
    k.wrapping_mul(C2)
}

#[inline]
fn mix_k2(mut k: u64) -> u64 {
    k = k.wrapping_mul(C2);
    k = k.rotate_left(33);
    k.wrapping_mul(C1)
}

/// Guava's `Hashing.murmur3_128(seed).hashBytes(data)`, as 16 bytes.
pub fn murmur3_128(data: &[u8], seed: u32) -> [u8; 16] {
    let mut h1 = seed as u64;
    let mut h2 = seed as u64;
    let n = data.len();
    let (blocks, tail) = data.as_chunks::<16>();
    for chunk in blocks {
        let k1 = u64::from_le_bytes(chunk[..8].try_into().unwrap());
        let k2 = u64::from_le_bytes(chunk[8..].try_into().unwrap());
        h1 ^= mix_k1(k1);
        h1 = h1
            .rotate_left(27)
            .wrapping_add(h2)
            .wrapping_mul(5)
            .wrapping_add(0x52DC_E729);
        h2 ^= mix_k2(k2);
        h2 = h2
            .rotate_left(31)
            .wrapping_add(h1)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5AB5);
    }
    let (k1, k2) = if tail.is_empty() {
        (0u64, 0u64)
    } else if tail.len() > 8 {
        let mut a = [0u8; 8];
        let mut b = [0u8; 8];
        a[..tail.len().min(8)].copy_from_slice(&tail[..tail.len().min(8)]);
        b[..tail.len() - 8].copy_from_slice(&tail[8..]);
        (u64::from_le_bytes(a), u64::from_le_bytes(b))
    } else {
        let mut a = [0u8; 8];
        a[..tail.len()].copy_from_slice(tail);
        (u64::from_le_bytes(a), 0)
    };
    h1 ^= mix_k1(k1);
    h2 ^= mix_k2(k2);
    h1 ^= n as u64;
    h2 ^= n as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix64(h1);
    h2 = fmix64(h2);
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&h1.to_le_bytes());
    out[8..].copy_from_slice(&h2.to_le_bytes());
    out
}

/// Guava's `putUnencodedChars`: every UTF-16 code unit as a little-endian u16.
fn unencoded_chars(term: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(term.len() * 2);
    for unit in term.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// The 256-bit MinHash signature of `text`.
///
/// An empty string yields an empty signature, matching the Spider: it returns `new byte[0]`
/// before minhashing when the text is empty.
pub fn signature(text: &str) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut mins = [M; HASH_FUNCTIONS];
    for term in text.split_whitespace() {
        let data = unencoded_chars(term);
        for (i, slot) in mins.iter_mut().enumerate() {
            let h = murmur3_128(&data, SEED.wrapping_add(i as u32));
            let value = u64::from_le_bytes(h[..8].try_into().unwrap());
            if value < *slot {
                *slot = value;
            }
        }
    }
    let mut bits = vec![0u8; (HASH_FUNCTIONS * HASH_BIT as usize).div_ceil(8)];
    let mut pos = 0usize;
    for value in mins {
        for j in 0..HASH_BIT {
            if (value >> j) & 1 == 1 {
                bits[pos / 8] |= 1 << (pos % 8);
            }
            pos += 1;
        }
    }
    bits
}

/// Fraction of identical bits.
///
/// This is *not* the Jaccard similarity: with `HASH_BIT` bits per hash function, two sets
/// with Jaccard `J` agree on a given bit with probability `0.5 + 0.5·J`, so `compare` lands
/// in `[0.5, 1]` and equals `0.5 + 0.5·J` in expectation. `similarity_percent` undoes that
/// offset.
pub fn compare(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let same: u32 = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| 8 - (x ^ y).count_ones())
        .sum();
    same as f32 / (a.len() as f32 * 8.0)
}

/// The Spider's user-facing percentage.
///
/// `round(200 * (clamp(compare, 0.5, 1) - 0.5))`. Since `compare ≈ 0.5 + 0.5·J`, this is
/// `≈ 100·J`: 0.5 agreement (disjoint sets) → 0, 0.95 agreement → 90 but that is J ≈ 0.90,
/// and 1.0 (identical) → 100. An empty signature on either side scores 100, as the Spider
/// returns 100 before comparing.
pub fn similarity_percent(a: &[u8], b: &[u8]) -> u32 {
    if a.is_empty() || b.is_empty() {
        return 100;
    }
    let sim = compare(a, b).clamp(0.5, 1.0);
    (200.0 * (sim - 0.5)).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn murmur_matches_guava_on_the_empty_input() {
        assert_eq!(murmur3_128(b"", 0), [0u8; 16]);
    }

    #[test]
    fn murmur_matches_guava_across_buffer_boundaries() {
        // Expected values from tools/ref_minhash.py, an independent implementation of
        // Guava's Murmur3_128Hasher. The sizes straddle the 16-byte block boundary.
        let cases: &[(&[u8], &str)] = &[
            (b"", "00000000000000000000000000000000"),
            (b"a", "897859f6655555855a890e51483ab5e6"),
            (b"hello world", "0e617feb46603f53b163eb607d4697ab"),
            (b"aaaa", "dfe76cd7f2f52b11bfaf20f82345a1de"),
            (b"0123456789abcdef", "a7d14acf946de04bda08a7635c5bc387"),
            (b"0123456789abcdefX", "f7d670b5acd2ebcd274b10829711728f"),
        ];
        for (data, expected) in cases {
            assert_eq!(
                &hex(&murmur3_128(data, 0)),
                expected,
                "murmur3_128({data:?})"
            );
        }
    }

    #[test]
    fn signatures_match_the_reference_implementation() {
        // Expected values from tools/ref_minhash.py, which reimplements both libraries.
        let cases: &[(&str, &str)] = &[
            // The Spider returns `new byte[0]` before minhashing an empty text.
            ("", ""),
            (
                "one",
                "50097d4e185c90f979582eec0315eb82d3f9356b7a28a10b8e7055523bc38683",
            ),
            (
                "the quick brown fox",
                "42e3ca855dd785f26bc69beb795bb5b444e2437a2f47e283420796b0e2034464",
            ),
            (
                "hello world",
                "e0b8749fe7d5c794e429c36effebceebebfe1aa751aef221b126facfb6d109cc",
            ),
            (
                "hello there",
                "f44acd5c5b5dd5f0e19dc37af2524ee73a279e671a2e602a71166d6f4ed01b05",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(&hex(&signature(text)), expected, "signature of {text:?}");
        }
    }

    #[test]
    fn a_signature_is_32_bytes_and_a_text_without_words_is_all_ones() {
        assert_eq!(signature("one two three").len(), 32);
        // Whitespace-only text is not empty, so it is minhashed: no terms means every
        // minimum stays at u64::MAX and every bit is set.
        assert_eq!(signature("   "), vec![0xFF; 32]);
    }

    #[test]
    fn similarity_uses_the_spiders_remap() {
        let a = signature("the quick brown fox jumps over the lazy dog today");
        let b = signature("the quick brown fox jumps over the lazy dog today!");
        let c = signature("completely unrelated text about gardening and tomatoes");
        // One changed word still shares most shingles; the reference gives 88.
        assert_eq!(similarity_percent(&a, &b), 88);
        // Unrelated copy is clamped to 0.
        assert_eq!(similarity_percent(&a, &c), 0);
        // An empty side scores 100, as the Spider does before comparing.
        assert_eq!(similarity_percent(&[], &a), 100);
    }

    #[test]
    fn bit_agreement_has_a_half_point_floor() {
        // The measured relationship, with exact Jaccard values from the fixtures in
        // tools/ref_minhash.py: agreement tracks 0.5 + 0.5*J, which is why the score subtracts
        // a half. Disjoint sets agree on about half their bits, not on none.
        let words = |lo: u32, hi: u32| {
            (lo..=hi)
                .map(|n| format!("token{n:04}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let disjoint = compare(&signature(&words(1, 60)), &signature(&words(500, 559)));
        assert!(
            (disjoint - 0.5).abs() < 0.06,
            "disjoint sets should agree on about half their bits, got {disjoint}"
        );
        // Disjoint sets are not exactly 0.5: with 256 bits the estimate has a few points of
        // noise, so the score can be a small positive number. What must not happen is the
        // unremapped reading, where 0.5 agreement would score 50.
        let disjoint_score =
            similarity_percent(&signature(&words(1, 60)), &signature(&words(500, 559)));
        assert!(
            disjoint_score <= 8,
            "disjoint sets must score near zero, got {disjoint_score}"
        );
    }

    #[test]
    fn the_score_is_a_jaccard_estimate_in_percent() {
        // Jaccard 119/121 = 0.983 for a single replaced word. The score must land near 98,
        // i.e. 100*J, not 200*(J - 0.25) or anything that misreads the agreement floor.
        let words = |lo: u32, hi: u32| {
            (lo..=hi)
                .map(|n| format!("token{n:04}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let a = words(1, 120);
        let b = format!("{} replaced0120", words(1, 119));
        let j = 119.0 / 121.0;
        let score = similarity_percent(&signature(&a), &signature(&b)) as f64;
        assert!(
            (score - j * 100.0).abs() < 4.0,
            "score {score} should track 100*J = {:.1}",
            j * 100.0
        );
    }
}
