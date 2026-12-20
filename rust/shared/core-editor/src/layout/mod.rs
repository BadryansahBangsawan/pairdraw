//! Slice E2 of the Core engine (`MAP.md` row 2.1): auto layout on the ported Yoga fork (ADR-012,
//! ADR-032, ADR-035).
//!
//! Ports `packages/core/src/layout.ts` (`computeLayout`, `computeAllLayouts` and the tree
//! builders), `layout/{yoga-helpers,flow-edges,axis-sizing,strokes,grid,apply,derived}.ts`,
//! `layout/mutations.ts` (`runLayoutForNode`, `runLayoutForParents`) and the estimate of
//! `layout/text-measurement.ts`. The Yoga tree is built as [`yoga::YNode`]s and laid out by the
//! ported fork in `rust/shared/yoga`, so the numbers are the engine's own: no approximation and
//! no accepted-difference list remains.
//!
//! Geometry a `.fig` file saved is kept as `derived.ts` decides, with the flow-change marks the
//! editor's graph events give ([`State::observe_flow_events`]). No text measurer is installed, as
//! in a headless TS editor, so text measuring through one (E6) is never reached.

mod apply;
mod build;
mod derived;
mod modes;
mod nudge;
mod preview;
mod update;
mod wrap;
mod yoga;

pub use derived::{keep_flow_event, note_flow_event};

pub use modes::{PlacementPatch, TrackProp};
pub use preview::PreviewStep;
pub use wrap::AutoWrap;

use indexmap::IndexMap;
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, SceneNode};
use sg_script::encode::{UNDEFINED, enc_js, enc_num};
use sg_script::read::{
    field, invalid, node_fields, num as num_arg, optional_bool, optional_text, text,
};
use sg_script::{Op, Script};

use crate::driver::with_editor;
use crate::{Editor, R};

/// The layout state the TS keeps in module `WeakMap`s: `huggedSizes` (apply.ts), keyed here by
/// layer id rather than by the node object.
#[derive(Clone, Debug, Default)]
pub struct State {
    hugged: IndexMap<JsString, (f64, f64)>,
    /// The arrow-key nudge run still open (`nudge.ts`).
    nudge: nudge::Nudge,
    /// The node preview last begun (`node-preview.ts`).
    preview: Option<preview::Preview>,
    /// The E2 driver's `WeakMap` entry for `previewClosed`: the closed state of the preview the
    /// driver's `beginNodePreview` op opened. A preview another slice starts (E5's scale, say)
    /// is not in the driver's map, and `previewClosed` then answers true.
    driver_preview_closed: Option<bool>,
    /// The flow memory of `derived.ts`.
    flows: derived::Flows,
}

/// `restoredHuggedSize(frame)` (apply.ts): a frame whose hugged size is held keeps its current
/// size as that size.
pub(crate) fn restored_hugged_size(st: &mut State, frame: &SceneNode) {
    if let Some(placed) = st.hugged.get_mut(&crate::node_id(frame)) {
        *placed = (num(&frame.width), num(&frame.height));
    }
}

// --- node field readers -------------------------------------------------------------------

/// An enum member's string, `""` when absent.
pub(crate) fn e<T: Copy>(field: &Field<T>, name: fn(T) -> &'static str) -> &'static str {
    field.value().copied().map_or("", name)
}

/// A number member, NaN when absent (`undefined` in arithmetic).
pub(crate) fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

pub(crate) fn opt(field: &Field<Option<f64>>) -> Option<f64> {
    field.value().copied().flatten()
}

pub(crate) fn flag(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

pub(crate) fn kind(node: &SceneNode) -> &'static str {
    crate::kind(node)
}

pub(crate) fn mode(node: &SceneNode) -> &'static str {
    e(&node.layout_mode, |m| m.as_str())
}

/// `graph.getChildren(node.id)`: copies of the children that exist, in order.
pub(crate) fn children_of<'g>(g: &'g Graph, node: &SceneNode) -> Vec<&'g SceneNode> {
    crate::child_ids(node)
        .iter()
        .filter_map(|id| g.node(id))
        .collect()
}

// --- layout.ts ----------------------------------------------------------------------------

