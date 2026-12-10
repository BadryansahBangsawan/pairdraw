//! Port of `packages/fig/src/node-change/instance/geometry.ts`.

use std::collections::HashSet;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::instances::copied_component_layer_id;
use scene_graph::types::{JsString, NodeType, SceneNode};

use crate::guid::{Guid, guid_to_string};

fn source_of(scope: &SceneNode, node: &SceneNode) -> Option<JsString> {
    let state = scope.instance_overrides.value()?;
    let scope_id = scope.id.value()?;
    copied_component_layer_id(state, scope_id, node)
}

fn non_empty_id(id: Option<&JsString>) -> Option<&JsString> {
    id.filter(|s| !s.0.is_empty())
}

/// `definitionSource(graph, id)` (`geometry.ts:50`).
pub fn definition_source(graph: &Graph, id: Option<&JsString>) -> Option<JsString> {
    let mut seen: HashSet<JsString> = HashSet::new();
    let mut current = non_empty_id(id).and_then(|i| graph.node(i));
    while let Some(node) = current {
        let node_id = node.id.value()?;
        let parent_id = node
            .parent_id
            .value()
            .and_then(|p| p.as_ref())
            .filter(|p| !p.0.is_empty());
        let owner_id = parent_id.and_then(|p| graph.find_instance_ancestor(p));
        let Some(owner_id) = owner_id else {
            return Some(node_id.clone());
        };
        if !seen.insert(node_id.clone()) {
            return None;
        }
        let owner = graph.node(&owner_id)?;
        let next = source_of(owner, node);
        current = non_empty_id(next.as_ref()).and_then(|n| graph.node(n));
    }
    None
}

/// `instanceExportAddress(graph, owner, target, resolveGuid)` (`geometry.ts:11`).
pub fn instance_export_address(
    graph: &Graph,
    owner: &SceneNode,
    target: &SceneNode,
    resolve_guid: &dyn Fn(&JsString) -> Option<Guid>,
) -> Option<Vec<Guid>> {
    let owner_id = owner.id.value()?;
    let target_id = target.id.value()?;
    if target_id == owner_id
        && let Some(comp_id) = owner
            .component_id
            .value()
            .and_then(|c| c.as_ref())
            .filter(|c| !c.0.is_empty())
    {
        return resolve_guid(comp_id).map(|g| vec![g]);
    }
    let mut boundaries: Vec<&SceneNode> = Vec::new();
    let mut parent = target
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
        .and_then(|p| graph.node(p));
    while let Some(p) = parent {
        if p.id.value() == Some(owner_id) {
            break;
        }
        if matches!(p.type_.value(), Some(NodeType::Instance)) {
            boundaries.insert(0, p);
        }
        parent = p
            .parent_id
            .value()
            .and_then(|pid| pid.as_ref())
            .filter(|pid| !pid.0.is_empty())
            .and_then(|pid| graph.node(pid));
    }
    parent?;
    let mut path = Vec::with_capacity(boundaries.len() + 1);
    let mut scope = owner;
    for node in boundaries.into_iter().chain(std::iter::once(target)) {
        let src = source_of(scope, node);
        let source_id = definition_source(graph, src.as_ref())?;
        let guid = resolve_guid(&source_id)?;
        path.push(guid);
        scope = node;
    }
    Some(path)
}

fn guid_path_key(path: &[Guid]) -> String {
    path.iter()
        .map(guid_to_string)
        .collect::<Vec<_>>()
        .join("/")
}

fn read_retained_guids(entry: &JsObject) -> Option<Vec<Guid>> {
    let JsValue::Object(gp) = entry.get("guidPath")? else {
        return None;
    };
    let JsValue::Array(items) = gp.get("guids")? else {
        return None;
    };
    if items.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let JsValue::Object(obj) = item else {
            return None;
        };
        out.push(Guid::from_js_object(obj)?);
    }
    Some(out)
}

fn merge_js_objects(base: Option<&JsObject>, overlay: &JsObject) -> JsObject {
    let mut out = base.cloned().unwrap_or_default();
    for (k, v) in overlay.iter() {
        out.insert(k, v.clone());
    }
    out
}

/// `snapshotInstanceGeometry(graph, owner, resolveGuid, retained, geometry)` (`geometry.ts:65`).
pub fn snapshot_instance_geometry(
    graph: &Graph,
    owner: &SceneNode,
    resolve_guid: &dyn Fn(&JsString) -> Option<Guid>,
    retained: &[JsObject],
    geometry: &dyn Fn(&SceneNode) -> JsObject,
) -> Result<Vec<JsObject>, String> {
    let owner_id = owner.id.value().cloned().unwrap_or_default();
    let mut entries: IndexMap<String, JsObject> = IndexMap::new();
    let mut unaddressed: Vec<JsObject> = Vec::new();
    for entry in retained {
        match read_retained_guids(entry) {
            Some(guids) => {
                let id = guid_path_key(&guids);
                let merged = merge_js_objects(entries.get(&id), entry);
                entries.insert(id, merged);
            }
            None => unaddressed.push(entry.clone()),
        }
    }
    let mut visited: HashSet<String> = HashSet::new();
    visit_snapshot(
        graph,
        owner,
        &owner_id,
        owner,
        resolve_guid,
        geometry,
        &mut visited,
        &mut entries,
    )?;
    let mut result = unaddressed;
    result.extend(entries.into_values());
    Ok(result)
}

#[expect(
    clippy::too_many_arguments,
    reason = "recursive helper for snapshot_instance_geometry"
)]
fn visit_snapshot(
    graph: &Graph,
    owner: &SceneNode,
    owner_id: &JsString,
    node: &SceneNode,
    resolve_guid: &dyn Fn(&JsString) -> Option<Guid>,
    geometry: &dyn Fn(&SceneNode) -> JsObject,
    visited: &mut HashSet<String>,
    entries: &mut IndexMap<String, JsObject>,
) -> Result<(), String> {
    let Some(node_id) = node.id.value() else {
        return Ok(());
    };
    for child_id in graph.get_children(node_id) {
        let Some(child) = graph.node(&child_id) else {
            continue;
        };
        if graph.shows_replaced_layer(&child_id) {
            continue;
        }
        let Some(path) = instance_export_address(graph, owner, child, resolve_guid) else {
            continue;
        };
        let id = guid_path_key(&path);
        if !visited.insert(id.clone()) {
            return Err(format!(
                "Error: Ambiguous instance geometry address {id} under {}",
                owner_id.spelled()
            ));
        }
        let mut patch = JsObject::new();
        let mut gp = JsObject::new();
        gp.insert(
            "guids",
            JsValue::Array(
                path.iter()
                    .map(|g| JsValue::Object(g.to_js_object()))
                    .collect(),
            ),
        );
        patch.insert("guidPath", JsValue::Object(gp));
        let geom = geometry(child);
        for (k, v) in geom.iter() {
            patch.insert(k, v.clone());
        }
        let merged = merge_js_objects(entries.get(&id), &patch);
        entries.insert(id, merged);
        if !graph.owns_slot_content(child, None) {
            visit_snapshot(
                graph,
                owner,
                owner_id,
                child,
                resolve_guid,
                geometry,
                visited,
                entries,
            )?;
        }
    }
    Ok(())
}
