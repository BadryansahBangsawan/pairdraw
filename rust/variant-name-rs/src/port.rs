//! The Rust port of `packages/scene-graph/src/variant-name.ts`.
//! `buildVariantName` reads `Object.entries` of any value, so strings work in code units.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use crate::js;

/// JavaScript's `String.prototype.trim` set: Unicode White_Space without U+0085, plus U+FEFF.
fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}'
}

/// Port of `parseVariantName` (`packages/scene-graph/src/variant-name.ts:1`). JavaScript puts
/// array-index keys first when the object crosses back, as it does for the original's object.
pub fn parse_variant_name(name: String) -> Result<Value, String> {
    let mut values = Map::new();
    for part in name.split(',').map(|s| s.trim_matches(is_js_space)) {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let key = key.trim_matches(is_js_space);
        // Assigning a string to `__proto__` sets no property.
        if key != "__proto__" {
            values.insert(
                key.into(),
                Value::String(value.trim_matches(is_js_space).into()),
            );
        }
    }
    Ok(Value::Object(values))
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `String(value)` as code units, for the values that cross from JavaScript.
fn to_js_string(value: &Value) -> Vec<u16> {
    if let Some(text) = js::string_units(value) {
        return text;
    }
    if let Some(n) = js::as_number(value) {
        return units(&js::number_to_string(n));
    }
    let nullish = |item: &Value| item.is_null() || js::is_undefined(item);
    units(match value {
        _ if js::is_undefined(value) => "undefined",
        Value::Null => "null",
        Value::Bool(true) => "true",
        Value::Bool(false) => "false",
        Value::Array(items) => {
            let text = |v| if nullish(v) { vec![] } else { to_js_string(v) };
            let parts = items.iter().map(text);
            return parts.collect::<Vec<_>>().join(&u16::from(b','));
        }
        _ => "[object Object]",
    })
}

/// Port of `buildVariantName` (`packages/scene-graph/src/variant-name.ts:11`): joins
/// `Object.entries(values)`; a string's entries are its code units.
pub fn build_variant_name(values: Value) -> Result<Value, String> {
    if values.is_null() || js::is_undefined(&values) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    let indexed = |items: Vec<Value>| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
    };
    let entries: Vec<(String, Value)> = match (js::string_units(&values), values) {
        (Some(text), _) => {
            indexed(text.iter().map(|&u| js::utf16_string(&[u])).collect()).collect()
        }
        (_, Value::Array(items)) => indexed(items).collect(),
        (_, v) if js::as_number(&v).is_some() => Vec::new(),
        (_, Value::Object(o)) => o.into_iter().collect(),
        _ => Vec::new(),
    };
    let eq = u16::from(b'=');
    let pairs: Vec<_> = entries
        .iter()
        .map(|(k, v)| [units(k), to_js_string(v)].join(&eq))
        .collect();
    Ok(js::utf16_string(&pairs.join(&units(", ")[..])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn variant_names_round_trip() {
        let parsed = parse_variant_name("b = 1, 2=y, b=2, junk, __proto__=z".into());
        assert_eq!(parsed, Ok(json!({ "2": "y", "b": "2" })));
        assert_eq!(
            build_variant_name(json!({ "a": "b", "c": [1, null] })),
            Ok(json!("a=b, c=1,"))
        );
        assert_eq!(build_variant_name(json!("x")), Ok(json!("0=x")));
        assert!(build_variant_name(Value::Null).is_err());
    }
}
