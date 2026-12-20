//! `library/materialize.ts`: dependency closure, tree copying and materializing an asset.

use std::cmp::Ordering;
use std::collections::HashSet;

use indexmap::{IndexMap, IndexSet};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{Field, FillType, JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::asset_keys::existing_asset_key;
use crate::copied_references::remap_copied_references;
use crate::definitions::find_library_definition;
use crate::identity::{assert_asset_key, assert_library_id, library_asset_identity_key};
use crate::util::{
    R, asset_key, assets_of, clone_node_props, compare_difference, display, is_component,
    is_component_set, library_source_obj, node_id, node_kind, number, object, opt_str, prop,
    string_of, string_value, truthy_id,
};

#[derive(Clone, Debug, PartialEq)]
pub struct MaterializedLibraryAsset {
    pub component_id: JsString,
    pub component_set_id: Option<JsString>,
    pub page_id: JsString,
    pub created: bool,
}

/// `libraryDependencyRoots(revision, descriptor)` (`materialize.ts:17`).
pub fn library_dependency_roots(graph: &Graph, descriptor: &JsValue) -> R<Vec<JsString>> {
    let key = prop(descriptor, "key");
    let source_id_value = prop(descriptor, "sourceNodeId");
    let source_id = string_of(&source_id_value).unwrap_or_default();
    let Some(root) = graph.node(&source_id) else {
        return Err(format!(
            "Library asset source is missing: {}",
            display(&key)
        ));
    };
    let mut roots: IndexMap<JsString, JsString> = IndexMap::new();
    let root_id = node_id(root);
    roots.insert(root_id.clone(), root_id.clone());
    let mut visited: HashSet<JsString> = HashSet::new();
    let mut pending: Vec<JsString> = vec![root_id];
    while let Some(id) = pending.pop() {
        if id.0.is_empty() || !visited.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if let Some(children) = node.child_ids.value() {
            for child in children {
                pending.push(child.clone());
            }
        }
        let Some(component_id) = truthy_id(&node.component_id) else {
            continue;
        };
        let Some(component) = graph.node(component_id) else {
            continue;
        };
        let mut definition_root = component_id.clone();
        if let Some(parent_id) = truthy_id(&component.parent_id)
            && let Some(parent) = graph.node(parent_id)
            && is_component_set(parent)
        {
            definition_root = node_id(parent);
        }
        roots.insert(definition_root.clone(), definition_root.clone());
        pending.push(definition_root);
    }
    Ok(roots.into_values().collect())
}

/// `copyLibraryTree(source, target, sourceId, parentId, mappedIds)` (`materialize.ts:45`).
pub fn copy_library_tree(
    source: &Graph,
    target: &mut Graph,
    source_id: &JsString,
    parent_id: &JsString,
    mapped_ids: &mut IndexMap<JsString, JsString>,
) -> R<()> {
    if mapped_ids.contains_key(source_id) {
        return Ok(());
    }
    let Some(node) = source.node(source_id) else {
        return Ok(());
    };
    let patch = clone_node_props(node)?;
    let created = target.create_node(node_kind(node), parent_id, &patch)?;
    crate::revision::copy_raw_node(source, source_id, target, &created);
    mapped_ids.insert(source_id.clone(), created.clone());
    if let Some(children) = node.child_ids.value() {
        for child in children.clone() {
            copy_library_tree(source, target, &child, &created, mapped_ids)?;
        }
    }
    Ok(())
}

fn mark_definitions(
    graph: &mut Graph,
    revision_graph: &Graph,
    manifest: &JsValue,
    mapped_ids: &IndexMap<JsString, JsString>,
) -> R<()> {
    let mut descriptors: IndexMap<JsString, JsValue> = IndexMap::new();
    for asset in assets_of(manifest)? {
        if let Some(id) = string_of(&prop(&asset, "sourceNodeId")) {
            descriptors.insert(id, asset);
        }
    }
    remap_copied_references(graph, mapped_ids, true)?;
    let pairs: Vec<(JsString, JsString)> = mapped_ids
        .iter()
        .map(|(source, target)| (source.clone(), target.clone()))
        .collect();
    let library_id = string_of(&prop(manifest, "libraryId")).unwrap_or_default();
    let revision_id = string_of(&prop(manifest, "revisionId")).unwrap_or_default();
    for (source_id, target_id) in pairs {
        let Some(target) = graph.node(&target_id).cloned() else {
            continue;
        };
        let mut source_asset_key: Option<JsString> = descriptors
            .get(&source_id)
            .and_then(|asset| string_of(&prop(asset, "key")));
        if source_asset_key.is_none()
            && let Some(source) = revision_graph.node(&source_id)
            && (is_component(source) || is_component_set(source))
        {
            source_asset_key = existing_asset_key(source);
        }
        let library_source = match source_asset_key {
            Some(key) if !key.0.is_empty() => Slot::Value(Some(library_source_obj(
                &library_id,
                &key,
                &revision_id,
                &source_id,
            ))),
            _ => match &target.library_source {
                Field::Value(value) => Slot::Value(value.clone()),
                Field::Undefined | Field::Absent => Slot::Undefined,
            },
        };
        let patch = NodePatch(vec![
            NodeField::Locked(Slot::Value(true)),
            NodeField::Librarysource(library_source),
        ]);
        crate::revision::assert_raw_source_editable(graph, &target_id)?;
        crate::revision::clear_raw_overlays(graph, &target_id, &patch);
        graph.update_node(&target_id, patch)?;
    }
    Ok(())
}

fn copy_images(source: &Graph, target: &mut Graph, mapped_ids: &IndexMap<JsString, JsString>) {
    let mut hashes: IndexSet<JsString> = IndexSet::new();
    for source_id in mapped_ids.keys() {
        let Some(node) = source.node(source_id) else {
            continue;
        };
        let mut fills: Vec<&scene_graph::types::Fill> = node
            .fills
            .value()
            .map(|list| list.iter().collect())
            .unwrap_or_default();
        if let Some(geometry) = node.fill_geometry.value() {
            for path in geometry {
                if let Some(list) = path.fills.value() {
                    for fill in list {
                        fills.push(fill);
                    }
                }
            }
        }
        for fill in fills {
            if fill.type_ == FillType::Image
                && let Some(hash) = fill.image_hash.value()
                && !hash.0.is_empty()
            {
                hashes.insert(hash.clone());
            }
        }
    }
    for hash in hashes {
        if let Some(bytes) = source.images.get(&hash) {
            target.set_image(hash, bytes.clone());
        }
    }
}

fn default_component(graph: &Graph, root: &SceneNode) -> Option<JsString> {
    if is_component(root) {
        return Some(node_id(root));
    }
    let mut children: Vec<&SceneNode> = root
        .child_ids
        .value()
        .map(|ids| {
            ids.iter()
                .filter_map(|id| graph.node(id))
                .filter(|child| is_component(child))
                .collect()
        })
        .unwrap_or_default();
    children.sort_by(|left, right| {
        let y = compare_difference(number(&left.y), number(&right.y));
        if y != Ordering::Equal {
            return y;
        }
        compare_difference(number(&left.x), number(&right.x))
    });
    children.first().map(|node| node_id(node))
}

fn descriptor_for<'a>(assets: &'a [JsValue], key: &str) -> Option<&'a JsValue> {
    assets.iter().find(|asset| {
        string_of(&asset_key(asset)).is_some_and(|value| crate::util::str_eq(&value, key))
    })
}

