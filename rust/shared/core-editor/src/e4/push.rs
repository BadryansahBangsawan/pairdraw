//! `components/instances.ts` (push) and the push half of `figma-api/overrides.ts`: Figma's Push
//! changes to main component.

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{get, holds_undefined};
use scene_graph::types::{JsString, NodeField, Record, SceneNode, Slot};

use super::figma::component_layer;
use super::overrides::{empty_state, state_of, without_edits};
use crate::{Editor, R, child_ids, kind, node_id, patch, truthy_parent};

/// `getNodeEditCapability(graph, id).editable`: no layer from here up belongs to a library.
fn main_component_editable(g: &Graph, id: &JsString) -> bool {
    let mut current = g.node(id);
    let mut steps = 0;
    while let Some(node) = current {
        if let Some(Some(source)) = node.library_source.value()
            && source.read_only
            && !source.identity.library_id.0.is_empty()
        {
            return false;
        }
        steps += 1;
        if steps > g.nodes().count() {
            break;
        }
        current = truthy_parent(node).and_then(|p| g.node(p));
    }
    true
}

/// `instancesDeepestFirst(graph, root)`.
fn instances_deepest_first(g: &Graph, root: &JsString) -> Vec<JsString> {
    fn visit(g: &Graph, id: &JsString, out: &mut Vec<JsString>) {
        let Some(node) = g.node(id) else { return };
        for child in child_ids(node) {
            visit(g, child, out);
        }
        if kind(node) == "INSTANCE" {
            out.push(id.clone());
        }
    }
    let mut out = Vec::new();
    visit(g, root, &mut out);
    out
}

/// `pushableMainComponent(graph, instance, canEditMain)`.
fn pushable_main_component(g: &Graph, instance: &JsString) -> Option<JsString> {
    let mut component = g
        .node(instance)
        .and_then(|n| n.component_id.value().cloned().flatten())
        .and_then(|c| g.node(&c));
    while let Some(c) = component
        && kind(c) == "INSTANCE"
        && let Some(next) = c
            .component_id
            .value()
            .cloned()
            .flatten()
            .filter(|n| !n.0.is_empty())
    {
        component = g.node(&next);
    }
    let component = component?;
    if kind(component) != "COMPONENT" {
        return None;
    }
    let id = node_id(component);
    main_component_editable(g, &id).then_some(id)
}

fn has_edits(g: &Graph, id: &JsString) -> bool {
    let state = state_of(g, id);
    !state.self_.is_empty() || !state.descendants.is_empty()
}

/// `pushBoundTextDefault(graph, target, text)`: a text layer bound to a text property shows the
/// property's default on the main component, so the default moves with the pushed text.
fn push_bound_text_default(g: &mut Graph, target: &SceneNode, text: &JsString) -> R<bool> {
    let property = target
        .component_property_references
        .value()
        .and_then(|refs| refs.iter().find(|r| r.field.as_str() == "TEXT"))
        .map(|r| r.property_id.clone());
    let Some(property) = property else {
        return Ok(false);
    };
    let start = truthy_parent(target)
        .cloned()
        .unwrap_or_else(|| node_id(target));
    let owner = g.closest(&start, &mut |_, node| {
        Ok(matches!(kind(node), "COMPONENT" | "COMPONENT_SET")
            && node
                .component_property_definitions
                .value()
                .is_some_and(|defs| defs.iter().any(|d| d.id == property)))
    })?;
    let Some(owner) = owner else {
        return Ok(false);
    };
    let definitions = g
        .node(&owner)
        .and_then(|n| n.component_property_definitions.value().cloned())
        .unwrap_or_default();
    let Some(definition) = definitions.iter().find(|d| d.id == property) else {
        return Ok(false);
    };
    if definition.default_value != *text {
        let next = definitions
            .iter()
            .cloned()
            .map(|mut d| {
                if d.id == property {
                    d.default_value = text.clone();
                }
                d
            })
            .collect();
        g.update_node(
            &owner,
            patch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
                next,
            ))]),
        )?;
    }
    // Every other definition layer the property drives follows; a nested instance's copies
    // belong to their own component and are left to sync.
    fn visit(g: &mut Graph, id: &JsString, property: &JsString, text: &JsString) -> R<()> {
        let children = g
            .node(id)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for child in children {
            let Some(node) = g.node(&child).cloned() else {
                continue;
            };
            if kind(&node) == "INSTANCE" {
                continue;
            }
            if kind(&node) == "TEXT"
                && node
                    .component_property_references
                    .value()
                    .is_some_and(|refs| {
                        refs.iter()
                            .any(|r| r.property_id == *property && r.field.as_str() == "TEXT")
                    })
            {
                g.update_node(
                    &child,
                    patch(vec![NodeField::Text(Slot::Value(text.clone()))]),
                )?;
            }
            visit(g, &child, property, text)?;
        }
        Ok(())
    }
    visit(g, &owner, &property, text)?;
    Ok(true)
}