/// `resolveComputedLayoutDirection(graph, node)`: true for RTL.
fn computed_direction(g: &Graph, node: &SceneNode) -> bool {
    let inherited = build::parent_of(g, node).is_some_and(|p| computed_direction(g, p));
    build::resolve_direction(node, inherited)
}

/// `computeLayout(graph, frameId)`.
pub fn compute_layout(st: &mut State, g: &mut Graph, frame_id: &JsString) -> R<()> {
    derived::scoped(st, g, |st, g| {
        g.with_layout_mutations(|g| compute_layout_internal(st, g, frame_id))
    })
}

fn compute_layout_internal(st: &mut State, g: &mut Graph, frame_id: &JsString) -> R<()> {
    let Some(frame) = g.node(frame_id).cloned() else {
        return Ok(());
    };
    if mode(&frame) == "NONE" {
        return Ok(());
    }
    // A shape with text takes its size from its label before laying the label out in it.
    let frame = if kind(&frame) == "SHAPE_WITH_TEXT" {
        crate::e5::shape_text::fit_frame(g, frame_id)?;
        let Some(fitted) = g.node(frame_id).cloned() else {
            return Ok(());
        };
        fitted
    } else {
        frame
    };
    let rtl = computed_direction(g, &frame);
    let mut root = if mode(&frame) == "GRID" {
        build::build_grid_tree(g, &frame, rtl)?
    } else {
        build::build_yoga_tree(g, &frame, rtl)?
    };
    yoga::calculate(&mut root, rtl)?;
    apply::apply_yoga_layout(st, g, frame_id, &root)
}

/// `computeAllLayouts(graph, scopeId)`.
pub fn compute_all_layouts(st: &mut State, g: &mut Graph, scope: Option<&JsString>) -> R<()> {
    derived::scoped(st, g, |st, g| {
        g.with_layout_mutations(|g| {
            let root = scope.cloned().unwrap_or_else(|| g.root_id().clone());
            let mut visited = Vec::new();
            bottom_up(st, g, &root, &mut visited)?;
            // `applyEffectiveGeneratedTextLayout` measures nothing without a text measurer.
            crate::e5::connectors::route_unrouted_connectors(g, &root)
        })
    })
}

fn bottom_up(st: &mut State, g: &mut Graph, id: &JsString, visited: &mut Vec<JsString>) -> R<()> {
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    if visited.contains(id) {
        return Ok(());
    }
    let children = crate::child_ids(node).to_vec();
    visited.push(id.clone());
    for child in &children {
        bottom_up(st, g, child, visited)?;
    }
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    let imported_instance = kind(node) == "INSTANCE" && derived::from_fig(node);
    if mode(node) != "NONE" && !imported_instance {
        compute_layout(st, g, id)?;
    }
    Ok(())
}

// --- layout/mutations.ts ------------------------------------------------------------------

impl Editor {
    /// `runLayoutForNode(id)` (mutations.ts:13).
    pub fn run_layout_for_node(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(node) = g.node(id).cloned() else {
            return Ok(());
        };
        compute_all_layouts(&mut self.layout, g, Some(id))?;
        let mut parent = g.node(id).and_then(|n| build::parent_of(g, n)).cloned();
        if parent.is_none() {
            parent = build::parent_of(g, &node).cloned();
        }
        while let Some(p) = parent {
            let pid = crate::node_id(&p);
            if mode(&p) != "NONE" {
                compute_layout(&mut self.layout, g, &pid)?;
            }
            parent = g.node(&pid).and_then(|n| build::parent_of(g, n)).cloned();
        }
        Ok(())
    }
}

/// `textList(op, key)`, keeping every UTF-16 unit of each id.
fn id_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

/// `optionalNum(op, key)`.
fn optional_num(op: Op<'_>, key: &str) -> R<Option<f64>> {
    match field(op, key) {
        None => Ok(None),
        Some(_) => num_arg(op, key).map(Some),
    }
}

/// A string argument that must be one of `allowed`.
fn one_of(op: Op<'_>, key: &str, allowed: &[&'static str]) -> R<&'static str> {
    let value = String::from_utf16_lossy(&text(op, key)?.0);
    allowed
        .iter()
        .find(|a| **a == value)
        .copied()
        .ok_or_else(|| invalid(format!("\"{key}\" must be one of {}", allowed.join(", "))))
}

