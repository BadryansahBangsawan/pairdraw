pub mod policy;
pub mod skill;

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::policy::{
    FILESYSTEM_ONLY_TOOLS, ToolDescriptor, ToolPolicy, is_tool_enabled_by_name,
    strip_disabled_actions,
};
use crate::skill::{AgentKind, create_server_instructions};

/// Server version matching `packages/mcp/package.json`.
pub const MCP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Protocol versions accepted by `@modelcontextprotocol/server` 2.0.0.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
    "2024-10-07",
];

pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-11-25";

/// Embedded manifest JSON from `rust/mcp-cases/manifest.json` (ADR-033 consolidated surface).
const RAW_MANIFEST_JSON: &str = include_str!("../../../mcp-cases/manifest.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub initialize: Value,
    pub tools: Vec<Value>,
    #[serde(default)]
    pub resources: Vec<Value>,
    #[serde(default)]
    pub prompts: Vec<Value>,
}

static MANIFEST: OnceLock<Manifest> = OnceLock::new();

pub fn manifest() -> &'static Manifest {
    MANIFEST.get_or_init(|| {
        serde_json::from_str(RAW_MANIFEST_JSON)
            .expect("embedded MCP manifest.json must be valid JSON")
    })
}

/// Echo the client's protocol version if TS SDK 2.0.0 supports it, else `2025-11-25`.
pub fn negotiate_protocol_version(requested: &str) -> &'static str {
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| *v == requested)
        .unwrap_or(DEFAULT_PROTOCOL_VERSION)
}

fn tool_name(tool: &Value) -> &str {
    tool.get("name").and_then(Value::as_str).unwrap_or("")
}

fn tool_availability(name: &str) -> &'static str {
    if name == "eval" {
        "eval"
    } else if FILESYSTEM_ONLY_TOOLS.contains(&name) {
        "filesystem"
    } else {
        "default"
    }
}

