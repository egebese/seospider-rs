//! The PDF reader has to survive real files.
//!
//! A PDF is binary: compressed streams, embedded fonts and binary comments hold bytes that are
//! not valid UTF-8. An earlier version decoded the whole file with `from_utf8_lossy` and then
//! applied the resulting offsets to the raw buffer. Each invalid byte becomes a three-byte
//! replacement character, so every offset after the first invalid byte shifts: the `/Info`
//! dictionary was silently missed on a file whose only sin was a binary comment, and a slice
//! could cross a character boundary.
//!
//! These fixtures are built here rather than checked in, so the invalid bytes are visible in the
//! test itself.

use sfcore::pdf;

/// Build a PDF with an optional binary preamble, an optional compressed content stream and an
/// optional binary blob object (like an embedded font) before the Info dictionary.
fn build(junk_before: &[u8], compress_stream: bool, binary_blob: Option<&[u8]>) -> Vec<u8> {
    // Long enough that deflate compresses it rather than emitting a stored block: a tiny
    // payload is "compressed" but its plain bytes stay visible in the file, which would make
    // the compressed-text test meaningless.
    let drawn = "compressed body text ".repeat(40);
    let stream = format!("BT /F1 12 Tf 72 720 Td ({drawn}) Tj ET");
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_vec(),
    ];
    if compress_stream {
        let data = deflate(stream.as_bytes());
        let mut obj = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            data.len()
        )
        .into_bytes();
        obj.extend_from_slice(&data);
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    } else {
        let mut obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        obj.extend_from_slice(stream.as_bytes());
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }
    if let Some(blob) = binary_blob {
        let mut obj = format!("<< /Length {} >>\nstream\n", blob.len()).into_bytes();
        obj.extend_from_slice(blob);
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }
    objs.push(
        b"<< /Subject (Binary report) /Author (Grace Hopper) \
          /CreationDate (D:20230101120000) /ModDate (D:20230301120000) >>"
            .to_vec(),
    );
    let info = objs.len();

    let mut out = b"%PDF-1.7\n".to_vec();
    out.extend_from_slice(junk_before);
    let mut offsets = Vec::new();
    for (n, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// A zlib stream, produced inline so the test does not depend on a fixture binary.
fn deflate(data: &[u8]) -> Vec<u8> {
    use flate2::write::ZlibEncoder;
    use std::io::Write;
    let mut e = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// Bytes that are not valid UTF-8, and that a lossy decode would turn into three bytes each.
fn invalid_utf8() -> Vec<u8> {
    b"%\xe2\x28\xa1\xff\xfe binary comment \xe2\x28\n".to_vec()
}

#[test]
fn metadata_is_read_past_a_binary_preamble() {
    let body = build(&invalid_utf8(), false, None);
    // The fixture is only meaningful if the lossy decode really does shift the offsets.
    let lossy = String::from_utf8_lossy(&body);
    let raw_at = body.windows(5).position(|w| w == b"/Info").unwrap();
    let lossy_at = lossy.find("/Info").unwrap();
    assert!(
        lossy_at > raw_at,
        "the fixture does not shift offsets: raw {raw_at} vs lossy {lossy_at}"
    );

    let info = pdf::info(&body).expect("a PDF was not recognised");
    assert_eq!(
        info.subject.as_deref(),
        Some("Binary report"),
        "the Info dictionary was missed after binary bytes"
    );
    assert_eq!(info.author.as_deref(), Some("Grace Hopper"));
    assert_eq!(info.created.as_deref(), Some("2023-01-01 12:00:00"));
    assert_eq!(info.modified.as_deref(), Some("2023-03-01 12:00:00"));
    assert_eq!(info.page_count, Some(1));
}

#[test]
fn metadata_is_read_past_a_compressed_stream_and_a_binary_blob() {
    // A real embedded font: every byte value, including lone continuation bytes, saturating the
    // file with invalid UTF-8 before the Info object.
    let blob: Vec<u8> = (0x80u8..=0xFF).cycle().take(4096).collect();
    let body = build(&invalid_utf8(), true, Some(&blob));
    let info = pdf::info(&body).expect("a PDF was not recognised");
    assert_eq!(info.subject.as_deref(), Some("Binary report"));
    assert_eq!(info.author.as_deref(), Some("Grace Hopper"));
    assert_eq!(info.page_count, Some(1));
}

#[test]
fn a_truncated_file_reports_nothing_rather_than_panicking() {
    let mut body = build(&invalid_utf8(), false, None);
    let cut = body.windows(5).position(|w| w == b"/Info").unwrap() + 8;
    body.truncate(cut);
    let info = pdf::info(&body).expect("a truncated PDF is still a PDF");
    assert_eq!(info.subject, None);
    assert_eq!(info.author, None);
    assert_eq!(info.page_count, Some(1));
}

#[test]
fn binary_noise_without_an_info_dictionary_yields_no_metadata() {
    let body = b"%PDF-1.4\n1 0 obj\n<< /Information (decoy) /Author (Real) >>\nendobj\n".to_vec();
    let info = pdf::info(&body).expect("a PDF was not recognised");
    // `/Information` is a different key, and there is no page tree in this stub.
    assert_eq!(info.subject, None);
    assert_eq!(info.author, None);
    assert_eq!(info.page_count, None);
}

#[test]
fn a_body_that_is_not_a_pdf_is_not_treated_as_one() {
    assert!(pdf::info(b"<html><body>not a pdf</body></html>").is_none());
    assert!(pdf::info(b"").is_none());
    assert!(pdf::text(b"not a pdf").is_none());
}

#[test]
fn text_is_read_from_a_content_stream() {
    let body = build(&[], false, None);
    let text = pdf::text(&body).expect("no text was read");
    assert!(
        text.contains("compressed body text"),
        "the drawn string was not read: {text:?}"
    );
}

/// A content stream is almost always Flate-compressed, so the text has to be read after
/// inflating. Scanning the raw bytes finds nothing, which left the word count empty for
/// `storePDF` on any real PDF.
#[test]
fn text_is_read_from_a_flate_compressed_content_stream() {
    let body = build(&[], true, None);
    // The fixture is only meaningful if the text is not visible to a raw scan.
    assert!(
        body.windows(20)
            .position(|w| w == b"compressed body text")
            .is_none(),
        "the fixture does not compress its content stream"
    );
    let text = pdf::text(&body).expect("no text was read from a compressed stream");
    assert!(
        text.contains("compressed body text"),
        "the compressed drawn string was not read: {text:?}"
    );
}

/// A compressed stream also has to survive the binary bytes that usually surround it.
#[test]
fn text_is_read_from_a_compressed_stream_despite_binary_noise() {
    let blob: Vec<u8> = (0x80u8..=0xFF).cycle().take(4096).collect();
    let body = build(&invalid_utf8(), true, Some(&blob));
    let text = pdf::text(&body).expect("no text was read");
    assert!(
        text.contains("compressed body text"),
        "the compressed drawn string was not read: {text:?}"
    );
}

/// A tiny Flate stream that expands to a huge buffer must not be decoded in full.
///
/// This is the decompression-bomb shape: 400 MB of zeros compresses to a few hundred kilobytes.
/// Without a cap, `read_to_end` allocates all of it from a body the crawler accepted as a page.
#[test]
fn an_oversized_stream_is_truncated_at_the_cap() {
    // Build a document whose content stream inflates to far more than the per-stream cap.
    let total = sfcore::pdf::MAX_STREAM_BYTES * 4;
    let raw = vec![b'A'; total];
    let compressed = deflate(&raw);
    assert!(
        compressed.len() < total / 100,
        "the fixture is not a bomb: {} bytes for {total}",
        compressed.len()
    );

    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
    ];
    let mut stream = format!(
        "<< /Length {} /Filter /FlateDecode >>\nstream\n",
        compressed.len()
    )
    .into_bytes();
    stream.extend_from_slice(&compressed);
    stream.extend_from_slice(b"\nendstream");
    objs.push(stream);
    objs.push(b"<< /Subject (Bomb) >>".to_vec());
    let info = objs.len();
    let mut body = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (n, o) in objs.iter().enumerate() {
        offs.push(body.len());
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    let xref = body.len();
    body.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        body.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    body.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );

    // The document on disk is small; the decoded form must stay within the cap.
    assert!(
        body.len() < sfcore::pdf::MAX_STREAM_BYTES,
        "the fixture document should be small on disk, was {}",
        body.len()
    );
    // The stream asked for four times the cap; at most the cap may be materialised. Asserted on
    // the decoded byte count, not on elapsed time: a timing assertion passes on a fast machine
    // even when the bound is gone.
    let decoded = sfcore::pdf::decoded_bytes(&body);
    assert!(
        decoded <= sfcore::pdf::MAX_STREAM_BYTES,
        "the bomb was decoded in full: {decoded} bytes from a {} byte document, cap {}",
        body.len(),
        sfcore::pdf::MAX_STREAM_BYTES
    );
    assert_eq!(
        decoded,
        sfcore::pdf::MAX_STREAM_BYTES,
        "the cap should be reached exactly, not undershot"
    );
    assert!(
        sfcore::pdf::info(&body).is_some(),
        "the document was rejected"
    );
}

/// The per-document budget bounds many streams that are each well within the per-stream cap.
///
/// Each stream inflates to a quarter of the per-stream cap, so the per-stream cap alone can never
/// fire. Thirty-two of them (2 MiB each) sum to well past the document budget, which is the only
/// bound that can stop them.
#[test]
fn the_document_budget_bounds_many_streams() {
    const COUNT: usize = 32;
    let each = sfcore::pdf::MAX_STREAM_BYTES / 4;
    assert!(
        each * COUNT > sfcore::pdf::MAX_DOCUMENT_BYTES,
        "the fixture must exceed the document budget"
    );
    assert!(
        each < sfcore::pdf::MAX_STREAM_BYTES,
        "each stream must stay under the per-stream cap, or this tests the wrong bound"
    );
    let raw = vec![b'B'; each];
    let compressed = deflate(&raw);

    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
    ];
    for _ in 0..COUNT {
        let mut s = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed.len()
        )
        .into_bytes();
        s.extend_from_slice(&compressed);
        s.extend_from_slice(b"\nendstream");
        objs.push(s);
    }
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let decoded = sfcore::pdf::decoded_bytes(&body);
    assert!(
        decoded <= sfcore::pdf::MAX_DOCUMENT_BYTES,
        "the document budget did not bound the work: decoded {decoded}, budget {}",
        sfcore::pdf::MAX_DOCUMENT_BYTES
    );
    assert!(
        decoded < each * COUNT,
        "every stream was decoded in full, so no budget applied: {decoded} of {}",
        each * COUNT
    );
}

