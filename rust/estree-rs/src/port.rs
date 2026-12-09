//! The Rust port of the node builders in `packages/emit/src/estree.ts`.
//!
//! The parser (`parseModule`, `parseExpression`, `parseType`), the esrap printer
//! (`printModule`, `printExpression`) and `fill` stay in TypeScript. The builders take values
//! from TypeScript callers but run as plain JavaScript, so a malformed argument reaches them; the
//! helpers here do what JavaScript's property reads, destructuring and `String()` do to it.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// The marker object a structured argument carries for a JavaScript value JSON cannot hold.
fn marker(value: &Value) -> Option<(&str, &Value)> {
    let o = value.as_object()?;
    if o.len() != 1 {
        return None;
    }
    let (key, inner) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), inner))
}

/// The plain object a value stands for: a JSON object, or one escaped under `$object`.
fn plain_object(value: &Value) -> Option<&Map<String, Value>> {
    match marker(value) {
        Some(("$object", inner)) => inner.as_object(),
        Some(_) => None,
        None => value.as_object(),
    }
}

/// `typeof value === 'object' && value !== null && 'type' in value`.
fn node_like(value: &Value) -> bool {
    plain_object(value).is_some_and(|o| o.contains_key("type"))
}

fn is_index(key: &str) -> Option<usize> {
    if key == "0" || (!key.starts_with('0') && key.bytes().all(|b| b.is_ascii_digit())) {
        key.parse().ok()
    } else {
        None
    }
}

/// `node?.[key]`, as far as a syntax node can come out of it.
fn property<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    match node {
        Value::Array(items) => is_index(key).and_then(|i| items.get(i)),
        _ => plain_object(node).and_then(|o| o.get(key)),
    }
}

/// `/^[A-Za-z_$][\w$]*$/.test(name)`, ASCII only as JavaScript reads it without the `u` flag.
fn identifier_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'$')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
}

/// JavaScript's `String(value)` for a structured argument.
fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => js::number_to_string(js::as_number(value).unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() || js::is_undefined(item) {
                    String::new()
                } else {
                    to_js_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => {
            match marker(value) {
                Some(("$undefined", _)) => "undefined".into(),
                Some(("$num", n)) => n.as_str().map_or_else(String::new, |n| {
                    if n == "-0" { "0".into() } else { n.into() }
                }),
                Some(("$utf16", _)) => js::string_units(value)
                    .map(|u| String::from_utf16_lossy(&u))
                    .unwrap_or_default(),
                Some(("$bigint", n)) => n.as_str().unwrap_or_default().into(),
                Some(("$bytes", items)) => to_js_string(items),
                Some(("$map", _)) => "[object Map]".into(),
                Some(("$set", _)) => "[object Set]".into(),
                Some(("$buffer", _)) => "[object ArrayBuffer]".into(),
                _ => "[object Object]".into(),
            }
        }
    }
}

/// The values `const [a, b, c] = value` binds, or the `TypeError` it throws.
fn destructure(value: &Value, count: usize) -> Result<Vec<Value>, String> {
    let items: Vec<Value> = match value {
        Value::Array(items) => items.clone(),
        Value::String(s) => s.chars().map(|c| Value::String(c.to_string())).collect(),
        _ => match marker(value) {
            Some(("$utf16", _)) => js::string_units(value)
                .unwrap_or_default()
                .iter()
                .map(|u| js::utf16_string(&[*u]))
                .collect(),
            Some(("$bytes", Value::Array(items))) => items.clone(),
            Some(("$set", Value::Array(items))) => items.clone(),
            Some(("$map", Value::Array(items))) => items.clone(),
            _ => return Err(not_iterable(value)),
        },
    };
    Ok((0..count)
        .map(|i| items.get(i).cloned().unwrap_or_else(js::undefined))
        .collect())
}

/// V8's message for destructuring a value that is not iterable.
fn not_iterable(value: &Value) -> String {
    let what = match value {
        Value::Null => "object null".into(),
        Value::Bool(b) => format!("boolean {b}"),
        Value::Number(_) => format!("number {}", to_js_string(value)),
        _ => match marker(value) {
            Some(("$undefined", _)) => "undefined".into(),
            Some(("$num", _)) => format!("number {}", to_js_string(value)),
            Some(("$bigint", _)) => format!("bigint {}", to_js_string(value)),
            _ => "object".into(),
        },
    };
    let suffix = if matches!(value, Value::Null) || js::is_undefined(value) {
        String::new()
    } else {
        " (cannot read property Symbol(Symbol.iterator))".into()
    };
    format!("TypeError: {what} is not iterable{suffix}")
}

