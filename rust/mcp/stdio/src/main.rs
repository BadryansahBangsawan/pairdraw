mod ts_order;

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use rmcp::ServiceExt;
use serde_json::{Map, Value};
use tokio::net::TcpStream;
use tokio::sync::RwLock;

use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_manifest::policy::{
    ToolPolicy, narrowest_scope, parse_disabled_tools, parse_tool_scope,
};
use pairdraw_mcp_manifest::skill::AgentKind;
use pairdraw_mcp_server::discovery::read_discovery_file;
use pairdraw_mcp_server::paths::{get_socket_path, platform_has_unix_sockets, resolve_mcp_root};
use pairdraw_mcp_server::{
    BRIDGE_RPC_TIMEOUT, DISCONNECTED_MESSAGE, PairdrawMcpHandler, RpcCaller, ToolCallReply,
};

#[derive(Clone, Debug)]
enum AuthConfig {
    Auto,
    Disabled,
    Explicit(String),
}

#[derive(Clone, Debug)]
enum TransportTarget {
    #[cfg(unix)]
    Unix(String),
    Tcp(u16),
}

struct BridgeState {
    auth_config: AuthConfig,
    cached_token: Option<String>,
    transport: Option<TransportTarget>,
}

struct HttpRpcCaller {
    state: Arc<RwLock<BridgeState>>,
    timeout: Duration,
    auth_failed: Mutex<bool>,
}

impl HttpRpcCaller {
    fn new(auth_config: AuthConfig, timeout: Duration) -> Self {
        let cached_token = match &auth_config {
            AuthConfig::Explicit(t) => Some(t.clone()),
            AuthConfig::Disabled | AuthConfig::Auto => None,
        };
        Self {
            state: Arc::new(RwLock::new(BridgeState {
                auth_config,
                cached_token,
                transport: None,
            })),
            timeout,
            auth_failed: Mutex::new(false),
        }
    }

    async fn resolve_target_and_token(&self) -> Result<(TransportTarget, Option<String>), String> {
        let mut guard = self.state.write().await;
        let discovery = read_discovery_file();
        if let AuthConfig::Auto = guard.auth_config
            && guard.cached_token.is_none()
            && let Some(ref d) = discovery
        {
            guard.cached_token = d.auth_token.clone();
        }
        if let Some(ref target) = guard.transport {
            return Ok((target.clone(), guard.cached_token.clone()));
        }

        let target = if !platform_has_unix_sockets() {
            if let Some(port) = discovery.as_ref().map(|d| d.http_port).filter(|&p| p > 0) {
                TransportTarget::Tcp(port)
            } else {
                return Err(DISCONNECTED_MESSAGE.to_owned());
            }
        } else {
            #[cfg(unix)]
            {
                if let Some(ref d) = discovery {
                    if let Some(ref sock) = d.socket_path {
                        if std::path::Path::new(sock).exists() {
                            TransportTarget::Unix(sock.clone())
                        } else if d.http_port > 0 {
                            TransportTarget::Tcp(d.http_port)
                        } else {
                            TransportTarget::Unix(sock.clone())
                        }
                    } else if d.http_port > 0 {
                        TransportTarget::Tcp(d.http_port)
                    } else {
                        let sock =
                            get_socket_path().map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                        TransportTarget::Unix(sock.to_string_lossy().into_owned())
                    }
                } else {
                    let sock = get_socket_path().map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                    if !sock.exists() {
                        return Err(DISCONNECTED_MESSAGE.to_owned());
                    }
                    TransportTarget::Unix(sock.to_string_lossy().into_owned())
                }
            }
            #[cfg(not(unix))]
            {
                return Err(DISCONNECTED_MESSAGE.to_owned());
            }
        };

        guard.transport = Some(target.clone());
        Ok((target, guard.cached_token.clone()))
    }

