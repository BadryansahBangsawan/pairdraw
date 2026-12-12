//! `editor/variables.ts`: the editor's variable, collection and mode actions and their undo steps.
//!
//! Each closure of an undo entry is an [`Act`] holding the data the closure captured. As in TS, a
//! change to what variables resolve to re-resolves the layers it reaches (`refreshVariables`),
//! and every other variable change only refreshes the views.

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::scene::variables::{Collection, Fallback, Mode, VarValue, Variable};
use scene_graph::types::{Field, InstanceOverrideState, JsString, NodeField, Record, Slot};

use super::bindings::{self, Scope};
use crate::{Editor, R, node_id, patch};

/// The undo steps' actions.
#[derive(Clone, Debug)]
pub enum Act {
    /// `rename(name)` of a collection, then `requestRefresh`.
    CollectionName(JsString, JsString),
    /// `graph.addCollection(collection)`, then `requestRefresh`.
    AddCollection(Rc<Collection>),
    /// `graph.removeCollection(id)`, then `requestRefresh`.
    DropCollection(JsString),
    /// `graph.removeCollection(id)`, then `refreshVariables(scope)`.
    RemoveCollection(JsString, Rc<Vec<JsString>>),
    /// The undo of a collection's removal.
    RestoreCollection(Rc<RemovedCollection>),
    /// `graph.addVariable(variable)`, then `requestRefresh`.
    AddVariable(Rc<Variable>),
    /// `graph.removeVariable(id)`, then `requestRefresh`.
    DropVariable(JsString),
    /// `graph.removeVariable(id)`, then `refreshVariables({ variables: [id] })`.
    RemoveVariable(JsString),
    /// The undo of a variable's removal.
    RestoreVariable(Rc<RemovedVariable>),
    /// `placeVariables(collectionId, order)`, then `requestRefresh`.
    Order(JsString, Rc<Vec<JsString>>),
    /// The redo of a duplicated variable.
    CopyVariable(Rc<Copied>),
    /// `rename(name)` of a variable, then `requestRefresh`.
    VariableName(JsString, JsString),
    /// `graph.addMode(collectionId, modeId, name, sourceMode)`, then `refreshVariables`.
    AddMode(JsString, JsString, JsString, Option<JsString>),
    /// `graph.removeMode(collectionId, modeId)`, then `refreshVariables`.
    RemoveMode(JsString, JsString),
    /// The undo of a mode's removal.
    RestoreMode(Rc<RemovedMode>),
    /// `graph.renameMode(collectionId, modeId, name)`, then `requestRefresh`.
    ModeName(JsString, JsString, JsString),
    /// `graph.setDefaultMode(collectionId, modeId)`, then `refreshVariables`.
    DefaultMode(JsString, JsString),
    /// The undo of a default mode change.
    RestoreDefault(Rc<Defaults>),
    /// `apply(entry)` of `updateVariableValue`.
    Entry(JsString, JsString, Rc<ModeEntry>),
    /// `apply(fields)` of `updateVariableToken`.
    Token(JsString, Rc<TokenFields>),
    /// `apply(condition)` of `setModeCondition`.
    Condition(JsString, JsString, Option<JsString>),
    /// `apply(name)` of `setModeAttribute`.
    Attribute(JsString, Option<JsString>),
}

/// What removing a collection drops, so undo can put it back (`removeCollection`).
#[derive(Debug)]
pub struct RemovedCollection {
    collection: Collection,
    variables: Vec<Variable>,
    active_mode: Option<JsString>,
    mode_choices: Vec<(JsString, JsString)>,
    bindings: Vec<BindingSnapshot>,
    scope: Vec<JsString>,
}

/// What removing a variable drops (`removeVariable`).
#[derive(Debug)]
pub struct RemovedVariable {
    variable: Variable,
    order: Vec<JsString>,
    bindings: Vec<BindingSnapshot>,
}

/// A duplicated variable and where it sits (`duplicateVariable`).
#[derive(Debug)]
pub struct Copied {
    copy: Variable,
    collection_id: JsString,
    order: Vec<JsString>,
}

/// What removing a mode drops (`removeMode`).
#[derive(Debug)]
pub struct RemovedMode {
    collection_id: JsString,
    mode_id: JsString,
    mode_index: usize,
    saved_mode: Mode,
    was_default: bool,
    values: Vec<(JsString, VarValue)>,
    active_mode: Option<JsString>,
    choices: Vec<(JsString, InstanceOverrideState)>,
}

/// A default mode change's previous state (`setDefaultMode`).
#[derive(Debug)]
pub struct Defaults {
    collection_id: JsString,
    modes: Vec<Mode>,
    default_mode_id: JsString,
}

/// `ModeEntry`: a mode's value with the CSS expression written for it.
#[derive(Debug)]
pub struct ModeEntry {
    value: Option<VarValue>,
    expression: Option<JsValue>,
}

