//! Spelling and grammar checking for crawled HTML pages.
//!
//! Mirrors Screaming Frog's `LanguageToolConfig`: checks each HTML page's titles,
//! meta descriptions and extracted content area in the language resolved by
//! `LanguageModeData` (`AUTO` from `<html lang>`, or `MANUAL` from the configured
//! language code), honouring `spellCheckEnabled`, `grammarCheckEnabled`,
//! `ignoreWords` and `disabledGrammarRules`.
//!
//! Requires a LanguageTool-compatible `/v2/check` HTTP server configured via
//! `SF_LANGUAGETOOL_URL` (or `cfg.language_tool_config.server_url`). Missing or
//! failing servers surface an explicit error rather than silently reporting pages
//! as clean. An English-only (`en-*`) non-parity heuristic is available only when
//! explicitly opted in via `SF_SPELLING_HEURISTIC=1` (and still never acts as a
//! silent fallback when a LanguageTool server is configured and fails).

use crate::config::{SpellingGrammarMode, SpiderConfig};
use crate::model::{LanguageError, LanguageErrorKind};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

/// Maximum number of language (spelling + grammar) errors recorded per source
/// segment (`Content`, `Meta Description`, `Title`).
///
/// Mirrors Screaming Frog's `MAX_LANGUAGE_ERRORS = 400` truncation in
/// `uk.co.screamingfrog.seospider.languagetool.id1274404172`, applied
/// independently inside each `id523839099` check invoked by `id704034140` in
/// `Content` -> `Meta Description` -> `Title` order (so a page can hold up to
/// `3 * MAX_LANGUAGE_ERRORS = 1200` errors across all three sources).
pub const MAX_LANGUAGE_ERRORS: usize = 400;

/// Outcome of checking one page's content area, meta description and title.
#[derive(Debug, Clone, Default)]
pub struct CheckOutcome {
    pub language: String,
    pub spelling_errors: u32,
    pub grammar_errors: u32,
    pub errors: Vec<LanguageError>,
}

/// Per-source accumulator mirroring `id1274404172` (`LanguageErrors`),
/// truncated at [`MAX_LANGUAGE_ERRORS`] before merging into [`CheckOutcome`].
#[derive(Default)]
struct SegmentErrors {
    spelling_errors: u32,
    grammar_errors: u32,
    errors: Vec<LanguageError>,
}

impl SegmentErrors {
    fn is_capped(&self) -> bool {
        self.errors.len() >= MAX_LANGUAGE_ERRORS
    }

    fn push_error(&mut self, error: LanguageError) -> bool {
        if self.is_capped() {
            return false;
        }
        match error.kind {
            LanguageErrorKind::Spelling => self.spelling_errors += 1,
            LanguageErrorKind::Grammar => self.grammar_errors += 1,
        }
        self.errors.push(error);
        true
    }
}

impl CheckOutcome {
    fn merge_segment(&mut self, segment: SegmentErrors) {
        self.spelling_errors += segment.spelling_errors;
        self.grammar_errors += segment.grammar_errors;
        self.errors.extend(segment.errors);
    }
}

/// Resolve the BCP-47 language tag a page should be checked in.
///
/// Follows `LanguageModeData.java`:
/// - `AUTO` uses the HTML page's `lang` attribute; a bare language without a country
///   inherits the configured fallback's country when the base language matches, or
///   falls back to the language's default country (`en` -> `en-US`, `fr` -> `fr-FR`).
/// - `MANUAL` checks every page in the configured fallback language code.
pub fn resolve_language(html_lang: Option<&str>, cfg: &SpiderConfig) -> String {
    let mode = match cfg.spelling_and_grammar_mode {
        SpellingGrammarMode::Disabled => cfg.language_tool_config.language_mode_data.language_mode,
        explicit => explicit,
    };

    let fallback_raw = if !cfg.spelling_and_grammar_language.trim().is_empty()
        && !cfg.spelling_and_grammar_language.eq_ignore_ascii_case("en")
    {
        cfg.spelling_and_grammar_language.as_str()
    } else if !cfg
        .language_tool_config
        .language_mode_data
        .language_code
        .trim()
        .is_empty()
    {
        cfg.language_tool_config
            .language_mode_data
            .language_code
            .as_str()
    } else {
        "en-US"
    };
    let fallback = canonicalize_lang(fallback_raw, None);

    if mode == SpellingGrammarMode::Manual {
        return fallback;
    }

    if let Some(raw) = html_lang.map(str::trim).filter(|s| {
        !s.is_empty() && !s.eq_ignore_ascii_case("unknown") && !s.eq_ignore_ascii_case("und")
    }) {
        canonicalize_lang(raw, Some(&fallback))
    } else {
        fallback
    }
}

fn canonicalize_lang(raw: &str, fallback: Option<&str>) -> String {
    let cleaned = raw.trim().replace('_', "-");
    let mut parts = cleaned.split('-').filter(|p| !p.is_empty());
    let base = parts.next().unwrap_or("en").to_ascii_lowercase();
    let region = parts.next().map(|r| r.to_ascii_uppercase());

    if let Some(country) = region {
        return format!("{base}-{country}");
    }

    if let Some(fb) = fallback {
        if let Some((fb_base, fb_region)) = fb.split_once('-') {
            if fb_base.eq_ignore_ascii_case(&base) {
                return format!("{base}-{}", fb_region.to_ascii_uppercase());
            }
        }
    }

    let default_country = match base.as_str() {
        "en" => Some("US"),
        "fr" => Some("FR"),
        "de" => Some("DE"),
        "es" => Some("ES"),
        "it" => Some("IT"),
        "pt" => Some("PT"),
        "nl" => Some("NL"),
        "pl" => Some("PL"),
        "ru" => Some("RU"),
        "tr" => Some("TR"),
        "sv" => Some("SE"),
        "da" => Some("DK"),
        "nb" | "no" => Some("NO"),
        "fi" => Some("FI"),
        "ja" => Some("JP"),
        "ko" => Some("KR"),
        "zh" => Some("CN"),
        _ => None,
    };

    match default_country {
        Some(cc) => format!("{base}-{cc}"),
        None => base,
    }
}

fn is_english(lang: &str) -> bool {
    lang.eq_ignore_ascii_case("en")
        || lang
            .split('-')
            .next()
            .is_some_and(|b| b.eq_ignore_ascii_case("en"))
}

fn is_french(lang: &str) -> bool {
    lang.eq_ignore_ascii_case("fr")
        || lang
            .split('-')
            .next()
            .is_some_and(|b| b.eq_ignore_ascii_case("fr"))
}

fn heuristic_opted_in() -> bool {
    std::env::var("SF_SPELLING_HEURISTIC")
        .ok()
        .is_some_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
}

fn configured_endpoint(cfg: &SpiderConfig) -> Option<String> {
    cfg.language_tool_config
        .server_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            std::env::var("SF_LANGUAGETOOL_URL")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
}

/// Pre-flight check that enabled spelling/grammar checking has a configured backend.
///
/// Returns `Ok(())` when spelling/grammar checking is disabled, when a LanguageTool
/// server URL is configured (`cfg.language_tool_config.server_url` or
/// `SF_LANGUAGETOOL_URL`), or when `SF_SPELLING_HEURISTIC=1` is explicitly opted in.
pub fn validate_configuration(cfg: &SpiderConfig) -> Result<(), String> {
    if !cfg.spelling_and_grammar_active() {
        return Ok(());
    }
    if configured_endpoint(cfg).is_some() || heuristic_opted_in() {
        return Ok(());
    }
    Err("spelling/grammar checking requires a LanguageTool server (set SF_LANGUAGETOOL_URL); set SF_SPELLING_HEURISTIC=1 to opt into the non-parity English-only heuristic".to_string())
}