/// An uncompressed stream is copied, and that copy is bounded too.
///
/// The per-stream and per-document caps used to apply only to a successful inflate. The
/// `data.to_vec()` paths - an uncompressed stream, and a `/FlateDecode` stream whose
/// decompression failed - bypassed both, so a file with one large raw stream produced as much
/// memory as it had bytes, whatever `maxPageSizeKb` allowed.
#[test]
fn an_uncompressed_stream_is_capped_like_a_compressed_one() {
    // The document is far larger than either cap, and the stream is not compressed at all.
    let payload = vec![b'C'; sfcore::pdf::MAX_DOCUMENT_BYTES * 2];
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
    ];
    let mut stream = format!("<< /Length {} >>\nstream\n", payload.len()).into_bytes();
    stream.extend_from_slice(&payload);
    stream.extend_from_slice(b"\nendstream");
    objs.push(stream);
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let decoded = sfcore::pdf::decoded_bytes(&body);
    assert!(
        decoded <= sfcore::pdf::MAX_STREAM_BYTES,
        "an uncompressed stream bypassed the caps: decoded {decoded} from a {} byte document",
        body.len()
    );
    assert!(
        decoded <= sfcore::pdf::MAX_DOCUMENT_BYTES,
        "the document cap was exceeded: {decoded}"
    );
}