    async fn post_rpc_once(
        target: &TransportTarget,
        token: Option<&str>,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), String> {
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri("http://localhost/rpc")
            .header("host", "localhost")
            .header("content-type", "application/json");
        if let Some(tok) = token {
            builder = builder.header("authorization", format!("Bearer {tok}"));
        }
        let req = builder
            .body(Full::new(Bytes::copy_from_slice(body)))
            .map_err(|e| e.to_string())?;

        let resp = match target {
            #[cfg(unix)]
            TransportTarget::Unix(path) => {
                let stream = tokio::net::UnixStream::connect(path)
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                let io = TokioIo::new(stream);
                let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                tokio::spawn(async move {
                    let _ = conn.await;
                });
                sender
                    .send_request(req)
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?
            }
            TransportTarget::Tcp(port) => {
                let stream = TcpStream::connect(("127.0.0.1", *port))
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                let io = TokioIo::new(stream);
                let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?;
                tokio::spawn(async move {
                    let _ = conn.await;
                });
                sender
                    .send_request(req)
                    .await
                    .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?
            }
        };

        let status = resp.status().as_u16();
        let bytes = resp
            .into_body()
            .collect()
            .await
            .map_err(|_| DISCONNECTED_MESSAGE.to_owned())?
            .to_bytes()
            .to_vec();
        Ok((status, bytes))
    }

    async fn send_rpc(&self, command: String, args: Value) -> Result<ToolCallReply, String> {
        if self.auth_failed.lock().map(|g| *g).unwrap_or(false) {
            return Err("Unauthorized: check PAIRDRAW_MCP_AUTH_TOKEN".to_owned());
        }

        let mut payload = Map::new();
        payload.insert("command".to_owned(), Value::String(command));
        payload.insert("args".to_owned(), args);
        let body = serde_json::to_vec(&Value::Object(payload)).map_err(|e| e.to_string())?;

        let fut = async {
            let (mut target, mut token) = self.resolve_target_and_token().await?;
            let (mut status, mut resp_bytes) =
                Self::post_rpc_once(&target, token.as_deref(), &body).await?;

            if status == 401 {
                let is_auto = {
                    let guard = self.state.read().await;
                    matches!(guard.auth_config, AuthConfig::Auto)
                };
                if is_auto {
                    let fresh = read_discovery_file().and_then(|d| d.auth_token);
                    if let Some(new_tok) = fresh {
                        {
                            let mut guard = self.state.write().await;
                            guard.cached_token = Some(new_tok.clone());
                        }
                        token = Some(new_tok);
                        let retry = Self::post_rpc_once(&target, token.as_deref(), &body).await?;
                        status = retry.0;
                        resp_bytes = retry.1;
                    }
                }
            }

            if status == 401 {
                if let Ok(mut f) = self.auth_failed.lock() {
                    *f = true;
                }
                let mut guard = self.state.write().await;
                guard.transport = None;
                if matches!(guard.auth_config, AuthConfig::Auto) {
                    guard.cached_token = None;
                }
                return Err("Unauthorized: check PAIRDRAW_MCP_AUTH_TOKEN".to_owned());
            }

            // Fallback from socket to TCP if socket failed? `post_rpc_once` already returned Err(DISCONNECTED)
            // if connect failed; clear cached transport so next call re-discovers.
            let _ = &mut target;

            if status >= 400 {
                let err_msg = serde_json::from_slice::<Value>(&resp_bytes)
                    .ok()
                    .and_then(|v| {
                        v.get("error")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned)
                    })
                    .unwrap_or_else(|| format!("RPC failed with status {status}"));
                return Err(err_msg);
            }

            serde_json::from_slice::<ToolCallReply>(&resp_bytes)
                .map_err(|e| format!("Invalid RPC reply: {e}"))
        };

        match tokio::time::timeout(self.timeout, fut).await {
            Ok(res) => {
                if res.is_err() {
                    let mut guard = self.state.write().await;
                    guard.transport = None;
                }
                res
            }
            Err(_) => Err(format!("RPC timeout ({}s)", self.timeout.as_secs())),
        }
    }
}

impl RpcCaller for HttpRpcCaller {
    fn call_rpc(
        &self,
        command: String,
        args: Value,
        _cancelled: Arc<AtomicBool>,
    ) -> Pin<Box<dyn Future<Output = Result<ToolCallReply, String>> + Send + '_>> {
        Box::pin(self.send_rpc(command, args))
    }
}

