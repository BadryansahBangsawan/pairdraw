//! Port of `packages/fig/src/document/metadata.ts`.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    JsString, NodeField, NodePatch, PluginDataEntry, Slot, SourceMetadataFormat,
};

use crate::guid::{Guid, guid_to_string};

const PAIRDRAW_PLUGIN_ID: &str = "pairdraw";

fn units_to_string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn str_to_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn preset_label(preset: &str) -> Option<&'static str> {
    match preset {
        "ACCESSIBILITY" => Some("Accessibility"),
        "BEHAVIOR" => Some("Behavior"),
        "CONTENT" => Some("Content"),
        "DEVELOPMENT" => Some("Development"),
        "INTERACTION" => Some("Interaction"),
        _ => None,
    }
}

fn preset_color(preset: &str) -> Option<&'static str> {
    match preset {
        "ACCESSIBILITY" => Some("teal"),
        "BEHAVIOR" => Some("orange"),
        "CONTENT" => Some("green"),
        "DEVELOPMENT" => Some("blue"),
        "INTERACTION" => Some("violet"),
        _ => None,
    }
}

fn color_from_kiwi(color: &str) -> Option<&'static str> {
    match color {
        "YELLOW" => Some("yellow"),
        "ORANGE" => Some("orange"),
        "RED" => Some("red"),
        "PINK" => Some("pink"),
        "VIOLET" => Some("violet"),
        "BLUE" => Some("blue"),
        "TEAL" => Some("teal"),
        "GREEN" => Some("green"),
        _ => None,
    }
}

fn category_from_change(change: &JsObject) -> (JsString, JsObject) {
    let preset = match change.get("preset") {
        Some(JsValue::String(u)) if !u.is_empty() && units_to_string(u) != "NONE" => {
            Some(units_to_string(u))
        }
        _ => None,
    };
    let custom = match change.get("custom") {
        Some(JsValue::Object(obj)) => Some(obj),
        _ => None,
    };
    let id_str = match change.get("id") {
        Some(JsValue::Object(obj)) => Guid::from_js_object(obj)
            .map(|g| guid_to_string(&g))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let label_units = if let Some(p) = &preset {
        str_to_units(preset_label(p).unwrap_or(p.as_str()))
    } else {
        match custom.and_then(|c| c.get("label")) {
            Some(JsValue::String(u)) => u.clone(),
            _ => Vec::new(),
        }
    };
    let color = if let Some(p) = &preset {
        preset_color(p).unwrap_or("yellow")
    } else {
        match custom.and_then(|c| c.get("color")) {
            Some(JsValue::String(u)) => color_from_kiwi(&units_to_string(u)).unwrap_or("yellow"),
            _ => "yellow",
        }
    };
    let custom_color = match custom.and_then(|c| c.get("customColor")) {
        Some(JsValue::Object(cc)) => {
            let mut out = JsObject::new();
            out.insert("r", cc.get("r").cloned().unwrap_or(JsValue::Undefined));
            out.insert("g", cc.get("g").cloned().unwrap_or(JsValue::Undefined));
            out.insert("b", cc.get("b").cloned().unwrap_or(JsValue::Undefined));
            out.insert("a", cc.get("a").cloned().unwrap_or(JsValue::Undefined));
            JsValue::Object(out)
        }
        _ => JsValue::Null,
    };
    let id_units = str_to_units(&id_str);
    let mut obj = JsObject::new();
    obj.insert("id", JsValue::String(id_units.clone()));
    obj.insert("label", JsValue::String(label_units));
    obj.insert("color", JsValue::String(str_to_units(color)));
    obj.insert("isPreset", JsValue::Bool(preset.is_some()));
    obj.insert("customColor", custom_color);
    (JsString(id_units), obj)
}

fn read_enabled_libraries(document: &JsObject) -> Vec<(JsString, JsObject)> {
    let Some(JsValue::Array(entries)) = document.get("pluginData") else {
        return Vec::new();
    };
    let raw_value = entries.iter().find_map(|item| {
        let JsValue::Object(entry) = item else {
            return None;
        };
        let plugin_id = match entry.get("pluginID") {
            Some(JsValue::String(u)) => units_to_string(u),
            _ => return None,
        };
        let key = match entry.get("key") {
            Some(JsValue::String(u)) => units_to_string(u),
            _ => return None,
        };
        if plugin_id != PAIRDRAW_PLUGIN_ID || key != "enabledLibraries" {
            return None;
        }
        match entry.get("value") {
            Some(JsValue::String(u)) => Some(u.as_slice()),
            _ => None,
        }
    });
    let Some(raw) = raw_value else {
        return Vec::new();
    };
    let Some(parsed_json) = js_json::parse(raw) else {
        return Vec::new();
    };
    let Ok(JsValue::Array(items)) = js_value::from_json(&parsed_json) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let JsValue::Object(obj) = item else {
            continue;
        };
        let Some(JsValue::String(library_id)) = obj.get("libraryId") else {
            continue;
        };
        let Some(JsValue::String(revision_id)) = obj.get("revisionId") else {
            continue;
        };
        let enabled = matches!(obj.get("enabled"), Some(JsValue::Bool(true)));
        let mut binding = JsObject::new();
        binding.insert("libraryId", JsValue::String(library_id.clone()));
        binding.insert("revisionId", JsValue::String(revision_id.clone()));
        binding.insert("enabled", JsValue::Bool(enabled));
        out.push((JsString(library_id.clone()), binding));
    }
    out
}

