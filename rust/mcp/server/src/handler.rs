use std::borrow::Cow;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, GetPromptRequestParams,
    GetPromptResponse, GetPromptResult, Implementation, InitializeRequestParams, InitializeResult,
    ListPromptsResult, ListResourcesResult, ListToolsResult, PaginatedRequestParams, Prompt,
    PromptArgument, PromptMessage, PromptsCapability, ProtocolVersion, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, Resource, ResourceContents, ResourcesCapability,
    Role, ServerCapabilities, ServerConfig, Tool, ToolsCapability,
};
use rmcp::service::{RequestContext, RoleServer};
use serde_json::{Map, Value};

use pairdraw_mcp_manifest::policy::{
    SELECTION_SCOPE_FILE_OUTPUT_ERROR, ToolPolicy, ToolScope, is_selection_scope_call,
};
use pairdraw_mcp_manifest::skill::{
    AgentKind, SKILL_FILE_PATHS, SKILL_MIME_TYPE, SKILL_NAME, SKILL_PROMPT_NAME, codegen_prompt,
    find_skill_file, skill_files, skill_resource_uri,
};
use pairdraw_mcp_manifest::{
    MCP_VERSION, instructions_for_policy, list_tools_for_policy, negotiate_protocol_version,
};

use crate::host::{BRIDGE_RPC_TIMEOUT, TimedHost, ToolCallReply, ToolCallRequest, ToolHost};
use crate::jsjson;
use crate::output::{
    NO_ROOT_FILE_OUTPUT_ERROR, resolve_safe_path, write_tool_output, writes_file_output,
};
use crate::result::{
    MAX_RESULT_BYTES, fail_message, fail_raw_text, image_result, ok_json, ok_text,
    result_too_large_message,
};
use crate::session_events::SessionEvents;

/// Abstraction over how `PairdrawMcpHandler` executes an `/rpc` command:
/// in-app server dispatches to `ToolHost`; `pairdraw-mcp` stdio POSTs to `/rpc`.
pub trait RpcCaller: Send + Sync + 'static {
    fn call_rpc(
        &self,
        command: String,
        args: Value,
        cancelled: Arc<AtomicBool>,
    ) -> Pin<Box<dyn Future<Output = Result<ToolCallReply, String>> + Send + '_>>;
}

/// `RpcCaller` backed directly by an in-process `ToolHost`.
pub struct HostRpcCaller {
    host: Arc<TimedHost>,
}

impl HostRpcCaller {
    /// Calls a host by itself, with the bridge's own deadline.
    pub fn new(host: Arc<dyn ToolHost>) -> Self {
        Self::timed(Arc::new(TimedHost::new(
            host,
            BRIDGE_RPC_TIMEOUT,
            BRIDGE_RPC_TIMEOUT,
        )))
    }

    pub fn timed(host: Arc<TimedHost>) -> Self {
        Self { host }
    }
}

impl RpcCaller for HostRpcCaller {
    fn call_rpc(
        &self,
        command: String,
        args: Value,
        cancelled: Arc<AtomicBool>,
    ) -> Pin<Box<dyn Future<Output = Result<ToolCallReply, String>> + Send + '_>> {
        Box::pin(self.host.call(ToolCallRequest {
            command,
            args,
            cancelled,
        }))
    }
}

#[derive(Clone)]
pub struct PairdrawMcpHandler {
    policy: ToolPolicy,
    mcp_root: Option<String>,
    agent_session_id: String,
    agent_kind: AgentKind,
    caller: Arc<dyn RpcCaller>,
    client_name: Arc<RwLock<Option<String>>>,
    events: Arc<SessionEvents>,
}

impl PairdrawMcpHandler {
    pub fn new(
        policy: ToolPolicy,
        mcp_root: Option<String>,
        agent_session_id: String,
        agent_kind: AgentKind,
        caller: Arc<dyn RpcCaller>,
    ) -> Self {
        let events = SessionEvents::new(agent_session_id.clone(), Arc::clone(&caller));
        Self {
            events: Arc::new(events),
            policy,
            mcp_root,
            agent_session_id,
            agent_kind,
            caller,
            client_name: Arc::new(RwLock::new(None)),
        }
    }

    /// What the app hears of this session's start and end.
    pub fn events(&self) -> Arc<SessionEvents> {
        Arc::clone(&self.events)
    }

    fn filesystem_enabled(&self) -> bool {
        self.mcp_root.is_some()
    }

