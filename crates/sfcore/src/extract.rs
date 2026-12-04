//! HTML extraction: every SEO element the Spider reads out of a page, plus the links,
//! images, forms and structured data it reports.

use crate::content;
use crate::model::{FormInfo, HreflangEntry, ImageRow, JsInfo, LanguageError, SocialMeta};
use crate::urls;
use scraper::{Html, Selector};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use url::Url;

fn sel(css: &str) -> Selector {
    Selector::parse(css).unwrap_or_else(|_| Selector::parse("html").unwrap())
}

static S_TITLE: LazyLock<Selector> = LazyLock::new(|| sel("title"));
static S_META: LazyLock<Selector> = LazyLock::new(|| sel("meta"));
static S_LINK: LazyLock<Selector> = LazyLock::new(|| sel("link[href]"));
static S_H1: LazyLock<Selector> = LazyLock::new(|| sel("h1"));
static S_H2: LazyLock<Selector> = LazyLock::new(|| sel("h2"));
static S_HEADINGS: LazyLock<Selector> = LazyLock::new(|| sel("h1, h2, h3, h4, h5, h6"));
static S_A: LazyLock<Selector> = LazyLock::new(|| sel("a, area"));
/// Anchors with no `href` attribute at all: `links-empty-href-outlinks` counts these.
static S_A_NO_HREF: LazyLock<Selector> = LazyLock::new(|| sel("a:not([href])"));
static S_IMG: LazyLock<Selector> = LazyLock::new(|| sel("img"));
static S_SOURCE: LazyLock<Selector> = LazyLock::new(|| sel("picture source, source[srcset]"));
static S_SCRIPT: LazyLock<Selector> = LazyLock::new(|| sel("script[src]"));
/// Inline scripts, subscribed for redirect detection.
static S_SCRIPT_INLINE: LazyLock<Selector> = LazyLock::new(|| sel("script:not([src])"));
static S_JSON_LD: LazyLock<Selector> = LazyLock::new(|| sel("script[type='application/ld+json']"));
static S_CSS: LazyLock<Selector> =
    LazyLock::new(|| sel("link[rel~='stylesheet'][href], link[rel~='preload'][as='style'][href]"));
static S_FONT: LazyLock<Selector> = LazyLock::new(|| sel("link[rel~='preload'][as='font'][href]"));
static S_VIDEO_AUDIO: LazyLock<Selector> =
    LazyLock::new(|| sel("video[src], audio[src], video source[src], audio source[src]"));
static S_IFRAME: LazyLock<Selector> = LazyLock::new(|| sel("iframe[src]"));
static S_EMBED: LazyLock<Selector> = LazyLock::new(|| sel("embed[src]"));
static S_FORM: LazyLock<Selector> = LazyLock::new(|| sel("form"));
static S_HEAD: LazyLock<Selector> = LazyLock::new(|| sel("head"));
static S_BODY: LazyLock<Selector> = LazyLock::new(|| sel("body"));
static S_HTML: LazyLock<Selector> = LazyLock::new(|| sel("html"));
static S_UNCRAWLABLE: LazyLock<Selector> = LazyLock::new(|| {
    sel("[onclick], [routerlink], [data-href], [data-url], [data-link], [data-target], [data-toggle]")
});
static S_ITEMTYPE: LazyLock<Selector> = LazyLock::new(|| sel("[itemtype]"));
static S_TYPEOF: LazyLock<Selector> = LazyLock::new(|| sel("[typeof]"));
static S_ID: LazyLock<Selector> = LazyLock::new(|| sel("[id]"));

