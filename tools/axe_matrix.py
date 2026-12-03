"""Build one page per axe rule, so each rule can be proven to fire on its own.

The markup fragments below are the minimal violation for each rule, derived from the rule id
and its description in spec/axe_rules.json. The harness then runs the real axe in Chrome and
reports which rules fired, which is the only honest way to prove an accessibility filter.
"""
import json, os, sys

# Read the spec relative to this file so the generator works from any working directory.
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
rules = json.load(open(os.path.join(ROOT, 'spec', 'axe_rules.json')))


NO_TITLE = ('<!doctype html><html lang="en"><head><meta charset="utf-8">'
            '<meta name="viewport" content="width=device-width"></head>'
            '<body><main><h1>p</h1><p>text</p></main></body></html>')
AAA_CONTRAST = ('<!doctype html><html lang="en"><head><meta charset="utf-8"><title>aaa</title>'
                '<meta name="viewport" content="width=device-width"></head><body><main><h1>p</h1>'
                '<p style="color:#6b6b6b;background-color:#ffffff;font-size:32px;font-weight:700">'
                'Large bold grey text on white sits between 4.5 and 7 to 1</p></main></body></html>')
SKIP_LINK_BAD = ('<!doctype html><html lang="en"><head><meta charset="utf-8"><title>skip</title>'
                 '<meta name="viewport" content="width=device-width"></head><body>'
                 '<a href="#content">Go to content</a>'
                 '<div id="content"><p>text without any landmark</p></div></body></html>')
NO_LANG = ('<!doctype html><html><head><meta charset="utf-8"><title>no lang</title>'
           '<meta name="viewport" content="width=device-width"></head>'
           '<body><main><h1>p</h1></main></body></html>')
META_REFRESH_SLOW = ('<!doctype html><html lang="en"><head><meta charset="utf-8">'
                     '<title>refresh</title><meta http-equiv="refresh" content="30">'
                     '<meta name="viewport" content="width=device-width"></head>'
                     '<body><main><h1>p</h1></main></body></html>')

LANG_INVALID = ('<!doctype html><html lang="zz-ZZ"><head><meta charset="utf-8">'
                '<title>invalid lang</title></head><body><main><h1>p</h1></main></body></html>')
LANG_MISMATCH = ('<!doctype html><html lang="en" xml:lang="fr"><head><meta charset="utf-8">'
                 '<title>lang mismatch</title></head><body><main><h1>p</h1></main></body></html>')
VALID_LANG = ('<!doctype html><html lang="en"><head><meta charset="utf-8">'
              '<title>valid lang</title></head><body><main><h1>p</h1>'
              '<p lang="zz">invalid language tag</p></main></body></html>')
BODY_HIDDEN = ('<!doctype html><html lang="en"><head><meta charset="utf-8">'
               '<title>hidden body</title></head><body aria-hidden="true">'
               '<main><h1>p</h1></main></body></html>')

