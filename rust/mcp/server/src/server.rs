use std::convert::Infallible;
use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode};
use axum::routing::{any, get, post};
use rmcp::transport::streamable_http_server::session::SessionManager;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::tower::{
    StreamableHttpServerConfig, StreamableHttpService,
};
use serde_json::{Map, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

use pairdraw_mcp_manifest::policy::ToolPolicy;
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_manifest::{MCP_VERSION, tool_descriptors_for_policy};

use crate::auth::{bearer_token, generate_token, is_authorized, mcp_request_token};
use crate::discovery::{
    DiscoveryInfo, cleanup_discovery, cleanup_discovery_at, remove_stale_socket,
    write_discovery_file, write_discovery_file_to,
};
use crate::handler::{HostRpcCaller, PairdrawMcpHandler};
use crate::host::{
    BRIDGE_RPC_TIMEOUT, SerializedToolHost, ToolCallReply, ToolCallRequest, ToolHost,
};
use crate::origins::{admitted_origins, is_allowed_origin, is_loopback_host};
use crate::output::MAX_REQUEST_BODY_BYTES;
use crate::paths::{get_socket_dir, get_socket_path, platform_has_unix_sockets};
use crate::scope::enforce_rpc_scope;

pub const MCP_SESSION_LIMIT: usize = 10;
pub const MCP_SESSION_EVICT_IDLE_SECS: u64 = 120;

pub struct ServerConfig {
    pub socket_path: Option<PathBuf>,
    pub discovery_path: Option<PathBuf>,
    pub with_tcp: bool,
    pub http_port: u16,
    /// `None` = auto-generate 32-hex token; `Some(None)` = disable auth; `Some(Some(tok))` = explicit.
    pub auth_token: Option<Option<String>>,
    pub mcp_root: Option<String>,
    pub policy: ToolPolicy,
    pub cors_origins: Option<Vec<String>>,
    pub rpc_timeout: Duration,
    pub version: String,
    pub host: Arc<dyn ToolHost>,
}

impl ServerConfig {
    pub fn new(host: Arc<dyn ToolHost>) -> Self {
        Self {
            socket_path: None,
            discovery_path: None,
            with_tcp: false,
            http_port: 7600,
            auth_token: None,
            mcp_root: None,
            policy: ToolPolicy::default(),
            cors_origins: None,
            rpc_timeout: BRIDGE_RPC_TIMEOUT,
            version: MCP_VERSION.to_owned(),
            host,
        }
    }
}

#[derive(Clone)]
struct AppState {
    auth_token: Option<String>,
    policy: ToolPolicy,
    mcp_root: Option<String>,
    allowed_origins: Vec<String>,
    rpc_timeout: Duration,
    version: String,
    host: Arc<dyn ToolHost>,
    mcp_service: StreamableHttpService<PairdrawMcpHandler, LocalSessionManager>,
    /// The transport's own session store; `/mcp` counts and looks up sessions here so an
    /// evicted or closed session stops counting the moment the manager drops it.
    session_manager: Arc<LocalSessionManager>,
    shutting_down: Arc<AtomicBool>,
}

pub struct ServerHandle {
    pub socket_path: Option<PathBuf>,
    pub discovery_path: Option<PathBuf>,
    pub http_port: u16,
    pub auth_token: Option<String>,
    /// The transport's session store, exposed so an idle reaper can close a session.
    pub session_manager: Arc<LocalSessionManager>,
    started_at: String,
    cancel: CancellationToken,
    shutting_down: Arc<AtomicBool>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl ServerHandle {
    /// Close one session, as an idle reaper does; it stops counting toward the cap at once.
    pub async fn close_session(&self, id: &str) {
        let id: rmcp::transport::streamable_http_server::session::SessionId = Arc::from(id);
        let _ = self.session_manager.close_session(&id).await;
    }

    pub async fn close(self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.cancel.cancel();
        for task in self.tasks {
            let _ = tokio::time::timeout(Duration::from_secs(2), task).await;
        }
        let sock_str = self
            .socket_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        if let Some(ref disc) = self.discovery_path {
            cleanup_discovery_at(
                disc,
                self.auth_token.as_deref(),
                sock_str.as_deref(),
                self.http_port,
                &self.started_at,
            );
        } else {
            cleanup_discovery(
                self.auth_token.as_deref(),
                sock_str.as_deref(),
                self.http_port,
                &self.started_at,
            );
        }
        if let Some(ref sock) = self.socket_path {
            let _ = fs::remove_file(sock);
        }
    }
}

fn json_response(status: StatusCode, body: Value) -> Response<Body> {
    let bytes = serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec());
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(bytes))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

fn json_error(status: StatusCode, message: &str) -> Response<Body> {
    let mut obj = Map::new();
    obj.insert("error".to_owned(), Value::String(message.to_owned()));
    json_response(status, Value::Object(obj))
}

async fn handle_health(State(state): State<AppState>, headers: HeaderMap) -> Response<Body> {
    let provided = bearer_token(headers.get("authorization").and_then(|v| v.to_str().ok()));
    let authorized = is_authorized(provided, state.auth_token.as_deref());
    let status_str = if state.host.is_connected() {
        "ok"
    } else {
        "no_app"
    };
    let mut obj = Map::new();
    obj.insert("status".to_owned(), Value::String(status_str.to_owned()));
    obj.insert("version".to_owned(), Value::String(state.version.clone()));
    obj.insert(
        "installCommand".to_owned(),
        Value::String(pairdraw_mcp_install::install_command(&state.version)),
    );
    obj.insert(
        "authRequired".to_owned(),
        Value::Bool(state.auth_token.is_some()),
    );
    obj.insert("agentSessionEvents".to_owned(), Value::Bool(true));
    if authorized {
        let descriptors = tool_descriptors_for_policy(&state.policy, state.mcp_root.is_some());
        if let Ok(val) = serde_json::to_value(&descriptors) {
            obj.insert("tools".to_owned(), val);
        }
    }
    json_response(StatusCode::OK, Value::Object(obj))
}

async fn handle_rpc(
    State(state): State<AppState>,
    headers: HeaderMap,
    body_bytes: axum::body::Bytes,
) -> Response<Body> {
    let provided = bearer_token(headers.get("authorization").and_then(|v| v.to_str().ok()));
    if !is_authorized(provided, state.auth_token.as_deref()) {
        return json_error(StatusCode::UNAUTHORIZED, "Unauthorized");
    }

    let Ok(parsed) = serde_json::from_slice::<Value>(&body_bytes) else {
        return json_error(StatusCode::BAD_REQUEST, "Invalid request body");
    };
    let Some(obj) = parsed.as_object() else {
        return json_error(StatusCode::BAD_REQUEST, "Invalid request body");
    };
    let Some(command) = obj.get("command").and_then(Value::as_str) else {
        return json_error(StatusCode::BAD_REQUEST, "Invalid request body");
    };
    let args = obj
        .get("args")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));

    let scoped_args = match enforce_rpc_scope(command, args, state.policy.scope) {
        Ok(a) => a,
        Err(reply) => {
            return json_response(
                StatusCode::OK,
                serde_json::to_value(reply).unwrap_or(Value::Null),
            );
        }
    };

    // The app server validates tools against the manifest it exposes. When it runs without an
    // MCP root, its `document` schema has the filesystem actions stripped, as the TS app server's
    // registration does; a stdio bridge whose own root defaults to cwd still reaches this check.
    if state.mcp_root.is_none()
        && command == "tool"
        && let Some(tool_name) = scoped_args.get("name").and_then(Value::as_str)
        && let Some(tool_args) = scoped_args.get("args").and_then(Value::as_object)
    {
        if tool_name == "document"
            && let Some(schema) = pairdraw_mcp_manifest::list_tools_for_policy(&state.policy, false)
                .into_iter()
                .find(|tool| tool.get("name").and_then(Value::as_str) == Some("document"))
                .and_then(|tool| tool.get("inputSchema").cloned())
            && let Err(message) = crate::args::validate_tool_args("document", &schema, tool_args)
        {
            return json_response(
                StatusCode::OK,
                serde_json::to_value(ToolCallReply::err(message)).unwrap_or(Value::Null),
            );
        }
        if crate::output::writes_file_output(tool_name)
            && tool_args
                .get("path")
                .and_then(Value::as_str)
                .is_some_and(|path| !path.is_empty())
        {
            return json_response(
                StatusCode::OK,
                serde_json::to_value(ToolCallReply::err(crate::output::NO_ROOT_FILE_OUTPUT_ERROR))
                    .unwrap_or(Value::Null),
            );
        }
    }

    if !state.host.is_connected() {
        return json_response(
            StatusCode::BAD_GATEWAY,
            serde_json::to_value(ToolCallReply::err(crate::host::DISCONNECTED_MESSAGE))
                .unwrap_or(Value::Null),
        );
    }

    let (tx, rx) = oneshot::channel();
    state.host.dispatch(
        ToolCallRequest {
            command: command.to_owned(),
            args: scoped_args,
            cancelled: Arc::new(AtomicBool::new(false)),
        },
        tx,
    );

    match tokio::time::timeout(state.rpc_timeout, rx).await {
        Ok(Ok(reply)) => json_response(
            StatusCode::OK,
            serde_json::to_value(reply).unwrap_or(Value::Null),
        ),
        Ok(Err(_)) => json_response(
            StatusCode::BAD_GATEWAY,
            serde_json::to_value(ToolCallReply::err(crate::host::DISCONNECTED_MESSAGE))
                .unwrap_or(Value::Null),
        ),
        Err(_) => json_response(
            StatusCode::BAD_GATEWAY,
            serde_json::to_value(ToolCallReply::err(format!(
                "RPC timeout ({}s)",
                state.rpc_timeout.as_secs()
            )))
            .unwrap_or(Value::Null),
        ),
    }
}

