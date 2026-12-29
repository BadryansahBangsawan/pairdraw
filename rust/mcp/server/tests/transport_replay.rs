use std::sync::{Arc, Mutex};
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpStream;

use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_manifest::policy::{ToolPolicy, ToolScope};
use pairdraw_mcp_server::{MockToolHost, ServerConfig, ToolCallReply, start_server};

async fn http_call(
    port: u16,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, Vec<(String, String)>, String) {
    let stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect tcp");
    let io = TokioIo::new(stream);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .expect("handshake");
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let mut builder = Request::builder()
        .method(method)
        .uri(format!("http://127.0.0.1:{port}{path}"))
        .header("host", format!("127.0.0.1:{port}"));
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let req = builder
        .body(Full::new(Bytes::copy_from_slice(body.as_bytes())))
        .expect("request");

    let resp = sender.send_request(req).await.expect("send");
    let status = resp.status().as_u16();
    let resp_headers: Vec<(String, String)> = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap_or("").to_owned()))
        .collect();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .expect("collect")
        .to_bytes()
        .to_vec();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (status, resp_headers, text)
}

#[tokio::test]
async fn replay_ts_http_server_cases() {
    let dir = tempfile::tempdir().expect("tempdir");
    let discovery_path = dir.path().join("mcp.json");
    let socket_path = dir.path().join("mcp.sock");

    let token = "abcdef0123456789abcdef0123456789".to_owned(); // gitleaks:allow: dummy test token
    let host = Arc::new(MockToolHost::disconnected());
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(socket_path.clone());
    cfg.discovery_path = Some(discovery_path.clone());
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    cfg.mcp_root = Some(dir.path().to_string_lossy().into_owned());
    cfg.rpc_timeout = Duration::from_millis(100);

    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;

    let raw_cases = include_str!("../../../mcp-cases/transport/http_server.json");
    let cases: Vec<Value> = serde_json::from_str(raw_cases).expect("parse http_server.json");

    for case in &cases {
        let name = case["name"].as_str().expect("name");
        let method_str = case["method"].as_str().expect("method");
        let path = case["path"].as_str().expect("path");
        let expected_status = case["status"].as_u64().expect("status") as u16;
        let expected_body = case["body"].as_str().expect("body");

        let method = Method::from_bytes(method_str.as_bytes()).expect("method");
        let auth_hdr = format!("Bearer {token}");
        let mut hdrs: Vec<(&str, &str)> = Vec::new();
        let mut req_body = "";

        match name {
            "health_unauth" => {}
            "health_auth" => hdrs.push(("authorization", &auth_hdr)),
            "rpc_no_auth" => {
                hdrs.push(("content-type", "application/json"));
                req_body = r#"{"command":"list_documents","args":{}}"#;
            }
            "rpc_bad_auth" => {
                hdrs.push(("content-type", "application/json"));
                hdrs.push(("authorization", "Bearer bad"));
                req_body = r#"{"command":"list_documents","args":{}}"#;
            }
            "rpc_invalid_body" => {
                hdrs.push(("content-type", "application/json"));
                hdrs.push(("authorization", &auth_hdr));
                req_body = "not-json";
            }
            "mcp_no_auth" => req_body = "{}",
            "mcp_missing_session_get" => hdrs.push(("authorization", &auth_hdr)),
            "mcp_unknown_session" => {
                hdrs.push(("authorization", &auth_hdr));
                hdrs.push(("mcp-session-id", "does-not-exist"));
            }
            "mcp_method_not_allowed" => hdrs.push(("authorization", &auth_hdr)),
            "mcp_bad_origin" => {
                hdrs.push(("authorization", &auth_hdr));
                hdrs.push(("origin", "https://evil.example"));
                req_body = "{}";
            }
            other => panic!("unexpected case {other}"),
        }

        let (status, resp_headers, body) = http_call(port, method, path, &hdrs, req_body).await;
        assert_eq!(status, expected_status, "case {name}: status");

        if name == "health_unauth" || name == "health_auth" {
            // The approved spec changes /health (40 consolidated descriptors and the Rust
            // install command), so its expected body is the one recorded from the shim.
            let rust_cases: Value = serde_json::from_str(include_str!(
                "../../../mcp-cases/transport/http_server_rust.json"
            ))
            .expect("parse http_server_rust");
            // The recording names the release it was made with, the server the one it was
            // built as.
            let expected = rust_cases[name]
                .as_str()
                .expect("expected rust health body")
                .replace("0.22.5", MCP_VERSION);
            assert_eq!(body, expected, "case {name}: body");
            if name == "health_auth" {
                let v: Value = serde_json::from_str(&body).expect("json");
                assert_eq!(v["tools"].as_array().map(|a| a.len()), Some(40));
            } else {
                let v: Value = serde_json::from_str(&body).expect("json");
                assert!(v.get("tools").is_none());
            }
        } else {
            assert_eq!(body, expected_body, "case {name}: body");
        }

        let expected_headers = case["headers"].as_object().expect("headers");
        for (key, value) in expected_headers {
            let actual = resp_headers
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str());
            assert_eq!(
                actual,
                value.as_str(),
                "case {name}: header {key} must match the TS bytes"
            );
        }
    }

    // Verify 0600 permissions on socket and discovery file on Unix
    #[cfg(unix)]
    {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let sock_mode = fs::metadata(&socket_path)
            .expect("sock meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(sock_mode, 0o600);
        let disc_mode = fs::metadata(&discovery_path)
            .expect("disc meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(disc_mode, 0o600);
    }

    handle.close().await;
    assert!(!discovery_path.exists());
    assert!(!socket_path.exists());
}

#[tokio::test]
async fn live_socket_refuses_overwrite_and_rpc_is_fifo_and_scoped() {
    let dir = tempfile::tempdir().expect("tempdir");
    let discovery_path = dir.path().join("mcp2.json");
    let socket_path = dir.path().join("mcp2.sock");

    let order = Arc::new(Mutex::new(Vec::<String>::new()));
    let order_clone = Arc::clone(&order);
    let host = Arc::new(MockToolHost::new(move |req| {
        order_clone.lock().expect("lock").push(req.command.clone());
        ToolCallReply::ok(json!({ "echo": req.command }))
    }));
    host.set_delay(Some(Duration::from_millis(30)));

    let token = "11112222333344445555666677778888".to_owned();
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(socket_path.clone());
    cfg.discovery_path = Some(discovery_path.clone());
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    cfg.policy = ToolPolicy {
        scope: ToolScope::Selection,
        ..ToolPolicy::default()
    };

    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;

    // Live socket check: starting a second server on the same socket must fail with EADDRINUSE. Where there are no
    // Unix sockets, one on the same port must.
    let (second_port, refusal) = if cfg!(unix) {
        (0, "EADDRINUSE")
    } else {
        (port, "Failed to bind TCP")
    };
    let mut cfg2 = ServerConfig::new(Arc::new(MockToolHost::disconnected()));
    cfg2.socket_path = Some(socket_path.clone());
    cfg2.with_tcp = true;
    cfg2.http_port = second_port;
    let err = match start_server(cfg2).await {
        Ok(_) => panic!("expected {refusal}"),
        Err(e) => e,
    };
    assert!(err.contains(refusal), "unexpected err: {err}");

    // Selection scope refuses delete_node and allows get_node
    let auth_hdr = format!("Bearer {token}");
    let hdrs = [
        ("authorization", auth_hdr.as_str()),
        ("content-type", "application/json"),
    ];

    let (s1, _, b1) = http_call(
        port,
        Method::POST,
        "/rpc",
        &hdrs,
        r#"{"command":"tool","args":{"name":"delete_node","args":{"id":"1:1"}}}"#,
    )
    .await;
    assert_eq!(s1, 200);
    let v1: Value = serde_json::from_str(&b1).expect("json");
    assert_eq!(v1["ok"], false);
    assert!(v1["error"].as_str().unwrap().contains("selection"));

    // Concurrent calls run FIFO: start `f_a` (30ms delay), wait 5ms so it arrives first, then send `f_b`.
    let f_a = http_call(
        port,
        Method::POST,
        "/rpc",
        &hdrs,
        r#"{"command":"tool","args":{"name":"get_node","args":{"id":"1:1"}}}"#,
    );
    let f_b = async {
        tokio::time::sleep(Duration::from_millis(5)).await;
        http_call(
            port,
            Method::POST,
            "/rpc",
            &hdrs,
            r#"{"command":"agent_session_closed","args":{}}"#,
        )
        .await
    };
    let ((sa, _, _), (sb, _, _)) = tokio::join!(f_a, f_b);
    assert_eq!(sa, 200);
    assert_eq!(sb, 200);
    assert_eq!(
        *order.lock().expect("lock"),
        vec!["tool", "agent_session_closed"]
    );

    handle.close().await;
}

#[tokio::test]
async fn mcp_streamable_http_session_lifecycle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let discovery_path = dir.path().join("mcp3.json");
    let socket_path = dir.path().join("mcp3.sock");

    let host = Arc::new(MockToolHost::new(|_| {
        ToolCallReply::ok(json!({ "documents": [] }))
    }));
    let token = "aaaaaabbbbbbccccccddddddeeeeeeff".to_owned();
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(socket_path);
    cfg.discovery_path = Some(discovery_path);
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));

    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;
    let auth_hdr = format!("Bearer {token}");
    let hdrs = [
        ("authorization", auth_hdr.as_str()),
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
    ];

    let init_req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;
    let (s, resp_hdrs, body) = http_call(port, Method::POST, "/mcp", &hdrs, init_req).await;
    assert_eq!(s, 200, "body: {body}");
    let sid = resp_hdrs
        .iter()
        .find(|(k, _)| k == "mcp-session-id")
        .map(|(_, v)| v.clone())
        .expect("mcp-session-id");

    // DELETE session, then GET with same session id -> 404
    let del_hdrs = [
        ("authorization", auth_hdr.as_str()),
        ("mcp-session-id", sid.as_str()),
    ];
    let (s_del, _, _) = http_call(port, Method::DELETE, "/mcp", &del_hdrs, "").await;
    assert!(
        s_del == 200 || s_del == 202 || s_del == 204,
        "s_del={s_del}"
    );

    let (s_after, _, b_after) = http_call(port, Method::GET, "/mcp", &del_hdrs, "").await;
    assert_eq!(s_after, 404);
    assert_eq!(b_after, r#"{"error":"MCP session not found"}"#);

    handle.close().await;
}