# Minimal violation markup per rule id. Anything not listed gets a generic page that simply
# omits lang, title and main landmark, which trips several structural rules.
FRAGMENTS = {
 "aria-input-field-name": '<div role="combobox" aria-expanded="false"></div>',
 "aria-meter-name": '<div role="meter" aria-valuenow="5"></div>',
 "aria-progressbar-name": '<div role="progressbar" aria-valuenow="5"></div>',
 "aria-toggle-field-name": '<div role="checkbox" aria-checked="false"></div>',
 "aria-command-name": '<div role="button"></div>',
 "aria-dialog-name": '<div role="dialog"></div>',
 "aria-treeitem-name": '<div role="treeitem"></div>',
 "button-name": '<button></button>',
 "image-alt": '<img src="x.png">',
 "input-image-alt": '<input type="image" src="x.png">',
 "area-alt": '<map name="m"><area href="/x"></map><img src="x.png" usemap="#m" alt="a">',
 "object-alt": '<object data="x.png"></object>',
 "frame-title": '<iframe src="other.html"></iframe>',
 "frame-title-unique": '<iframe src="other.html" title="same"></iframe><iframe src="other.html" title="same"></iframe>',
 "label": '<input type="text">',
 "form-field-multiple-labels": '<label for="a">A</label><label for="a">B</label><input id="a">',
 "select-name": '<select></select>',
 "empty-heading": '<h2></h2>',
 "heading-order": '<h1>t</h1><h4>skipped</h4>',
 "page-has-heading-one": '<h2>no h1</h2>',
 "html-has-lang": '<p>no lang</p>',
 "html-lang-valid": '',
 "document-title": '',
 "landmark-one-main": '<div>no main</div>',
 "region": '<div>outside a landmark</div>',
 "marquee": '<marquee>x</marquee>',
 "blink": '<blink>x</blink>',
 "meta-refresh": '',
 "meta-viewport": '',
 "meta-viewport-large": '',
 "color-contrast": '<p style="color:#bbb">low contrast text</p>',
 "color-contrast-enhanced": '<p style="color:#ccc">low contrast text</p>',
 "link-name": '<a href="/x"></a>',
 "link-in-text-block": '<p>text <a href="/x" style="color:#333">link</a></p>',
 "duplicate-id": '<div id="dup"></div><div id="dup"></div>',
 "duplicate-id-active": '<button id="d"></button><button id="d"></button>',
 "duplicate-id-aria": '<div id="d" role="button" aria-label="x"></div><span id="d"></span>',
 "tabindex": '<div tabindex="3">x</div>',
 "accesskeys": '<a href="/x" accesskey="a">x</a><a href="/y" accesskey="a">y</a>',
 "aria-allowed-attr": '<div role="button" aria-checked="true">x</div>',
 "aria-allowed-role": '<h1 role="button">x</h1>',
 "aria-braille-equivalent": '<div role="img" aria-label="x"></div>',
 "aria-conditional-attr": '<div role="checkbox" aria-checked="true" aria-required="true"></div>',
 "aria-deprecated-role": '<div role="dir">x</div>',
 "aria-hidden-body": '',
 "aria-hidden-focus": '<div aria-hidden="true"><button>x</button></div>',
 "aria-prohibited-attr": '<div role="caption" aria-label="x">y</div>',
 "aria-required-attr": '<div role="checkbox"></div>',
 "aria-required-children": '<div role="list"><div role="listitem">x</div></div><div role="list"><span>x</span></div>',
 "aria-required-parent": '<div role="listitem">x</div>',
 "aria-roles": '<div role="nonsense">x</div>',
 "aria-valid-attr-value": '<div role="checkbox" aria-checked="maybe"></div>',
 "aria-valid-attr": '<div aria-nonsense="x">y</div>',
 "aria-text": '<div role="text">x</div>',
 "aria-tooltip-name": '<div role="tooltip"></div>',
 "definition-list": '<dl><div>x</div></dl>',
 "dlitem": '<dl><dt>t</dt><div>x</div></dl>',
 "list": '<ul><div>x</div></ul>',
 "listitem": '<ul><div>x</div></ul>',
 "td-headers-attr": '<table><tr><th headers="nope">h</th></tr><tr><td>x</td></tr></table>',
 "th-has-data-cells": '<table><tr><th>h</th></tr></table>',
 "scope-attr-valid": '<table><tr><th scope="bogus">h</th></tr><tr><td>x</td></tr></table>',
 "table-fake-caption": '<table><caption>x</caption><tr><td>y</td></tr></table>',
 "td-has-header": '<table><tr><td>x</td></tr></table>',
 "audio-caption": '<audio controls src="a.mp3"></audio>',
 "video-caption": '<video controls src="v.mp4"></video>',
 "no-autoplay-audio": '<audio autoplay src="a.mp3"></audio>',
 "server-side-image-map": '<img src="x.png" ismap alt="a">',
 "nested-interactive": '<button><a href="/x">x</a></button>',
 "presentation-role-conflict": '<img src="x.png" role="presentation" alt="x" tabindex="0">',
 "scrollable-region-focusable": '<div style="height:40px;overflow:auto"><p>a<br>b<br>c<br>d<br>e</p></div>',
 "target-size": '<a href="/a" style="display:inline-block;width:8px;height:8px">a</a>',
 "autocomplete-valid": '<input autocomplete="nope">',
 "avoid-inline-spacing": '<p style="line-height:1px">x</p>',
 "css-orientation-lock": '<p>x</p>',
 "focus-order-semantics": '<div tabindex="0">x</div>',
 "hidden-content": '<p>x</p>',
 "identical-links-same-purpose": '<a href="/a">same</a><a href="/b">same</a>',
 "image-redundant-alt": '<p>Product</p><img src="x.png" alt="Product">',
 "label-content-name-mismatch": '<button aria-label="different">visible</button>',
 "link-in-text-block": '<p>text <a href="/x" style="color:#333">link</a></p>',
 "summary-name": '<details><summary></summary><p>x</p></details>',
 "landmark-banner-is-top-level": '<main><header>x</header></main>',
 "landmark-contentinfo-is-top-level": '<main><footer>x</footer></main>',
 "landmark-main-is-top-level": '<main><main>x</main></main>',
 "landmark-no-duplicate-banner": '<header>x</header><header>y</header>',
 "landmark-no-duplicate-contentinfo": '<footer>x</footer><footer>y</footer>',
 "landmark-no-duplicate-main": '<main>x</main><main>y</main>',
 "landmark-unique": '<aside aria-label="a">x</aside><aside aria-label="a">y</aside>',
 "aria-hidden-body": '',
 "bypass": '',
 "skip-link": '',
 "document-title": '',
 "html-xml-lang-mismatch": '',
 "meta-refresh-no-exceptions": '',
 "no-autoplay-audio": '<audio autoplay src="a.mp3"></audio>',
 "p-as-heading": '<p style="font-weight:bold;font-size:2em">fake heading</p>',
 "empty-table-header": '<table><tr><th></th></tr><tr><td>x</td></tr></table>',
 "aria-allowed-attr": '<div role="button" aria-checked="true">x</div>',
 "aria-braille-equivalent": '<div role="img" aria-label="x"></div>',
 "aria-conditional-attr": '<div role="checkbox" aria-checked="true" aria-required="true"></div>',
 "aria-deprecated-role": '<div role="dir">x</div>',
 "aria-prohibited-attr": '<div role="caption" aria-label="x">y</div>',
 "aria-roledescription": '<div role="button" aria-roledescription="x"></div>',
 "aria-errormessage": '<input aria-errormessage="nope">',
 "aria-hidden-focus": '<div aria-hidden="true"><button>x</button></div>',
 "aria-input-field-name": '<div role="combobox" aria-expanded="false"></div>',
}