/// The token fields an edit writes: a key set to `undefined` is cleared. `description` is
/// `Some(None)` when it is given as `undefined`, which leaves an empty one.
#[derive(Debug)]
pub struct TokenFields {
    /// `unit`, `expressions`, `scopes`, `codeSyntax`, as given.
    pub fields: Vec<(&'static str, Option<JsValue>)>,
    pub description: Option<Option<JsString>>,
    pub hidden: Option<bool>,
}

/// What removing variables strips from one layer (`bindingSnapshots`).
#[derive(Debug)]
struct BindingSnapshot {
    node_id: JsString,
    bound: Vec<(JsString, JsString)>,
    scales: Vec<(JsString, Slot<f64>)>,
    owners: Vec<(JsString, InstanceOverrideState)>,
}

type Rest = Vec<(JsString, JsValue)>;

fn rest_get<'a>(rest: &'a Rest, key: &str) -> Option<&'a JsValue> {
    rest.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn rest_set(rest: &mut Rest, key: &str, value: JsValue) {
    match rest.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => rest.push((JsString::from(key), value)),
    }
}

fn rest_delete(rest: &mut Rest, key: &str) {
    rest.retain(|(k, _)| k != key);
}

/// A member that is set to a value: `undefined` stands for none.
fn defined(value: Option<&JsValue>) -> Option<JsValue> {
    match value {
        None | Some(JsValue::Undefined) => None,
        Some(v) => Some(v.clone()),
    }
}

fn join_ids(ids: &[JsString]) -> Vec<u16> {
    let mut out = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            out.push(10);
        }
        out.extend_from_slice(&id.0);
    }
    out
}

fn rec_get<'a, T>(record: &'a Record<T>, key: &JsString) -> Option<&'a T> {
    record.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `createInstanceOverrideState()`.
fn empty_overrides() -> InstanceOverrideState {
    InstanceOverrideState {
        descendants: Default::default(),
        self_: Default::default(),
    }
}

fn collection_of<'a>(g: &'a Graph, id: &JsString) -> Option<&'a Collection> {
    g.vars().collections().get(id)
}

fn variable_of<'a>(g: &'a Graph, id: &JsString) -> Option<&'a Variable> {
    g.vars().variables().get(id)
}

/// `isModeAttributeName(name)` (scene-graph types.ts:1563).
fn is_mode_attribute_name(name: &[u16]) -> bool {
    let word = |u: u16| matches!(u, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A | 0x5F);
    name.len() <= 100
        && name
            .first()
            .is_some_and(|u| matches!(*u, 0x41..=0x5A | 0x61..=0x7A | 0x5F))
        && name.iter().skip(1).all(|u| word(*u) || *u == 0x2D)
}

/// `value?.trim() || undefined`.
fn trimmed(value: Option<&JsString>) -> Option<JsString> {
    let units = crate::js_trim(&value?.0);
    (!units.is_empty()).then(|| JsString(units.to_vec()))
}

/// `tokenExpressionForValue(expression, value)` (variables/token.ts:22).
fn expression_for_value(expression: Option<&JsValue>, value: &VarValue) -> Option<JsValue> {
    let JsValue::Object(source) = expression? else {
        return None;
    };
    let mut next = js_value::JsObject::new();
    next.insert(
        "css",
        source.get("css").cloned().unwrap_or(JsValue::Undefined),
    );
    if let VarValue::Num(n) = value {
        next.insert("resolved", JsValue::Number(*n));
    }
    Some(JsValue::Object(next))
}

fn variable_update(g: &mut Graph, id: &JsString, update: impl FnOnce(&mut Variable)) -> R<bool> {
    g.update_variable(id, |v| {
        update(v);
        Ok(())
    })
}

fn collection_update(
    g: &mut Graph,
    id: &JsString,
    update: impl FnOnce(&mut Collection),
) -> R<bool> {
    g.update_variable_collection(id, |c| {
        update(c);
        Ok(())
    })
}

fn run(act: Act) -> Program<crate::Act> {
    Program::Run(crate::Act::E7(super::Act::Variable(act)))
}

impl Editor {
    /// Pushes an undo step the way `ctx.undo.push(entry)` does.
    pub(super) fn push_e7(
        &mut self,
        g: &mut Graph,
        label: &str,
        forward: Act,
        inverse: Act,
        coalesce_key: Option<JsString>,
    ) {
        let entry = self.undo.entry(
            JsString::from(label),
            run(forward),
            run(inverse),
            coalesce_key,
        );
        let marks = self.undo.uses_marks().then(|| g.take_source_marks());
        self.undo.record(entry, marks);
    }

    // --- refreshVariables ------------------------------------------------------------------

    /// `refreshVariables(scope)` (variables.ts:62).
    pub fn refresh_variables(&mut self, g: &mut Graph, scope: &Scope) -> R<()> {
        let changed = self.reconcile_variable_layouts(g, scope)?;
        crate::e6::load_bound_fonts(g, &changed)?;
        self.load_bound_icons(g, scope);
        self.request_render();
        Ok(())
    }

