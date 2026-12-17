//! Slice E6 of the Core engine (`MAP.md` row 2.1): text editing in a headless editor
//! (`editor/text.ts`, `editor/text/{session,selection-style,hyperlink}.ts`), the text engine pieces
//! it reaches (`text/character-style.ts`, `text/hyperlink.ts`, the estimate path of
//! `layout/text-measurement.ts` and `layout/text-auto-resize.ts`), the editor's `updateNode` on
//! text and its `updateNodeWithUndo`, and the parity driver's operations for them
//! (`rust/parity/core-engine/e6.ts`).

mod edit;
mod engine;
mod fonts;
mod lists;
mod measure;
mod style;

use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::group_bounds::GroupFit;
use scene_graph::scene::slots::SlotClaimSnapshot;
use scene_graph::types::{InstanceOverrideState, JsString, NodePatch, SceneNode, Val};
use sg_script::encode::{UNDEFINED, enc_js, enc_num, enc_patch};
use sg_script::read::{field, invalid, node_fields, num, optional_text, text, text_or_null};
use sg_script::{Op, Script};

use crate::R;
use crate::driver::with_editor;

pub(crate) use edit::Snapshot;
pub(crate) use fonts::load_bound_fonts;

/// The headless estimate of a text node's size (`measureTextForLayout` on the estimate path).
pub fn text_size(node: &SceneNode, max_width: Option<f64>) -> (f64, f64) {
    measure::estimate(node, max_width, None)
}

/// `measureTextForLayout` with the installed measurer, for callers outside the editor.
pub fn measured_text_size(node: &SceneNode, max_width: Option<f64>) -> (f64, f64) {
    measure_text_for_layout(node, max_width, None)
}

/// `text_size` with the loaded faces of the editor measuring it.
pub(crate) fn text_size_with(
    node: &SceneNode,
    max_width: Option<f64>,
    fonts: Option<&crate::e10::Fonts>,
) -> (f64, f64) {
    measure::estimate(node, max_width, fonts)
}
pub use measure::size_auto_resizing_text;
pub(crate) use measure::{
    auto_width_wrap_width, measure_auto_width_text, measure_text_for_layout,
    path_text_edit_changes, text_auto_resize_changes,
};
pub(crate) use style::{
    character_styles, node_style, picked as style_fields, style_runs_with_patch, text_style_changes,
};

/// The text editing state of a headless editor (`createTextActions`, text.ts:104).
#[derive(Clone, Debug)]
pub struct State {
    /// `ctx.state.editingTextId`.
    pub editing_text_id: Option<JsString>,
    /// The node of `activeSession`.
    session: Option<JsString>,
    /// `inEditHistory`, `inEditHistoryIndex`.
    history: Vec<Snapshot>,
    index: i64,
}

impl Default for State {
    fn default() -> Self {
        State {
            editing_text_id: None,
            session: None,
            history: Vec::new(),
            index: -1,
        }
    }
}

/// What an undo step of this slice does.
#[derive(Clone, Debug)]
pub enum Act {
    /// `graph.updateNode(id, patch)`, `recordInstanceOverride(graph, id, overridden)` when any,
    /// then `runChangedLayout(id, changed)` (nodes.ts:157).
    Write {
        id: JsString,
        patch: NodePatch,
        changed: NodePatch,
        overridden: Vec<JsString>,
    },
    /// The inverse of an update (nodes.ts:163): the previous fields, the instance's overrides as
    /// they were, the slot claim released, then `runChangedLayout(id, changed)`.
    Restore {
        id: JsString,
        previous: NodePatch,
        owner: Option<(JsString, InstanceOverrideState)>,
        slot: Option<Rc<SlotClaimSnapshot>>,
        changed: NodePatch,
    },
    /// `redoGroupFit` (`true`) or `undoGroupFit` (`false`) of an update's group fit.
    Fit(Rc<GroupFit>, bool),
}

