//! `library/selective.ts`: publishable changes and selective revisions.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

use crate::create::create_revision_with_now;
use crate::diff::diff_library_manifests;
use crate::materialize::{copy_library_tree, library_dependency_roots};
use crate::stored::own;
use crate::util::{
    R, asset_key, assets_of, display, manifest_of, object, prop, string_of, string_value, truthy_id,
};

fn graph_value(graph: &Graph) -> R<JsValue> {
    let serialized = crate::stored::serialize_typed_revision_with_raw(&JsValue::Null, graph)?;
    Ok(own(&serialized, "graph").unwrap_or(JsValue::Undefined))
}

fn key_text(asset: &JsValue) -> Option<String> {
    string_of(&asset_key(asset)).map(|key| String::from_utf16_lossy(&key.0))
}

/// `discoverPublishableLibraryChanges(previous, sourceGraph)` (`selective.ts:22`).
pub fn discover_publishable_library_changes(
    previous_revision: &JsValue,
    source_graph: &Graph,
) -> R<(JsValue, Graph, JsValue)> {
    discover_publishable_library_changes_with_now(
        previous_revision,
        source_graph,
        &crate::util::now_iso(),
    )
}

fn discover_publishable_library_changes_with_now(
    previous_revision: &JsValue,
    source_graph: &Graph,
    now: &str,
) -> R<(JsValue, Graph, JsValue)> {
    let previous_manifest = manifest_of(previous_revision);
    let input = object(vec![
        ("libraryId", prop(&previous_manifest, "libraryId")),
        ("name", prop(&previous_manifest, "name")),
        ("graph", graph_value(source_graph)?),
        ("previousRevisionId", prop(&previous_manifest, "revisionId")),
        ("publishedAt", prop(&previous_manifest, "publishedAt")),
    ]);
    let (current_manifest, current_graph) = create_revision_with_now(&input, now)?;
    let changes = diff_library_manifests(&previous_manifest, &current_manifest)?;
    Ok((current_manifest, current_graph, changes))
}

fn copy_assets(
    target: &mut Graph,
    source_graph: &Graph,
    assets: &[JsValue],
    page_id: &JsString,
) -> R<Vec<JsString>> {
    let mut roots: IndexMap<JsString, JsString> = IndexMap::new();
    for asset in assets {
        for root in library_dependency_roots(source_graph, asset)? {
            roots.insert(root.clone(), root);
        }
    }
    let mut mapped_ids: IndexMap<JsString, JsString> = IndexMap::new();
    for root in roots.values() {
        copy_library_tree(source_graph, target, root, page_id, &mut mapped_ids)?;
    }
    let pairs: Vec<(JsString, JsString)> = mapped_ids
        .iter()
        .map(|(source, target)| (source.clone(), target.clone()))
        .collect();
    for (source_id, target_id) in &pairs {
        let component_id = source_graph
            .node(source_id)
            .and_then(|node| truthy_id(&node.component_id))
            .and_then(|id| mapped_ids.get(id))
            .cloned();
        if let Some(component_id) = component_id
            && !component_id.0.is_empty()
        {
            let patch = NodePatch(vec![NodeField::Componentid(Slot::Value(Some(
                component_id,
            )))]);
            crate::revision::assert_raw_source_editable(target, target_id)?;
            crate::revision::clear_raw_overlays(target, target_id, &patch);
            target.update_node(target_id, patch)?;
        }
    }
    for (hash, bytes) in &source_graph.images {
        target.set_image(hash.clone(), bytes.clone());
    }
    let mut ids = Vec::new();
    for asset in assets {
        if let Some(source_id) = string_of(&prop(asset, "sourceNodeId"))
            && let Some(id) = mapped_ids.get(&source_id)
        {
            ids.push(id.clone());
        }
    }
    Ok(ids)
}

/// `createSelectiveLibraryRevision(input)` (`selective.ts:62`).
#[allow(clippy::too_many_arguments)]
pub fn create_selective_library_revision(
    previous_manifest: &JsValue,
    previous_graph: &Graph,
    source_graph: &Graph,
    selected_asset_keys: &[String],
    name: &JsValue,
    description: &JsValue,
    published_at: &JsValue,
) -> R<(JsValue, Graph)> {
    create_selective_library_revision_with_now(
        previous_manifest,
        previous_graph,
        source_graph,
        selected_asset_keys,
        name,
        description,
        published_at,
        &crate::util::now_iso(),
    )
}

