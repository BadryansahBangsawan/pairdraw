//! The Rust port of the predicates, text lengths and `fillFromValue` in `packages/design-jsx/src/overrides/`.
//!
//! Override builders that take a `SceneNode` or callback stay in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue as Jv, ops};
use serde_json::{Map, Value, json};
use valibot::{self as vb, Issue, Schema};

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

const MATRIX_KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];
const TRANSFORM_FIELDS: [&str; 2] = ["gradientTransform", "imageTransform"];

fn paint_transform_schema() -> Schema {
    let finite = || vb::pipe(vb::number(), [vb::finite().into()]);
    let row = || vb::strict_tuple([finite(), finite(), finite()]);
    let to_fields = vb::transform(|rows| {
        let cells = match &rows {
            Jv::Array(rows) => rows
                .iter()
                .flat_map(|row| match row {
                    Jv::Array(items) => items.clone(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut out = JsObject::new();
        for (key, value) in MATRIX_KEYS.iter().zip(cells) {
            out.insert(*key, value);
        }
        Jv::Object(out)
    });
    let rows = vb::pipe(vb::strict_tuple([row(), row()]), [to_fields.into()]);
    let fields = vb::strict_object(MATRIX_KEYS.map(|k| (k, finite())));
    vb::union([rows, fields]).message_with(|issue| {
        format!(
            "Expected [[a, b, c], [d, e, f]] or {{ m00, m01, m02, m10, m11, m12 }} but received {}",
            issue.received
        )
    })
}

fn summarize(issues: &[Issue]) -> String {
    let mut summary = String::new();
    for issue in issues {
        if !summary.is_empty() {
            summary.push('\n');
        }
        summary.push_str(&format!("× {}", issue.message));
        let keys: Vec<String> = issue
            .path
            .iter()
            .flatten()
            .map(|item| String::from_utf16_lossy(&ops::to_js_string(&item.key).unwrap_or_default()))
            .collect();
        if !keys.is_empty() {
            summary.push_str(&format!("\n  → at {}", keys.join(".")));
        }
    }
    summary
}

fn parse_transform(field: &str, value: Jv) -> Result<Jv, String> {
    let result = vb::safe_parse(&paint_transform_schema(), value);
    if result.success {
        return Ok(result.output);
    }
    let issues = result.issues.unwrap_or_default();
    Err(format!(
        "A paint's {field} expects Figma's [[a, b, c], [d, e, f]] or {{ m00, m01, m02, m10, m11, m12 }}:\n{}",
        summarize(&issues)
    ))
}

/// Port of `fillFromValue` (`packages/design-jsx/src/overrides/fills.ts:48`).
pub fn fill_from_value(
    value: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    if !has_all(&value, &["type", "color", "visible"]) {
        let profile = match profile {
            Value::String(s) => Some(s),
            _ => None,
        };
        return sg_color::color_to_fill(value, profile);
    }
    let Jv::Object(mut fill) = js_value::from_marker_json(&value.to_string())? else {
        return Err("fillFromValue expected an object".into());
    };
    for field in TRANSFORM_FIELDS {
        if let Some(raw) = fill.get(field).cloned()
            && raw != Jv::Undefined
        {
            let parsed = parse_transform(field, raw)?;
            fill.insert(field, parsed);
        }
    }
    js::from_json(&js_value::to_marker_json(&Jv::Object(fill)))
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

/// JavaScript's `String(value)` as UTF-16.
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
        JsValue::Date => {
            let text = match value {
                Value::Object(o) => o.get("$date").and_then(|date| date.as_str()),
                _ => None,
            };
            js_value::ops::to_js_string(&js_value::JsValue::Date(
                text.unwrap_or("Invalid").to_owned(),
            ))
            .ok()
        }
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
    let mut units = to_js_string(value).unwrap_or_default();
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

    #[test]
    fn converts_colors_and_validates_fill_transforms() {
        let solid = fill_from_value(json!("#ff0000"), js::undefined()).unwrap();
        assert_eq!(
            solid,
            json!({ "type": "SOLID", "color": { "r": 1, "g": 0, "b": 0, "a": 1 }, "opacity": 1, "visible": true })
        );
        let fill = fill_from_value(
            json!({
                "type": "IMAGE",
                "color": { "r": 1, "g": 1, "b": 1, "a": 1 },
                "visible": true,
                "imageTransform": [[0.5, 0, 0.25], [0, 0.5, 0.25]]
            }),
            js::undefined(),
        )
        .unwrap();
        assert_eq!(
            fill["imageTransform"],
            json!({ "m00": 0.5, "m01": 0, "m02": 0.25, "m10": 0, "m11": 0.5, "m12": 0.25 })
        );
        let err = fill_from_value(
            json!({
                "type": "IMAGE",
                "color": { "r": 1, "g": 1, "b": 1, "a": 1 },
                "visible": true,
                "imageTransform": [[1, 0, 0]]
            }),
            js::undefined(),
        )
        .unwrap_err();
        assert!(err.starts_with("A paint's imageTransform expects"));
    }
}
