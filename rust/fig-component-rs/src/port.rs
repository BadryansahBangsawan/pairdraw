//! The Rust port of `packages/fig/src/document/component/`.
//!
//! The original is typed, but runs as plain JavaScript, so a record of any shape reaches it:
//! property reads, `??`, iteration and template strings follow JavaScript here.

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

/// The value with `undefined` read as absent.
fn defined(v: &Value) -> Option<&Value> {
    (!js::is_undefined(v)).then_some(v)
}

/// `v.key`: a `TypeError` on `null` and `undefined`, own keys of plain objects, and nothing on
/// any other value for the keys read here.
fn prop<'a>(v: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    match v {
        None => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{key}')"
        )),
        Some(Value::Null) => Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        )),
        Some(Value::Object(o)) => match marker(o) {
            None => Ok(o.get(key).and_then(defined)),
            Some(("$object", inner)) => Ok(inner.get(key).and_then(defined)),
            Some(_) => Ok(None),
        },
        Some(_) => Ok(None),
    }
}

/// `v?.key`.
fn optional<'a>(v: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

/// V8's text for `for (const x of v ?? [])` over a value that is not iterable.
fn not_iterable(v: &Value) -> String {
    let what = match (v, js::as_number(v)) {
        (Value::Bool(b), _) => format!("boolean {b}"),
        (_, Some(n)) => format!("number {}", js::number_to_string(n)),
        _ => "object".to_owned(),
    };
    format!("{what} is not iterable (cannot read property Symbol(Symbol.iterator))")
}

/// What `for (const x of v ?? [])` visits; `refused` names a value that is not iterable.
fn iterate(v: Option<&Value>, refused: impl Fn(&Value) -> String) -> Result<Vec<Value>, String> {
    match v {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(Value::String(s)) => Ok(s.chars().map(|c| Value::String(c.into())).collect()),
        Some(Value::Object(o)) => match marker(o) {
            Some(("$set" | "$map" | "$bytes" | "$buffer", items)) => {
                Ok(items.as_array().cloned().unwrap_or_default())
            }
            _ => Err(format!(
                "TypeError: {}",
                v.map(&refused).unwrap_or_default()
            )),
        },
        Some(v) => Err(format!("TypeError: {}", refused(v))),
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(v) => match js::as_number(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => !matches!(v.as_object().and_then(marker), Some(("$bigint", b)) if b == "0"),
        },
    }
}

/// `${v}`.
fn template(v: Option<&Value>) -> String {
    let Some(v) = v else {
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
            .map(|item| match defined(item) {
                None | Some(Value::Null) => String::new(),
                item => template(item),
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

/// `isUnsetGuid` (`packages/kiwi/src/fig/guid.ts:9`): both halves are the all-ones `u32`.
fn is_unset_guid(guid: Option<&Value>) -> Result<bool, String> {
    let unset = |v: Option<&Value>| v.and_then(js::as_number) == Some(f64::from(u32::MAX));
    Ok(unset(prop(guid, "sessionID")?) && unset(prop(guid, "localID")?))
}

/// `forEachOverrideRecord` (`packages/fig/src/instance-overrides/types.ts:42`) visiting with
/// the body of `slotContentDependencies`.
fn visit(record: Option<&Value>, dependencies: &mut Vec<String>) -> Result<(), String> {
    let assignments = prop(record, "componentPropAssignments")?;
    for value in iterate(assignments, not_iterable)? {
        let slot_value = optional(prop(defined(&value), "varValue")?, "value")?;
        let guid = optional(optional(slot_value, "slotContentIdValue")?, "guid")?;
        if !truthy(guid) || is_unset_guid(guid)? {
            continue;
        }
        let id = format!(
            "{}:{}",
            template(prop(guid, "sessionID")?),
            template(prop(guid, "localID")?)
        );
        if !dependencies.contains(&id) {
            dependencies.push(id);
        }
    }
    let overrides = optional(prop(record, "symbolData")?, "symbolOverrides")?;
    for nested in iterate(overrides, |_| {
        "symbolOverridesOf is not a function or its return value is not iterable".to_owned()
    })? {
        visit(defined(&nested), dependencies)?;
    }
    Ok(())
}

/// Port of `slotContentDependencies` (`packages/fig/src/document/component/dependencies.ts:65`).
pub fn slot_content_dependencies(node: Value) -> Result<Value, String> {
    let mut dependencies = Vec::new();
    visit(defined(&node), &mut dependencies)?;
    Ok(json!({ "$set": dependencies }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(session: Value, local: Value) -> Value {
        json!({ "varValue": { "value": { "slotContentIdValue": {
            "guid": { "sessionID": session, "localID": local } } } } })
    }

    #[test]
    fn collects_assigned_content_through_overrides() {
        let node = json!({
            "componentPropAssignments": [slot(json!(1), json!(2)), slot(json!(4294967295u32), json!(4294967295u32))],
            "symbolData": { "symbolOverrides": [
                { "componentPropAssignments": [slot(json!(3), json!(4)), slot(json!(1), json!(2))] }
            ] }
        });
        assert_eq!(
            slot_content_dependencies(node),
            Ok(json!({ "$set": ["1:2", "3:4"] }))
        );
        assert!(slot_content_dependencies(Value::Null).is_err());
        assert_eq!(
            slot_content_dependencies(json!({ "componentPropAssignments": "ab" })),
            Ok(json!({ "$set": [] }))
        );
    }
}
