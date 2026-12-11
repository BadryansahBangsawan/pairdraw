//! Reading a tool's parsed arguments (`args` after `parseToolArgs`).

use js_value::JsValue;

fn member<'a>(args: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match args {
        JsValue::Object(object) => object.get(key).filter(|v| !matches!(v, JsValue::Undefined)),
        _ => None,
    }
}

/// A number argument; `None` when left out.
pub fn num(args: &JsValue, key: &str) -> Option<f64> {
    match member(args, key) {
        Some(JsValue::Number(n)) => Some(*n),
        _ => None,
    }
}

/// A string argument as UTF-16 units; `None` when left out.
pub fn text(args: &JsValue, key: &str) -> Option<Vec<u16>> {
    match member(args, key) {
        Some(JsValue::String(u)) => Some(u.clone()),
        _ => None,
    }
}

pub fn boolean(args: &JsValue, key: &str) -> Option<bool> {
    match member(args, key) {
        Some(JsValue::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// A list of strings; `None` when left out.
pub fn texts(args: &JsValue, key: &str) -> Option<Vec<Vec<u16>>> {
    match member(args, key) {
        Some(JsValue::Array(items)) => Some(
            items
                .iter()
                .filter_map(|item| match item {
                    JsValue::String(u) => Some(u.clone()),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

/// The member as the arguments hold it, `null` included; `None` when left out.
pub fn raw<'a>(args: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    member(args, key)
}
