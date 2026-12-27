use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What MCP clients can reach: the whole document, or only the layers the user selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolScope {
    #[default]
    Document,
    Selection,
}

impl ToolScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Selection => "selection",
        }
    }
}

/// Why a selection-scoped call cannot write files, such as an export with a `path`.
pub const SELECTION_SCOPE_FILE_OUTPUT_ERROR: &str =
    "Writing files is unavailable while Pairdraw shares only the selection; omit path";

/// Tools kept in selection scope (both old TS names and consolidated ADR-033 names).
pub const SELECTION_SCOPE_TOOLS: &[&str] = &[
    "get_selection",
    "get_node",
    "get_css",
    "get_page_tree",
    "describe",
    "export_image",
    // Consolidated ADR-033 names (action-checked at call time):
    "selection",
    "get_code",
];

pub fn is_selection_scope_tool(name: &str) -> bool {
    SELECTION_SCOPE_TOOLS.contains(&name)
}

/// Whether selection scope allows a call of `name` with `args`. A merged tool's action is read from
/// the one argument that tool has for it, whatever else the call carries.
pub fn is_selection_scope_call(name: &str, args: &Map<String, Value>) -> bool {
    let key = match name {
        "selection" => "action",
        "get_code" => "format",
        "get_node" => "view",
        _ => "",
    };
    let action = args
        .get(key)
        .map(|value| value.as_str().unwrap_or_default());
    match name {
        "get_selection" | "get_css" | "get_page_tree" | "describe" | "export_image" => true,
        "get_node" => matches!(action, None | Some("node")),
        "selection" => matches!(action, Some("get")),
        "get_code" => matches!(action, Some("css")),
        _ => false,
    }
}

pub fn parse_tool_scope(value: Option<&str>) -> Result<ToolScope, String> {
    let trimmed = value.map(str::trim).unwrap_or("");
    match trimmed {
        "" | "document" => Ok(ToolScope::Document),
        "selection" => Ok(ToolScope::Selection),
        _ => Err("PAIRDRAW_MCP_SCOPE must be \"document\" or \"selection\"".to_owned()),
    }
}

/// The narrower of the scopes, so a client never offers more than the server it talks to.
pub fn narrowest_scope(a: ToolScope, b: ToolScope) -> ToolScope {
    if a == ToolScope::Selection || b == ToolScope::Selection {
        ToolScope::Selection
    } else {
        ToolScope::Document
    }
}

pub fn parse_disabled_tools(value: Option<&str>) -> Vec<String> {
    let Some(raw) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolPolicy {
    pub allow_eval: bool,
    pub disabled_tools: Vec<String>,
    pub scope: ToolScope,
}

impl ToolPolicy {
    pub fn from_env() -> Result<Self, String> {
        let allow_eval = std::env::var("PAIRDRAW_MCP_EVAL").ok().as_deref() == Some("1");
        let disabled_tools =
            parse_disabled_tools(std::env::var("PAIRDRAW_MCP_DISABLED_TOOLS").ok().as_deref());
        let scope = parse_tool_scope(std::env::var("PAIRDRAW_MCP_SCOPE").ok().as_deref())?;
        Ok(Self {
            allow_eval,
            disabled_tools,
            scope,
        })
    }
}

/// Tool descriptor returned by `/health` when authorized.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDescriptor {
    pub name: String,
    pub description: String,
    pub effect: String,
    pub availability: String,
    pub capabilities: Vec<String>,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long: Option<bool>,
}

/// Filesystem-only tools omitted when `PAIRDRAW_MCP_ROOT` is unset.
pub const FILESYSTEM_ONLY_TOOLS: &[&str] = &["open_file", "list_recent_files", "new_document"];

pub fn is_tool_enabled_by_name(name: &str, availability: &str, policy: &ToolPolicy) -> bool {
    if policy.scope == ToolScope::Selection && !is_selection_scope_tool(name) {
        return false;
    }
    if policy.disabled_tools.iter().any(|d| d == name) {
        return false;
    }
    availability != "eval" || policy.allow_eval
}

pub fn is_tool_enabled(descriptor: &ToolDescriptor, policy: &ToolPolicy) -> bool {
    is_tool_enabled_by_name(&descriptor.name, &descriptor.availability, policy)
}

