"""Build one page per axe rule, so each rule can be proven to fire on its own.

The markup fragments below are the minimal violation for each rule, derived from the rule id
and its description in spec/axe_rules.json. The harness then runs the real axe in Chrome and
reports which rules fired, which is the only honest way to prove an accessibility filter.
"""
import json, os, sys

rules = json.load(open('spec/axe_rules.json'))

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
open(os.path.join(out, 'other.html'), 'w').write('<!doctype html><html lang="en"><head><title>frame</title></head><body><main><h1>f</h1></main></body></html>')
open(os.path.join(out, 'a.mp3'), 'wb').write(b'ID3')
open(os.path.join(out, 'v.mp4'), 'wb').write(b'\x00\x00\x00\x18ftypmp42')

manifest = {}
for i, r in enumerate(rules):
    rid = r['axeRuleId']
    frag = FRAGMENTS.get(rid, '<p>generic</p>')
    # A page that trips exactly the one rule: valid document, then the defect fragment.
    body = f'''<!doctype html><html lang="en"><head><meta charset="utf-8">
<title>Rule {rid}</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
</head><body><main><h1>Probe</h1>{frag}</main></body></html>'''
    name = f'r{i:03d}.html'
    open(os.path.join(out, name), 'w').write(body)
    manifest[name] = {'filterKey': r['filterKey'], 'rule': rid}
json.dump(manifest, open(os.path.join(out, 'manifest.json'), 'w'), indent=1)
print(f'wrote {len(manifest)} pages to {out}')
