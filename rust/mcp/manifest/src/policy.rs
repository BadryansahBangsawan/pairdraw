use serde::{Deserialize, Serialize};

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

/// Whether a consolidated tool + action pair is allowed in selection scope.
pub fn is_selection_scope_action(name: &str, action: Option<&str>) -> bool {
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
