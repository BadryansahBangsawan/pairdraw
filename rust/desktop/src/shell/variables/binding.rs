//! Variables on the fields of the properties panel (`controls/binding-provider`) and the picker
//! they share with the dialog (`VariablePicker.vue`).

use crate::shell::language::{native, tr};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use app_design_extras::tokens::model::{alias_candidates, css_reference_candidates};
use core_design_tokens_css::names::is_library_collection;
use core_editor::Editor;
use core_editor::e7::Scope;
use scene_graph::scene::Graph;
use scene_graph::scene::fields;
use scene_graph::scene::variables::{
    Collection, Fallback, PaintList, VarType, VarValue, Variable, paint_binding_target,
};
use scene_graph::types::{
    Color, InstanceOverrideState, JsString, NodeField, NodePatch, Record, SceneNode, Slot,
};
use slint::ComponentHandle as _;
use slint::platform::Key;

use super::model::color_hex;
use super::{Picker, Shell, is_key, js_str, s_of, slint_color, t, t_with};
use crate::{App, VarModeMenuColData, VarModeMenuModeData, Vars, VarsBound, VarsPickItem};

pub(super) fn bound_of(bound: &RefCell<HashMap<String, VarsBound>>, target: &str) -> VarsBound {
    let path = target_of(target).path;
    bound.borrow().get(&path).cloned().unwrap_or_default()
}

/// The layers a variable mode is set on: the selected ones, or else the page.
fn mode_targets(app: &App) -> Vec<JsString> {
    let state = &app.editor.state;
    if state.selected_ids.is_empty() {
        vec![state.current_page_id.clone()]
    } else {
        state.selected_ids.clone()
    }
}

/// [`Graph::variables_bound_in`], walking the layers again only once their content changed.
fn variables_bound_in(graph: &Graph, targets: &[JsString]) -> Rc<[JsString]> {
    type Walk = (usize, u64, Vec<JsString>, Rc<[JsString]>);
    thread_local! {
        static LAST: RefCell<Option<Walk>> = const { RefCell::new(None) };
    }
    let place = std::ptr::from_ref(graph) as usize;
    let content = crate::stale::content_changes();
    LAST.with_borrow_mut(|last| match last {
        Some((at, seen, of, found)) if (*at, *seen) == (place, content) && of == targets => {
            Rc::clone(found)
        }
        _ => {
            let found: Rc<[JsString]> = graph.variables_bound_in(targets).into();
            *last = Some((place, content, targets.to_vec(), Rc::clone(&found)));
            found
        }
    })
}

/// `variableModeChoices`, in the order `VariableModeMenu.vue` lists them: the file's own
/// collections, then the libraries'. Walks the layers under the selection.
pub(in crate::shell) fn variable_mode_choices(app: &App) -> Vec<&Collection> {
    let graph = app.document.graph();
    let targets = mode_targets(app);
    let page = targets.iter().all(|id| {
        graph
            .node(id)
            .and_then(|node| node.type_.value())
            .is_some_and(|kind| kind.as_str() == "CANVAS")
    });
    let bound = std::cell::OnceCell::new();
    let collections_bound = || graph.collections_resolving(&variables_bound_in(graph, &targets));
    let mut choices: Vec<&Collection> = graph
        .vars()
        .collections()
        .values()
        .filter(|collection| collection.modes.len() > 1)
        .filter(|collection| {
            (page && !collection.is_deleted())
                || bound
                    .get_or_init(collections_bound)
                    .contains(&collection.id)
        })
        .collect();
    choices.sort_by_key(|collection| is_library_collection(collection));
    choices
}

/// The value all have, or `None` when they differ.
fn shared<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

fn explicit_mode(app: &App, target: &JsString, collection: &Collection) -> Option<JsString> {
    let modes = app.document.graph().node(target)?.variable_modes.value()?;
    let (_, mode) = modes.0.iter().find(|(id, _)| *id == collection.id)?;
    Some(mode.clone())
}