/// Check a page's titles, meta descriptions and content text against the configured
/// LanguageTool server (`cfg.language_tool_config.server_url` or `SF_LANGUAGETOOL_URL`).
///
/// Fails closed if spelling/grammar checking is enabled without a LanguageTool server,
/// unless the user explicitly opts into the non-parity English-only heuristic via
/// `SF_SPELLING_HEURISTIC=1`. Never silently falls back to heuristics when a configured
/// LanguageTool server errors.
pub async fn check_page(
    titles: &[String],
    meta_descriptions: &[String],
    content: &str,
    html_lang: Option<&str>,
    cfg: &SpiderConfig,
) -> Result<CheckOutcome, String> {
    let endpoint = configured_endpoint(cfg);
    check_page_with_options(
        titles,
        meta_descriptions,
        content,
        html_lang,
        cfg,
        endpoint.as_deref(),
        heuristic_opted_in(),
    )
    .await
}

/// Check a page's titles, meta descriptions and content text against an explicit
/// LanguageTool HTTP base URL (e.g. `http://127.0.0.1:8081`), failing closed if
/// no endpoint is provided or if the server returns an error.
pub async fn check_page_with_endpoint(
    titles: &[String],
    meta_descriptions: &[String],
    content: &str,
    html_lang: Option<&str>,
    cfg: &SpiderConfig,
    endpoint: Option<&str>,
) -> Result<CheckOutcome, String> {
    check_page_with_options(
        titles,
        meta_descriptions,
        content,
        html_lang,
        cfg,
        endpoint,
        false,
    )
    .await
}

/// Check a page with explicit endpoint and heuristic opt-in controls.
///
/// - When `endpoint` is `Some(url)`, sends segments to `{url}/v2/check` and returns
///   any transport/HTTP/decode error directly (never falling back to heuristics).
/// - When `endpoint` is `None` and `allow_heuristic` is `false`, returns an error
///   explaining that a LanguageTool server is required.
/// - When `endpoint` is `None` and `allow_heuristic` is `true`, runs the non-parity
///   built-in English (`en-*`) heuristic and returns an error for non-English languages
///   instead of silently reporting them clean.
pub async fn check_page_with_options(
    titles: &[String],
    meta_descriptions: &[String],
    content: &str,
    html_lang: Option<&str>,
    cfg: &SpiderConfig,
    endpoint: Option<&str>,
    allow_heuristic: bool,
) -> Result<CheckOutcome, String> {
    let check_spelling = cfg.spell_check_active();
    let check_grammar = cfg.grammar_check_active();
    let language = resolve_language(html_lang, cfg);

    if !check_spelling && !check_grammar {
        return Ok(CheckOutcome {
            language,
            ..Default::default()
        });
    }

    let endpoint = endpoint.map(str::trim).filter(|s| !s.is_empty());

    if endpoint.is_none() {
        if !allow_heuristic {
            return Err(
                "spelling/grammar checking requires a LanguageTool server (set SF_LANGUAGETOOL_URL); set SF_SPELLING_HEURISTIC=1 to opt into the non-parity English-only heuristic"
                    .to_string(),
            );
        }
        if !is_english(&language) {
            return Err(format!(
                "opt-in spelling/grammar heuristic supports English (en-*) only, not '{language}'; set SF_LANGUAGETOOL_URL for LanguageTool support"
            ));
        }
    }

    // Evaluation & merge order mirrors `id704034140.id(...)`:
    // Content -> Meta Description -> Title.
    // Java passes only the primary Meta Description (`id38270306()` -> `getFirst()`)
    // and primary Title (`id1586475600()` -> `get(0)`).
    let mut segments: Vec<(&'static str, &str)> = Vec::new();
    let mut body_text = content.trim();
    for t in titles {
        let t = t.trim();
        if !t.is_empty() {
            if let Some(rest) = body_text.strip_prefix(t) {
                body_text = rest.trim_start();
            }
        }
    }
    if !body_text.is_empty() {
        segments.push(("Content", body_text));
    }
    if let Some(d) = meta_descriptions
        .first()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        segments.push(("Meta Description", d));
    }
    if let Some(t) = titles.first().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        segments.push(("Title", t));
    }

    if segments.is_empty() {
        return Ok(CheckOutcome {
            language,
            ..Default::default()
        });
    }

    if let Some(base_url) = endpoint {
        return check_via_languagetool(
            base_url,
            &segments,
            &language,
            check_spelling,
            check_grammar,
            cfg,
        )
        .await;
    }

    Ok(check_segments_offline(
        &segments,
        &language,
        check_spelling,
        check_grammar,
        cfg,
    ))
}

#[derive(Debug, Deserialize)]
struct LtResponse {
    #[serde(default)]
    matches: Vec<LtMatch>,
}

#[derive(Debug, Deserialize)]
struct LtMatch {
    #[serde(default)]
    message: String,
    #[serde(default)]
    offset: usize,
    #[serde(default)]
    length: usize,
    #[serde(default)]
    replacements: Vec<LtReplacement>,
    #[serde(default)]
    rule: LtRule,
}

#[derive(Debug, Deserialize, Default)]
struct LtReplacement {
    #[serde(default)]
    value: String,
}

#[derive(Debug, Deserialize, Default)]
struct LtRule {
    #[serde(default)]
    id: String,
    #[serde(default, rename = "issueType")]
    issue_type: String,
    #[serde(default)]
    category: LtCategory,
}

#[derive(Debug, Deserialize, Default)]
struct LtCategory {
    #[serde(default)]
    id: String,
}

static LT_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

async fn check_via_languagetool(
    base_url: &str,
    segments: &[(&'static str, &str)],
    language: &str,
    check_spelling: bool,
    check_grammar: bool,
    cfg: &SpiderConfig,
) -> Result<CheckOutcome, String> {
    let url = format!("{}/v2/check", base_url.trim_end_matches('/'));
    let disabled_rules = cfg.language_tool_config.disabled_rules_for(language);
    let disabled_param = disabled_rules.join(",");

    let mut outcome = CheckOutcome {
        language: language.to_string(),
        ..Default::default()
    };

    let mut current_source: Option<&'static str> = None;
    let mut segment_errors = SegmentErrors::default();

    for &(source, text) in segments {
        if current_source != Some(source) {
            if current_source.is_some() {
                outcome.merge_segment(std::mem::take(&mut segment_errors));
            }
            current_source = Some(source);
        }
        if segment_errors.is_capped() {
            continue;
        }
        let mut form: Vec<(&str, &str)> = vec![("text", text), ("language", language)];
        if !disabled_param.is_empty() {
            form.push(("disabledRules", &disabled_param));
        }

        let resp = LT_CLIENT
            .post(&url)
            .form(&form)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("LanguageTool HTTP {}", resp.status()));
        }
        let body: LtResponse = resp.json().await.map_err(|e| e.to_string())?;

        for m in body.matches {
            if segment_errors.is_capped() {
                break;
            }
            let matched = slice_by_utf16(text, m.offset, m.length);
            let is_spelling = m.rule.issue_type.eq_ignore_ascii_case("misspelling")
                || m.rule.category.id.eq_ignore_ascii_case("TYPOS")
                || m.rule.id.starts_with("MORFOLOGIK_RULE")
                || m.rule.id.starts_with("HUNSPELL");

            if is_spelling {
                if !check_spelling {
                    continue;
                }
                if cfg
                    .language_tool_config
                    .ignore_words
                    .ignores(language, &matched)
                {
                    continue;
                }
                segment_errors.push_error(LanguageError {
                    kind: LanguageErrorKind::Spelling,
                    rule_id: if m.rule.id.is_empty() {
                        "MORFOLOGIK_RULE".into()
                    } else {
                        m.rule.id
                    },
                    text: matched,
                    message: m.message,
                    suggestion: m
                        .replacements
                        .into_iter()
                        .map(|r| r.value)
                        .find(|s| !s.is_empty()),
                    source: source.to_string(),
                });
            } else {
                if !check_grammar {
                    continue;
                }
                if !m.rule.id.is_empty()
                    && cfg
                        .language_tool_config
                        .is_rule_disabled(language, &m.rule.id)
                {
                    continue;
                }
                segment_errors.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: if m.rule.id.is_empty() {
                        "GRAMMAR_RULE".into()
                    } else {
                        m.rule.id
                    },
                    text: matched,
                    message: m.message,
                    suggestion: m
                        .replacements
                        .into_iter()
                        .map(|r| r.value)
                        .find(|s| !s.is_empty()),
                    source: source.to_string(),
                });
            }
        }
    }
    if current_source.is_some() {
        outcome.merge_segment(segment_errors);
    }

    Ok(outcome)
}

