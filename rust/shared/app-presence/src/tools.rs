//! What a tool call means for presence: the work it does and the layers it touches.
//!
//! One table for every tool of the MCP manifest. `tests/tools.rs` reads the manifest and fails
//! when a tool, or an action of one, is missing here.

use serde_json::{Map, Value};

/// The work of a call, as the agent's label says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Reads,
    Draws,
    /// Writes text, variables or design rules.
    Writes,
    /// Reads the rules and styles it is going to design by.
    Plans,
    /// Puts a picture in the document.
    Places,
    /// Waits for the person.
    Asks,
}

/// Where the ids of the layers a call touches are found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layers {
    /// It touches no layer.
    None,
    /// In its arguments.
    Named,
    /// In its result.
    Made,
    /// In its arguments, then its result.
    NamedAndMade,
}

/// The tool that asks the person.
pub const ASK_TOOL: &str = "ask_person";

/// Fields that name layers in arguments and results (`NODE_ID_FIELDS`).
const ID_FIELDS: [&str; 7] = [
    "id",
    "ids",
    "node_id",
    "node_ids",
    "parent_id",
    "root_id",
    "target_id",
];
/// Lists whose entries name layers by `id`; `operations` are those of `batch_update`.
const LIST_FIELDS: [&str; 4] = ["results", "selection", "nodes", "operations"];
/// More than this many layers say nothing a pointer could show.
const MAX_LAYERS: usize = 200;

/// The table: what `tool` does when called with `args`. `None` when the tool, or the action it is
/// called with, is not in the table.
pub fn call_kind(tool: &str, args: &Value) -> Option<(Work, Layers)> {
    use Layers::{Made, Named, NamedAndMade};
    use Work::{Asks, Draws, Places, Plans, Reads, Writes};
    let text = |field: &str| args.get(field).and_then(Value::as_str);
    let given = |field: &str| args.get(field).is_some_and(|value| !value.is_null());
    Some(match tool {
        "list_documents" | "analyze" | "fonts" => (Reads, Layers::None),
        "read_skill" | "get_codegen_prompt" | "get_style" => (Plans, Layers::None),
        "get_page_tree" | "describe" | "get_node" | "get_code" | "export_image" | "export" => {
            (Reads, Named)
        }
        "find_nodes" => (Reads, Made),
        "diff" | "viewport" => (Reads, Named),
        "render" | "import" | "combine" => (Draws, NamedAndMade),
        "batch_update" | "set_reactions" | "delete_node" | "reparent_node" | "set_layout"
        | "set_appearance" => (Draws, Named),
        "update_node" if given("text") => (Writes, Named),
        "update_node" => (Draws, Named),
        "set_text" => (Writes, Named),
        "set_image_fill" => (Places, Named),
        "history" => (Draws, Layers::None),
        "tokens" => (Writes, Layers::None),
        "lint" if args.get("fix") == Some(&Value::Bool(true)) => (Draws, NamedAndMade),
        "lint" => (Reads, Named),
        "document" => match text("action")? {
            "open" | "new" | "close" | "save" | "activate" | "recent" => (Reads, Layers::None),
            _ => return None,
        },
        "selection" => match text("action")? {
            "get" => (Reads, Made),
            "set" => (Reads, Named),
            _ => return None,
        },
        "page" => match text("action")? {
            "list" | "switch" | "bounds" => (Reads, Layers::None),
            "create" => (Draws, Layers::None),
            _ => return None,
        },
        "component" => match text("action")? {
            "create" | "instance" => (Draws, NamedAndMade),
            _ => return None,
        },
        "variables" => match text("action")? {
            "list" | "list_collections" => (Reads, Layers::None),
            "create" | "set" | "create_collection" => (Writes, Layers::None),
            // `id` is the variable here; the layer is `node_id`.
            "bind" => (Draws, Named),
            _ => return None,
        },
        "design_memory" => match text("action")? {
            "get" | "check" => (Plans, Layers::None),
            "record" => (Writes, Layers::None),
            _ => return None,
        },
        "notes" => match text("action")? {
            "list" => (Plans, Layers::None),
            "reply" | "done" => (Writes, Layers::None),
            _ => return None,
        },
        "browser" => match text("action")? {
            "load" | "screenshot" | "read_element" | "read_outline" => (Reads, Layers::None),
            "element" => (Draws, Made),
            "screenshot_to_canvas" | "snapshot" => (Places, NamedAndMade),
            _ => return None,
        },
        "image_ai" => match text("action")? {
            "generate" | "generate_svg" | "remove_background" | "replace_background"
            | "vectorize" | "stock_photo" => (Places, NamedAndMade),
            _ => return None,
        },
        ASK_TOOL => (Asks, Named),
        _ => return None,
    })
}

/// The ids a call touches, in the order it names them: those of its arguments, then those of its
/// result. The caller leaves out what is not a layer of the document (pages, the root, variables).
pub fn touched_layers(tool: &str, args: &Value, result: Option<&Value>) -> Vec<String> {
    let Some((_, layers)) = call_kind(tool, args) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    if matches!(layers, Layers::Named | Layers::NamedAndMade) {
        collect(args, &mut ids);
    }
    if matches!(layers, Layers::Made | Layers::NamedAndMade)
        && let Some(result) = result
    {
        collect(result, &mut ids);
    }
    ids
}

fn collect(value: &Value, ids: &mut Vec<String>) {
    match value {
        Value::Object(record) => collect_record(record, ids),
        // A list of layers, as `find_nodes` answers.
        Value::Array(list) => collect_entries(list, ids),
        // A result, or `operations`, sent as JSON text.
        Value::String(text) if text.trim_start().starts_with(['{', '[']) => {
            if let Ok(parsed @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str(text) {
                collect(&parsed, ids);
            }
        }
        _ => {}
    }
}

fn collect_record(record: &Map<String, Value>, ids: &mut Vec<String>) {
    for field in ID_FIELDS {
        match record.get(field) {
            Some(Value::String(id)) => add(id, ids),
            Some(Value::Array(list)) => {
                for id in list.iter().filter_map(Value::as_str) {
                    add(id, ids);
                }
            }
            _ => {}
        }
    }
    for field in LIST_FIELDS {
        match record.get(field) {
            Some(Value::Array(list)) => collect_entries(list, ids),
            Some(text @ Value::String(_)) if field == "operations" => collect(text, ids),
            _ => {}
        }
    }
}

fn collect_entries(list: &[Value], ids: &mut Vec<String>) {
    for id in list
        .iter()
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
    {
        add(id, ids);
    }
}

fn add(id: &str, ids: &mut Vec<String>) {
    if !id.is_empty() && ids.len() < MAX_LAYERS && !ids.iter().any(|one| one == id) {
        ids.push(id.to_owned());
    }
}