fn literal(value: Value) -> Value {
    json!({ "type": "Literal", "value": value })
}

fn property_key(key: &Value) -> Value {
    if identifier_name(&to_js_string(key)) {
        json!({ "type": "Identifier", "name": key })
    } else {
        literal(key.clone())
    }
}

/// Port of `isNode` (`packages/emit/src/estree.ts:15`).
pub fn is_node(value: serde_json::Value) -> Result<bool, String> {
    Ok(node_like(&value))
}

/// Port of `child` (`packages/emit/src/estree.ts:20`).
pub fn child(node: Option<serde_json::Value>, key: String) -> Result<serde_json::Value, String> {
    Ok(node
        .as_ref()
        .and_then(|node| property(node, &key))
        .filter(|value| node_like(value))
        .cloned()
        .unwrap_or_else(js::undefined))
}

/// Port of `children` (`packages/emit/src/estree.ts:25`).
pub fn children(
    node: Option<serde_json::Value>,
    key: String,
) -> Result<Vec<serde_json::Value>, String> {
    Ok(match node.as_ref().and_then(|node| property(node, &key)) {
        Some(Value::Array(items)) => items.iter().filter(|v| node_like(v)).cloned().collect(),
        _ => Vec::new(),
    })
}

/// Port of `identifier` (`packages/emit/src/estree.ts:112`).
pub fn identifier(name: String) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "Identifier", "name": name }))
}

/// Port of `string` (`packages/emit/src/estree.ts:114`).
pub fn string(value: String) -> Result<serde_json::Value, String> {
    Ok(literal(Value::String(value)))
}

/// Port of `number` (`packages/emit/src/estree.ts:117`).
pub fn number(value: f64) -> Result<serde_json::Value, String> {
    if !value.is_finite() {
        return Err(format!(
            "Not a finite number: {}",
            js::number_to_string(value)
        ));
    }
    let magnitude = literal(js::number(value.abs()));
    Ok(if value < 0.0 {
        json!({ "type": "UnaryExpression", "operator": "-", "prefix": true, "argument": magnitude })
    } else {
        magnitude
    })
}

/// Port of `isIdentifierName` (`packages/emit/src/estree.ts:126`).
pub fn is_identifier_name(name: String) -> Result<bool, String> {
    Ok(identifier_name(&name))
}

/// The items `list.map(...)` walks, or the `TypeError` it throws when `list` has no `map`.
fn mapped<'a>(list: &'a Value, name: &str) -> Result<&'a Vec<Value>, String> {
    match list {
        Value::Array(items) => Ok(items),
        Value::Null => Err("TypeError: Cannot read properties of null (reading 'map')".into()),
        _ if js::is_undefined(list) => {
            Err("TypeError: Cannot read properties of undefined (reading 'map')".into())
        }
        _ => Err(format!("TypeError: {name}.map is not a function")),
    }
}

