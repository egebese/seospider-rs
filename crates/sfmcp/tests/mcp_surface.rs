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
    let home = std::env::temp_dir().join(format!("sf-mcp-store-{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("mkdir");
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

    let mut store = sfcore::store::Store::open_default().expect("open store");
    let id = store.save_crawl(&crawl, None).expect("save crawl");
    assert!(id > 0, "the crawl must be stored");

    let port = free_port();
    let mut server = Server::start(port).await;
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

    drop(store);
    let _ = std::fs::remove_dir_all(&home);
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
    let base = std::env::temp_dir().join(format!("sf-mcp-allow-{}", std::process::id()));
    let inside = base.join("inside");
    let outside = base.join("outside");
    for d in [&inside, &outside] {
        let _ = std::fs::remove_dir_all(d);
        std::fs::create_dir_all(d).expect("mkdir");
    }

    // A crawl to load, so the tools have something to export.
    let home = base.join("home");
    std::fs::create_dir_all(&home).expect("mkdir");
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
    let _ = std::fs::remove_dir_all(&base);
}

/// `sf_load_crawl` must be confined like every write tool.
///
/// It took a path and handed it straight to `store::load_crawl_file`, so the confinement check
/// on exports applied to writes only: a path outside `--allowed-directory` was still read.
#[tokio::test]
async fn sf_load_crawl_cannot_read_a_path_outside_the_allowed_directory() {
    let _serial = HOME_LOCK.lock().await;
    let base = std::env::temp_dir().join(format!("sf-mcp-read-{}", std::process::id()));
    let inside = base.join("inside");
    let outside = base.join("outside");
    for d in [&inside, &outside] {
        let _ = std::fs::remove_dir_all(d);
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
    std::fs::create_dir_all(&home).expect("mkdir");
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
    let _ = std::fs::remove_dir_all(&base);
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
    let dir = std::env::temp_dir().join(format!("sf-mcp-args-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let junk = dir.join("notes.json");
    std::fs::write(&junk, r#"{"hello":1}"#).expect("write");
    let profile = dir.join("profile.json");
    std::fs::write(&profile, r#"{"crawlConfig":{"crawlerMode":"NOPE"}}"#).expect("write");

    let port = free_port();
    let mut server = Server::start(port).await;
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

    let _ = std::fs::remove_dir_all(&dir);
}
