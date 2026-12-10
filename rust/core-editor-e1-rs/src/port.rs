//! The Rust port of `editor.ts` (slice E1a of the Core engine): the shared S1 interpreter of
//! `rust/shared/sg-script`, the S4/S6 and S3 operations chained after it, and the editor
//! operations on `rust/shared/core-editor`.

#![forbid(unsafe_code)]

use core_editor::structure_ops::ZOrder;
use core_editor::{ContainerType, Editor};
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::encode::{UNDEFINED, enc_ids, enc_js};
use sg_script::read::{field, invalid, optional_bool, optional_text, text};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// The script's editor (`editors` in `editor.ts`).
#[derive(Default)]
struct Slot(Option<Editor>);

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

fn bool_text(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

fn label_text(label: Option<&JsString>) -> String {
    label.map_or_else(|| "null".to_owned(), enc_js)
}

fn id_or_null(id: Option<JsString>) -> String {
    label_text(id.as_ref())
}

const EDITOR_OPS: [&str; 21] = [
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
    "undoAction",
    "redoAction",
    "editorState",
    "editorEvents",
];

/// `editorOps(name, op, graph)`.
fn editor_op(e: &mut Editor, g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    let undefined = || Ok(UNDEFINED.to_owned());
    match name {
        "select" => {
            let ids = id_list(op, "ids")?;
            let additive = optional_bool(op, "additive")?.unwrap_or(false);
            e.select(g, &ids, additive)?;
            undefined()
        }
        "clearSelection" => {
            e.clear_selection();
            undefined()
        }
        "selectAll" => {
            e.select_all(g);
            undefined()
        }
        "selectInverse" => {
            e.select_inverse(g);
            undefined()
        }
        "enterContainer" => {
            e.enter_container(text(op, "id")?);
            undefined()
        }
        "groupSelected" => Ok(id_or_null(e.wrap_selection(g, ContainerType::Group)?)),
        "frameSelection" => Ok(id_or_null(e.wrap_selection(g, ContainerType::Frame)?)),
        "ungroupSelected" => {
            e.ungroup_selected(g)?;
            undefined()
        }
        "reparentNodes" => {
            let ids = id_list(op, "ids")?;
            let parent = text(op, "parentId")?;
            Ok(bool_text(e.reparent_nodes(g, &ids, &parent)?).to_owned())
        }
        "setChildOrder" => {
            let label = optional_text(op, "label")?;
            let parent = text(op, "parentId")?;
            let order = id_list(op, "order")?;
            let label = label.unwrap_or_else(|| JsString::from("Reorder"));
            e.set_child_order(g, &parent, &order, &label)?;
            undefined()
        }
        "bringForward" | "sendBackward" | "bringToFront" | "sendToBack" => {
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
            e.toggle_node_lock(g, &id)?;
            undefined()
        }
        "toggleLock" => {
            e.toggle_lock(g)?;
            undefined()
        }
        "renameNode" => {
            let id = text(op, "id")?;
            let name = text(op, "name")?;
            e.rename_node(g, &id, &name)?;
            undefined()
        }
        "undoAction" | "redoAction" => {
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

/// `coreEngineOps`: the editor ops, then the S4/S6 and S3 ops, then S1.
fn core_engine_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    script.with_slice_state(|_, s: &mut Slot| {
        if let Some(editor) = s.0.as_mut() {
            editor.observe(g);
        }
    });
    if name == "editorCreate" {
        let exists = script.with_slice_state(|_, s: &mut Slot| s.0.is_some());
        if exists {
            return Some(Err(invalid("editor already exists")));
        }
        return Some(Editor::new(g).map(|editor| {
            script.with_slice_state(|_, s: &mut Slot| s.0 = Some(editor));
            UNDEFINED.to_owned()
        }));
    }
    if EDITOR_OPS.contains(&name) {
        let Some(mut editor) = script.with_slice_state(|_, s: &mut Slot| s.0.take()) else {
            return Some(Err(invalid("no editor")));
        };
        let result = editor_op(&mut editor, g, name, op);
        script.with_slice_state(|_, s: &mut Slot| s.0 = Some(editor));
        return Some(result);
    }
    sg_instance_ops::instance_ops(script, g, name, op)
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runEditorScript` (`editor.ts:171`).
pub fn run_editor_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, core_engine_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_and_undoes() {
        let script = r#"[{"op":"editorCreate"},{"op":"createNode","type":"RECTANGLE","parent":"0:2","fields":{"x":10,"y":10,"width":20,"height":20}},{"op":"select","ids":["0:3"]},{"op":"groupSelected"},{"op":"undoAction"},{"op":"editorState"}]"#;
        let out = run_editor_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"$undefined":true}},{"ok":"0:3"},{"ok":{"$undefined":true}},{"ok":"0:4"},{"ok":{"$undefined":true}},{"ok":{"canRedo":true,"canUndo":false,"currentPageId":"0:2","enteredContainerId":null,"historyChanges":2,"redoLabel":"Create group","selectedIds":["0:3"],"undoLabel":null}}]"#),
            "{out}"
        );
    }
}
