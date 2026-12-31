//! In-app local MCP server (`pairdraw-mcp-server`) running over the desktop window's open
//! documents (`Workspace`) and reusing `pairdraw-mcp-host` for tool execution and app-command
//! classification.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use app_documents::agents::read_agent_session;
use app_documents::files::{
    assert_automation_save_destination, assert_automation_source_save_destination,
    unsaved_close_error, unsaved_document_error,
};
use app_documents::recent::RecentDocument;
use app_documents::registry::{DocumentCommand, ResolveOptions, SessionDocumentState};
use core_editor::e4::Recording;
use core_editor::later;
use pairdraw_mcp_host::{
    HostCallSession, LiveCallResult, call_names_node, host_app_command_name, request_edits_document,
};
use pairdraw_mcp_manifest::MCP_VERSION;
use pairdraw_mcp_manifest::policy::{ToolPolicy, ToolScope};
use pairdraw_mcp_server::{
    ServerConfig, ServerHandle, ToolCallReply, ToolCallRequest, ToolHost, start_server,
};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use crate::shell::Shell;
use crate::shell::agents;
use crate::shell::calls::Call;
use crate::shell::services::DiskBeforeSave;

/// Default local MCP HTTP port matching `AUTOMATION_HTTP_PORT` (`packages/core/src/constants.ts`).
pub const DEFAULT_MCP_HTTP_PORT: u16 = 7600;

/// Status of the local MCP server (`MCPRuntimeStatus` in `src/app/automation/mcp/runtime.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpRuntimeStatus {
    #[default]
    Idle,
    Starting,
    Running,
    Stopped,
    Error,
}

impl McpRuntimeStatus {
    pub const fn code(self) -> i32 {
        match self {
            Self::Idle => 0,
            Self::Starting => 1,
            Self::Running => 2,
            Self::Stopped => 3,
            Self::Error => 4,
        }
    }
}

/// Configuration snapshot sent when starting or restarting the local MCP server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalMcpLaunchConfig {
    pub with_tcp: bool,
    pub http_port: u16,
    pub socket_path: Option<PathBuf>,
    pub discovery_path: Option<PathBuf>,
    pub auth_enabled: bool,
    pub selection_only: bool,
    pub root_directory: String,
    pub disabled_tools: Vec<String>,
}

impl LocalMcpLaunchConfig {
    pub fn endpoint_url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.http_port)
    }
}

/// User home directory for defaulting `PAIRDRAW_MCP_ROOT` (`src/app/automation/mcp/spawn.ts:530`).
pub fn default_mcp_root() -> String {
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile).to_string_lossy().into_owned();
        }
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_owned())
}

/// Callback invoked on the Slint UI thread to handle one MCP/RPC request against `Shell`.
type UiDispatcher =
    Arc<dyn Fn(ToolCallRequest, oneshot::Sender<ToolCallReply>) + Send + Sync + 'static>;

/// `ToolHost` implementation that forwards incoming `/rpc` and `/mcp` calls onto the Slint UI
/// thread where `Workspace` and every open `App` live.
pub struct DesktopToolHost {
    connected: Arc<AtomicBool>,
    dispatch_fn: UiDispatcher,
}

/// The answer of a call that is taken back; nobody hears it.
pub(crate) const WAITS: &str = "The call waits for what it needs";

/// Why a save wrote nothing: its file is not the one last read or written any more.
pub(crate) const ANOTHER_FILE: &str = "The file is another one by now";

const KEYS_WITHHELD: &str = "The system's credential store did not answer. Ask the user to unlock it, or to allow Pairdraw to use it, and try again.";

/// Whether a call asks the system for a key, for which the person may have to answer first.
pub(crate) fn asks_for_a_key(request: &ToolCallRequest) -> bool {
    request.command == "tool"
        && request.args.get("name").and_then(Value::as_str) == Some("image_ai")
}

/// A call that runs again goes where it went first: the person may look at another document or page by then.
fn stay_with(request: &mut ToolCallRequest, document: &str, page: &str) {
    let Some(args) = request.args.as_object_mut() else {
        return;
    };
    let page = Some(page).filter(|page| !page.is_empty() && !page.starts_with("pending:"));
    for (key, id) in [("document_id", Some(document)), ("page_id", page)] {
        let named = args.get(key).and_then(Value::as_str);
        if let Some(id) = id
            && named.is_none_or(str::is_empty)
        {
            args.insert(key.to_owned(), Value::String(id.to_owned()));
        }
    }
}

/// Whether a call may ask the person to click an element of the built-in browser's page.
pub(crate) fn asks_for_an_element(request: &ToolCallRequest) -> bool {
    let args = request.args.get("args");
    let says = |key: &str| args.and_then(|args| args.get(key)).and_then(Value::as_str);
    request.command == "tool"
        && request.args.get("name").and_then(Value::as_str) == Some("browser")
        && (says("action") == Some("element") || says("kind") == Some("element"))
}

/// Whether a call that is taken back leaves nothing behind. What asks a service of its own, a browser page or the
/// comments is not taken back, and a command of the app has no edit to take back.
fn can_run_again(request: &ToolCallRequest) -> bool {
    let tool = request.args.get("name").and_then(Value::as_str);
    match request.command.as_str() {
        "tool" => tool.is_some_and(|tool| {
            !matches!(tool, "browser" | "image_ai" | "notes") && !host_app_command_name(tool)
        }),
        command => core_rpc::COMMANDS.contains(&command),
    }
}

/// Whether a call opens a document. It waits for a file that another thread reads, and does nothing before.
fn opens_a_file(request: &ToolCallRequest) -> bool {
    let named = request.args.get("name").and_then(Value::as_str);
    let (command, args) = match request.command.as_str() {
        "tool" => (named.unwrap_or_default(), request.args.get("args")),
        command => (command, Some(&request.args)),
    };
    let action = args.and_then(|args| args.get("action"));
    command == "open_file"
        || command == "document" && action.and_then(Value::as_str) == Some("open")
}

/// The keys an `image_ai` call uses, which it waits for.
fn image_keys(
    shell: &Shell,
    request: &ToolCallRequest,
) -> Result<crate::media::ReadKeys, ToolCallReply> {
    let args = request.args.get("args");
    let action = args
        .and_then(|args| args.get("action"))
        .and_then(Value::as_str);
    let workspace = shell.workspace.borrow();
    let accounts = crate::media::key_accounts(&workspace.storage, action.unwrap_or_default());
    let store = Arc::clone(&workspace.credential_store);
    let keys = later::need(format!("keys {accounts:?}"), move || {
        crate::media::ReadKeys::read(&store, accounts)
    });
    if later::lacks() {
        return Err(ToolCallReply::err(WAITS));
    }
    keys.ok_or_else(|| ToolCallReply::err(KEYS_WITHHELD))
}

impl DesktopToolHost {
    pub fn new(connected: Arc<AtomicBool>, dispatch_fn: UiDispatcher) -> Self {
        Self {
            connected,
            dispatch_fn,
        }
    }
}

impl ToolHost for DesktopToolHost {
    fn dispatch(&self, request: ToolCallRequest, reply: oneshot::Sender<ToolCallReply>) {
        if !self.connected.load(Ordering::Acquire) {
            let _ = reply.send(ToolCallReply::err(
                pairdraw_mcp_server::DISCONNECTED_MESSAGE,
            ));
            return;
        }
        (self.dispatch_fn)(request, reply);
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }

    /// A call that waits holds up its own session only (`shell/calls.rs`).
    fn orders_calls(&self) -> bool {
        true
    }

    fn questions(&self) -> Option<Arc<pairdraw_mcp_server::ask::Questions>> {
        Some(crate::shell::agents::questions())
    }
}

