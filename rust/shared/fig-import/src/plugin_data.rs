//! `packages/fig/src/node-change/plugin-data.ts` (the import side), `status.ts` and the plugin-data
//! fields of `packages/scene-graph/src/plugin-data/fields.ts` that `nodeChangeToProps` reads.

use serde_json::{Map, Value, json};
use url::Url;

use crate::js;
use crate::rec::{self, Res, chain, get, gn, list, n, num};
use crate::variable;

pub const PLUGIN_ID: &str = "pairdraw";
const LEGACY_PLUGIN_ID: &str = "open-pencil";

const DIRECTIONS: [&str; 3] = ["AUTO", "LTR", "RTL"];

/// `nc.pluginData?.find(entry => entry.pluginID === 'pairdraw' && entry.key === key)?.value`.
fn raw_value<'a>(nc: &'a Value, key: &str) -> Option<&'a Value> {
    let entries = gn(nc, "pluginData")?.as_array()?;
    entries
        .iter()
        .find(|e| {
            get(e, "pluginID").and_then(Value::as_str) == Some(PLUGIN_ID)
                && get(e, "key").and_then(Value::as_str) == Some(key)
        })
        .and_then(|e| get(e, "value"))
}

/// A text field: the stored string when it is one of `values`.
fn text_field(nc: &Value, key: &str, values: &[&str]) -> Option<String> {
    let value = raw_value(nc, key)?.as_str()?;
    values.contains(&value).then(|| value.to_owned())
}

/// A JSON field: the stored string parsed as JSON.
fn json_field(nc: &Value, key: &str) -> Option<Value> {
    serde_json::from_str(raw_value(nc, key)?.as_str()?).ok()
}

/// `readNodeChangePluginData(nc, PAIRDRAW_PLUGIN_DATA.textDirection)` and the other text fields.
pub fn text_direction(nc: &Value) -> Option<String> {
    text_field(nc, "textDirection", &DIRECTIONS)
}

pub fn layout_direction(nc: &Value) -> Option<String> {
    text_field(nc, "layoutDirection", &DIRECTIONS)
}

pub fn primary_axis_align(nc: &Value) -> Option<String> {
    text_field(nc, "primaryAxisAlign", &["SPACE_AROUND"])
}

pub fn node_type(nc: &Value) -> Option<String> {
    text_field(nc, "nodeType", &["COMPONENT_SET", "SCRIPT"])
}

/// `extractTextPathBox(nc)`: `{ x, y, width, height }` of finite numbers with a positive size.
pub fn text_path_box(nc: &Value) -> Option<[f64; 4]> {
    let value = json_field(nc, "textPathBox")?;
    let read = |k: &str| get(&value, k).and_then(num).filter(|x| !x.is_nan());
    let (x, y, w, h) = (read("x")?, read("y")?, read("width")?, read("height")?);
    (value.is_object() && (x + y + w + h).is_finite() && w > 0.0 && h > 0.0).then_some([x, y, w, h])
}

/// One stored mesh paint: `StoredMeshFill`.
pub struct MeshFill {
    pub kind: String,
    pub index: f64,
    pub columns: f64,
    pub rows: f64,
    pub points: Vec<Value>,
}

fn is_integer(x: f64) -> bool {
    x.is_finite() && x == x.trunc()
}

