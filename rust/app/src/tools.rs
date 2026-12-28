//! The tools the CLI runs on a file beside the engine's own (`core_editor::e10`), since they need
//! what only this program links: the renderer, the script sandbox and the document diff.

use core_editor::e8::value::{V, decode, obj};
use core_editor::e10::Host;
use core_editor::e10::shape::{Act, S, act, desc, described, opt_default, opt_default_value};
use core_editor::e10::shape::{arr, opt, pipe, tool_number};
use core_editor::e10::table::{Run, Tool};
use js_value::JsValue;

use crate::{diff_patch, responsive};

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
        _ => return None,
    })
}
