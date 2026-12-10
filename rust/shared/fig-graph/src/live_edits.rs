//! Port of `packages/fig/src/instance-overrides/live-component-edits.ts`.

use std::collections::HashSet;

use scene_graph::instance_fields::INSTANCE_SYNC_FIELDS;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::get;
use scene_graph::scene::instances::copied_component_layer_id;
use scene_graph::types::{JsString, NodeField, NodePatch, NodeType, SceneNode};

fn owning_instances(graph: &Graph, target: &SceneNode) -> Vec<JsString> {
    let mut owners = Vec::new();
    let mut parent = target
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
        .and_then(|p| graph.node(p));
    while let Some(p) = parent {
        if matches!(p.type_.value(), Some(NodeType::Instance))
            && let Some(id) = p.id.value()
        {
            owners.push(id.clone());
        }
        parent = p
            .parent_id
            .value()
            .and_then(|pid| pid.as_ref())
            .filter(|pid| !pid.0.is_empty())
            .and_then(|pid| graph.node(pid));
    }
    if matches!(target.type_.value(), Some(NodeType::Instance))
        && let Some(id) = target.id.value()
    {
        owners.insert(0, id.clone());
    }
    owners
}

/// `syncSourceLayers(graph, target)` (`live-component-edits.ts:23`), returning source node ids.
pub fn sync_source_layers(graph: &Graph, target: &SceneNode) -> Vec<JsString> {
    let mut sources = Vec::new();
    for owner_id in owning_instances(graph, target) {
        let Some(owner) = graph.node(&owner_id) else {
            continue;
        };
        let Some(state) = owner.instance_overrides.value() else {
            continue;
        };
        let Some(source_id) = copied_component_layer_id(state, &owner_id, target) else {
            continue;
        };
        if !source_id.0.is_empty() && graph.node(&source_id).is_some() {
            sources.push(source_id);
        }
    }
    sources
}

/// `reconcileLiveComponentEdits(graph, materialized)` (`live-component-edits.ts:34`).
pub fn reconcile_live_component_edits(
    graph: &mut Graph,
    node_ids: &[JsString],
) -> Result<(), String> {
    graph.preserve_source_metadata_during(|g| {
        for target_id in node_ids {
            let Some(target) = g.node(target_id).cloned() else {
                continue;
            };
            let owners = owning_instances(g, &target);
            let mut protected: HashSet<String> = HashSet::new();
            for owner_id in &owners {
                let Some(owner) = g.node(owner_id) else {
                    continue;
                };
                let Some(overrides) = owner.instance_overrides.value() else {
                    continue;
                };
                if owner_id == target_id {
                    for (k, _) in &overrides.self_ {
                        protected.insert(k.to_string());
                    }
                } else if let Some((_, fields)) =
                    overrides.descendants.iter().find(|(id, _)| id == target_id)
                {
                    for (k, _) in fields {
                        protected.insert(k.to_string());
                    }
                }
            }
            let mut updates: Vec<(String, NodeField)> = Vec::new();
            for source_id in sync_source_layers(g, &target) {
                let Some(source) = g.node(&source_id) else {
                    continue;
                };
                let edited = source
                    .source
                    .value()
                    .map(|s| s.edited_fields.as_slice())
                    .unwrap_or(&[]);
                for &field in INSTANCE_SYNC_FIELDS {
                    if protected.contains(field) || !edited.iter().any(|e| e == field) {
                        continue;
                    }
                    if let Some(nf) = get(source, field) {
                        if let Some(existing) = updates.iter_mut().find(|(k, _)| k == field) {
                            existing.1 = nf;
                        } else {
                            updates.push((field.to_owned(), nf));
                        }
                    }
                }
            }
            if !updates.is_empty() {
                let patch = NodePatch(updates.into_iter().map(|(_, nf)| nf).collect());
                g.update_node(target_id, patch)?;
            }
        }
        Ok(())
    })
}
