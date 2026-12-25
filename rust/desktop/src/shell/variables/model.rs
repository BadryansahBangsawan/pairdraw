//! What the dialog shows of the document: the collection, its groups and tokens, and the
//! inspector of what is selected.

use app_design_extras::tokens::conditions::{CONDITION_KINDS, is_automatic_condition};
use app_design_extras::tokens::model::{
    css_reference_candidates, group_tree, in_group, mode_attribute_text,
    mode_condition_placeholder, search_token_ids, token_groups, token_value_text,
};
use app_design_extras::tokens::scopes::scopes_for;
use core_design_tokens_css::names::{explicit_css_name, is_library_collection, variable_unit};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{
    Collection, Mode, VarType, VarValue, Variable, modes_in_listed_order,
};
use scene_graph::types::Color;
use serde_json::Value;
use slint::{ComponentHandle as _, ModelRc, VecModel};

use super::actions::{
    condition_of, css_name_is_valid, is_attribute_name, rest, saved_condition, scopes_of,
    typed_css_name,
};
use super::{Detail, Focus, Shell, ShownRow, js_str, s_of, slint_color, sync, t, t_count, t_with};
use crate::shell::language::{native, tr_count};
use crate::{
    Vars, VarsCell, VarsCollectionRow, VarsGroupRow, VarsModeColumn, VarsModeEdit, VarsPickItem,
    VarsPiece, VarsRow, VarsScope, VarsValue,
};

/// `TOKENS_PANEL_COMPACT_WIDTH`: below it the inspector opens over the list.
const COMPACT_WIDTH: f32 = 640.0;
/// From this width on the collections and groups stand in a sidebar.
const SIDEBAR_WIDTH: f32 = 820.0;
/// The table as drawn, and with the details beside it.
const TABLE_WIDTH: f32 = 872.0;
const DETAILS_WIDTH: f32 = 300.0;
/// A window this wide has the frame's wide edge (`Frame.edge`).
const WIDE_WINDOW: f32 = 1100.0;
/// The list shows CSS names in a column of their own from `42rem`.
const CSS_COLUMN_WIDTH: f32 = 672.0;

/// A group's heading and a row, each with the space around it; the details leave the table less height, so both are
/// closer there.
const HEADING_HEIGHT: f32 = 44.0;
const ROW_HEIGHT: f32 = 48.0;
const CLOSE_HEADING: f32 = 34.0;
const CLOSE_ROW: f32 = 40.0;

/// The panel's layout, from the window's size as `variables.slint` sizes the dialog.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    pub compact: bool,
    css_column: bool,
}

/// The layout in a window `window` wide, as the markup sizes the panel: with `details` the inspector stands
/// beside the table, and the CSS names have a column where there is room for one.
fn layout_in(window: f32, expanded: bool, details: bool) -> Layout {
    let edge = if window < WIDE_WINDOW { 12.0 } else { 16.0 };
    let room = window - 2.0 * edge;
    let wanted = TABLE_WIDTH + if details { DETAILS_WIDTH } else { 0.0 };
    let width = if expanded { room } else { room.min(wanted) };
    let sidebar = if width >= SIDEBAR_WIDTH { 200.0 } else { 0.0 };
    Layout {
        compact: width < COMPACT_WIDTH,
        css_column: details && width - sidebar - DETAILS_WIDTH > CSS_COLUMN_WIDTH,
    }
}

/// The sun or the moon a mode's column shows: by its condition, or by what people call such modes.
fn mode_icon(name: &str, condition: Option<&str>) -> &'static str {
    const DAY: [&str; 6] = ["light", "day", "terang", "siang", "hell", "tag"];
    const NIGHT: [&str; 6] = ["dark", "night", "gelap", "malam", "dunkel", "nacht"];
    let name = name.trim().to_lowercase();
    match condition {
        Some("dark") => "moon",
        Some("light") => "sun",
        _ if NIGHT.contains(&name.as_str()) => "moon",
        _ if DAY.contains(&name.as_str()) => "sun",
        _ => "",
    }
}

/// The type most variables of a collection have; none has more than half in a mix.
fn main_type(types: &[VarType]) -> &'static str {
    [
        (VarType::Color, "COLOR"),
        (VarType::Float, "FLOAT"),
        (VarType::String, "STRING"),
        (VarType::Boolean, "BOOLEAN"),
    ]
    .into_iter()
    .find(|(kind, _)| types.iter().filter(|type_| *type_ == kind).count() * 2 > types.len())
    .map_or("", |(_, name)| name)
}

