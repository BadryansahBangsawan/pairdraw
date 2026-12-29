//! The Rust port of `runLibraryScript` (`rust/parity/core/library/driver.ts`): the value-level library
//! codec and stored schemas over marker JSON. Chained functions and error text follow the TS
//! exports they stand for.

#![forbid(unsafe_code)]

use std::collections::HashSet;

use core_library::validate::LibraryError;
use core_library::{schemas, stored};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Map, Value};

type R<T> = Result<T, String>;

const DEFAULT_NOW: &str = "2026-01-01T00:00:00.000Z";

fn harness_now() -> String {
    if let Ok(raw) = std::env::var("RUST_ANYTHING_NOW_MS")
        && let Ok(ms) = raw.parse::<i64>()
    {
        return core_library::util::iso_from_millis(ms);
    }
    core_library::util::now_iso()
}

fn clock_field(op: &JsValue) -> String {
    match optional_field(op, "now") {
        JsValue::String(units) => String::from_utf16_lossy(&units),
        _ => DEFAULT_NOW.to_owned(),
    }
}

fn js_value_text(value: &JsValue) -> String {
    match value {
        JsValue::String(units) => String::from_utf16_lossy(units),
        other => js_text(other),
    }
}

fn field_text(op: &JsValue, key: &str) -> R<String> {
    Ok(js_value_text(&field(op, key)?))
}

fn optional_field(op: &JsValue, key: &str) -> JsValue {
    stored::own(op, key).unwrap_or(JsValue::Undefined)
}

fn revision_parts(value: &JsValue) -> R<(JsValue, Graph)> {
    let manifest = stored::own(value, "manifest").unwrap_or(JsValue::Undefined);
    let graph = core_library::revision::deserialize_revision(value)?;
    Ok((manifest, graph))
}

fn empty_object() -> JsValue {
    JsValue::Object(JsObject::new())
}

fn id_tokens(graph: &Graph) -> Vec<(Vec<u16>, Vec<u16>)> {
    graph
        .nodes()
        .enumerate()
        .map(|(index, node)| {
            let id = node.id.value().map(|id| id.0.clone()).unwrap_or_default();
            let token = format!("n{index}").encode_utf16().collect();
            (id, token)
        })
        .collect()
}

fn swap_ids(value: &JsValue, ids: &[(Vec<u16>, Vec<u16>)]) -> JsValue {
    match value {
        JsValue::String(units) => ids.iter().find(|(id, _)| id == units).map_or_else(
            || value.clone(),
            |(_, token)| JsValue::String(token.clone()),
        ),
        JsValue::Array(items) => {
            JsValue::Array(items.iter().map(|item| swap_ids(item, ids)).collect())
        }
        JsValue::Map(entries) => JsValue::Map(
            entries
                .iter()
                .map(|(key, item)| (swap_ids(key, ids), swap_ids(item, ids)))
                .collect(),
        ),
        JsValue::Set(items) => JsValue::Set(items.iter().map(|item| swap_ids(item, ids)).collect()),
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            for (key, item) in object.iter() {
                let next_key: Vec<u16> = ids
                    .iter()
                    .find(|(id, _)| id.as_slice() == key)
                    .map_or_else(|| key.to_vec(), |(_, token)| token.clone());
                out.insert(next_key.as_slice(), swap_ids(item, ids));
            }
            JsValue::Object(out)
        }
        _ => value.clone(),
    }
}

fn raw_root_of(value: &JsValue) -> Option<JsValue> {
    let graph = stored::own(value, "graph")?;
    match &graph {
        JsValue::Object(object) => {
            Some(object.get("rootId").cloned().unwrap_or(JsValue::Undefined))
        }
        _ => None,
    }
}

fn normalized_graph(graph: &Graph) -> R<JsValue> {
    normalized_graph_with_root(graph, None)
}

fn normalized_graph_with_root(graph: &Graph, raw_root: Option<&JsValue>) -> R<JsValue> {
    let serialized =
        core_library::stored::serialize_typed_revision_with_raw(&empty_object(), graph)?;
    let serialized = match (raw_root, serialized) {
        (Some(root), JsValue::Object(mut object)) => {
            if let Some(JsValue::Object(graph)) = object.get_mut("graph") {
                graph.insert("rootId", root.clone());
            }
            JsValue::Object(object)
        }
        (_, other) => other,
    };
    Ok(swap_ids(&serialized, &id_tokens(graph)))
}