async fn mcp_post(
    port: u16,
    token: &str,
    session: Option<&str>,
    body: &str,
) -> (u16, Vec<(String, String)>, String) {
    let auth = format!("Bearer {token}");
    let mut headers: Vec<(&str, &str)> = vec![
        ("authorization", auth.as_str()),
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
    ];
    if let Some(session) = session {
        headers.push(("mcp-session-id", session));
    }
    http_call(port, Method::POST, "/mcp", &headers, body).await
}

/// Parse a `/mcp` reply that may arrive as one SSE `data:` event, as rmcp streams it.
fn parse_mcp_body(body: &str) -> Value {
    if body.starts_with("data: ") || body.contains("\ndata: ") {
        for line in body.lines() {
            if let Some(data) = line.strip_prefix("data: ") {
                if data.trim().is_empty() {
                    continue;
                }
                return serde_json::from_str(data).expect("parse SSE data line");
            }
        }
    }
    serde_json::from_str(body).expect("parse json body")
}

fn session_id(headers: &[(String, String)]) -> String {
    headers
        .iter()
        .find(|(k, _)| k == "mcp-session-id")
        .map(|(_, v)| v.clone())
        .expect("mcp-session-id")
}

/// The server tells the app when a client comes and goes, as the TS server does; the tests below
/// count the tool calls that reach it.
fn is_session_event(req: &pairdraw_mcp_server::ToolCallRequest) -> bool {
    matches!(
        req.command.as_str(),
        "agent_session_opened" | "agent_session_closed"
    )
}

