//! The MCP surface, exercised over the real HTTP transport.
//!
//! The 44 tools from the 25.2.0 distribution are the agent-facing half of the port, so it is
//! not enough that they are *advertised*: each one must also reach a dispatch arm. A tool
//! listed in `tools/list` with no matching arm answers "unknown tool", which is exactly the
//! failure a source-level check cannot see.
//!
//! The test also asserts that every tool named in `spec/mcp_tools.json` is advertised, so the
//! extracted vocabulary and the implementation cannot drift.

use serde_json::{json, Value};

/// A spawned server that cannot outlive the test.
///
/// `child.kill()` placed after the assertions never runs when an assertion panics, which is
/// how a stray `sf-mcp` was left listening after an injected-failure run. Killing in `Drop`
/// makes the cleanup unconditional.
/// Points `SEO_SPIDER_HOME` at a scratch directory and restores it on drop.
///
/// The server process inherits this variable, so the test has to set it in-process; restoring
/// it in `Drop` means a failing assertion cannot leave the path behind for whatever runs next.
/// Both tests that need a store point `SEO_SPIDER_HOME` at their own directory, so they must
/// not run at the same time. Without this, one test's store is opened while the other test's
/// override is in effect, and the SQLite file is either the wrong one or locked.
static HOME_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct HomeOverride {
    saved: Option<String>,
}

impl HomeOverride {
    fn to(path: &str) -> HomeOverride {
        let saved = std::env::var("SEO_SPIDER_HOME").ok();
        std::env::set_var("SEO_SPIDER_HOME", path);
        HomeOverride { saved }
    }
}

impl Drop for HomeOverride {
    fn drop(&mut self) {
        match &self.saved {
            Some(v) => std::env::set_var("SEO_SPIDER_HOME", v),
            None => std::env::remove_var("SEO_SPIDER_HOME"),
        }
    }
}

struct Server {
    child: tokio::process::Child,
}

impl Server {
    async fn start(port: u16) -> Server {
        let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_sf-mcp"))
            .args(["--transport", "http", "--port", &port.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("spawn sf-mcp");
        Server { child }
    }

    /// Wait for `/health`, so a slow start cannot masquerade as a failure.
    /// Start the server with `--allowed-directory dir`.
    async fn start_in(port: u16, dir: &std::path::Path) -> Server {
        let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_sf-mcp"))
            .args([
                "--transport",
                "http",
                "--port",
                &port.to_string(),
                "--allowed-directory",
                &dir.to_string_lossy(),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("spawn sf-mcp");
        Server { child }
    }

    async fn wait_ready(&mut self, client: &reqwest::Client, base: &str) {
        for _ in 0..200 {
            if let Ok(r) = client.get(format!("{base}/health")).send().await {
                if r.status().is_success() {
                    return;
                }
            }
            if let Ok(Some(status)) = self.child.try_wait() {
                panic!("sf-mcp exited during startup: {status}");
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("sf-mcp never answered /health on {base}");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // `kill_on_drop` handles the common case; this covers a process that already exited.
        let _ = self.child.start_kill();
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.local_addr().expect("addr").port()
}

/// Wait until the background task reaches a terminal state.
///
/// `sf_export_seo_element_urls` writes in the background and returns a task id, so a file it was
/// asked to write does not exist yet when the call returns. Asserting on the file straight away
/// worked only while the write was synchronous.
async fn wait_for_task(client: &reqwest::Client, base: &str) -> String {
    let mut last = String::new();
    for _ in 0..600 {
        let status = rpc(
            client,
            base,
            serde_json::json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "sf_task_status", "arguments": {}}
            }),
        )
        .await;
        last = status["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        if last.contains("\"succeeded\"")
            || last.contains("\"failed\"")
            || last.contains("\"cancelled\"")
        {
            return last;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    last
}

async fn rpc(client: &reqwest::Client, base: &str, body: Value) -> Value {
    client
        .post(format!("{base}/mcp"))
        .json(&body)
        .send()
        .await
        .expect("post")
        .json()
        .await
        .expect("json")
}

#[tokio::test]
async fn every_advertised_tool_reaches_a_dispatch_arm() {
    let port = free_port();
    let mut server = Server::start(port).await;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    server.wait_ready(&client, &base).await;

    let init = rpc(
        &client,
        &base,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2024-11-05","capabilities":{},
            "clientInfo":{"name":"surface-test","version":"1"}}}),
    )
    .await;
    assert!(init.get("error").is_none(), "initialize failed: {init}");

    let list = rpc(
        &client,
        &base,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    )
    .await;
    let names: Vec<String> = list
        .pointer("/result/tools")
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| t.get("name").and_then(|n| n.as_str()).map(str::to_string))
                .collect()
        })
        .expect("tools/list returned no tools");
    assert!(
        names.len() >= 44,
        "only {} tools advertised, expected at least the 44 from the distribution",
        names.len()
    );

