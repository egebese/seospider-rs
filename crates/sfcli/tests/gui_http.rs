//! The desktop interface, end to end.
//!
//! Starts the real server on an ephemeral port, drives it with the same HTTP calls the UI
//! makes, and loads the page in Chrome to check that the embedded bundle actually boots. These
//! are the checks that caught the empty panes, the wrong tab badge and the filter/grid
//! disagreement; a compile cannot catch any of them.

#[path = "../src/gui.rs"]
mod gui;

use gui::Shared;

use std::time::Duration;

/// Start the window's server on a port of its own.
///
/// The listener is bound here and handed to the server. Choosing a free port number and letting
/// the server bind it later left a gap in which another test took the same port, and this one
/// then drove that test's server: its crawl, its counts.
async fn start() -> (Shared, String) {
    let state = gui::new_state();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind a free port");
    let base = format!("http://{}", listener.local_addr().expect("local address"));
    let shared = state.clone();
    tokio::spawn(async move {
        let _ = gui::serve(shared, listener).await;
    });
    (state, base)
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

/// The values of one column of a grid answer, by the column's name.
fn column(grid: &serde_json::Value, name: &str) -> Vec<String> {
    let index = grid["columns"]
        .as_array()
        .and_then(|columns| columns.iter().position(|c| c == name))
        .unwrap_or_else(|| panic!("the grid has no '{name}' column: {}", grid["columns"]));
    grid["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row[index].as_str().unwrap_or("").to_string())
        .collect()
}

async fn get_json(url: &str) -> serde_json::Value {
    json_of(&reqwest_like_get(url).await.expect("a response"))
}

/// Save `crawl` to a file and open it in the window, the way a user loads a saved crawl.
async fn open_crawl(base: &str, crawl: &sfcore::model::Crawl) {
    let dir = sfcore::tempdir::TempDir::new("gui-open");
    let file = dir.join("crawl.json.gz");
    sfcore::store::save_crawl_file(crawl, &file).expect("save crawl");
    let opened = post_json(
        &format!("{base}/api/open"),
        &serde_json::json!({ "path": file.to_string_lossy() }).to_string(),
    )
    .await
    .expect("open request");
    assert!(opened.contains("\"loaded\":true"), "open failed: {opened}");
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
    assert!(
        index.contains("<title>SEO Spider</title>"),
        "index is not the UI"
    );

    let tabs = get_json(&format!("{base}/api/tabs")).await;
    assert_eq!(
        tabs.as_array().map(|a| a.len()),
        Some(35),
        "tab strip is not 35"
    );
}

/// The page is one embedded file built from `ui/`, and serving it proves nothing about whether
/// it runs: a bundle built against a different API, or cut off mid-file, still answers 200. So a
/// real browser loads it, and the test reads what the page rendered from the server's own data.
#[tokio::test]
async fn the_embedded_page_boots_in_a_browser_and_shows_the_crawl() {
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};

    if sfcore::cdp::find_chrome().is_none() {
        eprintln!("SKIPPED the_embedded_page_boots_in_a_browser: no Chrome on this machine");
        return;
    }
    let (_state, base) = start().await;
    let mut crawl = Crawl {
        pages: vec![Page {
            address: "https://example.com/only-page".into(),
            content_type: Some("text/html".into()),
            status_code: 200,
            status: "OK".into(),
            kind: ContentKind::Html,
            discovery: Discovery::Link,
            is_internal: true,
            indexability: Indexability::Indexable,
            ..Page::default()
        }],
        ..Crawl::default()
    };
    crawl.meta.name = "booted-crawl".into();
    crawl.meta.start_urls = vec!["https://example.com/only-page".into()];
    open_crawl(&base, &crawl).await;

    let browser = sfcore::cdp::Browser::launch().await.expect("launch Chrome");
    let mut page = browser
        .open(&format!("{base}/#/urls?tab=internal&filter=all"))
        .await
        .expect("open the window");
    // The grid arrives after two requests the page makes on its own, so wait for its row.
    let mut text = String::new();
    for _ in 0..100 {
        text = page
            .evaluate("document.body.innerText")
            .await
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();
        if text.contains("https://example.com/only-page") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    page.close().await;
    assert!(
        text.contains("https://example.com/only-page"),
        "the page did not render the crawl's row; it showed: {text}"
    );
}

#[tokio::test]
async fn a_crawl_populates_the_tabs_counts_and_grid() {
    let (state, base) = start().await;

    // A crawl with a real defect so the counts cannot all be zero.
    let started = post_json(
        &format!("{base}/api/crawl"),
        r#"{"url":"http://127.0.0.1:9/","config":{"maxThreads":1}}"#,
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

    let dir = sfcore::tempdir::TempDir::new("gui-open");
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
    let addresses = column(&images, "Address");
    assert!(
        addresses[0].ends_with("p.png"),
        "the Images tab listed {addresses:?}"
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

    let dir = sfcore::tempdir::TempDir::new("gui-sitemaps");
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
    assert_eq!(column(&all, "Address"), ["https://example.com/sitemap.xml"]);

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
    let addresses = column(&in_sitemap, "Address");
    assert!(
        addresses[0].ends_with("in-sitemap"),
        "URLs in Sitemap listed {addresses:?}"
    );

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

    let dir = sfcore::tempdir::TempDir::new("gui-counts");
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

    let dir = sfcore::tempdir::TempDir::new("gui-issues");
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

    drop(state);
}

/// A crawl of `count` pages whose word counts are 1..=count, so a numeric sort is checkable.
fn numbered_crawl(count: u32) -> sfcore::model::Crawl {
    use sfcore::model::{ContentKind, Crawl, Discovery, Indexability, Page};
    let mut crawl = Crawl {
        pages: (1..=count)
            .map(|n| Page {
                address: format!("https://example.com/page-{n}"),
                content_type: Some("text/html".into()),
                status_code: 200,
                status: "OK".into(),
                kind: ContentKind::Html,
                discovery: Discovery::Link,
                is_internal: true,
                indexability: Indexability::Indexable,
                word_count: Some(n),
                ..Page::default()
            })
            .collect(),
        ..Crawl::default()
    };
    crawl.meta.name = "numbered".into();
    crawl.meta.start_urls = vec!["https://example.com/page-1".into()];
    crawl
}

/// The grid is the tab's export, a page at a time.
///
/// It used to be twelve fields this file picked, the same for every tab, so the screen and the
/// CSV of the same tab disagreed. The sort has to be numeric where the cells are numbers: the
/// cells are text, and a text sort puts 100 before 9.
#[tokio::test]
async fn the_grid_pages_sorts_and_searches_the_rows_the_export_writes() {
    let (_state, base) = start().await;
    let crawl = numbered_crawl(120);
    open_crawl(&base, &crawl).await;

    let first = get_json(&format!("{base}/api/tab?tab=internal&filter=all&limit=50")).await;
    let cfg = sfcore::config::SpiderConfig::default();
    let (_, columns, rows) =
        sfcore::exports::tab_rows(&crawl, &cfg, "internal", "all").expect("export rows");
    assert_eq!(
        first["columns"],
        serde_json::json!(columns),
        "the grid's columns are not the export's"
    );
    assert_eq!(first["rows"].as_array().map(Vec::len), Some(50));
    assert_eq!(
        first["count"], 120,
        "count is the filter's rows, not the page's"
    );
    assert_eq!(first["rows"][0], serde_json::json!(rows[0]));

    // The last page is the remainder, not a full page and not empty.
    let last = get_json(&format!(
        "{base}/api/tab?tab=internal&filter=all&limit=50&offset=100"
    ))
    .await;
    assert_eq!(last["rows"].as_array().map(Vec::len), Some(20));
    assert_eq!(last["rows"][19], serde_json::json!(rows[119]));

    let words = columns
        .iter()
        .position(|c| c == "Word Count")
        .expect("a Word Count column");
    let descending = get_json(&format!(
        "{base}/api/tab?tab=internal&filter=all&limit=3&sort={words}&desc=true"
    ))
    .await;
    assert_eq!(
        column(&descending, "Word Count"),
        ["120", "119", "118"],
        "a descending sort of numbers must be numeric"
    );
    let ascending = get_json(&format!(
        "{base}/api/tab?tab=internal&filter=all&limit=3&sort={words}"
    ))
    .await;
    assert_eq!(column(&ascending, "Word Count"), ["1", "2", "3"]);

    // A filter with a threshold is labelled with it, not with the registry's `{0}` pattern.
    let state = get_json(&format!("{base}/api/state")).await;
    let labels: Vec<&str> = state["tabs"]
        .as_array()
        .expect("tabs")
        .iter()
        .flat_map(|tab| tab["filters"].as_array().expect("filters"))
        .filter_map(|filter| filter["label"].as_str())
        .collect();
    assert!(
        labels.contains(&"Over 60 Characters"),
        "the title length filter is not labelled with its limit"
    );
    let patterns: Vec<&&str> = labels.iter().filter(|l| l.contains("{0}")).collect();
    assert!(patterns.is_empty(), "unfilled labels: {patterns:?}");

    // A search narrows the count, keeps the filter's total, and looks at every column.
    let searched = get_json(&format!(
        "{base}/api/tab?tab=internal&filter=all&search=PAGE-12"
    ))
    .await;
    assert_eq!(
        column(&searched, "Address"),
        [
            "https://example.com/page-12",
            "https://example.com/page-120"
        ]
    );
    assert_eq!(searched["count"], 2);
    assert_eq!(searched["total"], 120);
}

/// A download is the engine's export of the same tab and filter, and a refusal is an error the
/// page can show: not a file named after the export with the error inside it.
#[tokio::test]
async fn an_export_downloads_the_tabs_file_and_refuses_what_it_cannot_write() {
    let (_state, base) = start().await;

    let early = reqwest_like_get(&format!("{base}/api/export/tab?tab=internal&format=csv"))
        .await
        .expect("a response");
    assert!(
        early.starts_with("HTTP/1.1 409"),
        "an export with no crawl loaded must be refused: {}",
        &early[..40.min(early.len())]
    );

    let crawl = numbered_crawl(3);
    open_crawl(&base, &crawl).await;

    let csv = reqwest_like_get(&format!(
        "{base}/api/export/tab?tab=internal&filter=all&format=csv"
    ))
    .await
    .expect("a response");
    assert!(csv.starts_with("HTTP/1.1 200"), "export failed: {csv}");
    assert!(
        csv.to_lowercase()
            .contains("content-disposition: attachment; filename=\"internal_all.csv\""),
        "the download is not named after the tab and filter: {csv}"
    );
    let body = body_of(&csv);
    assert_eq!(
        body.lines().count(),
        4,
        "a header and one line per URL, was: {body}"
    );
    assert!(body.lines().next().unwrap_or("").starts_with("Address,"));
    assert!(body.contains("https://example.com/page-3"));

    // Google Sheets is a destination, not a file; the engine's fallback would write a CSV.
    let gsheet = reqwest_like_get(&format!(
        "{base}/api/export/tab?tab=internal&filter=all&format=gsheet"
    ))
    .await
    .expect("a response");
    assert!(gsheet.starts_with("HTTP/1.1 400"), "gsheet was accepted");

    let unknown = reqwest_like_get(&format!(
        "{base}/api/export/tab?tab=internal&filter=no_such_filter&format=csv"
    ))
    .await
    .expect("a response");
    assert!(
        unknown.starts_with("HTTP/1.1 422"),
        "a filter the tab does not have must not export the whole tab"
    );
}

/// A crawl's configuration arrives in the profile's own key names and is checked, not skimmed.
#[tokio::test]
async fn a_crawl_request_is_validated_before_anything_starts() {
    let (_state, base) = start().await;

    // A field the server does not know is a client built against another API; ignoring it
    // would start a crawl that silently lacks what the user asked for.
    let stale = post_json(
        &format!("{base}/api/crawl"),
        r#"{"url":"http://127.0.0.1:9/","threads":1}"#,
    )
    .await
    .expect("a response");
    assert!(
        stale.starts_with("HTTP/1.1 4"),
        "an unknown field was accepted: {}",
        &stale[..40.min(stale.len())]
    );

    let bad_value = post_json(
        &format!("{base}/api/crawl"),
        r#"{"url":"http://127.0.0.1:9/","config":{"crawlerMode":"TELEPATHY"}}"#,
    )
    .await
    .expect("a response");
    assert!(
        bad_value.starts_with("HTTP/1.1 400"),
        "an invalid setting was accepted: {bad_value}"
    );

    let bad_list = post_json(
        &format!("{base}/api/crawl"),
        r#"{"urls":["http://127.0.0.1:9/","ftp://example.com/"]}"#,
    )
    .await
    .expect("a response");
    assert!(
        bad_list.starts_with("HTTP/1.1 400"),
        "a list with a non-HTTP URL was accepted"
    );

    let progress = get_json(&format!("{base}/api/progress")).await;
    assert_eq!(
        progress["running"], false,
        "a refused request must not leave a crawl running"
    );
}

/// One crawl at a time, and Stop ends it with what it has.
///
/// The site answers slowly and links on forever, so the crawl is still running whenever the
/// test looks: a second start has to be refused, and only the stop can end it.
#[tokio::test]
async fn a_running_crawl_refuses_a_second_and_stops_on_request() {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    let next = Arc::new(AtomicU32::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(move || {
        let next = next.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(40)).await;
            let n = next.fetch_add(1, Ordering::SeqCst);
            axum::response::Html(format!(
                "<html><head><title>Page {n}</title></head><body>\
                 <a href=\"/p{}\">a</a> <a href=\"/p{}\">b</a></body></html>",
                2 * n + 1,
                2 * n + 2
            ))
        }
    });
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let (_state, base) = start().await;
    let request =
        serde_json::json!({ "url": format!("{site}/"), "config": { "maxThreads": 2 } }).to_string();
    let started = post_json(&format!("{base}/api/crawl"), &request)
        .await
        .expect("a response");
    assert!(started.starts_with("HTTP/1.1 200"), "crawl not accepted");

    // Wait until pages are actually coming back, so the stop has something to keep.
    let mut done = 0;
    for _ in 0..100 {
        let progress = get_json(&format!("{base}/api/progress")).await;
        assert_eq!(progress["running"], true, "the crawl ended on its own");
        done = progress["done"].as_u64().unwrap_or(0);
        if done >= 5 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(done >= 5, "the crawl made no progress");

    let second = post_json(&format!("{base}/api/crawl"), &request)
        .await
        .expect("a response");
    assert!(
        second.starts_with("HTTP/1.1 409"),
        "a second crawl was started over the first"
    );

    let stop = post_json(&format!("{base}/api/stop"), "")
        .await
        .expect("a response");
    assert!(stop.starts_with("HTTP/1.1 200"), "stop was refused: {stop}");

    let mut state = serde_json::Value::Null;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        state = get_json(&format!("{base}/api/state")).await;
        if state["running"] == false {
            break;
        }
    }
    assert_eq!(state["running"], false, "the crawl did not stop within 5s");
    assert!(
        state["status"]
            .as_str()
            .unwrap_or("")
            .starts_with("Crawl stopped"),
        "status was {}",
        state["status"]
    );
    let urls = state["urls"].as_u64().unwrap_or(0);
    assert!(
        urls >= done,
        "the stopped crawl kept {urls} URLs after reporting {done} done"
    );

    // Nothing more is requested once it has stopped.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let later = get_json(&format!("{base}/api/state")).await;
    assert_eq!(later["urls"], state["urls"]);
    let again = post_json(&format!("{base}/api/stop"), "")
        .await
        .expect("a response");
    assert!(
        again.starts_with("HTTP/1.1 409"),
        "stop with no crawl running must say so"
    );
}
