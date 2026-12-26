//! The Rust side of the slice E1 parity drivers (`rust/parity/core-engine/editor/ops.ts`): the
//! editor operations on [`Editor`], chained before the S4/S6 and S3 operations on the shared S1
//! interpreter of `sg-script`.
//!
//! A later slice chains its own operations after E1's: its `ExtraOps` function calls
//! [`editor_ops`] with its slice function, which reads the script's editor with [`with_editor`].

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, encode_node};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js};
use sg_script::read::{
    field, invalid, num, optional_bool, optional_num, optional_text, text, text_or_null,
};
use sg_script::{Op, Script};

use crate::structure::ContainerType;
use crate::structure::ZOrder;
use crate::view::{AutoLayoutHover, InsertIndicator, TOOLS};
use crate::{Editor, R};

/// A slice's own operations, as `ExtraOps`: `None` for an op that is not one.
pub type SliceOps = fn(&mut Script, &mut Graph, &str, Op<'_>) -> Option<R<String>>;

/// The script's editor and the recorder of the graph events it renders on (`editors`).
#[derive(Default)]
struct Slot {
    editor: Option<Editor>,
    recorder: Option<usize>,
}

/// Swaps the script's editor slot with `editor`: a host lends the editor it owns to a script for
/// one operation without cloning it, and calls this again with an empty `Option` to take it back.
pub fn swap_editor(script: &mut Script, editor: &mut Option<Editor>) {
    script.with_slice_state(|_, s: &mut Slot| std::mem::swap(&mut s.editor, editor));
}

/// Runs `f` with the script's editor; `InvalidOp: no editor` before `editorCreate`.
pub fn with_editor<T>(script: &mut Script, f: impl FnOnce(&mut Editor) -> R<T>) -> R<T> {
    let Some(mut editor) = script.with_slice_state(|_, s: &mut Slot| s.editor.take()) else {
        return Err(invalid("no editor"));
    };
    let result = f(&mut editor);
    script.with_slice_state(|_, s: &mut Slot| s.editor = Some(editor));
    result
}

/// `with_editor`, but an operation that needs no editor to have been created runs on a transient
/// one (TS's `importDesignSystemFiles` takes only the graph); the transient editor is dropped.
pub(crate) fn with_editor_or_transient<T>(
    script: &mut Script,
    g: &mut Graph,
    f: impl FnOnce(&mut Editor, &mut Graph) -> R<T>,
) -> R<T> {
    if script.with_slice_state(|_, s: &mut Slot| s.editor.is_some()) {
        return with_editor(script, |editor| f(editor, g));
    }
    let mut editor = Editor::new(g)?;
    editor.view.op_flags = g.flags();
    f(&mut editor, g)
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

/// `choice(op, key, options)`: one of `options`.
fn choice(op: Op<'_>, key: &str, options: &[&'static str]) -> R<&'static str> {
    let value = text(op, key)?;
    options
        .iter()
        .find(|o| value == ***o)
        .copied()
        .ok_or_else(|| invalid(format!("\"{key}\" must be one of {}", options.join(", "))))
}

fn optional_choice(op: Op<'_>, key: &str, options: &[&'static str]) -> R<Option<&'static str>> {
    match field(op, key) {
        None => Ok(None),
        Some(_) => choice(op, key, options).map(Some),
    }
}

/// `flag(op, key)`: a boolean that must be given.
fn flag(op: Op<'_>, key: &str) -> R<bool> {
    optional_bool(op, key)?.ok_or_else(|| invalid(format!("\"{key}\" must be a boolean")))
}