    // Every tool the extracted spec names must be advertised.
    let missing: Vec<&str> = sfcore::spec::MCP_TOOLS
        .iter()
        .map(|t| t.name.as_str())
        .filter(|n| !names.iter().any(|a| a == n))
        .collect();
    assert!(
        missing.is_empty(),
        "spec tools not advertised by the server: {missing:?}"
    );

    // And every advertised tool must dispatch. A tool with missing arguments legitimately
    // answers isError:true; a tool with no dispatch arm answers "unknown tool".
    let mut undispatched: Vec<String> = Vec::new();
    let mut rpc_errors: Vec<(String, Value)> = Vec::new();
    for name in &names {
        let response = rpc(
            &client,
            &base,
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call",
                   "params":{"name": name, "arguments": {}}}),
        )
        .await;
        if let Some(err) = response.get("error") {
            rpc_errors.push((name.clone(), err.clone()));
            continue;
        }
        let text = response
            .pointer("/result/content/0/text")
            .and_then(|t| t.as_str())
            .unwrap_or("");
        if text.contains("unknown tool") {
            undispatched.push(name.clone());
        }
    }

    drop(server);
    server_gone(&client, &base).await;

    assert!(
        rpc_errors.is_empty(),
        "tools/call returned JSON-RPC errors instead of results: {rpc_errors:?}"
    );
    assert!(
        undispatched.is_empty(),
        "advertised but not dispatched: {undispatched:?}"
    );
}

#[tokio::test]
async fn an_unknown_method_and_an_unknown_tool_are_distinguishable() {
    // A client must be able to tell "this server is too old" (-32601) apart from "that tool
    // exists but rejected the arguments" (a result with isError).
    let port = free_port();
    let mut server = Server::start(port).await;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    server.wait_ready(&client, &base).await;

    let unknown_method = rpc(
        &client,
        &base,
        json!({"jsonrpc":"2.0","id":1,"method":"does/not/exist"}),
    )
    .await;
    assert_eq!(
        unknown_method
            .pointer("/error/code")
            .and_then(|c| c.as_i64()),
        Some(-32601),
        "unknown methods must be -32601: {unknown_method}"
    );

    let unknown_tool = rpc(
        &client,
        &base,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
               "params":{"name":"sf_there_is_no_such_tool","arguments":{}}}),
    )
    .await;
    assert!(
        unknown_tool.get("error").is_none(),
        "an unknown tool must be a tool-level error, not a protocol error: {unknown_tool}"
    );
    assert_eq!(
        unknown_tool
            .pointer("/result/isError")
            .and_then(|v| v.as_bool()),
        Some(true),
        "an unknown tool must set isError: {unknown_tool}"
    );
    let text = unknown_tool
        .pointer("/result/content/0/text")
        .and_then(|t| t.as_str())
        .unwrap_or("");
    assert!(
        text.contains("unknown tool"),
        "the message should name the problem, got {text:?}"
    );

    drop(server);
    server_gone(&client, &base).await;
}

