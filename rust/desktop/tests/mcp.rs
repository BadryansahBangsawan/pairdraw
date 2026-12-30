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
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest};
use serde_json::{Value, json};
use slint::ComponentHandle as _;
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

/// A call of a server that shares only the selection (`limitToSelection`,
/// `src/app/automation/bridge/selection-scope.ts`), in the tab in front; it leaves no layers behind.
fn only_the_selection_is_shared(
    bridge: &mut DesktopMcpBridge,
    shell: &mut pairdraw_desktop::shell::Shell,
) {
    let front = shell.workspace.borrow().active_app();
    let mut call = |name: &str, args: Value, scope: Option<&str>| -> Result<Value, String> {
        let mut rpc = json!({
            "name": name, "args": args, "agent": { "session": "s1", "kind": "mcp" }
        });
        if let Some(scope) = scope {
            rpc["scope"] = json!(scope);
        }
        let reply = bridge.handle_request(
            shell,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: rpc,
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        );
        if reply.ok {
            Ok(reply.result.unwrap_or(Value::Null))
        } else {
            Err(reply.error.unwrap_or_default())
        }
    };
    let mut frame = |name: &str| {
        let jsx = format!("<Frame name=\"{name}\" width={{50}} height={{50}} />");
        let made = call("render", json!({ "jsx": jsx }), None).expect("render");
        made["id"].as_str().expect("an id").to_owned()
    };
    let (shared, other) = (frame("Shared"), frame("Other"));
    let selected = json!({ "action": "set", "ids": [shared] });
    call("selection", selected, None).expect("select");

    let outside = format!("{other} is outside the selection Pairdraw shares; use get_selection");
    for (id, refused) in [(&other, Some(&outside)), (&shared, None)] {
        for (tool, args) in [
            ("get_node", json!({ "id": id })),
            ("get_code", json!({ "format": "css", "id": id })),
            ("get_page_tree", json!({ "root_id": id })),
            ("describe", json!({ "ids": [shared, id] })),
            ("export_image", json!({ "ids": [id] })),
        ] {
            let reply = call(tool, args, Some("selection"));
            assert_eq!(reply.as_ref().err(), refused, "{tool} of {id}");
        }
    }
    // The person's selection and the agent's are one, as `makeFigmaFromStore` makes them.
    let app = front.expect("a document in front");
    let layer = |id: &str| scene_graph::types::JsString::from(id);
    assert_eq!(app.borrow().editor.state.selected_ids, [layer(&shared)]);
    app.borrow_mut().editor.state.selected_ids = vec![layer(&other)];
    let seen = call("selection", json!({ "action": "get" }), None).expect("the selection");
    assert_eq!(seen["selection"][0]["id"], json!(other));
    app.borrow_mut().editor.state.selected_ids = vec![layer(&shared)];

    for id in [shared, other] {
        call("delete_node", json!({ "id": id }), None).expect("delete");
    }
}

