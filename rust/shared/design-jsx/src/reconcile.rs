//! `reconcile.ts`: fold freshly rendered layers into the layers they replace.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::scene::transfer::remap_copied_references;
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch, encode_node};
use serde_json::Value as Json;

const IDENTITY_FIELDS: [&str; 9] = [
    "id",
    "type",
    "parentId",
    "childIds",
    "source",
    "componentKey",
    "sourceLibraryKey",
    "publishId",
    "overrideKey",
];

const REPLACED_TYPES: [&str; 3] = ["INSTANCE", "VECTOR", "BOOLEAN_OPERATION"];

fn kind(node: &SceneNode) -> String {
    node.type_
        .value()
        .map_or_else(String::new, |kind| kind.as_str().to_owned())
}

fn child_ids(node: &SceneNode) -> Vec<JsString> {
    node.child_ids.value().cloned().unwrap_or_default()
}

fn name_of(node: &SceneNode) -> Vec<u16> {
    node.name.value().cloned().unwrap_or_default().0
}

fn parent_id(node: &SceneNode) -> Option<JsString> {
    node.parent_id.value().and_then(|id| id.clone())
}

fn updates_in_place(existing: &SceneNode, rendered: &SceneNode) -> bool {
    let existing_kind = kind(existing);
    existing_kind == kind(rendered) && !REPLACED_TYPES.contains(&existing_kind.as_str())
}

fn encoded(node: &SceneNode) -> Json {
    serde_json::from_str(&encode_node(node)).unwrap_or(Json::Null)
}

/// The fields `rendered` changes on `existing`, beside the identity a layer keeps.
fn authored_changes(existing: &SceneNode, rendered: &SceneNode) -> Result<NodePatch, String> {
    let (Json::Object(before), Json::Object(after)) = (encoded(existing), encoded(rendered)) else {
        return Err("invalid node encoding".to_owned());
    };
    let mut changes = serde_json::Map::new();
    for (key, next) in after {
        if IDENTITY_FIELDS.contains(&key.as_str()) {
            continue;
        }
        if before.get(&key) != Some(&next) {
            changes.insert(key, next);
        }
    }
    if changes.is_empty() {
        return Ok(NodePatch(Vec::new()));
    }
    decode_node_patch(&Json::Object(changes).to_string())
}

struct Reconciler<'g> {
    graph: &'g mut Graph,
    ids: IndexMap<JsString, JsString>,
}

impl<'g> Reconciler<'g> {
    fn keep_rendered(&mut self, id: &JsString) {
        self.ids.insert(id.clone(), id.clone());
        let children = self.graph.node(id).map(child_ids).unwrap_or_default();
        for child in children {
            self.keep_rendered(&child);
        }
    }

