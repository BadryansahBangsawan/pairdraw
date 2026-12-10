//! The Rust port of `packages/dom-css/src/export/components/react/`: the small node and name
//! helpers. `reactComponent`, `NUMBER_STATE` and `reactImport` stay in TypeScript: they parse
//! or print source with emit's acorn and esrap, which stay there.
//!
//! The ESTree and JSX nodes come from emit's builders, as in TypeScript, through the shared
//! library `rust/shared/emit` (ADR-021/022): `es.identifier`, `es.string`, `es.number`,
//! `es.isIdentifierName`, `jsx.attribute`, `jsx.container`, `jsx.literal`, `jsx.stringValue`.

#![forbid(unsafe_code)]

use emit::estree as es;
use emit::jsx;
use serde_json::{Value, json};

use crate::js;

/// Port of `PRIMITIVE` (`packages/dom-css/src/export/components/react/radix.ts:49`).
pub fn primitive(namespace: String) -> Result<Value, String> {
    Ok(Value::String(format!("{namespace}Primitive")))
}

/// Port of `defaultOf` (`packages/dom-css/src/export/components/react/radix.ts:52`).
pub fn default_of(model: String) -> Result<Value, String> {
    // es-toolkit's `upperFirst` upper-cases the first UTF-16 code unit: half of a surrogate pair
    // stays as it is, so a character outside the BMP is never changed.
    let mut chars = model.chars();
    let first = match chars.next() {
        Some(c) if u32::from(c) <= 0xFFFF => c.to_uppercase().collect(),
        Some(c) => c.to_string(),
        None => String::new(),
    };
    Ok(Value::String(format!("default{first}{}", chars.as_str())))
}

/// Port of `moduleClass` (`packages/dom-css/src/export/components/react/shared.ts:7`).
pub fn module_class(class_name: String) -> Result<Value, String> {
    let plain = es::is_identifier_name(&class_name);
    let property = if plain {
        es::identifier(&class_name)
    } else {
        es::string(class_name)
    };
    Ok(json!({
        "type": "MemberExpression",
        "object": es::identifier("styles"),
        "property": property,
        "computed": !plain,
        "optional": false
    }))
}

/// Port of `numeric` (`packages/dom-css/src/export/components/react/shared.ts:39`).
pub fn numeric(name: String, value: f64) -> Result<Value, String> {
    // `es.number` throws a plain `Error`.
    let number = es::number(value).map_err(|message| format!("Error: {message}"))?;
    Ok(jsx::attribute(&name, Some(jsx::container(number))))
}

/// The value of a property of `v` as JavaScript reads it, or `None` for `undefined`; markers
/// stand for values without own properties, except the `$object` escape of a plain object.
fn property<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    let reading =
        |what: &str| format!("TypeError: Cannot read properties of {what} (reading '{key}')");
    match v {
        Value::Null => Err(reading("null")),
        Value::Object(_) if js::is_undefined(v) => Err(reading("undefined")),
        Value::Object(o) if o.len() == 1 && o.keys().all(|k| k.starts_with('$')) => {
            Ok(o.get("$object").and_then(|inner| inner.get(key)))
        }
        Value::Object(o) => Ok(o.get(key)),
        _ => Ok(None),
    }
}

/// Port of `classValue` (`packages/dom-css/src/export/components/react/shared.ts:43`).
pub fn class_value(value: Value) -> Result<Value, String> {
    let is_literal = property(&value, "type")?.and_then(Value::as_str) == Some("Literal");
    let text = property(&value, "value")?.filter(|v| js::string_units(v).is_some());
    Ok(match text {
        Some(Value::String(text)) if is_literal => jsx::string_value(text.clone()),
        Some(text) if is_literal => {
            // A string with a lone surrogate, which `jsx.stringValue` tests with
            // `/^[^"&\\\r\n]*$/` as it tests any string: the surrogates never match.
            let units = js::string_units(text).unwrap_or_default();
            let node = jsx::literal(text.clone());
            if jsx::literal_attribute(&String::from_utf16_lossy(&units)) {
                node
            } else {
                jsx::container(node)
            }
        }
        _ => jsx::container(value),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(default_of("checked".into()), Ok(json!("defaultChecked")));
        assert_eq!(default_of("ßa".into()), Ok(json!("defaultSSa")));
        assert_eq!(
            module_class("switch-thumb".into()).map(|v| v["computed"].clone()),
            Ok(json!(true))
        );
        assert_eq!(
            numeric("x:y".into(), -2.0).map(|v| v["value"]["expression"]["operator"].clone()),
            Ok(json!("-"))
        );
        assert!(numeric("x".into(), f64::NAN).is_err());
        assert_eq!(
            class_value(json!({ "type": "Literal", "value": "a\"b" })),
            Ok(jsx::container(
                json!({ "type": "Literal", "value": "a\"b" })
            ))
        );
        let name = json!({ "type": "Identifier", "name": "name" });
        assert_eq!(class_value(name.clone()), Ok(jsx::container(name)));
        let lone = json!({ "type": "Literal", "value": { "$utf16": [0xD800, 0x26] } });
        assert_eq!(
            class_value(lone).map(|v| v["type"].clone()),
            Ok(json!("JSXExpressionContainer"))
        );
    }
}