pub(super) fn color_hex(color: &Color) -> String {
    let byte = |channel: f64| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    let rgb = format!(
        "#{:02X}{:02X}{:02X}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    );
    if color.a < 1.0 {
        format!("{rgb}{:02X}", byte(color.a))
    } else {
        rgb
    }
}

/// A text member the graph keeps on a collection, such as `modeAttribute`.
pub(super) fn collection_text(collection: &Collection, key: &str) -> String {
    collection
        .rest
        .iter()
        .find(|(name, _)| s_of(name) == key)
        .and_then(|(_, value)| match value {
            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        })
        .unwrap_or_default()
}

/// The CSS a mode is written as instead of its value.
pub(super) fn expression_of(variable: &Variable, mode: &str) -> Option<String> {
    let Some(JsValue::Object(expressions)) = rest(variable, "expressions") else {
        return None;
    };
    let JsValue::Object(expression) = expressions.get(mode)? else {
        return None;
    };
    match expression.get("css") {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn json_color(value: &Value) -> Option<Color> {
    let channel = |key: &str| value[key].as_f64();
    Some(Color {
        r: channel("r")?,
        g: channel("g")?,
        b: channel("b")?,
        a: channel("a").unwrap_or(1.0),
    })
}

pub(super) fn condition_label(kind: &str) -> String {
    t(match kind {
        "dark" => "conditionDark",
        "light" => "conditionLight",
        "contrast" => "conditionContrast",
        "reduced-motion" => "conditionReducedMotion",
        "screen-narrower" => "conditionScreenNarrower",
        "screen-wider" => "conditionScreenWider",
        "container-narrower" => "conditionContainerNarrower",
        "container-wider" => "conditionContainerWider",
        "custom" => "conditionCustom",
        _ => "conditionManual",
    })
}

pub(super) fn condition_kinds() -> impl Iterator<Item = &'static str> {
    CONDITION_KINDS.into_iter()
}

fn width_text(width: Option<&Value>) -> String {
    width
        .and_then(Value::as_f64)
        .map_or_else(String::new, |n| n.to_string())
}

/// One line for a column header: the preset in words, or the selector it writes, and whether that
/// is CSS.
fn condition_summary(collection: &Collection, mode: &str) -> (String, bool) {
    if mode == s_of(&collection.default_mode_id) {
        return (String::new(), false);
    }
    let condition = condition_of(collection, mode);
    match condition.kind.as_deref() {
        None | Some("manual") => (
            mode_condition_placeholder(collection, mode).unwrap_or_default(),
            true,
        ),
        Some("custom") => (saved_condition(collection, mode), true),
        Some(kind) => {
            let label = condition_label(kind);
            match &condition.width {
                Some(width) => (format!("{label} {}px", width_text(Some(width))), false),
                None => (label, false),
            }
        }
    }
}

fn scope_label(scope: &str) -> String {
    let key = match scope {
        "ALL_FILLS" => "scopeAllFills",
        "FRAME_FILL" => "scopeFrameFill",
        "SHAPE_FILL" => "scopeShapeFill",
        "TEXT_FILL" => "scopeTextFill",
        "STROKE" => "scopeStroke",
        "EFFECT_COLOR" => "scopeEffectColor",
        "CORNER_RADIUS" => "scopeCornerRadius",
        "WIDTH_HEIGHT" => "scopeWidthHeight",
        "GAP" => "scopeGap",
        "STROKE_FLOAT" => "scopeStrokeFloat",
        "OPACITY" => "scopeOpacity",
        "EFFECT_FLOAT" => "scopeEffectFloat",
        "FONT_STYLE" => "scopeFontStyle",
        "FONT_SIZE" => "scopeFontSize",
        "LINE_HEIGHT" => "scopeLineHeight",
        "LETTER_SPACING" => "scopeLetterSpacing",
        "PARAGRAPH_SPACING" => "scopeParagraphSpacing",
        "PARAGRAPH_INDENT" => "scopeParagraphIndent",
        "TEXT_CONTENT" => "scopeTextContent",
        "FONT_FAMILY" => "scopeFontFamily",
        _ => return scope.to_owned(),
    };
    t(key)
}

/// The live collections in document order.
pub(super) fn live_collections(graph: &Graph) -> Vec<Collection> {
    graph
        .live_collections()
        .iter()
        .filter_map(|id| graph.vars().collections().get(id).cloned())
        .collect()
}

/// What the document gives the panel, read in one go.
struct Snapshot {
    collections: Vec<Collection>,
    collection: Option<Collection>,
    groups: Vec<Value>,
    entries: Vec<Value>,
    stylesheet: String,
}

fn rows_of(group: &Value) -> &[Value] {
    group["rows"].as_array().map_or(&[], Vec::as_slice)
}

fn id_of(row: &Value) -> &str {
    str_of(&row["variable"], "id")
}

impl Shell {
    pub(super) fn variables_layout(&self) -> Layout {
        let window_width = self.window().map_or(1280.0, |window| {
            let window = window.window();
            window.size().to_logical(window.scale_factor()).width
        });
        let st = self.vars.borrow();
        layout_in(window_width, st.expanded, st.details)
    }

    /// Reads the document again and shows it, apart from fields that are being typed in.
    pub(in crate::shell) fn refresh_variables(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        self.refresh_bindings();
        let open = self.vars.borrow().open && self.app().is_some();
        vars.set_expanded(self.vars.borrow().expanded);
        vars.set_details(self.vars.borrow().details);
        if !open {
            vars.set_open(false);
            self.show_variables_menu();
            return;
        }
        let Some(snapshot) = self.variables_snapshot() else {
            return;
        };
        let layout = self.variables_layout();
        self.reconcile_variables(&snapshot, layout);
        self.show_collections(&vars, &snapshot);
        self.show_token_rows(&vars, &snapshot, layout);
        self.show_inspector_kind(&vars, layout);
        if let Some(collection) = &snapshot.collection {
            self.show_collection_inspector(&vars, collection);
        }
        self.refresh_token_inspector();
        self.show_bulk_group();
        self.show_variable_uses(&vars);
        if vars.get_stylesheet() != snapshot.stylesheet.as_str() {
            vars.set_stylesheet(snapshot.stylesheet.as_str().into());
            vars.set_stylesheet_columns(
                snapshot
                    .stylesheet
                    .lines()
                    .map(|line| line.encode_utf16().count())
                    .max()
                    .and_then(|columns| i32::try_from(columns).ok())
                    .unwrap_or_default(),
            );
            self.vars.borrow_mut().stylesheet_closed.clear();
            self.show_stylesheet_lines(&vars);
        }
        self.show_sync_status(&vars);
        self.refresh_import();
        self.refresh_review();
        self.show_variables_menu();
        vars.set_open(true);
        self.move_variables_focus(&vars);
    }

    /// The lines of the stylesheet, without what is folded.
    fn show_stylesheet_lines(&self, vars: &Vars<'_>) {
        let mut st = self.vars.borrow_mut();
        let (lines, places) =
            super::formula::folded_stylesheet(&vars.get_stylesheet(), &st.stylesheet_closed);
        st.stylesheet_places = places;
        vars.set_stylesheet_lines(ModelRc::new(VecModel::from(lines)));
    }

    /// Folds a line of the stylesheet, or opens it.
    pub(super) fn toggle_stylesheet_fold(&self, line: i32) {
        let Some(window) = self.window() else { return };
        {
            let mut st = self.vars.borrow_mut();
            let Some(place) = usize::try_from(line)
                .ok()
                .and_then(|line| st.stylesheet_places.get(line).cloned())
            else {
                return;
            };
            if place.joint.is_some() {
                st.stylesheet_closed.retain(|line| *line != place.line);
            } else {
                st.stylesheet_closed.push(place.line);
            }
        }
        self.show_stylesheet_lines(&window.global::<Vars>());
    }

    fn variables_snapshot(&self) -> Option<Snapshot> {
        let active = self.vars.borrow().collection.clone();
        self.read_variables(|app| {
            let graph = app.document.graph();
            let collections = live_collections(graph);
            let collection = collections
                .iter()
                .find(|collection| s_of(&collection.id) == active)
                .or(collections.first())
                .cloned();
            let mut groups = Vec::new();
            let mut stylesheet = String::new();
            if let Some(collection) = &collection {
                let ids = graph.get_variables_for_collection(&collection.id);
                let variables: Vec<Variable> = ids
                    .iter()
                    .filter_map(|id| graph.vars().variables().get(id).cloned())
                    .collect();
                groups = token_groups(graph, collection, &variables).unwrap_or_default();
                if !ids.is_empty() {
                    stylesheet = core_token_stylesheet::token_stylesheet_for(graph, "css", &ids)
                        .unwrap_or_default();
                }
            }
            Snapshot {
                entries: group_tree(&groups),
                collections,
                collection,
                groups,
                stylesheet,
            }
        })
    }

    /// Undo and other edits change the document under the panel: what no longer exists lets go.
    fn reconcile_variables(&self, snapshot: &Snapshot, layout: Layout) {
        let mut st = self.vars.borrow_mut();
        let active = snapshot
            .collection
            .as_ref()
            .map(|collection| s_of(&collection.id))
            .unwrap_or_default();
        if st.collection != active {
            st.collection = active;
            st.group = None;
            st.anchor = None;
            st.current = None;
            st.close_detail();
        }
        let exists = |id: &String| {
            snapshot
                .groups
                .iter()
                .flat_map(rows_of)
                .any(|row| id_of(row) == id)
        };
        if let Some(ids) = &mut st.grouping {
            ids.retain(exists);
        }
        if let Some(group) = &st.group
            && !snapshot
                .entries
                .iter()
                .any(|entry| str_of(entry, "path") == group)
        {
            st.group = None;
        }
        let modes = snapshot
            .collection
            .as_ref()
            .map_or(&[][..], |collection| &collection.modes);
        if !modes
            .iter()
            .any(|mode| s_of(&mode.mode_id) == st.shown_mode)
        {
            st.shown_mode = snapshot
                .collection
                .as_ref()
                .map(|collection| s_of(&collection.default_mode_id))
                .unwrap_or_default();
        }
        // Only shown tokens stay selected, so a filter never leaves a hidden one to be edited.
        let shown: Vec<String> = shown_groups(&st, snapshot)
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|row| id_of(row).to_owned()))
            .collect();
        let before = st.selected.len();
        st.selected.retain(|id| shown.contains(id));
        if st.selected.len() != before {
            st.grouping = None;
            st.detail = match (st.selected.len(), layout.compact) {
                (0, _) => None,
                (1, _) => Some(Detail::Token),
                _ => Some(Detail::Bulk),
            };
        }
        if st.current.as_ref().is_some_and(|id| !shown.contains(id)) {
            st.current = None;
        }
        if st
            .cell
            .as_ref()
            .is_some_and(|cell| !shown.contains(&cell.id))
        {
            st.cell = None;
        }
        let inspected = st.edited().unwrap_or_default().to_owned();
        if st.inspected != inspected {
            st.inspected = inspected;
            st.writing_formula.clear();
            st.adding_expression = None;
            st.caret = None;
            st.completion = super::complete::Completion::default();
            st.held.clear();
        }
    }

    fn show_collections(&self, vars: &Vars<'_>, snapshot: &Snapshot) {
        let st = self.vars.borrow();
        let types = |collection: &Collection| -> Vec<VarType> {
            self.read_variables(|app| {
                let variables = app.document.graph().vars().variables();
                let of = |id: &scene_graph::types::JsString| {
                    variables
                        .get(id)
                        .map(|variable: &scene_graph::scene::variables::Variable| variable.type_)
                };
                collection.variable_ids.iter().filter_map(of).collect()
            })
            .unwrap_or_default()
        };
        let rows = snapshot
            .collections
            .iter()
            .map(|collection| {
                let id = s_of(&collection.id);
                VarsCollectionRow {
                    active: id == st.collection,
                    id: id.into(),
                    name: s_of(&collection.name).into(),
                    count: collection.variable_ids.len().to_string().into(),
                    library: is_library_collection(collection),
                    kind: main_type(&types(collection)).into(),
                }
            })
            .collect();
        vars.set_collections(super::sync(vars.get_collections(), rows));
        vars.set_has_collection(snapshot.collection.is_some());
        vars.set_collection_id(st.collection.as_str().into());
        let groups = snapshot
            .entries
            .iter()
            .map(|entry| {
                let path = str_of(entry, "path");
                VarsGroupRow {
                    path: path.into(),
                    label: str_of(entry, "label").into(),
                    count: entry["count"].to_string().into(),
                    depth: entry["depth"].as_i64().unwrap_or(0) as i32,
                    active: st.group.as_deref() == Some(path),
                }
            })
            .collect();
        vars.set_groups(super::sync(vars.get_groups(), groups));
        let all: usize = snapshot
            .groups
            .iter()
            .map(|group| rows_of(group).len())
            .sum();
        vars.set_all_count(all.to_string().into());
        vars.set_all_active(st.group.is_none());
        vars.set_search(st.search.as_str().into());
        vars.set_filtering(!st.types.is_empty());
    }

    fn show_token_rows(&self, vars: &Vars<'_>, snapshot: &Snapshot, layout: Layout) {
        let mut st = self.vars.borrow_mut();
        let Some(collection) = &snapshot.collection else {
            st.rows.clear();
            vars.set_rows(ModelRc::new(VecModel::default()));
            return;
        };
        let listed = modes_in_listed_order(&collection.modes);
        vars.set_several_modes(listed.len() > 1);
        vars.set_shown_mode_name(
            listed
                .iter()
                .find(|mode| s_of(&mode.mode_id) == st.shown_mode)
                .map(|mode| s_of(&mode.name))
                .unwrap_or_default()
                .into(),
        );
        let columns: Vec<Mode> = listed
            .into_iter()
            .filter(|mode| !layout.compact || s_of(&mode.mode_id) == st.shown_mode)
            .collect();
        let modes: Vec<_> = columns
            .iter()
            .map(|mode| {
                let id = s_of(&mode.mode_id);
                let (condition, code) = condition_summary(collection, &id);
                VarsModeColumn {
                    id: id.into(),
                    name: s_of(&mode.name).into(),
                    condition: condition.into(),
                    condition_code: code,
                    icon: mode_icon(
                        &s_of(&mode.name),
                        condition_of(collection, &s_of(&mode.mode_id))
                            .kind
                            .as_deref(),
                    )
                    .into(),
                }
            })
            .collect();
        vars.set_modes_described(modes.iter().any(|mode| !mode.condition.is_empty()));
        vars.set_modes(super::sync(vars.get_modes(), modes));
        vars.set_css_column(layout.css_column);

        let library = is_library_collection(collection);
        let drift = sync::drift_by_variable(st.drift.as_deref().unwrap_or_default());
        let shown_before = vars.get_rows();
        let mut rows = Vec::new();
        let mut shown = Vec::new();
        let mut y = 0.0f32;
        let (heading_height, row_height) = if st.details {
            (CLOSE_HEADING, CLOSE_ROW)
        } else {
            (HEADING_HEIGHT, ROW_HEIGHT)
        };
        for (path, tokens) in shown_groups(&st, snapshot) {
            if !path.is_empty() {
                rows.push(VarsRow {
                    heading: true,
                    label: path.into(),
                    y,
                    height: heading_height,
                    ..VarsRow::default()
                });
                y += heading_height;
            }
            for token in tokens {
                let id = id_of(token).to_owned();
                let kind = drift.get(&id).copied().unwrap_or_default();
                let cells: Vec<VarsCell> = columns
                    .iter()
                    .filter_map(|mode| {
                        let mode = s_of(&mode.mode_id);
                        token["values"]
                            .as_array()?
                            .iter()
                            .find(|value| str_of(value, "modeId") == mode)
                            .map(cell_of)
                    })
                    .collect();
                // The cells stay in the model shown, so a cell being edited keeps its field.
                let kept = slint::Model::row_data(&shown_before, rows.len())
                    .filter(|row| row.id == id.as_str())
                    .map_or_else(|| ModelRc::new(VecModel::default()), |row| row.cells);
                let mut description =
                    format!("{} --{}", str_of(token, "label"), str_of(token, "cssName"));
                for cell in &cells {
                    if cell.has_swatch {
                        description.push(' ');
                        description.push_str(native("solidFill"));
                    }
                    for text in [&cell.alias, &cell.text] {
                        if !text.is_empty() {
                            description.push(' ');
                            description.push_str(text);
                        }
                    }
                }
                rows.push(VarsRow {
                    description: description.into(),
                    heading: false,
                    label: str_of(token, "label").into(),
                    css_name: str_of(token, "cssName").into(),
                    kind: str_of(&token["variable"], "type").into(),
                    selected: st.selected.contains(&id),
                    current: st.current.as_ref() == Some(&id),
                    drift: if kind.is_empty() {
                        String::new()
                    } else {
                        sync::drift_label(kind)
                    }
                    .into(),
                    drift_kind: kind.into(),
                    not_in_library: library
                        && token["variable"]["key"].as_str().unwrap_or_default() == "",
                    y,
                    height: row_height,
                    cells: super::sync(kept, cells),
                    id: id.as_str().into(),
                });
                shown.push(ShownRow {
                    id,
                    y,
                    height: row_height,
                });
                y += row_height;
            }
        }
        st.rows = shown;
        vars.set_rows_height(y);
        vars.set_rows(super::sync(shown_before, rows));
        vars.set_selected_id(st.edited().unwrap_or_default().into());
        let cell = st.cell.as_ref();
        vars.set_edit_text(cell.map_or("", |cell| &cell.text).into());
        vars.set_edit_mode(cell.map_or("", |cell| &cell.mode).into());
        vars.set_edit_id(cell.map_or("", |cell| &cell.id).into());
        match st.reveal.take() {
            Some(id) if id.is_empty() => vars.set_scroll_y(0.0),
            Some(id) => {
                if let Some(row) = st.rows.iter().find(|row| row.id == id) {
                    let view = vars.get_list_height();
                    let top = -vars.get_scroll_y();
                    if row.y < top {
                        vars.set_scroll_y(-row.y);
                    } else if view > 0.0 && row.y + row.height > top + view {
                        vars.set_scroll_y(view - row.y - row.height);
                    }
                }
            }
            None => {}
        }
    }

    fn show_inspector_kind(&self, vars: &Vars<'_>, layout: Layout) {
        let st = self.vars.borrow();
        let kind = if layout.compact {
            match st.detail {
                Some(Detail::Token) if st.edited().is_some() => "token",
                Some(Detail::Token) | None => "none",
                Some(Detail::Bulk) => "bulk",
                Some(Detail::Collection) => "collection",
                Some(Detail::Stylesheet) => "stylesheet",
            }
        } else if st.bulk().is_some() {
            "bulk"
        } else if st.edited().is_some() {
            "token"
        } else {
            "collection"
        };
        vars.set_inspector(kind.into());
        vars.set_detail_open(layout.compact && kind != "none");
        vars.set_selected_count(
            t_with(
                "variables",
                "selectedCount",
                &[("count", st.bulk().map_or(0, <[_]>::len).to_string())],
            )
            .into(),
        );
    }

    /// How many layers follow the one selected variable; nothing for none.
    fn show_variable_uses(&self, vars: &Vars<'_>) {
        let edited = self.edited_id();
        let count = if edited.is_empty() {
            0
        } else {
            self.read_variables(|app| {
                super::uses::layers_using(app.document.graph(), &js_str(&edited)).len()
            })
            .unwrap_or(0)
        };
        let text = match count {
            0 => String::new(),
            count => tr_count(
                "native",
                "usedByLayers",
                count,
                "Used by {count} layer",
                "Used by {count} layers",
            ),
        };
        vars.set_used_text(text.into());
        vars.set_used_show(native("showLayers").into());
    }

    pub(super) fn show_bulk_group(&self) {
        if let Some(window) = self.window() {
            window
                .global::<Vars>()
                .set_bulk_group(self.vars.borrow().bulk_group.as_str().into());
        }
    }

    fn show_collection_inspector(&self, vars: &Vars<'_>, collection: &Collection) {
        let saved = |key: &str, value: String| self.draft_text(key).unwrap_or(value);
        vars.set_collection_name(saved("collection-name", s_of(&collection.name)).into());
        vars.set_collection_library(is_library_collection(collection));
        vars.set_attribute(saved("attribute", collection_text(collection, "modeAttribute")).into());
        vars.set_attribute_placeholder(
            core_design_tokens_css::names::default_mode_attribute_name(collection).into(),
        );
        let default_id = s_of(&collection.default_mode_id);
        let example = collection
            .modes
            .iter()
            .map(|mode| s_of(&mode.mode_id))
            .find(|mode| *mode != default_id && saved_condition(collection, mode).is_empty())
            .and_then(|mode| mode_condition_placeholder(collection, &mode))
            .unwrap_or_default();
        vars.set_attribute_hint(
            if example.is_empty() {
                String::new()
            } else {
                t_with("variables", "modeAttributeHint", &[("example", example)])
            }
            .into(),
        );
        let edits = modes_in_listed_order(&collection.modes)
            .iter()
            .map(|mode| {
                let id = s_of(&mode.mode_id);
                let name = s_of(&mode.name);
                let condition = condition_of(collection, &id);
                let kind = condition
                    .kind
                    .clone()
                    .unwrap_or_else(|| "manual".to_owned());
                let placeholder = mode_condition_placeholder(collection, &id).unwrap_or_default();
                let hint = if kind == "manual" {
                    t_with(
                        "variables",
                        "conditionManualHint",
                        &[("attribute", mode_attribute_text(collection, &id))],
                    )
                } else if is_automatic_condition(&condition).unwrap_or(false) {
                    t("conditionAutomaticHint")
                } else {
                    t("conditionHint")
                };
                let written = app_design_extras::tokens::conditions::mode_condition_css(&condition)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| placeholder.clone());
                VarsModeEdit {
                    actions_label: t_with("variables", "modeActions", &[("mode", name.clone())])
                        .into(),
                    name: saved(&format!("mode-name:{id}"), name).into(),
                    is_default: id == default_id,
                    kind_label: condition_label(&kind).into(),
                    has_width: condition.width.is_some(),
                    width: saved(
                        &format!("mode-width:{id}"),
                        width_text(condition.width.as_ref()),
                    )
                    .into(),
                    custom: saved(&format!("mode-css:{id}"), saved_condition(collection, &id))
                        .into(),
                    custom_placeholder: placeholder.into(),
                    written_as: written.into(),
                    hint: hint.into(),
                    kind: kind.into(),
                    id: id.into(),
                }
            })
            .collect();
        vars.set_mode_edits(super::sync(vars.get_mode_edits(), edits));
        self.show_name_problems();
    }

    /// A CSS name or an attribute that cannot be written says so while it is typed.
    pub(super) fn show_name_problems(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        vars.set_token_css_invalid(
            self.draft_text("css-name")
                .is_some_and(|text| !css_name_is_valid(&typed_css_name(&text))),
        );
        vars.set_attribute_invalid(self.draft_text("attribute").is_some_and(|text| {
            let text = text.trim();
            !text.is_empty() && !is_attribute_name(text)
        }));
    }

    /// The one selected token's fields.
    pub(super) fn refresh_token_inspector(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let id = self.edited_id();
        let Some(variable) = self.variable(&id) else {
            return;
        };
        let Some((collection, css_name, candidates)) = self
            .read_variables(|app| {
                let graph = app.document.graph();
                let collection = graph
                    .vars()
                    .collections()
                    .get(&variable.collection_id)?
                    .clone();
                let names = core_design_tokens_css::variable_css_names(
                    &core_design_tokens_css::names::collection_variables(graph),
                );
                let css_name = names.get(&id).cloned().unwrap_or_else(|| id.clone());
                let candidates = if variable.type_ == VarType::Float {
                    css_reference_candidates(graph, &variable)
                } else {
                    Vec::new()
                };
                Some((collection, css_name, candidates))
            })
            .flatten()
        else {
            return;
        };
        let saved = |key: &str, value: String| self.draft_text(key).unwrap_or(value);
        vars.set_token_name(saved("token-name", s_of(&variable.name)).into());
        vars.set_token_type(variable.type_.as_str().into());
        vars.set_token_css_name(
            saved("css-name", explicit_css_name(&variable).unwrap_or_default()).into(),
        );
        vars.set_token_css_placeholder(css_name.as_str().into());
        vars.set_token_description(saved("description", s_of(&variable.description)).into());
        vars.set_token_hidden(variable.hidden_from_publishing);
        vars.set_token_unit(
            match rest(&variable, "unit") {
                Some(JsValue::String(units)) => String::from_utf16_lossy(units),
                _ => t("unitAuto"),
            }
            .into(),
        );
        let single = collection.modes.len() == 1;
        let headed =
            single && self.uses_value_editor(&variable, &s_of(&collection.default_mode_id));
        vars.set_values_title(
            match (single, headed) {
                (true, true) => String::new(),
                (true, false) => t("value"),
                _ => t("values"),
            }
            .into(),
        );
        let values: Vec<VarsValue> = modes_in_listed_order(&collection.modes)
            .iter()
            .map(|mode| self.value_edit(&variable, mode, single, &candidates))
            .collect();
        vars.set_values(sync_values(vars.get_values(), values));
        let on = scopes_of(&variable);
        let scopes = scopes_for(variable.type_)
            .iter()
            .map(|scope| VarsScope {
                id: (*scope).into(),
                label: scope_label(scope).into(),
                checked: on.iter().any(|current| current == scope),
            })
            .collect();
        vars.set_scopes(super::sync(vars.get_scopes(), scopes));
        self.show_name_problems();
        self.show_completions();
    }

    fn value_edit(
        &self,
        variable: &Variable,
        mode: &Mode,
        single: bool,
        candidates: &[Value],
    ) -> VarsValue {
        let id = s_of(&mode.mode_id);
        let value = variable.values_by_mode.get(&id);
        let uses_editor = self.uses_value_editor(variable, &id);
        let mut out = VarsValue {
            mode_id: id.as_str().into(),
            label: if single { t("value") } else { s_of(&mode.name) }.into(),
            headed: uses_editor || !single,
            ..VarsValue::default()
        };
        if let Some(VarValue::Unsupported { function, .. }) = value {
            out.kind = "unsupported".into();
            out.headed = !single;
            out.text = format!("{}(…)", s_of(function)).into();
            out.unsupported = unsupported_text(&s_of(function)).into();
            return out;
        }
        if let Some(VarValue::Alias(target)) = value {
            out.checked = true;
            out.alias = self
                .read_variables(|app| {
                    let vars = app.document.graph().vars();
                    vars.variables().get(target).map(|held| s_of(&held.name))
                })
                .flatten()
                .unwrap_or_default()
                .into();
        }
        if self.shows_control(variable, &id) {
            out.can_formula = true;
            match value {
                Some(VarValue::Color(color)) => {
                    out.kind = "color".into();
                    out.text = self
                        .draft_text(&format!("value:{id}"))
                        .unwrap_or_else(|| color_hex(color).trim_start_matches('#').to_owned())
                        .into();
                    out.has_swatch = true;
                    out.swatch = slint_color(color);
                }
                Some(VarValue::Bool(on)) => {
                    out.kind = "bool".into();
                    out.checked = *on;
                }
                _ => {
                    out.kind = "text".into();
                    out.text = self
                        .draft_text(&format!("value:{id}"))
                        .unwrap_or_else(|| token_value_text(variable, value))
                        .into();
                }
            }
            return out;
        }
        if !uses_editor {
            let resolved = self
                .read_variables(|app| {
                    let graph = app.document.graph();
                    let color = match graph.resolve_variable(&variable.id, Some(&js_str(&id)), None)
                    {
                        Some(VarValue::Color(color)) => Some(color),
                        _ => None,
                    };
                    let name = match value {
                        Some(VarValue::Alias(target)) => graph
                            .vars()
                            .variables()
                            .get(target)
                            .map(|target| s_of(&target.name)),
                        _ => None,
                    };
                    (color, name)
                })
                .unwrap_or_default();
            match resolved {
                (color, Some(name)) => {
                    out.kind = "alias".into();
                    out.text = name.into();
                    if let Some(color) = color {
                        out.has_swatch = true;
                        out.swatch = slint_color(&color);
                    }
                }
                _ => out.kind = "text".into(),
            }
            return out;
        }

        let key = format!("formula:{id}");
        let draft = self.field_draft(&key);
        out.kind = "formula".into();
        let shown = self.read_variables(|app| {
            let graph = app.document.graph();
            let text = draft.as_ref().map_or_else(
                || super::formula::editor_text(graph, variable, &id),
                |d| d.text.clone(),
            );
            let edit = super::formula::parse(graph, variable, &id, &text).ok();
            let pieces = super::formula::formula_pieces(graph, variable, &id, &text);
            (text, edit, pieces)
        });
        if let Some((text, edit, pieces)) = shown {
            let unit = variable_unit(variable);
            out.suffix = match &edit {
                Some(edit) if !edit.is_literal() => {
                    format!(
                        "= {}",
                        super::formula::result_text(variable, Some(&edit.resolved))
                    )
                }
                _ if variable.type_ == VarType::Float
                    && unit != "none"
                    && (text.trim().is_empty() || edit.is_some()) =>
                {
                    unit
                }
                _ => String::new(),
            }
            .into();
            out.text = text.into();
            out.pieces = ModelRc::new(VecModel::from(pieces));
        }
        out.error = draft
            .and_then(|draft| draft.error)
            .unwrap_or_default()
            .into();
        if variable.type_ == VarType::Float {
            let key = format!("expression:{id}");
            let draft = self.field_draft(&key);
            let saved = expression_of(variable, &id);
            out.can_expression = true;
            out.shows_expression = saved.is_some()
                || self.vars.borrow().adding_expression.as_deref() == Some(id.as_str());
            let error = draft
                .as_ref()
                .and_then(|draft| draft.error.clone())
                .unwrap_or_default();
            let text = draft.map(|draft| draft.text).or(saved).unwrap_or_default();
            if error.is_empty() {
                out.expression_preview =
                    self.expression_preview(variable, candidates, &text).into();
            }
            out.expression_pieces = ModelRc::new(VecModel::from(super::formula::css_pieces(
                candidates, &text,
            )));
            out.expression = text.into();
            out.expression_error = error.into();
        }
        out
    }

    pub(super) fn show_completions(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let st = self.vars.borrow();
        let list = &st.completion;
        let mut section = "";
        let drawn = list.drawn();
        let current = list.current.saturating_sub(drawn.start);
        let mut headings = 0;
        let rows = list.options[drawn.clone()]
            .iter()
            .enumerate()
            .map(|(at, option)| {
                let starts = option.section != section;
                section = &option.section;
                headings += i32::from(starts && at <= current);
                VarsPickItem {
                    name: option.label.as_str().into(),
                    label: option.label.as_str().into(),
                    section: if starts { option.section.as_str() } else { "" }.into(),
                    text: option.detail.as_str().into(),
                    runs: label_runs(&option.label, &option.matched),
                    ..VarsPickItem::default()
                }
            })
            .collect();
        vars.set_complete_first(i32::try_from(drawn.start).unwrap_or(0));
        vars.set_complete_headings(headings);
        vars.set_completions(super::sync(vars.get_completions(), rows));
        vars.set_complete_current(i32::try_from(current).unwrap_or(0));
        vars.set_complete_key(
            if list.options.is_empty() {
                ""
            } else {
                &list.key
            }
            .into(),
        );
    }

    /// Every field shows its saved value again.
    pub(super) fn reset_variable_fields(&self) {
        if let Some(window) = self.window() {
            let vars = window.global::<Vars>();
            vars.set_fields_seq(vars.get_fields_seq() + 1);
        }
    }

    fn show_sync_status(&self, vars: &Vars<'_>) {
        let link = self
            .read_variables(|app| {
                app.token_css
                    .state
                    .link
                    .as_ref()
                    .map(|link| link.name.clone())
            })
            .flatten();
        let st = self.vars.borrow();
        let count = st.drift.as_ref().map(Vec::len);
        vars.set_sync_linked(link.is_some() && count.is_some());
        vars.set_sync_file(link.unwrap_or_default().into());
        let count = count.unwrap_or(0);
        vars.set_sync_count(i32::try_from(count).unwrap_or(i32::MAX));
        vars.set_sync_text(
            if count > 0 {
                t_with("variables", "syncToReview", &[("count", count.to_string())])
            } else {
                t("syncInSync")
            }
            .into(),
        );
    }

    /// The dialog takes the keyboard back when a menu, picker or dialog over it closes, so the
    /// next shortcut reaches it.
    pub(super) fn focus_dialog_again(&self, vars: &Vars<'_>) {
        let was = self.vars.borrow().covered;
        let covered = self.note_cover();
        let st = self.vars.borrow();
        if was && !covered && st.cell.is_none() && st.draft.is_none() {
            vars.set_keys_seq(vars.get_keys_seq() + 1);
        }
    }

    /// Remembers whether something lies over the dialog, and says so.
    fn note_cover(&self) -> bool {
        let picking = self
            .window()
            .is_some_and(|w| w.global::<crate::Panels>().get_picker_open());
        let mut st = self.vars.borrow_mut();
        st.covered = picking
            || !st.menu.is_empty()
            || st.picker.as_ref().is_some_and(|picker| picker.in_dialog)
            || st.import.is_some()
            || st.review.is_some();
        st.covered
    }

    fn move_variables_focus(&self, vars: &Vars<'_>) {
        let focus = self.vars.borrow_mut().focus.take();
        if focus.is_some() {
            self.note_cover();
        }
        match focus {
            Some(Focus::Field(key)) => {
                vars.set_focus_key(key.into());
                vars.set_focus_seq(vars.get_focus_seq() + 1);
            }
            Some(Focus::List) => vars.set_list_seq(vars.get_list_seq() + 1),
            None => self.focus_dialog_again(vars),
        }
    }
}

