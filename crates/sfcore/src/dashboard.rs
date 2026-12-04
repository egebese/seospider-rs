//! The single-file visual report: one HTML document with every crawl number embedded,
//! no external assets, works offline and prints.

use crate::config::SpiderConfig;
use crate::content;
use crate::exports;
use crate::model::{ContentKind, Crawl, Indexability, Page};
use crate::spec;
use std::collections::{BTreeMap, BTreeSet};

#[derive(serde::Serialize)]
struct DashPage<'a> {
    u: &'a str,
    t: &'a str,
    d: &'a str,
    s: i32,
    i: &'a str,
    r: &'a str,
    k: &'a str,
    depth: i32,
    words: u32,
    inl: u32,
    outl: u32,
    score: f64,
    size: u64,
    rt: u64,
    issues: &'a Vec<String>,
    /// The tabs this page belongs to, so the explorer's tab choice lists the tab's pages.
    tabs: Vec<&'static str>,
    canon: &'a str,
    title: &'a str,
    h1: &'a str,
    redirect: &'a str,
}

fn dash_page(p: &Page) -> DashPage<'_> {
    DashPage {
        u: &p.address,
        t: &p.status,
        d: p.indexability_status.as_deref().unwrap_or(""),
        s: p.status_code,
        i: p.indexability.label(),
        r: p.discovery.label(),
        k: p.kind.label(),
        depth: p.crawl_depth,
        words: p.word_count.unwrap_or(0),
        inl: p.unique_inlinks,
        outl: p.unique_outlinks,
        score: p.link_score,
        size: p.size_bytes.unwrap_or(0),
        rt: p.response_time_ms.unwrap_or(0),
        issues: &p.issues,
        tabs: spec::TABS
            .iter()
            .filter(|t| crate::exports::tab_accepts(&t.name, p))
            .map(|t| t.name.as_str())
            .collect(),
        canon: p.canonical().unwrap_or(""),
        title: p.title().unwrap_or(""),
        h1: p.h1.first().map(|s| s.as_str()).unwrap_or(""),
        redirect: p.redirect_url.as_deref().unwrap_or(""),
    }
}

fn issue_rows(crawl: &Crawl, cfg: &SpiderConfig) -> Vec<serde_json::Value> {
    let total = crawl.pages.len().max(1) as f64;
    let mut rows: Vec<(u32, serde_json::Value)> = crawl
        .issue_counts_for(cfg)
        .into_iter()
        .map(|(key, count)| {
            let info = spec::issue(&key);
            let tab = info.map(|i| i.tab.clone()).unwrap_or_default();
            let default_sev = info.map(|i| i.severity.as_str()).unwrap_or("");
            let default_pri = info.map(|i| i.priority.as_str()).unwrap_or("");
            let severity = cfg.issue_severity(&key, default_sev).to_string();
            let priority = cfg.issue_priority(&key, default_pri).to_string();
            let label = spec::issue_label(&key, Some(cfg));
            let description = info.map(|i| i.description.clone()).unwrap_or_default();
            let tip = info.map(|i| i.tip.clone()).unwrap_or_default();
            let examples: Vec<&str> = crawl
                .pages
                .iter()
                .filter(|p| p.issues.iter().any(|i| i == &key))
                .take(5)
                .map(|p| p.address.as_str())
                .collect();
            (
                count,
                serde_json::json!({
                    "key": key,
                    "label": label,
                    "tabTitle": spec::tab_title(&tab),
                    "tab": tab,
                    "severity": severity,
                    "priority": priority,
                    "count": count,
                    "pct": (count as f64 / total) * 100.0,
                    "description": description,
                    "tip": tip,
                    "examples": examples,
                }),
            )
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    rows.into_iter().map(|(_, v)| v).collect()
}

fn buckets(crawl: &Crawl) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for p in &crawl.pages {
        let key = if p.status_code == 0 {
            "No Response".to_string()
        } else {
            let family = p.status_code / 100;
            format!("{}xx", family)
        };
        *m.entry(key).or_insert(0) += 1;
    }
    m
}

fn kind_counts(crawl: &Crawl) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for p in &crawl.pages {
        *m.entry(p.kind.label().to_string()).or_insert(0) += 1;
    }
    m
}

fn depth_counts(crawl: &Crawl) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for p in &crawl.pages {
        if p.is_internal {
            *m.entry(p.crawl_depth.to_string()).or_insert(0) += 1;
        }
    }
    m
}

/// Indexability per internal URL, which is the population the Spider shows in that column:
/// resources carry it too, so a 2xx stylesheet is Indexable. Counting only HTML here made the
/// chart beside the KPI disagree with it - 3 slices against "6 indexable, 1 non-indexable" on a
/// site with three HTML pages and four resources.
fn indexability_counts(crawl: &Crawl) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for p in crawl.pages.iter().filter(|p| p.is_internal) {
        let key = p
            .indexability_status
            .clone()
            .unwrap_or_else(|| p.indexability.label().to_string());
        *m.entry(key).or_insert(0) += 1;
    }
    m
}

/// The crawl's totals without its rows: what an overview needs, at a size that can be polled.
///
/// `report_json` embeds every page and a link sample because the report is one offline file. A
/// served interface pages its rows separately, and re-sending them with every overview made the
/// overview as heavy as the crawl.
pub fn overview_json(crawl: &Crawl, cfg: &SpiderConfig) -> serde_json::Value {
    serde_json::json!({
        "meta": crawl.meta,
        "issues": issue_rows(crawl, cfg),
        "statusBuckets": buckets(crawl),
        "kinds": kind_counts(crawl),
        "depths": depth_counts(crawl),
        "indexability": indexability_counts(crawl),
        "errors": crawl.errors,
    })
}