/// `extractMeshFills(nc)`: the valid entries, each with its grid.
pub fn mesh_fills(nc: &Value) -> Vec<MeshFill> {
    let Some(Value::Array(items)) = json_field(nc, "meshFills") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let number = |v: Option<&Value>| v.and_then(num).filter(|x| !x.is_nan());
            let kind = get(item, "kind")?
                .as_str()
                .filter(|k| matches!(*k, "fill" | "stroke"))?;
            let index = number(get(item, "index")).filter(|i| is_integer(*i) && *i >= 0.0)?;
            let columns = number(get(item, "columns")).filter(|i| is_integer(*i) && *i >= 1.0)?;
            let rows = number(get(item, "rows")).filter(|i| is_integer(*i) && *i >= 1.0)?;
            let mut points = Vec::new();
            for point in get(item, "points")?.as_array()? {
                let channel = |v: &Value, k: &str| number(get(v, k)).map(n);
                let position = get(point, "position")?;
                let color = get(point, "color")?;
                points.push(json!({
                    "position": { "x": channel(position, "x")?, "y": channel(position, "y")? },
                    "color": {
                        "r": channel(color, "r")?, "g": channel(color, "g")?,
                        "b": channel(color, "b")?, "a": channel(color, "a")?,
                    },
                }));
            }
            if (points.len() as f64) != (columns + 1.0) * (rows + 1.0) {
                return None;
            }
            Some(MeshFill {
                kind: kind.to_owned(),
                index,
                columns,
                rows,
                points,
            })
        })
        .collect()
}

/// `extractLibrarySource(nc)`: `null` unless the stored value is a valid library source.
pub fn library_source(nc: &Value) -> Value {
    let Some(value) = json_field(nc, "librarySource") else {
        return Value::Null;
    };
    let Some(identity) = get(&value, "identity").filter(|i| i.is_object()) else {
        return Value::Null;
    };
    let string = |k: &str| get(identity, k).filter(|v| v.is_string()).cloned();
    let (Some(library), Some(asset), Some(revision)) = (
        string("libraryId"),
        string("assetKey"),
        string("revisionId"),
    ) else {
        return Value::Null;
    };
    let source = get(&value, "sourceNodeId")
        .filter(|v| v.is_string())
        .cloned()
        .unwrap_or(Value::Null);
    json!({
        "identity": { "libraryId": library, "assetKey": asset, "revisionId": revision },
        "sourceNodeId": source,
        "readOnly": get(&value, "readOnly") == Some(&Value::Bool(true)),
    })
}

fn clamp_export_scale(scale: f64) -> f64 {
    rec::js_min(1024.0, rec::js_max(0.01, scale))
}

const EXPORT_FORMATS: [&str; 8] = ["png", "jpg", "webp", "svg", "pdf", "html", "pptx", "drawio"];

/// `extractExportSettings` from the plugin data when every entry is valid.
fn plugin_export_settings(nc: &Value) -> Option<Value> {
    let Value::Array(items) = json_field(nc, "exportSettings")? else {
        return None;
    };
    let mut out = Vec::new();
    for item in &items {
        let scale = get(item, "scale").and_then(num).filter(|s| s.is_finite())?;
        let format = get(item, "format")?
            .as_str()
            .filter(|f| EXPORT_FORMATS.contains(f))?;
        let quality = match get(item, "quality") {
            None => None,
            Some(q) => Some(num(q).filter(|q| q.is_finite())?),
        };
        let mut setting = Map::new();
        setting.insert("scale".into(), n(clamp_export_scale(scale)));
        setting.insert("format".into(), json!(format));
        if let Some(q) = quality {
            let clamped = rec::js_min(100.0, rec::js_max(1.0, js::math_round(q)));
            setting.insert("quality".into(), n(clamped));
        }
        out.push(Value::Object(setting));
    }
    Some(Value::Array(out))
}

fn native_image_type(image_type: Option<&Value>) -> Option<&'static str> {
    let value = image_type?;
    if let Some(name) = value.as_str() {
        return match name {
            "PNG" => Some("png"),
            "JPEG" => Some("jpg"),
            "SVG" => Some("svg"),
            "PDF" => Some("pdf"),
            _ => None,
        };
    }
    match num(value)? {
        0.0 => Some("png"),
        1.0 => Some("jpg"),
        2.0 => Some("svg"),
        3.0 => Some("pdf"),
        _ => None,
    }
}

