use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use desktop_media::credentials::MemoryCredentialBackend;
use desktop_media::http::{
    HttpClient, HttpError, HttpRequest, RawResponse, RecordedHttp, ScriptedOutcome,
    ScriptedResponse,
};
use desktop_media::image_ai::credentials::set_image_ai_credential;
use desktop_media::image_ai::preferences::ImageAiPreferences;
use desktop_media::image_ai::prepare::ImagePrepareEngine;
use desktop_media::stock_photo::StockPhotoClient;
use desktop_media::vectorize::credentials::set_vectorize_credential;
use desktop_media::vectorize::preferences::VectorizePreferences;
use desktop_media::vectorize::providers::VectorizeProviderId;
use desktop_media::vectorize::request::VectorizePreparer;
use pairdraw_mcp_host::parity_compare::{compare_reply_with_written_files, compare_value_adr044};
use pairdraw_mcp_host::{CachedEditorRunner, ImageAiApp, ImageAiRuntime};
use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::{
    HostRpcCaller, PairdrawMcpHandler, RpcCaller, ToolCallRequest, ToolHost,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const TINY_PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

#[derive(Deserialize)]
struct ToolCallSpec {
    tool: String,
    args: Value,
}

#[derive(Deserialize)]
struct ScriptedHttp {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    status: Option<f64>,
    #[serde(default)]
    headers: std::collections::BTreeMap<String, String>,
    #[serde(default, rename = "bodyB64")]
    body_b64: Option<String>,
}

#[derive(Deserialize, Default)]
struct CaseCredentials {
    #[serde(default)]
    openai: Option<String>,
    #[serde(default, rename = "openai-compatible")]
    openai_compatible: Option<String>,
    #[serde(default, rename = "remove-bg")]
    remove_bg: Option<String>,
    #[serde(default)]
    recraft: Option<String>,
    #[serde(default)]
    fal: Option<String>,
    #[serde(default)]
    quiver: Option<String>,
}

#[derive(Deserialize, Default)]
struct CasePreferences {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default, rename = "baseUrl")]
    base_url: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default, rename = "backgroundService")]
    background_service: Option<String>,
    #[serde(default, rename = "vectorizeProvider")]
    vectorize_provider: Option<String>,
}

#[derive(Deserialize, Default)]
struct CaseStock {
    #[serde(default)]
    pexels: Option<String>,
    #[serde(default)]
    unsplash: Option<String>,
}

#[derive(Deserialize, Default)]
struct CasePrepare {
    #[serde(default)]
    width: Option<i64>,
    #[serde(default)]
    height: Option<i64>,
}

#[derive(Deserialize)]
struct ImageAiCase {
    case: String,
    file: String,
    calls: Vec<ToolCallSpec>,
    #[serde(default)]
    http: Vec<ScriptedHttp>,
    #[serde(default)]
    credentials: CaseCredentials,
    #[serde(default)]
    preferences: CasePreferences,
    #[serde(default)]
    stock: CaseStock,
    #[serde(default)]
    prepare: CasePrepare,
    replies: Vec<Value>,
    #[serde(default)]
    requests: Vec<Value>,
    #[serde(rename = "finalDump")]
    final_dump: Value,
}

struct ScriptedPrepare {
    width: i64,
    height: i64,
}

impl ImagePrepareEngine for ScriptedPrepare {
    fn decode_size(&mut self, _bytes: &[u8]) -> Option<(i64, i64)> {
        Some((self.width, self.height))
    }

    fn resize_png(&mut self, _bytes: &[u8], _width: i64, _height: i64) -> Option<Vec<u8>> {
        base64::engine::general_purpose::STANDARD
            .decode(TINY_PNG)
            .ok()
    }
}

struct ScriptedVectorizer;