/// `bindings(op)`: `{libraryId, revisionId, enabled}` from `set`.
fn bindings(op: Op<'_>) -> R<Vec<(JsString, JsString, bool)>> {
    let bad = || invalid("\"set\" must be a list of library bindings");
    let items = match field(op, "set") {
        None | Some(Json::Null) => return Ok(Vec::new()),
        Some(Json::Arr(items)) => items,
        Some(_) => return Err(bad()),
    };
    items
        .iter()
        .map(|item| {
            let Json::Obj(entries) = item else {
                return Err(bad());
            };
            let get = |key: &str| {
                entries
                    .iter()
                    .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
                    .map(|(_, v)| v)
            };
            match (get("libraryId"), get("revisionId"), get("enabled")) {
                (
                    Some(Json::Str(library)),
                    Some(Json::Str(revision)),
                    Some(Json::Bool(enabled)),
                ) => Ok((
                    JsString(library.clone()),
                    JsString(revision.clone()),
                    *enabled,
                )),
                _ => Err(bad()),
            }
        })
        .collect()
}

/// `positions(op)`: `{id, x, y}` entries from `originals`, as a map by id in first-seen order.
fn positions(op: Op<'_>) -> R<Vec<(JsString, f64, f64)>> {
    let bad = || invalid("\"originals\" must be a list of {id, x, y}");
    let items = match field(op, "originals") {
        None | Some(Json::Null) => return Ok(Vec::new()),
        Some(Json::Arr(items)) => items,
        Some(_) => return Err(bad()),
    };
    let mut map: Vec<(JsString, f64, f64)> = Vec::new();
    for item in items {
        let (Some(Json::Str(id)), Some(Json::Num(x)), Some(Json::Num(y))) =
            (item.get("id"), item.get("x"), item.get("y"))
        else {
            return Err(bad());
        };
        let id = JsString(id.clone());
        match map.iter_mut().find(|(k, ..)| *k == id) {
            Some(slot) => *slot = (id, *x, *y),
            None => map.push((id, *x, *y)),
        }
    }
    Ok(map)
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn label_text(label: Option<&JsString>) -> String {
    label.map_or_else(|| "null".to_owned(), enc_js)
}

const E1A_OPS: [&str; 25] = [
    "select",
    "clearSelection",
    "selectAll",
    "selectInverse",
    "enterContainer",
    "groupSelected",
    "frameSelection",
    "ungroupSelected",
    "reparentNodes",
    "setChildOrder",
    "bringForward",
    "sendBackward",
    "bringToFront",
    "sendToBack",
    "toggleNodeLock",
    "toggleLock",
    "renameNode",
    "previewRenameSelected",
    "renameSelected",
    "undoAction",
    "redoAction",
    "editorState",
    "editorEvents",
    "layerTypeOptions",
    "convertLayerType",
];

/// The E1a operations (`editorOps`).
fn e1a_op(e: &mut Editor, g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    let undefined = || Ok(UNDEFINED.to_owned());
    match name {
        "select" => {
            let ids = id_list(op, "ids")?;
            let additive = optional_bool(op, "additive")?.unwrap_or(false);
            e.guard(name)?;
            e.select(g, &ids, additive)?;
            undefined()
        }
        "clearSelection" | "selectAll" | "selectInverse" => {
            e.guard(name)?;
            match name {
                "clearSelection" => e.clear_selection(),
                "selectAll" => e.select_all(g),
                _ => e.select_inverse(g),
            }
            undefined()
        }
        "enterContainer" => {
            let id = text(op, "id")?;
            e.guard(name)?;
            e.enter_container(id);
            undefined()
        }
        "groupSelected" | "frameSelection" => {
            e.guard(name)?;
            let ty = if name == "groupSelected" {
                ContainerType::Group
            } else {
                ContainerType::Frame
            };
            Ok(label_text(e.wrap_selection(g, ty)?.as_ref()))
        }
        "ungroupSelected" => {
            e.guard(name)?;
            e.ungroup_selected(g)?;
            undefined()
        }
        "reparentNodes" => {
            let ids = id_list(op, "ids")?;
            let parent = text(op, "parentId")?;
            e.guard(name)?;
            Ok(bool_text(e.reparent_nodes(g, &ids, &parent)?))
        }
        "setChildOrder" => {
            let label = optional_text(op, "label")?;
            let parent = text(op, "parentId")?;
            let order = id_list(op, "order")?;
            e.guard(name)?;
            let label = label.unwrap_or_else(|| JsString::from("Reorder"));
            e.set_child_order(g, &parent, &order, &label)?;
            undefined()
        }
        "bringForward" | "sendBackward" | "bringToFront" | "sendToBack" => {
            e.guard(name)?;
            let order = match name {
                "bringForward" => ZOrder::BringForward,
                "sendBackward" => ZOrder::SendBackward,
                "bringToFront" => ZOrder::BringToFront,
                _ => ZOrder::SendToBack,
            };
            e.move_in_z_order(g, order)?;
            undefined()
        }
        "toggleNodeLock" => {
            let id = text(op, "id")?;
            e.guard(name)?;
            e.toggle_node_lock(g, &id)?;
            undefined()
        }
        "toggleLock" => {
            e.guard(name)?;
            e.toggle_lock(g)?;
            undefined()
        }
        "renameNode" => {
            let id = text(op, "id")?;
            let new_name = text(op, "name")?;
            e.guard(name)?;
            e.rename_node(g, &id, &new_name)?;
            undefined()
        }
        "previewRenameSelected" => {
            let pattern = text(op, "match")?;
            let replacement = text(op, "replacement")?;
            let start_number = num(op, "startNumber")?;
            e.guard(name)?;
            let (names, invalid) =
                e.preview_rename_selected(g, &pattern, &replacement, start_number);
            let list: Vec<String> = names
                .iter()
                .map(|(id, name)| format!("[{},{}]", enc_js(id), enc_js(name)))
                .collect();
            let error = if invalid {
                r#""invalid-pattern""#
            } else {
                "null"
            };
            Ok(format!(
                r#"{{"names":[{}],"error":{}}}"#,
                list.join(","),
                error
            ))
        }
        "renameSelected" => {
            let pattern = text(op, "match")?;
            let replacement = text(op, "replacement")?;
            let start_number = num(op, "startNumber")?;
            e.guard(name)?;
            e.rename_selected(g, &pattern, &replacement, start_number)?;
            undefined()
        }
        "layerTypeOptions" => {
            let id = text(op, "id")?;
            let Some(node) = g.node(&id) else {
                return undefined();
            };
            let options = crate::layer_type_options(g, node);
            Ok(format!(
                r#"{{"FRAME":{},"GROUP":{},"SECTION":{}}}"#,
                bool_text(options.frame),
                bool_text(options.group),
                bool_text(options.section)
            ))
        }
        "convertLayerType" => {
            let id = text(op, "id")?;
            let name_ty = choice(op, "type", &["FRAME", "GROUP", "SECTION"])?;
            let ty = crate::LayerType::parse(name_ty)
                .ok_or_else(|| invalid("\"type\" must be one of FRAME, GROUP, SECTION"))?;
            e.guard(name)?;
            e.convert_layer_type(g, &id, ty)?;
            undefined()
        }
        "undoAction" | "redoAction" => {
            e.guard(name)?;
            e.undo_or_redo(g, name == "redoAction")?;
            undefined()
        }
        "editorState" => Ok(format!(
            r#"{{"canRedo":{},"canUndo":{},"currentPageId":{},"enteredContainerId":{},"historyChanges":{},"redoLabel":{},"selectedIds":{},"undoLabel":{}}}"#,
            bool_text(e.undo.can_redo()),
            bool_text(e.undo.can_undo()),
            enc_js(&e.state.current_page_id),
            label_text(e.state.entered_container_id.as_ref()),
            e.undo.changes(),
            label_text(e.undo.redo_label()),
            enc_ids(&e.state.selected_ids),
            label_text(e.undo.undo_label()),
        )),
        "editorEvents" => {
            let drained: Vec<String> = e
                .selection_events
                .drain(..)
                .map(|(selected, previous)| {
                    format!("[{},{}]", enc_ids(&selected), enc_ids(&previous))
                })
                .collect();
            Ok(format!("[{}]", drained.join(",")))
        }
        _ => Err(invalid("unknown operation")),
    }
}

/// The E1b operations (`e1bOps`); `None` for a name that is not one.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per operation, as in the TS driver"
)]
fn e1b_op(e: &mut Editor, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    let undefined = || Ok(UNDEFINED.to_owned());
    let run = |e: &mut Editor, g: &mut Graph| -> R<String> {
        match name {
            "selectChildren" | "selectParent" | "selectNextSibling" | "selectPreviousSibling" => {
                e.guard(name)?;
                match name {
                    "selectChildren" => e.select_children(g)?,
                    "selectParent" => e.select_parent(g)?,
                    "selectNextSibling" => e.select_sibling(g, 1)?,
                    _ => e.select_sibling(g, -1)?,
                }
                undefined()
            }
            "selectAtPoint" => {
                let x = num(op, "x")?;
                let y = num(op, "y")?;
                e.guard(name)?;
                e.select_at_point(g, x, y)?;
                undefined()
            }
            "hitTestAtPoint" => {
                num(op, "x")?;
                num(op, "y")?;
                optional_bool(op, "deep")?;
                e.guard(name)?;
                // No renderer, so nothing is hit (hit-test.ts:19).
                Ok("null".to_owned())
            }
            "enterContainerOf" => {
                let id = text(op, "id")?;
                e.guard(name)?;
                e.enter_container_of(g, &id);
                undefined()
            }
            "exitContainer" | "exitContainers" | "validateEnteredContainer" => {
                e.guard(name)?;
                match name {
                    "exitContainer" => e.exit_container(g),
                    "exitContainers" => e.exit_containers(),
                    _ => e.validate_container(g),
                }
                undefined()
            }
            "getSelectedNodes" => {
                e.guard(name)?;
                let ids: Vec<JsString> = e.selected_nodes(g).iter().map(crate::node_id).collect();
                Ok(enc_ids(&ids))
            }
            "getSelectedNode" => {
                e.guard(name)?;
                Ok(e.selected_node(g)
                    .map_or_else(|| UNDEFINED.to_owned(), |n| enc_js(&crate::node_id(&n))))
            }
            "editorGetNode" => {
                let id = text(op, "id")?;
                e.guard("getNode")?;
                Ok(g.node(&id)
                    .map_or_else(|| UNDEFINED.to_owned(), encode_node))
            }
            "editorGetChildren" => {
                let id = text(op, "id")?;
                e.guard("getChildren")?;
                Ok(enc_ids(&g.get_children(&id)))
            }
            "editorGetPages" => {
                let internal = optional_bool(op, "includeInternal")?;
                e.guard("getPages")?;
                Ok(enc_ids(&g.get_pages(internal.unwrap_or(false))))
            }
            "setMarquee" => {
                let rect = match field(op, "x") {
                    None => None,
                    Some(_) => Some([
                        num(op, "x")?,
                        num(op, "y")?,
                        num(op, "width")?,
                        num(op, "height")?,
                    ]),
                };
                e.guard(name)?;
                e.set_marquee(rect);
                undefined()
            }
            "setHoveredNode"
            | "setCodeFocusNode"
            | "setRenamingLabel"
            | "setDropTarget"
            | "setLayoutSpacingPreview" => {
                let id = text_or_null(op, "id")?;
                e.guard(name)?;
                e.set_overlay_id(name, id);
                undefined()
            }
            "setTransforming" => {
                let transforming = flag(op, "transforming")?;
                e.guard(name)?;
                e.set_transforming(transforming);
                undefined()
            }
            "setMeasurementMode" => {
                let mode = choice(op, "mode", &["off", "shallow", "deep"])?;
                e.guard(name)?;
                e.set_measurement_mode(mode);
                undefined()
            }
            "setLayoutInsertIndicator" => {
                let indicator = match field(op, "parentId") {
                    None => None,
                    Some(_) => Some(InsertIndicator {
                        parent_id: text(op, "parentId")?,
                        index: num(op, "index")?,
                        x: num(op, "x")?,
                        y: num(op, "y")?,
                        length: num(op, "length")?,
                        direction: choice(op, "direction", &["HORIZONTAL", "VERTICAL"])?,
                    }),
                };
                e.guard(name)?;
                e.set_layout_insert_indicator(indicator);
                undefined()
            }
            "setAutoLayoutHover" => {
                let hover = match field(op, "nodeId") {
                    None => None,
                    Some(_) => Some(AutoLayoutHover {
                        node_id: text(op, "nodeId")?,
                        kind: choice(
                            op,
                            "kind",
                            &[
                                "frame",
                                "children",
                                "spacing",
                                "spacing-value",
                                "padding",
                                "padding-value",
                            ],
                        )?,
                        axis: optional_choice(op, "axis", &["primary", "counter"])?,
                        index: optional_num(op, "index")?,
                        side: optional_choice(op, "side", &["top", "right", "bottom", "left"])?,
                    }),
                };
                e.guard(name)?;
                e.set_auto_layout_hover(hover);
                undefined()
            }
            "requestRender" | "requestRefresh" | "requestRepaint" | "textSelectionChanged" => {
                e.guard(name)?;
                match name {
                    "requestRender" => e.request_render(),
                    "requestRefresh" => e.request_refresh(),
                    "requestRepaint" => e.request_repaint(),
                    _ => e.text_selection_changed(),
                }
                undefined()
            }
            "setNavigationPhase" => {
                let phase = choice(
                    op,
                    "phase",
                    &["idle", "pan", "zoom", "momentum", "settling"],
                )?;
                let input_at = optional_num(op, "inputAt")?;
                e.guard(name)?;
                e.set_navigation_phase(phase, input_at.unwrap_or(0.0));
                undefined()
            }
            "setTool" => {
                let tool = choice(op, "tool", &TOOLS)?;
                e.guard(name)?;
                e.set_active_tool(tool);
                undefined()
            }
            "setReadOnly" => {
                let read_only = flag(op, "readOnly")?;
                let comments = optional_bool(op, "comments")?;
                e.guard(name)?;
                e.set_read_only(g, read_only, comments)?;
                undefined()
            }
            "setDocumentKind" => {
                let kind = choice(op, "kind", &["design", "board"])?;
                e.guard(name)?;
                e.set_document_kind(g, kind);
                undefined()
            }
            "refreshDocumentSettings" => {
                e.guard(name)?;
                e.refresh_document_settings(g);
                undefined()
            }
            "setDocumentColorSpace" => {
                let space = choice(op, "colorSpace", &["srgb", "display-p3"])?;
                let mode = optional_choice(op, "mode", &["assign", "convert"])?;
                e.guard(name)?;
                e.set_document_color_space(g, space, mode.unwrap_or("assign"))?;
                undefined()
            }
            "updateEnabledLibraries" => {
                let set = bindings(op)?;
                let delete = id_list(op, "delete")?;
                e.guard(name)?;
                e.update_enabled_libraries(g, &delete, &set);
                undefined()
            }
            "startPlay" | "stopPlay" | "togglePlay" | "resetPlay" | "stopPresentation"
            | "togglePresentation" | "fitPresentation" | "stopShaderMode" | "toggleShaderMode" => {
                e.guard(name)?;
                match name {
                    "startPlay" => e.start_play(),
                    "stopPlay" => e.stop_play(),
                    "togglePlay" => e.toggle_play(),
                    "resetPlay" => e.reset_play(),
                    "stopPresentation" => e.stop_presentation(),
                    "togglePresentation" => e.toggle_presentation(g)?,
                    "fitPresentation" => e.fit_presentation(g),
                    "stopShaderMode" => e.stop_shader_mode(),
                    _ => e.toggle_shader_mode(g),
                }
                undefined()
            }
            "leaveCanvasView"
            | "presentNextSlide"
            | "presentPreviousSlide"
            | "canStartShaderMode" => {
                e.guard(name)?;
                Ok(bool_text(match name {
                    "leaveCanvasView" => e.leave_canvas_view(),
                    "presentNextSlide" => e.present_adjacent_slide(g, 1),
                    "presentPreviousSlide" => e.present_adjacent_slide(g, -1),
                    _ => e.can_start_shader_mode(g),
                }))
            }
            "setViewport" => {
                let pan_x = num(op, "panX")?;
                let pan_y = num(op, "panY")?;
                let zoom = num(op, "zoom")?;
                e.view.place = crate::view::Place { pan_x, pan_y, zoom };
                undefined()
            }
            "getSlides" => {
                e.guard(name)?;
                Ok(enc_ids(&e.get_slides(g)))
            }
            "getPresentation" => {
                e.guard(name)?;
                Ok(e.get_presentation(g)
                    .map_or_else(|| "null".to_owned(), |p| p.encode()))
            }
            "startPresentation" => {
                let slide = optional_text(op, "slideId")?;
                e.guard(name)?;
                Ok(bool_text(e.start_presentation(g, slide.as_ref())?))
            }
            "presentSlide" => {
                let slide = text(op, "slideId")?;
                e.guard(name)?;
                Ok(bool_text(e.present_slide(g, &slide)))
            }
            "setPresentationScale" => {
                let scale = choice(op, "scale", &["fit", "actual"])?;
                e.guard(name)?;
                e.set_presentation_scale(g, scale);
                undefined()
            }
            "scrollPresentation" => {
                let dx = num(op, "dx")?;
                let dy = num(op, "dy")?;
                e.guard(name)?;
                Ok(bool_text(e.scroll_presentation(g, dx, dy)))
            }
            "getShaderMode" => {
                e.guard(name)?;
                Ok(e.get_shader_mode(g)
                    .map_or_else(|| "null".to_owned(), |m| m.encode()))
            }
            "startShaderMode" => {
                let node = optional_text(op, "nodeId")?;
                let image = optional_text(op, "image")?;
                e.guard(name)?;
                Ok(bool_text(e.start_shader_mode(
                    g,
                    node.as_ref(),
                    image.as_ref(),
                )))
            }
            "maskSelected" => {
                e.guard(name)?;
                Ok(bool_text(e.mask_selected(g)?))
            }
            "setNodeVisibility" => {
                let id = text(op, "id")?;
                let visible = flag(op, "visible")?;
                e.guard(name)?;
                e.set_node_visibility(g, &id, visible)?;
                undefined()
            }
            "toggleNodeVisibility" => {
                let id = text(op, "id")?;
                e.guard(name)?;
                e.toggle_node_visibility(g, &id)?;
                undefined()
            }
            "toggleVisibility" => {
                e.guard(name)?;
                e.toggle_visibility(g)?;
                undefined()
            }
            "moveToPage" => {
                let page = text(op, "pageId")?;
                e.guard(name)?;
                e.move_to_page(g, &page)?;
                undefined()
            }
            "commitMove" => {
                let originals = positions(op)?;
                e.guard(name)?;
                e.commit_move(g, originals)?;
                undefined()
            }
            "commitRotation" => {
                let id = text(op, "id")?;
                let rotation = num(op, "rotation")?;
                e.guard(name)?;
                e.commit_rotation(g, &id, rotation)?;
                undefined()
            }
            "editorView" => Ok(e.view_readout(g)),
            "editorEventLog" => {
                let drained = std::mem::take(&mut e.view.log);
                Ok(format!("[{}]", drained.join(",")))
            }
            // INFALLIBLE: only names in `E1B_OPS` reach `run`.
            _ => Err(invalid("unknown operation")),
        }
    };
    E1B_OPS.contains(&name).then(|| run(e, g))
}