fn strip_asset(asset: &JsValue) -> JsValue {
    match asset {
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            for (key, value) in object.iter() {
                if String::from_utf16_lossy(key) != "sourceNodeId" {
                    out.insert(key, value.clone());
                }
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

fn strip_manifest(manifest: &JsValue) -> JsValue {
    match manifest {
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            for (key, value) in object.iter() {
                if String::from_utf16_lossy(key) == "assets"
                    && let JsValue::Array(items) = value
                {
                    out.insert(key, JsValue::Array(items.iter().map(strip_asset).collect()));
                } else {
                    out.insert(key, value.clone());
                }
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

fn portable_graph(graph: &Graph) -> R<JsValue> {
    let serialized = stored::serialize_typed_revision_with_raw(&JsValue::Null, graph)?;
    Ok(stored::own(&serialized, "graph").unwrap_or(JsValue::Undefined))
}

fn revision_summary(manifest: &JsValue, graph: &Graph) -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("manifest", strip_manifest(manifest)),
        ("nodeCount", JsValue::Number(graph.nodes().count() as f64)),
        ("imageCount", JsValue::Number(graph.images.len() as f64)),
    ]))
}

fn strip_change(change: &JsValue) -> JsValue {
    let kind = optional_field(change, "kind");
    let kind_text = js_value_text(&kind);
    if kind_text == "added" || kind_text == "removed" {
        JsValue::Object(JsObject::from_iter([
            ("kind", kind),
            ("asset", strip_asset(&optional_field(change, "asset"))),
        ]))
    } else {
        JsValue::Object(JsObject::from_iter([
            ("kind", kind),
            ("previous", strip_asset(&optional_field(change, "previous"))),
            ("asset", strip_asset(&optional_field(change, "asset"))),
        ]))
    }
}

fn pairs_of(value: Option<&JsValue>) -> IndexMap<JsString, JsString> {
    let mut map = IndexMap::new();
    if let Some(JsValue::Array(items)) = value {
        for item in items {
            if let JsValue::Array(pair) = item
                && let [JsValue::String(key), JsValue::String(value)] = pair.as_slice()
            {
                map.insert(JsString(key.clone()), JsString(value.clone()));
            }
        }
    }
    map
}

fn string_set(value: Option<&JsValue>) -> Option<HashSet<String>> {
    match value {
        Some(JsValue::Array(items)) => Some(
            items
                .iter()
                .filter_map(|item| match item {
                    JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

fn enabled_libraries_value(graph: &Graph) -> JsValue {
    JsValue::Array(
        graph
            .enabled_libraries
            .iter()
            .map(|(key, value)| JsValue::Array(vec![JsValue::String(key.0.clone()), value.clone()]))
            .collect(),
    )
}

fn error_object(error: &LibraryError) -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("name", JsValue::string(error.class_name())),
        ("message", JsValue::string(&error.message())),
        ("isNotFound", JsValue::Bool(error.is_not_found())),
        ("isIntegrity", JsValue::Bool(error.is_integrity())),
    ]))
}

fn error_entry(error: &LibraryError) -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("ok", JsValue::Bool(false)),
        ("error", error_object(error)),
    ]))
}

fn ok_entry(value: JsValue) -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("ok", JsValue::Bool(true)),
        ("value", value),
    ]))
}

fn optional_string(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        JsValue::Null | JsValue::Undefined => None,
        other => Some(js_text(other)),
    }
}

/// `String(value)` for the op name, as the TS driver prints it.
fn js_text(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => js_json::number_to_string(*n),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::Array(items) => items.iter().map(js_text).collect::<Vec<_>>().join(","),
        JsValue::Object(_) => "[object Object]".to_owned(),
        JsValue::Map(_) => "[object Map]".to_owned(),
        JsValue::Set(_) => "[object Set]".to_owned(),
        _ => String::new(),
    }
}

fn field(op: &JsValue, key: &str) -> R<JsValue> {
    stored::own(op, key).ok_or_else(|| format!("\"{key}\" is required"))
}

/// `runLibraryScript(script)`: a JSON list of ops, their results as encoded strings.
pub fn run_library_script(script: String) -> R<String> {
    run_library_script_inner(script).map_err(|message| match message.strip_prefix("Error: ") {
        Some(rest) => rest.to_owned(),
        None => message,
    })
}

