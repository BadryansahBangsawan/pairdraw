//! Port of `src/app/automation/bridge/selection-scope.ts`: a server that shares only the
//! selection marks its calls, and they stay inside the selected layers.

use pairdraw_mcp_manifest::policy::{SELECTION_SCOPE_FILE_OUTPUT_ERROR, is_selection_scope_call};
use pairdraw_mcp_server::ToolCallRequest;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Map, Value};

/// Whether the MCP server marked this call's arguments as limited to the selection.
pub fn shares_only_selection(args: &Map<String, Value>) -> bool {
    args.get("scope").and_then(Value::as_str) == Some("selection")
}

/// `SELECTION_SCOPE_TOOLS`: the TS tool behind a call, with the arguments that name its nodes.
fn scoped_tool(
    name: &str,
    args: &Map<String, Value>,
) -> Option<(&'static str, &'static [&'static str])> {
    if !is_selection_scope_call(name, args) {
        return None;
    }
    match name {
        "selection" | "get_selection" => Some(("get_selection", &[])),
        "get_node" => Some(("get_node", &["id"])),
        "get_code" | "get_css" => Some(("get_css", &["id", "ids"])),
        "get_page_tree" => Some(("get_page_tree", &["root_id"])),
        "describe" => Some(("describe", &["id", "ids"])),
        "export_image" => Some(("export_image", &["ids"])),
        _ => None,
    }
}

fn named_ids(value: Option<&Value>) -> Vec<&str> {
    match value {
        Some(Value::String(id)) => vec![id],
        Some(Value::Array(ids)) => ids.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// `limitToSelection`: every node the call names must be a selected layer or inside one, and
/// `describe` and `export_image` read the selection when they name none.
pub fn limit_to_selection(
    graph: &Graph,
    selected: &[JsString],
    current_page: Option<&str>,
    req: &ToolCallRequest,
) -> Result<ToolCallRequest, String> {
    let name = req
        .args
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let empty = Map::new();
    let args = req
        .args
        .get("args")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let Some((tool, fields)) = scoped_tool(name, args) else {
        return Err(format!(
            "{name} is unavailable while Pairdraw shares only the selection"
        ));
    };
    if args.contains_key("path") {
        return Err(SELECTION_SCOPE_FILE_OUTPUT_ERROR.to_owned());
    }
    if let Some(page) = args.get("page_id").and_then(Value::as_str)
        && !page.is_empty()
        && Some(page) != current_page
    {
        return Err(format!(
            "Page \"{page}\" is outside the selection Pairdraw shares; omit page_id"
        ));
    }
    if selected.is_empty() {
        return Err(
            "Nothing is selected in Pairdraw. Ask the user to select the layers to use.".to_owned(),
        );
    }
    let ids: Vec<&str> = fields
        .iter()
        .flat_map(|field| named_ids(args.get(*field)))
        .collect();
    for id in &ids {
        let node = JsString::from(*id);
        if !selected.iter().any(|root| graph.is_descendant(&node, root)) {
            return Err(format!(
                "{id} is outside the selection Pairdraw shares; use get_selection"
            ));
        }
    }
    if !ids.is_empty() || fields.is_empty() {
        return Ok(req.clone());
    }
    if !matches!(tool, "describe" | "export_image") {
        return Err(format!(
            "{tool} needs {}: a node from get_selection",
            fields.join(" or ")
        ));
    }
    let mut args = args.clone();
    args.insert(
        "ids".to_owned(),
        selected
            .iter()
            .map(|id| Value::String(id.spelled()))
            .collect(),
    );
    let mut limited = req.clone();
    if let Some(call) = limited.args.as_object_mut() {
        call.insert("args".to_owned(), Value::Object(args));
    }
    Ok(limited)
}