    fn enabled_tools(&self) -> Vec<Value> {
        list_tools_for_policy(&self.policy, self.filesystem_enabled())
    }

    fn is_tool_enabled(&self, name: &str) -> bool {
        self.enabled_tools()
            .iter()
            .any(|t| t.get("name").and_then(Value::as_str) == Some(name))
    }

    fn agent_object(&self) -> Value {
        let mut obj = Map::new();
        obj.insert(
            "session".to_owned(),
            Value::String(self.agent_session_id.clone()),
        );
        obj.insert(
            "kind".to_owned(),
            Value::String(self.agent_kind.as_str().to_owned()),
        );
        if let Ok(guard) = self.client_name.read()
            && let Some(ref client) = *guard
        {
            obj.insert("client".to_owned(), Value::String(client.clone()));
        }
        Value::Object(obj)
    }

    fn split_automation_target(
        args: &Map<String, Value>,
    ) -> (Map<String, Value>, Map<String, Value>) {
        let mut target = Map::new();
        let mut rest = Map::new();
        for (k, v) in args {
            if k == "document_id" || k == "page_id" {
                if !v.is_null() {
                    target.insert(k.clone(), v.clone());
                }
            } else {
                rest.insert(k.clone(), v.clone());
            }
        }
        (target, rest)
    }

    fn handle_read_skill(args: &Map<String, Value>) -> CallToolResult {
        if let Some(unknown) = args.keys().find(|k| k.as_str() != "path") {
            return fail_raw_text(&format!(
                "Invalid arguments for read_skill:\n× Unknown argument \"{unknown}\". Accepted: path\n  → at {unknown}"
            ));
        }
        let path = match args.get("path") {
            None => "SKILL.md",
            Some(Value::String(s)) => s.as_str(),
            Some(other) => {
                let received = jsjson::compact(other);
                return fail_raw_text(&format!(
                    "Invalid arguments for read_skill:\n× Invalid value {received} for argument \"path\". Accepted: \"SKILL.md\", \"references/design-authoring.md\"\n  → at path"
                ));
            }
        };
        let Some(file) = find_skill_file(path) else {
            let received = jsjson::compact(&Value::String(path.to_owned()));
            return fail_raw_text(&format!(
                "Invalid arguments for read_skill:\n× Invalid value {received} for argument \"path\". Accepted: \"SKILL.md\", \"references/design-authoring.md\"\n  → at path"
            ));
        };
        ok_text(file.text.to_owned())
    }

    fn handle_get_codegen_prompt(args: &Map<String, Value>) -> CallToolResult {
        if let Some(unknown) = args.keys().next() {
            return fail_raw_text(&format!(
                "Invalid arguments for get_codegen_prompt:\n× Unknown argument \"{unknown}\"\n  → at {unknown}"
            ));
        }
        let mut obj = Map::new();
        obj.insert("prompt".to_owned(), Value::String(codegen_prompt()));
        ok_json(&Value::Object(obj), Some("get_codegen_prompt"))
    }
}

fn supported_rmcp_versions() -> Vec<ProtocolVersion> {
    let mut versions = vec![
        ProtocolVersion::V_2025_11_25,
        ProtocolVersion::V_2025_06_18,
        ProtocolVersion::V_2025_03_26,
        ProtocolVersion::V_2024_11_05,
    ];
    if let Ok(v2024_10_07) = serde_json::from_str::<ProtocolVersion>("\"2024-10-07\"") {
        versions.push(v2024_10_07);
    }
    versions
}

fn value_to_rmcp_tool(val: Value) -> Result<Tool, McpError> {
    serde_json::from_value::<Tool>(val)
        .map_err(|e| McpError::internal_error(format!("Invalid tool manifest entry: {e}"), None))
}

impl ServerHandler for PairdrawMcpHandler {
    fn get_info(&self) -> ServerConfig {
        let mut tools_cap = ToolsCapability::default();
        tools_cap.list_changed = Some(true);
        let mut resources_cap = ResourcesCapability::default();
        resources_cap.list_changed = Some(true);
        let mut prompts_cap = PromptsCapability::default();
        prompts_cap.list_changed = Some(true);

        let mut capabilities = ServerCapabilities::default();
        capabilities.tools = Some(tools_cap);
        capabilities.resources = Some(resources_cap);
        capabilities.prompts = Some(prompts_cap);

        let mut server_info = Implementation::default();
        server_info.name = "pairdraw".to_owned();
        server_info.version = MCP_VERSION.to_owned();

        let instructions =
            instructions_for_policy(&self.policy, self.filesystem_enabled(), self.agent_kind);

        let mut info = InitializeResult::new(capabilities);
        info.protocol_version = ProtocolVersion::V_2025_11_25;
        info.server_info = server_info;
        info.instructions = Some(instructions);
        info
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(supported_rmcp_versions())
    }