/// Assert the server stopped listening, so a leaked process fails the test rather than the
/// next run.
async fn server_gone(client: &reqwest::Client, base: &str) {
    for _ in 0..60 {
        if client.get(format!("{base}/health")).send().await.is_err() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("sf-mcp was still answering on {base} after the test dropped it");
}

/// The agent round trip: a crawl saved to the store must be loadable through the MCP server
/// and answer URL questions with the values the crawl computed.
///
/// This is the chain the product exists for (crawl -> store -> agent), and it spans the SQLite
/// store, the MCP server process and its JSON-RPC surface, so a unit test on any one of them
/// would not cover it.
#[tokio::test]
async fn a_saved_crawl_can_be_loaded_and_queried_through_mcp() {
    let _serial = HOME_LOCK.lock().await;
    let home = sfcore::tempdir::TempDir::new("mcp-store");
    let home_str = home.to_string_lossy().to_string();
    // The store path is read from this variable, and the server we spawn inherits it.
    let _home = HomeOverride::to(&home_str);

    let page = |address: &str, title: &str| sfcore::model::Page {
        address: address.to_string(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: sfcore::model::ContentKind::Html,
        discovery: sfcore::model::Discovery::Start,
        is_internal: true,
        indexability: sfcore::model::Indexability::Indexable,
        word_count: Some(300),
        titles: vec![title.to_string()],
        html: Some(format!("<p>Visible words for {title}</p>")),
        carbon_grams: Some(12.5),
        carbon_rating: Some("A+".into()),
        link_score: 0.25,
        ..sfcore::model::Page::default()
    };
    let mut crawl = sfcore::model::Crawl {
        pages: vec![
            page("https://example.com/a", "A"),
            page("https://example.com/b", "B"),
        ],
        ..sfcore::model::Crawl::default()
    };
    crawl.meta.name = "fixture".into();
    crawl.meta.start_urls = vec!["https://example.com/a".into()];
    crawl.sitemaps = vec![sfcore::model::SitemapRow {
        url: "https://example.com/sitemap.xml".into(),
        status_code: 200,
        urls_count: 2,
        size_bytes: 512,
        ..sfcore::model::SitemapRow::default()
    }];

    let mut store = sfcore::store::Store::open_default().expect("open store");
    let id = store.save_crawl(&crawl, None).expect("save crawl");
    assert!(id > 0, "the crawl must be stored");

    let port = free_port();
    // Exports are confined to the allowed directory, so the server gets the fixture's own temp
    // directory rather than the working directory.
    let mut server = Server::start_in(port, &home).await;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    server.wait_ready(&client, &base).await;

    let call = |name: String, args: serde_json::Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            rpc(
                &client,
                &base,
                serde_json::json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": args}
                }),
            )
            .await
        }
    };

    let listed = call("sf_list_crawls".into(), serde_json::json!({"limit": 5})).await;
    let text = listed["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        text.contains("example.com") && !text.contains("No crawls are available"),
        "the saved crawl was not visible through sf_list_crawls: {text}"
    );

    let loaded = call("sf_load_crawl".into(), serde_json::json!({"crawl_id": id})).await;
    let body = loaded["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(loaded["result"]["isError"], false, "load failed: {body}");
    assert!(
        body.contains("\"loaded\": true"),
        "sf_load_crawl did not report the crawl as loaded: {body}"
    );

    let info = call(
        "sf_url_info".into(),
        serde_json::json!({"url": "https://example.com/a"}),
    )
    .await;
    let body = info["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(info["result"]["isError"], false, "url_info failed: {body}");
    // The values the crawl computed must survive the store round trip.
    assert!(
        body.contains("12.5") && body.contains("A+"),
        "the carbon values did not survive the store round trip: {body}"
    );

    // The Sitemaps tab mixes sitemap files with the URLs inside them. This tool used to build
    // its rows with `rows_for`, which only ever produces pages, so `All` exported pages instead
    // of the sitemap file and the file-only filters exported nothing.
    let export_path = home.join("sitemaps.ndjson");
    let exported = call(
        "sf_export_seo_element_urls".into(),
        serde_json::json!({
            "seo_element": "Sitemaps",
            "filter_name": "All",
            "output_path": export_path.to_string_lossy(),
        }),
    )
    .await;
    let body = exported["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        exported["result"]["isError"], false,
        "export failed: {body}"
    );
    // The tool writes in the background and hands back a task id and one sample row; the file is
    // complete only once `sf_task_status` reports success.
    let meta: serde_json::Value = serde_json::from_str(body).expect("export metadata");
    assert_eq!(meta["status"], "running", "export metadata: {body}");
    assert!(
        meta["sample"]["Address"]
            .as_str()
            .unwrap_or("")
            .ends_with("sitemap.xml"),
        "the sample row is not the first row: {body}"
    );
    let task_id = meta["taskId"].as_str().expect("taskId").to_string();
    let mut finished = false;
    for _ in 0..50 {
        let status = call("sf_task_status".into(), serde_json::json!({})).await;
        let text = status["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        if text.contains("succeeded") || text.contains("failed") {
            assert!(text.contains("succeeded"), "the export task failed: {text}");
            finished = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(finished, "the export task {task_id} never finished");
    let written = std::fs::read_to_string(&export_path).expect("read the ndjson export");
    assert!(
        written.contains("https://example.com/sitemap.xml")
            && written.contains("\"Status Code\":\"200\""),
        "the sitemap file row did not come through the export: {written}"
    );
    assert!(
        !written.contains("https://example.com/a\""),
        "a page leaked into the sitemap file list: {written}"
    );

    // `max_rows` limits the export, and `urlContent` is added only when it is asked for.
    let limited_path = home.join("limited.ndjson");
    let limited = call(
        "sf_export_seo_element_urls".into(),
        serde_json::json!({
            "seo_element": "Internal",
            "filter_name": "All",
            "output_path": limited_path.to_string_lossy(),
            "data_fields": ["Address", "urlContent"],
            "max_rows": 1,
        }),
    )
    .await;
    let body = limited["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        limited["result"]["isError"], false,
        "limited export failed: {body}"
    );
    let meta: serde_json::Value = serde_json::from_str(body).expect("metadata");
    assert_eq!(meta["rows"], 1, "max_rows did not limit the export: {body}");
    for _ in 0..50 {
        let status = call("sf_task_status".into(), serde_json::json!({})).await;
        let text = status["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("");
        if text.contains("succeeded") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let limited_written = std::fs::read_to_string(&limited_path).expect("read limited export");
    assert_eq!(
        limited_written.lines().count(),
        1,
        "max_rows wrote {} rows",
        limited_written.lines().count()
    );
    assert!(
        limited_written.contains("Visible words for A"),
        "urlContent did not carry the visible text: {limited_written}"
    );

    // Every tool that says it is a task must leave `sf_task_status` describing that task, not
    // whatever ran before it.
    let report_path = home.join("report.html");
    let generated = call(
        "sf_generate_report".into(),
        serde_json::json!({
            "report_type": "coverage",
            "output_path": report_path.to_string_lossy(),
        }),
    )
    .await;
    let body = generated["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        generated["result"]["isError"], false,
        "report failed: {body}"
    );
    let meta: serde_json::Value = serde_json::from_str(body).expect("report metadata");
    // The generator names the file from the report, so the response says where it went.
    let written_path = meta["written"].as_str().expect("written path");
    assert!(
        std::path::Path::new(written_path).exists(),
        "the report was not written: {body}"
    );
    let status = call("sf_task_status".into(), serde_json::json!({})).await;
    let text = status["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        text.contains("generate_report") && text.contains("succeeded"),
        "sf_task_status does not describe the report that just ran: {text}"
    );

    drop(store);
}

/// `--allowed-directory` must accept a target inside it even when the path is not there yet,
/// and must still refuse one outside.
///
/// The check compared a canonicalised directory against a raw path, because
/// `Path::canonicalize` fails on a file that does not exist. On macOS `/tmp` is a symlink to
/// `/private/tmp`, so a perfectly valid `/tmp/x/out.csv` inside a permitted `/tmp/x` was
/// rejected as "outside the allowed directory".
#[tokio::test]
async fn the_allowed_directory_accepts_a_new_file_inside_it_and_refuses_one_outside() {
    let _serial = HOME_LOCK.lock().await;
    let base = sfcore::tempdir::TempDir::new("mcp-allow");
    let inside = base.join("inside");
    let outside = base.join("outside");
    for d in [&inside, &outside] {
        std::fs::create_dir_all(d).expect("mkdir");
    }

    // A crawl to load, so the tools have something to export.
    let home = base.join("home");
    let _home_guard = HomeOverride::to(&home.to_string_lossy());
    let page = sfcore::model::Page {
        address: "https://example.com/a".into(),
        content_type: Some("text/html".into()),
        status_code: 200,
        status: "OK".into(),
        kind: sfcore::model::ContentKind::Html,
        is_internal: true,
        indexability: sfcore::model::Indexability::Indexable,
        word_count: Some(10),
        titles: vec!["A".into()],
        ..sfcore::model::Page::default()
    };
    let mut crawl = sfcore::model::Crawl {
        pages: vec![page],
        ..sfcore::model::Crawl::default()
    };
    crawl.meta.name = "allow".into();
    crawl.meta.start_urls = vec!["https://example.com/a".into()];
    let mut store = sfcore::store::Store::open_default().expect("open store");
    let id = store.save_crawl(&crawl, None).expect("save");

    let port = free_port();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_sf-mcp"))
        .args([
            "--transport",
            "http",
            "--port",
            &port.to_string(),
            "--allowed-directory",
            &inside.to_string_lossy(),
        ])
        .env("SEO_SPIDER_HOME", home.to_string_lossy().to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn sf-mcp");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let mut ready = false;
    for _ in 0..200 {
        if let Ok(r) = client.get(format!("{base_url}/health")).send().await {
            if r.status().is_success() {
                ready = true;
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(ready, "sf-mcp never answered /health");

    let call = |name: String, args: serde_json::Value| {
        let client = client.clone();
        let base_url = base_url.clone();
        async move {
            rpc(
                &client,
                &base_url,
                serde_json::json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": args}
                }),
            )
            .await
        }
    };

    let _ = call("sf_load_crawl".into(), serde_json::json!({"crawl_id": id})).await;

    // Inside the permitted directory, on a file that does not exist yet.
    let target = inside.join("export.csv");
    let ok = call(
        "sf_export_seo_element_urls".into(),
        serde_json::json!({
            "seo_element": "internal",
            "filter": "All",
            "output_path": target.to_string_lossy().to_string()
        }),
    )
    .await;
    let body = ok["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        ok["result"]["isError"], false,
        "a path inside the allowed directory was refused: {body}"
    );
    // The write is in the background, so the file appears only once the task ends.
    let finished = wait_for_task(&client, &base_url).await;
    assert!(
        finished.contains("\"succeeded\""),
        "the export task did not finish: {finished}"
    );
    assert!(
        target.exists(),
        "no file was written at {}",
        target.display()
    );

    // Outside it, refused.
    let escape = outside.join("escape.csv");
    let denied = call(
        "sf_export_seo_element_urls".into(),
        serde_json::json!({
            "seo_element": "internal",
            "filter": "All",
            "output_path": escape.to_string_lossy().to_string()
        }),
    )
    .await;
    let body = denied["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        body.contains("outside the allowed directory"),
        "an escape was not refused: {body}"
    );
    assert!(!escape.exists(), "the escape wrote a file anyway");

    // A symlink inside the permitted directory pointing out of it, with a leaf that does not
    // exist yet. This is the case the existing-prefix canonicaliser has to get right: the leaf
    // cannot be resolved, so the *ancestor* must be, and that ancestor resolves through the
    // symlink to a directory outside.
    #[cfg(unix)]
    {
        let link = inside.join("link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");
        let through_link = link.join("through.csv");

        let blocked = call(
            "sf_export_seo_element_urls".into(),
            serde_json::json!({
                "seo_element": "internal",
                "filter": "All",
                "output_path": through_link.to_string_lossy().to_string()
            }),
        )
        .await;
        let body = blocked["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            body.contains("outside the allowed directory"),
            "a symlink escape was not refused: {body}"
        );
        assert!(
            !outside.join("through.csv").exists(),
            "the symlink escape wrote a file outside the permitted directory"
        );
    }

    child.kill().await.ok();
    let _ = child.wait().await;
    drop(store);
}

/// `sf_load_crawl` must be confined like every write tool.
///
/// It took a path and handed it straight to `store::load_crawl_file`, so the confinement check
/// on exports applied to writes only: a path outside `--allowed-directory` was still read.
#[tokio::test]
async fn sf_load_crawl_cannot_read_a_path_outside_the_allowed_directory() {
    let _serial = HOME_LOCK.lock().await;
    let base = sfcore::tempdir::TempDir::new("mcp-read");
    let inside = base.join("inside");
    let outside = base.join("outside");
    for d in [&inside, &outside] {
        std::fs::create_dir_all(d).expect("mkdir");
    }

    let make_crawl = |name: &str| {
        let page = sfcore::model::Page {
            address: "https://example.com/a".into(),
            content_type: Some("text/html".into()),
            status_code: 200,
            status: "OK".into(),
            kind: sfcore::model::ContentKind::Html,
            is_internal: true,
            indexability: sfcore::model::Indexability::Indexable,
            titles: vec!["A".into()],
            ..sfcore::model::Page::default()
        };
        let mut crawl = sfcore::model::Crawl {
            pages: vec![page],
            ..sfcore::model::Crawl::default()
        };
        crawl.meta.name = name.into();
        crawl.meta.start_urls = vec!["https://example.com/a".into()];
        crawl
    };
    let inside_file = inside.join("crawl.json.gz");
    let outside_file = outside.join("crawl.json.gz");
    sfcore::store::save_crawl_file(&make_crawl("inside"), &inside_file).expect("save inside");
    sfcore::store::save_crawl_file(&make_crawl("outside"), &outside_file).expect("save outside");

    let home = base.join("home");
    let _home_guard = HomeOverride::to(&home.to_string_lossy());

    let port = free_port();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_sf-mcp"))
        .args([
            "--transport",
            "http",
            "--port",
            &port.to_string(),
            "--allowed-directory",
            &inside.to_string_lossy(),
        ])
        .env("SEO_SPIDER_HOME", home.to_string_lossy().to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn sf-mcp");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let mut ready = false;
    for _ in 0..200 {
        if let Ok(r) = client.get(format!("{base_url}/health")).send().await {
            if r.status().is_success() {
                ready = true;
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(ready, "sf-mcp never answered /health");

    let load = |path: std::path::PathBuf| {
        let client = client.clone();
        let base_url = base_url.clone();
        async move {
            rpc(
                &client,
                &base_url,
                serde_json::json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": "sf_load_crawl", "arguments": {"path": path.to_string_lossy()}}
                }),
            )
            .await
        }
    };

    // Inside the permitted directory: loads.
    let ok = load(inside_file).await;
    let body = ok["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        ok["result"]["isError"], false,
        "a crawl inside the allowed directory was refused: {body}"
    );

    // Outside it: refused, and the refusal names the directory.
    let denied = load(outside_file).await;
    let body = denied["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        body.contains("outside the allowed directory"),
        "a crawl outside the allowed directory was read: {body}"
    );

    child.kill().await.ok();
    let _ = child.wait().await;
}

/// `sf_crawl` takes the arguments the original documents: `crawl_url`, `config_path`,
/// `auth_config_path`, `project_name`, `crawl_name`.
///
/// `config_path` is checked twice: once with a file that is not a crawl config, which must be
/// refused with the distribution's message, and once with a profile whose value is invalid for
/// the field it names, which can only fail if the file's contents actually reach the loader.
#[tokio::test]
async fn sf_crawl_reads_the_origins_crawl_arguments() {
    let _serial = HOME_LOCK.lock().await;
    let dir = sfcore::tempdir::TempDir::new("mcp-args");
    let junk = dir.join("notes.json");
    std::fs::write(&junk, r#"{"hello":1}"#).expect("write");
    let profile = dir.join("profile.json");
    std::fs::write(&profile, r#"{"crawlConfig":{"crawlerMode":"NOPE"}}"#).expect("write");

    let port = free_port();
    // The files live inside the server's allowed directory: this test is about the arguments
    // being read and applied, while the directory gate has its own test.
    let mut server = Server::start_in(port, &dir).await;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    server.wait_ready(&client, &base).await;

    let crawl = |id: u32, args: Value| {
        json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
               "params":{"name":"sf_crawl","arguments":args}})
    };

    let refused = rpc(
        &client,
        &base,
        crawl(
            1,
            json!({"crawl_url":"http://127.0.0.1:9/","config_path":junk}),
        ),
    )
    .await
    .to_string();
    assert!(
        refused.contains("isn't a crawl config file"),
        "config_path must be read, and a non-config file refused: {refused}"
    );

    let applied = rpc(
        &client,
        &base,
        crawl(
            2,
            json!({"crawl_url":"http://127.0.0.1:9/","config_path":profile}),
        ),
    )
    .await
    .to_string();
    assert!(
        applied.contains("unknown variant"),
        "the profile's crawlConfig must reach the loader, not just the file: {applied}"
    );
}

/// `config_path` and `auth_config_path` are caller-supplied paths, so they must obey
/// `--allowed-directory` like every other file this server reads.
///
/// They were read directly, which let a client name any JSON file on the machine; the values
/// then came back through `sf_get_config_spider`. Measured before the fix: `threads` went 5 -> 7
/// and `maxTitleLengthChars` 60 -> 11 from a file outside the permitted directory.
#[tokio::test]
async fn the_crawl_file_arguments_cannot_read_outside_the_allowed_directory() {
    let _serial = HOME_LOCK.lock().await;
    let base = sfcore::tempdir::TempDir::new("mcp-fileargs");
    let inside = base.join("inside");
    let outside = base.join("outside");
    for d in [&inside, &outside] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(
        outside.join("secret.json"),
        r#"{"crawlConfig":{"threads":7,"maxTitleLengthChars":11}}"#,
    )
    .expect("write secret");
    std::fs::write(inside.join("ok.json"), r#"{"crawlConfig":{"threads":3}}"#)
        .expect("write inside");
    let home = base.join("home");

    let port = free_port();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_sf-mcp"))
        .args([
            "--transport",
            "http",
            "--port",
            &port.to_string(),
            "--allowed-directory",
            &inside.to_string_lossy(),
        ])
        .env("SEO_SPIDER_HOME", home.to_string_lossy().to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn sf-mcp");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let mut ready = false;
    for _ in 0..200 {
        if let Ok(r) = client.get(format!("{base_url}/health")).send().await {
            if r.status().is_success() {
                ready = true;
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(ready, "sf-mcp never answered /health");

    let call = |name: String, args: serde_json::Value, id: u32| {
        let client = client.clone();
        let base_url = base_url.clone();
        async move {
            let body = serde_json::json!({
                "jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {"name": name, "arguments": args}
            });
            let resp = client
                .post(format!("{base_url}/mcp"))
                .json(&body)
                .send()
                .await
                .expect("post")
                .json::<Value>()
                .await
                .expect("json");
            let text = resp
                .pointer("/result/content/0/text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let is_error = resp
                .pointer("/result/isError")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            (text, is_error)
        }
    };

    let secret = outside.join("secret.json").to_string_lossy().to_string();
    let attempts: Vec<(&str, Value)> = vec![
        (
            "sf_crawl",
            json!({"crawl_url": "http://127.0.0.1:9/", "config_path": secret}),
        ),
        (
            "sf_crawl",
            json!({"crawl_url": "http://127.0.0.1:9/", "auth_config_path": secret}),
        ),
        (
            "sf_crawl_from_list",
            json!({"list_mode_urls": ["http://127.0.0.1:9/"], "config_path": secret}),
        ),
        (
            "sf_crawl_from_list",
            json!({"list_mode_urls": ["http://127.0.0.1:9/"], "auth_config_path": secret}),
        ),
    ];
    for (id, (tool, args)) in attempts.into_iter().enumerate() {
        let (text, is_error) = call(tool.to_string(), args, id as u32 + 1).await;
        assert!(
            is_error,
            "{tool} accepted a path outside the allowed directory: {text}"
        );
        assert!(
            text.contains("outside the allowed directory"),
            "{tool} must refuse with the directory message, got: {text}"
        );
    }

    // None of that may have changed the configuration.
    let (text, _) = call("sf_get_config_spider".to_string(), json!({}), 10).await;
    let cfg: Value = serde_json::from_str(&text).expect("config json");
    assert_eq!(
        cfg.get("maxThreads").and_then(Value::as_i64),
        Some(5),
        "a refused file must not change the configuration: {cfg}"
    );

    // A file inside the directory still loads, with its values applied.
    let ok = inside.join("ok.json").to_string_lossy().to_string();
    let (text, is_error) = call(
        "sf_crawl".to_string(),
        json!({"crawl_url": "http://127.0.0.1:9/", "config_path": ok}),
        20,
    )
    .await;
    assert!(
        !is_error,
        "a config inside the allowed directory must be accepted: {text}"
    );
    let (text, _) = call("sf_get_config_spider".to_string(), json!({}), 21).await;
    let cfg: Value = serde_json::from_str(&text).expect("config json");
    assert_eq!(
        cfg.get("maxThreads").and_then(Value::as_i64),
        Some(3),
        "the permitted file's values must apply: {cfg}"
    );

    let _ = child.start_kill();
}

/// Every argument that names a file must be resolved against `--allowed-directory`.
///
/// This is the gate for the class of bug that let `config_path` read an arbitrary JSON file:
/// a path-shaped argument read straight from the caller's string. The check is static over the
/// server's own source, so a new tool that forgets `resolve_path` fails here instead of shipping.
#[test]
fn every_path_argument_is_resolved_against_the_allowed_directory() {
    let source = include_str!("../src/main.rs");
    let lines: Vec<&str> = source.lines().collect();
    let mut unchecked: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(pos) = line.find("arg(\"") else {
            continue;
        };
        let rest = &line[pos + 5..];
        let Some(end) = rest.find('"') else { continue };
        let name = &rest[..end];
        let names_a_file = name.contains("path") || name.contains("file");
        if !names_a_file {
            continue;
        }
        // A URL argument is not a file: `sf_open_url_in_browser` accepts `path` as an alias.
        if name == "url" {
            continue;
        }
        // The value has to reach `resolve_path` shortly after it is read. The window covers the
        // `ok_or`/`unwrap_or` forms and a `if let Some(...)` body.
        let window = &lines[i..(i + 8).min(lines.len())];
        let resolved = window.iter().any(|l| l.contains("resolve_path"));
        if !resolved {
            unchecked.push(format!("line {}: arg(\"{name}\")", i + 1));
        }
    }
    // `sf_open_url_in_browser` is the one tool that reads a `path` argument as a URL alias, and
    // it opens the browser rather than the filesystem. Its `arg("path")` is an alias for a URL,
    // so it appears above with the URL name and is not counted here.
    assert!(
        unchecked.is_empty(),
        "these path arguments are read without resolve_path: {unchecked:?}"
    );
}

/// A cancelled export stops, publishes `cancelled`, and leaves nothing at the caller's path.
///
/// `sf_cancel_task` used to only set a status string: the write carried on, kept its partial
/// file, and then overwrote `cancelled` with `succeeded`. The fixture is large enough that the
/// write is still in flight when the cancel arrives.
#[tokio::test]
async fn a_cancelled_export_leaves_no_partial_file_and_reports_cancelled() {
    let _serial = HOME_LOCK.lock().await;
    let home = sfcore::tempdir::TempDir::new("mcp-cancel");

    let mut crawl = sfcore::model::Crawl::default();
    crawl.meta.name = "big".into();
    crawl.meta.start_urls = vec!["https://example.com/".into()];
    for i in 0..40_000u32 {
        let mut p = sfcore::model::Page::new(&format!("https://example.com/page-{i}"));
        p.status_code = 200;
        p.status = "OK".into();
        p.content_type = Some("text/html".into());
        p.kind = sfcore::model::ContentKind::Html;
        p.is_internal = true;
        p.titles = vec![format!("Page {i}")];
        crawl.pages.push(p);
    }
    let crawl_file = home.join("big.json.gz");
    sfcore::store::save_crawl_file(&crawl, &crawl_file).expect("save crawl");

    let port = free_port();
    let mut server = Server::start_in(port, home.path()).await;
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    server.wait_ready(&client, &base).await;

    let call = |name: String, args: serde_json::Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            rpc(
                &client,
                &base,
                serde_json::json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": args}
                }),
            )
            .await
        }
    };
    let text_of = |v: &serde_json::Value| -> String {
        v["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };

    let loaded = call(
        "sf_load_crawl".into(),
        serde_json::json!({"path": crawl_file.to_string_lossy()}),
    )
    .await;
    assert_eq!(
        loaded["result"]["isError"],
        false,
        "load failed: {}",
        text_of(&loaded)
    );

    let out = home.join("export.ndjson");
    let started = call(
        "sf_export_seo_element_urls".into(),
        serde_json::json!({
            "seo_element": "Internal",
            "filter_name": "All",
            "output_path": out.to_string_lossy(),
        }),
    )
    .await;
    assert_eq!(
        started["result"]["isError"],
        false,
        "export failed to start: {}",
        text_of(&started)
    );
    let meta: serde_json::Value = serde_json::from_str(&text_of(&started)).expect("metadata");
    let task_id = meta["taskId"].as_str().expect("taskId").to_string();

    let cancelled = call("sf_cancel_task".into(), serde_json::json!({})).await;
    let meta: serde_json::Value = serde_json::from_str(&text_of(&cancelled)).expect("cancel meta");
    assert_eq!(
        meta["cancelled"], true,
        "the running export was not cancellable"
    );
    assert_eq!(meta["taskId"], task_id, "the cancel named a different task");

    // Wait for the writer to observe the token.
    let mut final_status = String::new();
    for _ in 0..100 {
        let status = call("sf_task_status".into(), serde_json::json!({})).await;
        let text = text_of(&status);
        if text.contains("\"cancelled\"")
            || text.contains("\"failed\"")
            || text.contains("\"succeeded\"")
        {
            final_status = text;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(
        final_status.contains("\"cancelled\""),
        "the export did not end cancelled: {final_status}"
    );
    assert!(
        !out.exists(),
        "a cancelled export left a partial file at the caller's path"
    );
    assert!(
        !out.with_extension("part").exists(),
        "a cancelled export left its temporary file behind"
    );
}

/// A late-finishing older export must not publish its result as the newer task's.
///
/// The window at the MCP level is a few hundred milliseconds, and the first export only starts
/// after a several-hundred-thousand-page crawl is loaded, which made a 50-second test that still
/// depended on timing. The publish rule is a pure function, so it is pinned directly; the
/// MCP-level cancel regression covers the wiring.
#[test]
fn a_late_older_export_does_not_overwrite_the_newer_task() {
    use sfcore::background::{publish, WriteResult};

    // The newer task owns the state; a late older writer must publish nothing.
    assert_eq!(
        publish("export-2", "export-1", false, &WriteResult::Committed),
        None,
        "the older export overwrote the newer task"
    );
    assert_eq!(
        publish("export-2", "export-1", true, &WriteResult::Cancelled),
        None,
        "a cancelled older export published over the newer task"
    );
    assert_eq!(
        publish(
            "export-2",
            "export-1",
            false,
            &WriteResult::Failed("disk full".into())
        ),
        None,
        "a failed older export published over the newer task"
    );
    // The owner still publishes.
    assert_eq!(
        publish("export-2", "export-2", false, &WriteResult::Committed),
        Some("succeeded")
    );
}
