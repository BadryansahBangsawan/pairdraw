use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use base64::Engine as _;
use pairdraw_mcp_host::CachedEditorRunner;
use pairdraw_mcp_host::parity_compare::{
    compare_reply_with_written_files, compare_value_adr044, verify_written_files,
};
use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::{
    DISCONNECTED_MESSAGE, HostRpcCaller, PairdrawMcpHandler, RpcCaller, ToolCallReply, ToolHost,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[path = "support/browser_replay.rs"]
mod browser_replay;

#[derive(Deserialize)]
struct SeedCall {
    command: String,
    args: Value,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ToolCallSpec {
    tool: String,
    args: Value,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct TranscriptCase {
    case: String,
    file: Option<String>,
    calls: Vec<ToolCallSpec>,
    /// RPC requests the recording sent before the calls (the real app's undo history).
    #[serde(default)]
    seed: Vec<SeedCall>,
    /// App state the recorder produced with real input; no RPC creates it.
    #[serde(default)]
    ui: Option<Value>,
    /// The recording had no app behind the server (`record.ts` `noApp`).
    #[serde(default, rename = "noApp")]
    no_app: bool,
    /// Whether the recording passed an MCP root (`record.ts` `useMcpRoot`, defaults to `true`).
    #[serde(default = "default_true", rename = "useMcpRoot")]
    use_mcp_root: bool,
    /// Files written under `mcpRoot` during the recording (relative path -> base64 bytes).
    #[serde(default, rename = "writtenFiles")]
    written_files: BTreeMap<String, String>,
    replies: Vec<Value>,
    #[serde(rename = "finalDump")]
    final_dump: Value,
}

/// The stdio bridge with no app to reach: every command fails the way `pairdraw-mcp-stdio`'s
/// caller does when no socket answers.
struct NoAppCaller;

impl RpcCaller for NoAppCaller {
    fn call_rpc(
        &self,
        _command: String,
        _args: Value,
        _cancelled: Arc<AtomicBool>,
    ) -> Pin<Box<dyn Future<Output = Result<ToolCallReply, String>> + Send + '_>> {
        Box::pin(async { Err(DISCONNECTED_MESSAGE.to_owned()) })
    }
}

#[derive(Default)]
struct ToolCounts {
    matched: usize,
    mismatched: usize,
    unported: usize,
}

fn repo_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is .../rust/mcp/host
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

fn is_unported_reply(reply: &Value) -> Option<String> {
    if reply.get("isError") != Some(&Value::Bool(true)) {
        return None;
    }
    let text = reply
        .get("content")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("text"))
        .and_then(Value::as_str)?;
    let parsed = serde_json::from_str::<Value>(text).ok()?;
    let err = parsed.get("error").and_then(Value::as_str)?;
    err.strip_prefix("Unported: ").map(ToOwned::to_owned)
}

fn stage_case_inputs(repo: &Path, root: &Path, case: &TranscriptCase) {
    let fixture = repo.join("tests/fixtures/gold-preview.fig");
    for call in &case.calls {
        let Some(args) = call.args.as_object() else {
            continue;
        };
        let is_open =
            args.get("action").and_then(Value::as_str) == Some("open") || call.tool == "open_file";
        if !is_open {
            continue;
        }
        let Some(path) = args.get("path").and_then(Value::as_str) else {
            continue;
        };
        let relative = Path::new(path);
        if !relative.is_relative() || path.contains("..") {
            continue;
        }
        let destination = root.join(relative);
        if let Some(parent) = destination.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(&fixture, &destination);
    }
}

async fn run_case(
    runner: &CachedEditorRunner,
    repo: &Path,
    mcp_root: &str,
    case: &TranscriptCase,
) -> Result<(Vec<Value>, Option<Value>, Option<String>), String> {
    stage_case_inputs(repo, Path::new(mcp_root), case);
    for rel_path in case.written_files.keys() {
        let _ = fs::remove_file(Path::new(mcp_root).join(rel_path));
    }
    let file_path = case.file.as_ref().map(|rel| repo.join(rel));
    let browser: Option<Box<dyn pairdraw_mcp_host::BrowserApp>> = case
        .calls
        .iter()
        .any(|call| call.tool == "browser")
        .then(|| {
            Box::new(browser_replay::RecordingBrowser::new(
                case.final_dump
                    .get("rpcRequests")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            )) as Box<dyn pairdraw_mcp_host::BrowserApp>
        });
    let host = Arc::new(runner.start_session_with_browser(file_path, browser)?);
    let caller: Arc<dyn RpcCaller> = if case.no_app {
        Arc::new(NoAppCaller)
    } else {
        Arc::new(HostRpcCaller::new(host.clone()))
    };
    let handler = PairdrawMcpHandler::new(
        ToolPolicy::default(),
        case.use_mcp_root.then(|| mcp_root.to_owned()),
        "oracle".to_owned(),
        AgentKind::Mcp,
        caller,
    );

    let (client_io, server_io) = tokio::io::duplex(1024 * 1024);
    let (server_read, server_write) = tokio::io::split(server_io);
    let (client_read, mut client_write) = tokio::io::split(client_io);

    let server_task = tokio::spawn(async move {
        let service = rmcp::service::serve_server(handler, (server_read, server_write)).await;
        if let Ok(running) = service {
            let _ = running.waiting().await;
        }
    });

    let mut reader = BufReader::new(client_read).lines();

    async fn send_msg(
        w: &mut tokio::io::WriteHalf<tokio::io::DuplexStream>,
        msg: Value,
    ) -> Result<(), String> {
        let mut line = serde_json::to_string(&msg).expect("json");
        line.push('\n');
        w.write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())
    }

    // Initialize
    send_msg(
        &mut client_write,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "pairdraw-oracle", "version": "1.0.0" }
            }
        }),
    )
    .await?;
    let _init_resp = reader
        .next_line()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "EOF on initialize".to_owned())?;

    send_msg(
        &mut client_write,
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
    )
    .await?;

    for seed in &case.seed {
        let request = pairdraw_mcp_server::ToolCallRequest {
            command: seed.command.clone(),
            args: seed.args.clone(),
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        host.dispatch(request, tx);
        let reply = rx.await.map_err(|e| e.to_string())?;
        if !reply.ok {
            return Err(format!(
                "seed {} failed: {}",
                seed.command,
                reply.error.unwrap_or_default()
            ));
        }
    }

    if let Some(ui) = &case.ui {
        let request = pairdraw_mcp_server::ToolCallRequest {
            command: "oracle_ui_state".to_owned(),
            args: Value::Object(ui.as_object().cloned().unwrap_or_default()),
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        host.dispatch(request, tx);
        let reply = rx.await.map_err(|e| e.to_string())?;
        if !reply.ok {
            return Err(format!(
                "oracle_ui_state failed: {}",
                reply.error.unwrap_or_default()
            ));
        }
    }

    let mut actual_replies = Vec::with_capacity(case.calls.len());
    let mut unported_tool = None;

    for (idx, call) in case.calls.iter().enumerate() {
        let req_id = (idx + 2) as u64;
        send_msg(
            &mut client_write,
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "method": "tools/call",
                "params": {
                    "name": call.tool,
                    "arguments": call.args
                }
            }),
        )
        .await?;

        let line = reader
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("EOF on call {idx}"))?;
        let resp: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let reply = if let Some(err) = resp.get("error") {
            json!({ "jsonrpcError": err })
        } else {
            resp.get("result").cloned().unwrap_or(Value::Null)
        };
        if let Some(u) = is_unported_reply(&reply) {
            unported_tool = Some(u);
        }
        let mut reply = reply;
        if matches!(call.tool.as_str(), "document" | "history") {
            pairdraw_mcp_host::parity_compare::normalize_recorded_document_target(&mut reply);
        }
        actual_replies.push(reply);
    }

    drop(client_write);
    drop(reader);
    let _ = server_task.await;

    // A real-app recording's dump lists the RPC requests it sent, not document state; the
    // replies are the contract there.
    let recorded_dump_is_requests = case.final_dump.get("rpcRequests").is_some();
    let actual_dump =
        if case.file.is_some() && unported_tool.is_none() && !recorded_dump_is_requests {
            Some(host.dump_state().await?)
        } else {
            None
        };

    Ok((actual_replies, actual_dump, unported_tool))
}

