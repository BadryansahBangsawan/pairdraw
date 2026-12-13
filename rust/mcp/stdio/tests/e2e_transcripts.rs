// The full MCP path over the real transports: the `pairdraw-mcp` stdio binary forwards each
// recorded tool call to an in-app server (`start_server`) backed by the Rust engine host. Cases
// are independent, so workers replay slices in parallel with one engine runner each.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pairdraw_mcp_host::{CachedEditorRunner, EditorSessionHost};
use pairdraw_mcp_server::{ServerConfig, ToolHost, start_server};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

#[derive(Deserialize)]
struct SeedCall {
    command: String,
    args: Value,
}

#[derive(Deserialize)]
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
    ui: Option<serde_json::Value>,
    /// The recording had no app behind the server (`record.ts` `noApp`): the binary finds no
    /// socket to reach.
    #[serde(default, rename = "noApp")]
    no_app: bool,
    replies: Vec<Value>,
    #[serde(rename = "finalDump")]
    final_dump: Value,
}

const RECORDED_ROOT: &str = "/rust/target/lanes/lane-MCPA-scratch/mcp-root";

fn repo_root() -> PathBuf {
    // A replay from a copy of the tree (the verification tree has another path) reads the
    // transcripts and fixtures through the copy while the recorded paths stay the original one.
    std::env::var_os("PAIRDRAW_REPLAY_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .expect("repo root")
                .to_path_buf()
        })
}

/// The recorder kept the absolute path of its own tree in front of the root constant; the tool
/// answers from the root alone. A replay from a copy of the tree has a different path, so cut the
/// whole recorded path rather than assuming the current repo matches it.
fn replace_recorded_root_in(value: &mut Value, actual_root: &str) {
    match value {
        Value::String(text) => {
            while let Some(end) = text.find(RECORDED_ROOT).map(|at| at + RECORDED_ROOT.len()) {
                let prefix = &text[..end];
                let mut start = prefix.rfind(": ").map_or(0, |at| at + 2);
                while start < end
                    && matches!(text.as_bytes()[start], b'"' | b' ' | b'\n' | b'\t' | b'(')
                {
                    start += 1;
                }
                if start >= end {
                    break;
                }
                let recorded = &text[start..end];
                *text = text.replace(recorded, actual_root);
            }
        }
        Value::Array(items) => {
            for item in items {
                replace_recorded_root_in(item, actual_root);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                replace_recorded_root_in(item, actual_root);
            }
        }
        _ => {}
    }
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

fn load_case(repo: &Path, file: &str, name: &str) -> TranscriptCase {
    let text = fs::read_to_string(repo.join("rust/mcp-cases/transcripts").join(file))
        .expect("transcript file");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<TranscriptCase>(line).expect("case"))
        .find(|case| case.case == name)
        .expect("case")
}

#[derive(Default)]
struct Counts {
    matched: usize,
    mismatched: usize,
    unported: usize,
    failures: Vec<String>,
}

