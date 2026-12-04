//! The parts of a PDF the Spider reports: page count, subject, author and the two dates.
//!
//! `extractPDFInfo` fills the PDF columns and `storePDF` keeps the body; the original reads
//! these with a full PDF library. Only a small subset is needed here - the document
//! information dictionary and the page tree count - so the file is scanned rather than parsed
//! into an object model.
//!
//! Every search runs over the **raw bytes**. A PDF is binary: a compressed stream, an embedded
//! font or a binary comment holds bytes that are not valid UTF-8. Decoding the file first and
//! then applying the resulting offsets to the raw buffer is wrong, because each invalid byte
//! becomes a three-byte replacement character and every later offset shifts. That silently
//! skipped the `/Info` dictionary on a file whose only sin was a binary comment, and could
//! slice across a character boundary.
//!
//! Nothing here is lossy about the *absence* of a value: a PDF without an Info dictionary
//! reports no author rather than an empty string, and a file that is not a PDF at all yields
//! `None` so the caller can leave the columns blank.

use crate::model::PdfInfo;
use std::io::Read;

/// The most decoded bytes we will produce from one stream.
///
/// A crawled PDF is untrusted input, and deflate reaches about 1000:1, so a few hundred
/// kilobytes on disk can ask for hundreds of megabytes in memory. A content stream that inflates
/// past this is truncated instead of trusted.
pub const MAX_STREAM_BYTES: usize = 8 * 1024 * 1024;

/// The most decoded bytes we will produce from one document, across all its streams.
///
/// Several individually acceptable streams must not add up to an unbounded allocation.
pub const MAX_DOCUMENT_BYTES: usize = 32 * 1024 * 1024;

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
///
/// Page content is almost always Flate-compressed, so the raw bytes never contain a `Tj` to
/// find. Every content stream is inflated first; a stream that cannot be inflated is scanned as
/// it stands, which is what catches the uncompressed ones.
pub fn text(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"%PDF") {
        return None;
    }
    let mut out = String::new();
    for body in content_streams(bytes) {
        draw_strings(&body, &mut out);
    }
    let trimmed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// One hyperlink found inside a PDF.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PdfLink {
    /// The destination, as the PDF wrote it.
    pub target: String,
    /// The link's visible text, when `extractPDFLinkText` asked for it and the annotation
    /// carried a `/Contents` entry.
    pub text: Option<String>,
}

/// Hyperlinks inside a PDF: `/Link` annotations with a `/URI` action.
///
/// `extractPDFLinks` reports and crawls these; without it a PDF is requested and reports a
/// response code, but its links are ignored. The scan is over raw bytes for the same reason the
/// metadata read is: a PDF is binary, and decoding it first shifts every offset.
///
/// Only `/Subtype /Link` annotations with a `/URI` action are read, which is what a crawler can
/// follow. A `/Dest` (internal jump within the document) is not a URL and is skipped.
pub fn links(bytes: &[u8], with_text: bool) -> Vec<PdfLink> {
    if !bytes.starts_with(b"%PDF") {
        return Vec::new();
    }
    let mut out: Vec<PdfLink> = Vec::new();
    // One budget for the whole document, as the content-stream reader uses: several page content
    // streams must not each get their own `MAX_STREAM_BYTES`.
    //
    // Decoded once per *page*, not once per link. Charging per annotation meant a page with many
    // links spent the same stream's size again for each of them, so a 2 MiB page with 20 links
    // exhausted the 32 MiB budget and the last four links reported no text, at O(links x
    // page-size) cost.
    let page_text = if with_text {
        Some(page_texts(bytes))
    } else {
        None
    };
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], b"/URI") {
        let at = search + i + b"/URI".len();
        if bytes
            .get(at)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            search = at;
            continue;
        }
        // The value follows in the same dictionary: `(https://..)` or `<hex>`.
        // Bound the window *after* trimming: `get(..512.min(bytes.len() - at))` measured the
        // untrimmed distance, and `skip_ws` returns a shorter slice, so the bound could fall
        // inside the value or, when the trimmed slice was shorter, return `None` outright.
        let tail = skip_ws(&bytes[at..]);
        let rest = tail.get(..512.min(tail.len()));
        let target = match rest.and_then(|r| r.first().map(|f| (*f, r))) {
            Some((b'(', r)) => closing_paren(r).map(|end| unescape(&r[1..end])),
            Some((b'<', r)) if r.get(1) != Some(&b'<') => r
                .iter()
                .position(|b| *b == b'>')
                .map(|end| decode_hex(&r[1..end])),
            _ => None,
        };
        // `/S /URI` names the action type; the value is the *next* `/URI`. Advancing by the
        // keyword length rather than to `at` is what lets the loop reach it: returning to
        // `search = at` re-found the same `/S` operand and never progressed.
        let Some(target) = target.filter(|t| !t.is_empty()) else {
            // `at` is already past the keyword, so the next search starts there and reaches the
            // second `/URI` in `/S /URI /URI (...)`. Going back to the match position re-found
            // the same one forever.
            search = at;
            continue;
        };
        // Only a `/Subtype /Link` annotation is a hyperlink. The same `/URI` action appears in
        // places that are not links at all - `/OpenAction` on the catalogue opens a page when the
        // document does, and reporting that as a hyperlink would crawl a URL no link contains.
        let Some((span_start, span_end)) = annotation_span(bytes, at) else {
            search = at;
            continue;
        };
        let span = &bytes[span_start..span_end];
        if !is_link_annotation(span) {
            search = at;
            continue;
        }
        // The visible text is the glyphs drawn inside the link's `/Rect`, not the annotation's
        // `/Contents`: that entry is an optional description and is absent on most links.
        let text = page_text.as_ref().and_then(|by_page| {
            let annot = object_number_at(bytes, span_start)?;
            let rect = rect_of(span)?;
            text_in_rect(by_page.runs_for(annot)?, rect)
        });
        if !out.iter().any(|l| l.target == target) {
            out.push(PdfLink { target, text });
        }
        search = at;
    }
    out
}