/// A target that is not there is an error for the agent; the app goes on and answers the next call.
fn a_target_that_is_not_there_is_an_error(
    bridge: &mut DesktopMcpBridge,
    shell: &mut pairdraw_desktop::shell::Shell,
) {
    let mut call = |args: Value| {
        let mut rpc = json!({
            "name": "get_page_tree", "args": {}, "agent": { "session": "s1", "kind": "mcp" }
        });
        for (key, value) in args.as_object().expect("an object") {
            rpc[key] = value.clone();
        }
        bridge.handle_request(
            shell,
            ToolCallRequest {
                command: "tool".to_owned(),
                args: rpc,
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    for wrong in [
        json!({ "page_id": "nope" }),
        json!({ "document_id": "nope" }),
    ] {
        let reply = call(wrong.clone());
        assert!(!reply.ok, "{wrong}");
        assert!(
            reply.error.is_some_and(|error| !error.is_empty()),
            "{wrong}"
        );
    }
    let next = call(json!({}));
    assert!(next.ok, "{:?}", next.error);
}

const INSTALLED: &str = "Installed Face";

/// A computer with one more font than the app brings.
struct OneInstalledFace;

impl core_font_host::LocalFontSource for OneInstalledFace {
    fn list_families(&mut self) -> Vec<String> {
        vec![INSTALLED.to_owned()]
    }

    fn load_face(&mut self, family: &str, _style: &str) -> Option<Vec<u8>> {
        let inter = core_font_host::process_loaded_data("Inter", "Regular")?;
        (family == INSTALLED).then(|| match inter {
            core_font_host::FontData::Static(bytes) => bytes.to_vec(),
            core_font_host::FontData::Owned(bytes) => bytes.to_vec(),
        })
    }
}

/// The read commands of `/rpc` answer for the document in front and name it, and change nothing.
fn a_read_command_answers_for_its_document(
    bridge: &mut DesktopMcpBridge,
    shell: &mut pairdraw_desktop::shell::Shell,
) {
    let front = shell.workspace.borrow().active_app();
    let front = front.expect("a document in front");
    let mut call = |command: &str, args: Value| {
        bridge.handle_request(
            shell,
            ToolCallRequest {
                command: command.to_owned(),
                args,
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
        )
    };
    let pages = call("pages", json!({}));
    assert!(pages.ok, "{:?}", pages.error);
    let page = pages.result.expect("pages")[0].clone();
    let target = pages.target.expect("a target");
    assert_eq!(target["pageId"], page["id"]);

    let tree = call(
        "tree",
        json!({ "document_id": target["documentId"], "page_id": page["id"] }),
    );
    assert_eq!(tree.result.expect("a tree")["page"]["id"], page["id"]);
    assert_eq!(tree.target.expect("a target"), target);

    let find = call("find", json!({ "name": 5 }));
    assert_eq!(
        find.error.as_deref(),
        Some("args.name?.toLowerCase is not a function")
    );

    // Text in an installed face no layer used yet is as large as it is the next time.
    core_font_host::process_host()
        .expect("fonts")
        .borrow_mut()
        .set_local_font_source(Some(Box::new(OneInstalledFace)));
    let sizes = |children: &Value| {
        let app = front.borrow();
        [0, 1].map(|at: usize| {
            let id = scene_graph::types::JsString::from(children[at].as_str().expect("an id"));
            let node = app.document.graph().node(&id).expect("a layer");
            [&node.width, &node.height, &node.y].map(|field| field.value().copied())
        })
    };
    let mut column = |x: i32| {
        let jsx = format!(
            r#"<Frame name="Column" w={{320}} h={{300}} flex="col" gap={{16}}><Text font="{INSTALLED}" size={{28}}>Sign in</Text><Frame name="Below" w="fill" h={{48}}/></Frame>"#
        );
        let args = json!({ "jsx": jsx, "x": x, "y": 900 });
        let made = call("tool", json!({ "name": "render", "args": args }));
        made.result.expect("a column")["children"].clone()
    };
    let (first, second) = (column(0), column(400));
    assert_eq!(sizes(&first), sizes(&second));
    // What an agent writes moves what is laid out after it.
    let args = json!({ "id": first[0], "content": "Sign in\nor join" });
    let wrote = call("tool", json!({ "name": "set_text", "args": args }));
    assert!(wrote.ok, "{:?}", wrote.error);
    let ([[_, before, _], _], [[_, tall, _], [_, _, below]]) = (sizes(&second), sizes(&first));
    assert!(tall > before, "two lines are taller: {tall:?}, {before:?}");
    assert_eq!(below, tall.map(|tall: f64| tall + 16.0));

    // `query`, `tokens` and `font-status` answer what their commands give once awaited.
    let jsx = "<Text name=\"Asked\" font=\"Inter\" weight=\"bold\">Hello</Text>";
    let made = call("tool", json!({ "name": "render", "args": { "jsx": jsx } }));
    let id = made.result.expect("a text")["id"].clone();
    let found = call("query", json!({ "selector": "//TEXT[@name='Asked']" }));
    assert_eq!(found.result.expect("matches")[0]["id"], id);
    let bad = call("query", json!({ "selector": "//[" })).result;
    let message = bad.expect("an answer")["error"].clone();
    assert!(
        message
            .as_str()
            .is_some_and(|m| m.starts_with("XPath error: ")),
        "{message}"
    );
    assert_eq!(
        call("tokens", json!({ "collection": "nowhere" })).result,
        Some(json!({ "css": "", "tokenCount": 0, "issues": [] }))
    );
    for (args, message) in [
        (
            json!({ "type": "x" }),
            "Unknown variable type: x. Use COLOR, FLOAT, STRING, BOOLEAN.",
        ),
        (
            json!({ "collection": 5 }),
            "options.collection?.toLowerCase is not a function",
        ),
    ] {
        let reply = call("tokens", args);
        assert_eq!(reply.error.as_deref(), Some(message));
    }
    let fonts = call("font-status", json!({})).result.expect("a report");
    let bold = fonts["faces"]
        .as_array()
        .and_then(|faces| faces.iter().find(|face| face["style"] == "Bold"))
        .unwrap_or_else(|| panic!("no bold face in {fonts}"));
    assert_eq!(bold["family"], "Inter");
    assert_eq!(bold["status"], "available", "{fonts}");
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
    shell
        .borrow_mut()
        .show_settings_page(SettingsPage::Assistants);
    let on = |id: &str| {
        let rows = shell.borrow().settings_rows();
        let row = rows.iter().find(|(row, ..)| row == id);
        row.expect("row").2 == "true"
    };

    // TS default: Require authentication is ON.
    assert!(on("mcp.token"));
    assert!(!on("mcp.selection"));

    // Toggle auth off persists under TS's key.
    shell.borrow_mut().mcp_toggle_local_pref("auth");
    assert!(!on("mcp.token"));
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
        .mcp_set_tools_enabled(&["delete_node".to_owned()], false);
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

    only_the_selection_is_shared(&mut bridge, &mut shell.borrow_mut());
    a_target_that_is_not_there_is_an_error(&mut bridge, &mut shell.borrow_mut());
    a_read_command_answers_for_its_document(&mut bridge, &mut shell.borrow_mut());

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
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"document","arguments":{{"action":"open","path":{}}}}}}}"#,
            json!(save_path)
        ),
    );
    assert_eq!(st, 200);
    let outside = parse_mcp_json(&body);
    assert_eq!(
        outside["result"]["isError"], true,
        "expected root escape refusal: {body}"
    );

    // Built-in browser MCP flow against a real local HTTP server (`load` + `read_outline` +
    // `screenshot_to_canvas` + closed-window refusal).
    let (page_url, page_stop, page_thread) = start_local_test_page();
    // Closed window must refuse before reaching the webview.
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        &format!(
            r#"{{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{{"name":"browser","arguments":{{"action":"load","url":"{page_url}"}}}}}}"#
        ),
    );
    assert_eq!(st, 200);
    let closed_resp = parse_mcp_json(&body);
    assert_eq!(
        closed_resp["result"]["isError"], true,
        "expected closed window refusal: {body}"
    );

    // Attach an HTTP-backed webview on this worker thread (the real wry WKWebView runs on the
    // macOS main thread in `tests/browser_wry.rs`).
    let test_webview = std::rc::Rc::new(LocalHttpWebview::new());
    shell
        .borrow()
        .browser_hub()
        .set_webview(test_webview.clone());
    // A page nobody answers for is a notice, not the end of the app.
    shell
        .borrow_mut()
        .browser_submit_address("http://127.0.0.1:1/");
    assert!(!shell.borrow().browser_hub().state.borrow().loading);
    let ui = pairdraw_desktop::headless_window().expect("window");
    assert_eq!(
        ui.global::<pairdraw_desktop::U7>().get_notice_tone(),
        2,
        "the notice is an error"
    );
    shell.borrow_mut().browser_submit_address(&page_url);
    assert!(shell.borrow().browser_hub().state.borrow().open);

    // `browser` action=load navigates the open browser window to `/page2`.
    let page2_url = format!("{page_url}page2");
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        &format!(
            r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"browser","arguments":{{"action":"load","url":"{page2_url}"}}}}}}"#
        ),
    );
    assert_eq!(st, 200, "browser load HTTP failed: {body}");
    let load_json = parse_mcp_json(&body);
    assert_ne!(
        load_json["result"]["isError"], true,
        "browser load failed: {body}"
    );
    assert!(
        body.contains("page2"),
        "expected loaded url in reply: {body}"
    );
    assert_eq!(test_webview.last_url().as_deref(), Some(page2_url.as_str()));

    // `browser` action=read_outline returns the page's untrusted outline reading.
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"browser","arguments":{"action":"read_outline"}}}"#,
    );
    assert_eq!(st, 200, "browser read_outline HTTP failed: {body}");
    let outline_json = parse_mcp_json(&body);
    assert_ne!(
        outline_json["result"]["isError"], true,
        "read_outline failed: {body}"
    );
    assert!(
        body.contains("Local Page Two"),
        "outline missing heading: {body}"
    );

    // `browser` action=screenshot_to_canvas places a real View image node on the canvas.
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"browser","arguments":{"action":"screenshot_to_canvas","kind":"visible"}}}"#,
    );
    assert_eq!(st, 200, "browser screenshot_to_canvas HTTP failed: {body}");
    let shot_json = parse_mcp_json(&body);
    assert_ne!(
        shot_json["result"]["isError"], true,
        "screenshot_to_canvas failed: {body}"
    );
    let shot_text = shot_json["result"]["content"][0]["text"]
        .as_str()
        .expect("screenshot_to_canvas content text");
    let shot_payload: Value = serde_json::from_str(shot_text).expect("shot payload json");
    assert_eq!(
        shot_payload["placed"], true,
        "expected placed:true: {shot_text}"
    );

    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"get_page_tree","arguments":{}}}"#,
    );
    assert_eq!(st, 200);
    assert!(
        body.contains("View"),
        "expected placed browser View screenshot layer in page tree: {body}"
    );
    // Verify the image bytes were actually stored in the graph.
    {
        let app_rc = shell
            .borrow()
            .workspace
            .borrow()
            .active_app()
            .expect("active app");
        let app = app_rc.borrow();
        let has_image = app.document.graph().nodes().any(|n| {
            n.name.value().is_some_and(|name| name.spelled() == "View")
                && n.fills.value().is_some_and(|fills| {
                    fills.iter().any(|f| {
                        f.type_.as_str() == "IMAGE"
                            && f.image_hash
                                .value()
                                .is_some_and(|h| app.document.graph().images.contains_key(h))
                    })
                })
        });
        assert!(has_image, "View node missing stored IMAGE fill");
    }

    page_stop.store(true, std::sync::atomic::Ordering::Release);
    let _ = page_thread.join();

    // `image_ai` action=generate over the real `LiveHttpClients` (`UreqHttp`) -> local stub HTTP
    // server using the openai-compatible localhost URL and an in-memory fake key.
    let (ai_url, ai_seen, ai_stop, ai_thread) = start_local_image_ai_stub();
    {
        let s = shell.borrow();
        let mut ws = s.workspace.borrow_mut();
        ws.storage.set(
            pairdraw_desktop::media::IMAGE_AI_PROVIDER_KEY,
            "openai-compatible",
        );
        ws.storage
            .set(pairdraw_desktop::media::IMAGE_AI_BASE_URL_KEY, &ai_url);
        ws.storage
            .set(pairdraw_desktop::media::IMAGE_AI_MODEL_KEY, "stub-image-1");
        pairdraw_desktop::media::set_image_ai_key(
            &ws.credential_store,
            "openai-compatible",
            "sk-fake-local-test",
        )
        .expect("store fake key");
    }
    let (st, _, body) = run_mcp_http(
        Some(&session_id),
        r#"{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"image_ai","arguments":{"action":"generate","prompt":"Stub red dot","width":64}}}"#,
    );
    assert_eq!(st, 200, "image_ai generate HTTP failed: {body}");
    let ai_json = parse_mcp_json(&body);
    assert_ne!(
        ai_json["result"]["isError"], true,
        "image_ai generate returned error: {body}"
    );
    let ai_text = ai_json["result"]["content"][0]["text"]
        .as_str()
        .expect("image_ai content text");
    assert!(
        ai_text.contains("Stub red dot"),
        "expected created layer named from prompt: {ai_text}"
    );
    {
        let seen = ai_seen.lock().expect("ai_seen lock");
        assert!(
            seen.iter()
                .any(|req| req.contains("POST /v1/images/generations")
                    && req
                        .to_ascii_lowercase()
                        .contains("authorization: bearer sk-fake-local-test")
                    && req.contains("Stub red dot")),
            "stub server did not see expected image_ai request: {seen:?}"
        );
    }
    ai_stop.store(true, std::sync::atomic::Ordering::Release);
    let _ = ai_thread.join();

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
    assert_eq!(dir.join("mcp.sock").exists(), cfg!(unix));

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