/// `materializeLibraryAsset(consumer, revision, assetKey)` (`materialize.ts:125`).
pub fn materialize_library_asset(
    consumer: &mut Graph,
    manifest: &JsValue,
    revision_graph: &Graph,
    asset_key_text: &str,
) -> R<MaterializedLibraryAsset> {
    let library_id_value = prop(manifest, "libraryId");
    let revision_id_value = prop(manifest, "revisionId");
    let library_id_text = display(&library_id_value);
    assert_library_id(&library_id_text)?;
    assert_asset_key(asset_key_text)?;
    let library_id =
        string_of(&library_id_value).unwrap_or_else(|| JsString::from(library_id_text.as_str()));
    let revision_id_text = display(&revision_id_value);
    let revision_id =
        string_of(&revision_id_value).unwrap_or_else(|| JsString::from(revision_id_text.as_str()));
    consumer.enabled_libraries.insert(
        library_id.clone(),
        object(vec![
            ("libraryId", string_value(&library_id)),
            ("revisionId", string_value(&revision_id)),
            ("enabled", JsValue::Bool(true)),
        ]),
    );
    if let Some(existing) = find_library_definition(
        consumer,
        &library_id_text,
        asset_key_text,
        &revision_id_text,
    ) {
        let root = consumer
            .node(&existing)
            .cloned()
            .ok_or_else(|| format!("Materialized asset has no component: {asset_key_text}"))?;
        let component = default_component(consumer, &root)
            .ok_or_else(|| format!("Materialized asset has no component: {asset_key_text}"))?;
        let component_set_id = if is_component_set(&root) {
            Some(node_id(&root))
        } else {
            None
        };
        let page_id = opt_str(&root.parent_id)
            .cloned()
            .unwrap_or_else(|| consumer.root_id().clone());
        return Ok(MaterializedLibraryAsset {
            component_id: component,
            component_set_id,
            page_id,
            created: false,
        });
    }

    let assets = assets_of(manifest)?;
    let Some(descriptor) = descriptor_for(&assets, asset_key_text) else {
        let identity = library_asset_identity_key(&library_id_text, asset_key_text)?;
        return Err(format!("Library asset not found: {identity}"));
    };
    let page = consumer.library_definitions_page()?;
    let mut mapped_ids: IndexMap<JsString, JsString> = IndexMap::new();
    for root in library_dependency_roots(revision_graph, descriptor)? {
        copy_library_tree(revision_graph, consumer, &root, &page, &mut mapped_ids)?;
    }
    mark_definitions(consumer, revision_graph, manifest, &mapped_ids)?;
    copy_images(revision_graph, consumer, &mapped_ids);

    let root = string_of(&prop(descriptor, "sourceNodeId"))
        .and_then(|id| mapped_ids.get(&id).cloned())
        .and_then(|id| consumer.node(&id).cloned());
    let Some(root) = root else {
        return Err(format!(
            "Failed to materialize library asset: {asset_key_text}"
        ));
    };
    let component = default_component(consumer, &root)
        .ok_or_else(|| format!("Library asset has no component: {asset_key_text}"))?;
    let component_set_id = if is_component_set(&root) {
        Some(node_id(&root))
    } else {
        None
    };
    Ok(MaterializedLibraryAsset {
        component_id: component,
        component_set_id,
        page_id: page,
        created: true,
    })
}