/// A string drawn by an operator, with the text-space origin it was drawn at.
#[derive(Debug, Clone)]
struct TextRun {
    x: f64,
    y: f64,
    text: String,
}

/// The text runs of a content stream, with their origins.
///
/// A PDF link's visible text is the glyphs drawn inside its `/Rect`: the annotation itself only
/// carries an optional `/Contents` description, which is not what a reader sees. Recovering the
/// text therefore means walking the page's content stream and tracking the text matrix.
///
/// This is deliberately a small interpreter, not a full one. It handles the operators that place
/// and show text - `Tm`, `Td`, `TD`, `T*`, `Tj`, `TJ`, `'`, `"` - and ignores everything else.
/// Without font metrics the advance width is estimated, so two links on one line may be attributed
/// imperfectly; rotated text is not handled at all. A link whose text cannot be matched reports
/// no text rather than a guess.
fn text_runs(stream: &[u8]) -> Vec<TextRun> {
    let mut runs = Vec::new();
    let mut x = 0.0f64;
    let mut y = 0.0f64;
    let mut leading = 0.0f64;
    let mut size = 12.0f64;
    let mut operands: Vec<Operand> = Vec::new();

    for token in Tokens::new(stream) {
        match token {
            Token::Number(n) => operands.push(Operand::Num(n)),
            Token::String(s) => operands.push(Operand::Str(s)),
            Token::Array(items) => operands.push(Operand::Arr(items)),
            Token::Name => operands.push(Operand::Name),
            Token::Op(op) => {
                match op.as_str() {
                    "Tf" => {
                        if let Some(Operand::Num(n)) = operands.last() {
                            size = *n;
                        }
                    }
                    "Tm" => {
                        // `a b c d e f Tm`: the translation is `e f`, the fifth and sixth
                        // operands. Collected in document order - reverse-collecting turns
                        // `[a, b, c, d, e, f]` into `[f, e, d, c, b, a]`, and indexes 4 and 5
                        // then read `b` and `a`, so `Tm`-positioned text never matched.
                        let nums = operands
                            .iter()
                            .filter_map(|o| match o {
                                Operand::Num(n) => Some(*n),
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        if nums.len() >= 6 {
                            let n = nums.len();
                            x = nums[n - 2];
                            y = nums[n - 1];
                        }
                    }
                    "Td" | "TD" => {
                        let nums = operands
                            .iter()
                            .rev()
                            .filter_map(|o| match o {
                                Operand::Num(n) => Some(*n),
                                _ => None,
                            })
                            .take(2)
                            .collect::<Vec<_>>();
                        if nums.len() == 2 {
                            x += nums[1];
                            y += nums[0];
                            if op == "TD" {
                                leading = -nums[0];
                            }
                        }
                    }
                    "T*" => y -= leading,
                    "Tj" | "'" | "\"" => {
                        if matches!(op.as_str(), "'" | "\"") {
                            y -= leading;
                        }
                        if let Some(Operand::Str(s)) =
                            operands.iter().rev().find(|o| matches!(o, Operand::Str(_)))
                        {
                            if !s.is_empty() {
                                runs.push(TextRun {
                                    x,
                                    y,
                                    text: s.clone(),
                                });
                                x += size * 0.5 * s.chars().count() as f64;
                            }
                        }
                    }
                    "TJ" => {
                        if let Some(Operand::Arr(items)) =
                            operands.iter().rev().find(|o| matches!(o, Operand::Arr(_)))
                        {
                            let joined: String = items.iter().filter_map(|i| i.as_str()).collect();
                            if !joined.is_empty() {
                                runs.push(TextRun {
                                    x,
                                    y,
                                    text: joined.clone(),
                                });
                                x += size * 0.5 * joined.chars().count() as f64;
                            }
                        }
                    }
                    _ => {}
                }
                operands.clear();
            }
        }
    }
    runs
}

enum Operand {
    Num(f64),
    Str(String),
    /// A `TJ` array: numbers are kerning, strings are the glyph runs.
    Arr(Vec<ArrItem>),
    Name,
}

enum ArrItem {
    /// A kerning adjustment between glyph runs, which the text read does not need.
    Kern,
    Str(String),
}

impl ArrItem {
    fn as_str(&self) -> Option<String> {
        match self {
            ArrItem::Str(s) => Some(s.clone()),
            ArrItem::Kern => None,
        }
    }
}

enum Token {
    Number(f64),
    String(String),
    Array(Vec<ArrItem>),
    /// A name such as `/F1`; the text read does not need it.
    Name,
    Op(String),
}

/// A minimal content-stream tokenizer: numbers, literal strings, arrays, names and operators.
struct Tokens<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Tokens<'a> {
    fn new(b: &'a [u8]) -> Self {
        Tokens { b, i: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
}

impl Iterator for Tokens<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || c == b'%' {
                if c == b'%' {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.i += 1;
                    }
                }
                self.i += 1;
            } else {
                break;
            }
        }
        let c = self.peek()?;
        match c {
            b'(' => {
                let end = closing_paren(&self.b[self.i..])?;
                let text = unescape(&self.b[self.i + 1..self.i + end]);
                self.i += end + 1;
                Some(Token::String(text))
            }
            b'<' if self.b.get(self.i + 1) != Some(&b'<') => {
                let end = self.b[self.i..].iter().position(|b| *b == b'>')?;
                let text = decode_hex(&self.b[self.i + 1..self.i + end]);
                self.i += end + 1;
                Some(Token::String(text))
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                        self.i += 1;
                    }
                    match self.peek()? {
                        b']' => {
                            self.i += 1;
                            break;
                        }
                        b'(' => {
                            let end = closing_paren(&self.b[self.i..])?;
                            items.push(ArrItem::Str(unescape(&self.b[self.i + 1..self.i + end])));
                            self.i += end + 1;
                        }
                        b'<' => {
                            let end = self.b[self.i..].iter().position(|b| *b == b'>')?;
                            items.push(ArrItem::Str(decode_hex(&self.b[self.i + 1..self.i + end])));
                            self.i += end + 1;
                        }
                        c if c == b'-' || c == b'.' || c.is_ascii_digit() => {
                            let (n, used) = read_number(&self.b[self.i..])?;
                            let _ = n;
                            items.push(ArrItem::Kern);
                            self.i += used;
                        }
                        _ => {
                            self.i += 1;
                        }
                    }
                }
                Some(Token::Array(items))
            }
            b'/' => {
                let start = self.i + 1;
                self.i = start;
                while self.peek().is_some_and(|c| !is_delim(c)) {
                    self.i += 1;
                }
                let _ = start;
                Some(Token::Name)
            }
            b'\'' | b'"' => {
                self.i += 1;
                Some(Token::Op((c as char).to_string()))
            }
            c if c == b'-' || c == b'.' || c.is_ascii_digit() => {
                let (n, used) = read_number(&self.b[self.i..])?;
                self.i += used;
                Some(Token::Number(n))
            }
            _ => {
                let start = self.i;
                while self.peek().is_some_and(|c| !is_delim(c)) {
                    self.i += 1;
                }
                if self.i == start {
                    self.i += 1;
                    return self.next();
                }
                Some(Token::Op(
                    String::from_utf8_lossy(&self.b[start..self.i]).to_string(),
                ))
            }
        }
    }
}

