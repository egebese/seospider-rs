#!/usr/bin/env python3
"""Reconstruct `spec/*.json` from an unpacked Screaming Frog SEO Spider 25.2.0 install.

Inputs (environment or defaults):
  SF_JAR_DIR  directory of the unpacked ScreamingFrogSEOSpider.jar (has translations/)
  JADX_DIR    jadx sources of that jar (has seo/, uk/)
  SF_HELP     the original's `--help` output (licence-free); optional

Usage:
  python3 tools/extract_spec.py            # writes ../spec
  SPEC_OUT=/tmp/spec python3 tools/extract_spec.py

Every file it writes is consumed by `crates/sfcore/src/spec.rs` at build time, so the
port's vocabulary cannot drift from the distribution it was extracted from.
"""
import collections
import glob
import json
import os
import re
import subprocess

SF_JAR_DIR = os.environ.get("SF_JAR_DIR", "/tmp/sfjar")
JADX_DIR = os.environ.get("JADX_DIR", "/tmp/jadxout/sources")
SF_HELP = os.environ.get("SF_HELP", "")
OUT = os.environ.get(
    "SPEC_OUT", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "spec")
)


def load_props(path):
    raw = open(path, encoding="utf-8", errors="replace").read()
    lines = []
    buf = ""
    for line in raw.split("\n"):
        if buf:
            line = buf + line.lstrip()
            buf = ""
        if line.endswith("\\") and not line.endswith("\\\\"):
            buf = line[:-1]
            continue
        lines.append(line)
    kv = {}
    for line in lines:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        m = re.match(r"\s*([A-Za-z0-9_.\-]+)\s*=\s*(.*)$", line)
        if m:
            kv[m.group(1)] = m.group(2).replace("\\n", "\n").replace('\\"', '"')
    return kv


def write(name, value, indent=1):
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, name), "w", encoding="utf-8") as fh:
        json.dump(value, fh, indent=indent, ensure_ascii=False)