fn native_constraint_scale(constraint: Option<&Value>) -> f64 {
    let Some(constraint) = constraint.filter(|c| c.is_object()) else {
        return 1.0;
    };
    let kind = get(constraint, "type");
    let content_scale =
        kind.is_some_and(|t| t.as_str() == Some("CONTENT_SCALE") || num(t) == Some(0.0));
    if !content_scale {
        return 1.0;
    }
    match get(constraint, "value").and_then(num) {
        Some(v) if v.is_finite() => clamp_export_scale(v),
        _ => 1.0,
    }
}

/// `extractExportSettings(nc)`.
pub fn export_settings(nc: &Value) -> Value {
    if let Some(settings) = plugin_export_settings(nc) {
        return settings;
    }
    let mut out = Vec::new();
    for entry in list(gn(nc, "exportSettings")) {
        if !entry.is_object() {
            continue;
        }
        let Some(format) = native_image_type(get(entry, "imageType")) else {
            continue;
        };
        out.push(json!({ "scale": n(native_constraint_scale(get(entry, "constraint"))), "format": format }));
    }
    Value::Array(out)
}

/// `extractPluginData(nc)`.
pub fn plugin_data(nc: &Value) -> Vec<Value> {
    list(gn(nc, "pluginData"))
        .iter()
        .map(|entry| {
            let field = |k: &str| get(entry, k).cloned().unwrap_or_else(js::undefined);
            json!({ "pluginId": field("pluginID"), "key": field("key"), "value": field("value") })
        })
        .collect()
}

/// `extractPluginRelaunchData(nc)`.
pub fn plugin_relaunch_data(nc: &Value) -> Vec<Value> {
    list(gn(nc, "pluginRelaunchData"))
        .iter()
        .map(|entry| {
            let field = |k: &str| get(entry, k).cloned().unwrap_or_else(js::undefined);
            json!({
                "pluginId": field("pluginID"), "command": field("command"),
                "message": field("message"), "isDeleted": field("isDeleted"),
            })
        })
        .collect()
}

fn is_stored_page_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|h| !h.is_empty())
        && url.as_str() == value
}

