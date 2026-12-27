//! Remaining pure helpers of `packages/fig/src/node-change/variable/` and
//! `packages/fig/src/node-change/plugin-data.ts` (lane KEEP2).

use serde_json::{Map, Value, json};

use crate::js;
use crate::plugin_data;
use crate::plugin_data_io;
use crate::rec::{self, Res, get, gn, n, num};
use crate::variable;

const PLUGIN_ID: &str = "pairdraw";
const LEGACY_PLUGIN_ID: &str = "open-pencil";
const OPACITY_UNIT_PER_PERCENT: f64 = 0.01;

const NUMERIC_BINDING_FIELDS: &[&str] = &[
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "opacity",
    "rotation",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "itemSpacing",
    "counterAxisSpacing",
    "gridColumnGap",
    "gridRowGap",
    "strokeWeight",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "fontSize",
    "fontWeight",
    "lineHeight",
    "letterSpacing",
    "paragraphSpacing",
    "paragraphIndent",
];

fn is_numeric_binding_field(field: &str) -> bool {
    NUMERIC_BINDING_FIELDS.contains(&field)
}

fn require_non_nullish(v: &Value, ctx: &str) -> Res<()> {
    if v.is_null() || js::is_undefined(v) {
        return Err(format!("TypeError: Cannot read properties of {ctx}"));
    }
    Ok(())
}

/// `v[key]` on `null` or `undefined`: V8's text names the value and the property it read.
fn require_prop_read(v: &Value, key: &str) -> Res<()> {
    if v.is_null() || js::is_undefined(v) {
        let what = if v.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(())
}

/// What `String.prototype.trim` removes: Unicode's white space without U+0085, and U+FEFF.
fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn is_mode_attribute(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `nc.pluginData?.find(entry => entry.pluginID === 'pairdraw' && entry.key === key)?.value`,
/// throwing `TypeError` wherever JS throws on malformed `nc` or `pluginData`.
fn find_nc_plugin_data_value<'a>(nc: &'a Value, key: &str) -> Res<Option<&'a Value>> {
    require_prop_read(nc, "pluginData")?;
    let Some(pd) = gn(nc, "pluginData") else {
        return Ok(None);
    };
    let Value::Array(entries) = pd else {
        return Err("TypeError: nc.pluginData.find is not a function".to_owned());
    };
    for entry in entries {
        require_prop_read(entry, "pluginID")?;
        if get(entry, "pluginID").and_then(Value::as_str) == Some(PLUGIN_ID)
            && get(entry, "key").and_then(Value::as_str) == Some(key)
        {
            return Ok(gn(entry, "value"));
        }
    }
    Ok(None)
}

fn parse_nc_json_field(nc: &Value, key: &str) -> Res<Option<Value>> {
    let Some(val) = find_nc_plugin_data_value(nc, key)? else {
        return Ok(None);
    };
    let Some(text) = val.as_str() else {
        return Ok(None);
    };
    Ok(serde_json::from_str(text).ok())
}

fn is_pairdraw_entry(entry: &Value, keys: &[&str]) -> Res<bool> {
    require_prop_read(entry, "pluginId")?;
    let pid = get(entry, "pluginId").and_then(Value::as_str);
    let key = get(entry, "key").and_then(Value::as_str);
    Ok(matches!(pid, Some(PLUGIN_ID | LEGACY_PLUGIN_ID)) && key.is_some_and(|k| keys.contains(&k)))
}

fn without_plugin_data(entries: &Value, keys: &[&str]) -> Res<Vec<Value>> {
    require_prop_read(entries, "filter")?;
    let Value::Array(list) = entries else {
        return Err("TypeError: entries.filter is not a function".to_owned());
    };
    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        if !is_pairdraw_entry(entry, keys)? {
            out.push(entry.clone());
        }
    }
    Ok(out)
}

