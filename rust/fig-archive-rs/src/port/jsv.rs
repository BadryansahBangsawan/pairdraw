//! JavaScript semantics over the structured values the bindings pass (`serde_json::Value` with
//! the `$undefined`, `$num`, `$utf16`, `$bytes`... markers of `crate::js`): property reads,
//! truthiness, `in`, `String(v)` and `parseInt`, so a malformed argument fails where the original
//! does.

#![allow(dead_code)]

use serde_json::{Map, Value};

use crate::js;

/// What `typeof` and property access see in a structured value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Undefined,
    Null,
    Bool,
    Num,
    Str,
    Arr,
    Obj,
    /// A typed array, map, set, date or bigint marker.
    Other,
}

fn marker_key(o: &Map<String, Value>) -> Option<&str> {
    if o.len() != 1 {
        return None;
    }
    let key = o.keys().next()?.as_str();
    matches!(
        key,
        "$undefined"
            | "$utf16"
            | "$num"
            | "$bigint"
            | "$date"
            | "$bytes"
            | "$buffer"
            | "$map"
            | "$set"
    )
    .then_some(key)
}

pub fn kind(v: &Value) -> Kind {
    match v {
        Value::Null => Kind::Null,
        Value::Bool(_) => Kind::Bool,
        Value::Number(_) => Kind::Num,
        Value::String(_) => Kind::Str,
        Value::Array(_) => Kind::Arr,
        Value::Object(o) => match marker_key(o) {
            Some("$undefined") => Kind::Undefined,
            Some("$num") => Kind::Num,
            Some("$utf16") => Kind::Str,
            Some(_) => Kind::Other,
            None => Kind::Obj,
        },
    }
}

/// `v === undefined` for a property that may be missing.
pub fn is_undef(v: Option<&Value>) -> bool {
    v.is_none_or(|v| kind(v) == Kind::Undefined)
}

/// `v == null`.
pub fn is_nullish(v: Option<&Value>) -> bool {
    v.is_none_or(|v| matches!(kind(v), Kind::Undefined | Kind::Null))
}

/// `Boolean(v)`.
pub fn truthy(v: &Value) -> bool {
    match kind(v) {
        Kind::Undefined | Kind::Null => false,
        Kind::Bool => v.as_bool() == Some(true),
        Kind::Num => js::as_number(v).is_some_and(|n| n != 0.0 && !n.is_nan()),
        Kind::Str => js::string_units(v).is_some_and(|u| !u.is_empty()),
        _ => true,
    }
}

/// `Boolean(v)` for a property that may be missing.
pub fn truthy_opt(v: Option<&Value>) -> bool {
    v.is_some_and(truthy)
}

/// The `TypeError` V8 throws reading `key` from `null` or `undefined`.
pub fn read_error(v: Option<&Value>, key: &str) -> String {
    let what = if v.is_some_and(|v| kind(v) == Kind::Null) {
        "null"
    } else {
        "undefined"
    };
    format!("TypeError: Cannot read properties of {what} (reading '{key}')")
}

/// The canonical array index a key names.
fn index_of(key: &str) -> Option<usize> {
    if key == "0" {
        return Some(0);
    }
    if key.starts_with('0') || key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}

/// `v[key]` for an own data property; `None` stands for `undefined`. Throws on `null` and
/// `undefined`. A string's `length` is not modelled here.
pub fn get<'a>(v: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    let Some(value) = v else {
        return Err(read_error(None, key));
    };
    Ok(match kind(value) {
        Kind::Undefined | Kind::Null => return Err(read_error(v, key)),
        Kind::Obj => value.as_object().and_then(|o| o.get(key)),
        Kind::Arr => index_of(key).and_then(|i| value.as_array().and_then(|a| a.get(i))),
        _ => None,
    })
}

/// `v[key]` where the value may be missing, as a value (`undefined` when absent).
pub fn get_value(v: Option<&Value>, key: &str) -> Result<Value, String> {
    Ok(get(v, key)?.cloned().unwrap_or_else(js::undefined))
}

/// `String(v)` for the primitives an error message prints.
pub fn to_display(v: Option<&Value>) -> String {
    let Some(value) = v else {
        return "undefined".into();
    };
    match kind(value) {
        Kind::Undefined => "undefined".into(),
        Kind::Null => "null".into(),
        Kind::Bool => value.as_bool().unwrap_or(false).to_string(),
        Kind::Num => js::number_to_string(js::as_number(value).unwrap_or(f64::NAN)),
        Kind::Str => js::string_units(value)
            .map(|u| String::from_utf16_lossy(&u))
            .unwrap_or_default(),
        Kind::Arr => "[object Array]".into(),
        _ => "[object Object]".into(),
    }
}