    /// `loadBoundIcons(ctx, scope)` (editor/icons.ts:187), with the driver's `icons` table as the
    /// provider. TS awaits the provider, so the redraw lands in a microtask after the script's
    /// synchronous operations; the frames it would reach are queued for the driver's drain.
    fn load_bound_icons(&mut self, g: &Graph, scope: &Scope) {
        for id in bindings::scope_icon_frames(g, scope) {
            if let Some(node) = g.node(&id)
                && let Some(name) = g.resolved_icon_binding(node, Fallback::Active)
            {
                self.e7.pending_icon_redraws.push((id, name));
            }
        }
    }

    /// The queued `loadBoundIcons` redraws, run where TS's microtask would: each frame whose name
    /// still resolves to the queued one swaps in the provider's icon, as skipping a missing or
    /// pathless icon does; the render request follows whenever anything was queued.
    pub fn drain_icon_redraws(&mut self, g: &mut Graph) {
        let redraws = std::mem::take(&mut self.e7.pending_icon_redraws);
        if redraws.is_empty() {
            return;
        }
        for (id, name) in redraws {
            let unchanged = |g: &Graph| {
                g.node(&id).is_some_and(|node| {
                    g.resolved_icon_binding(node, Fallback::Active).as_deref() == Some(&name)
                })
            };
            if !unchanged(g) {
                continue;
            }
            let Some(icon) = self.e7.icons.get(&JsString(name.encode_utf16().collect())) else {
                continue;
            };
            let icon = icon.clone();
            if !icon.has_paths() || !unchanged(g) {
                continue;
            }
            let _ = super::icon_render::swap_icon(g, &id, &icon);
        }
        self.request_render();
    }

    /// `reconcileVariableLayouts(graph, scope)` (layout/variables.ts:13): the layers whose bound
    /// values changed, each laid out again.
    pub(crate) fn reconcile_variable_layouts(
        &mut self,
        g: &mut Graph,
        scope: &Scope,
    ) -> R<Vec<JsString>> {
        let changed = bindings::reconcile_variable_bindings(g, scope)?;
        for id in &changed {
            crate::layout::compute_layout(&mut self.layout, g, id)?;
            self.run_layout_for_node(g, id)?;
        }
        Ok(changed)
    }

    fn refresh_ids(&mut self, g: &mut Graph, ids: &[JsString]) -> R<()> {
        self.refresh_variables(g, &Scope::Variables(ids.to_vec()))
    }

    /// `collectionScope(collectionId)`: every variable in the collection, now.
    fn collection_scope(g: &Graph, id: &JsString) -> Vec<JsString> {
        collection_of(g, id).map_or_else(Vec::new, |c| c.variable_ids.clone())
    }

    fn refresh_collection(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let scope = Self::collection_scope(g, id);
        self.refresh_ids(g, &scope)
    }

    // --- collections -----------------------------------------------------------------------