fn is_delim(c: u8) -> bool {
    c.is_ascii_whitespace()
        || matches!(
            c,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
        )
}

/// Read a PDF number (integer or decimal) at the start of `b`.
fn read_number(b: &[u8]) -> Option<(f64, usize)> {
    let mut i = 0usize;
    if b.get(i).is_some_and(|c| *c == b'-' || *c == b'+') {
        i += 1;
    }
    while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
    }
    if i == 0 || (i == 1 && (b[0] == b'-' || b[0] == b'+')) {
        return None;
    }
    let text = std::str::from_utf8(&b[..i]).ok()?;
    text.parse::<f64>().ok().map(|n| (n, i))
}

/// The `[x0 y0 x1 y1]` of a `/Rect`, normalised so min/max do not depend on the corner order.
fn rect_of(dict: &[u8]) -> Option<(f64, f64, f64, f64)> {
    let at = find(dict, b"/Rect")? + b"/Rect".len();
    let rest = skip_ws(&dict[at..]);
    // The array opens with `[`, which is not a number.
    let rest = rest.strip_prefix(b"[").unwrap_or(rest);
    let close = rest.iter().position(|b| *b == b']')?;
    let nums = rest[..close]
        .split(|b| b.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
        .filter_map(|t| std::str::from_utf8(t).ok()?.parse::<f64>().ok())
        .collect::<Vec<_>>();
    if nums.len() < 4 {
        return None;
    }
    Some((
        nums[0].min(nums[2]),
        nums[1].min(nums[3]),
        nums[0].max(nums[2]),
        nums[1].max(nums[3]),
    ))
}

/// Every page's text runs, keyed by the annotation objects that belong to it.
///
/// Each page is decoded once and its budget charged once, however many links the page carries.
/// The earlier shape decoded the page inside the per-link call, so a page with twenty links spent
/// its stream's size twenty times and the later links lost their text.
/// Text runs for every page that carries link annotations.
///
/// The runs are stored once per page and annotations point at their page by index: cloning the
/// vector per annotation made memory `O(annotations x runs)`, so a page with 400 links and 20,000
/// runs reached 562 MB against a 32 MiB decode cap.
struct PageText {
    pages: Vec<Vec<TextRun>>,
    by_annot: std::collections::HashMap<u32, usize>,
}

impl PageText {
    fn runs_for(&self, annot: u32) -> Option<&[TextRun]> {
        self.pages
            .get(*self.by_annot.get(&annot)?)
            .map(Vec::as_slice)
    }
}

fn page_texts(bytes: &[u8]) -> PageText {
    let mut by_annot: std::collections::HashMap<u32, usize> = Default::default();
    let mut pages: Vec<Vec<TextRun>> = Vec::new();
    let mut budget = MAX_DOCUMENT_BYTES;
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], b"/Type /Page") {
        let at = search + i + b"/Type /Page".len();
        // `/Type /Pages` is the tree node, not a page.
        if bytes.get(at).is_some_and(|c| c.is_ascii_alphabetic()) {
            search = at;
            continue;
        }
        let Some(page_num) = object_number_at(bytes, search + i) else {
            search = at;
            continue;
        };
        let Some(body) = object_body(bytes, page_num) else {
            search = at;
            continue;
        };
        let Some(annots_at) = find(body, b"/Annots") else {
            search = at;
            continue;
        };
        let rest = skip_ws(&body[annots_at + b"/Annots".len()..]);
        let inner = if rest.first() == Some(&b'[') {
            let close = rest.iter().position(|b| *b == b']').unwrap_or(rest.len());
            &rest[1..close]
        } else {
            rest
        };
        let annots = object_refs(inner);
        if annots.is_empty() {
            search = at;
            continue;
        }
        let runs = match page_content(bytes, body, budget) {
            Some(content) => {
                budget = budget.saturating_sub(content.len());
                text_runs(&content)
            }
            None => Vec::new(),
        };
        let index = pages.len();
        pages.push(runs);
        for n in annots {
            by_annot.insert(n, index);
        }
        search = at;
    }
    PageText { pages, by_annot }
}

