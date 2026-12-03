//! End-to-end: serve a small site in-process, crawl it, and assert the analysis the way
//! the Spider would report it.

use sfcore::config::SpiderConfig;
use sfcore::crawl::{self, CrawlMode};
use sfcore::exports::{self, OutFormat};
use sfcore::model::Indexability;
use sfcore::spec;
use std::collections::HashMap;
use std::sync::Arc;

const HOME: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Home</title>
<meta name="description" content="Home page description that is long enough for the check.">
<link rel="canonical" href="BASE/">
<link rel="alternate" hreflang="de" href="BASE/de">
</head><body><h1>Home</h1>
<a href="/a">A</a> <a href="/b">B</a> <a href="/missing">Missing</a> <a href="/redir">Redirect</a>
<a href="/private/secret">Private</a>
<img src="/pic.png" alt="">
</body></html>"#;

const PAGE_A: &str = r#"<!doctype html><html lang="en"><head><title>Home</title>
<meta name="description" content="Home page description that is long enough for the check."></head>
<body><h1>Home</h1><a href="/">Home</a></body></html>"#;

const PAGE_B: &str = r#"<!doctype html><html><head><title>B page</title>
<link rel="canonical" href="BASE/a"></head><body><a href="BASE/a">A</a></body></html>"#;

const ORPHAN: &str = r#"<!doctype html><html><head><title>Orphan</title></head><body><h1>Orphan</h1><p>In the sitemap only.</p></body></html>"#;

fn site() -> HashMap<String, (&'static str, &'static str)> {
    let mut m: HashMap<String, (&'static str, &'static str)> = HashMap::new();
    m.insert("/".into(), ("text/html", HOME));
    m.insert("/a".into(), ("text/html", PAGE_A));
    m.insert("/b".into(), ("text/html", PAGE_B));
    m.insert("/orphan".into(), ("text/html", ORPHAN));
    m.insert(
        "/robots.txt".into(),
        (
            "text/plain",
            "User-agent: *\nDisallow: /private\nSitemap: BASE/sitemap.xml\n",
        ),
    );
    m.insert(
        "/sitemap.xml".into(),
        (
            "application/xml",
            r#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>BASE/orphan</loc></url></urlset>"#,
        ),
    );
    m
}

/// Serve the site on an ephemeral port. `BASE` in bodies becomes the request origin.
async fn serve() -> String {
    let table = Arc::new(site());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .fallback(move |req: axum::extract::Request| {
            let table = table.clone();
            async move {
                let path = req.uri().path().to_string();
                let host = req
                    .headers()
                    .get("host")
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("127.0.0.1")
                    .to_string();
                let base = format!("http://{host}");
                match table.get(&path) {
                    Some((ct, body)) => axum::response::Response::builder()
                        .header("content-type", *ct)
                        .body(axum::body::Body::from(body.replace("BASE", &base)))
                        .unwrap(),
                    None => axum::response::Response::builder()
                        .status(404)
                        .header("content-type", "text/html")
                        .body(axum::body::Body::from(
                            "<html><head><title>Not found</title></head><body><h1>Not found</h1></body></html>".to_string(),
                        ))
                        .unwrap(),
                }
            }
        })
        .with_state(());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn crawls_analyses_and_exports() {
    let base = serve().await;
    let cfg = SpiderConfig {
        start_urls: vec![format!("{base}/")],
        threads: 4,
        ..SpiderConfig::default()
    };
    let c = crawl::run(cfg.clone(), CrawlMode::Spider, None).await;

    assert!(
        c.pages.len() >= 5,
        "expected the crawl to reach pages, got {}: {:?}",
        c.pages.len(),
        c.pages.iter().map(|p| &p.address).collect::<Vec<_>>()
    );

    let home = c.by_url(&format!("{base}/")).expect("home crawled");
    assert_eq!(home.status_code, 200);
    assert_eq!(home.indexability, Indexability::Indexable);
    assert_eq!(home.title(), Some("Home"));

    let a = c.by_url(&format!("{base}/a")).expect("a crawled");
    assert!(
        a.issues.contains(&"TITLE_DUPLICATE".to_string()),
        "expected duplicate title, got {:?}",
        a.issues
    );
    assert!(!a.issues.contains(&"TITLE_MISSING".to_string()));

    let b = c.by_url(&format!("{base}/b")).expect("b crawled");
    assert_eq!(b.indexability, Indexability::NonIndexable);
    assert_eq!(b.indexability_status.as_deref(), Some("Canonicalised"));
    assert!(b.issues.contains(&"CANONICALS_CANONICALISED".to_string()));

    let missing = c.by_url(&format!("{base}/missing")).expect("404 crawled");
    assert_eq!(missing.status_code, 404);
    assert_eq!(missing.indexability_status.as_deref(), Some("Client Error"));
    assert!(missing
        .issues
        .contains(&"RESPONSE_CODE_INTERNAL_CLIENT_ERROR".to_string()));

    let blocked = c
        .by_url(&format!("{base}/private/secret"))
        .expect("robots-blocked row exists");
    assert_eq!(blocked.status_code, 0);
    assert_eq!(
        blocked.indexability_status.as_deref(),
        Some("Blocked by robots.txt")
    );

    let orphan = c
        .by_url(&format!("{base}/orphan"))
        .expect("sitemap URL crawled");
    assert!(orphan.in_sitemap);
    assert_eq!(orphan.unique_inlinks, 0);
    assert!(orphan.issues.contains(&"SITEMAPS_ORPHAN_URL".to_string()));

    assert!(home.hreflang.iter().any(|h| h.lang == "de"));
    assert!(home
        .issues
        .contains(&"HREFLANG_MISSING_RETURN_LINKS".to_string()));
    assert!(home.issues.contains(&"IMAGES_MISSING_ALT_TEXT".to_string()));

    let counts = c.issue_counts();
    assert!(!counts.is_empty());
    assert!(counts.keys().all(|k| spec::issue(k).is_some()));

    let dir = std::env::temp_dir().join(format!("sf-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path =
        exports::export_tab(&c, &cfg, "Internal", "All", OutFormat::Csv, &dir).expect("export");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("Address,"));
    assert!(text.lines().count() >= 2);
    let issue_path = exports::run_bulk_export(&c, &cfg, "all_issues", OutFormat::Csv, &dir)
        .expect("issues export");
    assert!(std::fs::read_to_string(issue_path).unwrap().lines().count() > 1);
    let _ = std::fs::remove_dir_all(&dir);

    let brief = sfcore::brief::build(&c, &cfg);
    assert!(brief.markdown.contains("## Priority issues"));
    let html = sfcore::dashboard::render_html(&c, &cfg, &brief.markdown);
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("const DATA = "));
    assert!(html.contains("Copy AI brief"));

    let report = sfcore::reports::generate(
        &c,
        &cfg,
        "issues_overview",
        OutFormat::Json,
        &std::env::temp_dir(),
    );
    assert!(report.is_ok());
}