/// Before each script operation: the graph events delivered since the last one ask for their
/// renders, under the scope flags the last operation began with, and the wraps' containers follow
/// their layers.
pub(crate) fn settle(script: &mut Script, g: &mut Graph) {
    let Some(handle) = script.with_slice_state(|_, s: &mut Slot| s.recorder) else {
        return;
    };
    let recorded = script.take_recorded(handle);
    let flags = g.flags();
    script.with_slice_state(|_, s: &mut Slot| {
        if let Some(editor) = s.editor.as_mut() {
            let _ = editor.read_edits(g);
            editor.note_step(g);
            editor.observe_pencil_style(&recorded);
            let _ = editor.observe_page_color(g, &recorded);
            editor.observe_image_edit(g, &recorded);
            let _ = editor.observe_preview_events(g, &recorded);
            for event in &recorded {
                editor.request_render_for(event.flags);
            }
            editor.view.op_flags = flags;
            editor.observe(g);
        }
    });
}

/// `coreEngineOps`: `editorCreate`, the E1 operations, then `slice`'s, then the S4/S6 and S3 ops.
pub fn editor_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
    slice: Option<SliceOps>,
) -> Option<R<String>> {
    editor_ops_inner(script, g, name, op, slice)
        .map(|result| result.map_err(|error| crate::error::driver_text(&error)))
}

