//! JavaScript values as the TS functions see their arguments: property reads that throw on
//! `null` and `undefined`, strict equality and object spread.

use serde_json::{Map, Value};

use crate::js;

/// A JavaScript value decoded from the bridge's JSON.
#[derive(Clone, Debug)]
pub enum J {
    Undef,
    Null,
    /// A boolean; no read here needs its value.
    Bool,
    Num(f64),
    Str(String),
    /// An object or an array, as sent.
    Obj(Value),
}

impl J {
    pub fn from(v: &Value) -> J {
        match v {
            Value::Null => J::Null,
            Value::Bool(_) => J::Bool,
            Value::Number(n) => J::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => J::Str(s.clone()),
            _ if js::is_undefined(v) => J::Undef,
            _ => match (js::as_number(v), js::string_units(v)) {
                (Some(n), _) => J::Num(n),
                (_, Some(u)) => J::Str(String::from_utf16_lossy(&u)),
                _ => J::Obj(v.clone()),
            },
        }
    }

    /// `value[key]`, throwing as V8 does on `null` and `undefined`.
    pub fn get(&self, key: &str) -> Result<J, String> {
        match self {
            J::Undef | J::Null => {
                let what = if matches!(self, J::Null) {
                    "null"
                } else {
                    "undefined"
                };
                Err(format!(
                    "TypeError: Cannot read properties of {what} (reading '{key}')"
                ))
            }
            J::Obj(Value::Object(o)) => Ok(o.get(key).map_or(J::Undef, J::from)),
            J::Obj(Value::Array(a)) if key == "length" => Ok(J::Num(a.len() as f64)),
            J::Obj(Value::Array(a)) => Ok(key
                .parse::<usize>()
                .ok()
                .and_then(|i| a.get(i))
                .map_or(J::Undef, J::from)),
            J::Str(s) if key == "length" => Ok(J::Num(s.encode_utf16().count() as f64)),
            _ => Ok(J::Undef),
        }
    }

    /// `===` against a number.
    pub fn is_num(&self, n: f64) -> bool {
        matches!(self, J::Num(m) if *m == n)
    }

    /// `===` against a string.
    pub fn is_str(&self, s: &str) -> bool {
        matches!(self, J::Str(t) if t == s)
    }

    /// `{ ...value }`.
    pub fn spread(&self) -> Map<String, Value> {
        match self {
            J::Obj(Value::Object(o)) => o.clone(),
            J::Obj(Value::Array(a)) => a
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect(),
            J::Str(s) => s
                .encode_utf16()
                .collect::<Vec<_>>()
                .iter()
                .enumerate()
                .map(|(i, u)| (i.to_string(), js::utf16_string(&[*u])))
                .collect(),
            _ => Map::new(),
        }
    }
}
