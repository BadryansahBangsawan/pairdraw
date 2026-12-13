//! The ESTree node builders of `packages/emit/src/estree.ts`.
//!
//! The parser stays in TypeScript. `fill`, the printer (`print_module`/`print_expression` over
//! `rust/shared/esrap`) and the helpers here do what JavaScript's property reads, destructuring,
//! spreading and `String()` do to an argument.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// The marker object a structured argument carries for a JavaScript value JSON cannot hold.
fn marker(value: &Value) -> Option<(&str, &Value)> {
    // The markers `js-value` and `fill`'s holes cross with; any other `$name` key is a plain
    // property, as a hole name such as `$classes` is.
    const MARKERS: [&str; 10] = [
        "$object",
        "$undefined",
        "$num",
        "$utf16",
        "$set",
        "$map",
        "$date",
        "$bytes",
        "$buffer",
        "$bigint",
    ];
    let o = value.as_object()?;
    if o.len() != 1 {
        return None;
    }
    let (key, inner) = o.iter().next()?;
    MARKERS
        .contains(&key.as_str())
        .then_some((key.as_str(), inner))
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

/// Whether a structured value is truthy as JavaScript reads it, markers included.
fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(_) => js::as_number(value).is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(_) => match marker(value) {
            Some(("$undefined", _)) => false,
            Some(("$num", inner)) => !matches!(inner.as_str(), Some("NaN") | Some("-0") | None),
            _ => true,
        },
    }
}

/// `holes[name]`: the hole's value, `undefined` for a name that is not a property.
fn hole(holes: &Value, name: &Value) -> Result<Value, String> {
    let Some(key) = js::string_units(name) else {
        return Ok(js::undefined());
    };
    match holes {
        Value::Array(items) => {
            let key = String::from_utf16_lossy(&key);
            let canonical =
                key == "0" || (!key.starts_with('0') && key.bytes().all(|b| b.is_ascii_digit()));
            let Some(index) = canonical.then(|| key.parse::<usize>().ok()).flatten() else {
                return Ok(js::undefined());
            };
            Ok(items.get(index).cloned().unwrap_or_else(js::undefined))
        }
        _ => {
            if js::is_undefined(holes) || holes.is_null() {
                let kind = if holes.is_null() { "null" } else { "undefined" };
                let name = String::from_utf16_lossy(&key);
                return Err(format!(
                    "TypeError: Cannot read properties of {kind} (reading '{name}')"
                ));
            }
            let Some(object) = plain_object(holes) else {
                return Ok(js::undefined());
            };
            let name = String::from_utf16_lossy(&key);
            Ok(object.get(&name).cloned().unwrap_or_else(js::undefined))
        }
    }
}

/// `holeOf`: the hole a replacement node names.
fn hole_of(node: &Value, holes: &Value) -> Result<Value, String> {
    if js::is_undefined(node) || node.is_null() {
        let kind = if node.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {kind} (reading 'type')"
        ));
    }
    match property(node, "type").and_then(Value::as_str) {
        Some("Identifier") => hole(
            holes,
            &property(node, "name").cloned().unwrap_or(Value::Null),
        ),
        Some("Literal") => hole(
            holes,
            &property(node, "value").cloned().unwrap_or(Value::Null),
        ),
        Some("TSTypeReference") => {
            let type_name = property(node, "typeName").cloned().unwrap_or(Value::Null);
            let name = if node_like(&type_name) {
                property(&type_name, "name").cloned().unwrap_or(Value::Null)
            } else {
                Value::Null
            };
            hole(holes, &name)
        }
        _ => Ok(js::undefined()),
    }
}