/// Slices `text` using Java UTF-16 code-unit `offset` and `length`, matching
/// LanguageTool's `/v2/check` JSON (`RuleMatch.getFromPos()` / `getToPos()`).
///
/// Any astral Unicode character (U+10000..=U+10FFFF, e.g. emoji) occupies 2
/// UTF-16 code units in Java strings. If a malformed offset or end index lands
/// strictly inside a surrogate pair, the boundary is clamped cleanly to valid
/// UTF-8 scalar boundaries without panicking.
fn slice_by_utf16(text: &str, offset: usize, length: usize) -> String {
    if length == 0 {
        return String::new();
    }
    let end_u16 = offset.saturating_add(length);
    let mut u16_pos = 0usize;
    let mut start_byte: Option<usize> = None;
    let mut end_byte: Option<usize> = None;

    for (byte_idx, ch) in text.char_indices() {
        let ch_u16 = ch.len_utf16();
        let next_u16 = u16_pos + ch_u16;

        if start_byte.is_none() && next_u16 > offset {
            start_byte = Some(if u16_pos < offset {
                byte_idx + ch.len_utf8()
            } else {
                byte_idx
            });
        }

        if next_u16 >= end_u16 {
            end_byte = Some(if end_u16 < next_u16 {
                byte_idx
            } else {
                byte_idx + ch.len_utf8()
            });
            break;
        }

        u16_pos = next_u16;
    }

    let Some(start) = start_byte else {
        return String::new();
    };
    let end = end_byte.unwrap_or(text.len());
    if start >= end {
        return String::new();
    }
    text[start..end].to_string()
}

// ============================================================================
// Built-in offline spelling & grammar engine
// ============================================================================

#[derive(Debug, Clone)]
struct WordToken<'a> {
    raw: &'a str,
    lower: String,
    start: usize,
    end: usize,
}

fn check_segments_offline(
    segments: &[(&'static str, &str)],
    language: &str,
    check_spelling: bool,
    check_grammar: bool,
    cfg: &SpiderConfig,
) -> CheckOutcome {
    let mut outcome = CheckOutcome {
        language: language.to_string(),
        ..Default::default()
    };

    let mut current_source: Option<&'static str> = None;
    let mut segment_errors = SegmentErrors::default();

    for &(source, text) in segments {
        if current_source != Some(source) {
            if current_source.is_some() {
                outcome.merge_segment(std::mem::take(&mut segment_errors));
            }
            current_source = Some(source);
        }
        if segment_errors.is_capped() {
            continue;
        }
        let tokens = tokenize_words(text);
        if check_spelling {
            check_spelling_tokens(&tokens, language, source, cfg, &mut segment_errors);
        }
        if check_grammar && !segment_errors.is_capped() {
            check_grammar_segment(text, &tokens, language, source, cfg, &mut segment_errors);
        }
    }
    if current_source.is_some() {
        outcome.merge_segment(segment_errors);
    }

    outcome
}

fn tokenize_words(text: &str) -> Vec<WordToken<'_>> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && text[i..].chars().next().is_some_and(char::is_whitespace) {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
        let start = i;
        while i < bytes.len() && text[i..].chars().next().is_some_and(|c| !c.is_whitespace()) {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
        let chunk = &text[start..i];
        if chunk.is_empty() || is_skippable_chunk(chunk) {
            continue;
        }
        // Trim leading/trailing punctuation while keeping internal apostrophes/hyphens.
        let mut lead = 0usize;
        for (idx, c) in chunk.char_indices() {
            if c.is_alphanumeric() {
                lead = idx;
                break;
            }
            lead = idx + c.len_utf8();
        }
        let mut trail = chunk.len();
        for (idx, c) in chunk.char_indices().rev() {
            if c.is_alphanumeric() {
                trail = idx + c.len_utf8();
                break;
            }
            trail = idx;
        }
        if lead >= trail {
            continue;
        }
        let trimmed = &chunk[lead..trail];
        let token_start = start + lead;

        // Split hyphenated compounds only if they contain no slashes/emails/digits;
        // check simple apostrophe words as one token (normalising curly apostrophe).
        if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('_') {
            continue;
        }
        // Handle punctuation embedded inside a whitespace-delimited chunk like "word.Next"
        // by splitting on sentence/clause separators other than apostrophe/hyphen.
        let mut sub_start = 0usize;
        for (idx, c) in trimmed.char_indices() {
            let keep = c.is_alphabetic() || c == '\'' || c == '\u{2019}' || c == '-';
            if !keep {
                if sub_start < idx {
                    push_token(&trimmed[sub_start..idx], token_start + sub_start, &mut out);
                }
                sub_start = idx + c.len_utf8();
            }
        }
        if sub_start < trimmed.len() {
            push_token(&trimmed[sub_start..], token_start + sub_start, &mut out);
        }
    }
    out
}

fn push_token<'a>(raw: &'a str, start: usize, out: &mut Vec<WordToken<'a>>) {
    let trimmed = raw.trim_matches(|c| c == '\'' || c == '\u{2019}' || c == '-');
    if trimmed.is_empty() {
        return;
    }
    let offset = trimmed.as_ptr() as usize - raw.as_ptr() as usize;
    let s = start + offset;
    let e = s + trimmed.len();
    let lower = trimmed.to_lowercase().replace('\u{2019}', "'");
    out.push(WordToken {
        raw: trimmed,
        lower,
        start: s,
        end: e,
    });
}

fn is_skippable_chunk(chunk: &str) -> bool {
    let lower = chunk.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("mailto:")
        || lower.starts_with("www.")
        || chunk.contains('@')
        || chunk.contains("://")
    {
        return true;
    }
    // Skip chunks containing digits (versions, dimensions, HTML tags like h1, HTTP codes).
    if chunk.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    // Domain-like tokens such as "example.com" or "docs.rs".
    if let Some((left, right)) = chunk.split_once('.') {
        let right_clean = right.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
        if !left.is_empty()
            && matches!(
                right_clean.to_ascii_lowercase().as_str(),
                "com" | "org" | "net" | "io" | "co" | "uk" | "gov" | "edu" | "dev" | "app" | "rs"
            )
        {
            return true;
        }
    }
    false
}

fn is_acronym_or_identifier(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    if chars.len() <= 1 {
        return false;
    }
    // ALL-CAPS acronym (e.g. SEO, HTML, JSON, HTTP).
    if chars.iter().all(|c| !c.is_alphabetic() || c.is_uppercase()) {
        return true;
    }
    // camelCase or PascalCase identifier (uppercase letter after index 0, e.g. JavaScript, ScreamingFrog).
    if chars.iter().skip(1).any(|c| c.is_uppercase()) {
        return true;
    }
    false
}

