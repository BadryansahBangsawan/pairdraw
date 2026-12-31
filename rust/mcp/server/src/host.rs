use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pairdraw_mcp_manifest::writes_document;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

/// Default bridge/RPC timeout (135s) matching `packages/mcp/src/stdio/bridge.ts`.
pub const BRIDGE_RPC_TIMEOUT: Duration = Duration::from_secs(135);

/// Exact disconnected message matching `packages/mcp/src/stdio/bridge.ts:20-24`.
pub const DISCONNECTED_MESSAGE: &str = "Pairdraw app is not connected. STOP and tell the user: \"The Pairdraw desktop app is not running or no document is open. Please start the app and open a document, then try again.\" Do NOT attempt to start the app yourself or retry automatically.";

/// One RPC/tool call handed from the MCP/RPC server to the editor state owner.
#[derive(Debug, Clone)]
pub struct ToolCallRequest {
    pub command: String,
    pub args: Value,
    /// Cooperative cancellation flag set when `notifications/cancelled` arrives.
    pub cancelled: Arc<AtomicBool>,
}

impl ToolCallRequest {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// Reply returned by the editor state owner over the per-call `oneshot` channel.
/// Matches the `/rpc` response shape `{ ok, result, target, error }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCallReply {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ToolCallReply {
    pub fn ok(result: Value) -> Self {
        Self {
            ok: true,
            result: Some(result),
            target: None,
            error: None,
        }
    }

    pub fn ok_with_target(result: Value, target: Option<Value>) -> Self {
        Self {
            ok: true,
            result: Some(result),
            target,
            error: None,
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            result: None,
            target: None,
            error: Some(message.into()),
        }
    }
}

/// Trait implemented by the editor state owner (or the stdio RPC bridge) to execute
/// tool calls one at a time in arrival order.
pub trait ToolHost: Send + Sync + 'static {
    /// Enqueue one call; the host sends its reply on `reply` once complete.
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>);

    /// Whether the underlying app/editor is connected and able to answer calls.
    fn is_connected(&self) -> bool {
        true
    }

    /// Whether the host keeps the calls of a session in order itself. Every other host gets one call at a time.
    fn orders_calls(&self) -> bool {
        false
    }

    /// The questions agents ask the person; `None` when nobody can show them.
    fn questions(&self) -> Option<Arc<crate::ask::Questions>> {
        None
    }
}

/// Actor wrapper that guarantees calls reach an inner `ToolHost` strictly one at a time
/// in FIFO arrival order (a read sent during a write waits for the write to finish).
pub struct SerializedToolHost<H: ToolHost + ?Sized> {
    inner: Arc<H>,
    tx: mpsc::UnboundedSender<(ToolCallRequest, oneshot::Sender<ToolCallReply>)>,
}

impl<H: ToolHost + ?Sized> SerializedToolHost<H> {
    pub fn new(inner: Arc<H>) -> Self {
        let (tx, mut rx) =
            mpsc::unbounded_channel::<(ToolCallRequest, oneshot::Sender<ToolCallReply>)>();
        let worker_inner = Arc::clone(&inner);
        tokio::spawn(async move {
            while let Some((req, outer_tx)) = rx.recv().await {
                if req.is_cancelled() {
                    let _ = outer_tx.send(ToolCallReply::err("Request cancelled"));
                    continue;
                }
                let (inner_tx, inner_rx) = oneshot::channel();
                worker_inner.dispatch(req, inner_tx);
                match inner_rx.await {
                    Ok(reply) => {
                        let _ = outer_tx.send(reply);
                    }
                    Err(_) => {
                        let _ = outer_tx.send(ToolCallReply::err(DISCONNECTED_MESSAGE));
                    }
                }
            }
        });
        Self { inner, tx }
    }
}

impl<H: ToolHost + ?Sized> ToolHost for SerializedToolHost<H> {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if let Err(mpsc::error::SendError((_, reply))) = self.tx.send((request, reply)) {
            let _ = reply.send(ToolCallReply::err(DISCONNECTED_MESSAGE));
        }
    }

    fn is_connected(&self) -> bool {
        self.inner.is_connected()
    }

    fn questions(&self) -> Option<Arc<crate::ask::Questions>> {
        self.inner.questions()
    }
}

type MockHandler = Box<dyn Fn(&ToolCallRequest) -> ToolCallReply + Send + Sync>;

/// Test double for `ToolHost` that records received calls and runs a configurable handler.
pub struct MockToolHost {
    connected: AtomicBool,
    calls: Mutex<Vec<ToolCallRequest>>,
    handler: Mutex<MockHandler>,
    delay: Mutex<Option<Duration>>,
}

impl MockToolHost {
    pub fn new(
        handler: impl Fn(&ToolCallRequest) -> ToolCallReply + Send + Sync + 'static,
    ) -> Self {
        Self {
            connected: AtomicBool::new(true),
            calls: Mutex::new(Vec::new()),
            handler: Mutex::new(Box::new(handler)),
            delay: Mutex::new(None),
        }
    }

