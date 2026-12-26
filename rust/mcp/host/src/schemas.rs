use std::collections::HashSet;

use core_editor::e10::shape::{Act, Item2, S, described, opt, parse_tool_args, pipe};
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
        .map_err(|err| core_editor::error::message_text(&err).to_owned())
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
        "image_ai" => {
            entries.push((
                "action",
                described(
                    S::Pick(vec![
                        "generate",
                        "generate_svg",
                        "remove_background",
                        "replace_background",
                        "vectorize",
                        "stock_photo",
                    ]),
                    "Image AI action",
                ),
            ));
            for (key, schema) in image_ai_union_entries() {
                entries.push((key, optional_entry(&schema)));
            }
            entries.extend(automation_target_entries());
        }
        "notes" => {
            entries.push((
                "action",
                described(S::Pick(vec!["list", "reply", "done"]), "Notes action"),
            ));
            entries.push((
                "note_id",
                opt(described(S::Str, "The note, for reply and done")),
            ));
            entries.push((
                "text",
                opt(described(S::Str, "Your reply; optional for done")),
            ));
            entries.push((
                "all",
                opt(described(
                    S::Bool,
                    "For list: also the notes for nobody and for other agents",
                )),
            ));
            entries.extend(automation_target_entries());
        }
        "browser" => {
            entries.push((
                "action",
                described(
                    S::Pick(vec![
                        "load",
                        "screenshot",
                        "element",
                        "read_element",
                        "read_outline",
                        "screenshot_to_canvas",
                        "snapshot",
                    ]),
                    "Built-in browser action",
                ),
            ));
            entries.push((
                "url",
                opt(described(
                    S::Str,
                    "Address to load in the open browser window. A bare host becomes https.",
                )),
            ));
            entries.push((
                "kind",
                opt(described(
                    S::Pick(vec!["visible", "full", "element"]),
                    "visible is the view, full is the page, element waits for one click",
                )),
            ));
            entries.push((
                "selector",
                opt(pipe(
                    S::Str,
                    vec![
                        Item2::Act(Act::MinLen(1.0)),
                        Item2::Act(Act::MaxLen(500.0)),
                        Item2::Act(Act::Desc(
                            "CSS selector of one element on the open page.".to_owned(),
                        )),
                    ],
                )),
            ));
            entries.push((
                "id",
                opt(described(
                    S::Str,
                    "Layer to refresh for snapshot. Omit to store as a new layer.",
                )),
            ));
            entries.extend(automation_target_entries());
        }
        _ => return None,
    }
    let _ = tools;
    Some(S::Strict(entries))
}

fn ai_prompt(description: &'static str, blank_message: &'static str) -> S {
    pipe(
        S::Str,
        vec![
            Item2::Act(Act::NonBlank(blank_message)),
            Item2::Act(Act::Desc(description.to_owned())),
        ],
    )
}

/// `toolNumber(schema)` (`packages/core/src/tools/schema.ts`): a finite number, or a nonblank
/// numeric string turned into one.
fn tool_number(inner: S) -> S {
    let finite = |first: S| {
        pipe(
            first,
            vec![
                Item2::Act(Act::MinVal(-f64::MAX)),
                Item2::Act(Act::MaxVal(f64::MAX)),
            ],
        )
    };
    S::Union(vec![
        finite(inner),
        pipe(
            S::Str,
            vec![
                Item2::Act(Act::NonBlank("Expected a nonblank numeric string")),
                Item2::Act(Act::Desc("Numeric value".to_owned())),
                Item2::Act(Act::ToNumber),
                Item2::Act(Act::MinVal(-f64::MAX)),
                Item2::Act(Act::MaxVal(f64::MAX)),
            ],
        ),
    ])
}

fn placement_inputs() -> Vec<(&'static str, S)> {
    vec![
        (
            "name",
            opt(described(
                S::Str,
                "Name of the new layer (default: the prompt’s first words)",
            )),
        ),
        (
            "parent_id",
            opt(described(
                S::Str,
                "Parent of the new layer (default: the current page)",
            )),
        ),
        (
            "x",
            opt(tool_number(described(
                S::Num,
                "X in the parent (default: beside its content)",
            ))),
        ),
        (
            "y",
            opt(tool_number(described(
                S::Num,
                "Y in the parent (default: beside its content)",
            ))),
        ),
    ]
}

