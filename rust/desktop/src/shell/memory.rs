//! The design memory dialog (`components/design-memory`, `scene-graph/src/design-memory/model.ts`,
//! `core/src/design-memory/distil.ts`): the values agents may use, the decisions they follow, the
//! pinned examples, and the values a selection uses to learn from. Every change is one undo step.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use app_collab_extras::design_memory::{
    allow_design_memory_value, change_design_memory, show_design_example,
};
use app_collab_extras::{from_js, to_js};
use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::scene::extra::{add_design_decision, normalize_design_value, pin_design_example};
use scene_graph::types::{Color, Effect, Field, Fill, JsString, SceneNode};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::boards::FieldMenu;
use super::panels::{hex, kind, number_text, slint_color, sync_rows};
use super::u4::parse_hex_color;
use super::{Shell, ToastTone, text_or};
use crate::{
    App, MainWindow, Memory, MemoryDecisionData, MemoryExampleData, MemoryGroupData, MemoryLabels,
    MemoryLearnData, MemoryValueData,
};

/// `DESIGN_MEMORY_GROUPS`, each with its message and how many values it keeps.
const GROUPS: [(&str, &str, usize); 5] = [
    ("colors", "Colors", 128),
    ("fonts", "Fonts", 16),
    ("fontSizes", "Font sizes", 32),
    ("spacing", "Spacing", 32),
    ("radius", "Corner radius", 32),
];
const ENFORCEMENTS: [(&str, &str); 3] = [
    ("refuse", "Undo the edit"),
    ("warn", "Warn"),
    ("off", "Off"),
];
/// `SHOWN_SYSTEM_VALUES`: how many derived values each group shows before it counts the rest.
const SHOWN_SYSTEM_VALUES: usize = 24;
/// `DESIGN_MEMORY_LIMITS.decisionLength`.
const DECISION_LENGTH: usize = 400;
/// `MAX_LAYERS`: how many layers one distil reads.
const MAX_LAYERS: usize = 20_000;
/// The colour picker's target while it picks a value of the memory.
pub(super) const PICKER_TARGET: &str = "memory";

/// What Learn found when it opened, which later edits do not change.
#[derive(Default)]
pub struct MemoryUiState {
    /// The layers learned from; the values are theirs.
    from: Option<Vec<String>>,
    learned: Vec<Vec<(Value, usize)>>,
    /// `group:value` of the checked ones.
    checked: HashSet<String>,
}

fn message(key: &str, fallback: &str) -> String {
    text_or("designMemory", key, fallback)
}

fn counted(key: &str, count: usize) -> String {
    app_design_extras::text::ui_count("designMemory", key, &super::locale(), count as f64)
        .unwrap_or_else(|| count.to_string())
}

/// A count of the summary in the Design panel.
pub(super) fn summary(key: &str, count: usize) -> SharedString {
    counted(key, count).into()
}

/// A value as JavaScript writes it.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number
            .as_f64()
            .map_or_else(|| number.to_string(), number_text),
        other => other.to_string(),
    }
}

/// `createDesignMemory()`.
fn new_memory() -> Value {
    let group = |enforce: &str| json!({ "fromSystem": true, "values": [], "enforce": enforce });
    json!({
        "version": 1,
        "colors": group("refuse"),
        "fonts": group("refuse"),
        "fontSizes": group("warn"),
        "spacing": group("warn"),
        "radius": group("warn"),
        "decisions": [],
        "examples": [],
    })
}