/// `{...value}` for a value a malformed template can hold: its own enumerable properties.
fn spread(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(_) => {
            if let Some(("$object", inner)) = marker(value)
                && let Some(object) = inner.as_object()
            {
                return object.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            }
            plain_object(value)
                .map(|object| object.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default()
        }
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item.clone()))
            .collect(),
        Value::String(text) => text
            .chars()
            .enumerate()
            .map(|(index, c)| (index.to_string(), Value::String(c.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

/// `fill` (`estree.ts:57`): the template with every hole replaced. `OMIT` is a JavaScript
/// symbol, which no structured argument can hold, so no recorded value is omitted.
pub fn fill(template: &Value, holes: &Value) -> Result<Value, String> {
    fn replacement(node: &Value, holes: &Value) -> Result<Option<Value>, String> {
        let value = hole_of(node, holes)?;
        if !js_truthy(&value) {
            return Ok(None);
        }
        let annotation = property(node, "typeAnnotation")
            .filter(|value| node_like(value))
            .cloned();
        let mut filled = spread(&value);
        if let Some(annotation) = annotation {
            let visited = visit(&annotation, holes)?;
            match filled.iter_mut().find(|(key, _)| key == "typeAnnotation") {
                Some((_, slot)) => *slot = visited,
                None => filled.push(("typeAnnotation".into(), visited)),
            }
        }
        Ok(Some(Value::Object(filled.into_iter().collect())))
    }

    fn visit(node: &Value, holes: &Value) -> Result<Value, String> {
        if let Some(filled) = replacement(node, holes)? {
            return Ok(filled);
        }
        let mut copy = Map::new();
        for (key, value) in spread(node) {
            copy.insert(key, visit_value(&value, holes)?);
        }
        Ok(Value::Object(copy))
    }

    fn visit_value(value: &Value, holes: &Value) -> Result<Value, String> {
        if let Value::Array(items) = value {
            return Ok(Value::Array(
                items
                    .iter()
                    .map(|item| {
                        if node_like(item) {
                            visit(item, holes)
                        } else {
                            Ok(item.clone())
                        }
                    })
                    .collect::<Result<_, _>>()?,
            ));
        }
        if node_like(value) {
            return visit(value, holes);
        }
        Ok(value.clone())
    }

    visit(template, holes)
}

fn ts_options() -> esrap::Options {
    esrap::Options {
        indent: "  ".into(),
        quotes: esrap::Quotes::Single,
    }
}

/// `printModule` (`estree.ts:98`): esrap's TS printer over the whole program.
pub fn print_module(program: &Value) -> Result<String, String> {
    esrap::print(program, esrap::Language::Ts, &ts_options())
}

/// `printExpression` (`estree.ts:103`): one expression, trimmed, without its statement `;`.
pub fn print_expression(expression: &Value) -> Result<String, String> {
    let program = json!({
        "type": "Program",
        "sourceType": "module",
        "body": [{"type": "ExpressionStatement", "expression": expression}],
    });
    let code = print_module(&program)?;
    let code = code.trim();
    Ok(code.strip_suffix(';').unwrap_or(code).to_string())
}

/// `isIdentifierName` (`estree.ts:126`): `/^[A-Za-z_$][\w$]*$/.test(name)`, ASCII only as
/// JavaScript reads it without the `u` flag.
pub fn is_identifier_name(name: &str) -> bool {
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
    if is_identifier_name(&to_js_string(key)) {
        json!({ "type": "Identifier", "name": key })
    } else {
        literal(key.clone())
    }
}

/// `isNode` (`estree.ts:15`).
pub fn is_node(value: &Value) -> bool {
    node_like(value)
}

/// `child` (`estree.ts:20`): `undefined` when `node[key]` is not a node.
pub fn child(node: Option<&Value>, key: &str) -> Value {
    node.and_then(|node| property(node, key))
        .filter(|value| node_like(value))
        .cloned()
        .unwrap_or_else(js::undefined)
}

/// `children` (`estree.ts:25`): the nodes in the array `node[key]`.
pub fn children(node: Option<&Value>, key: &str) -> Vec<Value> {
    match node.and_then(|node| property(node, key)) {
        Some(Value::Array(items)) => items.iter().filter(|v| node_like(v)).cloned().collect(),
        _ => Vec::new(),
    }
}

/// `identifier` (`estree.ts:112`).
pub fn identifier(name: &str) -> Value {
    json!({ "type": "Identifier", "name": name })
}

/// `string` (`estree.ts:114`).
pub fn string(value: String) -> Value {
    literal(Value::String(value))
}

/// `number` (`estree.ts:117`): a negative number is a unary minus before its magnitude. A number
/// that is not finite throws a plain `Error`; the message comes back without the type.
pub fn number(value: f64) -> Result<Value, String> {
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

/// `object` (`estree.ts:130`), from `[key, value]` entries.
pub fn object(entries: &Value) -> Result<Value, String> {
    let properties = mapped(entries, "entries")?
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

/// `array` (`estree.ts:145`).
pub fn array(elements: Value) -> Value {
    json!({ "type": "ArrayExpression", "elements": elements })
}

/// `member` (`estree.ts:148`): `object.key`, or `object["key"]` when `key` is no identifier.
pub fn member(object: Value, key: String) -> Value {
    let computed = !is_identifier_name(&key);
    let property = if computed {
        literal(Value::String(key))
    } else {
        json!({ "type": "Identifier", "name": key })
    };
    json!({
        "type": "MemberExpression",
        "object": object,
        "property": property,
        "computed": computed,
        "optional": false
    })
}

/// `json`, on a value already read from a structured argument.
fn json_node(value: &Value) -> Result<Value, String> {
    Ok(match value {
        Value::String(_) | Value::Bool(_) | Value::Null => literal(value.clone()),
        Value::Number(_) => number(js::as_number(value).unwrap_or(f64::NAN))?,
        Value::Array(items) => array(Value::Array(
            items.iter().map(json_node).collect::<Result<_, _>>()?,
        )),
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

/// `json` (`estree.ts:163`): the expression that evaluates to `value`.
pub fn json(value: &Value) -> Result<Value, String> {
    json_node(value)
}

/// `call` (`estree.ts:174`).
pub fn call(callee: String, args: Value) -> Value {
    json!({
        "type": "CallExpression",
        "callee": { "type": "Identifier", "name": callee },
        "arguments": args,
        "optional": false
    })
}

/// The option value a serialized model holds as `null`: a perturbed model's option list can
/// hold one, which prints as the null literal rather than a string.
pub const NULL_UNION_OPTION: &str = "\u{e000}null";

/// A union type of option values: strings as string literals, a `null` option as `null`.
pub fn union_type(options: &[String]) -> Value {
    let mut literals: Vec<Value> = options
        .iter()
        .map(|value| {
            let literal = if value == NULL_UNION_OPTION {
                serde_json::json!({ "type": "Literal", "value": Value::Null })
            } else {
                literal(Value::String(value.clone()))
            };
            json!({ "type": "TSLiteralType", "literal": literal })
        })
        .collect();
    if literals.len() == 1 {
        literals.remove(0)
    } else {
        json!({ "type": "TSUnionType", "types": literals })
    }
}

/// `stringUnionType` (`estree.ts:181`).
pub fn string_union_type(values: Vec<String>) -> Value {
    let mut literals: Vec<Value> = values
        .into_iter()
        .map(|value| json!({ "type": "TSLiteralType", "literal": literal(Value::String(value)) }))
        .collect();
    if literals.len() == 1 {
        literals.remove(0)
    } else {
        json!({ "type": "TSUnionType", "types": literals })
    }
}

/// `objectType` (`estree.ts:189`), from `[key, annotation, optional]` entries.
pub fn object_type(entries: &Value) -> Result<Value, String> {
    let members = mapped(entries, "entries")?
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
        assert_eq!(number(f64::NAN), Err("Not a finite number: NaN".into()));
    }

    #[test]
    fn reads_identifier_names_as_ascii() {
        assert!(is_identifier_name("$a_1"));
        assert!(!is_identifier_name("a-b"));
        assert!(!is_identifier_name("é"));
        assert!(!is_identifier_name(""));
    }

    #[test]
    fn json_quotes_keys_that_are_not_identifiers() {
        let node = json(&json!({ "a-b": [1, true] })).unwrap();
        assert_eq!(node["properties"][0]["key"]["type"], "Literal");
        assert_eq!(node["properties"][0]["value"]["type"], "ArrayExpression");
    }

    #[test]
    fn destructures_as_javascript_does() {
        assert_eq!(
            object(&json!([1])),
            Err("TypeError: number 1 is not iterable (cannot read property Symbol(Symbol.iterator))".into())
        );
        assert_eq!(
            object(&json!(null)),
            Err("TypeError: Cannot read properties of null (reading 'map')".into())
        );
        let node = object(&json!(["ab"])).unwrap();
        assert_eq!(node["properties"][0]["key"]["name"], "a");
        assert_eq!(node["properties"][0]["value"], "b");
    }

    #[test]
    fn member_and_children() {
        assert_eq!(member(json!(null), "a b".into())["computed"], true);
        let node = json!({ "type": "X", "body": [{ "type": "Y" }, 1], "head": { "type": "Z" } });
        assert_eq!(children(Some(&node), "body").len(), 1);
        assert_eq!(child(Some(&node), "head")["type"], "Z");
        assert!(js::is_undefined(&child(Some(&node), "body")));
        assert_eq!(string_union_type(vec!["a".into()])["type"], "TSLiteralType");
    }
}
