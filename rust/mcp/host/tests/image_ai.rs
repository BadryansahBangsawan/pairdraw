use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use base64::Engine as _;
use core_editor::{Editor, later};
use desktop_media::credentials::{BackendError, MemoryCredentialBackend};
use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, RecordedHttp, ResponseBody,
    ScriptedOutcome, ScriptedResponse,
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
use pairdraw_mcp_host::{
    CachedEditorRunner, HostCallSession, HttpClientSource, IMAGE_ORDER, ImageAiApp, ImageAiRuntime,
    SharedImageAiRuntime,
};
use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::{
    HostRpcCaller, PairdrawMcpHandler, RpcCaller, ToolCallRequest, ToolHost,
};
use scene_graph::scene::Graph;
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
    #[serde(default, rename = "unorderedRequests")]
    unordered_requests: bool,
    #[serde(default, rename = "vectorPreprocessNull")]
    vector_preprocess_null: bool,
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

struct ScriptedVectorizer {
    fail: bool,
}

impl VectorizePreparer for ScriptedVectorizer {
    fn preprocess_for_vectorize(&mut self, _bytes: &[u8]) -> Option<Vec<u8>> {
        if self.fail {
            return None;
        }
        base64::engine::general_purpose::STANDARD
            .decode(TINY_PNG)
            .ok()
    }
}

#[derive(Default)]
struct ScriptedHttpState {
    queues: HashMap<String, VecDeque<ScriptedOutcome>>,
    captured: Vec<HttpRequest>,
}

struct ScriptedHttpSource {
    state: Arc<Mutex<ScriptedHttpState>>,
}

struct ScriptedHttpClient {
    state: Arc<Mutex<ScriptedHttpState>>,
}

impl HttpClientSource for ScriptedHttpSource {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(ScriptedHttpClient {
            state: Arc::clone(&self.state),
        })
    }
}

impl HttpClient for ScriptedHttpClient {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        let outcome = self.state.lock().ok().and_then(|mut state| {
            state
                .queues
                .get_mut(&request.url)
                .and_then(VecDeque::pop_front)
        });
        let mut single = RecordedHttp::new(outcome);
        let result = single.fetch(request);
        if let Some(recorded) = single.requests().first()
            && let Ok(mut state) = self.state.lock()
        {
            state.captured.push(recorded.clone());
        }
        result
    }
}

struct ReplayImageAi {
    runtime: SharedImageAiRuntime,
}

fn shared(runtime: ImageAiRuntime) -> SharedImageAiRuntime {
    Arc::new(Mutex::new(runtime))
}

