//! Components/variants, variables dialog and panel bindings, prototype editing, comments mode,
//! design memory, and design check (Lint) UI for `Shell` (milestone 4, slice U4).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use app_collab_extras::comments::format::comment_preview;
use app_collab_extras::design_memory::{
    DesignMemoryUiState, allow_design_memory_value, create_design_memory_from_document,
    describe_design_memory_json, learn_design_memory, open_design_memory_dialog,
    show_design_example, toggle_design_examples,
};
use app_collab_extras::prototype::destinations::{
    inherited_reaction_count, scroll_destinations, variant_destinations,
};
use app_collab_extras::prototype::reactions::{
    action_choice, create_reaction, set_action_choice, set_delay, set_target, set_transition,
    set_transition_duration, set_trigger_type, trigger_has_delay, with_reaction,
    with_reaction_change, without_reaction,
};
use app_design_extras::design_check::format::DesignCheckMessages;
use app_design_extras::design_check::issues::{
    group_issues_by_rule, issues_within, to_design_issues,
};
use app_design_extras::design_check::session::parse_lint_fix_requests;
use core_editor::e7::Scope;
use core_editor::e7::fixes::apply_lint_fixes;
use core_editor::e7::lint::{LintOptions, lint};
use core_prototype::play::{Vector as ProtoVector, top_frame_of};
use core_prototype::snapshot::{SnapshotRenderer, SnapshotSurface, WorldArea};
use core_prototype::subgraph::{ExtractOptions, extract_page_context};
use core_prototype::window::{PlayWindow, WindowKey};
use js_value::{JsObject, JsValue};
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::scene::{RenderOverlays, render_node};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::edit_comment_thread;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{
    Color, Field, JsString, NodeField, NodePatch, PrototypeReaction, PrototypeTriggerType, Record,
    SceneNode, Slot, decode_node_patch, encode_node_patch,
};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::{Shell, ToastTone};
use crate::{
    App, CommentPinData, CommentReplyData, CommentThreadRowData, DesignMemoryDecisionData,
    DesignMemoryExampleData, DesignMemoryRuleData, InstanceVariantRowData, LintGroupRowData,
    LintIssueRowData, MainWindow, Panels, PrototypeReactionRowData, U4, VarBindOptionData,
    VarCollectionRowData, VarModeColData, VarModeMenuColData, VarModeMenuModeData, VarRowData,
    VarValueCellData, VariantPropRowData,
};

const AUTHOR_COLORS: &[&str] = &[
    "#6366f1", "#ec4899", "#f59e0b", "#10b981", "#06b6d4", "#8b5cf6", "#ef4444", "#3b82f6",
];

fn js_str(s: &str) -> JsString {
    JsString::from(s)
}

fn s_of(v: &JsString) -> String {
    String::from_utf16_lossy(&v.0)
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn parse_hex_color(text: &str) -> Option<Color> {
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

fn color_to_hex(color: &Color) -> String {
    let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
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
    let hex = AUTHOR_COLORS[hash % AUTHOR_COLORS.len()];
    parse_hex_color(hex).unwrap_or(Color {
        r: 0.39,
        g: 0.4,
        b: 0.95,
        a: 1.0,
    })
}

fn short_time_label(iso: &str) -> String {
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

fn proto_trigger_label(trigger: &str) -> &'static str {
    match trigger {
        "ON_CLICK" => "On click",
        "ON_HOVER" => "While hovering",
        "ON_PRESS" => "While pressing",
        "MOUSE_ENTER" => "Mouse enter",
        "MOUSE_LEAVE" => "Mouse leave",
        "AFTER_TIMEOUT" => "After delay",
        _ => "On click",
    }
}

fn proto_action_label(action: &str) -> &'static str {
    match action {
        "NAVIGATE" => "Navigate to",
        "OVERLAY" => "Open overlay",
        "CHANGE_TO" => "Change to",
        "SCROLL_TO" => "Scroll to",
        "BACK" => "Back",
        "CLOSE" => "Close overlay",
        "SET_VARIABLE" => "Set variable",
        "SET_VARIABLE_MODE" => "Set variable mode",
        "CONDITIONAL" => "Conditional",
        _ => "Navigate to",
    }
}

fn proto_transition_label(kind: &str) -> &'static str {
    match kind {
        "INSTANT" => "Instant",
        "DISSOLVE" => "Dissolve",
        "SMART_ANIMATE" => "Smart animate",
        _ => "Instant",
    }
}

fn reactions_to_json(list: &[PrototypeReaction]) -> Vec<Value> {
    if list.is_empty() {
        return Vec::new();
    }
    let encoded = encode_node_patch(&NodePatch(vec![NodeField::Prototypereactions(
        Slot::Value(list.to_vec()),
    )]));
    serde_json::from_str::<Value>(&encoded)
        .ok()
        .and_then(|v| {
            v.get("prototypeReactions")
                .and_then(Value::as_array)
                .cloned()
        })
        .unwrap_or_default()
}

fn node_reactions_json(node: &SceneNode) -> Vec<Value> {
    node.prototype_reactions
        .value()
        .map(|list| reactions_to_json(list))
        .unwrap_or_default()
}

fn write_node_reactions(
    app: &mut App,
    node_id: &JsString,
    reactions: &[Value],
) -> Result<(), String> {
    let payload = json!({ "prototypeReactions": reactions }).to_string();
    let patch = decode_node_patch(&payload).map_err(|e| e.to_string())?;
    let App {
        document, editor, ..
    } = app;
    editor
        .update_node_with_undo(
            document.graph_mut(),
            node_id,
            &patch,
            js_str("Edit interaction"),
        )
        .map_err(|e| e.to_string())?;
    app.dirty = true;
    Ok(())
}

/// Shell-owned state for slice U4.
type U4MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);

#[derive(Clone, Debug)]
pub enum PreviewEvent {
    Pointer {
        x: f64,
        y: f64,
        trigger: PrototypeTriggerType,
    },
    Key(WindowKey),
}

struct CapturedRgba {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

struct DesktopSnapshotSurface {
    surface: skia_safe::Surface,
    state: Rc<RefCell<SkiaState>>,
    capture: Rc<RefCell<Option<CapturedRgba>>>,
    width: u32,
    height: u32,
}

impl SnapshotSurface for DesktopSnapshotSurface {
    fn clear_transparent(&mut self) {
        self.surface.canvas().clear(skia_safe::Color::TRANSPARENT);
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.surface.canvas().scale((sx as f32, sy as f32));
    }

    fn translate(&mut self, tx: f64, ty: f64) {
        self.surface.canvas().translate((tx as f32, ty as f32));
    }

    fn render_frame(
        &mut self,
        graph: &Graph,
        frame_id: &JsString,
        _scroll: Option<&std::collections::HashMap<JsString, ProtoVector>>,
        _area: &WorldArea,
    ) {
        let overlays = RenderOverlays {
            playing: true,
            ..RenderOverlays::default()
        };
        let mut state = self.state.borrow_mut();
        let _ = render_node(
            &mut state,
            self.surface.canvas(),
            graph,
            frame_id,
            &overlays,
            0.0,
            0.0,
            false,
        );
    }

    fn flush(&mut self) {}

    fn encode_png(&mut self) -> Option<Vec<u8>> {
        let pixmap = self.surface.canvas().peek_pixels()?;
        let row_bytes = pixmap.row_bytes();
        let bytes = pixmap.bytes()?;
        let row_len = usize::try_from(self.width).ok()? * 4;
        let rows = usize::try_from(self.height).ok()?;
        let mut out = Vec::with_capacity(row_len * rows);
        for row in 0..rows {
            out.extend_from_slice(&bytes[row * row_bytes..row * row_bytes + row_len]);
        }
        *self.capture.borrow_mut() = Some(CapturedRgba {
            pixels: out,
            width: self.width,
            height: self.height,
        });
        Some(Vec::new())
    }
}

struct DesktopSnapshotRenderer {
    state: Rc<RefCell<SkiaState>>,
    capture: Rc<RefCell<Option<CapturedRgba>>>,
}

impl SnapshotRenderer for DesktopSnapshotRenderer {
    fn invalidate_node_picture(&mut self, _id: &JsString) {}

    fn make_surface(&mut self, width: f64, height: f64) -> Option<Box<dyn SnapshotSurface>> {
        let w = i32::try_from(width.ceil().max(1.0) as u64).ok()?.min(2048);
        let h = i32::try_from(height.ceil().max(1.0) as u64).ok()?.min(2048);
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let surface = skia_safe::surfaces::raster(&info, None, None)?;
        Some(Box::new(DesktopSnapshotSurface {
            surface,
            state: Rc::clone(&self.state),
            capture: Rc::clone(&self.capture),
            width: u32::try_from(w).ok()?,
            height: u32::try_from(h).ok()?,
        }))
    }
}

fn replay_play_window<'g>(
    graph: &'g Graph,
    start_frame: &str,
    events: &[PreviewEvent],
    now_ms: f64,
) -> Result<PlayWindow<'g>, String> {
    let mut win = PlayWindow::open(graph, &js_str(start_frame))?;
    for event in events {
        match event {
            PreviewEvent::Pointer { x, y, trigger } => {
                let _ = win.pointer_event(*x, *y, *trigger)?;
            }
            PreviewEvent::Key(key) => {
                let _ = win.key_event(*key)?;
            }
        }
    }
    if now_ms > 0.0 {
        win.step_time(now_ms);
    }
    Ok(win)
}

pub struct U4UiState {
    // Variables dialog
    pub variables_open: bool,
    pub variables_expanded: bool,
    pub var_search: String,
    pub var_active_collection_id: String,
    pub var_focus_id: String,
    pub var_focus_seq: i32,

