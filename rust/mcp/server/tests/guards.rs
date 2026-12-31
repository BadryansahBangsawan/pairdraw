//! What the local server refuses, and to whom. Expected answers come from the TS server's
//! `originGuard`, `requireToken` and `limitBody` (`packages/mcp/src/server/http-app.ts`) and from
//! `document(action: "recent")` (`rust/parity/mcp/shim.ts`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pairdraw_mcp_manifest::policy::ToolScope;
use pairdraw_mcp_server::{
    MockToolHost, ServerConfig, ServerHandle, ToolCallReply, ToolCallRequest, ToolHost,
    start_server,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;

const TOKEN: &str = "eeeeffff000011112222333344445555"; // gitleaks:allow: dummy test token

struct Server {
    handle: ServerHandle,
    calls: Arc<Mutex<Vec<String>>>,
    dir: tempfile::TempDir,
}

/// An app that hears of a session at once, whatever its tools are busy with.
struct App(MockToolHost);

impl ToolHost for App {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if request.command.starts_with("agent_session_") {
            let _ = reply.send(ToolCallReply::ok(json!({})));
        } else {
            self.0.dispatch(request, reply);
        }
    }
}

/// A server over a host that notes each command and answers it with `answer`.
async fn serve(
    token: Option<&str>,
    answer: impl Fn(&str) -> Value + Send + Sync + 'static,
) -> Server {
    serve_with(token, None, |_| {}, answer).await
}

async fn serve_with(
    token: Option<&str>,
    delay: Option<Duration>,
    configure: impl FnOnce(&mut ServerConfig),
    answer: impl Fn(&str) -> Value + Send + Sync + 'static,
) -> Server {
    let dir = tempfile::tempdir().expect("tempdir");
    let calls = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&calls);
    let tools = MockToolHost::new(move |req| {
        noted.lock().expect("lock").push(req.command.clone());
        ToolCallReply::ok(answer(&req.command))
    });
    tools.set_delay(delay);
    let mut cfg = ServerConfig::new(Arc::new(App(tools)));
    cfg.socket_path = Some(dir.path().join("g.sock"));
    cfg.discovery_path = Some(dir.path().join("g.json"));
    cfg.with_tcp = true;
    cfg.http_port = 0;
    cfg.auth_token = Some(token.map(str::to_owned));
    let root = dir.path().join("root");
    std::fs::create_dir(&root).expect("root");
    cfg.mcp_root = Some(root.to_string_lossy().into_owned());
    configure(&mut cfg);
    let handle = start_server(cfg).await.expect("start_server");
    Server { handle, calls, dir }
}

/// Sends the bytes as they are and returns the status and the body.
async fn raw(port: u16, request: &str) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut bytes))
        .await
        .expect("the server answers without the rest of the body")
        .expect("read");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").expect("a response");
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .expect("status");
    (status, head.to_ascii_lowercase(), body.to_owned())
}