fn set_raw_field(fields: &mut Vec<(JsString, JsValue)>, key: &str, value: JsValue) {
    let js_key = JsString::from(key);
    if let Some((_, existing)) = fields.iter_mut().find(|(k, _)| *k == js_key) {
        *existing = value;
    } else {
        fields.push((js_key, value));
    }
}

/// `applyDocumentMetadata(graph, document)` (`metadata.ts:8`).
pub fn apply_document_metadata(
    graph: &mut Graph,
    document: Option<&JsObject>,
) -> Result<(), String> {
    let Some(document) = document else {
        return Ok(());
    };
    let root_id = graph.root_id().clone();
    let Some(root) = graph.node(&root_id) else {
        return Ok(());
    };
    let mut source =
        root.source
            .value()
            .cloned()
            .unwrap_or_else(|| scene_graph::types::SourceMetadata {
                drawio: scene_graph::types::Field::Absent,
                edited_fields: Vec::new(),
                fig: scene_graph::types::FigmaSourcePayload {
                    component_prop_assignments: Vec::new(),
                    derived_symbol_data: Vec::new(),
                    derived_symbol_data_layout_version: None,
                    layout: None,
                    raw_node_fields: scene_graph::types::Record(Vec::new()),
                    raw_size: None,
                    raw_transform: None,
                    symbol_overrides: Vec::new(),
                    uniform_scale_factor: None,
                },
                format: None,
                id: None,
                order_key: None,
            });
    source.format = Some(SourceMetadataFormat::Fig);
    let stroke_join = document
        .get("strokeJoin")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let stroke_weight = document
        .get("strokeWeight")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    set_raw_field(&mut source.fig.raw_node_fields.0, "strokeJoin", stroke_join);
    set_raw_field(
        &mut source.fig.raw_node_fields.0,
        "strokeWeight",
        stroke_weight,
    );

    let plugin_data = match document.get("pluginData") {
        Some(JsValue::Array(entries)) => entries
            .iter()
            .map(|item| {
                let obj = match item {
                    JsValue::Object(o) => Some(o),
                    _ => None,
                };
                let get_str = |k: &str| match obj.and_then(|o| o.get(k)) {
                    Some(JsValue::String(u)) => JsString(u.clone()),
                    _ => JsString::default(),
                };
                PluginDataEntry {
                    plugin_id: get_str("pluginID"),
                    key: get_str("key"),
                    value: get_str("value"),
                }
            })
            .collect(),
        _ => Vec::new(),
    };

    graph.assign_in_place(
        &root_id,
        &NodePatch(vec![
            NodeField::Source(Slot::Value(source)),
            NodeField::Plugindata(Slot::Value(plugin_data)),
        ]),
    )?;

    if let Some(JsValue::Object(cats)) = document.get("annotationCategories")
        && let Some(JsValue::Array(items)) = cats.get("items")
    {
        for item in items {
            if let JsValue::Object(cat_obj) = item {
                let (id, read) = category_from_change(cat_obj);
                if !id.0.is_empty() {
                    graph
                        .annotation_categories
                        .insert(id, JsValue::Object(read));
                }
            }
        }
    }

    for (library_id, binding) in read_enabled_libraries(document) {
        graph
            .enabled_libraries
            .insert(library_id, JsValue::Object(binding));
    }

    Ok(())
}
