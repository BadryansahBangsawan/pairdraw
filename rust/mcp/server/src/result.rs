use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::Value;

use crate::jsjson;

pub const MAX_RESULT_BYTES: usize = 900_000;

pub fn result_too_large_message(kind: &str, bytes: usize, hint: &str) -> String {
    let kb = ((bytes as f64) / 1024.0).round() as u64;
    let limit_kb = ((MAX_RESULT_BYTES as f64) / 1024.0).round() as u64;
    format!("{kind} is too large ({kb}KB, limit {limit_kb}KB). {hint}")
}

/// Build a success `CallToolResult` with `is_error: None` (matching TS SDK, which omits `isError`).
pub fn ok_text(text: String) -> CallToolResult {
    let mut res = CallToolResult::success(vec![ContentBlock::text(text)]);
    res.is_error = None;
    res.result_type = None;
    res
}

/// Pretty-print JSON data matching `packages/mcp/src/result.ts:ok`.
pub fn ok_json(data: &Value, tool_name: Option<&str>) -> CallToolResult {
    let text = jsjson::pretty(data);
    let bytes = text.len();
    if bytes > MAX_RESULT_BYTES {
        let kind = match tool_name {
            Some(name) => format!("Result from \"{name}\""),
            None => "Result".to_owned(),
        };
        return fail_message(&result_too_large_message(
            &kind,
            bytes,
            "Narrow the request with depth/root_id/node_types, get_node, or find_nodes.",
        ));
    }
    ok_text(text)
}

/// Build an image result matching `packages/mcp/src/result.ts:imageResult`.
pub fn image_result(data: String, mime_type: String, summary: String) -> CallToolResult {
    let mut res = CallToolResult::success(vec![
        ContentBlock::text(summary),
        ContentBlock::image(data, mime_type),
    ]);
    res.is_error = None;
    res.result_type = None;
    res
}

/// Build an error `CallToolResult` matching `packages/mcp/src/result.ts:fail`:
/// `{"error":"<msg>"}` with `isError: true`.
pub fn fail_message(msg: &str) -> CallToolResult {
    let mut obj = serde_json::Map::new();
    obj.insert("error".to_owned(), Value::String(msg.to_owned()));
    let mut res = CallToolResult::error(vec![ContentBlock::text(jsjson::compact(&Value::Object(
        obj,
    )))]);
    res.is_error = Some(true);
    res.result_type = None;
    res
}

/// Build an argument-error `CallToolResult` (raw text, NOT wrapped in `{"error":...}`),
/// matching `packages/mcp/src/tool/registration.ts:163-166`.
pub fn fail_raw_text(msg: &str) -> CallToolResult {
    let mut res = CallToolResult::error(vec![ContentBlock::text(msg.to_owned())]);
    res.is_error = Some(true);
    res.result_type = None;
    res
}
