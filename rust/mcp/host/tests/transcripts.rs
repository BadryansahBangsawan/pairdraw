use std::collections::BTreeMap;
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use pairdraw_mcp_host::CachedEditorRunner;
use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::{
    DISCONNECTED_MESSAGE, HostRpcCaller, PairdrawMcpHandler, RpcCaller, ToolCallReply, ToolHost,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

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

async fn run_case(
    runner: &CachedEditorRunner,
    repo: &Path,
    mcp_root: &str,
    case: &TranscriptCase,
) -> Result<(Vec<Value>, Option<Value>, Option<String>), String> {
    let file_path = case.file.as_ref().map(|rel| repo.join(rel));
    let host = Arc::new(runner.start_session(file_path)?);
    let caller: Arc<dyn RpcCaller> = if case.no_app {
        Arc::new(NoAppCaller)
    } else {
        Arc::new(HostRpcCaller::new(host.clone()))
    };
    let handler = PairdrawMcpHandler::new(
        ToolPolicy::default(),
        Some(mcp_root.to_owned()),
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

fn first_json_diff(expected: &Value, actual: &Value, path: &str) -> Option<String> {
    if expected == actual {
        return None;
    }
    match (expected, actual) {
        (Value::Object(eo), Value::Object(ao)) => {
            for (k, ev) in eo {
                let child_path = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match ao.get(k) {
                    Some(av) => {
                        if let Some(d) = first_json_diff(ev, av, &child_path) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("missing key at {child_path}: expected {ev}")),
                }
            }
            for (k, av) in ao {
                if !eo.contains_key(k) {
                    let child_path = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    return Some(format!("extra key at {child_path}: got {av}"));
                }
            }
            Some(format!("key order differs at {path}"))
        }
        (Value::Array(ea), Value::Array(aa)) => {
            if ea.len() != aa.len() {
                return Some(format!(
                    "array len differs at {path}: expected {}, got {}",
                    ea.len(),
                    aa.len()
                ));
            }
            for (i, (ev, av)) in ea.iter().zip(aa.iter()).enumerate() {
                let child_path = format!("{path}[{i}]");
                if let Some(d) = first_json_diff(ev, av, &child_path) {
                    return Some(d);
                }
            }
            None
        }
        _ => Some(format!("at {path}: expected {expected}, got {actual}")),
    }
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
            *text = text.replace(recorded, actual_root);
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
    let repo = repo_root();
    let runner = CachedEditorRunner::new();
    let transcripts_dir = repo.join("rust/mcp-cases/transcripts");
    let mcp_root_dir = tempfile::tempdir().expect("tempdir");
    let mcp_root = std::fs::canonicalize(mcp_root_dir.path())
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
                    if replies.len() != case.replies.len() {
                        case_ok = false;
                        value_reply_diffs += 1;
                        reply_mismatches.push(format!(
                            "{tool_name}/{}: reply count {} != {}",
                            case.case,
                            replies.len(),
                            case.replies.len()
                        ));
                    } else {
                        for (i, (actual, expected)) in
                            replies.iter().zip(case.replies.iter()).enumerate()
                        {
                            let actual_str = serde_json::to_string(actual).unwrap();
                            let expected_str = serde_json::to_string(expected).unwrap();
                            if actual_str != expected_str {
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
                                let diff = first_json_diff(expected, actual, "reply")
                                    .unwrap_or_else(|| "json string differs".to_owned());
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

                    if let Some(actual_dump) = dump {
                        let actual_str = serde_json::to_string(&actual_dump).unwrap();
                        let expected_str = serde_json::to_string(&case.final_dump).unwrap();
                        if actual_str != expected_str {
                            case_ok = false;
                            let order_only = case.final_dump == actual_dump;
                            if order_only {
                                order_only_dumps += 1;
                            } else {
                                value_dump_diffs += 1;
                            }
                            let diff = first_json_diff(&case.final_dump, &actual_dump, "finalDump")
                                .unwrap_or_else(|| "dump string differs".to_owned());
                            let note = if order_only {
                                "[value-equal; key order only] "
                            } else {
                                ""
                            };
                            dump_mismatches
                                .push(format!("{tool_name}/{} finalDump: {note}{diff}", case.case));
                        }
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

    // The font host measures imported TEXT in Inter (17 tall), which the estimate got at 20 or
    // 40; the 30 such dumps are gone. Two classes remain, each asserted so it cannot grow:
    // - the import transfer records the layout's derived fields before the authored width and
    //   height, where the recording has them first; the values are identical (9 cases);
    // - one 1 px text width from the pinned Skia metrics against the recording's CanvasKit
    //   build, inside the calibration drift ADR-040 bounds (1 case).
    const KNOWN_ORDER_DIFF: &str = " finalDump: at finalDump.nodes[9].source.editedFields[0]: expected \"width\", got \"derivedLayout\"";
    const KNOWN_DRIFT_DIFF: &str = " finalDump: at finalDump.nodes[9].width: expected 47, got 48";
    let (order_diffs, rest): (Vec<String>, Vec<String>) = dump_mismatches
        .into_iter()
        .partition(|mismatch| mismatch.contains(KNOWN_ORDER_DIFF));
    let (drift_diffs, unexpected_dumps): (Vec<String>, Vec<String>) = rest
        .into_iter()
        .partition(|mismatch| mismatch.contains(KNOWN_DRIFT_DIFF));
    println!(
        "Known finalDump differences: {} source-order, {} text-metric drift (reported, not failures)",
        order_diffs.len(),
        drift_diffs.len()
    );
    assert_eq!(
        order_diffs.len(),
        9,
        "known import source-order dump differences"
    );
    assert_eq!(
        drift_diffs.len(),
        1,
        "known text-metric drift dump difference"
    );
    let total_mismatches = reply_mismatches.len() + unexpected_dumps.len();
    assert!(
        total_mismatches == 0,
        "{total_mismatches} transcript mismatch(es) found ({} reply, {} finalDump) plus {} known \
         finalDump differences",
        reply_mismatches.len(),
        unexpected_dumps.len(),
        order_diffs.len() + drift_diffs.len()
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