/// `autoModeLabel`: "Auto (Light)", naming the mode the targets inherit, or "Auto" when they
/// inherit different ones.
fn auto_mode_label(app: &App, targets: &[JsString], collection: &Collection) -> String {
    let graph = app.document.graph();
    let inherited = shared(targets.iter().map(|target| {
        graph
            .node(target)
            .and_then(|node| node.parent_id.value())
            .and_then(Option::as_ref)
            .map_or_else(
                || collection.default_mode_id.clone(),
                |parent| graph.get_node_variable_mode_id(parent, &collection.id, Fallback::Active),
            )
    }));
    inherited
        .and_then(|id| collection.modes.iter().find(|mode| mode.mode_id == id))
        .map_or_else(
            || tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
            |mode| t_with("panels", "variableModeAuto", &[("mode", s_of(&mode.name))]),
        )
}

/// What a field of the panel binds: its path on each selected layer and the type it takes.
struct Target {
    path: String,
    type_: VarType,
    /// The kind of field, before the variable's name in what assistive tech reads.
    kind: &'static str,
}

fn target_of(target: &str) -> Target {
    let of = |path: String, type_, kind| Target { path, type_, kind };
    let (kind, rest) = target.split_once(':').unwrap_or((target, "0"));
    match kind {
        "num" => of(rest.to_owned(), VarType::Float, native("fieldNumber")),
        "bool" => of(rest.to_owned(), VarType::Boolean, native("fieldBoolean")),
        "str" => of(rest.to_owned(), VarType::String, native("fieldText")),
        "effect-color" => of(
            format!("effects/{rest}/color"),
            VarType::Color,
            native("shadowColor"),
        ),
        "stroke" => of(
            format!("strokes/{rest}/color"),
            VarType::Color,
            native("solidStroke"),
        ),
        _ => of(
            format!("fills/{rest}/color"),
            VarType::Color,
            native("solidFill"),
        ),
    }
}

/// Whether a field of the layer follows a variable already.
pub(in crate::shell) fn follows_path(node: &SceneNode, path: &str) -> bool {
    bound_id(node, path).is_some()
}

/// The first live colour variable whose value `same` takes for the colour, and its name.
pub(in crate::shell) fn variable_with_color(
    graph: &Graph,
    same: &dyn Fn(&Color) -> bool,
) -> Option<(JsString, String)> {
    graph
        .live_variables()
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .filter(|variable| variable.type_ == VarType::Color)
        .find(|variable| {
            matches!(graph.resolve_variable(&variable.id, None, None), Some(VarValue::Color(color)) if same(&color))
        })
        .map(|variable| (variable.id.clone(), s_of(&variable.name)))
}

pub(in crate::shell) fn bound_id(node: &SceneNode, path: &str) -> Option<JsString> {
    node.bound_variables
        .value()?
        .0
        .iter()
        .find(|(key, _)| s_of(key) == path)
        .map(|(_, id)| id.clone())
}

/// The variable's value for this layer, without one from another mode in its place.
fn effective_value(
    graph: &Graph,
    node: &JsString,
    id: &JsString,
    seen: &mut Vec<JsString>,
) -> Option<VarValue> {
    if seen.contains(id) {
        return None;
    }
    seen.push(id.clone());
    let variable = graph.vars().variables().get(id)?;
    graph.vars().collections().get(&variable.collection_id)?;
    let mode = graph.get_node_variable_mode_id(node, &variable.collection_id, Fallback::Active);
    match variable.values_by_mode.get(s_of(&mode).as_str())? {
        VarValue::Alias(target) => effective_value(graph, node, target, seen),
        value => Some(value.clone()),
    }
}

fn bound_entry(graph: &Graph, node: &JsString, id: &JsString) -> VarsBound {
    let Some(variable) = graph.vars().variables().get(id) else {
        return VarsBound {
            state: 2,
            name: s_of(id).into(),
            ..VarsBound::default()
        };
    };
    let name = s_of(&variable.name);
    // A formula's value is not one a field takes as it is, so the field shows it as unresolved
    // even though the layer follows what it computes.
    let resolved = effective_value(graph, node, id, &mut Vec::new())
        .filter(|value| value.as_literal().is_some())
        .and_then(|_| graph.resolve_variable_for_node(node, id, Fallback::Active));
    VarsBound {
        state: if resolved.is_some() { 1 } else { 2 },
        text: super::formula::result_text(variable, resolved.as_ref()).into(),
        deleted: if variable.is_deleted() {
            t_with("panels", "variableDeleted", &[("name", name.clone())])
        } else {
            String::new()
        }
        .into(),
        name: name.into(),
    }
}