/// Owns the running `pairdraw-mcp-server` handle and its Tokio runtime.
pub struct LocalMcpServer {
    runtime: Option<tokio::runtime::Runtime>,
    handle: Option<ServerHandle>,
    connected: Arc<AtomicBool>,
    pub endpoint: String,
    pub version: String,
    pub http_port: u16,
    pub auth_token: Option<String>,
    pub socket_path: Option<PathBuf>,
    pub discovery_path: Option<PathBuf>,
}

impl LocalMcpServer {
    pub fn start(config: &LocalMcpLaunchConfig, dispatch_fn: UiDispatcher) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("pairdraw-mcp")
            .enable_all()
            .build()
            .map_err(|error| format!("Could not start MCP runtime: {error}"))?;
        let connected = Arc::new(AtomicBool::new(true));
        let host: Arc<dyn ToolHost> =
            Arc::new(DesktopToolHost::new(Arc::clone(&connected), dispatch_fn));

        let trimmed_root = config.root_directory.trim();
        let mcp_root = if trimmed_root.is_empty() {
            default_mcp_root()
        } else {
            trimmed_root.to_owned()
        };

        let policy = ToolPolicy {
            allow_eval: false,
            disabled_tools: config.disabled_tools.clone(),
            scope: if config.selection_only {
                ToolScope::Selection
            } else {
                ToolScope::Document
            },
        };

        let auth_token = if config.auth_enabled {
            None
        } else {
            Some(None)
        };

        let server_cfg = ServerConfig {
            socket_path: config.socket_path.clone(),
            discovery_path: config.discovery_path.clone(),
            with_tcp: config.with_tcp,
            http_port: config.http_port,
            auth_token,
            mcp_root: Some(mcp_root),
            policy,
            cors_origins: None,
            rpc_timeout: pairdraw_mcp_server::RPC_TIMEOUT,
            document_rpc_timeout: pairdraw_mcp_server::DOCUMENT_RPC_TIMEOUT,
            session_evict_idle: pairdraw_mcp_server::MCP_SESSION_EVICT_IDLE,
            version: MCP_VERSION.to_owned(),
            host,
        };

        let handle = runtime.block_on(start_server(server_cfg))?;
        let http_port = handle.http_port;
        let auth_token = handle.auth_token.clone();
        let socket_path = handle.socket_path.clone();
        let discovery_path = handle.discovery_path.clone();
        let endpoint = format!("http://127.0.0.1:{http_port}/mcp");

        Ok(Self {
            runtime: Some(runtime),
            handle: Some(handle),
            connected,
            endpoint,
            version: MCP_VERSION.to_owned(),
            http_port,
            auth_token,
            socket_path,
            discovery_path,
        })
    }

    pub fn stop(&mut self) {
        self.connected.store(false, Ordering::Release);
        if let (Some(runtime), Some(handle)) = (self.runtime.take(), self.handle.take()) {
            runtime.block_on(async move {
                let _ = tokio::time::timeout(Duration::from_secs(3), handle.close()).await;
            });
            runtime.shutdown_timeout(Duration::from_millis(500));
        }
    }
}

impl Drop for LocalMcpServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Per-window document IDs and `HostCallSession` state backing MCP calls on the real `Workspace`.
pub struct DesktopMcpBridge {
    /// Registry tab id -> automation-visible `doc-N`.
    display_ids: HashMap<String, String>,
    /// Automation-visible `doc-N` -> registry tab id.
    display_reverse: HashMap<String, String>,
    next_display: usize,
    /// `editor-2:` before the ids of a window beside `main` (`windowDocumentId`), so an id names
    /// one document across windows.
    id_prefix: String,
    /// Shared clipboard state for browser element capture imports over MCP.
    browser_clipboard: std::rc::Rc<std::cell::RefCell<crate::clipboard::DesktopClipboard>>,
    /// The document and the page of the call that runs, when it found one open.
    went_to: Option<(String, String)>,
    /// The file the call that runs has to wait for.
    writes: Option<Writes>,
}

type Writing = std::rc::Rc<std::cell::RefCell<crate::App>>;
type Next<T> = Box<dyn FnOnce(&mut DesktopMcpBridge, &mut Shell, T) -> ToolCallReply>;

/// A call whose document is being written beside the window. It goes on where it was, unlike a call that lacks
/// something: running it again from the start would write the file again.
pub(crate) struct Writes {
    app: Writing,
    /// What came of it, once it is over.
    end: std::rc::Rc<std::cell::RefCell<Option<Result<(), String>>>>,
    next: Next<Result<(), String>>,
}

impl Writes {
    pub(crate) fn is_over(&self) -> bool {
        self.end.borrow().is_some()
    }
}

/// The document an agent saved, and the page it named.
struct Saved {
    tab_id: String,
    page_id: String,
    page_name: String,
}

/// Who asks for a save or a close: its arguments, session, and whether it came over the command line.
#[derive(Clone)]
struct Asked {
    args: Map<String, Value>,
    session: Option<String>,
    cli_facing: bool,
}

impl Asked {
    /// The same for `tab_id`, whatever document is in front or belongs to the session by then.
    fn of(&self, tab_id: &str) -> Self {
        let mut asked = self.clone();
        let id = Value::String(tab_id.to_owned());
        asked.args.insert("document_id".to_owned(), id);
        asked
    }

    fn path(&self) -> Option<&str> {
        let path = self.args.get("path").and_then(Value::as_str);
        path.filter(|path| !path.is_empty())
    }
}

impl Default for DesktopMcpBridge {
    fn default() -> Self {
        Self {
            display_ids: HashMap::new(),
            display_reverse: HashMap::new(),
            next_display: 1,
            id_prefix: String::new(),
            browser_clipboard: std::rc::Rc::new(std::cell::RefCell::new(
                crate::clipboard::DesktopClipboard::new(),
            )),
            went_to: None,
            writes: None,
        }
    }
}

/// What a call can change that no step of the history takes back.
#[derive(PartialEq)]
struct Loose {
    comments: Vec<js_value::JsValue>,
    libraries: indexmap::IndexMap<scene_graph::types::JsString, js_value::JsValue>,
    categories: indexmap::IndexMap<scene_graph::types::JsString, js_value::JsValue>,
    color_space: scene_graph::types::JsString,
}

impl Loose {
    fn of(graph: &scene_graph::scene::Graph) -> Self {
        Self {
            comments: graph.comment_threads(),
            libraries: graph.enabled_libraries.clone(),
            categories: graph.annotation_categories.clone(),
            color_space: graph.document_color_space.clone(),
        }
    }
}

/// `stepHistory(target, direction)` (`bridge/app-handlers.ts`): the history is shared with the
/// person in the editor, so an agent steps only through its own changes, past those of other
/// agents and never past the person's.
fn step_history(app: &mut crate::App, session: &str, redo: bool) -> LiveCallResult {
    let page = app.page_id.clone();
    let reply = stepped(app, session, redo);
    let edited = reply
        .result
        .as_ref()
        .is_some_and(|result| result["applied"] == json!(true));
    LiveCallResult {
        reply,
        edited,
        undo_label: None,
        page_changed: app.page_id != page,
        current_page_id: Some(app.page_id.spelled()),
    }
}