fn check_spelling_tokens(
    tokens: &[WordToken<'_>],
    language: &str,
    source: &str,
    cfg: &SpiderConfig,
    outcome: &mut SegmentErrors,
) {
    let english = is_english(language);
    let is_us = language.eq_ignore_ascii_case("en-US");
    let is_gb = language.eq_ignore_ascii_case("en-GB");
    let spell_rule_id = if is_gb {
        "MORFOLOGIK_RULE_EN_GB"
    } else if english {
        "MORFOLOGIK_RULE_EN_US"
    } else {
        "MORFOLOGIK_RULE"
    };

    for tok in tokens {
        if outcome.is_capped() {
            break;
        }
        if is_acronym_or_identifier(tok.raw) {
            continue;
        }
        if cfg
            .language_tool_config
            .ignore_words
            .ignores(language, tok.raw)
        {
            continue;
        }

        // Check hyphenated parts individually when whole token isn't matched.
        let word = tok.lower.as_str();

        if english {
            // 1. Curated high-precision English misspelling dictionary.
            if let Some(suggestion) = lookup_misspelling(word) {
                outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Spelling,
                    rule_id: spell_rule_id.into(),
                    text: tok.raw.to_string(),
                    message: format!("Possible spelling mistake found: '{}'", tok.raw),
                    suggestion: Some(suggestion),
                    source: source.to_string(),
                });
                continue;
            }

            // 2. Dialect spelling (en-US vs en-GB).
            if is_us {
                if let Some(&suggestion) = UK_ONLY_SPELLING.get(word) {
                    outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Spelling,
                        rule_id: "MORFOLOGIK_RULE_EN_US".into(),
                        text: tok.raw.to_string(),
                        message: format!(
                            "'{}' is British English spelling; use '{}' for en-US",
                            tok.raw, suggestion
                        ),
                        suggestion: Some(suggestion.to_string()),
                        source: source.to_string(),
                    });
                    continue;
                }
            } else if is_gb {
                if let Some(&suggestion) = US_ONLY_SPELLING.get(word) {
                    outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Spelling,
                        rule_id: "MORFOLOGIK_RULE_EN_GB".into(),
                        text: tok.raw.to_string(),
                        message: format!(
                            "'{}' is American English spelling; use '{}' for en-GB",
                            tok.raw, suggestion
                        ),
                        suggestion: Some(suggestion.to_string()),
                        source: source.to_string(),
                    });
                    continue;
                }
                if let Some(&suggestion) = OXFORD_IZE_TO_ISE.get(word) {
                    if !cfg
                        .language_tool_config
                        .is_rule_disabled(language, "OXFORD_SPELLING_Z_NOT_S")
                    {
                        outcome.push_error(LanguageError {
                            kind: LanguageErrorKind::Spelling,
                            rule_id: "OXFORD_SPELLING_Z_NOT_S".into(),
                            text: tok.raw.to_string(),
                            message: format!(
                                "Use British '-ise' spelling '{}' instead of '{}'",
                                suggestion, tok.raw
                            ),
                            suggestion: Some(suggestion.to_string()),
                            source: source.to_string(),
                        });
                        continue;
                    }
                }
            }
        }

        // 3. Language-agnostic orthographic anomalies: 3+ identical consecutive letters.
        if has_triple_letter_typo(word) {
            outcome.push_error(LanguageError {
                kind: LanguageErrorKind::Spelling,
                rule_id: spell_rule_id.into(),
                text: tok.raw.to_string(),
                message: format!("Possible spelling mistake found: '{}'", tok.raw),
                suggestion: Some(collapse_triple_letters(word)),
                source: source.to_string(),
            });
            continue;
        }

        // 4. English consonant-only gibberish (>= 5 lowercase ASCII letters, no vowel a/e/i/o/u/y).
        if english && is_consonant_gibberish(tok.raw, word) {
            outcome.push_error(LanguageError {
                kind: LanguageErrorKind::Spelling,
                rule_id: spell_rule_id.into(),
                text: tok.raw.to_string(),
                message: format!("Possible spelling mistake found: '{}'", tok.raw),
                suggestion: None,
                source: source.to_string(),
            });
        }
    }
}

fn lookup_misspelling(word: &str) -> Option<String> {
    if let Some(&fix) = COMMON_MISSPELLINGS.get(word) {
        return Some(fix.to_string());
    }
    // Handle regular plural '-s' of a misspelled singular stem (e.g. "articals" -> "articles").
    if let Some(stem) = word.strip_suffix('s') {
        if stem.len() >= 4 {
            if let Some(&fix) = COMMON_MISSPELLINGS.get(stem) {
                if !fix.ends_with('s') {
                    return Some(format!("{fix}s"));
                }
            }
        }
    }
    None
}

