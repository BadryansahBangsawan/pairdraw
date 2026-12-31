//! What an agent may not do to a document: each is refused with the reason, and nothing changes.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallRequest, ToolHost};
use serde_json::{Value, json};

async fn ask(host: &EditorSessionHost, name: &str, args: Value) -> Result<Value, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args: json!({ "name": name, "args": args }),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    host.dispatch(request, tx);
    let reply = rx.await.expect("host answers");
    let error = |value: &Value| value.get("error")?.as_str().map(str::to_owned);
    match reply.result.as_ref().and_then(error).or(reply.error) {
        Some(error) => Err(error),
        None => Ok(reply.result.unwrap_or_default()),
    }
}

async fn tool(host: &EditorSessionHost, name: &str, args: Value) -> Value {
    let told = format!("{name} {args}");
    ask(host, name, args)
        .await
        .unwrap_or_else(|error| panic!("{told}: {error}"))
}

fn text(reply: &Value, key: &str) -> String {
    reply[key].as_str().expect("a text").to_owned()
}

/// The design system has two pages and one the app keeps for itself.
fn design_system() -> EditorSessionHost {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fixtures/design-system.fig");
    CachedEditorRunner::new()
        .start_session(Some(file))
        .expect("session")
}

async fn page_names(host: &EditorSessionHost) -> Vec<String> {
    let list = tool(host, "page", json!({ "action": "list" })).await;
    let pages = list["pages"].as_array().expect("pages");
    pages.iter().map(|page| text(page, "name")).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_of_the_app_itself_is_not_listed() {
    assert_eq!(
        page_names(&design_system()).await,
        ["Components", "Examples"]
    );
}

/// A component made of a page stands beside the pages, right under the document.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_layer_beside_the_pages_is_listed_with_them() {
    let host = design_system();
    let list = tool(&host, "page", json!({ "action": "list" })).await;
    let page = &list["pages"][1]["id"];
    let make = json!({ "action": "create", "ids": [page] });
    let made = tool(&host, "component", make).await;
    let mut listed = tool(&host, "page", json!({ "action": "list" })).await;
    let pages = listed["pages"].as_array_mut().expect("pages");
    pages.retain(|one| one["id"] == made["converted"][0]["id"]);
    assert_eq!(pages.len(), 1, "{made}");
}
