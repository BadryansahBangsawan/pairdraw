use core_editor::e8::value::{OtherKind, V};
use js_value::{JsObject, JsValue, units};
use serde_json::{Map, Number, Value};

/// Converts a `serde_json::Value` into a `js_value::JsValue`.
pub fn json_value_to_js(value: &Value) -> JsValue {
    match value {
        Value::Null => JsValue::Null,
        Value::Bool(b) => JsValue::Bool(*b),
        Value::Number(n) => JsValue::Number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => JsValue::String(units(s)),
        Value::Array(items) => JsValue::Array(items.iter().map(json_value_to_js).collect()),
        Value::Object(map) => {
            let mut obj = JsObject::new();
            for (k, v) in map {
                obj.insert(k, json_value_to_js(v));
            }
            JsValue::Object(obj)
        }
    }
}

/// Converts a `js_value::JsValue` into a `serde_json::Value` (preserving key order).
pub fn js_value_to_json(value: &JsValue) -> Value {
    match value {
        JsValue::Undefined | JsValue::Null => Value::Null,
        JsValue::Bool(b) => Value::Bool(*b),
        JsValue::Number(n) => f64_to_json_number(*n),
        JsValue::String(u) => Value::String(String::from_utf16_lossy(u)),
        JsValue::Array(items) => Value::Array(items.iter().map(js_value_to_json).collect()),
        JsValue::Object(obj) => {
            let mut map = Map::new();
            for (k, v) in obj.iter() {
                if !matches!(v, JsValue::Undefined) {
                    map.insert(String::from_utf16_lossy(k), js_value_to_json(v));
                }
            }
            Value::Object(map)
        }
        JsValue::Set(items) => Value::Array(items.iter().map(js_value_to_json).collect()),
        JsValue::Map(entries) => {
            let mut map = Map::new();
            for (k, v) in entries {
                if !matches!(v, JsValue::Undefined) {
                    let key_str = match k {
                        JsValue::String(u) => String::from_utf16_lossy(u),
                        other => js_value_to_json(other).to_string(),
                    };
                    map.insert(key_str, js_value_to_json(v));
                }
            }
            Value::Object(map)
        }
        JsValue::Bytes(b) | JsValue::Buffer(b) => {
            Value::Array(b.iter().map(|x| Value::from(*x)).collect())
        }
        JsValue::BigInt(s) => Value::String(format!("{s}n")),
        JsValue::Date(s) => Value::String(s.clone()),
    }
}

/// Converts a `core_editor::e8::value::V` into a `serde_json::Value` (preserving key order,
/// omitting `V::Undef` object properties, and normalizing `-0.0` to `0`). A value the script
/// transport can only carry as a host object follows `JSON.stringify`: a `Date` writes its
/// `toJSON` text (an invalid date writes `null`), a `Set` or `Map` writes `{}`, and a bigint
/// throws the TypeError `JSON.stringify` throws.
pub fn v_to_json(value: &V) -> Result<Value, String> {
    Ok(match value {
        V::Undef | V::Null => Value::Null,
        V::Bool(b) => Value::Bool(*b),
        V::Num(n) => f64_to_json_number(*n),
        V::Str(u) => Value::String(String::from_utf16_lossy(u)),
        V::Arr(items) => Value::Array(
            items
                .iter()
                .map(v_to_json)
                .collect::<Result<_, _>>()?,
        ),
        V::Obj(fields) => {
            let mut map = Map::new();
            for (k, v) in fields {
                if !matches!(v, V::Undef) {
                    map.insert(String::from_utf16_lossy(k), v_to_json(v)?);
                }
            }
            Value::Object(map)
        }
        V::Node(id) => {
            let mut map = Map::new();
            map.insert(
                "$node".to_owned(),
                Value::String(String::from_utf16_lossy(&id.0)),
            );
            Value::Object(map)
        }
        V::Mixed => {
            let mut map = Map::new();
            map.insert("$mixed".to_owned(), Value::Bool(true));
            Value::Object(map)
        }
        V::Func => {
            let mut map = Map::new();
            map.insert("$function".to_owned(), Value::Bool(true));
            Value::Object(map)
        }
        V::Bytes(bytes) => Value::Array(bytes.iter().map(|b| Value::from(*b)).collect()),
        V::Other(OtherKind::Date(text)) => {
            if text == "Invalid" {
                Value::Null
            } else {
                Value::String(text.clone())
            }
        }
        V::Other(OtherKind::Set(_) | OtherKind::Map(_)) => Value::Object(Map::new()),
        V::Other(OtherKind::BigInt(_)) => {
            return Err("TypeError: Do not know how to serialize a BigInt".to_owned());
        }
        V::Other(OtherKind::Other) => Value::Null,
    })
}

/// Converts an `f64` into a `serde_json::Value`, matching `JSON.stringify` and `serde_json::Value`
/// integer representation for exact `Value` equality.
pub fn f64_to_json_number(n: f64) -> Value {
    if n.is_nan() || n.is_infinite() {
        return Value::Null;
    }
    let clean = if n == 0.0 { 0.0 } else { n };
    if clean.fract() == 0.0 && clean >= (i64::MIN as f64) && clean <= (i64::MAX as f64) {
        let i = clean as i64;
        if (i as f64) == clean {
            return Value::Number(Number::from(i));
        }
    }
    Number::from_f64(clean).map_or(Value::Null, Value::Number)
}