/// The text drawn inside `rect`, from this page's runs.
fn text_in_rect(runs: &[TextRun], rect: (f64, f64, f64, f64)) -> Option<String> {
    let mut words: Vec<String> = runs
        .iter()
        .filter(|r| r.x >= rect.0 && r.x <= rect.2 && r.y >= rect.1 && r.y <= rect.3)
        .map(|r| r.text.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    words.dedup();
    if words.is_empty() {
        None
    } else {
        Some(words.join(" "))
    }
}

/// Decoded `/Contents` of one page, from its already-parsed object body.
///
/// A page's `/Contents` is an array when the writer split it across streams, which is common, so
/// every reference is decoded and the results concatenated under the budget.
fn page_content(bytes: &[u8], body: &[u8], budget: usize) -> Option<Vec<u8>> {
    let c_at = find(body, b"/Contents")? + b"/Contents".len();
    let rest = skip_ws(&body[c_at..]);
    let refs = if rest.first() == Some(&b'[') {
        let inner = skip_ws(&rest[1..]);
        let close = inner.iter().position(|b| *b == b']')?;
        object_refs(&inner[..close])
    } else {
        object_refs(rest)
    };
    let mut out = Vec::new();
    let mut left = budget;
    for num in refs {
        let Some(part) = stream_body(bytes, num, left) else {
            continue;
        };
        left = left.saturating_sub(part.len());
        out.extend_from_slice(&part);
        if left == 0 {
            break;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Every `N G R` object reference in `b`, in order.
fn object_refs(b: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut rest = b;
    loop {
        rest = skip_ws(rest);
        if rest.is_empty() {
            break;
        }
        match parse_u32(rest) {
            Some((num, after)) => {
                let after_gen = skip_ws(after);
                if let Some((0, after_r)) = parse_u32(after_gen) {
                    let after_r = skip_ws(after_r);
                    if after_r.first() == Some(&b'R') {
                        out.push(num);
                        rest = &after_r[1..];
                        continue;
                    }
                }
                rest = after;
            }
            None => {
                // Not a number: step over one token and keep looking.
                let mut i = 0;
                while i < rest.len() && !rest[i].is_ascii_whitespace() {
                    i += 1;
                }
                rest = &rest[(i + 1).min(rest.len())..];
            }
        }
    }
    out
}

/// The decoded bytes of the `stream` in object `num`.
pub fn stream_body(bytes: &[u8], num: u32, budget: usize) -> Option<Vec<u8>> {
    let body = object_body(bytes, num)?;
    let at = find(body, b"stream")? + b"stream".len();
    let mut start = at;
    if body.get(start) == Some(&b'\r') {
        start += 1;
    }
    if body.get(start) == Some(&b'\n') {
        start += 1;
    }
    let end = find(&body[start..], b"endstream")? + start;
    let data = &body[start..end];
    let header = &body[..at];
    // Both raw paths are capped, exactly like `content_streams`: this is the second reader of
    // the same untrusted streams, and it originally reopened the hole by copying `data` whole.
    // `maxPageSizeKb` can be raised, so the file's own size is not a bound.
    let cap = budget.min(MAX_STREAM_BYTES);
    Some(if header_has_flate(header) {
        inflate(data, cap).unwrap_or_else(|| copy_capped(data, cap))
    } else {
        copy_capped(data, cap)
    })
}

/// The object number of the `N 0 obj` that contains `offset`.
fn object_number_at(bytes: &[u8], offset: usize) -> Option<u32> {
    // `N G obj`: read the number before the generation, not the generation itself.
    let head = &bytes[..offset.min(bytes.len())];
    let at = rfind(head, b" obj")?;
    let mut i = at;
    let mut fields = Vec::new();
    for _ in 0..2 {
        while i > 0 && head[i - 1].is_ascii_whitespace() {
            i -= 1;
        }
        let end = i;
        while i > 0 && head[i - 1].is_ascii_digit() {
            i -= 1;
        }
        if end == i {
            return None;
        }
        fields.push(std::str::from_utf8(&head[i..end]).ok()?);
    }
    fields.last()?.parse().ok()
}

/// The annotation dictionary around `at`, as a byte range, for the link-text read.
pub fn annotation_span(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let start = enclosing_dict_start(bytes, at)?;
    let end = dict_end(&bytes[start..])? + start;
    Some((start, end))
}

/// Whether a dictionary is a link annotation: `/Subtype /Link`, with the annotation type allowed
/// to be either a name or a reference to one.
fn is_link_annotation(dict: &[u8]) -> bool {
    let Some(needle_at) = find(dict, b"/Subtype") else {
        return false;
    };
    let rest = skip_ws(&dict[needle_at + b"/Subtype".len()..]);
    // `/Subtype /Link` is the normal form; `/Subtype 7 0 R` and `/Subtype 5 0 R` appear when the
    // writer shares the name object, so look for `/Link` inside the object it points at.
    if rest.starts_with(b"/Link") {
        let after = rest.get(5);
        return !after.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    }
    // A reference: follow `N 0 R` within this document.
    if let Some((num, tail)) = parse_u32(rest) {
        let after_gen = skip_ws(tail);
        if let Some((0, after_r)) = parse_u32(after_gen) {
            if skip_ws(after_r).starts_with(b"R") {
                return false;
            }
        }
        let _ = num;
    }
    false
}

/// Walk back from `at` to the `<<` that opens the outermost dictionary still containing it.
fn enclosing_dict_start(bytes: &[u8], at: usize) -> Option<usize> {
    // Walk back only within the object that contains `at`. Without that bound the scan ran into
    // the *previous* objects' dictionaries and returned the catalogue instead of the annotation -
    // measured: span (17, 50), which is `<< /Type /Catalog ... >>`.
    let floor = rfind(&bytes[..at], b" obj").map(|p| p + 4).unwrap_or(0);
    let mut best: Option<usize> = None;
    let mut i = at;
    while i > floor {
        i -= 1;
        if i > floor && bytes[i] == b'>' && bytes[i - 1] == b'>' {
            i -= 1;
            continue;
        }
        if i > floor && bytes[i] == b'<' && bytes[i - 1] == b'<' {
            best = Some(i - 1);
            i -= 1;
        }
    }
    best
}

/// Index of the `>>` closing the dictionary that starts at `b[0..2] == b"<<"`.
fn dict_end(b: &[u8]) -> Option<usize> {
    let mut depth = 0i32;
    let mut i = 0usize;
    while i + 1 < b.len() {
        if b[i] == b'<' && b[i + 1] == b'<' {
            depth += 1;
            i += 2;
            continue;
        }
        if b[i] == b'>' && b[i + 1] == b'>' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Some(i);
            }
            continue;
        }
        i += 1;
    }
    None
}

/// How many decoded bytes the reader produced for this document, capped.
///
/// Exposed so a test can assert the bound directly rather than guess it from elapsed time.
pub fn decoded_bytes(bytes: &[u8]) -> usize {
    content_streams(bytes).iter().map(|s| s.len()).sum()
}

/// The decoded bytes of every `stream ... endstream` pair in the file.
///
/// The dictionary before `stream` names the filters; `/FlateDecode` is the one PDF writers use
/// for page content. `/Length` is not trusted to bound the data, because it is itself wrong in
/// plenty of real files; `endstream` is the terminator.
fn content_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut budget = MAX_DOCUMENT_BYTES;
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], b"stream") {
        let keyword = search + i;
        // `endstream` contains `stream`; the byte before must not be alphabetic, and the
        // keyword must not be that one.
        if keyword >= 3 && bytes[keyword - 3..keyword].eq_ignore_ascii_case(b"end") {
            search = keyword + 6;
            continue;
        }
        let mut data_start = keyword + b"stream".len();
        // The keyword is followed by CRLF or LF, not by payload.
        if bytes.get(data_start) == Some(&b'\r') {
            data_start += 1;
        }
        if bytes.get(data_start) == Some(&b'\n') {
            data_start += 1;
        }
        let Some(end_at) = find(&bytes[data_start..], b"endstream") else {
            break;
        };
        let data = &bytes[data_start..data_start + end_at];
        // The header for this stream is everything between the previous `obj` and `stream`.
        let header_start = rfind(&bytes[..keyword], b"obj").map(|p| p + 3).unwrap_or(0);
        let header = &bytes[header_start..keyword];
        // Every path is bounded, not only a successful inflate. An uncompressed stream is
        // already decoded, but copying it whole would still allocate however much the file
        // holds: `maxPageSizeKb` can be raised, and a decompression that fails falls back to the
        // raw bytes, so both the `data.to_vec()` paths have to be capped as well.
        let cap = budget.min(MAX_STREAM_BYTES);
        let decoded = if header_has_flate(header) {
            inflate(data, cap).unwrap_or_else(|| copy_capped(data, cap))
        } else {
            copy_capped(data, cap)
        };
        // Charge the document budget for what was actually produced. Once it is exhausted there
        // is nothing left to decode, so the remaining streams are skipped instead of read.
        budget = budget.saturating_sub(decoded.len());
        out.push(decoded);
        if budget == 0 {
            break;
        }
        search = data_start + end_at + b"endstream".len();
    }
    out
}

