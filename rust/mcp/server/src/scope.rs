use pairdraw_mcp_manifest::policy::{ToolScope, is_selection_scope_call};
use serde_json::{Map, Value};

use crate::host::ToolCallReply;

const SELECTION_SCOPE_COMMANDS: &[&str] = &["agent_session_closed"];

fn tool_name_from_args(args: &Value) -> Option<&str> {
    args.as_object()?.get("name")?.as_str()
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
            let empty = Map::new();
            let tool_args = args.get("args").and_then(Value::as_object);
            is_selection_scope_call(n, tool_args.unwrap_or(&empty))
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