/// The recorder wrote its own absolute MCP root into replies (`record.ts` uses
/// `rust/target/lanes/lane-MCPA-scratch/mcp-root`); replay rewrites that one temporary path to
/// the test's root, the normalizer ADR-020 allows. Every other byte is compared as recorded.
const RECORDED_ROOT_SUFFIX: &str = "/rust/target/lanes/lane-MCPA-scratch/mcp-root";

fn replace_recorded_root(value: &mut Value, actual_root: &str) {
    match value {
        Value::String(text) => {
            let Some(end) = text
                .find(RECORDED_ROOT_SUFFIX)
                .map(|at| at + RECORDED_ROOT_SUFFIX.len())
            else {
                return;
            };
            let prefix = &text[..end];
            let mut start = prefix.rfind(": ").map_or(0, |at| at + 2);
            while start < end && matches!(text.as_bytes()[start], b'"' | b' ' | b'\n' | b'\t') {
                start += 1;
            }
            let recorded = &text[start..end];
            *text = pairdraw_mcp_host::parity_compare::with_root(text, recorded, actual_root);
        }
        Value::Array(items) => {
            for item in items {
                replace_recorded_root(item, actual_root);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                replace_recorded_root(item, actual_root);
            }
        }
        _ => {}
    }
}

/// ADR-040 / ADR-044: every channel of every pixel may differ by at most 2.
fn reply_text_json(reply: &Value) -> Option<Value> {
    let text = reply
        .get("content")?
        .as_array()?
        .first()?
        .get("text")?
        .as_str()?;
    serde_json::from_str(text).ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replay_all_mcp_transcripts() {
    pairdraw_mcp_host::configure_recorded_web_fonts(
        repo_root().join("rust/parity/fonts/responses"),
    )
    .expect("the font recording loads");
    let repo = repo_root();
    let runner = CachedEditorRunner::new();
    let transcripts_dir = repo.join("rust/mcp-cases/transcripts");
    // A visible temp directory: the write scope refuses hidden path components, as the app's
    // save scope does, and document saves now go through desktop-services.
    let mcp_root_dir = tempfile::Builder::new()
        .prefix("pairdraw-mcp-")
        .tempdir()
        .expect("tempdir");
    let mcp_root = dunce::canonicalize(mcp_root_dir.path())
        .expect("canonical root")
        .to_string_lossy()
        .into_owned();

    let mut entries: Vec<PathBuf> = fs::read_dir(&transcripts_dir)
        .expect("read transcripts dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("jsonl"))
        .collect();
    entries.sort();

    let mut table: BTreeMap<String, ToolCounts> = BTreeMap::new();
    let mut reply_mismatches: Vec<String> = Vec::new();
    let mut dump_mismatches: Vec<String> = Vec::new();
    let mut unported_names: BTreeMap<String, usize> = BTreeMap::new();
    let mut order_only_replies = 0usize;
    let mut order_only_dumps = 0usize;
    let mut value_reply_diffs = 0usize;
    let mut value_dump_diffs = 0usize;

    for path in &entries {
        let tool_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("stem")
            .to_owned();
        eprintln!("replaying {tool_name}...");
        let content = fs::read_to_string(path).expect("read jsonl");
        let counts = table.entry(tool_name.clone()).or_default();

        for (line_no, line) in content.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let mut case: TranscriptCase = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("{tool_name}:{} invalid json: {e}", line_no + 1));
            for reply in &mut case.replies {
                replace_recorded_root(reply, &mcp_root);
            }
            replace_recorded_root(&mut case.final_dump, &mcp_root);

            match run_case(&runner, &repo, &mcp_root, &case).await {
                Err(err) => {
                    counts.mismatched += 1;
                    reply_mismatches.push(format!("{tool_name}/{} ERROR: {err}", case.case));
                }
                Ok((_replies, _dump, Some(unported))) => {
                    counts.unported += 1;
                    *unported_names.entry(unported).or_insert(0) += 1;
                }
                Ok((replies, dump, None)) => {
                    let mut case_ok = true;
                    let verified_raster_paths = if case.written_files.is_empty() {
                        BTreeSet::new()
                    } else {
                        match verify_written_files(&mcp_root, &case.written_files) {
                            Ok(paths) => paths,
                            Err(diff) => {
                                case_ok = false;
                                value_reply_diffs += 1;
                                reply_mismatches.push(format!("{tool_name}/{} {diff}", case.case));
                                BTreeSet::new()
                            }
                        }
                    };
                    if replies.len() != case.replies.len() {
                        case_ok = false;
                        value_reply_diffs += 1;
                        reply_mismatches.push(format!(
                            "{tool_name}/{}: reply count {} != {}",
                            case.case,
                            replies.len(),
                            case.replies.len()
                        ));
                    } else if case_ok {
                        for (i, (actual, expected)) in
                            replies.iter().zip(case.replies.iter()).enumerate()
                        {
                            if let Err(diff) = compare_reply_with_written_files(
                                expected,
                                actual,
                                &verified_raster_paths,
                                "reply",
                            ) {
                                case_ok = false;
                                let order_only = matches!(
                                    (reply_text_json(expected), reply_text_json(actual)),
                                    (Some(e), Some(a)) if e == a
                                );
                                if order_only {
                                    order_only_replies += 1;
                                } else {
                                    value_reply_diffs += 1;
                                }
                                let note = if order_only {
                                    "[value-equal; key order only] "
                                } else {
                                    ""
                                };
                                reply_mismatches.push(format!(
                                    "{tool_name}/{} reply[{i}]: {note}{diff}",
                                    case.case
                                ));
                            }
                        }
                    }

                    if let Some(actual_dump) = dump
                        && let Err(diff) =
                            compare_value_adr044(&case.final_dump, &actual_dump, "finalDump")
                    {
                        case_ok = false;
                        let order_only = case.final_dump == actual_dump;
                        if order_only {
                            order_only_dumps += 1;
                        } else {
                            value_dump_diffs += 1;
                        }
                        let note = if order_only {
                            "[value-equal; key order only] "
                        } else {
                            ""
                        };
                        dump_mismatches
                            .push(format!("{tool_name}/{} finalDump: {note}{diff}", case.case));
                    }

                    if case_ok {
                        counts.matched += 1;
                    } else {
                        counts.mismatched += 1;
                    }
                }
            }
        }
    }

    println!("\n=== MCP Transcript Replay Summary ===");
    println!(
        "{:<22} {:>7} {:>9} {:>9}",
        "Tool", "Match", "Mismatch", "Unported"
    );
    let mut total_m = 0;
    let mut total_x = 0;
    let mut total_u = 0;
    for (tool, c) in &table {
        total_m += c.matched;
        total_x += c.mismatched;
        total_u += c.unported;
        println!(
            "{:<22} {:>7} {:>9} {:>9}",
            tool, c.matched, c.mismatched, c.unported
        );
    }
    println!(
        "{:<22} {:>7} {:>9} {:>9}",
        "TOTAL", total_m, total_x, total_u
    );

    println!(
        "\nValue-equal (key order only): replies {order_only_replies}, dumps {order_only_dumps}"
    );
    println!("Value differences: replies {value_reply_diffs}, dumps {value_dump_diffs}");

    if !unported_names.is_empty() {
        println!("\nUnported tool counts:");
        for (name, cnt) in &unported_names {
            println!("  {name}: {cnt}");
        }
    }

    if !reply_mismatches.is_empty() {
        println!("\nReply mismatches ({}):", reply_mismatches.len());
        for m in &reply_mismatches {
            if m.starts_with("combine/") || m.starts_with("component/") {
                continue;
            }
            let short: String = m.chars().take(220).collect();
            println!("  {short}");
        }
    }

    if !dump_mismatches.is_empty() {
        println!("\nfinalDump mismatches (of {}):", dump_mismatches.len());
        for m in &dump_mismatches {
            println!("  {m}");
        }
    }

    let total_mismatches = reply_mismatches.len() + dump_mismatches.len();
    assert!(
        total_mismatches == 0,
        "{total_mismatches} transcript mismatch(es) found ({} reply, {} finalDump)",
        reply_mismatches.len(),
        dump_mismatches.len(),
    );
}