fn has_triple_letter_typo(word: &str) -> bool {
    if word.len() < 3 {
        return false;
    }
    if matches!(
        word,
        "www"
            | "iii"
            | "viii"
            | "xiii"
            | "xviii"
            | "xxiii"
            | "goddessship"
            | "headmistressship"
            | "crosssection"
    ) {
        return false;
    }
    let mut prev = '\0';
    let mut run = 0u32;
    for c in word.chars() {
        if c.is_alphabetic() && c == prev {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else {
            prev = c;
            run = 1;
        }
    }
    false
}

fn collapse_triple_letters(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut prev = '\0';
    let mut run = 0u32;
    for c in word.chars() {
        if c == prev {
            run += 1;
            if run <= 2 {
                out.push(c);
            }
        } else {
            prev = c;
            run = 1;
            out.push(c);
        }
    }
    out
}

fn is_consonant_gibberish(raw: &str, lower: &str) -> bool {
    // Only flag all-lowercase ASCII words of length >= 5 with no vowels (including 'y').
    if raw.len() < 5
        || !raw.chars().all(|c| c.is_ascii_lowercase())
        || lower
            .bytes()
            .any(|b| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y'))
    {
        return false;
    }
    !matches!(
        lower,
        "https" | "xhtml" | "glyphs" | "psychs" | "nymphs" | "crypts" | "rhythms" | "twelfth"
    )
}

fn check_grammar_segment(
    text: &str,
    tokens: &[WordToken<'_>],
    language: &str,
    source: &str,
    cfg: &SpiderConfig,
    outcome: &mut SegmentErrors,
) {
    let english = is_english(language);
    let french = is_french(language);

    // 1. Repeated consecutive words: ENGLISH_WORD_REPEAT_RULE / WORD_REPEAT_RULE
    let repeat_rule = if english {
        "ENGLISH_WORD_REPEAT_RULE"
    } else {
        "WORD_REPEAT_RULE"
    };
    if !cfg
        .language_tool_config
        .is_rule_disabled(language, repeat_rule)
    {
        for pair in tokens.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if a.lower == b.lower
                && !a.lower.is_empty()
                && a.lower.chars().all(|c| c.is_alphabetic())
            {
                let between = &text[a.end..b.start];
                // Only flag if separated solely by whitespace (not punctuation like "yes, yes").
                if !between.is_empty() && between.chars().all(char::is_whitespace) {
                    if is_allowed_repeat(&a.lower) {
                        continue;
                    }
                    if !outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Grammar,
                        rule_id: repeat_rule.into(),
                        text: format!("{} {}", a.raw, b.raw),
                        message: format!("Possible typo: you repeated the word '{}'", a.raw),
                        suggestion: Some(a.raw.to_string()),
                        source: source.to_string(),
                    }) {
                        return;
                    }
                }
            }
        }
    }

    // 2. Indefinite article mismatch: EN_A_VS_AN (English only)
    if english
        && !cfg
            .language_tool_config
            .is_rule_disabled(language, "EN_A_VS_AN")
    {
        for pair in tokens.windows(2) {
            let (art, next) = (&pair[0], &pair[1]);
            if art.lower != "a" && art.lower != "an" {
                continue;
            }
            let between = &text[art.end..next.start];
            if between.is_empty() || !between.chars().all(char::is_whitespace) {
                continue;
            }
            if next.raw.len() < 2 {
                continue;
            }
            let wants_an = starts_with_vowel_sound(next.raw, &next.lower, language);
            if art.lower == "a" && wants_an {
                let fix = if art.raw == "A" { "An" } else { "an" };
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "EN_A_VS_AN".into(),
                    text: format!("{} {}", art.raw, next.raw),
                    message: format!(
                        "Use '{}' instead of '{}' before '{}'",
                        fix, art.raw, next.raw
                    ),
                    suggestion: Some(format!("{fix} {}", next.raw)),
                    source: source.to_string(),
                }) {
                    return;
                }
            } else if art.lower == "an" && !wants_an {
                let fix = if art.raw == "An" { "A" } else { "a" };
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "EN_A_VS_AN".into(),
                    text: format!("{} {}", art.raw, next.raw),
                    message: format!(
                        "Use '{}' instead of '{}' before '{}'",
                        fix, art.raw, next.raw
                    ),
                    suggestion: Some(format!("{fix} {}", next.raw)),
                    source: source.to_string(),
                }) {
                    return;
                }
            }
        }
    }

    // 3. Missing apostrophe in unambiguous English contractions: EN_CONTRACTION_SPELLING
    if english
        && !cfg
            .language_tool_config
            .is_rule_disabled(language, "EN_CONTRACTION_SPELLING")
    {
        for tok in tokens {
            if is_acronym_or_identifier(tok.raw) {
                continue;
            }
            if let Some(&fix) = MISSING_APOSTROPHE_CONTRACTIONS.get(tok.lower.as_str()) {
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "EN_CONTRACTION_SPELLING".into(),
                    text: tok.raw.to_string(),
                    message: format!("Missing apostrophe in contraction '{}'", tok.raw),
                    suggestion: Some(fix.to_string()),
                    source: source.to_string(),
                }) {
                    return;
                }
            }
        }
    }

    // 4. High-confidence English grammar/usage confusions: CONFUSION_RULE
    if english
        && !cfg
            .language_tool_config
            .is_rule_disabled(language, "CONFUSION_RULE")
    {
        // Single-token compounds
        for tok in tokens {
            if is_acronym_or_identifier(tok.raw) {
                continue;
            }
            if let Some(&fix) = SINGLE_WORD_CONFUSIONS.get(tok.lower.as_str()) {
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "CONFUSION_RULE".into(),
                    text: tok.raw.to_string(),
                    message: format!("Did you mean '{}' instead of '{}'?", fix, tok.raw),
                    suggestion: Some(fix.to_string()),
                    source: source.to_string(),
                }) {
                    return;
                }
            }
        }
        // Two-word phrases
        for pair in tokens.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let between = &text[a.end..b.start];
            if between.is_empty() || !between.chars().all(char::is_whitespace) {
                continue;
            }
            let fix = match (a.lower.as_str(), b.lower.as_str()) {
                ("should", "of") => Some("should have"),
                ("would", "of") => Some("would have"),
                ("could", "of") => Some("could have"),
                ("must", "of") => Some("must have"),
                ("more", "better") => Some("better"),
                ("most", "best") => Some("best"),
                ("your", "welcome") => Some("you're welcome"),
                ("he", "don't") => Some("he doesn't"),
                ("she", "don't") => Some("she doesn't"),
                ("it", "don't") => Some("it doesn't"),
                ("we", "was") => Some("we were"),
                ("they", "was") => Some("they were"),
                ("you", "was") => Some("you were"),
                ("an", "other") => Some("another"),
                _ => None,
            };
            if let Some(suggestion) = fix {
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "CONFUSION_RULE".into(),
                    text: format!("{} {}", a.raw, b.raw),
                    message: format!("Did you mean '{}'?", suggestion),
                    suggestion: Some(suggestion.to_string()),
                    source: source.to_string(),
                }) {
                    return;
                }
            }
        }
        // Three-word phrases
        for tri in tokens.windows(3) {
            let (a, b, c) = (&tri[0], &tri[1], &tri[2]);
            if !text[a.end..b.start].chars().all(char::is_whitespace)
                || !text[b.end..c.start].chars().all(char::is_whitespace)
            {
                continue;
            }
            let fix = match (a.lower.as_str(), b.lower.as_str(), c.lower.as_str()) {
                ("in", "regards", "to") => Some("with regard to"),
                ("there", "is", "many") => Some("there are many"),
                ("there", "is", "several") => Some("there are several"),
                _ => None,
            };
            if let Some(suggestion) = fix {
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "CONFUSION_RULE".into(),
                    text: format!("{} {} {}", a.raw, b.raw, c.raw),
                    message: format!("Did you mean '{}'?", suggestion),
                    suggestion: Some(suggestion.to_string()),
                    source: source.to_string(),
                }) {
                    return;
                }
            }
        }
    }

    // 5. Space before punctuation: COMMA_PARENTHESIS_WHITESPACE
    if !cfg
        .language_tool_config
        .is_rule_disabled(language, "COMMA_PARENTHESIS_WHITESPACE")
    {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        for idx in 1..chars.len() {
            let c = chars[idx].1;
            let flagged_punct = if french {
                c == ','
            } else {
                matches!(c, ',' | ';' | '?' | '!')
            };
            if flagged_punct && chars[idx - 1].1 == ' ' && idx >= 2 {
                let before_space = chars[idx - 2].1;
                if before_space.is_alphanumeric()
                    && !outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Grammar,
                        rule_id: "COMMA_PARENTHESIS_WHITESPACE".into(),
                        text: format!(" {c}"),
                        message: format!("Put no space before '{c}'"),
                        suggestion: Some(c.to_string()),
                        source: source.to_string(),
                    })
                {
                    return;
                }
            }
        }
    }

    // 6. Double punctuation (,, or .. excluding ...): DOUBLE_PUNCTUATION
    if !cfg
        .language_tool_config
        .is_rule_disabled(language, "DOUBLE_PUNCTUATION")
    {
        let bytes = text.as_bytes();
        let mut i = 0;
        while i + 1 < bytes.len() {
            if bytes[i] == b',' && bytes[i + 1] == b',' {
                if !outcome.push_error(LanguageError {
                    kind: LanguageErrorKind::Grammar,
                    rule_id: "DOUBLE_PUNCTUATION".into(),
                    text: ",,".into(),
                    message: "Two consecutive commas".into(),
                    suggestion: Some(",".into()),
                    source: source.to_string(),
                }) {
                    return;
                }
                while i < bytes.len() && bytes[i] == b',' {
                    i += 1;
                }
                continue;
            }
            if bytes[i] == b'.' && bytes[i + 1] == b'.' {
                let start = i;
                while i < bytes.len() && bytes[i] == b'.' {
                    i += 1;
                }
                // Strictly two dots (three or more is an ellipsis "...").
                if i - start == 2
                    && !outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Grammar,
                        rule_id: "DOUBLE_PUNCTUATION".into(),
                        text: "..".into(),
                        message: "Two consecutive dots".into(),
                        suggestion: Some(".".into()),
                        source: source.to_string(),
                    })
                {
                    return;
                }
                continue;
            }
            i += 1;
        }
    }

    // 7. Lowercase sentence start after sentence-ending punctuation: UPPERCASE_SENTENCE_START
    if !cfg
        .language_tool_config
        .is_rule_disabled(language, "UPPERCASE_SENTENCE_START")
    {
        for pair in tokens.windows(2) {
            let (prev, next) = (&pair[0], &pair[1]);
            let between = &text[prev.end..next.start];
            let trimmed_between = between.trim();
            if !matches!(trimmed_between, "." | "!" | "?") {
                continue;
            }
            // Must have whitespace after the punctuation mark.
            if !between.ends_with(char::is_whitespace) {
                continue;
            }
            if trimmed_between == "." && is_abbreviation(&prev.lower) {
                continue;
            }
            let mut next_chars = next.raw.chars();
            if let Some(first) = next_chars.next() {
                if first.is_lowercase() && !is_acronym_or_identifier(next.raw) {
                    let cap: String = first.to_uppercase().chain(next_chars).collect();
                    if !outcome.push_error(LanguageError {
                        kind: LanguageErrorKind::Grammar,
                        rule_id: "UPPERCASE_SENTENCE_START".into(),
                        text: next.raw.to_string(),
                        message: "This sentence does not start with an uppercase letter.".into(),
                        suggestion: Some(cap),
                        source: source.to_string(),
                    }) {
                        return;
                    }
                }
            }
        }
    }
}

fn is_allowed_repeat(lower: &str) -> bool {
    matches!(
        lower,
        "had"
            | "that"
            | "can"
            | "bye"
            | "ha"
            | "ho"
            | "no"
            | "so"
            | "very"
            | "blah"
            | "boo"
            | "ta"
            | "yo"
    )
}

fn is_abbreviation(lower: &str) -> bool {
    matches!(
        lower,
        "e.g"
            | "eg"
            | "i.e"
            | "ie"
            | "etc"
            | "vs"
            | "dr"
            | "mr"
            | "mrs"
            | "ms"
            | "st"
            | "inc"
            | "ltd"
            | "co"
            | "corp"
            | "jr"
            | "sr"
            | "no"
            | "fig"
            | "vol"
            | "pp"
            | "approx"
            | "dept"
            | "est"
            | "prof"
            | "rev"
            | "gen"
            | "gov"
            | "jan"
            | "feb"
            | "mar"
            | "apr"
            | "jun"
            | "jul"
            | "aug"
            | "sep"
            | "sept"
            | "oct"
            | "nov"
            | "dec"
    ) || lower.len() == 1
}

