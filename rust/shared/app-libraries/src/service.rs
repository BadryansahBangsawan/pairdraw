//! `src/app/libraries/service.ts`: `LibraryService`, the library manager the libraries panel and
//! publish dialog call, with the Vue refs as plain state.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use core_editor::Editor;
use core_editor::libraries::{EnabledLibraryBinding, enabled_library_binding};
use core_library::materialize::MaterializedLibraryAsset;
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, Record};

use crate::catalog::{LibraryCatalog, PublishInput};
use crate::catalog_local::LocalLibraryCatalog;
use crate::catalog_routed::{
    CatalogHandle, IncludingBuiltinCatalog, RoutedLibraryCatalog, SharedCatalog,
};
use crate::preferences::{
    CatalogSource, read_library_priority, write_library_catalog_source, write_library_priority,
};
use crate::relink::{
    LibraryInstanceUpdate, LibraryRelinkResult, Materializer, MissingLibrary,
    find_missing_libraries, relink_missing_library, unless_missing,
};
use crate::revision::{Revision, Summary};
use crate::store::{Clock, SharedStore};
use crate::update_groups::{
    LibraryAssetUpdateGroup, page_id_for_node, scope_library_update_groups,
};
use crate::util::{
    array, js_str, node_kind, object, own, parse_date_ms, string_value, text_or_empty,
};
use crate::{LibraryError, Result};

/// `EnabledLibraryAsset` (`ComponentCatalogLibraryAsset`): one asset of a library, for the list.
#[derive(Clone, Debug, PartialEq)]
pub struct EnabledLibraryAsset {
    pub library_id: String,
    pub library_name: String,
    pub revision_id: String,
    pub asset: JsValue,
    pub enabled: bool,
    pub priority: f64,
}

impl EnabledLibraryAsset {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("libraryId", string_value(&self.library_id)),
            ("libraryName", string_value(&self.library_name)),
            ("revisionId", string_value(&self.revision_id)),
            ("asset", self.asset.clone()),
            ("enabled", JsValue::Bool(self.enabled)),
            ("priority", JsValue::Number(self.priority)),
        ])
    }
}

/// `listComponents(input)`.
#[derive(Clone, Debug, Default)]
pub struct ListComponentsInput {
    pub name: Option<String>,
    pub library_id: Option<String>,
    pub enabled_only: Option<bool>,
}

/// `ComponentCatalogInsertInput`.
#[derive(Clone, Debug, Default)]
pub struct InsertComponentInput {
    pub library_id: String,
    pub revision_id: Option<String>,
    pub asset_key: String,
    pub parent_id: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub variant_values: Option<Record<JsString>>,
}

/// The inserted layer and its component.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertedComponent {
    pub id: String,
    pub component_id: String,
}

impl InsertedComponent {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("id", string_value(&self.id)),
            ("componentId", string_value(&self.component_id)),
        ])
    }
}

/// `publish(input)` (`PublishLibraryInput` with the graph passed in).
#[derive(Clone, Debug, Default)]
pub struct PublishParams {
    pub library_id: String,
    pub name: String,
    pub description: Option<String>,
    pub previous_revision_id: Option<String>,
    pub asset_node_ids: Option<Vec<String>>,
    pub published_at: Option<String>,
}

/// `publishSelected(input)`.
#[derive(Clone, Debug, Default)]
pub struct PublishSelectedInput {
    pub library_id: String,
    pub name: String,
    pub description: Option<String>,
    pub selected_asset_keys: Vec<String>,
}

/// `discoverPublicationChanges(editor)`.
#[derive(Clone, Debug, PartialEq)]
pub struct PublicationChanges {
    pub publication: Option<JsValue>,
    pub changes: Vec<JsValue>,
}

impl PublicationChanges {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            (
                "publication",
                self.publication.clone().unwrap_or(JsValue::Null),
            ),
            ("changes", array(self.changes.clone())),
        ])
    }
}

#[derive(Default)]
struct UpdateUndoState {
    applied: Vec<LibraryInstanceUpdate>,
    created_root_ids: Vec<String>,
}

struct UpdateParams {
    library_id: String,
    current_revision_id: String,
    latest_revision_id: String,
    descriptors: JsValue,
    updatable_keys: Vec<String>,
    latest: Rc<Revision>,
    previous_binding: Option<EnabledLibraryBinding>,
}

struct ServiceCore {
    catalog: IncludingBuiltinCatalog,
    routed: Option<Rc<RefCell<RoutedLibraryCatalog>>>,
    store: SharedStore,
    clock: Clock,
    summaries: Vec<Summary>,
    enabled_assets: Vec<EnabledLibraryAsset>,
    updates: Vec<JsValue>,
    update_impacts: Vec<(String, JsValue)>,
    missing: Vec<MissingLibrary>,
    revision_cache: IndexMap<String, Revision>,
    bound: bool,
}

fn revision_cache_key(library_id: &str, revision_id: &str) -> String {
    format!("{library_id}\u{0}{revision_id}")
}

fn js_id(text: &str) -> JsString {
    JsString::from(text)
}

fn plan_values(value: &JsValue) -> Result<Vec<LibraryInstanceUpdate>> {
    let JsValue::Array(items) = value else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .map(LibraryInstanceUpdate::from_value)
        .collect())
}

fn manifest_revision_value(manifest: &JsValue) -> JsValue {
    object(vec![
        ("manifest", manifest.clone()),
        ("graph", JsValue::Undefined),
    ])
}

fn apply_binding_changes(
    editor: &mut Editor,
    graph: &mut Graph,
    before: &IndexMap<JsString, JsValue>,
) {
    if before == &graph.enabled_libraries {
        return;
    }
    let after = graph.enabled_libraries.clone();
    let deletes: Vec<JsString> = before
        .keys()
        .filter(|key| !after.contains_key(*key))
        .cloned()
        .collect();
    let sets: Vec<(JsString, JsString, bool)> = after
        .iter()
        .filter(|(key, value)| before.get(*key) != Some(*value))
        .map(|(key, value)| {
            let binding = EnabledLibraryBinding::from_value(value);
            (key.clone(), binding.revision_id, binding.enabled)
        })
        .collect();
    graph.enabled_libraries = before.clone();
    editor.update_enabled_libraries(graph, &deletes, &sets);
    graph.enabled_libraries = after;
}