/// Port of `object` (`packages/emit/src/estree.ts:130`).
pub fn object(entries: serde_json::Value) -> Result<serde_json::Value, String> {
    let properties = mapped(&entries, "entries")?
        .iter()
        .map(|entry| {
            let [key, value]: [Value; 2] = destructure(entry, 2)?
                .try_into()
                .map_err(|_| "TypeError: entry".to_string())?;
            Ok(json!({
                "type": "Property",
                "kind": "init",
                "key": property_key(&key),
                "value": value,
                "computed": false,
                "method": false,
                "shorthand": false
            }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({ "type": "ObjectExpression", "properties": properties }))
}

/// Port of `array` (`packages/emit/src/estree.ts:145`).
pub fn array(elements: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({ "type": "ArrayExpression", "elements": elements }))
}

/// Port of `member` (`packages/emit/src/estree.ts:148`).
pub fn member(object: serde_json::Value, key: String) -> Result<serde_json::Value, String> {
    let computed = !identifier_name(&key);
    let property = if computed {
        literal(Value::String(key))
    } else {
        json!({ "type": "Identifier", "name": key })
    };
    Ok(json!({
        "type": "MemberExpression",
        "object": object,
        "property": property,
        "computed": computed,
        "optional": false
    }))
}

/// `json`, on a value already read from a structured argument.
fn json_node(value: &Value) -> Result<Value, String> {
    Ok(match value {
        Value::String(_) | Value::Bool(_) | Value::Null => literal(value.clone()),
        Value::Number(_) => number(js::as_number(value).unwrap_or(f64::NAN))?,
        Value::Array(items) => array(Value::Array(
            items.iter().map(json_node).collect::<Result<_, _>>()?,
        ))?,
        Value::Object(o) => match marker(value) {
            Some(("$num", _)) => match js::as_number(value) {
                Some(n) if n.is_finite() => number(n)?,
                _ => literal(Value::Null),
            },
            Some(("$utf16", _)) => literal(value.clone()),
            Some(("$object", Value::Object(inner))) => entries_object(inner)?,
            Some(("$bytes", Value::Array(items))) => {
                let entries = items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| Ok((Value::String(i.to_string()), json_node(item)?)))
                    .collect::<Result<Vec<_>, String>>()?;
                object_of(entries)
            }
            Some(("$map" | "$set" | "$date" | "$buffer", _)) => object_of(Vec::new()),
            Some(_) => literal(Value::Null),
            None => entries_object(o)?,
        },
    })
}

fn entries_object(o: &Map<String, Value>) -> Result<Value, String> {
    let entries = o
        .iter()
        .map(|(k, v)| Ok((Value::String(k.clone()), json_node(v)?)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(object_of(entries))
}

fn object_of(entries: Vec<(Value, Value)>) -> Value {
    let properties: Vec<Value> = entries
        .into_iter()
        .map(|(key, value)| {
            json!({
                "type": "Property",
                "kind": "init",
                "key": property_key(&key),
                "value": value,
                "computed": false,
                "method": false,
                "shorthand": false
            })
        })
        .collect();
    json!({ "type": "ObjectExpression", "properties": properties })
}

/// Port of `json` (`packages/emit/src/estree.ts:163`).
pub fn json(value: serde_json::Value) -> Result<serde_json::Value, String> {
    json_node(&value)
}

/// Port of `call` (`packages/emit/src/estree.ts:174`).
pub fn call(callee: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(json!({
        "type": "CallExpression",
        "callee": { "type": "Identifier", "name": callee },
        "arguments": args,
        "optional": false
    }))
}

/// Port of `stringUnionType` (`packages/emit/src/estree.ts:181`).
pub fn string_union_type(values: Vec<String>) -> Result<serde_json::Value, String> {
    let mut literals: Vec<Value> = values
        .into_iter()
        .map(|value| json!({ "type": "TSLiteralType", "literal": literal(Value::String(value)) }))
        .collect();
    Ok(if literals.len() == 1 {
        literals.remove(0)
    } else {
        json!({ "type": "TSUnionType", "types": literals })
    })
}

/// Port of `objectType` (`packages/emit/src/estree.ts:189`).
pub fn object_type(entries: serde_json::Value) -> Result<serde_json::Value, String> {
    let members = mapped(&entries, "entries")?
        .iter()
        .map(|entry| {
            let [key, annotation, optional]: [Value; 3] = destructure(entry, 3)?
                .try_into()
                .map_err(|_| "TypeError: entry".to_string())?;
            let optional = if js::is_undefined(&optional) {
                Value::Bool(false)
            } else {
                optional
            };
            Ok(json!({
                "type": "TSPropertySignature",
                "key": property_key(&key),
                "computed": false,
                "optional": optional,
                "typeAnnotation": { "type": "TSTypeAnnotation", "typeAnnotation": annotation }
            }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({ "type": "TSTypeLiteral", "members": members }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_negative_numbers_as_unary_minus() {
        assert_eq!(number(-2.0).unwrap()["operator"], "-");
        assert_eq!(number(0.5).unwrap()["value"], 0.5);
        assert!(number(f64::NAN).is_err());
    }

    #[test]
    fn reads_identifier_names_as_ascii() {
        assert!(identifier_name("$a_1"));
        assert!(!identifier_name("a-b"));
        assert!(!identifier_name("é"));
        assert!(!identifier_name(""));
    }

    #[test]
    fn json_quotes_keys_that_are_not_identifiers() {
        let node = json(json!({ "a-b": [1, true] })).unwrap();
        assert_eq!(node["properties"][0]["key"]["type"], "Literal");
        assert_eq!(node["properties"][0]["value"]["type"], "ArrayExpression");
    }
}