    fn pair(&mut self, existing_id: &JsString, rendered_id: &JsString) -> Result<JsString, String> {
        let Some(existing) = self.graph.node(existing_id).cloned() else {
            return Ok(rendered_id.clone());
        };
        let Some(rendered) = self.graph.node(rendered_id).cloned() else {
            return Ok(existing_id.clone());
        };
        if !updates_in_place(&existing, &rendered) {
            if let Some(parent) = parent_id(&existing) {
                let index = self
                    .graph
                    .node(&parent)
                    .map(|node| {
                        child_ids(node)
                            .iter()
                            .position(|id| id == existing_id)
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                self.graph
                    .insert_child_at(rendered_id, &parent, index as f64)
                    .map_err(|error| error.to_string())?;
            }
            self.graph
                .delete_node(existing_id)
                .map_err(|error| error.to_string())?;
            self.keep_rendered(rendered_id);
            return Ok(rendered_id.clone());
        }
        let changes = authored_changes(&existing, &rendered)?;
        if !changes.0.is_empty() {
            self.graph
                .update_node(existing_id, changes)
                .map_err(|error| error.to_string())?;
        }
        self.ids.insert(rendered_id.clone(), existing_id.clone());
        self.children(existing_id, rendered_id)?;
        self.graph
            .delete_node(rendered_id)
            .map_err(|error| error.to_string())?;
        Ok(existing_id.clone())
    }

    fn children(&mut self, existing_id: &JsString, rendered_id: &JsString) -> Result<(), String> {
        let rendered_children = self
            .graph
            .node(rendered_id)
            .map(child_ids)
            .unwrap_or_default();
        let existing_children = self
            .graph
            .node(existing_id)
            .map(child_ids)
            .unwrap_or_default();
        let mut free: Vec<JsString> = existing_children.clone();
        let mut pairs: Vec<Option<JsString>> = vec![None; rendered_children.len()];
        let mut take = |index: usize, test: &dyn Fn(&JsString) -> bool| {
            if pairs[index].is_some() {
                return;
            }
            if let Some(at) = free.iter().position(test) {
                pairs[index] = Some(free.remove(at));
            }
        };
        // Same type and name first, then same type in order.
        for (index, rendered) in rendered_children.iter().enumerate() {
            let rendered = self.graph.node(rendered).cloned();
            if let Some(rendered) = rendered {
                take(index, &|candidate| {
                    self.graph.node(candidate).is_some_and(|candidate| {
                        kind(candidate) == kind(&rendered)
                            && name_of(candidate) == name_of(&rendered)
                    })
                });
            }
        }
        for (index, rendered) in rendered_children.iter().enumerate() {
            let rendered = self.graph.node(rendered).cloned();
            if let Some(rendered) = rendered {
                take(index, &|candidate| {
                    self.graph
                        .node(candidate)
                        .is_some_and(|candidate| kind(candidate) == kind(&rendered))
                });
            }
        }
        let mut order = Vec::with_capacity(rendered_children.len());
        for (index, rendered) in rendered_children.iter().enumerate() {
            match &pairs[index] {
                Some(existing) => order.push(self.pair(existing, rendered)?),
                None => {
                    self.keep_rendered(rendered);
                    order.push(rendered.clone());
                }
            }
        }
        let kept: Vec<JsString> = order.clone();
        for child in existing_children {
            if !kept.contains(&child) {
                self.graph
                    .delete_node(&child)
                    .map_err(|error| error.to_string())?;
            }
        }
        for (index, id) in order.iter().enumerate() {
            self.graph
                .insert_child_at(id, existing_id, index as f64)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

pub type ReconcileResult = Result<(Vec<JsString>, Vec<(String, String)>), String>;

/// `reconcileRenderedLayers(graph, existingRootIds, renderedRootIds)`.
pub fn reconcile_rendered_layers(
    graph: &mut Graph,
    existing_root_ids: &[JsString],
    rendered_root_ids: &[JsString],
) -> ReconcileResult {
    let mut reconciler = Reconciler {
        graph,
        ids: IndexMap::new(),
    };
    let mut root_ids = Vec::new();
    for (index, rendered_id) in rendered_root_ids.iter().enumerate() {
        if reconciler.graph.node(rendered_id).is_none() {
            continue;
        }
        let existing = existing_root_ids
            .get(index)
            .filter(|id| reconciler.graph.node(id).is_some());
        match existing {
            Some(existing) => root_ids.push(reconciler.pair(existing, rendered_id)?),
            None => {
                reconciler.keep_rendered(rendered_id);
                root_ids.push(rendered_id.clone());
            }
        }
    }
    for id in existing_root_ids.iter().skip(rendered_root_ids.len()) {
        reconciler
            .graph
            .delete_node(id)
            .map_err(|error| error.to_string())?;
    }
    remap_copied_references(reconciler.graph, &reconciler.ids)
        .map_err(|error| error.to_string())?;
    let ids = reconciler
        .ids
        .iter()
        .map(|(rendered, existing)| {
            (
                String::from_utf16_lossy(&rendered.0),
                String::from_utf16_lossy(&existing.0),
            )
        })
        .collect();
    Ok((root_ids, ids))
}