/// One of the read commands (`packages/core/src/rpc/`), with `page` loaded first and nothing
/// else: the other pages answer with the layers they have so far.
fn read_document(
    app: &mut crate::App,
    page: &scene_graph::types::JsString,
    command: &str,
    args: &Value,
) -> LiveCallResult {
    let result = app.prepare_page(page).and_then(|()| {
        let graph = app.document.graph();
        let answer = |fonts: Option<&dyn core_rpc::FontStatusSource>| {
            let host = core_rpc::Host {
                diagnostics: app.document.reader_diagnostics(),
                fonts,
            };
            core_rpc::execute(graph, command, args, &host)
                .unwrap_or_else(|| Err(format!("Unported: {command}")))
        };
        if command == "font-status" {
            crate::shell::with_document_faces(graph, |fonts| answer(Some(fonts)))?
        } else {
            answer(None)
        }
    });
    LiveCallResult {
        reply: match result {
            Ok(result) => ToolCallReply::ok(result),
            Err(message) => ToolCallReply::err(message),
        },
        edited: false,
        undo_label: None,
        page_changed: false,
        current_page_id: Some(app.page_id.spelled()),
    }
}

/// Whether two spellings of a path lead to one file.
fn same_file(a: &str, b: &str) -> bool {
    a == b || std::fs::canonicalize(a).is_ok_and(|a| std::fs::canonicalize(b).is_ok_and(|b| a == b))
}

fn stepped(app: &mut crate::App, session: &str, redo: bool) -> ToolCallReply {
    if app.path_open() {
        return ToolCallReply::err(
            "The document is in vector edit mode; finish editing in the app first",
        );
    }
    let crate::App {
        document,
        editor,
        agents,
        ..
    } = app;
    if let Err(error) = editor.flush_nudge(document.graph_mut()) {
        return ToolCallReply::err(error);
    }
    let _ = editor.follow_edits(document.graph_mut());
    let (log, history) = (&mut agents.log, &mut agents.history);
    let stepped = if redo {
        history.redo(log, editor, document.graph_mut(), session)
    } else {
        history.undo(log, editor, document.graph_mut(), session)
    };
    let stepped = match stepped {
        Ok(stepped) => stepped,
        Err(error) => return ToolCallReply::err(error),
    };
    let Some(label) = stepped.label else {
        return ToolCallReply::ok(json!({ "applied": false, "label": null }));
    };
    app.follow_edit();
    app.follow_page();
    app.sync_view();
    app.dirty = true;
    let _ = app.render.prepare(app.document.graph(), &app.page_id);
    let mut answer = json!({ "applied": true, "label": label });
    if !stepped.kept.is_empty() {
        let kept: Vec<Value> = stepped.kept.iter().map(kept_json).collect();
        answer["kept"] = Value::Array(kept);
    }
    ToolCallReply::ok(answer)
}

/// Something others changed since, which a step through the history left as it is.
fn kept_json(kept: &app_agent_steps::Kept) -> Value {
    use app_agent_steps::{By, What};
    let what = match kept.what {
        What::Layer => "the layer",
        What::Property(name) => name,
        What::Place => "its place",
        What::Deleted => "deleted",
        What::Variable => "the variable",
    };
    let by = match kept.by {
        By::Person => "the person",
        By::Agent(_) => "another agent",
    };
    json!({ "id": kept.id.spelled(), "name": kept.name, "what": what, "changed_by": by })
}

/// The line of `list_documents` for a document whose file is still being read; its pages are not known yet.
fn loading_document(
    shell: &Shell,
    tab_id: &str,
    display_id: &str,
    name: &str,
    active: &str,
) -> Option<Value> {
    let workspace = shell.workspace.borrow();
    if !workspace.is_loading(tab_id) {
        return None;
    }
    Some(json!({
        "id": display_id,
        "name": name,
        "path": workspace.registry.get_tab(tab_id)?.path,
        "active": tab_id == active,
        "loading": true,
        "pages": [],
    }))
}

/// The shared texts call the settings page by the web app's name. Only a failed call's message is
/// changed, never what a tool read from a document.
fn name_images_page(reply: &mut ToolCallReply) {
    let named = |text: &str| text.replace("Settings → Image services", "Settings → Images");
    if let Some(error) = &mut reply.error {
        *error = named(error);
    }
    if let Some(Value::String(error)) = reply
        .result
        .as_mut()
        .and_then(|result| result.get_mut("error"))
    {
        *error = named(error);
    }
}

impl DesktopMcpBridge {
    pub fn set_window_label(&mut self, label: &str) {
        self.id_prefix = if label == crate::shell::windows::MAIN_WINDOW_LABEL {
            String::new()
        } else {
            format!("{label}:")
        };
    }

    pub fn display_of(&mut self, tab_id: &str) -> String {
        if let Some(existing) = self.display_ids.get(tab_id) {
            return existing.clone();
        }
        let display = format!("{}doc-{}", self.id_prefix, self.next_display);
        self.next_display += 1;
        self.display_ids.insert(tab_id.to_owned(), display.clone());
        let window = if self.id_prefix.is_empty() {
            "main:"
        } else {
            &self.id_prefix
        };
        crate::shell::agents::document_shown_as(format!("{window}{tab_id}"), &display);
        self.display_reverse
            .insert(display.clone(), tab_id.to_owned());
        display
    }

    fn map_document_id(&self, shell: &Shell, id: Option<&str>) -> Option<String> {
        let id = id.filter(|value| !value.is_empty())?;
        let stripped = id.strip_prefix("main:").unwrap_or(id);
        if let Some(tab) = self.display_reverse.get(stripped) {
            return Some(tab.clone());
        }
        let ws = shell.workspace.borrow();
        if ws.app_of(id).is_some() {
            return Some(id.to_owned());
        }
        if let Some(local) = ws.registry.local_document_id(id)
            && ws.registry.get_tab(&local).is_some()
        {
            return Some(local);
        }
        Some(id.to_owned())
    }

    fn tab_for_display(&self, shell: &Shell, id: &str) -> Option<String> {
        let stripped = id.strip_prefix("main:").unwrap_or(id);
        if let Some(tab) = self.display_reverse.get(stripped) {
            return Some(tab.clone());
        }
        shell.workspace.borrow().app_of(id).map(|_| id.to_owned())
    }

    fn prune_closed(&mut self, shell: &Shell) {
        let ws = shell.workspace.borrow();
        let open: HashSet<String> = ws
            .document_tabs()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        self.display_ids.retain(|id, display| {
            if open.contains(id) {
                true
            } else {
                self.display_reverse.remove(display);
                false
            }
        });
    }

    /// The target of a file an agent of another window asked for, which `tab_id` of this one shows.
    pub(crate) fn shown_here(
        &mut self,
        shell: &Shell,
        tab_id: &str,
        session_id: Option<&str>,
    ) -> Value {
        Self::remember_opened(shell, tab_id, session_id, false);
        self.target_json(shell, tab_id)
    }