out = sys.argv[1] if len(sys.argv) > 1 else '/tmp/axematrix'
os.makedirs(out, exist_ok=True)
open(os.path.join(out, 'x.png'), 'wb').write(b'\x89PNG\r\n\x1a\n')
open(os.path.join(out, 'other.html'), 'w').write(
    '<!doctype html><html lang="en"><head><title>frame</title></head>'
    '<body><main><h1>f</h1></main></body></html>')
open(os.path.join(out, 'focusframe.html'), 'w').write(
    '<!doctype html><html lang="en"><head><title>focusable</title></head>'
    '<body><a href="/x">focusable link</a></body></html>')
open(os.path.join(out, 'long.mp3'), 'wb').write(b'ID3' + b'\x00' * 4096)
open(os.path.join(out, 'focus.html'), 'w').write(
    '<!doctype html><html lang="en"><head><title>focusable frame</title></head>'
    '<body><main><h1>f</h1><button>inside</button></main></body></html>')
open(os.path.join(out, 'a.mp3'), 'wb').write(b'ID3')
open(os.path.join(out, 'v.mp4'), 'wb').write(b'\x00\x00\x00\x18ftypmp42')

# Per-rule overrides. `head` replaces the default head, `body` replaces the default body,
# `doc` replaces the whole document. A rule that needs a *valid* document with one defect
# uses `doc`; a rule that needs a missing document feature uses `head` (empty).
OVERRIDES = {
    "meta-viewport": {"head": '<meta name="viewport" content="user-scalable=no">'},
    "meta-viewport-large": {"head": '<meta name="viewport" content="maximum-scale=1.0">'},
    "html-lang-valid": {"doc": LANG_INVALID},
    "html-xml-lang-mismatch": {"doc": LANG_MISMATCH},
    "meta-refresh": {"head": '<meta http-equiv="refresh" content="0;url=/other.html">'},
    "meta-refresh-no-exceptions": {"head": '<meta http-equiv="refresh" content="5">'},
    "bypass": {"body": '<p>no landmarks and no skip link</p>'},
    "skip-link": {"body": '<p>content without a skip link</p>'},
    "aria-hidden-body": {"doc": BODY_HIDDEN},
    "aria-text": {"body": '<div role="text">text with <b>children</b></div>'},
    "aria-braille-equivalent": {"body": '<div role="img" aria-label="x"></div>'},
    "aria-conditional-attr": {"body": '<div role="checkbox" aria-checked="true" aria-required="true">x</div>'},
    "aria-prohibited-attr": {"body": '<div role="caption" aria-label="x">y</div>'},
    "aria-roledescription": {"body": '<div role="button" aria-roledescription="x">y</div>'},
    "aria-errormessage": {"body": '<input aria-errormessage="nope">'},
    "landmark-banner-is-top-level": {"body": '<main><header>banner inside main</header></main>'},
    "landmark-contentinfo-is-top-level": {"body": '<main><footer>contentinfo inside main</footer></main>'},
    "landmark-main-is-top-level": {"body": '<main><div role="main">nested main</div></main>'},
    "landmark-no-duplicate-banner": {"body": '<header>a</header><header>b</header>'},
    "landmark-no-duplicate-contentinfo": {"body": '<footer>a</footer><footer>b</footer>'},
    "landmark-no-duplicate-main": {"body": '<main>a</main><main>b</main>'},
    "landmark-unique": {"body": '<aside aria-label="a">x</aside><aside aria-label="a">y</aside>'},
    "server-side-image-map": {"body": '<img src="x.png" ismap alt="a">'},
    "frame-focusable-content": {"body": '<iframe src="other.html" title="f" tabindex="0"></iframe>'},
    "form-field-multiple-labels": {"body": '<label for="a">A</label><label for="a">B</label><input id="a">'},
    "table-duplicate-name": {"body": '<table><caption>Same</caption><tr><td summary="Same">x</td></tr></table>'},
    "link-in-text-block": {"body": '<p>text <a href="/x" style="color:#333;text-decoration:none">link</a></p>'},
    "identical-links-same-purpose": {"body": '<a href="/a">same</a><a href="/b">same</a>'},
    "avoid-inline-spacing": {"body": '<p style="line-height:1px !important">x</p>'},
    "summary-name": {"body": '<details><summary></summary><p>x</p></details>'},
    "empty-table-header": {"body": '<table><tr><th></th></tr><tr><td>x</td></tr></table>'},
    "p-as-heading": {"body": '<p style="font-weight:bold;font-size:2em">fake heading</p>'},
    "nested-interactive": {"body": '<button><a href="/x">x</a></button>'},
    "presentation-role-conflict": {"body": '<img src="x.png" role="presentation" alt="x" tabindex="0">'},
    "scrollable-region-focusable": {"body": '<div style="height:40px;overflow:auto"><p>a<br>b<br>c<br>d<br>e</p></div>'},
    "focus-order-semantics": {"body": '<div tabindex="0">x</div>'},
    "hidden-content": {"body": '<p>x</p>'},
    "css-orientation-lock": {"body": '<p>x</p>'},
    "label-content-name-mismatch": {"body": '<button aria-label="different">visible</button>'},
    "duplicate-id-aria": {"body": '<div id="d" role="button" aria-label="x"></div><span id="d"></span>'},
    "duplicate-id-active": {"body": '<button id="d"></button><button id="d"></button>'},
    "td-headers-attr": {"body": '<table><tr><th headers="nope">h</th></tr><tr><td>x</td></tr></table>'},
    "th-has-data-cells": {"body": '<table><tr><th>h</th></tr></table>'},
    "scope-attr-valid": {"body": '<table><tr><th scope="bogus">h</th></tr><tr><td>x</td></tr></table>'},
    "td-has-header": {"body": '<table><tr><td>x</td></tr></table>'},
    "definition-list": {"body": '<dl><div>x</div></dl>'},
    "dlitem": {"body": '<dl><dt>t</dt><div>x</div></dl>'},
    "list": {"body": '<ul><div>x</div></ul>'},
    "listitem": {"body": '<ul><div>x</div></ul>'},
    "audio-caption": {"body": '<audio controls src="a.mp3"></audio>'},
    "video-caption": {"body": '<video controls src="v.mp4"></video>'},
    "no-autoplay-audio": {"body": '<audio autoplay src="a.mp3"></audio>'},
    "accesskeys": {"body": '<a href="/x" accesskey="a">x</a><a href="/y" accesskey="a">y</a>'},
    "tabindex": {"body": '<div tabindex="3">x</div>'},
    "color-contrast": {"body": '<p style="color:#bbb">low contrast text</p>'},
    "color-contrast-enhanced": {"body": '<p style="color:#ccc">low contrast text</p>'},
    "target-size": {"body": '<a href="/a" style="display:inline-block;width:8px;height:8px">a</a>'},
    "autocomplete-valid": {"body": '<input autocomplete="nope">'},
}