impl ServiceCore {
    fn catalog_source(&self) -> CatalogSource {
        self.routed
            .as_ref()
            .map_or(CatalogSource::Local, |routed| routed.borrow().source())
    }

    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let libraries = self.catalog.list_libraries()?;
        self.summaries = libraries.clone();
        Ok(libraries)
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        if let Some(revision_id) = revision_id
            && let Some(cached) = self
                .revision_cache
                .get(&revision_cache_key(library_id, revision_id))
        {
            return cached.clone_revision();
        }
        let revision = self.catalog.get_revision(library_id, revision_id)?;
        let key = revision_cache_key(library_id, &revision.revision_id());
        let copy = revision.clone_revision()?;
        self.revision_cache.insert(key, revision);
        Ok(copy)
    }

    fn materialize_asset(
        editor: &mut Editor,
        graph: &mut Graph,
        revision: &Revision,
        asset_key: &str,
    ) -> Result<MaterializedLibraryAsset> {
        let before = graph.enabled_libraries.clone();
        let result = core_library::materialize::materialize_library_asset(
            graph,
            &revision.manifest,
            &revision.graph,
            asset_key,
        )
        .map_err(LibraryError::from_js_error);
        match result {
            Ok(materialized) => {
                apply_binding_changes(editor, graph, &before);
                Ok(materialized)
            }
            Err(error) => Err(error),
        }
    }

    fn materialize_public(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
        revision_id: &str,
        asset_key: &str,
    ) -> Result<MaterializedLibraryAsset> {
        let revision = self.get_revision(library_id, Some(revision_id))?;
        let result = Self::materialize_asset(editor, graph, &revision, asset_key)?;
        editor.request_render();
        Ok(result)
    }

    fn materialize_assets_static(
        editor: &mut Editor,
        graph: &mut Graph,
        revision: &Revision,
        asset_keys: &[String],
    ) -> Result<Vec<String>> {
        let existing: HashSet<JsString> = graph
            .nodes()
            .map(|node| node.id.value().cloned().unwrap_or_default())
            .collect();
        for asset_key in asset_keys {
            Self::materialize_asset(editor, graph, revision, asset_key)?;
        }
        let mut roots = Vec::new();
        for node in graph.nodes() {
            let id = node.id.value().cloned().unwrap_or_default();
            if existing.contains(&id) {
                continue;
            }
            let include = match &node.parent_id {
                Field::Value(Some(parent_id)) if !parent_id.0.is_empty() => {
                    match graph.node(parent_id) {
                        None => true,
                        Some(parent) => {
                            let parent_id = parent.id.value().cloned().unwrap_or_default();
                            existing.contains(&parent_id)
                        }
                    }
                }
                _ => true,
            };
            if include {
                roots.push(String::from_utf16_lossy(&id.0));
            }
        }
        Ok(roots)
    }

    fn refresh(&mut self, editor: &mut Editor, graph: &mut Graph) -> Result<()> {
        self.bound = true;
        let summaries = self.catalog.list_libraries()?;
        self.summaries = summaries;
        let mut available: HashSet<String> = HashSet::new();
        let mut assets = Vec::new();
        for value in graph.enabled_libraries.values() {
            let binding = EnabledLibraryBinding::from_value(value);
            if !binding.enabled {
                continue;
            }
            let library_id = String::from_utf16_lossy(&binding.library_id.0);
            let revision_id = String::from_utf16_lossy(&binding.revision_id.0);
            let revision = unless_missing(|| self.get_revision(&library_id, Some(&revision_id)))?;
            let Some(revision) = revision else {
                continue;
            };
            available.insert(library_id.clone());
            let library_name = revision.name();
            for asset in revision.assets() {
                assets.push(EnabledLibraryAsset {
                    library_id: library_id.clone(),
                    library_name: library_name.clone(),
                    revision_id: revision_id.clone(),
                    asset,
                    enabled: true,
                    priority: read_library_priority(&self.store, &library_id),
                });
            }
        }
        self.enabled_assets = assets;
        self.missing = find_missing_libraries(graph, &available);
        self.refresh_updates(editor, graph)
    }

    fn refresh_updates(&mut self, editor: &mut Editor, graph: &mut Graph) -> Result<()> {
        let current_page = String::from_utf16_lossy(&editor.state.current_page_id.0);
        let summaries: Vec<Summary> = self.summaries.clone();
        let summary_for = |library_id: &str| -> Option<Summary> {
            summaries
                .iter()
                .rev()
                .find(|summary| summary.library_id == library_id)
                .cloned()
        };
        let mut updates: Vec<JsValue> = Vec::new();
        let mut impacts: Vec<(String, JsValue)> = Vec::new();
        let missing: HashSet<String> = self.missing.iter().map(|m| m.library_id.clone()).collect();
        let bindings = core_editor::libraries::enabled_library_bindings(graph);
        for binding in bindings {
            let library_id = String::from_utf16_lossy(&binding.library_id.0);
            let revision_id = String::from_utf16_lossy(&binding.revision_id.0);
            if !binding.enabled || missing.contains(&library_id) {
                continue;
            }
            let Some(summary) = summary_for(&library_id) else {
                continue;
            };
            let latest_id = summary.latest_revision_id.clone();
            if latest_id != revision_id {
                let current = self.get_revision(&library_id, Some(&revision_id))?;
                let latest = self.get_revision(&library_id, Some(&latest_id))?;
                let update = core_library::update::summarize_library_update(
                    &manifest_revision_value(&current.manifest),
                    &manifest_revision_value(&latest.manifest),
                )
                .map_err(LibraryError::from_js_error)?;
                if !matches!(update, JsValue::Null | JsValue::Undefined) {
                    updates.push(update);
                    let current_keys: HashSet<String> = current.asset_keys().into_iter().collect();
                    let common: Vec<JsValue> = latest
                        .assets()
                        .into_iter()
                        .filter(|asset| current_keys.contains(&text_or_empty(asset, "key")))
                        .collect();
                    let plans = core_library::update::plan_library_instance_updates(
                        graph,
                        &string_value(&library_id),
                        &string_value(&revision_id),
                        &string_value(&latest_id),
                        &array(common),
                    )
                    .map_err(LibraryError::from_js_error)?;
                    let impact = core_library::update::library_update_impact(&plans)
                        .map_err(LibraryError::from_js_error)?;
                    impacts.push((library_id.clone(), impact));
                }
                continue;
            }
            let (groups, oldest_revision_id, latest) =
                self.outdated_for_library(graph, &current_page, &summary)?;
            let (Some(oldest_revision_id), Some(latest)) = (oldest_revision_id, latest) else {
                continue;
            };
            if groups.is_empty() {
                continue;
            }
            let outdated_keys: HashSet<String> =
                groups.iter().map(|group| group.asset_key.clone()).collect();
            let previous =
                unless_missing(|| self.get_revision(&library_id, Some(&oldest_revision_id)))?;
            let latest_assets: Vec<JsValue> = latest.assets();
            let latest_asset = |key: &str| -> Option<&JsValue> {
                latest_assets
                    .iter()
                    .rev()
                    .find(|asset| text_or_empty(asset, "key") == key)
            };
            let changes: Vec<JsValue> = match &previous {
                Some(previous) => {
                    let update = core_library::update::summarize_library_update(
                        &manifest_revision_value(&previous.manifest),
                        &manifest_revision_value(&latest.manifest),
                    )
                    .map_err(LibraryError::from_js_error)?;
                    match own(&update, "changes") {
                        Some(JsValue::Array(items)) => items
                            .into_iter()
                            .filter(|change| {
                                own(change, "asset")
                                    .map(|asset| {
                                        outdated_keys.contains(&text_or_empty(&asset, "key"))
                                    })
                                    .unwrap_or(false)
                            })
                            .collect(),
                        _ => Vec::new(),
                    }
                }
                None => groups
                    .iter()
                    .filter_map(|group| {
                        let asset = latest_asset(&group.asset_key)?.clone();
                        Some(object(vec![
                            ("kind", string_value("modified")),
                            ("previous", asset.clone()),
                            ("asset", asset),
                        ]))
                    })
                    .collect(),
            };
            updates.push(object(vec![
                ("libraryId", string_value(&library_id)),
                ("currentRevisionId", string_value(&oldest_revision_id)),
                ("latestRevisionId", string_value(&latest_id)),
                ("changes", array(changes)),
            ]));
            let affected: usize = groups.iter().map(|group| group.instance_ids.len()).sum();
            impacts.push((
                library_id.clone(),
                object(vec![
                    ("affectedInstanceCount", JsValue::Number(affected as f64)),
                    ("fallbackInstanceCount", JsValue::Number(0.0)),
                ]),
            ));
        }
        self.updates = updates;
        self.update_impacts = impacts;
        Ok(())
    }

    fn asset_hashes(
        &mut self,
        library_id: &str,
        revision_id: &str,
    ) -> Result<IndexMap<String, String>> {
        let revision = unless_missing(|| self.get_revision(library_id, Some(revision_id)))?;
        let mut out = IndexMap::new();
        if let Some(revision) = revision {
            for asset in revision.assets() {
                let key = text_or_empty(&asset, "key");
                let hash = text_or_empty(&asset, "contentHash");
                if let Some(slot) = out.get_mut(&key) {
                    *slot = hash;
                } else {
                    out.insert(key, hash);
                }
            }
        }
        Ok(out)
    }

    fn outdated_candidate(
        &self,
        graph: &Graph,
        node: &scene_graph::types::SceneNode,
        summary: &Summary,
        assets: &[(String, JsValue)],
    ) -> Result<Option<(String, String, String)>> {
        if node_kind(node) != "INSTANCE" {
            return Ok(None);
        }
        let component_id = match &node.component_id {
            Field::Value(Some(id)) if !id.0.is_empty() => id.clone(),
            _ => return Ok(None),
        };
        let node_id = node.id.value().cloned().unwrap_or_default();
        let hidden = graph
            .closest(&node_id, &mut |_, ancestor| {
                Ok(matches!(ancestor.internal_only.value(), Some(true)))
            })
            .map_err(LibraryError::from_js_error)?;
        if hidden.is_some() {
            return Ok(None);
        }
        let Some(component) = graph.node(&component_id) else {
            return Ok(None);
        };
        let Some(source) = core_library::util::library_source(component) else {
            return Ok(None);
        };
        let identity = &source.identity;
        if String::from_utf16_lossy(&identity.library_id.0) != summary.library_id
            || String::from_utf16_lossy(&identity.revision_id.0) == summary.latest_revision_id
        {
            return Ok(None);
        }
        let Some(asset_key) =
            core_library::instance_updates::library_asset_key_for_component(graph, &component_id)
        else {
            return Ok(None);
        };
        let asset_key = String::from_utf16_lossy(&asset_key.0);
        let Some((_, latest_asset)) = assets.iter().find(|(key, _)| *key == asset_key) else {
            return Ok(None);
        };
        Ok(Some((
            asset_key,
            String::from_utf16_lossy(&identity.revision_id.0),
            text_or_empty(latest_asset, "contentHash"),
        )))
    }

    fn outdated_for_library(
        &mut self,
        graph: &Graph,
        current_page_id: &str,
        summary: &Summary,
    ) -> Result<(
        Vec<LibraryAssetUpdateGroup>,
        Option<String>,
        Option<Revision>,
    )> {
        let latest = unless_missing(|| {
            self.get_revision(&summary.library_id, Some(&summary.latest_revision_id))
        })?;
        let Some(latest) = latest else {
            return Ok((Vec::new(), None, None));
        };
        let mut assets: Vec<(String, JsValue)> = Vec::new();
        for asset in latest.assets() {
            let key = text_or_empty(&asset, "key");
            if let Some(slot) = assets.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = asset;
            } else {
                assets.push((key, asset));
            }
        }
        let mut previous_assets_by_revision: IndexMap<String, IndexMap<String, String>> =
            IndexMap::new();
        let mut instances_by_asset: IndexMap<String, Vec<String>> = IndexMap::new();
        let mut outdated_revisions: Vec<String> = Vec::new();
        for node in graph.nodes() {
            let Some((asset_key, revision_id, content_hash)) =
                self.outdated_candidate(graph, node, summary, &assets)?
            else {
                continue;
            };
            if !previous_assets_by_revision.contains_key(&revision_id) {
                let hashes = self.asset_hashes(&summary.library_id, &revision_id)?;
                previous_assets_by_revision.insert(revision_id.clone(), hashes);
            }
            let previous_hash = previous_assets_by_revision
                .get(&revision_id)
                .and_then(|hashes| hashes.get(&asset_key));
            if previous_hash.is_some_and(|hash| *hash == content_hash) {
                continue;
            }
            if !outdated_revisions.contains(&revision_id) {
                outdated_revisions.push(revision_id.clone());
            }
            let id = node.id.value().cloned().unwrap_or_default();
            instances_by_asset
                .entry(asset_key)
                .or_default()
                .push(String::from_utf16_lossy(&id.0));
        }
        let oldest_revision_id =
            self.oldest_revision_id(&summary.library_id, &latest, &outdated_revisions)?;
        let mut groups = Vec::new();
        for (asset_key, instance_ids) in instances_by_asset {
            let Some((_, asset)) = assets.iter().find(|(key, _)| *key == asset_key) else {
                continue;
            };
            let current_page_count = instance_ids
                .iter()
                .filter(|instance_id| {
                    page_id_for_node(graph, instance_id).as_deref() == Some(current_page_id)
                })
                .count();
            groups.push(LibraryAssetUpdateGroup {
                library_id: summary.library_id.clone(),
                asset_key,
                name: text_or_empty(asset, "name"),
                all_pages_count: instance_ids.len(),
                instance_ids,
                current_page_count,
            });
        }
        Ok((groups, oldest_revision_id, Some(latest)))
    }

    fn oldest_revision_id(
        &mut self,
        library_id: &str,
        latest: &Revision,
        revision_ids: &[String],
    ) -> Result<Option<String>> {
        if revision_ids.is_empty() {
            return Ok(None);
        }
        if revision_ids.len() == 1 {
            return Ok(Some(revision_ids[0].clone()));
        }
        let mut visited: Vec<String> = vec![latest.revision_id()];
        let mut cursor = latest.previous_revision_id();
        let mut oldest_on_chain: Option<String> = None;
        let mut matched = 0usize;
        while let Some(current) = cursor {
            if visited.contains(&current) {
                break;
            }
            visited.push(current.clone());
            if revision_ids.contains(&current) {
                oldest_on_chain = Some(current.clone());
                matched += 1;
                if matched == revision_ids.len() {
                    return Ok(oldest_on_chain);
                }
            }
            let revision = unless_missing(|| self.get_revision(library_id, Some(&current)))?;
            cursor = revision.and_then(|revision| revision.previous_revision_id());
        }
        self.earliest_published_revision_id(library_id, revision_ids, oldest_on_chain)
    }

    fn earliest_published_revision_id(
        &mut self,
        library_id: &str,
        revision_ids: &[String],
        fallback: Option<String>,
    ) -> Result<Option<String>> {
        let mut oldest_id = fallback;
        let mut oldest_published_at = f64::INFINITY;
        for revision_id in revision_ids {
            let revision = unless_missing(|| self.get_revision(library_id, Some(revision_id)))?;
            let published_at = revision
                .as_ref()
                .map(|revision| parse_date_ms(&revision.published_at()))
                .unwrap_or(f64::NAN);
            if published_at.is_finite() && published_at < oldest_published_at {
                oldest_published_at = published_at;
                oldest_id = Some(revision_id.clone());
            }
        }
        Ok(oldest_id.or_else(|| revision_ids.first().cloned()))
    }

    fn plans_for_groups(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        groups: &[LibraryAssetUpdateGroup],
    ) -> Result<Vec<LibraryInstanceUpdate>> {
        let mut plans = Vec::new();
        for group in groups {
            let latest = self.get_revision(&group.library_id, None)?;
            Self::materialize_asset(editor, graph, &latest, &group.asset_key)?;
            let asset_keys: HashSet<String> = std::iter::once(group.asset_key.clone()).collect();
            let instance_ids: HashSet<String> = group.instance_ids.iter().cloned().collect();
            let value = core_library::instance_updates::plan_outdated_library_instances(
                graph,
                &latest.manifest,
                Some(&asset_keys),
                Some(&instance_ids),
            )
            .map_err(LibraryError::from_js_error)?;
            plans.extend(plan_values(&value)?);
        }
        Ok(plans)
    }

    fn swap_plans(
        editor: &mut Editor,
        graph: &mut Graph,
        plans: &[LibraryInstanceUpdate],
        to_previous: bool,
    ) -> Result<()> {
        for plan in plans {
            let component_id = if to_previous {
                &plan.previous_component_id
            } else {
                &plan.component_id
            };
            graph
                .swap_instance_component(
                    &js_id(&plan.instance_id),
                    &js_id(component_id),
                    false,
                    true,
                )
                .map_err(LibraryError::from_js_error)?;
            editor
                .reapply_instance_component_properties(graph, &js_id(&plan.instance_id))
                .map_err(LibraryError::from_js_error)?;
        }
        editor.request_render();
        Ok(())
    }

    fn apply_update_revision(
        editor: &mut Editor,
        graph: &mut Graph,
        params: &UpdateParams,
        state: &mut UpdateUndoState,
        latest: &Revision,
    ) -> Result<()> {
        let created =
            Self::materialize_assets_static(editor, graph, latest, &params.updatable_keys)?;
        let plan_value = core_library::update::plan_library_instance_updates(
            graph,
            &string_value(&params.library_id),
            &string_value(&params.current_revision_id),
            &string_value(&params.latest_revision_id),
            &params.descriptors,
        )
        .map_err(LibraryError::from_js_error)?;
        let applied = plan_values(&plan_value)?;
        Self::swap_plans(editor, graph, &applied, false)?;
        state.created_root_ids = created;
        state.applied = applied;
        editor.update_enabled_libraries(
            graph,
            &[],
            &[(
                js_id(&params.library_id),
                js_id(&params.latest_revision_id),
                true,
            )],
        );
        editor.request_render();
        Ok(())
    }

    fn restore_update_revision(
        editor: &mut Editor,
        graph: &mut Graph,
        params: &UpdateParams,
        state: &UpdateUndoState,
    ) -> Result<()> {
        Self::swap_plans(editor, graph, &state.applied, true)?;
        for root_id in &state.created_root_ids {
            let id = js_id(root_id);
            if graph.node(&id).is_some() {
                graph
                    .delete_node(&id)
                    .map_err(LibraryError::from_js_error)?;
            }
        }
        let mut deletes: Vec<JsString> = Vec::new();
        let mut sets: Vec<(JsString, JsString, bool)> = Vec::new();
        if let Some(binding) = &params.previous_binding {
            sets.push((
                js_id(&params.library_id),
                binding.revision_id.clone(),
                binding.enabled,
            ));
        } else {
            deletes.push(js_id(&params.library_id));
        }
        editor.update_enabled_libraries(graph, &deletes, &sets);
        editor.request_render();
        Ok(())
    }
}

