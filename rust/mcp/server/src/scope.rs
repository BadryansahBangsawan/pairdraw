use pairdraw_mcp_manifest::policy::{
    ToolScope, is_selection_scope_action, is_selection_scope_tool,
};
use serde_json::Value;

use crate::host::ToolCallReply;

const SELECTION_SCOPE_COMMANDS: &[&str] = &["agent_session_closed"];

fn tool_name_from_args(args: &Value) -> Option<&str> {
    args.as_object()?.get("name")?.as_str()
}

fn action_from_args(args: &Value) -> Option<&str> {
    let inner = args.as_object()?.get("args")?.as_object()?;
    inner
        .get("action")
        .or_else(|| inner.get("view"))
        .or_else(|| inner.get("format"))
        .and_then(Value::as_str)
}

/// Enforce selection scope on an incoming `/rpc` request, matching `packages/mcp/src/tool/scope.ts`.
/// Returns `Ok(scoped_args)` if allowed, or `Err(ToolCallReply)` if refused.
pub fn enforce_rpc_scope(
    command: &str,
    args: Value,
    scope: ToolScope,
) -> Result<Value, Box<ToolCallReply>> {
    if scope == ToolScope::Document {
        return Ok(args);
    }
    if SELECTION_SCOPE_COMMANDS.contains(&command) {
        return Ok(args);
    }
    let name = if command == "tool" {
        tool_name_from_args(&args)
    } else {
        None
    };
    let allowed = match name {
        Some(n) => {
            is_selection_scope_tool(n) && is_selection_scope_action(n, action_from_args(&args))
        }
        None => false,
    };
    if !allowed {
        let label = name.unwrap_or(command);
        return Err(Box::new(ToolCallReply::err(format!(
            "{label} is unavailable while Pairdraw shares only the selection with MCP clients"
        ))));
    }
    let mut obj = args.as_object().cloned().unwrap_or_default();
    obj.insert("scope".to_owned(), Value::String(scope.as_str().to_owned()));
    Ok(Value::Object(obj))
}