fn run_library_script_inner(script: String) -> R<String> {
    let parsed: Value =
        serde_json::from_str(&script).map_err(|_| "invalid script JSON".to_owned())?;
    let Value::Array(ops) = parsed else {
        return Err("script is not a JSON list".into());
    };
    let mut results: Vec<String> = Vec::new();
    for raw in ops {
        let json = serde_json::to_string(&raw).map_err(|error| error.to_string())?;
        let op = decode_marker(&serde_json::from_str(&json).map_err(|e| e.to_string())?)?;
        if !matches!(op, JsValue::Object(_)) {
            return Err("op is not an object".into());
        }
        let name = js_text(&stored::own(&op, "op").unwrap_or(JsValue::Undefined));
        let encoded = match name.as_str() {
            "deserializeRevision" => {
                let revision = field(&op, "revision")?;
                core_library::revision::deserialize_revision(&revision)?;
                core_library::revision::dump_revision(&revision)
            }
            "validateRevision" => {
                let revision = field(&op, "revision")?;
                let graph = core_library::revision::deserialize_revision(&revision)?;
                match core_library::validate::validate_revision(&revision, &graph) {
                    Ok(()) => JsValue::Object(js_value::JsObject::from_iter([(
                        "ok",
                        JsValue::Bool(true),
                    )])),
                    Err(message) => {
                        return Err(format!("LibraryRevisionIntegrityError: {message}"));
                    }
                }
            }
            "canonicalCreate" => core_library::create::create_canonicals(&field(&op, "input")?)?,
            "createRevision" => {
                let now = harness_now();
                let (manifest, graph) =
                    core_library::create::create_revision_with_now(&field(&op, "input")?, &now)?;
                core_library::create::dump_create(&manifest, &graph)
            }
            "republishLibrary" => {
                let now = harness_now();
                let input = field(&op, "input")?;
                let (first_manifest, first_graph) =
                    core_library::create::create_revision_with_now(&input, &now)?;
                let mut second = match &input {
                    JsValue::Object(object) => object.clone(),
                    _ => JsObject::new(),
                };
                second.insert("graph", portable_graph(&first_graph)?);
                second.insert(
                    "previousRevisionId",
                    stored::own(&first_manifest, "revisionId").unwrap_or(JsValue::Undefined),
                );
                let (second_manifest, second_graph) =
                    core_library::create::create_revision_with_now(&JsValue::Object(second), &now)?;
                JsValue::Object(JsObject::from_iter([
                    ("first", revision_summary(&first_manifest, &first_graph)),
                    ("second", revision_summary(&second_manifest, &second_graph)),
                    ("graph", normalized_graph(&second_graph)?),
                ]))
            }
            "republishAfterEdit" => {
                let now = clock_field(&op);
                let first_input = field(&op, "first")?;
                let source_graph =
                    core_library::revision::deserialize_revision(&field(&op, "sourceGraph")?)?;
                let (first_manifest, first_graph) =
                    core_library::create::create_revision_with_now(&first_input, &now)?;
                let selected: Vec<String> = match field(&op, "selectedAssetKeys")? {
                    JsValue::Array(items) => items
                        .iter()
                        .filter_map(|item| match item {
                            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let name = field(&op, "name")?;
                let description = optional_field(&op, "description");
                let published_at = optional_field(&op, "publishedAt");
                let (selective_manifest, selective_graph) =
                    core_library::selective::create_selective_library_revision_with_now(
                        &first_manifest,
                        &first_graph,
                        &source_graph,
                        &selected,
                        &name,
                        &description,
                        &published_at,
                        &now,
                    )?;
                let asset_node_ids: Vec<JsValue> = match stored::own(&selective_manifest, "assets")
                {
                    Some(JsValue::Array(assets)) => assets
                        .iter()
                        .map(|asset| {
                            stored::own(asset, "sourceNodeId").unwrap_or(JsValue::Undefined)
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let final_input = JsValue::Object(JsObject::from_iter([
                    (
                        "libraryId",
                        stored::own(&selective_manifest, "libraryId").unwrap_or(JsValue::Undefined),
                    ),
                    (
                        "name",
                        stored::own(&selective_manifest, "name").unwrap_or(JsValue::Undefined),
                    ),
                    ("graph", portable_graph(&selective_graph)?),
                    (
                        "previousRevisionId",
                        stored::own(&selective_manifest, "revisionId")
                            .unwrap_or(JsValue::Undefined),
                    ),
                    (
                        "publishedAt",
                        stored::own(&selective_manifest, "publishedAt")
                            .unwrap_or(JsValue::Undefined),
                    ),
                    (
                        "description",
                        stored::own(&selective_manifest, "description")
                            .unwrap_or(JsValue::Undefined),
                    ),
                    ("assetNodeIds", JsValue::Array(asset_node_ids)),
                ]));
                let (republished_manifest, republished_graph) =
                    core_library::create::create_revision_with_now(&final_input, &now)?;
                JsValue::Object(JsObject::from_iter([
                    ("first", revision_summary(&first_manifest, &first_graph)),
                    (
                        "selective",
                        revision_summary(&selective_manifest, &selective_graph),
                    ),
                    (
                        "republished",
                        revision_summary(&republished_manifest, &republished_graph),
                    ),
                    ("graph", normalized_graph(&republished_graph)?),
                ]))
            }
            "roundTripRevision" => {
                let revision = field(&op, "revision")?;
                let graph_value = stored::own(&revision, "graph").unwrap_or(JsValue::Undefined);
                if let Some(JsValue::Array(pairs)) = stored::own(&graph_value, "nodes") {
                    for pair in pairs {
                        let JsValue::Array(pair) = pair else { continue };
                        let [_, node] = pair.as_slice() else {
                            continue;
                        };
                        core_library::revision::check_typed_node(node)?;
                    }
                }
                let graph = core_library::revision::deserialize_revision(&revision)?;
                let manifest = stored::own(&revision, "manifest").unwrap_or(JsValue::Undefined);
                stored::serialize_typed_revision_with_raw(&manifest, &graph)?
            }
            "serializeRevision" => stored::serialize_revision(&field(&op, "revision")?)?,
            "encodeStoredRevision" => stored::encode_stored_revision(&field(&op, "revision")?)?,
            "decodeStoredValue" => stored::decode_stored_value(&field(&op, "value")?)?,
            "parseStoredRevisionSchema" => schemas::parse_stored_revision(&field(&op, "value")?)?,
            "parseLibrarySummarySchema" => schemas::parse_summary(&field(&op, "value")?),
            "parseStoredLatestManifestSchema" => {
                schemas::parse_latest_manifest(&field(&op, "value")?)
            }
            "diffLibraryManifests" => core_library::diff::diff_library_manifests(
                &field(&op, "previous")?,
                &field(&op, "next")?,
            )?,
            "summarizeLibraryUpdate" => core_library::update::summarize_library_update(
                &field(&op, "current")?,
                &field(&op, "latest")?,
            )?,
            "libraryUpdateImpact" => {
                core_library::update::library_update_impact(&field(&op, "updates")?)?
            }
            "planLibraryInstanceUpdates" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                core_library::update::plan_library_instance_updates(
                    &graph,
                    &field(&op, "libraryId")?,
                    &field(&op, "previousRevisionId")?,
                    &field(&op, "nextRevisionId")?,
                    &field(&op, "descriptors")?,
                )?
            }
            "planOutdatedLibraryInstances" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                let revision = field(&op, "revision")?;
                let manifest = stored::own(&revision, "manifest").unwrap_or(JsValue::Undefined);
                let asset_keys = string_set(stored::own(&op, "assetKeys").as_ref());
                let instance_ids = string_set(stored::own(&op, "instanceIds").as_ref());
                core_library::instance_updates::plan_outdated_library_instances(
                    &graph,
                    &manifest,
                    asset_keys.as_ref(),
                    instance_ids.as_ref(),
                )?
            }
            "libraryAssetKeyForComponent" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                let component_id =
                    JsString(field_text(&op, "componentId")?.encode_utf16().collect());
                match core_library::instance_updates::library_asset_key_for_component(
                    &graph,
                    &component_id,
                ) {
                    Some(key) => JsValue::String(key.0),
                    None => JsValue::Null,
                }
            }
            "findLibraryDefinition" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                let library_id = field_text(&op, "libraryId")?;
                let asset_key = field_text(&op, "assetKey")?;
                let revision_id = field_text(&op, "revisionId")?;
                match core_library::definitions::find_library_definition(
                    &graph,
                    &library_id,
                    &asset_key,
                    &revision_id,
                ) {
                    Some(id) => JsValue::String(id.0),
                    None => JsValue::Null,
                }
            }
            "libraryDependencyRoots" => {
                let (_, graph) = revision_parts(&field(&op, "revision")?)?;
                let descriptor = field(&op, "descriptor")?;
                let roots =
                    core_library::materialize::library_dependency_roots(&graph, &descriptor)?;
                JsValue::Array(roots.into_iter().map(|id| JsValue::String(id.0)).collect())
            }
            "copyLibraryTree" => {
                let (_, source) = revision_parts(&field(&op, "source")?)?;
                let target_value = field(&op, "target")?;
                let raw_root = raw_root_of(&target_value);
                let (_, mut target) = revision_parts(&target_value)?;
                let mut mapped = pairs_of(stored::own(&op, "mapped").as_ref());
                let source_id = JsString(field_text(&op, "sourceId")?.encode_utf16().collect());
                let parent_id = JsString(field_text(&op, "parentId")?.encode_utf16().collect());
                core_library::materialize::copy_library_tree(
                    &source,
                    &mut target,
                    &source_id,
                    &parent_id,
                    &mut mapped,
                )?;
                JsValue::Object(JsObject::from_iter([(
                    "graph",
                    normalized_graph_with_root(&target, raw_root.as_ref())?,
                )]))
            }
            "remapCopiedReferences" => {
                let graph_value = field(&op, "graph")?;
                let raw_root = raw_root_of(&graph_value);
                let mut graph = core_library::revision::deserialize_revision(&graph_value)?;
                let mapped = pairs_of(stored::own(&op, "mapped").as_ref());
                let follow = matches!(
                    stored::own(&op, "followTextLinks"),
                    Some(JsValue::Bool(true))
                );
                core_library::copied_references::remap_copied_references(
                    &mut graph, &mapped, follow,
                )?;
                JsValue::Object(JsObject::from_iter([(
                    "graph",
                    normalized_graph_with_root(&graph, raw_root.as_ref())?,
                )]))
            }
            "materializeLibraryAsset" => {
                let consumer_value = field(&op, "consumer")?;
                let raw_root = raw_root_of(&consumer_value);
                let mut consumer = core_library::revision::deserialize_revision(&consumer_value)?;
                let (manifest, revision_graph) = revision_parts(&field(&op, "revision")?)?;
                let asset_key = field_text(&op, "assetKey")?;
                let materialized = core_library::materialize::materialize_library_asset(
                    &mut consumer,
                    &manifest,
                    &revision_graph,
                    &asset_key,
                )?;
                let ids = id_tokens(&consumer);
                let page_id = if materialized.page_id.0.is_empty()
                    && matches!(raw_root, Some(JsValue::Null) | Some(JsValue::Undefined))
                {
                    raw_root.clone().unwrap_or(JsValue::Null)
                } else {
                    JsValue::String(materialized.page_id.0.clone())
                };
                let result = JsValue::Object(JsObject::from_iter([
                    (
                        "componentId",
                        JsValue::String(materialized.component_id.0.clone()),
                    ),
                    (
                        "componentSetId",
                        materialized
                            .component_set_id
                            .as_ref()
                            .map_or(JsValue::Null, |id| JsValue::String(id.0.clone())),
                    ),
                    ("pageId", page_id),
                    ("created", JsValue::Bool(materialized.created)),
                ]));
                JsValue::Object(JsObject::from_iter([
                    ("result", swap_ids(&result, &ids)),
                    (
                        "graph",
                        normalized_graph_with_root(&consumer, raw_root.as_ref())?,
                    ),
                    ("enabledLibraries", enabled_libraries_value(&consumer)),
                ]))
            }
            "publishableLibraryRoots" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                JsValue::Array(
                    core_library::asset_keys::publishable_library_roots(&graph)
                        .into_iter()
                        .map(|id| JsValue::String(id.0))
                        .collect(),
                )
            }
            "existingAssetKey" => {
                let node = field(&op, "node")?;
                let component_key =
                    stored::own(&node, "componentKey").unwrap_or(JsValue::Undefined);
                if !ops::nullish(&component_key) {
                    component_key
                } else {
                    let source_key =
                        stored::own(&node, "sourceLibraryKey").unwrap_or(JsValue::Undefined);
                    if !ops::nullish(&source_key) {
                        source_key
                    } else {
                        stored::own(&node, "publishId").unwrap_or(JsValue::Undefined)
                    }
                }
            }
            "ensureLibraryAssetKeys" => {
                let graph_value = field(&op, "graph")?;
                let raw_root = raw_root_of(&graph_value);
                let mut graph = core_library::revision::deserialize_revision(&graph_value)?;
                let asset_node_ids: Option<Vec<String>> = match stored::own(&op, "assetNodeIds") {
                    Some(JsValue::Array(items)) => Some(
                        items
                            .iter()
                            .filter_map(|item| match item {
                                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                };
                let assignments = core_library::asset_keys::ensure_library_asset_keys(
                    &mut graph,
                    asset_node_ids.as_deref(),
                )?;
                let ids = id_tokens(&graph);
                let assignment_values: Vec<JsValue> = assignments
                    .iter()
                    .map(|assignment| {
                        swap_ids(
                            &JsValue::Object(JsObject::from_iter([
                                ("nodeId", JsValue::String(assignment.node_id.0.clone())),
                                ("assetKey", JsValue::String(assignment.asset_key.0.clone())),
                                ("existing", JsValue::Bool(assignment.existing)),
                            ])),
                            &ids,
                        )
                    })
                    .collect();
                JsValue::Object(JsObject::from_iter([
                    ("assignments", JsValue::Array(assignment_values)),
                    (
                        "graph",
                        normalized_graph_with_root(&graph, raw_root.as_ref())?,
                    ),
                ]))
            }
            "duplicateLibraryAssetKeys" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                let duplicates = core_library::asset_keys::duplicate_library_asset_keys(&graph);
                JsValue::Map(
                    duplicates
                        .into_iter()
                        .map(|(key, ids)| {
                            (
                                JsValue::String(key.0),
                                JsValue::Array(
                                    ids.into_iter().map(|id| JsValue::String(id.0)).collect(),
                                ),
                            )
                        })
                        .collect(),
                )
            }
            "readSourceLibraryPublication" => {
                let graph = core_library::revision::deserialize_revision(&field(&op, "graph")?)?;
                core_library::source_publication::read_source_library_publication(&graph)
                    .unwrap_or(JsValue::Null)
            }
            "writeSourceLibraryPublication" => {
                let graph_value = field(&op, "graph")?;
                let raw_root = raw_root_of(&graph_value);
                let mut graph = core_library::revision::deserialize_revision(&graph_value)?;
                let publication = field(&op, "publication")?;
                core_library::source_publication::write_source_library_publication(
                    &mut graph,
                    &publication,
                )?;
                JsValue::Object(JsObject::from_iter([(
                    "graph",
                    normalized_graph_with_root(&graph, raw_root.as_ref())?,
                )]))
            }
            "discoverPublishableLibraryChanges" => {
                let previous = field(&op, "previous")?;
                let source_graph =
                    core_library::revision::deserialize_revision(&field(&op, "sourceGraph")?)?;
                let (manifest, graph, changes) =
                    core_library::selective::discover_publishable_library_changes(
                        &previous,
                        &source_graph,
                    )?;
                let changes = match changes {
                    JsValue::Array(items) => items.iter().map(strip_change).collect(),
                    _ => Vec::new(),
                };
                JsValue::Object(JsObject::from_iter([
                    ("current", revision_summary(&manifest, &graph)),
                    ("changes", JsValue::Array(changes)),
                ]))
            }
            "createSelectiveLibraryRevision" => {
                let previous = field(&op, "previous")?;
                let previous_manifest =
                    stored::own(&previous, "manifest").unwrap_or(JsValue::Undefined);
                let previous_graph = core_library::revision::deserialize_revision(&previous)?;
                let source_graph =
                    core_library::revision::deserialize_revision(&field(&op, "sourceGraph")?)?;
                let selected: Vec<String> = match field(&op, "selectedAssetKeys")? {
                    JsValue::Array(items) => items
                        .iter()
                        .filter_map(|item| match item {
                            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let name = field(&op, "name")?;
                let description = optional_field(&op, "description");
                let published_at = optional_field(&op, "publishedAt");
                let now = clock_field(&op);
                let (manifest, graph) =
                    core_library::selective::create_selective_library_revision_with_now(
                        &previous_manifest,
                        &previous_graph,
                        &source_graph,
                        &selected,
                        &name,
                        &description,
                        &published_at,
                        &now,
                    )?;
                JsValue::Object(JsObject::from_iter([
                    ("revision", revision_summary(&manifest, &graph)),
                    ("graph", normalized_graph(&graph)?),
                ]))
            }
            "memoryCatalog" => {
                let actions = match field(&op, "actions")? {
                    JsValue::Array(items) => items,
                    _ => Vec::new(),
                };
                let mut catalog = core_library::registry::MemoryLibraryCatalog::new();
                let now = clock_field(&op);
                let mut out = Vec::new();
                for action in &actions {
                    let name = js_value_text(&optional_field(action, "action"));
                    let result: Result<JsValue, LibraryError> = match name.as_str() {
                        "list" => catalog
                            .list_libraries()
                            .map_err(LibraryError::from_js_error),
                        "get" => {
                            let library_id =
                                stored::own(action, "libraryId").unwrap_or(JsValue::Undefined);
                            let revision_id = stored::own(action, "revisionId");
                            catalog
                                .get_revision(&library_id, revision_id.as_ref())
                                .map(|(manifest, graph)| revision_summary(&manifest, &graph))
                        }
                        "publish" => {
                            let input = stored::own(action, "input").unwrap_or(JsValue::Undefined);
                            catalog
                                .publish_revision_with_now(&input, &now)
                                .map(|(manifest, graph)| revision_summary(&manifest, &graph))
                        }
                        other => Err(LibraryError::Message(format!(
                            "unknown catalog action {other}"
                        ))),
                    };
                    out.push(match result {
                        Ok(value) => ok_entry(value),
                        Err(error) => error_entry(&error),
                    });
                }
                JsValue::Array(out)
            }
            "publishBasicsLibrary" => {
                let mut catalog = core_library::registry::MemoryLibraryCatalog::new();
                let published_at = optional_string(&optional_field(&op, "publishedAt"));
                let (manifest, graph) = core_library::builtin::publish_basics_library(
                    &mut catalog,
                    published_at.as_deref(),
                )
                .map_err(|error| LibraryError::from_js_error(error).to_wire())?;
                JsValue::Object(JsObject::from_iter([
                    ("revision", revision_summary(&manifest, &graph)),
                    ("catalog", catalog.list_libraries()?),
                ]))
            }
            "errorPredicates" => {
                let mut out: Vec<JsValue> = Vec::new();
                let revision = field(&op, "revision")?;
                match core_library::revision::deserialize_revision(&revision) {
                    Ok(graph) => {
                        match core_library::validate::validate_library_revision(&revision, &graph) {
                            Ok(()) => out.push(predicate_none()),
                            Err(error) => out.push(error_predicate_entry(&error)),
                        }
                    }
                    Err(error) => {
                        out.push(error_predicate_entry(&LibraryError::from_js_error(error)))
                    }
                }
                let catalog = core_library::registry::MemoryLibraryCatalog::new();
                let missing = JsString("missing".encode_utf16().collect());
                match catalog.get_revision(&JsValue::String(missing.0), None) {
                    Ok(_) => out.push(predicate_none()),
                    Err(error) => out.push(error_predicate_entry(&error)),
                }
                for text in [
                    "plain",
                    "LibraryRevisionNotFoundError: fake",
                    "LibraryRevisionIntegrityError: fake",
                ] {
                    out.push(error_predicate_entry(&LibraryError::Message(
                        text.to_owned(),
                    )));
                }
                JsValue::Array(out)
            }
            other => return Err(format!("unknown op \"{other}\"")),
        };
        results.push(encode(&encoded));
    }
    serde_json::to_string(&results).map_err(|error| error.to_string())
}

fn predicate_none() -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("name", JsValue::Null),
        ("message", JsValue::Null),
        ("integrity", JsValue::Bool(false)),
        ("notFound", JsValue::Bool(false)),
    ]))
}

fn error_predicate_entry(error: &LibraryError) -> JsValue {
    JsValue::Object(JsObject::from_iter([
        ("name", JsValue::string(error.class_name())),
        ("message", JsValue::string(&error.message())),
        ("integrity", JsValue::Bool(error.is_integrity())),
        ("notFound", JsValue::Bool(error.is_not_found())),
    ]))
}

/// The parity driver's `decode` markers: `$map`, `$bytes` (only as a byte array), `$undefined`,
/// `$num`, `$object`, `$set`, `$buffer` and `$utf16`. A `$bytes` with any other value stays a
/// plain object, as the TS decoder leaves it.
fn decode_marker(json: &Value) -> R<JsValue> {
    match json {
        Value::Null => Ok(JsValue::Null),
        Value::Bool(b) => Ok(JsValue::Bool(*b)),
        Value::Number(n) => Ok(JsValue::Number(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(units) => Ok(JsValue::String(units.encode_utf16().collect())),
        Value::Array(items) => Ok(JsValue::Array(
            items.iter().map(decode_marker).collect::<Result<_, _>>()?,
        )),
        Value::Object(entries) => {
            if entries.len() == 1 {
                let Some((key, inner)) = entries.iter().next() else {
                    return Ok(JsValue::Undefined);
                };
                match (key.as_str(), inner) {
                    ("$undefined", Value::Bool(true)) => return Ok(JsValue::Undefined),
                    ("$object", Value::Object(inner)) => {
                        return object_marker(inner);
                    }
                    ("$map", Value::Array(pairs)) => {
                        let mut map = Vec::new();
                        for pair in pairs {
                            let Value::Array(pair) = pair else { continue };
                            let [k, v] = pair.as_slice() else { continue };
                            let mut key = decode_marker(k)?;
                            if let JsValue::Number(n) = &mut key {
                                *n += 0.0;
                            }
                            map.push((key, decode_marker(v)?));
                        }
                        return Ok(JsValue::Map(map));
                    }
                    ("$set", Value::Array(items)) => {
                        return Ok(JsValue::Set(
                            items.iter().map(decode_marker).collect::<Result<_, _>>()?,
                        ));
                    }
                    ("$bytes", Value::Array(items)) => {
                        let bytes = items.iter().map(byte_of).collect::<Option<Vec<u8>>>();
                        if let Some(bytes) = bytes {
                            return Ok(JsValue::Bytes(bytes));
                        }
                    }
                    ("$buffer", Value::Array(items)) => {
                        let bytes = items.iter().map(byte_of).collect::<Option<Vec<u8>>>();
                        if let Some(bytes) = bytes {
                            return Ok(JsValue::Bytes(bytes));
                        }
                    }
                    ("$num", Value::String(kind)) => {
                        return Ok(match kind.as_str() {
                            "NaN" => JsValue::Number(f64::NAN),
                            "Infinity" => JsValue::Number(f64::INFINITY),
                            "-Infinity" => JsValue::Number(f64::NEG_INFINITY),
                            "-0" => JsValue::Number(-0.0),
                            _ => JsValue::Undefined,
                        });
                    }
                    _ => {}
                }
            }
            object_marker(entries)
        }
    }
}

fn object_marker(entries: &Map<String, Value>) -> R<JsValue> {
    let mut object = js_value::JsObject::new();
    for (key, value) in entries {
        object.insert(key.as_str(), decode_marker(value)?);
    }
    Ok(JsValue::Object(object))
}

/// The parity `encode`: plain JSON, `undefined` and `-0`/NaN markers, `Map`/`Set`/bytes markers.
/// Unlike `js_value::to_marker_json`, a plain object that happens to look like a marker is written
/// as it is, which the library codec uses for its `{$bytes: base64}` tags.
fn encode(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "{\"$undefined\":true}".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => sg_json_number(*n),
        JsValue::String(units) => {
            if char::decode_utf16(units.iter().copied()).all(|c| c.is_ok()) {
                String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(units.clone())))
            } else {
                let items: Vec<String> = units.iter().map(|u| u.to_string()).collect();
                format!("{{\"$utf16\":[{}]}}", items.join(","))
            }
        }
        JsValue::BigInt(text) => format!(
            "{{\"$bigint\":{}}}",
            String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
                text.encode_utf16().collect()
            )))
        ),
        JsValue::Array(items) => format!(
            "[{}]",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| {
                    let key = String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
                        key.to_vec(),
                    )));
                    format!("{key}:{}", encode(item))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        JsValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(key, item)| format!("[{},{}]", encode(key), encode(item)))
                .collect();
            format!("{{\"$map\":[{}]}}", parts.join(","))
        }
        JsValue::Set(items) => format!(
            "{{\"$set\":[{}]}}",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => format!(
            "{{\"$bytes\":[{}]}}",
            bytes
                .iter()
                .map(|b| b.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => "{\"$undefined\":true}".to_owned(),
    }
}

fn sg_json_number(n: f64) -> String {
    if n.is_nan() {
        return "{\"$num\":\"NaN\"}".to_owned();
    }
    if n == f64::INFINITY {
        return "{\"$num\":\"Infinity\"}".to_owned();
    }
    if n == f64::NEG_INFINITY {
        return "{\"$num\":\"-Infinity\"}".to_owned();
    }
    if n == 0.0 && n.is_sign_negative() {
        return "{\"$num\":\"-0\"}".to_owned();
    }
    js_json::number_to_string(n)
}

/// `isByte`: an integer number from 0 to 255, as `100.0` counts too.
fn byte_of(item: &Value) -> Option<u8> {
    let n = item.as_f64()?;
    if n.fract() != 0.0 || !(0.0..=255.0).contains(&n) {
        return None;
    }
    Some(n as u8)
}
