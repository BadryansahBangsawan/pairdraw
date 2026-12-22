//! `library/source-publication.ts`: the source library publication in the root's plugin data.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{
    PluginDataField, PluginDataRole, read_plugin_data, with_plugin_data,
};
use scene_graph::types::{Field, NodeField, NodePatch, Slot};

use crate::util::R;

fn source_library_publication_schema(value: &JsValue) -> Option<JsValue> {
    let JsValue::Object(object) = value else {
        return None;
    };
    let required = |key: &str| -> Option<JsValue> {
        match object.get(key) {
            Some(value @ JsValue::String(_)) => Some(value.clone()),
            _ => None,
        }
    };
    let library_id = required("libraryId")?;
    let revision_id = required("revisionId")?;
    let name = required("name")?;
    let mut out = JsObject::new();
    out.insert("libraryId", library_id);
    out.insert("revisionId", revision_id);
    out.insert("name", name);
    if let Some(value) = object.get("catalogSource") {
        match value {
            JsValue::String(_) => {
                out.insert("catalogSource", value.clone());
            }
            JsValue::Undefined => {}
            _ => return None,
        }
    }
    Some(JsValue::Object(out))
}

const SOURCE_LIBRARY_PUBLICATION: PluginDataField = PluginDataField::json(
    "sourceLibraryPublication",
    PluginDataRole::Bookkeeping,
    source_library_publication_schema,
);

/// `readSourceLibraryPublication(graph)` (`source-publication.ts:8`).
pub fn read_source_library_publication(graph: &Graph) -> Option<JsValue> {
    let root = graph.node(graph.root_id())?;
    read_plugin_data(
        root.plugin_data.value().map(Vec::as_slice),
        &SOURCE_LIBRARY_PUBLICATION,
    )
}

/// `writeSourceLibraryPublication(graph, publication)` (`source-publication.ts:13`).
pub fn write_source_library_publication(graph: &mut Graph, publication: &JsValue) -> R<()> {
    let root_id = graph.root_id().clone();
    let Some(root) = graph.node(&root_id) else {
        return Ok(());
    };
    let next = {
        let entries = match &root.plugin_data {
            Field::Value(entries) => Some(entries.as_slice()),
            Field::Absent | Field::Undefined => None,
        };
        with_plugin_data(entries, &SOURCE_LIBRARY_PUBLICATION, Some(publication))?
    };
    // TS updates `root.id` (the raw node's id), which is a no-op when it is not a graph key.
    let Some(target_id) = crate::revision::node_id(graph, &root_id) else {
        return Ok(());
    };
    if graph.node(&target_id).is_none() {
        return Ok(());
    }
    let patch = NodePatch(vec![NodeField::Plugindata(Slot::Value(next))]);
    crate::revision::assert_raw_source_editable(graph, &target_id)?;
    crate::revision::clear_raw_overlays(graph, &target_id, &patch);
    graph.update_node(&target_id, patch)?;
    Ok(())
}
