//! JSON forms of graph variables and collections: the script fixtures decode them the way the TS
//! graph's `addVariable`/`addCollection` accept plain objects (missing and renamed members read
//! as `undefined`), and written back they keep the graph's JavaScript key order.

use scene_graph::scene::variables::model::{
    Collection, Mode, VarType, VarValue, Variable, enc_collection, enc_variable, read_value,
};
use scene_graph::types::{Field, JsString, Record, Val};
use serde_json::{Map, Value};

/// Private marker on a variable whose JSON `type` was missing or unknown; the stylesheet issue
/// builder uses it because `VarType` has no invalid variant.
const UNKNOWN_TYPE_KEY: &str = "__pairdraw_unknown_type";
const MISSING_ALPHA_KEY: &str = "__pairdraw_missing_alpha";

/// Whether a decoded variable had a missing or unknown `type`.
pub fn has_unknown_type(variable: &Variable) -> bool {
    variable
        .rest
        .iter()
        .any(|(key, _)| String::from_utf16_lossy(&key.0) == UNKNOWN_TYPE_KEY)
}

/// Mode ids whose raw color value had no `a` member.
pub fn missing_alpha_modes(variable: &Variable) -> Vec<String> {
    variable
        .rest
        .iter()
        .find(|(key, _)| String::from_utf16_lossy(&key.0) == MISSING_ALPHA_KEY)
        .and_then(|(_, value)| match value {
            js_value::JsValue::Array(items) => Some(
                items
                    .iter()
                    .filter_map(|item| match item {
                        js_value::JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// A JSON value as the marker JSON `read_value` reads.
pub fn json_to_val(value: &Value) -> Val {
    match value {
        Value::Null => Val::Null,
        Value::Bool(flag) => Val::Bool(*flag),
        Value::Number(number) => Val::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Val::Str(text.encode_utf16().collect()),
        Value::Array(items) => Val::Arr(items.iter().map(json_to_val).collect()),
        Value::Object(map) => Val::Obj(
            map.iter()
                .map(|(key, item)| (key.encode_utf16().collect(), json_to_val(item)))
                .collect(),
        ),
    }
}

fn encoded_json(units: Vec<u16>) -> Value {
    let text = String::from_utf16_lossy(&units);
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn reorder(value: Value, order: &[&str]) -> Value {
    let Value::Object(map) = value else {
        return value;
    };
    let mut out = Map::new();
    for key in order {
        if let Some(item) = map.get(*key) {
            out.insert((*key).to_owned(), item.clone());
        }
    }
    for (key, item) in map {
        if !order.contains(&key.as_str()) {
            out.insert(key, item);
        }
    }
    Value::Object(out)
}

fn reorder_color(value: Value) -> Value {
    let Value::Object(map) = value else {
        return value;
    };
    let is_color = map.len() == 4
        && ["r", "g", "b", "a"]
            .iter()
            .all(|key| map.contains_key(*key));
    if !is_color {
        return Value::Object(map);
    }
    let mut ordered = Map::new();
    for key in ["r", "g", "b", "a"] {
        if let Some(item) = map.get(key) {
            ordered.insert(key.to_owned(), item.clone());
        }
    }
    Value::Object(ordered)
}

/// `Variable` as JavaScript writes it: `id, name, type, collectionId, valuesByMode, description,
/// hiddenFromPublishing`, then `deleted` and the optional members.
pub fn variable_to_json(variable: &Variable) -> Value {
    let mut out = Vec::new();
    enc_variable(variable, &mut out);
    let mut ordered = reorder(
        encoded_json(out),
        &[
            "id",
            "name",
            "type",
            "collectionId",
            "valuesByMode",
            "description",
            "hiddenFromPublishing",
        ],
    );
    if let Some(Value::Object(modes)) = ordered.get_mut("valuesByMode") {
        let keys: Vec<String> = modes.keys().cloned().collect();
        for key in keys {
            if let Some(value) = modes.get(&key).cloned() {
                modes.insert(key, reorder_color(value));
            }
        }
    }
    if let Value::Object(object) = &mut ordered {
        object.shift_remove(UNKNOWN_TYPE_KEY);
        object.shift_remove(MISSING_ALPHA_KEY);
    }
    ordered
}

/// `VariableCollection` as JavaScript writes it.
pub fn collection_to_json(collection: &Collection) -> Value {
    let mut out = Vec::new();
    enc_collection(collection, &mut out);
    reorder(
        encoded_json(out),
        &["id", "name", "modes", "defaultModeId", "variableIds"],
    )
}

fn loose_type(value: Option<&Value>) -> VarType {
    match value.and_then(Value::as_str) {
        Some("COLOR") => VarType::Color,
        Some("FLOAT") => VarType::Float,
        Some("STRING") => VarType::String,
        Some("BOOLEAN") => VarType::Boolean,
        // A renamed or missing type matches none of the TS string checks; BOOLEAN behaves that way
        // for every `type === '...'` comparison in the token model.
        _ => VarType::Boolean,
    }
}

fn channel(map: &Map<String, Value>, key: &str, missing: f64) -> f64 {
    match map.get(key) {
        None => missing,
        Some(Value::Null) => 0.0,
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::Bool(flag)) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0.0),
        Some(_) => missing,
    }
}

fn loose_value(value: &Value) -> VarValue {
    match value {
        Value::Number(number) => VarValue::Num(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => VarValue::Str(JsString::from(text.as_str())),
        Value::Bool(flag) => VarValue::Bool(*flag),
        Value::Object(map) => {
            if let Some(Value::String(alias)) = map.get("aliasId") {
                return VarValue::Alias(JsString::from(alias.as_str()));
            }
            if (map.contains_key("expression") || map.contains_key("r"))
                && let Ok(decoded) = read_value(json_to_val(value), "(value)")
            {
                return decoded;
            }
            if map.contains_key("r") {
                return VarValue::Color(scene_graph::types::Color {
                    r: channel(map, "r", 0.0),
                    g: channel(map, "g", 0.0),
                    b: channel(map, "b", 0.0),
                    a: channel(map, "a", 1.0),
                });
            }
            VarValue::Undefined
        }
        _ => VarValue::Undefined,
    }
}

fn rest_members(map: &Map<String, Value>, keys: &[&str]) -> Vec<(JsString, js_value::JsValue)> {
    let mut rest = Vec::new();
    for key in keys {
        if let Some(value) = map.get(*key) {
            rest.push((JsString::from(*key), crate::to_js(value)));
        }
    }
    rest
}

/// A `Variable` from its JSON form, reading missing or renamed members as JS `undefined` does.
pub fn variable_from_json(value: &Value) -> Result<Variable, String> {
    let Value::Object(map) = value else {
        return Err("TypeError: variable fixture is not an object".to_owned());
    };
    let mut values = Vec::new();
    if let Some(Value::Object(modes)) = map.get("valuesByMode") {
        for (mode, value) in modes {
            values.push((JsString::from(mode.as_str()), loose_value(value)));
        }
    }
    let deleted = match map.get("deleted") {
        Some(Value::Bool(true)) => Field::Value(true),
        _ => Field::Absent,
    };
    let unknown_type = !matches!(
        map.get("type").and_then(Value::as_str),
        Some("COLOR" | "FLOAT" | "STRING" | "BOOLEAN")
    );
    let mut rest = rest_members(
        map,
        &[
            "scopes",
            "codeSyntax",
            "unit",
            "expressions",
            "pluginData",
            "key",
            "version",
        ],
    );
    if unknown_type {
        rest.push((
            JsString::from(UNKNOWN_TYPE_KEY),
            crate::to_js(&Value::Bool(true)),
        ));
    }
    let missing_alpha: Vec<Value> = map
        .get("valuesByMode")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|modes| modes.iter())
        .filter(|(_, value)| {
            value
                .as_object()
                .is_some_and(|object| object.contains_key("r") && !object.contains_key("a"))
        })
        .map(|(mode, _)| Value::String(mode.clone()))
        .collect();
    if !missing_alpha.is_empty() {
        rest.push((
            JsString::from(MISSING_ALPHA_KEY),
            crate::to_js(&Value::Array(missing_alpha)),
        ));
    }
    Ok(Variable {
        id: JsString::from(map.get("id").and_then(Value::as_str).unwrap_or("")),
        name: JsString::from(map.get("name").and_then(Value::as_str).unwrap_or("")),
        type_: loose_type(map.get("type")),
        collection_id: JsString::from(
            map.get("collectionId")
                .and_then(Value::as_str)
                .unwrap_or(""),
        ),
        values_by_mode: Record(values),
        description: JsString::from(map.get("description").and_then(Value::as_str).unwrap_or("")),
        hidden_from_publishing: map
            .get("hiddenFromPublishing")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        deleted,
        rest,
    })
}

/// A `VariableCollection` from its JSON form.
pub fn collection_from_json(value: &Value) -> Result<Collection, String> {
    let Value::Object(map) = value else {
        return Err("TypeError: collection fixture is not an object".to_owned());
    };
    let mut modes = Vec::new();
    if let Some(Value::Array(items)) = map.get("modes") {
        for item in items {
            let mode = item.as_object();
            let mode_id = mode
                .and_then(|m| m.get("modeId"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let name = mode
                .and_then(|m| m.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let condition = match mode.and_then(|m| m.get("condition")) {
                Some(Value::String(condition)) => Field::Value(JsString::from(condition.as_str())),
                Some(Value::Null) | None => Field::Absent,
                Some(_) => Field::Undefined,
            };
            modes.push(Mode {
                mode_id: JsString::from(mode_id),
                name: JsString::from(name),
                condition,
                sort_position: Field::Absent,
            });
        }
    }
    let variable_ids = match map.get("variableIds") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(JsString::from)
            .collect(),
        _ => Vec::new(),
    };
    let deleted = match map.get("deleted") {
        Some(Value::Bool(true)) => Field::Value(true),
        _ => Field::Absent,
    };
    Ok(Collection {
        id: JsString::from(map.get("id").and_then(Value::as_str).unwrap_or("")),
        name: JsString::from(map.get("name").and_then(Value::as_str).unwrap_or("")),
        modes,
        default_mode_id: JsString::from(
            map.get("defaultModeId")
                .and_then(Value::as_str)
                .unwrap_or(""),
        ),
        variable_ids,
        deleted,
        rest: rest_members(map, &["modeAttribute", "pluginData", "key", "version"]),
    })
}
