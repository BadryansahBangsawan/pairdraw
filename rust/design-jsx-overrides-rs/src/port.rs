//! The Rust port of the predicates and text lengths in `packages/design-jsx/src/overrides/`.
//!
//! The override builders stay in TypeScript: they parse colours with culori, validate with
//! Valibot, or work on a `SceneGraph`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// A bridged argument seen as the JavaScript value it stands for.
enum JsValue<'a> {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    BigInt(&'a str),
    /// A string, as UTF-16 code units.
    Str(Vec<u16>),
    Array(&'a [Value]),
    Object(&'a Map<String, Value>),
    /// A `Date`, as `toISOString` wrote it, or `Invalid`.
    Date,
    Bytes(&'a [Value]),
    Buffer(&'a [Value]),
    Map,
    Set,
}

fn classify(value: &Value) -> JsValue<'_> {
    match value {
        Value::Null => JsValue::Null,
        Value::Bool(b) => JsValue::Bool(*b),
        Value::Number(_) => JsValue::Number(js::as_number(value).unwrap_or(f64::NAN)),
        Value::String(s) => JsValue::Str(s.encode_utf16().collect()),
        Value::Array(items) => JsValue::Array(items),
        Value::Object(o) => {
            if o.len() == 1
                && let Some((key, inner)) = o.iter().next()
            {
                let items = inner.as_array().map(Vec::as_slice);
                match (key.as_str(), inner) {
                    ("$undefined", _) => return JsValue::Undefined,
                    ("$num", _) => {
                        return JsValue::Number(js::as_number(value).unwrap_or(f64::NAN));
                    }
                    ("$bigint", Value::String(s)) => return JsValue::BigInt(s),
                    ("$utf16", _) => {
                        if let Some(units) = js::string_units(value) {
                            return JsValue::Str(units);
                        }
                    }
                    ("$date", _) => return JsValue::Date,
                    ("$bytes", _) => return JsValue::Bytes(items.unwrap_or_default()),
                    ("$buffer", _) => return JsValue::Buffer(items.unwrap_or_default()),
                    ("$map", _) => return JsValue::Map,
                    ("$set", _) => return JsValue::Set,
                    ("$object", Value::Object(inner)) => return JsValue::Object(inner),
                    _ => {}
                }
            }
            JsValue::Object(o)
        }
    }
}

/// The own properties `in` and property reads see on an object, or `None` for a primitive.
/// Arrays and the built-in objects have none of the keys these predicates ask for.
fn object_keys(value: &Value) -> Option<Option<&Map<String, Value>>> {
    match classify(value) {
        JsValue::Object(o) => Some(Some(o)),
        JsValue::Array(_)
        | JsValue::Date
        | JsValue::Bytes(_)
        | JsValue::Buffer(_)
        | JsValue::Map
        | JsValue::Set => Some(None),
        _ => None,
    }
}

fn has_all(value: &Value, keys: &[&str]) -> bool {
    match object_keys(value) {
        Some(Some(o)) => keys.iter().all(|key| o.contains_key(*key)),
        _ => false,
    }
}

fn is_string(value: &Value) -> bool {
    matches!(classify(value), JsValue::Str(_))
}

/// Port of `isColor` (`packages/design-jsx/src/overrides/fills.ts:8`).
pub fn is_color(value: serde_json::Value) -> Result<bool, String> {
    Ok(has_all(&value, &["r", "g", "b", "a"]))
}

/// Port of `isFillValue` (`packages/design-jsx/src/overrides/fills.ts:30`).
pub fn is_fill_value(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(Value::Bool(
        is_string(&value)
            || has_all(&value, &["r", "g", "b", "a"])
            || has_all(&value, &["type", "color", "visible"]),
    ))
}

/// Port of `isStrokeValue` (`packages/design-jsx/src/overrides/strokes.ts:27`).
pub fn is_stroke_value(value: serde_json::Value) -> Result<bool, String> {
    let Some(Some(o)) = object_keys(&value) else {
        return Ok(false);
    };
    let Some(color) = o.get("color") else {
        return Ok(false);
    };
    Ok(is_string(color) || has_all(color, &["r", "a"]))
}

/// Whether `String.prototype.trim` removes this code unit.
fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0D
            | 0x20
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// The number in a trimmed `^(-?\d+(?:\.\d+)?)%$` match, with ASCII digits as JS's `\d` reads them.
fn percent_number(units: &[u16]) -> Option<f64> {
    let start = units.iter().position(|&u| !is_js_space(u))?;
    let end = units.iter().rposition(|&u| !is_js_space(u))?;
    let (&last, body) = units[start..=end].split_last()?;
    if last != u16::from(b'%') {
        return None;
    }
    let text = String::from_utf16(body).ok()?;
    let digits = text.strip_prefix('-').unwrap_or(&text);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || fraction.is_some_and(|f| !all_digits(f)) {
        return None;
    }
    text.parse().ok()
}

/// Port of `textLengthProp` (`packages/design-jsx/src/overrides/text.ts:21`).
pub fn text_length_prop(value: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    Ok(match classify(&value) {
        JsValue::Number(n) if n.is_finite() => {
            Some(json!({ "value": js::number(n), "unit": "PIXELS" }))
        }
        JsValue::Str(units) => {
            percent_number(&units).map(|n| json!({ "value": js::number(n), "unit": "PERCENT" }))
        }
        _ => None,
    })
}

/// JavaScript's `String(value)` as UTF-16, or `None` for a `Date`, whose text depends on the
/// local time zone.
fn to_js_string(value: &Value) -> Option<Vec<u16>> {
    let text = |s: &str| Some(s.encode_utf16().collect());
    let joined = |items: &[Value]| -> Option<Vec<u16>> {
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push(u16::from(b','));
            }
            if !matches!(classify(item), JsValue::Undefined | JsValue::Null) {
                out.extend(to_js_string(item)?);
            }
        }
        Some(out)
    };
    match classify(value) {
        JsValue::Undefined => text("undefined"),
        JsValue::Null => text("null"),
        JsValue::Bool(b) => text(if b { "true" } else { "false" }),
        JsValue::Number(n) => text(&js::number_to_string(n)),
        JsValue::BigInt(s) => text(s),
        JsValue::Str(units) => Some(units),
        JsValue::Array(items) | JsValue::Bytes(items) => joined(items),
        JsValue::Buffer(items) => {
            let bytes: Vec<u8> = items
                .iter()
                .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()).unwrap_or(0))
                .collect();
            text(&String::from_utf8_lossy(&bytes))
        }
        JsValue::Object(_) => text("[object Object]"),
        JsValue::Map => text("[object Map]"),
        JsValue::Set => text("[object Set]"),
        JsValue::Date => None,
    }
}

