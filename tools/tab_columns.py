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
    by_title = tab_columns(args.jadx, labels)

    spec_path = os.path.join(args.spec, "tabs.json")
    tabs = json.load(open(spec_path))
    by_name = {t["title"]: t for t in tabs}

    applied = 0
    for title, cols in by_title.items():
        tab = by_name.get(title)
        if not tab:
            continue
        existing = tab.get("columns") or []
        merged = list(dict.fromkeys(existing + [c for c in cols if c not in existing]))
        if merged != existing:
            tab["columns"] = merged
            applied += 1

    # Keep the file layout stable so a re-run is a no-op rather than a reindent.
    open(spec_path, "w").write(json.dumps(tabs, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(labels)} column classes, {len(by_title)} tab classes, {applied} tabs updated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