fn tool_effect(tool: &Value) -> &'static str {
    let destructive = tool
        .get("annotations")
        .and_then(|a| a.get("destructiveHint"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if destructive { "write" } else { "read" }
}

/// Whether the manifest calls the tool one that writes.
pub fn writes_document(name: &str) -> bool {
    manifest()
        .tools
        .iter()
        .any(|tool| tool_name(tool) == name && tool_effect(tool) == "write")
}

fn tool_capabilities(tool: &Value) -> Vec<String> {
    tool.get("_meta")
        .and_then(|m| m.get("pairdraw/capabilities"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Strip filesystem-only actions and `path` from the `document` tool schema when `PAIRDRAW_MCP_ROOT` is unset.
fn strip_document_filesystem_schema(tool: &mut Value) {
    let Some(props) = tool
        .get_mut("inputSchema")
        .and_then(|s| s.get_mut("properties"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    // `serde_json::Map::remove` swaps the last entry into the hole (`preserve_order`), so rebuild
    // the object without `path` to keep the schema's property order, as the TS object rest does.
    if props.contains_key("path") {
        let kept: Vec<(String, Value)> = props
            .iter()
            .filter(|(key, _)| key.as_str() != "path")
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        props.clear();
        for (key, value) in kept {
            props.insert(key, value);
        }
    }
    if let Some(actions) = props
        .get_mut("action")
        .and_then(|a| a.get_mut("enum"))
        .and_then(Value::as_array_mut)
    {
        actions.retain(|v| !matches!(v.as_str(), Some("open" | "new" | "recent")));
    }
}

/// Return the ordered list of tool JSON objects enabled for `policy` and `filesystem_enabled`.
pub fn list_tools_for_policy(policy: &ToolPolicy, filesystem_enabled: bool) -> Vec<Value> {
    manifest()
        .tools
        .iter()
        .filter_map(|tool| {
            let name = tool_name(tool);
            let avail = tool_availability(name);
            if !filesystem_enabled && avail == "filesystem" {
                return None;
            }
            if !is_tool_enabled_by_name(name, avail, policy) {
                return None;
            }
            let mut cloned = tool.clone();
            if !filesystem_enabled && name == "document" {
                strip_document_filesystem_schema(&mut cloned);
            }
            strip_disabled_actions(&mut cloned, &policy.disabled_tools).then_some(cloned)
        })
        .collect()
}

/// Build `/health` tool descriptors matching `createToolDescriptors` + `applyToolPolicy`.
pub fn tool_descriptors_for_policy(
    policy: &ToolPolicy,
    filesystem_enabled: bool,
) -> Vec<ToolDescriptor> {
    manifest()
        .tools
        .iter()
        .filter_map(|tool| {
            let name = tool_name(tool);
            let avail = tool_availability(name);
            if !filesystem_enabled && avail == "filesystem" {
                return None;
            }
            let description = tool
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let effect = tool_effect(tool).to_owned();
            let capabilities = tool_capabilities(tool);
            let enabled = is_tool_enabled_by_name(name, avail, policy)
                && strip_disabled_actions(&mut tool.clone(), &policy.disabled_tools);
            Some(ToolDescriptor {
                name: name.to_owned(),
                description,
                effect,
                availability: avail.to_owned(),
                capabilities,
                enabled,
                long: None,
            })
        })
        .collect()
}

/// Build server instructions for the given policy, filesystem flag, and agent kind.
pub fn instructions_for_policy(
    policy: &ToolPolicy,
    filesystem_enabled: bool,
    agent_kind: AgentKind,
) -> String {
    if policy == &ToolPolicy::default()
        && filesystem_enabled
        && agent_kind == AgentKind::Mcp
        && let Some(inst) = manifest()
            .initialize
            .get("instructions")
            .and_then(Value::as_str)
    {
        return inst.to_owned();
    }
    let tools = list_tools_for_policy(policy, filesystem_enabled);
    let names: Vec<&str> = tools.iter().map(tool_name).collect();
    create_server_instructions(&names, policy, filesystem_enabled, agent_kind)
}

/// Build the `initialize` result JSON in exact TS key order.
pub fn initialize_result(
    requested_protocol_version: &str,
    policy: &ToolPolicy,
    filesystem_enabled: bool,
    agent_kind: AgentKind,
) -> Value {
    let m = manifest();
    let version = negotiate_protocol_version(requested_protocol_version);
    let capabilities = m
        .initialize
        .get("capabilities")
        .cloned()
        .unwrap_or_else(|| {
            serde_json::json!({
                "tools": { "listChanged": true },
                "resources": { "listChanged": true },
                "prompts": { "listChanged": true }
            })
        });
    let server_info = m.initialize.get("serverInfo").cloned().unwrap_or_else(|| {
        serde_json::json!({
            "name": "pairdraw",
            "version": MCP_VERSION
        })
    });
    let instructions = instructions_for_policy(policy, filesystem_enabled, agent_kind);
    let mut obj = serde_json::Map::new();
    obj.insert(
        "protocolVersion".to_owned(),
        Value::String(version.to_owned()),
    );
    obj.insert("capabilities".to_owned(), capabilities);
    obj.insert("serverInfo".to_owned(), server_info);
    obj.insert("instructions".to_owned(), Value::String(instructions));
    Value::Object(obj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{self, ToolScope};

    #[test]
    fn manifest_loads_and_preserves_order() {
        let m = manifest();
        assert!(!m.tools.is_empty());
        assert_eq!(
            m.initialize["serverInfo"]["name"].as_str(),
            Some("pairdraw")
        );
    }

    #[test]
    fn protocol_version_negotiation_matches_ts() {
        assert_eq!(negotiate_protocol_version("2025-11-25"), "2025-11-25");
        assert_eq!(negotiate_protocol_version("2025-06-18"), "2025-06-18");
        assert_eq!(negotiate_protocol_version("2025-03-26"), "2025-03-26");
        assert_eq!(negotiate_protocol_version("2024-11-05"), "2024-11-05");
        assert_eq!(negotiate_protocol_version("2024-10-07"), "2024-10-07");
        assert_eq!(negotiate_protocol_version("2099-01-01"), "2025-11-25");
        assert_eq!(negotiate_protocol_version("2026-07-28"), "2025-11-25");
    }

    #[test]
    fn selection_scope_filters_tools() {
        let policy = ToolPolicy {
            scope: ToolScope::Selection,
            ..ToolPolicy::default()
        };
        let tools = list_tools_for_policy(&policy, true);
        let names: Vec<&str> = tools.iter().map(tool_name).collect();
        assert!(names.contains(&"get_node"));
        assert!(names.contains(&"export_image"));
        assert!(names.contains(&"selection"));
        assert!(names.contains(&"get_code"));
        assert!(!names.contains(&"delete_node"));
        assert!(!names.contains(&"document"));
    }

    #[test]
    fn filesystem_disabled_narrows_document_actions() {
        let tools = list_tools_for_policy(&ToolPolicy::default(), false);
        let doc = tools
            .iter()
            .find(|t| tool_name(t) == "document")
            .expect("document tool present");
        let props = doc["inputSchema"]["properties"]
            .as_object()
            .expect("properties");
        assert!(!props.contains_key("path"));
        let actions: Vec<&str> = props["action"]["enum"]
            .as_array()
            .expect("enum")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(actions, vec!["close", "save", "activate"]);
    }

    #[test]
    fn filesystem_disabled_instructions_drop_document_actions() {
        let disabled = instructions_for_policy(&ToolPolicy::default(), false, AgentKind::Mcp);
        assert!(
            !disabled.contains("document(action: \"new\")"),
            "{disabled}"
        );
        assert!(
            !disabled.contains("document(action: \"open\")"),
            "{disabled}"
        );
        // With a root, the same text names the document actions as today's TS does.
        let enabled = instructions_for_policy(&ToolPolicy::default(), true, AgentKind::Mcp);
        assert!(enabled.contains("document(action: \"new\")"));
        assert!(enabled.contains("document(action: \"open\")"));
    }

    #[test]
    fn disabled_tools_are_omitted() {
        let policy = ToolPolicy {
            disabled_tools: vec!["delete_node".to_owned()],
            ..ToolPolicy::default()
        };
        let tools = list_tools_for_policy(&policy, true);
        assert!(!tools.iter().any(|t| tool_name(t) == "delete_node"));
    }

    #[test]
    fn notes_go_with_their_switch_and_with_the_selection_scope() {
        let policy = |scope, disabled: &[&str]| ToolPolicy {
            scope,
            disabled_tools: disabled.iter().map(|name| (*name).to_owned()).collect(),
            ..ToolPolicy::default()
        };
        let offered = |policy: &ToolPolicy| {
            let listed = list_tools_for_policy(policy, true)
                .iter()
                .any(|tool| tool_name(tool) == "notes");
            let told = instructions_for_policy(policy, true, AgentKind::Mcp).contains("notes(");
            (listed, told)
        };
        assert_eq!(offered(&policy(ToolScope::Document, &[])), (true, true));
        assert_eq!(
            offered(&policy(ToolScope::Document, &["notes"])),
            (false, false)
        );
        assert_eq!(offered(&policy(ToolScope::Selection, &[])), (false, false));
    }

    /// Line 25 of `docs/specs/rust-mcp-surface.md`: a saved list keeps switching off what it named.
    #[test]
    fn old_tool_names_switch_off_the_actions_that_replaced_them() {
        let policy = ToolPolicy {
            disabled_tools: [
                "undo",
                "redo",
                "open_file",
                "save_file",
                "set_fill",
                "lint_fix",
            ]
            .map(str::to_owned)
            .to_vec(),
            ..ToolPolicy::default()
        };
        let tools = list_tools_for_policy(&policy, true);
        let find = |name: &str| tools.iter().find(|tool| tool_name(tool) == name);
        assert!(find("history").is_none(), "both of its actions are off");
        let actions = &find("document").expect("document")["inputSchema"]["properties"]["action"];
        assert_eq!(
            actions["enum"],
            serde_json::json!(["new", "close", "activate", "recent"])
        );
        let keys = |name: &str| -> Vec<String> {
            find(name).expect("tool")["inputSchema"]["properties"]
                .as_object()
                .expect("properties")
                .keys()
                .cloned()
                .collect()
        };
        assert_eq!(
            keys("set_appearance"),
            ["id", "stroke", "effect", "document_id", "page_id"]
        );
        assert_eq!(
            keys("lint"),
            ["ids", "preset", "rules", "limit", "document_id", "page_id"]
        );
        let enabled = |name: &str| {
            tool_descriptors_for_policy(&policy, true)
                .into_iter()
                .find(|tool| tool.name == name)
                .expect("descriptor")
                .enabled
        };
        assert!(!enabled("history"));
        assert!(enabled("document"));
    }

    #[test]
    fn every_merged_action_is_one_the_manifest_offers() {
        for name in policy::merged_tool_names() {
            let policy = ToolPolicy {
                disabled_tools: vec![name.to_owned()],
                ..ToolPolicy::default()
            };
            assert_ne!(
                list_tools_for_policy(&policy, true),
                manifest().tools,
                "{name} switches nothing off"
            );
        }
    }
}
