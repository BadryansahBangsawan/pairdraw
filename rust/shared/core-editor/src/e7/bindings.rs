//! `reconcileVariableBindings(graph, scope)` (`scene-graph/src/variables/bindings.ts:384`) and the
//! helpers it reaches that the graph does not own yet: `resolvedValueBindings` and
//! `resolvedRunBindings` (the graph has the numeric, effect and paint ones),
//! `variablesResolvingThrough`, `layersUsingVariables` and `scopeIconFrames`
//! (`editor/icons.ts:176`).

use scene_graph::scene::Graph;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::icons::read_icon;
use scene_graph::scene::instances::has_instance_override;
use scene_graph::scene::variables::text::{js_space, variable_text, variable_truthy};
use scene_graph::scene::variables::{Fallback, VarValue};
use scene_graph::types::{
    CharacterStyleOverrideVariableBindingScales, CharacterStyleOverrideVariableBindingScalesEntry,
    Field, JsString, NodeField, NodePatch, NodeType, SceneNode, Slot, TextBoundVariables,
    TextBoundVariablesEntry, TextLength, TextLengthUnit,
};

use crate::{R, kind, node_id};

/// `BindingScope`: the layers a change can reach.
#[derive(Clone, Debug)]
pub enum Scope {
    Variables(Vec<JsString>),
    Subtrees(Vec<JsString>),
}

/// `variablesResolvingThrough(graph, ids)` (bindings.ts:331): the ids and every variable that
/// aliases one of them, at any depth and in any mode.
fn variables_resolving_through(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
    let mut found: Vec<JsString> = Vec::new();
    for id in ids {
        if !found.contains(id) {
            found.push(id.clone());
        }
    }
    let mut grew = true;
    while grew {
        grew = false;
        for variable in g.vars().variables().values() {
            if found.contains(&variable.id) {
                continue;
            }
            let aliases = variable
                .values_by_mode
                .0
                .iter()
                .any(|(_, value)| value.references().iter().any(|id| found.contains(id)));
            if aliases {
                found.push(variable.id.clone());
                grew = true;
            }
        }
    }
    found
}

/// `boundVariableIds(node)` (bindings.ts:317): the variables a node binds, its own and its
/// characters'.
fn bound_variable_ids(node: &SceneNode) -> Vec<JsString> {
    let mut ids: Vec<JsString> = node
        .bound_variables
        .value()
        .map(|record| record.0.iter().map(|(_, id)| id.clone()).collect())
        .unwrap_or_default();
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            if let Some(bound) = run.style.bound_variables.value() {
                ids.extend(bound.0.iter().filter_map(|entry| match entry {
                    TextBoundVariablesEntry::Fontfamily(Slot::Value(id))
                    | TextBoundVariablesEntry::Fontsize(Slot::Value(id))
                    | TextBoundVariablesEntry::Fontstyle(Slot::Value(id))
                    | TextBoundVariablesEntry::Fontweight(Slot::Value(id))
                    | TextBoundVariablesEntry::Letterspacing(Slot::Value(id))
                    | TextBoundVariablesEntry::Lineheight(Slot::Value(id)) => Some(id.clone()),
                    _ => None,
                }));
            }
        }
    }
    ids
}

/// `layersUsingVariables(graph, ids)` (bindings.ts:360): ids in map order.
fn layers_using_variables(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
    let variables = variables_resolving_through(g, ids);
    g.nodes()
        .filter(|node| {
            bound_variable_ids(node)
                .iter()
                .any(|id| variables.contains(id))
        })
        .map(node_id)
        .collect()
}

/// `scopedNodes(graph, scope)` (bindings.ts:367) for a given scope.
fn scoped_nodes(g: &Graph, scope: &Scope) -> Vec<JsString> {
    match scope {
        Scope::Subtrees(roots) => g.subtree_nodes(roots),
        Scope::Variables(ids) => layers_using_variables(g, ids),
    }
}

/// `scopeIconFrames(graph, scope)` (editor/icons.ts:176), as ids.
pub fn scope_icon_frames(g: &Graph, scope: &Scope) -> Vec<JsString> {
    let is_icon = |node: &SceneNode| kind(node) == "FRAME" && read_icon(node).is_some();
    match scope {
        Scope::Variables(ids) => layers_using_variables(g, ids)
            .into_iter()
            .filter(|id| g.node(id).is_some_and(is_icon))
            .collect(),
        Scope::Subtrees(roots) => {
            let mut frames = Vec::new();
            let mut stack: Vec<(JsString, usize)> = Vec::new();
            // Depth-first in child order, as the recursive `visit` goes.
            for root in roots.iter().rev() {
                stack.push((root.clone(), 0));
            }
            while let Some((id, _)) = stack.pop() {
                let Some(node) = g.node(&id) else { continue };
                if is_icon(node) {
                    frames.push(id.clone());
                }
                for child in crate::child_ids(node).iter().rev() {
                    stack.push((child.clone(), 0));
                }
            }
            frames
        }
    }
}