def main():
    kv = load_props(os.path.join(SF_JAR_DIR, "translations/SeoSpider_en.properties"))
    seo_el = open(
        os.path.join(JADX_DIR, "seo/spider/seoelements/id1199809371.java"),
        encoding="utf-8",
        errors="replace",
    ).read()

    # ---------- tabs ----------
    tabs = collections.OrderedDict()
    for k, v in kv.items():
        m = re.match(r"tab\.([a-z0-9_]+)\.(.+)$", k)
        if m:
            tabs.setdefault(m.group(1), {})[m.group(2)] = v
    enum_order = []
    for m in re.finditer(r'^\s+([A-Z][A-Z0-9_]*)\("tab\.([a-z0-9_]+)\.(?:title|name)"', seo_el, re.M):
        key = m.group(2)
        if key in tabs and key not in enum_order:
            enum_order.append(key)
    ordered = [k for k in enum_order if k in tabs] + [k for k in tabs if k not in enum_order]
    tabs_out = []
    for name in ordered:
        d = tabs[name]
        label = d.get("title") or d.get("name")
        if not label:
            continue
        filters = [
            {"key": kk[len("filter."):], "label": vv}
            for kk, vv in d.items()
            if kk.startswith("filter.")
        ]
        # The accessibility tab keeps its rules under `rule.` instead of `filter.`.
        filters += [
            {"key": kk[len("rule."):], "label": vv}
            for kk, vv in d.items()
            if kk.startswith("rule.")
        ]
        # Validation and Mobile write their filter labels as bare keys directly under the
        # tab (e.g. `tab.validation.high_carbon_rating`), with no `filter.` prefix. Without
        # this both tabs came out with an empty filter list, so no filter of either tab
        # could be exported. `all` is the built-in "everything" pseudo-filter and is kept.
        descriptions = {d.get("description", "")}
        for kk, vv in d.items():
            if kk.startswith("filter.") or kk.startswith("rule."):
                continue
            if kk in ("title", "description") or "." in kk:
                continue
            # Some tabs also carry prose keys here (`<tab>.refresh_description`). They are
            # named for it, so the key decides; matching on the *value* would also drop the
            # real `all` filter, whose label is just "All".
            if vv in descriptions and kk != "all":
                continue
            if kk.endswith("_description") or kk == "name":
                continue
            filters.append({"key": kk, "label": vv})
        tabs_out.append(
            {
                "name": name,
                "title": label,
                "description": d.get("description", ""),
                "filters": filters,
            }
        )
    write("tabs.json", tabs_out)

    # ---------- SeoElement tab enum ----------
    tabmap = {}
    for m in re.finditer(r'^\s*([A-Z_]+)\("(tab\.[a-z0-9_]+)\.(?:title|name)"', seo_el, re.M):
        tabmap[m.group(1)] = m.group(2).split(".")[1]

    # ---------- filter keys ----------
    seo = open(
        os.path.join(JADX_DIR, "seo/spider/seoelements/SeoElementFilterKey.java"),
        encoding="utf-8",
        errors="replace",
    ).read()
    enum_pat = re.compile(
        r'^\s*([A-Z_0-9]+)\(id1199809371\.(\w+),\s*(\d+),\s*(\d+),\s*"([^"]*)",\s*([^,]*),'
        r"\s*FilterKeyType\.(\w+),\s*id398034486\.(\w+)\)",
        re.M,
    )
    keys = []
    for m in enum_pat.finditer(seo):
        keys.append(
            {
                "filterKey": m.group(1),
                "tab": tabmap.get(m.group(2), m.group(2).lower()),
                "tabEnum": m.group(2),
                "idx": int(m.group(3)),
                "labelKey": m.group(5),
                "kind": m.group(7),
                "stat": m.group(8),
                "label": kv.get(m.group(5), m.group(5).split(".")[-1]),
            }
        )

    # A tab label only counts as a filter if SeoElementFilterKey defines it. A few tab keys
    # are not filters at all: `tab.responsecode.error[.internal|.external]` ("All Error
    # (4xx 5xx & No Response)") has no enum entry because the Spider enumerates each 4xx/5xx
    # band separately, so listing it produced a filter that could never be exported.
    known_labels = {k["labelKey"] for k in keys}
    for t in tabs_out:
        t["filters"] = [
            f
            for f in t["filters"]
            if f"tab.{t['name']}.{f['key']}" in known_labels
            or f"tab.{t['name']}.filter.{f['key']}" in known_labels
            or f"tab.{t['name']}.rule.{f['key']}" in known_labels
        ]
    write("tabs.json", tabs_out)

    # ---------- issue registry (type + priority) ----------
    reg = open(
        os.path.join(JADX_DIR, "uk/co/screamingfrog/seospider/au/a/id.java"),
        encoding="utf-8",
        errors="replace",
    ).read()
    rpat = re.compile(
        r'id1595569444\(enumMap,\s*SeoElementFilterKey\.(\w+),\s*id850207755\.(\w+),'
        r'\s*id850912242\.(\w+),\s*"([^"]*)",\s*"([^"]*)"'
    )
    registry = {}
    for m in rpat.finditer(reg):
        registry[m.group(1)] = {
            "type": m.group(2),
            "priority": m.group(3),
            "descriptionKey": m.group(4),
            "tipKey": m.group(5),
        }
    for k in keys:
        r = registry.get(k["filterKey"])
        k["issue"] = (
            {
                "type": r["type"],
                "priority": r["priority"],
                "descriptionKey": r["descriptionKey"],
                "tipKey": r["tipKey"],
                "description": kv.get(r["descriptionKey"], ""),
                "tip": kv.get(r["tipKey"], ""),
            }
            if r
            else None
        )
    write("filters.json", keys, indent=0)

    # ---------- issue texts, resolved registry ----------
    issues = {}
    for k, v in kv.items():
        if not k.startswith("issue."):
            continue
        rest = k[6:]
        for fld in ("description", "tip", "title", "further_reading", "furtherreading", "name"):
            if rest.endswith("." + fld):
                issues.setdefault(rest[: -(len(fld) + 1)], {})[fld] = v
                break
    write("issues.json", issues, indent=0)
    resolved = []
    for k in keys:
        if k["issue"]:
            resolved.append(
                {
                    "filterKey": k["filterKey"],
                    "tab": k["tab"],
                    "label": k["label"],
                    "type": k["issue"]["type"],
                    "priority": k["issue"]["priority"],
                    "description": k["issue"]["description"],
                    "tip": k["issue"]["tip"],
                }
            )
    write("issue_registry.json", resolved, indent=0)

    # ---------- reports / link types / cli ----------
    # One entry per report family. `report.<name>.heading.*` are column labels, not reports.
    menu = {}
    for k, v in kv.items():
        m = re.match(r"menu\.reports?\.([a-z0-9_]+)$", k)
        if m:
            menu[m.group(1)] = v
    report_names = sorted(
        {k.split(".")[1] for k in kv if k.startswith("report.") and k.count(".") >= 2}
    )
    reports = []
    for n in report_names:
        label = menu.get(n)
        if not label:
            for cand in (f"report.{n}.reportname", f"report.{n}.title", f"report.{n}.filename"):
                if cand in kv:
                    label = kv[cand]
                    break
        reports.append({"key": n, "label": label or n})
    write("reports.json", reports)
    write(
        "link_types.json",
        [{"key": k[9:], "label": v} for k, v in kv.items() if k.startswith("linktype.")],
    )
    write("cli.json", [{"key": k, "text": v} for k, v in kv.items() if k.startswith("cli.")])

    # ---------- export column labels ----------
    out = subprocess.run(
        [
            "bash",
            "-c",
            "grep -rh 'id780357196(\"' --include=*.java "
            + os.path.join(JADX_DIR, "uk/co/screamingfrog/seospider/n/b")
            + "/ | sed 's/.*id780357196(\"\\([^\"]*\\)\").*/\\1/' | sort -u",
        ],
        capture_output=True,
        text=True,
    ).stdout
    # Keep only plain string literals. Filtering on `%`/`+` used to drop Java source lines but
    # also dropped the real column "Unique Inlinks % of Total"; filtering on "was this a single
    # literal, not code" keeps that column and rejects the constructor lines that build a label
    # with `.formatted(...)` or concatenation.
    cols = [
        c
        for c in (line.strip() for line in out.split("\n"))
        if c and ".formatted(" not in c and not c.startswith("super(") and '" +' not in c
    ]
    write("columns.json", cols)

    # ---------- configuration keys + descriptions ----------
    cfg_dir = os.path.join(JADX_DIR, "seo/spider/config")

    def fields(txt):
        m = {}
        for mm in re.finditer(r'private static (?:final )?String (\w+) = "((?:[^"\\]|\\.)*)"', txt):
            m[mm.group(1)] = mm.group(2)
        return m

    def parse_file(path):
        txt = open(path, encoding="utf-8", errors="replace").read()
        fm = fields(txt)
        found = []
        pat = re.compile(
            r'@JsonPropertyDescription\((\w+)\)\s*\n\s*@JsonProperty\("([^"]+)"\)\s*\n\s*'
            r"private\s+([\w<>,. ]+)\s+(\w+)\s*;"
        )
        for mm in pat.finditer(txt):
            found.append(
                {
                    "key": mm.group(2),
                    "description": fm.get(mm.group(1), ""),
                    "type": mm.group(3),
                    "field": mm.group(4),
                }
            )
        simple = re.compile(r'@JsonProperty\("([^"]+)"\)\s*\n\s*private\s+([\w<>,. ]+)\s+(\w+)\s*;')
        for mm in simple.finditer(txt):
            if not any(o["key"] == mm.group(1) for o in found):
                found.append(
                    {
                        "key": mm.group(1),
                        "description": "",
                        "type": mm.group(2),
                        "field": mm.group(3),
                    }
                )
        return found

    config = {"SpiderCrawlConfig": parse_file(os.path.join(cfg_dir, "SpiderCrawlConfig.java"))}
    for f in sorted(glob.glob(os.path.join(cfg_dir, "*.java"))):
        if f.endswith("SpiderCrawlConfig.java"):
            continue
        r = parse_file(f)
        if r:
            config[os.path.basename(f)[:-5]] = r
    write("config.json", config)

    # ---------- MCP tools ----------
    tools = []
    for f in sorted(glob.glob(os.path.join(JADX_DIR, "uk/co/screamingfrog/seospider/mcp/a/*.java"))):
        txt = open(f, encoding="utf-8", errors="replace").read()
        m = re.search(r'private static String \w+ = "(sf_[a-z_]+)"', txt)
        if not m:
            continue
        statics = dict(
            re.findall(r'private static (?:final )?String (\w+) = "((?:[^"\\]|\\.)*)"', txt)
        )
        props = {}
        for v in statics.values():
            if '"type": "object"' in v.replace('\\"', '"'):
                t = v.replace("\\n", "\n").replace('\\"', '"')
                for pm in re.finditer(r'"([A-Za-z_0-9]+)":\s*\{\s*"type":\s*"(\w+)"', t):
                    props[pm.group(1)] = {"type": pm.group(2)}
                break
        descs = [v for v in statics.values() if len(v) > 60]
        tools.append(
            {
                "name": m.group(1),
                "description": descs[0] if descs else "",
                "properties": props,
                "statics": statics,
            }
        )
    write("mcp_tools.json", tools)

    # ---------- report layouts (headings per report) ----------
    layouts = {}
    for k, v in kv.items():
        m = re.match(r"report\.([a-z0-9_]+)\.(heading\.[a-z0-9_]+|filename|reportname|title)$", k)
        if not m:
            continue
        entry = layouts.setdefault(m.group(1), {"headings": []})
        if m.group(2).startswith("heading."):
            entry["headings"].append([m.group(2)[len("heading."):], v])
        else:
            entry["filename"] = v
    for name, entry in layouts.items():
        entry.setdefault("filename", name)
    write("report_layouts.json", layouts)

    # ---------- axe rule mapping ----------
    axe_src = open(
        os.path.join(JADX_DIR, "uk/co/screamingfrog/seospider/c/id523839099.java"),
        encoding="utf-8",
        errors="replace",
    ).read()
    registry_map = {r["filterKey"]: r for r in resolved}
    axe = [
        {
            "filterKey": key,
            "axeRuleId": rule,
            "description": registry_map.get(key, {}).get("description", ""),
            "tip": registry_map.get(key, {}).get("tip", ""),
        }
        for key, rule in re.findall(
            r'put\(SeoElementFilterKey\.(\w+),\s*"([^"]+)"\)', axe_src
        )
    ]
    write("axe_rules.json", axe)

    if SF_HELP and os.path.exists(SF_HELP):
        write("cli_help.json", {"text": open(SF_HELP, encoding="utf-8", errors="replace").read()})

    print(
        "wrote",
        OUT,
        "tabs=%d filters=%d issues=%d reports=%d columns=%d mcp=%d"
        % (
            len(tabs_out),
            len(keys),
            len(resolved),
            len([k for k in kv if k.startswith("report.")]),
            len(cols),
            len(tools),
        ),
    )


if __name__ == "__main__":
    main()
