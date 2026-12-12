//! `library/snapshot.ts`: the canonical content of an asset root, and the descriptors validation
//! hashes. The input is the serialized node object — what TS canonicalLibraryNode enumerates —
//! so unknown and not-yet-typed fields hash exactly as the original does.

use std::collections::HashMap;

use js_value::JsValue;
use serde_json::{Map, Value, json};

use crate::hash::content_hash;

const VOLATILE: [&str; 12] = [
    "id",
    "parentId",
    "childIds",
    "source",
    "instanceOverrides",
    "componentPropertyAssignments",
    "textPicture",
    "derivedTextGlyphs",
    "derivedLayout",
    "derivedTextHeight",
    "librarySource",
    "componentId",
];

const NOT_CONTENT_KEYS: [&str; 21] = [
    "textDirection",
    "layoutDirection",
    "primaryAxisAlign",
    "nodeType",
    "boundVariables",
    "exportSettings",
    "replacedLayers",
    "textPathBox",
    "librarySource",
    "clipboardOrigin",
    "documentId",
    "enabledLibraries",
    "sourceLibraryPublication",
    "penImports",
    "nonce",
    "rendered",
    "styleId",
    "tags",
    "thumbnail",
    "thumbnailScale",
    "variableBindingScales",
];

const NOT_CONTENT_EXTRA_KEYS: [&str; 5] = [
    "modeConditions",
    "modeAttribute",
    "meshFills",
    "variationSet",
    "variationStandIn",
];

fn string_field(node: &Value, key: &str) -> Option<String> {
    node.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn parent_of<'a>(nodes: &'a HashMap<String, Value>, node: &Value) -> Option<&'a Value> {
    let parent = node.get("parentId")?.as_str()?;
    nodes.get(parent)
}

/// `existingAssetKey(node)`.
pub fn existing_asset_key(node: &Value) -> Option<String> {
    string_field(node, "componentKey")
        .or_else(|| string_field(node, "sourceLibraryKey"))
        .or_else(|| string_field(node, "publishId"))
}