fn editor_ops_inner(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
    slice: Option<SliceOps>,
) -> Option<R<String>> {
    settle(script, g);
    if name == "editorCreate" {
        let exists = script.with_slice_state(|_, s: &mut Slot| s.editor.is_some());
        if exists {
            return Some(Err(invalid("editor already exists")));
        }
        let icons = match crate::e7::parse_icons(field(op, "icons")) {
            Ok(icons) => icons,
            Err(error) => return Some(Err(error)),
        };
        let theme = match optional_choice(op, "theme", &["light", "dark"]) {
            Ok(theme) => theme.map(|name| match name {
                "dark" => crate::e3::InterfaceTheme::Dark,
                _ => crate::e3::InterfaceTheme::Light,
            }),
            Err(error) => return Some(Err(error)),
        };
        let made = match theme {
            None => Editor::new(g),
            Some(_) => Editor::new_with_theme(g, theme),
        };
        return Some(made.map(|mut editor| {
            editor.e7.icons = icons;
            editor.view.op_flags = g.flags();
            let recorder = script.record_node_events(
                &["created", "updated", "deleted", "reparented", "reordered"],
                crate::e4::note_event,
            );
            let flow_events = script.record_node_events(
                &["created", "deleted", "reparented", "reordered"],
                crate::layout::keep_flow_event,
            );
            editor
                .layout
                .observe_flow_events(script.recorder_log(flow_events));
            let edits = script.record_node_events(
                &[
                    "created",
                    "updated",
                    "previewUpdated",
                    "deleted",
                    "reparented",
                    "reordered",
                ],
                crate::layout::keep_flow_event,
            );
            editor.observe_recorded_edits(script.recorder_log(edits));
            script.with_slice_state(|_, s: &mut Slot| {
                s.editor = Some(editor);
                s.recorder = Some(recorder);
            });
            UNDEFINED.to_owned()
        }));
    }
    if E1A_OPS.contains(&name) {
        return Some(with_editor(script, |e| e1a_op(e, g, name, op)));
    }
    let has_editor = script.with_slice_state(|_, s: &mut Slot| s.editor.is_some());
    if has_editor {
        let mut handled = None;
        let _ = with_editor(script, |e| {
            handled = e1b_op(e, g, name, op);
            Ok(())
        });
        if handled.is_some() {
            return handled;
        }
    } else if E1B_OPS.contains(&name) {
        return Some(Err(invalid("no editor")));
    }
    if let Some(slice) = slice
        && let Some(result) = slice(script, g, name, op)
    {
        return Some(result);
    }
    sg_instance_ops::instance_ops(script, g, name, op)
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// The E1b operations (`e1bOps`).
const E1B_OPS: [&str; 67] = [
    "selectChildren",
    "selectParent",
    "selectNextSibling",
    "selectPreviousSibling",
    "selectAtPoint",
    "hitTestAtPoint",
    "enterContainerOf",
    "exitContainer",
    "exitContainers",
    "validateEnteredContainer",
    "getSelectedNodes",
    "getSelectedNode",
    "editorGetNode",
    "editorGetChildren",
    "editorGetPages",
    "setMarquee",
    "setHoveredNode",
    "setCodeFocusNode",
    "setRenamingLabel",
    "setDropTarget",
    "setLayoutSpacingPreview",
    "setTransforming",
    "setMeasurementMode",
    "setLayoutInsertIndicator",
    "setAutoLayoutHover",
    "requestRender",
    "requestRefresh",
    "requestRepaint",
    "textSelectionChanged",
    "setNavigationPhase",
    "setTool",
    "setReadOnly",
    "setDocumentKind",
    "refreshDocumentSettings",
    "setDocumentColorSpace",
    "updateEnabledLibraries",
    "startPlay",
    "stopPlay",
    "togglePlay",
    "resetPlay",
    "stopPresentation",
    "togglePresentation",
    "fitPresentation",
    "stopShaderMode",
    "toggleShaderMode",
    "leaveCanvasView",
    "presentNextSlide",
    "presentPreviousSlide",
    "canStartShaderMode",
    "setViewport",
    "getSlides",
    "getPresentation",
    "startPresentation",
    "presentSlide",
    "setPresentationScale",
    "scrollPresentation",
    "getShaderMode",
    "startShaderMode",
    "maskSelected",
    "setNodeVisibility",
    "toggleNodeVisibility",
    "toggleVisibility",
    "moveToPage",
    "commitMove",
    "commitRotation",
    "editorView",
    "editorEventLog",
];

/// `coreEngineOps` with no slice of its own: the E1 drivers' `ExtraOps`.
pub fn e1_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    editor_ops(script, g, name, op, None)
}

