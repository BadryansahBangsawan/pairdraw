//! The Rust port of `plainTextOf` and `isTreeNode` from `packages/design-jsx/src/tree.ts`.
//!
//! `resolveToTree` and `node` stay in TypeScript: they call function components, which cannot
//! cross the JSON bridge.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use crate::js;

/// A bridged argument seen as the JavaScript value it stands for.
enum JsValue<'a> {
    Undefined,
    Null,
    /// A primitive other than `null` and `undefined`: no own properties reach the port.
    Primitive,
    /// A string, as UTF-16 code units.
    Str(Vec<u16>),
    Array,
    /// An object whose own properties are the map's entries.
    Object(&'a Map<String, Value>),
    /// A `Date`, typed array, buffer, `Map` or `Set`: an object without the properties read here.
    Opaque,
}

fn classify(value: &Value) -> JsValue<'_> {
    match value {
        Value::Null => JsValue::Null,
        Value::Bool(_) | Value::Number(_) => JsValue::Primitive,
        Value::String(s) => JsValue::Str(s.encode_utf16().collect()),
        Value::Array(_) => JsValue::Array,
        Value::Object(o) => {
            if o.len() == 1
                && let Some((key, inner)) = o.iter().next()
            {
                match key.as_str() {
                    "$undefined" => return JsValue::Undefined,
                    "$num" | "$bigint" => return JsValue::Primitive,
                    "$utf16" => {
                        return js::string_units(value).map_or(JsValue::Primitive, JsValue::Str);
                    }
                    "$date" | "$bytes" | "$buffer" | "$map" | "$set" => return JsValue::Opaque,
                    "$object" => {
                        if let Value::Object(inner) = inner {
                            return JsValue::Object(inner);
                        }
                    }
                    _ => {}
                }
            }
            JsValue::Object(o)
        }
    }
}

/// Port of `plainTextOf` (`packages/design-jsx/src/tree.ts:28`).
pub fn plain_text_of(tree: serde_json::Value) -> Result<serde_json::Value, String> {
    let children = match classify(&tree) {
        JsValue::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'children')".into(),
            );
        }
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'children')".into());
        }
        JsValue::Object(o) => o.get("children"),
        _ => None,
    };
    let Some(children) = children else {
        return Err("TypeError: Cannot read properties of undefined (reading 'filter')".into());
    };
    match (classify(children), children) {
        (JsValue::Array, Value::Array(items)) => {
            let mut units = Vec::new();
            for item in items {
                if let JsValue::Str(s) = classify(item) {
                    units.extend(s);
                }
            }
            Ok(crate::js::utf16_string(&units))
        }
        (JsValue::Undefined, _) => {
            Err("TypeError: Cannot read properties of undefined (reading 'filter')".into())
        }
        (JsValue::Null, _) => {
            Err("TypeError: Cannot read properties of null (reading 'filter')".into())
        }
        _ => Err("TypeError: tree.children.filter is not a function".into()),
    }
}

/// Port of `isTreeNode` (`packages/design-jsx/src/tree.ts:32`).
pub fn is_tree_node(x: serde_json::Value) -> Result<bool, String> {
    let JsValue::Object(o) = classify(&x) else {
        return Ok(false);
    };
    let type_is_string = o
        .get("type")
        .is_some_and(|t| matches!(classify(t), JsValue::Str(_)));
    let children_is_array = o
        .get("children")
        .is_some_and(|c| matches!(classify(c), JsValue::Array));
    Ok(type_is_string && o.contains_key("props") && children_is_array)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn joins_only_the_string_children() {
        let tree = json!({ "type": "t", "props": {}, "children": ["a", { "type": "x" }, 1, "b"] });
        assert_eq!(plain_text_of(tree).unwrap(), serde_json::Value::from("ab"),);
        assert!(
            plain_text_of(json!(null))
                .unwrap_err()
                .contains("'children'")
        );
        assert!(plain_text_of(json!({})).unwrap_err().contains("'filter'"));
        assert!(
            plain_text_of(json!({ "children": "ab" }))
                .unwrap_err()
                .ends_with("is not a function")
        );
    }

    #[test]
    fn needs_a_string_type_props_and_an_array_of_children() {
        assert!(is_tree_node(json!({ "type": "t", "props": null, "children": [] })).unwrap());
        assert!(!is_tree_node(json!({ "type": 1, "props": {}, "children": [] })).unwrap());
        assert!(!is_tree_node(json!({ "type": "t", "children": [] })).unwrap());
        assert!(!is_tree_node(json!(["type"])).unwrap());
        assert!(!is_tree_node(js::undefined()).unwrap());
    }
}
