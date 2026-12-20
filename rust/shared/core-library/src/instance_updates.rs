//! `library/instance-updates.ts`: asset keys for components and outdated instance plans.

use std::cmp::Ordering;
use std::collections::HashSet;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::definitions::find_library_definition;
use crate::update::update_json;
use crate::util::{
    R, asset_key, assets_of, compare_difference, display, is_instance, library_source, manifest_of,
    node_id, number, same_record, string_of, truthy_id,
};

/// `libraryAssetKeyForComponent(graph, componentId)` (`instance-updates.ts:7`).
pub fn library_asset_key_for_component(graph: &Graph, component_id: &JsString) -> Option<JsString> {
    let mut current = graph.node(component_id);
    while let Some(node) = current {
        if let Some(source) = library_source(node) {
            return Some(source.identity.asset_key.clone());
        }
        current = truthy_id(&node.parent_id).and_then(|id| graph.node(id));
    }
    None
}

fn target_component_id(
    graph: &Graph,
    descriptor: &JsValue,
    manifest: &JsValue,
    previous_component_id: &JsString,
) -> Option<(JsString, bool)> {
    let library_id = display(&crate::util::prop(manifest, "libraryId"));
    let revision_id = display(&crate::util::prop(manifest, "revisionId"));
    let key = display(&asset_key(descriptor));
    let root_id = find_library_definition(graph, &library_id, &key, &revision_id)?;
    let root = graph.node(&root_id)?;
    let candidates: Vec<JsString> = if crate::util::is_component(root) {
        vec![root_id.clone()]
    } else {
        graph
            .get_children(&root_id)
            .into_iter()
            .filter(|id| graph.node(id).is_some_and(crate::util::is_component))
            .collect()
    };
    let previous = graph.node(previous_component_id)?;
    let previous_values = previous.component_property_values.value();
    let exact = previous_values.and_then(|previous_values| {
        candidates.iter().find(|candidate| {
            graph
                .node(candidate)
                .and_then(|node| node.component_property_values.value())
                .is_some_and(|values| same_record(previous_values, values))
        })
    });
    if candidates.is_empty() {
        return None;
    }
    let mut sorted: Vec<&SceneNode> = candidates.iter().filter_map(|id| graph.node(id)).collect();
    sorted.sort_by(|left, right| {
        let y = compare_difference(number(&left.y), number(&right.y));
        if y != Ordering::Equal {
            return y;
        }
        compare_difference(number(&left.x), number(&right.x))
    });
    let fallback = sorted.first().map(|node| node_id(node))?;
    match exact {
        Some(id) => Some((id.clone(), false)),
        None => Some((fallback, true)),
    }
}

/// `planOutdatedLibraryInstances(graph, revision, assetKeys?, instanceIds?)`
/// (`instance-updates.ts:49`).
pub fn plan_outdated_library_instances(
    graph: &Graph,
    manifest: &JsValue,
    asset_keys: Option<&HashSet<String>>,
    instance_ids: Option<&HashSet<String>>,
) -> R<JsValue> {
    let descriptors: Vec<JsValue> = assets_of(manifest)?;
    let library_id = display(&crate::util::prop(manifest, "libraryId"));
    let revision_id = display(&crate::util::prop(manifest, "revisionId"));
    let mut updates: Vec<JsValue> = Vec::new();
    for instance in graph.nodes() {
        if !is_instance(instance) {
            continue;
        }
        let Some(component_id) = truthy_id(&instance.component_id).cloned() else {
            continue;
        };
        let instance_id = node_id(instance);
        if let Some(ids) = instance_ids
            && !ids.contains(&String::from_utf16_lossy(&instance_id.0))
        {
            continue;
        }
        let Some(component) = graph.node(&component_id) else {
            continue;
        };
        let Some(source) = library_source(component) else {
            continue;
        };
        if !crate::util::str_eq(&source.identity.library_id, &library_id) {
            continue;
        }
        let Some(component_asset_key) = library_asset_key_for_component(graph, &component_id)
        else {
            continue;
        };
        if let Some(keys) = asset_keys
            && !keys.contains(&String::from_utf16_lossy(&component_asset_key.0))
        {
            continue;
        }
        if crate::util::str_eq(&source.identity.revision_id, &revision_id) {
            continue;
        }
        let Some(descriptor) = descriptors.iter().rev().find(|descriptor| {
            string_of(&asset_key(descriptor)).is_some_and(|key| key == component_asset_key)
        }) else {
            continue;
        };
        let Some((target, fallback)) =
            target_component_id(graph, descriptor, manifest, &component_id)
        else {
            continue;
        };
        updates.push(update_json(&instance_id, &component_id, &target, fallback));
    }
    Ok(JsValue::Array(updates))
}

/// `planOutdatedLibraryInstances` from a full revision value (`manifest` + graph).
pub fn plan_outdated_for_revision(
    graph: &Graph,
    revision: &JsValue,
    asset_keys: Option<&HashSet<String>>,
    instance_ids: Option<&HashSet<String>>,
) -> R<JsValue> {
    plan_outdated_library_instances(graph, &manifest_of(revision), asset_keys, instance_ids)
}