    /// `renameCollection(id, newName)` (variables.ts:100).
    pub fn rename_collection(&mut self, g: &mut Graph, id: &JsString, name: &JsString) -> R<()> {
        let Some(previous) = collection_of(g, id).map(|c| c.name.clone()) else {
            return Ok(());
        };
        collection_update(g, id, |c| c.name = name.clone())?;
        self.push_e7(
            g,
            "Rename collection",
            Act::CollectionName(id.clone(), name.clone()),
            Act::CollectionName(id.clone(), previous),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    /// `addCollection(collection)` (variables.ts:122).
    pub fn add_collection(&mut self, g: &mut Graph, collection: Collection) -> R<()> {
        g.add_collection(collection.clone())?;
        let id = collection.id.clone();
        self.push_e7(
            g,
            "Add collection",
            Act::AddCollection(Rc::new(collection)),
            Act::DropCollection(id),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    /// `bindingSnapshots(ids)` (variables.ts:241).
    fn binding_snapshots(g: &Graph, ids: &[JsString]) -> Vec<BindingSnapshot> {
        let mut snapshots = Vec::new();
        for node in g.nodes() {
            let bound: Vec<(JsString, JsString)> = node
                .bound_variables
                .value()
                .map(|r| {
                    r.0.iter()
                        .filter(|(_, id)| ids.contains(id))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            if bound.is_empty() {
                continue;
            }
            let id = node_id(node);
            let scales = node
                .variable_binding_scales
                .value()
                .map(|r| {
                    bound
                        .iter()
                        .filter_map(|(field, _)| {
                            r.0.iter()
                                .find(|(k, _)| k == field)
                                .map(|(_, s)| (field.clone(), s.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut owners: Vec<(JsString, InstanceOverrideState)> = Vec::new();
            let owner = g.variable_binding_owner(&id);
            let nearest = g.find_instance_ancestor(&id);
            for item in owner.into_iter().chain(nearest) {
                let state = g
                    .node(&item)
                    .and_then(|n| n.instance_overrides.value().cloned())
                    .unwrap_or_else(empty_overrides);
                match owners.iter_mut().find(|(k, _)| *k == item) {
                    Some(slot) => slot.1 = state,
                    None => owners.push((item, state)),
                }
            }
            snapshots.push(BindingSnapshot {
                node_id: id,
                bound,
                scales,
                owners,
            });
        }
        snapshots
    }

    /// `restoreBindings(snapshots)` (variables.ts:274).
    fn restore_bindings(g: &mut Graph, snapshots: &[BindingSnapshot]) -> R<()> {
        for snapshot in snapshots {
            for (owner, state) in &snapshot.owners {
                g.update_node(
                    owner,
                    patch(vec![NodeField::Instanceoverrides(Slot::Value(
                        state.clone(),
                    ))]),
                )?;
            }
            let Some(node) = g.node(&snapshot.node_id).cloned() else {
                continue;
            };
            let mut bound = node.bound_variables.value().cloned().unwrap_or_default();
            for (field, id) in &snapshot.bound {
                bound.insert(field.clone(), id.clone());
            }
            let mut scales = node
                .variable_binding_scales
                .value()
                .cloned()
                .unwrap_or_default();
            for (field, scale) in &snapshot.scales {
                scales.insert(field.clone(), scale.clone());
            }
            g.update_node(
                &snapshot.node_id,
                patch(vec![
                    NodeField::Boundvariables(Slot::Value(bound)),
                    NodeField::Variablebindingscales(Slot::Value(scales)),
                ]),
            )?;
        }
        Ok(())
    }

    /// `removeCollection(id)` (variables.ts:135).
    pub fn remove_collection(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(snapshot) = collection_of(g, id).cloned() else {
            return Ok(());
        };
        let scope = snapshot.variable_ids.clone();
        let variables: Vec<Variable> = scope
            .iter()
            .filter_map(|v| variable_of(g, v).cloned())
            .collect();
        let bindings = Self::binding_snapshots(g, &scope);
        let active_mode = g.vars().active_mode().get(id).cloned();
        let mode_choices: Vec<(JsString, JsString)> = g
            .nodes()
            .filter_map(|node| {
                node.variable_modes
                    .value()
                    .and_then(|r| r.0.iter().find(|(k, _)| k == id))
                    .map(|(_, mode)| (node_id(node), mode.clone()))
            })
            .collect();
        g.remove_collection(id)?;
        let removed = Rc::new(RemovedCollection {
            collection: snapshot,
            variables,
            active_mode,
            mode_choices,
            bindings,
            scope: scope.clone(),
        });
        self.push_e7(
            g,
            "Remove collection",
            Act::RemoveCollection(id.clone(), Rc::new(scope.clone())),
            Act::RestoreCollection(removed),
            None,
        );
        self.refresh_ids(g, &scope)
    }

    fn restore_collection(&mut self, g: &mut Graph, removed: &RemovedCollection) -> R<()> {
        let id = removed.collection.id.clone();
        g.add_collection(removed.collection.clone())?;
        for variable in &removed.variables {
            g.add_variable(variable.clone())?;
        }
        if let Some(mode) = &removed.active_mode {
            g.set_active_mode(id.clone(), mode.clone());
        }
        for (node, mode) in &removed.mode_choices {
            let Some(current) = g.node(node) else {
                continue;
            };
            let mut modes = current.variable_modes.value().cloned().unwrap_or_default();
            modes.insert(id.clone(), mode.clone());
            g.update_node(
                node,
                patch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
            )?;
        }
        Self::restore_bindings(g, &removed.bindings)?;
        self.refresh_ids(g, &removed.scope)
    }

    // --- variables -------------------------------------------------------------------------

    /// `addVariable(variable)` (variables.ts:225).
    pub fn add_variable(&mut self, g: &mut Graph, variable: Variable) -> R<()> {
        g.add_variable(variable.clone())?;
        let id = variable.id.clone();
        self.push_e7(
            g,
            "Add variable",
            Act::AddVariable(Rc::new(variable)),
            Act::DropVariable(id),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    /// `removeVariable(id)` (variables.ts:286).
    pub fn remove_variable(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        let Some(snapshot) = variable_of(g, id).cloned() else {
            return Ok(());
        };
        let order = collection_of(g, &snapshot.collection_id)
            .map_or_else(Vec::new, |c| c.variable_ids.clone());
        let bindings = Self::binding_snapshots(g, std::slice::from_ref(id));
        g.remove_variable(id)?;
        self.push_e7(
            g,
            "Remove variable",
            Act::RemoveVariable(id.clone()),
            Act::RestoreVariable(Rc::new(RemovedVariable {
                variable: snapshot,
                order,
                bindings,
            })),
            None,
        );
        self.refresh_ids(g, std::slice::from_ref(id))
    }

    /// `placeVariables(collectionId, order)` (variables.ts:312).
    fn place_variables(g: &mut Graph, collection_id: &JsString, order: &[JsString]) -> R<()> {
        let Some(collection) = collection_of(g, collection_id) else {
            return Ok(());
        };
        let held = collection.variable_ids.clone();
        let placed: Vec<JsString> = order
            .iter()
            .filter(|id| held.contains(id))
            .cloned()
            .collect();
        let rest: Vec<JsString> = held
            .iter()
            .filter(|id| !placed.contains(id))
            .cloned()
            .collect();
        collection_update(g, collection_id, |c| {
            c.variable_ids = placed.into_iter().chain(rest).collect();
        })?;
        Ok(())
    }

    /// `setVariableOrder(collectionId, order)` (variables.ts:324).
    pub fn set_variable_order(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        order: &[JsString],
    ) -> R<()> {
        let Some(previous) = collection_of(g, collection_id).map(|c| c.variable_ids.clone()) else {
            return Ok(());
        };
        let next = order.to_vec();
        Self::place_variables(g, collection_id, &next)?;
        let now = collection_of(g, collection_id).map_or_else(Vec::new, |c| c.variable_ids.clone());
        if join_ids(&previous) == join_ids(&now) {
            return Ok(());
        }
        self.push_e7(
            g,
            "Reorder variables",
            Act::Order(collection_id.clone(), Rc::new(next)),
            Act::Order(collection_id.clone(), Rc::new(previous)),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    /// `duplicateVariable(id, name)` (variables.ts:344).
    pub fn duplicate_variable(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let Some(source) = variable_of(g, id).cloned() else {
            return Ok(None);
        };
        let Some(collection_id) = collection_of(g, &source.collection_id).map(|c| c.id.clone())
        else {
            return Ok(None);
        };
        let created = g.create_variable(
            name.clone(),
            source.type_,
            source.collection_id.clone(),
            None,
        )?;
        let mut copy = source;
        copy.id = created.clone();
        copy.name = name.clone();
        g.add_variable(copy.clone())?;
        let mut order: Vec<JsString> = collection_of(g, &collection_id)
            .map_or_else(Vec::new, |c| c.variable_ids.clone())
            .into_iter()
            .filter(|candidate| *candidate != copy.id)
            .collect();
        let at = order.iter().position(|o| o == id).map_or(0, |i| i + 1);
        order.insert(at, copy.id.clone());
        Self::place_variables(g, &collection_id, &order)?;
        let copied = Rc::new(Copied {
            copy,
            collection_id,
            order,
        });
        let new_id = copied.copy.id.clone();
        self.push_e7(
            g,
            "Duplicate variable",
            Act::CopyVariable(copied),
            Act::DropVariable(new_id.clone()),
            None,
        );
        self.request_refresh();
        Ok(Some(new_id))
    }

    /// `renameVariable(id, newName)` (variables.ts:385).
    pub fn rename_variable(&mut self, g: &mut Graph, id: &JsString, name: &JsString) -> R<()> {
        let Some(previous) = variable_of(g, id).map(|v| v.name.clone()) else {
            return Ok(());
        };
        variable_update(g, id, |v| v.name = name.clone())?;
        self.push_e7(
            g,
            "Rename variable",
            Act::VariableName(id.clone(), name.clone()),
            Act::VariableName(id.clone(), previous),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    // --- modes -----------------------------------------------------------------------------

    /// `addMode(collectionId, name)` (variables.ts:405).
    pub fn add_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        name: Option<&JsString>,
    ) -> R<Option<JsString>> {
        let Some(collection) = collection_of(g, collection_id) else {
            return Ok(None);
        };
        let mode_name = match name {
            Some(n) => n.clone(),
            None => JsString::from(format!("Mode {}", collection.modes.len() + 1).as_str()),
        };
        let Some(mode_id) = g.create_mode(collection_id, mode_name.clone(), None)? else {
            return Ok(None);
        };
        self.push_e7(
            g,
            "Add mode",
            Act::AddMode(collection_id.clone(), mode_id.clone(), mode_name, None),
            Act::RemoveMode(collection_id.clone(), mode_id.clone()),
            None,
        );
        self.refresh_collection(g, collection_id)?;
        Ok(Some(mode_id))
    }

    /// `removeMode(collectionId, modeId)` (variables.ts:424).
    pub fn remove_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
    ) -> R<()> {
        let Some(collection) = collection_of(g, collection_id) else {
            return Ok(());
        };
        if collection.modes.len() <= 1 {
            return Ok(());
        }
        let Some(mode_index) = collection.modes.iter().position(|m| m.mode_id == *mode_id) else {
            return Ok(());
        };
        let saved_mode = collection.modes[mode_index].clone();
        let was_default = collection.default_mode_id == *mode_id;
        let values: Vec<(JsString, VarValue)> = collection
            .variable_ids
            .iter()
            .filter_map(|vid| {
                let variable = variable_of(g, vid)?;
                let value = rec_get(&variable.values_by_mode, mode_id)?;
                (!matches!(value, VarValue::Undefined)).then(|| (vid.clone(), value.clone()))
            })
            .collect();
        let active_mode = g.vars().active_mode().get(collection_id).cloned();
        let choices: Vec<(JsString, InstanceOverrideState)> = g
            .nodes()
            .filter(|node| {
                node.variable_modes
                    .value()
                    .and_then(|r| r.0.iter().find(|(k, _)| k == collection_id))
                    .is_some_and(|(_, m)| m == mode_id)
            })
            .map(|node| {
                (
                    node_id(node),
                    node.instance_overrides
                        .value()
                        .cloned()
                        .unwrap_or_else(empty_overrides),
                )
            })
            .collect();
        g.remove_mode(collection_id, mode_id)?;
        self.push_e7(
            g,
            "Remove mode",
            Act::RemoveMode(collection_id.clone(), mode_id.clone()),
            Act::RestoreMode(Rc::new(RemovedMode {
                collection_id: collection_id.clone(),
                mode_id: mode_id.clone(),
                mode_index,
                saved_mode,
                was_default,
                values,
                active_mode,
                choices,
            })),
            None,
        );
        self.refresh_collection(g, collection_id)
    }

    fn restore_mode(&mut self, g: &mut Graph, removed: &RemovedMode) -> R<()> {
        let (collection_id, mode_id) = (&removed.collection_id, &removed.mode_id);
        g.add_mode(
            collection_id,
            mode_id.clone(),
            removed.saved_mode.name.clone(),
            None,
        )?;
        collection_update(g, collection_id, |c| {
            c.modes.retain(|m| m.mode_id != *mode_id);
            let at = removed.mode_index.min(c.modes.len());
            c.modes.insert(at, removed.saved_mode.clone());
        })?;
        for (variable, value) in &removed.values {
            variable_update(g, variable, |v| {
                v.values_by_mode.insert(mode_id.clone(), value.clone());
            })?;
        }
        if removed.was_default {
            g.set_default_mode(collection_id, mode_id)?;
        }
        if let Some(active) = &removed.active_mode {
            g.set_active_mode(collection_id.clone(), active.clone());
        }
        for (node, overrides) in &removed.choices {
            let Some(current) = g.node(node) else {
                continue;
            };
            let mut modes = current.variable_modes.value().cloned().unwrap_or_default();
            modes.insert(collection_id.clone(), mode_id.clone());
            g.update_node(
                node,
                patch(vec![
                    NodeField::Variablemodes(Slot::Value(modes)),
                    NodeField::Instanceoverrides(Slot::Value(overrides.clone())),
                ]),
            )?;
        }
        self.refresh_collection(g, collection_id)
    }

    /// `renameMode(collectionId, modeId, newName)` (variables.ts:489).
    pub fn rename_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
        name: &JsString,
    ) -> R<()> {
        let Some(mode) = collection_of(g, collection_id)
            .and_then(|c| c.modes.iter().find(|m| m.mode_id == *mode_id))
        else {
            return Ok(());
        };
        let previous = mode.name.clone();
        g.rename_mode(collection_id, mode_id, name.clone())?;
        self.push_e7(
            g,
            "Rename mode",
            Act::ModeName(collection_id.clone(), mode_id.clone(), name.clone()),
            Act::ModeName(collection_id.clone(), mode_id.clone(), previous),
            None,
        );
        self.request_refresh();
        Ok(())
    }

    /// `setDefaultMode(collectionId, modeId)` (variables.ts:508).
    pub fn set_default_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
    ) -> R<()> {
        let Some(collection) = collection_of(g, collection_id) else {
            return Ok(());
        };
        let previous = Rc::new(Defaults {
            collection_id: collection_id.clone(),
            modes: collection.modes.clone(),
            default_mode_id: collection.default_mode_id.clone(),
        });
        g.set_default_mode(collection_id, mode_id)?;
        self.push_e7(
            g,
            "Set default mode",
            Act::DefaultMode(collection_id.clone(), mode_id.clone()),
            Act::RestoreDefault(previous),
            None,
        );
        self.refresh_collection(g, collection_id)
    }

    /// `duplicateMode(collectionId, sourceModeId)` (variables.ts:531).
    pub fn duplicate_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        source: &JsString,
    ) -> R<Option<JsString>> {
        let Some(source_mode) = collection_of(g, collection_id)
            .and_then(|c| c.modes.iter().find(|m| m.mode_id == *source))
        else {
            return Ok(None);
        };
        let mut name = source_mode.name.0.clone();
        name.extend(" copy".encode_utf16());
        let name = JsString(name);
        let Some(mode_id) = g.create_mode(collection_id, name.clone(), Some(source.clone()))?
        else {
            return Ok(None);
        };
        self.push_e7(
            g,
            "Duplicate mode",
            Act::AddMode(
                collection_id.clone(),
                mode_id.clone(),
                name,
                Some(source.clone()),
            ),
            Act::RemoveMode(collection_id.clone(), mode_id.clone()),
            None,
        );
        self.refresh_collection(g, collection_id)?;
        Ok(Some(mode_id))
    }

    /// `setActiveMode(collectionId, modeId)` (variables.ts:552).
    pub fn set_active_mode(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
    ) -> R<()> {
        g.set_active_mode(collection_id.clone(), mode_id.clone());
        self.refresh_collection(g, collection_id)
    }

    // --- values and token fields -----------------------------------------------------------

    /// `apply(entry)` of `updateVariableValue`: `setModeEntry`, then `refreshVariables`.
    fn apply_entry(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        mode_id: &JsString,
        entry: &ModeEntry,
    ) -> R<()> {
        variable_update(g, id, |target| {
            target.values_by_mode.0.retain(|(k, _)| k != mode_id);
            if let Some(value) = &entry.value {
                target.values_by_mode.insert(mode_id.clone(), value.clone());
            }
            let mut expressions = match rest_get(&target.rest, "expressions") {
                Some(JsValue::Object(object)) => {
                    let mut kept = object.clone();
                    kept.remove(&mode_id.0);
                    kept
                }
                _ => js_value::JsObject::new(),
            };
            if let Some(expression) = &entry.expression {
                expressions.insert(&mode_id.0, expression.clone());
            }
            if expressions.is_empty() {
                rest_delete(&mut target.rest, "expressions");
            } else {
                rest_set(
                    &mut target.rest,
                    "expressions",
                    JsValue::Object(expressions),
                );
            }
        })?;
        self.refresh_ids(g, std::slice::from_ref(id))
    }

    /// `updateVariableValue(id, modeId, value, coalesceKey)` (variables.ts:560).
    pub fn update_variable_value(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        mode_id: &JsString,
        value: VarValue,
        coalesce_key: Option<JsString>,
    ) -> R<()> {
        let Some(variable) = variable_of(g, id) else {
            return Ok(());
        };
        let previous = ModeEntry {
            value: rec_get(&variable.values_by_mode, mode_id).cloned(),
            expression: match rest_get(&variable.rest, "expressions") {
                Some(JsValue::Object(object)) => defined(object.get(&mode_id.0)),
                _ => None,
            },
        };
        let next = ModeEntry {
            expression: expression_for_value(previous.expression.as_ref(), &value),
            value: Some(value),
        };
        self.apply_entry(g, id, mode_id, &next)?;
        self.push_e7(
            g,
            "Update variable value",
            Act::Entry(id.clone(), mode_id.clone(), Rc::new(next)),
            Act::Entry(id.clone(), mode_id.clone(), Rc::new(previous)),
            coalesce_key,
        );
        Ok(())
    }

    /// `apply(values)` of `updateVariableToken`.
    fn apply_token(&mut self, g: &mut Graph, id: &JsString, values: &TokenFields) -> R<()> {
        let written = variable_update(g, id, |target| {
            for (key, value) in &values.fields {
                match value {
                    None => rest_delete(&mut target.rest, key),
                    Some(v) => rest_set(&mut target.rest, key, v.clone()),
                }
            }
            if let Some(hidden) = values.hidden {
                target.hidden_from_publishing = hidden;
            }
            if let Some(description) = &values.description {
                target.description = description.clone().unwrap_or_default();
            }
        })?;
        if written {
            self.request_refresh();
        }
        Ok(())
    }

    /// `updateVariableToken(id, patch)` (variables.ts:582).
    pub fn update_variable_token(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        next: TokenFields,
    ) -> R<()> {
        let Some(variable) = variable_of(g, id) else {
            return Ok(());
        };
        let previous = TokenFields {
            fields: ["unit", "expressions", "scopes", "codeSyntax"]
                .into_iter()
                .map(|key| (key, defined(rest_get(&variable.rest, key))))
                .collect(),
            description: Some(Some(variable.description.clone())),
            hidden: Some(variable.hidden_from_publishing),
        };
        self.apply_token(g, id, &next)?;
        self.push_e7(
            g,
            "Update variable token",
            Act::Token(id.clone(), Rc::new(next)),
            Act::Token(id.clone(), Rc::new(previous)),
            None,
        );
        Ok(())
    }

    /// `setModeCondition(collectionId, modeId, condition)` (variables.ts:611).
    pub fn set_mode_condition(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
        condition: Option<&JsString>,
    ) -> R<()> {
        let Some(mode) = collection_of(g, collection_id)
            .and_then(|c| c.modes.iter().find(|m| m.mode_id == *mode_id))
        else {
            return Ok(());
        };
        let previous = mode.condition.value().cloned();
        let next = trimmed(condition);
        if next == previous {
            return Ok(());
        }
        self.apply_condition(g, collection_id, mode_id, &next)?;
        self.push_e7(
            g,
            "Set mode condition",
            Act::Condition(collection_id.clone(), mode_id.clone(), next),
            Act::Condition(collection_id.clone(), mode_id.clone(), previous),
            None,
        );
        Ok(())
    }

    fn apply_condition(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        mode_id: &JsString,
        value: &Option<JsString>,
    ) -> R<()> {
        collection_update(g, collection_id, |c| {
            if let Some(target) = c.modes.iter_mut().find(|m| m.mode_id == *mode_id) {
                target.condition = match value {
                    Some(v) => Field::Value(v.clone()),
                    None => Field::Undefined,
                };
            }
        })?;
        self.request_refresh();
        Ok(())
    }

    /// `setModeAttribute(collectionId, name)` (variables.ts:643).
    pub fn set_mode_attribute(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        name: Option<&JsString>,
    ) -> R<()> {
        let Some(collection) = collection_of(g, collection_id) else {
            return Ok(());
        };
        let previous = match rest_get(&collection.rest, "modeAttribute") {
            Some(JsValue::String(s)) => Some(JsString(s.clone())),
            _ => None,
        };
        let next = trimmed(name);
        if next == previous || next.as_ref().is_some_and(|n| !is_mode_attribute_name(&n.0)) {
            return Ok(());
        }
        self.apply_attribute(g, collection_id, &next)?;
        self.push_e7(
            g,
            "Set mode attribute",
            Act::Attribute(collection_id.clone(), next),
            Act::Attribute(collection_id.clone(), previous),
            None,
        );
        Ok(())
    }

    fn apply_attribute(
        &mut self,
        g: &mut Graph,
        collection_id: &JsString,
        value: &Option<JsString>,
    ) -> R<()> {
        collection_update(g, collection_id, |c| {
            let stored = match value {
                Some(v) => JsValue::String(v.0.clone()),
                None => JsValue::Undefined,
            };
            rest_set(&mut c.rest, "modeAttribute", stored);
        })?;
        self.request_refresh();
        Ok(())
    }

    // --- readouts --------------------------------------------------------------------------

    /// `[getCollectionCount(), getVariableCount()]`.
    pub fn variable_counts(g: &Graph) -> (usize, usize) {
        (g.live_collections().len(), g.live_variables().len())
    }

    // --- the undo steps' actions -------------------------------------------------------------

    pub(super) fn run_variable_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::CollectionName(id, name) => {
                collection_update(g, id, |c| c.name = name.clone())?;
                self.request_refresh();
            }
            Act::AddCollection(collection) => {
                g.add_collection((**collection).clone())?;
                self.request_refresh();
            }
            Act::DropCollection(id) => {
                g.remove_collection(id)?;
                self.request_refresh();
            }
            Act::RemoveCollection(id, scope) => {
                g.remove_collection(id)?;
                self.refresh_ids(g, scope)?;
            }
            Act::RestoreCollection(removed) => self.restore_collection(g, removed)?,
            Act::AddVariable(variable) => {
                g.add_variable((**variable).clone())?;
                self.request_refresh();
            }
            Act::DropVariable(id) => {
                g.remove_variable(id)?;
                self.request_refresh();
            }
            Act::RemoveVariable(id) => {
                g.remove_variable(id)?;
                self.refresh_ids(g, std::slice::from_ref(id))?;
            }
            Act::RestoreVariable(removed) => {
                g.add_variable(removed.variable.clone())?;
                Self::place_variables(g, &removed.variable.collection_id, &removed.order)?;
                Self::restore_bindings(g, &removed.bindings)?;
                self.refresh_ids(g, std::slice::from_ref(&removed.variable.id))?;
            }
            Act::Order(collection_id, order) => {
                Self::place_variables(g, collection_id, order)?;
                self.request_refresh();
            }
            Act::CopyVariable(copied) => {
                g.add_variable(copied.copy.clone())?;
                Self::place_variables(g, &copied.collection_id, &copied.order)?;
                self.request_refresh();
            }
            Act::VariableName(id, name) => {
                variable_update(g, id, |v| v.name = name.clone())?;
                self.request_refresh();
            }
            Act::AddMode(collection_id, mode_id, name, source) => {
                g.add_mode(collection_id, mode_id.clone(), name.clone(), source.clone())?;
                self.refresh_collection(g, collection_id)?;
            }
            Act::RemoveMode(collection_id, mode_id) => {
                g.remove_mode(collection_id, mode_id)?;
                self.refresh_collection(g, collection_id)?;
            }
            Act::RestoreMode(removed) => self.restore_mode(g, removed)?,
            Act::ModeName(collection_id, mode_id, name) => {
                g.rename_mode(collection_id, mode_id, name.clone())?;
                self.request_refresh();
            }
            Act::DefaultMode(collection_id, mode_id) => {
                g.set_default_mode(collection_id, mode_id)?;
                self.refresh_collection(g, collection_id)?;
            }
            Act::RestoreDefault(previous) => {
                collection_update(g, &previous.collection_id, |c| {
                    c.modes = previous.modes.clone();
                    c.default_mode_id = previous.default_mode_id.clone();
                })?;
                self.refresh_collection(g, &previous.collection_id)?;
            }
            Act::Entry(id, mode_id, entry) => self.apply_entry(g, id, mode_id, entry)?,
            Act::Token(id, fields) => self.apply_token(g, id, fields)?,
            Act::Condition(collection_id, mode_id, value) => {
                self.apply_condition(g, collection_id, mode_id, value)?;
            }
            Act::Attribute(collection_id, value) => {
                self.apply_attribute(g, collection_id, value)?;
            }
        }
        Ok(())
    }
}