fn post(path: &str, headers: &str, body: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

async fn mcp(port: u16, session: Option<&str>, body: &str) -> (u16, String, String) {
    let session = session
        .map(|id| format!("mcp-session-id: {id}\r\n"))
        .unwrap_or_default();
    let headers = format!(
        "host: 127.0.0.1\r\nauthorization: Bearer {TOKEN}\r\ncontent-type: application/json\r\naccept: application/json, text/event-stream\r\n{session}"
    );
    raw(port, &post("/mcp", &headers, body)).await
}

/// Opens an `/mcp` session, or gives the status the server refused it with.
async fn open_session(port: u16) -> Result<String, u16> {
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
    let (status, head, _) = mcp(port, None, init).await;
    if status != 200 {
        return Err(status);
    }
    let session = head
        .lines()
        .find_map(|line| line.strip_prefix("mcp-session-id: "))
        .expect("session id")
        .to_owned();
    mcp(
        port,
        Some(&session),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    )
    .await;
    Ok(session)
}

async fn call_tool(port: u16, session: &str, name: &str, args: Value) -> Value {
    let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":args}});
    let (status, _, body) = mcp(port, Some(session), &call.to_string()).await;
    assert_eq!(status, 200, "{body}");
    body.lines()
        .map(|line| line.strip_prefix("data: ").unwrap_or(line))
        .find_map(|line| {
            serde_json::from_str::<Value>(line)
                .ok()
                .filter(|v| v["id"] == 2)
        })
        .unwrap_or_else(|| panic!("no reply in {body}"))
}

#[tokio::test]
async fn every_route_refuses_other_sites_and_other_hosts() {
    let server = serve(None, |_| json!({})).await;
    let port = server.handle.http_port;
    let call = r#"{"command":"tool","args":{"name":"get_page_tree","args":{}}}"#;
    let evil_origin =
        "host: 127.0.0.1\r\norigin: https://evil.example\r\ncontent-type: text/plain\r\n";
    let evil_host = "host: evil.example\r\n";

    for path in ["/rpc", "/mcp", "/elsewhere"] {
        let (status, _, body) = raw(port, &post(path, evil_origin, call)).await;
        assert_eq!(
            (status, body.as_str()),
            (403, r#"{"error":"Origin not allowed"}"#),
            "{path}"
        );
        let (status, _, body) = raw(port, &post(path, evil_host, call)).await;
        assert_eq!(
            (status, body.as_str()),
            (403, r#"{"error":"Host not allowed"}"#),
            "{path}"
        );
    }
    for headers in [evil_origin, evil_host] {
        let request = format!("GET /health HTTP/1.1\r\n{headers}connection: close\r\n\r\n");
        let (status, _, _) = raw(port, &request).await;
        assert_eq!(status, 403, "/health with {headers}");
    }
    assert!(server.calls.lock().expect("lock").is_empty());

    // A local program sends no Origin; the desktop's own view sends its own.
    for headers in [
        "host: 127.0.0.1\r\n",
        "host: localhost\r\norigin: tauri://localhost\r\n",
    ] {
        let (status, _, _) = raw(port, &post("/rpc", headers, call)).await;
        assert_eq!(status, 200, "{headers}");
    }
    assert_eq!(server.calls.lock().expect("lock").len(), 2);
    server.handle.close().await;
}

#[tokio::test]
async fn rpc_checks_the_token_before_it_reads_the_body() {
    let server = serve(Some(TOKEN), |_| json!({})).await;
    let port = server.handle.http_port;

    // The body never arrives: only a server that answers from the headers answers at all.
    let head =
        "POST /rpc HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\ncontent-length: 5000\r\n";
    let (status, _, body) = raw(port, &format!("{head}\r\n")).await;
    assert_eq!(
        (status, body.as_str()),
        (401, r#"{"error":"Unauthorized"}"#)
    );

    let head = "POST /rpc HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\ncontent-length: 9000000000\r\n";
    let (status, _, body) = raw(
        port,
        &format!("{head}authorization: Bearer {TOKEN}\r\n\r\n"),
    )
    .await;
    assert_eq!(
        (status, body.as_str()),
        (413, r#"{"error":"Request is too large"}"#)
    );
    server.handle.close().await;
}

#[tokio::test]
async fn recent_documents_outside_the_root_stay_hidden() {
    let outside = tempfile::tempdir().expect("tempdir");
    let secret = outside
        .path()
        .join("secret.fig")
        .to_string_lossy()
        .into_owned();
    let files = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listed = Arc::clone(&files);
    let server = serve(
        Some(TOKEN),
        move |_| json!({ "files": *listed.lock().expect("lock") }),
    )
    .await;
    let port = server.handle.http_port;
    let root = server.dir.path().join("root");
    let entry =
        |path: String| json!({"path": path, "name": "n", "updated_at": "2026-12-25T00:00:00.000Z"});
    let inside = entry(root.join("mine.fig").to_string_lossy().into_owned());
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), root.join("link")).expect("symlink");
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(outside.path(), root.join("link")).expect("symlink");
    *files.lock().expect("lock") = vec![
        entry(secret),
        inside.clone(),
        entry(root.join("link/secret.fig").to_string_lossy().into_owned()),
        entry(root.join("../beside.fig").to_string_lossy().into_owned()),
    ];

    let session = open_session(port).await.expect("a session");
    let reply = call_tool(port, &session, "document", json!({"action": "recent"})).await;
    let text = reply["result"]["content"][0]["text"]
        .as_str()
        .expect("text");
    let result: Value = serde_json::from_str(text).expect("json");
    assert_eq!(result, json!({ "files": [inside] }));
    server.handle.close().await;
}

async fn rpc_tool(port: u16, name: &str, args: Value) -> (u16, Value) {
    let headers = format!("host: 127.0.0.1\r\nauthorization: Bearer {TOKEN}\r\n");
    let call = json!({"command": "tool", "args": {"name": name, "args": args}});
    let (status, _, body) = raw(port, &post("/rpc", &headers, &call.to_string())).await;
    (status, serde_json::from_str(&body).expect("json"))
}

/// `timeoutMessage` and the two deadlines of `packages/mcp/src/browser-rpc.ts`.
#[tokio::test]
async fn a_slow_call_gives_up_and_says_whether_it_may_still_be_applied() {
    const EDIT: &str = "RPC timeout (0s): the edit may still be applied. Do not retry it; call get_page_tree to see what the document now holds.";
    let slow = Some(Duration::from_millis(400));
    let limits = |ordinary: u64, document: u64| {
        move |cfg: &mut ServerConfig| {
            cfg.rpc_timeout = Duration::from_millis(ordinary);
            cfg.document_rpc_timeout = Duration::from_millis(document);
        }
    };
    let server = serve_with(Some(TOKEN), slow, limits(100, 100), |_| json!({})).await;
    let port = server.handle.http_port;
    let edit = json!({"id": "1:1", "text": "x"});
    let (status, reply) = rpc_tool(port, "update_node", edit.clone()).await;
    assert_eq!((status, reply), (502, json!({"ok": false, "error": EDIT})));
    let (_, reply) = rpc_tool(port, "document", json!({"action": "open", "path": "a.fig"})).await;
    assert_eq!(
        reply["error"],
        "RPC timeout (0s): the call may still be running. Do not retry it; check the result before starting it again."
    );
    let session = open_session(port).await.expect("a session");
    let reply = call_tool(port, &session, "update_node", edit.clone()).await;
    assert_eq!(reply["result"]["isError"], true);
    let text = reply["result"]["content"][0]["text"]
        .as_str()
        .expect("text");
    assert_eq!(
        serde_json::from_str::<Value>(text).expect("json"),
        json!({"error": EDIT})
    );
    server.handle.close().await;

    // An edit may take longer than a read, and a read sent while it runs waits with it.
    let server = serve_with(Some(TOKEN), slow, limits(100, 3000), |_| json!({})).await;
    let port = server.handle.http_port;
    let (status, reply) = rpc_tool(port, "get_node", json!({"id": "1:1"})).await;
    assert_eq!(
        (status, reply),
        (502, json!({"ok": false, "error": "RPC timeout (0s)"}))
    );
    let read = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        rpc_tool(port, "get_node", json!({"id": "1:1"})).await
    };
    let ((edited, _), (seen, _)) = tokio::join!(rpc_tool(port, "update_node", edit), read);
    assert_eq!((edited, seen), (200, 200));
    server.handle.close().await;
}

/// `evictionCandidate` (`packages/mcp/src/server/sessions.ts`).
#[tokio::test]
async fn a_new_client_takes_the_slot_of_the_session_left_idle_the_longest() {
    let ping = r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#;
    let server = serve_with(
        Some(TOKEN),
        Some(Duration::from_millis(1500)),
        |cfg| cfg.session_evict_idle = Duration::from_millis(500),
        |_| json!({}),
    )
    .await;
    let port = server.handle.http_port;
    let mut sessions = Vec::new();
    for _ in 0..10 {
        sessions.push(open_session(port).await.expect("a session"));
    }
    assert_eq!(
        open_session(port).await,
        Err(503),
        "every session was used just now"
    );

    // The first session works on a long call; the second is then the one unused the longest.
    let working = call_tool(port, &sessions[0], "get_node", json!({"id": "1:1"}));
    let newcomer = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        for session in &sessions[1..] {
            assert_eq!(mcp(port, Some(session), ping).await.0, 200);
        }
        tokio::time::sleep(Duration::from_millis(600)).await;
        open_session(port).await
    };
    let (answer, opened) = tokio::join!(working, newcomer);
    assert!(opened.is_ok(), "an idle session makes room: {opened:?}");
    assert!(answer["result"]["isError"].is_null(), "{answer}");
    assert_eq!(mcp(port, Some(&sessions[1]), ping).await.0, 404);
    assert_eq!(mcp(port, Some(&sessions[0]), ping).await.0, 200);
    server.handle.close().await;
}

/// Line 25 of `docs/specs/rust-mcp-surface.md`.
#[tokio::test]
async fn an_action_switched_off_by_its_old_name_never_reaches_the_app() {
    let server = serve_with(
        Some(TOKEN),
        None,
        |cfg| cfg.policy.disabled_tools = vec!["open_file".to_owned(), "set_fill".to_owned()],
        |_| json!({}),
    )
    .await;
    let port = server.handle.http_port;
    let session = open_session(port).await.expect("a session");
    for (tool, args) in [
        ("document", json!({"action": "open", "path": "a.fig"})),
        (
            "set_appearance",
            json!({"id": "1:1", "fill": {"color": "#fff"}}),
        ),
    ] {
        let reply = call_tool(port, &session, tool, args).await;
        assert_eq!(reply["result"]["isError"], true, "{tool}: {reply}");
    }
    assert!(server.calls.lock().expect("lock").is_empty());
    call_tool(port, &session, "document", json!({"action": "recent"})).await;
    assert_eq!(server.calls.lock().expect("lock").len(), 1);
    server.handle.close().await;
}

/// A question names layers (`id`, `layer_id`) and a document, and the selection's scope has no
/// tool for it: neither the tool nor one of the commands it takes may reach the app.
#[tokio::test]
async fn a_question_cannot_name_a_layer_while_only_the_selection_is_shared() {
    let server = serve_with(
        Some(TOKEN),
        None,
        |cfg| cfg.policy.scope = ToolScope::Selection,
        |_| json!({}),
    )
    .await;
    let port = server.handle.http_port;
    let ask = json!({"question": "Which?", "id": "1:1", "choices": [
        {"label": "A", "layer_id": "1:2"}, {"label": "B"}]});
    let session = open_session(port).await.expect("a session");
    let reply = call_tool(port, &session, "ask_person", ask.clone()).await;
    assert_eq!(
        reply["error"]["message"], "Tool ask_person not found",
        "{reply}"
    );

    let refused = |name: &str| {
        json!({"ok": false, "error": format!(
            "{name} is unavailable while Pairdraw shares only the selection with MCP clients")})
    };
    assert_eq!(
        rpc_tool(port, "ask_person", ask.clone()).await,
        (200, refused("ask_person"))
    );
    for command in ["ask_open", "ask_wait", "ask_cancel"] {
        let headers = format!("host: 127.0.0.1\r\nauthorization: Bearer {TOKEN}\r\n");
        let call = json!({"command": command, "args": {"agent": {"session": "s"}, "ask": ask}});
        let (_, _, body) = raw(port, &post("/rpc", &headers, &call.to_string())).await;
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("json"),
            refused(command)
        );
    }
    assert!(server.calls.lock().expect("lock").is_empty());
    server.handle.close().await;
}

