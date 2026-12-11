//! Document metadata helpers (`thumbnail-page.ts`, `compression.ts`, `document-metadata.ts`).

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{self, PAIRDRAW_PLUGIN_ID, fields, is_plugin_data_entry};
use scene_graph::types::{JsString, PluginDataEntry};

use crate::R;

const COVER_PAGE_NAME: &str = "cover";

fn is_js_space(u: u16) -> bool {
    matches!(
        u,
        0x0009..=0x000D
            | 0x0020
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

fn js_trim(units: &[u16]) -> &[u16] {
    let start = units
        .iter()
        .position(|&u| !is_js_space(u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|&u| !is_js_space(u))
        .map_or(start, |i| i + 1);
    &units[start..end]
}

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

pub fn compression_of(g: &Graph) -> String {
    let entries = plugin_data::node_entries(g, g.root_id());
    match plugin_data::read_plugin_data(entries, &fields::FIG_COMPRESSION) {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => "fast".to_owned(),
    }
}

pub fn compression_level(g: &Graph) -> f64 {
    match compression_of(g).as_str() {
        "smaller" => 9.0,
        "smallest" => 19.0,
        _ => 3.0,
    }
}

pub fn document_plugin_data(g: &Graph) -> R<Vec<JsValue>> {
    let root = plugin_data::node_entries(g, g.root_id());
    let bindings: Vec<JsValue> = g.enabled_libraries.values().cloned().collect();
    let key_entry = |key: &str, value: Vec<u16>| PluginDataEntry {
        key: key.into(),
        plugin_id: PAIRDRAW_PLUGIN_ID.into(),
        value: JsString(value),
    };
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