/// A `/FlateDecode` stream whose decompression fails falls back to the raw bytes, capped.
#[test]
fn an_undecodable_flate_stream_falls_back_within_the_caps() {
    // Random bytes are not a valid zlib stream, so `inflate` fails and the raw copy is used.
    let payload: Vec<u8> = (0..sfcore::pdf::MAX_DOCUMENT_BYTES * 2)
        .map(|i| (i * 37 % 251) as u8)
        .collect();
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
    ];
    let mut stream = format!(
        "<< /Length {} /Filter /FlateDecode >>\nstream\n",
        payload.len()
    )
    .into_bytes();
    stream.extend_from_slice(&payload);
    stream.extend_from_slice(b"\nendstream");
    objs.push(stream);
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let decoded = sfcore::pdf::decoded_bytes(&body);
    assert!(
        decoded <= sfcore::pdf::MAX_STREAM_BYTES,
        "the failed-inflate fallback bypassed the caps: decoded {decoded}"
    );
}

/// A regression guard for the claim itself: no path may push more than the document budget.
///
/// The individual tests above each cover one path. This one asserts the *invariant* over a
/// document that mixes every path - an oversized uncompressed stream, an oversized compressed
/// one, and a `/FlateDecode` stream that is not valid zlib - so a future path that forgets to
/// cap itself is caught even if no test names it.
#[test]
fn no_stream_path_can_exceed_the_document_budget() {
    let big = vec![b'C'; sfcore::pdf::MAX_DOCUMENT_BYTES * 2];
    let compressed = deflate(&big);
    let garbage: Vec<u8> = (0..sfcore::pdf::MAX_STREAM_BYTES * 2)
        .map(|i| (i * 37 % 251) as u8)
        .collect();

    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
    ];
    // 1. uncompressed and far too large
    let mut raw_stream = format!("<< /Length {} >>\nstream\n", big.len()).into_bytes();
    raw_stream.extend_from_slice(&big);
    raw_stream.extend_from_slice(b"\nendstream");
    objs.push(raw_stream);
    // 2. compressed, inflates past the caps
    let mut flate_stream = format!(
        "<< /Length {} /Filter /FlateDecode >>\nstream\n",
        compressed.len()
    )
    .into_bytes();
    flate_stream.extend_from_slice(&compressed);
    flate_stream.extend_from_slice(b"\nendstream");
    objs.push(flate_stream);
    // 3. claims FlateDecode but is not valid zlib, so the raw fallback is used
    let mut bad_stream = format!(
        "<< /Length {} /Filter /FlateDecode >>\nstream\n",
        garbage.len()
    )
    .into_bytes();
    bad_stream.extend_from_slice(&garbage);
    bad_stream.extend_from_slice(b"\nendstream");
    objs.push(bad_stream);

    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let decoded = sfcore::pdf::decoded_bytes(&body);
    assert!(
        decoded <= sfcore::pdf::MAX_DOCUMENT_BYTES,
        "a stream path exceeded the document budget: decoded {decoded}, budget {}",
        sfcore::pdf::MAX_DOCUMENT_BYTES
    );
    // Three streams at the per-stream cap is the most this fixture can produce, and that is
    // below the document budget; the point is that no path escaped its cap to exceed it.
    assert_eq!(
        decoded,
        sfcore::pdf::MAX_STREAM_BYTES * 3,
        "each of the three streams should stop at the per-stream cap"
    );
}

