"""Add each tab's column list to spec/tabs.json, read from the shipped tab classes.

The Spider registers a tab's columns in the tab class constructor, e.g. the Validation tab
(`uk.co.screamingfrog.seospider.q.a.id70930359`) chains

    id381276188Var.id1595569444(new ...id1499187574()).id1595569444(new id1836031586())...

and each column class carries its own label (`utils.l.id780357196("Status Code")`). Reading
both gives the exact tab -> column mapping, which is what decides what a tab export contains.

Without this the export listed whatever the hand-written Rust match arm happened to contain,
and 44 columns the original exports belonged to no tab at all.

Usage: tools/tab_columns.py [--jadx DIR] [--spec DIR]
"""
import argparse
import glob
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def column_labels(jadx):
    """column class name -> display label, from every `n.b` column class."""
    out = {}
    for path in glob.glob(os.path.join(jadx, "uk/co/screamingfrog/seospider/n/b/*.java")):
        src = open(path, encoding="utf-8", errors="replace").read()
        m = re.search(r'id1595569444 = new uk\.co\.screamingfrog\.utils\.l\.id780357196\("([^"]+)"\)', src)
        if m:
            out[os.path.basename(path)[:-5]] = m.group(1)
    return out


# The distribution splits some tabs the port keeps as one. Each left-hand name is one of
# `spec/tabs.json`'s tabs; each right-hand entry is a tab class title from the jar whose
# columns that tab shows. Titles are matched exactly as they appear in the tab class
# (`utils.l.id780357196("...")`).
SUBTABS = {
    "javascript": [
        "JavaScript All",
        "JavaScript H1",
        "JavaScript Meta Description",
        "JavaScript Canonical",
        "JavaScript Title",
        "JavaScript Contains JS Links",
        "JavaScript Contains JS Content",
        "JavaScript JS Issues",
        "JavaScript Meta Robots",
        "JavaScript AJAX",
    ],
    "amp": ["AMP HTML"],
    "content": [
        "Content All",
        "Content Readability",
        "Low Content",
        "Soft 404 Pages",
        "Spelling Errors",
        "Grammar Errors",
        "Lorem Ipsum Placeholder",
        "Exact Duplicate",
        "Near Duplicate",
        "Semantic Similarity",
        "Semantic Relevance",
    ],
    "custom_extraction": ["Custom Extraction All", "Custom Extractor"],
    "custom_search": ["Custom Search All", "Custom Search Filter"],
    "custom_javascript": ["Custom JavaScript All", "Custom JavaScript Snippet"],
    "search_console": ["GSC All", "GSC URL Inspection", "GSC Search Analytics"],
    "mobile": ["Mobile All", "Mobile Alternate", "Mobile Plugins"],
    "ai": ["All AI Providers"],
    "parity": [
        "All Parity",
        "Crawl Depth Parity",
        "Word Count Parity",
        "H1 Parity",
        "Page Title Parity",
        "Meta Description Parity",
        "Indexability Parity",
        "Inlinks Parity",
        "Internal Outlinks Parity",
        "External Outlinks Parity",
        "Unique Inlinks Parity",
        "Unique Internal Outlinks Parity",
        "Unique External Outlinks Parity",
        "Content Change Parity",
        "Structured Data Unique Types Parity",
    ],
}

# Two jar tabs share the title "Meta Description"; the keyword one carries this column and is
# what `meta_keywords` shows.
KEYWORD_TAB_COLUMN = "Meta Keyword Occurrences"


def tab_columns(jadx, labels):
    """tab title -> list of column labels, in registration order."""
    out = {}
    for path in sorted(glob.glob(os.path.join(jadx, "uk/co/screamingfrog/seospider/q/a/*.java"))):
        src = open(path, encoding="utf-8", errors="replace").read()
        title = re.search(r'id1302500759\("([^"]+)"\)', src)
        if not title:
            continue
        body = re.search(
            r"id1595569444\(uk\.co\.screamingfrog\.utils\.l\.id381276188<.*?\{(.*?)\n    \}",
            src,
            re.S,
        )
        if not body:
            continue
        regs = re.findall(
            r"new (?:uk\.co\.screamingfrog\.seospider\.n(?:\.b)?\.)?(\w+)\(\)", body.group(1)
        )
        cols = [labels[c] for c in regs if c in labels]
        if cols:
            out.setdefault(title.group(1), []).extend(cols)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--jadx", default="/tmp/jadxout/sources")
    ap.add_argument("--spec", default=os.path.join(ROOT, "spec"))
    args = ap.parse_args()

    if not os.path.isdir(args.jadx):
        print(f"no jadx tree at {args.jadx}", file=sys.stderr)
        return 1

    labels = column_labels(args.jadx)
    # Column labels per jar tab class title.
    jar_tabs = tab_columns(args.jadx, labels)

    spec_path = os.path.join(args.spec, "tabs.json")
    tabs = json.load(open(spec_path))
    # Tab classes carry the display title; `SUBTABS` is keyed by the tab's short name.
    spec_by_title = {t["title"]: t for t in tabs}
    spec_by_name = {t["name"]: t for t in tabs}

    applied = 0

    def merge(tab, cols):
        nonlocal applied
        existing = tab.get("columns") or []
        merged = list(dict.fromkeys(existing + [c for c in cols if c not in existing]))
        if merged != existing:
            tab["columns"] = merged
            applied += 1

    # Tabs whose title matches a tab class one-to-one.
    for title, cols in jar_tabs.items():
        if any(title in subs for subs in SUBTABS.values()):
            continue
        # The two "Meta Description" tabs are disambiguated by their columns below.
        if title == "Meta Description" and KEYWORD_TAB_COLUMN in cols:
            continue
        tab = spec_by_title.get(title)
        if tab:
            merge(tab, cols)

    # Tabs the port keeps together, filled from their sub-tabs in the original.
    for name, titles in SUBTABS.items():
        tab = spec_by_name.get(name)
        if not tab:
            continue
        cols = []
        for title in titles:
            cols.extend(jar_tabs.get(title, []))
        merge(tab, cols)

    # The keyword tab shares its title with the description tab, so it is identified by the
    # column only it carries.
    if "meta_keywords" in spec_by_name:
        for title, cols in jar_tabs.items():
            if title == "Meta Description" and KEYWORD_TAB_COLUMN in cols:
                merge(spec_by_name["meta_keywords"], cols)

    # Keep the file layout stable so a re-run is a no-op rather than a reindent.
    open(spec_path, "w").write(json.dumps(tabs, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(labels)} column classes, {len(jar_tabs)} tab classes, {applied} tabs updated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