fn starts_with_vowel_sound(raw: &str, lower: &str, language: &str) -> bool {
    // Acronyms pronounced starting with a vowel sound (e.g. "an HTML page", "an SEO audit").
    if raw.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()) && raw.len() >= 2 {
        if matches!(
            lower,
            "url" | "uri" | "utf" | "ux" | "ui" | "uuid" | "uk" | "usa" | "un" | "unesco"
        ) {
            return false;
        }
        return matches!(
            lower.as_bytes().first(),
            Some(b'a' | b'e' | b'f' | b'h' | b'i' | b'l' | b'm' | b'n' | b'o' | b'r' | b's' | b'x')
        );
    }

    // Silent-h words ("an hour", "an honest").
    if matches!(
        lower,
        "hour"
            | "hours"
            | "hourly"
            | "honest"
            | "honestly"
            | "honesty"
            | "honor"
            | "honour"
            | "honorable"
            | "honourable"
            | "honorary"
            | "honourary"
            | "heir"
            | "heirs"
            | "heiress"
            | "heirloom"
            | "homage"
    ) || (language.eq_ignore_ascii_case("en-US") && matches!(lower, "herb" | "herbs" | "herbal"))
    {
        return true;
    }

    // Vowel-initial words pronounced with a consonant sound ("a university", "a user", "a European", "a one-time").
    if lower.starts_with("uni")
        && !lower.starts_with("unim")
        && !lower.starts_with("unin")
        && !lower.starts_with("unid")
        || lower.starts_with("eu")
        || matches!(
            lower,
            "use"
                | "used"
                | "user"
                | "users"
                | "useful"
                | "useless"
                | "usable"
                | "usage"
                | "usual"
                | "usually"
                | "utility"
                | "utilities"
                | "utilize"
                | "utilise"
                | "utensil"
                | "utensils"
                | "uranium"
                | "urology"
                | "utopia"
                | "utopian"
                | "ukulele"
                | "one"
                | "once"
                | "onetime"
                | "ouija"
                | "url"
                | "urls"
                | "uri"
                | "uris"
        )
    {
        return false;
    }

    matches!(
        lower.as_bytes().first(),
        Some(b'a' | b'e' | b'i' | b'o' | b'u')
    )
}

static COMMON_MISSPELLINGS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("abotu", "about"),
        ("absense", "absence"),
        ("accomodate", "accommodate"),
        ("accomodation", "accommodation"),
        ("acheive", "achieve"),
        ("acheivement", "achievement"),
        ("acknowlege", "acknowledge"),
        ("acress", "across"),
        ("adress", "address"),
        ("adn", "and"),
        ("advertisment", "advertisement"),
        ("agressive", "aggressive"),
        ("ahve", "have"),
        ("algoritm", "algorithm"),
        ("allready", "already"),
        ("amature", "amateur"),
        ("analisys", "analysis"),
        ("anual", "annual"),
        ("aparent", "apparent"),
        ("apparantly", "apparently"),
        ("appearence", "appearance"),
        ("applicaton", "application"),
        ("aproximate", "approximate"),
        ("arguement", "argument"),
        ("artical", "article"),
        ("artcle", "article"),
        ("assitant", "assistant"),
        ("atempt", "attempt"),
        ("availabe", "available"),
        ("availible", "available"),
        ("awfull", "awful"),
        ("basicly", "basically"),
        ("beautifull", "beautiful"),
        ("becuase", "because"),
        ("becasue", "because"),
        ("begining", "beginning"),
        ("beleive", "believe"),
        ("belive", "believe"),
        ("benifit", "benefit"),
        ("betwen", "between"),
        ("bizzare", "bizarre"),
        ("brower", "browser"),
        ("buisness", "business"),
        ("busines", "business"),
        ("calender", "calendar"),
        ("camapign", "campaign"),
        ("campain", "campaign"),
        ("catagory", "category"),
        ("cemetary", "cemetery"),
        ("certian", "certain"),
        ("changable", "changeable"),
        ("charachter", "character"),
        ("cheif", "chief"),
        ("chosing", "choosing"),
        ("collegue", "colleague"),
        ("colume", "column"),
        ("comming", "coming"),
        ("commitee", "committee"),
        ("compair", "compare"),
        ("compatability", "compatibility"),
        ("completly", "completely"),
        ("compnay", "company"),
        ("concious", "conscious"),
        ("configuraton", "configuration"),
        ("congratulatons", "congratulations"),
        ("consistant", "consistent"),
        ("contnet", "content"),
        ("continous", "continuous"),
        ("coudl", "could"),
        ("criterias", "criteria"),
        ("curiousity", "curiosity"),
        ("custmer", "customer"),
        ("decieve", "deceive"),
        ("decison", "decision"),
        ("definately", "definitely"),
        ("definatly", "definitely"),
        ("definitly", "definitely"),
        ("decription", "description"),
        ("descripton", "description"),
        ("desparate", "desperate"),
        ("detial", "detail"),
        ("developement", "development"),
        ("develpment", "development"),
        ("diffrent", "different"),
        ("diferent", "different"),
        ("dilemna", "dilemma"),
        ("disapear", "disappear"),
        ("disapoint", "disappoint"),
        ("disapointed", "disappointed"),
        ("documnet", "document"),
        ("documantation", "documentation"),
        ("domian", "domain"),
        ("ecstacy", "ecstasy"),
        ("effecient", "efficient"),
        ("eigth", "eighth"),
        ("embarass", "embarrass"),
        ("embarassing", "embarrassing"),
        ("emial", "email"),
        ("enviroment", "environment"),
        ("enviornment", "environment"),
        ("equiped", "equipped"),
        ("equipement", "equipment"),
        ("exagerate", "exaggerate"),
        ("excellant", "excellent"),
        ("existance", "existence"),
        ("exmaple", "example"),
        ("experiance", "experience"),
        ("experiement", "experiment"),
        ("explaination", "explanation"),
        ("extremly", "extremely"),
        ("familar", "familiar"),
        ("feauture", "feature"),
        ("fianlly", "finally"),
        ("finaly", "finally"),
        ("flourescent", "fluorescent"),
        ("foriegn", "foreign"),
        ("fourty", "forty"),
        ("foward", "forward"),
        ("freind", "friend"),
        ("fullfil", "fulfill"),
        ("futher", "further"),
        ("gaurd", "guard"),
        ("generaly", "generally"),
        ("goverment", "government"),
        ("governmnet", "government"),
        ("grammer", "grammar"),
        ("gramatical", "grammatical"),
        ("greatful", "grateful"),
        ("guarentee", "guarantee"),
        ("gurantee", "guarantee"),
        ("happend", "happened"),
        ("harrass", "harass"),
        ("heighth", "height"),
        ("helo", "hello"),
        ("heros", "heroes"),
        ("hte", "the"),
        ("htis", "this"),
        ("humourous", "humorous"),
        ("hvae", "have"),
        ("idiosyncracy", "idiosyncrasy"),
        ("immediatly", "immediately"),
        ("imediately", "immediately"),
        ("importnat", "important"),
        ("incidently", "incidentally"),
        ("independant", "independent"),
        ("indispensible", "indispensable"),
        ("infomation", "information"),
        ("informaton", "information"),
        ("inital", "initial"),
        ("inteligence", "intelligence"),
        ("intersting", "interesting"),
        ("intresting", "interesting"),
        ("irresistable", "irresistible"),
        ("jsut", "just"),
        ("knowlege", "knowledge"),
        ("knwo", "know"),
        ("langauge", "language"),
        ("languge", "language"),
        ("liason", "liaison"),
        ("libary", "library"),
        ("lisence", "license"),
        ("lkie", "like"),
        ("loosing", "losing"),
        ("maintainance", "maintenance"),
        ("maintenence", "maintenance"),
        ("managment", "management"),
        ("mangement", "management"),
        ("medeval", "medieval"),
        ("mesage", "message"),
        ("millenium", "millennium"),
        ("minature", "miniature"),
        ("mischevious", "mischievous"),
        ("mispell", "misspell"),
        ("mispelled", "misspelled"),
        ("mispeling", "misspelling"),
        ("mkae", "make"),
        ("moer", "more"),
        ("neccessary", "necessary"),
        ("necesary", "necessary"),
        ("neice", "niece"),
        ("noticable", "noticeable"),
        ("nwo", "now"),
        ("occassion", "occasion"),
        ("occassionally", "occasionally"),
        ("occured", "occurred"),
        ("occurence", "occurrence"),
        ("occuring", "occurring"),
        ("oficial", "official"),
        ("ohter", "other"),
        ("omision", "omission"),
        ("onyl", "only"),
        ("oppertunity", "opportunity"),
        ("optimzation", "optimization"),
        ("orignal", "original"),
        ("outragous", "outrageous"),
        ("overide", "override"),
        ("paginaton", "pagination"),
        ("parliment", "parliament"),
        ("particlar", "particular"),
        ("pasttime", "pastime"),
        ("peice", "piece"),
        ("peopel", "people"),
        ("percieve", "perceive"),
        ("performace", "performance"),
        ("perseverence", "perseverance"),
        ("persistant", "persistent"),
        ("personel", "personnel"),
        ("pharoah", "pharaoh"),
        ("plagarism", "plagiarism"),
        ("playwrite", "playwright"),
        ("posession", "possession"),
        ("posible", "possible"),
        ("potatos", "potatoes"),
        ("preceed", "precede"),
        ("prefered", "preferred"),
        ("presance", "presence"),
        ("privelege", "privilege"),
        ("priviledge", "privilege"),
        ("probaly", "probably"),
        ("problme", "problem"),
        ("prodcut", "product"),
        ("profesional", "professional"),
        ("proffesional", "professional"),
        ("programing", "programming"),
        ("pronounciation", "pronunciation"),
        ("proove", "prove"),
        ("psuedo", "pseudo"),
        ("publically", "publicly"),
        ("questionaire", "questionnaire"),
        ("realy", "really"),
        ("reccommend", "recommend"),
        ("recomend", "recommend"),
        ("recieve", "receive"),
        ("recieved", "received"),
        ("recieving", "receiving"),
        ("reciept", "receipt"),
        ("rediculous", "ridiculous"),
        ("referance", "reference"),
        ("refered", "referred"),
        ("religous", "religious"),
        ("relevent", "relevant"),
        ("remeber", "remember"),
        ("repitition", "repetition"),
        ("requierd", "required"),
        ("resistence", "resistance"),
        ("responce", "response"),
        ("restaraunt", "restaurant"),
        ("rythm", "rhythm"),
        ("scedule", "schedule"),
        ("secratary", "secretary"),
        ("seige", "siege"),
        ("sence", "sense"),
        ("sentance", "sentence"),
        ("seperate", "separate"),
        ("seperated", "separated"),
        ("seperately", "separately"),
        ("sergent", "sergeant"),
        ("servcie", "service"),
        ("severl", "several"),
        ("shineing", "shining"),
        ("shoudl", "should"),
        ("sieze", "seize"),
        ("similer", "similar"),
        ("sincerly", "sincerely"),
        ("softare", "software"),
        ("speach", "speech"),
        ("speling", "spelling"),
        ("strenght", "strength"),
        ("structre", "structure"),
        ("succede", "succeed"),
        ("succesful", "successful"),
        ("sucess", "success"),
        ("sucessful", "successful"),
        ("supercede", "supersede"),
        ("suprise", "surprise"),
        ("suprised", "surprised"),
        ("taht", "that"),
        ("tatoo", "tattoo"),
        ("teh", "the"),
        ("tehm", "them"),
        ("tehn", "then"),
        ("tehy", "they"),
        ("tendancy", "tendency"),
        ("therefor", "therefore"),
        ("thier", "their"),
        ("thna", "than"),
        ("threshhold", "threshold"),
        ("thsi", "this"),
        ("tiem", "time"),
        ("tihs", "this"),
        ("tomatos", "tomatoes"),
        ("tommorow", "tomorrow"),
        ("tomorow", "tomorrow"),
        ("tounge", "tongue"),
        ("truely", "truly"),
        ("twelth", "twelfth"),
        ("underate", "underrate"),
        ("unfortunatly", "unfortunately"),
        ("unnecesary", "unnecessary"),
        ("untill", "until"),
        ("unusal", "unusual"),
        ("vaccum", "vacuum"),
        ("vegatable", "vegetable"),
        ("vehical", "vehicle"),
        ("visable", "visible"),
        ("waht", "what"),
        ("wehn", "when"),
        ("welcme", "welcome"),
        ("websit", "website"),
        ("whcih", "which"),
        ("whereever", "wherever"),
        ("whitch", "which"),
        ("wich", "which"),
        ("wierd", "weird"),
        ("wiht", "with"),
        ("wnat", "want"),
        ("woudl", "would"),
        ("writting", "writing"),
        ("wrold", "world"),
        ("yeild", "yield"),
        ("yuo", "you"),
        ("yuor", "your"),
    ])
});