// --- resolvedValueBindings, resolvedRunBindings -------------------------------------------------

/// `overriddenInInstance(graph, nodeId, field)` (bindings.ts:68).
fn overridden_in_instance(g: &Graph, node: &JsString, field: &str) -> bool {
    let instance = g
        .closest(node, &mut |_, n| Ok(kind(n) == "INSTANCE"))
        .ok()
        .flatten()
        .and_then(|id| g.node(&id));
    match instance {
        Some(instance) => instance
            .instance_overrides
            .value()
            .is_some_and(|state| has_instance_override(state, &node_id(instance), node, field)),
        None => false,
    }
}

fn to_literal(value: &VarValue) -> Option<scene_graph::scene::variables::formula::tree::Literal> {
    value.as_literal()
}

/// `variableFontFamily(value)`: a string, trimmed, when not empty.
fn variable_font_family(value: &VarValue) -> Option<JsString> {
    let VarValue::Str(s) = value else {
        return None;
    };
    let units = &s.0;
    let start = units.iter().position(|u| !js_space(*u))?;
    let end = units
        .iter()
        .rposition(|u| !js_space(*u))
        .map_or(start, |e| e + 1);
    (start < end).then(|| JsString(units[start..end].to_vec()))
}

/// `resolvedValueBindings(graph, node, fallback)` (bindings.ts:223).
fn resolved_value_bindings(g: &Graph, node: &SceneNode, fallback: Fallback) -> NodePatch {
    let id = node_id(node);
    let mut updates = NodePatch::default();
    let Some(bound) = node.bound_variables.value() else {
        return updates;
    };
    let lookup = |field: &str| -> Option<VarValue> {
        let variable = bound.get(field)?;
        if variable.0.is_empty() || overridden_in_instance(g, &id, field) {
            return None;
        }
        g.resolve_variable_for_node(&id, variable, fallback)
    };
    if matches!(node.type_.value(), Some(NodeType::Text)) {
        if let Some(value) = lookup("text")
            && let Some(literal) = to_literal(&value)
            && let Some(text) = variable_text(&literal)
            && node.text.value() != Some(&text)
        {
            updates.put(NodeField::Text(Slot::Value(text)));
        }
        if let Some(value) = lookup("fontFamily")
            && let Some(family) = variable_font_family(&value)
            && node.font_family.value() != Some(&family)
        {
            updates.put(NodeField::Fontfamily(Slot::Value(family)));
        }
    }
    if let Some(value) = lookup("visible")
        && let Some(literal) = to_literal(&value)
        && let Some(visible) = variable_truthy(&literal)
        && node.visible.value() != Some(&visible)
    {
        updates.put(NodeField::Visible(Slot::Value(visible)));
    }
    updates
}

fn text_bound_var<'a>(bound: &'a TextBoundVariables, field: &str) -> Option<&'a JsString> {
    bound.0.iter().rev().find_map(|entry| {
        let slot = match (field, entry) {
            ("fontFamily", TextBoundVariablesEntry::Fontfamily(s))
            | ("fontSize", TextBoundVariablesEntry::Fontsize(s))
            | ("fontStyle", TextBoundVariablesEntry::Fontstyle(s))
            | ("fontWeight", TextBoundVariablesEntry::Fontweight(s))
            | ("letterSpacing", TextBoundVariablesEntry::Letterspacing(s))
            | ("lineHeight", TextBoundVariablesEntry::Lineheight(s)) => s,
            _ => return None,
        };
        match slot {
            Slot::Value(id) if !id.0.is_empty() => Some(id),
            _ => None,
        }
    })
}

fn run_scale(scales: &CharacterStyleOverrideVariableBindingScales, field: &str) -> Option<f64> {
    scales.0.iter().rev().find_map(|entry| {
        let slot = match (field, entry) {
            ("fontSize", CharacterStyleOverrideVariableBindingScalesEntry::Fontsize(s))
            | ("fontWeight", CharacterStyleOverrideVariableBindingScalesEntry::Fontweight(s))
            | (
                "letterSpacing",
                CharacterStyleOverrideVariableBindingScalesEntry::Letterspacing(s),
            )
            | ("lineHeight", CharacterStyleOverrideVariableBindingScalesEntry::Lineheight(s)) => s,
            _ => return None,
        };
        match slot {
            Slot::Value(n) => Some(*n),
            Slot::Undefined => None,
        }
    })
}