async fn handle_mcp(State(state): State<AppState>, req: Request<Body>) -> Response<Body> {
    let headers = req.headers();
    let host_hdr = headers.get("host").and_then(|v| v.to_str().ok());
    if !is_loopback_host(host_hdr) {
        return json_error(StatusCode::FORBIDDEN, "Host not allowed");
    }
    let origin_hdr = headers.get("origin").and_then(|v| v.to_str().ok());
    if !is_allowed_origin(origin_hdr, &state.allowed_origins) {
        return json_error(StatusCode::FORBIDDEN, "Origin not allowed");
    }

    let auth_hdr = headers.get("authorization").and_then(|v| v.to_str().ok());
    let x_mcp_hdr = headers.get("x-mcp-token").and_then(|v| v.to_str().ok());
    let provided = mcp_request_token(auth_hdr, x_mcp_hdr);
    if !is_authorized(provided, state.auth_token.as_deref()) {
        return json_error(StatusCode::UNAUTHORIZED, "Unauthorized");
    }

    let method = req.method().clone();
    if !matches!(method, Method::GET | Method::POST | Method::DELETE) {
        let mut resp = json_error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed");
        resp.headers_mut()
            .insert("allow", HeaderValue::from_static("GET, POST, DELETE"));
        return resp;
    }

    if state.shutting_down.load(Ordering::SeqCst) {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "MCP server is shutting down",
        );
    }

    let session_id = headers
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);

    if let Some(sid) = &session_id {
        let exists = state
            .session_manager
            .sessions
            .read()
            .await
            .contains_key(sid.as_str());
        if !exists {
            return json_error(StatusCode::NOT_FOUND, "MCP session not found");
        }
    } else if method != Method::POST {
        return json_error(StatusCode::BAD_REQUEST, "Missing MCP session id");
    } else {
        let count = state.session_manager.sessions.read().await.len();
        if count >= MCP_SESSION_LIMIT {
            let mut body = Map::new();
            body.insert(
                "error".to_owned(),
                Value::String(format!(
                    "The server holds {MCP_SESSION_LIMIT} MCP sessions at once; close one with DELETE, or wait for one left idle for {MCP_SESSION_EVICT_IDLE_SECS} seconds to be released."
                )),
            );
            body.insert("limit".to_owned(), Value::from(MCP_SESSION_LIMIT as u64));
            body.insert("retryAfterSeconds".to_owned(), Value::from(5u64));
            let mut resp = json_response(StatusCode::SERVICE_UNAVAILABLE, Value::Object(body));
            resp.headers_mut()
                .insert("retry-after", HeaderValue::from_static("5"));
            return resp;
        }
    }

    let svc = state.mcp_service.clone();
    let resp = match svc.oneshot(req).await {
        Ok(r) => r.map(Body::new),
        Err(err) => {
            let _: Infallible = err;
            unreachable!()
        }
    };

    // The manager itself keeps the session list: a closed or evicted session stops counting
    // as soon as it leaves the manager, so no second set can leak a slot.
    resp
}