/// `Date.toISOString()`'s own text: `YYYY-MM-DDTHH:mm:ss.sssZ` naming a real instant.
fn is_iso_instant(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 24 {
        return false;
    }
    let digits = |from: usize, to: usize| b[from..to].iter().all(u8::is_ascii_digit);
    let shape = digits(0, 4)
        && b[4] == b'-'
        && digits(5, 7)
        && b[7] == b'-'
        && digits(8, 10)
        && b[10] == b'T'
        && digits(11, 13)
        && b[13] == b':'
        && digits(14, 16)
        && b[16] == b':'
        && digits(17, 19)
        && b[19] == b'.'
        && digits(20, 23)
        && b[23] == b'Z';
    if !shape {
        return false;
    }
    let part = |from: usize, to: usize| value[from..to].parse::<u32>().unwrap_or(u32::MAX);
    let (year, month, day) = (part(0, 4), part(5, 7), part(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    day >= 1 && day <= days && part(11, 13) <= 23 && part(14, 16) <= 59 && part(17, 19) <= 59
}

/// Whether `browserNode` plugin data of this value decodes (`browserNodeSchema`).
fn browser_node_decodes(value: Option<&Value>) -> bool {
    let Some(Value::String(text)) = value else {
        return false;
    };
    let Ok(parsed) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let size = |k: &str| {
        get(&parsed, k)
            .and_then(num)
            .is_some_and(|s| is_integer(s) && (1.0..=8192.0).contains(&s))
    };
    let units = |s: &str| s.encode_utf16().count();
    let url = get(&parsed, "url").and_then(Value::as_str);
    let preset = get(&parsed, "preset").and_then(Value::as_str);
    let refreshed = get(&parsed, "refreshedAt").and_then(Value::as_str);
    parsed.is_object()
        && url.is_some_and(|u| (1..=2000).contains(&units(u)) && is_stored_page_url(u))
        && size("width")
        && size("height")
        && preset.is_some_and(|p| (1..=40).contains(&units(p)))
        && refreshed.is_some_and(is_iso_instant)
}

/// `settleBrowserNodeData(entries)`: an undecodable browser snapshot goes.
pub fn settle_browser_node_data(entries: Vec<Value>) -> Vec<Value> {
    let is_entry = |e: &Value| {
        let plugin = get(e, "pluginId").and_then(Value::as_str);
        (plugin == Some(PLUGIN_ID) || plugin == Some(LEGACY_PLUGIN_ID))
            && get(e, "key").and_then(Value::as_str) == Some("browserNode")
    };
    if !entries.iter().any(is_entry) {
        return entries;
    }
    // `readPluginData` decodes the first matching entry.
    let first = entries
        .iter()
        .find(|e| is_entry(e))
        .and_then(|e| get(e, "value"));
    if browser_node_decodes(first) {
        return entries;
    }
    entries.into_iter().filter(|e| !is_entry(e)).collect()
}

/// `extractNodeStatus(nc)`.
pub fn node_status(nc: &Value) -> Value {
    let figma = match chain(Some(nc), &["sectionStatusInfo"]).and_then(|i| get(i, "status")) {
        Some(Value::String(s)) if s == "BUILD" => Some("READY_FOR_DEV"),
        Some(Value::String(s)) if s == "COMPLETED" => Some("COMPLETED"),
        _ => None,
    };
    // A section status info that is not an object fails the schema: `NONE`.
    let figma = if chain(Some(nc), &["sectionStatusInfo"]).is_some_and(Value::is_object) {
        figma
    } else {
        None
    };
    let stored = raw_value(nc, "status")
        .and_then(Value::as_str)
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|v| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned));
    let dev_status = |id: &str| match id {
        "ready-for-dev" => Some("READY_FOR_DEV"),
        "completed" => Some("COMPLETED"),
        _ => None,
    };
    if let Some(stored) = &stored
        && dev_status(stored) == figma
    {
        return json!(stored);
    }
    match figma {
        Some("READY_FOR_DEV") => json!("ready-for-dev"),
        Some(_) => json!("completed"),
        None => Value::Null,
    }
}

fn alias_guid(data: Option<&Value>) -> Option<String> {
    let guid = chain(data, &["value", "alias", "guid"]).filter(|g| rec::truthy(g))?;
    fig_paint::guid_to_string(guid).ok()
}

fn paint_binding_list(field: &str) -> Option<&'static str> {
    let rest = field.strip_suffix("/color")?;
    let (list, digits) = rest.split_once('/')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match list {
        "fills" => Some("fills"),
        "strokes" => Some("strokes"),
        _ => None,
    }
}

/// `modeledEffectIndexes(effects)`: the scene-graph index of each `.fig` effect, `None` for one it
/// does not model.
fn modeled_indexes(effects: &Value) -> Res<Vec<Option<usize>>> {
    Ok(fig_paint::modeled_effect_indexes(effects.clone())?
        .into_iter()
        .map(|i| i.map(|i| i as usize))
        .collect())
}

/// `^effects\/(\d+)\/(.+)$`.
fn effect_binding(field: &str) -> Option<(f64, &str)> {
    let rest = field.strip_prefix("effects/")?;
    let (digits, tail) = rest.split_once('/')?;
    let line_break = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    (!digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !tail.is_empty()
        && !tail.contains(line_break))
    .then(|| (digits.parse::<f64>().unwrap_or(f64::NAN), tail))
}