/// The bindings of a layer as an undo step gives them back.
struct Before {
    node: JsString,
    bound: Record<JsString>,
    scales: Record<Slot<f64>>,
    /// The field the binding changed, unless it is a paint.
    field: Option<NodeField>,
    /// A paint keeps its other edits; only the colour the binding painted over comes back.
    paint: Option<(PaintList, usize, Color, f64)>,
    owners: Vec<(JsString, InstanceOverrideState)>,
}

impl Before {
    fn of(graph: &Graph, node: &SceneNode, id: &JsString, path: &str) -> Before {
        let paint = paint_binding_target(path).and_then(|(list, index)| {
            let at = index as usize;
            match list {
                PaintList::Fills => node
                    .fills
                    .value()?
                    .get(at)
                    .map(|paint| (list, at, paint.color.clone(), paint.opacity)),
                PaintList::Strokes => node
                    .strokes
                    .value()?
                    .get(at)
                    .map(|paint| (list, at, paint.color.clone(), paint.opacity)),
            }
        });
        let name = path.split('/').next().unwrap_or(path);
        let field = if paint.is_none() {
            fields::get(node, name).or_else(|| fields::undefined_field(name))
        } else {
            None
        };
        let mut owners: Vec<(JsString, InstanceOverrideState)> = Vec::new();
        for owner in graph
            .variable_binding_owner(id)
            .into_iter()
            .chain(graph.find_instance_ancestor(id))
        {
            if owners.iter().any(|(known, _)| *known == owner) {
                continue;
            }
            if let Some(state) = graph
                .node(&owner)
                .and_then(|node| node.instance_overrides.value().cloned())
            {
                owners.push((owner, state));
            }
        }
        Before {
            node: id.clone(),
            bound: node.bound_variables.value().cloned().unwrap_or_default(),
            scales: node
                .variable_binding_scales
                .value()
                .cloned()
                .unwrap_or_default(),
            field,
            paint,
            owners,
        }
    }

    fn restore(&self, editor: &mut Editor, graph: &mut Graph) -> Result<(), String> {
        for (id, state) in &self.owners {
            graph.update_node(
                id,
                NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                    state.clone(),
                ))]),
            )?;
        }
        // A variable deleted since then stays unbound.
        let mut bound = self.bound.clone();
        bound
            .0
            .retain(|(_, id)| graph.vars().variables().contains_key(id));
        let mut scales = self.scales.clone();
        scales
            .0
            .retain(|(key, _)| bound.0.iter().any(|(kept, _)| kept == key));
        let mut patch = vec![
            NodeField::Boundvariables(Slot::Value(bound)),
            NodeField::Variablebindingscales(Slot::Value(scales)),
        ];
        patch.extend(self.field.clone());
        if let (Some((list, index, color, opacity)), Some(node)) =
            (&self.paint, graph.node(&self.node))
        {
            match list {
                PaintList::Fills => {
                    let mut paints = node.fills.value().cloned().unwrap_or_default();
                    if let Some(paint) = paints.get_mut(*index) {
                        paint.color = color.clone();
                        paint.opacity = *opacity;
                        patch.push(NodeField::Fills(Slot::Value(paints)));
                    }
                }
                PaintList::Strokes => {
                    let mut paints = node.strokes.value().cloned().unwrap_or_default();
                    if let Some(paint) = paints.get_mut(*index) {
                        paint.color = color.clone();
                        paint.opacity = *opacity;
                        patch.push(NodeField::Strokes(Slot::Value(paints)));
                    }
                }
            }
        }
        graph.update_node(&self.node, NodePatch(patch))?;
        editor.refresh_variables(graph, &Scope::Subtrees(vec![self.node.clone()]))
    }
}

fn apply_binding(
    editor: &mut Editor,
    graph: &mut Graph,
    node: &JsString,
    path: &str,
    variable: Option<&JsString>,
) -> Result<(), String> {
    match variable {
        Some(id) => graph.bind_variable(node, path, id)?,
        None => graph.unbind_variable(node, path)?,
    }
    let field = path.split('/').next().unwrap_or(path);
    graph.record_instance_override(node, &[js_str(field)])?;
    editor.refresh_variables(graph, &Scope::Subtrees(vec![node.clone()]))
}