struct RevisionMaterializer {
    revision: Rc<Revision>,
}

impl Materializer for RevisionMaterializer {
    fn materialize(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        keys: &[String],
    ) -> Result<Vec<String>> {
        ServiceCore::materialize_assets_static(editor, graph, &self.revision, keys)
    }
}

/// `LibraryService` (`service.ts:45`): the library manager.
pub struct LibraryService {
    core: Rc<RefCell<ServiceCore>>,
}

impl LibraryService {
    fn from_parts(
        store: SharedStore,
        clock: Clock,
        catalog: IncludingBuiltinCatalog,
        routed: Option<Rc<RefCell<RoutedLibraryCatalog>>>,
    ) -> Self {
        Self {
            core: Rc::new(RefCell::new(ServiceCore {
                catalog,
                routed,
                store,
                clock,
                summaries: Vec::new(),
                enabled_assets: Vec::new(),
                updates: Vec::new(),
                update_impacts: Vec::new(),
                missing: Vec::new(),
                revision_cache: IndexMap::new(),
                bound: false,
            })),
        }
    }

    /// `new LibraryService()`: the routed local catalog wrapped with the built-in library.
    pub fn new(store: SharedStore, clock: Clock) -> Self {
        let routed = Rc::new(RefCell::new(RoutedLibraryCatalog::new(
            LocalLibraryCatalog::new(store.clone(), clock.clone()),
        )));
        let shared: SharedCatalog =
            Rc::new(RefCell::new(CatalogHandle::Routed(Rc::clone(&routed))));
        let including = IncludingBuiltinCatalog::new(shared);
        Self::from_parts(store, clock, including, Some(routed))
    }

