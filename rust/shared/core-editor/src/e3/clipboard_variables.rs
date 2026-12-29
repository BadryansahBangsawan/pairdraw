//! The dependency half of clipboard paste from another document
//! (`clipboard/variables.ts`, `clipboard/conflicts.ts`, `clipboard/existing-styles.ts`): the
//! styles and variables a copied layer links, matching this document's styles and collections by
//! name, importing the rest, remapping bindings and applying existing styles' values.

use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::fields;
use scene_graph::scene::shared_styles::shared_style_ref_key;
use scene_graph::scene::transfer::{
    map_variable_value_references, remap_instance_override_state, remap_style_run_references,
    style_run_references,
};
use scene_graph::scene::variables::{Collection, Mode, VarValue, Variable};
use scene_graph::types::{
    CharacterStyleOverride, Field, FigmaSourcePayload, Fill, JsString, NodeField, NodePatch,
    Record, SceneNode, Shared, Slot, SourceMetadata, Stroke, StyleRun,
};

use crate::R;

/// `ClipboardVariables` (`clipboard/variables.ts:15`): the collections, variables and active
/// modes a snapshot's layers bind.
#[derive(Clone, Debug, Default)]
pub struct ClipboardVariables {
    pub active_modes: Vec<(JsString, JsString)>,
    pub variables: Vec<Variable>,
    pub collections: Vec<Collection>,
}

/// `ClipboardCollectionMerge` (`clipboard/conflicts.ts:52`): where a copied collection merges
/// into this document, with its modes matched by name.
#[derive(Clone, Debug, Default)]
pub struct ClipboardCollectionMerge {
    pub collection_id: JsString,
    pub modes: IndexMap<JsString, JsString>,
}

fn rest_of<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> &'a JsValue {
    const NONE: &JsValue = &JsValue::Undefined;
    rest.iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map_or(NONE, |(_, value)| value)
}

/// `isLibraryCollection`: a library's collections carry a key.
fn is_library(collection: &Collection) -> bool {
    ops::truthy(rest_of(&collection.rest, "key"))
}