    // Variable binding popover
    pub var_bind_open: bool,
    pub var_bind_target: String,
    pub var_bind_search: String,
    pub var_bind_y: f32,

    // Variable mode menu popover
    pub var_mode_menu_open: bool,
    pub var_mode_menu_col: String,
    pub var_mode_menu_y: f32,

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

    // Design memory
    pub dm_state: DesignMemoryUiState,

    // Design check (Lint)
    pub lint_scope: String,
    pub lint_show_error: bool,
    pub lint_show_warning: bool,
    pub lint_show_info: bool,
    pub lint_collapsed_groups: BTreeSet<String>,
    pub lint_issues_cache: Vec<Value>,

    // Prototype preview (`core-prototype::window::PlayWindow`)
    pub preview_open: bool,
    pub preview_graph: Option<Graph>,
    pub preview_start_frame: String,
    pub preview_events: Vec<PreviewEvent>,
    pub preview_now_ms: f64,
    pub preview_width: f64,
    pub preview_height: f64,

    // Misc
    pub next_seq: u64,
}

impl Default for U4UiState {
    fn default() -> Self {
        Self {
            variables_open: false,
            variables_expanded: false,
            var_search: String::new(),
            var_active_collection_id: String::new(),
            var_focus_id: String::new(),
            var_focus_seq: 0,
            var_bind_open: false,
            var_bind_target: String::new(),
            var_bind_search: String::new(),
            var_bind_y: 160.0,
            var_mode_menu_open: false,
            var_mode_menu_col: String::new(),
            var_mode_menu_y: 160.0,
            comments_show_resolved: true,
            comments_query: String::new(),
            comments_sort: "newest".to_owned(),
            active_thread_id: None,
            draft_pos: None,
            draft_focus_seq: 0,
            reply_focus_seq: 0,
            delete_thread_id: None,
            comment_author: "You".to_owned(),
            dm_state: DesignMemoryUiState::default(),
            lint_scope: "page".to_owned(),
            lint_show_error: true,
            lint_show_warning: true,
            lint_show_info: true,
            lint_collapsed_groups: BTreeSet::new(),
            lint_issues_cache: Vec::new(),
            preview_open: false,
            preview_graph: None,
            preview_start_frame: String::new(),
            preview_events: Vec::new(),
            preview_now_ms: 0.0,
            preview_width: 320.0,
            preview_height: 240.0,
            next_seq: 1,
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

fn build_var_bind_options(
    app: &App,
    target: &str,
    search: &str,
) -> (String, Vec<VarBindOptionData>) {
    let graph = app.document.graph();
    let Some(first_id) = app.editor.state.selected_ids.first() else {
        return (String::new(), Vec::new());
    };
    let Some(node) = graph.node(first_id) else {
        return (String::new(), Vec::new());
    };
    let (kind, idx_str) = target.split_once(':').unwrap_or((target, "0"));
    let idx: usize = idx_str.parse().unwrap_or(0);
    let field_key = if kind == "stroke" {
        format!("strokes/{idx}/color")
    } else {
        format!("fills/{idx}/color")
    };
    let current_var = node
        .bound_variables
        .value()
        .and_then(|r| r.0.iter().find(|(k, _)| s_of(k) == field_key))
        .map(|(_, v)| s_of(v))
        .unwrap_or_default();
    let kind_label = if kind == "stroke" {
        "solid stroke"
    } else {
        "solid fill"
    };
    let q = search.trim().to_lowercase();
    let collections = graph.vars().collections();
    let mut options = Vec::new();
    for var in graph.vars().variables().values() {
        if var.is_deleted() || var.type_ != VarType::Color {
            continue;
        }
        let name = s_of(&var.name);
        if !q.is_empty() && !name.to_lowercase().contains(&q) {
            continue;
        }
        let col = collections.get(&var.collection_id);
        let col_name = col.map(|c| s_of(&c.name)).unwrap_or_default();
        let resolved_color = col
            .and_then(|c| {
                let mode_id = &c.default_mode_id;
                var.values_by_mode
                    .0
                    .iter()
                    .find(|(k, _)| k == mode_id)
                    .or_else(|| var.values_by_mode.0.first())
            })
            .and_then(|(_, v)| match v {
                VarValue::Color(c) => Some(c),
                _ => None,
            })
            .cloned()
            .unwrap_or(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            });
        // Accessible label matches TS `VariableBindingPicker` / F10: `"solid fill brand-red"`.
        let label = format!("{kind_label} {name}");
        options.push(VarBindOptionData {
            id: s_of(&var.id).into(),
            name: name.into(),
            label: label.into(),
            collection: col_name.into(),
            is_color: true,
            swatch: slint_color(&resolved_color),
        });
    }
    (current_var, options)
}

fn collection_mode_options(app: &App, col_id: &str) -> Vec<VarModeMenuModeData> {
    let graph = app.document.graph();
    let Some(col) = graph.vars().collections().get(&js_str(col_id)) else {
        return Vec::new();
    };
    let current_mode = app
        .editor
        .state
        .selected_ids
        .first()
        .and_then(|id| graph.node(id))
        .and_then(|n| n.variable_modes.value())
        .and_then(|m| m.0.iter().find(|(k, _)| s_of(k) == col_id))
        .map(|(_, v)| s_of(v));
    let mut out = vec![VarModeMenuModeData {
        id: "__auto__".into(),
        name: "Auto".into(),
        active: current_mode.is_none(),
    }];
    for mode in &col.modes {
        let mid = s_of(&mode.mode_id);
        out.push(VarModeMenuModeData {
            active: current_mode.as_deref() == Some(mid.as_str()),
            id: mid.into(),
            name: s_of(&mode.name).into(),
        });
    }
    out
}

fn lint_config_for_scope(app: &App, scope: &str) -> LintOptions {
    let root_ids = match scope {
        "selection" => app.editor.state.selected_ids.clone(),
        "document" => app.document.graph().get_pages(false),
        _ => vec![app.editor.state.current_page_id.clone()],
    };
    LintOptions {
        preset: Some("recommended".to_owned()),
        root_ids,
        ..LintOptions::default()
    }
}

fn run_lint_check(app: &App, scope: &str) -> Vec<Value> {
    let opts = lint_config_for_scope(app, scope);
    let Ok(json_text) = lint(app.document.graph(), &opts) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&json_text) else {
        return Vec::new();
    };
    let raw: Vec<Value> = val
        .get("messages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let page_id = s_of(&app.editor.state.current_page_id);
    let issues = to_design_issues(&raw, &page_id);
    if scope == "selection" {
        let roots: std::collections::HashSet<String> =
            app.editor.state.selected_ids.iter().map(s_of).collect();
        issues_within(&issues, app.document.graph(), &roots)
    } else {
        issues
    }
}

fn component_command_enabled(app: &App, id: &str) -> bool {
    let g = app.document.graph();
    let sel = &app.editor.state.selected_ids;
    match id {
        "selection.createComponent" => !sel.is_empty(),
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
        _ => false,
    }
}

pub(super) fn u4_command_enabled(app: Option<&App>, id: &str) -> bool {
    match id {
        "variables" | "view-comments" | "toggle-comments" => app.is_some(),
        _ => app.is_some_and(|a| component_command_enabled(a, id)),
    }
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
        "selection.convertToFrame" => {
            let Some(comp_id) = editor.state.selected_ids.first().cloned() else {
                return false;
            };
            editor.convert_component_to_frame(document.graph_mut(), &comp_id)
        }
        _ => return false,
    };
    matches!(res, Ok(true))
}

impl Shell {
    pub fn refresh_u4(&self) {
        let Some(window) = self.window() else { return };
        let u4 = window.global::<U4>();
        let Some(app_rc) = self.app() else {
            u4.set_show_combine_variants(false);
            u4.set_show_add_variant(false);
            u4.set_is_instance(false);
            u4.set_show_variants_section(false);
            u4.set_show_prototype(false);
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

        // Variant authoring section for a variant inside a COMPONENT_SET.
        let mut variant_props = Vec::new();
        let mut show_variants = false;
        if sel.len() == 1
            && first_type == "COMPONENT"
            && let Some(node) = first
            && let Some(parent_id) = node.parent_id.value().and_then(Option::as_ref)
            && let Some(parent) = g.node(parent_id)
            && parent.type_.value().map(|t| t.as_str()) == Some("COMPONENT_SET")
            && let Some(defs) = parent.component_property_definitions.value()
        {
            for def in defs {
                if def.type_.as_str() != "VARIANT" {
                    continue;
                }
                let val = node
                    .component_property_values
                    .value()
                    .and_then(|v| v.0.iter().find(|(k, _)| *k == def.id || *k == def.name))
                    .map(|(_, v)| s_of(v))
                    .or_else(|| {
                        def.variant_options
                            .value()
                            .and_then(|o| o.first())
                            .map(s_of)
                    })
                    .unwrap_or_default();
                let label = s_of(&def.name);
                variant_props.push(VariantPropRowData {
                    id: s_of(&def.id).into(),
                    name: label.into(),
                    value: val.into(),
                });
            }
            show_variants = !variant_props.is_empty();
        }
        u4.set_show_variants_section(show_variants);
        u4.set_variant_props(ModelRc::new(VecModel::from(variant_props)));

        // Instance variant property switchers.
        let mut inst_variants = Vec::new();
        if is_instance
            && let Some(inst_id) = sel.first()
            && let Some(main_id) = g.instance_main_component(inst_id)
            && let Some(main) = g.node(&main_id)
            && let Some(parent_id) = main.parent_id.value().and_then(Option::as_ref)
            && let Some(set) = g.node(parent_id)
            && set.type_.value().map(|t| t.as_str()) == Some("COMPONENT_SET")
            && let Some(defs) = set.component_property_definitions.value()
        {
            for def in defs {
                if def.type_.as_str() != "VARIANT" {
                    continue;
                }
                let prop_name = s_of(&def.name);
                let cur = main
                    .component_property_values
                    .value()
                    .and_then(|v| v.0.iter().find(|(k, _)| *k == def.id || *k == def.name))
                    .map(|(_, v)| s_of(v))
                    .unwrap_or_default();
                inst_variants.push(InstanceVariantRowData {
                    name: prop_name.into(),
                    value: cur.into(),
                });
            }
        }
        u4.set_instance_variants(ModelRc::new(VecModel::from(inst_variants)));

        // -- Variables counts & dialog --
        let collections: Vec<Collection> = g
            .vars()
            .collections()
            .values()
            .filter(|c| !c.is_deleted())
            .cloned()
            .collect();
        let all_vars: Vec<Variable> = g
            .vars()
            .variables()
            .values()
            .filter(|v| !v.is_deleted())
            .cloned()
            .collect();
        u4.set_has_variables(!all_vars.is_empty());
        u4.set_has_variable_collections(!collections.is_empty());
        u4.set_var_count(all_vars.len() as i32);
        u4.set_var_collection_count(collections.len() as i32);

        let mut u4_state = self.u4.borrow_mut();
        u4.set_variables_open(u4_state.variables_open);
        u4.set_variables_expanded(u4_state.variables_expanded);
        u4.set_var_search(u4_state.var_search.as_str().into());
        u4.set_var_focus_id(u4_state.var_focus_id.as_str().into());
        u4.set_var_focus_seq(u4_state.var_focus_seq);

        if u4_state.var_active_collection_id.is_empty()
            || !collections
                .iter()
                .any(|c| s_of(&c.id) == u4_state.var_active_collection_id)
        {
            u4_state.var_active_collection_id =
                collections.first().map(|c| s_of(&c.id)).unwrap_or_default();
        }
        let active_col_id = u4_state.var_active_collection_id.clone();
        let col_rows: Vec<VarCollectionRowData> = collections
            .iter()
            .map(|c| {
                let cid = s_of(&c.id);
                let count = all_vars
                    .iter()
                    .filter(|v| s_of(&v.collection_id) == cid)
                    .count();
                VarCollectionRowData {
                    active: cid == active_col_id,
                    id: cid.into(),
                    name: s_of(&c.name).into(),
                    count: count as i32,
                }
            })
            .collect();
        u4.set_var_collections(ModelRc::new(VecModel::from(col_rows)));

        let active_col = collections.iter().find(|c| s_of(&c.id) == active_col_id);
        u4.set_var_active_collection_id(active_col_id.as_str().into());
        u4.set_var_active_collection_name(
            active_col.map(|c| s_of(&c.name)).unwrap_or_default().into(),
        );
        let mode_cols: Vec<VarModeColData> = active_col
            .map(|c| {
                c.modes
                    .iter()
                    .map(|m| VarModeColData {
                        id: s_of(&m.mode_id).into(),
                        name: s_of(&m.name).into(),
                        is_default: m.mode_id == c.default_mode_id,
                    })
                    .collect()
            })
            .unwrap_or_default();
        u4.set_var_modes(ModelRc::new(VecModel::from(mode_cols)));

        let q = u4_state.var_search.trim().to_lowercase();
        let var_rows: Vec<VarRowData> = active_col
            .map(|c| {
                all_vars
                    .iter()
                    .filter(|v| v.collection_id == c.id)
                    .filter(|v| q.is_empty() || s_of(&v.name).to_lowercase().contains(&q))
                    .map(|v| {
                        let cells: Vec<VarValueCellData> = c
                            .modes
                            .iter()
                            .map(|m| {
                                let raw = v
                                    .values_by_mode
                                    .0
                                    .iter()
                                    .find(|(k, _)| *k == m.mode_id)
                                    .map(|(_, val)| val);
                                match (v.type_, raw) {
                                    (VarType::Color, Some(VarValue::Color(col))) => {
                                        VarValueCellData {
                                            mode_id: s_of(&m.mode_id).into(),
                                            text: color_to_hex(col).into(),
                                            swatch: slint_color(col),
                                            is_color: true,
                                            is_bool: false,
                                            bool_val: false,
                                        }
                                    }
                                    (VarType::Boolean, Some(VarValue::Bool(b))) => {
                                        VarValueCellData {
                                            mode_id: s_of(&m.mode_id).into(),
                                            text: if *b { "true" } else { "false" }.into(),
                                            swatch: slint::Color::default(),
                                            is_color: false,
                                            is_bool: true,
                                            bool_val: *b,
                                        }
                                    }
                                    (VarType::Float, Some(VarValue::Num(n))) => VarValueCellData {
                                        mode_id: s_of(&m.mode_id).into(),
                                        text: format!("{n}").into(),
                                        swatch: slint::Color::default(),
                                        is_color: false,
                                        is_bool: false,
                                        bool_val: false,
                                    },
                                    (VarType::String, Some(VarValue::Str(s))) => VarValueCellData {
                                        mode_id: s_of(&m.mode_id).into(),
                                        text: s_of(s).into(),
                                        swatch: slint::Color::default(),
                                        is_color: false,
                                        is_bool: false,
                                        bool_val: false,
                                    },
                                    _ => VarValueCellData {
                                        mode_id: s_of(&m.mode_id).into(),
                                        text: String::new().into(),
                                        swatch: slint::Color::from_rgb_u8(0, 0, 0),
                                        is_color: v.type_ == VarType::Color,
                                        is_bool: v.type_ == VarType::Boolean,
                                        bool_val: false,
                                    },
                                }
                            })
                            .collect();
                        let vtype = match v.type_ {
                            VarType::Color => "COLOR",
                            VarType::Float => "FLOAT",
                            VarType::String => "STRING",
                            VarType::Boolean => "BOOLEAN",
                        };
                        VarRowData {
                            id: s_of(&v.id).into(),
                            name: s_of(&v.name).into(),
                            var_type: vtype.into(),
                            cells: ModelRc::new(VecModel::from(cells)),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        u4.set_var_rows(ModelRc::new(VecModel::from(var_rows)));

        // Variable binding popover
        u4.set_var_bind_open(u4_state.var_bind_open);
        u4.set_var_bind_target(u4_state.var_bind_target.as_str().into());
        u4.set_var_bind_search(u4_state.var_bind_search.as_str().into());
        u4.set_var_bind_y(u4_state.var_bind_y);
        if u4_state.var_bind_open {
            let (cur, opts) =
                build_var_bind_options(&app, &u4_state.var_bind_target, &u4_state.var_bind_search);
            u4.set_var_bind_current(cur.into());
            u4.set_var_bind_options(ModelRc::new(VecModel::from(opts)));
        }

        // Variable mode menu popover
        u4.set_var_mode_menu_open(u4_state.var_mode_menu_open);
        u4.set_var_mode_menu_y(u4_state.var_mode_menu_y);
        u4.set_var_mode_menu_col(u4_state.var_mode_menu_col.as_str().into());
        let mode_cols_menu: Vec<VarModeMenuColData> = collections
            .iter()
            .map(|c| VarModeMenuColData {
                id: s_of(&c.id).into(),
                name: s_of(&c.name).into(),
            })
            .collect();
        u4.set_var_mode_cols(ModelRc::new(VecModel::from(mode_cols_menu)));
        if !u4_state.var_mode_menu_col.is_empty() {
            let modes = collection_mode_options(&app, &u4_state.var_mode_menu_col);
            u4.set_var_mode_modes(ModelRc::new(VecModel::from(modes)));
        }

        // -- Prototype section --
        let show_proto = sel.len() == 1 && first_type != "CONNECTOR" && !first_type.is_empty();
        u4.set_show_prototype(show_proto);
        if show_proto
            && let Some(node) = first
            && let Some(node_id) = sel.first()
        {
            u4.set_prototype_inherited_count(inherited_reaction_count(g, node_id) as i32);
            let page_frames: BTreeMap<String, String> = g
                .node(&app.editor.state.current_page_id)
                .and_then(|p| p.child_ids.value())
                .map(|children| {
                    children
                        .iter()
                        .filter_map(|cid| {
                            let cn = g.node(cid)?;
                            let t = cn.type_.value()?.as_str();
                            if matches!(t, "FRAME" | "COMPONENT" | "COMPONENT_SET" | "SECTION") {
                                Some((s_of(cid), cn.name.value().map(s_of).unwrap_or_default()))
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let v_dests: BTreeMap<String, String> = variant_destinations(g, node_id)
                .into_iter()
                .map(|d| (d.value, d.label))
                .collect();
            let s_dests: BTreeMap<String, String> = scroll_destinations(g, node_id)
                .into_iter()
                .map(|d| (d.value, d.label))
                .collect();
            let rx_json = node_reactions_json(node);
            let rx_rows: Vec<PrototypeReactionRowData> = rx_json
                .iter()
                .enumerate()
                .map(|(idx, rx)| {
                    let id = rx
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("rx-{idx}"));
                    let trigger = rx
                        .get("trigger")
                        .and_then(|t| t.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("ON_CLICK");
                    let delay = rx
                        .get("trigger")
                        .and_then(|t| t.get("delay"))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0);
                    let action = action_choice(rx)
                        .ok()
                        .flatten()
                        .unwrap_or_else(|| "NAVIGATE".to_owned());
                    let first_action = rx
                        .get("actions")
                        .and_then(Value::as_array)
                        .and_then(|a| a.first());
                    let dest_id = first_action
                        .and_then(|a| a.get("nodeId"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let dest_label = if dest_id.is_empty() {
                        "None".to_owned()
                    } else {
                        page_frames
                            .get(&dest_id)
                            .or_else(|| v_dests.get(&dest_id))
                            .or_else(|| s_dests.get(&dest_id))
                            .cloned()
                            .unwrap_or_else(|| dest_id.clone())
                    };
                    let show_dest = matches!(
                        action.as_str(),
                        "NAVIGATE" | "OVERLAY" | "CHANGE_TO" | "SCROLL_TO"
                    );
                    let transition = first_action
                        .and_then(|a| a.get("transition"))
                        .and_then(|t| t.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("INSTANT");
                    let duration = first_action
                        .and_then(|a| a.get("transition"))
                        .and_then(|t| t.get("duration"))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.3);
                    let animates = transition != "INSTANT";
                    PrototypeReactionRowData {
                        id: id.into(),
                        trigger: trigger.into(),
                        trigger_label: proto_trigger_label(trigger).into(),
                        has_delay: trigger_has_delay(trigger),
                        delay_ms: format!("{}", (delay * 1000.0).round() as i64).into(),
                        action: action.as_str().into(),
                        action_label: proto_action_label(&action).into(),
                        dest_id: dest_id.into(),
                        dest_label: dest_label.into(),
                        show_dest,
                        transition: transition.into(),
                        transition_label: proto_transition_label(transition).into(),
                        animates,
                        duration_ms: format!("{}", (duration * 1000.0).round() as i64).into(),
                    }
                })
                .collect();
            u4.set_prototype_reactions(ModelRc::new(VecModel::from(rx_rows)));
        } else {
            u4.set_prototype_reactions(ModelRc::default());
            u4.set_prototype_inherited_count(0);
        }

        // -- Comments --
        let comment_mode = app.editor.view.active_tool == "COMMENT";
        u4.set_comment_mode(comment_mode);
        let current_page = s_of(&app.editor.state.current_page_id);
        let viewport = app.viewport;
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
                    if page_id == current_page && (comment_mode || !resolved) {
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
        u4.set_dm_dialog_open(
            u4_state.dm_state.open && (dm_exists || u4_state.dm_state.learn_from.is_some()),
        );
        u4.set_dm_learning(u4_state.dm_state.learn_from.is_some());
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
            let report = describe_design_memory_json(g).ok();
            let count_group = |key: &str| -> usize {
                report
                    .as_ref()
                    .and_then(|r| r.get("groups"))
                    .and_then(|gr| gr.get(key))
                    .map(|g| {
                        g.get("allowed")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len)
                            + g.get("more").and_then(Value::as_u64).unwrap_or(0) as usize
                    })
                    .unwrap_or(0)
            };
            let n_colors = count_group("colors");
            let n_fonts = count_group("fonts");
            let n_sizes = count_group("fontSizes");
            let n_dec = mem
                .get("decisions")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let n_ex = ex_ids.len();
            u4.set_dm_summary_colors(format!("{n_colors} colors").into());
            u4.set_dm_summary_fonts(format!("{n_fonts} fonts").into());
            u4.set_dm_summary_sizes(format!("{n_sizes} sizes").into());
            u4.set_dm_summary_decisions(format!("{n_dec} decisions").into());
            u4.set_dm_summary_examples(format!("{n_ex} examples").into());

            let mut rules = Vec::new();
            for group in ["colors", "fonts", "fontSizes", "spacing", "radius"] {
                if let Some(vals) = mem
                    .get(group)
                    .and_then(|o| o.get("values"))
                    .and_then(Value::as_array)
                {
                    for val in vals {
                        let label = match val {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            other => other.to_string(),
                        };
                        let (has_swatch, swatch) = if group == "colors" {
                            if let Some(c) = parse_hex_color(&label) {
                                (true, slint_color(&c))
                            } else {
                                (false, slint::Color::default())
                            }
                        } else {
                            (false, slint::Color::default())
                        };
                        rules.push(DesignMemoryRuleData {
                            group: group.into(),
                            value: label.as_str().into(),
                            label: label.into(),
                            swatch,
                            has_swatch,
                        });
                    }
                }
            }
            u4.set_dm_rules(ModelRc::new(VecModel::from(rules)));

            let decisions: Vec<DesignMemoryDecisionData> = mem
                .get("decisions")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|d| DesignMemoryDecisionData {
                            id: d.get("id").and_then(Value::as_str).unwrap_or("").into(),
                            text: d.get("text").and_then(Value::as_str).unwrap_or("").into(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            u4.set_dm_decisions(ModelRc::new(VecModel::from(decisions)));

            let examples: Vec<DesignMemoryExampleData> = mem
                .get("examples")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|e| {
                            let nid = e.get("nodeId").and_then(Value::as_str).unwrap_or("");
                            let name = g
                                .node(&js_str(nid))
                                .and_then(|n| n.name.value())
                                .map(s_of)
                                .unwrap_or_else(|| nid.to_owned());
                            let pname = g
                                .page_of(&js_str(nid))
                                .and_then(|p| g.node(&p))
                                .and_then(|n| n.name.value())
                                .map(s_of)
                                .unwrap_or_default();
                            DesignMemoryExampleData {
                                node_id: nid.into(),
                                name: name.into(),
                                page_name: pname.into(),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            u4.set_dm_examples(ModelRc::new(VecModel::from(examples)));
        } else {
            u4.set_dm_selection_pinned(false);
            u4.set_dm_rules(ModelRc::default());
            u4.set_dm_decisions(ModelRc::default());
            u4.set_dm_examples(ModelRc::default());
        }

        // -- Design check (Lint) --
        let lint_active = window.global::<Panels>().get_properties_tab() == "lint";
        u4.set_lint_scope(u4_state.lint_scope.as_str().into());
        u4.set_lint_show_error(u4_state.lint_show_error);
        u4.set_lint_show_warning(u4_state.lint_show_warning);
        u4.set_lint_show_info(u4_state.lint_show_info);
        if lint_active {
            let issues = run_lint_check(&app, &u4_state.lint_scope);
            u4_state.lint_issues_cache = issues.clone();
            let mut err_c = 0i32;
            let mut warn_c = 0i32;
            let mut info_c = 0i32;
            for item in &issues {
                match item
                    .get("severity")
                    .and_then(Value::as_str)
                    .unwrap_or("info")
                {
                    "error" => err_c += 1,
                    "warning" => warn_c += 1,
                    _ => info_c += 1,
                }
            }
            u4.set_lint_error_count(err_c);
            u4.set_lint_warning_count(warn_c);
            u4.set_lint_info_count(info_c);
            u4.set_lint_count(err_c + warn_c + info_c);

            let filtered: Vec<Value> = issues
                .into_iter()
                .filter(|item| {
                    match item
                        .get("severity")
                        .and_then(Value::as_str)
                        .unwrap_or("info")
                    {
                        "error" => u4_state.lint_show_error,
                        "warning" => u4_state.lint_show_warning,
                        _ => u4_state.lint_show_info,
                    }
                })
                .collect();
            let msgs = DesignCheckMessages::new("en");
            let groups = group_issues_by_rule(&filtered).unwrap_or_default();
            let group_rows: Vec<LintGroupRowData> = groups
                .into_iter()
                .map(|grp| {
                    let rule_id = grp
                        .get("ruleId")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let severity = grp
                        .get("severity")
                        .and_then(Value::as_str)
                        .unwrap_or("info")
                        .to_owned();
                    let title =
                        app_design_extras::design_check::format::rule_title(&rule_id, &msgs);
                    let help = app_design_extras::design_check::format::rule_help(&rule_id, &msgs)
                        .unwrap_or_default();
                    let open = !u4_state.lint_collapsed_groups.contains(&rule_id);
                    let raw_issues = grp
                        .get("issues")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let rows: Vec<LintIssueRowData> = raw_issues
                        .iter()
                        .map(|iss| {
                            let iid = iss
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned();
                            let nid = iss
                                .get("nodeId")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned();
                            let nname = iss
                                .get("nodeName")
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                                .or_else(|| {
                                    g.node(&js_str(&nid)).and_then(|n| n.name.value()).map(s_of)
                                })
                                .unwrap_or_else(|| nid.clone());
                            let detail =
                                app_design_extras::design_check::format::issue_detail(iss, &msgs)
                                    .unwrap_or_default();
                            let sw = app_design_extras::design_check::format::issue_swatch(iss);
                            let (has_swatch, swatch) = match sw {
                                Some(app_design_extras::design_check::format::IssueSwatch::Color {
                                    color,
                                }) => (
                                    true,
                                    parse_hex_color(&color)
                                        .map(|c| slint_color(&c))
                                        .unwrap_or_default(),
                                ),
                                Some(
                                    app_design_extras::design_check::format::IssueSwatch::Contrast {
                                        foreground,
                                        ..
                                    },
                                ) => (
                                    true,
                                    parse_hex_color(&foreground)
                                        .map(|c| slint_color(&c))
                                        .unwrap_or_default(),
                                ),
                                None => (false, slint::Color::default()),
                            };
                            let action =
                                app_design_extras::design_check::format::issue_action(iss, &msgs)
                                    .ok()
                                    .flatten();
                            let allowance =
                                app_design_extras::design_check::format::issue_allowance(iss);
                            LintIssueRowData {
                                id: iid.into(),
                                rule_id: rule_id.as_str().into(),
                                node_id: nid.into(),
                                node_name: nname.into(),
                                detail: detail.into(),
                                severity: severity.as_str().into(),
                                has_swatch,
                                swatch,
                                can_fix: action.is_some(),
                                fix_label: action.map(|a| a.label).unwrap_or_default().into(),
                                can_allow: allowance.is_some() && dm_exists,
                                allow_label: allowance
                                    .map(|a| format!("Allow {}", a.value))
                                    .unwrap_or_default()
                                    .into(),
                            }
                        })
                        .collect();
                    let can_fix_all = rows.iter().filter(|r| r.can_fix).count() > 1;
                    LintGroupRowData {
                        rule_id: rule_id.into(),
                        title: title.into(),
                        help: help.into(),
                        severity: severity.into(),
                        count: rows.len() as i32,
                        open,
                        can_fix_all,
                        issues: ModelRc::new(VecModel::from(rows)),
                    }
                })
                .collect();
            u4.set_lint_empty_label(
                if err_c + warn_c + info_c == 0 {
                    "No issues found"
                } else {
                    "No issues match your filters"
                }
                .into(),
            );
            u4.set_lint_groups(ModelRc::new(VecModel::from(group_rows)));
        }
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
        let app = app_rc.borrow();
        let g = app.document.graph();
        let (kind, rest) = field.split_once(':')?;
        match kind {
            "proto-trigger" => {
                let opts = vec![
                    ("ON_CLICK".into(), "On click".into()),
                    ("ON_HOVER".into(), "While hovering".into()),
                    ("ON_PRESS".into(), "While pressing".into()),
                    ("MOUSE_ENTER".into(), "Mouse enter".into()),
                    ("MOUSE_LEAVE".into(), "Mouse leave".into()),
                    ("AFTER_TIMEOUT".into(), "After delay".into()),
                ];
                let cur = app
                    .editor
                    .state
                    .selected_ids
                    .first()
                    .and_then(|id| g.node(id))
                    .and_then(|n| {
                        node_reactions_json(n)
                            .into_iter()
                            .find(|r| r.get("id").and_then(Value::as_str) == Some(rest))
                    })
                    .and_then(|r| {
                        r.get("trigger")
                            .and_then(|t| t.get("type"))
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    });
                Some(("Trigger", opts, cur))
            }
            "proto-action" => {
                let opts = vec![
                    ("NAVIGATE".into(), "Navigate to".into()),
                    ("OVERLAY".into(), "Open overlay".into()),
                    ("CHANGE_TO".into(), "Change to".into()),
                    ("SCROLL_TO".into(), "Scroll to".into()),
                    ("BACK".into(), "Back".into()),
                    ("CLOSE".into(), "Close overlay".into()),
                    ("SET_VARIABLE".into(), "Set variable".into()),
                    ("SET_VARIABLE_MODE".into(), "Set variable mode".into()),
                    ("CONDITIONAL".into(), "Conditional".into()),
                ];
                let cur = app
                    .editor
                    .state
                    .selected_ids
                    .first()
                    .and_then(|id| g.node(id))
                    .and_then(|n| {
                        node_reactions_json(n)
                            .into_iter()
                            .find(|r| r.get("id").and_then(Value::as_str) == Some(rest))
                    })
                    .and_then(|r| action_choice(&r).ok().flatten());
                Some(("Action", opts, cur))
            }
            "proto-dest" => {
                let node_id = app.editor.state.selected_ids.first()?;
                let node = g.node(node_id)?;
                let rx = node_reactions_json(node)
                    .into_iter()
                    .find(|r| r.get("id").and_then(Value::as_str) == Some(rest))?;
                let nav = rx
                    .get("actions")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(|a| a.get("navigation"))
                    .and_then(Value::as_str)
                    .unwrap_or("NAVIGATE");
                let mut opts: Vec<(String, String)> = Vec::new();
                if nav == "CHANGE_TO" {
                    for d in variant_destinations(g, node_id) {
                        opts.push((d.value, d.label));
                    }
                } else if nav == "SCROLL_TO" {
                    for d in scroll_destinations(g, node_id) {
                        opts.push((d.value, d.label));
                    }
                } else if let Some(children) = g
                    .node(&app.editor.state.current_page_id)
                    .and_then(|p| p.child_ids.value())
                {
                    for cid in children {
                        if cid == node_id {
                            continue;
                        }
                        if let Some(cn) = g.node(cid) {
                            let t = cn.type_.value().map(|ty| ty.as_str()).unwrap_or("");
                            if matches!(t, "FRAME" | "COMPONENT" | "COMPONENT_SET" | "SECTION") {
                                opts.push((
                                    s_of(cid),
                                    cn.name.value().map(s_of).unwrap_or_default(),
                                ));
                            }
                        }
                    }
                }
                let cur = rx
                    .get("actions")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(|a| a.get("nodeId"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                Some(("Destination", opts, cur))
            }
            "proto-transition" => {
                let opts = vec![
                    ("INSTANT".into(), "Instant".into()),
                    ("DISSOLVE".into(), "Dissolve".into()),
                    ("SMART_ANIMATE".into(), "Smart animate".into()),
                ];
                let cur = app
                    .editor
                    .state
                    .selected_ids
                    .first()
                    .and_then(|id| g.node(id))
                    .and_then(|n| {
                        node_reactions_json(n)
                            .into_iter()
                            .find(|r| r.get("id").and_then(Value::as_str) == Some(rest))
                    })
                    .and_then(|r| {
                        r.get("actions")
                            .and_then(Value::as_array)
                            .and_then(|a| a.first())
                            .and_then(|a| a.get("transition"))
                            .and_then(|t| t.get("type"))
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    });
                Some(("Animation", opts, cur))
            }
            "instance-variant" => {
                let inst_id = app.editor.state.selected_ids.first()?;
                let main_id = g.instance_main_component(inst_id)?;
                let main = g.node(&main_id)?;
                let parent_id = main.parent_id.value().and_then(Option::as_ref)?;
                let set = g.node(parent_id)?;
                let defs = set.component_property_definitions.value()?;
                let def = defs.iter().find(|d| s_of(&d.name) == rest)?;
                let opts: Vec<(String, String)> = def
                    .variant_options
                    .value()
                    .map(|list| list.iter().map(|v| (s_of(v), s_of(v))).collect())
                    .unwrap_or_default();
                let cur = main
                    .component_property_values
                    .value()
                    .and_then(|v| v.0.iter().find(|(k, _)| *k == def.id || *k == def.name))
                    .map(|(_, v)| s_of(v));
                Some(("Variant", opts, cur))
            }
            _ => None,
        }
    }

    pub(super) fn pick_u4_menu(&mut self, kind: &str, rest: &str, value: &str) -> bool {
        let Some(app_rc) = self.app() else {
            return false;
        };
        if kind == "instance-variant" {
            let mut app = app_rc.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let Some(inst_id) = editor.state.selected_ids.first().cloned() else {
                return false;
            };
            let _ = editor.switch_instance_variant(
                document.graph_mut(),
                &inst_id,
                &js_str(rest),
                &js_str(value),
            );
            app.dirty = true;
            drop(app);
            self.after_panel_edit();
            return true;
        }
        let updated = {
            let mut app = app_rc.borrow_mut();
            let Some(node_id) = app.editor.state.selected_ids.first().cloned() else {
                return false;
            };
            let Some(node) = app.document.graph().node(&node_id).cloned() else {
                return false;
            };
            let list = node_reactions_json(&node);
            let next_list = with_reaction_change(&list, rest, |rx| match kind {
                "proto-trigger" => set_trigger_type(rx, value),
                "proto-action" => set_action_choice(rx, value),
                "proto-dest" => set_target(rx, if value.is_empty() { None } else { Some(value) }),
                "proto-transition" => set_transition(rx, value),
                _ => Ok(rx.clone()),
            });
            let Ok(next_list) = next_list else {
                return false;
            };
            write_node_reactions(&mut app, &node_id, &next_list).is_ok()
        };
        if updated {
            self.after_panel_edit();
        }
        updated
    }

    pub(super) fn commit_u4_field(&mut self, id: &str, text: &str) -> bool {
        let Some((kind, rest)) = id.split_once(':') else {
            return false;
        };
        if !matches!(kind, "proto-delay" | "proto-duration") {
            return false;
        }
        let Ok(ms) = text.trim().trim_end_matches("ms").trim().parse::<f64>() else {
            return true;
        };
        let secs = (ms / 1000.0).max(0.0);
        let Some(app_rc) = self.app() else {
            return true;
        };
        let mut app = app_rc.borrow_mut();
        let Some(node_id) = app.editor.state.selected_ids.first().cloned() else {
            return true;
        };
        let Some(node) = app.document.graph().node(&node_id).cloned() else {
            return true;
        };
        let list = node_reactions_json(&node);
        let next_list = with_reaction_change(&list, rest, |rx| {
            if kind == "proto-delay" {
                set_delay(rx, secs)
            } else {
                set_transition_duration(rx, secs)
            }
        });
        if let Ok(next_list) = next_list {
            let _ = write_node_reactions(&mut app, &node_id, &next_list);
        }
        drop(app);
        self.after_panel_edit();
        true
    }

    pub(super) fn open_variables_dialog(&mut self) {
        self.u4.borrow_mut().variables_open = true;
        self.refresh_u4();
    }

    pub(super) fn close_variables_dialog(&mut self) {
        let mut st = self.u4.borrow_mut();
        st.variables_open = false;
        drop(st);
        if let Some(window) = self.window() {
            window.global::<U4>().set_var_create_menu_open(false);
        }
        self.refresh_u4();
    }

    pub(super) fn toggle_prototype_preview(&mut self) {
        if self.u4.borrow().preview_open {
            self.close_prototype_preview();
        } else {
            self.open_prototype_preview();
        }
    }

    pub(super) fn open_prototype_preview(&mut self) {
        let Some(app_rc) = self.app() else { return };
        let (snapshot_graph, start_id) = {
            let app = app_rc.borrow();
            let g = app.document.graph();
            let selected = app
                .editor
                .state
                .selected_ids
                .first()
                .and_then(|id| g.node(id));
            let start = top_frame_of(g, selected).or_else(|| {
                g.node(&app.page_id)
                    .and_then(|p| p.child_ids.value())
                    .and_then(|kids| {
                        kids.iter().find_map(|kid| {
                            let n = g.node(kid)?;
                            top_frame_of(g, Some(n))
                        })
                    })
            });
            let Some(start) = start else {
                drop(app);
                self.toast("Select a frame to preview", ToastTone::Default);
                return;
            };
            if let Err(err) = PlayWindow::open(g, &start) {
                drop(app);
                self.toast(&err, ToastTone::Error);
                return;
            }
            let page_ids = g.get_pages(false);
            let mut root_ids = Vec::new();
            for pid in &page_ids {
                if let Some(kids) = g.node(pid).and_then(|p| p.child_ids.value()) {
                    root_ids.extend(kids.iter().cloned());
                }
            }
            let copy = extract_page_context(
                g,
                &page_ids,
                &root_ids,
                ExtractOptions {
                    component_sets: true,
                    share_tables: true,
                },
            );
            let copy = match copy {
                Ok(c) => c,
                Err(err) => {
                    drop(app);
                    self.toast(&err, ToastTone::Error);
                    return;
                }
            };
            (copy, s_of(&start))
        };
        {
            let mut st = self.u4.borrow_mut();
            st.preview_open = true;
            st.preview_graph = Some(snapshot_graph);
            st.preview_start_frame = start_id;
            st.preview_events.clear();
            st.preview_now_ms = 0.0;
        }
        self.sync_preview_ui();
    }

    pub(super) fn close_prototype_preview(&mut self) {
        {
            let mut st = self.u4.borrow_mut();
            st.preview_open = false;
            st.preview_graph = None;
            st.preview_start_frame.clear();
            st.preview_events.clear();
            st.preview_now_ms = 0.0;
        }
        if let Some(window) = self.window() {
            window.global::<U4>().set_preview_open(false);
        }
    }

    pub(super) fn preview_send_key(&mut self, key: WindowKey) {
        let should_close = {
            let mut st = self.u4.borrow_mut();
            if !st.preview_open {
                return;
            }
            if key == WindowKey::Restart {
                st.preview_events.clear();
                st.preview_now_ms = 0.0;
                false
            } else {
                st.preview_events.push(PreviewEvent::Key(key));
                match st.preview_graph.as_ref() {
                    Some(g) => replay_play_window(
                        g,
                        &st.preview_start_frame,
                        &st.preview_events,
                        st.preview_now_ms,
                    )
                    .map(|w| w.is_closed())
                    .unwrap_or(true),
                    None => true,
                }
            }
        };
        if should_close {
            self.close_prototype_preview();
        } else {
            self.sync_preview_ui();
        }
    }

    pub(super) fn preview_click(&mut self, norm_x: f32, norm_y: f32) {
        let should_close = {
            let mut st = self.u4.borrow_mut();
            if !st.preview_open {
                return;
            }
            let x = f64::from(norm_x.clamp(0.0, 1.0)) * st.preview_width.max(1.0);
            let y = f64::from(norm_y.clamp(0.0, 1.0)) * st.preview_height.max(1.0);
            st.preview_events.push(PreviewEvent::Pointer {
                x,
                y,
                trigger: PrototypeTriggerType::OnClick,
            });
            match st.preview_graph.as_ref() {
                Some(g) => replay_play_window(
                    g,
                    &st.preview_start_frame,
                    &st.preview_events,
                    st.preview_now_ms,
                )
                .map(|w| w.is_closed())
                .unwrap_or(true),
                None => true,
            }
        };
        if should_close {
            self.close_prototype_preview();
        } else {
            self.sync_preview_ui();
        }
    }

    fn sync_preview_ui(&mut self) {
        let Some(window) = self.window() else { return };
        let u4 = window.global::<U4>();
        let mut st = self.u4.borrow_mut();
        if !st.preview_open {
            u4.set_preview_open(false);
            return;
        }
        let Some(graph) = st.preview_graph.as_ref() else {
            u4.set_preview_open(false);
            return;
        };
        let Ok(mut play_win) = replay_play_window(
            graph,
            &st.preview_start_frame,
            &st.preview_events,
            st.preview_now_ms,
        ) else {
            st.preview_open = false;
            u4.set_preview_open(false);
            return;
        };
        let shown = play_win.shown_frame();
        let name = graph
            .node(&shown)
            .and_then(|n| n.name.value())
            .map(s_of)
            .unwrap_or_else(|| "Preview".to_owned());
        let (w, h) = graph
            .node(&shown)
            .map(|n| {
                let b = graph.axis_aligned_world_bounds(n);
                (b.width.max(1.0), b.height.max(1.0))
            })
            .unwrap_or((320.0, 240.0));
        let overlay_count = i32::try_from(play_win.overlays().len()).unwrap_or(0);
        let can_back = play_win.session().history.len() > 1 || overlay_count > 0;
        let max_side = w.max(h);
        let scale = if max_side > 1024.0 {
            1024.0 / max_side
        } else {
            1.0
        };
        let capture = Rc::new(RefCell::new(None));
        let mut renderer = DesktopSnapshotRenderer {
            state: Rc::new(RefCell::new(SkiaState::new())),
            capture: Rc::clone(&capture),
        };
        let _ = play_win.snapshot(&mut renderer, scale);
        st.preview_width = w;
        st.preview_height = h;
        if let Some(captured) = capture.borrow_mut().take() {
            let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &captured.pixels,
                captured.width,
                captured.height,
            );
            u4.set_preview_image(slint::Image::from_rgba8_premultiplied(buf));
        }
        u4.set_preview_open(true);
        u4.set_preview_frame_name(name.into());
        u4.set_preview_width(w as f32);
        u4.set_preview_height(h as f32);
        u4.set_preview_overlay_count(overlay_count);
        u4.set_preview_can_go_back(can_back);
    }

    pub(super) fn escape_u4_overlay(&mut self) -> bool {
        if self.u4.borrow().preview_open {
            self.preview_send_key(WindowKey::Escape);
            return true;
        }
        let mut st = self.u4.borrow_mut();
        if st.var_bind_open {
            st.var_bind_open = false;
            drop(st);
            self.refresh_u4();
            return true;
        }
        if st.var_mode_menu_open {
            st.var_mode_menu_open = false;
            st.var_mode_menu_col.clear();
            drop(st);
            self.refresh_u4();
            return true;
        }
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
        if st.dm_state.open {
            st.dm_state.open = false;
            st.dm_state.learn_from = None;
            drop(st);
            self.refresh_u4();
            return true;
        }
        if st.variables_open {
            st.variables_open = false;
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
    {
        let with = with.clone();
        u4.on_set_variant_value(move |prop_id, val| {
            with(&|s| {
                let mut conflict = false;
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    if let Some(vid) = editor.state.selected_ids.first().cloned() {
                        if let Ok(res) = editor.set_variant_property_value(
                            document.graph_mut(),
                            &vid,
                            &js_str(&prop_id),
                            &js_str(val.trim()),
                        ) {
                            conflict = res.contains("\"conflict\"");
                        }
                        app.dirty = true;
                    }
                }
                s.after_panel_edit();
                if let Some(w) = s.window() {
                    w.global::<U4>().set_variant_conflict(conflict);
                }
            });
        });
    }

    // Variables dialog
    {
        let with = with.clone();
        u4.on_variables_open_dialog(move || with(&|s| s.open_variables_dialog()));
    }
    {
        let with = with.clone();
        u4.on_variables_close(move || with(&|s| s.close_variables_dialog()));
    }
    {
        let with = with.clone();
        u4.on_variables_toggle_expand(move || {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.variables_expanded = !st.variables_expanded;
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_search_changed(move |text| {
            with(&|s| {
                s.u4.borrow_mut().var_search = text.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_create_collection(move || {
            with(&|s| {
                let Some(app_rc) = s.app() else { return };
                let mut app = app_rc.borrow_mut();
                let count = app
                    .document
                    .graph()
                    .vars()
                    .collections()
                    .values()
                    .filter(|c| !c.is_deleted())
                    .count();
                let name = if count == 0 {
                    "New collection".to_owned()
                } else {
                    format!("Collection {}", count + 1)
                };
                let cid = js_str(&pen::read::ids::generate_id());
                let mid = js_str(&pen::read::ids::generate_id());
                let col = Collection {
                    id: cid.clone(),
                    name: js_str(&name),
                    modes: vec![Mode {
                        mode_id: mid.clone(),
                        name: js_str("Mode 1"),
                        condition: Field::Absent,
                        sort_position: Field::Absent,
                    }],
                    default_mode_id: mid,
                    variable_ids: Vec::new(),
                    deleted: Field::Absent,
                    rest: Vec::new(),
                };
                let App {
                    document, editor, ..
                } = &mut *app;
                let _ = editor.add_collection(document.graph_mut(), col);
                app.dirty = true;
                drop(app);
                s.u4.borrow_mut().var_active_collection_id = s_of(&cid);
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_select_collection(move |id| {
            with(&|s| {
                s.u4.borrow_mut().var_active_collection_id = id.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_rename_collection(move |id, name| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.rename_collection(
                        document.graph_mut(),
                        &js_str(&id),
                        &js_str(name.trim()),
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_delete_collection(move |id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.remove_collection(document.graph_mut(), &js_str(&id));
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_add_mode(move || {
            with(&|s| {
                let cid = s.u4.borrow().var_active_collection_id.clone();
                if cid.is_empty() {
                    return;
                }
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.add_mode(document.graph_mut(), &js_str(&cid), None);
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_rename_mode(move |mid, name| {
            with(&|s| {
                let cid = s.u4.borrow().var_active_collection_id.clone();
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.rename_mode(
                        document.graph_mut(),
                        &js_str(&cid),
                        &js_str(&mid),
                        &js_str(name.trim()),
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_delete_mode(move |mid| {
            with(&|s| {
                let cid = s.u4.borrow().var_active_collection_id.clone();
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.remove_mode(document.graph_mut(), &js_str(&cid), &js_str(&mid));
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_create_variable(move |var_type| {
            with(&|s| {
                let cid = s.u4.borrow().var_active_collection_id.clone();
                if cid.is_empty() {
                    return;
                }
                let Some(app_rc) = s.app() else { return };
                let mut app = app_rc.borrow_mut();
                let Some(col) = app
                    .document
                    .graph()
                    .vars()
                    .collections()
                    .get(&js_str(&cid))
                    .cloned()
                else {
                    return;
                };
                let (vtype, default_val, prefix) = match var_type.as_str() {
                    "FLOAT" => (VarType::Float, VarValue::Num(0.0), "number"),
                    "STRING" => (VarType::String, VarValue::Str(js_str("")), "string"),
                    "BOOLEAN" => (VarType::Boolean, VarValue::Bool(false), "boolean"),
                    _ => (
                        VarType::Color,
                        VarValue::Color(Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        "color",
                    ),
                };
                let existing = app
                    .document
                    .graph()
                    .vars()
                    .variables()
                    .values()
                    .filter(|v| !v.is_deleted() && s_of(&v.collection_id) == cid)
                    .count();
                let vid = js_str(&pen::read::ids::generate_id());
                let values: Vec<(JsString, VarValue)> = col
                    .modes
                    .iter()
                    .map(|m| (m.mode_id.clone(), default_val.clone()))
                    .collect();
                let var = Variable {
                    id: vid.clone(),
                    name: js_str(&format!("{prefix}-{}", existing + 1)),
                    type_: vtype,
                    collection_id: col.id,
                    values_by_mode: Record(values),
                    description: js_str(""),
                    hidden_from_publishing: false,
                    deleted: Field::Absent,
                    rest: Vec::new(),
                };
                let App {
                    document, editor, ..
                } = &mut *app;
                let _ = editor.add_variable(document.graph_mut(), var);
                app.dirty = true;
                drop(app);
                {
                    let mut st = s.u4.borrow_mut();
                    st.var_focus_id = s_of(&vid);
                    st.var_focus_seq += 1;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_rename_variable(move |id, name| {
            with(&|s| {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return;
                }
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.rename_variable(
                        document.graph_mut(),
                        &js_str(&id),
                        &js_str(trimmed),
                    );
                    app.dirty = true;
                }
                s.u4.borrow_mut().var_focus_id.clear();
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_delete_variable(move |id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.remove_variable(document.graph_mut(), &js_str(&id));
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_set_value(move |vid, mid, text| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let Some(vtype) = app
                        .document
                        .graph()
                        .vars()
                        .variables()
                        .get(&js_str(&vid))
                        .map(|v| v.type_)
                    else {
                        return;
                    };
                    let val = match vtype {
                        VarType::Color => parse_hex_color(&text).map(VarValue::Color),
                        VarType::Float => text.trim().parse::<f64>().ok().map(VarValue::Num),
                        VarType::String => Some(VarValue::Str(js_str(&text))),
                        VarType::Boolean => Some(VarValue::Bool(matches!(
                            text.trim().to_lowercase().as_str(),
                            "true" | "1" | "yes"
                        ))),
                    };
                    if let Some(v) = val {
                        let App {
                            document, editor, ..
                        } = &mut *app;
                        let _ = editor.update_variable_value(
                            document.graph_mut(),
                            &js_str(&vid),
                            &js_str(&mid),
                            v,
                            None,
                        );
                        app.dirty = true;
                    }
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_variables_toggle_bool(move |vid, mid| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let cur = app
                        .document
                        .graph()
                        .vars()
                        .variables()
                        .get(&js_str(&vid))
                        .and_then(|v| {
                            v.values_by_mode
                                .0
                                .iter()
                                .find(|(k, _)| s_of(k) == mid.as_str())
                        })
                        .is_some_and(|(_, val)| matches!(val, VarValue::Bool(true)));
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.update_variable_value(
                        document.graph_mut(),
                        &js_str(&vid),
                        &js_str(&mid),
                        VarValue::Bool(!cur),
                        None,
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }

    // Variable binding popover
    {
        let with = with.clone();
        u4.on_var_bind_open_for(move |target, y| {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.var_bind_open = true;
                st.var_bind_target = target.to_string();
                st.var_bind_search.clear();
                st.var_bind_y = y;
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_bind_close(move || {
            with(&|s| {
                s.u4.borrow_mut().var_bind_open = false;
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_bind_search_changed(move |text| {
            with(&|s| {
                s.u4.borrow_mut().var_bind_search = text.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_bind_select(move |var_id| {
            with(&|s| {
                let target = s.u4.borrow().var_bind_target.clone();
                let (kind, idx_str) = target.split_once(':').unwrap_or((&target, "0"));
                let idx: usize = idx_str.parse().unwrap_or(0);
                let field_key = if kind == "stroke" {
                    format!("strokes/{idx}/color")
                } else {
                    format!("fills/{idx}/color")
                };
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let ids = editor.state.selected_ids.clone();
                    for nid in &ids {
                        let _ =
                            document
                                .graph_mut()
                                .bind_variable(nid, &field_key, &js_str(&var_id));
                    }
                    let _ = editor.refresh_variables(document.graph_mut(), &Scope::Subtrees(ids));
                    app.dirty = true;
                }
                s.u4.borrow_mut().var_bind_open = false;
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_bind_detach(move || {
            with(&|s| {
                let target = s.u4.borrow().var_bind_target.clone();
                let (kind, idx_str) = target.split_once(':').unwrap_or((&target, "0"));
                let idx: usize = idx_str.parse().unwrap_or(0);
                let field_key = if kind == "stroke" {
                    format!("strokes/{idx}/color")
                } else {
                    format!("fills/{idx}/color")
                };
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let ids = app.editor.state.selected_ids.clone();
                    for nid in &ids {
                        let _ = app.document.graph_mut().unbind_variable(nid, &field_key);
                    }
                    app.dirty = true;
                }
                s.u4.borrow_mut().var_bind_open = false;
                s.after_panel_edit();
            });
        });
    }

    // Variable mode menu popover
    {
        let with = with.clone();
        u4.on_var_mode_menu_toggle(move |y| {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.var_mode_menu_open = !st.var_mode_menu_open;
                st.var_mode_menu_y = y;
                if !st.var_mode_menu_open {
                    st.var_mode_menu_col.clear();
                }
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_mode_menu_close(move || {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.var_mode_menu_open = false;
                st.var_mode_menu_col.clear();
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_mode_menu_pick_col(move |cid| {
            with(&|s| {
                s.u4.borrow_mut().var_mode_menu_col = cid.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_var_mode_menu_pick_mode(move |mid| {
            with(&|s| {
                let cid = s.u4.borrow().var_mode_menu_col.clone();
                if cid.is_empty() {
                    return;
                }
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let ids = editor.state.selected_ids.clone();
                    for nid in &ids {
                        let mut modes = document
                            .graph()
                            .node(nid)
                            .and_then(|n| n.variable_modes.value().cloned())
                            .unwrap_or_default();
                        modes.0.retain(|(k, _)| s_of(k) != cid);
                        if mid.as_str() != "__auto__" {
                            modes.0.push((js_str(&cid), js_str(&mid)));
                        }
                        let patch = NodePatch(vec![NodeField::Variablemodes(Slot::Value(modes))]);
                        let _ = editor.update_node_with_undo(
                            document.graph_mut(),
                            nid,
                            &patch,
                            js_str("Change variable mode"),
                        );
                    }
                    let _ = editor.refresh_variables(document.graph_mut(), &Scope::Subtrees(ids));
                    app.dirty = true;
                }
                let mut st = s.u4.borrow_mut();
                st.var_mode_menu_open = false;
                st.var_mode_menu_col.clear();
                drop(st);
                s.after_panel_edit();
            });
        });
    }

    // Prototype editing
    {
        let with = with.clone();
        u4.on_prototype_add(move || {
            with(&|s| {
                let id = s.u4.borrow_mut().next_id("rx");
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let Some(nid) = app.editor.state.selected_ids.first().cloned() else {
                        return;
                    };
                    let Some(node) = app.document.graph().node(&nid).cloned() else {
                        return;
                    };
                    let list = node_reactions_json(&node);
                    let rx = create_reaction(&id);
                    let next_list = with_reaction(&list, rx);
                    let _ = write_node_reactions(&mut app, &nid, &next_list);
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_prototype_remove(move |rx_id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let Some(nid) = app.editor.state.selected_ids.first().cloned() else {
                        return;
                    };
                    let Some(node) = app.document.graph().node(&nid).cloned() else {
                        return;
                    };
                    let list = node_reactions_json(&node);
                    let next_list = without_reaction(&list, &rx_id);
                    let _ = write_node_reactions(&mut app, &nid, &next_list);
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_prototype_set_delay(move |rx_id, ms| {
            with(&|s| {
                s.commit_u4_field(&format!("proto-delay:{rx_id}"), &ms);
            });
        });
    }
    {
        let with = with.clone();
        u4.on_prototype_set_duration(move |rx_id, ms| {
            with(&|s| {
                s.commit_u4_field(&format!("proto-duration:{rx_id}"), &ms);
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
                let (tid, author) = {
                    let mut st = s.u4.borrow_mut();
                    (st.next_id("c"), st.comment_author.clone())
                };
                let now = now_iso();
                let color = author_color_for(&author);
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
                let (rid, author) = {
                    let mut st = s.u4.borrow_mut();
                    (st.next_id("r"), st.comment_author.clone())
                };
                let now = now_iso();
                let color = author_color_for(&author);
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
        u4.on_dm_close_dialog(move || {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                st.dm_state.open = false;
                st.dm_state.learn_from = None;
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_delete_memory(move || {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.set_design_memory(
                        document.graph_mut(),
                        None,
                        Some(js_str("Delete design memory")),
                    );
                    app.dirty = true;
                }
                s.u4.borrow_mut().dm_state.open = false;
                s.after_panel_edit();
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
    {
        let with = with.clone();
        u4.on_dm_confirm_learn(move || {
            with(&|s| {
                let Some(app_rc) = s.app() else { return };
                let mut app = app_rc.borrow_mut();
                let mem = core_editor::Editor::design_memory(app.document.graph())
                    .map(|v| app_collab_extras::from_js(&v))
                    .unwrap_or_else(|| {
                        json!({
                            "version": 1,
                            "colors": { "values": [] },
                            "fonts": { "values": [] },
                            "fontSizes": { "values": [] },
                            "spacing": { "values": [] },
                            "radius": { "values": [] },
                            "decisions": [],
                            "examples": [],
                        })
                    });
                let App {
                    document, editor, ..
                } = &mut *app;
                let _ = editor.set_design_memory(
                    document.graph_mut(),
                    Some(app_collab_extras::to_js(&mem)),
                    Some(js_str("Create design memory")),
                );
                app.dirty = true;
                drop(app);
                s.u4.borrow_mut().dm_state.learn_from = None;
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_add_decision(move |text| {
            with(&|s| {
                let trimmed = text.trim().to_owned();
                if trimmed.is_empty() {
                    return;
                }
                let id = s.u4.borrow_mut().next_id("dec");
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = app_collab_extras::design_memory::change_design_memory(
                        editor,
                        document.graph_mut(),
                        |mem| {
                            let mut next = mem.clone();
                            let arr = next
                                .as_object_mut()?
                                .entry("decisions")
                                .or_insert_with(|| Value::Array(Vec::new()))
                                .as_array_mut()?;
                            arr.push(json!({ "id": id, "text": trimmed }));
                            Some(next)
                        },
                        Some("Add design decision".to_owned()),
                    );
                    app.dirty = true;
                }
                if let Some(w) = s.window() {
                    w.global::<U4>().set_dm_new_decision(SharedString::new());
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_remove_decision(move |id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = app_collab_extras::design_memory::change_design_memory(
                        editor,
                        document.graph_mut(),
                        |mem| {
                            let mut next = mem.clone();
                            if let Some(arr) = next
                                .as_object_mut()?
                                .get_mut("decisions")
                                .and_then(Value::as_array_mut)
                            {
                                arr.retain(|d| {
                                    d.get("id").and_then(Value::as_str) != Some(id.as_str())
                                });
                            }
                            Some(next)
                        },
                        Some("Remove design decision".to_owned()),
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_remove_rule(move |group, value| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = app_collab_extras::design_memory::change_design_memory(
                        editor,
                        document.graph_mut(),
                        |mem| {
                            let mut next = mem.clone();
                            if let Some(arr) = next
                                .as_object_mut()?
                                .get_mut(group.as_str())
                                .and_then(|o| o.get_mut("values"))
                                .and_then(Value::as_array_mut)
                            {
                                arr.retain(|v| match v {
                                    Value::String(s) => s != value.as_str(),
                                    Value::Number(n) => n.to_string() != value.as_str(),
                                    _ => true,
                                });
                            }
                            Some(next)
                        },
                        Some("Remove design rule".to_owned()),
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_show_example(move |node_id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = show_design_example(
                        editor,
                        document.graph_mut(),
                        &mut s.u4.borrow_mut().dm_state,
                        &node_id,
                    );
                    app.follow_page();
                    app.sync_view();
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_dm_remove_example(move |node_id| {
            with(&|s| {
                if let Some(app_rc) = s.app() {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = toggle_design_examples(
                        editor,
                        document.graph_mut(),
                        &[node_id.to_string()],
                    );
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }

    // Design check (Lint)
    {
        let with = with.clone();
        u4.on_lint_set_scope(move |scope| {
            with(&|s| {
                s.u4.borrow_mut().lint_scope = scope.to_string();
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_toggle_severity(move |sev| {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                match sev.as_str() {
                    "error" => st.lint_show_error = !st.lint_show_error,
                    "warning" => st.lint_show_warning = !st.lint_show_warning,
                    _ => st.lint_show_info = !st.lint_show_info,
                }
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_toggle_group(move |rule_id| {
            with(&|s| {
                let mut st = s.u4.borrow_mut();
                if !st.lint_collapsed_groups.remove(rule_id.as_str()) {
                    st.lint_collapsed_groups.insert(rule_id.to_string());
                }
                drop(st);
                s.refresh_u4();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_open_issue(move |issue_id| {
            with(&|s| {
                let nid =
                    s.u4.borrow()
                        .lint_issues_cache
                        .iter()
                        .find(|i| i.get("id").and_then(Value::as_str) == Some(issue_id.as_str()))
                        .and_then(|i| i.get("nodeId").and_then(Value::as_str).map(str::to_owned));
                if let (Some(nid), Some(app_rc)) = (nid, s.app()) {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = editor.select(document.graph(), &[js_str(&nid)], false);
                    editor.reveal_nodes(document.graph(), &[js_str(&nid)], 48.0);
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_allow_issue(move |issue_id| {
            with(&|s| {
                let allowance =
                    s.u4.borrow()
                        .lint_issues_cache
                        .iter()
                        .find(|i| i.get("id").and_then(Value::as_str) == Some(issue_id.as_str()))
                        .and_then(app_design_extras::design_check::format::issue_allowance);
                if let (Some(a), Some(app_rc)) = (allowance, s.app()) {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    if let Err(err) =
                        allow_design_memory_value(editor, document.graph_mut(), &a.group, &a.value)
                    {
                        drop(app);
                        s.toast(&err, ToastTone::Error);
                        return;
                    }
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_fix_issue(move |issue_id| {
            with(&|s| {
                let msg = DesignCheckMessages::new("en");
                let req_json =
                    s.u4.borrow()
                        .lint_issues_cache
                        .iter()
                        .find(|i| i.get("id").and_then(Value::as_str) == Some(issue_id.as_str()))
                        .and_then(|i| {
                            app_design_extras::design_check::format::issue_action(i, &msg)
                                .ok()
                                .flatten()
                        })
                        .and_then(|a| serde_json::to_value(&a.request).ok());
                if let (Some(req_val), Some(app_rc)) = (req_json, s.app())
                    && let Ok(parsed) = parse_lint_fix_requests(&[req_val])
                {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = apply_lint_fixes(editor, document.graph_mut(), &parsed);
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_fix_all(move |rule_id| {
            with(&|s| {
                let msg = DesignCheckMessages::new("en");
                let req_vals: Vec<Value> = s
                    .u4
                    .borrow()
                    .lint_issues_cache
                    .iter()
                    .filter(|i| i.get("ruleId").and_then(Value::as_str) == Some(rule_id.as_str()))
                    .filter_map(|i| {
                        let a = app_design_extras::design_check::format::issue_action(i, &msg)
                            .ok()
                            .flatten()?;
                        serde_json::to_value(&a.request).ok()
                    })
                    .collect();
                if !req_vals.is_empty()
                    && let Some(app_rc) = s.app()
                    && let Ok(parsed) = parse_lint_fix_requests(&req_vals)
                {
                    let mut app = app_rc.borrow_mut();
                    let App {
                        document, editor, ..
                    } = &mut *app;
                    let _ = apply_lint_fixes(editor, document.graph_mut(), &parsed);
                    app.dirty = true;
                }
                s.after_panel_edit();
            });
        });
    }
    {
        let with = with.clone();
        u4.on_lint_turn_off_rule(move |_rule_id| {
            with(&|s| {
                s.refresh_u4();
            });
        });
    }
    // Prototype preview (`core-prototype::window::PlayWindow`)
    {
        let with = with.clone();
        u4.on_preview_open_requested(move || {
            with(&|s| s.open_prototype_preview());
        });
    }
    {
        let with = with.clone();
        u4.on_preview_close(move || {
            with(&|s| s.close_prototype_preview());
        });
    }
    {
        let with = with.clone();
        u4.on_preview_restart(move || {
            with(&|s| s.preview_send_key(WindowKey::Restart));
        });
    }
    {
        let with = with.clone();
        u4.on_preview_back(move || {
            with(&|s| s.preview_send_key(WindowKey::Back));
        });
    }
    {
        let with = with.clone();
        u4.on_preview_pointer_click(move |nx, ny| {
            with(&|s| s.preview_click(nx, ny));
        });
    }
}