# Second pass: rules that need a more precise violation than the first attempt produced.
OVERRIDES.update({
    "landmark-banner-is-top-level": {"body": '<main><div role="banner">inside main</div></main>'},
    "landmark-contentinfo-is-top-level": {"body": '<main><div role="contentinfo">x</div></main>'},
    "landmark-complementary-is-top-level": {"body": '<main><div role="complementary">x</div></main>'},
    "server-side-image-map": {"body": '<a href="/x"><img src="x.png" ismap alt="a"></a>'},
    "aria-text": {"body": '<div role="text">text <a href="/x">link</a></div>'},
    "link-in-text-block": {"body": '<p style="color:#333">text <a href="/x" style="color:#333;text-decoration:none">link</a></p>'},
    "table-duplicate-name": {"body": '<table summary="Same"><caption>Same</caption><tr><td>x</td></tr></table>'},
    "bypass": {"body": '<p><a href="/a">one</a> <a href="/b">two</a> and a lot of text so the page is substantial enough for the rule to run.</p>'},
    "frame-focusable-content": {"body": '<iframe src="focus.html" title="f" tabindex="0"></iframe>'},
    "svg-img-alt": {"body": '<svg role="img"></svg>'},
    "input-button-name": {"body": '<input type="button">'},
    "skip-link": {"body": '<p><a href="/a">one</a> content without any skip link at all.</p>'},
    "valid-lang": {"doc": VALID_LANG},
    "aria-deprecated-role": {"body": '<div role="directory">x</div>'},
    "listitem": {"body": '<div role="listitem">x</div>'},
    "image-redundant-alt": {"body": '<p>Product</p><img src="x.png" alt="Product">'},
    "role-img-alt": {"body": '<div role="img">x</div>'},
    "video-caption": {"body": '<video controls src="v.mp4"></video>'},
    "th-has-data-cells": {"body": '<table><tr><th>h</th></tr><tr><td></td></tr></table>'},
    "aria-prohibited-attr": {"body": '<div role="caption" aria-label="x">y</div>'},
    "meta-viewport-large": {"head": '<meta name="viewport" content="maximum-scale=1.0,width=device-width">'},
    "duplicate-id-aria": {"body": '<input aria-labelledby="d"><span id="d"></span><span id="d"></span>'},
    "dlitem": {"body": '<dl><div>x</div></dl>'},
    "no-autoplay-audio": {"body": '<audio autoplay src="a.mp3"></audio>'},
    "label-title-only": {"body": '<input type="text" title="only a title">'},
    "meta-refresh-no-exceptions": {"head": '<meta http-equiv="refresh" content="300">'},
    "aria-tab-name": {"body": '<div role="tablist"><div role="tab"></div></div>'},
    "color-contrast-enhanced": {"body": '<p style="color:#999">low contrast text for AAA</p>'},
    "identical-links-same-purpose": {"body": '<a href="/a">Read more</a><a href="/b">Read more</a>'},
    "avoid-inline-spacing": {"body": '<p style="letter-spacing:0.1em !important;word-spacing:0.2em !important">x</p>'},
    "form-field-multiple-labels": {"body": '<label for="a">A</label><label for="a">B</label><input id="a" type="text">'},
    "aria-conditional-attr": {"body": '<div role="checkbox" aria-checked="true" aria-pressed="true">x</div>'},
    "aria-braille-equivalent": {"body": '<button aria-label="x" aria-braillelabel="y">x</button>'},
    "frame-tested": {"body": '<iframe src="other.html" title="untested"></iframe>'},
})

