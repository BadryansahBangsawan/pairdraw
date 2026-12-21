//! Integration tests for the in-app MCP server, settings persistence, auth/scope/root/tool
//! access behavior after restart, and real-window app-only commands.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pairdraw_desktop::mcp::{DesktopMcpBridge, LocalMcpLaunchConfig, LocalMcpServer};
use pairdraw_desktop::shell::services::{
    MCP_AUTH_KEY, MCP_DISABLED_TOOLS_KEY, MCP_ROOT_DIR_KEY, MCP_SELECTION_ONLY_KEY,
};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use serde_json::{Value, json};
use ui_theme::theme::AppTheme;

fn http_request_full(
    port: u16,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    extra_headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect localhost MCP");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    if !body_bytes.is_empty() {
        req.push_str("Content-Type: application/json\r\n");
    }
    if let Some(tok) = bearer {
        req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
    }
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).expect("write headers");
    stream.write_all(body_bytes).expect("write body");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read response");
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, raw_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let is_chunked = head.lines().any(|l| {
        l.to_ascii_lowercase().starts_with("transfer-encoding:")
            && l.to_ascii_lowercase().contains("chunked")
    });
    let resp_body = if is_chunked {
        let head_len = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(raw.len());
        decode_chunked_bytes(&raw[head_len..])
    } else {
        raw_body.to_owned()
    };
    (status, head.to_owned(), resp_body)
}

fn decode_chunked_bytes(mut input: &[u8]) -> String {
    let mut out = Vec::new();
    while let Some(pos) = input.windows(2).position(|w| w == b"\r\n") {
        let size_line = std::str::from_utf8(&input[..pos]).unwrap_or("");
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16).unwrap_or(0);
        let rest = &input[pos + 2..];
        if size == 0 || rest.len() < size {
            break;
        }
        out.extend_from_slice(&rest[..size]);
        input = rest[size..].strip_prefix(b"\r\n").unwrap_or(&rest[size..]);
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_mcp_json(body: &str) -> Value {
    let trimmed = body.trim();
    if let Some(json_line) = trimmed
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(str::trim)
        .find(|s| !s.is_empty())
    {
        serde_json::from_str(json_line)
            .unwrap_or_else(|e| panic!("invalid SSE MCP json ({e}): {body:?}"))
    } else {
        serde_json::from_str(trimmed).unwrap_or_else(|e| panic!("invalid MCP json ({e}): {body:?}"))
    }
}

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    extra_headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, String) {
    let (status, _, body) = http_request_full(port, method, path, bearer, extra_headers, body);
    (status, body)
}

fn header_value(headers: &str, name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    headers.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        if k.trim().eq_ignore_ascii_case(&lower) {
            Some(v.trim().to_owned())
        } else {
            None
        }
    })
}

fn temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-u5s-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("mkdir temp");
    dir
}

fn make_cfg(
    dir: &Path,
    auth: bool,
    selection_only: bool,
    root: &str,
    disabled: Vec<&str>,
) -> LocalMcpLaunchConfig {
    LocalMcpLaunchConfig {
        with_tcp: true,
        http_port: 0,
        socket_path: Some(dir.join("mcp.sock")),
        discovery_path: Some(dir.join("mcp.json")),
        auth_enabled: auth,
        selection_only,
        root_directory: root.to_owned(),
        disabled_tools: disabled.into_iter().map(str::to_owned).collect(),
    }
}

