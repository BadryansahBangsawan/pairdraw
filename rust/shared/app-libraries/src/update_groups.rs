//! `src/app/libraries/update-groups.ts`: the page of a layer and the page scope of update groups.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString};

use crate::util::{object, string_value};

/// One group of outdated instances of an asset (`LibraryAssetUpdateGroup`).
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryAssetUpdateGroup {
    pub library_id: String,
    pub asset_key: String,
    pub name: String,
    pub instance_ids: Vec<String>,
    pub current_page_count: usize,
    pub all_pages_count: usize,
}

impl LibraryAssetUpdateGroup {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("libraryId", string_value(&self.library_id)),
            ("assetKey", string_value(&self.asset_key)),
            ("name", string_value(&self.name)),
            (
                "instanceIds",
                JsValue::Array(
                    self.instance_ids
                        .iter()
                        .map(|id| string_value(id))
                        .collect(),
                ),
            ),
            (
                "currentPageCount",
                JsValue::Number(self.current_page_count as f64),
            ),
            (
                "allPagesCount",
                JsValue::Number(self.all_pages_count as f64),
            ),
        ])
    }
}

fn kind(node: &scene_graph::types::SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `pageIdForNode(editor, nodeId)`: the canvas ancestor's id.
pub fn page_id_for_node(graph: &Graph, node_id: &str) -> Option<String> {
    let id = JsString::from(node_id);
    let mut current = graph.node(&id)?;
    loop {
        let parent_id = match &current.parent_id {
            Field::Value(Some(parent)) if !parent.0.is_empty() => parent.clone(),
            _ => return None,
        };
        let parent = graph.node(&parent_id)?;
        if kind(parent) == "CANVAS" {
            return Some(String::from_utf16_lossy(&parent_id.0));
        }
        current = parent;
    }
}

/// `scopeLibraryUpdateGroups(editor, groups, allPages)`.
pub fn scope_library_update_groups(
    graph: &Graph,
    current_page_id: &str,
    groups: &[LibraryAssetUpdateGroup],
    all_pages: bool,
) -> Vec<LibraryAssetUpdateGroup> {
    if all_pages {
        return groups.to_vec();
    }
    let mut out = Vec::new();
    for group in groups {
        let instance_ids: Vec<String> = group
            .instance_ids
            .iter()
            .filter(|instance_id| {
                page_id_for_node(graph, instance_id).as_deref() == Some(current_page_id)
            })
            .cloned()
            .collect();
        if !instance_ids.is_empty() {
            let count = instance_ids.len();
            out.push(LibraryAssetUpdateGroup {
                instance_ids,
                current_page_count: count,
                ..group.clone()
            });
        }
    }
    out
}