#[derive(Debug, Clone, Default)]
pub struct ExtractedLink {
    pub to: String,
    pub link_type: String,
    pub anchor: Option<String>,
    pub alt: Option<String>,
    pub rel: Option<String>,
    pub target: Option<String>,
    pub follow: bool,
    pub in_head: bool,
    pub is_internal: bool,
    pub is_javascript: bool,
    pub position: String,
    /// The `#fragment` of the original href, kept because `normalize` strips it.
    pub fragment: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Extraction {
    pub titles: Vec<String>,
    pub title_outside_head: bool,
    pub meta_descriptions: Vec<String>,
    pub meta_description_outside_head: bool,
    pub meta_keywords: Vec<String>,
    pub h1: Vec<String>,
    pub h2: Vec<String>,
    pub heading_sequence: Vec<String>,
    pub meta_robots: Vec<String>,
    pub canonical_html: Vec<String>,
    pub canonical_outside_head: bool,
    pub canonical_relative: bool,
    pub canonical_invalid_attributes: bool,
    pub canonical_contains_fragment: bool,
    pub amphtml: Vec<String>,
    pub hreflang: Vec<HreflangEntry>,
    pub hreflang_outside_head: bool,
    pub mobile_alternate: Vec<String>,
    pub rel_next: Vec<String>,
    pub rel_prev: Vec<String>,
    pub meta_refresh: Option<String>,
    /// Target of a `location.href = …` assignment in a script body.
    pub js_redirect: Option<String>,
    pub html_lang: Option<String>,
    pub viewport: Option<String>,
    pub custom: BTreeMap<String, String>,
    pub custom_search: BTreeMap<String, u32>,
    pub custom_js: BTreeMap<String, String>,
    pub js: Option<JsInfo>,
    pub meta_fragment: bool,
    /// The rendered markup, when `crawlerMode` is RENDER. `extractHashValue` hashes this rather
    /// than the served bytes.
    pub rendered_html: Option<String>,
    pub social: SocialMeta,
    pub structured_data_types: Vec<String>,
    pub structured_data_raw: Vec<String>,
    /// Whether any RDFa (`typeof`) was found. Its types join `structured_data_types`, so the
    /// format filter cannot be derived from the type list.
    pub sd_rdfa: bool,
    pub sd_parse_errors: u32,
    pub sd_google_features: Vec<String>,
    pub links: Vec<ExtractedLink>,
    pub images: Vec<ImageRow>,
    pub forms: Vec<FormInfo>,
    pub text: String,
    pub text_len: usize,
    pub html_len: usize,
    pub head_count: u32,
    pub body_count: u32,
    pub head_not_first: bool,
    pub body_before_html: bool,
    pub invalid_head_elements: Vec<String>,
    pub has_js_links: bool,
    pub protocol_relative: u32,
    pub unsafe_cross_origin_links: u32,
    pub mixed_content: bool,
    pub insecure_form_url: bool,
    pub empty_anchor_tags: u32,
    pub js_count: u32,
    pub css_count: u32,
    pub images_count: u32,
    pub bookmarks: Vec<String>,
    pub alt_text_in_h1: bool,
    pub h1_non_sequential: bool,
    pub h2_non_sequential: bool,
    pub doctype_ok: bool,
    pub html_amp_attr: bool,
    pub has_amp_script: bool,
    pub has_amp_boilerplate: bool,
    pub has_meta_charset: bool,
    pub amp_disallowed: Vec<String>,
    pub background_images: u32,
    /// The URLs a `style` attribute or a `<style>` block draws as a background.
    ///
    /// The filter is per resource: "Background Images" selects the image URL, which the count
    /// alone could never do. `url(...)` is the only way CSS names one.
    pub background_image_urls: Vec<String>,
    pub has_object_embed: bool,
    pub meta_robots_outside_head: bool,
    pub iframe_titles: Vec<String>,
    pub iframes_missing_title: u32,
    pub iframe_count: u32,
    pub microdata: Vec<(String, Vec<String>)>,
    pub spelling_errors: Option<u32>,
    pub grammar_errors: Option<u32>,
    pub language_errors: Vec<LanguageError>,
    pub checked_language: Option<String>,
    pub language_check_error: Option<String>,
    /// Lowercased opening tags present in the *served* markup.
    pub source_missing: Vec<String>,
    pub source_head_count: u32,
    pub source_body_count: u32,
}

fn inside_head(el: &scraper::ElementRef) -> bool {
    let mut node = el.parent();
    while let Some(n) = node {
        if n.value().is_element() {
            if let Some(e) = scraper::ElementRef::wrap(n) {
                if e.value().name() == "head" {
                    return true;
                }
            }
        }
        node = n.parent();
    }
    false
}

fn text_of(el: &scraper::ElementRef) -> String {
    el.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn attr(el: &scraper::ElementRef, name: &str) -> Option<String> {
    el.value()
        .attr(name)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn meta_content(el: &scraper::ElementRef) -> Option<String> {
    attr(el, "content")
}

fn is_nofollow(rel: Option<&str>) -> bool {
    rel.map(|r| {
        r.split_whitespace().any(|t| {
            t.eq_ignore_ascii_case("nofollow")
                || t.eq_ignore_ascii_case("ugc")
                || t.eq_ignore_ascii_case("sponsored")
        })
    })
    .unwrap_or(false)
}

/// Candidates for the image links, or none when `extractImgSrcSet` is off outside RENDER mode.
fn srcset_candidates(srcset: &str, read_srcset: bool) -> Vec<String> {
    if read_srcset {
        parse_srcset(srcset)
    } else {
        Vec::new()
    }
}

fn parse_srcset(srcset: &str) -> Vec<String> {
    srcset
        .split(',')
        .filter_map(|c| {
            let mut it = c.split_whitespace();
            let url = it.next()?;
            if url.is_empty() {
                None
            } else {
                Some(url.to_string())
            }
        })
        .collect()
}

/// Strip script/style/comments and turn the markup into visible text.
pub fn visible_text(html: &str) -> String {
    visible_text_with(html, false)
}

/// Whether an opening tag carries the `hidden` attribute.
fn tag_has_hidden_attribute(open_tag: &str) -> bool {
    for (idx, _) in open_tag.match_indices("hidden") {
        let before = open_tag[..idx].chars().next_back();
        let after = open_tag[idx + "hidden".len()..].chars().next();
        let starts_attr = matches!(before, Some(c) if c.is_whitespace() || c == '"' || c == '\'');
        let ends_attr = matches!(
            after,
            None | Some(' ') | Some('>') | Some('/') | Some('=') | Some('\t') | Some('\n')
        );
        if starts_attr && ends_attr {
            return true;
        }
    }
    false
}

/// As `visible_text`, with `hidden` elements kept when `include_hidden` is set.
///
/// `contentConfig.includeHiddenContent` is documented as "Whether elements with the HTML hidden
/// attribute count as content". Ignoring it made the setting inert: the word count, the text
/// ratio and every content filter read the same text either way.
pub fn visible_text_with(html: &str, include_hidden: bool) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() / 3);
    let bytes = html.as_bytes();
    let mut i = 0usize;
    let mut skip_until: Option<(String, usize)> = None;
    while i < bytes.len() {
        if let Some((tag, _)) = skip_until.clone() {
            if let Some(pos) = lower[i..].find(&format!("</{tag}")) {
                if let Some(end) = lower[i + pos..].find('>') {
                    i = i + pos + end + 1;
                    skip_until = None;
                    continue;
                }
            }
            break;
        }
        if bytes[i] == b'<' {
            if lower[i..].starts_with("<!--") {
                if let Some(end) = lower[i..].find("-->") {
                    i += end + 3;
                    continue;
                }
                break;
            }
            for tag in ["script", "style", "noscript", "template", "svg"] {
                let open = format!("<{tag}");
                if lower[i..].starts_with(&open) {
                    skip_until = Some((tag.to_string(), i));
                    break;
                }
            }
            if skip_until.is_some() {
                if let Some(end) = lower[i..].find('>') {
                    i += end + 1;
                } else {
                    break;
                }
                continue;
            }
            // `includeHiddenContent`: an element carrying the `hidden` attribute is skipped like
            // a script unless the setting says its text is content. Only the attribute counts -
            // `hidden` in a class name or a URL is not one.
            if !include_hidden {
                if let Some(end) = lower[i..].find('>') {
                    let open_tag = &lower[i..i + end];
                    if tag_has_hidden_attribute(open_tag) {
                        let name: String = open_tag
                            .trim_start_matches('<')
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric())
                            .collect();
                        if !name.is_empty() && !open_tag.ends_with("/>") {
                            skip_until = Some((name, i));
                            i += end + 1;
                            continue;
                        }
                    }
                }
            }
            if let Some(end) = lower[i..].find('>') {
                let tag = &lower[i..i + end];
                if !tag.starts_with("<br")
                    && !tag.starts_with("</p")
                    && !tag.starts_with("</div")
                    && !tag.starts_with("</li")
                    && !tag.starts_with("</h")
                {
                    // keep words apart
                } else {
                    out.push(' ');
                }
                i += end + 1;
                continue;
            }
            break;
        }
        let next_tag = lower[i..].find('<').map(|p| i + p).unwrap_or(bytes.len());
        let chunk = &html[i..next_tag];
        out.push_str(chunk);
        out.push(' ');
        i = next_tag.max(i + 1);
    }
    let decoded = html_escape::decode_html_entities(&out).to_string();
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse(html: &str, base_url: &Url, cfg: &crate::config::SpiderConfig) -> Extraction {
    let doc = Html::parse_document(html);
    let mut ex = Extraction {
        html_len: html.len(),
        ..Default::default()
    };
    // The HTML parser inserts <head> and <body> when the source omits them, so record
    // what the served bytes actually contained.
    let lower_source = html.to_ascii_lowercase();
    for tag in ["head", "body", "html", "title"] {
        if !lower_source.contains(&format!("<{tag}")) {
            ex.source_missing.push(tag.to_string());
        }
    }
    // Count opening structural tags in the served markup: the parser merges duplicate
    // <head>/<body> elements, so the DOM cannot report them.
    ex.source_head_count = count_open_tags(&lower_source, "head");
    ex.source_body_count = count_open_tags(&lower_source, "body");
    let page_is_https = base_url.scheme() == "https";
    // `extractImgSrcSet`: "When false, only crawlerMode RENDER reads any, and only those Chrome
    // loads." In RENDER the markup has already been through layout, so its candidates count.
    let read_srcset =
        cfg.extract_img_srcset || cfg.crawler_mode == crate::config::CrawlerMode::Render;

    // title
    for el in doc.select(&S_TITLE) {
        ex.titles.push(text_of(&el));
        if !inside_head(&el) {
            ex.title_outside_head = true;
        }
    }

    // meta tags
    let mut meta_refresh_raw: Option<String> = None;
    for el in doc.select(&S_META) {
        let name = attr(&el, "name").unwrap_or_default().to_ascii_lowercase();
        let property = attr(&el, "property")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let http_equiv = attr(&el, "http-equiv")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let content = meta_content(&el).unwrap_or_default();
        let in_head = inside_head(&el);
        match name.as_str() {
            "description" => {
                ex.meta_descriptions.push(content.clone());
                if !in_head {
                    ex.meta_description_outside_head = true;
                }
            }
            "keywords" => ex.meta_keywords.push(content.clone()),
            "robots" | "robot" | "googlebot" | "bingbot" | "slurp" | "yandex" => {
                if !content.is_empty() {
                    ex.meta_robots.push(content.clone());
                    if !in_head {
                        ex.meta_robots_outside_head = true;
                    }
                }
            }
            "fragment" => {
                if content.eq_ignore_ascii_case("!") {
                    ex.meta_fragment = true;
                }
            }
            "viewport" => ex.viewport = Some(content.clone()),
            "generator" | "author" | "theme-color" => {}
            _ => {}
        }
        if http_equiv == "refresh" {
            meta_refresh_raw = Some(content.clone());
        }
        // social
        let key = if !property.is_empty() {
            property.clone()
        } else {
            name.clone()
        };
        let is_og = key.starts_with("og:");
        let is_tw = key.starts_with("twitter:");
        let uses_property = !property.is_empty();
        match key.as_str() {
            "og:url" => ex.social.og_url.push(content.clone()),
            "og:title" => ex.social.og_title.push(content.clone()),
            "og:description" => ex.social.og_description.push(content.clone()),
            "og:image" | "og:image:url" => ex.social.og_image.push(content.clone()),
            "og:type" => ex.social.og_type.push(content.clone()),
            "twitter:card" => ex.social.twitter_card.push(content.clone()),
            "twitter:site" => ex.social.twitter_site.push(content.clone()),
            "twitter:creator" => ex.social.twitter_creator.push(content.clone()),
            "twitter:title" => ex.social.twitter_title.push(content.clone()),
            "twitter:description" => ex.social.twitter_description.push(content.clone()),
            "twitter:image" | "twitter:image:src" => ex.social.twitter_image.push(content.clone()),
            _ => {}
        }
        if (is_og || is_tw) && !in_head {
            ex.social.outside_head += 1;
        }
        if is_tw && uses_property {
            ex.social.using_property += 1;
        }
    }
    ex.meta_refresh = meta_refresh_raw;

    // headings
    for el in doc.select(&S_H1) {
        ex.h1.push(text_of(&el));
        if el.select(&sel("img[alt]")).next().is_some() {
            ex.alt_text_in_h1 = true;
        }
    }
    for el in doc.select(&S_H2) {
        ex.h2.push(text_of(&el));
    }
    for el in doc.select(&S_HEADINGS) {
        ex.heading_sequence.push(el.value().name().to_string());
    }
    if let Some(first_h1) = ex.heading_sequence.iter().position(|h| h == "h1") {
        ex.h1_non_sequential = first_h1 > 0;
    }
    // An H2 is out of sequence when a deeper heading level appears before the first H2
    // (h2 then h4 without an h3), which is the skip the H2 tab reports. Comparing against
    // the slice *before* the first H2 could never match, because by definition none of it
    // is an H2.
    if let Some(first_h2) = ex.heading_sequence.iter().position(|h| h == "h2") {
        let level = |tag: &str| {
            tag.trim_start_matches('h')
                .parse::<u8>()
                .ok()
                .filter(|l| (1..=6).contains(l))
        };
        let mut last = 2u8;
        for tag in ex.heading_sequence.iter().skip(first_h2) {
            if let Some(l) = level(tag) {
                if l > last + 1 {
                    ex.h2_non_sequential = true;
                    break;
                }
                last = l;
            }
        }
    }

    // link elements: canonical, hreflang, amp, pagination, css, fonts, mobile alternate
    for el in doc.select(&S_LINK) {
        let rel = attr(&el, "rel").unwrap_or_default().to_ascii_lowercase();
        let href = attr(&el, "href").unwrap_or_default();
        if href.is_empty() {
            continue;
        }
        let in_head = inside_head(&el);
        let rels: BTreeSet<&str> = rel.split_whitespace().collect();
        if rels.contains("canonical") {
            ex.canonical_html.push(href.clone());
            if !in_head {
                ex.canonical_outside_head = true;
            }
            if !href.starts_with("http://") && !href.starts_with("https://") {
                ex.canonical_relative = true;
            }
            if href.contains('#') {
                ex.canonical_contains_fragment = true;
            }
            if el.value().attrs().any(|(k, _)| {
                !matches!(
                    k,
                    "href" | "rel" | "type" | "media" | "title" | "hreflang" | "sizes"
                )
            }) {
                ex.canonical_invalid_attributes = true;
            }
        }
        if rels.contains("amphtml") {
            ex.amphtml.push(href.clone());
        }
        if rels.contains("next") {
            ex.rel_next.push(href.clone());
        }
        if rels.contains("prev") || rels.contains("previous") {
            ex.rel_prev.push(href.clone());
        }
        if rels.contains("alternate") {
            if let Some(hreflang) = attr(&el, "hreflang") {
                ex.hreflang.push(HreflangEntry {
                    lang: hreflang,
                    url: href.clone(),
                    source: "HTML".into(),
                });
                if !in_head {
                    ex.hreflang_outside_head = true;
                }
            } else if let Some(media) = attr(&el, "media") {
                // `crawlMobileAltLinks` / `storeMobileAltLinks`: the annotation for a separate
                // mobile URL. Either switch needs the link read; `store_mobile_alternate` then
                // decides whether it is kept on the page row.
                if (cfg.crawl_mobile_alternate || cfg.store_mobile_alternate)
                    && media.to_ascii_lowercase().contains("max-width")
                {
                    ex.mobile_alternate.push(href.clone());
                }
            }
        }
        let link = ExtractedLink {
            to: href.clone(),
            link_type: if rels.contains("stylesheet") || rels.contains("preload") {
                if rels.contains("preload") && attr(&el, "as").as_deref() == Some("font") {
                    "Font".into()
                } else {
                    "CSS".into()
                }
            } else if rels.contains("canonical") {
                "HTML Canonical".into()
            } else if rels.contains("alternate") {
                "HTML Hreflang".into()
            } else if rels.contains("next") || rels.contains("prev") || rels.contains("previous") {
                "HTML Rel Next".into()
            } else if rels.contains("amphtml") {
                "AMPHTML".into()
            } else {
                "Misc".into()
            },
            follow: true,
            in_head,
            position: if in_head {
                "head".into()
            } else {
                "body".into()
            },
            ..Default::default()
        };
        ex.links.push(link);
    }

    // anchors
    for el in doc.select(&S_A) {
        let href = attr(&el, "href").unwrap_or_default();
        let rel = attr(&el, "rel");
        let target = attr(&el, "target");
        // `attr` trims and drops empty values, so an `href=""` also lands here.
        if href.is_empty() {
            ex.empty_anchor_tags += 1;
        }
        let anchor_text = text_of(&el);
        let img_alt = el
            .select(&sel("img[alt]"))
            .next()
            .and_then(|img| attr(&img, "alt"));
        let js = href.to_ascii_lowercase().starts_with("javascript:");
        if js {
            ex.has_js_links = true;
        }
        let link_type = if href.ends_with(".pdf") {
            "PDF".to_string()
        } else {
            "Hyperlink".to_string()
        };
        ex.links.push(ExtractedLink {
            to: href,
            link_type,
            anchor: if anchor_text.is_empty() {
                None
            } else {
                Some(anchor_text)
            },
            alt: img_alt,
            rel: rel.clone(),
            target: target.clone(),
            follow: !is_nofollow(rel.as_deref()),
            in_head: false,
            is_javascript: js,
            position: "body".into(),
            ..Default::default()
        });
    }

    // A script that assigns `location.href` redirects the page; an inline handler on an
    // element does not, so only <script> bodies are considered here.
    for el in doc.select(&S_SCRIPT_INLINE) {
        let code = el.inner_html();
        if code.to_ascii_lowercase().contains("location") {
            if let Some(url) = find_url_in_js(&code) {
                ex.js_redirect = Some(url);
                break;
            }
        }
    }

    // uncrawlable links (onclick, data-href, routerLink...)
    for el in doc.select(&S_UNCRAWLABLE) {
        for (k, v) in el.value().attrs() {
            let kl = k.to_ascii_lowercase();
            if kl == "onclick" {
                if let Some(url) = find_url_in_js(v) {
                    ex.has_js_links = true;
                    ex.links.push(ExtractedLink {
                        to: url,
                        link_type: "Uncrawlable".into(),
                        is_javascript: true,
                        ..Default::default()
                    });
                }
            } else if (kl == "routerlink"
                || kl == "data-href"
                || kl == "data-url"
                || kl == "data-link")
                && (v.starts_with('/') || v.starts_with("http"))
            {
                ex.has_js_links = true;
                ex.links.push(ExtractedLink {
                    to: v.to_string(),
                    link_type: "Uncrawlable".into(),
                    is_javascript: true,
                    ..Default::default()
                });
            }
        }
    }

    // anchors with no href attribute at all are not links, but the Spider counts them
    for el in doc.select(&S_A_NO_HREF) {
        let _ = &el;
        ex.empty_anchor_tags += 1;
    }

    // images
    for el in doc.select(&S_IMG) {
        let src = attr(&el, "src").unwrap_or_default();
        // keep the attribute present-but-empty distinction the Images tab reports
        let alt = el.value().attr("alt").map(|a| a.trim().to_string());
        let title = el.value().attr("title").map(|t| t.trim().to_string());
        let width = attr(&el, "width").and_then(|w| parse_dimension(&w));
        let height = attr(&el, "height").and_then(|h| parse_dimension(&h));
        if src.is_empty() && alt.is_none() {
            continue;
        }
        ex.images_count += 1;
        ex.images.push(ImageRow {
            src: src.clone(),
            alt: alt.clone(),
            title,
            width,
            height,
            ..Default::default()
        });
        if !src.is_empty() {
            ex.links.push(ExtractedLink {
                to: src,
                link_type: "Image".into(),
                alt,
                follow: true,
                position: "body".into(),
                ..Default::default()
            });
        }
        if let Some(srcset) = attr(&el, "srcset") {
            for cand in srcset_candidates(&srcset, read_srcset) {
                ex.images.push(ImageRow {
                    src: cand.clone(),
                    from_srcset: true,
                    ..Default::default()
                });
                ex.links.push(ExtractedLink {
                    to: cand,
                    link_type: "Image".into(),
                    follow: true,
                    position: "body".into(),
                    ..Default::default()
                });
            }
        }
    }
    for el in doc.select(&S_SOURCE) {
        if let Some(srcset) = attr(&el, "srcset") {
            for cand in srcset_candidates(&srcset, read_srcset) {
                ex.images.push(ImageRow {
                    src: cand.clone(),
                    from_srcset: true,
                    ..Default::default()
                });
                ex.links.push(ExtractedLink {
                    to: cand,
                    link_type: "Image".into(),
                    follow: true,
                    position: "body".into(),
                    ..Default::default()
                });
            }
        }
    }

    // scripts, css, fonts, media, iframes, embeds
    for el in doc.select(&S_SCRIPT) {
        ex.js_count += 1;
        let src = attr(&el, "src").unwrap_or_default();
        let mut js_follow = true;
        if let Some(existing) = ex
            .links
            .iter_mut()
            .find(|l| l.link_type == "JavaScript" && l.to == src)
        {
            existing.follow = true;
            js_follow = false;
        }
        let _ = js_follow;
        ex.links.push(ExtractedLink {
            to: src,
            link_type: "JavaScript".into(),
            follow: true,
            position: "body".into(),
            ..Default::default()
        });
    }
    for el in doc.select(&S_CSS) {
        ex.css_count += 1;
        if let Some(href) = attr(&el, "href") {
            ex.links.push(ExtractedLink {
                to: href,
                link_type: "CSS".into(),
                follow: true,
                position: "head".into(),
                ..Default::default()
            });
        }
    }
    for el in doc.select(&S_FONT) {
        if let Some(href) = attr(&el, "href") {
            ex.links.push(ExtractedLink {
                to: href,
                link_type: "Font".into(),
                follow: true,
                position: "head".into(),
                ..Default::default()
            });
        }
    }
    for el in doc.select(&S_VIDEO_AUDIO) {
        if let Some(src) = attr(&el, "src") {
            // The Spider records `Video` and `Audio` as separate link types; `Media` is not one
            // of the 31 the distribution declares, so an export filtered by type never matched.
            let kind = if el.value().name() == "video" {
                "Video"
            } else {
                "Audio"
            };
            ex.links.push(ExtractedLink {
                to: src,
                link_type: kind.into(),
                follow: true,
                position: "body".into(),
                ..Default::default()
            });
        }
    }
    for el in doc.select(&S_IFRAME) {
        ex.iframe_count += 1;
        match attr(&el, "title") {
            Some(title) if !title.trim().is_empty() => ex.iframe_titles.push(title),
            _ => {
                ex.iframes_missing_title += 1;
                ex.iframe_titles.push(String::new());
            }
        }
        if let Some(src) = attr(&el, "src") {
            ex.links.push(ExtractedLink {
                to: src,
                link_type: "Iframe".into(),
                follow: true,
                position: "body".into(),
                ..Default::default()
            });
        }
    }
    for el in doc.select(&S_EMBED) {
        if let Some(src) = attr(&el, "src") {
            ex.links.push(ExtractedLink {
                to: src,
                link_type: "SWF".into(),
                follow: true,
                position: "body".into(),
                ..Default::default()
            });
        }
    }

    // forms
    for el in doc.select(&S_FORM) {
        let action = attr(&el, "action").unwrap_or_default();
        let method = attr(&el, "method").unwrap_or_else(|| "get".into());
        let insecure = action.to_ascii_lowercase().starts_with("http://");
        let has_password = el.select(&sel("input[type='password']")).next().is_some();
        let inputs = el.select(&sel("input, select, textarea")).count() as u32;
        if insecure {
            ex.insecure_form_url = true;
        }
        ex.forms.push(FormInfo {
            action,
            method,
            insecure,
            has_password,
            inputs,
        });
    }

    // HTML structure, doctype, AMP signals, objects and background images
    ex.doctype_ok = html
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("<!doctype html");
    ex.has_meta_charset = doc.select(&sel("meta[charset]")).next().is_some()
        || doc
            .select(&sel("meta[http-equiv='content-type'][content*='charset']"))
            .next()
            .is_some();
    ex.has_amp_script = doc
        .select(&sel("script[src*='cdn.ampproject.org/v0.js']"))
        .next()
        .is_some();
    ex.has_amp_boilerplate = html.contains("amp-boilerplate");
    ex.has_object_embed = doc.select(&sel("object, embed")).next().is_some();
    // "Background Images" is a filter on the image URL, so the addresses matter, not the count.
    //
    // Only `background` / `background-image` declarations count. A stylesheet's `url()` is also
    // used by `@font-face src`, `cursor`, `list-style-image` and `mask`; taking every `url(...)`
    // put a font file in the Images tab and flagged it as a background image.
    let mut seen_bg: std::collections::BTreeSet<String> = Default::default();
    let mut background_declarations: u32 = 0;
    for el in doc.select(&sel("[style]")) {
        if let Some(style) = el.value().attr("style") {
            let urls = css_background_urls(style);
            if !urls.is_empty() {
                background_declarations += 1;
            }
            for url in urls {
                seen_bg.insert(url);
            }
        }
    }
    for el in doc.select(&sel("style")) {
        let urls = css_background_urls(&el.inner_html());
        if !urls.is_empty() {
            background_declarations += 1;
        }
        for url in urls {
            seen_bg.insert(url);
        }
    }
    ex.background_images = background_declarations;
    ex.background_image_urls = seen_bg.into_iter().collect();
    // A background image is requested like any other image, so it is an image link. Without this
    // the URL was never fetched, and `Background Images` - a filter on the resource - had no
    // resource to select. `crawlImages`/`storeImages` gate it through the normal "Image" arm.
    for url in &ex.background_image_urls {
        ex.links.push(ExtractedLink {
            to: url.clone(),
            link_type: "Image".into(),
            follow: true,
            position: "body".into(),
            ..Default::default()
        });
    }
    for tag in [
        "img", "video", "audio", "iframe", "form", "object", "embed", "frame", "frameset", "applet",
    ] {
        if doc.select(&sel(tag)).next().is_some() {
            ex.amp_disallowed.push(tag.to_string());
        }
    }
    for el in doc.select(&sel("style")) {
        let attr = el.value().attr("amp-custom");
        if attr.is_none() {
            ex.amp_disallowed.push("style".to_string());
            break;
        }
    }
    ex.head_count = doc.select(&S_HEAD).count() as u32;
    ex.body_count = doc.select(&S_BODY).count() as u32;
    // The parser reorders `<body>…</body><head>…</head>` into a valid tree, so the DOM can
    // never report that the head was not the first element. Compare the served markup.
    {
        let lower = html.to_ascii_lowercase();
        if let (Some(head_at), Some(body_at)) = (lower.find("<head"), lower.find("<body")) {
            ex.head_not_first = body_at < head_at;
            ex.body_before_html = body_at < head_at;
        } else if let Some(body_at) = lower.find("<body") {
            // body present, head absent entirely: not "head not first", just missing
            let _ = body_at;
        }
    }
    // Validate the *served* head, not the parsed one: the HTML parser relocates invalid
    // children (a <div> inside <head> is moved into <body>), so the DOM cannot report it.
    if let Some(head_html) = raw_head_inner(html) {
        for tag in [
            "div", "p", "span", "img", "h1", "h2", "a", "ul", "ol", "table", "section",
        ] {
            if head_html.contains(&format!("<{tag}"))
                && !ex.invalid_head_elements.iter().any(|t| t == tag)
            {
                ex.invalid_head_elements.push(tag.to_string());
            }
        }
    }

    for head in doc.select(&S_HEAD) {
        for child in head.children() {
            if let Some(c) = scraper::ElementRef::wrap(child) {
                let name = c.value().name();
                let allowed = matches!(
                    name,
                    "title"
                        | "meta"
                        | "link"
                        | "base"
                        | "style"
                        | "script"
                        | "noscript"
                        | "template"
                        | "html"
                );
                if !allowed && !ex.invalid_head_elements.contains(&name.to_string()) {
                    ex.invalid_head_elements.push(name.to_string());
                }
            }
        }
    }
    if let Some(html_el) = doc.select(&S_HTML).next() {
        ex.html_lang = attr(&html_el, "lang");
        ex.html_amp_attr = html_el
            .value()
            .attrs()
            .any(|(k, _)| k == "amp" || k == "⚡");
    }
    for el in doc.select(&S_ID) {
        if let Some(id) = attr(&el, "id") {
            ex.bookmarks.push(id);
        }
    }

    // structured data: `extractJsonLd`, `extractMicrodata` and `extractRdfa` each decide
    // whether their own format is read.
    if cfg.extract_json_ld {
        for el in doc.select(&S_JSON_LD) {
            let raw = el.text().collect::<String>();
            ex.structured_data_raw.push(raw.clone());
            match serde_json::from_str::<serde_json::Value>(&raw) {
                Ok(val) => collect_sd_types(&val, &mut ex.structured_data_types),
                Err(_) => ex.sd_parse_errors += 1,
            }
        }
    }
    if cfg.extract_microdata {
        for el in doc.select(&S_ITEMTYPE) {
            if let Some(t) = attr(&el, "itemtype") {
                push_sd_type(&t, &mut ex.structured_data_types);
                // properties are `itemprop` on the item or its descendants
                let mut props: Vec<String> = Vec::new();
                if let Some(p) = attr(&el, "itemprop") {
                    props.push(p);
                }
                for child in el.select(&sel("[itemprop]")) {
                    if let Some(p) = attr(&child, "itemprop") {
                        if !props.contains(&p) {
                            props.push(p);
                        }
                    }
                }
                ex.microdata.push((t, props));
            }
        }
    }
    if cfg.extract_rdfa {
        for el in doc.select(&S_TYPEOF) {
            if let Some(t) = attr(&el, "typeof") {
                ex.sd_rdfa = true;
                push_sd_type(&t, &mut ex.structured_data_types);
            }
        }
    }
    ex.structured_data_types.sort();
    ex.structured_data_types.dedup();
    ex.sd_google_features = ex
        .structured_data_types
        .iter()
        .filter_map(|t| google_feature(t))
        .map(|s| s.to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    // Social images are fetched like any other image: the social tab reports their status,
    // size, dimensions and MIME type, none of which exist until the crawler has them.
    for image in ex
        .social
        .og_image
        .iter()
        .chain(ex.social.twitter_image.iter())
    {
        if image.trim().is_empty() {
            continue;
        }
        if !ex
            .links
            .iter()
            .any(|l| &l.to == image && l.link_type == "Image")
        {
            ex.links.push(ExtractedLink {
                to: image.clone(),
                link_type: "Image".into(),
                follow: true,
                position: "head".into(),
                ..Default::default()
            });
        }
    }

    // security / mixed content / protocol relative
    for link in &ex.links {
        if link.to.starts_with("//") {
            ex.protocol_relative += 1;
        }
    }
    let page_url = base_url.clone();
    let mut unreachable: Vec<usize> = Vec::new();
    for (index, link) in ex.links.iter_mut().enumerate() {
        // `normalize` drops the fragment; keep it so broken-bookmark can be checked.
        if let Some((_, frag)) = link.to.split_once('#') {
            if !frag.is_empty() {
                link.fragment = Some(frag.to_string());
            }
        }
        let resolved = urls::resolve(&page_url, &link.to, true);
        if let Some(resolved) = resolved.as_ref() {
            link.is_internal = resolved.host_str() == page_url.host_str();
            if page_is_https && resolved.scheme() == "http" {
                ex.mixed_content = true;
            }
            let normalised = urls::normalize(resolved);
            // `crawlFragmentIdentifiers`: keeping the fragment makes `page#a` and `page#b`
            // separate URLs, so each is crawled and listed on its own. AJAX `#!` URLs keep
            // theirs either way.
            link.to = match resolved.fragment() {
                Some(frag)
                    if !frag.is_empty()
                        && (cfg.crawl_fragment_identifiers || frag.starts_with('!')) =>
                {
                    format!("{normalised}#{frag}")
                }
                _ => normalised,
            };
        } else if !link.to.trim().is_empty()
            && (urls::has_non_crawlable_scheme(&link.to) || !cfg.crawl_invalid_links)
        {
            // `crawlInvalidLinks`: "Crawls links that are not valid URLs, such as
            // hppt://example.com, as written, rather than dropping them. A link with a known
            // non-HTTP scheme such as tel: is dropped either way." Off therefore drops both.
            unreachable.push(index);
            continue;
        }
        if link.link_type == "Hyperlink"
            && link.target.as_deref() == Some("_blank")
            && !link.is_internal
            && !link
                .rel
                .as_deref()
                .map(|r| {
                    let r = r.to_ascii_lowercase();
                    r.contains("noopener") || r.contains("noreferrer")
                })
                .unwrap_or(false)
        {
            ex.unsafe_cross_origin_links += 1;
        }
    }
    for index in unreachable.into_iter().rev() {
        ex.links.remove(index);
    }

    // visible text
    ex.text = visible_text_with(html, cfg.include_hidden_content);
    ex.text_len = ex.text.len();
    ex
}

/// Every `url(...)` target in a CSS fragment, with quotes and whitespace trimmed.
/// The `url(...)` targets of `background` / `background-image` declarations only.
///
/// The declaration decides, not the presence of a `url()`: `@font-face src:url(font.woff2)` is a
/// font, `cursor:url(x.cur)` a pointer and `list-style-image:url(bullet.png)` a marker. Reading
/// every `url(...)` as a background image put those in the Images tab and tagged them as
/// Background Images.
fn css_background_urls(css: &str) -> Vec<String> {
    let lower = css.to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i + "background".len() <= b.len() {
        let Some(pos) = lower[i..].find("background") else {
            break;
        };
        let at = i + pos;
        // A declaration begins after `{`, `;`, `}` or at the start of an inline style value.
        let mut prev = at;
        while prev > 0 && b[prev - 1].is_ascii_whitespace() {
            prev -= 1;
        }
        if prev > 0 && !matches!(b[prev - 1], b'{' | b';' | b'}') {
            i = at + "background".len();
            continue;
        }
        let mut j = at + "background".len();
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if lower[j..].starts_with("-image") {
            j += "-image".len();
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
        }
        if j >= b.len() || b[j] != b':' {
            // `background-color`, `background-repeat` and friends name no URL.
            i = at + "background".len();
            continue;
        }
        let value_start = j + 1;
        // The value ends at `;` or `}` outside parentheses, so `url(data:image/png;base64,..)`
        // is not cut in half.
        let mut k = value_start;
        let mut depth = 0i32;
        while k < b.len() {
            match b[k] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                b';' | b'}' if depth <= 0 => break,
                _ => {}
            }
            k += 1;
        }
        for url in css_urls(&css[value_start..k]) {
            if !out.contains(&url) {
                out.push(url);
            }
        }
        i = k.max(at + "background".len());
    }
    out
}

fn css_urls(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = css.to_ascii_lowercase();
    let mut from = 0usize;
    while let Some(pos) = lower[from..].find("url(") {
        let start = from + pos + 4;
        let Some(end) = lower[start..].find(')') else {
            break;
        };
        let raw = css[start..start + end].trim();
        let raw = raw.trim_matches(|c| c == '\'' || c == '"').trim();
        if !raw.is_empty() {
            out.push(raw.to_string());
        }
        from = start + end;
    }
    out
}

/// Number of `<tag` openings in already-lowercased markup.
fn count_open_tags(lower: &str, tag: &str) -> u32 {
    let needle = format!("<{tag}");
    let mut count = 0u32;
    let mut from = 0usize;
    while let Some(pos) = lower[from..].find(&needle) {
        let after = lower.as_bytes().get(from + pos + needle.len()).copied();
        // `<header` must not count as `<head`
        if matches!(
            after,
            None | Some(b'>') | Some(b' ') | Some(b'/') | Some(b'\t') | Some(b'\n')
        ) {
            count += 1;
        }
        from += pos + needle.len();
    }
    count
}

/// The raw text between `<head>` and `</head>` in the served markup, lowercased.
fn raw_head_inner(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<head")?;
    let open_end = lower[start..].find('>')? + start + 1;
    let close = lower[open_end..].find("</head>")? + open_end;
    Some(lower[open_end..close].to_string())
}

fn parse_dimension(v: &str) -> Option<u32> {
    let cleaned: String = v.chars().take_while(|c| c.is_ascii_digit()).collect();
    cleaned.parse::<u32>().ok()
}

/// Pull a URL out of an inline handler such as `location.href='x'`, `location.href="x"`
/// or the unquoted `location.href=x` form.
fn find_url_in_js(js: &str) -> Option<String> {
    let lower = js.to_ascii_lowercase();
    for marker in [
        "location.href",
        "location.assign",
        "window.location",
        "location.replace",
    ] {
        let Some(pos) = lower.find(marker) else {
            continue;
        };
        let rest = js[pos + marker.len()..].trim_start();
        // skip `=` or `(` before the target
        let rest = rest
            .trim_start_matches('=')
            .trim_start()
            .trim_start_matches('(');
        let rest = rest.trim_start();
        if let Some(q) = rest.chars().next().filter(|c| *c == '\'' || *c == '"') {
            if let Some(end) = rest[1..].find(q) {
                return Some(rest[1..1 + end].to_string());
            }
        }
        // unquoted: read until a delimiter
        let unquoted: String = rest
            .chars()
            .take_while(|c| !matches!(c, ';' | ')' | ' ' | '\n' | '\'' | '"' | '>'))
            .collect();
        if !unquoted.is_empty() && unquoted.len() > 1 {
            return Some(unquoted);
        }
    }
    None
}

fn push_sd_type(t: &str, out: &mut Vec<String>) {
    let name = t
        .trim()
        .trim_start_matches("https://schema.org/")
        .trim_start_matches("http://schema.org/")
        .trim_start_matches("http://data-vocabulary.org/")
        .trim_start_matches("https://")
        .to_string();
    if !name.is_empty() && !out.contains(&name) {
        out.push(name);
    }
}

fn collect_sd_types(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                if k == "@type" {
                    match v {
                        serde_json::Value::String(s) => push_sd_type(s, out),
                        serde_json::Value::Array(a) => {
                            for item in a {
                                if let Some(s) = item.as_str() {
                                    push_sd_type(s, out);
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    collect_sd_types(v, out);
                }
            }
        }
        serde_json::Value::Array(a) => {
            for item in a {
                collect_sd_types(item, out);
            }
        }
        _ => {}
    }
}

/// Google rich result features, as the Spider's "Structured Data > Google Features".
pub fn google_feature(schema_type: &str) -> Option<&'static str> {
    Some(match schema_type {
        "Article" | "NewsArticle" | "BlogPosting" => "Articles",
        "BreadcrumbList" => "Breadcrumbs",
        "Carousel" | "ItemList" => "Carousels",
        "Course" | "CourseInstance" => "Course Info",
        "Dataset" => "Dataset",
        "DiscussionForumPosting" => "Discussion Forum",
        "Event" => "Events",
        "FAQPage" => "FAQ",
        "HowTo" => "How-to",
        "ImageObject" => "Image Metadata",
        "JobPosting" => "Job Posting",
        "LocalBusiness" | "Restaurant" | "Store" => "Local Business",
        "Logo" | "Organization" => "Logo",
        "Movie" | "MovieCarousel" => "Movie",
        "Product" | "Offer" | "AggregateOffer" => "Product Snippets",
        "ProfilePage" | "Person" => "Profile Page",
        "QAPage" => "Q&A",
        "Recipe" => "Recipes",
        "Review" | "AggregateRating" => "Review Snippet",
        "SoftwareApplication" | "MobileApplication" | "WebApplication" => "Software App",
        "SpeakableSpecification" => "Speakable",
        "SpecialAnnouncement" => "Special Announcement",
        "VideoObject" => "Videos",
        "WebSite" | "SearchAction" => "Sitelinks Searchbox",
        "EducationOccupationalCredential" | "EducationalOccupationalProgram" => "Education",
        "VacationRental" => "Vacation Rental",
        _ => return None,
    })
}

/// Character counts and pixel widths for SEO elements, kept together for the reports.
pub fn element_stats(ex: &Extraction) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if let Some(t) = ex.titles.first() {
        m.insert("title".into(), t.clone());
        m.insert("titleLength".into(), t.chars().count().to_string());
        m.insert("titlePixels".into(), urls::title_pixel_width(t).to_string());
    }
    if let Some(d) = ex.meta_descriptions.first() {
        m.insert("description".into(), d.clone());
        m.insert("descriptionLength".into(), d.chars().count().to_string());
        m.insert(
            "descriptionPixels".into(),
            urls::description_pixel_width(d).to_string(),
        );
    }
    m.insert(
        "wordCount".into(),
        content::word_count(&ex.text).to_string(),
    );
    m
}

impl Extraction {
    pub fn set_js(&mut self, js: JsInfo) {
        self.js = Some(js);
    }
}