    async fn initialize(
        &self,
        request: InitializeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, McpError> {
        if let Ok(mut guard) = self.client_name.write() {
            *guard = Some(request.client_info.name.clone());
        }
        self.events.opened(self.agent_object());
        context.peer.set_peer_info(request.clone());
        let negotiated = negotiate_protocol_version(request.protocol_version.as_str());
        let mut info = self.get_info();
        if let Ok(pv) = serde_json::from_str::<ProtocolVersion>(&format!("\"{negotiated}\"")) {
            info.protocol_version = pv;
        }
        Ok(info)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let tools = self
            .enabled_tools()
            .into_iter()
            .map(value_to_rmcp_tool)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        let resources = skill_files()
            .into_iter()
            .map(|f| {
                let mut res = Resource::new(
                    skill_resource_uri(f.path),
                    format!("{SKILL_NAME}/{}", f.path),
                );
                res.title = Some(f.title.to_owned());
                res.description = Some(f.description.to_owned());
                res.mime_type = Some(SKILL_MIME_TYPE.to_owned());
                res
            })
            .collect();
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        for f in skill_files() {
            if skill_resource_uri(f.path) == request.uri {
                return Ok(ReadResourceResult::new(vec![
                    ResourceContents::text(f.text, request.uri).with_mime_type(SKILL_MIME_TYPE),
                ])
                .into());
            }
        }
        Err(McpError::resource_not_found(
            format!("Resource {} not found", request.uri),
            None,
        ))
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, McpError> {
        let mut task_arg = PromptArgument::new("task");
        task_arg.description =
            Some("What to design or change, such as \"a pricing page\"".to_owned());
        task_arg.required = Some(false);
        let prompt = Prompt::new(
            SKILL_PROMPT_NAME,
            Some("Load the Pairdraw skill and design authoring reference, optionally with a design task."),
            Some(vec![task_arg]),
        )
        .with_title("Design with Pairdraw");
        Ok(ListPromptsResult::with_all_items(vec![prompt]))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, McpError> {
        if request.name != SKILL_PROMPT_NAME {
            return Err(McpError::invalid_params(
                format!("Prompt {} not found", request.name),
                None,
            ));
        }
        let task = request
            .arguments
            .as_ref()
            .and_then(|a| a.get("task"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let files = skill_files();
        let file_map: HashMap<&str, _> = files.iter().map(|f| (f.path, *f)).collect();
        let mut messages = Vec::with_capacity(SKILL_FILE_PATHS.len() + 1);
        for path in SKILL_FILE_PATHS {
            if let Some(f) = file_map.get(path) {
                messages.push(PromptMessage::new_text(
                    Role::User,
                    format!("<!-- {SKILL_NAME}/{} -->\n\n{}", f.path, f.text),
                ));
            }
        }
        let task_text = match task {
            Some(req) => format!("Follow the Pairdraw skill above and use the pairdraw tools for this task: {req}"),
            None => "Follow the Pairdraw skill above whenever you use the pairdraw tools in this conversation.".to_owned(),
        };
        messages.push(PromptMessage::new_text(Role::User, task_text));

        let mut res = GetPromptResult::new(messages);
        res.description = Some(files[0].description.to_owned());
        Ok(res.into())
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.as_ref();
        if !self.is_tool_enabled(name) {
            return Err(McpError::invalid_params(
                format!("Tool {name} not found"),
                None,
            ));
        }
        let args = request.arguments.unwrap_or_default();

        if self.policy.scope == ToolScope::Selection && !is_selection_scope_call(name, &args) {
            return Ok(fail_message(&format!(
                "{name} is unavailable while Pairdraw shares only the selection with MCP clients"
            ))
            .into());
        }

        if name == "read_skill" {
            return Ok(Self::handle_read_skill(&args).into());
        }
        if name == "get_codegen_prompt" {
            return Ok(Self::handle_get_codegen_prompt(&args).into());
        }

        // The TS MCP layer validates every call against its registered schema before it reaches
        // the app, so a bad call is refused the same way with the app open or closed.
        if let Some(tool) = self
            .enabled_tools()
            .into_iter()
            .find(|t| t.get("name").and_then(Value::as_str) == Some(name))
            && let Some(schema) = tool.get("inputSchema")
            && let Err(message) = crate::args::validate_tool_args(name, schema, &args)
                .and_then(|()| crate::args::check_action_args(name, schema, &args))
        {
            return Ok(fail_raw_text(&message).into());
        }

        if name == app_presence::tools::ASK_TOOL {
            return Ok(
                crate::ask::call(&*self.caller, self.agent_object(), &args, &context)
                    .await
                    .into(),
            );
        }

        // `history` is the app's undo/redo: the shim sends the action as the command, not a tool.
        if name == "history" {
            let action = args
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let (target_args, _rest) = Self::split_automation_target(&args);
            // The host resolves the target against its registry and refuses an unknown document.
            let mut rpc_args = target_args;
            rpc_args.insert("agent".to_owned(), self.agent_object());
            let cancelled = Arc::new(AtomicBool::new(false));
            let cancel_flag = Arc::clone(&cancelled);
            let ct = context.ct.clone();
            let cancel_watcher = tokio::spawn(async move {
                ct.cancelled().await;
                cancel_flag.store(true, Ordering::Relaxed);
            });
            let reply_res = self
                .caller
                .call_rpc(action, Value::Object(rpc_args), cancelled)
                .await;
            cancel_watcher.abort();
            let reply = match reply_res {
                Ok(r) => r,
                Err(msg) => return Ok(fail_message(&msg).into()),
            };
            if !reply.ok {
                let msg = reply.error.as_deref().unwrap_or("Unknown tool error");
                return Ok(fail_message(msg).into());
            }
            let mut body = match reply.result {
                Some(Value::Object(map)) => map,
                _ => Map::new(),
            };
            if let Some(target) = reply.target {
                body.insert("target".to_owned(), target);
            }
            return Ok(ok_json(&Value::Object(body), Some(name)).into());
        }

        let (target, mut tool_args) = Self::split_automation_target(&args);
        let file_path = if writes_file_output(name) {
            tool_args
                .get("path")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        } else {
            None
        };

        if self.policy.scope == ToolScope::Selection && file_path.is_some() {
            return Ok(fail_message(SELECTION_SCOPE_FILE_OUTPUT_ERROR).into());
        }
        if file_path.is_some() && self.mcp_root.is_none() {
            return Ok(fail_message(NO_ROOT_FILE_OUTPUT_ERROR).into());
        }

        // Pre-validate root-confined paths for document/file-management calls before hitting /rpc,
        // matching TS `save_file`/`open_file`/`new_document` behavior when app is absent.
        let is_doc_path_op = matches!(name, "save_file" | "open_file" | "new_document")
            || (name == "document"
                && matches!(
                    tool_args.get("action").and_then(Value::as_str),
                    Some("save" | "open" | "new")
                ));
        if is_doc_path_op
            && let Some(p) = tool_args
                .get("path")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        {
            match self.mcp_root.as_deref() {
                Some(root) => match resolve_safe_path(&p, root) {
                    Ok(safe) => {
                        tool_args.insert(
                            "path".to_owned(),
                            Value::String(safe.real_path.to_string_lossy().into_owned()),
                        );
                    }
                    Err(err) => return Ok(fail_message(&err).into()),
                },
                None => {
                    return Ok(fail_message(NO_ROOT_FILE_OUTPUT_ERROR).into());
                }
            }
        }

        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::clone(&cancelled);
        let ct = context.ct.clone();
        let cancel_watcher = tokio::spawn(async move {
            ct.cancelled().await;
            cancel_flag.store(true, Ordering::Relaxed);
        });

        let (command, rpc_args) = if name == "list_documents" && target.is_empty() {
            let mut obj = Map::new();
            obj.insert("agent".to_owned(), self.agent_object());
            ("list_documents".to_owned(), Value::Object(obj))
        } else {
            let mut obj = target;
            obj.insert("name".to_owned(), Value::String(name.to_owned()));
            obj.insert("args".to_owned(), Value::Object(tool_args));
            obj.insert("agent".to_owned(), self.agent_object());
            if self.policy.scope == ToolScope::Selection {
                obj.insert(
                    "scope".to_owned(),
                    Value::String(self.policy.scope.as_str().to_owned()),
                );
            }
            ("tool".to_owned(), Value::Object(obj))
        };

        let reply_res = self.caller.call_rpc(command, rpc_args, cancelled).await;
        cancel_watcher.abort();

        let reply = match reply_res {
            Ok(r) => r,
            Err(msg) => return Ok(fail_message(&msg).into()),
        };

        if !reply.ok {
            let msg = reply.error.as_deref().unwrap_or("Unknown tool error");
            if msg.starts_with("Invalid arguments for ") {
                return Ok(fail_raw_text(msg).into());
            }
            return Ok(fail_message(msg).into());
        }

        let result_val = reply.result.unwrap_or_else(|| Value::Object(Map::new()));

        if name == "browser" && args.get("action").and_then(Value::as_str) == Some("screenshot") {
            let kind = args.get("kind").and_then(Value::as_str).unwrap_or("");
            return Ok(browser_png_result(&result_val, kind).into());
        }

        if name == "document"
            && args.get("action").and_then(Value::as_str) == Some("recent")
            && let Some(root) = self.mcp_root.as_deref()
        {
            return Ok(ok_json(&files_inside_root(result_val, root), Some(name)).into());
        }

        if let (Some(fp), Some(root)) = (file_path.as_deref(), self.mcp_root.as_deref()) {
            match write_tool_output(name, &result_val, fp, root) {
                Ok(Some(res)) => return Ok(res.into()),
                Ok(None) => {
                    return Ok(fail_message(&format!(
                        "\"{name}\" returned no data to write to \"{fp}\"."
                    ))
                    .into());
                }
                Err(err) => return Ok(fail_message(&err).into()),
            }
        }

        if let Some(obj) = result_val.as_object()
            && let (Some(Value::String(b64)), Some(Value::String(mime))) =
                (obj.get("base64"), obj.get("mimeType"))
            && mime.starts_with("image/")
        {
            let bytes = b64.len();
            if bytes > MAX_RESULT_BYTES {
                return Ok(fail_message(&result_too_large_message(
                    &format!("Image from \"{name}\""),
                    bytes,
                    "Export a smaller region or lower the scale/resolution.",
                ))
                .into());
            }
            let mut facts = Map::new();
            for (k, v) in obj {
                if k != "base64" {
                    facts.insert(k.clone(), v.clone());
                }
            }
            let summary = format!(
                "Image from \"{name}\": {}",
                jsjson::compact(&Value::Object(facts))
            );
            return Ok(image_result(b64.clone(), mime.clone(), summary).into());
        }

        Ok(ok_json(&result_val, Some(name)).into())
    }
}

/// The app's recent files that `document(action: "open")` could reach.
fn files_inside_root(mut result: Value, root: &str) -> Value {
    if let Some(files) = result.get_mut("files").and_then(Value::as_array_mut) {
        files.retain(|file| {
            file.get("path")
                .and_then(Value::as_str)
                .is_some_and(|path| resolve_safe_path(path, root).is_ok())
        });
    }
    result
}

/// `decodedBase64Bytes` (`rust/parity/mcp/shim.ts`): the decoded byte length from the encoded
/// string's length and padding.
fn decoded_base64_bytes(base64: &str) -> f64 {
    let padding = if base64.ends_with("==") {
        2.0
    } else if base64.ends_with('=') {
        1.0
    } else {
        0.0
    };
    let len = ((base64.len() as f64 * 3.0) / 4.0).floor();
    (len - padding).max(0.0)
}

/// `browserPngResult` (`rust/parity/mcp/shim.ts`): the browser screenshot image result with its
/// own summary and size-error message.
fn browser_png_result(result: &Value, kind: &str) -> CallToolResult {
    let Some(obj) = result.as_object() else {
        return fail_message("The page returned no picture");
    };
    let (Some(Value::String(base64)), Some(Value::String(mime))) =
        (obj.get("base64"), obj.get("mimeType"))
    else {
        return fail_message("The page returned no picture");
    };
    if mime != "image/png" {
        return fail_message("The page returned no picture");
    }
    let bytes = base64.len();
    if bytes > MAX_RESULT_BYTES {
        return fail_message(&result_too_large_message(
            "Image from \"browser_screenshot\"",
            bytes,
            "Screenshot the view, or one element, instead of the whole page.",
        ));
    }
    let kb = (decoded_base64_bytes(base64) / 1024.0).ceil() as u64;
    let summary =
        format!("Screenshot of the {kind} page from \"browser_screenshot\" ({kb} KB, image/png).");
    image_result(base64.clone(), mime.clone(), summary)
}