impl VectorizePreparer for ScriptedVectorizer {
    fn preprocess_for_vectorize(&mut self, _bytes: &[u8]) -> Option<Vec<u8>> {
        base64::engine::general_purpose::STANDARD
            .decode(TINY_PNG)
            .ok()
    }
}

struct SharingHttp {
    inner: RecordedHttp,
    captured: Arc<std::sync::Mutex<Vec<HttpRequest>>>,
}

impl HttpClient for SharingHttp {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let result = self.inner.fetch(request);
        if let Some(recorded) = self.inner.requests().last()
            && let Ok(mut list) = self.captured.lock()
        {
            list.push(recorded.clone());
        }
        result
    }
}

struct ReplayImageAi {
    runtime: ImageAiRuntime,
}

impl ImageAiApp for ReplayImageAi {
    fn runtime(&mut self) -> &mut ImageAiRuntime {
        &mut self.runtime
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

fn scripted_outcomes(http: &[ScriptedHttp]) -> Vec<ScriptedOutcome> {
    http.iter()
        .map(|entry| match entry.kind.as_deref() {
            Some("network") => ScriptedOutcome::Network("fetch failed".to_owned()),
            Some("timeout") => ScriptedOutcome::Timeout,
            _ => {
                let headers = entry
                    .headers
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let body = entry
                    .body_b64
                    .as_deref()
                    .and_then(|text| base64::engine::general_purpose::STANDARD.decode(text).ok())
                    .unwrap_or_default();
                let mut response = ScriptedResponse::new(200, headers, body);
                if let Some(status) = entry.status {
                    response.status = status;
                }
                ScriptedOutcome::Response(response)
            }
        })
        .collect()
}

fn build_app(case: &ImageAiCase) -> (ReplayImageAi, Arc<std::sync::Mutex<Vec<HttpRequest>>>) {
    let mut preferences = ImageAiPreferences::default();
    if let Some(provider) = &case.preferences.provider {
        preferences.set_provider_id(provider);
    }
    if let Some(base_url) = &case.preferences.base_url {
        preferences.set_base_url(base_url);
    }
    if let Some(model) = &case.preferences.model {
        preferences.set_model(model);
    }
    if let Some(service) = &case.preferences.background_service {
        preferences.set_background_service_id(service);
    }
    let mut vectorize = VectorizePreferences::default();
    if let Some(provider) = &case.preferences.vectorize_provider {
        vectorize.set_provider_id(provider);
    }
    let credentials = MemoryCredentialBackend::new();
    if let Some(key) = &case.credentials.openai {
        let _ = set_image_ai_credential(&credentials, "openai", key);
    }
    if let Some(key) = &case.credentials.openai_compatible {
        let _ = set_image_ai_credential(&credentials, "openai-compatible", key);
    }
    if let Some(key) = &case.credentials.remove_bg {
        let _ = set_image_ai_credential(&credentials, "remove-bg", key);
    }
    for (id, key) in [
        ("recraft", case.credentials.recraft.as_deref()),
        ("fal", case.credentials.fal.as_deref()),
        ("quiver", case.credentials.quiver.as_deref()),
    ] {
        if let (Some(key), Some(provider)) = (key, VectorizeProviderId::parse(id)) {
            let _ = set_vectorize_credential(&credentials, provider, key);
        }
    }
    let mut stock_photo = StockPhotoClient::new();
    stock_photo.set_pexels_api_key(case.stock.pexels.as_deref());
    stock_photo.set_unsplash_access_key(case.stock.unsplash.as_deref());
    let captured = Arc::new(std::sync::Mutex::new(Vec::new()));
    (
        ReplayImageAi {
            runtime: ImageAiRuntime {
                http: Box::new(SharingHttp {
                    inner: RecordedHttp::new(scripted_outcomes(&case.http)),
                    captured: Arc::clone(&captured),
                }),
                credentials: Box::new(credentials),
                image_ai_preferences: preferences,
                vectorize_preferences: vectorize,
                prepare_engine: Box::new(ScriptedPrepare {
                    width: case.prepare.width.unwrap_or(1),
                    height: case.prepare.height.unwrap_or(1),
                }),
                vectorize_preparer: Box::new(ScriptedVectorizer),
                stock_photo,
            },
        },
        captured,
    )
}

fn request_json(request: &HttpRequest) -> Value {
    let mut headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
        .collect();
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    let headers: Vec<Value> = headers
        .into_iter()
        .map(|(name, value)| json!([name, value]))
        .collect();
    let body = match &request.body {
        desktop_media::http::RequestBody::None => Value::Null,
        desktop_media::http::RequestBody::Text(text) => json!({ "text": text }),
        desktop_media::http::RequestBody::Multipart(parts) => {
            let parts: Vec<Value> = parts
                .iter()
                .map(|part| match &part.value {
                    desktop_media::http::MultipartValue::Text(text) => {
                        json!({ "name": part.name, "text": text })
                    }
                    desktop_media::http::MultipartValue::File {
                        filename,
                        content_type,
                        bytes,
                    } => json!({
                        "name": part.name,
                        "filename": filename,
                        "type": content_type,
                        "bytesB64": base64::engine::general_purpose::STANDARD.encode(bytes)
                    }),
                })
                .collect();
            json!({ "multipart": parts })
        }
    };
    json!({
        "method": request.method,
        "url": request.url,
        "headers": headers,
        "body": body
    })
}

async fn run_case(
    runner: &CachedEditorRunner,
    repo: &Path,
    mcp_root: &str,
    case: &ImageAiCase,
) -> Result<(Vec<Value>, Option<Value>, Vec<Value>), String> {
    let (app, captured) = build_app(case);
    let host = Arc::new(
        runner
            .start_session_with_apps(Some(repo.join(&case.file)), None, Some(Box::new(app)))
            .map_err(|e| format!("{}: start session: {e}", case.case))?,
    );
    let caller: Arc<dyn RpcCaller> = Arc::new(HostRpcCaller::new(host.clone()));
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
    let _ = reader
        .next_line()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "EOF on initialize".to_owned())?;
    send_msg(
        &mut client_write,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await?;
    let mut replies = Vec::with_capacity(case.calls.len());
    for (idx, call) in case.calls.iter().enumerate() {
        send_msg(
            &mut client_write,
            json!({
                "jsonrpc": "2.0",
                "id": (idx + 2) as u64,
                "method": "tools/call",
                "params": { "name": call.tool, "arguments": call.args }
            }),
        )
        .await?;
        let line = reader
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("EOF on call {idx}"))?;
        let resp: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        replies.push(if let Some(err) = resp.get("error") {
            json!({ "jsonrpcError": err })
        } else {
            resp.get("result").cloned().unwrap_or(Value::Null)
        });
    }
    drop(client_write);
    drop(reader);
    let _ = server_task.await;
    let dump = host.dump_state().await?;
    let requests = captured
        .lock()
        .map(|requests| requests.iter().map(request_json).collect::<Vec<_>>())
        .unwrap_or_default();
    drop(host);
    Ok((replies, Some(dump), requests))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replays_recorded_image_ai_provider_cases() {
    pairdraw_mcp_host::configure_recorded_web_fonts(
        repo_root().join("rust/parity/fonts/responses"),
    )
    .expect("the font recording loads");
    let repo = repo_root();
    let runner = CachedEditorRunner::new();
    let mcp_root_dir = tempfile::Builder::new()
        .prefix("pairdraw-image-ai-")
        .tempdir()
        .expect("tempdir");
    let mcp_root = fs::canonicalize(mcp_root_dir.path())
        .expect("canonical root")
        .to_string_lossy()
        .into_owned();
    let cases_path = repo.join("rust/mcp/host/tests/image_ai_cases.jsonl");
    let content = fs::read_to_string(&cases_path).expect("read cases");
    let mut failures = Vec::new();
    let mut total = 0usize;
    let empty: BTreeSet<String> = BTreeSet::new();
    for line in content.lines().filter(|line| !line.trim().is_empty()) {
        let case: ImageAiCase = serde_json::from_str(line).expect("valid case json");
        total += 1;
        match run_case(&runner, &repo, &mcp_root, &case).await {
            Err(error) => failures.push(format!("{}: {error}", case.case)),
            Ok((replies, dump, requests)) => {
                if replies.len() != case.replies.len() {
                    failures.push(format!(
                        "{}: reply count {} != {}",
                        case.case,
                        replies.len(),
                        case.replies.len()
                    ));
                } else {
                    for (idx, (expected, actual)) in
                        case.replies.iter().zip(replies.iter()).enumerate()
                    {
                        if let Err(diff) =
                            compare_reply_with_written_files(expected, actual, &empty, "reply")
                        {
                            failures
                                .push(format!("{}/{} reply[{idx}]: {diff}", case.case, case.case));
                        }
                    }
                }
                if let Some(actual) = dump
                    && let Err(diff) = compare_value_adr044(&case.final_dump, &actual, "finalDump")
                {
                    failures.push(format!("{}/{} finalDump: {diff}", case.case, case.case));
                }
                if requests != case.requests {
                    failures.push(format!(
                        "{}/{} requests: expected {}, got {}",
                        case.case,
                        case.case,
                        Value::Array(case.requests.clone()),
                        Value::Array(requests)
                    ));
                }
            }
        }
    }
    println!(
        "image_ai recording replay: {} cases, {} failures",
        total,
        failures.len()
    );
    for failure in &failures {
        println!("  {}", failure.chars().take(400).collect::<String>());
    }
    assert!(
        failures.is_empty(),
        "{} image_ai cases failed",
        failures.len()
    );
}

fn recorded_case(name: &str) -> ImageAiCase {
    let content = fs::read_to_string(repo_root().join("rust/mcp/host/tests/image_ai_cases.jsonl"))
        .expect("cases");
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<ImageAiCase>(line).expect("case"))
        .find(|case| case.case == name)
        .expect("case exists")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn image_ai_success_records_an_undo_step() {
    let case = recorded_case("generate_new_layer");
    let runner = CachedEditorRunner::new();
    let (app, _captured) = build_app(&case);
    let host = Arc::new(
        runner
            .start_session_with_apps(None, None, Some(Box::new(app)))
            .expect("session"),
    );
    let dispatch = |command: &str, args: Value| {
        let (tx, rx) = tokio::sync::oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: command.to_owned(),
                args,
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        rx
    };
    let reply = dispatch(
        "tool",
        json!({
            "name": "image_ai",
            "args": { "action": "generate", "prompt": "a sunset over the sea" }
        }),
    )
    .await
    .expect("reply");
    assert!(reply.ok, "{:?}", reply.error);
    let node_id = reply
        .result
        .as_ref()
        .and_then(|result| result.get("id"))
        .and_then(Value::as_str)
        .expect("created id")
        .to_owned();
    let after = host.dump_state().await.expect("dump");
    assert!(
        after["nodes"]
            .as_array()
            .is_some_and(|nodes| nodes.iter().any(|n| n["id"] == node_id)),
        "generated node is in the document"
    );
    let undo = dispatch("undo", json!({})).await.expect("undo reply");
    assert!(undo.ok, "{:?}", undo.error);
    assert_eq!(
        undo.result.as_ref().and_then(|r| r.get("applied")),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        undo.result.as_ref().and_then(|r| r.get("label")),
        Some(&json!("Agent: generate_image"))
    );
    let restored = host.dump_state().await.expect("restored dump");
    assert!(
        !restored["nodes"]
            .as_array()
            .is_some_and(|nodes| nodes.iter().any(|n| n["id"] == node_id)),
        "undo removes the generated node"
    );
}