/// Lets a field go from its variable, for an edit that sets its value (`updateEach`'s `detach`).
pub(in crate::shell) fn unbind_field(
    editor: &mut Editor,
    graph: &mut Graph,
    node_id: &JsString,
    path: &str,
) -> Result<(), String> {
    change_binding(editor, graph, node_id, path, None)
}

/// Binds a path to a variable, or lets it go, as one undo step.
fn change_binding(
    editor: &mut Editor,
    graph: &mut Graph,
    node_id: &JsString,
    path: &str,
    variable: Option<&JsString>,
) -> Result<(), String> {
    let Some(node) = graph.node(node_id) else {
        return Ok(());
    };
    if variable.is_none() && bound_id(node, path).is_none() {
        return Ok(());
    }
    let before = Before::of(graph, node, node_id, path);
    apply_binding(editor, graph, node_id, path, variable)?;
    let label = if variable.is_some() {
        "Bind variable"
    } else {
        "Unbind variable"
    };
    let (node, path, variable) = (node_id.clone(), path.to_owned(), variable.cloned());
    editor.push_undo_entry(
        graph,
        &js_str(label),
        move |editor, graph| {
            // The variable may be gone by the time the step is done again.
            let _ = apply_binding(editor, graph, &node, &path, variable.as_ref());
            Ok(())
        },
        move |editor, graph| before.restore(editor, graph),
    );
    Ok(())
}

/// `{ field: value }` as JavaScript writes the layer.
fn field_json(node: &SceneNode, field: &str) -> Option<serde_json::Value> {
    let patch = NodePatch(vec![fields::get(node, field)?]);
    serde_json::from_str(&scene_graph::types::encode_node_patch(&patch)).ok()
}

/// The number a path holds, such as `cornerRadius` or `layoutGrids/0/count`.
fn number_at(node: &SceneNode, path: &str) -> Option<f64> {
    let json = field_json(node, path.split('/').next()?)?;
    let mut value = &json;
    for part in path.split('/') {
        value = match part.parse::<usize>() {
            Ok(index) => value.get(index)?,
            Err(_) => value.get(part)?,
        };
    }
    value.as_f64()
}

/// The color a paint or a shadow holds.
fn color_at(node: &SceneNode, path: &str) -> Option<Color> {
    let mut parts = path.split('/');
    let (list, index) = (parts.next()?, parts.next()?.parse::<usize>().ok()?);
    match list {
        "fills" => Some(node.fills.value()?.get(index)?.color.clone()),
        "strokes" => Some(node.strokes.value()?.get(index)?.color.clone()),
        _ => {
            let json = field_json(node, "effects")?;
            let color = json.get("effects")?.get(index)?.get("color")?;
            Some(Color {
                r: color.get("r")?.as_f64()?,
                g: color.get("g")?.as_f64()?,
                b: color.get("b")?.as_f64()?,
                a: color
                    .get("a")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(1.0),
            })
        }
    }
}

/// The value the field shows, which a new variable starts with.
fn current_value(app: &App, target: &Target) -> Option<VarValue> {
    let node = app
        .document
        .graph()
        .node(app.editor.state.selected_ids.first()?)?;
    let path = target.path.as_str();
    match target.type_ {
        VarType::Float => {
            let value = number_at(node, path);
            // A node without a value of its own draws with the field's default.
            Some(VarValue::Num(value.unwrap_or(match path {
                "opacity" => 1.0,
                _ => 0.0,
            })))
        }
        VarType::Color => color_at(node, path).map(VarValue::Color),
        _ => None,
    }
}

/// The variable type's first collection, or the new one it gets.
fn create_and_bind(
    editor: &mut Editor,
    graph: &mut Graph,
    nodes: &[JsString],
    target: &Target,
    value: &VarValue,
    name: &str,
) -> Result<(), String> {
    let existing = graph.live_collections().into_iter().find(|id| {
        graph
            .get_variables_for_collection(id)
            .iter()
            .filter_map(|id| graph.vars().variables().get(id))
            .any(|variable| variable.type_ == target.type_)
    });
    let collection = match existing.and_then(|id| graph.vars().collections().get(&id).cloned()) {
        Some(collection) => collection,
        None => {
            let collection = super::actions::new_collection(match target.type_ {
                VarType::Color => "Colors",
                _ => "Numbers",
            });
            editor.add_collection(graph, collection.clone())?;
            collection
        }
    };
    let fallback = match target.type_ {
        VarType::Color => "New color",
        _ => "New number",
    };
    let name = match name.trim() {
        "" => fallback,
        name => name,
    };
    let variable = super::actions::new_variable(&collection, target.type_, name, value);
    let id = variable.id.clone();
    editor.add_variable(graph, variable)?;
    for node in nodes {
        change_binding(editor, graph, node, &target.path, Some(&id))?;
    }
    Ok(())
}