/// The app's history refuses while the person owns the top of the stack: an editor-made step,
/// or vector edit mode. Those states have no RPC, so a recording declares them (`ui`); this test
/// pins the host's refusals to the messages the app returned in the recordings.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_refuses_states_no_rpc_creates() {
    async fn dispatch(
        host: &std::sync::Arc<pairdraw_mcp_host::EditorSessionHost>,
        command: &str,
        args: Value,
    ) -> pairdraw_mcp_server::ToolCallReply {
        let request = pairdraw_mcp_server::ToolCallRequest {
            command: command.to_owned(),
            args,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        pairdraw_mcp_server::ToolHost::dispatch(host.as_ref(), request, tx);
        rx.await.expect("reply")
    }

    let runner = CachedEditorRunner::new();
    let host = std::sync::Arc::new(runner.start_session(None).expect("session"));

    let vector = dispatch(&host, "oracle_ui_state", json!({ "vectorEdit": true })).await;
    assert!(vector.ok, "ui state accepted");
    let refused = dispatch(&host, "undo", json!({})).await;
    assert!(!refused.ok);
    assert_eq!(
        refused.error.as_deref(),
        Some("The document is in vector edit mode; finish editing in the app first")
    );

    // A fresh session with an editor-made step on top: undo must refuse and name the step.
    drop(host);
    let host = std::sync::Arc::new(runner.start_session(None).expect("session"));
    let ui = dispatch(&host, "oracle_ui_state", json!({ "editorStep": "Nudge" })).await;
    assert!(ui.ok, "ui state accepted");
    let refused = dispatch(&host, "undo", json!({})).await;
    assert!(!refused.ok);
    assert_eq!(
        refused.error.as_deref(),
        Some(
            "The last change (\"Nudge\") was made in the editor, not through automation; undo it there"
        )
    );
}