/// The JSON the dashboard (and the MCP `sf_generate_report` JSON form) uses.
pub fn report_json(crawl: &Crawl, cfg: &SpiderConfig, brief: &str) -> serde_json::Value {
    let pages: Vec<DashPage> = crawl.pages.iter().map(dash_page).collect();
    let links_sample: Vec<serde_json::Value> = crawl
        .links
        .iter()
        .filter(|l| l.is_internal && l.link_type == "Hyperlink")
        .take(2500)
        .map(|l| serde_json::json!({ "s": l.from, "t": l.to }))
        .collect();
    let mut report = overview_json(crawl, cfg);
    if let Some(map) = report.as_object_mut() {
        // The report has never carried the error list; keep its shape as it was.
        map.remove("errors");
        map.insert("pages".into(), serde_json::json!(pages));
        map.insert("sitemaps".into(), serde_json::json!(crawl.sitemaps));
        map.insert("links".into(), serde_json::json!(links_sample));
        map.insert("brief".into(), serde_json::json!(brief));
        map.insert("spec".into(), spec::spec_summary());
        map.insert(
            "generatedAt".into(),
            serde_json::json!(chrono::Local::now().to_rfc3339()),
        );
    }
    report
}

pub fn render_html(crawl: &Crawl, cfg: &SpiderConfig, brief: &str) -> String {
    let data = report_json(crawl, cfg, brief);
    let json = serde_json::to_string(&data).unwrap_or_else(|_| "{}".into());
    let site = crawl
        .meta
        .start_urls
        .first()
        .cloned()
        .unwrap_or_else(|| crawl.meta.name.clone());
    let title = format!("SEO Crawl Report — {site}");
    let summary = exports::content_stats(crawl);
    let total_issues: u32 = crawl.issue_counts_for(cfg).values().sum();
    let high = issue_rows(crawl, cfg)
        .iter()
        .filter(|r| r["priority"] == "HIGH")
        .count();
    let kpis = format!(
        r#"<div class="kpi"><span class="k">URLs</span><span class="v">{urls}</span><span class="sub">{internal} internal · {external} external</span></div>
        <div class="kpi"><span class="k">Indexable</span><span class="v">{indexable}</span><span class="sub">{nonindexable} non-indexable</span></div>
        <div class="kpi"><span class="k">Issue hits</span><span class="v">{issues}</span><span class="sub">{high} high-priority types</span></div>
        <div class="kpi"><span class="k">HTML pages</span><span class="v">{pages}</span><span class="sub">avg {avg:.0} words</span></div>
        <div class="kpi"><span class="k">Crawl time</span><span class="v">{secs:.1}s</span><span class="sub">{size:.1} MB transferred</span></div>"#,
        urls = crawl.meta.urls_encountered,
        internal = crawl.meta.internal_urls,
        external = crawl.meta.external_urls,
        indexable = crawl.meta.indexable_urls,
        nonindexable = crawl.meta.non_indexable_urls,
        issues = total_issues,
        high = high,
        pages = summary["htmlPages"].as_u64().unwrap_or(0),
        avg = summary["averageWords"].as_f64().unwrap_or(0.0),
        secs = crawl.meta.duration_ms as f64 / 1000.0,
        size = crawl.meta.total_size_bytes as f64 / 1_000_000.0,
    );
    let brief_html = markdown_to_html(brief);
    let generated = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    // The first option is the default selection. Without an "All" entry the explorer opened on
    // whichever tab the spec lists first (`javascript`), whose filter no page carried, so a
    // fresh report showed "0 URLs" on a seven-URL crawl.
    let filter_tabs: String = std::iter::once(r#"<option value="">All URLs</option>"#.to_string())
        .chain(spec::tabs().iter().map(|t| {
            format!(
                r#"<option value="{name}">{title} ({n})</option>"#,
                name = t.name,
                title = t.title,
                n = t.filters.len()
            )
        }))
        .collect();

    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<style>
:root{{
  --bg:#0c0f14; --panel:#131820; --panel2:#182030; --line:#233046; --fg:#e7eefc; --muted:#93a3bd;
  --accent:#5cc8ff; --accent2:#8b7bff; --ok:#3ddc97; --warn:#ffc861; --err:#ff6b81; --opp:#61a8ff;
  --radius:14px;
}}
*{{box-sizing:border-box}}
html,body{{margin:0;background:linear-gradient(180deg,#080a0f,#0c0f14 240px);color:var(--fg);font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Inter,system-ui,sans-serif}}
a{{color:var(--accent);text-decoration:none}} a:hover{{text-decoration:underline}}
header{{position:sticky;top:0;z-index:20;backdrop-filter:blur(14px);background:#0c0f14cc;border-bottom:1px solid var(--line)}}
.hbar{{display:flex;gap:16px;align-items:center;padding:14px 22px;flex-wrap:wrap}}
.brand{{font-weight:700;letter-spacing:.2px}} .brand span{{color:var(--accent)}}
.pill{{border:1px solid var(--line);border-radius:999px;padding:3px 10px;color:var(--muted);font-size:12px}}
.kpis{{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px;padding:0 22px 16px}}
.kpi{{background:linear-gradient(180deg,var(--panel),var(--panel2));border:1px solid var(--line);border-radius:var(--radius);padding:14px 16px;display:flex;flex-direction:column;gap:2px}}
.kpi .k{{color:var(--muted);font-size:12px;text-transform:uppercase;letter-spacing:.08em}}
.kpi .v{{font-size:26px;font-weight:700}}
.kpi .sub{{color:var(--muted);font-size:12px}}
nav.tabs{{display:flex;gap:6px;padding:8px 22px 14px;overflow-x:auto}}
nav.tabs button{{background:transparent;border:1px solid var(--line);color:var(--muted);padding:6px 12px;border-radius:999px;cursor:pointer;font-size:13px;white-space:nowrap}}
nav.tabs button.active{{color:#08111c;background:linear-gradient(135deg,var(--accent),var(--accent2));border-color:transparent;font-weight:600}}
main{{padding:0 22px 60px;max-width:1600px;margin:0 auto}}
section{{display:none}} section.active{{display:block}}
.card{{background:var(--panel);border:1px solid var(--line);border-radius:var(--radius);padding:16px 18px;margin:14px 0}}
.card h2{{margin:0 0 4px;font-size:16px}} .card h3{{margin:18px 0 6px;font-size:14px;color:var(--muted);text-transform:uppercase;letter-spacing:.07em}}
.grid2{{display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:14px}}
table{{width:100%;border-collapse:collapse;font-size:13px}}
th,td{{text-align:left;padding:6px 8px;border-bottom:1px solid var(--line);vertical-align:top}}
th{{color:var(--muted);font-weight:600;position:sticky;top:0;background:var(--panel)}}
tr:hover td{{background:#ffffff08}}
.badge{{display:inline-block;padding:1px 8px;border-radius:999px;font-size:11px;font-weight:600;letter-spacing:.02em}}
.b-issue{{background:#ff6b8122;color:var(--err);border:1px solid #ff6b8155}}
.b-warning{{background:#ffc86122;color:var(--warn);border:1px solid #ffc86155}}
.b-opportunity{{background:#61a8ff22;color:var(--opp);border:1px solid #61a8ff55}}
.b-ok{{background:#3ddc9722;color:var(--ok);border:1px solid #3ddc9755}}
.b-muted{{background:#ffffff0d;color:var(--muted);border:1px solid var(--line)}}
.bar{{display:flex;align-items:center;gap:8px}}
.bar .track{{flex:1;height:8px;background:#ffffff0f;border-radius:99px;overflow:hidden}}
.bar .fill{{height:100%;background:linear-gradient(90deg,var(--accent),var(--accent2))}}
.toolbar{{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:8px 0}}
input[type=search],select{{background:#0b0f16;border:1px solid var(--line);color:var(--fg);border-radius:9px;padding:7px 10px;font-size:13px;min-width:220px}}
button.ghost{{background:#0b0f16;border:1px solid var(--line);color:var(--fg);border-radius:9px;padding:7px 12px;cursor:pointer}}
button.primary{{background:linear-gradient(135deg,var(--accent),var(--accent2));border:0;color:#08111c;border-radius:9px;padding:8px 14px;font-weight:700;cursor:pointer}}
.mono{{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;word-break:break-all}}
.muted{{color:var(--muted)}}
.issue-detail{{max-width:820px}}
canvas{{width:100%;height:280px;display:block}}
.prose h1,.prose h2,.prose h3{{line-height:1.25}} .prose h1{{font-size:22px}} .prose h2{{font-size:17px;margin-top:22px}} .prose h3{{font-size:14px;color:var(--accent)}}
.prose code{{background:#ffffff10;padding:1px 5px;border-radius:5px;font-family:ui-monospace,Menlo,monospace;font-size:12px}}
.prose pre{{background:#080c12;border:1px solid var(--line);border-radius:10px;padding:12px;overflow:auto;font-size:12px}}
.prose ul{{padding-left:20px}} .prose li{{margin:3px 0}}
.prose blockquote{{border-left:3px solid var(--accent);margin:10px 0;padding:2px 12px;color:var(--muted)}}
.chip{{display:inline-block;background:#ffffff0d;border:1px solid var(--line);border-radius:999px;padding:2px 8px;margin:2px;font-size:11px;color:var(--muted)}}
footer{{padding:18px 22px;color:var(--muted);border-top:1px solid var(--line);font-size:12px}}
\@media print{{header{{position:static}} nav.tabs{{display:none}} section{{display:block!important}} body{{background:#fff;color:#111}} .card,.kpi{{border-color:#ddd;background:#fff}}}}
</style></head>
<body>
<header>
  <div class="hbar">
    <div class="brand">SEO Spider <span>Report</span></div>
    <span class="pill">{site}</span>
    <span class="pill">{mode} · {date}</span>
    <span class="pill">spec: {tabs} tabs · {filters} filters · {issues_defs} issues</span>
    <span class="pill">generated {generated}</span>
  </div>
  <div class="kpis">{kpis}</div>
  <nav class="tabs" id="tabs">
    <button data-tab="overview" class="active">Overview</button>
    <button data-tab="issues">Issues</button>
    <button data-tab="urls">URLs</button>
    <button data-tab="structure">Structure</button>
    <button data-tab="links">Link graph</button>
    <button data-tab="technical">Technical</button>
    <button data-tab="sitemaps">Sitemaps</button>
    <button data-tab="brief">AI Brief</button>
  </nav>
</header>
<main>
<section id="overview" class="active">
  <div class="grid2">
    <div class="card"><h2>Status codes</h2><canvas id="statusChart"></canvas></div>
    <div class="card"><h2>Indexability</h2><canvas id="indexChart"></canvas></div>
  </div>
  <div class="grid2">
    <div class="card"><h2>Crawl depth</h2><canvas id="depthChart"></canvas></div>
    <div class="card"><h2>Content types</h2><canvas id="kindChart"></canvas></div>
  </div>
  <div class="card"><h2>Top issues</h2><div id="topIssues"></div></div>
  <div class="card"><h2>Crawl summary</h2><div id="summaryTable"></div></div>
</section>
<section id="issues">
  <div class="card">
    <h2>Issues</h2>
    <div class="toolbar">
      <input type="search" id="issueSearch" placeholder="Filter issues (name, tab, severity)...">
      <select id="issueSeverity"><option value="">All severities</option><option>ISSUE</option><option>WARNING</option><option>OPPORTUNITY</option></select>
      <select id="issuePriority"><option value="">All priorities</option><option>HIGH</option><option>MEDIUM</option><option>LOW</option></select>
    </div>
    <div id="issueList"></div>
  </div>
</section>
<section id="urls">
  <div class="card">
    <h2>URL explorer</h2>
    <div class="toolbar">
      <input type="search" id="urlSearch" placeholder="Search URL, title, H1...">
      <select id="urlTab">{filter_tabs}</select>
      <select id="urlKind"><option value="">All types</option><option>html</option><option>images</option><option>css</option><option>javascript</option><option>pdf</option><option>xml</option></select>
      <span class="pill" id="urlCount"></span>
    </div>
    <div id="urlTable"></div>
  </div>
</section>
<section id="structure">
  <div class="grid2">
    <div class="card"><h2>Internal link distribution</h2><canvas id="inlinkChart"></canvas></div>
    <div class="card"><h2>Issue severity mix</h2><canvas id="sevChart"></canvas></div>
  </div>
  <div class="card"><h2>Orphan &amp; low-link URLs</h2><div id="orphanTable"></div></div>
</section>
<section id="links">
  <div class="card"><h2>Link graph <span class="muted">(internal hyperlinks, sample)</span></h2>
  <canvas id="graph" style="height:520px"></canvas>
  <p class="muted">Hover a node to see its URL. Node size = inlinks, colour = indexability.</p></div>
</section>
<section id="technical">
  <div class="card"><h2>Technical checks</h2><div id="techTable"></div></div>
  <div class="card"><h2>Spec coverage</h2><div id="specTable"></div></div>
</section>
<section id="sitemaps">
  <div class="card"><h2>Sitemaps</h2><div id="sitemapTable"></div></div>
  <div class="card"><h2>Orphan pages (in sitemap, not linked)</h2><div id="sitemapOrphans"></div></div>
</section>
<section id="brief">
  <div class="card">
    <div class="toolbar">
      <button class="primary" onclick="copyBrief()">Copy AI brief</button>
      <button class="ghost" onclick="copyPrompt()">Copy agent prompt</button>
      <span class="muted" id="copyState"></span>
    </div>
    <div class="prose" id="briefBody">{brief_html}</div>
  </div>
</section>
</main>
<footer>Generated by the SEO Spider Rust port · Screaming Frog 25.2.0 spec · {site}</footer>
<script>
const DATA = {json};
const $ = s => document.querySelector(s);
const issueByKey = Object.fromEntries(DATA.issues.map(i => [i.key, i]));

document.querySelectorAll('nav.tabs button').forEach(b => b.onclick = () => {{
  document.querySelectorAll('nav.tabs button').forEach(x => x.classList.remove('active'));
  document.querySelectorAll('main section').forEach(x => x.classList.remove('active'));
  b.classList.add('active');
  document.getElementById(b.dataset.tab).classList.add('active');
  if (b.dataset.tab === 'links') drawGraph();
}});

function el(tag, attrs = {{}}, kids = []) {{
  const e = document.createElement(tag);
  for (const [k,v] of Object.entries(attrs)) {{
    if (k === 'class') e.className = v; else if (k === 'html') e.innerHTML = v; else e.setAttribute(k, v);
  }}
  for (const k of [].concat(kids)) e.append(k);
  return e;
}}
function badge(sev) {{
  const s = (sev || '').toLowerCase();
  const cls = s === 'issue' ? 'b-issue' : s === 'warning' ? 'b-warning' : s === 'opportunity' ? 'b-opportunity' : 'b-muted';
  return `<span class="badge ${{cls}}">${{sev || 'info'}}</span>`;
}}
function bar(value, max) {{
  const pct = max ? Math.min(100, value / max * 100) : 0;
  return `<div class="bar"><div class="track"><div class="fill" style="width:${{pct}}%"></div></div><span class="muted">${{value}}</span></div>`;
}}

function drawBars(canvas, entries, color) {{
  const c = canvas; const dpr = devicePixelRatio || 1;
  const w = c.clientWidth, h = c.clientHeight || 280;
  c.width = w * dpr; c.height = h * dpr;
  const ctx = c.getContext('2d'); ctx.scale(dpr, dpr); ctx.clearRect(0,0,w,h);
  if (!entries.length) {{ ctx.fillStyle = '#93a3bd'; ctx.fillText('No data', 10, 20); return; }}
  const max = Math.max(...entries.map(e => e[1]));
  const padL = 10, padB = 26, barW = Math.max(10, (w - padL * 2) / entries.length - 10);
  entries.forEach((row, i) => {{
    const x = padL + i * ((w - padL * 2) / entries.length) + 5;
    const bh = (h - padB - 18) * (row[1] / max);
    const grad = ctx.createLinearGradient(0, h - padB - bh, 0, h - padB);
    grad.addColorStop(0, color || '#5cc8ff'); grad.addColorStop(1, '#8b7bff');
    ctx.fillStyle = grad;
    ctx.beginPath(); ctx.roundRect(x, h - padB - bh, barW, bh, 4); ctx.fill();
    ctx.fillStyle = '#e7eefc'; ctx.font = '600 11px -apple-system,sans-serif'; ctx.textAlign = 'center';
    ctx.fillText(row[1], x + barW/2, h - padB - bh - 4);
    ctx.fillStyle = '#93a3bd'; ctx.font = '11px -apple-system,sans-serif';
    ctx.fillText(String(row[0]).slice(0, 12), x + barW/2, h - 8);
  }});
}}
function drawDonut(canvas, entries) {{
  const c = canvas; const dpr = devicePixelRatio || 1;
  const w = c.clientWidth, h = c.clientHeight || 280;
  c.width = w * dpr; c.height = h * dpr;
  const ctx = c.getContext('2d'); ctx.scale(dpr, dpr); ctx.clearRect(0,0,w,h);
  const total = entries.reduce((a,b) => a + b[1], 0) || 1;
  const colors = ['#5cc8ff','#8b7bff','#3ddc97','#ffc861','#ff6b81','#61a8ff','#c59bff','#7de2d1'];
  let start = -Math.PI/2; const cx = Math.min(w/2, 150), cy = h/2, r = Math.min(h/2 - 12, 110);
  entries.forEach((row, i) => {{
    const angle = row[1] / total * Math.PI * 2;
    ctx.beginPath(); ctx.moveTo(cx, cy); ctx.arc(cx, cy, r, start, start + angle);
    ctx.closePath(); ctx.fillStyle = colors[i % colors.length]; ctx.fill();
    start += angle;
  }});
  ctx.beginPath(); ctx.arc(cx, cy, r * 0.58, 0, Math.PI * 2); ctx.fillStyle = '#131820'; ctx.fill();
  ctx.fillStyle = '#e7eefc'; ctx.font = '700 18px -apple-system,sans-serif'; ctx.textAlign = 'center';
  ctx.fillText(total, cx, cy + 6);
  let ly = 22; ctx.textAlign = 'left'; ctx.font = '12px -apple-system,sans-serif';
  entries.slice(0, 8).forEach((row, i) => {{
    const x = cx + r + 30;
    ctx.fillStyle = colors[i % colors.length]; ctx.fillRect(x, ly - 9, 9, 9);
    ctx.fillStyle = '#e7eefc'; ctx.fillText(`${{row[0]}} (${{row[1]}})`, x + 14, ly);
    ly += 18;
  }});
}}
function entries(obj) {{ return Object.entries(obj || {{}}).sort((a,b) => b[1]-a[1]); }}

drawBars($('#statusChart'), entries(DATA.statusBuckets));
drawDonut($('#indexChart'), entries(DATA.indexability));
drawBars($('#depthChart'), entries(DATA.depths).sort((a,b)=>Number(a[0])-Number(b[0])));
drawBars($('#kindChart'), entries(DATA.kinds), '#3ddc97');
drawBars($('#inlinkChart'), (() => {{
  const bins = {{ '0':0, '1-5':0, '6-20':0, '21-100':0, '100+':0 }};
  DATA.pages.filter(p => p.k === 'html').forEach(p => {{
    const n = p.inl;
    if (!n) bins['0']++; else if (n <= 5) bins['1-5']++; else if (n <= 20) bins['6-20']++; else if (n <= 100) bins['21-100']++; else bins['100+']++;
  }});
  return Object.entries(bins);
}})(), '#61a8ff');
(() => {{
  const m = {{ ISSUE:0, WARNING:0, OPPORTUNITY:0 }};
  DATA.issues.forEach(i => {{ if (m[i.severity] !== undefined) m[i.severity] += i.count; }});
  drawBars($('#sevChart'), Object.entries(m), '#ffc861');
}})();

function renderIssueList() {{
  const q = ($('#issueSearch').value || '').toLowerCase();
  const sev = $('#issueSeverity').value, pr = $('#issuePriority').value;
  const rows = DATA.issues.filter(i =>
    (!sev || i.severity === sev) && (!pr || i.priority === pr) &&
    (!q || (i.label + ' ' + i.tab + ' ' + i.key).toLowerCase().includes(q)));
  const max = Math.max(1, ...rows.map(r => r.count));
  const tbl = el('table', {{}}, [
    el('thead', {{ html: '<tr><th>Issue</th><th>Tab</th><th>Severity</th><th>Priority</th><th>URLs</th><th>%</th><th></th></tr>' }}),
    el('tbody', {{}}, rows.map(r => el('tr', {{}}, [
      el('td', {{ html: `<b>${{r.label}}</b><div class="muted mono">${{r.key}}</div>` }}),
      el('td', {{ class: 'muted' }}, r.tab),
      el('td', {{ html: badge(r.severity) }}),
      el('td', {{ class: 'muted' }}, r.priority),
      el('td', {{}}, String(r.count)),
      el('td', {{ class: 'muted' }}, r.pct.toFixed(1) + '%'),
      el('td', {{ html: `<button class="ghost" data-key="${{r.key}}">Details</button>` }}),
    ])))
  ]);
  $('#issueList').innerHTML = ''; $('#issueList').append(tbl);
  $('#issueList').querySelectorAll('button[data-key]').forEach(b => b.onclick = () => showIssue(b.dataset.key));
}}
function showIssue(key) {{
  const i = issueByKey[key]; if (!i) return;
  const urls = i.examples.map(u => `<li class="mono">${{u}}</li>`).join('');
  $('#issueList').innerHTML = `<div class="issue-detail card">
    <h2>${{i.label}} ${{badge(i.severity)}} <span class="pill">${{i.priority}}</span></h2>
    <p class="muted mono">${{i.key}} · tab: ${{i.tab}} · ${{i.count}} URLs (${{i.pct.toFixed(1)}}%)</p>
    <p>${{i.description || ''}}</p>
    ${{i.tip ? `<h3>How to fix</h3><p>${{i.tip}}</p>` : ''}}
    <h3>Example URLs</h3><ul>${{urls}}</ul>
    <button class="ghost" onclick="renderIssueList()">Back to issues</button></div>`;
}}

function renderTopIssues() {{
  const rows = DATA.issues.slice(0, 12);
  const max = Math.max(1, ...rows.map(r => r.count));
  $('#topIssues').innerHTML = '<table><thead><tr><th>Issue</th><th>Severity</th><th>URLs</th><th></th></tr></thead><tbody>' +
    rows.map(r => `<tr><td>${{r.label}}</td><td>${{badge(r.severity)}}</td><td>${{r.count}}</td><td style="width:40%">${{bar(r.count, max)}}</td></tr>`).join('') +
    '</tbody></table>';
}}
renderTopIssues();

function renderSummary() {{
  const m = DATA.meta;
  const rows = [
    ['Start URLs', (m.startUrls || []).join(', ')],
    ['Mode', m.mode], ['Started', m.startedAt], ['Finished', m.finishedAt || '—'],
    ['Duration', ((m.durationMs || 0)/1000).toFixed(1) + ' s'],
    ['URLs encountered', m.urlsEncountered], ['URLs crawled', m.urlsCrawled],
    ['Internal URLs', m.internalUrls], ['External URLs', m.externalUrls],
    ['Indexable', m.indexableUrls], ['Non-indexable', m.nonIndexableUrls],
    ['Total transferred', ((m.totalSizeBytes||0)/1e6).toFixed(2) + ' MB'],
    ['Viewport', m.viewport], ['Tool version', m.version],
  ];
  $('#summaryTable').innerHTML = '<table><tbody>' + rows.map(r => `<tr><td class="muted">${{r[0]}}</td><td class="mono">${{r[1] ?? ''}}</td></tr>`).join('') + '</tbody></table>';
}}
renderSummary();

function renderTech() {{
  const sec = DATA.pages.filter(p => p.k === 'html');
  const stat = (label, fn) => [label, sec.filter(fn).length];
  const rows = [
    stat('HTTPS pages', p => p.u.startsWith('https://')),
    stat('HTTP pages', p => p.u.startsWith('http://')),
    stat('Missing title', p => p.issues.includes('TITLE_MISSING')),
    stat('Duplicate title', p => p.issues.includes('TITLE_DUPLICATE')),
    stat('Missing meta description', p => p.issues.includes('META_DESCRIPTON_MISSING')),
    stat('Missing H1', p => p.issues.includes('H1_MISSING')),
    stat('Noindex', p => p.d.includes('noindex')),
    stat('Canonicalised', p => p.d.includes('Canonicalised')),
    stat('Redirects', p => p.s >= 300 && p.s < 400),
    stat('Client errors (4xx)', p => p.s >= 400 && p.s < 500),
    stat('Server errors (5xx)', p => p.s >= 500),
    stat('Missing canonical', p => p.issues.includes('CANONICALS_MISSING')),
    stat('No internal outlinks', p => p.issues.includes('LINKS_NO_INTERNAL_OUTLINKS')),
    stat('Deep (10+)', p => p.depth >= 10),
    stat('No structured data', p => p.issues.includes('STRUCTURED_DATA_MISSING_STRUCTURED_DATA')),
  ];
  $('#techTable').innerHTML = '<table><tbody>' + rows.map(r => `<tr><td class="muted">${{r[0]}}</td><td>${{r[1]}}</td></tr>`).join('') + '</tbody></table>';
  const s = DATA.spec;
  $('#specTable').innerHTML = '<table><tbody>' + Object.entries(s).map(([k,v]) => `<tr><td class="muted">${{k}}</td><td>${{v}}</td></tr>`).join('') + '</tbody></table>';
}}
renderTech();

function renderSitemaps() {{
  const rows = DATA.sitemaps || [];
  $('#sitemapTable').innerHTML = rows.length ? '<table><thead><tr><th>Sitemap</th><th>Status</th><th>URLs</th><th>Images</th><th>Size</th></tr></thead><tbody>' +
    rows.map(s => `<tr><td class="mono">${{s.url}}</td><td>${{s.statusCode}}</td><td>${{s.urlsCount}}</td><td>${{s.imagesCount}}</td><td>${{s.sizeBytes}}</td></tr>`).join('') + '</tbody></table>' : '<p class="muted">No sitemaps crawled.</p>';
  const orphans = DATA.pages.filter(p => p.r === 'XML Sitemap' && p.inl === 0);
  $('#sitemapOrphans').innerHTML = orphans.length ? '<table><tbody>' + orphans.slice(0,100).map(p => `<tr><td class="mono">${{p.u}}</td></tr>`).join('') + '</tbody></table>' : '<p class="muted">None.</p>';
}}
renderSitemaps();

function renderOrphans() {{
  const orphans = DATA.pages.filter(p => p.k === 'html' && p.inl === 0 && p.r !== 'Start URL');
  $('#orphanTable').innerHTML = '<table><thead><tr><th>URL</th><th>Discovery</th><th>Indexability</th></tr></thead><tbody>' +
    orphans.slice(0, 200).map(p => `<tr><td class="mono">${{p.u}}</td><td>${{p.r}}</td><td>${{p.i}}</td></tr>`).join('') + '</tbody></table>';
}}
renderOrphans();


function renderUrls() {{
  const q = ($('#urlSearch').value || '').toLowerCase();
  const tab = $('#urlTab').value;
  const kind = $('#urlKind').value;
  // The tab decides membership, the same rule the exports use. The old map applied one
  // arbitrary filter per tab and let `sitemaps` fall through to every URL.
  let rows = DATA.pages.filter(p =>
    (!q || (p.u + ' ' + p.title + ' ' + p.h1).toLowerCase().includes(q)) &&
    (!kind || p.k === kind) &&
    (!tab || (p.tabs || []).includes(tab)));
  const limit = 500;
  $('#urlCount').textContent = rows.length + ' URLs' + (rows.length > limit ? ` (showing ${{limit}})` : '');
  $('#urlTable').innerHTML = '<table><thead><tr><th>Address</th><th>Status</th><th>Indexability</th><th>Title</th><th>H1</th><th>Depth</th><th>Words</th><th>Inlinks</th><th>Issues</th></tr></thead><tbody>' +
    rows.slice(0, limit).map(p => `<tr>
      <td class="mono">${{p.u}}</td><td>${{p.s}}</td><td>${{p.i}}${{p.d ? ' · ' + p.d : ''}}</td>
      <td>${{(p.title||'').slice(0,60)}}</td><td>${{(p.h1||'').slice(0,40)}}</td>
      <td>${{p.depth}}</td><td>${{p.words}}</td><td>${{p.inl}}</td>
      <td>${{p.issues.filter(i => issueByKey[i]).length}}</td></tr>`).join('') + '</tbody></table>';
}}
['#urlSearch','#urlTab','#urlKind'].forEach(s => $(s).addEventListener('input', renderUrls));
['#issueSearch','#issueSeverity','#issuePriority'].forEach(s => $(s).addEventListener('input', renderIssueList));
renderIssueList(); renderUrls();

let graphDrawn = false;
function drawGraph() {{
  if (graphDrawn) return; graphDrawn = true;
  const c = $('#graph'); const dpr = devicePixelRatio || 1;
  const w = c.clientWidth, h = c.clientHeight;
  c.width = w * dpr; c.height = h * dpr;
  const ctx = c.getContext('2d'); ctx.scale(dpr, dpr);
  const links = (DATA.links || []).filter(l => DATA.pages.some(p => p.u === l.s) && DATA.pages.some(p => p.u === l.t));
  const nodes = [...new Set(links.flatMap(l => [l.s, l.t]))].slice(0, 400);
  const idx = Object.fromEntries(nodes.map((n,i) => [n,i]));
  const byUrl = Object.fromEntries(DATA.pages.map(p => [p.u, p]));
  const pts = nodes.map((n, i) => ({{ x: w/2 + Math.cos(i/nodes.length*Math.PI*2)*w*0.3, y: h/2 + Math.sin(i/nodes.length*Math.PI*2)*h*0.3, vx:0, vy:0, n }}));
  const edges = links.filter(l => idx[l.s] !== undefined && idx[l.t] !== undefined).map(l => [idx[l.s], idx[l.t]]);
  let scale = 1, ox = 0, oy = 0, drag = null;
  const simulate = () => {{
    for (let i = 0; i < 220; i++) {{
      for (let a = 0; a < pts.length; a++) {{
        for (let b = a + 1; b < pts.length; b++) {{
          const dx = pts[b].x - pts[a].x, dy = pts[b].y - pts[a].y;
          const d2 = dx*dx + dy*dy + 0.01;
          const f = Math.min(40, 5200 / d2);
          pts[a].vx -= dx * f; pts[a].vy -= dy * f;
          pts[b].vx += dx * f; pts[b].vy += dy * f;
        }}
      }}
      for (const [a, b] of edges) {{
        const dx = pts[b].x - pts[a].x, dy = pts[b].y - pts[a].y;
        const d = Math.hypot(dx, dy) || 1;
        const f = (d - 70) * 0.03;
        pts[a].vx += dx/d * f; pts[a].vy += dy/d * f;
        pts[b].vx -= dx/d * f; pts[b].vy -= dy/d * f;
      }}
      for (const p of pts) {{
        p.vx -= p.x * 0.004; p.vy -= p.y * 0.004;
        p.x += Math.max(-30, Math.min(30, p.vx)); p.y += Math.max(-30, Math.min(30, p.vy));
        p.vx *= 0.72; p.vy *= 0.72;
      }}
    }}
  }};
  const draw = () => {{
    ctx.clearRect(0, 0, w, h);
    if (!pts.length) {{ ctx.fillStyle = '#93a3bd'; ctx.fillText('No internal links in the sample', 12, 24); return; }}
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const p of pts) {{ minX = Math.min(minX, p.x); minY = Math.min(minY, p.y); maxX = Math.max(maxX, p.x); maxY = Math.max(maxY, p.y); }}
    const pad = 46;
    const sx = (w - pad * 2) / Math.max(1, maxX - minX), sy = (h - pad * 2) / Math.max(1, maxY - minY);
    const scaleF = Math.min(sx, sy);
    const tx = (x) => pad + (x - minX) * scaleF + ((w - pad * 2) - (maxX - minX) * scaleF) / 2;
    const ty = (y) => pad + (y - minY) * scaleF + ((h - pad * 2) - (maxY - minY) * scaleF) / 2;
    ctx.strokeStyle = '#5cc8ff22'; ctx.lineWidth = 1;
    for (const [a, b] of edges) {{
      ctx.beginPath(); ctx.moveTo(tx(pts[a].x), ty(pts[a].y)); ctx.lineTo(tx(pts[b].x), ty(pts[b].y)); ctx.stroke();
    }}
    for (const p of pts) {{
      const page = byUrl[p.n];
      const size = 3 + Math.min(9, Math.sqrt(page ? page.inl + 1 : 1) * 1.9);
      const x = tx(p.x), y = ty(p.y);
      ctx.beginPath(); ctx.arc(x, y, size, 0, Math.PI * 2);
      ctx.fillStyle = page ? (page.i === 'Indexable' ? '#5cc8ff' : page.i === 'Non-Indexable' ? '#ff6b81' : '#93a3bd') : '#93a3bd';
      ctx.fill();
      if (size > 7) {{ ctx.strokeStyle = '#0c0f14'; ctx.lineWidth = 1.5; ctx.stroke(); }}
    }}
    // Publish the projection the hit-test needs. `tx`/`ty` are block-scoped to this function,
    // so the old `c._transform = {{tx, ty}}` outside it threw before the graph was drawn.
    c._transform = {{ tx, ty }};
  }};
  simulate();
  draw();
  c._pts = pts;
  c.onmousemove = e => {{
    const r = c.getBoundingClientRect(); let best = null, bd = 1e9;
    const t = c._transform || {{ tx: x => x, ty: y => y }};
    for (const p of pts) {{
      const d = Math.hypot(t.tx(p.x) - (e.clientX - r.left), t.ty(p.y) - (e.clientY - r.top));
      if (d < bd) {{ bd = d; best = p; }}
    }}
    c.title = best && bd < 14 ? best.n : '';
  }};
}}

function copyBrief() {{
  navigator.clipboard.writeText(DATA.brief || '').then(() => $('#copyState').textContent = 'Brief copied');
}}
function copyPrompt() {{
  const p = (DATA.brief || '') + '\n\n---\nAct as an SEO engineer. Use this report to produce a prioritised fix plan with concrete file/page level actions, owners and verification steps. Ask for the raw JSONL if you need per-URL detail.';
  navigator.clipboard.writeText(p).then(() => $('#copyState').textContent = 'Agent prompt copied');
}}
</script>
</body></html>"#,
        title = html_escape::encode_text(&title),
        site = html_escape::encode_text(&site),
        mode = crawl.meta.mode,
        date = crawl.meta.started_at,
        tabs = spec::tabs().len(),
        filters = spec::FILTERS.len(),
        issues_defs = spec::ISSUE_REGISTRY.len(),
        generated = generated,
        kpis = kpis,
        json = json,
        brief_html = brief_html,
        filter_tabs = filter_tabs,
    )
}

/// Minimal Markdown renderer for the embedded brief (headings, lists, code, bold).
pub fn markdown_to_html(md: &str) -> String {
    let mut out = String::new();
    let mut in_ul = false;
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim_end();
        if t.starts_with("```") {
            if in_code {
                out.push_str("</code></pre>\n");
                in_code = false;
            } else {
                out.push_str("<pre><code>");
                in_code = true;
            }
            continue;
        }
        if in_code {
            out.push_str(&html_escape::encode_text(t));
            out.push('\n');
            continue;
        }
        let esc = html_escape::encode_text(t).to_string();
        let inline = esc
            .replace("**", "\u{0}b\u{0}")
            .replace("`", "\u{0}c\u{0}")
            .replace("\u{0}b\u{0}", "")
            .replace("\u{0}c\u{0}", "");
        let inline = bold_inline(&bold_code_inline(&inline));
        if t.starts_with("### ") {
            close_ul(&mut out, &mut in_ul);
            out.push_str(&format!("<h3>{}</h3>\n", inline.trim_start_matches("### ")));
        } else if t.starts_with("## ") {
            close_ul(&mut out, &mut in_ul);
            out.push_str(&format!("<h2>{}</h2>\n", inline.trim_start_matches("## ")));
        } else if t.starts_with("# ") {
            close_ul(&mut out, &mut in_ul);
            out.push_str(&format!("<h1>{}</h1>\n", inline.trim_start_matches("# ")));
        } else if t.starts_with("- ") || t.starts_with("* ") {
            if !in_ul {
                out.push_str("<ul>\n");
                in_ul = true;
            }
            out.push_str(&format!("<li>{}</li>\n", &inline[2..]));
        } else if t.starts_with("> ") {
            close_ul(&mut out, &mut in_ul);
            out.push_str(&format!(
                "<blockquote>{}</blockquote>\n",
                inline.trim_start_matches("> ")
            ));
        } else if t.is_empty() {
            close_ul(&mut out, &mut in_ul);
        } else {
            close_ul(&mut out, &mut in_ul);
            out.push_str(&format!("<p>{inline}</p>\n"));
        }
    }
    if in_code {
        out.push_str("</code></pre>");
    }
    close_ul(&mut out, &mut in_ul);
    out
}

fn close_ul(out: &mut String, in_ul: &mut bool) {
    if *in_ul {
        out.push_str("</ul>\n");
        *in_ul = false;
    }
}

fn bold_inline(s: &str) -> String {
    // **bold** already stripped above; this keeps the function shape simple
    s.to_string()
}

fn bold_code_inline(s: &str) -> String {
    s.to_string()
}

/// Compact top-N helper used by the brief.
pub fn worst_pages(crawl: &Crawl, n: usize) -> Vec<&Page> {
    let mut pages: Vec<&Page> = crawl
        .pages
        .iter()
        .filter(|p| p.kind == ContentKind::Html)
        .filter(|p| !p.issues.is_empty())
        .collect();
    pages.sort_by_key(|p| std::cmp::Reverse(p.issues.len()));
    pages.truncate(n);
    pages
}

pub fn indexability_breakdown(crawl: &Crawl) -> BTreeMap<String, u32> {
    indexability_counts(crawl)
}

pub fn collected_severities(crawl: &Crawl) -> BTreeMap<String, u32> {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for (key, count) in crawl.issue_counts() {
        if let Some(i) = spec::issue(&key) {
            *m.entry(i.severity.clone()).or_insert(0) += count;
        }
    }
    m
}

pub fn duplicate_groups(crawl: &Crawl) -> Vec<(String, Vec<String>)> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in crawl.pages.iter().filter(|p| p.kind == ContentKind::Html) {
        if let Some(h) = &p.hash {
            groups.entry(h.clone()).or_default().push(p.address.clone());
        }
    }
    let mut out: Vec<(String, Vec<String>)> =
        groups.into_iter().filter(|(_, v)| v.len() > 1).collect();
    out.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    out
}

pub fn content_totals(crawl: &Crawl) -> (u64, u64) {
    let words: u64 = crawl
        .pages
        .iter()
        .map(|p| p.word_count.unwrap_or(0) as u64)
        .sum();
    let chars: u64 = crawl
        .pages
        .iter()
        .filter(|p| p.kind == ContentKind::Html)
        .map(|p| p.size_bytes.unwrap_or(0))
        .sum();
    (words, chars)
}

pub fn keyword_cloud(crawl: &Crawl, n: usize) -> Vec<(String, u32)> {
    let text = crawl
        .pages
        .iter()
        .map(|p| format!("{} {}", p.title().unwrap_or(""), p.h1.join(" ")))
        .collect::<Vec<_>>()
        .join(" ");
    content::top_words(&text, n)
}

pub fn internal_links(crawl: &Crawl) -> BTreeSet<String> {
    crawl
        .links
        .iter()
        .filter(|l| l.is_internal)
        .map(|l| l.to.clone())
        .collect()
}

pub fn indexable_pages(crawl: &Crawl) -> usize {
    crawl
        .pages
        .iter()
        .filter(|p| p.indexability == Indexability::Indexable)
        .count()
}
