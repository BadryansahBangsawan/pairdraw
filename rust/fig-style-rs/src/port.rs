//! The Rust port of `packages/fig/src/node-change/style/`.
//!
//! Both functions take `unknown`: `typeof`, `in`, truthiness and template strings follow
//! JavaScript on the structured values the bindings pass.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), value))
}

/// The own properties of a value whose `typeof` is `"object"`, or `None` for any other value.
/// Arrays, typed arrays and maps are objects with none of the keys read here.
fn object(v: &Value) -> Option<Option<&Map<String, Value>>> {
    match v {
        Value::Array(_) => Some(None),
        Value::Object(o) => match marker(o) {
            None => Some(Some(o)),
            Some(("$object", inner)) => Some(inner.as_object()),
            Some(("$num" | "$bigint" | "$utf16" | "$undefined", _)) => None,
            Some(_) => Some(None),
        },
        _ => None,
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => match js::as_number(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => {
                !js::is_undefined(v)
                    && !matches!(v.as_object().and_then(marker), Some(("$bigint", b)) if b == "0")
            }
        },
    }
}

fn own<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    object(v).flatten()?.get(key)
}

/// `${v}`.
fn template(v: Option<&Value>) -> String {
    let Some(v) = v.filter(|v| !js::is_undefined(v)) else {
        return "undefined".into();
    };
    if let Some(n) = js::as_number(v) {
        return js::number_to_string(n);
    }
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|x| match x {
                Value::Null => String::new(),
                x if js::is_undefined(x) => String::new(),
                x => template(Some(x)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(o) => match marker(o) {
            Some(("$bigint", b)) => b.as_str().unwrap_or_default().to_owned(),
            Some(("$bytes" | "$buffer", b)) => b
                .as_array()
                .map(|b| b.iter().map(Value::to_string).collect::<Vec<_>>().join(","))
                .unwrap_or_default(),
            Some(("$map", _)) => "[object Map]".into(),
            Some(("$set", _)) => "[object Set]".into(),
            _ => "[object Object]".into(),
        },
        Value::Number(_) => String::new(),
    }
}

/// `isUnsetGuid` then `guidToString` (`packages/kiwi/src/fig/guid.ts`): `None` for the
/// all-ones GUID.
fn guid_id(guid: &Value) -> Option<String> {
    let session = own(guid, "sessionID");
    let local = own(guid, "localID");
    let unset = |v: Option<&Value>| v.and_then(js::as_number) == Some(f64::from(u32::MAX));
    if unset(session) && unset(local) {
        return None;
    }
    Some(format!("{}:{}", template(session), template(local)))
}

/// Port of `styleRefId` (`packages/fig/src/node-change/style/refs.ts:67`).
pub fn style_ref_id(value: Value) -> Result<Option<String>, String> {
    if !truthy(&value) {
        return Ok(None);
    }
    let Some(fields) = object(&value) else {
        return Ok(None);
    };
    let Some(guid) = fields.and_then(|f| f.get("guid")) else {
        return Ok(None);
    };
    if !truthy(guid) || object(guid).is_none() {
        return Ok(None);
    }
    Ok(guid_id(guid))
}

/// Port of `importHyperlink` (`packages/fig/src/node-change/style/runs.ts:24`).
pub fn import_hyperlink(value: Value) -> Result<Value, String> {
    if !truthy(&value) || object(&value).is_none() {
        return Ok(js::undefined());
    }
    if let Some(Value::String(url)) = own(&value, "url")
        && !url.is_empty()
    {
        return Ok(json!({ "type": "URL", "value": url }));
    }
    Ok(own(&value, "guid")
        .filter(|g| truthy(g))
        .and_then(guid_id)
        .map_or_else(js::undefined, |id| json!({ "type": "NODE", "value": id })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_and_links() {
        let guid = json!({ "guid": { "sessionID": 1, "localID": 2 } });
        assert_eq!(style_ref_id(guid.clone()), Ok(Some("1:2".into())));
        let unset = json!({ "guid": { "sessionID": 4294967295u32, "localID": 4294967295u32 } });
        assert_eq!(style_ref_id(unset), Ok(None));
        assert_eq!(style_ref_id(json!({ "guid": "1:2" })), Ok(None));
        assert_eq!(
            import_hyperlink(guid),
            Ok(json!({ "type": "NODE", "value": "1:2" }))
        );
        assert_eq!(
            import_hyperlink(json!({ "url": "u", "guid": 1 })),
            Ok(json!({ "type": "URL", "value": "u" }))
        );
        assert_eq!(
            import_hyperlink(json!({ "guid": "x" })),
            Ok(json!({ "type": "NODE", "value": "undefined:undefined" }))
        );
    }
}