    fn target_json(&mut self, shell: &Shell, tab_id: &str) -> Value {
        let display = self.display_of(tab_id);
        let ws = shell.workspace.borrow();
        let tab = ws.registry.get_tab(tab_id);
        let mut target = Map::new();
        target.insert("documentId".to_owned(), Value::String(display));
        target.insert(
            "documentName".to_owned(),
            Value::String(
                tab.map(|tab| tab.name.clone())
                    .unwrap_or_else(|| "Untitled".to_owned()),
            ),
        );
        if let Some(path) = tab
            .and_then(|tab| tab.path.as_deref())
            .filter(|path| !path.is_empty())
        {
            target.insert("path".to_owned(), Value::String(path.to_owned()));
        }
        let page_id = tab
            .map(|tab| tab.current_page_id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_default();
        let page_name = tab
            .map(|tab| tab.current_page_name().to_owned())
            .unwrap_or_default();
        target.insert("pageId".to_owned(), Value::String(page_id));
        target.insert("pageName".to_owned(), Value::String(page_name));
        Value::Object(target)
    }

    fn target_reply(
        &mut self,
        shell: &Shell,
        tab_id: &str,
        page: Option<(&str, &str)>,
        entries: Vec<(&str, Value)>,
    ) -> ToolCallReply {
        let mut map = Map::new();
        for (key, value) in entries {
            map.insert(key.to_owned(), value);
        }
        let mut target = self.target_json(shell, tab_id);
        if let Some((page_id, page_name)) = page
            && !page_id.is_empty()
        {
            target["pageId"] = Value::String(page_id.to_owned());
            target["pageName"] = Value::String(page_name.to_owned());
        }
        map.insert("target".to_owned(), target);
        ToolCallReply::ok(Value::Object(map))
    }

    fn list_documents_reply(&mut self, shell: &mut Shell) -> ToolCallReply {
        shell.workspace.borrow_mut().sync_tabs();
        self.prune_closed(shell);
        let (active, tabs) = {
            let ws = shell.workspace.borrow();
            let active = ws.registry.active_tab_id().to_owned();
            let tabs = ws.document_tabs();
            (active, tabs)
        };
        let mut documents = Vec::new();
        for (tab_id, tab_name, app) in tabs {
            let display_id = self.display_of(&tab_id);
            if let Some(loading) = loading_document(shell, &tab_id, &display_id, &tab_name, &active)
            {
                documents.push(loading);
                continue;
            }
            let app = app.borrow();
            let pages_refs = app.page_refs();
            let current_page_id = app.page_id.spelled();
            let current_page_name = pages_refs
                .iter()
                .find(|p| p.id == current_page_id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let pages: Vec<Value> = pages_refs
                .iter()
                .map(|p| json!({"id": p.id, "name": p.name}))
                .collect();
            let mut document = Map::new();
            document.insert("id".to_owned(), Value::String(display_id));
            document.insert("name".to_owned(), Value::String(tab_name));
            if let Some(path) = app.path.as_deref().filter(|p| !p.is_empty()) {
                document.insert("path".to_owned(), Value::String(path.to_owned()));
            }
            document.insert("active".to_owned(), Value::Bool(tab_id == active));
            document.insert("current_page_id".to_owned(), Value::String(current_page_id));
            document.insert(
                "current_page_name".to_owned(),
                Value::String(current_page_name),
            );
            document.insert("pages".to_owned(), Value::Array(pages));
            documents.push(Value::Object(document));
        }
        let mut out = Map::new();
        out.insert("documents".to_owned(), Value::Array(documents));
        ToolCallReply::ok(Value::Object(out))
    }

    fn recent_files_json(shell: &Shell) -> Vec<Value> {
        shell
            .workspace
            .borrow()
            .recent_documents()
            .into_iter()
            .filter_map(|doc| match doc {
                RecentDocument::Local {
                    path,
                    name,
                    updated_at,
                    ..
                } => Some(json!({"path": path, "name": name, "updated_at": updated_at})),
                RecentDocument::Storage { .. } => None,
            })
            .collect()
    }

    fn remember_opened(shell: &Shell, tab_id: &str, session_id: Option<&str>, owns: bool) {
        if let Some(session) = session_id {
            shell
                .workspace
                .borrow_mut()
                .registry
                .remember_session_document(session, tab_id, owns);
        }
    }

    fn open_document(
        &mut self,
        shell: &mut Shell,
        path: &str,
        session_id: Option<&str>,
    ) -> Result<Value, String> {
        let open: Vec<String> = {
            let workspace = shell.workspace.borrow();
            let tabs = workspace.document_tabs();
            tabs.into_iter().map(|(id, _, _)| id).collect()
        };
        let tab_id = match shell.open_for_agent(path, session_id)? {
            Ok(tab_id) => tab_id,
            Err(target) => return Ok(target),
        };
        // `handleOpenFile`: a tab that was open already stays the person's, so that a close without an id cannot
        // drop their changes.
        Self::remember_opened(shell, &tab_id, session_id, !open.contains(&tab_id));
        // It shows already, but there is nothing to work on yet.
        let loading = shell.workspace.borrow().is_loading(&tab_id);
        if loading {
            let name = app_documents::files::document_name_from_fig_path(path);
            return Err(app_documents::registry::still_loading(&name));
        }
        let target = self.target_json(shell, &tab_id);
        shell.refresh_after_mcp_change();
        Ok(target)
    }

    fn new_document(
        &mut self,
        shell: &mut Shell,
        path: Option<&str>,
        session: Option<String>,
    ) -> ToolCallReply {
        shell.leave_document();
        let made = shell.workspace.borrow_mut().new_design();
        let tab_id = match made {
            Ok(tab_id) => tab_id,
            Err(message) => return ToolCallReply::err(message),
        };
        let made = tab_id.clone();
        let next = move |bridge: &mut Self, shell: &mut Shell, written: Result<(), String>| {
            if let Err(message) = written {
                return ToolCallReply::err(message);
            }
            bridge.display_of(&made);
            Self::remember_opened(shell, &made, session.as_deref(), true);
            shell.refresh_after_mcp_change();
            bridge.target_reply(shell, &made, None, vec![("created", Value::Bool(true))])
        };
        let Some(path) = path else {
            return next(self, shell, Ok(()));
        };
        let app = shell.workspace.borrow().app_of(&tab_id);
        let Some(app) = app else {
            return ToolCallReply::err("New document missing");
        };
        shell.refresh_after_mcp_change();
        self.write(shell, &tab_id, &app, path, false, Box::new(next))
    }

    /// Writes `app` to `path` beside the window and goes on with `next`. Its own file is written over only as it was
    /// last read or written: where it is another one by then, `next` hears [`ANOTHER_FILE`].
    fn write(
        &mut self,
        shell: &mut Shell,
        tab_id: &str,
        app: &Writing,
        path: &str,
        own: bool,
        next: Next<Result<(), String>>,
    ) -> ToolCallReply {
        self.wait(app, next, |then| {
            shell.write_for_agent(tab_id, app, path, own, then);
        })
    }

    /// Goes on with `next` once nothing of `app` is being written, so that it has the document to itself.
    fn when_written(
        &mut self,
        shell: &mut Shell,
        app: &Writing,
        next: Next<Result<(), String>>,
    ) -> ToolCallReply {
        self.wait(app, next, |then| shell.when_saved(app, |_| then(Ok(()))))
    }

    /// The call that runs is taken back until `start` says what came of a write.
    fn wait(
        &mut self,
        app: &Writing,
        next: Next<Result<(), String>>,
        start: impl FnOnce(Box<dyn FnOnce(Result<(), String>)>),
    ) -> ToolCallReply {
        let end = std::rc::Rc::default();
        let told = std::rc::Rc::clone(&end);
        self.writes = Some(Writes {
            app: std::rc::Rc::clone(app),
            end,
            next,
        });
        start(Box::new(move |came| *told.borrow_mut() = Some(came)));
        ToolCallReply::err(WAITS)
    }

    /// Goes on with a call whose file is written, or failed to be.
    fn go_on(&mut self, shell: &mut Shell, writes: Writes) -> ToolCallReply {
        let came = writes.end.borrow_mut().take();
        let came = came.unwrap_or_else(|| Err("The file was not written.".to_owned()));
        (writes.next)(self, shell, came)
    }

    fn save_command(&mut self, shell: &mut Shell, asked: Asked) -> ToolCallReply {
        let path = asked.path().map(str::to_owned);
        let next = move |bridge: &mut Self, shell: &mut Shell, saved: Result<Saved, String>| {
            let saved = match saved {
                Ok(saved) => saved,
                Err(message) => return ToolCallReply::err(message),
            };
            let mut entries = vec![("saved", Value::Bool(true))];
            if let Some(path) = path {
                entries.push(("path", Value::String(path)));
            }
            let page = (saved.page_id.as_str(), saved.page_name.as_str());
            bridge.target_reply(shell, &saved.tab_id, Some(page), entries)
        };
        self.save_document(shell, asked, Box::new(next))
    }

    /// Which document a save writes, and where.
    fn save_target(
        &self,
        shell: &Shell,
        asked: &Asked,
    ) -> Result<(Saved, Writing, String, bool), String> {
        shell.workspace.borrow_mut().sync_tabs();
        let args = &asked.args;
        let document_id =
            self.map_document_id(shell, args.get("document_id").and_then(Value::as_str));
        let page_id = args.get("page_id").and_then(Value::as_str);
        let options = ResolveOptions {
            edit: false,
            front_tab_id: None,
            session_id: asked.session.clone(),
            document_command: Some(DocumentCommand::Save),
            names_node: false,
            cli_facing: asked.cli_facing,
            selection_only: false,
        };
        let target = shell
            .workspace
            .borrow_mut()
            .registry
            .resolve_automation_target(document_id.as_deref(), page_id, &options)?;
        let missing = || format!("Document \"{}\" not found", target.tab_id);
        let workspace = shell.workspace.borrow();
        let tab = workspace
            .registry
            .get_tab(&target.tab_id)
            .ok_or_else(missing)?;
        let kind = &tab.document_kind;
        let path = match asked.path() {
            Some(path) => {
                assert_automation_save_destination(path, kind, tab.path.as_deref())?;
                path.to_owned()
            }
            None => {
                let Some(current) = tab.path.clone().filter(|p| !p.is_empty()) else {
                    return Err(unsaved_document_error(&tab.name, kind, tab.path.as_deref()));
                };
                assert_automation_source_save_destination(&tab.name, &current, kind)?;
                current
            }
        };
        let own = tab.path.as_deref().is_some_and(|own| same_file(own, &path));
        let app = workspace.app_of(&target.tab_id).ok_or_else(missing)?;
        let saved = Saved {
            tab_id: target.tab_id,
            page_id: target.page_id,
            page_name: target.page_name,
        };
        Ok((saved, app, path, own))
    }

    fn save_document(
        &mut self,
        shell: &mut Shell,
        asked: Asked,
        next: Next<Result<Saved, String>>,
    ) -> ToolCallReply {
        let (saved, app, path, own) = match self.save_target(shell, &asked) {
            Ok(target) => target,
            Err(message) => return next(self, shell, Err(message)),
        };
        let again = asked.of(&saved.tab_id);
        if shell.is_saving(&app) {
            let next = move |bridge: &mut Self, shell: &mut Shell, _| {
                bridge.save_document(shell, again, next)
            };
            return self.when_written(shell, &app, Box::new(next));
        }
        if own {
            let refused = match shell.disk_before_save(&saved.tab_id, &app, &path) {
                DiskBeforeSave::Same => None,
                DiskBeforeSave::Changed if app.borrow().services.disk_change.is_pending() => {
                    Some(format!(
                        "\"{path}\" was changed by another program, so it was not overwritten. The app asks the user which version to keep."
                    ))
                }
                DiskBeforeSave::Changed => Some(format!(
                    "\"{path}\" was changed by another program and the document had no changes to save, so it was reloaded."
                )),
                // Named by its path, the file is made again; otherwise the document says where.
                DiskBeforeSave::Elsewhere if asked.args.contains_key("path") => None,
                DiskBeforeSave::Elsewhere => return self.save_document(shell, again, next),
            };
            if let Some(message) = refused {
                return next(self, shell, Err(message));
            }
        }
        let tab_id = saved.tab_id.clone();
        let next = move |bridge: &mut Self, shell: &mut Shell, written: Result<(), String>| {
            match written {
                // Nothing was written: looked at again, the file says why.
                Err(message) if message == ANOTHER_FILE => bridge.save_document(shell, again, next),
                written => next(bridge, shell, written.map(|()| saved)),
            }
        };
        // A file that is gone is made again, so there is none to compare with.
        let own = own && std::path::Path::new(&path).exists();
        self.write(shell, &tab_id, &app, &path, own, Box::new(next))
    }

    fn close_document(&mut self, shell: &mut Shell, asked: Asked) -> ToolCallReply {
        self.try_close(shell, asked, None)
            .unwrap_or_else(ToolCallReply::err)
    }

    /// `kept` is the version of the document its copies hold, when it closes without its changes.
    fn try_close(
        &mut self,
        shell: &mut Shell,
        asked: Asked,
        kept: Option<u64>,
    ) -> Result<ToolCallReply, String> {
        shell.workspace.borrow_mut().sync_tabs();
        let args = &asked.args;
        let document_id =
            self.map_document_id(shell, args.get("document_id").and_then(Value::as_str));
        let page_id = args.get("page_id").and_then(Value::as_str);
        let options = ResolveOptions {
            edit: false,
            front_tab_id: None,
            session_id: asked.session.clone(),
            document_command: Some(DocumentCommand::Close),
            names_node: false,
            cli_facing: asked.cli_facing,
            selection_only: false,
        };
        let target = shell
            .workspace
            .borrow_mut()
            .registry
            .resolve_automation_target(document_id.as_deref(), page_id, &options)?;
        let missing = || format!("Document \"{}\" not found", target.tab_id);
        let app = shell
            .workspace
            .borrow()
            .app_of(&target.tab_id)
            .ok_or_else(missing)?;
        // It is looked at again after every write, since it can change and even close during one.
        let again = |kept: Option<u64>| -> Next<Result<(), String>> {
            let (asked, tab_id) = (asked.of(&target.tab_id), target.tab_id.clone());
            Box::new(move |bridge, shell, written| {
                if let Err(message) = written {
                    return ToolCallReply::err(message);
                }
                if shell.workspace.borrow().app_of(&tab_id).is_none() {
                    return ToolCallReply::ok(json!({"closed": true}));
                }
                bridge
                    .try_close(shell, asked, kept)
                    .unwrap_or_else(ToolCallReply::err)
            })
        };
        if shell.is_saving(&app) {
            return Ok(self.when_written(shell, &app, again(kept)));
        }
        shell.settle(&app);
        shell.notice_missing_file(&target.tab_id, &app);
        let (dirty, name) = {
            let ws = shell.workspace.borrow();
            let tab = ws.registry.get_tab(&target.tab_id).ok_or_else(missing)?;
            (app.borrow().has_unsaved_changes(), tab.name.clone())
        };
        let unsaved = args
            .get("unsaved")
            .and_then(Value::as_str)
            .unwrap_or("error");
        let revision = app.borrow().revision();
        if dirty && kept != Some(revision) {
            if unsaved == "error" {
                return Err(unsaved_close_error(&name));
            }
            if unsaved == "save" {
                let next = again(None);
                let next =
                    move |bridge: &mut Self, shell: &mut Shell, saved: Result<Saved, String>| {
                        next(bridge, shell, saved.map(|_| ()))
                    };
                return Ok(self.save_document(shell, asked.of(&target.tab_id), Box::new(next)));
            }
            shell.keep_copies(&app);
            if shell.is_saving(&app) {
                return Ok(self.when_written(shell, &app, again(Some(revision))));
            }
        }
        let session_id = asked.session.as_deref();
        let known = session_id.map(|s| shell.workspace.borrow_mut().registry.session_document(s));
        shell.workspace.borrow_mut().remove_tab(&target.tab_id);
        self.prune_closed(shell);
        if let (Some(session), Some(SessionDocumentState::Open { tab_id, .. })) =
            (session_id, known)
            && tab_id == target.tab_id
        {
            shell
                .workspace
                .borrow_mut()
                .registry
                .mark_session_document_closed(session);
        }
        shell.refresh_after_mcp_change();
        Ok(ToolCallReply::ok(json!({"closed": true})))
    }

    fn activate_document(
        &mut self,
        shell: &mut Shell,
        args: &Map<String, Value>,
    ) -> Result<String, String> {
        let document_id = args
            .get("document_id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                "Invalid arguments for document:\n× Missing required argument \"document_id\"\n  → at document_id".to_owned()
            })?;
        let tab_id = self
            .tab_for_display(shell, document_id)
            .ok_or_else(|| format!("Document \"{document_id}\" not found"))?;
        shell.workspace.borrow_mut().sync_tabs();
        if let Some(page_id) = args.get("page_id").and_then(Value::as_str) {
            if shell.workspace.borrow().is_loading(&tab_id) {
                let name = shell
                    .workspace
                    .borrow()
                    .registry
                    .get_tab(&tab_id)
                    .map(|tab| tab.name.clone());
                return Err(app_documents::registry::still_loading(
                    &name.unwrap_or_default(),
                ));
            }
            let app = shell
                .workspace
                .borrow()
                .app_of(&tab_id)
                .ok_or_else(|| format!("Document \"{document_id}\" not found"))?;
            let valid = app.borrow().page_refs().iter().any(|p| p.id == page_id);
            if !valid {
                return Err(format!(
                    "Page \"{page_id}\" not found in document \"{tab_id}\""
                ));
            }
            app.borrow_mut()
                .switch_page(&scene_graph::types::JsString::from(page_id))?;
        }
        shell.leave_document_for(&tab_id);
        shell.workspace.borrow_mut().switch_tab(&tab_id);
        shell.refresh_after_mcp_change();
        Ok(tab_id)
    }

    fn handle_app_command(
        &mut self,
        shell: &mut Shell,
        name: &str,
        raw_args: &Map<String, Value>,
    ) -> ToolCallReply {
        let mut args = raw_args.clone();
        let updated = shell
            .workspace
            .borrow_mut()
            .registry
            .attach_caller_value(&Value::Object(args.clone()));
        if let Value::Object(map) = updated.0 {
            args = map;
        }
        let (session_id, cli_facing) = match args.get("agent").and_then(read_agent_session) {
            Some(agent) => (Some(agent.session), agent.client.as_deref() == Some("CLI")),
            None => (None, false),
        };
        let session_ref = session_id.as_deref();
        let asked = || Asked {
            args: args.clone(),
            session: session_id.clone(),
            cli_facing,
        };
        match name {
            "document" => {
                let action = args
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match action {
                    "open" => {
                        let Some(path) = args
                            .get("path")
                            .and_then(Value::as_str)
                            .filter(|p| !p.is_empty())
                        else {
                            return ToolCallReply::err(
                                "Invalid arguments for document:\n× Missing required argument \"path\"\n  → at path",
                            );
                        };
                        match self.open_document(shell, path, session_ref) {
                            Ok(target) => ToolCallReply::ok(json!({
                                "opened": true,
                                "target": target,
                                "diagnostics": [],
                            })),
                            Err(message) => ToolCallReply::err(message),
                        }
                    }
                    "new" => {
                        let path = args
                            .get("path")
                            .and_then(Value::as_str)
                            .filter(|p| !p.is_empty());
                        self.new_document(shell, path, session_id)
                    }
                    "save" => self.save_command(shell, asked()),
                    "close" => self.close_document(shell, asked()),
                    "activate" => {
                        if args.get("document_id").and_then(Value::as_str).is_none() {
                            return ToolCallReply::err(
                                "Invalid arguments for document:\n× Missing required argument \"document_id\"\n  → at document_id",
                            );
                        }
                        match self.activate_document(shell, &args) {
                            Ok(tab_id) => self.target_reply(
                                shell,
                                &tab_id,
                                None,
                                vec![("activated", Value::Bool(true))],
                            ),
                            Err(message) => ToolCallReply::err(message),
                        }
                    }
                    "recent" => ToolCallReply::ok(json!({
                        "files": Self::recent_files_json(shell),
                    })),
                    other => ToolCallReply::err(format!("Unknown document action: {other}")),
                }
            }
            "open_file" => {
                let Some(path) = args
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|p| !p.is_empty())
                else {
                    return ToolCallReply::err("Missing \"path\" in args");
                };
                match self.open_document(shell, path, session_ref) {
                    Ok(target) => ToolCallReply::ok(json!({
                        "opened": true,
                        "target": target,
                        "diagnostics": [],
                    })),
                    Err(message) => ToolCallReply::err(message),
                }
            }
            "new_document" => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|p| !p.is_empty());
                self.new_document(shell, path, session_id)
            }
            "save_file" => self.save_command(shell, asked()),
            "close_file" => self.close_document(shell, asked()),
            "activate_document" => match self.activate_document(shell, &args) {
                Ok(tab_id) => {
                    self.target_reply(shell, &tab_id, None, vec![("activated", Value::Bool(true))])
                }
                Err(message) => ToolCallReply::err(message),
            },
            "list_recent_files" => ToolCallReply::ok(json!({
                "files": Self::recent_files_json(shell),
            })),
            "get_settings" => ToolCallReply::ok(json!({
                "settings": shell.workspace.borrow().preferences.read_automation_settings(),
            })),
            "update_settings" => {
                let settings = match args.get("settings") {
                    None | Some(Value::Null) => Value::Object(Map::new()),
                    Some(value) => value.clone(),
                };
                let result = shell
                    .workspace
                    .borrow_mut()
                    .preferences
                    .update_automation_settings(&settings);
                match result {
                    Ok(_) => {
                        shell.workspace.borrow_mut().store_preferences();
                        shell.refresh_settings();
                        ToolCallReply::ok(json!({ "updated": settings }))
                    }
                    Err(message) => ToolCallReply::err(message),
                }
            }
            "agent_session_opened" => {
                if let Some(session) = read_agent_session(&Value::Object(args)) {
                    shell
                        .workspace
                        .borrow_mut()
                        .registry
                        .agent_session_opened(&session);
                }
                ToolCallReply::ok(Value::Null)
            }
            "agent_session_closed" => {
                if let Some(session) = args.get("session").and_then(Value::as_str) {
                    shell
                        .workspace
                        .borrow_mut()
                        .registry
                        .end_agent_session(session);
                }
                ToolCallReply::ok(Value::Null)
            }
            other => ToolCallReply::err(format!("Unported: {other}")),
        }
    }

    /// Executes one RPC/MCP request against the real window's `Shell` and open `App`s.
    pub fn handle_request(&mut self, shell: &mut Shell, req: ToolCallRequest) -> ToolCallReply {
        if let Some(refused) = shell.agent_calls(&req) {
            return refused;
        }
        // Nothing can wait for this answer, so what it needs is downloaded here.
        let _here = core_font_host::download_here();
        let mut reply = self.answer(shell, req);
        while let Some(writes) = self.writes.take() {
            shell.finish_saves_of(&writes.app);
            reply = self.go_on(shell, writes);
        }
        shell.agent_call_over();
        name_images_page(&mut reply);
        reply
    }

    /// [`Self::handle_request`] for a call that may wait: `None` when it lacks something, and is to run again with it.
    pub(crate) fn run_call(&mut self, shell: &mut Shell, call: &mut Call) -> Option<ToolCallReply> {
        if call.started {
            agents::resume_call(call.running.take());
        } else if !call.request.is_cancelled()
            && let Some(refused) = shell.agent_calls(&call.request)
        {
            return Some(refused);
        }
        call.started = true;
        if call.request.is_cancelled() {
            if asks_for_an_element(&call.request) {
                shell.browser_hub().webview().end_pick();
            }
            shell.agent_call_over();
            return Some(ToolCallReply::err("Request cancelled"));
        }
        let mut reply = if let Some(writes) = call.writes.take() {
            self.go_on(shell, writes)
        } else if can_run_again(&call.request)
            || asks_for_a_key(&call.request)
            || opens_a_file(&call.request)
            || asks_for_an_element(&call.request)
        {
            self.went_to = None;
            let held = later::hold(std::mem::take(&mut call.later));
            let reply = self.answer(shell, call.request.clone());
            call.later = held.end();
            if call.later.lacks() {
                call.running = agents::pause_call();
                if let Some((document, page)) = self.went_to.take() {
                    stay_with(&mut call.request, &document, &page);
                }
                return None;
            }
            reply
        } else {
            self.answer(shell, call.request.clone())
        };
        if let Some(writes) = self.writes.take() {
            call.writes = Some(writes);
            call.running = agents::pause_call();
            return None;
        }
        shell.agent_call_over();
        name_images_page(&mut reply);
        Some(reply)
    }

    fn answer(&mut self, shell: &mut Shell, req: ToolCallRequest) -> ToolCallReply {
        let command = req.command.clone();
        if command == "list_documents" {
            return self.list_documents_reply(shell);
        }
        if host_app_command_name(&command) {
            let args = req.args.as_object().cloned().unwrap_or_default();
            return self.handle_app_command(shell, &command, &args);
        }
        if command == "tool"
            && let Some(tool_name) = req.args.get("name").and_then(Value::as_str)
            && host_app_command_name(tool_name)
        {
            let mut raw_args = req
                .args
                .get("args")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            for key in ["document_id", "page_id", "agent"] {
                if let Some(val) = req.args.get(key) {
                    raw_args.insert(key.to_owned(), val.clone());
                }
            }
            return self.handle_app_command(shell, tool_name, &raw_args);
        }

        // Resolve the target document tab against the real Workspace registry.
        let mut route_args = req.args.as_object().cloned().unwrap_or_default();
        let updated = shell
            .workspace
            .borrow_mut()
            .registry
            .attach_caller_value(&Value::Object(route_args.clone()));
        if let Value::Object(map) = updated.0 {
            route_args = map;
        }
        let (session_id, cli_facing) = match route_args.get("agent").and_then(read_agent_session) {
            Some(agent) => (Some(agent.session), agent.client.as_deref() == Some("CLI")),
            None => (None, false),
        };
        // Callers without a name step through the history as one, as those of the command line do.
        let history_session = session_id.clone().unwrap_or_else(|| "anonymous".to_owned());
        let selection_only = pairdraw_mcp_host::shares_only_selection(&route_args);
        // The shared selection is the one in front, whatever the session worked on before.
        let session_id = session_id.filter(|_| !selection_only);
        let document_id =
            self.map_document_id(shell, route_args.get("document_id").and_then(Value::as_str));
        let page_id = route_args.get("page_id").and_then(Value::as_str);

        shell.workspace.borrow_mut().sync_tabs();
        let edits_document = request_edits_document(&req);
        let options = ResolveOptions {
            edit: edits_document,
            front_tab_id: None,
            session_id: session_id.clone(),
            document_command: None,
            names_node: call_names_node(&req),
            cli_facing,
            selection_only,
        };
        let before_tabs: HashSet<String> = shell
            .workspace
            .borrow()
            .registry
            .tabs()
            .iter()
            .map(|tab| tab.id.clone())
            .collect();
        // Not in the `match`: it would keep the workspace borrowed for the arms, and one reads it.
        let resolved = shell
            .workspace
            .borrow_mut()
            .registry
            .resolve_automation_target(document_id.as_deref(), page_id, &options);
        let resolved = match resolved {
            Ok(target) => target,
            Err(message) => {
                let created: Vec<String> = shell
                    .workspace
                    .borrow()
                    .registry
                    .tabs()
                    .iter()
                    .filter(|tab| !before_tabs.contains(&tab.id))
                    .map(|tab| tab.id.clone())
                    .collect();
                for tab_id in created {
                    shell.workspace.borrow_mut().remove_tab(&tab_id);
                }
                return ToolCallReply::err(pairdraw_mcp_host::name_as_asked(
                    message,
                    &route_args,
                    document_id.as_deref(),
                ));
            }
        };

        let target_tab_id = resolved.tab_id;
        let target_page_id = resolved.page_id;
        let target_page_name = resolved.page_name;
        let opened_for_call = resolved.opened_for_call;
        if !opened_for_call && !selection_only {
            self.went_to = Some((target_tab_id.clone(), target_page_id.clone()));
        }

        let keys = asks_for_a_key(&req).then(|| image_keys(shell, &req));
        let keys = keys.transpose().and_then(|keys| {
            crate::web_fonts::wait_for_catalogs();
            if later::lacks() {
                return Err(ToolCallReply::err(WAITS));
            }
            Ok(keys)
        });
        let keys = match keys {
            Ok(keys) => keys,
            Err(refused) => {
                if opened_for_call {
                    shell.workspace.borrow_mut().remove_tab(&target_tab_id);
                }
                return refused;
            }
        };
        let mut provisional_app = None;
        if opened_for_call {
            let mut ws = shell.workspace.borrow_mut();
            if ws.app_of(&target_tab_id).is_none() {
                match crate::App::blank(ws.canvas_size.0, ws.canvas_size.1, ws.theme) {
                    Ok(app) => {
                        provisional_app = Some(std::rc::Rc::new(std::cell::RefCell::new(app)));
                    }
                    Err(message) => {
                        ws.remove_tab(&target_tab_id);
                        return ToolCallReply::err(message);
                    }
                }
            }
        }
        let app_rc = match provisional_app
            .clone()
            .or_else(|| shell.workspace.borrow().app_of(&target_tab_id))
        {
            Some(app) => app,
            None => {
                if opened_for_call {
                    shell.workspace.borrow_mut().remove_tab(&target_tab_id);
                }
                return ToolCallReply::err(format!("Document \"{target_tab_id}\" not found"));
            }
        };

        // Run the exact transcript-tested pipeline via `swap_editor` (zero cloning).
        let placeholder_next = std::cell::Cell::new(0u32);
        let placeholder_ids: scene_graph::scene::IdGen = std::rc::Rc::new(std::cell::RefCell::new(
            move |_: &scene_graph::scene::Graph| {
                let id = placeholder_next.get();
                placeholder_next.set(id + 1);
                format!("mcp-placeholder:{id}")
            },
        ));
        let Ok(placeholder_graph) = scene_graph::scene::Graph::new(placeholder_ids) else {
            return ToolCallReply::err("Could not allocate MCP placeholder graph");
        };
        let Ok(placeholder_editor) = core_editor::Editor::new(&placeholder_graph) else {
            return ToolCallReply::err("Could not allocate MCP placeholder editor");
        };
        let reads_document = core_rpc::COMMANDS.contains(&command.as_str());
        let is_browser_tool = req.command == "tool"
            && req.args.get("name").and_then(Value::as_str) == Some("browser");
        let mut selection_changed = false;
        if !reads_document && let Err(error) = app_rc.borrow_mut().end_nudges() {
            return ToolCallReply::err(error);
        }
        let undo_before = crate::shell::agents::before_call(&mut app_rc.borrow_mut());
        let newest_before = app_rc.borrow().editor.undo.last_id();
        let call_result = if is_browser_tool {
            let edited_flag = Arc::new(AtomicBool::new(false));
            let mut target_json = self.target_json(shell, &target_tab_id);
            if !target_page_id.is_empty() && !target_page_id.starts_with("pending:") {
                target_json["pageId"] = Value::String(target_page_id.clone());
                target_json["pageName"] = Value::String(target_page_name.clone());
            }
            let mut session = HostCallSession::new();
            session.set_browser_app(Some(Box::new(crate::browser::DesktopBrowserApp)));
            let _guard = crate::browser::BrowserDispatchGuard::enter(
                crate::browser::ActiveBrowserDispatch {
                    app: std::rc::Rc::clone(&app_rc),
                    browser: shell.browser_hub(),
                    clipboard: std::rc::Rc::clone(&self.browser_clipboard),
                    target_json,
                    edited: Arc::clone(&edited_flag),
                },
            );
            let (_placeholder_editor, _placeholder_graph, mut res) =
                session.execute_owned(placeholder_editor, placeholder_graph, &req, None);
            if edited_flag.load(Ordering::Acquire) {
                res.edited = true;
                let mut app = app_rc.borrow_mut();
                app.mark_changed();
                app.dirty = true;
                let crate::App {
                    render,
                    document,
                    page_id,
                    ..
                } = &mut *app;
                let _ = render.prepare(document.graph(), page_id);
            }
            res
        } else if matches!(req.command.as_str(), "undo" | "redo") {
            step_history(
                &mut app_rc.borrow_mut(),
                &history_session,
                req.command == "redo",
            )
        } else if reads_document {
            let mut args = route_args.clone();
            args.remove("document_id");
            let page = scene_graph::types::JsString::from(target_page_id.as_str());
            read_document(
                &mut app_rc.borrow_mut(),
                &page,
                &req.command,
                &Value::Object(args),
            )
        } else {
            let mut app = app_rc.borrow_mut();
            // `preparePageNodes(target.pageId)`: a page not shown yet has no layers before.
            let target_page = scene_graph::types::JsString::from(target_page_id.as_str());
            if let Err(message) = app.prepare_page(&target_page) {
                return ToolCallReply::err(message);
            }
            let real_graph = app.document.swap_graph(placeholder_graph);
            let real_editor = std::mem::replace(&mut app.editor, placeholder_editor);
            let selected = real_editor.state.selected_ids.clone();
            let mut session = HostCallSession::new();
            if let Some(keys) = keys {
                let runtime = crate::media::build_image_ai_runtime(
                    &shell.workspace.borrow().storage,
                    keys,
                    Arc::clone(&shell.media_http),
                );
                session.set_image_ai_app(Some(Box::new(crate::media::DesktopImageAiApp::new(
                    runtime,
                ))));
            }
            let page_opt = if target_page_id.is_empty() || target_page_id.starts_with("pending:") {
                None
            } else {
                Some(target_page_id.as_str())
            };
            // `recordEdit`: what the tool changed is one step of the history the agent shares with
            // the person.
            // Undo leaves the document's comments alone but for the ones an agent wrote with
            // `notes`, which are steps of another kind.
            let label = pairdraw_mcp_host::write_call_label(&req);
            let writes_note = req.command == "tool"
                && req.args.get("name").and_then(Value::as_str) == Some("notes");
            let (note, label) = if writes_note {
                (label, None)
            } else {
                (None, label)
            };
            let note = note.map(|label| (label, real_graph.comment_threads()));
            let loose = Loose::of(&real_graph);
            let steps = real_editor.undo.changes();
            let step = label.map(|label| {
                let variables = real_graph.vars().clone();
                (label, variables, Recording::start(&real_graph))
            });
            let (mut real_editor, mut real_graph, mut res) =
                session.execute_owned(real_editor, real_graph, &req, page_opt);
            if let Some((label, variables, recording)) = step {
                let change = recording.finish(&real_graph);
                // `rollbackOnThrow`: an agent that hears of a failure finds the document as it was.
                let failed = pairdraw_mcp_host::reply_call_failed(&res.reply);
                if failed || later::lacks() {
                    if let Err(error) = real_editor.take_back(&mut real_graph, &change, variables) {
                        eprintln!("A call was not taken back: {error}");
                    }
                    if failed {
                        res.edited = false;
                        if selected != real_editor.state.selected_ids {
                            real_editor.set_selected_ids(selected.clone());
                        }
                    }
                } else {
                    real_editor.push_recorded_edit(&mut real_graph, &label, change, variables);
                }
            }
            if later::lacks() {
                if selected != real_editor.state.selected_ids {
                    real_editor.set_selected_ids(selected);
                }
                real_editor.state.current_page_id.clone_from(&app.page_id);
                app.editor = real_editor;
                let _ = app.document.swap_graph(real_graph);
                drop(app);
                if opened_for_call {
                    shell.workspace.borrow_mut().remove_tab(&target_tab_id);
                }
                return ToolCallReply::err(WAITS);
            }
            // Drawing the document asks for its fonts, and the call must not run once more for one of them.
            later::settle();
            if let Some((label, before)) = note {
                real_editor.push_comment_edit(&mut real_graph, &label, before);
            }
            selection_changed = selected != real_editor.state.selected_ids;
            let undoable = real_editor.undo.changes() != steps
                && (writes_note || loose == Loose::of(&real_graph));
            app.editor = real_editor;
            let _ = app.document.swap_graph(real_graph);
            if res.page_changed {
                // The call only names the page: going there keeps the view of the one it leaves.
                let app = &mut *app;
                let left = app.page_id.clone();
                let page = std::mem::replace(&mut app.editor.state.current_page_id, left);
                if let Err(error) = app.switch_page(&page) {
                    res.reply = ToolCallReply::err(error);
                }
            }
            if res.edited {
                app.catch_up();
                // It may have deleted the page in front.
                app.follow_page();
                if undoable {
                    app.mark_stepped();
                } else {
                    app.mark_changed();
                }
                app.dirty = true;
                let crate::App {
                    render,
                    document,
                    page_id,
                    ..
                } = &mut *app;
                let _ = render.prepare(document.graph(), page_id);
            }
            res
        };

        if later::lacks() {
            if opened_for_call {
                shell.workspace.borrow_mut().remove_tab(&target_tab_id);
            }
            return ToolCallReply::err(WAITS);
        }
        if !matches!(req.command.as_str(), "undo" | "redo") {
            let app = &mut *app_rc.borrow_mut();
            app.agents
                .history
                .made(&history_session, &app.editor, newest_before);
        }
        let failed = pairdraw_mcp_host::reply_call_failed(&call_result.reply);
        shell.agent_worked(&app_rc, &target_tab_id, &call_result.reply, undo_before);
        if opened_for_call && failed {
            shell.workspace.borrow_mut().remove_tab(&target_tab_id);
            shell.refresh_after_mcp_change();
            return call_result.reply;
        }
        if let Some(app) = provisional_app {
            shell.workspace.borrow_mut().attach_app(&target_tab_id, app);
        }
        if let Some(session) = session_id.as_deref()
            && edits_document
            && !failed
        {
            shell
                .workspace
                .borrow_mut()
                .registry
                .remember_session_document(session, &target_tab_id, opened_for_call);
        }
        if opened_for_call {
            self.display_of(&target_tab_id);
        }
        let mut reply = call_result.reply;
        // `responseWithTarget`: Home and a New file tab are not documents, so a read there names
        // no target.
        let read_a_document = reads_document
            && shell
                .workspace
                .borrow()
                .registry
                .get_tab(&target_tab_id)
                .is_some_and(|tab| tab.is_document());
        if reply.ok && (req.command == "undo" || req.command == "redo" || read_a_document) {
            let mut target = self.target_json(shell, &target_tab_id);
            if !target_page_id.is_empty() {
                target["pageId"] = Value::String(target_page_id);
                target["pageName"] = Value::String(target_page_name);
            }
            reply.target = Some(target);
        }
        if call_result.edited || call_result.page_changed || opened_for_call || selection_changed {
            shell.refresh_after_mcp_change();
        }
        reply
    }
}