/// What an old tool became: one value of a merged tool's action argument, or some of its arguments.
enum Became {
    Action(&'static str, &'static str),
    Arguments(&'static [&'static str]),
}

/// The old tools a saved disabled-tools list may name, with the merged tool that runs each
/// (`docs/specs/rust-mcp-surface.md`, question 1; the table is in `rust/research/mcp-rust.md`).
/// An old name that is still a tool's name is not here: it switches off that tool.
const MERGED_TOOLS: &[(&str, &str, Became)] = &[
    ("open_file", "document", Became::Action("action", "open")),
    ("new_document", "document", Became::Action("action", "new")),
    ("close_file", "document", Became::Action("action", "close")),
    ("save_file", "document", Became::Action("action", "save")),
    (
        "activate_document",
        "document",
        Became::Action("action", "activate"),
    ),
    (
        "list_recent_files",
        "document",
        Became::Action("action", "recent"),
    ),
    ("undo", "history", Became::Action("action", "undo")),
    ("redo", "history", Became::Action("action", "redo")),
    ("node_bounds", "get_node", Became::Action("view", "bounds")),
    (
        "node_ancestors",
        "get_node",
        Became::Action("view", "ancestors"),
    ),
    (
        "node_children",
        "get_node",
        Became::Action("view", "children"),
    ),
    (
        "get_reactions",
        "get_node",
        Became::Action("view", "reactions"),
    ),
    (
        "get_behaviour",
        "get_node",
        Became::Action("view", "behaviour"),
    ),
    ("get_jsx", "get_code", Became::Action("format", "jsx")),
    ("get_css", "get_code", Became::Action("format", "css")),
    (
        "get_selection",
        "selection",
        Became::Action("action", "get"),
    ),
    ("select_nodes", "selection", Became::Action("action", "set")),
    ("list_pages", "page", Became::Action("action", "list")),
    ("create_page", "page", Became::Action("action", "create")),
    ("switch_page", "page", Became::Action("action", "switch")),
    ("page_bounds", "page", Became::Action("action", "bounds")),
    (
        "viewport_zoom_to_fit",
        "viewport",
        Became::Action("action", "zoom_to_fit"),
    ),
    ("boolean_union", "combine", Became::Action("op", "union")),
    (
        "boolean_subtract",
        "combine",
        Became::Action("op", "subtract"),
    ),
    (
        "boolean_intersect",
        "combine",
        Became::Action("op", "intersect"),
    ),
    (
        "boolean_exclude",
        "combine",
        Became::Action("op", "exclude"),
    ),
    ("flatten_nodes", "combine", Became::Action("op", "flatten")),
    ("import_svg", "import", Became::Action("format", "svg")),
    ("import_code", "import", Became::Action("format", "code")),
    ("export_svg", "export", Became::Action("format", "svg")),
    ("export_pdf", "export", Became::Action("format", "pdf")),
    (
        "node_to_component",
        "component",
        Became::Action("action", "create"),
    ),
    (
        "create_instance",
        "component",
        Became::Action("action", "instance"),
    ),
    (
        "list_variables",
        "variables",
        Became::Action("action", "list"),
    ),
    (
        "create_variable",
        "variables",
        Became::Action("action", "create"),
    ),
    ("set_variable", "variables", Became::Action("action", "set")),
    (
        "bind_variable",
        "variables",
        Became::Action("action", "bind"),
    ),
    (
        "list_collections",
        "variables",
        Became::Action("action", "list_collections"),
    ),
    (
        "create_collection",
        "variables",
        Became::Action("action", "create_collection"),
    ),
    (
        "get_font_status",
        "fonts",
        Became::Action("action", "status"),
    ),
    ("list_fonts", "fonts", Became::Action("action", "list")),
    (
        "list_available_fonts",
        "fonts",
        Became::Action("action", "available"),
    ),
    (
        "analyze_colors",
        "analyze",
        Became::Action("kind", "colors"),
    ),
    (
        "analyze_typography",
        "analyze",
        Became::Action("kind", "typography"),
    ),
    (
        "lint_fix",
        "lint",
        Became::Arguments(&["fix", "suggestions"]),
    ),
    (
        "get_design_memory",
        "design_memory",
        Became::Action("action", "get"),
    ),
    (
        "check_design_values",
        "design_memory",
        Became::Action("action", "check"),
    ),
    (
        "record_design_decision",
        "design_memory",
        Became::Action("action", "record"),
    ),
    ("get_comments", "notes", Became::Action("action", "list")),
    (
        "reply_to_comment",
        "notes",
        Became::Action("action", "reply"),
    ),
    ("resolve_comment", "notes", Became::Action("action", "done")),
    ("diff_visual", "diff", Became::Action("mode", "visual")),
    ("sync_tokens", "tokens", Became::Action("action", "sync")),
    (
        "browser_load_page",
        "browser",
        Became::Action("action", "load"),
    ),
    (
        "browser_screenshot",
        "browser",
        Became::Action("action", "screenshot"),
    ),
    (
        "browser_element",
        "browser",
        Became::Action("action", "element"),
    ),
    (
        "browser_read_element",
        "browser",
        Became::Action("action", "read_element"),
    ),
    (
        "browser_read_outline",
        "browser",
        Became::Action("action", "read_outline"),
    ),
    (
        "browser_screenshot_to_canvas",
        "browser",
        Became::Action("action", "screenshot_to_canvas"),
    ),
    (
        "browser_snapshot",
        "browser",
        Became::Action("action", "snapshot"),
    ),
    (
        "generate_image",
        "image_ai",
        Became::Action("action", "generate"),
    ),
    (
        "generate_svg",
        "image_ai",
        Became::Action("action", "generate_svg"),
    ),
    (
        "remove_background",
        "image_ai",
        Became::Action("action", "remove_background"),
    ),
    (
        "replace_background",
        "image_ai",
        Became::Action("action", "replace_background"),
    ),
    (
        "vectorize_image",
        "image_ai",
        Became::Action("action", "vectorize"),
    ),
    (
        "stock_photo",
        "image_ai",
        Became::Action("action", "stock_photo"),
    ),
    ("set_fill", "set_appearance", Became::Arguments(&["fill"])),
    (
        "set_stroke",
        "set_appearance",
        Became::Arguments(&["stroke"]),
    ),
    (
        "set_effects",
        "set_appearance",
        Became::Arguments(&["effect"]),
    ),
    (
        "set_layout_child",
        "update_node",
        Became::Arguments(&[
            "sizing_horizontal",
            "sizing_vertical",
            "grow",
            "align_self",
            "positioning",
        ]),
    ),
    ("set_radius", "update_node", Became::Arguments(&["radius"])),
    (
        "set_text_properties",
        "set_text",
        Became::Arguments(&[
            "align_horizontal",
            "align_vertical",
            "auto_resize",
            "direction",
            "text_decoration",
            "hyperlink",
            "font_features",
        ]),
    ),
];

