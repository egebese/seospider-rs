//! The parts of a PDF the Spider reports: page count, subject, author and the two dates.
//!
//! `extractPDFInfo` fills the PDF columns and `storePDF` keeps the body; the original reads
//! these with a full PDF library. Only a small subset is needed here - the document
//! information dictionary and the page tree count - so the file is scanned rather than parsed
//! into an object model.
//!
//! Nothing here is lossy about the *absence* of a value: a PDF without an Info dictionary
//! reports no author rather than an empty string, and a file that is not a PDF at all yields
//! `None` so the caller can leave the columns blank.

use crate::model::PdfInfo;

/// Read the metadata of a PDF body. `None` when the body is not a PDF.
pub fn info(bytes: &[u8]) -> Option<PdfInfo> {
    if !bytes.starts_with(b"%PDF") {
        return None;
    }
    let mut out = PdfInfo::default();

    // The Info dictionary is a plain dictionary referenced from the trailer:
    //   /Info 12 0 R
    if let Some(obj) = info_object(bytes) {
        out.subject = dict_string(obj, b"Subject");
        out.author = dict_string(obj, b"Author");
        out.created = dict_date(obj, b"CreationDate");
        out.modified = dict_date(obj, b"ModDate");
    }
    out.page_count = page_count(bytes);
    Some(out)
}

/// Extract the text of a PDF, for `storePDF` and the PDF word count.
pub fn text(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"%PDF") {
        return None;
    }
    let mut out = String::new();
    // Text lives in content streams between BT and ET, drawn with Tj and TJ. Walking the raw
    // bytes gets the literal strings without unfiltering every stream, which is what the
    // word count needs.
    for chunk in bytes.split(|b| *b == 0x0a) {
        let line = String::from_utf8_lossy(chunk);
        if let Some(i) = line.find("Tj") {
            if let Some(s) = pdf_literal(&line[..i]) {
                out.push_str(&s);
                out.push(' ');
            }
        }
        if let Some(i) = line.find("TJ") {
            let head = &line[..i];
            if let Some(open) = head.rfind('[') {
                for part in head[open + 1..].split(')') {
                    if let Some(paren) = part.find('(') {
                        out.push_str(&unescape(&part.as_bytes()[paren + 1..]));
                        out.push(' ');
                    }
                }
            }
        }
    }
    let trimmed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// The bytes of the object `/Info` points at, or the inline Info dictionary.
fn info_object(bytes: &[u8]) -> Option<&[u8]> {
    let text = String::from_utf8_lossy(bytes);
    // An object reference: /Info 12 0 R
    let mut search = 0usize;
    while let Some(i) = text[search..].find("/Info") {
        let start = search + i + "/Info".len();
        let rest: String = text[start..].chars().take(40).collect();
        let rest = rest.trim_start();
        if rest.starts_with("<<") {
            return Some(&bytes[start + (text[start..].len() - rest.len())..]);
        }
        let mut parts = rest.split_whitespace();
        if let (Some(num), Some(gen), Some(kind)) = (parts.next(), parts.next(), parts.next()) {
            if kind.starts_with('R') && num.chars().all(|c| c.is_ascii_digit()) && gen == "0" {
                return object_body(bytes, num.parse::<u32>().ok()?);
            }
        }
        search = start;
    }
    None
}

/// The body between `N 0 obj` and `endobj` for object `n`.
fn object_body(bytes: &[u8], n: u32) -> Option<&[u8]> {
    let needle = format!("{n} 0 obj");
    let hay = String::from_utf8_lossy(bytes);
    let at = hay.find(&needle)?;
    let start = at + needle.len();
    let end = hay[start..].find("endobj")? + start;
    Some(&bytes[start..end])
}

/// A `/Key (value)` or `/Key <hex>` string in a dictionary body.
fn dict_string(body: &[u8], key: &[u8]) -> Option<String> {
    let needle = [b"/".as_slice(), key].concat();
    let at = find(body, &needle)? + needle.len();
    let rest = &body[at..];
    let rest = skip_ws(rest);
    match rest.first()? {
        b'(' => {
            let end = closing_paren(rest)?;
            let value = unescape(&rest[1..end]);
            (!value.is_empty()).then_some(value)
        }
        b'<' if rest.get(1) == Some(&b'<') => None,
        b'<' => {
            let end = rest.iter().position(|b| *b == b'>')?;
            let value = decode_hex(&rest[1..end]);
            (!value.is_empty()).then_some(value)
        }
        _ => None,
    }
}

