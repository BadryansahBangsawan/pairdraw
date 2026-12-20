//! `library/asset-keys.ts`: publishable roots, existing keys, key assignment and duplicates.

use std::collections::HashSet;

use indexmap::IndexMap;
use js_value::ops;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::identity::is_valid_asset_key;
use crate::util::{R, is_component, is_component_set, library_source, node_id, opt_str, truthy_id};

const MAX_NAME_KEY_LENGTH: usize = 240;

#[derive(Clone, Debug, PartialEq)]
pub struct AssetKeyAssignment {
    pub node_id: JsString,
    pub asset_key: JsString,
    pub existing: bool,
}

fn node_is_publishable_type(node: &SceneNode) -> bool {
    is_component(node) || is_component_set(node)
}

/// `normalizeAssetKey(name)` (`asset-keys.ts:12`).
pub fn normalize_asset_key(name: &str) -> String {
    let trimmed: String = name
        .trim_matches(|c: char| ops::is_js_space(c))
        .to_lowercase();
    let mut replaced = String::new();
    let mut in_bad = false;
    for c in trimmed.chars() {
        let keep = c.is_ascii_lowercase()
            || c.is_ascii_digit()
            || matches!(c, '.' | '_' | ':' | '/' | '-');
        if keep {
            if in_bad {
                replaced.push('-');
                in_bad = false;
            }
            replaced.push(c);
        } else {
            in_bad = true;
        }
    }
    if in_bad {
        replaced.push('-');
    }
    let stripped = replaced.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    let stripped = stripped.trim_end_matches('-');
    let cut: String = stripped.chars().take(MAX_NAME_KEY_LENGTH).collect();
    if cut.is_empty() {
        "component".to_owned()
    } else {
        cut
    }
}

/// `publishableLibraryRoots(graph)` (`asset-keys.ts:25`).
pub fn publishable_library_roots(graph: &Graph) -> Vec<JsString> {
    let mut roots = Vec::new();
    for node in graph.nodes() {
        if !node_is_publishable_type(node) {
            continue;
        }
        if library_source(node).is_some_and(|source| source.read_only) {
            continue;
        }
        let parent = truthy_id(&node.parent_id).and_then(|id| graph.node(id));
        if parent.is_some_and(is_component_set) {
            continue;
        }
        roots.push(node_id(node));
    }
    roots
}

/// `existingAssetKey(node)` (`asset-keys.ts:49`).
pub fn existing_asset_key(node: &SceneNode) -> Option<JsString> {
    opt_str(&node.component_key)
        .or_else(|| opt_str(&node.source_library_key))
        .or_else(|| opt_str(&node.publish_id))
        .cloned()
}

fn published_roots(graph: &Graph, asset_node_ids: Option<&[String]>) -> Vec<JsString> {
    let roots = publishable_library_roots(graph);
    match asset_node_ids {
        None => roots,
        Some(ids) => {
            let selected: HashSet<&str> = ids.iter().map(String::as_str).collect();
            roots
                .into_iter()
                .filter(|id| selected.contains(String::from_utf16_lossy(&id.0).as_str()))
                .collect()
        }
    }
}

/// `ensureLibraryAssetKeys(graph, assetNodeIds)` (`asset-keys.ts:57`).
pub fn ensure_library_asset_keys(
    graph: &mut Graph,
    asset_node_ids: Option<&[String]>,
) -> R<Vec<AssetKeyAssignment>> {
    let roots = published_roots(graph, asset_node_ids);
    let mut used: HashSet<String> = HashSet::new();
    for node in graph.nodes() {
        if !node_is_publishable_type(node) {
            continue;
        }
        if let Some(key) = existing_asset_key(node) {
            let text = String::from_utf16_lossy(&key.0);
            if !text.is_empty() && is_valid_asset_key(&text) {
                used.insert(text);
            }
        }
    }
    let mut assignments = Vec::new();
    for node_id_value in roots {
        let Some(node) = graph.node(&node_id_value).cloned() else {
            continue;
        };
        let existing = existing_asset_key(&node);
        if let Some(existing) = existing {
            let text = String::from_utf16_lossy(&existing.0);
            if !text.is_empty() && is_valid_asset_key(&text) {
                assignments.push(AssetKeyAssignment {
                    node_id: node_id_value,
                    asset_key: existing,
                    existing: true,
                });
                continue;
            }
        }
        let name = node
            .name
            .value()
            .map(|name| String::from_utf16_lossy(&name.0))
            .ok_or_else(|| {
                "TypeError: Cannot read properties of undefined (reading 'trim')".to_owned()
            })?;
        let base = normalize_asset_key(&name);
        let mut asset_key = base.clone();
        let mut suffix = 2usize;
        while used.contains(&asset_key) {
            asset_key = format!("{base}-{suffix}");
            suffix += 1;
        }
        used.insert(asset_key.clone());
        let key = JsString::from(asset_key.as_str());
        let patch = NodePatch(vec![NodeField::Componentkey(Slot::Value(Some(
            key.clone(),
        )))]);
        crate::revision::assert_raw_source_editable(graph, &node_id_value)?;
        crate::revision::clear_raw_overlays(graph, &node_id_value, &patch);
        graph.update_node(&node_id_value, patch)?;
        assignments.push(AssetKeyAssignment {
            node_id: node_id_value,
            asset_key: key,
            existing: false,
        });
    }
    Ok(assignments)
}

/// `duplicateLibraryAssetKeys(graph)` (`asset-keys.ts:84`): keys used by more than one node.
pub fn duplicate_library_asset_keys(graph: &Graph) -> IndexMap<JsString, Vec<JsString>> {
    let mut by_key: IndexMap<JsString, Vec<JsString>> = IndexMap::new();
    for node in graph.nodes() {
        if !node_is_publishable_type(node) {
            continue;
        }
        let Some(key) = opt_str(&node.component_key) else {
            continue;
        };
        if key.0.is_empty() {
            continue;
        }
        by_key.entry(key.clone()).or_default().push(node_id(node));
    }
    by_key.retain(|_, ids| ids.len() > 1);
    by_key
}