/// Values shown again, keeping the pill models that did not change so no field is rebuilt.
fn sync_values(shown: ModelRc<VarsValue>, values: Vec<VarsValue>) -> ModelRc<VarsValue> {
    use slint::Model as _;
    let same = |a: &ModelRc<crate::VarsLine>, b: &ModelRc<crate::VarsLine>| {
        a.row_count() == b.row_count()
            && a.iter()
                .zip(b.iter())
                .all(|(a, b)| a.pieces.iter().eq(b.pieces.iter()))
    };
    let values = values
        .into_iter()
        .enumerate()
        .map(|(index, mut value)| {
            if let Some(before) = shown.row_data(index) {
                if same(&before.pieces, &value.pieces) {
                    value.pieces = before.pieces;
                }
                if same(&before.expression_pieces, &value.expression_pieces) {
                    value.expression_pieces = before.expression_pieces;
                }
            }
            value
        })
        .collect();
    super::sync(shown, values)
}

/// The search, then the sidebar's group and the type filter, in list order.
fn shown_groups<'a>(
    st: &super::VarsState,
    snapshot: &'a Snapshot,
) -> Vec<(&'a str, Vec<&'a Value>)> {
    let all: Vec<Value> = if st.search.trim().is_empty() {
        Vec::new()
    } else {
        snapshot.groups.iter().flat_map(rows_of).cloned().collect()
    };
    let matches = search_token_ids(&all, &st.search);
    snapshot
        .groups
        .iter()
        .filter_map(|group| {
            let path = str_of(group, "path");
            if st
                .group
                .as_ref()
                .is_some_and(|wanted| !in_group(path, wanted))
            {
                return None;
            }
            let rows: Vec<&Value> = rows_of(group)
                .iter()
                .filter(|row| {
                    matches
                        .as_ref()
                        .is_none_or(|ids| ids.iter().any(|id| id == id_of(row)))
                        && (st.types.is_empty()
                            || st.types.contains(&str_of(&row["variable"], "type")))
                })
                .collect();
            (!rows.is_empty()).then_some((path, rows))
        })
        .collect()
}

