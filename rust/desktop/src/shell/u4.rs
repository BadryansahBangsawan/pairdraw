//! Comments mode and the design memory sections for `Shell` (milestone 4, slice U4).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use app_collab_extras::comments::format::comment_preview;
use app_collab_extras::design_memory::{
    DesignMemoryUiState, create_design_memory_from_document, describe_design_memory_json,
    learn_design_memory, open_design_memory_dialog, toggle_design_examples,
};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::edit_comment_thread;
use scene_graph::types::{Color, Field, JsString, NodeField, NodePatch, SceneNode, Slot};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::{Shell, ToastTone, memory};
use crate::{App, CommentPinData, CommentReplyData, CommentThreadRowData, MainWindow, U4};

// `src/app/collab/guest-name.ts`
const GUEST_COLORS: &[&str] = &[
    "Amber", "Azure", "Coral", "Cobalt", "Copper", "Crimson", "Indigo", "Ivory", "Jade", "Lilac",
    "Olive", "Ruby", "Saffron", "Scarlet", "Teal", "Violet",
];

const GUEST_ANIMALS: &[&str] = &[
    "Badger", "Crane", "Dolphin", "Falcon", "Fox", "Gecko", "Heron", "Ibis", "Koala", "Lynx",
    "Marten", "Otter", "Panda", "Puffin", "Raven", "Wombat",
];

// `src/constants.ts` `PEER_COLORS`
const PEER_COLORS: &[Color] = &[
    Color {
        r: 0.96,
        g: 0.26,
        b: 0.21,
        a: 1.0,
    },
    Color {
        r: 0.13,
        g: 0.59,
        b: 0.95,
        a: 1.0,
    },
    Color {
        r: 0.30,
        g: 0.69,
        b: 0.31,
        a: 1.0,
    },
    Color {
        r: 1.00,
        g: 0.76,
        b: 0.03,
        a: 1.0,
    },
    Color {
        r: 0.61,
        g: 0.15,
        b: 0.69,
        a: 1.0,
    },
    Color {
        r: 1.00,
        g: 0.34,
        b: 0.13,
        a: 1.0,
    },
    Color {
        r: 0.00,
        g: 0.74,
        b: 0.83,
        a: 1.0,
    },
];

fn generate_guest_identity() -> (String, Color) {
    use std::hash::{BuildHasher as _, Hasher as _};
    let h1 = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish() as usize;
    let h2 = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish() as usize;
    let name = format!(
        "{} {}",
        GUEST_COLORS[h1 % GUEST_COLORS.len()],
        GUEST_ANIMALS[h2 % GUEST_ANIMALS.len()]
    );
    let color = PEER_COLORS[(h1.wrapping_add(h2)) % PEER_COLORS.len()].clone();
    (name, color)
}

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

fn js_str(s: &str) -> JsString {
    JsString::from(s)
}

fn s_of(v: &JsString) -> String {
    String::from_utf16_lossy(&v.0)
}

fn now_iso() -> String {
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

fn slint_color(c: &Color) -> slint::Color {
    slint::Color::from_argb_u8(
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn initials_of(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.is_empty() {
        return "Y".to_owned();
    }
    if parts.len() == 1 {
        return parts[0]
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "Y".to_owned());
    }
    let a = parts[0].chars().next().unwrap_or('Y');
    let b = parts[parts.len() - 1].chars().next().unwrap_or(' ');
    format!("{a}{b}").to_uppercase()
}

fn author_color_for(name: &str) -> Color {
    let hash = name.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(usize::from(b))
    });
    PEER_COLORS[hash % PEER_COLORS.len()].clone()
}

fn short_time_label(iso: &str) -> String {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
        let secs = (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_seconds();
        if (-60..120).contains(&secs) {
            return "now".to_owned();
        }
    }
    if iso.len() >= 16 {
        iso[11..16].to_owned()
    } else {
        "now".to_owned()
    }
}

fn read_str(obj: &JsObject, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
        _ => None,
    }
}

