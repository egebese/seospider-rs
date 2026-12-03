//! A crawl file is untrusted input.
//!
//! `.json.gz` is the Spider's shareable crawl format, and it is reached from the desktop
//! window's `/api/open`, the MCP `sf_load_crawl(path)` tool and the CLI's `--load-crawl`. The
//! gzip read was unbounded, so a few hundred kilobytes could ask for gigabytes.

use sfcore::store;

fn gz(data: &[u8]) -> Vec<u8> {
    use flate2::write::GzEncoder;
    use std::io::Write;
    let mut e = GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

#[test]
fn a_compressed_crawl_bomb_is_refused() {
    let raw = vec![b'x'; 1024 * 1024];
    let compressed = gz(&raw);
    assert!(
        compressed.len() < raw.len() / 100,
        "the fixture is not a bomb: {} bytes for {}",
        compressed.len(),
        raw.len()
    );
    let err = store::decode_crawl_json(&compressed, 4096, "test crawl")
        .expect_err("the bomb was not refused");
    assert!(
        err.contains("past the 4096 byte limit"),
        "the error should name the limit, was: {err}"
    );
}

/// The bound is on the allocation, not only on the returned bytes.
#[test]
fn the_decoder_stops_rather_than_truncating() {
    use std::io::Read;
    let raw = vec![b'x'; 1024 * 1024];
    let compressed = gz(&raw);
    let mut out = Vec::new();
    let mut d = flate2::read::GzDecoder::new(&compressed[..]).take(4096 + 1);
    d.read_to_end(&mut out).unwrap();
    assert_eq!(out.len(), 4097, "the take() bound did not stop the decoder");
}

#[test]
fn an_uncompressed_crawl_over_the_cap_is_refused() {
    let raw = vec![b'{'; 8192];
    let err = store::decode_crawl_json(&raw, 4096, "test crawl")
        .expect_err("an oversized plain file was accepted");
    assert!(err.contains("past the 4096 limit"), "was: {err}");
}

/// A normal crawl still round-trips through the file format.
#[test]
fn a_real_crawl_round_trips() {
    let dir = std::env::temp_dir().join(format!("sf-crawl-bounds-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("crawl.json.gz");

    let mut crawl = sfcore::model::Crawl::default();
    crawl.meta.name = "bounds".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    store::save_crawl_file(&crawl, &path).expect("save");

    let loaded = store::load_crawl_file(&path).expect("a crawl we just wrote failed to load");
    assert_eq!(loaded.meta.name, "bounds");
    assert_eq!(loaded.meta.start_urls, vec!["https://example.com/"]);

    let _ = std::fs::remove_dir_all(&dir);
}

/// The public cap is the documented one.
#[test]
fn the_public_cap_is_stated() {
    assert_eq!(store::MAX_CRAWL_JSON_BYTES, 1024 * 1024 * 1024);
}