/// `allowDesignValue(memory, group, value)`: a value the group cannot read, one it has, or one
/// past its limit leaves the memory as it was.
fn allow(memory: &mut Value, group: &str, value: &Value) {
    let limit = GROUPS
        .iter()
        .find(|(id, _, _)| *id == group)
        .map_or(0, |(_, _, limit)| *limit);
    let normal = normalize_design_value(group, &to_js(value), |input| {
        let color = sg_color::try_parse_color(input.to_owned(), None).ok()??;
        sg_color::color_to_hex(color).ok()
    });
    let Some(values) = memory
        .get_mut(group)
        .and_then(|group| group.get_mut("values"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    if let Some(normal) = normal.map(|value| from_js(&value))
        && values.len() < limit
        && !values.iter().any(|kept| shown(kept) == shown(&normal))
    {
        values.push(normal);
    }
}

/// `designValues(node)` as learning reads it: the group of each value and the value. The engine
/// keeps its own copy private, with the paths learning has no use for.
fn design_values(node: &SceneNode) -> Vec<(usize, Value)> {
    let mut values = Vec::new();
    if node.shared_style_type.value().is_some_and(Option::is_some) {
        return values;
    }
    let color = |color: &Color| Value::String(format!("#{}", hex(color)));
    let solid = |fills: &Field<Vec<Fill>>| -> Vec<(usize, Value)> {
        fills
            .value()
            .into_iter()
            .flatten()
            .filter(|fill| fill.visible && fill.type_.as_str() == "SOLID")
            .map(|fill| (0, color(&fill.color)))
            .collect()
    };
    for fill in node.fills.value().into_iter().flatten() {
        if !fill.visible {
            continue;
        }
        if fill.type_.as_str() == "SOLID" {
            values.push((0, color(&fill.color)));
        } else {
            for stop in fill.gradient_stops.value().into_iter().flatten() {
                values.push((0, color(&stop.color)));
            }
        }
    }
    for stroke in node.strokes.value().into_iter().flatten() {
        if !stroke.visible {
            continue;
        }
        if stroke.type_.as_str() == "SOLID" {
            values.push((0, color(&stroke.color)));
        } else {
            for stop in stroke.gradient_stops.value().into_iter().flatten() {
                values.push((0, color(&stop.color)));
            }
        }
    }
    for effect in node.effects.value().into_iter().flatten() {
        if let Effect::ShadowEffect(shadow) = effect
            && shadow.visible
            && matches!(shadow.type_.as_str(), "DROP_SHADOW" | "INNER_SHADOW")
        {
            values.push((0, color(&shadow.color)));
        }
    }
    if kind(node) == "TEXT" {
        let family = node.font_family.value().map(JsString::spelled);
        values.push((1, Value::String(family.unwrap_or_default())));
        values.push((2, json!(node.font_size.value().copied().unwrap_or(0.0))));
        for run in node.style_runs.value().into_iter().flatten() {
            if let Some(family) = run.style.font_family.value() {
                values.push((1, Value::String(family.spelled())));
            }
            if let Some(size) = run.style.font_size.value() {
                values.push((2, json!(size)));
            }
            values.extend(solid(&run.style.fills));
        }
    }
    let mode = node.layout_mode.value().map_or("", |mode| mode.as_str());
    if mode != "NONE" {
        let grid = mode == "GRID";
        let wraps = node.layout_wrap.value().map(|wrap| wrap.as_str()) == Some("WRAP");
        for (kept, field) in [
            (!grid, &node.item_spacing),
            (wraps, &node.counter_axis_spacing),
            (true, &node.padding_top),
            (true, &node.padding_right),
            (true, &node.padding_bottom),
            (true, &node.padding_left),
            (grid, &node.grid_column_gap),
            (grid, &node.grid_row_gap),
        ] {
            if let Some(value) = field.value().copied().filter(|value| kept && *value != 0.0) {
                values.push((3, json!(value)));
            }
        }
    }
    let size = |field: &Field<f64>| field.value().copied().unwrap_or(0.0);
    let pill = size(&node.width).min(size(&node.height)) / 2.0;
    let corners: &[&Field<f64>] = if node.independent_corners.value() == Some(&true) {
        &[
            &node.top_left_radius,
            &node.top_right_radius,
            &node.bottom_right_radius,
            &node.bottom_left_radius,
        ]
    } else {
        &[&node.corner_radius]
    };
    for corner in corners {
        let radius = size(corner);
        if radius > 0.0 && !(pill > 0.0 && radius >= pill) {
            values.push((4, json!(radius)));
        }
    }
    values
}

/// `distilDesignValues(graph, rootIds)`: the values the layers use by group, most used first.
fn distil(graph: &Graph, roots: &[String]) -> Vec<Vec<(Value, usize)>> {
    let mut groups: Vec<Vec<(Value, usize)>> = vec![Vec::new(); GROUPS.len()];
    let mut places = std::collections::HashMap::new();
    let mut pending: Vec<JsString> = roots.iter().map(|id| JsString::from(id.as_str())).collect();
    let mut visited = 0;
    while visited < MAX_LAYERS
        && let Some(id) = pending.pop()
    {
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if node.visible.value() == Some(&false) {
            continue;
        }
        visited += 1;
        for (group, value) in design_values(node) {
            let place = *places
                .entry((group, shown(&value).to_lowercase()))
                .or_insert_with(|| {
                    groups[group].push((value, 0));
                    groups[group].len() - 1
                });
            groups[group][place].1 += 1;
        }
        if kind(node) != "INSTANCE" {
            pending.extend(node.child_ids.value().into_iter().flatten().cloned());
        }
    }
    for group in &mut groups {
        group.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    }
    groups
}

/// The values the memory allows, by group in lower case: `currentDesignRules`.
fn allowed_values(graph: &Graph) -> Vec<HashSet<String>> {
    let report = core_editor::e7::describe_design_memory(graph, usize::MAX)
        .map(|report| from_js(&report))
        .unwrap_or_default();
    GROUPS
        .iter()
        .map(|(group, _, _)| {
            report["groups"][group]["allowed"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|entry| shown(&entry["value"]).to_lowercase())
                .collect()
        })
        .collect()
}

/// What the proposals are held against: the document's memory, or the new one it would get. The
/// engine reads rules of a stored memory only, so a new one is stored while they are read.
fn allowed_now(app: &mut App) -> Vec<HashSet<String>> {
    let graph = app.document.graph_mut();
    if Editor::design_memory(graph).is_some() {
        return allowed_values(graph);
    }
    let Ok(mut editor) = Editor::new(graph) else {
        return vec![HashSet::new(); GROUPS.len()];
    };
    let stored = editor.set_design_memory(graph, Some(to_js(&new_memory())), None);
    let allowed = allowed_values(graph);
    if stored.is_ok() {
        // The document goes back to having none.
        let _ = editor.set_design_memory(graph, None, None);
    }
    allowed
}

fn value_row(group: &str, value: &Value, note: String, checked: bool) -> MemoryValueData {
    let text = shown(value);
    let swatch = (group == "colors")
        .then(|| parse_hex_color(&text))
        .flatten()
        .map(|color| slint_color(&color, 1.0));
    MemoryValueData {
        value: text.into(),
        note: note.into(),
        has_swatch: swatch.is_some(),
        swatch: swatch.unwrap_or_default(),
        checked,
    }
}

fn rows<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn group_row(memory: &Value, report: &Value, group: &str, fallback: &str) -> MemoryGroupData {
    let own = &memory[group];
    let resolved = &report["groups"][group];
    let system: Vec<&Value> = resolved["allowed"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| !entry["name"].is_null())
        .map(|entry| &entry["value"])
        .collect();
    let unlisted = resolved["more"].as_f64().unwrap_or(0.0) as usize;
    let more = system.len().saturating_sub(SHOWN_SYSTEM_VALUES) + unlisted;
    let from_system = own["fromSystem"].as_bool().unwrap_or(false);
    let enforce = own["enforce"].as_str().unwrap_or("off");
    let remove = message("removeValue", "Remove {value}");
    MemoryGroupData {
        id: group.into(),
        title: message(group, fallback).into(),
        enforcement: ENFORCEMENTS
            .iter()
            .find(|(id, _)| *id == enforce)
            .map(|(id, fallback)| message(id, fallback))
            .unwrap_or_default()
            .into(),
        from_system,
        system_count: counted("fromSystemCount", system.len() + unlisted).into(),
        system: rows(if from_system {
            system
                .iter()
                .take(SHOWN_SYSTEM_VALUES)
                .map(|value| value_row(group, value, String::new(), false))
                .collect()
        } else {
            Vec::new()
        }),
        more: if from_system && more > 0 {
            message("moreValues", "+{count} more").replace("{count}", &more.to_string())
        } else {
            String::new()
        }
        .into(),
        values: rows(
            own["values"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|value| {
                    value_row(
                        group,
                        value,
                        remove.replace("{value}", &shown(value)),
                        false,
                    )
                })
                .collect(),
        ),
        unchecked: enforce != "off" && resolved["enforce"].as_str() == Some("off"),
    }
}

impl Shell {
    /// Shows the memory while its dialog is open.
    pub(super) fn refresh_memory(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Memory>();
        let (open, learn_from) = {
            let state = self.u4.borrow();
            (state.dm_state.open, state.dm_state.learn_from.clone())
        };
        let Some(app_rc) = self.app() else {
            ui.set_open(false);
            return;
        };
        if self.memory.borrow().from != learn_from {
            let Ok(app) = app_rc.try_borrow() else { return };
            let learned = learn_from
                .as_deref()
                .map(|roots| distil(app.document.graph(), roots))
                .unwrap_or_default();
            let checked = learned
                .iter()
                .zip(GROUPS)
                .flat_map(|(values, (group, _, _))| {
                    values
                        .iter()
                        .filter(|(_, count)| *count > 1)
                        .map(move |(value, _)| format!("{group}:{}", shown(value)))
                })
                .collect();
            *self.memory.borrow_mut() = MemoryUiState {
                from: learn_from.clone(),
                learned,
                checked,
            };
        }
        let stored = {
            let Ok(app) = app_rc.try_borrow() else { return };
            Editor::design_memory(app.document.graph()).map(|memory| from_js(&memory))
        };
        let shows = open && (stored.is_some() || learn_from.is_some());
        ui.set_learning(learn_from.is_some());
        if shows && !ui.get_open() {
            ui.set_tab("rules".into());
            ui.set_editing(SharedString::new());
        }
        if shows && learn_from.is_some() {
            let Ok(mut app) = app_rc.try_borrow_mut() else {
                return;
            };
            self.show_learned(&ui, &mut app);
        } else if shows && let Some(memory) = &stored {
            let Ok(app) = app_rc.try_borrow() else { return };
            let report = core_editor::e7::describe_design_memory(app.document.graph(), 64)
                .map(|report| from_js(&report))
                .unwrap_or_default();
            show_stored(&ui, memory, &report);
        }
        ui.set_open(shows);
    }

    fn show_learned(&self, ui: &Memory<'_>, app: &mut App) {
        let allowed = allowed_now(app);
        let state = self.memory.borrow();
        let learned = GROUPS
            .iter()
            .enumerate()
            .filter_map(|(index, (group, fallback, _))| {
                let values: Vec<MemoryValueData> = state
                    .learned
                    .get(index)?
                    .iter()
                    .filter(|(value, _)| !allowed[index].contains(&shown(value).to_lowercase()))
                    .map(|(value, count)| {
                        let checked = state.checked.contains(&format!("{group}:{}", shown(value)));
                        value_row(group, value, counted("uses", *count), checked)
                    })
                    .collect();
                (!values.is_empty()).then(|| MemoryLearnData {
                    id: (*group).into(),
                    title: message(group, fallback).into(),
                    values: rows(values),
                })
            })
            .collect();
        sync_rows(ui.get_learned(), learned, |rows| ui.set_learned(rows));
    }

    /// `change(edit)`: the memory replaced by what `edit` makes of it, as one undo step; nothing
    /// when it stays the same.
    fn change_memory(&mut self, edit: impl FnOnce(&mut Value)) {
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            change_design_memory(
                editor,
                document.graph_mut(),
                |memory| {
                    let mut next = memory.clone();
                    edit(&mut next);
                    (next != *memory).then_some(next)
                },
                None,
            )
        });
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn change_decisions(&mut self, edit: impl FnOnce(&mut Vec<Value>)) {
        self.change_memory(|memory| {
            if let Some(decisions) = memory["decisions"].as_array_mut() {
                edit(decisions);
            }
        });
    }

    /// Adds what a group's field says; a colour the group cannot read is left out, as on the web.
    fn add_memory_value(&mut self, group: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let value = if matches!(group, "colors" | "fonts") {
            json!(text)
        } else {
            match text.parse::<f64>() {
                Ok(number) if number.is_finite() => json!(number),
                _ => return,
            }
        };
        self.change_memory(|memory| allow(memory, group, &value));
    }

    /// The colour picked beside the dialog, once the picker closes.
    pub(super) fn add_picked_memory_color(&mut self, color: &Color) {
        self.add_memory_value("colors", &format!("#{}", hex(color)));
    }

    fn add_learned(&mut self) {
        let (from, checked) = {
            let state = self.memory.borrow();
            let checked: Vec<(&str, Value)> = GROUPS
                .iter()
                .zip(&state.learned)
                .flat_map(|((group, _, _), values)| {
                    let state = &state;
                    values
                        .iter()
                        .filter(move |(value, _)| {
                            state.checked.contains(&format!("{group}:{}", shown(value)))
                        })
                        .map(|(value, _)| (*group, value.clone()))
                })
                .collect();
            (state.from.clone().unwrap_or_default(), checked)
        };
        let result = self.with_app(|app| {
            let allowed = allowed_now(app);
            let App {
                document, editor, ..
            } = app;
            let graph = document.graph_mut();
            let stored = Editor::design_memory(graph);
            let before = stored.as_ref().map(from_js);
            let mut next = before.clone().unwrap_or_else(new_memory);
            for (group, value) in &checked {
                let index = GROUPS.iter().position(|(id, _, _)| id == group);
                let known = index
                    .and_then(|index| allowed.get(index))
                    .is_some_and(|allowed| allowed.contains(&shown(value).to_lowercase()));
                if !known {
                    allow(&mut next, group, value);
                }
            }
            for id in &from {
                let layer = graph.node(&JsString::from(id.as_str()));
                if layer.is_none_or(|node| kind(node) != "CANVAS") {
                    next = from_js(&pin_design_example(&to_js(&next), id));
                }
            }
            if before.as_ref() == Some(&next) {
                return Ok(());
            }
            let label = if before.is_some() {
                "Learn design memory"
            } else {
                "Create design memory"
            };
            editor.set_design_memory(graph, Some(to_js(&next)), Some(JsString::from(label)))
        });
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.u4.borrow_mut().dm_state.learn_from = None;
        self.after_panel_edit();
    }

    /// Escape with a menu or the colour picker open over a dialog closes that alone.
    pub(super) fn close_over_dialog(&mut self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let panels = window.global::<crate::Panels>();
        if panels.get_menu_open() {
            self.menu_close();
            return true;
        }
        if panels.get_picker_open() {
            self.picker_close();
            return true;
        }
        false
    }

    /// Closes the dialog; giving up Learn goes back to the memory, when there is one.
    fn close_memory(&mut self) {
        if self.close_over_dialog() {
            return;
        }
        {
            let mut state = self.u4.borrow_mut();
            state.dm_state.open = false;
            state.dm_state.learn_from = None;
        }
        self.refresh_u4();
        self.focus_canvas();
    }

    pub(super) fn escape_memory_overlay(&mut self) -> bool {
        let open = self
            .window()
            .is_some_and(|window| window.global::<Memory>().get_open());
        if open {
            self.close_memory();
        }
        open
    }

    fn delete_memory(&mut self) {
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let label = JsString::from("Delete design memory");
            editor.set_design_memory(document.graph_mut(), None, Some(label))
        });
        self.u4.borrow_mut().dm_state.open = false;
        self.after_panel_edit();
    }

    fn show_memory_example(&mut self, id: &str) {
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let _ = show_design_example(
                editor,
                document.graph_mut(),
                &mut self.u4.borrow_mut().dm_state,
                id,
            );
            app.follow_page();
            app.sync_view();
        });
        self.after_panel_edit();
    }

    /// The menu of a group's enforcement field.
    pub(super) fn memory_menu(&self, app: &App, field: &str) -> Option<FieldMenu> {
        let group = field.strip_prefix("memory-enforce:")?;
        let memory = from_js(&Editor::design_memory(app.document.graph())?);
        Some(FieldMenu {
            label: message("enforcement", "When an agent uses another value"),
            options: ENFORCEMENTS
                .iter()
                .map(|(id, fallback)| ((*id).to_owned(), message(id, fallback)))
                .collect(),
            current: memory[group]["enforce"].as_str().map(str::to_owned),
            icons: Vec::new(),
        })
    }

    pub(super) fn pick_memory_menu(&mut self, field: &str, value: &str) {
        let Some(group) = field.strip_prefix("memory-enforce:") else {
            return;
        };
        self.change_memory(|memory| {
            if let Some(group) = memory.get_mut(group) {
                group["enforce"] = json!(value);
            }
        });
    }
}