/// A merged tool's action is the argument that tool really has; another tool's name for it beside
/// it does not open the scope.
#[tokio::test]
async fn an_argument_of_another_tool_does_not_open_the_selection_scope() {
    let server = serve_with(
        Some(TOKEN),
        None,
        |cfg| cfg.policy.scope = ToolScope::Selection,
        |_| json!({}),
    )
    .await;
    let port = server.handle.http_port;
    let session = open_session(port).await.expect("a session");
    for (tool, args) in [
        (
            "get_code",
            json!({"action": "css", "format": "jsx", "id": "1:1"}),
        ),
        (
            "get_node",
            json!({"action": "node", "view": "ancestors", "id": "1:1"}),
        ),
        (
            "selection",
            json!({"view": "get", "action": "set", "ids": ["1:1"]}),
        ),
        ("selection", json!({"view": "get"})),
    ] {
        let refused = format!(
            "{tool} is unavailable while Pairdraw shares only the selection with MCP clients"
        );
        assert_eq!(
            rpc_tool(port, tool, args.clone()).await,
            (200, json!({"ok": false, "error": refused})),
            "{args}"
        );
        let reply = call_tool(port, &session, tool, args.clone()).await;
        assert_eq!(reply["result"]["isError"], true, "{tool} {args}: {reply}");
    }
    assert!(server.calls.lock().expect("lock").is_empty());
    server.handle.close().await;
}

