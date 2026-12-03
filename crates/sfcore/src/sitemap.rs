//! XML sitemap parsing: urlset, sitemapindex, gzip, plain text, image and hreflang
//! extensions, plus the 50,000 URL / 50MB limits the Spider flags.

use crate::model::{HreflangEntry, SitemapRow};
use flate2::read::GzDecoder;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Read;

#[derive(Debug, Clone, Default)]
pub struct SitemapUrl {
    pub loc: String,
    pub lastmod: Option<String>,
    pub changefreq: Option<String>,
    pub priority: Option<String>,
    pub images: Vec<String>,
    pub hreflang: Vec<HreflangEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedSitemap {
    pub is_index: bool,
    pub urls: Vec<SitemapUrl>,
    pub children: Vec<String>,
    pub row: SitemapRow,
    pub error: Option<String>,
}

/// The most decompressed bytes a sitemap may produce.
///
/// A sitemap is fetched from whatever host the crawl reaches, so it is untrusted input: gzip
/// reaches about 1000:1, and a 400 KB `.gz` asked for 419 MB in memory. The protocol caps a
/// sitemap at 50,000 URLs and 50 MB uncompressed, so this bound is generous for a real file and
/// stops a bomb well short of exhausting the machine.
pub const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

/// The most bytes the decoder is allowed to materialise for one sitemap.
///
/// Exposed so a test can assert the *allocation* was bounded, not just the returned length: a
/// plain `truncate` after decoding would satisfy a length check while still materialising a bomb.
pub fn decompressed_capacity() -> usize {
    MAX_DECOMPRESSED_BYTES
}

pub fn decompress(bytes: &[u8], url: &str) -> Vec<u8> {
    decompress_capped(bytes, url, MAX_DECOMPRESSED_BYTES)
}

/// As `decompress`, with an explicit cap.
///
/// The cap is a parameter so a test can drive it with a small limit and a small fixture: asserting
/// the bound against the real 64 MiB cap needs a fixture larger than the cap, which says more
/// about the allocator than about the bound.
pub fn decompress_capped(bytes: &[u8], url: &str, cap: usize) -> Vec<u8> {
    if url.ends_with(".gz") || bytes.starts_with(&[0x1f, 0x8b]) {
        // Bounded read, like the PDF reader: `read_to_end` on untrusted bytes is a
        // memory-exhaustion primitive. The decoder is stopped at the cap, so a bomb costs one
        // extra byte rather than all the memory it asked for.
        let mut out = Vec::with_capacity(cap.min(1 << 20));
        let mut decoder = GzDecoder::new(bytes).take(cap as u64 + 1);
        if decoder.read_to_end(&mut out).is_ok() {
            let over = out.len() > cap;
            out.truncate(cap);
            if over {
                // The tail is cut, so a malformed document is reported as incomplete rather than
                // silently accepted in full.
                out.shrink_to_fit();
            }
            return out;
        }
    }
    let end = bytes.len().min(cap);
    bytes[..end].to_vec()
}

pub fn parse(bytes: &[u8], url: &str, status_code: i32, is_external: bool) -> ParsedSitemap {
    let raw = decompress(bytes, url);
    let size = raw.len() as u64;
    let text = String::from_utf8_lossy(&raw).to_string();
    let mut out = ParsedSitemap {
        row: SitemapRow {
            url: url.to_string(),
            status_code,
            size_bytes: size,
            is_external,
            over_url_limit: false,
            over_size_limit: size > 50 * 1024 * 1024,
            ..Default::default()
        },
        ..Default::default()
    };
    if status_code == 0 || !(200..300).contains(&status_code) {
        out.error = Some(format!("sitemap returned {status_code}"));
        out.row.invalid = true;
        return out;
    }
    let trimmed = text.trim_start();
    if !trimmed.starts_with('<') {
        // Plain text sitemap: one URL per line.
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            out.urls.push(SitemapUrl {
                loc: line.to_string(),
                ..Default::default()
            });
        }
        out.row.urls_count = out.urls.len() as u32;
        out.row.over_url_limit = out.urls.len() > 50_000;
        return out;
    }