fn start_local_test_page() -> (
    String,
    Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<()>,
) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind local page server");
    let addr = listener.local_addr().expect("local addr");
    listener.set_nonblocking(true).expect("nonblocking");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        while !stop_flag.load(std::sync::atomic::Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    // macOS hands the listener's non-blocking mode on: a read before the request
                    // arrives would find nothing and answer with page one.
                    stream.set_nonblocking(false).expect("blocking");
                    let mut buf = [0u8; 1024];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first = req.lines().next().unwrap_or("");
                    let body = if first.contains(" /page2 ") {
                        "<!doctype html><html><head><title>Local Page Two</title></head><body><h1>Local Page Two</h1></body></html>"
                    } else {
                        "<!doctype html><html><head><title>Local Page One</title></head><body><h1>Local Page One</h1></body></html>"
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (format!("http://127.0.0.1:{}/", addr.port()), stop, handle)
}

type ImageAiStub = (
    String,
    Arc<Mutex<Vec<String>>>,
    Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<()>,
);

fn start_local_image_ai_stub() -> ImageAiStub {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind image ai stub");
    let addr = listener.local_addr().expect("image ai stub addr");
    listener
        .set_nonblocking(true)
        .expect("nonblocking image ai stub");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop_flag = Arc::clone(&stop);
    let seen_flag = Arc::clone(&seen);
    let handle = std::thread::spawn(move || {
        let resp_body = r#"{"data":[{"b64_json":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="}]}"#;
        while !stop_flag.load(std::sync::atomic::Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream.set_nonblocking(false).expect("blocking");
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut raw = Vec::new();
                    let mut buf = [0u8; 4096];
                    loop {
                        match stream.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                raw.extend_from_slice(&buf[..n]);
                                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let head = String::from_utf8_lossy(&raw[..pos]);
                                    let content_len = head
                                        .lines()
                                        .find_map(|l| {
                                            let (k, v) = l.split_once(':')?;
                                            if k.trim().eq_ignore_ascii_case("content-length") {
                                                v.trim().parse::<usize>().ok()
                                            } else {
                                                None
                                            }
                                        })
                                        .unwrap_or(0);
                                    if raw.len() >= pos + 4 + content_len {
                                        break;
                                    }
                                }
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                std::thread::sleep(Duration::from_millis(5));
                            }
                            Err(_) => break,
                        }
                    }
                    let req_text = String::from_utf8_lossy(&raw).into_owned();
                    if let Ok(mut guard) = seen_flag.lock() {
                        guard.push(req_text);
                    }
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                        resp_body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (
        format!("http://127.0.0.1:{}/v1", addr.port()),
        seen,
        stop,
        handle,
    )
}

/// Worker-thread HTTP-backed `app_browser::webview::Webview` used by `tests/mcp.rs`
/// (the real macOS main-thread `wry` WKWebView test lives in `tests/browser_wry.rs`).
struct LocalHttpWebview {
    inner: std::cell::RefCell<LocalHttpState>,
}

#[derive(Default)]
struct LocalHttpState {
    url: Option<String>,
    title: String,
    page_listeners: Vec<Box<dyn FnMut(Value)>>,
    closed_listeners: Vec<Box<dyn FnMut(Value)>>,
}

impl LocalHttpWebview {
    fn new() -> Self {
        Self {
            inner: std::cell::RefCell::new(LocalHttpState::default()),
        }
    }

    fn last_url(&self) -> Option<String> {
        self.inner.borrow().url.clone()
    }

    fn fetch_title(&self, raw_url: &str) -> Result<String, String> {
        let parsed = pairdraw_desktop::browser::browser_url(raw_url)?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let port = parsed.port_or_known_default().unwrap_or(80);
        let path = parsed.path();
        let mut stream = TcpStream::connect((host, port)).map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        let req =
            format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
        stream
            .write_all(req.as_bytes())
            .map_err(|e| e.to_string())?;
        let mut body = String::new();
        stream
            .read_to_string(&mut body)
            .map_err(|e| e.to_string())?;
        let title = body
            .split_once("<title>")
            .and_then(|(_, rest)| rest.split_once("</title>"))
            .map(|(t, _)| t.to_owned())
            .unwrap_or_default();
        Ok(title)
    }

    fn emit_page(&self, url: String, title: String) {
        let payload = json!({ "url": url, "title": title });
        let mut listeners = std::mem::take(&mut self.inner.borrow_mut().page_listeners);
        for cb in &mut listeners {
            cb(payload.clone());
        }
        self.inner.borrow_mut().page_listeners = listeners;
    }
}

impl app_browser::webview::Webview for LocalHttpWebview {
    fn open(&self, url: &str) -> Result<(), String> {
        let title = self.fetch_title(url)?;
        {
            let mut st = self.inner.borrow_mut();
            st.url = Some(url.to_owned());
            st.title = title.clone();
        }
        self.emit_page(url.to_owned(), title);
        Ok(())
    }

    fn navigate(&self, url: &str) -> Result<(), String> {
        self.open(url)
    }

    fn back(&self) -> Result<(), String> {
        Ok(())
    }

    fn forward(&self) -> Result<(), String> {
        Ok(())
    }

    fn reload(&self) -> Result<(), String> {
        Ok(())
    }

    fn set_zoom(&self, _percent: f64) -> Result<(), String> {
        Ok(())
    }

    fn set_device(&self, _width: f64, _height: f64) -> Result<(), String> {
        Ok(())
    }

    fn close(&self) -> Result<(), String> {
        self.inner.borrow_mut().url = None;
        let mut listeners = std::mem::take(&mut self.inner.borrow_mut().closed_listeners);
        for cb in &mut listeners {
            cb(Value::Null);
        }
        self.inner.borrow_mut().closed_listeners = listeners;
        Ok(())
    }

    fn evaluate(&self, request: &app_browser::webview::ScriptRequest) -> Result<Value, String> {
        let st = self.inner.borrow();
        let url = st.url.clone().unwrap_or_default();
        let title = st.title.clone();
        match request {
            app_browser::webview::ScriptRequest::ReadOutline => Ok(Value::String(
                json!({
                    "headings": [{ "level": 1, "text": title, "selector": "h1" }],
                    "links": [],
                    "buttons": [],
                    "inputs": []
                })
                .to_string(),
            )),
            app_browser::webview::ScriptRequest::ReadElement { selector } => Ok(Value::String(
                json!({
                    "tag": "h1",
                    "role": "heading",
                    "text": title,
                    "box": { "x": 8, "y": 8, "width": 200, "height": 32 },
                    "selector": selector
                })
                .to_string(),
            )),
            app_browser::webview::ScriptRequest::PageText => Ok(Value::String(
                json!({ "url": url, "title": title, "text": title }).to_string(),
            )),
            _ => Err("unsupported in LocalHttpWebview".to_owned()),
        }
    }

    fn screenshot(&self, _kind: &str) -> Result<Value, String> {
        // Valid 1x1 PNG (base64).
        Ok(Value::String(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
                .to_owned(),
        ))
    }

    fn listen(
        &self,
        channel: app_browser::webview::WebviewChannel,
        handler: Box<dyn FnMut(Value) + 'static>,
    ) -> Result<Box<dyn FnOnce()>, String> {
        let mut st = self.inner.borrow_mut();
        match channel {
            app_browser::webview::WebviewChannel::Page => st.page_listeners.push(handler),
            app_browser::webview::WebviewChannel::Closed => st.closed_listeners.push(handler),
        }
        Ok(Box::new(|| {}))
    }

    fn schedule(&self, _ms: f64, _on_time: Box<dyn FnOnce() + 'static>) -> Box<dyn FnOnce()> {
        Box::new(|| {})
    }
}