/// Rows grouped by collection, each group named on its first.
fn grouped(rows: Vec<(String, VarsPickItem)>) -> Vec<VarsPickItem> {
    let mut groups: Vec<(String, Vec<VarsPickItem>)> = Vec::new();
    for (collection, row) in rows {
        match groups.iter_mut().find(|(name, _)| *name == collection) {
            Some((_, list)) => list.push(row),
            None => groups.push((collection, vec![row])),
        }
    }
    groups
        .into_iter()
        .flat_map(|(name, list)| {
            list.into_iter().enumerate().map(move |(index, mut row)| {
                if index == 0 {
                    row.section = name.as_str().into();
                }
                row
            })
        })
        .collect()
}

impl Shell {
    /// What the selection's fields are bound to, for the panel to read.
    pub(super) fn refresh_bindings(&self) {
        let Some(window) = self.window() else { return };
        let bound = self
            .read_variables(|app| {
                let graph = app.document.graph();
                let mut bound = HashMap::new();
                for id in &app.editor.state.selected_ids {
                    let Some(paths) = graph.node(id).and_then(|node| node.bound_variables.value())
                    else {
                        continue;
                    };
                    for (path, variable) in &paths.0 {
                        bound
                            .entry(s_of(path))
                            .or_insert_with(|| bound_entry(graph, id, variable));
                    }
                }
                bound
            })
            .unwrap_or_default();
        let shown = Rc::clone(&self.bound);
        let changed = *shown.borrow() != bound;
        shown.replace(bound);
        let vars = window.global::<Vars>();
        if changed {
            vars.set_bound_seq(vars.get_bound_seq() + 1);
        }
        self.show_variable_picker(&vars);
        self.show_mode_menu(&vars);
    }

    pub(super) fn open_variable_binding(&mut self, target: &str, y: f32) {
        self.vars.borrow_mut().picker = Some(Picker {
            target: target.to_owned(),
            y,
            ..Picker::default()
        });
        self.refresh_u4();
    }

    pub(super) fn open_value_picker(&mut self, target: &str, x: f32, y: f32) {
        self.vars.borrow_mut().picker = Some(Picker {
            target: target.to_owned(),
            in_dialog: true,
            x,
            y,
            ..Picker::default()
        });
        self.refresh_u4();
    }

    pub(super) fn close_variable_picker(&mut self) {
        let Some(picker) = self.vars.borrow_mut().picker.take() else {
            return;
        };
        if picker.in_dialog {
            // The keyboard goes back to the field, or to the list where there is none.
            self.vars.borrow_mut().focus = Some(super::Focus::List);
        }
        self.refresh_u4();
        if !picker.in_dialog
            && let Some(window) = self.window()
        {
            window.invoke_focus_canvas();
        }
    }

    pub(super) fn search_variable_picker(&mut self, text: &str) {
        if let Some(picker) = &mut self.vars.borrow_mut().picker {
            text.clone_into(&mut picker.search);
            picker.highlighted = 0;
        }
        self.refresh_bindings();
    }

