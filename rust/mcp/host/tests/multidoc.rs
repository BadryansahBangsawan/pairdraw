use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest, ToolHost};
use serde_json::{Value, json};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

async fn dispatch(host: &EditorSessionHost, command: &str, args: Value) -> Result<Value, String> {
    let request = ToolCallRequest {
        command: command.to_owned(),
        args,
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    host.dispatch(request, tx);
    let reply: ToolCallReply = rx.await.map_err(|_| "host disconnected".to_owned())?;
    if reply.ok {
        Ok(reply.result.unwrap_or(Value::Null))
    } else {
        Err(reply.error.unwrap_or_default())
    }
}

async fn document(host: &EditorSessionHost, args: Value) -> Result<Value, String> {
    dispatch(
        host,
        "tool",
        json!({
            "name": "document",
            "args": args,
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
}

fn documents(list: &Value) -> &Vec<Value> {
    list.get("documents")
        .and_then(Value::as_array)
        .expect("documents array")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn docs_open_new_activate_close_and_history_are_per_document() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    let two = root.path().join("two.fig");
    let new = root.path().join("new.fig");
    let fixture = repo.join("tests/fixtures/gold-preview.fig");
    fs::copy(&fixture, &one).expect("copy one");
    fs::copy(&fixture, &two).expect("copy two");
    let one_str = one.to_string_lossy().into_owned();
    let two_str = two.to_string_lossy().into_owned();
    let new_str = new.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");

    // Opening the first file reuses the untouched blank document.
    let opened = document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    assert_eq!(opened["opened"], Value::Bool(true));
    assert_eq!(opened["target"]["documentId"], "doc-1");
    assert_eq!(opened["target"]["documentName"], "one");
    assert_eq!(opened["target"]["path"], one_str.as_str());
    assert_eq!(opened["diagnostics"], json!([]));

    // A second open gets its own tab, editor and history.
    let opened = document(&host, json!({"action": "open", "path": two_str}))
        .await
        .expect("open two");
    assert_eq!(opened["target"]["documentId"], "doc-2");
    assert_eq!(opened["target"]["documentName"], "two");
    assert_eq!(opened["target"]["path"], two_str.as_str());

    // A new document writes its initial bytes and gets the third identity.
    let created = document(&host, json!({"action": "new", "path": new_str}))
        .await
        .expect("new document");
    assert_eq!(created["created"], Value::Bool(true));
    assert_eq!(created["target"]["documentId"], "doc-3");
    assert_eq!(created["target"]["documentName"], "new");
    assert_eq!(created["target"]["path"], new_str.as_str());
    assert!(fs::metadata(&new).is_ok_and(|meta| meta.len() > 0));

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    let docs = documents(&list);
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0]["id"], "doc-1");
    assert_eq!(docs[1]["id"], "doc-2");
    assert_eq!(docs[2]["id"], "doc-3");
    assert_eq!(docs[2]["active"], Value::Bool(true));

    // An editor step on doc-3 is invisible to doc-1's history.
    dispatch(
        &host,
        "oracle_ui_state",
        json!({"editorStep": "Agent: Doc3 edit"}),
    )
    .await
    .expect("seed doc-3 history");
    document(&host, json!({"action": "activate", "document_id": "doc-1"}))
        .await
        .expect("activate doc-1");
    let undo_doc1 = dispatch(&host, "undo", json!({}))
        .await
        .expect("undo doc-1");
    assert_eq!(undo_doc1["applied"], Value::Bool(false));
    document(&host, json!({"action": "activate", "document_id": "doc-3"}))
        .await
        .expect("activate doc-3");
    let undo_doc3 = dispatch(&host, "undo", json!({}))
        .await
        .expect("undo doc-3");
    assert_eq!(undo_doc3["applied"], Value::Bool(true));
    assert_eq!(undo_doc3["label"], "Agent: Doc3 edit");

    document(
        &host,
        json!({"action": "close", "document_id": "doc-2", "unsaved": "discard"}),
    )
    .await
    .expect("close doc-2");
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after close");
    let docs = documents(&list);
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0]["id"], "doc-1");
    assert_eq!(docs[1]["id"], "doc-3");
    assert_eq!(docs[1]["active"], Value::Bool(true));

    // Closing a dirty document with "discard" drops its history; the last close leaves no
    // document tab, and none of the replies refused multi-document work.
    document(
        &host,
        json!({"action": "close", "document_id": "doc-3", "unsaved": "discard"}),
    )
    .await
    .expect("close doc-3");
    document(
        &host,
        json!({"action": "close", "document_id": "doc-1", "unsaved": "discard"}),
    )
    .await
    .expect("close doc-1");
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after all closes");
    assert!(documents(&list).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edited_untitled_document_is_not_reused_by_open() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");

    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "Draft"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create draft page");
    assert_eq!(created["name"], "Draft");

    let opened = document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    assert_eq!(opened["target"]["documentId"], "doc-2");
    assert_eq!(opened["target"]["documentName"], "one");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    let docs = documents(&list);
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0]["id"], "doc-1");
    assert_eq!(docs[0]["name"], "Untitled");
    assert!(
        docs[0]["pages"]
            .as_array()
            .expect("pages")
            .iter()
            .any(|page| page["name"] == "Draft"),
        "the edited untitled document keeps its page"
    );
    assert_eq!(docs[1]["id"], "doc-2");
    assert_eq!(docs[1]["active"], Value::Bool(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_unknown_document_id_is_rejected_without_touching_active_document() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    document(&host, json!({"action": "new"}))
        .await
        .expect("new doc");

    let before = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list before");
    let before_pages = documents(&before)[1]["pages"].clone();
    let error = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "WrongDocument"},
            "document_id": "missing-doc-1",
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect_err("unknown explicit target must fail");
    assert!(
        error.contains("Document \"missing-doc-1\" not found"),
        "unexpected error: {error}"
    );
    let after = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after");
    assert_eq!(documents(&after)[1]["pages"], before_pages);
    assert_eq!(documents(&after)[1]["active"], Value::Bool(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn target_reports_the_switched_page_and_page_name() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    let opened = document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    assert_eq!(opened["target"]["pageId"], "0:1");
    assert_eq!(opened["target"]["pageName"], "Page 1");

    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "Second"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create second page");
    let second_id = created["id"].as_str().expect("new page id").to_owned();

    let activated = document(
        &host,
        json!({"action": "activate", "document_id": "doc-1", "page_id": second_id}),
    )
    .await
    .expect("activate second page");
    assert_eq!(activated["target"]["pageId"], second_id.as_str());
    assert_eq!(activated["target"]["pageName"], "Second");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    let doc = &documents(&list)[0];
    assert_eq!(doc["current_page_id"], second_id.as_str());
    assert_eq!(doc["current_page_name"], "Second");

    // Undoing the page creation deletes Second; the history reply still reports the page the
    // call resolved before execution.
    let undo = dispatch(&host, "undo", json!({"document_id": "doc-1"}))
        .await
        .expect("undo page creation");
    assert_eq!(undo["applied"], Value::Bool(true));
    assert_eq!(undo["target"]["pageId"], second_id.as_str());
    assert_eq!(undo["target"]["pageName"], "Second");
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after undo page");
    assert!(
        !documents(&list)[0]["pages"]
            .as_array()
            .expect("pages")
            .iter()
            .any(|page| page["id"] == second_id.as_str())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn save_with_non_current_page_id_reports_that_page() {
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let saved_doc = root.path().join("saved-doc.fig");
    let saved_file = root.path().join("saved-file.fig");

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    let created_doc = document(&host, json!({"action": "new"}))
        .await
        .expect("new document");
    assert_eq!(created_doc["target"]["documentId"], "doc-2");
    let page1_id = created_doc["target"]["pageId"]
        .as_str()
        .expect("first page id")
        .to_owned();
    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "Second"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create second page");
    let second_id = created["id"].as_str().expect("page id").to_owned();

    let saved = document(
        &host,
        json!({
            "action": "save",
            "path": saved_doc.to_string_lossy(),
            "document_id": "doc-2",
            "page_id": second_id
        }),
    )
    .await
    .expect("document save on non-current page");
    assert_eq!(saved["saved"], Value::Bool(true));
    assert_eq!(saved["target"]["pageId"], second_id.as_str());
    assert_eq!(saved["target"]["pageName"], "Second");
    assert!(saved_doc.is_file());

    let direct = dispatch(
        &host,
        "save_file",
        json!({
            "path": saved_file.to_string_lossy(),
            "document_id": "doc-2",
            "page_id": second_id,
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("save_file on non-current page");
    assert_eq!(direct["saved"], Value::Bool(true));
    assert_eq!(direct["target"]["pageId"], second_id.as_str());
    assert_eq!(direct["target"]["pageName"], "Second");
    assert!(saved_file.is_file());

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    let doc = documents(&list)
        .iter()
        .find(|doc| doc["id"] == "doc-2")
        .expect("doc-2 listed");
    assert_eq!(doc["current_page_id"], page1_id.as_str());
}

/// Text written since the document opened has no saved glyphs: the save shapes it, so other apps
/// draw it too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn save_keeps_new_text_with_its_glyphs() {
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let path = root.path().join("text.fig");
    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    dispatch(
        &host,
        "tool",
        json!({
            "name": "render",
            "args": {"jsx": "<Text name=\"New\" size={24}>Kept</Text>"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("render text");
    document(
        &host,
        json!({"action": "save", "path": path.to_string_lossy()}),
    )
    .await
    .expect("save");

    let bytes = fs::read(&path).expect("saved file");
    let (session, ..) =
        core_editor::e9::open_session_with_fonts(&bytes, fig_session::Populate::All)
            .expect("open the saved file");
    let glyphs: Vec<usize> = session
        .graph
        .nodes()
        .filter(|node| node.type_.value() == Some(&scene_graph::types::NodeType::Text))
        .map(|node| {
            let glyphs = node.derived_text_glyphs.value();
            glyphs.and_then(Option::as_ref).map_or(0, Vec::len)
        })
        .collect();
    assert_eq!(glyphs, [4]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_undo_targets_doc2_and_its_current_page_through_mcp() {
    use pairdraw_mcp_manifest::policy::ToolPolicy;
    use pairdraw_mcp_manifest::skill::AgentKind;
    use pairdraw_mcp_server::{HostRpcCaller, PairdrawMcpHandler, RpcCaller};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    async fn send(
        writer: &mut tokio::io::WriteHalf<tokio::io::DuplexStream>,
        msg: Value,
    ) -> Result<(), String> {
        let mut line = serde_json::to_string(&msg).expect("json");
        line.push('\n');
        writer
            .write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())
    }

    async fn call_tool(
        writer: &mut tokio::io::WriteHalf<tokio::io::DuplexStream>,
        reader: &mut tokio::io::Lines<BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>>,
        id: u64,
        name: &str,
        args: Value,
    ) -> Result<Value, String> {
        send(
            writer,
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": {"name": name, "arguments": args}
            }),
        )
        .await?;
        let line = reader
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "EOF".to_owned())?;
        let response: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(error) = response.get("error") {
            return Err(error.to_string());
        }
        let result = response.get("result").cloned().unwrap_or(Value::Null);
        let text = result
            .pointer("/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if result.get("isError") == Some(&Value::Bool(true)) {
            return Err(text.to_owned());
        }
        Ok(serde_json::from_str(text).unwrap_or(Value::String(text.to_owned())))
    }

    let runner = CachedEditorRunner::new();
    let host = Arc::new(runner.start_session(None).expect("session"));
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let caller: Arc<dyn RpcCaller> = Arc::new(HostRpcCaller::new(host.clone()));
    let handler = PairdrawMcpHandler::new(
        ToolPolicy::default(),
        Some(root.path().to_string_lossy().into_owned()),
        "oracle".to_owned(),
        AgentKind::Mcp,
        caller,
    );
    let (client_io, server_io) = tokio::io::duplex(1024 * 1024);
    let (server_read, server_write) = tokio::io::split(server_io);
    let (client_read, mut writer) = tokio::io::split(client_io);
    let server_task = tokio::spawn(async move {
        let service = rmcp::service::serve_server(handler, (server_read, server_write)).await;
        if let Ok(running) = service {
            let _ = running.waiting().await;
        }
    });
    let mut reader = BufReader::new(client_read).lines();
    send(
        &mut writer,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "pairdraw-multidoc", "version": "1.0.0"}
            }
        }),
    )
    .await
    .expect("initialize");
    reader
        .next_line()
        .await
        .expect("line")
        .expect("init response");
    send(
        &mut writer,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await
    .expect("initialized");

    let new_doc = call_tool(
        &mut writer,
        &mut reader,
        2,
        "document",
        json!({"action": "new"}),
    )
    .await
    .expect("new document");
    assert_eq!(new_doc["target"]["documentId"], "doc-2");

    let page = call_tool(
        &mut writer,
        &mut reader,
        3,
        "page",
        json!({"action": "create", "name": "Second"}),
    )
    .await
    .expect("create page");
    let second_id = page["id"].as_str().expect("page id").to_owned();
    call_tool(
        &mut writer,
        &mut reader,
        4,
        "page",
        json!({"action": "switch", "page": second_id}),
    )
    .await
    .expect("switch page");

    dispatch(
        &host,
        "oracle_ui_state",
        json!({"editorStep": "Agent: Doc2 edit"}),
    )
    .await
    .expect("seed doc-2 history");

    let undo = call_tool(
        &mut writer,
        &mut reader,
        5,
        "history",
        json!({"action": "undo", "document_id": "doc-2"}),
    )
    .await
    .expect("history undo through MCP");
    assert_eq!(undo["applied"], Value::Bool(true));
    assert_eq!(undo["label"], "Agent: Doc2 edit");
    assert_eq!(undo["target"]["documentId"], "doc-2");
    assert_eq!(undo["target"]["documentName"], "Untitled");
    assert_eq!(undo["target"]["pageId"], second_id.as_str());
    assert_eq!(undo["target"]["pageName"], "Second");

    // A history call explicitly targeting the non-current Page 1 reports Page 1 in its target
    // while leaving the document's current page at Second.
    let page1_id = new_doc["target"]["pageId"]
        .as_str()
        .expect("first page id")
        .to_owned();
    dispatch(
        &host,
        "oracle_ui_state",
        json!({"editorStep": "Agent: Doc2 second edit"}),
    )
    .await
    .expect("seed doc-2 history again");
    let undo_other_page = call_tool(
        &mut writer,
        &mut reader,
        6,
        "history",
        json!({"action": "undo", "document_id": "doc-2", "page_id": page1_id}),
    )
    .await
    .expect("history undo targeting non-current page through MCP");
    assert_eq!(undo_other_page["applied"], Value::Bool(true));
    assert_eq!(undo_other_page["target"]["documentId"], "doc-2");
    assert_eq!(undo_other_page["target"]["pageId"], page1_id.as_str());
    assert_eq!(undo_other_page["target"]["pageName"], "Page 1");
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after targeted history");
    let doc = documents(&list)
        .iter()
        .find(|doc| doc["id"] == "doc-2")
        .expect("doc-2 listed");
    assert_eq!(doc["current_page_id"], second_id.as_str());
    assert_eq!(doc["current_page_name"], "Second");

    drop(writer);
    drop(reader);
    let _ = server_task.await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_page_target_writes_to_that_page_without_switching_current_page() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "Second"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create second page");
    let second_id = created["id"].as_str().expect("page id").to_owned();

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    assert_eq!(documents(&list)[0]["current_page_id"], "0:1");

    let wrote = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {
                "type": "RECTANGLE",
                "name": "OnSecond",
                "x": 10,
                "y": 10,
                "width": 20,
                "height": 20
            },
            "document_id": "doc-1",
            "page_id": second_id,
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create shape on second page");
    assert_eq!(wrote["name"], "OnSecond");
    let node_id = wrote["id"].as_str().expect("node id");

    // The active/current page stayed Page 1, and the node lives on Second.
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after write");
    let doc = &documents(&list)[0];
    assert_eq!(doc["current_page_id"], "0:1");
    assert_eq!(doc["current_page_name"], "Page 1");

    let second_tree = dispatch(
        &host,
        "tool",
        json!({
            "name": "get_page_tree",
            "args": {},
            "document_id": "doc-1",
            "page_id": second_id,
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("second page tree");
    let second_text = serde_json::to_string(&second_tree).expect("tree json");
    assert!(
        second_text.contains("OnSecond") || second_text.contains(node_id),
        "the created node is on the targeted page: {second_text}"
    );

    let first_tree = dispatch(
        &host,
        "tool",
        json!({
            "name": "get_page_tree",
            "args": {},
            "document_id": "doc-1",
            "page_id": "0:1",
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("first page tree");
    let first_text = serde_json::to_string(&first_tree).expect("tree json");
    assert!(
        !first_text.contains("OnSecond") && !first_text.contains(node_id),
        "the node is not on the current Page 1: {first_text}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn explicit_page_target_keeps_a_page_switch_active() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "Second"},
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create second page");
    let second_id = created["id"].as_str().expect("page id").to_owned();

    dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "switch", "page": second_id},
            "document_id": "doc-1",
            "page_id": second_id,
            "agent": {"session": "multidoc", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("targeted page switch");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    let doc = &documents(&list)[0];
    assert_eq!(doc["current_page_id"], second_id.as_str());
    assert_eq!(doc["current_page_name"], "Second");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_last_document_then_untargeted_edit_creates_one_actor_document() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    let one_str = one.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");
    document(&host, json!({"action": "open", "path": one_str}))
        .await
        .expect("open one");
    document(
        &host,
        json!({"action": "close", "document_id": "doc-1", "unsaved": "discard"}),
    )
    .await
    .expect("close last document");
    let empty = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list empty");
    assert!(documents(&empty).is_empty());

    // A read from Home opens nothing; an edit naming a layer fails before opening a document.
    let read_err = dispatch(
        &host,
        "tool",
        json!({
            "name": "get_page_tree",
            "args": {},
            "agent": {"session": "home-read", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect_err("read from Home fails");
    assert!(!read_err.is_empty());
    let after_read = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after read");
    assert!(documents(&after_read).is_empty());
    let named_err = dispatch(
        &host,
        "tool",
        json!({
            "name": "update_node",
            "args": {"id": "node-1", "x": 1},
            "agent": {"session": "home-named", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect_err("named-node edit from Home fails");
    assert!(
        named_err.contains("That layer is not in a document this session has open."),
        "unexpected error: {named_err}"
    );
    let after_named = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after named edit");
    assert!(documents(&after_named).is_empty());

    // Resolution failure after a provisional tab was created must roll that tab back.
    let leaked = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {
                "type": "RECTANGLE",
                "name": "Never",
                "x": 0,
                "y": 0,
                "width": 10,
                "height": 10
            },
            "page_id": "missing-page",
            "agent": {"session": "bad-page-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect_err("invalid explicit page is refused");
    assert!(
        leaked.contains("Page \"missing-page\" not found"),
        "unexpected error: {leaked}"
    );
    let after_leak = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after failed resolution");
    assert!(documents(&after_leak).is_empty());

    let wrote = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {
                "type": "RECTANGLE",
                "name": "Fresh",
                "x": 0,
                "y": 0,
                "width": 10,
                "height": 10
            },
            "agent": {"session": "fresh-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("untargeted edit creates a document with an actor");
    assert_eq!(wrote["name"], "Fresh");

    // A second untargeted write from the same agent session reuses that document (Home is still
    // in front because untargeted edits do not focus the created tab).
    let wrote_again = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {
                "type": "RECTANGLE",
                "name": "Fresh2",
                "x": 30,
                "y": 0,
                "width": 10,
                "height": 10
            },
            "agent": {"session": "fresh-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("second untargeted edit reuses the session document");
    assert_eq!(wrote_again["name"], "Fresh2");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after untargeted edits");
    let docs = documents(&list);
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0]["id"], "doc-2");
    assert_eq!(docs[0]["name"], "Untitled");
    let new_id = docs[0]["id"].as_str().expect("doc id").to_owned();
    let tree = dispatch(
        &host,
        "tool",
        json!({
            "name": "get_page_tree",
            "args": {},
            "document_id": new_id,
            "agent": {"session": "fresh-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("created document tree");
    let tree_text = serde_json::to_string(&tree).expect("tree json");
    assert!(
        tree_text.contains("Fresh"),
        "the first edit landed in the new document: {tree_text}"
    );
    assert!(
        tree_text.contains("Fresh2"),
        "the second edit landed in the same document: {tree_text}"
    );

    // Close from the owning session, then a refused untargeted call from a fresh session that
    // opened a tab for the call leaves no document behind.
    dispatch(
        &host,
        "tool",
        json!({
            "name": "document",
            "args": {"action": "close", "document_id": "doc-2", "unsaved": "discard"},
            "agent": {"session": "fresh-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("close doc-2");
    let refused = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {"bogus": true},
            "agent": {"session": "cleanup-session", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect_err("invalid write call is refused");
    assert!(
        refused.contains("Invalid arguments for create_shape"),
        "unexpected error: {refused}"
    );
    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after refused call");
    assert!(documents(&list).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn untargeted_call_with_session_document_syncs_its_new_page_before_page_validation() {
    let repo = repo_root();
    let root = tempfile::Builder::new()
        .prefix("pairdraw-multidoc-")
        .tempdir()
        .expect("tempdir");
    let one = root.path().join("one.fig");
    let two = root.path().join("two.fig");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &one).expect("copy one");
    fs::copy(repo.join("tests/fixtures/gold-preview.fig"), &two).expect("copy two");
    let one_str = one.to_string_lossy().into_owned();
    let two_str = two.to_string_lossy().into_owned();

    let runner = CachedEditorRunner::new();
    let host = runner.start_session(None).expect("session");

    dispatch(
        &host,
        "tool",
        json!({
            "name": "document",
            "args": {"action": "open", "path": one_str},
            "agent": {"session": "session-one", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("open one for session-one");
    dispatch(
        &host,
        "tool",
        json!({
            "name": "document",
            "args": {"action": "open", "path": two_str},
            "agent": {"session": "session-two", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("open two for session-two");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list");
    assert_eq!(documents(&list)[1]["active"], Value::Bool(true));

    // Add a page to the bound doc-1 while doc-2 stays active; the registry's doc-1 page list is
    // now stale until the next sync.
    let created = dispatch(
        &host,
        "tool",
        json!({
            "name": "page",
            "args": {"action": "create", "name": "BoundPage"},
            "document_id": "doc-1",
            "agent": {"session": "session-one", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("create page on bound doc-1");
    let new_page = created["id"].as_str().expect("page id").to_owned();

    let wrote = dispatch(
        &host,
        "tool",
        json!({
            "name": "create_shape",
            "args": {
                "type": "RECTANGLE",
                "name": "OnBoundPage",
                "x": 0,
                "y": 0,
                "width": 10,
                "height": 10
            },
            "page_id": new_page,
            "agent": {"session": "session-one", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("untargeted write resolves session doc-1 and its new page");
    assert_eq!(wrote["name"], "OnBoundPage");

    let list = dispatch(&host, "list_documents", json!({}))
        .await
        .expect("list after write");
    let docs = documents(&list);
    assert_eq!(docs[1]["active"], Value::Bool(true));
    assert!(
        docs[0]["pages"]
            .as_array()
            .expect("pages")
            .iter()
            .any(|page| page["id"] == new_page.as_str())
    );
    let tree = dispatch(
        &host,
        "tool",
        json!({
            "name": "get_page_tree",
            "args": {},
            "document_id": "doc-1",
            "page_id": new_page,
            "agent": {"session": "session-one", "kind": "mcp", "client": "MCP"}
        }),
    )
    .await
    .expect("bound page tree");
    let tree_text = serde_json::to_string(&tree).expect("tree json");
    assert!(tree_text.contains("OnBoundPage"));
}