fn unsupported_text(name: &str) -> String {
    t_with(
        "variables",
        "unsupportedExpression",
        &[("name", name.to_owned())],
    )
}

fn cell_of(value: &Value) -> VarsCell {
    let color = json_color(&value["color"]);
    let (alias, formula, unsupported) = (
        str_of(value, "alias"),
        str_of(value, "formula"),
        str_of(value, "unsupported"),
    );
    let css = str_of(value, "css");
    let text = if !formula.is_empty() {
        if css.is_empty() { "—" } else { css }.to_owned()
    } else if !unsupported.is_empty() {
        format!("{unsupported}(…)")
    } else if !alias.is_empty() {
        str_of(value, "result").to_owned()
    } else {
        css.to_owned()
    };
    VarsCell {
        mode_id: str_of(value, "modeId").into(),
        text: text.into(),
        has_swatch: color.is_some(),
        swatch: color.as_ref().map(slint_color).unwrap_or_default(),
        formula: formula.into(),
        unsupported: if unsupported.is_empty() {
            String::new()
        } else {
            unsupported_text(unsupported)
        }
        .into(),
        alias: if formula.is_empty() { alias } else { "" }.into(),
        expression: str_of(value, "expression").into(),
    }
}

/// A row's name cut where the typed text matched it. `matched` counts UTF-16 units.
fn label_runs(label: &str, matched: &[(usize, usize)]) -> ModelRc<VarsPiece> {
    let units: Vec<u16> = label.encode_utf16().collect();
    let mut runs = Vec::new();
    let mut run = |from: usize, to: usize, tone: &str| {
        if from < to {
            runs.push(VarsPiece {
                text: String::from_utf16_lossy(&units[from..to]).into(),
                tone: tone.into(),
                ..VarsPiece::default()
            });
        }
    };
    let mut at = 0;
    for &(from, to) in matched {
        run(at, from, "");
        run(from, to, "matched");
        at = to;
    }
    run(at, units.len(), "");
    ModelRc::new(VecModel::from(runs))
}

