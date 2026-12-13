use std::collections::HashSet;

use core_editor::e10::shape::{S, described, opt, parse_tool_args};
use core_editor::e10::table::{Tool, tools};
use js_value::JsValue;

pub fn find_core_tool(tools_list: &[Tool], name: &str) -> Option<usize> {
    tools_list.iter().position(|t| t.name == name)
}

pub fn strict_entries(schema: &S) -> &[(&'static str, S)] {
    match schema {
        S::Strict(entries) => entries,
        _ => &[],
    }
}

pub fn optional_entry(schema: &S) -> S {
    match schema {
        S::OptDefault(wrapped, _) | S::Opt(wrapped) => S::Opt(wrapped.clone()),
        other => S::Opt(Box::new(other.clone())),
    }
}

pub fn core_entries(tools_list: &[Tool], name: &str, exclude: &[&str]) -> Vec<(&'static str, S)> {
    let Some(idx) = find_core_tool(tools_list, name) else {
        return Vec::new();
    };
    strict_entries(&tools_list[idx].input)
        .iter()
        .filter(|(k, _)| !exclude.contains(k))
        .map(|(k, s)| (*k, s.clone()))
        .collect()
}

pub fn optional_entries(
    tools_list: &[Tool],
    names: &[&str],
    exclude: &[&'static str],
) -> Vec<(&'static str, S)> {
    let mut seen: HashSet<&'static str> = exclude.iter().copied().collect();
    let mut out = Vec::new();
    for name in names {
        let Some(idx) = find_core_tool(tools_list, name) else {
            continue;
        };
        for (k, s) in strict_entries(&tools_list[idx].input) {
            if seen.insert(k) {
                out.push((*k, optional_entry(s)));
            }
        }
    }
    out
}

pub fn automation_target_entries() -> Vec<(&'static str, S)> {
    vec![
        (
            "document_id",
            opt(described(
                S::Str,
                "Optional Pairdraw document/tab ID to target",
            )),
        ),
        (
            "page_id",
            opt(described(
                S::Str,
                "Optional page ID to target within the document",
            )),
        ),
    ]
}

pub fn validate_args(name: &str, shape: &S, args: JsValue) -> Result<JsValue, String> {
    parse_tool_args(name, shape, args)
        .map_err(|err| err.strip_prefix("Error: ").unwrap_or(&err).to_owned())
}

/// `get_design_memory` and `record_design_decision` (`tools/design-memory.ts`), which the E10
/// table does not carry: their input schemas and the `design_memory` action each one is.
pub fn design_memory_core_tool(name: &str) -> Option<(S, &'static str)> {
    match name {
        "get_design_memory" => Some((S::Strict(Vec::new()), "get")),
        "record_design_decision" => Some((
            S::Strict(vec![
                (
                    "text",
                    described(S::Str, "The decision, at most 400 characters"),
                ),
                (
                    "example_node_id",
                    opt(described(S::Str, "A layer that shows it")),
                ),
            ]),
            "record",
        )),
        _ => None,
    }
}

pub fn consolidated_schema(tools_list: &[Tool], name: &str) -> Option<S> {
    let mut entries: Vec<(&'static str, S)> = Vec::new();
    match name {
        "get_style" | "get_page_tree" | "find_nodes" | "describe" | "batch_update"
        | "delete_node" | "reparent_node" | "set_layout" | "set_reactions" => {
            entries.extend(core_entries(tools_list, name, &[]));
            entries.extend(automation_target_entries());
        }
        "update_node" => {
            entries.extend(core_entries(tools_list, "update_node", &[]));
            entries.extend(core_entries(tools_list, "set_layout_child", &["id"]));
            let radius_sub = S::Strict(core_entries(tools_list, "set_radius", &["id"]));
            entries.push((
                "radius",
                opt(described(
                    radius_sub,
                    "Corner radius settings (uniform or per-corner)",
                )),
            ));
            entries.extend(automation_target_entries());
        }
        "set_appearance" => {
            let id_entry = core_entries(tools_list, "set_fill", &[])
                .into_iter()
                .find(|(k, _)| *k == "id")?;
            entries.push(id_entry);
            entries.push((
                "fill",
                opt(described(
                    S::Strict(core_entries(tools_list, "set_fill", &["id"])),
                    "Solid or gradient fill settings",
                )),
            ));
            entries.push((
                "stroke",
                opt(described(
                    S::Strict(core_entries(tools_list, "set_stroke", &["id"])),
                    "Stroke settings",
                )),
            ));
            entries.push((
                "effect",
                opt(described(
                    S::Strict(core_entries(tools_list, "set_effects", &["id"])),
                    "Shadow or blur effect settings",
                )),
            ));
            entries.extend(automation_target_entries());
        }
        "get_node" => {
            entries.push(("id", opt(described(S::Str, "Node ID"))));
            entries.push((
                "view",
                opt(described(
                    S::Pick(vec![
                        "node",
                        "bounds",
                        "ancestors",
                        "children",
                        "reactions",
                        "behaviour",
                    ]),
                    "View to return (default: \"node\")",
                )),
            ));
            for (k, s) in core_entries(tools_list, "get_node", &[]) {
                if k == "depth" || k == "include_text_runs" {
                    entries.push((k, optional_entry(&s)));
                }
            }
            entries.extend(automation_target_entries());
        }
        "get_code" => {
            entries.push((
                "format",
                described(S::Pick(vec!["jsx", "css"]), "Code format to generate"),
            ));
            entries.extend(optional_entries(tools_list, &["get_jsx", "get_css"], &[]));
            entries.extend(automation_target_entries());
        }
        "selection" => {
            entries.push((
                "action",
                described(S::Pick(vec!["get", "set"]), "Selection action"),
            ));
            entries.extend(optional_entries(
                tools_list,
                &["get_selection", "select_nodes"],
                &[],
            ));
            entries.extend(automation_target_entries());
        }
        "page" => {
            entries.push((
                "action",
                described(
                    S::Pick(vec!["list", "create", "switch", "bounds"]),
                    "Page action",
                ),
            ));
            entries.extend(optional_entries(
                tools_list,
                &["list_pages", "create_page", "switch_page", "page_bounds"],
                &[],
            ));
            entries.extend(automation_target_entries());
        }
        "combine" => {
            entries.push((
                "op",
                described(
                    S::Pick(vec!["union", "subtract", "intersect", "exclude", "flatten"]),
                    "Combine operation",
                ),
            ));
            let ids_entry = core_entries(tools_list, "flatten_nodes", &[])
                .into_iter()
                .find(|(k, _)| *k == "ids")?;
            entries.push(ids_entry);
            entries.extend(automation_target_entries());
        }
        "component" => {
            entries.push((
                "action",
                described(S::Pick(vec!["create", "instance"]), "Component action"),
            ));
            entries.extend(optional_entries(
                tools_list,
                &["node_to_component", "create_instance"],
                &[],
            ));
            entries.extend(automation_target_entries());
        }
        "analyze" => {
            entries.push((
                "kind",
                described(S::Pick(vec!["colors", "typography"]), "Analysis kind"),
            ));
            entries.extend(optional_entries(
                tools_list,
                &["analyze_colors", "analyze_typography"],
                &[],
            ));
            entries.extend(automation_target_entries());
        }
        "lint" => {
            entries.push((
                "fix",
                opt(described(
                    S::Bool,
                    "When true, apply automatic lint fixes (lint_fix) instead of reporting",
                )),
            ));
            entries.extend(optional_entries(tools_list, &["lint", "lint_fix"], &[]));
            entries.extend(automation_target_entries());
        }
        "viewport" => {
            entries.push((
                "action",
                described(S::Pick(vec!["zoom_to_fit"]), "Viewport action"),
            ));
            entries.extend(optional_entries(tools_list, &["viewport_zoom_to_fit"], &[]));
            entries.extend(automation_target_entries());
        }
        "tokens" => {
            entries.push(("action", described(S::Pick(vec!["sync"]), "Tokens action")));
            entries.extend(core_entries(tools_list, "sync_tokens", &[]));
            entries.extend(automation_target_entries());
        }
        "variables" => {
            entries.push((
                "action",
                described(
                    S::Pick(vec![
                        "list",
                        "create",
                        "set",
                        "bind",
                        "list_collections",
                        "create_collection",
                    ]),
                    "Variable action",
                ),
            ));
            entries.extend(optional_entries(
                tools_list,
                &[
                    "list_variables",
                    "create_variable",
                    "set_variable",
                    "bind_variable",
                    "list_collections",
                    "create_collection",
                ],
                &[],
            ));
            entries.extend(automation_target_entries());
        }
        _ => return None,
    }
    let _ = tools;
    Some(S::Strict(entries))
}