    pub fn disconnected() -> Self {
        let host = Self::new(|_| ToolCallReply::err(DISCONNECTED_MESSAGE));
        host.set_connected(false);
        host
    }

    pub fn set_connected(&self, connected: bool) {
        self.connected.store(connected, Ordering::Relaxed);
    }

    pub fn set_delay(&self, delay: Option<Duration>) {
        if let Ok(mut d) = self.delay.lock() {
            *d = delay;
        }
    }

    pub fn recorded_calls(&self) -> Vec<ToolCallRequest> {
        self.calls
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl ToolHost for MockToolHost {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(request.clone());
        }
        let delay = self.delay.lock().ok().and_then(|d| *d);
        let result = if !self.is_connected() {
            ToolCallReply::err(DISCONNECTED_MESSAGE)
        } else if let Ok(handler) = self.handler.lock() {
            handler(&request)
        } else {
            ToolCallReply::err("MockToolHost handler lock poisoned")
        };
        if let Some(d) = delay {
            tokio::spawn(async move {
                tokio::time::sleep(d).await;
                let _ = reply.send(result);
            });
        } else {
            let _ = reply.send(result);
        }
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }
}

/// How long an ordinary app call may take (`packages/mcp/src/browser-rpc.ts`).
pub const RPC_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a document edit, or a call sent while one is running, may take.
pub const DOCUMENT_RPC_TIMEOUT: Duration = Duration::from_secs(120);

/// Why a call may take as long as an edit: `writesDocument` and `longRunning`
/// (`packages/mcp/src/server.ts`), by what a merged tool's action does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CallKind {
    Edit,
    Long,
    Ordinary,
}

fn call_kind(request: &ToolCallRequest) -> CallKind {
    let name = match request.command.as_str() {
        "tool" => request.args.get("name").and_then(Value::as_str),
        command => Some(command),
    };
    let args = request.args.get("args");
    let action = args
        .and_then(|args| args.get("action"))
        .and_then(Value::as_str);
    match (name.unwrap_or_default(), action) {
        ("eval" | "save_file", _) | ("document", Some("save")) => CallKind::Edit,
        ("open_file", _) | ("document", Some("open")) => CallKind::Long,
        ("document" | "history", _)
        | ("page", Some("list" | "switch" | "bounds"))
        | ("variables", Some("list" | "list_collections"))
        | ("design_memory", Some("get" | "check"))
        | ("notes", Some("list"))
        | ("browser", Some("load" | "screenshot" | "read_element" | "read_outline")) => {
            CallKind::Ordinary
        }
        ("lint", _) if args.and_then(|args| args.get("fix")) != Some(&Value::Bool(true)) => {
            CallKind::Ordinary
        }
        (name, _) if request.command == "tool" && writes_document(name) => CallKind::Edit,
        _ => CallKind::Ordinary,
    }
}

/// `timeoutMessage`: why a call gave up, saying whether the app may still be working on it.
fn timeout_message(kind: CallKind, limit: Duration) -> String {
    let seconds = limit.as_secs();
    match kind {
        CallKind::Edit => format!(
            "RPC timeout ({seconds}s): the edit may still be applied. Do not retry it; call get_page_tree to see what the document now holds."
        ),
        CallKind::Long => format!(
            "RPC timeout ({seconds}s): the call may still be running. Do not retry it; check the result before starting it again."
        ),
        CallKind::Ordinary => format!("RPC timeout ({seconds}s)"),
    }
}

/// Calls into the app that give up after a while, as `createBrowserRPCBridge` does: an edit, and
/// a call sent while one runs, may take longer than a read.
pub struct TimedHost {
    host: Arc<dyn ToolHost>,
    ordinary: Duration,
    document: Duration,
    edits_running: Arc<AtomicUsize>,
}

/// One running edit; it ends when its call answers or gives up.
struct RunningEdit(Arc<AtomicUsize>);

impl Drop for RunningEdit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl TimedHost {
    pub fn new(host: Arc<dyn ToolHost>, ordinary: Duration, document: Duration) -> Self {
        Self {
            host,
            ordinary,
            document,
            edits_running: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub async fn call(&self, request: ToolCallRequest) -> Result<ToolCallReply, String> {
        let kind = call_kind(&request);
        let waits = kind != CallKind::Ordinary || self.edits_running.load(Ordering::Relaxed) > 0;
        let limit = if waits { self.document } else { self.ordinary };
        let _running = (kind == CallKind::Edit).then(|| {
            self.edits_running.fetch_add(1, Ordering::Relaxed);
            RunningEdit(Arc::clone(&self.edits_running))
        });
        let (tx, rx) = oneshot::channel();
        self.host.dispatch(request, tx);
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err(DISCONNECTED_MESSAGE.to_owned()),
            Err(_) => Err(timeout_message(kind, limit)),
        }
    }
}