/// A `/Key (D:YYYYMMDD...)` date, normalised to `YYYY-MM-DD HH:MM:SS`.
fn dict_date(body: &[u8], key: &[u8]) -> Option<String> {
    let raw = dict_string(body, key)?;
    let digits: String = raw
        .trim_start_matches("D:")
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() < 4 {
        return None;
    }
    let year = &digits[0..4];
    let month = digits.get(4..6).filter(|s| s.len() == 2).unwrap_or("01");
    let day = digits.get(6..8).filter(|s| s.len() == 2).unwrap_or("01");
    let hour = digits.get(8..10).filter(|s| s.len() == 2).unwrap_or("00");
    let minute = digits.get(10..12).filter(|s| s.len() == 2).unwrap_or("00");
    let second = digits.get(12..14).filter(|s| s.len() == 2).unwrap_or("00");
    Some(format!("{year}-{month}-{day} {hour}:{minute}:{second}"))
}

/// The page count: the `/Count` of the root page tree, or the number of `/Type /Page` objects.
fn page_count(bytes: &[u8]) -> Option<u32> {
    let text = String::from_utf8_lossy(bytes);
    // The last `/Count` in the file belongs to the root Pages node in the usual layout, and is
    // authoritative; a linearised file repeats it, still with the same value.
    let mut count = None;
    let mut search = 0usize;
    while let Some(i) = text[search..].find("/Count") {
        let at = search + i + "/Count".len();
        let mut n = 0u32;
        let mut seen = false;
        for c in text[at..].chars().skip_while(|c| c.is_whitespace()) {
            if let Some(d) = c.to_digit(10) {
                n = n.saturating_mul(10).saturating_add(d);
                seen = true;
            } else {
                break;
            }
        }
        if seen {
            count = Some(n);
        }
        search = at;
    }
    if count.is_some_and(|n| n > 0) {
        return count;
    }
    // No usable page tree: count the page objects themselves.
    let pages = text.matches("/Type /Page").count() as u32;
    (pages > 0).then_some(pages)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn skip_ws(mut b: &[u8]) -> &[u8] {
    while let Some(first) = b.first() {
        if first.is_ascii_whitespace() {
            b = &b[1..];
        } else {
            break;
        }
    }
    b
}

/// Index of the `)` closing the literal string that starts at `b[0] == b'('`.
fn closing_paren(b: &[u8]) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn pdf_literal(head: &str) -> Option<String> {
    let open = head.rfind('(')?;
    let bytes = head.as_bytes();
    let end = closing_paren(&bytes[open..])? + open;
    Some(unescape(&bytes[open + 1..end]))
}

fn unescape(b: &[u8]) -> String {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            i += 1;
            match b[i] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'(' => out.push(b'('),
                b')' => out.push(b')'),
                b'\\' => out.push(b'\\'),
                d @ b'0'..=b'7' => {
                    let mut value = (d - b'0') as u32;
                    let mut taken = 1;
                    while taken < 3 {
                        match b.get(i + 1) {
                            Some(n @ b'0'..=b'7') => {
                                value = value * 8 + (n - b'0') as u32;
                                i += 1;
                                taken += 1;
                            }
                            _ => break,
                        }
                    }
                    out.push(value as u8);
                }
                other => out.push(other),
            }
        } else {
            out.push(b[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).trim().to_string()
}

fn decode_hex(b: &[u8]) -> String {
    let digits: Vec<u8> = b
        .iter()
        .copied()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    let bytes: Vec<u8> = digits
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| {
            let hi = (c[0] as char).to_digit(16).unwrap_or(0) as u8;
            let lo = (c[1] as char).to_digit(16).unwrap_or(0) as u8;
            hi << 4 | lo
        })
        .collect();
    // UTF-16BE with a BOM is the PDF convention for non-ASCII metadata.
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units).trim().to_string()
    } else {
        String::from_utf8_lossy(&bytes).trim().to_string()
    }
}