/// `numberedName(name, taken)` (`scene-graph/src/naming.ts:5`).
pub(super) fn numbered_name(name: &JsString, taken: &[JsString]) -> JsString {
    if !taken.contains(name) {
        return name.clone();
    }
    let mut index = 2_u64;
    loop {
        let mut candidate = name.0.clone();
        candidate.extend(format!(" {index}").encode_utf16());
        let candidate = JsString(candidate);
        if !taken.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn source_id(node: &SceneNode) -> Option<&JsString> {
    node.source
        .value()
        .and_then(|source| source.id.as_ref())
        .filter(|id| !id.0.is_empty())
}

/// `overriddenBindingField(field)` (`instances/overrides.ts:24`): the bound field of an
/// instance override key.
fn overridden_binding_field(field: &str) -> Option<&str> {
    field.strip_prefix("boundVariables/")
}

/// `overriddenVariableModeCollection(field)` (`instances/overrides.ts:32`).
fn overridden_variable_mode_collection(field: &str) -> Option<&str> {
    field.strip_prefix("variableModes/")
}

/// `captureClipboardVariables(graph, nodes)` (`clipboard/variables.ts:21`): every variable the
/// captured layers bind (aliases followed), its collection and active modes, in first-seen order.
pub fn capture_clipboard_variables(g: &Graph, captured_ids: &[JsString]) -> ClipboardVariables {
    fn capture_collection(
        g: &Graph,
        id: &JsString,
        collections: &mut IndexMap<JsString, Collection>,
    ) {
        if collections.contains_key(id) {
            return;
        }
        if let Some(collection) = g.vars().collections().get(id) {
            collections.insert(id.clone(), collection.clone());
        }
    }
    fn visit(
        g: &Graph,
        id: &JsString,
        variables: &mut IndexMap<JsString, Variable>,
        collections: &mut IndexMap<JsString, Collection>,
    ) {
        if variables.contains_key(id) {
            return;
        }
        let Some(variable) = g.vars().variables().get(id) else {
            return;
        };
        variables.insert(id.clone(), variable.clone());
        capture_collection(g, &variable.collection_id, collections);
        for (_, value) in &variable.values_by_mode.0 {
            for reference in value.references() {
                visit(g, &reference, variables, collections);
            }
            // A kept expression can name a mode of a collection none of its aliases reach.
            if let VarValue::Unsupported { modes, .. } = value {
                for mode_id in modes {
                    if let Some(collection) = g.vars().collections().values().find(|collection| {
                        collection.modes.iter().any(|mode| mode.mode_id == *mode_id)
                    }) {
                        capture_collection(g, &collection.id, collections);
                    }
                }
            }
        }
    }

    let mut variables: IndexMap<JsString, Variable> = IndexMap::new();
    let mut collections: IndexMap<JsString, Collection> = IndexMap::new();
    for id in captured_ids {
        let Some(node) = g.node(id) else { continue };
        if let Some(bound) = node.bound_variables.value() {
            for (_, variable_id) in &bound.0 {
                visit(g, variable_id, &mut variables, &mut collections);
            }
        }
        if let Some(runs) = node.style_runs.value() {
            for variable_id in style_run_references(runs).variables {
                visit(g, &variable_id, &mut variables, &mut collections);
            }
        }
        if let Some(modes) = node.variable_modes.value() {
            for (collection_id, _) in &modes.0 {
                capture_collection(g, collection_id, &mut collections);
            }
        }
        // An instance's overrides bind variables and pin modes on its layers too.
        if let Some(overrides) = node.instance_overrides.value() {
            let fields = std::iter::once(&overrides.self_)
                .chain(overrides.descendants.iter().map(|(_, entries)| entries));
            for entries in fields {
                for (field, value) in entries {
                    let Some(field_name) = field.to_rust() else {
                        continue;
                    };
                    if let JsValue::String(units) = value
                        && overridden_binding_field(&field_name).is_some()
                    {
                        visit(
                            g,
                            &JsString(units.clone()),
                            &mut variables,
                            &mut collections,
                        );
                    }
                    if let Some(collection) = overridden_variable_mode_collection(&field_name) {
                        capture_collection(g, &JsString::from(collection), &mut collections);
                    }
                }
            }
        }
    }
    let mut active_modes = Vec::new();
    for collection_id in collections.keys() {
        if let Some(mode_id) = g.vars().active_mode().get(collection_id)
            && !mode_id.0.is_empty()
        {
            active_modes.push((collection_id.clone(), mode_id.clone()));
        }
    }
    ClipboardVariables {
        active_modes,
        variables: variables.into_values().collect(),
        collections: collections.into_values().collect(),
    }
}

/// `matchClipboardCollections(graph, collections)` (`clipboard/conflicts.ts:73`): the document's
/// live, non-library collections matched by name (each used once), with modes matched by name.
pub fn match_clipboard_collections(
    g: &Graph,
    collections: &[Collection],
) -> IndexMap<JsString, ClipboardCollectionMerge> {
    let existing: Vec<&Collection> = g
        .vars()
        .collections()
        .values()
        .filter(|collection| !collection.is_deleted() && !is_library(collection))
        .collect();
    let mut claimed: Vec<JsString> = Vec::new();
    let mut matches: IndexMap<JsString, ClipboardCollectionMerge> = IndexMap::new();
    for source in collections {
        let matched = existing
            .iter()
            .find(|candidate| candidate.name == source.name && !claimed.contains(&candidate.id));
        let Some(matched) = matched else {
            continue;
        };
        claimed.push(matched.id.clone());
        let mut modes: IndexMap<JsString, JsString> = IndexMap::new();
        for mode in &source.modes {
            if let Some(found) = matched.modes.iter().find(|m| m.name == mode.name) {
                modes.insert(mode.mode_id.clone(), found.mode_id.clone());
            }
        }
        matches.insert(
            source.id.clone(),
            ClipboardCollectionMerge {
                collection_id: matched.id.clone(),
                modes,
            },
        );
    }
    matches
}

/// `matchClipboardStyles(graph, definitions)` (`clipboard/conflicts.ts:102`): the document's
/// style layers matched to copied definitions by name and type, each used once.
pub fn match_clipboard_styles(
    g: &Graph,
    definitions: &[SceneNode],
) -> IndexMap<JsString, SceneNode> {
    let existing: Vec<&SceneNode> = g.nodes().filter(|node| source_id(node).is_some()).collect();
    let mut claimed: Vec<JsString> = Vec::new();
    let mut matches: IndexMap<JsString, SceneNode> = IndexMap::new();
    for definition in definitions {
        let Some(definition_source) = source_id(definition) else {
            continue;
        };
        if definition
            .shared_style_type
            .value()
            .and_then(|kind| kind.as_ref())
            .is_none()
        {
            continue;
        }
        let found = existing.iter().find(|node| {
            let id = node.id.value().cloned().unwrap_or_default();
            node.name == definition.name
                && node.shared_style_type.value() == definition.shared_style_type.value()
                && !claimed.contains(&id)
        });
        let Some(found) = found else { continue };
        claimed.push(found.id.value().cloned().unwrap_or_default());
        matches.insert(definition_source.clone(), (*found).clone());
    }
    matches
}

/// `variablesByName(graph, collectionId)` (`clipboard/variables.ts:238`): a collection's
/// variables by name, the first of a repeated name winning.
fn variables_by_name(g: &Graph, collection_id: &JsString) -> IndexMap<JsString, Variable> {
    let mut by_name: IndexMap<JsString, Variable> = IndexMap::new();
    let Some(collection) = g.vars().collections().get(collection_id) else {
        return by_name;
    };
    for id in &collection.variable_ids {
        if let Some(variable) = g.vars().variables().get(id)
            && !by_name.contains_key(&variable.name)
        {
            by_name.insert(variable.name.clone(), variable.clone());
        }
    }
    by_name
}

/// The imported variables, their new ids and the undo actions of
/// `importClipboardVariables` (`clipboard/variables.ts:93`).
#[derive(Clone, Debug, Default)]
pub struct ImportedVariables {
    pub variable_ids: IndexMap<JsString, JsString>,
    pub collection_ids: IndexMap<JsString, JsString>,
    pub mode_ids: IndexMap<JsString, JsString>,
    pub dropped_modes: IndexSet<JsString>,
    collections: Vec<Collection>,
    variables: Vec<Variable>,
    added_to_existing: Vec<JsString>,
    active_modes: Vec<(JsString, JsString)>,
}

fn remap_variable_rest(
    rest: &[(JsString, JsValue)],
    target_modes: &[(JsString, JsString)],
) -> Vec<(JsString, JsValue)> {
    let mut out = rest.to_vec();
    let Some(at) = out
        .iter()
        .position(|(key, _)| key.0.iter().copied().eq("expressions".encode_utf16()))
    else {
        return out;
    };
    let value = out[at].1.clone();
    if !ops::truthy(&value) {
        out.remove(at);
        return out;
    }
    let mut expressions = JsObject::new();
    if let JsValue::Object(source) = &value {
        for (target, source_mode) in target_modes {
            let found = source
                .iter()
                .find(|(key, _)| *key == source_mode.0.as_slice())
                .map(|(_, entry)| entry);
            if let Some(entry) = found
                && ops::truthy(entry)
            {
                expressions.insert(target.0.as_slice(), entry.clone());
            }
        }
    }
    out[at].1 = JsValue::Object(expressions);
    out
}

/// `importClipboardVariables(graph, dependencies, merges, renamed)`
/// (`clipboard/variables.ts:93`): plans the collections and variables to add, without changing
/// the graph until [`ImportedVariables::apply`].
pub fn import_clipboard_variables(
    g: &mut Graph,
    dependencies: &ClipboardVariables,
    merges: &IndexMap<JsString, ClipboardCollectionMerge>,
    renamed: &IndexSet<JsString>,
) -> R<ImportedVariables> {
    let mut existing_by_collection: IndexMap<JsString, IndexMap<JsString, Variable>> =
        IndexMap::new();
    let mut reused: IndexSet<JsString> = IndexSet::new();
    let mut reused_ids: IndexMap<JsString, JsString> = IndexMap::new();
    for variable in &dependencies.variables {
        let Some(merge) = merges.get(&variable.collection_id) else {
            continue;
        };
        let names = existing_by_collection
            .entry(merge.collection_id.clone())
            .or_insert_with(|| variables_by_name(g, &merge.collection_id));
        if let Some(matched) = names.get(&variable.name)
            && matched.type_ == variable.type_
        {
            reused.insert(variable.id.clone());
            reused_ids.insert(variable.id.clone(), matched.id.clone());
        }
    }
    let mut calls = 0_usize;
    for collection in &dependencies.collections {
        if merges.contains_key(&collection.id) {
            continue;
        }
        calls += 1 + collection.modes.len();
    }
    for variable in &dependencies.variables {
        if !reused.contains(&variable.id) {
            calls += 1;
        }
    }
    let mut minted = if calls == 0 {
        Vec::new()
    } else {
        g.mint_entity_ids(calls)?
    };
    let mut minted = minted.drain(..);
    let mut collection_ids: IndexMap<JsString, JsString> = IndexMap::new();
    let mut mode_ids: IndexMap<JsString, JsString> = IndexMap::new();
    let mut dropped_modes: IndexSet<JsString> = IndexSet::new();
    for collection in &dependencies.collections {
        if let Some(merge) = merges.get(&collection.id) {
            collection_ids.insert(collection.id.clone(), merge.collection_id.clone());
            for mode in &collection.modes {
                if let Some(mode_id) = merge.modes.get(&mode.mode_id) {
                    mode_ids.insert(mode.mode_id.clone(), mode_id.clone());
                } else {
                    dropped_modes.insert(mode.mode_id.clone());
                }
            }
        } else {
            collection_ids.insert(collection.id.clone(), minted.next().unwrap_or_default());
            for mode in &collection.modes {
                mode_ids.insert(mode.mode_id.clone(), minted.next().unwrap_or_default());
            }
        }
    }
    let mut variable_ids: IndexMap<JsString, JsString> = IndexMap::new();
    for variable in &dependencies.variables {
        let mapped = match reused_ids.get(&variable.id) {
            Some(existing) => existing.clone(),
            None => minted.next().unwrap_or_default(),
        };
        variable_ids.insert(variable.id.clone(), mapped);
    }
    let map_mode = |id: &JsString| mode_ids.get(id).cloned().unwrap_or_else(|| id.clone());
    let map_variable = |id: &JsString| variable_ids.get(id).cloned().unwrap_or_else(|| id.clone());
    let mut taken_collection_names: Vec<JsString> = g
        .vars()
        .collections()
        .values()
        .map(|c| c.name.clone())
        .collect();
    let mut collections_out: Vec<Collection> = Vec::new();
    for collection in &dependencies.collections {
        if merges.contains_key(&collection.id) {
            continue;
        }
        let name = if renamed.contains(&collection.id) {
            numbered_name(&collection.name, &taken_collection_names)
        } else {
            collection.name.clone()
        };
        taken_collection_names.push(name.clone());
        let mut next = collection.clone();
        next.id = collection_ids
            .get(&collection.id)
            .cloned()
            .unwrap_or_else(|| collection.id.clone());
        next.name = name;
        next.modes = collection
            .modes
            .iter()
            .map(|mode| Mode {
                mode_id: map_mode(&mode.mode_id),
                ..mode.clone()
            })
            .collect();
        next.default_mode_id = map_mode(&collection.default_mode_id);
        next.variable_ids = collection
            .variable_ids
            .iter()
            .filter_map(|id| variable_ids.get(id).cloned())
            .collect();
        collections_out.push(next);
    }
    let mut names_in: IndexMap<JsString, Vec<JsString>> = IndexMap::new();
    let mut variables_out: Vec<Variable> = Vec::new();
    for variable in &dependencies.variables {
        if reused.contains(&variable.id) {
            continue;
        }
        let collection_id = collection_ids
            .get(&variable.collection_id)
            .cloned()
            .unwrap_or_else(|| variable.collection_id.clone());
        let merge = merges.get(&variable.collection_id);
        let names = names_in.entry(collection_id.clone()).or_insert_with(|| {
            if merge.is_some() {
                variables_by_name(g, &collection_id)
                    .keys()
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            }
        });
        let name = if merge.is_some() {
            numbered_name(&variable.name, names)
        } else {
            variable.name.clone()
        };
        names.push(name.clone());
        let merged_target = merge.and_then(|merge| {
            g.vars()
                .collections()
                .get(&merge.collection_id)
                .map(|target| (merge, target))
        });
        let target_modes: Vec<(JsString, JsString)> = match merged_target {
            Some((merge, target)) => {
                let fallback = dependencies
                    .collections
                    .iter()
                    .find(|collection| collection.id == variable.collection_id)
                    .map(|collection| collection.default_mode_id.clone())
                    .or_else(|| {
                        variable
                            .values_by_mode
                            .0
                            .first()
                            .map(|(mode, _)| mode.clone())
                    })
                    .unwrap_or_default();
                let mut source_of: IndexMap<JsString, JsString> = IndexMap::new();
                for (source, target_mode) in &merge.modes {
                    source_of.insert(target_mode.clone(), source.clone());
                }
                target
                    .modes
                    .iter()
                    .map(|mode| {
                        let source = source_of
                            .get(&mode.mode_id)
                            .cloned()
                            .unwrap_or_else(|| fallback.clone());
                        (mode.mode_id.clone(), source)
                    })
                    .collect()
            }
            None => variable
                .values_by_mode
                .0
                .iter()
                .map(|(mode, _)| (map_mode(mode), mode.clone()))
                .collect(),
        };
        let mut values: Record<VarValue> = Record::default();
        for (target, source) in &target_modes {
            if let Some(value) = variable
                .values_by_mode
                .0
                .iter()
                .find(|(key, _)| key == source)
                .map(|(_, value)| value)
            {
                let mut map_v = |id: &JsString| -> R<JsString> { Ok(map_variable(id)) };
                let mut map_m = |id: &JsString| -> JsString { map_mode(id) };
                let mapped = map_variable_value_references(value, &mut map_v, &mut map_m)?;
                values.insert(target.clone(), mapped);
            }
        }
        let rest = remap_variable_rest(&variable.rest, &target_modes);
        let mut next = variable.clone();
        next.id = variable_ids
            .get(&variable.id)
            .cloned()
            .unwrap_or_else(|| variable.id.clone());
        next.name = name;
        next.collection_id = collection_id;
        next.values_by_mode = values;
        next.rest = rest;
        variables_out.push(next);
    }
    let added_to_existing: Vec<JsString> = variables_out
        .iter()
        .filter(|variable| {
            !collections_out
                .iter()
                .any(|collection| collection.id == variable.collection_id)
        })
        .map(|variable| variable.id.clone())
        .collect();
    let mut active_modes: Vec<(JsString, JsString)> = Vec::new();
    for (collection_id, mode_id) in &dependencies.active_modes {
        if merges.contains_key(collection_id) {
            continue;
        }
        if let (Some(next_collection), Some(next_mode)) =
            (collection_ids.get(collection_id), mode_ids.get(mode_id))
            && !next_collection.0.is_empty()
            && !next_mode.0.is_empty()
        {
            active_modes.push((next_collection.clone(), next_mode.clone()));
        }
    }
    Ok(ImportedVariables {
        variable_ids,
        collection_ids,
        mode_ids,
        dropped_modes,
        collections: collections_out,
        variables: variables_out,
        added_to_existing,
        active_modes,
    })
}

impl ImportedVariables {
    /// `apply()`: adds the collections and variables and sets the active modes.
    pub fn apply(&self, g: &mut Graph) -> R<()> {
        for collection in &self.collections {
            g.add_collection(collection.clone())?;
        }
        for variable in &self.variables {
            g.add_variable(variable.clone())?;
        }
        for (collection_id, mode_id) in &self.active_modes {
            g.set_active_mode(collection_id.clone(), mode_id.clone());
        }
        Ok(())
    }

    /// `revert()`: removes what `apply()` added.
    pub fn revert(&self, g: &mut Graph) -> R<()> {
        for id in &self.added_to_existing {
            g.remove_variable(id)?;
        }
        for collection in &self.collections {
            g.remove_collection(&collection.id)?;
        }
        Ok(())
    }
}

/// `styleLinkValue(node, field)`: a style link field's value when the key is present.
pub(super) fn style_link_value(node: &SceneNode, field: &str) -> Option<Option<JsString>> {
    match fields::get(node, field)? {
        NodeField::Fillstyleid(Slot::Value(value))
        | NodeField::Strokestyleid(Slot::Value(value))
        | NodeField::Textstyleid(Slot::Value(value))
        | NodeField::Effectstyleid(Slot::Value(value))
        | NodeField::Gridstyleid(Slot::Value(value)) => Some(value),
        _ => None,
    }
}

/// `node[field] = null` for a style link field.
pub(super) fn clear_style_link(node: &mut SceneNode, field: &str) {
    let cleared = match field {
        "fillStyleId" => NodeField::Fillstyleid(Slot::Value(None)),
        "strokeStyleId" => NodeField::Strokestyleid(Slot::Value(None)),
        "textStyleId" => NodeField::Textstyleid(Slot::Value(None)),
        "effectStyleId" => NodeField::Effectstyleid(Slot::Value(None)),
        "gridStyleId" => NodeField::Gridstyleid(Slot::Value(None)),
        _ => return,
    };
    fields::set(node, cleared);
}

/// `remapClipboardVariableBindings(node, variables, collections, modeIds, styleIds, droppedModes)`
/// (`clipboard/variables.ts:257`).
pub fn remap_clipboard_variable_bindings(
    node: &mut SceneNode,
    variables: &IndexMap<JsString, JsString>,
    collections: &IndexMap<JsString, JsString>,
    mode_ids: &IndexMap<JsString, JsString>,
    style_ids: &IndexMap<JsString, JsString>,
    dropped_modes: &IndexSet<JsString>,
) -> R<()> {
    let bound = match &node.bound_variables {
        Field::Value(record) => record,
        Field::Absent | Field::Undefined => {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
    };
    let mut next_bound: Record<JsString> = Record::default();
    for (field, id) in &bound.0 {
        next_bound.insert(
            field.clone(),
            variables.get(id).cloned().unwrap_or_else(|| id.clone()),
        );
    }
    node.bound_variables = Field::Value(next_bound);
    let modes = match &node.variable_modes {
        Field::Value(record) => record,
        Field::Absent | Field::Undefined => {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
    };
    let mut next_modes: Record<JsString> = Record::default();
    for (id, mode) in &modes.0 {
        if dropped_modes.contains(mode) {
            continue;
        }
        next_modes.insert(
            collections.get(id).cloned().unwrap_or_else(|| id.clone()),
            mode_ids.get(mode).cloned().unwrap_or_else(|| mode.clone()),
        );
    }
    node.variable_modes = Field::Value(next_modes);
    for field in [
        "fillStyleId",
        "strokeStyleId",
        "textStyleId",
        "effectStyleId",
        "gridStyleId",
    ] {
        if let Some(Some(id)) = style_link_value(node, field)
            && let Some(mapped) = style_ids.get(&id)
        {
            let cleared = match field {
                "fillStyleId" => NodeField::Fillstyleid(Slot::Value(Some(mapped.clone()))),
                "strokeStyleId" => NodeField::Strokestyleid(Slot::Value(Some(mapped.clone()))),
                "textStyleId" => NodeField::Textstyleid(Slot::Value(Some(mapped.clone()))),
                "effectStyleId" => NodeField::Effectstyleid(Slot::Value(Some(mapped.clone()))),
                _ => NodeField::Gridstyleid(Slot::Value(Some(mapped.clone()))),
            };
            fields::set(node, cleared);
        }
    }
    if let Field::Value(runs) = &node.style_runs {
        let mapped = remap_style_run_references(
            runs,
            &mut |id: &JsString| -> R<JsString> {
                Ok(variables.get(id).cloned().unwrap_or_else(|| id.clone()))
            },
            &mut |id: &JsString| -> R<JsString> {
                Ok(style_ids.get(id).cloned().unwrap_or_else(|| id.clone()))
            },
            None::<fn(&JsString) -> JsString>,
        )?;
        node.style_runs = Field::Value(mapped);
    }
    if let Field::Value(state) = &node.instance_overrides {
        let mapped = remap_instance_override_state(
            state,
            |id| -> R<JsString> { Ok(id.clone()) },
            |id| -> R<JsString> { Ok(variables.get(id).cloned().unwrap_or_else(|| id.clone())) },
            Some(|id: &JsString| collections.get(id).cloned()),
            None::<fn(&JsString) -> Option<JsString>>,
        )?;
        node.instance_overrides = Field::Value(mapped);
    }
    Ok(())
}

/// `styledStrokes(target, style)` (`clipboard/existing-styles.ts:21`): a stroke style's paints
/// drawn along the layer's own strokes.
fn styled_strokes(target: &SceneNode, style: &SceneNode) -> Vec<Stroke> {
    let first = target.strokes.value().and_then(|strokes| strokes.first());
    let weight = first.map_or_else(
        || target.stroke_weight.value().copied().unwrap_or(0.0),
        |stroke| stroke.weight,
    );
    let align = first.map_or_else(
        || {
            target
                .stroke_align
                .value()
                .copied()
                .unwrap_or(scene_graph::types::SceneNodeStrokeAlign::Center)
        },
        |stroke| stroke.align,
    );
    let paints = style.fills.value().cloned().unwrap_or_default();
    paints
        .iter()
        .enumerate()
        .map(|(index, fill)| {
            let mut stroke = stroke_from_fill(fill);
            match target
                .strokes
                .value()
                .and_then(|strokes| strokes.get(index))
            {
                Some(own) => {
                    stroke.weight = own.weight;
                    stroke.align = own.align;
                    stroke.cap = own.cap.clone();
                    stroke.join = own.join.clone();
                    stroke.dash_pattern = own.dash_pattern.clone();
                }
                None => {
                    stroke.weight = weight;
                    stroke.align = align;
                }
            }
            stroke
        })
        .collect()
}

fn stroke_from_fill(fill: &Fill) -> Stroke {
    Stroke {
        align: scene_graph::types::SceneNodeStrokeAlign::Center,
        blend_mode: fill.blend_mode.clone(),
        cap: Field::Absent,
        color: fill.color.clone(),
        custom_effect_id: fill.custom_effect_id.clone(),
        dash_pattern: Field::Absent,
        density: fill.density.clone(),
        filters: fill.filters.clone(),
        gradient_stops: fill.gradient_stops.clone(),
        gradient_transform: fill.gradient_transform.clone(),
        horizontal_alignment: fill.horizontal_alignment.clone(),
        image_hash: fill.image_hash.clone(),
        image_rotation: fill.image_rotation.clone(),
        image_scale_mode: fill.image_scale_mode.clone(),
        image_transform: fill.image_transform.clone(),
        join: Field::Absent,
        mesh_columns: fill.mesh_columns.clone(),
        mesh_points: fill.mesh_points.clone(),
        mesh_rows: fill.mesh_rows.clone(),
        noise_size: fill.noise_size.clone(),
        noise_type: fill.noise_type.clone(),
        opacity: fill.opacity,
        pattern_spacing: fill.pattern_spacing.clone(),
        pattern_tile_type: fill.pattern_tile_type.clone(),
        scale: fill.scale.clone(),
        source_node_id: fill.source_node_id.clone(),
        spacing: fill.spacing.clone(),
        type_: fill.type_,
        vertical_alignment: fill.vertical_alignment.clone(),
        visible: fill.visible,
        weight: 0.0,
        key_order: fill.key_order.clone(),
    }
}

/// `styleValues(kind, target, style)` (`clipboard/existing-styles.ts:35`).
fn apply_style_values(kind: &str, target: &mut SceneNode, style: &SceneNode) -> R<()> {
    if kind == "stroke" {
        fields::set(
            target,
            NodeField::Strokes(Slot::Value(styled_strokes(target, style))),
        );
        return Ok(());
    }
    let names: &[&str] = match kind {
        "fill" => &["fills"],
        "effect" => &["effects"],
        "grid" => &["layoutGrids"],
        "text" => &[
            "fontFamily",
            "fontWeight",
            "italic",
            "fontStyle",
            "fontSize",
            "lineHeight",
            "letterSpacing",
            "textDecoration",
            "textCase",
            "fontFeatures",
            "paragraphSpacing",
            "paragraphIndent",
            "listSpacing",
        ],
        _ => return Ok(()),
    };
    for name in names {
        if let Some(field) = fields::get(style, name) {
            fields::set(target, field);
        }
    }
    Ok(())
}

fn styled_run(g: &Graph, run: &StyleRun, styles: &IndexMap<JsString, SceneNode>) -> StyleRun {
    let fill = match &run.style.fill_style_id {
        Field::Value(Some(id)) if styles.contains_key(id) => Some(id.clone()),
        _ => None,
    };
    let text = match &run.style.text_style_id {
        Field::Value(Some(id)) if styles.contains_key(id) => Some(id.clone()),
        _ => None,
    };
    if fill.is_none() && text.is_none() {
        return run.clone();
    }
    let mut style: CharacterStyleOverride = run.style.clone();
    if let Some(id) = fill {
        let patch = crate::e8::range::range_shared_style_patch(g, "fill", &id);
        crate::e6::style::overlay(&mut style, &patch);
    }
    if let Some(id) = text {
        let patch = crate::e8::range::range_shared_style_patch(g, "text", &id);
        crate::e6::style::overlay(&mut style, &patch);
    }
    StyleRun {
        style,
        ..run.clone()
    }
}

/// `applyExistingStyles(graph, node, styles)` (`clipboard/existing-styles.ts:56`): gives a pasted
/// layer the values of this document's styles it now uses in place of the copied ones.
pub fn apply_existing_styles(
    g: &Graph,
    node: &mut SceneNode,
    styles: &IndexMap<JsString, SceneNode>,
) -> R<()> {
    if styles.is_empty() {
        return Ok(());
    }
    for kind in ["fill", "stroke", "text", "effect", "grid"] {
        let Some(field) = shared_style_ref_key(kind) else {
            continue;
        };
        let Some(Some(id)) = style_link_value(node, field) else {
            continue;
        };
        if let Some(style) = styles.get(&id) {
            apply_style_values(kind, node, style)?;
        }
    }
    if let Field::Value(runs) = &node.style_runs {
        let mapped: Vec<StyleRun> = runs.iter().map(|run| styled_run(g, run, styles)).collect();
        node.style_runs = Field::Value(mapped);
    }
    Ok(())
}

/// The `NodePatch` assigning a style's fields to a node, for a style definition's own patch
/// helpers.
pub(crate) fn style_metadata_with_id(
    source: &Field<Shared<SourceMetadata>>,
    id: &JsString,
) -> Shared<SourceMetadata> {
    let mut metadata = source.value().cloned().unwrap_or(
        SourceMetadata {
            drawio: Field::Absent,
            edited_fields: Vec::new(),
            fig: FigmaSourcePayload {
                component_prop_assignments: Vec::new(),
                derived_symbol_data: Vec::new(),
                derived_symbol_data_layout_version: None,
                layout: None,
                raw_node_fields: Record::default(),
                raw_size: None,
                raw_transform: None,
                symbol_overrides: Vec::new(),
                uniform_scale_factor: None,
            },
            format: None,
            id: None,
            order_key: None,
        }
        .into(),
    );
    metadata.id = Some(id.clone());
    metadata
}

/// Unused placeholder kept for style definitions' patch shape: the node fields a style
/// definition sets when created.
pub(crate) fn style_creation_patch(
    definition: &SceneNode,
    name: &JsString,
    pasted_style_id: &JsString,
) -> NodePatch {
    let mut patch = scene_graph::scene::fields::to_patch(definition);
    for key in ["id", "parentId", "childIds"] {
        scene_graph::scene::fields::PatchExt::drop_key(&mut patch, key);
    }
    fields::PatchExt::put(&mut patch, NodeField::Name(Slot::Value(name.clone())));
    fields::PatchExt::put(
        &mut patch,
        NodeField::Source(Slot::Value(style_metadata_with_id(
            &definition.source,
            pasted_style_id,
        ))),
    );
    patch
}
