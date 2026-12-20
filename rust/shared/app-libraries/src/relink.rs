//! `src/app/libraries/relink.ts`: missing libraries, relink mapping and moving instances onto
//! another library's copies as one undoable step.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use core_editor::Editor;
use core_editor::libraries::{EnabledLibraryBinding, enabled_library_binding};
use core_library::util::{library_source, same_record, str_eq, truthy_id};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::revision::Revision;
use crate::util::{as_str, object, own, string_value};
use crate::{LibraryError, Result};

/// An enabled library no catalog can read, whose components the document keeps as copies.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingLibrary {
    pub library_id: String,
    pub asset_count: usize,
    pub instance_count: usize,
}

impl MissingLibrary {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("libraryId", string_value(&self.library_id)),
            ("assetCount", JsValue::Number(self.asset_count as f64)),
            ("instanceCount", JsValue::Number(self.instance_count as f64)),
        ])
    }
}

/// A revision, or `None` when no catalog has it. Any other failure still propagates.
pub fn unless_missing<T>(read: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
    match read() {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.is_not_found() => Ok(None),
        Err(error) => Err(error),
    }
}

/// How a missing library's assets map onto the library chosen in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryRelinkPlan {
    pub from_library_id: String,
    pub to_library_id: String,
    /// Asset key in the missing library to the asset key it becomes.
    pub asset_keys: IndexMap<String, String>,
    /// Names of the assets the chosen library has nothing for; they stay as they are.
    pub unmatched: Vec<String>,
}

impl LibraryRelinkPlan {
    pub fn to_value(&self) -> JsValue {
        let entries = self
            .asset_keys
            .iter()
            .map(|(from, to)| (string_value(from), string_value(to)))
            .collect();
        object(vec![
            ("fromLibraryId", string_value(&self.from_library_id)),
            ("toLibraryId", string_value(&self.to_library_id)),
            ("assetKeys", JsValue::Map(entries)),
            (
                "unmatched",
                JsValue::Array(self.unmatched.iter().map(|n| string_value(n)).collect()),
            ),
        ])
    }
}

/// What relinking a missing library changed.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryRelinkResult {
    pub relinked_instance_count: usize,
    pub unmatched: Vec<String>,
}

impl LibraryRelinkResult {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            (
                "relinkedInstanceCount",
                JsValue::Number(self.relinked_instance_count as f64),
            ),
            (
                "unmatched",
                JsValue::Array(self.unmatched.iter().map(|n| string_value(n)).collect()),
            ),
        ])
    }
}

/// One instance update (`LibraryInstanceUpdate`).
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryInstanceUpdate {
    pub instance_id: String,
    pub previous_component_id: String,
    pub component_id: String,
    pub fallback: bool,
}

impl LibraryInstanceUpdate {
    pub fn to_value(&self) -> JsValue {
        object(vec![
            ("instanceId", string_value(&self.instance_id)),
            (
                "previousComponentId",
                string_value(&self.previous_component_id),
            ),
            ("componentId", string_value(&self.component_id)),
            ("fallback", JsValue::Bool(self.fallback)),
        ])
    }