fn print_help() {
    print!(
        "pairdraw-mcp\n\n\
        Start the Pairdraw MCP stdio bridge.\n\n\
        Connects to the MCP server via Unix domain socket on macOS/Linux \
        (with TCP fallback) or via TCP on Windows.\n\
        The MCP server is started by the Pairdraw\n\
        desktop app; this bridge only forwards stdio JSON-RPC to it.\n\n\
        Options:\n  \
        --help, -h    Show this help message\n  \
        --version     Print the version\n\n\
        Environment variables:\n  \
        PAIRDRAW_MCP_SOCKET        Override socket path (auto-discovered from discovery file when unset)\n  \
        PAIRDRAW_MCP_AUTH_TOKEN    Bearer token for RPC auth\n  \
        PAIRDRAW_MCP_ROOT          Allowed directory for file-scoped tools\n                               \
        (default: home directory on Windows, cwd elsewhere)\n  \
        PAIRDRAW_MCP_EVAL          Set to 1 to enable the eval tool\n  \
        PAIRDRAW_MCP_DISABLED_TOOLS Comma-separated tool names to omit; defaults to the app setting\n  \
        PAIRDRAW_MCP_SCOPE         \"selection\" to read only the selected layers; defaults to the app setting\n"
    );
}

fn random_uuid_bytes() -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source");
    bytes
}

#[tokio::main]
async fn main() {
    scene_graph::scene::uuid::use_random_uuids(random_uuid_bytes);
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("{MCP_VERSION}");
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    let raw_token = std::env::var("PAIRDRAW_MCP_AUTH_TOKEN").ok();
    let auth_config = match raw_token.as_deref() {
        None => AuthConfig::Auto,
        Some("") => AuthConfig::Disabled,
        Some(s) if s.trim().is_empty() => {
            eprintln!(
                "Error: PAIRDRAW_MCP_AUTH_TOKEN is whitespace-only. Set a real token, or use an empty string to disable auth."
            );
            std::process::exit(1);
        }
        Some(s) => AuthConfig::Explicit(s.trim().to_owned()),
    };

    let discovery = read_discovery_file();
    let allow_eval = std::env::var("PAIRDRAW_MCP_EVAL").ok().as_deref() == Some("1");
    let disabled_tools = match std::env::var("PAIRDRAW_MCP_DISABLED_TOOLS") {
        Ok(val) => parse_disabled_tools(Some(&val)),
        Err(_) => discovery
            .as_ref()
            .map(|d| d.disabled_tools.clone())
            .unwrap_or_default(),
    };
    let env_scope = match parse_tool_scope(std::env::var("PAIRDRAW_MCP_SCOPE").ok().as_deref()) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    };
    let scope = narrowest_scope(
        discovery.as_ref().map(|d| d.scope).unwrap_or_default(),
        env_scope,
    );
    let policy = ToolPolicy {
        allow_eval,
        disabled_tools,
        scope,
    };

    let mcp_root = Some(resolve_mcp_root(
        std::env::var("PAIRDRAW_MCP_ROOT").ok().as_deref(),
    ));

    let caller = Arc::new(HttpRpcCaller::new(auth_config, BRIDGE_RPC_TIMEOUT));
    let handler = PairdrawMcpHandler::new(
        policy,
        mcp_root,
        uuid::Uuid::new_v4().to_string(),
        AgentKind::Mcp,
        caller,
    );

    let events = handler.events();

    // Outgoing lines are rewritten to the TS SDK's key order so transcripts compare byte for byte.
    let transport = (
        tokio::io::stdin(),
        ts_order::TsOrderWriter::new(tokio::io::stdout()),
    );
    match handler.serve(transport).await {
        Ok(running) => {
            let _ = running.waiting().await;
            events.close().await;
        }
        Err(err) => {
            eprintln!("Fatal: MCP connect failed — {err}");
            std::process::exit(1);
        }
    }
}