fn read_f64(obj: &JsObject, key: &str) -> Option<f64> {
    match obj.get(key) {
        Some(JsValue::Number(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

fn read_bool(obj: &JsObject, key: &str) -> bool {
    matches!(obj.get(key), Some(JsValue::Bool(true)))
}

fn thread_id_of(v: &JsValue) -> Option<String> {
    match v {
        JsValue::Object(o) => read_str(o, "id"),
        _ => None,
    }
}

type U4MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);

/// Shell-owned state for slice U4.
pub struct U4UiState {
    // Comments
    pub comments_show_resolved: bool,
    pub comments_query: String,
    pub comments_sort: String,
    pub active_thread_id: Option<String>,
    pub draft_pos: Option<(String, f64, f64)>,
    pub draft_focus_seq: i32,
    pub reply_focus_seq: i32,
    pub delete_thread_id: Option<String>,
    pub comment_author: String,
    pub comment_author_color: Color,

    // Component docs link validation state
    pub comp_doc_link_invalid: bool,

    // Design memory
    pub dm_state: DesignMemoryUiState,

    // Misc
    pub next_seq: u64,
    pub refresh_gen: u64,
}

impl Default for U4UiState {
    fn default() -> Self {
        let (comment_author, comment_author_color) = generate_guest_identity();
        Self {
            comments_show_resolved: true,
            comments_query: String::new(),
            comments_sort: "newest".to_owned(),
            active_thread_id: None,
            draft_pos: None,
            draft_focus_seq: 0,
            reply_focus_seq: 0,
            delete_thread_id: None,
            comment_author,
            comment_author_color,
            comp_doc_link_invalid: false,
            dm_state: DesignMemoryUiState::default(),
            next_seq: 1,
            refresh_gen: 0,
        }
    }
}

impl U4UiState {
    pub fn next_id(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}-{}", self.next_seq);
        self.next_seq += 1;
        id
    }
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
    pub fn set_comment_author_for_shot(&self, name: &str) {
        let mut st = self.u4.borrow_mut();
        st.comment_author = name.to_owned();
        st.comment_author_color = author_color_for(name);
    }

    pub fn refresh_u4(&self) {
        {
            let mut st = self.u4.borrow_mut();
            st.refresh_gen = st.refresh_gen.wrapping_add(1);
        }
        self.refresh_variables();
        self.refresh_components();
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
        let mut app = app_rc.borrow_mut();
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

        let u4_state = self.u4.borrow();

        self.prototype.refresh(&window, Some(&app));

        // -- Comments --
        let comment_mode = app.editor.view.active_tool == "COMMENT";
        u4.set_comment_mode(comment_mode);
        let current_page = s_of(&app.editor.state.current_page_id);
        // Pins and cards sit in the canvas area, over the active pane's canvas.
        let canvas = app.active_canvas();
        let mut viewport = app.viewport;
        viewport.pan(canvas.x, canvas.y);
        let raw_comments = app.document.graph().read_comments();
        let mut thread_rows = Vec::new();
        let mut pins = Vec::new();
        let mut open_card = None;
        if let JsValue::Array(threads) = raw_comments {
            let mut entries: Vec<(usize, JsObject)> = threads
                .into_iter()
                .filter_map(|t| match t {
                    JsValue::Object(o) if !read_bool(&o, "deleted") => Some(o),
                    _ => None,
                })
                .enumerate()
                .map(|(i, o)| (i + 1, o))
                .collect();
            if u4_state.comments_sort == "newest" {
                entries.reverse();
            }
            let cq = u4_state.comments_query.trim().to_lowercase();
            for (number, obj) in entries {
                let tid = read_str(&obj, "id").unwrap_or_default();
                let resolved = read_bool(&obj, "resolved");
                let text = read_str(&obj, "text").unwrap_or_default();
                let author = read_str(&obj, "author").unwrap_or_else(|| "You".to_owned());
                let page_id = read_str(&obj, "pageId").unwrap_or_default();
                let page_name = read_str(&obj, "pageName").unwrap_or_else(|| "Page 1".to_owned());
                let created = read_str(&obj, "createdAt").unwrap_or_default();
                let reply_objs: Vec<JsObject> = match obj.get("replies") {
                    Some(JsValue::Array(items)) => items
                        .iter()
                        .filter_map(|r| match r {
                            JsValue::Object(ro) if !read_bool(ro, "deleted") => Some(ro.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let active = u4_state.active_thread_id.as_deref() == Some(tid.as_str());
                let node_id = read_str(&obj, "nodeId").map(|s| js_str(&s));
                let pos = app.document.graph_mut().comment_position(
                    node_id.as_ref(),
                    (
                        read_f64(&obj, "x").unwrap_or(0.0),
                        read_f64(&obj, "y").unwrap_or(0.0),
                    ),
                    (read_f64(&obj, "offsetX"), read_f64(&obj, "offsetY")),
                );
                let (sx, sy) = viewport.canvas_to_screen(pos.0, pos.1);
                let color = author_color_for(&author);
                let preview = comment_preview(&text);
                if (u4_state.comments_show_resolved || !resolved)
                    && (cq.is_empty()
                        || text.to_lowercase().contains(&cq)
                        || author.to_lowercase().contains(&cq))
                {
                    thread_rows.push(CommentThreadRowData {
                        id: tid.as_str().into(),
                        number: number as i32,
                        author: author.as_str().into(),
                        initials: initials_of(&author).into(),
                        avatar_color: slint_color(&color),
                        text: text.as_str().into(),
                        preview: preview.as_str().into(),
                        page_name: page_name.into(),
                        time_label: short_time_label(&created).into(),
                        reply_count: reply_objs.len() as i32,
                        resolved,
                        active,
                    });
                    if page_id == current_page
                        && (comment_mode || !resolved)
                        && (app.visible_pane_count() == 1 || canvas.contains(sx, sy))
                    {
                        pins.push(CommentPinData {
                            id: tid.as_str().into(),
                            author: author.as_str().into(),
                            initials: initials_of(&author).into(),
                            avatar_color: slint_color(&color),
                            text: text.as_str().into(),
                            preview: preview.as_str().into(),
                            x: sx as f32,
                            y: sy as f32,
                            resolved,
                            active,
                        });
                    }
                }
                if active {
                    let replies: Vec<CommentReplyData> = reply_objs
                        .iter()
                        .map(|ro| {
                            let ra = read_str(ro, "author").unwrap_or_else(|| "You".to_owned());
                            let rc = author_color_for(&ra);
                            CommentReplyData {
                                id: read_str(ro, "id").unwrap_or_default().into(),
                                author: ra.as_str().into(),
                                initials: initials_of(&ra).into(),
                                avatar_color: slint_color(&rc),
                                text: read_str(ro, "text").unwrap_or_default().into(),
                                time_label: short_time_label(
                                    &read_str(ro, "createdAt").unwrap_or_default(),
                                )
                                .into(),
                            }
                        })
                        .collect();
                    open_card =
                        Some((tid, author, color, text, created, resolved, sx, sy, replies));
                }
            }
        }
        u4.set_comments_show_resolved(u4_state.comments_show_resolved);
        u4.set_comments_query(u4_state.comments_query.as_str().into());
        u4.set_comments_sort(u4_state.comments_sort.as_str().into());
        u4.set_comment_threads(ModelRc::new(VecModel::from(thread_rows)));
        u4.set_comment_pins(ModelRc::new(VecModel::from(pins)));
        if let Some((page_id, dx, dy)) = &u4_state.draft_pos
            && *page_id == current_page
        {
            let (sx, sy) = viewport.canvas_to_screen(*dx, *dy);
            u4.set_comment_draft_open(true);
            u4.set_comment_draft_x(sx as f32);
            u4.set_comment_draft_y(sy as f32);
            u4.set_comment_focus_draft_seq(u4_state.draft_focus_seq);
        } else {
            u4.set_comment_draft_open(false);
        }
        if let Some((tid, author, color, text, created, resolved, sx, sy, replies)) = open_card {
            u4.set_comment_card_open(true);
            u4.set_comment_card_id(tid.into());
            u4.set_comment_card_author(author.as_str().into());
            u4.set_comment_card_initials(initials_of(&author).into());
            u4.set_comment_card_color(slint_color(&color));
            u4.set_comment_card_text(text.into());
            u4.set_comment_card_time(short_time_label(&created).into());
            u4.set_comment_card_resolved(resolved);
            u4.set_comment_card_x(sx as f32);
            u4.set_comment_card_y(sy as f32);
            u4.set_comment_card_replies(ModelRc::new(VecModel::from(replies)));
            u4.set_comment_focus_reply_seq(u4_state.reply_focus_seq);
        } else {
            u4.set_comment_card_open(false);
        }
        u4.set_comment_delete_open(u4_state.delete_thread_id.is_some());
        u4.set_comment_delete_id(u4_state.delete_thread_id.as_deref().unwrap_or("").into());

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
        drop(u4_state);
        drop(app);
        self.refresh_memory();
        self.refresh_design_check();
    }

    pub(super) fn handle_comment_canvas_click(&mut self, scene_x: f64, scene_y: f64) -> bool {
        let Some(app_rc) = self.app() else {
            return false;
        };
        let is_comment = app_rc.borrow().editor.view.active_tool == "COMMENT";
        if !is_comment {
            return false;
        }
        let page_id = s_of(&app_rc.borrow().editor.state.current_page_id);
        {
            let mut u4 = self.u4.borrow_mut();
            u4.active_thread_id = None;
            u4.draft_pos = Some((page_id, scene_x, scene_y));
            u4.draft_focus_seq += 1;
        }
        if let Some(window) = self.window() {
            window
                .global::<U4>()
                .set_comment_draft_text(SharedString::new());
        }
        self.refresh_u4();
        true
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
        let mut st = self.u4.borrow_mut();
        if st.delete_thread_id.is_some() {
            st.delete_thread_id = None;
            drop(st);
            self.refresh_u4();
            return true;
        }
        if st.draft_pos.is_some() {
            st.draft_pos = None;
            drop(st);
            self.refresh_u4();
            return true;
        }
        if st.active_thread_id.is_some() {
            st.active_thread_id = None;
            drop(st);
            self.refresh_u4();
            return true;
        }
        false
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

    // Comments
    {
        let with = with.clone();
        u4.on_comment_query_changed(move |text| {
            with(&|s| {
                s.u4.borrow_mut().comments_query = text.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_toggle_show_resolved(move || {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.comments_show_resolved = !st.comments_show_resolved;
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_set_sort(move |sort| {
            with(&|s| {
                s.u4.borrow_mut().comments_sort = sort.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_select_thread(move |id| {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.draft_pos = None;
                st.active_thread_id = Some(id.to_string());
                st.reply_focus_seq += 1;
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_close_card(move || {
            with(&|s| {
                s.u4.borrow_mut().active_thread_id = None;
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_cancel_draft(move || {
            with(&|s| {
                s.u4.borrow_mut().draft_pos = None;
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_submit_draft(move |text| {
            with(&|s| {
                let trimmed = text.trim().to_owned();
                if trimmed.is_empty() {
                    return;
                }
                let draft = s.u4.borrow_mut().draft_pos.take();
                let Some((page_id, x, y)) = draft else {
                    return;
                };
                let (tid, author, color) = {
                    let mut st = s.u4.borrow_mut();
                    (
                        st.next_id("c"),
                        st.comment_author.clone(),
                        st.comment_author_color.clone(),
                    )
                };
                let now = now_iso();
                let mut color_obj = JsObject::new();
                color_obj.insert("r", JsValue::Number(color.r));
                color_obj.insert("g", JsValue::Number(color.g));
                color_obj.insert("b", JsValue::Number(color.b));
                color_obj.insert("a", JsValue::Number(color.a));
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let g = app.document.graph_mut();
                    let existing = match g.read_comments() {
                        JsValue::Array(arr) => arr,
                        _ => Vec::new(),
                    };
                    if let Ok(thread) = g.create_comment_thread(
                        js_str(&tid),
                        scene_graph::scene::comments::NewCommentThread {
                            page_id: js_str(&page_id),
                            at: (x, y),
                            node: None,
                            region: None,
                            author: js_str(&author),
                            author_color: Some(JsValue::Object(color_obj)),
                            text: js_str(&trimmed),
                            now: js_str(&now),
                        },
                    ) {
                        let mut next = existing;
                        next.push(thread);
                        let _ = g.write_comments(&next);
                        app.dirty = true;
                    }
                }
                {
                    let mut st = s.u4.borrow_mut();
                    st.active_thread_id = Some(tid);
                    st.reply_focus_seq += 1;
                }
                if let Some(w) = s.window() {
                    let u4g = w.global::<U4>();
                    u4g.set_comment_draft_text(SharedString::new());
                    u4g.set_comment_reply_text(SharedString::new());
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_submit_reply(move |tid, text| {
            with(&|s| {
                let trimmed = text.trim().to_owned();
                if trimmed.is_empty() {
                    return;
                }
                let (rid, author, color) = {
                    let mut st = s.u4.borrow_mut();
                    (
                        st.next_id("r"),
                        st.comment_author.clone(),
                        st.comment_author_color.clone(),
                    )
                };
                let now = now_iso();
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let g = app.document.graph_mut();
                    let existing = match g.read_comments() {
                        JsValue::Array(arr) => arr,
                        _ => Vec::new(),
                    };
                    let next = edit_comment_thread(&existing, &tid, &now, |thread| {
                        let JsValue::Object(mut obj) = thread.clone() else {
                            return thread.clone();
                        };
                        let mut replies = match obj.get("replies") {
                            Some(JsValue::Array(arr)) => arr.clone(),
                            _ => Vec::new(),
                        };
                        let mut r = JsObject::new();
                        r.insert("id", JsValue::String(rid.encode_utf16().collect()));
                        r.insert("author", JsValue::String(author.encode_utf16().collect()));
                        let mut cobj = JsObject::new();
                        cobj.insert("r", JsValue::Number(color.r));
                        cobj.insert("g", JsValue::Number(color.g));
                        cobj.insert("b", JsValue::Number(color.b));
                        cobj.insert("a", JsValue::Number(color.a));
                        r.insert("authorColor", JsValue::Object(cobj));
                        r.insert("text", JsValue::String(trimmed.encode_utf16().collect()));
                        r.insert("createdAt", JsValue::String(now.encode_utf16().collect()));
                        replies.push(JsValue::Object(r));
                        obj.insert("replies", JsValue::Array(replies));
                        JsValue::Object(obj)
                    });
                    let _ = g.write_comments(&next);
                    app.dirty = true;
                }
                if let Some(w) = s.window() {
                    w.global::<U4>().set_comment_reply_text(SharedString::new());
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_toggle_resolve(move |tid| {
            with(&|s| {
                let now = now_iso();
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let g = app.document.graph_mut();
                    let existing = match g.read_comments() {
                        JsValue::Array(arr) => arr,
                        _ => Vec::new(),
                    };
                    let next = edit_comment_thread(&existing, &tid, &now, |thread| {
                        let JsValue::Object(mut obj) = thread.clone() else {
                            return thread.clone();
                        };
                        let was = read_bool(&obj, "resolved");
                        obj.insert("resolved", JsValue::Bool(!was));
                        if !was {
                            obj.insert("resolvedAt", JsValue::String(now.encode_utf16().collect()));
                        } else {
                            obj.insert("resolvedAt", JsValue::Null);
                        }
                        JsValue::Object(obj)
                    });
                    let _ = g.write_comments(&next);
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_request_delete(move |tid| {
            with(&|s| {
                s.u4.borrow_mut().delete_thread_id = Some(tid.to_string());
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_cancel_delete(move || {
            with(&|s| {
                s.u4.borrow_mut().delete_thread_id = None;
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_confirm_delete(move || {
            with(&|s| {
                let Some(tid) = s.u4.borrow_mut().delete_thread_id.take() else {
                    return;
                };
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let g = app.document.graph_mut();
                    let existing = match g.read_comments() {
                        JsValue::Array(arr) => arr,
                        _ => Vec::new(),
                    };
                    let next: Vec<JsValue> = existing
                        .into_iter()
                        .filter(|t| thread_id_of(t).as_deref() != Some(tid.as_str()))
                        .collect();
                    let _ = g.write_comments(&next);
                    app.dirty = true;
                }
                let mut st = s.u4.borrow_mut();
                if st.active_thread_id.as_deref() == Some(tid.as_str()) {
                    st.active_thread_id = None;
                }
                drop(st);
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_comment_delete_reply(move |tid, rid| {
            with(&|s| {
                let now = now_iso();
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let g = app.document.graph_mut();
                    let existing = match g.read_comments() {
                        JsValue::Array(arr) => arr,
                        _ => Vec::new(),
                    };
                    let next = edit_comment_thread(&existing, &tid, &now, |thread| {
                        let JsValue::Object(mut obj) = thread.clone() else {
                            return thread.clone();
                        };
                        if let Some(JsValue::Array(replies)) = obj.get("replies") {
                            let kept: Vec<JsValue> = replies
                                .iter()
                                .filter(|r| thread_id_of(r).as_deref() != Some(rid.as_str()))
                                .cloned()
                                .collect();
                            obj.insert("replies", JsValue::Array(kept));
                        }
                        JsValue::Object(obj)
                    });
                    let _ = g.write_comments(&next);
                    app.dirty = true;
                }
                s.after_panel_edit();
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
    // Pass 2 callback: Comment copy text
    {
        let with = with.clone();
        u4.on_comment_copy_text(move |tid| {
            with(&|s| {
                let text = s.app().and_then(|app_rc| {
                    let app = app_rc.borrow();
                    let JsValue::Array(threads) = app.document.graph().read_comments() else {
                        return None;
                    };
                    threads.into_iter().find_map(|t| match t {
                        JsValue::Object(o)
                            if thread_id_of(&JsValue::Object(o.clone())).as_deref()
                                == Some(tid.as_str()) =>
                        {
                            read_str(&o, "text")
                        }
                        _ => None,
                    })
                });
                if let Some(text) = text {
                    let _ = s.u6.os_clipboard.write_text(&text);
                    s.toast("Copied", ToastTone::Default);
                }
            });
        });
    }
}
