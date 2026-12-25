//! A server that shares only the selection. Expected answers come from `limitToSelection`
//! (`src/app/automation/bridge/selection-scope.ts`), run by itself, and from its own test.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallReply, ToolCallRequest, ToolHost};
use serde_json::{Value, json};

const NOTHING: &str = "Nothing is selected in Pairdraw. Ask the user to select the layers to use.";
const OUTSIDE: &str = "other is outside the selection Pairdraw shares; use get_selection";

const DOCUMENT: &str = r##"{"version":"2.8","children":[
  {"type":"frame","id":"card","name":"Card","layout":"none","width":200,"height":200,"children":[
    {"type":"text","id":"title","name":"Title","content":"Hello"}]},
  {"type":"frame","id":"other","name":"Other","x":300,"layout":"none","width":100,"height":100}]}"##;

async fn call(
    host: &EditorSessionHost,
    name: &str,
    args: Value,
    extra: Value,
) -> Result<Value, String> {
    let mut rpc = json!({"name": name, "args": args});
    for (key, value) in extra.as_object().expect("object") {
        rpc[key] = value.clone();
    }
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args: rpc,
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    host.dispatch(request, tx);
    let reply: ToolCallReply = rx.await.expect("host answers");
    if reply.ok {
        Ok(reply.result.unwrap_or(Value::Null))
    } else {
        Err(reply.error.unwrap_or_default())
    }
}

async fn scoped(host: &EditorSessionHost, name: &str, args: Value) -> Result<Value, String> {
    call(host, name, args, json!({"scope": "selection"})).await
}

fn open(dir: &tempfile::TempDir) -> EditorSessionHost {
    let path = dir.path().join("scope.pen");
    std::fs::write(&path, DOCUMENT).expect("write");
    CachedEditorRunner::new()
        .start_session(Some(path))
        .expect("session")
}

/// Every call of the scope that names a layer, each naming `id`.
fn naming(id: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("get_node", json!({"id": id})),
        ("get_code", json!({"format": "css", "id": id})),
        ("get_code", json!({"format": "css", "ids": ["title", id]})),
        ("get_page_tree", json!({"root_id": id})),
        ("describe", json!({"id": id})),
        ("describe", json!({"ids": ["title", id]})),
        ("export_image", json!({"ids": [id]})),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_reaches_only_the_selected_layers_and_what_they_hold() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = open(&dir);
    call(
        &host,
        "selection",
        json!({"action": "set", "ids": ["card"]}),
        json!({}),
    )
    .await
    .expect("select");

    for (tool, args) in naming("other") {
        assert_eq!(
            scoped(&host, tool, args.clone()).await,
            Err(OUTSIDE.to_owned()),
            "{tool} {args}"
        );
    }
    for (tool, args) in naming("title") {
        let reply = scoped(&host, tool, args.clone()).await;
        assert!(reply.is_ok(), "{tool} {args}: {reply:?}");
    }
    let selection = scoped(&host, "selection", json!({"action": "get"}))
        .await
        .expect("selection");
    assert_eq!(selection["selection"][0]["id"], "card");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_that_names_no_layer_reads_the_selection_or_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = open(&dir);
    call(
        &host,
        "selection",
        json!({"action": "set", "ids": ["title"]}),
        json!({}),
    )
    .await
    .expect("select");

    let described = scoped(&host, "describe", json!({}))
        .await
        .expect("describe")
        .to_string();
    assert!(
        described.contains("title") && !described.contains("other"),
        "{described}"
    );
    scoped(&host, "export_image", json!({}))
        .await
        .expect("export the selection");
    assert_eq!(
        scoped(&host, "get_page_tree", json!({})).await,
        Err("get_page_tree needs root_id: a node from get_selection".to_owned())
    );
    assert_eq!(
        scoped(&host, "get_code", json!({"format": "css"})).await,
        Err("get_css needs id or ids: a node from get_selection".to_owned())
    );
    assert_eq!(
        scoped(
            &host,
            "export_image",
            json!({"ids": ["title"], "path": "t.png"})
        )
        .await,
        Err(
            "Writing files is unavailable while Pairdraw shares only the selection; omit path"
                .to_owned()
        )
    );
    assert_eq!(
        scoped(&host, "delete_node", json!({"id": "title"})).await,
        Err("delete_node is unavailable while Pairdraw shares only the selection".to_owned())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_shared_while_nothing_is_selected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = open(&dir);
    for (tool, args) in naming("title") {
        assert_eq!(
            scoped(&host, tool, args.clone()).await,
            Err(NOTHING.to_owned()),
            "{tool} {args}"
        );
    }
    for (tool, args) in [
        ("selection", json!({"action": "get"})),
        ("describe", json!({})),
        ("get_page_tree", json!({})),
    ] {
        assert_eq!(
            scoped(&host, tool, args).await,
            Err(NOTHING.to_owned()),
            "{tool}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_document_or_page_is_outside_the_shared_selection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = open(&dir);
    call(
        &host,
        "selection",
        json!({"action": "set", "ids": ["card"]}),
        json!({}),
    )
    .await
    .expect("select");
    let page = call(
        &host,
        "page",
        json!({"action": "create", "name": "Second"}),
        json!({}),
    )
    .await
    .expect("page")["id"]
        .clone();
    let page = page.as_str().expect("page id");
    let reply = call(
        &host,
        "get_node",
        json!({"id": "card"}),
        json!({"scope": "selection", "page_id": page}),
    )
    .await;
    let current = call(&host, "page", json!({"action": "list"}), json!({}))
        .await
        .expect("pages");
    assert_eq!(
        reply,
        Err(format!(
            "Page \"{page}\" is outside the selection Pairdraw shares; omit page_id"
        )),
        "{current}"
    );

    let path = dir.path().join("second.pen");
    std::fs::write(&path, DOCUMENT).expect("write");
    let agent = json!({"session": "s", "kind": "mcp", "client": "MCP"});
    call(
        &host,
        "document",
        json!({"action": "open", "path": path}),
        json!({"agent": agent}),
    )
    .await
    .expect("open");
    let reply = call(
        &host,
        "get_node",
        json!({"id": "card"}),
        json!({"scope": "selection", "agent": agent, "document_id": "doc-1"}),
    )
    .await;
    assert_eq!(
        reply,
        Err(
            "Document \"doc-1\" is outside the selection Pairdraw shares; omit document_id"
                .to_owned()
        )
    );
}

/// The server refuses these too; the host does not count on it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_argument_of_another_tool_does_not_open_the_scope() {
    let dir = tempfile::tempdir().expect("tempdir");
    let host = open(&dir);
    call(
        &host,
        "selection",
        json!({"action": "set", "ids": ["title"]}),
        json!({}),
    )
    .await
    .expect("select");
    let mut replies = Vec::new();
    let mut refusals = Vec::new();
    for (tool, args) in [
        (
            "get_code",
            json!({"action": "css", "format": "jsx", "id": "title"}),
        ),
        (
            "get_node",
            json!({"action": "node", "view": "ancestors", "id": "title"}),
        ),
        (
            "selection",
            json!({"view": "get", "action": "set", "ids": ["other"]}),
        ),
    ] {
        replies.push(scoped(&host, tool, args).await);
        refusals.push(Err(format!(
            "{tool} is unavailable while Pairdraw shares only the selection"
        )));
    }
    assert_eq!(replies, refusals);
}
