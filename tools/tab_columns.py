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
    """One record per tab class: its display title, the filter key its identity branches on,
    and the column labels it registers."""
    out = []
    for path in sorted(glob.glob(os.path.join(jadx, "uk/co/screamingfrog/seospider/q/a/*.java"))):
        src = open(path, encoding="utf-8", errors="replace").read()
        title = re.search(r'q\.id1302500759\("([^"]+)"\)', src)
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
        if not cols:
            continue
        # Tab identity. Two classes are both titled "Meta Description", so the display title
        # cannot identify a tab; the code does, in `id850912242()` - the method that returns the
        # tab's own element type - by branching on a SeoElementFilterKey:
        #     if (id() == SeoElementFilterKey.META_KEYWORDS_DUPLICATE) { return "Meta Keywords %d" }
        # Read the key from that method first, and fall back to any key the class references.
        key = re.search(r"id850912242\(\)(.*?)\n    \}", src, re.S)
        identity = None
        if key:
            m = re.search(r"SeoElementFilterKey\.([A-Z_0-9]+)", key.group(1))
            identity = m.group(1) if m else None
        if identity is None:
            m = re.search(r"SeoElementFilterKey\.([A-Z_0-9]+)", src)
            identity = m.group(1) if m else None
        out.append(
            {
                "class": os.path.basename(path)[:-5],
                "title": title.group(1),
                "identity": identity,
                "columns": cols,
            }
        )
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
    jar_tabs = tab_columns(args.jadx, labels)

    spec_path = os.path.join(args.spec, "tabs.json")
    tabs = json.load(open(spec_path))
    spec_by_title = {t["title"]: t for t in tabs}
    spec_by_name = {t["name"]: t for t in tabs}

    # A tab class is identified by the filter key it branches on, not by its display title:
    # two classes are both titled "Meta Description" and only the key
    # (META_DESCRIPTON_DUPLICATE vs META_KEYWORDS_DUPLICATE) says which is which. Titles are
    # only used where no two classes collide.
    by_title = {}
    for rec in jar_tabs:
        by_title.setdefault(rec["title"], []).append(rec)

    applied = 0

    def merge(tab, cols):
        nonlocal applied
        existing = tab.get("columns") or []
        merged = list(dict.fromkeys(existing + [c for c in cols if c not in existing]))
        if merged != existing:
            tab["columns"] = merged
            applied += 1

    # Identity overrides: the tab whose column list contains the key's distinguishing column.
    IDENTITY_TO_TAB = {
        "META_DESCRIPTON_DUPLICATE": "meta_description",
        "META_KEYWORDS_DUPLICATE": "meta_keywords",
    }
    claimed = set()
    for identity, tab_name in IDENTITY_TO_TAB.items():
        for rec in jar_tabs:
            if rec["identity"] == identity and tab_name in spec_by_name:
                merge(spec_by_name[tab_name], rec["columns"])
                claimed.add((identity, rec["title"]))

    # Everything else: title match, but only when the title is unambiguous.
    subtab_titles = {t for titles in SUBTABS.values() for t in titles}
    for title, recs in by_title.items():
        if len(recs) != 1 or title in subtab_titles:
            continue
        if recs[0]["identity"] in IDENTITY_TO_TAB:
            continue
        tab = spec_by_title.get(title)
        if tab:
            merge(tab, recs[0]["columns"])

    # Tabs the port keeps together, filled from their sub-tabs in the original.
    for name, titles in SUBTABS.items():
        tab = spec_by_name.get(name)
        if not tab:
            continue
        cols = []
        for title in titles:
            for rec in by_title.get(title, []):
                cols.extend(rec["columns"])
        merge(tab, cols)

    # Keep the file layout stable so a re-run is a no-op rather than a reindent.
    open(spec_path, "w").write(json.dumps(tabs, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(labels)} column classes, {len(jar_tabs)} tab classes, {applied} tabs updated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
