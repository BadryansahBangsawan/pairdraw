//! How a copy from another document brings what its layers use (`clipboard/conflicts.ts`,
//! `clipboard/detach.ts`, `clipboard/component-matches.ts`): the plan the import question shows,
//! its answer, the values of layers pasted as is, and the components a repeated paste reuses.

use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::extra::STYLE_LINK_FIELDS;
use scene_graph::scene::fields;
use scene_graph::scene::plugin_data::{
    PluginDataField, PluginDataRole, read_plugin_data, schema, with_plugin_data,
};
use scene_graph::scene::variables::Fallback;
use scene_graph::types::{
    Field, JsString, NodeField, NodePatch, Record, SceneNode, SharedStyleType, Slot,
};

use super::clipboard::{ClipboardSnapshot, Tree, collect_subtrees};
use super::clipboard_variables::{
    clear_style_link, match_clipboard_collections, match_clipboard_styles,
};
use crate::e7::bindings::{resolved_run_bindings, resolved_value_bindings};
use crate::{R, kind, node_id};

/// `ClipboardImportChoice` (conflicts.ts:44): how a paste from another document treats the
/// variables and styles its layers use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardImportChoice {
    /// The layers with the values they showed when copied, linked to nothing.
    AsIs,
    /// The variables and styles come along. A same-named collection or style of this document is
    /// used, except for the source ids listed here, which are added under a new name.
    Import { add_renamed: Vec<JsString> },
}

impl ClipboardImportChoice {
    /// `addsRenamed(choice, sourceId)` (conflicts.ts:63).
    pub(super) fn adds_renamed(choice: Option<&Self>, id: &JsString) -> bool {
        matches!(choice, Some(Self::Import { add_renamed }) if add_renamed.contains(id))
    }
}

/// A copied collection of [`ClipboardImportPlan`]; `existing` is this document's, by id and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectionDependency {
    pub id: JsString,
    pub name: JsString,
    pub variable_count: usize,
    pub existing: Option<(JsString, JsString)>,
}

/// A copied style of [`ClipboardImportPlan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleDependency {
    pub id: JsString,
    pub name: JsString,
    pub type_: SharedStyleType,
    pub existing: Option<(JsString, JsString)>,
}

/// `ClipboardImportPlan` (conflicts.ts:38).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardImportPlan {
    pub collections: Vec<CollectionDependency>,
    pub styles: Vec<StyleDependency>,
}

fn source_id(node: &SceneNode) -> Option<&JsString> {
    node.source
        .value()
        .and_then(|source| source.id.as_ref())
        .filter(|id| !id.0.is_empty())
}

fn name_of(node: &SceneNode) -> JsString {
    node.name.value().cloned().unwrap_or_default()
}

/// `planClipboardImport(graph, snapshot)` (conflicts.ts:133): what a paste of the snapshot would
/// bring into this document, nothing for a copy from this document.
#[must_use]
pub fn plan_clipboard_import(g: &Graph, snapshot: &ClipboardSnapshot) -> ClipboardImportPlan {
    if snapshot.source_root_id == *g.root_id() {
        return ClipboardImportPlan::default();
    }
    let dependencies = &snapshot.variable_dependencies;
    let merges = match_clipboard_collections(g, &dependencies.collections);
    let matches = match_clipboard_styles(g, &snapshot.style_definitions);
    ClipboardImportPlan {
        collections: dependencies
            .collections
            .iter()
            .map(|collection| CollectionDependency {
                id: collection.id.clone(),
                name: collection.name.clone(),
                variable_count: dependencies
                    .variables
                    .iter()
                    .filter(|variable| variable.collection_id == collection.id)
                    .count(),
                existing: merges
                    .get(&collection.id)
                    .and_then(|merge| g.vars().collections().get(&merge.collection_id))
                    .map(|found| (found.id.clone(), found.name.clone())),
            })
            .collect(),
        styles: snapshot
            .style_definitions
            .iter()
            .filter_map(|definition| {
                let id = source_id(definition)?;
                Some(StyleDependency {
                    id: id.clone(),
                    name: name_of(definition),
                    type_: (*definition.shared_style_type.value()?)?,
                    existing: matches
                        .get(id)
                        .and_then(|found| Some((source_id(found)?.clone(), name_of(found)))),
                })
            })
            .collect(),
    }
}

/// `resolvedClipboardBindings(graph, node)` (detach.ts:14): the values a layer's variable
/// bindings show where it is copied, for the fields whose stored value differs.
pub(super) fn resolved_clipboard_bindings(g: &Graph, node: &SceneNode) -> Option<NodePatch> {
    let binds_layer = node
        .bound_variables
        .value()
        .is_some_and(|b| !b.0.is_empty());
    let binds_characters = node.style_runs.value().is_some_and(|runs| {
        runs.iter()
            .any(|run| run.style.bound_variables.value().is_some())
    });
    if !binds_layer && !binds_characters {
        return None;
    }
    let mut resolved = g.resolved_numeric_bindings(node, Fallback::Active);
    for patch in [
        resolved_value_bindings(g, node, Fallback::Active),
        resolved_run_bindings(g, node, Fallback::Active),
        g.shown_paint_bindings(&node_id(node)),
    ] {
        for field in patch.0 {
            fields::PatchExt::put(&mut resolved, field);
        }
    }
    (!resolved.0.is_empty()).then_some(resolved)
}

