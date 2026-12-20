//! Small value helpers shared by the app-libraries modules.

use js_value::{JsObject, JsValue};
use scene_graph::types::JsString;

pub use core_library::stored::own;

/// A `JsValue` string.
pub fn string_value(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

/// A `JsString` as a `JsValue`.
pub fn js_string(value: &JsString) -> JsValue {
    JsValue::String(value.0.clone())
}

/// A Rust string as a `JsString`.
pub fn js_str(text: &str) -> JsString {
    JsString::from(text)
}

/// A JS string as a Rust `String`.
pub fn as_str(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `String(value)` for the values the library code interpolates.
pub fn display(value: &JsValue) -> String {
    core_library::util::display(value)
}

/// An object with the entries in order.
pub fn object(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in entries {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

/// An array value.
pub fn array(items: Vec<JsValue>) -> JsValue {
    JsValue::Array(items)
}

/// A string field, when present.
pub fn text_field(value: &JsValue, key: &str) -> Option<String> {
    own(value, key).and_then(|v| as_str(&v))
}

/// A required string field, read as JS reads `value.key` (undefined is empty in string context).
pub fn text_or_empty(value: &JsValue, key: &str) -> String {
    text_field(value, key).unwrap_or_default()
}

/// `JSON.parse(text)` as a plain `JsValue` (no marker revival), `None` on invalid JSON.
pub fn js_json_parse(text: &str) -> Option<JsValue> {
    let units: Vec<u16> = text.encode_utf16().collect();
    js_json::parse(&units).map(|json| json_to_value(&json))
}

fn json_to_value(json: &js_json::Json) -> JsValue {
    match json {
        js_json::Json::Null => JsValue::Null,
        js_json::Json::Bool(flag) => JsValue::Bool(*flag),
        js_json::Json::Num(number) => JsValue::Number(*number),
        js_json::Json::Str(units) => JsValue::String(units.clone()),
        js_json::Json::Arr(items) => JsValue::Array(items.iter().map(json_to_value).collect()),
        js_json::Json::Obj(entries) => {
            let mut object = JsObject::new();
            for (key, value) in entries {
                object.insert(key, json_to_value(value));
            }
            JsValue::Object(object)
        }
    }
}

/// `JSON.stringify(value)` for a plain `JsValue` (objects, arrays, strings, numbers, booleans,
/// null), with JavaScript's key order.
pub fn js_json_stringify(value: &JsValue) -> String {
    let json = value_to_json(value);
    String::from_utf16_lossy(&js_json::stringify(&json))
}

fn value_to_json(value: &JsValue) -> js_json::Json {
    match value {
        JsValue::Null => js_json::Json::Null,
        JsValue::Bool(flag) => js_json::Json::Bool(*flag),
        JsValue::Number(number) => js_json::Json::Num(*number),
        JsValue::String(units) => js_json::Json::Str(units.clone()),
        JsValue::Array(items) => js_json::Json::Arr(items.iter().map(value_to_json).collect()),
        JsValue::Object(object) => {
            let entries = object
                .iter()
                .map(|(key, item)| (key.to_vec(), value_to_json(item)))
                .collect();
            js_json::Json::Obj(entries)
        }
        JsValue::Undefined => js_json::Json::Null,
        _ => js_json::Json::Null,
    }
}

/// UTF-16 code unit order, as IndexedDB key order and JS string comparison.
pub fn utf16_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// `left.name.localeCompare(right.name)`.
pub fn locale_compare(left: &str, right: &str) -> std::cmp::Ordering {
    core_library::util::compare_names(&JsString::from(left), &JsString::from(right))
}

/// Reads a `JsValue` number field.
pub fn number_field(value: &JsValue, key: &str) -> Option<f64> {
    match own(value, key) {
        Some(JsValue::Number(number)) => Some(number),
        _ => None,
    }
}

/// `node.type` as the scene-graph kind string.
pub fn node_kind(node: &scene_graph::types::SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `Date.parse(value)` for the ISO-8601 strings the catalog stores; invalid or missing dates
/// give NaN, as JS `Date.parse` does.
pub fn parse_date_ms(value: &str) -> f64 {
    parse_iso_time_ms(value).unwrap_or(f64::NAN)
}

fn parse_iso_time_ms(value: &str) -> Option<f64> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    let (date, rest) = match text.find(['T', ' ']) {
        Some(at) => (&text[..at], &text[at + 1..]),
        None => (text, ""),
    };
    let mut date_parts = date.split('-');
    let year: i32 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (time_text, zone_text) = if rest.is_empty() {
        ("00:00:00", "Z")
    } else {
        match rest.find(['Z', 'z', '+', '-']) {
            Some(at) => (&rest[..at], &rest[at..]),
            None => (rest, ""),
        }
    };
    let mut clock = time_text.split(':');
    let hour: f64 = clock.next()?.parse().ok()?;
    let minute: f64 = clock.next().unwrap_or("0").parse().ok()?;
    let second: f64 = clock.next().unwrap_or("0").parse().ok()?;
    if !(0.0..24.0).contains(&hour)
        || !(0.0..60.0).contains(&minute)
        || !(0.0..60.0).contains(&second)
    {
        return None;
    }
    let offset_minutes = if zone_text.is_empty() || zone_text.eq_ignore_ascii_case("z") {
        0.0
    } else {
        let sign = if zone_text.starts_with('-') {
            -1.0
        } else {
            1.0
        };
        let zone = &zone_text[1..];
        let (hours, minutes) = match zone.find(':') {
            Some(at) => (&zone[..at], &zone[at + 1..]),
            None if zone.len() == 4 => (&zone[..2], &zone[2..]),
            None => (zone, "0"),
        };
        let hours: f64 = hours.parse().ok()?;
        let minutes: f64 = minutes.parse().ok()?;
        sign * (hours * 60.0 + minutes)
    };
    let y = i64::from(year);
    let m = i64::from(month);
    let d = i64::from(day);
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = days as f64 * 86_400_000.0 + hour * 3_600_000.0 + minute * 60_000.0 + second * 1000.0
        - offset_minutes * 60_000.0;
    Some(ms)
}
