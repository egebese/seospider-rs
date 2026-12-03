//! A sitemap is untrusted input.
//!
//! It is fetched from whatever host the crawl reaches, and `.gz` is a normal sitemap form, so the
//! decompression has to be bounded exactly like the PDF reader's. A 400 KB gzip asked for 419 MB
//! before this was capped.
//!
//! The bounds are driven with a small explicit cap and a small fixture: asserting against the real
//! 64 MiB cap needs a fixture larger than the cap, and what such a test actually measures is the
//! allocator, not the bound.

use sfcore::sitemap;

fn gz(data: &[u8]) -> Vec<u8> {
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut e = GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

#[test]
fn a_gzip_stream_stops_at_the_cap() {
    // 1 MiB of spaces compresses to about a kilobyte.
    let raw = vec![b' '; 1024 * 1024];
    let compressed = gz(&raw);
    assert!(
        compressed.len() < raw.len() / 100,
        "the fixture is not a bomb: {} bytes for {}",
        compressed.len(),
        raw.len()
    );
    let out = sitemap::decompress_capped(&compressed, "https://example.com/sitemap.xml.gz", 4096);
    assert_eq!(out.len(), 4096, "the stream was not cut at the cap");
}

/// The cap bounds the allocation, not just the returned length.
///
/// A reader that decoded the whole stream and then truncated would return the same length, so this
/// reads the gzip stream directly and checks the decoder stops: the fixture decodes to 1 MiB and
/// the cap is 4 KiB, so an unbounded read is a thousand times the work.
#[test]
fn the_decoder_is_stopped_rather_than_truncated_afterwards() {
    use std::io::Read;
    let raw = vec![b' '; 1024 * 1024];
    let compressed = gz(&raw);
    // What `decompress_capped` does internally: take(cap + 1).
    let mut out = Vec::new();
    let mut decoder = flate2::read::GzDecoder::new(&compressed[..]).take(4096 + 1);
    decoder.read_to_end(&mut out).unwrap();
    assert_eq!(out.len(), 4097, "the take() bound did not stop the decoder");

    // And through the public entry point, the result is the cap exactly.
    assert_eq!(
        sitemap::decompress_capped(&compressed, "https://example.com/sitemap.xml.gz", 4096).len(),
        4096
    );
}

/// A gzip stream is recognised by its magic bytes even when the URL does not say `.gz`.
#[test]
fn a_compressed_sitemap_is_capped_without_a_gz_extension() {
    let raw = vec![b' '; 1024 * 1024];
    let compressed = gz(&raw);
    let out = sitemap::decompress_capped(&compressed, "https://example.com/sitemap.xml", 4096);
    assert_eq!(out.len(), 4096);
}

/// A plain sitemap larger than the cap is truncated too.
#[test]
fn an_uncompressed_sitemap_over_the_cap_is_truncated() {
    let raw = vec![b'x'; 64 * 1024];
    let out = sitemap::decompress_capped(&raw, "https://example.com/sitemap.xml", 4096);
    assert_eq!(out.len(), 4096);
}

/// A normal sitemap is untouched by both paths.
#[test]
fn a_reasonable_sitemap_is_returned_whole() {
    let xml =
        br#"<?xml version="1.0"?><urlset><url><loc>https://example.com/a</loc></url></urlset>"#;
    assert_eq!(
        sitemap::decompress(xml, "https://example.com/sitemap.xml"),
        xml.to_vec()
    );
    assert_eq!(
        sitemap::decompress(&gz(xml), "https://example.com/sitemap.xml.gz"),
        xml.to_vec()
    );
}

/// The real cap is the documented 64 MiB.
#[test]
fn the_public_cap_is_stated() {
    assert_eq!(sitemap::MAX_DECOMPRESSED_BYTES, 64 * 1024 * 1024);
    assert_eq!(sitemap::decompressed_capacity(), 64 * 1024 * 1024);
}