pub struct RouterParams {
    pub auth_token: Option<String>,
    pub policy: ToolPolicy,
    pub mcp_root: Option<String>,
    pub allowed_origins: Vec<String>,
    pub rpc_timeout: Duration,
    pub version: String,
    pub host: Arc<dyn ToolHost>,
    pub cancel: CancellationToken,
    pub session_manager: Arc<LocalSessionManager>,
}

pub fn build_router(params: RouterParams) -> (Router, Arc<AtomicBool>) {
    let RouterParams {
        auth_token,
        policy,
        mcp_root,
        allowed_origins,
        rpc_timeout,
        version,
        host,
        cancel,
        session_manager,
    } = params;
    let shutting_down = Arc::new(AtomicBool::new(false));
    let mut cfg = StreamableHttpServerConfig::default();
    cfg.json_response = true;
    cfg.legacy_session_mode = true;
    cfg.cancellation_token = cancel;
    cfg.max_request_body_bytes = MAX_REQUEST_BODY_BYTES;
    // `handle_mcp` applies the TS `isLoopbackHost` rule (localhost, 127.0.0.1, [::1], and any
    // `*.localhost`) before the transport sees the request; rmcp's exact-name list cannot match
    // `pairdraw.localhost`, so leaving it on would reject hosts the TS server admits.
    cfg.allowed_hosts.clear();

    let caller = Arc::new(HostRpcCaller::new(Arc::clone(&host)));
    let svc_policy = policy.clone();
    let svc_root = mcp_root.clone();
    let mcp_service = StreamableHttpService::new(
        move || {
            Ok(PairdrawMcpHandler::new(
                svc_policy.clone(),
                svc_root.clone(),
                uuid::Uuid::new_v4().to_string(),
                AgentKind::Mcp,
                Arc::clone(&caller) as Arc<dyn crate::handler::RpcCaller>,
            ))
        },
        Arc::clone(&session_manager),
        cfg,
    );

    let state = AppState {
        auth_token,
        policy,
        mcp_root,
        allowed_origins,
        rpc_timeout,
        version,
        host,
        mcp_service,
        session_manager,
        shutting_down: Arc::clone(&shutting_down),
    };

    let router = Router::new()
        .route("/health", get(handle_health))
        .route("/rpc", post(handle_rpc))
        .route("/mcp", any(handle_mcp))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .with_state(state);

    (router, shutting_down)
}