    /// `new LibraryService(catalog)` for a catalog that is not routed.
    pub fn with_catalog(
        store: SharedStore,
        clock: Clock,
        catalog: Box<dyn LibraryCatalog>,
    ) -> Self {
        let shared: SharedCatalog = Rc::new(RefCell::new(CatalogHandle::Boxed(catalog)));
        let including = IncludingBuiltinCatalog::new(shared);
        Self::from_parts(store, clock, including, None)
    }

    /// `new LibraryService(routed)` with a routed catalog the service can switch.
    pub fn with_routed_catalog(
        store: SharedStore,
        clock: Clock,
        routed: RoutedLibraryCatalog,
    ) -> Self {
        let routed = Rc::new(RefCell::new(routed));
        let shared: SharedCatalog =
            Rc::new(RefCell::new(CatalogHandle::Routed(Rc::clone(&routed))));
        let including = IncludingBuiltinCatalog::new(shared);
        Self::from_parts(store, clock, including, Some(routed))
    }

    pub fn catalog_source(&self) -> CatalogSource {
        self.core.borrow().catalog_source()
    }

    pub fn use_local_catalog(&self) {
        {
            let core = self.core.borrow();
            if let Some(routed) = &core.routed {
                routed.borrow_mut().use_local();
            }
            write_library_catalog_source(&core.store, CatalogSource::Local);
        }
    }