/// `key in v`. Throws for a primitive.
pub fn has(v: Option<&Value>, key: &str) -> Result<bool, String> {
    let value = v.filter(|v| matches!(kind(v), Kind::Obj | Kind::Arr | Kind::Other));
    match value {
        Some(value) => Ok(match kind(value) {
            Kind::Obj => value.as_object().is_some_and(|o| o.contains_key(key)),
            Kind::Arr => {
                key == "length"
                    || index_of(key).is_some_and(|i| value.as_array().is_some_and(|a| i < a.len()))
            }
            _ => false,
        }),
        None => Err(format!(
            "TypeError: Cannot use 'in' operator to search for '{key}' in {}",
            to_display(v)
        )),
    }
}

/// JavaScript's `StrWhiteSpaceChar`, which `parseInt` and `Number` trim.
pub fn is_js_space(u: u16) -> bool {
    matches!(
        u,
        0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20 | 0xA0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

/// `Number.parseInt(s, radix)` for radix 10 or 16 over UTF-16 code units.
pub fn parse_int(s: &[u16], radix: u32) -> f64 {
    let mut i = s.iter().take_while(|&&u| is_js_space(u)).count();
    let mut sign = 1.0;
    if let Some(&u) = s.get(i)
        && (u == u16::from(b'+') || u == u16::from(b'-'))
    {
        if u == u16::from(b'-') {
            sign = -1.0;
        }
        i += 1;
    }
    if radix == 16
        && s.get(i) == Some(&u16::from(b'0'))
        && matches!(s.get(i + 1), Some(&u) if u == u16::from(b'x') || u == u16::from(b'X'))
    {
        i += 2;
    }
    let digits: String = s[i.min(s.len())..]
        .iter()
        .map_while(|&u| char::from_u32(u32::from(u)).filter(|c| c.is_digit(radix)))
        .collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let n = if radix == 10 {
        digits.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        })
    };
    sign * n
}

/// `String(v)` (and `${v}`) for any structured value.
pub fn to_js_string(v: &Value) -> Vec<u16> {
    match kind(v) {
        Kind::Str => js::string_units(v).unwrap_or_default(),
        Kind::Arr => {
            let parts: Vec<Vec<u16>> = v
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| {
                    if is_nullish(Some(item)) {
                        Vec::new()
                    } else {
                        to_js_string(item)
                    }
                })
                .collect();
            parts.join(&u16::from(b','))
        }
        Kind::Other => {
            let o = v.as_object();
            let text =
                if let Some(bytes) = o.and_then(|o| o.get("$bytes")).and_then(Value::as_array) {
                    let parts: Vec<String> = bytes.iter().map(ToString::to_string).collect();
                    parts.join(",")
                } else if let Some(n) = o.and_then(|o| o.get("$bigint")).and_then(Value::as_str) {
                    n.to_owned()
                } else if o.is_some_and(|o| o.contains_key("$map")) {
                    "[object Map]".to_owned()
                } else if o.is_some_and(|o| o.contains_key("$set")) {
                    "[object Set]".to_owned()
                } else {
                    "[object Object]".to_owned()
                };
            text.encode_utf16().collect()
        }
        _ => to_display(Some(v)).encode_utf16().collect(),
    }
}

/// Whether `key` is an array index, which JavaScript objects list first, ascending.
pub fn array_index(key: &str) -> Option<u32> {
    let ok = key == "0" || (!key.starts_with('0') && !key.is_empty() && key.len() <= 10);
    ok.then(|| key.parse::<u32>().ok())
        .flatten()
        .filter(|&n| n != u32::MAX && key.bytes().all(|b| b.is_ascii_digit()))
}

/// An object's own keys in JavaScript's order: array indexes first, ascending, then the rest in
/// insertion order.
pub fn js_order(map: Map<String, Value>) -> Map<String, Value> {
    let (mut indexes, rest): (Vec<_>, Vec<_>) =
        map.into_iter().partition(|(k, _)| array_index(k).is_some());
    indexes.sort_by_key(|(k, _)| array_index(k));
    indexes.into_iter().chain(rest).collect()
}

/// The values `for (const x of v)` and `[...v]` read from an array or a string.
pub fn iterate(v: &Value, what: &str) -> Result<Vec<Value>, String> {
    match kind(v) {
        Kind::Arr => Ok(v.as_array().cloned().unwrap_or_default()),
        Kind::Str => {
            let units = js::string_units(v).unwrap_or_default();
            Ok(char::decode_utf16(units.iter().copied())
                .map(|c| match c {
                    Ok(c) => {
                        let mut buf = [0u16; 2];
                        js::utf16_string(c.encode_utf16(&mut buf))
                    }
                    Err(e) => js::utf16_string(&[e.unpaired_surrogate()]),
                })
                .collect())
        }
        _ => Err(format!("TypeError: {what} is not iterable")),
    }
}

/// A string's UTF-16 code units, as `Object.entries` and indexing see them.
pub fn iterate_units(v: &Value) -> Vec<u16> {
    js::string_units(v).unwrap_or_default()
}