/// Numbers that are not whole, texts that are no number, and texts and lists that are too short or too long are
/// refused before the app is asked. Every expected text is the answer of 0.22.5 to the same call.
#[tokio::test]
async fn numbers_and_lengths_that_do_not_fit_are_refused_before_the_app_is_asked() {
    let server = serve(Some(TOKEN), |_| json!({})).await;
    let port = server.handle.http_port;
    let session = open_session(port).await.expect("a session");
    let long = "x".repeat(501);
    // 251 of these are 502 units for JavaScript, which 0.22.5 counts.
    let wide = "\u{1F600}".repeat(251);
    for (tool, args, said) in [
        (
            "export_image",
            json!({ "quality": 1.5 }),
            "× Invalid integer: Received 1.5\n  → at quality",
        ),
        (
            "export_image",
            json!({ "quality": "100.5" }),
            "× Invalid integer: Received 100.5\n  → at quality\n\
             × Invalid value: Expected <=100 but received 100.5\n  → at quality",
        ),
        (
            "selection",
            json!({ "action": "get", "depth": 1.5 }),
            "× Invalid integer: Received 1.5\n  → at depth",
        ),
        (
            "export_image",
            json!({ "scale": "abc" }),
            "× Invalid type: Expected number but received \"abc\"\n  → at scale",
        ),
        (
            "set_layout",
            json!({ "id": "0:3", "padding": true }),
            "× Invalid type: Expected number but received true\n  → at padding",
        ),
        (
            "export_image",
            json!({ "scale": "0x10" }),
            "× Invalid value: Expected <=4 but received 16\n  → at scale",
        ),
        (
            "render",
            json!({ "jsx": "<Frame />", "x": "1e999" }),
            "× Invalid value: Expected <=1.7976931348623157e+308 but received Infinity\n  → at x",
        ),
        (
            "export_image",
            json!({ "ids": [] }),
            "× Invalid length: Expected >=1 but received 0\n  → at ids",
        ),
        (
            "export_image",
            json!({ "ids": ["0:3", 5] }),
            "× Invalid type: Expected string but received 5\n  → at ids[1]",
        ),
        (
            "design_memory",
            json!({ "action": "check", "colors": vec!["#fff"; 65] }),
            "× Invalid length: Expected <=64 but received 65\n  → at colors",
        ),
        (
            "set_image_fill",
            json!({ "id": "0:3", "url": "" }),
            "× Invalid length: Expected !0 but received 0\n  → at url",
        ),
        (
            "document",
            json!({ "action": "new", "path": "" }),
            "× Invalid length: Expected >=1 but received 0\n  → at path",
        ),
        (
            "browser",
            json!({ "action": "read_element", "selector": long }),
            "× Invalid length: Expected <=500 but received 501\n  → at selector",
        ),
        (
            "browser",
            json!({ "action": "read_element", "selector": wide }),
            "× Invalid length: Expected <=500 but received 502\n  → at selector",
        ),
    ] {
        let result = call_tool(port, &session, tool, args).await["result"].take();
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
        let expected = format!("Invalid arguments for {tool}:\n{said}");
        assert_eq!(result["content"][0]["text"], json!(expected));
    }
    let asked = || {
        let calls = server.calls.lock().expect("lock");
        calls.iter().filter(|call| *call == "tool").count()
    };
    assert_eq!(asked(), 0);
    // What fits still reaches the app: text as a number, and text of its own beside one.
    for (tool, args) in [
        ("export_image", json!({ "quality": "50", "scale": 2 })),
        ("set_layout", json!({ "id": "0:3", "padding": "16px 24px" })),
    ] {
        let before = asked();
        call_tool(port, &session, tool, args).await;
        assert!(asked() > before, "{tool} did not reach the app");
    }
}

