//! The small `.fig` helpers of `io/formats/fig/` that read the graph: the thumbnail page
//! (`thumbnail-page.ts`), the compression the document asks for (`compression.ts`) and the
//! DOCUMENT record's plugin data (`document-metadata.ts`).

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{self, PAIRDRAW_PLUGIN_ID, fields, is_plugin_data_entry};
use scene_graph::types::{JsString, PluginDataEntry};

use crate::R;
use crate::text::js_trim;

const COVER_PAGE_NAME: &str = "cover";

/// `figThumbnailPageId(pages)` (thumbnail-page.ts:11): `(id, name)` per page.
pub fn thumbnail_page_id(pages: &[(JsString, JsString)]) -> Option<JsString> {
    let names: Vec<String> = pages
        .iter()
        .map(|(_, name)| String::from_utf16_lossy(js_trim(&name.0)).to_lowercase())
        .collect();
    let at = names
        .iter()
        .position(|name| name == COVER_PAGE_NAME)
        .or_else(|| names.iter().position(|name| name.contains(COVER_PAGE_NAME)))
        .or(if pages.is_empty() { None } else { Some(0) });
    at.map(|i| pages[i].0.clone())
}

/// `FIG_COMPRESSION_LEVELS` (compression.ts:9).
fn level(compression: &str) -> f64 {
    match compression {
        "smaller" => 9.0,
        "smallest" => 19.0,
        _ => 3.0,
    }
}

/// `figCompressionOf(graph)` (compression.ts:16): the root's `figCompression`, or `fast`.
pub fn compression_of(g: &Graph) -> String {
    let entries = plugin_data::node_entries(g, g.root_id());
    match plugin_data::read_plugin_data(entries, &fields::FIG_COMPRESSION) {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => "fast".to_owned(),
    }
}

/// `figCompressionLevel(graph)` (compression.ts:27).
pub fn compression_level(g: &Graph) -> f64 {
    level(&compression_of(g))
}

/// `applyDocumentPluginData(documentNodeChange, graph)` (document-metadata.ts:14): the
/// `pluginData` it sets, merged as the writer does.
pub fn document_plugin_data(g: &Graph) -> R<Vec<JsValue>> {
    let root = plugin_data::node_entries(g, g.root_id());
    let bindings: Vec<JsValue> = g.enabled_libraries.values().cloned().collect();
    let key_entry = |key: &str, value: Vec<u16>| PluginDataEntry {
        key: key.into(),
        plugin_id: PAIRDRAW_PLUGIN_ID.into(),
        value: JsString(value),
    };
    // `rootPluginData` is `[]` without a document node.
    let base: Vec<PluginDataEntry> = root.map(<[_]>::to_vec).unwrap_or_default();
    let opened = base
        .iter()
        .find(|entry| is_plugin_data_entry(entry, "enabledLibraries"))
        .cloned();
    let with_libraries: Vec<PluginDataEntry> = if bindings.is_empty() {
        let mut kept: Vec<PluginDataEntry> = base
            .iter()
            .filter(|entry| !is_plugin_data_entry(entry, "enabledLibraries"))
            .cloned()
            .collect();
        kept.extend(opened);
        kept
    } else {
        let mut kept: Vec<PluginDataEntry> = base
            .iter()
            .filter(|entry| !is_plugin_data_entry(entry, "enabledLibraries"))
            .cloned()
            .collect();
        kept.push(key_entry(
            "enabledLibraries",
            plugin_data::schema::stringify(&JsValue::Array(bindings)),
        ));
        kept
    };
    let mut merged: Vec<PluginDataEntry> = with_libraries
        .into_iter()
        .filter(|entry| !is_plugin_data_entry(entry, "documentId"))
        .collect();
    merged.push(key_entry(
        "documentId",
        plugin_data::schema::stringify(&JsValue::String(g.root_id().0.clone())),
    ));
    Ok(fig_graph::export::generated::merge_plugin_data(&merged))
}