/// One transcript case over the real transports: stdio binary -> HTTP RPC -> in-app server host.
async fn run_case(
    bin: &str,
    case: &TranscriptCase,
    socket: PathBuf,
    discovery: PathBuf,
    mcp_root: PathBuf,
    session: Arc<EditorSessionHost>,
) -> Result<Option<String>, String> {
    let mut cfg = ServerConfig::new(session.clone());
    cfg.socket_path = Some(socket.clone());
    cfg.discovery_path = Some(discovery.clone());
    cfg.with_tcp = false;
    cfg.auth_token = Some(None);
    cfg.mcp_root = Some(mcp_root.to_string_lossy().into_owned());
    cfg.rpc_timeout = Duration::from_secs(30);
    let server = if case.no_app {
        None
    } else {
        Some(
            start_server(cfg)
                .await
                .map_err(|e| format!("server: {e}"))?,
        )
    };

    let mut child = Command::new(bin)
        .env("PAIRDRAW_MCP_SOCKET", socket.to_str().unwrap())
        .env("PAIRDRAW_MCP_DISCOVERY_PATH", discovery.to_str().unwrap())
        .env("PAIRDRAW_MCP_ROOT", mcp_root.to_str().unwrap())
        .env("PAIRDRAW_MCP_DISABLED_TOOLS", "")
        .env("PAIRDRAW_MCP_SCOPE", "document")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("spawn: {e}"))?;
    let mut stdin = child.stdin.take().ok_or_else(|| "no stdin".to_owned())?;
    let stdout = child.stdout.take().ok_or_else(|| "no stdout".to_owned())?;
    let mut reader = BufReader::new(stdout).lines();

    let outcome: Result<Option<String>, String> = async {
        async fn send(stdin: &mut tokio::process::ChildStdin, msg: Value) -> Result<(), String> {
            let mut line = serde_json::to_string(&msg).map_err(|e| e.to_string())?;
            line.push('\n');
            stdin
                .write_all(line.as_bytes())
                .await
                .map_err(|e| e.to_string())
        }

        send(
            &mut stdin,
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": { "name": "pairdraw-e2e", "version": "1.0.0" }
                }
            }),
        )
        .await?;
        let init = reader
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "EOF on initialize".to_owned())?;
        let init: Value = serde_json::from_str(&init).map_err(|e| e.to_string())?;
        if init.get("result").is_none() {
            return Err(format!("initialize failed: {init}"));
        }
        send(
            &mut stdin,
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await?;

        for seed in &case.seed {
            let request = pairdraw_mcp_server::ToolCallRequest {
                command: seed.command.clone(),
                args: seed.args.clone(),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            };
            let (tx, rx) = tokio::sync::oneshot::channel();
            session.dispatch(request, tx);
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
                args: serde_json::Value::Object(ui.as_object().cloned().unwrap_or_default()),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            };
            let (tx, rx) = tokio::sync::oneshot::channel();
            session.dispatch(request, tx);
            let reply = rx.await.map_err(|e| e.to_string())?;
            if !reply.ok {
                return Err(format!(
                    "oracle_ui_state failed: {}",
                    reply.error.unwrap_or_default()
                ));
            }
        }
        let mut unported_tool: Option<String> = None;
        for (idx, call) in case.calls.iter().enumerate() {
            send(
                &mut stdin,
                json!({
                    "jsonrpc": "2.0", "id": (idx + 2) as u64, "method": "tools/call",
                    "params": { "name": call.tool, "arguments": call.args }
                }),
            )
            .await?;
            let line = reader
                .next_line()
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("EOF on call {idx}"))?;
            let response: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
            let reply = response.get("result").cloned().unwrap_or_else(
                || json!({ "jsonrpcError": response.get("error").cloned().unwrap_or(Value::Null) }),
            );
            if reply.get("isError") == Some(&Value::Bool(true))
                && let Some(text) = reply
                    .get("content")
                    .and_then(Value::as_array)
                    .and_then(|items| items.first())
                    .and_then(|item| item.get("text"))
                    .and_then(Value::as_str)
                && let Ok(parsed) = serde_json::from_str::<Value>(text)
                && let Some(err) = parsed.get("error").and_then(Value::as_str)
                && let Some(tool) = err.strip_prefix("Unported: ")
            {
                unported_tool = Some(tool.to_owned());
            }
            if unported_tool.is_some() {
                continue;
            }
            let mut expected = case.replies[idx].clone();
            replace_recorded_root_in(&mut expected, mcp_root.to_str().unwrap());
            if reply != expected {
                let diff = first_json_diff(&expected, &reply, "reply")
                    .unwrap_or_else(|| "json string differs".to_owned());
                return Err(format!("reply[{idx}] for {} differs: {diff}", call.tool));
            }
        }
        Ok(unported_tool)
    }
    .await;
    drop(stdin);
    let _ = child.kill().await;
    if let Some(server) = server {
        server.close().await;
    }
    outcome
}

fn replay_worker(repo: &Path, cases: Vec<(String, String)>, worker: usize) -> Counts {
    let mut counts = Counts::default();
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let mut runner = Arc::new(CachedEditorRunner::new());
    let bin = env!("CARGO_BIN_EXE_pairdraw-mcp");
    let mut done = 0usize;
    for (file, name) in cases {
        let case = load_case(repo, &file, &name);
        eprintln!("e2e worker {worker}: case {}", case.case);
        let dir = tempfile::tempdir().expect("tempdir");
        let mcp_root = dir.path().join("root");
        fs::create_dir_all(&mcp_root).expect("mkdir");
        let socket = dir.path().join("mcp.sock");
        let discovery = dir.path().join("mcp.json");
        // `start_session` blocks until the runner's previous session ends; bound it so a stuck
        // session fails its case instead of the worker.
        let (session_tx, session_rx) = std::sync::mpsc::channel();
        let runner_clone = runner.clone();
        let file_path = case.file.as_ref().map(|rel| repo.join(rel));
        std::thread::spawn(move || {
            let _ = session_tx.send(runner_clone.start_session(file_path));
        });
        let session = match session_rx.recv_timeout(Duration::from_secs(180)) {
            Ok(Ok(session)) => Arc::new(session),
            Ok(Err(err)) => {
                counts.mismatched += 1;
                counts
                    .failures
                    .push(format!("{}: session: {err}", case.case));
                done += 1;
                continue;
            }
            Err(_) => {
                counts.mismatched += 1;
                counts
                    .failures
                    .push(format!("{}: start_session timed out", case.case));
                runner = Arc::new(CachedEditorRunner::new());
                done += 1;
                continue;
            }
        };
        let result = executor.block_on(async {
            tokio::time::timeout(
                Duration::from_secs(60),
                run_case(
                    bin,
                    &case,
                    socket,
                    discovery,
                    mcp_root.clone(),
                    session.clone(),
                ),
            )
            .await
        });
        match result {
            Err(_) => {
                counts.mismatched += 1;
                counts.failures.push(format!("{}: timed out", case.case));
                runner = Arc::new(CachedEditorRunner::new());
            }
            Ok(Err(err)) => {
                counts.mismatched += 1;
                counts.failures.push(format!("{}: {err}", case.case));
            }
            Ok(Ok(Some(_))) => counts.unported += 1,
            Ok(Ok(None)) => {
                // A real-app recording's dump lists the RPC requests it sent, not document
                // state; the replies are the contract there.
                let dump_diff = match &case.file {
                    Some(_) if case.final_dump.get("rpcRequests").is_none() => {
                        executor.block_on(async {
                            let dump =
                                tokio::time::timeout(Duration::from_secs(15), session.dump_state())
                                    .await;
                            match dump {
                                Ok(Ok(dump)) => {
                                    let mut expected = case.final_dump.clone();
                                    replace_recorded_root_in(
                                        &mut expected,
                                        mcp_root.to_str().unwrap(),
                                    );
                                    if dump == expected {
                                        None
                                    } else {
                                        Some(
                                            first_json_diff(&expected, &dump, "finalDump")
                                                .unwrap_or_else(|| {
                                                    "json string differs".to_owned()
                                                }),
                                        )
                                    }
                                }
                                _ => Some("dump unavailable".to_owned()),
                            }
                        })
                    }
                    Some(_) | None => None,
                };
                match dump_diff {
                    None => counts.matched += 1,
                    Some(diff) => {
                        counts.mismatched += 1;
                        counts
                            .failures
                            .push(format!("{}: finalDump differs: {diff}", case.case));
                    }
                }
            }
        }
        done += 1;
        if done.is_multiple_of(25) {
            eprintln!("e2e worker {worker}: {done} cases");
        }
    }
    counts
}