/// `pushOverrideField(graph, target, source, field)`: returns whether the field was a text pushed
/// into a component property's default.
fn push_override_field(
    g: &mut Graph,
    target: &JsString,
    source: &JsString,
    field: &JsString,
) -> R<bool> {
    let name = String::from_utf16_lossy(&field.0);
    if name == "sourceComponentId" || name == "replacedLayer" {
        return Ok(false);
    }
    if name.starts_with("componentPropertyAssignments/") {
        return Ok(false);
    }
    let (Some(target_node), Some(source_node)) = (g.node(target).cloned(), g.node(source).cloned())
    else {
        return Ok(false);
    };
    if let Some(collection) = name.strip_prefix("variableModes/") {
        let key = JsString::from(collection);
        let mut modes: Record<JsString> = target_node
            .variable_modes
            .value()
            .cloned()
            .unwrap_or_default();
        let given = source_node
            .variable_modes
            .value()
            .and_then(|m| m.0.iter().find(|(k, _)| *k == key))
            .map(|(_, v)| v.clone());
        match given {
            Some(value) => modes.insert(key, value),
            None => modes.0.retain(|(k, _)| *k != key),
        }
        g.update_node(
            target,
            patch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
        )?;
        return Ok(false);
    }
    if let Some(binding) = name.strip_prefix("boundVariables/") {
        let key = JsString::from(binding);
        let mut bindings: Record<JsString> = target_node
            .bound_variables
            .value()
            .cloned()
            .unwrap_or_default();
        let given = source_node
            .bound_variables
            .value()
            .and_then(|m| m.0.iter().find(|(k, _)| *k == key))
            .map(|(_, v)| v.clone());
        match given {
            Some(value) => bindings.insert(key, value),
            None => bindings.0.retain(|(k, _)| *k != key),
        }
        g.update_node(
            target,
            patch(vec![NodeField::Boundvariables(Slot::Value(bindings))]),
        )?;
        return Ok(false);
    }
    let Some(value) = get(&source_node, &name).filter(|f| !holds_undefined(f)) else {
        return Ok(false);
    };
    let defaulted = match (&name[..], &value) {
        ("text", NodeField::Text(Slot::Value(text))) => {
            push_bound_text_default(g, &target_node, text)?
        }
        _ => false,
    };
    g.update_node(target, patch(vec![value]))?;
    Ok(defaulted)
}

/// `followingComponents(graph, components)`: the pushed mains and every component holding an
/// instance of one, deepest first.
fn following_components(g: &Graph, components: &[JsString]) -> R<Vec<JsString>> {
    fn visit(g: &Graph, id: &JsString, order: &mut Vec<JsString>) -> R<()> {
        if order.contains(id) {
            return Ok(());
        }
        order.push(id.clone());
        for instance in g.get_instances(id) {
            let holder = g
                .node(&instance)
                .and_then(truthy_parent)
                .map(|p| g.closest(p, &mut |_, n| Ok(kind(n) == "COMPONENT")))
                .transpose()?
                .flatten();
            if let Some(holder) = holder {
                visit(g, &holder, order)?;
            }
        }
        Ok(())
    }
    let mut order = Vec::new();
    for id in components {
        visit(g, id, &mut order)?;
    }
    Ok(order)
}

impl Editor {
    /// `canPushInstanceOverrides(id)` (instances.ts:249).
    pub fn can_push_instance_overrides(&self, g: &Graph, id: &JsString) -> bool {
        if !g.node(id).is_some_and(|n| kind(n) == "INSTANCE") {
            return false;
        }
        let mut found = false;
        for instance in instances_deepest_first(g, id) {
            if !has_edits(g, &instance) {
                continue;
            }
            if pushable_main_component(g, &instance).is_none() {
                return false;
            }
            found = true;
        }
        found
    }

    /// `pushInstanceOverridesFromSelection(id)` (instances.ts:257).
    pub fn push_instance_overrides(&mut self, g: &mut Graph, id: &JsString) -> R<bool> {
        if !self.can_push_instance_overrides(g, id) {
            return Ok(false);
        }
        self.record_edit(g, "Push changes to main component", false, false, |_, g| {
            push_in_graph(g, id)
        })
    }
}

/// `pushInstanceOverrides(graph, root, canEditMain)`.
fn push_in_graph(g: &mut Graph, root: &JsString) -> R<bool> {
    let instances: Vec<JsString> = instances_deepest_first(g, root)
        .into_iter()
        .filter(|i| has_edits(g, i))
        .collect();
    let mut components: Vec<JsString> = Vec::new();
    let mut defaulted: Vec<JsString> = Vec::new();
    for instance in &instances {
        let Some(main) = pushable_main_component(g, instance) else {
            return Ok(false);
        };
        if !components.contains(&main) {
            components.push(main.clone());
        }
        let state = state_of(g, instance);
        for (field, _) in &state.self_ {
            push_override_field(g, &main, instance, field)?;
        }
        for (node, fields) in &state.descendants {
            let Some(layer) = g.node(node).cloned() else {
                continue;
            };
            let owner = truthy_parent(&layer)
                .and_then(|p| g.find_instance_ancestor(p))
                .and_then(|o| g.node(&o).cloned());
            let Some(target) = component_layer(g, &layer, owner.as_ref()).map(node_id) else {
                continue;
            };
            for (field, _) in fields {
                if push_override_field(g, &target, node, field)? && !defaulted.contains(node) {
                    defaulted.push(node.clone());
                }
            }
        }
    }
    for instance in &instances {
        // `clearedAfterPush`: the state but what properties set, and a pushed default text.
        let mut cleared = without_edits(g, &state_of(g, instance));
        for node in &defaulted {
            if let Some(entry) = cleared.descendants.iter_mut().find(|(k, _)| k == node) {
                entry.1.retain(|(field, _)| *field != *"text");
                if entry.1.is_empty() {
                    cleared.descendants.retain(|(k, _)| k != node);
                }
            }
        }
        g.update_node(
            instance,
            patch(vec![NodeField::Instanceoverrides(Slot::Value(cleared))]),
        )?;
    }
    let order = following_components(g, &components)?;
    g.sync_instances_together(&order)?;
    let _ = empty_state;
    Ok(true)
}