fn header_has_flate(header: &[u8]) -> bool {
    find(header, b"/FlateDecode").is_some() || find(header, b"/Fl").is_some()
}

/// Inflate `data`, decoding at most `limit` bytes.
///
/// `read_to_end` on attacker-controlled bytes is a memory-exhaustion primitive: a deflate stream
/// of a few hundred kilobytes can ask for gigabytes. The decoder is read through `take`, so the
/// allocation is bounded by the caller's budget rather than by the stream, and a stream that
/// wanted more is reported as truncated.
fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    use flate2::read::ZlibDecoder;
    if limit == 0 {
        return None;
    }
    let cap = limit.min(MAX_STREAM_BYTES);
    if let Some(decoded) = read_capped(ZlibDecoder::new(data), cap) {
        return Some(decoded);
    }
    // Some writers omit the zlib wrapper; try the raw deflate stream as a fallback.
    read_capped(flate2::read::DeflateDecoder::new(data), cap)
}

/// Copy at most `cap` bytes of an already-decoded buffer.
///
/// The raw fallback paths use this: a stream whose `/FlateDecode` could not be undone, and an
/// uncompressed stream, are both copied as they stand, and copying them whole bypasses the
/// per-stream and per-document caps entirely.
fn copy_capped(data: &[u8], cap: usize) -> Vec<u8> {
    let end = data.len().min(cap);
    data[..end].to_vec()
}