/// `detachClipboardNode(node, resolved)` (detach.ts:49) for a copied layer and the layers in it:
/// the values they showed, with no variables, modes or styles.
pub(super) fn detach_tree(tree: &Tree, resolved: &IndexMap<JsString, NodePatch>) -> Tree {
    let mut node = tree.node.clone();
    if let Some(values) = resolved.get(&node_id(&tree.node)) {
        for field in &values.0 {
            fields::set(&mut node, field.clone());
        }
    }
    node.bound_variables = Field::Value(Record::default());
    node.variable_binding_scales = Field::Value(Record::default());
    node.variable_modes = Field::Value(Record::default());
    for field in STYLE_LINK_FIELDS {
        clear_style_link(&mut node, field);
    }
    if let Field::Value(runs) = &mut node.style_runs {
        for run in runs {
            run.style.bound_variables = Field::Absent;
            run.style.variable_binding_scales = Field::Absent;
            run.style.text_style_id = Field::Absent;
            run.style.fill_style_id = Field::Absent;
        }
    }
    Tree {
        node,
        children: tree
            .children
            .iter()
            .map(|child| detach_tree(child, resolved))
            .collect(),
    }
}

/// `clipboardOriginSchema` (plugin-data/fields.ts:80).
fn clipboard_origin_schema(value: &JsValue) -> Option<JsValue> {
    let id = |value: &JsValue| {
        schema::string(value)
            .filter(|units| (1..=64).contains(&units.len()))
            .map(|units| JsValue::String(units.to_vec()))
    };
    schema::Obj::new(value)?
        .req("documentId", id)?
        .req("nodeId", id)?
        .end()
}

const CLIPBOARD_ORIGIN: PluginDataField = PluginDataField::json(
    "clipboardOrigin",
    PluginDataRole::Bookkeeping,
    clipboard_origin_schema,
);

/// The id `node` had in the document it was copied from, when that is `document`.
fn origin_in(node: &SceneNode, document: &JsString) -> Option<JsString> {
    let origin = read_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &CLIPBOARD_ORIGIN,
    )?;
    let text = |key: &str| schema::member(&origin, key).and_then(schema::string);
    (text("documentId")? == document.0.as_slice())
        .then(|| text("nodeId").map(|id| JsString(id.to_vec())))
        .flatten()
}

/// A dependency layer's plugin data with the record of where it was copied from.
pub(super) fn with_clipboard_origin(node: &SceneNode, document: &JsString) -> R<NodeField> {
    let mut origin = JsObject::new();
    origin.insert("documentId", JsValue::String(document.0.clone()));
    origin.insert("nodeId", JsValue::String(node_id(node).0));
    with_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &CLIPBOARD_ORIGIN,
        Some(&JsValue::Object(origin)),
    )
    .map(|entries| NodeField::Plugindata(Slot::Value(entries)))
}

fn text_key(field: &Field<Option<JsString>>) -> Option<&JsString> {
    field
        .value()
        .and_then(Option::as_ref)
        .filter(|key| !key.0.is_empty())
}

/// `matchClipboardComponents(graph, sourceRootId, dependencies)` (component-matches.ts:15): by a
/// dependency's id, the component or set already in this document it becomes, when it came from
/// that document before; names are never compared.
pub(super) fn match_clipboard_components(
    g: &Graph,
    document: &JsString,
    dependencies: &[Tree],
) -> IndexMap<JsString, JsString> {
    let mut by_origin: IndexMap<JsString, JsString> = IndexMap::new();
    let mut by_source: IndexMap<JsString, JsString> = IndexMap::new();
    let mut by_key: IndexMap<JsString, JsString> = IndexMap::new();
    for root in g
        .nodes()
        .filter(|node| matches!(kind(node), "COMPONENT" | "COMPONENT_SET"))
    {
        let id = node_id(root);
        if let Some(origin) = origin_in(root, document) {
            by_origin.insert(origin, id.clone());
        }
        if let Some(source) = source_id(root) {
            by_source.insert(source.clone(), id.clone());
        }
        for key in [&root.source_library_key, &root.component_key]
            .into_iter()
            .filter_map(text_key)
        {
            by_key.entry(key.clone()).or_insert_with(|| id.clone());
        }
    }
    fn match_children(
        trees: &[Tree],
        by_origin: &IndexMap<JsString, JsString>,
        by_source: &IndexMap<JsString, JsString>,
        matches: &mut IndexMap<JsString, JsString>,
    ) {
        for tree in trees {
            let id = node_id(&tree.node);
            let existing = by_origin
                .get(&id)
                .or_else(|| source_id(&tree.node).and_then(|source| by_source.get(source)));
            if let Some(existing) = existing {
                matches.insert(id, existing.clone());
            }
            match_children(&tree.children, by_origin, by_source, matches);
        }
    }
    let mut matches: IndexMap<JsString, JsString> = IndexMap::new();
    let mut matched: IndexSet<JsString> = IndexSet::new();
    for dependency in dependencies {
        let node = &dependency.node;
        let existing = by_origin
            .get(&node_id(node))
            .or_else(|| text_key(&node.source_library_key).and_then(|key| by_key.get(key)))
            .or_else(|| text_key(&node.component_key).and_then(|key| by_key.get(key)))
            .or_else(|| source_id(node).and_then(|source| by_source.get(source)));
        let Some(existing) = existing else { continue };
        if !matched.insert(existing.clone()) {
            continue;
        }
        matches.insert(node_id(node), existing.clone());
        let mut child_origin: IndexMap<JsString, JsString> = IndexMap::new();
        let mut child_source: IndexMap<JsString, JsString> = IndexMap::new();
        for child in collect_subtrees(g, std::slice::from_ref(existing)) {
            if let Some(origin) = origin_in(&child, document) {
                child_origin.insert(origin, node_id(&child));
            }
            if let Some(source) = source_id(&child) {
                child_source.insert(source.clone(), node_id(&child));
            }
        }
        match_children(
            &dependency.children,
            &child_origin,
            &child_source,
            &mut matches,
        );
    }
    matches
}
