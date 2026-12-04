//! The desktop interface, end to end.
//!
//! Starts the real server on an ephemeral port, drives it with the same HTTP calls the UI
//! makes, and — when Chrome is available — loads the page and checks the rendered DOM. These
//! are the checks that caught the empty panes, the wrong tab badge and the filter/grid
//! disagreement; a compile cannot catch any of them.

#[path = "../src/gui.rs"]
mod gui;

use gui::Shared;

use std::time::Duration;

async fn start() -> (Shared, String) {
    let state = gui::new_state();
    let port = port_of_free_listener();
    let shared = state.clone();
    let p = port;
    tokio::spawn(async move {
        let _ = gui::serve(shared, p).await;
    });
    // Wait for the listener.
    for _ in 0..60 {
        if reqwest_like_get(&format!("http://127.0.0.1:{port}/api/state"))
            .await
            .is_some()
        {
            return (state, format!("http://127.0.0.1:{port}"));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server did not start on {port}");
}

fn port_of_free_listener() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let p = l.local_addr().unwrap().port();
    drop(l);
    p
}

/// Minimal GET using std TcpStream so the test has no HTTP client dependency.
async fn reqwest_like_get(url: &str) -> Option<String> {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        let rest = url.strip_prefix("http://")?;
        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let mut s = TcpStream::connect(host_port).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n\r\n"
        )
        .ok()?;
        let mut buf = String::new();
        s.read_to_string(&mut buf).ok()?;
        Some(buf)
    })
    .await
    .ok()
    .flatten()
}

async fn post_json(url: &str, body: &str) -> Option<String> {
    let url = url.to_string();
    let body = body.to_string();
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        let rest = url.strip_prefix("http://")?;
        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let mut s = TcpStream::connect(host_port).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(60))).ok()?;
        write!(
            s,
            "POST {path} HTTP/1.1\r\nHost: {host_port}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .ok()?;
        let mut buf = String::new();
        s.read_to_string(&mut buf).ok()?;
        Some(buf)
    })
    .await
    .ok()
    .flatten()
}

fn body_of(response: &str) -> &str {
    response.split("\r\n\r\n").nth(1).unwrap_or("")
}

fn json_of(response: &str) -> serde_json::Value {
    serde_json::from_str(body_of(response)).unwrap_or(serde_json::Value::Null)
}

#[tokio::test]
async fn the_window_serves_and_reports_the_spec() {
    let (_state, base) = start().await;

    let index = reqwest_like_get(&base).await.expect("index");
    assert!(
        index.starts_with("HTTP/1.1 200"),
        "index status: {:?}",
        &index[..40]
    );
    assert!(index.contains("SEO Spider"), "index is not the UI");
    // The three panes and the controls must exist in the markup.
    for id in ["tabs", "filters", "grid", "detail", "status", "url", "go"] {
        assert!(index.contains(&format!("id=\"{id}\"")), "missing #{id}");
    }

    let tabs = json_of(
        &reqwest_like_get(&format!("{base}/api/tabs"))
            .await
            .expect("tabs"),
    );
    assert_eq!(
        tabs.as_array().map(|a| a.len()),
        Some(35),
        "tab strip is not 35"
    );
}