    /// The variables a picker lists, and the one its value points at now.
    fn picker_items(&self, picker: &Picker) -> (Vec<(String, VarsPickItem)>, String) {
        let edited = self.variable(&self.edited_id());
        self.read_variables(|app| {
            let graph = app.document.graph();
            if picker.in_dialog {
                let Some(variable) = edited else {
                    return (Vec::new(), String::new());
                };
                return dialog_items(graph, &variable, &picker.target);
            }
            let target = target_of(&picker.target);
            let node = app
                .editor
                .state
                .selected_ids
                .first()
                .and_then(|id| graph.node(id).map(|node| (id, node)));
            let current = node
                .and_then(|(_, node)| bound_id(node, &target.path))
                .map(|id| s_of(&id))
                .unwrap_or_default();
            let rows = graph
                .live_variables()
                .iter()
                .filter_map(|id| graph.vars().variables().get(id))
                .filter(|variable| variable.type_ == target.type_)
                .map(|variable| {
                    let name = s_of(&variable.name);
                    let collection = graph
                        .vars()
                        .collections()
                        .get(&variable.collection_id)
                        .map(|collection| s_of(&collection.name))
                        .unwrap_or_default();
                    let color = match graph.resolve_variable(&variable.id, None, None) {
                        Some(VarValue::Color(color)) => Some(color),
                        _ => None,
                    };
                    let id = s_of(&variable.id);
                    (
                        collection,
                        VarsPickItem {
                            current: id == current,
                            id: id.into(),
                            label: format!("{} {name}", target.kind).into(),
                            name: name.into(),
                            has_swatch: color.is_some(),
                            swatch: color.as_ref().map(slint_color).unwrap_or_default(),
                            ..VarsPickItem::default()
                        },
                    )
                })
                .collect();
            (rows, current)
        })
        .unwrap_or_default()
    }

    fn show_variable_picker(&self, vars: &Vars<'_>) {
        let picker = self.vars.borrow().picker.clone();
        let Some(picker) = picker else {
            vars.set_pick_open(false);
            return;
        };
        let (rows, current) = self.picker_items(&picker);
        let query = picker.search.trim().to_lowercase();
        let rows = rows
            .into_iter()
            .filter(|(_, row)| row.name.to_lowercase().contains(&query))
            .collect();
        let rows = grouped(rows);
        let last = rows.len().saturating_sub(1);
        vars.set_pick_items(super::sync(vars.get_pick_items(), rows));
        vars.set_pick_highlighted(i32::try_from(picker.highlighted.min(last)).unwrap_or(0));
        vars.set_pick_current(current.into());
        vars.set_pick_target(picker.target.as_str().into());
        vars.set_pick_in_dialog(picker.in_dialog);
        vars.set_pick_search(picker.search.as_str().into());
        vars.set_pick_x(picker.x);
        vars.set_pick_y(picker.y);
        let (heading, placeholder, empty) = if picker.in_dialog {
            (
                t("useVariable"),
                t("searchVariables"),
                t("noMatchingVariables"),
            )
        } else {
            (
                t("panels.applyVariable"),
                t("common.search"),
                t("panels.noVariablesFound"),
            )
        };
        vars.set_pick_heading(heading.into());
        vars.set_pick_placeholder(placeholder.into());
        vars.set_pick_empty(empty.into());
        let create = if picker.in_dialog {
            String::new()
        } else {
            self.create_label(&picker.target)
        };
        vars.set_pick_create_label(create.into());
        vars.set_pick_creating(picker.creating);
        vars.set_pick_open(true);
    }

    /// What the picker offers to create from the field's value; empty where it creates nothing.
    fn create_label(&self, target: &str) -> String {
        let target = target_of(target);
        let value = self
            .read_variables(|app| current_value(app, &target))
            .flatten();
        match value {
            Some(VarValue::Num(number)) => {
                // A percent field shows a hundred times what the layer holds.
                let percent = target.path == "opacity";
                let shown = if percent { number * 100.0 } else { number };
                let shown = (shown * 100.0).round() / 100.0;
                t_with(
                    "panels",
                    "createNumberVariable",
                    &[("value", shown.to_string())],
                )
            }
            Some(VarValue::Color(color)) => t_with(
                "panels",
                "createColorVariable",
                &[("value", color_hex(&Color { a: 1.0, ..color }))],
            ),
            _ => String::new(),
        }
    }

    pub(super) fn pick_variable(&mut self, id: &str) {
        let Some(picker) = self.vars.borrow_mut().picker.take() else {
            return;
        };
        if picker.in_dialog {
            self.insert_variable(&picker.target, id);
            self.refresh_u4();
        } else {
            self.bind_selection(&picker.target, Some(id));
        }
    }

    pub(super) fn detach_picked_variable(&mut self) {
        let Some(picker) = self.vars.borrow_mut().picker.take() else {
            return;
        };
        if picker.in_dialog {
            self.detach_variable(&picker.target);
            self.refresh_u4();
        } else {
            self.bind_selection(&picker.target, None);
        }
    }