/// `String(value)` for the name TS interpolates into the asset-key error.
fn value_display(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => {
            js_json::number_to_string(number.as_f64().unwrap_or(f64::NAN))
        }
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => value_display(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

fn asset_key(node: &Value) -> Result<String, String> {
    let key = existing_asset_key(node).ok_or_else(|| {
        format!(
            "Component {} has no stable library asset key",
            value_display(node.get("name"))
        )
    })?;
    crate::identity::assert_asset_key(&key)?;
    Ok(key)
}

fn referenced_asset_key(nodes: &HashMap<String, Value>, node: &Value) -> Result<String, String> {
    let parent = parent_of(nodes, node);
    if parent.is_some_and(|parent| {
        parent.get("type").and_then(Value::as_str) == Some("COMPONENT_SET")
            && existing_asset_key(node).is_none()
    }) {
        asset_key(parent.unwrap_or(node))
    } else {
        asset_key(node)
    }
}

fn plugin_data_content(value: &Value) -> Value {
    let Value::Array(items) = value else {
        return Value::Array(Vec::new());
    };
    Value::Array(
        items
            .iter()
            .filter(|entry| {
                let plugin = entry
                    .get("pluginId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if plugin != "pairdraw" && plugin != "open-pencil" {
                    return true;
                }
                let key = entry.get("key").and_then(Value::as_str).unwrap_or_default();
                !NOT_CONTENT_KEYS.contains(&key) && !NOT_CONTENT_EXTRA_KEYS.contains(&key)
            })
            .cloned()
            .collect(),
    )
}

fn normalize_field(key: &str, value: &mut Value) {
    if key == "lineHeight" {
        if value.is_null() || value.as_f64() == Some(17.0) {
            *value = Value::Null;
        }
        return;
    }
    if key == "fontFeatures" {
        let default = json!([
            {"tag": "LIGA", "enabled": true},
            {"tag": "CALT", "enabled": true}
        ]);
        if value.as_array().is_some_and(Vec::is_empty) || *value == default {
            *value = json!([]);
        }
        return;
    }
    if key == "fills"
        && let Value::Array(items) = value
    {
        for paint in items {
            if let Value::Object(entries) = paint {
                if entries.get("blendMode") == Some(&json!("NORMAL")) {
                    entries.remove("blendMode");
                }
                if !entries.contains_key("color") {
                    entries.insert("color".to_owned(), json!({}));
                }
            }
        }
    }
}

/// `canonicalLibraryNode(graph, node, dependencyStack)` over serialized node objects.
pub fn canonical_library_node(
    nodes: &HashMap<String, Value>,
    node: &Value,
    stack: &mut Vec<String>,
) -> Result<Value, String> {
    let mut out: Map<String, Value> = node.as_object().cloned().unwrap_or_default();
    for key in VOLATILE {
        out.remove(key);
    }
    out.remove("name");
    out.remove("symbolDescription");
    out.remove("instanceIndex");
    if let Some(plugin_data) = out.get("pluginData") {
        let filtered = plugin_data_content(plugin_data);
        out.insert("pluginData".to_owned(), filtered);
    }
    let style = string_field(node, "fontStyle").unwrap_or_else(|| {
        sg_font_style::standard_style_name(
            node.get("fontWeight")
                .and_then(Value::as_f64)
                .unwrap_or(400.0),
            node.get("italic").and_then(Value::as_bool).unwrap_or(false),
        )
    });
    out.insert(
        "fontStyle".to_owned(),
        json!(style.to_lowercase().replace(char::is_whitespace, "")),
    );
    let keys: Vec<String> = out.keys().cloned().collect();
    for key in keys {
        if let Some(field) = out.get_mut(&key) {
            normalize_field(&key, field);
        }
    }
    let component = node
        .get("componentId")
        .and_then(Value::as_str)
        .and_then(|id| nodes.get(id));
    let dependency_key = match component {
        Some(component)
            if matches!(
                component.get("type").and_then(Value::as_str),
                Some("COMPONENT" | "COMPONENT_SET")
            ) =>
        {
            Some(referenced_asset_key(nodes, component)?)
        }
        _ => None,
    };
    let dependency = match (component, &dependency_key) {
        (Some(component), Some(_)) => {
            let id = string_field(component, "id").unwrap_or_default();
            if stack.contains(&id) {
                Value::Null
            } else {
                stack.push(id);
                let value = canonical_library_node(nodes, component, stack)?;
                stack.pop();
                value
            }
        }
        _ => Value::Null,
    };
    let child_ids = match node.get("childIds") {
        Some(Value::Array(ids)) => ids.as_slice(),
        Some(Value::Null) => {
            return Err("Cannot read properties of null (reading 'flatMap')".to_owned());
        }
        Some(Value::Object(_))
        | Some(Value::String(_))
        | Some(Value::Number(_))
        | Some(Value::Bool(_)) => {
            return Err("node.childIds.flatMap is not a function".to_owned());
        }
        _ => {
            return Err("Cannot read properties of undefined (reading 'flatMap')".to_owned());
        }
    };
    let id = string_field(node, "id").unwrap_or_default();
    let mut children = Vec::new();
    for child_id in child_ids.iter().filter_map(Value::as_str) {
        if child_id == id || stack.contains(&child_id.to_owned()) {
            continue;
        }
        if let Some(child) = nodes.get(child_id) {
            children.push(canonical_library_node(nodes, child, stack)?);
        }
    }
    out.insert(
        "componentKey".to_owned(),
        dependency_key.map_or(Value::Null, Value::String),
    );
    out.insert("componentDependency".to_owned(), dependency);
    out.insert("children".to_owned(), Value::Array(children));
    Ok(Value::Object(out))
}

/// A described asset: the fields a manifest keeps, with the content hash of its canonical node.
pub struct AssetDescriptor {
    pub key: String,
    pub type_: String,
    pub name: String,
    pub description: String,
    pub source_node_id: String,
    pub content_hash: String,
}

/// `describeSnapshotAssets({graph, assetRoots})` over serialized node objects.
pub fn describe_snapshot_assets(
    nodes: &HashMap<String, Value>,
    roots: &[String],
) -> Result<Vec<AssetDescriptor>, String> {
    roots
        .iter()
        .filter_map(|id| nodes.get(id))
        .map(|node| {
            let id = string_field(node, "id").unwrap_or_default();
            let canonical = canonical_library_node(nodes, node, &mut vec![id.clone()])?;
            let value: JsValue =
                js_value::from_marker_json(&serde_json::to_string(&canonical).unwrap_or_default())
                    .map_err(|error| error.to_string())?;
            Ok(AssetDescriptor {
                key: asset_key(node)?,
                type_: string_field(node, "type").unwrap_or_else(|| "COMPONENT".to_owned()),
                name: string_field(node, "name").unwrap_or_default(),
                description: string_field(node, "symbolDescription").unwrap_or_default(),
                source_node_id: id,
                content_hash: content_hash(&value),
            })
        })
        .collect()
}
