"""Generate the advance-width table in crates/sfcore/src/fontmetrics.rs.

The Spider measures title and description pixels with Java's `FontMetrics.stringWidth` on the
SfRoboto-Regular it ships (seo.spider.h.id1274404172: size 20 for titles, 14 for descriptions).
Reading the same font's `hmtx` table gives the same advance widths, so the pixel numbers match
without running anything Java.

    python3 tools/font_metrics.py --font /tmp/sfjar/fonts/SfRoboto-Regular.ttf

Requires fontTools (`pip install fonttools`).
"""
import argparse
import re
import sys

from fontTools.ttLib import TTFont

TABLE_START = "const ADVANCE: [u32; 95] = ["
TABLE_END = "];"


def build(font_path):
    font = TTFont(font_path)
    upm = font["head"].unitsPerEm
    hmtx = font["hmtx"]
    cmap = {}
    for table in font["cmap"].tables:
        cmap.update(table.cmap)
    notdef = hmtx[font.getGlyphOrder()[0]][0]
    widths = [hmtx[cmap[cp]][0] if cp in cmap else notdef for cp in range(0x20, 0x7F)]
    assert len(widths) == 95
    return upm, notdef, widths


def render(widths):
    body = ""
    for i in range(0, len(widths), 12):
        body += "    " + "".join(f"{w:>5}," for w in widths[i:i + 12]) + "\n"
    return body


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--font", required=True)
    ap.add_argument("--out", default="crates/sfcore/src/fontmetrics.rs")
    args = ap.parse_args()

    upm, notdef, widths = build(args.font)
    src = open(args.out).read()
    start = src.index(TABLE_START) + len(TABLE_START)
    end = src.index(TABLE_END, start)
    src = src[:start] + "\n" + render(widths) + src[end:]
    src = re.sub(r"const UNITS_PER_EM: u32 = \d+;", f"const UNITS_PER_EM: u32 = {upm};", src)
    src = re.sub(r"const NOTDEF: u32 = \d+;", f"const NOTDEF: u32 = {notdef};", src)
    open(args.out, "w").write(src)
    print(f"wrote {args.out}: upm={upm} notdef={notdef} chars={len(widths)}")


if __name__ == "__main__":
    sys.exit(main())