impl ImageAiApp for ReplayImageAi {
    fn runtime(&self) -> SharedImageAiRuntime {
        Arc::clone(&self.runtime)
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

fn build_app(case: &ImageAiCase) -> (ReplayImageAi, Arc<Mutex<ScriptedHttpState>>) {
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
    let mut queues: HashMap<String, VecDeque<ScriptedOutcome>> = HashMap::new();
    for (request, outcome) in case.requests.iter().zip(scripted_outcomes(&case.http)) {
        if let Some(url) = request.get("url").and_then(Value::as_str) {
            queues.entry(url.to_owned()).or_default().push_back(outcome);
        }
    }
    let state = Arc::new(Mutex::new(ScriptedHttpState {
        queues,
        captured: Vec::new(),
    }));
    (
        ReplayImageAi {
            runtime: shared(ImageAiRuntime {
                http: Box::new(ScriptedHttpSource {
                    state: Arc::clone(&state),
                }),
                credentials: Box::new(credentials),
                image_ai_preferences: preferences,
                vectorize_preferences: vectorize,
                prepare_engine: Box::new(ScriptedPrepare {
                    width: case.prepare.width.unwrap_or(1),
                    height: case.prepare.height.unwrap_or(1),
                }),
                vectorize_preparer: Box::new(ScriptedVectorizer {
                    fail: case.vector_preprocess_null,
                }),
                stock_photo,
            }),
        },
        state,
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
        .map(|state| state.captured.iter().map(request_json).collect::<Vec<_>>())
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
    let mcp_root = dunce::canonicalize(mcp_root_dir.path())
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
                let mut expected_requests = case.requests.clone();
                let mut actual_requests = requests;
                if case.unordered_requests {
                    expected_requests.sort_by_key(Value::to_string);
                    actual_requests.sort_by_key(Value::to_string);
                }
                if actual_requests != expected_requests {
                    failures.push(format!(
                        "{}/{} requests: expected {}, got {}",
                        case.case,
                        case.case,
                        Value::Array(expected_requests),
                        Value::Array(actual_requests)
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

const PEXELS_SEARCH: &str = r#"{"photos":[{"id":101,"width":1200,"height":800,"url":"https://www.pexels.com/photo/101/","photographer":"Ada Peaks","photographer_url":"https://www.pexels.com/@ada","src":{"original":"https://images.pexels.test/101-original.png","large2x":"https://images.pexels.test/101-large2x.png","large":"https://images.pexels.test/101-large.png","medium":"https://images.pexels.test/101-medium.png","small":"https://images.pexels.test/101-small.png"}}]}"#;

struct MemoryBody(Vec<u8>);

impl ResponseBody for MemoryBody {
    fn read_bounded(&mut self, _max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        Ok(self.0.clone())
    }
}

/// A server that answers nobody before three requests wait at once.
#[derive(Default)]
struct ThreeAtOnce {
    asked: Mutex<usize>,
    changed: Condvar,
}

impl ThreeAtOnce {
    fn wait(&self) -> Result<(), HttpError> {
        let mut asked = self.asked.lock().expect("no other request panicked");
        let wanted = (*asked / 3 + 1) * 3;
        *asked += 1;
        self.changed.notify_all();
        // One after the other never gets past the first, however fast the computer is.
        let waited = self
            .changed
            .wait_timeout_while(asked, Duration::from_secs(30), |asked| *asked < wanted)
            .expect("no other request panicked")
            .1;
        if waited.timed_out() {
            return Err(HttpError::Network("no three requests at once".to_owned()));
        }
        Ok(())
    }
}

struct MeetingHttp(Arc<ThreeAtOnce>);

impl HttpClientSource for MeetingHttp {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(Self(Arc::clone(&self.0)))
    }
}

impl HttpClient for MeetingHttp {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        self.0.wait()?;
        let (content_type, bytes) = if request.url.starts_with("https://api.pexels.com/v1/search") {
            ("application/json", PEXELS_SEARCH.as_bytes().to_vec())
        } else {
            (
                "image/png",
                base64::engine::general_purpose::STANDARD
                    .decode(TINY_PNG)
                    .unwrap_or_default(),
            )
        };
        Ok(RawResponse {
            status: 200,
            status_text: "OK".to_owned(),
            url: request.url.clone(),
            headers: vec![("content-type".to_owned(), content_type.to_owned())],
            body: Box::new(MemoryBody(bytes)),
        })
    }
}

/// Three photos each search, then download: the three searches go out together, and so do the downloads.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stock_photo_runs_three_photo_requests_concurrently() {
    pairdraw_mcp_host::configure_recorded_web_fonts(
        repo_root().join("rust/parity/fonts/responses"),
    )
    .expect("the font recording loads");
    let mut stock_photo = StockPhotoClient::new();
    stock_photo.set_pexels_api_key(Some("pk-test"));
    let server = Arc::new(ThreeAtOnce::default());
    let app = ReplayImageAi {
        runtime: shared(ImageAiRuntime {
            http: Box::new(MeetingHttp(Arc::clone(&server))),
            credentials: Box::new(MemoryCredentialBackend::new()),
            image_ai_preferences: ImageAiPreferences::default(),
            vectorize_preferences: VectorizePreferences::default(),
            prepare_engine: Box::new(ScriptedPrepare {
                width: 1,
                height: 1,
            }),
            vectorize_preparer: Box::new(ScriptedVectorizer { fail: false }),
            stock_photo,
        }),
    };
    let runner = CachedEditorRunner::new();
    let host = Arc::new(
        runner
            .start_session_with_apps(
                Some(repo_root().join("rust/parity/fixtures/circle-text.fig")),
                None,
                Some(Box::new(app)),
            )
            .expect("session"),
    );
    let requests = json!([
        { "id": "0:4", "query": "mountain" },
        { "id": "0:4", "query": "valley" },
        { "id": "0:4", "query": "ocean" }
    ]);
    let (tx, rx) = tokio::sync::oneshot::channel();
    host.dispatch(
        ToolCallRequest {
            command: "tool".to_owned(),
            args: json!({
                "name": "image_ai",
                "args": { "action": "stock_photo", "requests": requests.to_string() }
            }),
            cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        },
        tx,
    );
    let reply = rx.await.expect("reply");
    assert!(reply.ok, "{:?}", reply.error);
    let result = reply.result.expect("result");
    let results = result["results"].as_array().expect("results");
    assert_eq!(results.len(), 3);
    for item in results {
        assert_eq!(item["id"], "0:4");
        assert_eq!(item["photo"]["sourceId"], "101");
        assert_eq!(item["photo"]["provider"], "pexels");
    }
    assert_eq!(*server.asked.lock().expect("the lock"), 6);
}

/// A key store that is locked or missing is a missing key to an agent, for vectorizing as for the other image tools.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_readable_key_store_the_missing_key_is_named() {
    let app = ReplayImageAi {
        runtime: shared(ImageAiRuntime {
            http: Box::new(MeetingHttp(Arc::default())),
            credentials: Box::new(MemoryCredentialBackend::with_failure(
                BackendError::Unavailable,
            )),
            image_ai_preferences: ImageAiPreferences::default(),
            vectorize_preferences: VectorizePreferences::default(),
            prepare_engine: Box::new(ScriptedPrepare {
                width: 1,
                height: 1,
            }),
            vectorize_preparer: Box::new(ScriptedVectorizer { fail: false }),
            stock_photo: StockPhotoClient::new(),
        }),
    };
    let runner = CachedEditorRunner::new();
    let host = Arc::new(
        runner
            .start_session_with_apps(
                Some(repo_root().join("rust/parity/fixtures/circle-text.fig")),
                None,
                Some(Box::new(app)),
            )
            .expect("session"),
    );
    let picture = json!({ "id": "0:3", "image_data": TINY_PNG, "scale_mode": "FILL" });
    let mut said = Vec::new();
    for (name, args) in [
        ("set_image_fill", picture),
        (
            "image_ai",
            json!({ "action": "remove_background", "id": "0:3" }),
        ),
        ("image_ai", json!({ "action": "vectorize", "id": "0:3" })),
    ] {
        let (tx, rx) = tokio::sync::oneshot::channel();
        host.dispatch(
            ToolCallRequest {
                command: "tool".to_owned(),
                args: json!({ "name": name, "args": args }),
                cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            tx,
        );
        let reply = rx.await.expect("reply");
        let result = reply.result.unwrap_or_default();
        said.push(
            reply
                .error
                .or_else(|| Some(result["error"].as_str()?.to_owned())),
        );
    }
    let missing = |service: &str| {
        let end = "Ask the user to add one in Settings → Image services, then try again.";
        Some(format!("No {service} API key is saved. {end}"))
    };
    assert_eq!(said, [None, missing("OpenAI"), missing("Recraft")]);
}

/// A service that takes orders and never delivers.
#[derive(Clone, Default)]
struct Closed(Arc<Mutex<usize>>);

impl HttpClientSource for Closed {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(self.clone())
    }
}

impl HttpClient for Closed {
    fn fetch(&mut self, _: &HttpRequest) -> Result<RawResponse, HttpError> {
        *self.0.lock().expect("the lock") += 1;
        loop {
            std::thread::park();
        }
    }
}

/// A call that waited long enough says so, changes nothing and orders nothing again.
#[test]
fn an_order_nobody_answers_is_not_sent_again() {
    let mut next = 0;
    let ids = std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
        next += 1;
        format!("0:{next}")
    }));
    let graph = Graph::new(ids).expect("graph");
    let editor = Editor::new(&graph).expect("editor");
    let layers = graph.nodes().len();
    let credentials = MemoryCredentialBackend::new();
    let _ = set_image_ai_credential(&credentials, "openai", "sk-test");
    let service = Closed::default();
    let app = ReplayImageAi {
        runtime: shared(ImageAiRuntime {
            http: Box::new(service.clone()),
            credentials: Box::new(credentials),
            image_ai_preferences: ImageAiPreferences::default(),
            vectorize_preferences: VectorizePreferences::default(),
            prepare_engine: Box::new(ScriptedPrepare {
                width: 1,
                height: 1,
            }),
            vectorize_preparer: Box::new(ScriptedVectorizer { fail: false }),
            stock_photo: StockPhotoClient::new(),
        }),
    };
    let mut session = HostCallSession::new();
    session.set_image_ai_app(Some(Box::new(app)));
    let request = ToolCallRequest {
        command: "tool".to_owned(),
        args: json!({ "name": "image_ai", "args": { "action": "generate", "prompt": "a cup" } }),
        cancelled: Arc::default(),
    };

    let held = later::hold(later::Later::default());
    let (editor, graph, _) = session.execute_owned(editor, graph, &request, None);
    let mut call = held.end();
    assert!(call.lacks(), "it waits for the service");
    call.start(|| {});
    assert!(call.is_running(IMAGE_ORDER) && !call.is_ready());
    call.give_up();
    let held = later::hold(call);
    let (_, graph, result) = session.execute_owned(editor, graph, &request, None);
    let mut call = held.end();
    assert!(!call.lacks(), "nothing is ordered again");
    call.start(|| {});
    let error = result.reply.error.unwrap_or_default();
    assert!(error.contains("not sent again"), "{error}");
    assert_eq!(graph.nodes().len(), layers);
    // The one order may still be on its way.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(*service.0.lock().expect("the lock"), 1);
}