fn png_base64(width: u32, height: u32, rgba: [u8; 4]) -> (String, usize) {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..(width * height) {
        data.extend_from_slice(&rgba);
    }
    let bytes = core_export::encode_rgba_png(&core_export::RgbaImage {
        width,
        height,
        data,
    })
    .expect("encode png");
    let len = bytes.len();
    (base64::engine::general_purpose::STANDARD.encode(bytes), len)
}

fn image_reply(b64: &str, byte_len: usize, width: u32, height: u32, extra: &str) -> Value {
    json!({
        "content": [
            {
                "type": "text",
                "text": format!("Image from \"export_image\": {{\"mimeType\":\"image/png\",\"byteLength\":{byte_len},\"width\":{width},\"height\":{height}{extra}}}")
            },
            {
                "type": "image",
                "data": b64,
                "mimeType": "image/png"
            }
        ]
    })
}

#[test]
fn image_cmp_equal_images_pass() {
    let (b64_a, len_a) = png_base64(4, 4, [100, 150, 200, 255]);
    let (b64_b, len_b) = png_base64(4, 4, [102, 148, 200, 255]); // within 2 per channel
    let expected = image_reply(&b64_a, len_a, 4, 4, "");
    let actual_same = image_reply(&b64_a, len_a, 4, 4, "");
    let actual_within_2 = image_reply(&b64_b, len_b + 7, 4, 4, "");

    assert_eq!(
        compare_value_adr044(&expected, &actual_same, "reply"),
        Ok(())
    );
    assert_eq!(
        compare_value_adr044(&expected, &actual_within_2, "reply"),
        Ok(())
    );

    // Also in a generic dump/object shape with byteLength + sha256.
    let exp_obj = json!({ "base64": b64_a, "byteLength": len_a, "sha256": "aaa", "width": 4 });
    let act_obj = json!({ "base64": b64_b, "byteLength": len_b + 5, "sha256": "bbb", "width": 4 });
    assert_eq!(compare_value_adr044(&exp_obj, &act_obj, "dump"), Ok(()));
}

