//! The tools the CLI runs on a file beside the engine's own (`core_editor::e10`), since they need
//! what only this program links: the renderer, the script sandbox and the document diff.

use core_editor::e8::value::{V, decode, obj};
use core_editor::e10::Host;
use core_editor::e10::shape::{Act, S, act, desc, described, opt_default, opt_default_value};
use core_editor::e10::shape::{arr, nullable, opt, opt_default_text, pipe, tool_number};
use core_editor::e10::table::{Run, Tool};
use js_value::JsValue;

use crate::{diff_patch, graph_tools, responsive};

/// How many values of a design memory group `get_design_memory` lists.
const DESIGN_MEMORY_VALUES: usize = 64;

fn tool(
    name: &'static str,
    (kind, mutation): (&'static str, &'static str),
    input: Vec<(&'static str, S)>,
    run: Run,
) -> Tool {
    Tool {
        name,
        description: String::new(),
        execution: (kind, mutation, false),
        exposure: Vec::new(),
        availability: "default",
        content: None,
        declared_capabilities: None,
        input: S::Strict(input),
        run,
    }
}

/// `nodeComparisonInputSchema`.
fn node_pair() -> Vec<(&'static str, S)> {
    vec![
        ("from", described(S::Str, "Source node ID")),
        ("to", described(S::Str, "Target node ID")),
    ]
}

/// A number from `least` to `most` with a default.
fn bounded(least: f64, most: f64, text: &str, default: f64) -> S {
    opt_default(
        tool_number(vec![
            act(Act::MinVal(least)),
            act(Act::MaxVal(most)),
            desc(text),
        ]),
        default,
    )
}

/// `rasterScaleInputs`.
fn raster_scale() -> [(&'static str, S); 2] {
    let scale = "Export scale multiplier before the maximum-edge limit is applied (default: 1)";
    let edge = "Maximum output width or height in pixels. Preserves aspect ratio and never upscales. Defaults to 1280 for bounded model input.";
    [
        ("scale", bounded(0.1, 4.0, scale, 1.0)),
        ("maxEdge", bounded(64.0, 4096.0, edge, 1280.0)),
    ]
}

fn switch(text: &str) -> S {
    opt_default_value(described(S::Bool, text), JsValue::Bool(false))
}

/// `get_design_memory` (`tools/design-memory.ts`).
fn design_memory(host: &mut Host<'_>, _: &JsValue) -> Result<V, String> {
    let memory = core_editor::e7::describe_design_memory(host.g, DESIGN_MEMORY_VALUES)?;
    let memory = decode(&js_value::to_json(&memory), false);
    Ok(obj(vec![("design_memory", memory)]))
}

/// The tool `name` when it is one of these.
pub fn find(name: &str) -> Option<Tool> {
    let reads = ("sync", "none");
    Some(match name {
        "get_design_memory" => tool("get_design_memory", reads, Vec::new(), design_memory),
        "check_responsive" => {
            let widths = vec![
                act(Act::MinLen(1.0)),
                act(Act::MaxLen(12.0)),
                desc(
                    "Viewport widths to test in the same units as the frame (default: 375, 768, 1280)",
                ),
            ];
            let width = tool_number(vec![act(Act::MinVal(1.0)), act(Act::MaxVal(4096.0))]);
            let mut input = vec![
                ("id", described(S::Str, "Node ID")),
                ("widths", opt(pipe(arr(width), widths))),
                (
                    "max_warnings",
                    bounded(
                        0.0,
                        200.0,
                        "Warnings reported per width (default: 20)",
                        20.0,
                    ),
                ),
            ];
            input.extend(raster_scale());
            tool(
                "check_responsive",
                ("async", "none"),
                input,
                responsive::check,
            )
        }
        "diff_create" => {
            let mut input = node_pair();
            let depth = vec![
                act(Act::Integer),
                act(Act::MinVal(0.0)),
                desc("Max tree depth (default: 10)"),
            ];
            input.push(("depth", opt(tool_number(depth))));
            tool("diff_create", reads, input, diff_patch::create)
        }
        "diff_show" => {
            let input = vec![
                ("id", described(S::Str, "Node ID")),
                (
                    "attributes",
                    described(
                        S::Str,
                        "JSX attributes to set, named as the JSX export writes them. Example: w={200} bg=\"#FF0000\" opacity={0.5}",
                    ),
                ),
            ];
            tool("diff_show", reads, input, diff_patch::show)
        }
        "diff_apply" => {
            let input = vec![
                (
                    "patch",
                    described(
                        S::Str,
                        "Patch text from diff_create, diff_show, or diff_changes",
                    ),
                ),
                (
                    "dryRun",
                    switch("Check and report changes without applying"),
                ),
                (
                    "force",
                    switch("Apply even when current values differ from the patch"),
                ),
            ];
            tool(
                "diff_apply",
                ("async", "document"),
                input,
                diff_patch::apply,
            )
        }
        "diff_visual" => {
            let mut input = node_pair();
            input.extend(raster_scale());
            input.push((
                "threshold",
                bounded(
                    0.0,
                    1.0,
                    "Per-pixel color tolerance from 0 to 1; smaller is stricter (default: 0.1)",
                    0.1,
                ),
            ));
            tool("diff_visual", ("async", "none"), input, diff_patch::visual)
        }
        _ => return find_graph_tool(name),
    })
}

fn no_less(least: f64) -> S {
    tool_number(vec![act(Act::MinVal(least))])
}

fn number() -> S {
    tool_number(Vec::new())
}

/// `behaviourSpecSchema` (`packages/scene-graph/src/behaviours/schema.ts`).
fn behaviour_spec() -> S {
    let kinds = vec![
        "button",
        "textField",
        "textarea",
        "numberField",
        "toggle",
        "switch",
        "checkbox",
        "radio",
        "radioGroup",
        "toggleGroup",
        "slider",
        "progress",
        "tabs",
        "collapsible",
        "accordion",
    ];
    let texts = |names: &[&'static str]| -> Vec<(&'static str, S)> {
        names.iter().map(|name| (*name, opt(S::Str))).collect()
    };
    let with_property = |names: &[&'static str]| {
        let mut entries = vec![("property", S::Str)];
        entries.extend(texts(names));
        S::Union(vec![S::Str, S::Obj(entries)])
    };
    let range = ["min", "max", "step", "default"].map(|name| (name, opt(S::Num)));
    let states = ["rest", "hover", "pressed", "focus", "disabled"];
    S::Obj(vec![
        ("kind", S::Pick(kinds)),
        (
            "values",
            opt(S::Dict(Box::new(with_property(&["on", "off"])))),
        ),
        ("numbers", opt(S::Dict(Box::new(S::Obj(range.to_vec()))))),
        ("parts", opt(S::Dict(Box::new(S::Str)))),
        ("states", opt(with_property(&states))),
    ])
}

/// The tools of [`graph_tools`]. Their descriptions are `tool show`'s, which has the whole list.
fn find_graph_tool(name: &str) -> Option<Tool> {
    let reads = ("sync", "none");
    let edits = ("sync", "document");
    let not_empty = || pipe(S::Str, vec![act(Act::MinLen(1.0))]);
    let values = |item: S| opt(pipe(arr(item), vec![act(Act::MaxLen(64.0))]));
    let some = |inner: S, names: &[&'static str]| -> Vec<(&'static str, S)> {
        names
            .iter()
            .map(|name| (*name, opt(inner.clone())))
            .collect()
    };
    Some(match name {
        "find_empty_space" => {
            let ways = vec!["any", "right", "below", "left", "above"];
            let mut input = vec![("width", no_less(0.0)), ("height", no_less(0.0))];
            input.extend(some(S::Str, &["near_id", "parent_id"]));
            input.push(("direction", opt_default_text(S::Pick(ways), "any")));
            input.push(("gap", opt_default(no_less(0.0), 100.0)));
            tool(
                "find_empty_space",
                reads,
                input,
                graph_tools::find_empty_space,
            )
        }
        "get_statuses" => {
            let input = some(S::Str, &["status"]);
            tool("get_statuses", reads, input, graph_tools::get_statuses)
        }
        "set_status" => {
            let input = vec![("node", S::Str), ("status", nullable(S::Str))];
            tool("set_status", edits, input, graph_tools::set_status)
        }
        "get_behaviour" => {
            let input = some(S::Str, &["id"]);
            tool("get_behaviour", reads, input, graph_tools::get_behaviour)
        }
        "set_behaviour" => {
            let input = vec![("id", S::Str), ("behaviour", nullable(behaviour_spec()))];
            tool("set_behaviour", edits, input, graph_tools::set_behaviour)
        }
        "get_comments" => {
            let mut input = some(S::Bool, &["includeResolved"]);
            input.extend(some(S::Str, &["page", "author"]));
            tool("get_comments", reads, input, graph_tools::get_comments)
        }
        "add_comment" => {
            let mut input = vec![("text", not_empty())];
            input.extend(some(S::Str, &["node", "page"]));
            input.extend(some(S::Num, &["x", "y"]));
            input.extend(some(S::Str, &["author"]));
            tool("add_comment", edits, input, graph_tools::add_comment)
        }
        "reply_to_comment" => {
            let mut input = vec![("id", S::Str), ("text", not_empty())];
            input.extend(some(S::Str, &["author"]));
            tool(
                "reply_to_comment",
                edits,
                input,
                graph_tools::reply_to_comment,
            )
        }
        "resolve_comment" => {
            let input = vec![("id", S::Str), ("resolved", opt(S::Bool))];
            tool(
                "resolve_comment",
                edits,
                input,
                graph_tools::resolve_comment,
            )
        }
        "check_design_values" => {
            let input = vec![
                ("colors", values(S::Str)),
                ("fonts", values(S::Str)),
                ("font_sizes", values(S::Num)),
                ("spacing", values(S::Num)),
                ("radius", values(S::Num)),
            ];
            let run = graph_tools::check_design_values;
            tool("check_design_values", reads, input, run)
        }
        "record_design_decision" => {
            let input = vec![("text", S::Str), ("example_node_id", opt(S::Str))];
            let run = graph_tools::record_design_decision;
            tool("record_design_decision", edits, input, run)
        }
        "analyze_spacing" => {
            let input = some(number(), &["grid"]);
            tool(
                "analyze_spacing",
                reads,
                input,
                graph_tools::analyze_spacing,
            )
        }
        "analyze_clusters" => {
            let input = some(number(), &["min_count", "min_size", "limit"]);
            tool(
                "analyze_clusters",
                reads,
                input,
                graph_tools::analyze_clusters,
            )
        }
        "analyze_overlaps" => {
            let scopes = [
                "all",
                "same-parent",
                "cross-parent",
                "top-level",
                "inside-parent",
            ];
            let severities = ["critical", "major", "minor", "info"];
            let mut input = vec![
                ("scope", opt_default_text(S::Pick(scopes.to_vec()), "all")),
                ("category", opt(S::Str)),
                (
                    "severity",
                    opt_default_text(S::Pick(severities.to_vec()), "info"),
                ),
            ];
            input.extend(some(number(), &["min_area", "min_ratio"]));
            let switches = ["include_hidden", "include_locked", "include_absolute"];
            input.extend(some(S::Bool, &switches));
            input.extend(some(S::Str, &["page", "page_id", "type"]));
            input.push(("limit", opt_default(number(), 100.0)));
            let kind = ("async", "none");
            tool(
                "analyze_overlaps",
                kind,
                input,
                graph_tools::analyze_overlaps,
            )
        }
        "get_components" => {
            let sources = S::Pick(vec!["all", "document", "libraries"]);
            let whole = tool_number(vec![act(Act::Integer), act(Act::MinVal(0.0))]);
            let input = vec![
                ("name", opt(S::Str)),
                ("source", opt_default_text(sources, "all")),
                ("library_id", opt(S::Str)),
                ("limit", opt(whole)),
            ];
            let kind = ("async", "none");
            tool("get_components", kind, input, graph_tools::get_components)
        }
        "reset_override_fields" => {
            let fields = pipe(arr(S::Str), vec![act(Act::MinLen(1.0))]);
            let input = vec![("id", S::Str), ("fields", fields)];
            let kind = ("sync", "properties");
            let run = graph_tools::reset_override_fields;
            tool("reset_override_fields", kind, input, run)
        }
        "arrange" => {
            let modes = [
                "spread", "compact", "pack", "grid", "row", "column", "flow", "tree", "radial",
                "network",
            ];
            let whole = tool_number(vec![act(Act::Integer), act(Act::MinVal(1.0))]);
            let ids = pipe(arr(S::Str), vec![act(Act::MinLen(1.0))]);
            let input = vec![
                ("ids", opt(ids)),
                ("mode", opt_default_text(S::Pick(modes.to_vec()), "spread")),
                ("direction", opt(S::Pick(vec!["TB", "BT", "LR", "RL"]))),
                ("gap", opt(no_less(0.0))),
                ("cols", opt(whole)),
            ];
            tool(
                "arrange",
                ("async", "document"),
                input,
                graph_tools::arrange,
            )
        }
        "node_replace_with" => {
            let input = vec![("id", S::Str), ("jsx", S::Str)];
            let kind = ("async", "document");
            tool("node_replace_with", kind, input, diff_patch::replace_with)
        }
        _ => return None,
    })
}
