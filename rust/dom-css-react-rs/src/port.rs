//! The Rust port of `packages/dom-css/src/export/components/react/`: the node and name helpers,
//! `NUMBER_STATE` and `reactImport` (parsing through `rust/shared/acorn`). `reactComponent` stays
//! in TypeScript: it composes the markup, icon, shader and stylesheet generators. Helpers whose
//! input is a live `MarkupUses` (functions, WeakMap identity, mutable Sets) or whose effect is an
//! in-place mutation also stay there; the manifest lists each with its reason.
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
    let number = es::number(value)?;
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

/// Port of `NUMBER_STATE` (`packages/dom-css/src/export/components/react/fields.ts:110`).
/// JavaScript's `String(value)` for the values a generated argument can carry.
fn js_string(value: &Value) -> String {
    if let Some(number) = js::as_number(value) {
        return js::number_to_string(number);
    }
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(js_string).collect::<Vec<_>>().join(","),
        Value::Object(_) if js::is_undefined(value) => "undefined".to_string(),
        Value::Object(_) => "[object Object]".to_string(),
    }
}

/// `es.number`: only a finite number passes; anything else throws with its JS string form.
fn finite_number(value: Option<&Value>) -> Result<f64, String> {
    let Some(value) = value else {
        return Err("Not a finite number: undefined".to_string());
    };
    let number = match js::as_number(value) {
        Some(number) => number,
        None => return Err(format!("Not a finite number: {}", js_string(value))),
    };
    if !number.is_finite() {
        return Err(format!("Not a finite number: {}", js_string(value)));
    }
    Ok(number)
}

/// `range.min` / `range.max`: property access throws only on null or undefined.
fn read_property<'a>(range: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    match range {
        Value::Null => Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        )),
        Value::Object(_) if js::is_undefined(range) => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{key}')"
        )),
        Value::Object(object) => Ok(object.get(key)),
        _ => Ok(None),
    }
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None => false,
        Some(value) if js::is_undefined(value) => false,
        Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

/// `es.number` leaves an arrow's `returnType` key present with `undefined`, as acorn-typescript
/// builds it; JSON has no `undefined`, so the value crosses as its marker and keeps the key order.
fn with_arrow_return_types(value: &mut Value) {
    match value {
        Value::Array(items) => {
            for item in items {
                with_arrow_return_types(item);
            }
        }
        Value::Object(object) => {
            let is_arrow =
                object.get("type").and_then(Value::as_str) == Some("ArrowFunctionExpression");
            if is_arrow {
                let mut rebuilt = serde_json::Map::new();
                for key in [
                    "type",
                    "start",
                    "end",
                    "loc",
                    "returnType",
                    "id",
                    "expression",
                    "generator",
                    "typeParameters",
                    "async",
                    "params",
                    "body",
                ] {
                    if let Some(field) = object.get(key) {
                        rebuilt.insert(key.to_string(), field.clone());
                    } else if key == "returnType" {
                        rebuilt.insert(key.to_string(), js::undefined());
                    }
                }
                for (key, field) in object.iter() {
                    if !rebuilt.contains_key(key) {
                        rebuilt.insert(key.clone(), field.clone());
                    }
                }
                *object = rebuilt;
            }
            for (_, field) in object.iter_mut() {
                with_arrow_return_types(field);
            }
        }
        _ => {}
    }
}

pub fn number_state(range: Value) -> Result<Value, String> {
    let min = finite_number(read_property(&range, "min")?)?;
    let max = finite_number(read_property(&range, "max")?)?;
    let source = "const [value, setValue] = useState(defaultValue)\nconst commit = (next: number) => {\n  const settled = Number.isNaN(next) ? $min : Math.min($max, Math.max($min, next))\n  setValue(settled)\n  onValueChange?.(settled)\n}\n";
    let template = acorn::parser::parse_module(source)?;
    let holes = json!({
        "$min": es::number(min)?,
        "$max": es::number(max)?,
    });
    let mut filled = es::fill(&template, &holes)?;
    with_arrow_return_types(&mut filled);
    Ok(filled
        .get("body")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new())))
}

/// Port of `reactImport` (`packages/dom-css/src/export/components/react/props.ts:126`).
pub fn react_import(uses: Value) -> Result<Value, String> {
    let props = truthy(read_property(&uses, "props")?);
    let slots = truthy(read_property(&uses, "slots")?);
    let state = truthy(read_property(&uses, "state")?);
    let mut types = Vec::new();
    if props {
        types.push("ComponentProps");
    }
    if slots {
        types.push("ReactNode");
    }
    if !state && types.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }
    let specifiers = if state {
        let mut names = vec!["useState".to_string()];
        names.extend(types.iter().map(|name| format!("type {name}")));
        names.join(", ")
    } else {
        types.join(", ")
    };
    let source = if state {
        format!("import {{ {specifiers} }} from 'react'")
    } else {
        format!("import type {{ {specifiers} }} from 'react'")
    };
    let program = acorn::parser::parse_module(&source)?;
    Ok(program
        .get("body")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new())))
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