    pub(in crate::shell) fn bind_selection(&mut self, target: &str, id: Option<&str>) {
        let target = target_of(target);
        let nodes = self.selected_layer_ids();
        let id = id.map(js_str);
        let label = format!("Change {}", target.path);
        self.edit_variables(|editor, graph| {
            let run = |editor: &mut Editor, graph: &mut Graph| {
                for node in &nodes {
                    change_binding(editor, graph, node, &target.path, id.as_ref())?;
                }
                Ok(())
            };
            if nodes.len() > 1 {
                editor.run_batch(graph, &js_str(&label), run)
            } else {
                run(editor, graph)
            }
        });
        self.refresh_panels(true);
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
    }

    fn selected_layer_ids(&self) -> Vec<JsString> {
        self.read_variables(|app| app.editor.state.selected_ids.clone())
            .unwrap_or_default()
    }

    pub(super) fn start_variable_creation(&mut self, on: bool) {
        if let Some(picker) = &mut self.vars.borrow_mut().picker {
            picker.creating = on;
            picker.create_name.clear();
        }
        if let Some(window) = self.window() {
            window.global::<Vars>().set_pick_create_name("".into());
        }
        self.refresh_bindings();
    }

    /// Creates a variable from the field's value and binds every target of the field to it.
    pub(super) fn create_picked_variable(&mut self) {
        let Some(window) = self.window() else { return };
        let name = window.global::<Vars>().get_pick_create_name().to_string();
        if name.trim().is_empty() {
            return;
        }
        let Some(picker) = self.vars.borrow_mut().picker.take() else {
            return;
        };
        let target = target_of(&picker.target);
        let nodes = self.selected_layer_ids();
        let Some(value) = self
            .read_variables(|app| current_value(app, &target))
            .flatten()
        else {
            return;
        };
        let label = format!("Change {}", target.path);
        self.edit_variables(|editor, graph| {
            editor.run_batch(graph, &js_str(&label), |editor, graph| {
                create_and_bind(editor, graph, &nodes, &target, &value, &name)
            })
        });
        self.refresh_panels(true);
        window.invoke_focus_canvas();
    }

    pub(super) fn variable_picker_key(&mut self, text: &str) -> bool {
        let (creating, highlighted) = match &self.vars.borrow().picker {
            Some(picker) => (picker.creating, picker.highlighted),
            None => return false,
        };
        if is_key(text, Key::Escape) {
            if creating {
                self.start_variable_creation(false);
            } else {
                self.close_variable_picker();
            }
            return true;
        }
        if creating {
            return false;
        }
        let Some(window) = self.window() else {
            return false;
        };
        let items = window.global::<Vars>().get_pick_items();
        let count = slint::Model::row_count(&items);
        let next = if is_key(text, Key::DownArrow) {
            (highlighted + 1).min(count.saturating_sub(1))
        } else if is_key(text, Key::UpArrow) {
            highlighted.saturating_sub(1)
        } else if is_key(text, Key::Return) {
            if let Some(item) = slint::Model::row_data(&items, highlighted) {
                self.pick_variable(&item.id);
            }
            return true;
        } else {
            return false;
        };
        if let Some(picker) = &mut self.vars.borrow_mut().picker {
            picker.highlighted = next;
        }
        self.refresh_bindings();
        true
    }

    // --- Mode menu -----------------------------------------------------------------------------

    pub(in crate::shell) fn toggle_mode_menu(&mut self, y: f32) {
        {
            let mut st = self.vars.borrow_mut();
            st.mode_menu = match st.mode_menu {
                Some(_) => None,
                None => Some((String::new(), y)),
            };
        }
        self.refresh_u4();
    }

    pub(super) fn close_mode_menu(&mut self) {
        self.vars.borrow_mut().mode_menu = None;
        self.refresh_u4();
    }

    pub(super) fn pick_mode_collection(&mut self, id: &str) {
        if let Some((collection, _)) = &mut self.vars.borrow_mut().mode_menu {
            id.clone_into(collection);
        }
        self.refresh_u4();
    }