# Third pass, written from the rule metadata inside vendor/axe.min.js so each page meets the
# rule's actual `selector`/`matches` precondition instead of a guess.
OVERRIDES.update({
    # selector: [aria-brailleroledescription], [aria-braillelabel]
    "aria-braille-equivalent": {"body": '<div role="img" aria-label="x" aria-braillelabel="y">x</div>'},
    # matches aria-allowed-attr-matches + conditional attr check
    "aria-conditional-attr": {"body": '<div role="checkbox" aria-checked="true" aria-required="false">x</div>'},
    # none:[aria-prohibited-attr] on an element whose role prohibits naming
    "aria-prohibited-attr": {"body": '<div role="paragraph" aria-label="x">y</div>'},
    # bypass-matches: page-level, no skip link and no heading-based bypass
    "bypass": {"body": '<div><a href="/a">one</a> <a href="/b">two</a></div>'},
    # enabled:false, AAA ratio 7:1
    "color-contrast-enhanced": {"body": '<p style="color:#8a8a8a;background:#fff">AAA contrast failure text</p>'},
    # selector dd/dt whose parent is not dl
    "dlitem": {"body": '<div><dt>term</dt><dd>def</dd></div>'},
    # duplicate-id-aria-matches: ids referenced by aria attributes, duplicated
    "duplicate-id-aria": {"body": '<input aria-labelledby="d"><span id="d"></span><span id="d"></span>'},
    # none:[multiple-label] on input/select/textarea
    "form-field-multiple-labels": {"body": '<label for="a">A</label><label for="a">B</label><input id="a" type="text">'},
    # frame-focusable-content-matches: same-origin iframe with focusable content and no tabindex
    "frame-focusable-content": {"body": '<iframe src="focusframe.html" title="f"></iframe>'},
    # frame-tested with isViolation:false only yields incomplete, so it is excluded below.
    # identical-links-same-purpose needs enabled:true and two same-purpose links
    "identical-links-same-purpose": {"body": '<a href="/a">Read more</a><a href="/b">Read more</a>'},
    # none:[duplicate-img-label] with parentSelector p/li/td
    "image-redundant-alt": {"body": '<p>Product <img src="x.png" alt="Product"></p>'},
    # enabled:false; aside nested inside main
    "landmark-complementary-is-top-level": {"body": '<main><aside>x</aside></main>'},
    # link-in-text-block-matches: a link inside a paragraph, no underline, similar colour
    "link-in-text-block": {"body": '<p style="color:#111">Some text <a href="/x" style="color:#111;text-decoration:none">a link</a> and more text.</p>'},
    # selector li whose parent is not ul/ol
    "listitem": {"body": '<div><li>item</li></div>'},
    # enabled:false, minDelay 72s
    "meta-refresh-no-exceptions": {"head": '<meta http-equiv="refresh" content="10">'},
    # scaleMinimum 5: maximum-scale below 5
    "meta-viewport-large": {"head": '<meta name="viewport" content="width=device-width,maximum-scale=1.0">'},
    # no-autoplay-audio-matches: audio[autoplay] longer than allowedDuration
    "no-autoplay-audio": {"body": '<audio autoplay src="long.mp3"></audio>'},
    # selector img[ismap]
    "server-side-image-map": {"body": '<img src="x.png" alt="a" ismap>'},
    # skip-link-matches: an in-page anchor that is not a skip link
    "skip-link": {"body": '<a href="#main">go</a><div id="main"><p>x</p></div>'},
    # th-has-data-cells on a data table whose th has no data cells
    "th-has-data-cells": {"body": '<table><tr><th>Head</th></tr></table>'},
    # none:[caption] on video
    "video-caption": {"body": '<video controls src="v.mp4"></video>'},
})