#[test]
fn image_cmp_pixel_off_by_3_fails() {
    let (b64_a, len_a) = png_base64(4, 4, [100, 150, 200, 255]);
    let (b64_b, len_b) = png_base64(4, 4, [103, 150, 200, 255]); // R differs by 3
    let expected = image_reply(&b64_a, len_a, 4, 4, "");
    let actual = image_reply(&b64_b, len_b, 4, 4, "");

    let err = compare_value_adr044(&expected, &actual, "reply").unwrap_err();
    assert!(err.contains("differs by 3"), "unexpected error: {err}");
}

#[test]
fn image_cmp_different_size_fails() {
    let (b64_a, len_a) = png_base64(4, 4, [100, 150, 200, 255]);
    let (b64_b, len_b) = png_base64(5, 4, [100, 150, 200, 255]);
    let expected = image_reply(&b64_a, len_a, 4, 4, "");
    let actual = image_reply(&b64_b, len_b, 4, 4, "");

    let err = compare_value_adr044(&expected, &actual, "reply").unwrap_err();
    assert!(
        err.contains("image size differs"),
        "unexpected error: {err}"
    );
}

#[test]
fn image_cmp_differing_non_image_field_still_fails() {
    let (b64_a, len_a) = png_base64(4, 4, [100, 150, 200, 255]);
    let expected = image_reply(&b64_a, len_a, 4, 4, ",\"changedPixels\":10");
    let actual = image_reply(&b64_a, len_a + 1, 4, 4, ",\"changedPixels\":11");

    let err = compare_value_adr044(&expected, &actual, "reply").unwrap_err();
    assert!(
        err.contains("changedPixels"),
        "expected non-image field failure, got: {err}"
    );

    // Also in a generic object: passing image, differing sibling field.
    let exp_obj = json!({ "base64": b64_a, "byteLength": len_a, "width": 4 });
    let act_obj = json!({ "base64": b64_a, "byteLength": len_a + 1, "width": 5 });
    let err_obj = compare_value_adr044(&exp_obj, &act_obj, "dump").unwrap_err();
    assert!(
        err_obj.contains("dump.width"),
        "expected sibling field failure, got: {err_obj}"
    );
}

