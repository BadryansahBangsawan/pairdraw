//! Components, variables counts and the design memory sections for `Shell` (milestone 4, slice U4).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use app_collab_extras::design_memory::{
    DesignMemoryUiState, create_design_memory_from_document, describe_design_memory_json,
    learn_design_memory, open_design_memory_dialog, toggle_design_examples,
};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{Color, Field, JsString, NodeField, NodePatch, SceneNode, Slot};
use serde_json::{Value, json};
use slint::ComponentHandle as _;

use super::{Shell, ToastTone, memory};
use crate::{App, MainWindow, U4};

fn owner_for_component_docs<'g>(g: &'g Graph, node: &'g SceneNode) -> Option<&'g SceneNode> {
    let t = node.type_.value()?.as_str();
    if t == "INSTANCE" {
        let main_id = g.instance_main_component(node.id.value()?)?;
        g.node(&main_id)
    } else if matches!(t, "COMPONENT" | "COMPONENT_SET") {
        Some(node)
    } else {
        None
    }
}

pub(super) fn js_str(s: &str) -> JsString {
    JsString::from(s)
}

pub(super) fn s_of(v: &JsString) -> String {
    String::from_utf16_lossy(&v.0)
}

pub(super) fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub(super) fn parse_hex_color(text: &str) -> Option<Color> {
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let parsed = match hex.len() {
        3 => {
            let mut full = String::with_capacity(6);
            for ch in hex.chars() {
                full.push(ch);
                full.push(ch);
            }
            full
        }
        6 | 8 => hex.to_owned(),
        _ => return None,
    };
    let r = u8::from_str_radix(&parsed[0..2], 16).ok()?;
    let g = u8::from_str_radix(&parsed[2..4], 16).ok()?;
    let b = u8::from_str_radix(&parsed[4..6], 16).ok()?;
    let a = if parsed.len() == 8 {
        u8::from_str_radix(&parsed[6..8], 16).ok()?
    } else {
        255
    };
    Some(Color {
        r: f64::from(r) / 255.0,
        g: f64::from(g) / 255.0,
        b: f64::from(b) / 255.0,
        a: f64::from(a) / 255.0,
    })
}