/// Port of `textLengthJSX` (`packages/design-jsx/src/overrides/text.ts:28`).
pub fn text_length_jsx(length: serde_json::Value) -> Result<serde_json::Value, String> {
    let fields = match classify(&length) {
        JsValue::Undefined => {
            return Err("TypeError: Cannot read properties of undefined (reading 'unit')".into());
        }
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'unit')".into());
        }
        JsValue::Object(o) => Some(o),
        _ => None,
    };
    let field = |name: &str| fields.and_then(|o| o.get(name));
    let pixels = field("unit")
        .is_some_and(|unit| matches!(classify(unit), JsValue::Str(u) if u == "PIXELS".encode_utf16().collect::<Vec<_>>()));
    let undefined = js::undefined();
    let value = field("value").unwrap_or(&undefined);
    if pixels {
        return Ok(value.clone());
    }
    let mut units = to_js_string(value).ok_or_else(|| {
        "Error: a Date's text depends on the local time zone, which the port does not read"
            .to_owned()
    })?;
    units.push(u16::from(b'%'));
    Ok(js::utf16_string(&units))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_percent_lengths_as_js_does() {
        let percent = |s: &str| {
            text_length_prop(json!(s))
                .unwrap()
                .map(|v| v["value"].clone())
        };
        assert_eq!(percent("\u{a0} 1.5%\u{feff}"), Some(json!(1.5)));
        assert_eq!(percent("-0%"), Some(js::number(-0.0)));
        assert_eq!(percent("1.%"), None);
        assert_eq!(percent("\u{85}5%"), None);
        assert_eq!(percent("٣%"), None);
        assert_eq!(text_length_prop(js::number(f64::NAN)).unwrap(), None);
    }

    #[test]
    fn prints_values_as_template_strings() {
        let jsx = |v: Value| text_length_jsx(json!({ "value": v, "unit": "PERCENT" })).unwrap();
        assert_eq!(jsx(json!([1, null, [2, "a"]])), json!("1,,2,a%"));
        assert_eq!(jsx(json!({ "$map": [] })), json!("[object Map]%"));
        assert_eq!(jsx(json!({ "x": 1 })), json!("[object Object]%"));
        let px = json!({ "value": "v", "unit": "PIXELS" });
        assert_eq!(text_length_jsx(px).unwrap(), json!("v"));
        assert!(text_length_jsx(js::undefined()).is_err());
    }

    #[test]
    fn checks_keys_on_objects_only() {
        assert!(is_color(json!({ "r": 0, "g": 0, "b": 0, "a": null })).unwrap());
        assert!(!is_color(json!(["r", "g", "b", "a"])).unwrap());
        assert_eq!(is_fill_value(json!("red")).unwrap(), json!(true));
        let fill = json!({ "type": "SOLID", "color": 1, "visible": true });
        assert_eq!(is_fill_value(fill).unwrap(), json!(true));
        assert!(is_stroke_value(json!({ "color": { "r": 1, "a": 1 } })).unwrap());
        assert!(!is_stroke_value(json!({ "color": 1 })).unwrap());
    }
}