/// A PDF's own hyperlinks, which `extractPDFLinks` reports and crawls.
#[test]
fn links_inside_a_pdf_are_read() {
    let link =
        b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (https://example.com/inside-pdf) >> \
                 /Rect [72 700 200 720] >>";
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 42 >>\nstream\nBT /F1 12 Tf 72 720 Td (text) Tj ET\nendstream".to_vec(),
        link.to_vec(),
    ];
    objs.push(b"<< /Subject (x) >>".to_vec());
    let mut body = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (n, b) in objs.iter().enumerate() {
        offs.push(body.len());
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(b);
        body.extend_from_slice(b"\nendobj\n");
    }
    let xref = body.len();
    body.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        body.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    body.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );

    let links = pdf::links(&body, false);
    assert_eq!(links.len(), 1, "the /URI action was not read: {links:?}");
    assert_eq!(links[0].target, "https://example.com/inside-pdf");
    assert!(pdf::links(b"<html>not a pdf", false).is_empty());
}

/// A link's text is the glyphs drawn inside its `/Rect`, not the annotation's `/Contents`.
///
/// `/Contents` on an annotation is an optional description and is usually absent, so reading it
/// proved the wrong field. Two links over two lines of text must each get their own line.
#[test]
fn link_text_comes_from_the_glyphs_inside_the_rect() {
    let content = "BT /F1 12 Tf 72 700 Td (First link text) Tj 0 -40 Td (Second link text) Tj ET";
    let annots = [
        b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://example.com/first) >> /Rect [72 695 200 715] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://example.com/second) >> /Rect [72 655 200 675] >>".to_vec(),
    ];
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Annots [5 0 R 6 0 R] >>".to_vec(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).into_bytes(),
    ];
    objs.extend(annots);
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let links = pdf::links(&body, true);
    assert_eq!(links.len(), 2, "{links:?}");
    let first = links
        .iter()
        .find(|l| l.target.ends_with("/first"))
        .expect("the first link");
    let second = links
        .iter()
        .find(|l| l.target.ends_with("/second"))
        .expect("the second link");
    assert_eq!(
        first.text.as_deref(),
        Some("First link text"),
        "the first link's glyphs were not matched"
    );
    assert_eq!(
        second.text.as_deref(),
        Some("Second link text"),
        "the second link's glyphs were not matched"
    );

    // The text is only read when asked for.
    let without = pdf::links(&body, false);
    assert!(without.iter().all(|l| l.text.is_none()));
}