#[test]
fn written_files_adr044_raster_and_exact_non_raster() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_string_lossy().into_owned();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).expect("mkdir");

    // 1. Written raster image within 2 per channel passes, and companion reply skips byteLength.
    let (b64_exp, len_exp) = png_base64(4, 4, [100, 150, 200, 255]);
    let (b64_ok, len_ok) = png_base64(4, 4, [102, 148, 200, 255]);
    let ok_bytes = base64::engine::general_purpose::STANDARD
        .decode(&b64_ok)
        .expect("decode");
    fs::write(out_dir.join("img.png"), &ok_bytes).expect("write");

    let mut written = BTreeMap::new();
    written.insert("out/img.png".to_owned(), b64_exp.clone());
    let verified = verify_written_files(&root, &written).expect("raster within 2 passes");
    let full_img = dir
        .path()
        .join("out")
        .join("img.png")
        .to_string_lossy()
        .into_owned();
    assert!(verified.contains(&full_img));
    let shown = serde_json::to_string(&full_img).expect("json");

    let exp_reply = json!({
        "content": [{
            "type": "text",
            "text": format!("{{\n  \"written\": {shown},\n  \"byteLength\": {len_exp}\n}}")
        }]
    });
    let act_reply = json!({
        "content": [{
            "type": "text",
            "text": format!("{{\n  \"written\": {shown},\n  \"byteLength\": {}\n}}", len_ok + 9)
        }]
    });
    assert_eq!(
        compare_reply_with_written_files(&exp_reply, &act_reply, &verified, "reply"),
        Ok(())
    );

    // 2. Written raster image off by 3 fails.
    let (b64_bad, _) = png_base64(4, 4, [103, 150, 200, 255]);
    let bad_bytes = base64::engine::general_purpose::STANDARD
        .decode(&b64_bad)
        .expect("decode");
    fs::write(out_dir.join("img.png"), &bad_bytes).expect("write");
    let err = verify_written_files(&root, &written).unwrap_err();
    assert!(err.contains("differs by 3"), "unexpected error: {err}");

    // 3. Written non-raster file is compared byte for byte.
    let svg_exp = b"<svg width=\"10\" height=\"10\"/>";
    let svg_bad = b"<svg width=\"11\" height=\"10\"/>";
    fs::write(out_dir.join("a.svg"), svg_exp).expect("write");
    let mut svg_written = BTreeMap::new();
    svg_written.insert(
        "out/a.svg".to_owned(),
        base64::engine::general_purpose::STANDARD.encode(svg_exp),
    );
    let svg_verified = verify_written_files(&root, &svg_written).expect("exact svg passes");
    assert!(svg_verified.is_empty());

    fs::write(out_dir.join("a.svg"), svg_bad).expect("write");
    let err = verify_written_files(&root, &svg_written).unwrap_err();
    assert!(err.contains("bytes differ"), "unexpected error: {err}");
}