/// A count in the reader's language.
pub(super) fn imported_message(count: usize) -> String {
    t_count("notifications", "designTokensImported", count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_as_wide_as_drawn_and_its_details_make_room() {
        let drawn = layout_in(1440.0, false, false);
        assert!(!drawn.compact && !drawn.css_column);
        assert!(
            !layout_in(1440.0, false, true).css_column,
            "the names stand under each other"
        );
        assert!(layout_in(1440.0, true, true).css_column);
        assert!(
            !layout_in(1440.0, true, false).css_column,
            "CSS names are a detail"
        );
        assert!(layout_in(640.0, false, false).compact);
        assert!(!layout_in(900.0, false, false).compact);
    }

    #[test]
    fn modes_of_day_and_night_have_their_icon() {
        assert_eq!(mode_icon("Siang", None), "sun");
        assert_eq!(mode_icon("Mode 2", Some("dark")), "moon");
        assert_eq!(mode_icon("Night", Some("manual")), "moon");
        assert_eq!(mode_icon("Mobile", None), "");
    }

    #[test]
    fn a_collection_shows_the_type_most_of_it_has() {
        use VarType::{Color, Float};
        assert_eq!(main_type(&[Color, Color, Float]), "COLOR");
        assert_eq!(main_type(&[Color, Float]), "");
        assert_eq!(main_type(&[]), "");
    }
}