pub(super) fn slint_color(c: &Color) -> slint::Color {
    slint::Color::from_argb_u8(
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub(super) fn read_str(obj: &JsObject, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
        _ => None,
    }
}

pub(super) fn read_f64(obj: &JsObject, key: &str) -> Option<f64> {
    match obj.get(key) {
        Some(JsValue::Number(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

pub(super) fn read_bool(obj: &JsObject, key: &str) -> bool {
    matches!(obj.get(key), Some(JsValue::Bool(true)))
}

type U4MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);

/// Shell-owned state for slice U4.
#[derive(Default)]
pub struct U4UiState {
    // Component docs link validation state
    pub comp_doc_link_invalid: bool,

    // Design memory
    pub dm_state: DesignMemoryUiState,

    // Misc
    pub refresh_gen: u64,
}

/// Canonical comment summary list for flow dumps (matches `ts/interpreter.ts:698-714`).
pub fn comments_for_dump(graph: &Graph) -> Vec<Value> {
    let raw = graph.read_comments();
    let JsValue::Array(threads) = raw else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for thread in &threads {
        let JsValue::Object(obj) = thread else {
            continue;
        };
        if read_bool(obj, "deleted") {
            continue;
        }
        let replies: Vec<Value> = match obj.get("replies") {
            Some(JsValue::Array(items)) => items
                .iter()
                .filter_map(|r| {
                    let JsValue::Object(ro) = r else {
                        return None;
                    };
                    if read_bool(ro, "deleted") {
                        return None;
                    }
                    read_str(ro, "text").map(Value::String)
                })
                .collect(),
            _ => Vec::new(),
        };
        let node_id = match obj.get("nodeId") {
            Some(JsValue::String(u)) => Value::String(String::from_utf16_lossy(u)),
            _ => Value::Null,
        };
        out.push(json!({
            "pageId": read_str(obj, "pageId").unwrap_or_default(),
            "nodeId": node_id,
            "x": read_f64(obj, "x").unwrap_or(0.0),
            "y": read_f64(obj, "y").unwrap_or(0.0),
            "offsetX": read_f64(obj, "offsetX").unwrap_or(0.0),
            "offsetY": read_f64(obj, "offsetY").unwrap_or(0.0),
            "resolved": read_bool(obj, "resolved"),
            "text": read_str(obj, "text").unwrap_or_default(),
            "replies": replies,
        }));
    }
    out
}

/// The component commands of `useSelectionCapabilities()`; `None` for other ids.
pub(super) fn u4_command_enabled(app: &App, id: &str) -> Option<bool> {
    let g = app.document.graph();
    let sel = &app.editor.state.selected_ids;
    Some(match id {
        "selection.createInstance" => {
            matches!(sel.as_slice(), [one] if g.node(one).and_then(|n| n.type_.value()).map(|t| t.as_str()) == Some("COMPONENT"))
        }
        "selection.detachInstance" => {
            matches!(sel.as_slice(), [one] if g.node(one).and_then(|n| n.type_.value()).map(|t| t.as_str()) == Some("INSTANCE"))
        }
        "selection.createComponentSet" => {
            let nodes: Vec<SceneNode> = sel.iter().filter_map(|i| g.node(i).cloned()).collect();
            app.editor.can_combine_as_variants(g, &nodes)
        }
        "selection.goToMainComponent" => {
            matches!(sel.as_slice(), [one] if g.node(one).and_then(|n| n.type_.value()).map(|t| t.as_str()) == Some("INSTANCE"))
        }
        "selection.pushInstanceOverrides" => {
            matches!(sel.as_slice(), [one] if app.editor.can_push_instance_overrides(g, one))
        }
        "selection.resetInstanceOverrides" => {
            matches!(sel.as_slice(), [one] if app.editor.instance_has_overrides(g, one))
        }
        "selection.convertToFrame" => {
            matches!(sel.as_slice(), [one] if app.editor.can_convert_to_frame(g, one))
        }
        _ => return None,
    })
}

pub(super) fn u4_run_on_app(app: &mut App, id: &str) -> bool {
    let App {
        document, editor, ..
    } = app;
    let res: Result<bool, String> = match id {
        "selection.createComponent" => editor
            .create_component_from_selection(document.graph_mut())
            .map(|()| true),
        "selection.createInstance" => {
            let Some(comp_id) = editor.state.selected_ids.first().cloned() else {
                return false;
            };
            editor
                .create_instance_from_component(document.graph_mut(), &comp_id, None, None, None)
                .map(|created| created.is_some())
        }
        "selection.detachInstance" => editor
            .detach_selected_instance(document.graph_mut())
            .map(|()| true),
        "selection.createComponentSet" => editor
            .create_component_set_from_components(document.graph_mut())
            .map(|()| true),
        "selection.goToMainComponent" => {
            let target = editor
                .state
                .selected_ids
                .first()
                .and_then(|id| document.graph().instance_main_component(id));
            if let Some(main_id) = target {
                let page = document.graph().page_of(&main_id);
                if let Some(page_id) = page {
                    let _ = editor.show_page(document.graph_mut(), &page_id);
                }
                let _ = editor.select(document.graph(), std::slice::from_ref(&main_id), false);
                editor.reveal_nodes(document.graph(), &[main_id], 48.0);
                Ok(true)
            } else {
                Ok(false)
            }
        }
        "selection.pushInstanceOverrides" => {
            let Some(inst_id) = editor.state.selected_ids.first().cloned() else {
                return false;
            };
            editor.push_instance_overrides(document.graph_mut(), &inst_id)
        }
        "selection.resetInstanceOverrides" => {
            let Some(inst_id) = editor.state.selected_ids.first().cloned() else {
                return false;
            };
            editor
                .reset_instance_overrides(document.graph_mut(), &inst_id)
                .map(|()| true)
        }
        _ => return false,
    };
    matches!(res, Ok(true))
}

impl Shell {
    pub(super) fn copy_comment_text(&mut self, text: &str) {
        let _ = self.u6.os_clipboard.write_text(text);
        self.toast(
            &super::text_or("common", "copied", "Copied"),
            ToastTone::Default,
        );
    }

    pub fn refresh_u4(&self) {
        {
            let mut st = self.u4.borrow_mut();
            st.refresh_gen = st.refresh_gen.wrapping_add(1);
        }
        self.refresh_variables();
        self.refresh_components();
        self.refresh_comments();
        let Some(window) = self.window() else { return };
        let u4 = window.global::<U4>();
        let Some(app_rc) = self.app() else {
            u4.set_show_combine_variants(false);
            u4.set_show_add_variant(false);
            u4.set_is_instance(false);
            self.prototype.refresh(&window, None);
            u4.set_comment_mode(false);
            u4.set_dm_show_selection(false);
            return;
        };
        let app = app_rc.borrow();
        let g = app.document.graph();
        let sel = app.editor.state.selected_ids.clone();
        let sel_nodes: Vec<SceneNode> = sel.iter().filter_map(|id| g.node(id).cloned()).collect();

        // -- Components & Variants --
        u4.set_show_combine_variants(
            sel.len() > 1 && app.editor.can_combine_as_variants(g, &sel_nodes),
        );
        let first = sel_nodes.first();
        let first_type = first
            .and_then(|n| n.type_.value())
            .map(|t| t.as_str())
            .unwrap_or("");
        u4.set_show_add_variant(
            sel.len() == 1 && matches!(first_type, "COMPONENT" | "COMPONENT_SET"),
        );
        let is_instance = sel.len() == 1 && first_type == "INSTANCE";
        u4.set_is_instance(is_instance);
        if is_instance && let Some(inst_id) = sel.first() {
            u4.set_can_push_overrides(app.editor.can_push_instance_overrides(g, inst_id));
            u4.set_can_reset_overrides(app.editor.instance_has_overrides(g, inst_id));
        } else {
            u4.set_can_push_overrides(false);
            u4.set_can_reset_overrides(false);
        }
        u4.set_can_reset_layer_overrides(
            sel.len() == 1
                && !is_instance
                && sel
                    .first()
                    .is_some_and(|id| app.editor.layer_has_overrides(g, id)),
        );
        let single = sel.first().filter(|_| sel.len() == 1);
        u4.set_is_replaced_layer(single.is_some_and(|id| g.is_replaced_layer(id)));
        u4.set_can_edit_selected(
            single.is_some_and(|id| core_editor::assert_node_editable(g, id).is_ok()),
        );

        // Component Description & Documentation link.
        if sel.len() == 1
            && let Some(node) = first
        {
            if let Some(owner) = owner_for_component_docs(g, node) {
                let can_edit_docs = matches!(first_type, "COMPONENT" | "COMPONENT_SET");
                let desc = owner
                    .symbol_description
                    .value()
                    .map(s_of)
                    .unwrap_or_default();
                let link = owner
                    .symbol_links
                    .value()
                    .and_then(|l| l.first())
                    .map(|l| s_of(&l.uri))
                    .unwrap_or_default();
                let show_docs = can_edit_docs || !desc.is_empty() || !link.is_empty();
                u4.set_comp_show_docs(show_docs);
                u4.set_comp_docs_readonly(!can_edit_docs);
                u4.set_comp_description(desc.into());
                u4.set_comp_doc_link(link.into());
                u4.set_comp_doc_link_invalid(self.u4.borrow().comp_doc_link_invalid);
            } else {
                u4.set_comp_show_docs(false);
                u4.set_comp_doc_link_invalid(false);
            }
        } else {
            u4.set_comp_show_docs(false);
        }

        // -- Variables counts & dialog --
        let col_count = g
            .vars()
            .collections()
            .values()
            .filter(|c| !c.is_deleted())
            .count();
        let var_count = g
            .vars()
            .variables()
            .values()
            .filter(|v| !v.is_deleted())
            .count();
        u4.set_has_variables(var_count > 0);
        u4.set_has_variable_collections(col_count > 0);
        u4.set_var_count(var_count as i32);
        u4.set_var_collection_count(col_count as i32);

        self.prototype.refresh(&window, Some(&app));

        // -- Design memory --
        let g = app.document.graph();
        let dm_json = core_editor::Editor::design_memory(g).map(|v| app_collab_extras::from_js(&v));
        let dm_exists = dm_json.is_some();
        u4.set_dm_exists(dm_exists);
        let design_sel_ids: Vec<String> = sel_nodes
            .iter()
            .filter_map(|n| {
                let t = n.type_.value()?.as_str();
                if matches!(
                    t,
                    "FRAME" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE" | "GROUP"
                ) {
                    n.id.value().map(s_of)
                } else {
                    None
                }
            })
            .collect();
        u4.set_dm_show_selection(!design_sel_ids.is_empty());
        if let Some(ref mem) = dm_json {
            let ex_ids: BTreeSet<String> = mem
                .get("examples")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| e.get("nodeId").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            u4.set_dm_selection_pinned(
                !design_sel_ids.is_empty() && design_sel_ids.iter().all(|id| ex_ids.contains(id)),
            );
            // The summary shows while nothing is selected.
            if sel.is_empty() {
                let report = describe_design_memory_json(g).unwrap_or_default();
                let allowed = |group: &str| {
                    let group = &report["groups"][group];
                    let listed = group["allowed"].as_array().map_or(0, Vec::len);
                    listed + group["more"].as_u64().unwrap_or(0) as usize
                };
                let kept = |key: &str| mem[key].as_array().map_or(0, Vec::len);
                u4.set_dm_summary_colors(memory::summary("colorCount", allowed("colors")));
                u4.set_dm_summary_fonts(memory::summary("fontCount", allowed("fonts")));
                u4.set_dm_summary_sizes(memory::summary("sizeCount", allowed("fontSizes")));
                u4.set_dm_summary_decisions(memory::summary("decisionCount", kept("decisions")));
                u4.set_dm_summary_examples(memory::summary("exampleCount", kept("examples")));
            }
        } else {
            u4.set_dm_selection_pinned(false);
        }
        drop(app);
        self.refresh_memory();
        self.refresh_design_check();
    }

    pub(super) fn open_u4_menu(&mut self, field: &str) -> Option<U4MenuSpec> {
        let app_rc = self.app()?;
        let (kind, rest) = field.split_once(':')?;
        super::prototype::menu(&app_rc.borrow(), kind, rest)
    }

    pub(super) fn pick_u4_menu(&mut self, kind: &str, rest: &str, value: &str) -> bool {
        if !kind.starts_with("proto-") {
            return false;
        }
        self.prototype_change(|app| super::prototype::pick(app, kind, rest, value));
        true
    }

    pub(super) fn commit_u4_field(&mut self, id: &str, text: &str) -> bool {
        let Some((kind, rest)) = id
            .split_once(':')
            .filter(|(kind, _)| kind.starts_with("proto-"))
        else {
            return false;
        };
        self.prototype_change(|app| super::prototype::commit(app, kind, rest, text));
        true
    }

    pub(super) fn escape_u4_overlay(&mut self) -> bool {
        if self.escape_variables() {
            return true;
        }
        if self.comp_close() {
            return true;
        }
        self.escape_comments()
    }
}

pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let u4 = window.global::<U4>();

    // Components & Variants
    {
        let with = with.clone();
        u4.on_component_action(move |id| {
            with(&|s| {
                let cmd = match id.as_str() {
                    "combine-as-variants" => "selection.createComponentSet",
                    "detach-instance" => "selection.detachInstance",
                    "go-to-main" => "selection.goToMainComponent",
                    "push-overrides" => "selection.pushInstanceOverrides",
                    "reset-overrides" => "selection.resetInstanceOverrides",
                    "add-variant" => {
                        if let Some(app_rc) = s.app() {
                            let mut app = app_rc.borrow_mut();
                            let App {
                                document, editor, ..
                            } = &mut *app;
                            if let Some(nid) = editor.state.selected_ids.first().cloned() {
                                let _ = editor.add_variant(document.graph_mut(), &nid);
                                app.dirty = true;
                            }
                        }
                        s.after_panel_edit();
                        return;
                    }
                    "restore-layer" => {
                        s.with_app(|app| {
                            let App {
                                document, editor, ..
                            } = app;
                            if let [id] = editor.state.selected_ids.as_slice() {
                                let id = id.clone();
                                let _ = editor
                                    .restore_replaced_instance_layer(document.graph_mut(), &id);
                            }
                        });
                        s.after_panel_edit();
                        return;
                    }
                    "reset-layer-overrides" => {
                        if let Some(app_rc) = s.app() {
                            let mut app = app_rc.borrow_mut();
                            let App {
                                document, editor, ..
                            } = &mut *app;
                            if let Some(nid) = editor.state.selected_ids.first().cloned() {
                                let _ =
                                    editor.reset_layer_overrides(document.graph_mut(), &nid, None);
                                app.dirty = true;
                            }
                        }
                        s.after_panel_edit();
                        return;
                    }
                    _ => return,
                };
                s.dispatch(cmd);
            });
        });
    }

    // Design memory
    {
        let with = with.clone();
        u4.on_dm_create_from_doc(move || {
            with(&|s| {
                let Some(app_rc) = s.app() else { return };
                let app = app_rc.borrow();
                create_design_memory_from_document(
                    &mut s.u4.borrow_mut().dm_state,
                    app.document.graph(),
                );
                drop(app);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_open_dialog(move || {
            with(&|s| {
                open_design_memory_dialog(&mut s.u4.borrow_mut().dm_state);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_pin_toggle(move || {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let ids: Vec<String> = editor.state.selected_ids.iter().map(s_of).collect();
                    let _ = toggle_design_examples(editor, document.graph_mut(), &ids);
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_learn_selection(move || {
            with(&|s| {
                let ids: Vec<String> = s
                    .app()
                    .map(|a| {
                        a.borrow()
                            .editor
                            .state
                            .selected_ids
                            .iter()
                            .map(s_of)
                            .collect()
                    })
                    .unwrap_or_default();
                learn_design_memory(&mut s.u4.borrow_mut().dm_state, &ids);
                s.refresh_u4();
            });
        });
    }

    // Component description and documentation link
    {
        let with = with.clone();
        u4.on_comp_set_description(move |text| {
            with(&|s| {
                s.comp_describe(&text);
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comp_set_doc_link(move |text| {
            with(&|s| {
                let trimmed = text.trim().to_owned();
                let valid = trimmed.is_empty()
                    || trimmed.starts_with("http://")
                    || trimmed.starts_with("https://");
                s.u4.borrow_mut().comp_doc_link_invalid = !valid;
                if !valid {
                    s.refresh_u4();
                    return;
                }
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let Some(nid) = editor.state.selected_ids.first().cloned() else {
                        return;
                    };
                    let links = if trimmed.is_empty() {
                        Vec::new()
                    } else {
                        vec![scene_graph::types::SymbolLink {
                            display_name: Field::Absent,
                            display_text: Field::Absent,
                            uri: js_str(&trimmed),
                        }]
                    };
                    let patch = NodePatch(vec![NodeField::Symbollinks(Slot::Value(links))]);
                    let _ = editor.update_node_with_undo(
                        document.graph_mut(),
                        &nid,
                        &patch,
                        js_str("Edit component documentation link"),
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
}