/// `range` of `setTextHyperlink`: missing, or a list of two numbers.
fn link_range(op: Op<'_>) -> R<Option<(f64, f64)>> {
    let Some(json) = field(op, "range") else {
        return Ok(None);
    };
    match Val::revive(json.clone()) {
        Val::Arr(items) => match items.as_slice() {
            [Val::Num(a), Val::Num(b)] => Ok(Some((*a, *b))),
            _ => Err(invalid("\"range\" must be a list of two numbers")),
        },
        _ => Err(invalid("\"range\" must be a list of two numbers")),
    }
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn patch_or_null(patch: Option<NodePatch>) -> String {
    patch.map_or_else(|| "null".to_owned(), |p| enc_patch(&p))
}

/// The slice's operations, tried after E1's.
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    if engine::OPS.contains(&name) {
        return Some(engine::op(g, name, op));
    }
    let run = |script: &mut Script, g: &mut Graph| -> R<String> {
        match name {
            "editorUpdateNode" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                with_editor(script, |e| e.guard("updateNode"))?;
                with_editor(script, |e| e.update_node(g, &id, &changes))?;
            }
            "editorUpdateNodeWithUndo" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                let label = optional_text(op, "label")?.unwrap_or_else(|| JsString::from("Update"));
                with_editor(script, |e| {
                    e.guard("updateNodeWithUndo")?;
                    e.update_node_with_undo(g, &id, &changes, label)
                })?;
            }
            "startTextEditing" => {
                let id = text(op, "id")?;
                with_editor(script, |e| {
                    e.guard("startTextEditing")?;
                    e.start_text_editing(g, &id);
                    Ok(())
                })?;
            }
            "commitTextEdit" => with_editor(script, |e| {
                e.guard("commitTextEdit")?;
                e.commit_text_edit();
                Ok(())
            })?,
            "updateTextEditNode" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                with_editor(script, |e| {
                    e.guard("updateTextEditNode")?;
                    e.update_text_edit_node(g, &id, &changes)
                })?;
            }
            "captureInEditSnapshot" => {
                text(op, "text")?;
                num(op, "cursor")?;
                if !matches!(field(op, "selectionAnchor"), Some(Json::Null)) {
                    num(op, "selectionAnchor")?;
                }
                with_editor(script, |e| {
                    e.guard("captureInEditSnapshot")?;
                    e.capture_in_edit_snapshot(g);
                    Ok(())
                })?;
            }
            "undoInEdit" | "redoInEdit" => {
                let moved = with_editor(script, |e| {
                    e.guard(name)?;
                    if name == "undoInEdit" {
                        e.undo_in_edit(g)
                    } else {
                        e.redo_in_edit(g)
                    }
                })?;
                return Ok(bool_text(moved));
            }
            "clearInEditHistory" => with_editor(script, |e| {
                e.guard("clearInEditHistory")?;
                e.clear_in_edit_history();
                Ok(())
            })?,
            "editingTextId" => {
                let id = with_editor(script, |e| Ok(e.e6.editing_text_id.clone()))?;
                return Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)));
            }
            "getTextSelectionStyle" => {
                let id = text(op, "id")?;
                let style = with_editor(script, |e| {
                    e.guard("getTextSelectionStyle")?;
                    e.text_selection_style(g.node(&id))
                })?;
                return Ok(patch_or_null(style));
            }
            "isTextStyleMixed" => {
                let id = text(op, "id")?;
                let key = text(op, "key")?;
                let mixed = with_editor(script, |e| {
                    e.guard("isTextStyleMixed")?;
                    Ok(e.is_text_style_mixed(g, &id, &key.0))
                })?;
                return Ok(bool_text(mixed));
            }
            "layerChanges" => {
                let id = text(op, "id")?;
                let changes = node_fields(op, "changes")?;
                let out = with_editor(script, |e| {
                    e.guard("layerChanges")?;
                    Ok(e.layer_changes(g, &id, &changes))
                })?;
                return Ok(enc_patch(&out));
            }
            "getTextHyperlink" => {
                let id = text(op, "id")?;
                let state = with_editor(script, |e| {
                    e.guard("getTextHyperlink")?;
                    Ok(e.text_hyperlink(g, &id))
                })?;
                let Some((start, end, link)) = state else {
                    return Ok("null".to_owned());
                };
                let link = engine::range_link_out(&link);
                return Ok(format!(
                    "{{\"nodeId\":{},\"start\":{},\"end\":{},\"link\":{link}}}",
                    enc_js(&id),
                    enc_num(start),
                    enc_num(end)
                ));
            }
            "setTextHyperlink" => {
                let id = text(op, "id")?;
                let url = text_or_null(op, "url")?;
                let range = link_range(op)?;
                let set = with_editor(script, |e| {
                    e.guard("setTextHyperlink")?;
                    e.set_text_hyperlink(g, &id, url.as_ref(), range)
                })?;
                return Ok(bool_text(set));
            }
            "hyperlinkAtPoint" => {
                num(op, "x")?;
                num(op, "y")?;
                // No renderer lays out the paragraphs to hit test (hyperlink.ts:122).
                with_editor(script, |e| e.guard("hyperlinkAtPoint"))?;
                return Ok("null".to_owned());
            }
            _ => return Err(invalid("unknown operation")),
        }
        Ok(UNDEFINED.to_owned())
    };
    const OPS: [&str; 16] = [
        "editorUpdateNode",
        "editorUpdateNodeWithUndo",
        "startTextEditing",
        "commitTextEdit",
        "updateTextEditNode",
        "captureInEditSnapshot",
        "undoInEdit",
        "redoInEdit",
        "clearInEditHistory",
        "editingTextId",
        "getTextSelectionStyle",
        "isTextStyleMixed",
        "layerChanges",
        "getTextHyperlink",
        "setTextHyperlink",
        "hyperlinkAtPoint",
    ];
    if !OPS.contains(&name) {
        return None;
    }
    Some(run(script, g))
}