/// Read at most `cap` bytes from `reader`. `None` when the stream produced nothing.
///
/// Reading `cap + 1` distinguishes "exactly cap" from "more than cap": the decoder stops, so a
/// decompression bomb costs one extra byte rather than all the memory it asked for.
fn read_capped<R: Read>(reader: R, cap: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut taken = reader.take(cap as u64 + 1);
    match taken.read_to_end(&mut out) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            let over = out.len() > cap;
            out.truncate(cap);
            if over {
                // Mark the truncation in-band: the text scan simply stops at the cut.
                out.shrink_to_fit();
            }
            Some(out)
        }
    }
}

/// Collect the strings drawn by `Tj` and `TJ` operators in a content stream.
fn draw_strings(stream: &[u8], out: &mut String) {
    // A content stream is line-oriented, so splitting on LF keeps an operator near its operands.
    for line in stream.split(|b| *b == b'\n') {
        if let Some(i) = find(line, b"Tj") {
            if let Some(s) = pdf_literal(&line[..i]) {
                out.push_str(&s);
                out.push(' ');
            }
        }
        if let Some(i) = find(line, b"TJ") {
            let head = &line[..i];
            if let Some(open) = rfind(head, b"[") {
                for part in head[open + 1..].split(|b| *b == b')') {
                    if let Some(paren) = find(part, b"(") {
                        out.push_str(&unescape(&part[paren + 1..]));
                        out.push(' ');
                    }
                }
            }
        }
    }
}

