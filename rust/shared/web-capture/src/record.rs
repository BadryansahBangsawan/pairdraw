//! `record.ts` and the JSON helpers every module reads values with.

use serde_json::{Map, Value};

/// The value a style or attribute record sets for `key`, or `None` when it sets none. Records
/// are typed as setting every key, which they do not.
pub fn own_value<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    record.get(key)
}

/// [`own_value`] as a string, `None` for a non-string value.
pub fn own_str<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}

pub fn map(value: &Value) -> Option<&Map<String, Value>> {
    value.as_object()
}

pub fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

pub fn str_of(value: &Value) -> Option<&str> {
    value.as_str()
}

pub fn arr(value: &Value) -> Option<&Vec<Value>> {
    value.as_array()
}

pub fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

/// JS truthiness for the JSON values the TS code tests (`if (snapshot.properties)`, `if (!html)`).
pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}
