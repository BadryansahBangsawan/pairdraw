//! `library/update.ts`: update summaries, impact and instance update plans.

use std::cmp::Ordering;

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::definitions::find_library_definition;
use crate::diff::diff_library_manifests;
use crate::util::{
    R, asset_key, compare_difference, compare_names, display, is_component, is_component_set,
    manifest_of, node_id, number, object, prop, string_value,
};

/// `summarizeLibraryUpdate(current, latest)` (`update.ts:49`).
pub fn summarize_library_update(current: &JsValue, latest: &JsValue) -> R<JsValue> {
    let current_manifest = manifest_of(current);
    let latest_manifest = manifest_of(latest);
    if !ops::strict_equals(
        &prop(&current_manifest, "libraryId"),
        &prop(&latest_manifest, "libraryId"),
    ) {
        return Err("Cannot compare revisions from different libraries".into());
    }
    if ops::strict_equals(
        &prop(&current_manifest, "revisionId"),
        &prop(&latest_manifest, "revisionId"),
    ) {
        return Ok(JsValue::Null);
    }
    let changes = diff_library_manifests(&current_manifest, &latest_manifest)?;
    Ok(object(vec![
        ("libraryId", prop(&current_manifest, "libraryId")),
        ("currentRevisionId", prop(&current_manifest, "revisionId")),
        ("latestRevisionId", prop(&latest_manifest, "revisionId")),
        ("changes", changes),
    ]))
}

/// `libraryUpdateImpact(updates)` (`update.ts:65`).
pub fn library_update_impact(updates: &JsValue) -> R<JsValue> {
    let length = ops::get(updates, "length")?;
    let items: Vec<JsValue> = match updates {
        JsValue::Array(items) => items.clone(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|byte| JsValue::Number(f64::from(*byte)))
            .collect(),
        _ => return Err("TypeError: updates.filter is not a function".into()),
    };
    let mut fallback = 0usize;
    for update in &items {
        if ops::truthy(&ops::get(update, "fallback")?) {
            fallback += 1;
        }
    }
    Ok(object(vec![
        ("affectedInstanceCount", length),
        ("fallbackInstanceCount", JsValue::Number(fallback as f64)),
    ]))
}

pub fn update_json(
    instance_id: &JsString,
    previous_component_id: &JsString,
    component_id: &JsString,
    fallback: bool,
) -> JsValue {
    object(vec![
        ("instanceId", string_value(instance_id)),
        ("previousComponentId", string_value(previous_component_id)),
        ("componentId", string_value(component_id)),
        ("fallback", JsValue::Bool(fallback)),
    ])
}

fn components_for_root(graph: &Graph, root: &SceneNode) -> Vec<JsString> {
    if is_component(root) {
        return vec![node_id(root)];
    }
    if !is_component_set(root) {
        return Vec::new();
    }
    root.child_ids
        .value()
        .map(|ids| {
            ids.iter()
                .filter_map(|id| graph.node(id))
                .filter(|child| is_component(child))
                .map(node_id)
                .collect()
        })
        .unwrap_or_default()
}

fn same_variant(graph: &Graph, left: &JsString, right: &JsString) -> bool {
    let (Some(left), Some(right)) = (graph.node(left), graph.node(right)) else {
        return false;
    };
    let (Some(left_values), Some(right_values)) = (
        left.component_property_values.value(),
        right.component_property_values.value(),
    ) else {
        return false;
    };
    crate::util::same_record(left_values, right_values)
}

fn top_left(graph: &Graph, components: &[JsString]) -> Option<JsString> {
    let mut nodes: Vec<&SceneNode> = components.iter().filter_map(|id| graph.node(id)).collect();
    nodes.sort_by(|left, right| {
        let y = compare_difference(number(&left.y), number(&right.y));
        if y != Ordering::Equal {
            return y;
        }
        let x = compare_difference(number(&left.x), number(&right.x));
        if x != Ordering::Equal {
            return x;
        }
        match (
            left.name.value().map(|n| &n.0),
            right.name.value().map(|n| &n.0),
        ) {
            (Some(a), Some(b)) => compare_names(&JsString(a.clone()), &JsString(b.clone())),
            _ => compare_difference(None, None),
        }
    });
    nodes.first().map(|node| node_id(node))
}

/// `planLibraryInstanceUpdates(...)` (`update.ts:72`).
pub fn plan_library_instance_updates(
    graph: &Graph,
    library_id: &JsValue,
    previous_revision_id: &JsValue,
    next_revision_id: &JsValue,
    descriptors: &JsValue,
) -> R<JsValue> {
    let library_id = display(library_id);
    let previous_revision_id = display(previous_revision_id);
    let next_revision_id = display(next_revision_id);
    let descriptors = match descriptors {
        JsValue::Array(items) => items.clone(),
        JsValue::Undefined | JsValue::Null => {
            return Err("TypeError: descriptors is not iterable".into());
        }
        _ => return Err("TypeError: descriptors is not iterable".into()),
    };
    let mut updates: Vec<JsValue> = Vec::new();
    for descriptor in &descriptors {
        let key = asset_key(descriptor);
        let key_text = display(&key);
        let Some(previous_root) =
            find_library_definition(graph, &library_id, &key_text, &previous_revision_id)
        else {
            continue;
        };
        let Some(next_root) =
            find_library_definition(graph, &library_id, &key_text, &next_revision_id)
        else {
            continue;
        };
        let previous_components = graph
            .node(&previous_root)
            .map(|root| components_for_root(graph, root))
            .unwrap_or_default();
        let next_components = graph
            .node(&next_root)
            .map(|root| components_for_root(graph, root))
            .unwrap_or_default();
        let Some(fallback) = top_left(graph, &next_components) else {
            continue;
        };
        for previous_component in &previous_components {
            let target = next_components
                .iter()
                .find(|component| same_variant(graph, previous_component, component))
                .cloned()
                .unwrap_or_else(|| fallback.clone());
            let target_fallback = !same_variant(graph, previous_component, &target);
            for instance in graph.get_instances(previous_component) {
                updates.push(update_json(
                    &instance,
                    previous_component,
                    &target,
                    target_fallback,
                ));
            }
        }
    }
    Ok(JsValue::Array(updates))
}
