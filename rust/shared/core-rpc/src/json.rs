//! Command values and the reader's diagnostics as JSON.

use core_editor::e8::value::V;
use js_json::Json;
use serde_json::{Map, Number, Value};

/// `JSON.parse(JSON.stringify(value))`: no `undefined` members, `null` for the numbers JSON has
/// no text for, and an object's array indices first, in order.
pub fn from_v(value: &V) -> Value {
    match value {
        V::Bool(b) => Value::Bool(*b),
        V::Num(n) => number(*n),
        V::Str(text) => Value::String(String::from_utf16_lossy(text)),
        V::Arr(items) => Value::Array(items.iter().map(from_v).collect()),
        V::Obj(fields) => {
            let mut fields: Vec<_> = fields
                .iter()
                .filter(|(_, value)| !matches!(value, V::Undef))
                .collect();
            fields.sort_by_key(|(key, _)| js_json::array_index(key).unwrap_or(u32::MAX));
            let mut out = Map::new();
            for (key, value) in fields {
                out.insert(String::from_utf16_lossy(key), from_v(value));
            }
            Value::Object(out)
        }
        // The commands' answers are plain data.
        _ => Value::Null,
    }
}

/// A number as JavaScript prints it: a whole one without a fraction, and `0` for `-0`.
fn number(n: f64) -> Value {
    const SAFE: f64 = 9_007_199_254_740_991.0;
    if n.fract() == 0.0 && n.abs() <= SAFE {
        #[expect(clippy::cast_possible_truncation, reason = "a safe integer")]
        let whole = n as i64;
        return Value::from(whole);
    }
    Number::from_f64(n).map_or(Value::Null, Value::Number)
}

pub fn to_js_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => Json::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Json::Str(text.encode_utf16().collect()),
        Value::Array(items) => Json::Arr(items.iter().map(to_js_json).collect()),
        Value::Object(fields) => Json::Obj(
            fields
                .iter()
                .map(|(key, value)| (key.encode_utf16().collect(), to_js_json(value)))
                .collect(),
        ),
    }
}
