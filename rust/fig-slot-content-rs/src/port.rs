//! The Rust port of `packages/fig/src/record-patch/slot-content.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Value, json};

use crate::js;
use jsv::{Res, defined, prop, strict_equals, to_js_string, truthy};

/// `a?.key`.
fn optional(v: Option<&Value>, key: &str) -> Res<Option<Value>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        v => prop(v, key),
    }
}

/// `for (const x of v)`.
fn iterate(v: Option<&Value>, name: &str) -> Res<Vec<Value>> {
    let not_iterable = || Err(format!("TypeError: {name} is not iterable"));
    match v {
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(Value::String(s)) => Ok(s
            .encode_utf16()
            .collect::<Vec<_>>()
            .chunk_by(|a, b| (0xd800..0xdc00).contains(a) && (0xdc00..0xe000).contains(b))
            .map(js::utf16_string)
            .collect()),
        Some(Value::Object(o)) => match jsv::marker(o) {
            Some(("$set" | "$map", items)) => Ok(items.as_array().cloned().unwrap_or_default()),
            Some(("$bytes" | "$buffer", _)) => Ok(jsv::bytes(v.unwrap_or(&Value::Null))
                .unwrap_or_default()
                .into_iter()
                .map(|b| js::number(f64::from(b)))
                .collect()),
            _ => not_iterable(),
        },
        _ => not_iterable(),
    }
}

/// `assignedSlotContent` (`packages/fig/src/instance-overrides/types.ts`).
fn assigned_slot_content(value: Option<&Value>) -> Res<Option<Value>> {
    let guid = optional(optional(value, "slotContentIdValue")?.as_ref(), "guid")?;
    if !truthy(guid.as_ref()) {
        return Ok(None);
    }
    let unset = json!(4_294_967_295_u32);
    let is_unset = strict_equals(prop(guid.as_ref(), "sessionID")?.as_ref(), Some(&unset))
        && strict_equals(prop(guid.as_ref(), "localID")?.as_ref(), Some(&unset));
    Ok(if is_unset { None } else { guid })
}

/// `?? []`, then `for...of`.
fn list_of(v: Option<Value>, name: &str) -> Res<Vec<Value>> {
    match v {
        None | Some(Value::Null) => Ok(Vec::new()),
        v => iterate(v.as_ref(), name),
    }
}

fn visit(record: Option<&Value>, ids: &mut Vec<String>) -> Res<()> {
    let assignments = prop(record, "componentPropAssignments")?;
    for assignment in list_of(assignments, "(assignments ?? [])")? {
        let assignment = defined(&assignment);
        let variable = optional(prop(assignment, "varValue")?.as_ref(), "value")?;
        let guid = match assigned_slot_content(variable.as_ref())? {
            Some(guid) => Some(guid),
            None => assigned_slot_content(prop(assignment, "value")?.as_ref())?,
        };
        if truthy(guid.as_ref()) {
            let session = prop(guid.as_ref(), "sessionID")?;
            let local = prop(guid.as_ref(), "localID")?;
            ids.push(format!(
                "{}:{}",
                to_js_string(session.as_ref()),
                to_js_string(local.as_ref())
            ));
        }
    }
    let overrides = optional(prop(record, "symbolData")?.as_ref(), "symbolOverrides")?;
    for nested in list_of(
        overrides,
        "symbolOverridesOf is not a function or its return value",
    )? {
        visit(defined(&nested), ids)?;
    }
    Ok(())
}

/// Port of `assignedSlotContentIds` (`packages/fig/src/record-patch/slot-content.ts:15`).
pub fn assigned_slot_content_ids(record: serde_json::Value) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    visit(defined(&record), &mut ids)?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_assigned_frames_through_overrides() {
        let slot = |l: u32| json!({ "varValue": { "value": { "slotContentIdValue": { "guid": { "sessionID": 1, "localID": l } } } } });
        let unset = json!({ "value": { "slotContentIdValue": { "guid": { "sessionID": 4_294_967_295_u32, "localID": 4_294_967_295_u32 } } } });
        let record = json!({
            "componentPropAssignments": [slot(1), unset],
            "symbolData": { "symbolOverrides": [{ "componentPropAssignments": [slot(2)] }] }
        });
        assert_eq!(
            assigned_slot_content_ids(record),
            Ok(vec!["1:1".to_owned(), "1:2".to_owned()])
        );
        assert!(assigned_slot_content_ids(json!(null)).is_err());
    }
}