/// `JSON.stringify` of a marker JSON value (dropping `$undefined` object keys, converting `$num`
/// special values to `null`, as `JSON.stringify` does).
fn js_json_stringify(v: &Value) -> Res<Option<String>> {
    if js::is_undefined(v) {
        return Ok(None);
    }
    let clean = strip_markers_for_json(v)?;
    serde_json::to_string(&clean)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn strip_markers_for_json(v: &Value) -> Res<Value> {
    if js::is_undefined(v) {
        return Ok(Value::Null);
    }
    if let Some(obj) = v.as_object()
        && obj.len() == 1
    {
        if let Some(num_s) = obj.get("$num").and_then(Value::as_str) {
            return Ok(match num_s {
                "-0" => json!(0),
                _ => Value::Null,
            });
        }
        if obj.contains_key("$bigint") {
            return Err("TypeError: Do not know how to serialize a BigInt".to_owned());
        }
        if let Some(inner) = obj.get("$object") {
            return strip_markers_for_json(inner);
        }
        if obj.contains_key("$map") || obj.contains_key("$set") {
            return Ok(json!({}));
        }
        if let Some(bytes) = obj.get("$bytes").and_then(Value::as_array) {
            let mut m = Map::new();
            for (i, b) in bytes.iter().enumerate() {
                m.insert(i.to_string(), b.clone());
            }
            return Ok(Value::Object(m));
        }
    }
    match v {
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(strip_markers_for_json(item)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, val) in map {
                if !js::is_undefined(val) {
                    out.insert(k.clone(), strip_markers_for_json(val)?);
                }
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

// --- fig-variable-rs keeps ---

/// Port of `sourceVariableBindingScales` (`packages/fig/src/node-change/variable/bindings.ts:338`).
pub fn source_variable_binding_scales(source: Value) -> Res<Value> {
    let mut scales = Map::new();
    for entry in variable::variable_consumption_entries(&source)? {
        if let Some(binding) = variable::resolve_variable_consumption_entry(entry)? {
            let field = get(&binding, "field")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if is_numeric_binding_field(field) {
                let mult = get(&binding, "multiplier")
                    .and_then(num)
                    .unwrap_or(f64::NAN);
                let factor = if field == "opacity" {
                    OPACITY_UNIT_PER_PERCENT
                } else {
                    1.0
                };
                scales.insert(field.to_owned(), n(mult * factor));
            }
        }
    }
    Ok(Value::Object(rec::js_key_order(scales)))
}

/// Port of `pluginDataNodeChange` (`packages/fig/src/node-change/variable/metadata.ts:100`).
pub fn plugin_data_node_change(plugin_data: Option<Value>) -> Res<Value> {
    let Some(pd) = plugin_data.filter(|v| !v.is_null() && !js::is_undefined(v)) else {
        return Ok(js::undefined());
    };
    let len_truthy = match &pd {
        Value::Array(items) => !items.is_empty(),
        Value::String(s) => !s.is_empty(),
        Value::Object(map) => map.get("length").is_some_and(rec::truthy),
        _ => false,
    };
    if !len_truthy {
        return Ok(js::undefined());
    }
    let merged = plugin_data_io::merge_plugin_data(pd)?;
    Ok(Value::Array(merged))
}

/// Port of `withoutTokenPluginData` (`packages/fig/src/node-change/variable/token.ts:24`).
pub fn without_token_plugin_data(plugin_data: Value) -> Res<Vec<Value>> {
    without_plugin_data(&plugin_data, &["token", "modeConditions", "modeAttribute"])
}

/// Port of `readModeConditions` (`packages/fig/src/node-change/variable/token.ts:55`).
pub fn read_mode_conditions(nc: Value) -> Res<Value> {
    let Some(Value::Object(map)) = parse_nc_json_field(&nc, "modeConditions")? else {
        return Ok(Value::Object(Map::new()));
    };
    let mut out = Map::new();
    for (k, v) in map {
        let Some(s) = v.as_str() else {
            return Ok(Value::Object(Map::new()));
        };
        let trimmed = js_trim(s);
        let len16 = trimmed.encode_utf16().count();
        if len16 == 0 || len16 > 1000 {
            return Ok(Value::Object(Map::new()));
        }
        out.insert(k, Value::String(trimmed.to_owned()));
    }
    Ok(Value::Object(rec::js_key_order(out)))
}

/// Port of `readModeAttribute` (`packages/fig/src/node-change/variable/token.ts:59`).
pub fn read_mode_attribute(nc: Value) -> Res<Value> {
    let Some(Value::String(s)) = parse_nc_json_field(&nc, "modeAttribute")? else {
        return Ok(js::undefined());
    };
    let trimmed = js_trim(&s);
    if trimmed.encode_utf16().count() <= 100 && is_mode_attribute(trimmed) {
        Ok(Value::String(trimmed.to_owned()))
    } else {
        Ok(js::undefined())
    }
}

/// Port of `modeAttributePluginData` (`packages/fig/src/node-change/variable/token.ts:63`).
pub fn mode_attribute_plugin_data(collection: Value) -> Res<Value> {
    require_prop_read(&collection, "modeAttribute")?;
    let Some(attr) = gn(&collection, "modeAttribute").filter(|v| rec::truthy(v)) else {
        return Ok(js::undefined());
    };
    let encoded = js_json_stringify(attr)?.map_or_else(js::undefined, Value::String);
    Ok(json!({
        "pluginId": PLUGIN_ID,
        "key": "modeAttribute",
        "value": encoded,
    }))
}

// --- fig-plugin-data-rs keeps ---

/// Port of `applyTextPathBoxPluginData` (`packages/fig/src/node-change/plugin-data.ts:76`).
pub fn apply_text_path_box_plugin_data(node: &mut Value, saved_in_figma_box: bool) -> Res<()> {
    require_prop_read(node, "textPathBox")?;
    let Some(box_val) = gn(node, "textPathBox").filter(|v| rec::truthy(v)).cloned() else {
        return Ok(());
    };
    let pd = gn(node, "pluginData")
        .cloned()
        .unwrap_or_else(js::undefined);
    let mut next = without_plugin_data(&pd, &["textPathBox"])?;
    if !saved_in_figma_box {
        let encoded = js_json_stringify(&box_val)?.map_or_else(js::undefined, Value::String);
        next.push(json!({
            "pluginId": PLUGIN_ID,
            "key": "textPathBox",
            "value": encoded,
        }));
    }
    if let Value::Object(map) = node {
        map.insert("pluginData".to_owned(), Value::Array(next));
    }
    Ok(())
}

/// Port of `extractTextPathBox` (`packages/fig/src/node-change/plugin-data.ts:91`).
pub fn extract_text_path_box(nc: Value) -> Res<Value> {
    let Some(value) = parse_nc_json_field(&nc, "textPathBox")? else {
        return Ok(Value::Null);
    };
    if !value.is_object() {
        return Ok(Value::Null);
    }
    let read = |k: &str| get(&value, k).and_then(num).filter(|x| !x.is_nan());
    let Some(((x, y), (w, h))) = read("x")
        .zip(read("y"))
        .zip(read("width").zip(read("height")))
    else {
        return Ok(Value::Null);
    };
    if (x + y + w + h).is_finite() && w > 0.0 && h > 0.0 {
        Ok(json!({ "x": n(x), "y": n(y), "width": n(w), "height": n(h) }))
    } else {
        Ok(Value::Null)
    }
}

/// Port of `extractMeshFills` (`packages/fig/src/node-change/plugin-data.ts:96`).
pub fn extract_mesh_fills(nc: Value) -> Res<Vec<Value>> {
    // Validate `nc` and `nc.pluginData` first so malformed inputs throw as TS does.
    let _ = find_nc_plugin_data_value(&nc, "meshFills")?;
    let meshes = plugin_data::mesh_fills(&nc);
    Ok(meshes
        .into_iter()
        .map(|m| {
            json!({
                "kind": m.kind,
                "index": n(m.index),
                "columns": n(m.columns),
                "rows": n(m.rows),
                "points": m.points,
            })
        })
        .collect())
}

/// Port of `extractBoundVariables` (`packages/fig/src/node-change/plugin-data.ts:165`).
pub fn extract_bound_variables(nc: Value) -> Res<Value> {
    let _ = find_nc_plugin_data_value(&nc, "boundVariables")?;
    for key in ["fillPaints", "strokePaints"] {
        if let Some(paints) = gn(&nc, key) {
            let Value::Array(items) = paints else {
                return Err(format!("TypeError: nc.{key}.forEach is not a function"));
            };
            for paint in items {
                require_non_nullish(paint, "null or undefined")?;
            }
        }
    }
    plugin_data::bound_variables(&nc)
}
