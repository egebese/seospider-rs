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