static UK_ONLY_SPELLING: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("aeroplane", "airplane"),
        ("aluminium", "aluminum"),
        ("analyse", "analyze"),
        ("analysed", "analyzed"),
        ("analysing", "analyzing"),
        ("artefact", "artifact"),
        ("behaviour", "behavior"),
        ("cancelled", "canceled"),
        ("cancelling", "canceling"),
        ("catalogue", "catalog"),
        ("categorise", "categorize"),
        ("centre", "center"),
        ("cheque", "check"),
        ("colour", "color"),
        ("coloured", "colored"),
        ("colourful", "colorful"),
        ("customise", "customize"),
        ("customised", "customized"),
        ("defence", "defense"),
        ("dialogue", "dialog"),
        ("favour", "favor"),
        ("favourite", "favorite"),
        ("fibre", "fiber"),
        ("flavour", "flavor"),
        ("fulfil", "fulfill"),
        ("grey", "gray"),
        ("honour", "honor"),
        ("humour", "humor"),
        ("jewellery", "jewelry"),
        ("labelled", "labeled"),
        ("labour", "labor"),
        ("manoeuvre", "maneuver"),
        ("maximise", "maximize"),
        ("minimise", "minimize"),
        ("misspelt", "misspelled"),
        ("modelling", "modeling"),
        ("neighbour", "neighbor"),
        ("neighbourhood", "neighborhood"),
        ("offence", "offense"),
        ("optimise", "optimize"),
        ("optimised", "optimized"),
        ("optimising", "optimizing"),
        ("organise", "organize"),
        ("organised", "organized"),
        ("prioritise", "prioritize"),
        ("pyjamas", "pajamas"),
        ("realise", "realize"),
        ("recognise", "recognize"),
        ("sceptical", "skeptical"),
        ("skilful", "skillful"),
        ("specialise", "specialize"),
        ("summarise", "summarize"),
        ("theatre", "theater"),
        ("travelling", "traveling"),
        ("utilise", "utilize"),
        ("visualise", "visualize"),
    ])
});

static US_ONLY_SPELLING: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("airplane", "aeroplane"),
        ("aluminum", "aluminium"),
        ("artifact", "artefact"),
        ("behavior", "behaviour"),
        ("canceled", "cancelled"),
        ("canceling", "cancelling"),
        ("catalog", "catalogue"),
        ("center", "centre"),
        ("color", "colour"),
        ("colored", "coloured"),
        ("colorful", "colourful"),
        ("defense", "defence"),
        ("dialog", "dialogue"),
        ("favor", "favour"),
        ("favorite", "favourite"),
        ("fiber", "fibre"),
        ("flavor", "flavour"),
        ("fulfill", "fulfil"),
        ("gray", "grey"),
        ("honor", "honour"),
        ("humor", "humour"),
        ("jewelry", "jewellery"),
        ("labeled", "labelled"),
        ("labor", "labour"),
        ("maneuver", "manoeuvre"),
        ("modeling", "modelling"),
        ("neighbor", "neighbour"),
        ("neighborhood", "neighbourhood"),
        ("offense", "offence"),
        ("pajamas", "pyjamas"),
        ("skeptical", "sceptical"),
        ("skillful", "skilful"),
        ("theater", "theatre"),
        ("traveling", "travelling"),
    ])
});

static OXFORD_IZE_TO_ISE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("analyze", "analyse"),
        ("categorize", "categorise"),
        ("customize", "customise"),
        ("maximize", "maximise"),
        ("minimize", "minimise"),
        ("optimize", "optimise"),
        ("organize", "organise"),
        ("prioritize", "prioritise"),
        ("realize", "realise"),
        ("recognize", "recognise"),
        ("specialize", "specialise"),
        ("summarize", "summarise"),
        ("utilize", "utilise"),
        ("visualize", "visualise"),
    ])
});