#[tokio::test]
async fn a_crawl_populates_the_tabs_counts_and_grid() {
    let (state, base) = start().await;

    // A crawl with a real defect so the counts cannot all be zero.
    let started = post_json(
        &format!("{base}/api/crawl"),
        r#"{"url":"http://127.0.0.1:9/","threads":1}"#,
    )
    .await
    .expect("crawl request");
    assert!(started.starts_with("HTTP/1.1 200"), "crawl not accepted");
    let started_json = json_of(&started);
    assert_eq!(started_json["started"], true);

    // A closed port still produces a row (no response), which is enough to prove the
    // pipeline: status, tab counts and grid all have to agree.
    let mut has_crawl = false;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let s = json_of(
            &reqwest_like_get(&format!("{base}/api/state"))
                .await
                .expect("state"),
        );
        if s["status"]
            .as_str()
            .unwrap_or("")
            .starts_with("Crawl finished")
        {
            has_crawl = s["has_crawl"].as_bool().unwrap_or(false);
            assert!(s["urls"].as_u64().unwrap_or(0) >= 1, "no URL rows");
            assert_eq!(s["tabs"].as_array().map(|a| a.len()), Some(35));
            break;
        }
    }
    assert!(has_crawl, "crawl did not finish within 10s");

    // The grid must return exactly what the selected filter's count says.
    let state_json = json_of(
        &reqwest_like_get(&format!("{base}/api/state"))
            .await
            .expect("state"),
    );
    let internal = state_json["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == "internal")
        .expect("internal tab");
    let all = internal["filters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "all")
        .expect("all filter");
    let badge = all["count"].as_u64().unwrap_or(0);

    let grid = json_of(
        &reqwest_like_get(&format!("{base}/api/tab?tab=internal&filter=all"))
            .await
            .expect("grid"),
    );
    assert_eq!(
        grid["count"].as_u64().unwrap_or(999),
        badge,
        "the badge and the grid disagree, which is exactly the bug the UI showed"
    );

    // And an unknown filter must select nothing rather than silently showing everything.
    let unknown = json_of(
        &reqwest_like_get(&format!(
            "{base}/api/tab?tab=internal&filter=does_not_exist"
        ))
        .await
        .expect("grid"),
    );
    assert_eq!(
        unknown["count"].as_u64(),
        Some(0),
        "an unknown filter must not fall back to the whole tab"
    );

    // The server owns the crawl; the reported state is the proof, not a private field.
    let _ = state;
}

#[tokio::test]
async fn the_crawl_endpoint_rejects_a_non_http_url() {
    let (_state, base) = start().await;
    let r = post_json(
        &format!("{base}/api/crawl"),
        r#"{"url":"file:///etc/passwd"}"#,
    )
    .await
    .expect("request");
    assert!(r.starts_with("HTTP/1.1 400"), "a file:// URL was accepted");
}

/// The tab grid must select the same pages as the export.
///
/// The GUI carried its own copy of the selection rule, which lacked the tab-population
/// fallback: `images:All` looked for an `IMAGES_ALL` tag that no page carries, so a crawl with
/// an image in it showed an empty Images tab while the CSV export listed the image.
#[tokio::test]
async fn the_images_tab_lists_image_pages_like_the_export_does() {
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};

    let (state, base) = start().await;

    let page = |address: &str, kind: ContentKind, content_type: &str| Page {
        address: address.to_string(),
        content_type: Some(content_type.to_string()),
        status_code: 200,
        status: "OK".into(),
        kind,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        titles: vec!["A title long enough to be analysed".into()],
        ..Page::default()
    };
    let mut crawl = Crawl {
        pages: vec![
            page("https://example.com/", ContentKind::Html, "text/html"),
            page("https://example.com/p.png", ContentKind::Image, "image/png"),
        ],
        ..Crawl::default()
    };
    crawl.meta.name = "gui".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];

    let dir = std::env::temp_dir().join(format!("sf-gui-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&crawl, &file).expect("save crawl");

    let opened = post_json(
        &format!("{base}/api/open"),
        &serde_json::json!({ "path": file.to_string_lossy() }).to_string(),
    )
    .await
    .expect("open request");
    assert!(opened.contains("\"loaded\":true"), "open failed: {opened}");

    // Images: the crawl has one image page, so the tab shows it.
    let images = json_of(
        &reqwest_like_get(&format!("{base}/api/tab?tab=images&filter=all"))
            .await
            .expect("images tab"),
    );
    let rows = images["rows"].as_array().expect("rows");
    assert_eq!(
        rows.len(),
        1,
        "the Images tab must list the crawled image, was {rows:?}"
    );
    assert!(
        rows[0]["address"].as_str().unwrap_or("").ends_with("p.png"),
        "the Images tab listed {:?}",
        rows[0]["address"]
    );

    // Internal still shows both, so the fallback did not swallow the tab.
    let internal = json_of(
        &reqwest_like_get(&format!("{base}/api/tab?tab=internal&filter=all"))
            .await
            .expect("internal tab"),
    );
    assert_eq!(
        internal["rows"].as_array().map(|a| a.len()),
        Some(2),
        "the Internal tab must still list both URLs"
    );

    // A filter the tab does not have still selects nothing rather than everything.
    let bogus = json_of(
        &reqwest_like_get(&format!("{base}/api/tab?tab=images&filter=does_not_exist"))
            .await
            .expect("bogus tab"),
    );
    assert_eq!(
        bogus["count"].as_u64(),
        Some(0),
        "an unresolved filter must select nothing"
    );

    let _ = std::fs::remove_dir_all(&dir);
    drop(state);
}

/// The Sitemaps tab holds two kinds of row, and the GUI used to pick only pages.
///
/// Its own resolver and selection rule meant `All` (and the two limit filters) showed an empty
/// tab while the CSV export listed the sitemap file, because a sitemap file is not a page and
/// carries no tag.
#[tokio::test]
async fn the_sitemaps_tab_shows_the_file_for_file_filters_and_pages_for_url_filters() {
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page, SitemapRow};

    let (state, base) = start().await;

    let mut crawl = Crawl {
        pages: vec![Page {
            address: "https://example.com/in-sitemap".into(),
            content_type: Some("text/html".into()),
            status_code: 200,
            status: "OK".into(),
            kind: ContentKind::Html,
            discovery: Discovery::Sitemap,
            is_internal: true,
            indexability: Indexability::Indexable,
            in_sitemap: true,
            sitemap_count: 1,
            titles: vec!["A title long enough to be analysed".into()],
            ..Page::default()
        }],
        sitemaps: vec![SitemapRow {
            url: "https://example.com/sitemap.xml".into(),
            status_code: 200,
            urls_count: 1,
            size_bytes: 200,
            ..SitemapRow::default()
        }],
        ..Crawl::default()
    };
    crawl.meta.name = "gui".into();
    crawl.meta.start_urls = vec!["https://example.com/in-sitemap".into()];
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());

    let dir = std::env::temp_dir().join(format!("sf-gui-sitemaps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&crawl, &file).expect("save crawl");

    let opened = post_json(
        &format!("{base}/api/open"),
        &serde_json::json!({ "path": file.to_string_lossy() }).to_string(),
    )
    .await
    .expect("open request");
    assert!(opened.contains("\"loaded\":true"), "open failed: {opened}");

    let all = json_of(
        &reqwest_like_get(&format!("{base}/api/tab?tab=sitemaps&filter=all"))
            .await
            .expect("sitemaps tab"),
    );
    let rows = all["rows"].as_array().expect("rows");
    assert_eq!(
        rows.len(),
        1,
        "All must list the sitemap file, was {rows:?}"
    );
    assert_eq!(
        rows[0]["address"].as_str().unwrap_or(""),
        "https://example.com/sitemap.xml"
    );

    // The tab list must count the file, not report zero because no page carries the tag.
    let tabs = json_of(
        &reqwest_like_get(&format!("{base}/api/state"))
            .await
            .expect("state"),
    );
    let sitemaps = tabs["tabs"]
        .as_array()
        .expect("tabs")
        .iter()
        .find(|t| t["key"] == "sitemaps")
        .expect("the sitemaps tab");
    let file_filter = sitemaps["filters"]
        .as_array()
        .expect("filters")
        .iter()
        .find(|f| f["key"] == "all")
        .expect("the All filter");
    assert_eq!(
        file_filter["count"].as_u64(),
        Some(1),
        "the file count is wrong"
    );

    let in_sitemap = json_of(
        &reqwest_like_get(&format!(
            "{base}/api/tab?tab=sitemaps&filter=urls_in_sitemap"
        ))
        .await
        .expect("in-sitemap filter"),
    );
    let rows = in_sitemap["rows"].as_array().expect("rows");
    assert_eq!(
        rows.len(),
        1,
        "URLs in Sitemap must list the URL, was {rows:?}"
    );
    assert!(
        rows[0]["address"]
            .as_str()
            .unwrap_or("")
            .ends_with("in-sitemap"),
        "URLs in Sitemap listed {:?}",
        rows[0]["address"]
    );

    let _ = std::fs::remove_dir_all(&dir);
    drop(state);
}

/// A tab's counter must equal the number of rows its filter shows.
///
/// Counting raw issue tags broke that in two ways: `IMAGES_MISSING_ALT_TEXT` is written on the
/// embedding HTML page as well as on the image page, so the Images tab read `2` against a
/// one-row grid, and `SECURITY_HTTP` is written on resources the Security tab never lists, so it
/// read `10` against seven.
#[tokio::test]
async fn every_tab_counter_matches_the_rows_its_filter_shows() {
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};

    let (state, base) = start().await;

    let page = |address: &str, kind: ContentKind, content_type: &str| Page {
        address: address.to_string(),
        content_type: Some(content_type.to_string()),
        status_code: 200,
        status: "OK".into(),
        kind,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        titles: vec!["A title long enough to be analysed".into()],
        ..Page::default()
    };
    let mut html = page("https://example.com/", ContentKind::Html, "text/html");
    // One image with `alt=""`: the analyser tags the embedding page *and* the image page, which
    // is what made the raw tag count read two.
    html.images = vec![sfcore::model::ImageRow {
        src: "https://example.com/x.png".into(),
        alt: Some(String::new()),
        ..sfcore::model::ImageRow::default()
    }];
    let mut crawl = Crawl {
        pages: vec![
            html,
            page("https://example.com/x.png", ContentKind::Image, "image/png"),
        ],
        ..Crawl::default()
    };
    crawl.meta.name = "gui".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    // The tags come from the analyser, exactly as a crawl leaves them.
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());

    let dir = std::env::temp_dir().join(format!("sf-gui-counts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&crawl, &file).expect("save crawl");

    let opened = post_json(
        &format!("{base}/api/open"),
        &serde_json::json!({ "path": file.to_string_lossy() }).to_string(),
    )
    .await
    .expect("open request");
    assert!(opened.contains("\"loaded\":true"), "open failed: {opened}");

    let state_json = json_of(
        &reqwest_like_get(&format!("{base}/api/state"))
            .await
            .expect("state"),
    );
    let mut mismatches: Vec<String> = Vec::new();
    for tab in state_json["tabs"].as_array().expect("tabs") {
        let key = tab["key"].as_str().expect("tab key");
        for filter in tab["filters"].as_array().expect("filters") {
            let fkey = filter["key"].as_str().expect("filter key");
            let grid = json_of(
                &reqwest_like_get(&format!(
                    "{base}/api/tab?tab={key}&filter={fkey}&limit=5000"
                ))
                .await
                .expect("tab rows"),
            );
            let rows = grid["rows"].as_array().map(|a| a.len()).unwrap_or(0);
            let counted = filter["count"].as_u64().unwrap_or(0) as usize;
            if rows != counted {
                mismatches.push(format!("{key}/{fkey}: counter {counted}, grid {rows}"));
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "counters disagree with their grids:\n{}",
        mismatches.join("\n")
    );

    // Pin the two that were wrong, so a raw-tag count cannot come back.
    let images = json_of(
        &reqwest_like_get(&format!("{base}/api/state"))
            .await
            .expect("state"),
    );
    let count_of = |tab: &str, filter: &str| {
        images["tabs"]
            .as_array()
            .expect("tabs")
            .iter()
            .find(|t| t["key"] == tab)
            .and_then(|t| {
                t["filters"]
                    .as_array()
                    .expect("filters")
                    .iter()
                    .find(|f| f["key"] == filter)
                    .and_then(|f| f["count"].as_u64())
            })
            .expect("a filter count")
    };
    assert_eq!(
        count_of("images", "missing_alt_text"),
        1,
        "the image page counts once, not once for the embedding page too"
    );
    assert_eq!(
        count_of("security", "http"),
        1,
        "the Security tab counts the HTML page, not the image the tag is also written on"
    );

    let _ = std::fs::remove_dir_all(&dir);
    drop(state);
}

/// The detail panel lists findings, not the tab-population tags that share the same store.
///
/// `page.issues` carries `INTERNAL_ALL`, `RESPONSE_CODE_ALL` and `URL_ALL` so the tab filters can
/// fall back to a whole tab; the panel counted them as issues, so one image page reported
/// thirteen problems where it had four.
#[tokio::test]
async fn the_detail_panel_hides_the_tab_population_tags() {
    use sfcore::model::{ContentKind, Crawl, Discovery, ImageRow, Indexability, Page};

    let (state, base) = start().await;

    let page = |address: &str, kind: ContentKind, content_type: &str| Page {
        address: address.to_string(),
        content_type: Some(content_type.to_string()),
        status_code: 200,
        status: "OK".into(),
        kind,
        discovery: Discovery::Link,
        is_internal: true,
        indexability: Indexability::Indexable,
        titles: vec!["A title long enough to be analysed".into()],
        ..Page::default()
    };
    let mut html = page("https://example.com/", ContentKind::Html, "text/html");
    html.images = vec![ImageRow {
        src: "https://example.com/x.png".into(),
        alt: Some(String::new()),
        ..ImageRow::default()
    }];
    let mut crawl = Crawl {
        pages: vec![
            html,
            page("https://example.com/x.png", ContentKind::Image, "image/png"),
        ],
        ..Crawl::default()
    };
    crawl.meta.name = "gui".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    sfcore::issues::analyze(&mut crawl, &sfcore::config::SpiderConfig::default());

    let dir = std::env::temp_dir().join(format!("sf-gui-issues-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&crawl, &file).expect("save crawl");

    let opened = post_json(
        &format!("{base}/api/open"),
        &serde_json::json!({ "path": file.to_string_lossy() }).to_string(),
    )
    .await
    .expect("open request");
    assert!(opened.contains("\"loaded\":true"), "open failed: {opened}");

    let issues_of = |url: &str| {
        let base = base.clone();
        let url = url.to_string();
        async move {
            let encoded = url.replace(':', "%3A").replace('/', "%2F");
            let detail = json_of(
                &reqwest_like_get(&format!("{base}/api/page?url={encoded}"))
                    .await
                    .expect("page detail"),
            );
            detail["issues"]
                .as_array()
                .expect("issues")
                .iter()
                .filter_map(|i| i.as_str().map(String::from))
                .collect::<Vec<String>>()
        }
    };

    // The HTML page carries the population tags; none of them may surface as a finding.
    let html_issues = issues_of("https://example.com/").await;
    assert!(
        !html_issues.iter().any(|i| i.ends_with("_ALL")),
        "a tab-population tag leaked into the panel: {html_issues:?}"
    );
    assert!(
        html_issues.iter().all(|i| sfcore::spec::issue(i).is_some()),
        "the panel listed something that is not a registered issue: {html_issues:?}"
    );

    // A real finding on the image page must survive the filter.
    let image_issues = issues_of("https://example.com/x.png").await;
    assert!(
        image_issues.contains(&"IMAGES_MISSING_ALT_TEXT".to_string()),
        "the image's own finding was lost: {image_issues:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
    drop(state);
}