/// `extractBoundVariables(nc)`.
pub fn bound_variables(nc: &Value) -> Res<Value> {
    // `boundVariablesSchema`: a JSON object; entries that are not strings are dropped.
    let mut bindings: Map<String, Value> = match json_field(nc, "boundVariables") {
        Some(Value::Object(entries)) => rec::js_key_order(entries)
            .into_iter()
            .filter(|(_, v)| v.is_string())
            .collect::<Map<String, Value>>(),
        _ => Map::new(),
    };
    let decided = |field: &str| match paint_binding_list(field) {
        Some("fills") => get(nc, "fillPaints").is_some(),
        Some(_) => get(nc, "strokePaints").is_some(),
        None => false,
    };
    bindings.retain(|field, _| !decided(field));
    for entry in variable::variable_consumption_entries(nc.clone())? {
        let resolved = variable::resolve_variable_consumption_entry(entry.clone())?;
        if let Some(binding) = resolved {
            let field = get(&binding, "field")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let id = get(&binding, "variableId")
                .cloned()
                .unwrap_or_else(js::undefined);
            bindings.insert(field.to_owned(), id);
        } else if let Some(variable_field) = get(&entry, "variableField").filter(|f| rec::truthy(f))
        {
            let data_type =
                chain(Some(&entry), &["variableData", "dataType"]).and_then(Value::as_str);
            if !matches!(data_type, Some("ALIAS" | "EXPRESSION"))
                && let Some(field) =
                    variable::scene_field_for(variable_field.as_str().unwrap_or_default())
            {
                bindings.shift_remove(field);
            }
        }
    }
    for (list, key) in [("fills", "fillPaints"), ("strokes", "strokePaints")] {
        for (i, paint) in list_of(nc, key).iter().enumerate() {
            let guid = chain(Some(paint), &["colorVar", "value", "alias", "guid"])
                .filter(|g| rec::truthy(g));
            if let Some(guid) = guid
                && let Ok(id) = fig_paint::guid_to_string(guid)
            {
                bindings.insert(format!("{list}/{i}/color"), json!(id));
            }
        }
    }
    let effects_value = gn(nc, "effects");
    // `remapEffectBindings`.
    if let Some(effects) = effects_value {
        let modeled = modeled_indexes(effects)?;
        let mut moved = Map::new();
        for (field, id) in std::mem::take(&mut bindings) {
            match effect_binding(&field) {
                None => {
                    moved.insert(field, id);
                }
                Some((index, tail)) => {
                    let found = if index >= 0.0 && index < modeled.len() as f64 {
                        modeled[index as usize]
                    } else {
                        None
                    };
                    if let Some(to) = found {
                        moved.insert(format!("effects/{to}/{tail}"), id);
                    }
                }
            }
        }
        bindings = moved;
    }
    if let Some(effects) = effects_value {
        let modeled = modeled_indexes(effects)?;
        for (raw, effect) in list(Some(effects)).iter().enumerate() {
            let Some(index) = modeled[raw] else { continue };
            for (key, field) in [
                ("colorVar", "color"),
                ("radiusVar", "radius"),
                ("spreadVar", "spread"),
                ("xVar", "offsetX"),
                ("yVar", "offsetY"),
            ] {
                if let Some(guid) = alias_guid(get(effect, key)) {
                    bindings.insert(format!("effects/{index}/{field}"), json!(guid));
                }
            }
        }
    }
    if let Some(grids) = gn(nc, "layoutGrids").filter(|g| rec::truthy(g))
        && !grids.is_array()
    {
        return Err("TypeError: grids.forEach is not a function".to_owned());
    }
    for (index, grid) in list(gn(nc, "layoutGrids")).iter().enumerate() {
        for (key, field) in [
            ("numSectionsVar", "count"),
            ("offsetVar", "offset"),
            ("sectionSizeVar", "sectionSize"),
            ("gutterSizeVar", "gutterSize"),
        ] {
            if let Some(guid) = alias_guid(get(grid, key)) {
                bindings.insert(format!("layoutGrids/{index}/{field}"), json!(guid));
            }
        }
    }
    Ok(Value::Object(rec::js_key_order(bindings)))
}

fn list_of<'a>(nc: &'a Value, key: &str) -> &'a [Value] {
    list(gn(nc, key))
}