/// The E2 driver operations (`rust/parity/core-engine/e2.ts`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    let run = |script: &mut Script, g: &mut Graph| -> R<String> {
        match name {
            "computeLayout" => {
                let id = text(op, "id")?;
                with_editor(script, |e| compute_layout(&mut e.layout, g, &id))?;
            }
            "computeAllLayouts" => {
                let scope = optional_text(op, "scopeId")?;
                with_editor(script, |e| {
                    compute_all_layouts(&mut e.layout, g, scope.as_ref())
                })?;
            }
            "runLayoutForNode" => {
                let id = text(op, "id")?;
                with_editor(script, |e| e.run_layout_for_node(g, &id))?;
            }
            "runLayoutForParents" => {
                let ids = id_list(op, "ids")?;
                with_editor(script, |e| {
                    e.guard("runLayoutForParents")?;
                    e.run_layout_for_parents(g, &ids)
                })?;
            }
            "nudgeSelected" => {
                let dx = num_arg(op, "dx")?;
                let dy = num_arg(op, "dy")?;
                with_editor(script, |e| {
                    e.guard("nudgeSelected")?;
                    e.nudge_selected(g, dx, dy)
                })?;
            }
            "flushNudge" => with_editor(script, |e| e.flush_nudge(g))?,
            "wrapInAutoLayout" => {
                let frame = with_editor(script, |e| {
                    e.guard("wrapInAutoLayout")?;
                    let nodes = e.selected_nodes(g);
                    e.wrap_in_auto_layout(g, &nodes)
                })?;
                return Ok(frame.map_or_else(|| "null".to_owned(), |id| enc_js(&id)));
            }
            "editorUpdateNode" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                with_editor(script, |e| {
                    e.guard("updateNode")?;
                    e.update_node_with_layout(g, &id, changes)
                })?;
            }
            "beginNodePreview" => {
                let label = optional_text(op, "label")?.unwrap_or_else(|| JsString::from("Update"));
                with_editor(script, |e| {
                    e.guard("beginNodePreview")?;
                    e.begin_node_preview(g, label)?;
                    e.layout.driver_preview_closed = Some(false);
                    Ok(())
                })?;
            }
            "cancelNodePreviews" => with_editor(script, |e| {
                e.guard("cancelNodePreviews")?;
                e.cancel_node_previews(g)
            })?,
            "previewUpdate" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                with_editor(script, |e| e.preview_update(g, &id, changes))?;
            }
            "previewCommit" => with_editor(script, |e| e.commit_preview(g))?,
            "previewCancel" => with_editor(script, |e| e.cancel_preview(g))?,
            "previewClosed" => {
                // Only the driver's own `beginNodePreview` is in its map (`e2.ts` `previews`).
                let closed = with_editor(script, |e| {
                    Ok(e.layout.driver_preview_closed.unwrap_or(true))
                })?;
                return Ok(closed.to_string());
            }
            "setLayoutMode" => {
                let id = text(op, "id")?;
                let to = one_of(op, "mode", &["NONE", "HORIZONTAL", "VERTICAL", "GRID"])?;
                with_editor(script, |e| {
                    e.guard("setLayoutMode")?;
                    e.set_layout_mode(g, &id, to)
                })?;
            }
            "setLayoutPositioning" => {
                let ids = id_list(op, "ids")?;
                let to = one_of(op, "positioning", &["AUTO", "ABSOLUTE"])?;
                with_editor(script, |e| {
                    e.guard("setLayoutPositioning")?;
                    e.set_layout_positioning(g, &ids, to)
                })?;
            }
            "setGridPlacement" => {
                let ids = id_list(op, "ids")?;
                let patch = PlacementPatch {
                    column: optional_num(op, "column")?,
                    row: optional_num(op, "row")?,
                    column_span: optional_num(op, "columnSpan")?,
                    row_span: optional_num(op, "rowSpan")?,
                };
                with_editor(script, |e| {
                    e.guard("setGridPlacement")?;
                    e.set_grid_placement(g, &ids, patch)
                })?;
            }
            "evaluateNumberExpression" => {
                let expression = String::from_utf16_lossy(&text(op, "expression")?.0);
                let current = num_arg(op, "current")?;
                let max = optional_num(op, "max")?.unwrap_or(f64::INFINITY);
                let mixed = optional_bool(op, "mixed")?.unwrap_or(false);
                return Ok(
                    match crate::panel::evaluate_number_expression(&expression, current, max, mixed)
                    {
                        Ok((value, kind)) => format!(
                            r#"{{"ok":true,"value":{},"kind":"{kind}"}}"#,
                            enc_num(value)
                        ),
                        Err(error) => format!(r#"{{"ok":false,"error":"{error}"}}"#),
                    },
                );
            }
            "clampNumberValue" => {
                let value = num_arg(op, "value")?;
                let min = optional_num(op, "min")?.unwrap_or(f64::NEG_INFINITY);
                let max = optional_num(op, "max")?.unwrap_or(f64::INFINITY);
                return Ok(enc_num(crate::panel::clamp_number_value(value, min, max)));
            }
            "normalizeNumberValue" => {
                let value = num_arg(op, "value")?;
                return Ok(enc_num(crate::panel::normalize_number_value(value)));
            }
            "panelNumber" => {
                let value = num_arg(op, "value")?;
                return Ok(enc_num(crate::panel::panel_number(value)));
            }
            "panelPosition" | "panelRotation" => {
                let id = text(op, "id")?;
                let Some(node) = g.node(&id) else {
                    return Ok("null".to_owned());
                };
                if name == "panelRotation" {
                    return Ok(enc_num(crate::panel::panel_rotation(node, g)));
                }
                let (x, y) = crate::panel::panel_position(node, g);
                return Ok(format!(r#"{{"x":{},"y":{}}}"#, enc_num(x), enc_num(y)));
            }
            "panelPositionChange" => {
                let id = text(op, "id")?;
                let horizontal = one_of(op, "axis", &["x", "y"])? == "x";
                let value = num_arg(op, "value")?;
                let Some(node) = g.node(&id) else {
                    return Ok("null".to_owned());
                };
                let (x, y) = crate::panel::panel_position_change(node, g, horizontal, value);
                return Ok(format!(r#"{{"x":{},"y":{}}}"#, enc_num(x), enc_num(y)));
            }
            "panelRotationChange" => {
                let id = text(op, "id")?;
                let degrees = num_arg(op, "degrees")?;
                let Some(node) = g.node(&id) else {
                    return Ok("null".to_owned());
                };
                let rotation = crate::panel::panel_rotation_change(node, g, degrees);
                return Ok(format!(r#"{{"rotation":{}}}"#, enc_num(rotation)));
            }
            "reorderChildWithUndo" => {
                let id = text(op, "id")?;
                let parent = text(op, "parentId")?;
                let index = num_arg(op, "index")?;
                with_editor(script, |e| {
                    e.guard("reorderChildWithUndo")?;
                    e.reorder_child_with_undo(g, &id, &parent, index)
                })?;
            }
            "removeGridTrack" => {
                let id = text(op, "id")?;
                let prop = match one_of(op, "prop", &["gridTemplateColumns", "gridTemplateRows"])? {
                    "gridTemplateColumns" => TrackProp::Columns,
                    _ => TrackProp::Rows,
                };
                let index = num_arg(op, "index")?;
                with_editor(script, |e| {
                    e.guard("removeGridTrack")?;
                    e.remove_grid_track(g, &id, prop, index)
                })?;
            }
            _ => return Err(String::new()),
        }
        Ok(UNDEFINED.to_owned())
    };
    matches!(
        name,
        "computeLayout"
            | "computeAllLayouts"
            | "runLayoutForNode"
            | "runLayoutForParents"
            | "nudgeSelected"
            | "flushNudge"
            | "wrapInAutoLayout"
            | "editorUpdateNode"
            | "beginNodePreview"
            | "cancelNodePreviews"
            | "previewUpdate"
            | "previewCommit"
            | "previewCancel"
            | "previewClosed"
            | "setLayoutMode"
            | "setLayoutPositioning"
            | "setGridPlacement"
            | "removeGridTrack"
            | "reorderChildWithUndo"
            | "panelNumber"
            | "evaluateNumberExpression"
            | "clampNumberValue"
            | "normalizeNumberValue"
            | "panelPosition"
            | "panelRotation"
            | "panelPositionChange"
            | "panelRotationChange"
    )
    .then(|| run(script, g))
}