#[tokio::test]
async fn mcp_selection_scope_checks_the_action_and_forwards_the_real_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let token = "bbbbccccddddeeeeffff000011112222".to_owned();
    let calls = Arc::new(Mutex::new(Vec::<Value>::new()));
    let recorded = Arc::clone(&calls);
    let host = Arc::new(MockToolHost::new(move |req| {
        if !is_session_event(req) {
            recorded.lock().expect("lock").push(req.args.clone());
        }
        ToolCallReply::ok(json!({ "ok": true }))
    }));
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(dir.path().join("sel.sock"));
    cfg.discovery_path = Some(dir.path().join("sel.json"));
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    cfg.mcp_root = Some(dir.path().to_string_lossy().into_owned());
    cfg.policy = ToolPolicy {
        scope: ToolScope::Selection,
        ..ToolPolicy::default()
    };
    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;

    let (status, headers, body) = mcp_post(
        port,
        &token,
        None,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}",
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    let sid = session_id(&headers);
    let _ = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}",
    )
    .await;

    // selection(action: "set") is in the tool list but its action is not allowed in this scope.
    let (status, _, body) = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"selection\",\"arguments\":{\"action\":\"set\",\"ids\":[\"1:1\"]}}}",
    )
    .await;
    assert_eq!(status, 200);
    let value = parse_mcp_body(&body);
    assert_eq!(
        value["result"]["content"][0]["text"].as_str(),
        Some(
            "{\"error\":\"selection is unavailable while Pairdraw shares only the selection with MCP clients\"}"
        )
    );
    assert_eq!(value["result"]["isError"], true);
    assert!(
        calls.lock().expect("lock").is_empty(),
        "refused call must not reach the editor host"
    );

    // selection(action: "get") passes and is stamped with the scope.
    let (status, _, body) = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"selection\",\"arguments\":{\"action\":\"get\"}}}",
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    let value = parse_mcp_body(&body);
    assert!(value["result"]["isError"].is_null(), "body: {body}");
    assert_eq!(calls.lock().expect("lock").len(), 1);

    handle.close().await;

    // Document scope: `document(action: "open")` forwards the canonical path, not the raw one.
    let second_dir = tempfile::tempdir().expect("tempdir");
    let root = dunce::canonicalize(second_dir.path()).expect("canonical root");
    let forwarded = Arc::new(Mutex::new(Vec::<Value>::new()));
    let recorded = Arc::clone(&forwarded);
    let host = Arc::new(MockToolHost::new(move |req| {
        if !is_session_event(req) {
            recorded.lock().expect("lock").push(req.args.clone());
        }
        ToolCallReply::ok(json!({ "opened": true }))
    }));
    let token = "ccccddddeeeeffff0000111122223333".to_owned();
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(second_dir.path().join("doc.sock"));
    cfg.discovery_path = Some(second_dir.path().join("doc.json"));
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    cfg.mcp_root = Some(root.to_string_lossy().into_owned());
    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;
    let (status, headers, body) = mcp_post(
        port,
        &token,
        None,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}",
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    let sid = session_id(&headers);
    let _ = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}",
    )
    .await;
    let (status, _, body) = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"document\",\"arguments\":{\"action\":\"open\",\"path\":\"design.fig\"}}}",
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    {
        let calls = forwarded.lock().expect("lock");
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0]["args"]["path"].as_str(),
            Some(root.join("design.fig").to_string_lossy().as_ref())
        );
    }
    handle.close().await;
}