async fn bind_unix_socket(
    socket_path_override: Option<&PathBuf>,
) -> Result<(Option<tokio::net::UnixListener>, Option<PathBuf>), String> {
    if !platform_has_unix_sockets() {
        return Ok((None, None));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let resolved = match socket_path_override {
            Some(p) => {
                if let Some(parent) = p.parent() {
                    crate::paths::create_private_dir(parent, false)
                        .map_err(|e| format!("Failed to create socket parent dir: {e}"))?;
                }
                p.clone()
            }
            None => {
                let _ = get_socket_dir().map_err(|e| format!("Failed to get socket dir: {e}"))?;
                get_socket_path().map_err(|e| format!("Failed to get socket path: {e}"))?
            }
        };

        remove_stale_socket(Some(&resolved))
            .await
            .map_err(|e| format!("Failed to check stale socket: {e}"))?;

        if fs::symlink_metadata(&resolved).is_ok() {
            return Err(format!(
                "listen EADDRINUSE: address already in use {}",
                resolved.display()
            ));
        }

        let listener = tokio::net::UnixListener::bind(&resolved)
            .map_err(|e| format!("Failed to bind Unix socket {}: {e}", resolved.display()))?;
        if let Err(e) = fs::set_permissions(&resolved, fs::Permissions::from_mode(0o600)) {
            drop(listener);
            let _ = fs::remove_file(&resolved);
            return Err(format!(
                "Socket chmod failed — refusing to serve with insecure permissions: {e}"
            ));
        }
        Ok((Some(listener), Some(resolved)))
    }

    #[cfg(not(unix))]
    {
        let _ = socket_path_override;
        Ok((None, None))
    }
}