#[cfg(test)]
pub(crate) fn merged_tool_names() -> impl Iterator<Item = &'static str> {
    MERGED_TOOLS.iter().map(|(old, _, _)| *old)
}

/// Takes what the disabled old tools did out of a merged tool's schema, which every call is
/// checked against. Returns whether the tool can still do anything.
pub fn strip_disabled_actions(tool: &mut Value, disabled_tools: &[String]) -> bool {
    let Some(name) = tool.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return true;
    };
    let Some(properties) = tool
        .get_mut("inputSchema")
        .and_then(|schema| schema.get_mut("properties"))
        .and_then(Value::as_object_mut)
    else {
        return true;
    };
    let mut usable = true;
    for (old, merged, became) in MERGED_TOOLS {
        if *merged != name || !disabled_tools.iter().any(|disabled| disabled == old) {
            continue;
        }
        match became {
            Became::Action(argument, value) => {
                if let Some(values) = properties
                    .get_mut(*argument)
                    .and_then(|schema| schema.get_mut("enum"))
                    .and_then(Value::as_array_mut)
                {
                    values.retain(|allowed| allowed.as_str() != Some(value));
                    usable &= !values.is_empty();
                }
            }
            // `Map::remove` would swap the last property into the hole.
            Became::Arguments(arguments) => {
                properties.retain(|key, _| !arguments.contains(&key.as_str()))
            }
        }
    }
    usable
        && (name != "set_appearance"
            || ["fill", "stroke", "effect"]
                .iter()
                .any(|key| properties.contains_key(*key)))
}