/// `createSelectiveLibraryRevision(input)` with `now` as the clock when `publishedAt` is absent.
#[allow(clippy::too_many_arguments)]
pub fn create_selective_library_revision_with_now(
    previous_manifest: &JsValue,
    previous_graph: &Graph,
    source_graph: &Graph,
    selected_asset_keys: &[String],
    name: &JsValue,
    description: &JsValue,
    published_at: &JsValue,
    now: &str,
) -> R<(JsValue, Graph)> {
    let selected: HashSet<&str> = selected_asset_keys.iter().map(String::as_str).collect();
    let previous_revision = object(vec![
        ("manifest", previous_manifest.clone()),
        ("graph", JsValue::Undefined),
    ]);
    let (current_manifest, current_graph, changes) =
        discover_publishable_library_changes_with_now(&previous_revision, source_graph, now)?;
    let changes = match changes {
        JsValue::Array(items) => items,
        _ => Vec::new(),
    };
    let selected_changes: Vec<JsValue> = changes
        .into_iter()
        .filter(|change| {
            key_text(&prop(change, "asset"))
                .as_deref()
                .is_some_and(|key| selected.contains(key))
        })
        .collect();
    if selected_changes.is_empty() {
        return Err("No library changes selected".into());
    }
    let selected_keys: HashSet<String> = selected_changes
        .iter()
        .filter_map(|change| key_text(&prop(change, "asset")))
        .collect();
    let removed_keys: HashSet<String> = selected_changes
        .iter()
        .filter(|change| display(&prop(change, "kind")) == "removed")
        .filter_map(|change| key_text(&prop(change, "asset")))
        .collect();
    let current_assets: Vec<JsValue> = assets_of(&current_manifest)?
        .into_iter()
        .filter(|asset| {
            key_text(asset)
                .as_deref()
                .is_some_and(|key| selected_keys.contains(key))
        })
        .collect();
    let retained_assets: Vec<JsValue> = assets_of(previous_manifest)?
        .into_iter()
        .filter(|asset| {
            key_text(asset)
                .is_some_and(|key| !selected_keys.contains(&key) && !removed_keys.contains(&key))
        })
        .collect();

    let counter = Rc::new(RefCell::new(0u64));
    let ids: scene_graph::scene::IdGen = {
        let counter = Rc::clone(&counter);
        Rc::new(RefCell::new(move |_: &Graph| {
            *counter.borrow_mut() += 1;
            format!("selective:{}", *counter.borrow())
        }))
    };
    let mut graph = Graph::new(ids)?;
    let page = graph
        .get_pages(false)
        .into_iter()
        .next()
        .unwrap_or_else(|| graph.root_id().clone());
    let current_node_ids = copy_assets(&mut graph, &current_graph, &current_assets, &page)?;
    let current_keys: HashSet<String> = current_assets.iter().filter_map(key_text).collect();
    let retained_without_current: Vec<JsValue> = retained_assets
        .into_iter()
        .filter(|asset| key_text(asset).is_some_and(|key| !current_keys.contains(&key)))
        .collect();
    let retained_node_ids =
        copy_assets(&mut graph, previous_graph, &retained_without_current, &page)?;
    let mut asset_node_ids: Vec<JsValue> = Vec::new();
    for id in current_node_ids.into_iter().chain(retained_node_ids) {
        asset_node_ids.push(string_value(&id));
    }
    let input = object(vec![
        ("libraryId", prop(previous_manifest, "libraryId")),
        ("name", name.clone()),
        ("graph", graph_value(&graph)?),
        ("assetNodeIds", JsValue::Array(asset_node_ids)),
        ("previousRevisionId", prop(previous_manifest, "revisionId")),
        ("description", description.clone()),
        ("publishedAt", published_at.clone()),
    ]);
    create_revision_with_now(&input, now)
}