    fn show_mode_menu(&self, vars: &Vars<'_>) {
        let menu = self.vars.borrow().mode_menu.clone();
        let Some((chosen, y)) = menu else {
            vars.set_mode_menu_open(false);
            return;
        };
        let shown = self.read_variables(|app| {
            let targets = mode_targets(app);
            let mut modes = Vec::new();
            let mut section = None;
            let collections = variable_mode_choices(app)
                .into_iter()
                .map(|collection| {
                    let id = s_of(&collection.id);
                    // The mode every target sets, `None` where they differ.
                    let current = shared(
                        targets
                            .iter()
                            .map(|target| explicit_mode(app, target, collection)),
                    );
                    if id == chosen {
                        modes.push(VarModeMenuModeData {
                            id: "__auto__".into(),
                            name: auto_mode_label(app, &targets, collection).into(),
                            active: current == Some(None),
                        });
                        modes.extend(collection.modes.iter().map(|mode| VarModeMenuModeData {
                            active: current.as_ref() == Some(&Some(mode.mode_id.clone())),
                            id: s_of(&mode.mode_id).into(),
                            name: s_of(&mode.name).into(),
                        }));
                    }
                    let library = is_library_collection(collection);
                    let heading = if section == Some(library) {
                        ""
                    } else if library {
                        tr("panels", "variableModesFromLibraries", "From libraries")
                    } else {
                        tr("panels", "variableModesInFile", "Created in this file")
                    };
                    let separated = section.is_some_and(|before| before != library);
                    section = Some(library);
                    VarModeMenuColData {
                        heading: heading.into(),
                        separated,
                        id: id.into(),
                        name: s_of(&collection.name).into(),
                    }
                })
                .collect();
            (collections, modes)
        });
        let (collections, modes) = shown.unwrap_or_default();
        vars.set_mode_menu_cols(super::sync(vars.get_mode_menu_cols(), collections));
        vars.set_mode_menu_modes(super::sync(vars.get_mode_menu_modes(), modes));
        vars.set_mode_menu_col(chosen.into());
        vars.set_mode_menu_y(y);
        vars.set_mode_menu_open(true);
    }

    pub(super) fn pick_layer_mode(&mut self, mode: &str) {
        let Some((collection, _)) = self.vars.borrow_mut().mode_menu.take() else {
            return;
        };
        let nodes = self.read_variables(mode_targets).unwrap_or_default();
        let key = js_str(&collection);
        self.edit_variables(|editor, graph| {
            for id in &nodes {
                let mut modes = graph
                    .node(id)
                    .and_then(|node| node.variable_modes.value().cloned())
                    .unwrap_or_default();
                modes.0.retain(|(collection, _)| *collection != key);
                if mode != "__auto__" {
                    modes.0.push((key.clone(), js_str(mode)));
                }
                editor.update_node_with_undo(
                    graph,
                    id,
                    &NodePatch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
                    js_str("Change variable mode"),
                )?;
            }
            editor.refresh_variables(graph, &Scope::Subtrees(nodes.clone()))
        });
        self.refresh_panels(true);
    }
}

fn dialog_items(
    graph: &Graph,
    variable: &Variable,
    target: &str,
) -> (Vec<(String, VarsPickItem)>, String) {
    let (kind, mode) = target.split_once(':').unwrap_or((target, ""));
    let current = match variable.values_by_mode.get(mode) {
        Some(VarValue::Alias(id)) if kind == "value" => s_of(id),
        _ => String::new(),
    };
    let candidates = if kind == "expression" {
        css_reference_candidates(graph, variable)
    } else {
        alias_candidates(graph, variable)
    };
    let rows = candidates
        .iter()
        .map(|candidate| {
            let text = |key: &str| candidate[key].as_str().unwrap_or_default();
            let color = match graph.resolve_variable(&js_str(text("id")), None, None) {
                Some(VarValue::Color(color)) => Some(color),
                _ => None,
            };
            let value = if kind == "expression" {
                text("text").to_owned()
            } else {
                super::formula::value_in_mode(graph, variable, mode, candidate)
            };
            (
                text("collection").to_owned(),
                VarsPickItem {
                    id: text("id").into(),
                    name: text("name").into(),
                    label: format!(
                        "{}{} {value}",
                        if color.is_some() {
                            format!("{} ", native("solidFill"))
                        } else {
                            String::new()
                        },
                        text("name")
                    )
                    .trim_end()
                    .into(),
                    text: value.into(),
                    has_swatch: color.is_some(),
                    swatch: color.as_ref().map(slint_color).unwrap_or_default(),
                    current: text("id") == current,
                    ..VarsPickItem::default()
                },
            )
        })
        .collect();
    (rows, current)
}