    pub fn use_storage_catalog(&self, catalog: Box<dyn LibraryCatalog>) {
        {
            let core = self.core.borrow();
            if let Some(routed) = &core.routed {
                routed.borrow_mut().use_storage(catalog);
            }
            write_library_catalog_source(&core.store, CatalogSource::Storage);
        }
    }

    /// `bindEditor(editor)`: whether `listComponents` reads the active document's bindings.
    pub fn bind_editor(&mut self, _editor: &Editor) {
        self.core.borrow_mut().bound = true;
    }

    /// Whether an editor is bound, as the active document of the panel.
    pub fn has_active_editor(&self) -> bool {
        self.core.borrow().bound
    }

    pub fn summaries(&self) -> Vec<Summary> {
        self.core.borrow().summaries.clone()
    }

    pub fn enabled_assets(&self) -> Vec<EnabledLibraryAsset> {
        self.core.borrow().enabled_assets.clone()
    }

    pub fn updates(&self) -> Vec<JsValue> {
        self.core.borrow().updates.clone()
    }

    pub fn update_impacts(&self) -> Vec<(String, JsValue)> {
        self.core.borrow().update_impacts.clone()
    }

    pub fn missing(&self) -> Vec<MissingLibrary> {
        self.core.borrow().missing.clone()
    }