static MISSING_APOSTROPHE_CONTRACTIONS: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        HashMap::from([
            ("arent", "aren't"),
            ("couldnt", "couldn't"),
            ("couldve", "could've"),
            ("didnt", "didn't"),
            ("doesnt", "doesn't"),
            ("dont", "don't"),
            ("hadnt", "hadn't"),
            ("hasnt", "hasn't"),
            ("havent", "haven't"),
            ("heres", "here's"),
            ("isnt", "isn't"),
            ("shouldnt", "shouldn't"),
            ("shouldve", "should've"),
            ("thats", "that's"),
            ("theres", "there's"),
            ("theyre", "they're"),
            ("wasnt", "wasn't"),
            ("werent", "weren't"),
            ("whats", "what's"),
            ("whos", "who's"),
            ("wont", "won't"),
            ("wouldnt", "wouldn't"),
            ("wouldve", "would've"),
            ("youre", "you're"),
        ])
    });

static SINGLE_WORD_CONFUSIONS: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        HashMap::from([
            ("alot", "a lot"),
            ("atleast", "at least"),
            ("eachother", "each other"),
            ("everytime", "every time"),
            ("infact", "in fact"),
            ("irregardless", "regardless"),
        ])
    });

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SpiderConfig;

    #[test]
    fn resolve_language_follows_auto_and_manual_modes() {
        let mut cfg = SpiderConfig {
            spelling_and_grammar_mode: SpellingGrammarMode::Auto,
            ..Default::default()
        };
        assert_eq!(resolve_language(Some("en-GB"), &cfg), "en-GB");
        assert_eq!(resolve_language(Some("fr"), &cfg), "fr-FR");
        assert_eq!(resolve_language(None, &cfg), "en-US");

        // Bare "en" inherits fallback country when fallback is en-GB.
        cfg.language_tool_config.language_mode_data.language_code = "en-GB".into();
        assert_eq!(resolve_language(Some("en"), &cfg), "en-GB");

        // Manual ignores <html lang>.
        cfg.spelling_and_grammar_mode = SpellingGrammarMode::Manual;
        assert_eq!(resolve_language(Some("fr-FR"), &cfg), "en-GB");
    }

    #[tokio::test]
    async fn missing_endpoint_fails_closed_by_default() {
        let cfg = SpiderConfig {
            spelling_and_grammar_mode: SpellingGrammarMode::Auto,
            ..Default::default()
        };

        let err = check_page_with_endpoint(
            &["Welcme Home".into()],
            &[],
            "We recieve orders daily.",
            Some("en-US"),
            &cfg,
            None,
        )
        .await
        .expect_err("must fail closed without a LanguageTool server");
        assert!(
            err.contains("SF_LANGUAGETOOL_URL"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn opt_in_heuristic_distinguishes_english_and_rejects_other_languages() {
        let cfg = SpiderConfig {
            spelling_and_grammar_mode: SpellingGrammarMode::Auto,
            ..Default::default()
        };

        let clean = check_page_with_options(
            &["Welcome to Our Site".into()],
            &["We build fast, reliable software for modern engineering teams.".into()],
            "Every page has clear titles, accurate descriptions, and an HTML document.",
            Some("en-US"),
            &cfg,
            None,
            true,
        )
        .await
        .expect("en-US heuristic succeeds");
        assert_eq!(clean.spelling_errors, 0, "clean errors: {:?}", clean.errors);
        assert_eq!(clean.grammar_errors, 0, "clean errors: {:?}", clean.errors);

        let misspelt = check_page_with_options(
            &["Welcme Home".into()],
            &["We recieve orders daily.".into()],
            "This artical has seperate paragraphs.",
            Some("en-US"),
            &cfg,
            None,
            true,
        )
        .await
        .expect("en-US heuristic succeeds");
        assert_eq!(misspelt.spelling_errors, 4);
        assert_eq!(misspelt.grammar_errors, 0);

        let grammar = check_page_with_options(
            &["Clean Title".into()],
            &["Clean description.".into()],
            "We saw a apple on the the table. We should of checked.",
            Some("en-US"),
            &cfg,
            None,
            true,
        )
        .await
        .expect("en-US heuristic succeeds");
        assert_eq!(grammar.spelling_errors, 0);
        assert_eq!(grammar.grammar_errors, 3);

        // Non-English page must error rather than silently reporting clean.
        let fr_err = check_page_with_options(
            &["Bonjour".into()],
            &[],
            "Bienvenue sur notre site web.",
            Some("fr-FR"),
            &cfg,
            None,
            true,
        )
        .await
        .expect_err("heuristic must reject non-English languages");
        assert!(
            fr_err.contains("fr-FR") && fr_err.contains("SF_LANGUAGETOOL_URL"),
            "unexpected non-English error: {fr_err}"
        );
    }

    #[tokio::test]
    async fn opt_in_heuristic_honours_ignore_words_and_disabled_rules() {
        let mut cfg = SpiderConfig::default();
        cfg.language_tool_config.spell_check_enabled = true;
        cfg.language_tool_config.grammar_check_enabled = true;
        cfg.language_tool_config
            .ignore_words
            .ignore_words
            .insert("en-US".into(), "recieve\nExactOnly".into());
        cfg.language_tool_config
            .disabled_grammar_rules
            .insert("en-US".into(), vec!["EN_A_VS_AN".into()]);

        let res = check_page_with_options(
            &[],
            &[],
            "We recieve mail. Recieve it now. We saw a apple on the the desk.",
            Some("en-US"),
            &cfg,
            None,
            true,
        )
        .await
        .expect("heuristic succeeds");
        assert_eq!(
            res.spelling_errors, 0,
            "ignored word should not fire: {:?}",
            res.errors
        );
        assert_eq!(
            res.grammar_errors, 1,
            "EN_A_VS_AN disabled, repeat rule still fires: {:?}",
            res.errors
        );
        assert_eq!(res.errors[0].rule_id, "ENGLISH_WORD_REPEAT_RULE");
    }

    #[test]
    fn slice_by_utf16_handles_astral_chars_and_boundaries() {
        // Pure ASCII
        assert_eq!(slice_by_utf16("hello world", 6, 5), "world");
        assert_eq!(slice_by_utf16("hello", 0, 0), "");

        // Astral emoji before match: '🚀' = 2 UTF-16 code units, ' ' = 1 -> "recieve" starts at 3.
        let text = "🚀 recieve";
        assert_eq!(slice_by_utf16(text, 3, 7), "recieve");

        // Multiple astral chars + BMP non-ASCII ('é' = 1 UTF-16 unit, '中' = 1 UTF-16 unit).
        let mixed = "🚀🔥 café 中文 seperate!";
        let byte_pos = mixed.find("seperate").unwrap();
        let u16_off = mixed[..byte_pos].encode_utf16().count();
        let u16_len = "seperate".encode_utf16().count();
        assert_eq!(slice_by_utf16(mixed, u16_off, u16_len), "seperate");

        // Match containing or equal to an astral char.
        assert_eq!(slice_by_utf16("a🚀b", 1, 2), "🚀");
        assert_eq!(slice_by_utf16("a🚀b", 0, 4), "a🚀b");

        // Mid-surrogate boundaries must never panic and clamp to valid scalar boundaries.
        assert_eq!(slice_by_utf16("🚀abc", 1, 3), "ab");
        assert_eq!(slice_by_utf16("🚀", 0, 1), "");
        assert_eq!(slice_by_utf16("🚀", 1, 1), "");
        assert_eq!(slice_by_utf16("a🚀b", 0, 2), "a");

        // Out-of-bounds and saturating overflow.
        assert_eq!(slice_by_utf16("🚀ab", 2, 100), "ab");
        assert_eq!(slice_by_utf16("🚀ab", 10, 2), "");
        assert_eq!(slice_by_utf16("🚀ab", usize::MAX, 5), "");
        assert_eq!(slice_by_utf16("🚀ab", 0, usize::MAX), "🚀ab");
    }
}