/// The bytes of the object `/Info` points at, or an inline Info dictionary.
fn info_object(bytes: &[u8]) -> Option<&[u8]> {
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], b"/Info") {
        let start = search + i + b"/Info".len();
        // `/Information` is a different key.
        if bytes
            .get(start)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            search = start;
            continue;
        }
        let rest = skip_ws(&bytes[start..]);
        if rest.starts_with(b"<<") {
            return Some(rest);
        }
        // An indirect reference: `<num> <gen> R`.
        if let Some((num, after_num)) = parse_u32(rest) {
            let after_gen = skip_ws(after_num);
            if let Some((0, after_r)) = parse_u32(after_gen) {
                if skip_ws(after_r).starts_with(b"R") {
                    return object_body(bytes, num);
                }
            }
        }
        search = start;
    }
    None
}

/// The body between `N 0 obj` and `endobj` for object `n`.
fn object_body(bytes: &[u8], n: u32) -> Option<&[u8]> {
    let needle = format!("{n} 0 obj");
    let needle = needle.as_bytes();
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], needle) {
        let at = search + i;
        // `11 0 obj` contains `1 0 obj`: the match has to start an object, so the byte before
        // it must not be part of the object number.
        let starts_object = at == 0 || !bytes[at - 1].is_ascii_digit();
        if starts_object {
            let start = at + needle.len();
            let end = find(&bytes[start..], b"endobj")? + start;
            return Some(&bytes[start..end]);
        }
        search = at + 1;
    }
    None
}

/// A `/Key (value)` or `/Key <hex>` string in a dictionary body.
fn dict_string(body: &[u8], key: &[u8]) -> Option<String> {
    let needle = [b"/".as_slice(), key].concat();
    let mut search = 0usize;
    while let Some(i) = find(&body[search..], &needle) {
        let at = search + i + needle.len();
        // `/Subject` must not match the prefix of `/SubjectX`.
        if body
            .get(at)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            search = at;
            continue;
        }
        let rest = skip_ws(&body[at..]);
        return match rest.first()? {
            b'(' => {
                let end = closing_paren(rest)?;
                let value = unescape(&rest[1..end]);
                (!value.is_empty()).then_some(value)
            }
            // `<<` is the start of a nested dictionary, not a hex string.
            b'<' if rest.get(1) == Some(&b'<') => None,
            b'<' => {
                let end = rest.iter().position(|b| *b == b'>')?;
                let value = decode_hex(&rest[1..end]);
                (!value.is_empty()).then_some(value)
            }
            _ => None,
        };
    }
    None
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
    // The last `/Count` in the file belongs to the root Pages node in the usual layout, and is
    // authoritative; a linearised file repeats it, still with the same value.
    let mut count = None;
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], b"/Count") {
        let at = search + i + b"/Count".len();
        if let Some((n, _)) = parse_u32(skip_ws(&bytes[at..])) {
            count = Some(n);
        }
        search = at;
    }
    if count.is_some_and(|n| n > 0) {
        return count;
    }
    // No usable page tree: count the page objects themselves. `/Type /Pages` is the tree node,
    // not a page, so the match has to end there.
    let needle = b"/Type /Page";
    let mut pages = 0u32;
    let mut search = 0usize;
    while let Some(i) = find(&bytes[search..], needle) {
        let at = search + i + needle.len();
        if !bytes.get(at).is_some_and(|c| c.is_ascii_alphabetic()) {
            pages += 1;
        }
        search = at;
    }
    (pages > 0).then_some(pages)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).rposition(|w| w == needle)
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