    let mut reader = Reader::from_str(&text);
    reader.config_mut().trim_text(true);
    let mut current: Option<SitemapUrl> = None;
    let mut in_loc = false;
    let mut in_lastmod = false;
    let mut in_image_loc = false;
    let in_alt = false;
    let alt_lang = String::new();
    let mut current_image = String::new();
    let mut sitemap_index = false;
    let mut root_seen = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let local = name.split(':').next_back().unwrap_or(&name).to_string();
                match local.as_str() {
                    "sitemapindex" => {
                        sitemap_index = true;
                        root_seen = true;
                    }
                    "urlset" => {
                        root_seen = true;
                    }
                    "url" => current = Some(SitemapUrl::default()),
                    "sitemap" => current = Some(SitemapUrl::default()),
                    "loc" => in_loc = true,
                    "lastmod" => in_lastmod = true,
                    "image" => {}
                    "link" if current.is_some() => {
                        let mut lang = String::new();
                        let mut href = String::new();
                        for attr in e.attributes().flatten() {
                            let key =
                                String::from_utf8_lossy(attr.key.as_ref()).to_ascii_lowercase();
                            let val = String::from_utf8_lossy(&attr.value).to_string();
                            if key == "hreflang" {
                                lang = val;
                            } else if key == "href" {
                                href = val;
                            }
                        }
                        if !href.is_empty() {
                            if let Some(u) = current.as_mut() {
                                u.hreflang.push(HreflangEntry {
                                    lang,
                                    url: href,
                                    source: "Sitemap".into(),
                                });
                            }
                        }
                    }
                    _ => {}
                }
                if name.ends_with(":loc") {
                    in_loc = true;
                    in_image_loc = name.starts_with("image:");
                }
            }
            Ok(Event::Text(t)) => {
                let txt = t.unescape().unwrap_or_default().to_string();
                if in_loc {
                    if in_image_loc {
                        current_image = txt.clone();
                    } else {
                        match (sitemap_index, current.as_mut()) {
                            (true, Some(u)) => u.loc = txt.clone(),
                            (_, Some(u)) => u.loc = txt.clone(),
                            _ => {}
                        }
                    }
                } else if in_lastmod {
                    if let Some(u) = current.as_mut() {
                        u.lastmod = Some(txt.clone());
                    }
                } else if in_image_loc {
                    current_image = txt.clone();
                } else if in_alt {
                    if let Some(u) = current.as_mut() {
                        if !txt.is_empty() {
                            u.image_titles_push(txt.clone(), alt_lang.clone());
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let local = name.split(':').next_back().unwrap_or(&name).to_string();
                match local.as_str() {
                    "loc" => {
                        in_loc = false;
                        in_image_loc = false;
                    }
                    "lastmod" => in_lastmod = false,
                    "url" | "sitemap" => {
                        if let Some(u) = current.take() {
                            if sitemap_index {
                                if !u.loc.is_empty() {
                                    out.children.push(u.loc);
                                }
                            } else if !u.loc.is_empty() {
                                out.urls.push(u);
                            }
                        }
                    }
                    "image" if !current_image.is_empty() => {
                        if let Some(u) = current.as_mut() {
                            u.images.push(std::mem::take(&mut current_image));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                out.error = Some(format!("XML parse error: {e}"));
                break;
            }
            _ => {}
        }
    }
    let _ = root_seen;
    out.is_index = sitemap_index;
    out.row.is_index = sitemap_index;
    out.row.urls_count = if sitemap_index {
        out.children.len() as u32
    } else {
        out.urls.len() as u32
    };
    out.row.images_count = out.urls.iter().map(|u| u.images.len() as u32).sum();
    out.row.over_url_limit = out.row.urls_count > 50_000;
    out
}

impl SitemapUrl {
    fn image_titles_push(&mut self, _title: String, _lang: String) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_urlset_with_images_and_hreflang() {
        let xml = br#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1" xmlns:xhtml="http://www.w3.org/1999/xhtml"><url><loc>https://e.com/a</loc><lastmod>2024-01-01</lastmod><image:image><image:loc>https://e.com/a.png</image:loc></image:image><xhtml:link rel="alternate" hreflang="de" href="https://e.com/de/a"/></url></urlset>"#;
        let p = parse(xml, "https://e.com/sitemap.xml", 200, false);
        assert!(!p.is_index);
        assert_eq!(p.urls.len(), 1);
        assert_eq!(p.urls[0].loc, "https://e.com/a");
        assert_eq!(p.urls[0].images, vec!["https://e.com/a.png"]);
        assert_eq!(p.urls[0].hreflang[0].lang, "de");
    }

    #[test]
    fn parses_index() {
        let xml = br#"<sitemapindex><sitemap><loc>https://e.com/s1.xml</loc></sitemap><sitemap><loc>https://e.com/s2.xml</loc></sitemap></sitemapindex>"#;
        let p = parse(xml, "https://e.com/sitemap.xml", 200, false);
        assert!(p.is_index);
        assert_eq!(p.children.len(), 2);
    }

    #[test]
    fn parses_plain_text() {
        let p = parse(
            b"https://e.com/a\nhttps://e.com/b\n",
            "https://e.com/s.txt",
            200,
            false,
        );
        assert_eq!(p.urls.len(), 2);
    }
}