/// The schema of a tool holds the arguments of all its actions; one that belongs to another action is refused before
/// the app is asked. Every expected text is the answer of 0.22.5 to the same call.
#[tokio::test]
async fn arguments_of_another_action_are_refused_before_the_app_is_asked() {
    let server = serve(Some(TOKEN), |_| json!({})).await;
    let port = server.handle.http_port;
    let session = open_session(port).await.expect("a session");
    for (tool, args, said) in [
        (
            "document",
            json!({ "action": "recent", "document_id": "1" }),
            "× Unknown argument \"document_id\"\n  → at document_id",
        ),
        (
            "document",
            json!({ "action": "activate", "unsaved": "save" }),
            "× Missing required argument \"document_id\"\n  → at document_id\n\
             × Unknown argument \"unsaved\". Accepted: document_id, page_id\n  → at unsaved",
        ),
        (
            "design_memory",
            // The first of the tool's own order, not of the call's.
            json!({ "action": "get", "text": "x", "colors": ["#fff"] }),
            "× Unknown argument \"colors\"\n  → at colors",
        ),
        (
            "design_memory",
            json!({ "action": "check", "text": "x" }),
            "× Unknown argument \"text\". Accepted: colors, fonts, font_sizes, spacing, radius\n  → at text",
        ),
        (
            "design_memory",
            json!({ "action": "record", "radius": [1] }),
            "× Missing required argument \"text\"\n  → at text\n\
             × Unknown argument \"radius\". Accepted: text, example_node_id\n  → at radius",
        ),
        (
            "import",
            json!({ "format": "svg", "source": "<svg/>", "tailwind": true }),
            "× Unknown argument \"tailwind\". Accepted: svg, name, color, parent_id, x, y\n  → at tailwind",
        ),
        (
            "import",
            json!({ "format": "code", "source": "<a/>", "color": "#fff" }),
            "× Unknown argument \"color\". Accepted: code, css, language, tailwind, parent_id, x, y\n  → at color",
        ),
        (
            "export",
            json!({ "format": "svg", "page_ids": ["0:1"] }),
            "× Unknown argument \"page_ids\". Accepted: ids, path\n  → at page_ids",
        ),
        (
            "get_node",
            json!({ "view": "behaviour", "id": "0:3", "depth": 1 }),
            "× Unknown argument \"depth\". Accepted: id\n  → at depth",
        ),
        // Of several that no action knows, the first is told.
        (
            "page",
            json!({ "action": "list", "zz": 1, "aa": 2 }),
            "× Unknown argument \"zz\". Accepted: action, name, page, document_id, page_id\n  → at zz",
        ),
    ] {
        let result = call_tool(port, &session, tool, args).await["result"].take();
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
        let expected = format!("Invalid arguments for {tool}:\n{said}");
        assert_eq!(result["content"][0]["text"], json!(expected));
    }
    let asked = || {
        let calls = server.calls.lock().expect("lock");
        calls.iter().filter(|call| *call == "tool").count()
    };
    assert_eq!(asked(), 0);
    // What belongs to the action still reaches the app, with the document it is for.
    for (tool, args) in [
        (
            "document",
            json!({ "action": "close", "unsaved": "discard", "document_id": "1" }),
        ),
        (
            "design_memory",
            json!({ "action": "get", "document_id": "1", "page_id": "0:1" }),
        ),
        (
            "import",
            json!({ "format": "svg", "source": "<svg/>", "color": "#fff", "document_id": "1" }),
        ),
        // The app gives `ids` and `depth` a meaning for JSX too, which 0.22.5 has for CSS alone.
        (
            "get_code",
            json!({ "format": "jsx", "ids": ["0:3"], "depth": 1 }),
        ),
    ] {
        let before = asked();
        let answer = call_tool(port, &session, tool, args).await;
        assert!(asked() > before, "{tool} did not reach the app: {answer}");
    }
}