#[test]
fn settings_and_app_only_commands_act_on_real_window() {
    assert_eq!(MCP_AUTH_KEY, "pairdraw:mcp:authentication-enabled");
    assert_eq!(MCP_SELECTION_ONLY_KEY, "pairdraw:mcp:selection-only");
    assert_eq!(MCP_ROOT_DIR_KEY, "pairdraw:mcp:root-directory");
    assert_eq!(MCP_DISABLED_TOOLS_KEY, "pairdraw:mcp:disabled-tools");

    let storage = LocalStorage::memory();
    pairdraw_desktop::open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, storage)
        .expect("headless session");
    let shell = pairdraw_desktop::headless_shell().expect("shell");
    shell.borrow_mut().dispatch("settings");
    shell.borrow_mut().settings_section_chosen("mcp");
    let window = pairdraw_desktop::headless_window().expect("window");

    // TS default: Require authentication is ON.
    assert!(window.get_mcp_auth_enabled());
    assert!(!window.get_mcp_selection_only());

    // Toggle auth off persists under TS's key.
    shell.borrow_mut().mcp_toggle_local_pref("auth");
    assert!(!window.get_mcp_auth_enabled());
    assert_eq!(
        shell
            .borrow()
            .workspace
            .borrow()
            .storage
            .get(MCP_AUTH_KEY)
            .as_deref(),
        Some("false")
    );

    // Tool access disable persists under TS's key.
    shell
        .borrow_mut()
        .mcp_set_tool_enabled("delete_node", false);
    assert_eq!(
        shell
            .borrow()
            .workspace
            .borrow()
            .storage
            .get(MCP_DISABLED_TOOLS_KEY)
            .as_deref(),
        Some(r#"["delete_node"]"#)
    );
    shell.borrow_mut().mcp_reset_tool_access();
    assert_eq!(
        shell
            .borrow()
            .workspace
            .borrow()
            .storage
            .get(MCP_DISABLED_TOOLS_KEY)
            .as_deref(),
        Some("[]")
    );

    // App-only commands act on real window tabs and save through desktop-services.
    let dir = temp_dir("appcmds");
    let save_path = dir.join("created.fig");
    shell.borrow_mut().close_settings();
    let mut bridge = DesktopMcpBridge::default();

    // Start from Home (0 doc tabs).
    let list = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "list_documents".to_owned(),
                args: json!({}),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(list.ok);
    assert_eq!(list.result.as_ref().unwrap()["documents"], json!([]));

    // new_document creates a real tab in Workspace.
    let created = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "new_document".to_owned(),
                args: json!({ "agent": { "session": "s1", "kind": "mcp" } }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(created.ok, "{:?}", created.error);
    let doc1_id = created.result.as_ref().unwrap()["target"]["documentId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(shell.borrow().workspace.borrow().document_tabs().len(), 1);

    // save_file writes through desktop-services atomic write.
    let saved = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "save_file".to_owned(),
                args: json!({
                    "document_id": doc1_id,
                    "path": save_path.to_str().unwrap(),
                    "agent": { "session": "s1", "kind": "mcp" }
                }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(saved.ok, "{:?}", saved.error);
    assert!(save_path.exists());

    // new_document #2 then activate_document #1 switches the real active tab.
    let created2 = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "new_document".to_owned(),
                args: json!({ "agent": { "session": "s1", "kind": "mcp" } }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(created2.ok);
    assert_eq!(shell.borrow().workspace.borrow().document_tabs().len(), 2);

    let act = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "activate_document".to_owned(),
                args: json!({ "document_id": doc1_id }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(act.ok, "{:?}", act.error);
    let active_after = shell
        .borrow()
        .workspace
        .borrow()
        .active_app()
        .and_then(|a| a.borrow().path.clone());
    assert_eq!(active_after.as_deref(), save_path.to_str());

    // close_file closes doc #1, leaving 1 tab.
    let closed = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "close_file".to_owned(),
                args: json!({
                    "document_id": doc1_id,
                    "agent": { "session": "s1", "kind": "mcp" }
                }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(closed.ok, "{:?}", closed.error);
    assert_eq!(shell.borrow().workspace.borrow().document_tabs().len(), 1);

    // open_file re-opens created.pen in a real tab.
    let opened = {
        let mut s = shell.borrow_mut();
        bridge.handle_request(
            &mut s,
            ToolCallRequest {
                command: "open_file".to_owned(),
                args: json!({
                    "path": save_path.to_str().unwrap(),
                    "agent": { "session": "s1", "kind": "mcp" }
                }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    assert!(opened.ok, "{:?}", opened.error);
    let reopened_path = shell
        .borrow()
        .workspace
        .borrow()
        .active_app()
        .and_then(|a| a.borrow().path.clone());
    assert_eq!(reopened_path.as_deref(), save_path.to_str());

    // Real Streamable HTTP MCP client session (`initialize`, `tools/list`, `list_documents`,
    // `get_page_tree`, `create_shape`, `get_page_tree`, and visible pixels in the rendered canvas).
    let (req_tx, req_rx) =
        std::sync::mpsc::channel::<(ToolCallRequest, tokio::sync::oneshot::Sender<ToolCallReply>)>(
        );
    let req_tx = std::sync::Mutex::new(req_tx);
    let mcp_dispatch: Arc<
        dyn Fn(ToolCallRequest, tokio::sync::oneshot::Sender<ToolCallReply>) + Send + Sync,
    > = Arc::new(move |req, reply_tx| {
        if let Ok(tx) = req_tx.lock() {
            let _ = tx.send((req, reply_tx));
        }
    });
    let root_dir = dir.join("root");
    std::fs::create_dir_all(&root_dir).expect("mkdir root");
    let sock_dir = std::path::PathBuf::from(format!("/tmp/pd-u5s-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sock_dir);
    std::fs::create_dir_all(&sock_dir).expect("mkdir sock");
    let cfg = make_cfg(
        &sock_dir,
        true,
        false,
        root_dir.to_str().unwrap(),
        vec!["export_image"],
    );
    let mut srv = LocalMcpServer::start(&cfg, mcp_dispatch).expect("start e2e mcp");
    let token = srv.auth_token.clone().expect("token");
    let port = srv.http_port;

    let mut run_mcp_http = |session: Option<&str>, payload: &str| -> (u16, String, String) {
        let (tx, rx) = std::sync::mpsc::channel();
        let token = token.clone();
        let session = session.map(str::to_owned);
        let payload = payload.to_owned();
        let jh = std::thread::spawn(move || {
            let mut extra = vec![("Accept", "application/json, text/event-stream")];
            if let Some(ref sid) = session {
                extra.push(("mcp-session-id", sid.as_str()));
            }
            let res = http_request_full(port, "POST", "/mcp", Some(&token), &extra, Some(&payload));
            let _ = tx.send(res);
        });
        loop {
            while let Ok((req, reply_tx)) = req_rx.try_recv() {
                let reply = {
                    let mut s = shell.borrow_mut();
                    bridge.handle_request(&mut s, req)
                };
                let _ = reply_tx.send(reply);
            }
            if let Ok(res) = rx.try_recv() {
                let _ = jh.join();
                return res;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };

    // initialize
    let (st, hdrs, body) = run_mcp_http(
        None,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"u5s-test","version":"1.0"}}}"#,
    );
    assert_eq!(st, 200, "initialize failed: {body}");
    let session_id = header_value(&hdrs, "mcp-session-id").expect("mcp-session-id header");
    let init_json = parse_mcp_json(&body);
    assert_eq!(init_json["result"]["serverInfo"]["name"], "pairdraw");

    // tools/list omits disabled tool `export_image`.
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
    );
    assert_eq!(st, 200, "tools/list failed: {body}");
    let tools_json = parse_mcp_json(&body);
    let tools = tools_json["result"]["tools"].as_array().expect("tools");
    assert!(!tools.iter().any(|t| t["name"] == "export_image"));
    assert!(tools.iter().any(|t| t["name"] == "render"));
    assert!(tools.iter().any(|t| t["name"] == "list_documents"));

    // list_documents
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_documents","arguments":{}}}"#,
    );
    assert_eq!(st, 200, "list_documents failed: {body}");
    assert!(body.contains("created"), "list_documents body: {body}");

    // get_page_tree before create_shape
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_page_tree","arguments":{}}}"#,
    );
    assert_eq!(st, 200, "get_page_tree before failed: {body}");
    let tree_before = parse_mcp_json(&body);
    assert_ne!(tree_before["result"]["isError"], true, "{body}");

    // render (bright red rectangle visible on canvas)
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r##"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"render","arguments":{"jsx":"<Frame name=\"McpRedRect\" width={220} height={160} fill=\"#ff0000\" />","x":120,"y":120}}}"##,
    );
    assert_eq!(st, 200, "render HTTP failed: {body}");
    let created_shape = parse_mcp_json(&body);
    assert!(
        created_shape.get("error").is_none(),
        "render returned JSON-RPC error: {body}"
    );
    assert_ne!(
        created_shape["result"]["isError"], true,
        "render returned error: {body}"
    );
    let created_body = body.clone();

    // get_page_tree after render contains McpRedRect
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"get_page_tree","arguments":{}}}"#,
    );
    assert_eq!(st, 200, "get_page_tree after failed: {body}");
    assert!(
        body.contains("McpRedRect"),
        "created shape missing from get_page_tree: {body}\nrender reply was: {created_body}"
    );

    // Verify the shape is rendered in the app window canvas (red pixel present).
    {
        let app_rc = shell
            .borrow()
            .workspace
            .borrow()
            .active_app()
            .expect("active app");
        let mut app = app_rc.borrow_mut();
        let pairdraw_desktop::App {
            viewport,
            document,
            render,
            page_id,
            ..
        } = &mut *app;
        viewport.zoom_to_fit(document.graph(), page_id);
        let (rgba, _w, _h) = render
            .raster_rgba(document.graph(), page_id, viewport, 1.0, None)
            .expect("raster canvas");
        let has_red = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[0] > 200 && px[1] < 40 && px[2] < 40);
        assert!(
            has_red,
            "expected red rectangle from create_shape to be visible in window canvas"
        );
    }

    // root_directory enforcement: document open outside root is refused.
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        &format!(
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"document","arguments":{{"action":"open","path":"{}"}}}}}}"#,
            save_path.to_str().unwrap()
        ),
    );
    assert_eq!(st, 200);
    let outside = parse_mcp_json(&body);
    assert_eq!(
        outside["result"]["isError"], true,
        "expected root escape refusal: {body}"
    );

    srv.stop();
    let _ = std::fs::remove_dir_all(&sock_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn server_enforces_auth_selection_scope_disabled_tools_and_cleans_up() {
    let dir = temp_dir("server");
    let root_dir = dir.join("allowed-root");
    std::fs::create_dir_all(&root_dir).expect("mkdir root");
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_cb = Arc::clone(&seen);
    let dispatch: Arc<
        dyn Fn(ToolCallRequest, tokio::sync::oneshot::Sender<ToolCallReply>) + Send + Sync,
    > = Arc::new(
        move |req: ToolCallRequest, tx: tokio::sync::oneshot::Sender<ToolCallReply>| {
            seen_cb.lock().expect("lock").push(req.command);
            let _ = tx.send(ToolCallReply::ok(json!({ "documents": [] })));
        },
    );

    // 1. Auth ON: /health unauth hides tools; /rpc without token -> 401; with token -> 200.
    let cfg = make_cfg(&dir, true, false, root_dir.to_str().unwrap_or(""), vec![]);
    let mut srv = LocalMcpServer::start(&cfg, Arc::clone(&dispatch)).expect("start auth on");
    let token = srv.auth_token.clone().expect("auto-generated token");
    assert_eq!(token.len(), 32);
    assert_eq!(srv.version, MCP_VERSION);
    assert!(dir.join("mcp.json").exists());
    assert!(dir.join("mcp.sock").exists());

    let (st, body) = http_request(srv.http_port, "GET", "/health", None, &[], None);
    assert_eq!(st, 200);
    let health: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(health["status"], "ok");
    assert_eq!(health["version"], MCP_VERSION);
    assert_eq!(health["authRequired"], true);
    assert!(health.get("tools").is_none());

    let (st, _) = http_request(
        srv.http_port,
        "POST",
        "/rpc",
        None,
        &[],
        Some(r#"{"command":"list_documents","args":{}}"#),
    );
    assert_eq!(st, 401);

    let (st, _) = http_request(
        srv.http_port,
        "POST",
        "/rpc",
        Some(&token),
        &[],
        Some(r#"{"command":"list_documents","args":{}}"#),
    );
    assert_eq!(st, 200);

    // Authorized /health includes tool descriptors.
    let (st, body) = http_request(srv.http_port, "GET", "/health", Some(&token), &[], None);
    assert_eq!(st, 200);
    let health: Value = serde_json::from_str(&body).expect("json");
    assert!(health["tools"].as_array().is_some_and(|a| !a.is_empty()));

    // Stop cleans up discovery + socket files.
    srv.stop();
    assert!(!dir.join("mcp.json").exists());
    assert!(!dir.join("mcp.sock").exists());

    // 2. Auth OFF + selection-only + disabled tool.
    let cfg = make_cfg(
        &dir,
        false,
        true,
        root_dir.to_str().unwrap_or(""),
        vec!["export_image"],
    );
    let mut srv = LocalMcpServer::start(&cfg, dispatch).expect("start auth off");
    assert!(srv.auth_token.is_none());

    let (st, body) = http_request(srv.http_port, "GET", "/health", None, &[], None);
    assert_eq!(st, 200);
    let health: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(health["authRequired"], false);
    let tools = health["tools"].as_array().expect("tools array");
    let export_image = tools
        .iter()
        .find(|t| t["name"] == "export_image")
        .expect("export_image descriptor");
    assert_eq!(export_image["enabled"], false);

    // Selection-only refuses delete_node on /rpc.
    let (st, body) = http_request(
        srv.http_port,
        "POST",
        "/rpc",
        None,
        &[],
        Some(r#"{"command":"tool","args":{"name":"delete_node","args":{"ids":["1:1"]}}}"#),
    );
    assert_eq!(st, 200);
    let reply: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(reply["ok"], false);
    assert!(
        reply["error"]
            .as_str()
            .is_some_and(|s| s.contains("shares only the selection"))
    );

    srv.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
