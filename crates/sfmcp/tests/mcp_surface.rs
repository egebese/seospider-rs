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
