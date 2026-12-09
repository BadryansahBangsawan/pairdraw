//! The Rust port of the property-name lookups in `packages/design-jsx/src/definitions.ts`.
//!
//! The constant tables stay in TypeScript (the bridge carries functions); the alias table is
//! repeated here because both functions read it.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// `DESIGN_JSX_PROPERTY_ALIASES`, keyed by the name Design JSX writes.
const ALIASES: &[(&str, &[&str])] = &[
    ("w", &["width"]),
    ("h", &["height"]),
    ("bg", &["fill", "background", "backgroundColor"]),
    ("stroke", &["border", "borderColor"]),
    ("rounded", &["cornerRadius", "borderRadius"]),
    ("rotate", &["rotation"]),
    ("p", &["padding"]),
    ("colStart", &["col"]),
    ("rowStart", &["row"]),
    ("justify", &["justifyContent"]),
    ("items", &["align", "alignItems"]),
    ("size", &["fontSize"]),
    ("font", &["fontFamily"]),
    ("weight", &["fontWeight"]),
    (
        "textAlign",
        &["textAlignHorizontal", "textHorizontalAlignment"],
    ),
    ("textAlignVertical", &["textVerticalAlignment"]),
];

/// Names a plain object inherits from `Object.prototype`: looking one up in the alias table
/// finds a function or an object, which spreading rejects.
const INHERITED: &[&str] = &[
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

fn names(name: &str) -> Result<Vec<String>, String> {
    if INHERITED.contains(&name) {
        return Err(
            "TypeError: (DESIGN_JSX_PROPERTY_ALIASES[name] ?? []) is not iterable".to_string(),
        );
    }
    let aliases = ALIASES
        .iter()
        .find(|(key, _)| *key == name)
        .map_or(&[][..], |(_, aliases)| *aliases);
    Ok(std::iter::once(name)
        .chain(aliases.iter().copied())
        .map(String::from)
        .collect())
}

/// `props[key]`, as far as JSON can hold what it reads; `None` is `undefined`.
fn read(props: &Value, key: &str) -> Result<Option<Value>, String> {
    let index = || {
        (key == "0" || (!key.starts_with('0') && key.bytes().all(|b| b.is_ascii_digit())))
            .then(|| key.parse::<usize>().ok())
            .flatten()
    };
    Ok(match props {
        Value::Null => {
            return Err(format!(
                "TypeError: Cannot read properties of null (reading '{key}')"
            ));
        }
        _ if js::is_undefined(props) => {
            return Err(format!(
                "TypeError: Cannot read properties of undefined (reading '{key}')"
            ));
        }
        Value::Object(o) => o.get(key).cloned(),
        Value::Array(items) => {
            if key == "length" {
                Some(Value::from(items.len()))
            } else {
                index().and_then(|i| items.get(i).cloned())
            }
        }
        Value::String(s) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            if key == "length" {
                Some(Value::from(units.len()))
            } else {
                index().and_then(|i| units.get(i).map(|u| js::utf16_string(&[*u])))
            }
        }
        Value::Bool(_) | Value::Number(_) => None,
    })
}

/// Port of `designJSXPropertyNames` (`packages/design-jsx/src/definitions.ts:261`).
pub fn design_jsx_property_names(name: String) -> Result<Vec<String>, String> {
    names(&name)
}

/// Port of `designJSXProp` (`packages/design-jsx/src/definitions.ts:266`).
pub fn design_jsx_prop(
    props: serde_json::Value,
    name: String,
) -> Result<serde_json::Value, String> {
    for key in names(&name)? {
        if let Some(value) = read(&props, &key)?
            && !value.is_null()
            && !js::is_undefined(&value)
        {
            return Ok(value);
        }
    }
    Ok(js::undefined())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_first_alias_that_is_set() {
        let props = json!({ "bg": null, "background": "red", "backgroundColor": "blue" });
        assert_eq!(design_jsx_prop(props, "bg".into()).unwrap(), "red");
        assert!(js::is_undefined(
            &design_jsx_prop(json!({}), "w".into()).unwrap()
        ));
    }

    #[test]
    fn lists_the_written_name_first() {
        assert_eq!(names("size").unwrap(), ["size", "fontSize"]);
        assert_eq!(names("x").unwrap(), ["x"]);
        assert!(names("constructor").is_err());
    }
}