pub async fn start_server(config: ServerConfig) -> Result<ServerHandle, String> {
    let auth_token = match config.auth_token {
        None => Some(generate_token()?),
        Some(None) => None,
        Some(Some(tok)) => Some(tok),
    };

    let serialized_host: Arc<dyn ToolHost> = Arc::new(SerializedToolHost::new(config.host));
    let cancel = CancellationToken::new();
    let allowed_origins = admitted_origins(config.cors_origins.as_deref(), auth_token.is_some());
    let session_manager = Arc::new(LocalSessionManager::default());

    let (router, shutting_down) = build_router(RouterParams {
        auth_token: auth_token.clone(),
        policy: config.policy.clone(),
        mcp_root: config.mcp_root.clone(),
        allowed_origins,
        rpc_timeout: config.rpc_timeout,
        version: config.version.clone(),
        host: Arc::new(crate::ask::QuestionHost::new(serialized_host)),
        cancel: cancel.clone(),
        session_manager: Arc::clone(&session_manager),
    });

    let (unix_listener, resolved_socket_path) =
        bind_unix_socket(config.socket_path.as_ref()).await?;

    let mut actual_http_port: u16 = 0;
    let tcp_listener = if config.with_tcp || !platform_has_unix_sockets() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), config.http_port);
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| format!("Failed to bind TCP {addr}: {e}"))?;
        actual_http_port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read TCP local addr: {e}"))?
            .port();
        Some(listener)
    } else {
        None
    };

    let mut tasks = Vec::new();

    #[cfg(unix)]
    if let Some(listener) = unix_listener {
        let app = router.clone();
        let token = cancel.clone();
        tasks.push(tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move { token.cancelled().await })
                .await;
        }));
    }

    if let Some(listener) = tcp_listener {
        let app = router;
        let token = cancel.clone();
        tasks.push(tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move { token.cancelled().await })
                .await;
        }));
    }

    let started_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let sock_str = resolved_socket_path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned());
    let info = DiscoveryInfo {
        pid: std::process::id(),
        socket_path: sock_str,
        http_port: actual_http_port,
        auth_required: auth_token.is_some(),
        auth_token: auth_token.clone(),
        version: config.version,
        started_at: started_at.clone(),
        disabled_tools: config.policy.disabled_tools,
        scope: config.policy.scope,
    };

    let write_res = match config.discovery_path.as_deref() {
        Some(p) => write_discovery_file_to(p, &info),
        None => write_discovery_file(&info),
    };
    if let Err(e) = write_res {
        let handle = ServerHandle {
            socket_path: resolved_socket_path,
            discovery_path: config.discovery_path,
            http_port: actual_http_port,
            auth_token,
            session_manager: Arc::clone(&session_manager),
            started_at,
            cancel,
            shutting_down,
            tasks,
        };
        handle.close().await;
        return Err(io::Error::other(format!("Failed to write discovery file: {e}")).to_string());
    }

    Ok(ServerHandle {
        socket_path: resolved_socket_path,
        discovery_path: config.discovery_path,
        http_port: actual_http_port,
        auth_token,
        session_manager,
        started_at,
        cancel,
        shutting_down,
        tasks,
    })
}