#[test]
fn e2e_stdio_transcripts() {
    let repo = repo_root();
    let only = std::env::var("E2E_CASE").ok();
    let mut case_specs: Vec<(String, String)> = Vec::new();
    for entry in fs::read_dir(repo.join("rust/mcp-cases/transcripts")).expect("transcripts") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).expect("read");
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let value: Value = serde_json::from_str(line).expect("json");
            let name = value["case"].as_str().expect("case name").to_owned();
            case_specs.push((file.clone(), name));
        }
    }
    case_specs.retain(|(_, name)| only.as_deref().is_none_or(|only| only == name));
    eprintln!("e2e: {} cases", case_specs.len());

    let workers = std::env::var("E2E_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(8)
        .max(1);
    let (tx, rx) = std::sync::mpsc::channel::<Counts>();
    std::thread::scope(|scope| {
        for worker in 0..workers {
            let slice: Vec<(String, String)> = case_specs
                .iter()
                .skip(worker)
                .step_by(workers)
                .cloned()
                .collect();
            let repo = repo.clone();
            let tx = tx.clone();
            scope.spawn(move || {
                let counts = replay_worker(&repo, slice, worker);
                let _ = tx.send(counts);
            });
        }
    });
    drop(tx);
    let mut matched = 0;
    let mut mismatched = 0;
    let mut unported = 0;
    let mut failures = Vec::new();
    for counts in rx {
        matched += counts.matched;
        mismatched += counts.mismatched;
        unported += counts.unported;
        failures.extend(counts.failures);
    }
    // The E6 text-metric estimate sizes imported TEXT at 20 (or 40 when it wraps) where the TS
    // lays it out with Inter's OpenType metrics at 17. That is an engine gap the host replay
    // reports too, not a transport difference, so it is counted apart: every other difference
    // fails as a transport mismatch. The numbers move when milestone 3's font host lands.
    const KNOWN_TEXT_METRIC_DIFF: &str =
        ": finalDump differs: at finalDump.nodes[9].height: expected 17, got ";
    let (engine_diffs, transport_failures): (Vec<String>, Vec<String>) =
        failures.into_iter().partition(|failure| {
            failure.contains(KNOWN_TEXT_METRIC_DIFF)
                && (failure.ends_with("got 20") || failure.ends_with("got 40"))
        });
    eprintln!(
        "E2E summary: matched {matched}, mismatched {mismatched}, unported {unported} (of {}), \
         known text-metric dump differences {}",
        matched + mismatched + unported,
        engine_diffs.len()
    );
    for failure in &transport_failures {
        eprintln!("E2E FAIL {failure}");
    }
    assert!(
        transport_failures.is_empty(),
        "transport mismatches: {transport_failures:?}"
    );
    if only.is_none() {
        // The host replay's counts, over the real transports: classification cannot drift.
        assert_eq!(engine_diffs.len(), 30, "known text-metric dump differences");
        assert_eq!(matched, 727, "matched cases");
        assert_eq!(unported, 200, "unported cases");
    }
}
