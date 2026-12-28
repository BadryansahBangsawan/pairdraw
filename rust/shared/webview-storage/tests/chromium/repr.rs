//! The text `make-profiles.mjs` writes for what a page reads from its storage.

use std::fmt::Write;

use webview_storage::{Bytes, Value};

pub fn quote(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > 300 {
        return format!("text {} {:x}", units.len(), hash(units.iter().copied()));
    }
    let mut quoted = String::from("\"");
    for unit in units {
        match u8::try_from(unit) {
            Ok(byte @ 0x20..0x7f) if byte != b'"' && byte != b'\\' => quoted.push(byte.into()),
            _ => write!(quoted, "\\u{unit:04x}").unwrap(),
        }
    }
    quoted + "\""
}

pub fn repr(value: &Value) -> String {
    match value {
        Value::Undefined => "undefined".to_owned(),
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => format!("number {}", bits(*value)),
        Value::Date(value) => format!("date {}", bits(*value)),
        Value::String(text) => quote(text),
        Value::Bytes(bytes) => {
            let bytes = match bytes {
                Bytes::Inline(bytes) => bytes.clone(),
                Bytes::File { path, .. } => std::fs::read(path).unwrap(),
            };
            format!("bytes {} {:x}", bytes.len(), hash(bytes.iter().copied()))
        }
        Value::Array(items) => format!("[{}]", list(items.iter().map(repr))),
        Value::Object(members) => {
            let member =
                |(key, value): &(String, Value)| format!("{}: {}", quote(key), repr(value));
            format!("{{{}}}", list(members.iter().map(member)))
        }
        Value::Map(entries) => {
            let entry = |(key, value): &(Value, Value)| format!("{} => {}", repr(key), repr(value));
            format!("map{{{}}}", list(entries.iter().map(entry)))
        }
    }
}

fn list(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}

fn bits(number: f64) -> String {
    // A page has one NaN.
    let number = if number.is_nan() {
        f64::from_bits(0x7ff8 << 48)
    } else {
        number
    };
    format!("{:016x}", number.to_bits())
}

fn hash<T: Into<u32>>(parts: impl Iterator<Item = T>) -> u32 {
    parts.fold(0x811c_9dc5, |hash, part| {
        (hash ^ part.into()).wrapping_mul(0x0100_0193)
    })
}