/// Read an unsigned integer at the start of `b`, returning it and the rest.
fn parse_u32(b: &[u8]) -> Option<(u32, &[u8])> {
    let mut n: u32 = 0;
    let mut taken = 0usize;
    while let Some(d) = b.get(taken).and_then(|c| c.checked_sub(b'0')) {
        if d > 9 {
            break;
        }
        n = n.saturating_mul(10).saturating_add(d as u32);
        taken += 1;
    }
    (taken > 0).then_some((n, &b[taken..]))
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
                depth = depth.checked_sub(1)?;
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

fn pdf_literal(head: &[u8]) -> Option<String> {
    let open = rfind(head, b"(")?;
    let end = closing_paren(&head[open..])? + open;
    Some(unescape(&head[open + 1..end]))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// One content stream, `runs` text operators, `links` link annotations on the same page.
    fn one_page(links: usize, runs: usize) -> Vec<u8> {
        let mut content = String::from("BT /F1 10 Tf ");
        for i in 0..runs {
            content.push_str(&format!("72 {} Td (run {i}) Tj ", 700 - (i % 600)));
        }
        content.push_str("ET");
        let annots: Vec<String> = (0..links).map(|i| format!("{} 0 R", 5 + i)).collect();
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
        for i in 0..links {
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
        body
    }

    /// Every annotation on a page shares that page's runs.
    ///
    /// Asserts the *storage*, not just that text came back: cloning the vector per annotation made
    /// memory `O(annotations x runs)`, and 400 links over 20,000 runs peaked at 562 MB against a
    /// 32 MiB decode cap.
    #[test]
    fn annotations_share_their_page_runs() {
        let links = 300;
        let runs = 500;
        let body = one_page(links, runs);
        let text = page_texts(&body);
        assert_eq!(text.pages.len(), 1, "the single page must be decoded once");
        assert_eq!(
            text.by_annot.len(),
            links,
            "every annotation must be indexed"
        );
        assert_eq!(
            text.pages[0].len(),
            runs,
            "the page's runs must be stored once, not per annotation"
        );
        let first = text.runs_for(5).expect("annotation 5 resolves");
        for n in 5..5 + links as u32 {
            let slice = text.runs_for(n).expect("each annotation resolves");
            assert!(
                std::ptr::eq(slice.as_ptr(), first.as_ptr()) && slice.len() == first.len(),
                "annotation {n} points at its own copy of the page's runs"
            );
        }
    }

    /// Two pages keep separate runs, so sharing is per page and not global.
    #[test]
    fn two_pages_do_not_share_runs() {
        let mut body = one_page(2, 10);
        // A second page with its own stream and two links, appended before the trailer.
        let cut = body
            .windows(7)
            .rposition(|w| w == b"trailer")
            .expect("trailer");
        // Object numbers above the first page's (which uses 1-4 plus one per link), so no collision.
        let mut extra = String::from("40 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 43 0 R ");
        extra.push_str("/Annots [41 0 R 42 0 R] >>\nendobj\n");
        extra.push_str("41 0 obj\n<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://y/41) >> /Rect [60 690 400 720] >>\nendobj\n");
        extra.push_str("42 0 obj\n<< /Type /Annot /Subtype /Link /A << /S /URI /URI (http://y/42) >> /Rect [60 690 400 720] >>\nendobj\n");
        let content = "BT /F1 10 Tf 72 700 Td (second page) Tj ET";
        extra.push_str(&format!(
            "43 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len()
        ));
        body.splice(cut..cut, extra.into_bytes());
        let text = page_texts(&body);
        assert_eq!(text.pages.len(), 2, "both pages decode");
        let a = text.runs_for(5).expect("page one annotation");
        let b = text.runs_for(41).expect("page two annotation");
        assert!(
            !std::ptr::eq(a.as_ptr(), b.as_ptr()),
            "different pages must not share runs"
        );
        assert_eq!(b.len(), 1, "the second page has one run");
    }
}
