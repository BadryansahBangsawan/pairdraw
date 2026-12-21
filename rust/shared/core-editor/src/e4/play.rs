//! `play/islands.ts`: the layers a previewing canvas runs as live islands. (`play/states.ts`
//! builds its private page-context graph through `e9::subgraph::extract_page_context`.)

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::{child_ids, kind, node_id};

fn contains_control(g: &Graph, node: &SceneNode) -> bool {
    if g.has_behaviour(node) {
        return true;
    }
    child_ids(node)
        .iter()
        .filter_map(|c| g.node(c))
        .any(|child| contains_control(g, child))
}

/// `playIslandRoots(graph, pageId)`.
pub fn play_island_roots(g: &Graph, page: &JsString) -> Vec<JsString> {
    let Some(page) = g.node(page) else {
        return Vec::new();
    };
    child_ids(page)
        .iter()
        .filter_map(|c| g.node(c))
        .filter(|n| {
            n.visible.value().copied() == Some(true)
                && !matches!(kind(n), "COMPONENT" | "COMPONENT_SET")
        })
        .filter(|n| contains_control(g, n))
        .map(node_id)
        .collect()
}

// --- `play/states.ts` (`resolvePlayState`): a private page-context graph with instances shown in
// the states a prototype flow names, laid out again. The document is untouched.

use js_json::Json;
use scene_graph::types::{Field, NodeField, Record, Slot};
use sg_script::read::invalid;

use crate::{R, patch};

/// `InstanceState` of `play/states.ts:12`.
#[derive(Clone, Debug, Default)]
pub struct InstanceState {
    /// Variant values by property name the instance must show.
    pub variants: Vec<(JsString, JsString)>,
    /// Variant values shown together with `variants` where a variant allows.
    pub prefer: Vec<(JsString, JsString)>,
    /// Component property values by property id.
    pub properties: Vec<(JsString, JsString)>,
    /// Layers, by path below the island root, shown even where the design hides them.
    pub reveal: Vec<JsString>,
}

/// One state of the driver's `states` object.
pub fn read_state(state: &Json) -> R<InstanceState> {
    Ok(InstanceState {
        variants: string_entries(state, "variants")?,
        prefer: string_entries(state, "prefer")?,
        properties: string_entries(state, "properties")?,
        reveal: match state.get("reveal") {
            None => Vec::new(),
            Some(Json::Arr(items)) => items
                .iter()
                .map(|item| match item {
                    Json::Str(units) => Ok(JsString(units.clone())),
                    _ => Err(invalid("\"reveal\" is not a list of paths")),
                })
                .collect::<R<_>>()?,
            Some(_) => return Err(invalid("\"reveal\" is not a list of paths")),
        },
    })
}

fn string_entries(state: &Json, key: &str) -> R<Vec<(JsString, JsString)>> {
    let Some(value) = state.get(key) else {
        return Ok(Vec::new());
    };
    let Json::Obj(entries) = value else {
        return Err(invalid(format!("\"{key}\" is not an object")));
    };
    entries
        .iter()
        .map(|(name, value)| match value {
            Json::Str(units) => Ok((JsString(name.clone()), JsString(units.clone()))),
            _ => Err(invalid(format!("\"{key}\" is not an object of strings"))),
        })
        .collect()
}

fn record(node: &SceneNode) -> Record<JsString> {
    node.component_property_values
        .value()
        .cloned()
        .unwrap_or_default()
}

fn value_of<'a>(values: &'a Record<JsString>, key: &JsString) -> Option<&'a JsString> {
    values.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `findPageId(source, nodeId)` (io/subgraph.ts:238).
fn find_page_id(g: &Graph, id: &JsString) -> Option<JsString> {
    let mut current = g.node(id).cloned();
    while let Some(node) = current {
        let Some(parent) = node.parent_id.value().cloned().flatten() else {
            return (kind(&node) == "CANVAS").then(|| node_id(&node));
        };
        let parent_node = g.node(&parent)?;
        if kind(parent_node) == "CANVAS" {
            return Some(parent.clone());
        }
        current = Some(parent_node.clone());
    }
    None
}