/// `resolvedRunBindings(graph, node, fallback)` (bindings.ts:280).
fn resolved_run_bindings(g: &Graph, node: &SceneNode, fallback: Fallback) -> NodePatch {
    let id = node_id(node);
    let Some(runs) = node.style_runs.value() else {
        return NodePatch::default();
    };
    let mut next_runs = Vec::with_capacity(runs.len());
    let mut any_changed = false;
    for run in runs {
        let Some(bound) = run.style.bound_variables.value() else {
            next_runs.push(run.clone());
            continue;
        };
        let mut style = run.style.clone();
        let mut run_changed = false;
        for field in ["fontSize", "fontWeight", "letterSpacing", "lineHeight"] {
            let Some(variable) = text_bound_var(bound, field) else {
                continue;
            };
            let Some(VarValue::Num(value)) = g.resolve_variable_for_node(&id, variable, fallback)
            else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            let scale = style
                .variable_binding_scales
                .value()
                .and_then(|s| run_scale(s, field))
                .or_else(|| {
                    (field != "fontWeight").then(|| {
                        node.variable_binding_scales
                            .value()
                            .and_then(|r| r.get(field))
                            .and_then(|s| match s {
                                Slot::Value(n) => Some(*n),
                                Slot::Undefined => None,
                            })
                            .unwrap_or(1.0)
                    })
                })
                .unwrap_or(1.0);
            let effective = value * scale;
            if !effective.is_finite() {
                continue;
            }
            match field {
                "fontSize" => {
                    if style.font_size.value() != Some(&effective) {
                        style.font_size = Field::Value(effective);
                        run_changed = true;
                    }
                }
                "fontWeight" => {
                    if style.font_weight.value() != Some(&effective) {
                        style.font_weight = Field::Value(effective);
                        run_changed = true;
                    }
                }
                "letterSpacing" => {
                    let next = TextLength {
                        unit: TextLengthUnit::Pixels,
                        value: effective,
                    };
                    if style.letter_spacing.value() != Some(&next) {
                        style.letter_spacing = Field::Value(next);
                        run_changed = true;
                    }
                }
                _ => {
                    let next = Some(TextLength {
                        unit: TextLengthUnit::Pixels,
                        value: effective,
                    });
                    if style.line_height.value() != Some(&next) {
                        style.line_height = Field::Value(next);
                        run_changed = true;
                    }
                }
            }
        }
        if let Some(family_id) = text_bound_var(bound, "fontFamily")
            && let Some(value) = g.resolve_variable_for_node(&id, family_id, fallback)
            && let Some(family) = variable_font_family(&value)
            && style.font_family.value() != Some(&family)
        {
            style.font_family = Field::Value(family);
            run_changed = true;
        }
        if run_changed {
            any_changed = true;
            let mut updated = run.clone();
            updated.style = style;
            next_runs.push(updated);
        } else {
            next_runs.push(run.clone());
        }
    }
    if any_changed {
        NodePatch(vec![NodeField::Styleruns(Slot::Value(next_runs))])
    } else {
        NodePatch::default()
    }
}

/// The families a variable decides for a text layer, on the layer and on its characters
/// (`boundFamilies`, editor/text/bound-fonts.ts:9): whether there are any.
pub fn binds_font_family(node: &SceneNode) -> bool {
    if kind(node) != "TEXT" {
        return false;
    }
    if node
        .bound_variables
        .value()
        .and_then(|r| r.get("fontFamily"))
        .is_some_and(|id| !id.0.is_empty())
    {
        return true;
    }
    node.style_runs.value().is_some_and(|runs| {
        runs.iter().any(|run| {
            let family = run
                .style
                .font_family
                .value()
                .is_some_and(|f| !f.0.is_empty());
            family
                && run
                    .style
                    .bound_variables
                    .value()
                    .is_some_and(|b| text_bound_var(b, "fontFamily").is_some())
        })
    })
}

/// `reconcileVariableBindings(graph, scope)` (bindings.ts:384): the layers whose values changed,
/// in the order they were updated.
pub fn reconcile_variable_bindings(g: &mut Graph, scope: &Scope) -> R<Vec<JsString>> {
    let ids = scoped_nodes(g, scope);
    for id in &ids {
        g.refresh_bound_paints(id)?;
    }
    let mut changed = Vec::new();
    for id in ids {
        let Some(node) = g.node(&id).cloned() else {
            continue;
        };
        let effects = g.resolved_effect_color_bindings(&node);
        let mut numeric_node = node.clone();
        if let Some(list) = &effects {
            numeric_node.effects = Field::Value(list.clone());
        }
        let mut updates = g.resolved_numeric_bindings(&numeric_node, Fallback::Active);
        updates = updates.spread(&resolved_value_bindings(g, &node, Fallback::Active));
        updates = updates.spread(&resolved_run_bindings(g, &node, Fallback::Active));
        if !updates.has("effects")
            && let Some(list) = effects
        {
            updates.put(NodeField::Effects(Slot::Value(list)));
        }
        if updates.0.is_empty() {
            continue;
        }
        g.update_node(&id, updates)?;
        changed.push(id);
    }
    Ok(changed)
}

/// Whether the node an icon frame names has an `iconName` binding its mode resolves: the case
/// `loadBoundIcons` redraws through the icon provider (not ported).
pub fn has_icon_binding(g: &Graph, id: &JsString) -> bool {
    let Some(node) = g.node(id) else {
        return false;
    };
    node.bound_variables
        .value()
        .and_then(|r| r.get("iconName"))
        .is_some_and(|v| !v.0.is_empty())
}