    pub fn from_value(value: &JsValue) -> Self {
        Self {
            instance_id: crate::util::text_or_empty(value, "instanceId"),
            previous_component_id: crate::util::text_or_empty(value, "previousComponentId"),
            component_id: crate::util::text_or_empty(value, "componentId"),
            fallback: matches!(own(value, "fallback"), Some(JsValue::Bool(true))),
        }
    }
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn display_id(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

/// The components and component sets a library's revisions put in the document.
fn definition_roots(graph: &Graph, library_id: &str) -> Vec<JsString> {
    graph
        .nodes()
        .filter(|node| {
            if !matches!(kind_of(node), "COMPONENT" | "COMPONENT_SET") {
                return false;
            }
            let Some(source) = library_source(node) else {
                return false;
            };
            if !str_eq(&source.identity.library_id, library_id) {
                return false;
            }
            let parent = truthy_id(&node.parent_id).and_then(|id| graph.node(id));
            !parent.is_some_and(|parent| {
                kind_of(parent) == "COMPONENT_SET" && library_source(parent).is_some()
            })
        })
        .map(|node| node.id.value().cloned().unwrap_or_default())
        .collect()
}

fn root_components(graph: &Graph, root_id: &JsString) -> Vec<JsString> {
    let Some(root) = graph.node(root_id) else {
        return Vec::new();
    };
    if kind_of(root) == "COMPONENT" {
        return vec![root_id.clone()];
    }
    graph
        .get_children(root_id)
        .into_iter()
        .filter(|child| {
            graph
                .node(child)
                .is_some_and(|node| kind_of(node) == "COMPONENT")
        })
        .collect()
}

/// The enabled libraries outside `available_library_ids`.
pub fn find_missing_libraries(
    graph: &Graph,
    available_library_ids: &HashSet<String>,
) -> Vec<MissingLibrary> {
    let mut missing = Vec::new();
    for value in graph.enabled_libraries.values() {
        let binding = EnabledLibraryBinding::from_value(value);
        let library_id = display_id(&binding.library_id);
        if !binding.enabled || available_library_ids.contains(&library_id) {
            continue;
        }
        let roots = definition_roots(graph, &library_id);
        let instance_count: usize = roots
            .iter()
            .flat_map(|root| root_components(graph, root))
            .map(|component| graph.get_instances(&component).len())
            .sum();
        let mut keys: Vec<JsString> = Vec::new();
        for root in &roots {
            if let Some(key) = graph
                .node(root)
                .and_then(library_source)
                .map(|source| source.identity.asset_key.clone())
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        missing.push(MissingLibrary {
            library_id,
            asset_count: keys.len(),
            instance_count,
        });
    }
    missing
}

fn name_key(kind: &str, name: &str) -> String {
    format!("{kind}\u{0}{name}")
}

fn node_name(node: &SceneNode) -> String {
    node.name
        .value()
        .map(|name| String::from_utf16_lossy(&name.0))
        .unwrap_or_default()
}

fn asset_name_key(asset: &JsValue) -> String {
    name_key(
        &crate::util::text_or_empty(asset, "type"),
        &crate::util::text_or_empty(asset, "name"),
    )
}

/// Matches each asset of a missing library to the chosen library's latest manifest.
pub fn plan_library_relink(
    graph: &Graph,
    from_library_id: &str,
    target: &JsValue,
) -> LibraryRelinkPlan {
    let assets = match own(target, "assets") {
        Some(JsValue::Array(items)) => items,
        _ => Vec::new(),
    };
    let mut by_key: Vec<(String, JsValue)> = Vec::new();
    for asset in &assets {
        let key = crate::util::text_or_empty(asset, "key");
        if let Some(slot) = by_key.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = asset.clone();
        } else {
            by_key.push((key, asset.clone()));
        }
    }
    let mut name_counts: Vec<(String, usize)> = Vec::new();
    for asset in &assets {
        let key = asset_name_key(asset);
        if let Some(slot) = name_counts.iter_mut().find(|(k, _)| *k == key) {
            slot.1 += 1;
        } else {
            name_counts.push((key, 1));
        }
    }
    let mut asset_keys: IndexMap<String, String> = IndexMap::new();
    let mut unmatched: Vec<String> = Vec::new();
    for root_id in definition_roots(graph, from_library_id) {
        let Some(root) = graph.node(&root_id) else {
            continue;
        };
        let Some(identity) = library_source(root).map(|source| &source.identity) else {
            continue;
        };
        let asset_key = display_id(&identity.asset_key);
        if asset_keys.contains_key(&asset_key) {
            continue;
        }
        let name = name_key(kind_of(root), &node_name(root));
        let by_key_match = by_key
            .iter()
            .find(|(key, _)| *key == asset_key)
            .map(|(_, asset)| asset);
        let match_asset = match by_key_match {
            Some(asset) => Some(asset),
            None => {
                let count = name_counts
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map_or(0, |(_, count)| *count);
                if count == 1 {
                    assets.iter().find(|asset| asset_name_key(asset) == name)
                } else {
                    None
                }
            }
        };
        if let Some(asset) = match_asset {
            asset_keys.insert(asset_key, crate::util::text_or_empty(asset, "key"));
        } else {
            let name = node_name(root);
            if !unmatched.contains(&name) {
                matched_name(name, &mut unmatched);
            }
        }
    }
    LibraryRelinkPlan {
        from_library_id: from_library_id.to_owned(),
        to_library_id: crate::util::text_or_empty(target, "libraryId"),
        asset_keys,
        unmatched,
    }
}

fn matched_name(name: String, unmatched: &mut Vec<String>) {
    unmatched.push(name);
}

fn same_properties(left: &SceneNode, right: &SceneNode) -> bool {
    let left = left
        .component_property_values
        .value()
        .cloned()
        .unwrap_or_default();
    let right = right
        .component_property_values
        .value()
        .cloned()
        .unwrap_or_default();
    same_record(&left, &right)
}

/// Moves every instance of a missing library's matched assets onto the chosen library's copies.
pub fn plan_relinked_instances(
    graph: &Graph,
    plan: &LibraryRelinkPlan,
    revision_id: &str,
) -> Vec<LibraryInstanceUpdate> {
    let mut updates = Vec::new();
    for root_id in definition_roots(graph, &plan.from_library_id) {
        let Some(root) = graph.node(&root_id) else {
            continue;
        };
        let asset_key = library_source(root).map(|source| display_id(&source.identity.asset_key));
        let Some(asset_key) = asset_key else {
            continue;
        };
        let Some(target_key) = plan.asset_keys.get(&asset_key) else {
            continue;
        };
        let Some(target_root) = core_library::definitions::find_library_definition(
            graph,
            &plan.to_library_id,
            target_key,
            revision_id,
        ) else {
            continue;
        };
        let Some(target_root_node) = graph.node(&target_root) else {
            continue;
        };
        let mut targets = root_components(
            graph,
            &target_root_node.id.value().cloned().unwrap_or_default(),
        );
        targets.sort_by(|left, right| {
            let Some(left_node) = graph.node(left) else {
                return std::cmp::Ordering::Equal;
            };
            let Some(right_node) = graph.node(right) else {
                return std::cmp::Ordering::Equal;
            };
            let y = core_library::util::compare_difference(
                left_node.y.value().copied(),
                right_node.y.value().copied(),
            );
            if y != std::cmp::Ordering::Equal {
                return y;
            }
            core_library::util::compare_difference(
                left_node.x.value().copied(),
                right_node.x.value().copied(),
            )
        });
        let Some(first) = targets.first().cloned() else {
            continue;
        };
        for previous_id in root_components(graph, &root_id) {
            let Some(previous) = graph.node(&previous_id) else {
                continue;
            };
            let exact = targets.iter().find(|candidate| {
                graph
                    .node(candidate)
                    .is_some_and(|node| same_properties(previous, node))
            });
            let target = exact
                .or_else(|| {
                    let previous_name = previous.name.value().cloned();
                    targets.iter().find(|candidate| {
                        graph
                            .node(candidate)
                            .and_then(|node| node.name.value().cloned())
                            == previous_name
                    })
                })
                .unwrap_or(&first);
            for instance in graph.get_instances(&previous_id) {
                updates.push(LibraryInstanceUpdate {
                    instance_id: display_id(&instance),
                    previous_component_id: display_id(&previous_id),
                    component_id: display_id(target),
                    fallback: exact.is_none(),
                });
            }
        }
    }
    updates
}

/// `materialize(assetKeys)`: copies assets of the chosen revision into the document and returns
/// the roots it created.
pub trait Materializer {
    fn materialize(
        &mut self,
        editor: &mut Editor,
        graph: &mut Graph,
        keys: &[String],
    ) -> Result<Vec<String>>;
}

/// A shared materializer, as the undo step of a relink calls it again.
pub type Materialize = Rc<RefCell<dyn Materializer>>;

#[derive(Default)]
struct RelinkState {
    applied: Vec<LibraryInstanceUpdate>,
    created_root_ids: Vec<String>,
}

fn swap_instances(
    state: &RelinkState,
    to_previous: bool,
    editor: &mut Editor,
    graph: &mut Graph,
) -> Result<()> {
    for update in &state.applied {
        let component_id = if to_previous {
            &update.previous_component_id
        } else {
            &update.component_id
        };
        graph
            .swap_instance_component(
                &JsString::from(update.instance_id.as_str()),
                &JsString::from(component_id.as_str()),
                false,
                true,
            )
            .map_err(LibraryError::from_js_error)?;
        editor
            .reapply_instance_component_properties(
                graph,
                &JsString::from(update.instance_id.as_str()),
            )
            .map_err(LibraryError::from_js_error)?;
    }
    Ok(())
}

fn apply_relink(
    state: &Rc<RefCell<RelinkState>>,
    editor: &mut Editor,
    graph: &mut Graph,
    from_library_id: &str,
    plan: &LibraryRelinkPlan,
    revision: &Revision,
    materialize: &Materialize,
) -> Result<()> {
    let mut keys: Vec<String> = Vec::new();
    for key in plan.asset_keys.values() {
        if !keys.contains(key) {
            keys.push(key.clone());
        }
    }
    let created = materialize.borrow_mut().materialize(editor, graph, &keys)?;
    let revision_id = revision.revision_id();
    let applied = plan_relinked_instances(graph, plan, &revision_id);
    {
        let mut state = state.borrow_mut();
        state.created_root_ids = created;
        state.applied = applied;
    }
    swap_instances(&state.borrow(), false, editor, graph)?;
    let to_library_id = revision.library_id();
    editor.update_enabled_libraries(
        graph,
        &[JsString::from(from_library_id)],
        &[(
            JsString::from(to_library_id.as_str()),
            JsString::from(revision_id.as_str()),
            true,
        )],
    );
    editor.request_render();
    Ok(())
}

fn restore_relink(
    state: &Rc<RefCell<RelinkState>>,
    editor: &mut Editor,
    graph: &mut Graph,
    previous_from: &Option<EnabledLibraryBinding>,
    previous_to: &Option<EnabledLibraryBinding>,
    to_library_id: &str,
) -> Result<()> {
    swap_instances(&state.borrow(), true, editor, graph)?;
    let created: Vec<String> = state.borrow().created_root_ids.clone();
    for root_id in created {
        let id = JsString::from(root_id.as_str());
        if graph.node(&id).is_some() {
            graph
                .delete_node(&id)
                .map_err(LibraryError::from_js_error)?;
        }
    }
    let mut deletes: Vec<JsString> = Vec::new();
    let mut sets: Vec<(JsString, JsString, bool)> = Vec::new();
    if let Some(binding) = previous_from {
        sets.push((
            binding.library_id.clone(),
            binding.revision_id.clone(),
            binding.enabled,
        ));
    }
    if let Some(binding) = previous_to {
        sets.push((
            binding.library_id.clone(),
            binding.revision_id.clone(),
            binding.enabled,
        ));
    } else {
        deletes.push(JsString::from(to_library_id));
    }
    editor.update_enabled_libraries(graph, &deletes, &sets);
    editor.request_render();
    Ok(())
}

/// Points a missing library's assets at another library, as one undoable step.
pub fn relink_missing_library(
    editor: &mut Editor,
    graph: &mut Graph,
    from_library_id: &str,
    revision: &Revision,
    materialize: Materialize,
) -> Result<LibraryRelinkResult> {
    let plan = plan_library_relink(graph, from_library_id, &revision.manifest);
    let to_library_id = revision.library_id();
    let previous_from = enabled_library_binding(graph, &JsString::from(from_library_id));
    let previous_to = enabled_library_binding(graph, &JsString::from(to_library_id.as_str()));
    let state = Rc::new(RefCell::new(RelinkState::default()));
    apply_relink(
        &state,
        editor,
        graph,
        from_library_id,
        &plan,
        revision,
        &materialize,
    )?;
    let forward_state = Rc::clone(&state);
    let inverse_state = Rc::clone(&state);
    let forward_plan = plan.clone();
    let forward_revision = revision.clone_revision()?;
    let forward_materialize = Rc::clone(&materialize);
    let from_forward = from_library_id.to_owned();
    let from_inverse = from_library_id.to_owned();
    let to_inverse = to_library_id.clone();
    let previous_from_inverse = previous_from.clone();
    let previous_to_inverse = previous_to.clone();
    editor.push_undo_entry(
        graph,
        &JsString::from("Relink library"),
        move |editor, graph| {
            apply_relink(
                &forward_state,
                editor,
                graph,
                &from_forward,
                &forward_plan,
                &forward_revision,
                &forward_materialize,
            )
            .map_err(|error| error.to_wire())
        },
        move |editor, graph| {
            let _ = &from_inverse;
            restore_relink(
                &inverse_state,
                editor,
                graph,
                &previous_from_inverse,
                &previous_to_inverse,
                &to_inverse,
            )
            .map_err(|error| error.to_wire())
        },
    );
    let relinked_instance_count = state.borrow().applied.len();
    Ok(LibraryRelinkResult {
        relinked_instance_count,
        unmatched: plan.unmatched.clone(),
    })
}

/// `planRelinkedInstances` value form.
pub fn plan_relinked_instances_value(updates: &[LibraryInstanceUpdate]) -> JsValue {
    JsValue::Array(
        updates
            .iter()
            .map(LibraryInstanceUpdate::to_value)
            .collect(),
    )
}

/// `planLibraryRelink` value form.
pub fn relink_plan_from_value(plan: &LibraryRelinkPlan) -> JsValue {
    plan.to_value()
}

/// A type assertion helper that keeps `as_str` used by callers reading publication ids.
pub fn publication_text(value: &JsValue, key: &str) -> Option<String> {
    own(value, key).and_then(|value| as_str(&value))
}
