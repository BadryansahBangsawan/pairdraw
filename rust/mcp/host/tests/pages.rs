//! A call reads the page it names, also one nobody opened yet (`preparePageNodes` in
//! `src/app/automation/bridge/handlers.ts`).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallRequest, ToolHost};
use serde_json::{Value, json};

async fn tool(host: &EditorSessionHost, args: Value) -> Value {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args,
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    host.dispatch(request, tx);
    let reply = rx.await.expect("host answers");
    assert!(reply.ok, "{:?}", reply.error);
    reply.result.unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_that_was_never_shown_answers_with_its_layers() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/slots.fig");
    let tree = json!({"name": "get_page_tree", "args": {}, "page_id": "13:14"});

    let opened_at_start = CachedEditorRunner::new()
        .start_session(Some(file.clone()))
        .expect("session");
    let opened_by_call = CachedEditorRunner::new()
        .start_session(None)
        .expect("session");
    let path = file.to_string_lossy().into_owned();
    tool(
        &opened_by_call,
        json!({"name": "document", "args": {"action": "open", "path": path}}),
    )
    .await;
    for host in [opened_at_start, opened_by_call] {
        let page = tool(&host, tree.clone()).await;
        assert_eq!(page["page"], "Slots fixture");
        assert_eq!(page.to_string().matches("\"id\":").count(), 86);
    }
}