/// The bounds a tool declares hold as in 0.22.5, whose refusals these are: a picture of a negative size used to reach
/// the app, which then said that there was nothing to see.
#[tokio::test]
async fn numbers_out_of_bounds_are_refused_before_the_app_is_asked() {
    let server = serve(Some(TOKEN), |_| json!({})).await;
    let port = server.handle.http_port;
    let session = open_session(port).await.expect("a session");
    for (tool, args, said) in [
        (
            "export_image",
            json!({ "scale": -1 }),
            "Expected >=0.1 but received -1\n  → at scale",
        ),
        (
            "export_image",
            json!({ "scale": "-1" }),
            "Expected >=0.1 but received -1\n  → at scale",
        ),
        (
            "export_image",
            json!({ "maxEdge": -1 }),
            "Expected >=64 but received -1\n  → at maxEdge",
        ),
        (
            "export_image",
            json!({ "scale": 5 }),
            "Expected <=4 but received 5\n  → at scale",
        ),
        (
            "export_image",
            json!({ "quality": 101 }),
            "Expected <=100 but received 101\n  → at quality",
        ),
        (
            "set_layout",
            json!({ "id": "0:3", "spacing": -1 }),
            "Expected >=0 but received -1\n  → at spacing",
        ),
    ] {
        let result = call_tool(port, &session, tool, args).await["result"].take();
        assert_eq!(result["isError"], json!(true), "{result}");
        let expected = format!("Invalid arguments for {tool}:\n× Invalid value: {said}");
        assert_eq!(result["content"][0]["text"], json!(expected));
    }
    assert!(
        !server
            .calls
            .lock()
            .expect("lock")
            .iter()
            .any(|call| call == "tool")
    );
    let fine = json!({ "scale": 0.1, "maxEdge": "64", "quality": 100 });
    call_tool(port, &session, "export_image", fine).await;
    assert!(
        server
            .calls
            .lock()
            .expect("lock")
            .iter()
            .any(|call| call == "tool")
    );
}
