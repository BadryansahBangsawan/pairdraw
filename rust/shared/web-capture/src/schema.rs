//! `schema.ts`: the capture's JSON schema, checked field by field in Valibot's order.
//!
//! The TS builds Valibot schemas; this walks the same structure with the same checks and the
//! same short-circuiting (a field that fails stops the object, a union tries its options in
//! order), so the same values pass and fail.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::limits::{MAX_CAPTURE_JSON_LENGTH, WEB_CAPTURE_FORMAT, WEB_CAPTURE_VERSION};

fn finite(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite())
}

fn size(value: &Value) -> Option<f64> {
    finite(value).filter(|number| *number >= 0.0)
}

fn short_string(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|text| text.encode_utf16().count() as f64 <= 4096.0)
}

/// A field check of a capture record: `Some` when the value passes.
type FieldCheck = fn(&Value) -> Option<f64>;

fn web_capture_box(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let checks: [(&str, FieldCheck); 4] = [
        ("x", finite),
        ("y", finite),
        ("width", size),
        ("height", size),
    ];
    for (key, check) in checks {
        match object.get(key) {
            Some(field) if check(field).is_some() => {}
            _ => return false,
        }
    }
    true
}

fn web_capture_text(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    object.get("type") == Some(&json!("text"))
        && object
            .get("text")
            .and_then(Value::as_str)
            .is_some_and(|text| text.encode_utf16().count() as f64 <= 1_000_000.0)
}

static TAG_NAME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,63}$").ok());
static ATTRIBUTE_NAME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9:_-]{0,63}$").ok());
static PROPERTY_NAME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^-?[a-z][a-z-]{0,63}$").ok());

/// Whether a constant pattern matches; a pattern that did not compile matches nothing.
fn matches(pattern: &LazyLock<Option<Regex>>, value: &str) -> bool {
    pattern
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(value))
}

fn attribute_name(value: &str) -> bool {
    matches(&ATTRIBUTE_NAME, value)
}

fn attribute_value(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| text.encode_utf16().count() as f64 <= MAX_CAPTURE_JSON_LENGTH as f64)
}

fn property_name(value: &str) -> bool {
    matches(&PROPERTY_NAME, value)
}

fn web_capture_element(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    if object.get("type") != Some(&json!("element")) {
        return false;
    }
    match object.get("tagName") {
        Some(tag) if tag.as_str().is_some_and(|tag| matches(&TAG_NAME, tag)) => {}
        _ => return false,
    }
    match object.get("attrs") {
        Some(attrs) => {
            let Some(entries) = attrs.as_object() else {
                return false;
            };
            for (name, attr_value) in entries {
                if !attribute_name(name) || !attribute_value(attr_value) {
                    return false;
                }
            }
        }
        None => return false,
    }
    match object.get("computedStyle") {
        Some(style) => {
            let Some(entries) = style.as_object() else {
                return false;
            };
            for (name, style_value) in entries {
                if !property_name(name) || short_string(style_value).is_none() {
                    return false;
                }
            }
        }
        None => return false,
    }
    if let Some(box_value) = object.get("box")
        && !web_capture_box(box_value)
    {
        return false;
    }
    match object.get("children") {
        Some(Value::Array(children)) => children.iter().all(web_capture_node),
        _ => false,
    }
}

fn web_capture_node(value: &Value) -> bool {
    web_capture_text(value) || web_capture_element(value)
}

fn web_capture_font(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    ["family", "weight", "style"].iter().all(|key| {
        object
            .get(*key)
            .is_some_and(|field| short_string(field).is_some())
    })
}

fn web_capture_viewport(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    object
        .get("width")
        .is_some_and(|field| size(field).is_some())
        && object
            .get("height")
            .is_some_and(|field| size(field).is_some())
        && object
            .get("devicePixelRatio")
            .is_some_and(|field| size(field).is_some())
}

fn web_capture_source(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    for key in ["url", "title"] {
        if let Some(field) = object.get(key)
            && short_string(field).is_none()
        {
            return false;
        }
    }
    true
}

/// A page or element captured with the styles the browser computed for it.
pub fn web_capture_schema(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    if object.get("format") != Some(&json!(WEB_CAPTURE_FORMAT)) {
        return false;
    }
    if object.get("version").and_then(Value::as_f64) != Some(WEB_CAPTURE_VERSION) {
        return false;
    }
    match object.get("scope") {
        Some(scope) if scope == "page" || scope == "element" => {}
        _ => return false,
    }
    if !object.get("source").is_some_and(web_capture_source) {
        return false;
    }
    if object
        .get("capturedAt")
        .is_none_or(|field| short_string(field).is_none())
    {
        return false;
    }
    if !object.get("viewport").is_some_and(web_capture_viewport) {
        return false;
    }
    if !object.get("root").is_some_and(web_capture_element) {
        return false;
    }
    match object.get("fonts") {
        Some(Value::Array(fonts)) if fonts.iter().all(web_capture_font) => {}
        _ => return false,
    }
    object.get("truncated").is_some_and(Value::is_boolean)
}

/// The keys of the exported schema's entries, in the order the TS object lists them.
pub fn web_capture_schema_keys() -> [&'static str; 9] {
    [
        "format",
        "version",
        "scope",
        "source",
        "capturedAt",
        "viewport",
        "root",
        "fonts",
        "truncated",
    ]
}