/// An annotation's `/Contents` description must not be reported as the link's text.
#[test]
fn annotation_contents_is_not_used_as_link_text() {
    let content = "BT /F1 12 Tf 72 700 Td (the visible words) Tj ET";
    let annot = b"<< /Type /Annot /Subtype /Link /Contents (a tooltip, not the text) \
                   /A << /S /URI /URI (http://example.com/x) >> /Rect [72 695 300 715] >>"
        .to_vec();
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        annot,
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let text = pdf::links(&body, true)[0].text.clone();
    assert_eq!(
        text.as_deref(),
        Some("the visible words"),
        "the annotation description was used instead of the glyphs"
    );
}

/// A link whose rectangle covers no glyphs reports no text, rather than a guess.
#[test]
fn a_link_with_no_text_in_its_rect_reports_none() {
    let content = "BT /F1 12 Tf 72 700 Td (somewhere else) Tj ET";
    let annot = b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://example.com/empty) >> /Rect [400 100 500 120] >>".to_vec();
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        annot,
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    assert_eq!(
        pdf::links(&body, true)[0].text,
        None,
        "text was invented for a link over empty space"
    );
}

/// A `/URI` action that is not a link annotation must not be reported as a hyperlink.
///
/// The reader scans raw `/URI`, and the same action shape appears in places that are not links:
/// `/OpenAction` on the catalogue opens a URL when the document does. Reporting that would crawl
/// a URL no link on the page contains.
#[test]
fn a_document_open_action_is_not_a_hyperlink() {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /URI /URI (http://evil.example/open) >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let links = pdf::links(&body, false);
    assert!(
        links.is_empty(),
        "an /OpenAction URI was reported as a hyperlink: {links:?}"
    );
}

/// A URI annotation that is not `/Subtype /Link` is not a hyperlink either.
#[test]
fn a_non_link_uri_annotation_is_not_a_hyperlink() {
    // `/Subtype /Screen` with a `/URI` action: a media annotation, not a link.
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Screen /A << /S /URI /URI (http://example.com/media) >> >>"
            .to_vec(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    assert!(
        pdf::links(&body, false).is_empty(),
        "a /Screen annotation's URI was reported as a hyperlink"
    );
}

/// A `/Link` annotation is still read - the gate must not reject the real thing.
#[test]
fn a_link_annotation_is_still_read() {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://example.com/a) >> >>".to_vec(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let links = pdf::links(&body, false);
    assert_eq!(links.len(), 1, "a real link was rejected: {links:?}");
    assert_eq!(links[0].target, "http://example.com/a");
}

/// The link-text reader is a second consumer of the same untrusted streams.
///
/// It first copied the page's content stream whole on both raw paths, reopening the allocation
/// hole the content-stream reader had already closed: a 33 MB uncompressed stream produced a
/// 33 MB link text with `MAX_STREAM_BYTES` at 8 MiB.
#[test]
fn link_text_never_decodes_more_than_the_stream_cap() {
    let payload = "A".repeat(sfcore::pdf::MAX_STREAM_BYTES * 4);
    let content = format!("BT /F1 12 Tf 72 700 Td ({payload}) Tj ET");
    let annot = b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://x/y) >> /Rect [72 695 4000 715] >>";
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        annot.to_vec(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let text = pdf::links(&body, true)
        .first()
        .and_then(|l| l.text.clone())
        .unwrap_or_default();
    assert!(
        text.len() <= sfcore::pdf::MAX_STREAM_BYTES,
        "the link-text reader produced {} bytes from an uncompressed stream, past the {} cap",
        text.len(),
        sfcore::pdf::MAX_STREAM_BYTES
    );
}

/// The link-text reader's stream decoder is bounded on both raw paths.
///
/// Asserted on `stream_body` directly, because going through `links` cannot distinguish "capped"
/// from "truncated mid-operator, so no text": both yield None for an oversized stream. The decoded
/// length is the quantity that actually shows the bound.
#[test]
fn stream_body_caps_the_uncompressed_path() {
    let payload = vec![b'C'; sfcore::pdf::MAX_STREAM_BYTES * 3];
    let body = pdf_with_stream(&payload, false);
    let decoded = sfcore::pdf::stream_body(&body, 4, sfcore::pdf::MAX_DOCUMENT_BYTES)
        .expect("the stream was not found");
    assert_eq!(
        decoded.len(),
        sfcore::pdf::MAX_STREAM_BYTES,
        "an uncompressed stream was copied past the per-stream cap"
    );
}

/// And on the failed-inflate fallback.
#[test]
fn stream_body_caps_the_failed_inflate_fallback() {
    // Not valid zlib: `inflate` fails and the raw bytes would be copied whole.
    let payload: Vec<u8> = (0..sfcore::pdf::MAX_STREAM_BYTES * 3)
        .map(|i| (i * 37 % 251) as u8)
        .collect();
    let body = pdf_with_stream(&payload, true);
    let decoded = sfcore::pdf::stream_body(&body, 4, sfcore::pdf::MAX_DOCUMENT_BYTES)
        .expect("the stream was not found");
    assert_eq!(
        decoded.len(),
        sfcore::pdf::MAX_STREAM_BYTES,
        "the failed-inflate fallback was copied past the per-stream cap"
    );
}

/// The document budget, when smaller than the per-stream cap, is what bounds the copy.
#[test]
fn stream_body_honours_a_smaller_document_budget() {
    let payload = vec![b'D'; 4096];
    let body = pdf_with_stream(&payload, false);
    let decoded = sfcore::pdf::stream_body(&body, 4, 100).expect("the stream was not found");
    assert_eq!(decoded.len(), 100, "the document budget was not applied");
}

/// A PDF whose object 4 is a content stream with `payload`, optionally declaring FlateDecode.
fn pdf_with_stream(payload: &[u8], flate: bool) -> Vec<u8> {
    let header = if flate {
        format!("<< /Length {} /Filter /FlateDecode >>", payload.len())
    } else {
        format!("<< /Length {} >>", payload.len())
    };
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec(),
        [header.as_bytes(), b"\nstream\n", payload, b"\nendstream"].concat(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    body
}

/// Text positioned with `Tm` must be found.
///
/// `a b c d e f Tm` puts the origin at `e f`. The operands were collected in reverse, so indexes
/// 4 and 5 read `b` and `a` - the origin was always wrong and `Tm`-positioned text never matched,
/// which is how most pages place their text.
#[test]
fn link_text_positioned_by_tm_is_read() {
    let build = |content: &str| {
        let annot = b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://x/y) >> /Rect [60 690 400 720] >>";
        let objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            annot.to_vec(),
        ];
        let mut body = b"%PDF-1.7\n".to_vec();
        for (n, o) in objs.iter().enumerate() {
            body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
            body.extend_from_slice(o);
            body.extend_from_slice(b"\nendobj\n");
        }
        body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
        body
    };

    let inside = build("BT /F1 12 Tf 1 0 0 1 72 700 Tm (set by Tm) Tj ET");
    assert_eq!(
        pdf::links(&inside, true)[0].text.as_deref(),
        Some("set by Tm"),
        "text positioned with Tm was not matched"
    );

    // The same operator far from the rect must not match.
    let outside = build("BT /F1 12 Tf 1 0 0 1 2000 2000 Tm (far away) Tj ET");
    assert_eq!(
        pdf::links(&outside, true)[0].text,
        None,
        "a Tm far outside the rect was matched"
    );
}

/// A page's `/Contents` is often an array of streams; every one has to be read.
///
/// Only the first reference used to be decoded, so a link whose glyphs were in the second stream
/// got no text.
#[test]
fn link_text_spans_all_page_content_streams() {
    let first = "BT /F1 12 Tf 0 0 Td ET";
    let second = "BT /F1 12 Tf 72 700 Td (only in the second stream) Tj ET";
    let annot = b"<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://x/y) >> /Rect [60 690 400 720] >>";
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /Contents [4 0 R 5 0 R] /Annots [6 0 R] >>".to_vec(),
        format!("<< /Length {} >>\nstream\n{first}\nendstream", first.len()).into_bytes(),
        format!(
            "<< /Length {} >>\nstream\n{second}\nendstream",
            second.len()
        )
        .into_bytes(),
        annot.to_vec(),
    ];
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    assert_eq!(
        pdf::links(&body, true)[0].text.as_deref(),
        Some("only in the second stream"),
        "a text run in the second /Contents stream was not read"
    );
}

/// Many links on one page must all get their text.
///
/// The page's content stream was decoded and charged once per *link*, so a page carrying twenty
/// links spent its stream's size twenty times: with a 2 MiB stream and the 32 MiB document budget,
/// only sixteen of twenty links reported text, and the work was O(links x page-size). Each page is
/// decoded once now.
#[test]
fn many_links_on_one_page_all_get_their_text() {
    const LINKS: usize = 20;
    let filler = " ".repeat(2 * 1024 * 1024);
    let content = format!("BT /F1 10 Tf 72 700 Td (hello) Tj ET {filler}");
    // Objects: 1 catalog, 2 pages, 3 page, 4 content, 5.. annotations.
    let annots: Vec<String> = (0..LINKS).map(|i| format!("{} 0 R", 5 + i)).collect();
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [{}] >>",
            annots.join(" ")
        )
        .into_bytes(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
    ];
    for i in 0..LINKS {
        objs.push(
            format!(
                "<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://x/{i}) >> \
                 /Rect [60 690 400 720] >>"
            )
            .into_bytes(),
        );
    }
    let mut body = b"%PDF-1.7\n".to_vec();
    for (n, o) in objs.iter().enumerate() {
        body.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        body.extend_from_slice(o);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");

    let links = pdf::links(&body, true);
    assert_eq!(links.len(), LINKS, "not every link was read");
    let with_text = links.iter().filter(|l| l.text.is_some()).count();
    assert_eq!(
        with_text, LINKS,
        "only {with_text} of {LINKS} links got text: the page's stream was charged per link \
         rather than per page"
    );
    assert!(links.iter().all(|l| l.text.as_deref() == Some("hello")));
}
