//! Arguments a consolidated tool's schema offers are taken in every mode that shares them.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use base64::Engine;
use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ToolCallRequest, ToolHost};
use serde_json::{Value, json};

async fn tool(host: &EditorSessionHost, name: &str, args: Value) -> Value {
    ask(host, name, args.clone())
        .await
        .unwrap_or_else(|error| panic!("{name} {args}: {error}"))
}

async fn ask(host: &EditorSessionHost, name: &str, args: Value) -> Result<Value, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args: json!({"name": name, "args": args}),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    host.dispatch(request, tx);
    let reply = rx.await.expect("host answers");
    if reply.ok {
        Ok(reply.result.unwrap_or_default())
    } else {
        Err(reply.error.unwrap_or_default())
    }
}

/// Two top-level frames; the first holds a child that holds a grandchild.
async fn layers() -> (EditorSessionHost, Value, Value) {
    let host = CachedEditorRunner::new()
        .start_session(None)
        .expect("session");
    let first = tool(
        &host,
        "render",
        json!({"jsx": "<Frame name=\"Top\" w={100} h={100} rounded={7.5}><Frame name=\"Child\" w={50} h={50}><Rectangle name=\"Grandchild\" w={10} h={10} /></Frame></Frame>"}),
    )
    .await;
    let second = tool(
        &host,
        "render",
        json!({"jsx": "<Frame name=\"Other\" x={200} w={100} h={100} />"}),
    )
    .await;
    (host, first["id"].clone(), second["id"].clone())
}

fn text(reply: &Value, key: &str) -> String {
    reply[key]
        .as_str()
        .unwrap_or_else(|| panic!("{reply}"))
        .to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn jsx_code_takes_depth_ids_and_max_bytes() {
    let (host, top, other) = layers().await;
    let code = |args: Value| {
        let mut args = args;
        args["format"] = json!("jsx");
        tool(&host, "get_code", args)
    };

    let whole = text(&code(json!({"id": top})).await, "jsx");
    assert!(whole.contains("Grandchild"), "{whole}");
    for (depth, held, left_out) in [(0, "Top", "Child"), (1, "Child", "Grandchild")] {
        let jsx = text(&code(json!({"id": top, "depth": depth})).await, "jsx");
        assert!(
            jsx.contains(held) && !jsx.contains(left_out),
            "{depth}: {jsx}"
        );
    }

    let both = code(json!({"ids": [top, other]})).await;
    assert_eq!(both["ids"], json!([top, other]));
    let jsx = text(&both, "jsx");
    assert!(
        jsx.contains("\"Top\"") && jsx.contains("\"Other\""),
        "{jsx}"
    );

    let cut = code(json!({"id": top, "max_bytes": 40})).await;
    assert_eq!(text(&cut, "jsx"), whole[..40]);
    assert_eq!(cut["truncated"], true);
    assert_eq!(cut["totalLength"], whole.len());
    let all = code(json!({"id": top, "max_bytes": 20000})).await;
    assert_eq!(text(&all, "jsx"), whole);
    assert!(all.get("truncated").is_none(), "{all}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn css_code_takes_the_path_the_server_writes_to() {
    let (host, top, _) = layers().await;
    let css = tool(
        &host,
        "get_code",
        json!({"format": "css", "id": top, "path": "out/top.css"}),
    )
    .await;
    assert!(text(&css, "css").starts_with("Top#"), "{css}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lint_takes_suggestions_without_fix_and_limit_with_it() {
    let (host, _, _) = layers().await;
    let report = tool(&host, "lint", json!({})).await;
    assert_eq!(
        tool(&host, "lint", json!({"suggestions": true})).await,
        report
    );
    let fixed = tool(
        &host,
        "lint",
        json!({"fix": true, "suggestions": true, "limit": 1}),
    )
    .await;
    assert!(fixed["applied"].as_u64().is_some_and(|n| n > 0), "{fixed}");
}

/// A PNG that only says how large it is, which is all a refusal may read.
fn png(width: u32, height: u32) -> String {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn image_data_has_the_size_limit_of_a_data_url() {
    let (host, top, _) = layers().await;
    let fill = |args: Value| {
        let mut args = args;
        args["id"] = top.clone();
        ask(&host, "set_image_fill", args)
    };
    for (width, height) in [(100_000, 100_000), (4097, 1), (1, 4097)] {
        let data = png(width, height);
        let url = fill(json!({"url": format!("data:image/png;base64,{data}")})).await;
        let inline = fill(json!({"image_data": data})).await;
        assert_eq!(inline, url, "{width}x{height}");
        assert_eq!(
            inline,
            Err("Image is too large".to_owned()),
            "{width}x{height}"
        );
    }
    let taken = fill(json!({"image_data": png(4096, 4096)}))
        .await
        .expect("taken");
    assert!(taken["imageHash"].is_string(), "{taken}");
}