# Rules that cannot produce a violation by construction: `frame-tested` uses
# isViolation:false, so axe reports incomplete, never a violation. Counting it as a firing
# filter would be a lie, so it is listed as expected-unfirable in docs/PARITY.md.

# Fourth pass: the rules that still produced nothing. Each uses the exact precondition from
# the rule's `matches`/check implementation in vendor/axe.min.js.
OVERRIDES.update({
    # aria-allowed-attr-matches + the conditional table-row attributes
    "aria-conditional-attr": {"body": '<table><tr role="row" aria-posinset="2"><td>x</td></tr></table>'},
    # link-in-text-block-matches needs an inline link whose colour matches the paragraph and
    # which is not underlined; the earlier attempt sat in a <main> landmark that suppressed it.
    "link-in-text-block": {"body": '<div style="width:600px"><p>Read the introduction to this section <a href="/x" style="color:#111;text-decoration:none">documentation link</a> before continuing with the rest of the material here.</p></div>'},
    # aria-braille-equivalent needs an accessible name on the element to compare against.
    "aria-braille-equivalent": {"body": '<button aria-braillelabel="chart">sales</button><div role="img" aria-braillelabel="c" aria-label="t">x</div>'},
    # frame-focusable-content-matches: a frame with tabindex=-1 whose content is focusable.
    "frame-focusable-content": {"body": '<iframe src="focusframe.html" title="f" tabindex="-1" width="200" height="80"></iframe>'},
    # document-title: no <title> at all.
    "document-title": {"doc": NO_TITLE},
    # AAA contrast needs a ratio between 4.5 and 7.
    "color-contrast-enhanced": {"doc": AAA_CONTRAST},
    # skip-link-matches: an internal anchor that is the *first* focusable thing and is not a skip
    # target, in a page without a main landmark.
    "skip-link": {"doc": SKIP_LINK_BAD},
    # html-has-lang: <html> with no lang attribute.
    "html-has-lang": {"doc": NO_LANG},
    # meta-viewport-large: maximum-scale below 5 with user-scalable allowed.
    "meta-viewport-large": {"head": '<meta name="viewport" content="width=device-width, maximum-scale=2">'},
    # landmark-complementary-is-top-level: aside inside a section, not inside main.
    "landmark-complementary-is-top-level": {"body": '<header><h1>t</h1></header><aside>side</aside><footer>x</footer>'},
    # meta-refresh-no-exceptions: a refresh delay under 72000ms and over 0.
    "meta-refresh-no-exceptions": {"doc": META_REFRESH_SLOW},
})

manifest = {}
for i, r in enumerate(rules):
    rid = r['axeRuleId']
    ov = OVERRIDES.get(rid, {})
    frag = FRAGMENTS.get(rid, '<p>generic</p>')
    head = ov.get('head', '<meta name="viewport" content="width=device-width,initial-scale=1">')
    if 'body' in ov:
        body = ov['body']
    else:
        body = f'<main><h1>Probe</h1>{frag}</main>'
    if 'doc' in ov:
        page = ov['doc']
    else:
        page = (f'<!doctype html><html lang="en"><head><meta charset="utf-8">'
                f'<title>Rule {rid}</title>{head}</head><body>{body}</body></html>')
    name = f'r{i:03d}.html'
    open(os.path.join(out, name), 'w').write(page)
    manifest[name] = {'filterKey': r['filterKey'], 'rule': rid}
json.dump(manifest, open(os.path.join(out, 'manifest.json'), 'w'), indent=1)
print(f'wrote {len(manifest)} pages to {out}')