/// `allowDesignMemoryValue(store, group, value)`, from a finding of the design check.
pub(super) fn allow_found(app: &mut App, group: &str, value: &Value) -> Result<bool, String> {
    let App {
        document, editor, ..
    } = app;
    allow_design_memory_value(editor, document.graph_mut(), group, value)
}

fn show_stored(ui: &Memory<'_>, memory: &Value, report: &Value) {
    let groups = GROUPS
        .iter()
        .map(|(group, fallback, _)| group_row(memory, report, group, fallback))
        .collect();
    sync_rows(ui.get_groups(), groups, |rows| ui.set_groups(rows));
    let text = |value: &Value| SharedString::from(value.as_str().unwrap_or_default());
    let decisions = memory["decisions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|decision| MemoryDecisionData {
            id: text(&decision["id"]),
            text: text(&decision["text"]),
            agent: decision["author"] == "agent",
        })
        .collect();
    sync_rows(ui.get_decisions(), decisions, |rows| ui.set_decisions(rows));
    let missing = message("missingExample", "No longer in the document");
    let examples = report["examples"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|example| {
            let size = |side: &str| example[side].as_f64().map(|size| (size + 0.5).floor());
            MemoryExampleData {
                id: text(&example["id"]),
                name: example["name"].as_str().unwrap_or(&missing).into(),
                missing: example["name"].is_null(),
                page: text(&example["page"]),
                size: size("width")
                    .map(|width| {
                        let height = size("height").unwrap_or(0.0);
                        format!("{} × {}", number_text(width), number_text(height))
                    })
                    .unwrap_or_default()
                    .into(),
            }
        })
        .collect();
    sync_rows(ui.get_examples(), examples, |rows| ui.set_examples(rows));
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<Memory>();
    macro_rules! on {
        ($hook:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$hook(move |$($arg),*| with(&|$shell| $body));
        }};
    }
    on!(on_close, |shell| shell.close_memory());
    on!(on_delete, |shell| shell.delete_memory());
    on!(on_set_from_system, |shell, group, on| {
        shell.change_memory(|memory| {
            if let Some(group) = memory.get_mut(group.as_str()) {
                group["fromSystem"] = json!(on);
            }
        });
    });
    on!(on_add_value, |shell, group, text| shell
        .add_memory_value(&group, &text));
    on!(on_remove_value, |shell, group, value| {
        shell.change_memory(|memory| {
            if let Some(values) = memory
                .get_mut(group.as_str())
                .and_then(|group| group.get_mut("values"))
                .and_then(Value::as_array_mut)
            {
                values.retain(|kept| shown(kept) != value.as_str());
            }
        });
    });
    on!(on_pick_color, |shell, x, y| {
        if let Some(window) = shell.window() {
            window.global::<Memory>().set_pick_x(x);
        }
        shell.open_color(PICKER_TARGET, y);
    });
    on!(on_add_decision, |shell, text| {
        let id = super::variables::random_id("decision");
        let id = id.rsplit(':').next().unwrap_or(&id).to_owned();
        shell.change_memory(|memory| {
            *memory = from_js(&add_design_decision(&to_js(memory), &text, "person", &id));
        });
    });
    on!(on_save_decision, |shell, id, text| {
        if let Some(window) = shell.window() {
            window.global::<Memory>().set_editing(SharedString::new());
        }
        let text: Vec<u16> = text.trim().encode_utf16().take(DECISION_LENGTH).collect();
        let text = String::from_utf16_lossy(&text).trim().to_owned();
        if !text.is_empty() {
            shell.change_decisions(|decisions| {
                for decision in decisions {
                    if decision["id"] == id.as_str() && decision["text"] != text.as_str() {
                        decision["text"] = json!(text);
                        decision["author"] = json!("person");
                    }
                }
            });
        }
    });
    on!(on_move_decision, |shell, index, by| {
        shell.change_decisions(|decisions| {
            let to = index + by;
            if let (Ok(from), Ok(to)) = (usize::try_from(index), usize::try_from(to))
                && from < decisions.len()
                && to < decisions.len()
            {
                decisions.swap(from, to);
            }
        });
    });
    on!(on_remove_decision, |shell, id| {
        shell.change_decisions(|decisions| {
            decisions.retain(|decision| decision["id"] != id.as_str());
        });
    });
    on!(on_show_example, |shell, id| shell.show_memory_example(&id));
    on!(on_remove_example, |shell, id| {
        shell.change_memory(|memory| {
            if let Some(examples) = memory["examples"].as_array_mut() {
                examples.retain(|example| example["nodeId"] != id.as_str());
            }
        });
    });
    on!(on_toggle_learned, |shell, group, value| {
        {
            let mut state = shell.memory.borrow_mut();
            let key = format!("{group}:{value}");
            if !state.checked.remove(&key) {
                state.checked.insert(key);
            }
        }
        shell.refresh_memory();
    });
    on!(on_add_learned, |shell| shell.add_learned());
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let m = |key: &str, fallback: &str| SharedString::from(message(key, fallback));
    window.global::<Memory>().set_labels(MemoryLabels {
        heading: m("designMemory", "Design memory"),
        close: text_or("common", "close", "Close").into(),
        cancel: text_or("common", "cancel", "Cancel").into(),
        rules: m("rules", "Rules"),
        decisions: m("decisions", "Decisions"),
        examples: m("examples", "Examples"),
        enforcement: m("enforcement", "When an agent uses another value"),
        from_system: m("fromSystem", "Include variables and styles"),
        not_checked: m("notChecked", "Nothing allowed yet, so this is not checked"),
        add_value: m("addValue", "Add value"),
        pick_color: m("pickColor", "Pick a color"),
        new_decision: m("newDecision", "Write a decision agents should follow"),
        add_decision: m("addDecision", "Add decision"),
        edit_decision: m("editDecision", "Edit decision"),
        remove_decision: m("removeDecision", "Remove decision"),
        move_up: m("moveUp", "Move up"),
        move_down: m("moveDown", "Move down"),
        by_agent: m("byAgent", "Agent"),
        no_decisions: m("noDecisionsYet", "No decisions yet"),
        no_decisions_detail: m("noDecisions", "Write down choices agents should follow."),
        no_examples: m("noExamplesYet", "No examples yet"),
        no_examples_detail: m("noExamples", "Select a frame and pin it as an example."),
        show_example: m("showExample", "Show"),
        remove_example: m("removeExample", "Remove example"),
        learn_heading: m("learnHeading", "Values the selection uses"),
        learn_hint: m("learnHint", "Values used only once start unchecked."),
        nothing_to_learn: m("nothingToLearn", "Nothing new to learn."),
        add_checked: m("addChecked", "Add checked values"),
        delete: m("deleteMemory", "Delete design memory"),
        pin: m("pinExample", "Pin as example"),
        unpin: m("unpinExample", "Unpin example"),
    });
}
