//! The Rust port of `packages/pen/src/placement.ts`.
//!
//! `isPlain` runs as plain JavaScript on whatever value it gets, so the port reads properties
//! and truthiness the way JavaScript does on a structured argument with the bridge's markers.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// The JS property `key` of `value`, or `None` for `undefined`. Reading a property of
/// `undefined` or `null` throws.
fn property<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    match value {
        Value::Null => Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        )),
        _ if js::is_undefined(value) => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{key}')"
        )),
        Value::Object(o) if !is_marker(o) => Ok(o.get(key).filter(|v| !js::is_undefined(v))),
        _ => Ok(None),
    }
}

fn is_marker(o: &serde_json::Map<String, Value>) -> bool {
    o.len() == 1
        && o.keys().next().is_some_and(|k| {
            matches!(
                k.as_str(),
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
        })
}

/// JavaScript truthiness of a structured value.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_)) => true,
        Some(Value::Object(o)) => {
            if let Some(n) = js::as_number(&Value::Object(o.clone())) {
                return n != 0.0 && !n.is_nan();
            }
            if let Some(b) = o.get("$bigint").filter(|_| o.len() == 1) {
                return b.as_str().is_none_or(|s| s.trim_start_matches('-') != "0");
            }
            !js::is_undefined(&Value::Object(o.clone()))
        }
    }
}

/// Port of `isPlain` (`packages/pen/src/placement.ts:21`).
pub fn is_plain(placement: serde_json::Value) -> Result<bool, String> {
    let rotation = property(&placement, "rotation")?;
    if rotation.and_then(js::as_number) != Some(0.0) {
        return Ok(false);
    }
    Ok(!truthy(property(&placement, "flipX")?) && !truthy(property(&placement, "flipY")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plain_only_unturned_and_unmirrored() {
        assert_eq!(
            is_plain(json!({"rotation": 0, "flipX": false, "flipY": false})),
            Ok(true)
        );
        assert_eq!(is_plain(json!({"rotation": {"$num": "-0"}})), Ok(true));
        assert_eq!(is_plain(json!({"rotation": 0, "flipX": 1})), Ok(false));
        assert_eq!(is_plain(json!({"rotation": "0"})), Ok(false));
        assert_eq!(is_plain(json!(5)), Ok(false));
        assert!(is_plain(Value::Null).is_err());
    }
}
