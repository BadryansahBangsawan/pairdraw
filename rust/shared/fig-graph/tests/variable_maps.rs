//! `mergeVariableConsumptionMaps` (`node-change/variable/bindings.ts:100`) and the maps an export
//! writes with it. Expected values come from the TS function under Node.

use fig_graph::variable_bindings::merge_variable_consumption_maps;
use js_value::{JsObject, JsValue};

fn object(text: &str) -> JsObject {
    let units: Vec<u16> = text.encode_utf16().collect();
    let json = js_json::parse(&units).unwrap_or_else(|| panic!("not JSON: {text}"));
    match js_value::from_json(&json) {
        Ok(JsValue::Object(o)) => o,
        other => panic!("not an object: {other:?}"),
    }
}

/// `{ ...record, ...mergeVariableConsumptionMaps(raw, patch) }`, as `serialize.ts:667` writes it.
fn written(raw: &str, record: &str, patch: &str) -> JsObject {
    let mut out = object(record);
    for (key, value) in merge_variable_consumption_maps(&object(raw), &object(patch)).iter() {
        out.insert(key, value.clone());
    }
    out
}

const OLD: &str = r#"{"variableField":"CORNER_RADIUS","variableData":{"dataType":"ALIAS","value":{"alias":{"guid":"old"}}}}"#;
const NEW: &str = r#"{"variableField":"CORNER_RADIUS","variableData":{"dataType":"ALIAS","value":{"alias":{"guid":"new"}}}}"#;
const WIDTH: &str = r#"{"variableField":"WIDTH","variableData":{"dataType":"ALIAS","value":{"alias":{"guid":"w"}}}}"#;
/// What a layer whose variable or collection was deleted writes for the field.
const CLEARED: &str = r#"{"variableField":"CORNER_RADIUS"}"#;

fn map(name: &str, entries: &[&str]) -> String {
    format!(r#""{name}":{{"entries":[{}]}}"#, entries.join(","))
}

#[test]
fn a_deleted_variable_leaves_no_alias_in_the_older_map() {
    let raw = format!(
        "{{{},{}}}",
        map("variableConsumptionMap", &[OLD]),
        map("parameterConsumptionMap", &[OLD])
    );
    let record = format!("{{{}}}", map("variableConsumptionMap", &[CLEARED]));
    let patch = format!("{{{}}}", map("parameterConsumptionMap", &[CLEARED]));
    assert_eq!(
        written(&raw, &record, &patch),
        object(&format!(
            "{{{},{}}}",
            map("variableConsumptionMap", &[CLEARED]),
            map("parameterConsumptionMap", &[CLEARED])
        ))
    );
}

#[test]
fn a_deleted_collection_clears_every_binding_it_held() {
    let cleared_width = r#"{"variableField":"WIDTH"}"#;
    let raw = format!("{{{}}}", map("variableConsumptionMap", &[OLD, WIDTH]));
    let entries = [CLEARED, cleared_width];
    let record = format!("{{{}}}", map("variableConsumptionMap", &entries));
    let patch = format!("{{{}}}", map("parameterConsumptionMap", &entries));
    assert_eq!(
        written(&raw, &record, &patch),
        object(&format!(
            "{{{},{}}}",
            map("variableConsumptionMap", &entries),
            map("parameterConsumptionMap", &entries)
        ))
    );
}

#[test]
fn another_variable_replaces_the_alias_and_keeps_the_other_fields() {
    let raw = format!("{{{}}}", map("variableConsumptionMap", &[OLD, WIDTH]));
    let record = format!("{{{}}}", map("variableConsumptionMap", &[NEW]));
    let patch = format!("{{{}}}", map("parameterConsumptionMap", &[NEW]));
    assert_eq!(
        written(&raw, &record, &patch),
        object(&format!(
            "{{{},{}}}",
            map("variableConsumptionMap", &[NEW]),
            map("parameterConsumptionMap", &[NEW, WIDTH])
        ))
    );
}

#[test]
fn an_empty_patch_writes_nothing_and_unkeyed_entries_all_stay() {
    let raw = format!(
        "{{{}}}",
        map("variableConsumptionMap", &[OLD, r#"{"id":1}"#])
    );
    let empty = format!("{{{}}}", map("parameterConsumptionMap", &[]));
    assert_eq!(
        merge_variable_consumption_maps(&object(&raw), &object(&empty)),
        JsObject::new()
    );
    let patch = format!(
        "{{{},{}}}",
        map("variableConsumptionMap", &[r#"{"id":2}"#, WIDTH]),
        map("parameterConsumptionMap", &[r#"{"id":3}"#, NEW])
    );
    assert_eq!(
        merge_variable_consumption_maps(&object(&raw), &object(&patch)),
        object(&format!(
            "{{{}}}",
            map(
                "parameterConsumptionMap",
                &[r#"{"id":1}"#, NEW, r#"{"id":2}"#, r#"{"id":3}"#, WIDTH]
            )
        ))
    );
}