/// `variantFor(graph, instance, required, prefer)` (states.ts:26).
fn variant_for(
    g: &Graph,
    instance: &SceneNode,
    required: &[(JsString, JsString)],
    prefer: &[(JsString, JsString)],
) -> Option<SceneNode> {
    let mut current = instance
        .component_id
        .value()
        .cloned()
        .flatten()
        .and_then(|id| g.node(&id).cloned());
    while let Some(node) = current.as_ref() {
        if kind(node) != "INSTANCE" {
            break;
        }
        match node.component_id.value().cloned().flatten() {
            Some(id) => current = g.node(&id).cloned(),
            None => break,
        }
    }
    let current = current?;
    let set = current
        .parent_id
        .value()
        .cloned()
        .flatten()
        .and_then(|id| g.node(&id).cloned());
    if kind(&current) != "COMPONENT" || !set.as_ref().is_some_and(|s| kind(s) == "COMPONENT_SET") {
        return None;
    }
    let values = record(&current);
    let variants: Vec<SceneNode> = set
        .as_ref()
        .map(|set| {
            child_ids(set)
                .iter()
                .filter_map(|id| g.node(id))
                .filter(|variant| kind(variant) == "COMPONENT")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let showing = |wanted: &[(JsString, JsString)]| {
        let values = wanted.to_vec();
        move |variant: &SceneNode| {
            let found = record(variant);
            values
                .iter()
                .all(|(key, value)| value_of(&found, key) == Some(value))
        }
    };
    let kept = |variant: &SceneNode| {
        let found = record(variant);
        values
            .0
            .iter()
            .filter(|(key, value)| value_of(&found, key) == Some(value))
            .count()
    };
    let best = |candidates: Vec<&SceneNode>| -> Option<SceneNode> {
        let mut found: Option<&SceneNode> = None;
        for variant in candidates {
            found = match found {
                None => Some(variant),
                Some(previous) if kept(variant) > kept(previous) => Some(variant),
                Some(previous) => Some(previous),
            };
        }
        found.cloned()
    };
    let mut merged: Vec<(JsString, JsString)> = required.to_vec();
    for (key, value) in prefer {
        match merged.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value.clone(),
            None => merged.push((key.clone(), value.clone())),
        }
    }
    let both: Vec<&SceneNode> = variants.iter().filter(|v| showing(&merged)(v)).collect();
    best(both).or_else(|| {
        let only: Vec<&SceneNode> = variants.iter().filter(|v| showing(required)(v)).collect();
        best(only)
    })
}

/// `reflow(graph, nodeId)` (states.ts:58): no ancestor keeps a `.fig` file's laid-out geometry.
pub fn reflow(g: &mut Graph, id: &JsString) -> R<()> {
    let mut current = g.node(id).cloned();
    while let Some(node) = current {
        if matches!(node.derived_layout, Field::Value(Some(_))) {
            g.update_node(
                &node_id(&node),
                patch(vec![NodeField::Derivedlayout(Slot::Value(None))]),
            )?;
        }
        current = node
            .parent_id
            .value()
            .cloned()
            .flatten()
            .and_then(|parent| g.node(&parent).cloned());
    }
    Ok(())
}

fn apply_state(
    g: &mut Graph,
    root_id: &JsString,
    instance: &SceneNode,
    state: &InstanceState,
) -> R<()> {
    let id = node_id(instance);
    if (!state.variants.is_empty() || !state.prefer.is_empty())
        && let Some(variant) = variant_for(g, instance, &state.variants, &state.prefer)
    {
        let component = node_id(&variant);
        if instance.component_id.value().cloned().flatten().as_ref() != Some(&component) {
            g.swap_instance_component(&id, &component, true, false)?;
            reflow(g, &id)?;
        }
    }
    for (property, value) in &state.properties {
        let Some(instance) = g.node(&id).cloned() else {
            continue;
        };
        let Some(definition) = g
            .component_property_definitions(&instance)
            .into_iter()
            .find(|definition| definition.id == *property)
        else {
            continue;
        };
        g.apply_component_property_value(&id, &definition, value)?;
        reflow(g, &id)?;
    }
    for path in &state.reveal {
        let Some(layer) = g.find_layer_by_path(root_id, path)? else {
            continue;
        };
        let hidden = g
            .node(&layer)
            .is_some_and(|node| matches!(node.visible, Field::Value(false)));
        if hidden {
            g.update_node(&layer, patch(vec![NodeField::Visible(Slot::Value(true))]))?;
            reflow(g, &layer)?;
        }
    }
    Ok(())
}

/// `resolvePlayState(source, rootId, states)` (play/states.ts:104): the page context of the
/// root, its instances in the given states, laid out again. It needs no editor, as in TS.
pub fn resolve_play_state(
    st: &mut crate::layout::State,
    g: &mut Graph,
    root_id: &JsString,
    states: &[(JsString, InstanceState)],
) -> R<Graph> {
    let page_id = find_page_id(g, root_id).unwrap_or_else(|| g.root_id().clone());
    let mut graph = crate::e9::subgraph::extract_page_context(
        g,
        &[page_id],
        std::slice::from_ref(root_id),
        crate::e9::subgraph::Options {
            component_sets: true,
            share_tables: true,
        },
    )?;
    let mut ordered: Vec<&(JsString, InstanceState)> = states.iter().collect();
    ordered.sort_by_key(|(path, _)| path.0.split(|u| *u == u16::from(b'/')).count());
    for (path, state) in ordered {
        let Some(id) = graph.find_layer_by_path(root_id, path)? else {
            continue;
        };
        let Some(instance) = graph.node(&id).cloned() else {
            continue;
        };
        if kind(&instance) != "INSTANCE" {
            continue;
        }
        apply_state(&mut graph, root_id, &instance, state)?;
    }
    crate::layout::compute_all_layouts(st, &mut graph, Some(root_id))?;
    Ok(graph)
}