/// The image AI core tool schemas the consolidated `image_ai` tool dispatches to
/// (`packages/core/src/tools/image-ai/{generate,background}.ts`, `vector/vectorize.ts`,
/// `stock-photo.ts`). The E10 table does not carry these tools; the host validates and runs
/// them here.
pub fn image_ai_action_schema(old_tool: &str) -> Option<S> {
    let schema = match old_tool {
        "generate_image" => {
            let mut entries = vec![
                (
                    "prompt",
                    ai_prompt(
                        "What the image shows, its style, and its mood, in English",
                        "Describe what to generate",
                    ),
                ),
                (
                    "id",
                    opt(described(S::Str, "Layer to fill with the image")),
                ),
                (
                    "orientation",
                    opt(described(
                        S::Pick(vec!["square", "landscape", "portrait"]),
                        "Shape of the image (default: the layer’s, else square)",
                    )),
                ),
                (
                    "transparent",
                    opt(described(
                        S::Bool,
                        "Ask for a transparent background, for cut-out subjects",
                    )),
                ),
                (
                    "width",
                    opt(tool_number(pipe(
                        S::Num,
                        vec![
                            Item2::Act(Act::MinVal(1.0)),
                            Item2::Act(Act::Desc(
                                "Width of a new layer; its height follows the image (default: image size)".to_owned(),
                            )),
                        ],
                    ))),
                ),
            ];
            entries.extend(placement_inputs());
            S::Strict(entries)
        }
        "generate_svg" => {
            let mut entries = vec![(
                "prompt",
                ai_prompt(
                    "What the artwork shows and its style, in English",
                    "Describe what to generate",
                ),
            )];
            entries.extend(placement_inputs());
            S::Strict(entries)
        }
        "remove_background" => S::Strict(vec![(
            "id",
            described(S::Str, "Layer whose image to cut out"),
        )]),
        "replace_background" => S::Strict(vec![
            (
                "id",
                described(S::Str, "Layer whose image background to replace"),
            ),
            (
                "prompt",
                ai_prompt(
                    "The new background, in English (e.g. \"a sunlit marble kitchen counter\")",
                    "Describe the new background",
                ),
            ),
        ]),
        "vectorize_image" => S::Strict(vec![(
            "id",
            described(S::Str, "Layer whose image fill to vectorize"),
        )]),
        "stock_photo" => S::Strict(vec![(
            "requests",
            described(
                S::Str,
                "JSON array: [{\"id\":\"0:5\",\"query\":\"mountain sunset\"},{\"id\":\"0:8\",\"query\":\"business team\",\"orientation\":\"square\"}]",
            ),
        )]),
        _ => return None,
    };
    Some(schema)
}

/// The per-action strict schemas the TS shim's `browser` tool parses (`shim.ts` browser execute):
/// `load` requires `url`, `screenshot` requires `kind`, `element`/`screenshot_to_canvas`/`snapshot`
/// take the automation target, `read_element` requires a 1..=500 selector, `read_outline` takes
/// nothing.
pub fn browser_action_schema(action: &str) -> Option<S> {
    let kind = || {
        described(
            S::Pick(vec!["visible", "full", "element"]),
            "visible is the view, full is the page, element waits for one click",
        )
    };
    let schema = match action {
        "load" => S::Strict(vec![(
            "url",
            described(
                S::Str,
                "Address to load in the open browser window. A bare host becomes https.",
            ),
        )]),
        "screenshot" => S::Strict(vec![("kind", kind())]),
        "element" => S::Strict(automation_target_entries()),
        "read_element" => S::Strict(vec![(
            "selector",
            pipe(
                S::Str,
                vec![Item2::Act(Act::MinLen(1.0)), Item2::Act(Act::MaxLen(500.0))],
            ),
        )]),
        "read_outline" => S::Strict(Vec::new()),
        "screenshot_to_canvas" => {
            let mut entries = vec![("kind", kind())];
            entries.extend(automation_target_entries());
            S::Strict(entries)
        }
        "snapshot" => {
            let mut entries = vec![(
                "id",
                opt(described(
                    S::Str,
                    "Layer to refresh for snapshot. Omit to store as a new layer.",
                )),
            )];
            entries.extend(automation_target_entries());
            S::Strict(entries)
        }
        _ => return None,
    };
    Some(schema)
}

/// The union of every image AI core tool's input entries, in the order TS's `optionalEntries`
/// visits them (`shim.ts` image_ai `inputSchema`).
fn image_ai_union_entries() -> Vec<(&'static str, S)> {
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut out = Vec::new();
    for tool in [
        "generate_image",
        "generate_svg",
        "remove_background",
        "replace_background",
        "vectorize_image",
        "stock_photo",
    ] {
        let Some(S::Strict(entries)) = image_ai_action_schema(tool) else {
            continue;
        };
        for (key, schema) in entries {
            if seen.insert(key) {
                out.push((key, schema));
            }
        }
    }
    out
}