    pub fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        self.core.borrow_mut().list_libraries()
    }

    pub fn get_revision(
        &mut self,
        library_id: &str,
        revision_id: Option<&str>,
    ) -> Result<Revision> {
        self.core.borrow_mut().get_revision(library_id, revision_id)
    }

    pub fn list_components(
        &mut self,
        input: &ListComponentsInput,
        graph: Option<&Graph>,
    ) -> Result<Vec<EnabledLibraryAsset>> {
        let mut core = self.core.borrow_mut();
        let normalized_name = input.name.as_ref().map(|name| name.trim().to_lowercase());
        let libraries = core.catalog.list_libraries()?;
        let mut assets: Vec<EnabledLibraryAsset> = Vec::new();
        for summary in libraries {
            if let Some(library_id) = &input.library_id
                && library_id != &summary.library_id
            {
                continue;
            }
            let revision =
                core.get_revision(&summary.library_id, Some(&summary.latest_revision_id))?;
            let binding = graph.and_then(|graph| {
                let id = js_id(&summary.library_id);
                graph
                    .enabled_libraries
                    .get(&id)
                    .map(EnabledLibraryBinding::from_value)
            });
            if input.enabled_only == Some(true)
                && !binding.as_ref().is_some_and(|binding| binding.enabled)
            {
                continue;
            }
            let enabled = binding.as_ref().is_some_and(|binding| binding.enabled);
            let priority = read_library_priority(&core.store, &summary.library_id);
            let revision_id = revision.revision_id();
            for asset in revision.assets() {
                if let Some(name) = &normalized_name
                    && !name.is_empty()
                {
                    let asset_name = text_or_empty(&asset, "name").to_lowercase();
                    if !asset_name.contains(name.as_str()) {
                        continue;
                    }
                }
                assets.push(EnabledLibraryAsset {
                    library_id: summary.library_id.clone(),
                    library_name: summary.name.clone(),
                    revision_id: revision_id.clone(),
                    asset,
                    enabled,
                    priority,
                });
            }
        }
        assets.sort_by(|left, right| {
            right
                .priority
                .partial_cmp(&left.priority)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(assets)
    }

    pub fn set_priority(&mut self, library_id: &str, priority: f64) -> Result<()> {
        let store = self.core.borrow().store.clone();
        write_library_priority(&store, library_id, priority)
    }

    pub fn insert_component(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        input: &InsertComponentInput,
    ) -> Result<InsertedComponent> {
        let mut core = self.core.borrow_mut();
        if !core.bound {
            return Err(LibraryError::plain(
                "No active editor is bound to the library catalog",
            ));
        }
        let binding = enabled_library_binding(graph, &js_id(&input.library_id));
        let revision_id = match &input.revision_id {
            Some(revision_id) => Some(revision_id.clone()),
            None => binding
                .as_ref()
                .filter(|binding| binding.enabled)
                .map(|binding| String::from_utf16_lossy(&binding.revision_id.0)),
        };
        let Some(revision_id) = revision_id.filter(|revision_id| !revision_id.is_empty()) else {
            return Err(LibraryError::plain(format!(
                "Library is not enabled: {}",
                input.library_id
            )));
        };
        let result = core.materialize_public(
            editor,
            graph,
            &input.library_id,
            &revision_id,
            &input.asset_key,
        );
        if let Some(binding) = &binding {
            let current_revision = String::from_utf16_lossy(&binding.revision_id.0);
            if current_revision != revision_id || !binding.enabled {
                editor.update_enabled_libraries(
                    graph,
                    &[],
                    &[(
                        js_id(&input.library_id),
                        binding.revision_id.clone(),
                        binding.enabled,
                    )],
                );
            }
        }
        let materialized = result?;
        let mut component_id = materialized.component_id;
        if let Some(values) = &input.variant_values
            && let Some(component_set_id) = &materialized.component_set_id
            && let Some(node) = editor.find_variant_by_values(graph, component_set_id, values)
        {
            component_id = node.id.value().cloned().unwrap_or_default();
        }
        let parent_id = input
            .parent_id
            .as_ref()
            .map(|parent| js_id(parent))
            .unwrap_or_else(|| editor.state.current_page_id.clone());
        let id = editor
            .create_instance_from_component(graph, &component_id, input.x, input.y, Some(parent_id))
            .map_err(LibraryError::from_js_error)?;
        let Some(id) = id else {
            return Err(LibraryError::plain(format!(
                "Failed to insert library component: {}",
                input.asset_key
            )));
        };
        editor.request_render();
        Ok(InsertedComponent {
            id: String::from_utf16_lossy(&id.0),
            component_id: String::from_utf16_lossy(&component_id.0),
        })
    }

    pub fn refresh(&mut self, editor: &mut Editor, graph: &mut Graph) -> Result<()> {
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn refresh_updates(&mut self, editor: &mut Editor, graph: &mut Graph) -> Result<()> {
        self.core.borrow_mut().refresh_updates(editor, graph)
    }

    fn push_plans_undo(
        &self,
        editor: &mut Editor,
        graph: &mut Graph,
        plans: Vec<LibraryInstanceUpdate>,
        label: &str,
    ) {
        let core_rc = Rc::clone(&self.core);
        let forward_plans = plans.clone();
        let inverse_plans = plans;
        let forward_core = Rc::clone(&core_rc);
        let inverse_core = Rc::clone(&core_rc);
        editor.push_undo_entry(
            graph,
            &js_id(label),
            move |editor, graph| {
                ServiceCore::swap_plans(editor, graph, &forward_plans, false)
                    .map_err(|error| error.to_wire())?;
                let mut core = forward_core.borrow_mut();
                let _ = core.refresh_updates(editor, graph);
                Ok(())
            },
            move |editor, graph| {
                ServiceCore::swap_plans(editor, graph, &inverse_plans, true)
                    .map_err(|error| error.to_wire())?;
                let mut core = inverse_core.borrow_mut();
                let _ = core.refresh_updates(editor, graph);
                Ok(())
            },
        );
    }

    fn apply_plans(
        &self,
        editor: &mut Editor,
        graph: &mut Graph,
        plans: Vec<LibraryInstanceUpdate>,
        label: &str,
    ) -> Result<()> {
        ServiceCore::swap_plans(editor, graph, &plans, false)?;
        self.push_plans_undo(editor, graph, plans, label);
        Ok(())
    }

    pub fn apply_update(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
    ) -> Result<()> {
        let core_rc = Rc::clone(&self.core);
        let mut core = core_rc.borrow_mut();
        let update = core
            .updates
            .iter()
            .find(|update| text_or_empty(update, "libraryId") == library_id)
            .cloned();
        let Some(update) = update else {
            return Ok(());
        };
        let current_revision_id = text_or_empty(&update, "currentRevisionId");
        let latest_revision_id = text_or_empty(&update, "latestRevisionId");
        let current = core.get_revision(library_id, Some(&current_revision_id))?;
        let latest = Rc::new(core.get_revision(library_id, Some(&latest_revision_id))?);
        let current_keys: HashSet<String> = current.asset_keys().into_iter().collect();
        let updatable: Vec<JsValue> = latest
            .assets()
            .into_iter()
            .filter(|asset| current_keys.contains(&text_or_empty(asset, "key")))
            .collect();
        let updatable_keys: Vec<String> = updatable
            .iter()
            .map(|asset| text_or_empty(asset, "key"))
            .collect();
        let previous_binding = enabled_library_binding(graph, &js_id(library_id));
        let params = UpdateParams {
            library_id: library_id.to_owned(),
            current_revision_id,
            latest_revision_id,
            descriptors: array(updatable),
            updatable_keys,
            latest: Rc::clone(&latest),
            previous_binding,
        };
        let mut state = UpdateUndoState::default();
        ServiceCore::apply_update_revision(editor, graph, &params, &mut state, &latest)?;
        let shared = Rc::new(RefCell::new(state));
        let forward_core = Rc::clone(&core_rc);
        let inverse_core = Rc::clone(&core_rc);
        let forward_state = Rc::clone(&shared);
        let inverse_state = Rc::clone(&shared);
        let forward_params = Rc::new(params);
        let inverse_params = Rc::clone(&forward_params);
        editor.push_undo_entry(
            graph,
            &js_str("Update library"),
            move |editor, graph| {
                let mut core = forward_core.borrow_mut();
                let mut state = forward_state.borrow_mut();
                ServiceCore::apply_update_revision(
                    editor,
                    graph,
                    &forward_params,
                    &mut state,
                    &forward_params.latest,
                )
                .map_err(|error| error.to_wire())?;
                let _ = core.refresh_updates(editor, graph);
                Ok(())
            },
            move |editor, graph| {
                let mut core = inverse_core.borrow_mut();
                let state = inverse_state.borrow();
                ServiceCore::restore_update_revision(editor, graph, &inverse_params, &state)
                    .map_err(|error| error.to_wire())?;
                let _ = core.refresh_updates(editor, graph);
                Ok(())
            },
        );
        drop(core);
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn relink(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        from_library_id: &str,
        to_library_id: &str,
    ) -> Result<LibraryRelinkResult> {
        let revision = Rc::new(self.core.borrow_mut().get_revision(to_library_id, None)?);
        let materialize: crate::relink::Materialize = Rc::new(RefCell::new(RevisionMaterializer {
            revision: Rc::clone(&revision),
        }));
        let result =
            relink_missing_library(editor, graph, from_library_id, &revision, materialize)?;
        self.core.borrow_mut().refresh(editor, graph)?;
        Ok(result)
    }

    pub fn apply_instance_update(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        instance_id: &str,
    ) -> Result<()> {
        let mut core = self.core.borrow_mut();
        let instance = graph.node(&js_id(instance_id)).cloned();
        let component_id = instance
            .as_ref()
            .filter(|node| node_kind(node) == "INSTANCE")
            .and_then(|node| match &node.component_id {
                Field::Value(Some(id)) if !id.0.is_empty() => Some(id.clone()),
                _ => None,
            });
        let component = component_id.and_then(|id| graph.node(&id).cloned());
        let Some(identity) = component
            .as_ref()
            .and_then(core_library::util::library_source)
            .map(|source| source.identity.clone())
        else {
            return Ok(());
        };
        let library_id = String::from_utf16_lossy(&identity.library_id.0);
        let asset_key = String::from_utf16_lossy(&identity.asset_key.0);
        let revision_id = String::from_utf16_lossy(&identity.revision_id.0);
        let summary = core
            .summaries
            .iter()
            .find(|summary| summary.library_id == library_id)
            .cloned();
        let Some(summary) = summary else {
            return Ok(());
        };
        if summary.latest_revision_id == revision_id {
            return Ok(());
        }
        let latest = core.get_revision(&library_id, Some(&summary.latest_revision_id))?;
        ServiceCore::materialize_asset(editor, graph, &latest, &asset_key)?;
        let asset_keys: HashSet<String> = std::iter::once(asset_key).collect();
        let instance_ids: HashSet<String> = std::iter::once(instance_id.to_owned()).collect();
        let value = core_library::instance_updates::plan_outdated_library_instances(
            graph,
            &latest.manifest,
            Some(&asset_keys),
            Some(&instance_ids),
        )
        .map_err(LibraryError::from_js_error)?;
        let plans = plan_values(&value)?;
        if plans.is_empty() {
            return Ok(());
        }
        let name = component
            .as_ref()
            .and_then(|node| node.name.value().cloned())
            .map(|name| String::from_utf16_lossy(&name.0))
            .unwrap_or_else(|| "undefined".to_owned());
        let label = format!("Update {name}");
        drop(core);
        self.apply_plans(editor, graph, plans, &label)?;
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn get_update_groups(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
    ) -> Result<Vec<LibraryAssetUpdateGroup>> {
        let current_page = String::from_utf16_lossy(&editor.state.current_page_id.0);
        let summaries = self.core.borrow().summaries.clone();
        let mut core = self.core.borrow_mut();
        let mut groups = Vec::new();
        for summary in &summaries {
            let (found, _, _) = core.outdated_for_library(graph, &current_page, summary)?;
            groups.extend(found);
        }
        Ok(groups)
    }

    pub fn scope_update_groups(
        &self,
        editor: &Editor,
        graph: &Graph,
        groups: &[LibraryAssetUpdateGroup],
        all_pages: bool,
    ) -> Vec<LibraryAssetUpdateGroup> {
        scope_groups(editor, graph, groups, all_pages)
    }

    pub fn apply_all_updates(&mut self, editor: &mut Editor, graph: &mut Graph) -> Result<()> {
        let groups = self.get_update_groups(editor, graph)?;
        let plans = self
            .core
            .borrow_mut()
            .plans_for_groups(editor, graph, &groups)?;
        if plans.is_empty() {
            return Ok(());
        }
        self.apply_plans(editor, graph, plans, "Update all library assets")?;
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn apply_update_groups(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        groups: &[LibraryAssetUpdateGroup],
        label: Option<&str>,
    ) -> Result<()> {
        let plans = self
            .core
            .borrow_mut()
            .plans_for_groups(editor, graph, groups)?;
        if plans.is_empty() {
            return Ok(());
        }
        self.apply_plans(
            editor,
            graph,
            plans,
            label.unwrap_or("Update library assets"),
        )?;
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn apply_instance_ids_update(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
        asset_key: &str,
        instance_ids: &[String],
        label: Option<&str>,
    ) -> Result<()> {
        let latest = self.core.borrow_mut().get_revision(library_id, None)?;
        ServiceCore::materialize_asset(editor, graph, &latest, asset_key)?;
        let asset_keys: HashSet<String> = std::iter::once(asset_key.to_owned()).collect();
        let ids: HashSet<String> = instance_ids.iter().cloned().collect();
        let value = core_library::instance_updates::plan_outdated_library_instances(
            graph,
            &latest.manifest,
            Some(&asset_keys),
            Some(&ids),
        )
        .map_err(LibraryError::from_js_error)?;
        let plans = plan_values(&value)?;
        if plans.is_empty() {
            return Ok(());
        }
        self.apply_plans(
            editor,
            graph,
            plans,
            label.unwrap_or("Update library instances"),
        )?;
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn apply_asset_update(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
        asset_key: &str,
    ) -> Result<()> {
        let summary = self
            .core
            .borrow()
            .summaries
            .iter()
            .find(|summary| summary.library_id == library_id)
            .cloned();
        let Some(summary) = summary else {
            return Ok(());
        };
        let latest = self
            .core
            .borrow_mut()
            .get_revision(library_id, Some(&summary.latest_revision_id))?;
        ServiceCore::materialize_asset(editor, graph, &latest, asset_key)?;
        let asset_keys: HashSet<String> = std::iter::once(asset_key.to_owned()).collect();
        let value = core_library::instance_updates::plan_outdated_library_instances(
            graph,
            &latest.manifest,
            Some(&asset_keys),
            None,
        )
        .map_err(LibraryError::from_js_error)?;
        let plans = plan_values(&value)?;
        if plans.is_empty() {
            return Ok(());
        }
        self.apply_plans(editor, graph, plans, "Update library asset")?;
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn discover_publication_changes(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
    ) -> Result<PublicationChanges> {
        let _ = editor;
        let publication = core_library::source_publication::read_source_library_publication(graph);
        let Some(publication) = publication else {
            return Ok(PublicationChanges {
                publication: None,
                changes: Vec::new(),
            });
        };
        let library_id = text_or_empty(&publication, "libraryId");
        let revision_id = text_or_empty(&publication, "revisionId");
        let previous = self
            .core
            .borrow_mut()
            .get_revision(&library_id, Some(&revision_id))?;
        let previous_value = manifest_revision_value(&previous.manifest);
        let (_, _, changes) =
            core_library::selective::discover_publishable_library_changes(&previous_value, graph)
                .map_err(LibraryError::from_js_error)?;
        let changes = match changes {
            JsValue::Array(items) => items,
            _ => Vec::new(),
        };
        Ok(PublicationChanges {
            publication: Some(publication),
            changes,
        })
    }

    pub fn publish_selected(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        input: &PublishSelectedInput,
    ) -> Result<Revision> {
        let _ = editor;
        let publication = core_library::source_publication::read_source_library_publication(graph);
        let revision = if let Some(publication) = publication {
            let library_id = text_or_empty(&publication, "libraryId");
            let revision_id = text_or_empty(&publication, "revisionId");
            let previous = self
                .core
                .borrow_mut()
                .get_revision(&library_id, Some(&revision_id))?;
            let description = input
                .description
                .as_deref()
                .map_or(JsValue::Undefined, string_value);
            let now = self.core.borrow().clock.now_iso();
            let (manifest, graph) =
                core_library::selective::create_selective_library_revision_with_now(
                    &previous.manifest,
                    &previous.graph,
                    graph,
                    &input.selected_asset_keys,
                    &string_value(&input.name),
                    &description,
                    &JsValue::Undefined,
                    &now,
                )
                .map_err(LibraryError::from_js_error)?;
            let selective = Revision { manifest, graph };
            let selected_node_ids = selective.asset_source_node_ids();
            let library_id = selective.library_id();
            let name = selective.name();
            let description = selective.description();
            let previous_revision_id = selective.previous_revision_id();
            let published_at = selective.published_at();
            let mut core = self.core.borrow_mut();
            let publish_input = PublishInput {
                library_id: &library_id,
                name: &name,
                graph: &selective.graph,
                description: Some(&description),
                previous_revision_id: previous_revision_id.as_deref(),
                asset_node_ids: Some(&selected_node_ids),
                published_at: Some(&published_at),
            };
            core.catalog.publish_revision(&publish_input)?
        } else {
            let selected: HashSet<String> = input.selected_asset_keys.iter().cloned().collect();
            let asset_node_ids: Vec<String> = graph
                .nodes()
                .filter(|node| {
                    let id = node.id.value().cloned().unwrap_or_default();
                    let id = String::from_utf16_lossy(&id.0);
                    let component_key = node
                        .component_key
                        .value()
                        .and_then(|key| key.as_ref())
                        .map(|key| String::from_utf16_lossy(&key.0))
                        .unwrap_or_default();
                    selected.contains(&id) || selected.contains(&component_key)
                })
                .map(|node| {
                    let id = node.id.value().cloned().unwrap_or_default();
                    String::from_utf16_lossy(&id.0)
                })
                .collect();
            let params = PublishParams {
                library_id: input.library_id.clone(),
                name: input.name.clone(),
                description: input.description.clone(),
                previous_revision_id: None,
                asset_node_ids: Some(asset_node_ids),
                published_at: None,
            };
            self.publish(graph, &params)?
        };
        let publication = object(vec![
            ("libraryId", string_value(&revision.library_id())),
            ("revisionId", string_value(&revision.revision_id())),
            ("name", string_value(&revision.name())),
            (
                "catalogSource",
                string_value(self.catalog_source().as_str()),
            ),
        ]);
        core_library::source_publication::write_source_library_publication(graph, &publication)
            .map_err(LibraryError::from_js_error)?;
        let mut core = self.core.borrow_mut();
        let key = revision_cache_key(&revision.library_id(), &revision.revision_id());
        let copy = revision.clone_revision()?;
        core.revision_cache.insert(key, revision);
        let summaries = core.catalog.list_libraries()?;
        core.summaries = summaries;
        Ok(copy)
    }

    /// `publish(input)`: ensures asset keys on the graph, publishes and refreshes summaries.
    pub fn publish(&mut self, graph: &mut Graph, input: &PublishParams) -> Result<Revision> {
        let asset_node_ids = input.asset_node_ids.as_deref();
        core_library::asset_keys::ensure_library_asset_keys(graph, asset_node_ids)
            .map_err(LibraryError::from_js_error)?;
        let publish_input = PublishInput {
            library_id: &input.library_id,
            name: &input.name,
            graph,
            description: input.description.as_deref(),
            previous_revision_id: input.previous_revision_id.as_deref(),
            asset_node_ids,
            published_at: input.published_at.as_deref(),
        };
        let revision = {
            let mut core = self.core.borrow_mut();
            core.catalog.publish_revision(&publish_input)?
        };
        let mut core = self.core.borrow_mut();
        let key = revision_cache_key(&revision.library_id(), &revision.revision_id());
        let copy = revision.clone_revision()?;
        core.revision_cache.insert(key, revision);
        let summaries = core.catalog.list_libraries()?;
        core.summaries = summaries;
        Ok(copy)
    }

    pub fn enable(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
        revision_id: Option<&str>,
    ) -> Result<()> {
        let revision = self
            .core
            .borrow_mut()
            .get_revision(library_id, revision_id)?;
        editor.update_enabled_libraries(
            graph,
            &[],
            &[(js_id(library_id), js_id(&revision.revision_id()), true)],
        );
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn disable(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
    ) -> Result<()> {
        if let Some(binding) = enabled_library_binding(graph, &js_id(library_id)) {
            editor.update_enabled_libraries(
                graph,
                &[],
                &[(js_id(library_id), binding.revision_id, false)],
            );
        }
        self.core.borrow_mut().refresh(editor, graph)
    }

    pub fn materialize(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        library_id: &str,
        revision_id: &str,
        asset_key: &str,
    ) -> Result<MaterializedLibraryAsset> {
        self.core
            .borrow_mut()
            .materialize_public(editor, graph, library_id, revision_id, asset_key)
    }
}

/// `pageIdForNode(editor, nodeId)` value helper re-exported for the panel.
pub fn page_of_node(graph: &Graph, node_id: &str) -> Option<String> {
    page_id_for_node(graph, node_id)
}

/// `scopeLibraryUpdateGroups(editor, groups, allPages)`.
pub fn scope_groups(
    editor: &Editor,
    graph: &Graph,
    groups: &[LibraryAssetUpdateGroup],
    all_pages: bool,
) -> Vec<LibraryAssetUpdateGroup> {
    let page = String::from_utf16_lossy(&editor.state.current_page_id.0);
    scope_library_update_groups(graph, &page, groups, all_pages)
}