#[tokio::test]
async fn evicted_sessions_stop_counting_toward_the_cap() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = Arc::new(MockToolHost::new(|_| {
        ToolCallReply::ok(json!({ "documents": [] }))
    }));
    let token = "ddddeeeeffff00001111222233334444".to_owned();
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(dir.path().join("cap.sock"));
    cfg.discovery_path = Some(dir.path().join("cap.json"));
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;

    let init = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}";
    let mut sessions = Vec::new();
    for _ in 0..10 {
        let (status, headers, body) = mcp_post(port, &token, None, init).await;
        assert_eq!(status, 200, "body: {body}");
        sessions.push(session_id(&headers));
    }
    let (status, _, body) = mcp_post(port, &token, None, init).await;
    assert_eq!(status, 503, "11th session must hit the cap: {body}");

    // The manager evicts an idle session; its slot must be free again without a client DELETE.
    handle.close_session(&sessions[0]).await;
    let (status, _, body) = mcp_post(port, &token, None, init).await;
    assert_eq!(status, 200, "evicted session must stop counting: {body}");

    handle.close().await;
}

#[tokio::test]
async fn mcp_refuses_bad_arguments_locally_and_admits_localhost_names() {
    let dir = tempfile::tempdir().expect("tempdir");
    let token = "eeeeffff000011112222333344445555".to_owned();
    let calls = Arc::new(Mutex::new(0usize));
    let recorded = Arc::clone(&calls);
    let host = Arc::new(MockToolHost::new(move |req| {
        if !is_session_event(req) {
            *recorded.lock().expect("lock") += 1;
        }
        ToolCallReply::ok(json!({ "jsx": "ok" }))
    }));
    let mut cfg = ServerConfig::new(host);
    cfg.socket_path = Some(dir.path().join("args.sock"));
    cfg.discovery_path = Some(dir.path().join("args.json"));
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(Some(token.clone()));
    cfg.mcp_root = Some(dir.path().to_string_lossy().into_owned());
    let handle = start_server(cfg).await.expect("start_server");
    let port = handle.http_port;

    let (status, headers, body) = mcp_post(
        port,
        &token,
        None,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}",
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    let sid = session_id(&headers);
    let _ = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}",
    )
    .await;

    // Bad arguments are refused before the app is asked, with the app connected.
    let (status, _, body) = mcp_post(
        port,
        &token,
        Some(&sid),
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"render\",\"arguments\":{}}}",
    )
    .await;
    assert_eq!(status, 200);
    let value = parse_mcp_body(&body);
    assert_eq!(
        value["result"]["content"][0]["text"].as_str(),
        Some("Invalid arguments for render:\n× Missing required argument \"jsx\"\n  → at jsx")
    );
    assert_eq!(value["result"]["isError"], true);
    assert_eq!(*calls.lock().expect("lock"), 0);

    // A `*.localhost` Host is a loopback name for the TS server, so it must not be refused.
    let stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect tcp");
    let io = TokioIo::new(stream);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .expect("handshake");
    tokio::spawn(async move {
        let _ = conn.await;
    });
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("http://127.0.0.1:{port}/mcp"))
        .header("host", format!("pairdraw.localhost:{port}"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from_static(b"{}")))
        .expect("request");
    let resp = sender.send_request(req).await.expect("send");
    let status = resp.status().as_u16();
    assert_ne!(status, 403, "a `*.localhost` Host is loopback");
    assert!(
        status == 400 || status == 406,
        "the request reaches session handling, got {status}"
    );

    handle.close().await;
}