/// `runEditorScript(script)`: the E1 operations on a fresh graph.
pub fn run_editor_script(script: &str) -> R<String> {
    sg_script::run_graph_script_with(script, e1_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A later slice's operations, chained as its driver chains them.
    fn slice_ops(
        script: &mut Script,
        _g: &mut Graph,
        name: &str,
        _op: Op<'_>,
    ) -> Option<R<String>> {
        (name == "sliceTool").then(|| {
            with_editor(script, |e| {
                Ok(sg_script::encode::enc_str(e.view.active_tool))
            })
        })
    }

    fn chained(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
        editor_ops(script, g, name, op, Some(slice_ops))
    }

    #[test]
    fn swap_editor_lends_and_takes_back_the_editor() {
        fn lending(
            script: &mut Script,
            g: &mut Graph,
            name: &str,
            _op: Op<'_>,
        ) -> Option<R<String>> {
            match name {
                "lendEditor" => match Editor::new(g) {
                    Ok(editor) => {
                        let mut slot: Option<Editor> = Some(editor);
                        swap_editor(script, &mut slot);
                        Some(Ok(UNDEFINED.to_owned()))
                    }
                    Err(error) => Some(Err(error)),
                },
                "takeEditor" => {
                    let mut slot: Option<Editor> = None;
                    swap_editor(script, &mut slot);
                    let tool = slot.map_or("none", |e| e.view.active_tool);
                    Some(Ok(sg_script::encode::enc_str(tool)))
                }
                _ => editor_ops(script, g, name, _op, None),
            }
        }
        let script = r#"[{"op":"lendEditor"},{"op":"setTool","tool":"PEN"},{"op":"takeEditor"},{"op":"setTool","tool":"HAND"}]"#;
        let out = sg_script::run_graph_script_with(script, lending).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"$undefined":true}},{"ok":{"$undefined":true}},{"ok":"PEN"},{"error":"InvalidOp: no editor"}]"#),
            "{out}"
        );
    }

    #[test]
    fn chains_a_slice_after_e1() {
        let script = r#"[{"op":"sliceTool"},{"op":"editorCreate"},{"op":"setTool","tool":"PEN"},{"op":"sliceTool"},{"op":"nope"}]"#;
        let out = sg_script::run_graph_script_with(script, chained).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"error":"InvalidOp: no editor"},{"ok":{"$undefined":true}},{"ok":{"$undefined":true}},{"ok":"PEN"},{"error":"InvalidOp: unknown operation"}]"#),
            "{out}"
        );
    }
}
