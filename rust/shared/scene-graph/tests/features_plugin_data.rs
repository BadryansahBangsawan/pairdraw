//! Plugin-data fields decode as the TS fields do (expected values from Node, `PAIRDRAW_PLUGIN_DATA`).

use scene_graph::scene::plugin_data::{fields, schema};
use scene_graph::types::JsString;

fn decoded(field: &scene_graph::scene::plugin_data::PluginDataField, text: &str) -> Option<String> {
    field
        .decode(Some(&JsString::from(text)))
        .map(|value| String::from_utf16_lossy(&schema::stringify(&value)))
}

#[test]
fn an_icon_keeps_its_keys_in_schema_order_and_reads_an_array_as_a_record() {
    assert_eq!(
        decoded(
            &fields::ICON,
            r#"{"x":1,"options":[5,"a"],"name":"mdi:cat"}"#
        )
        .as_deref(),
        Some(r#"{"name":"mdi:cat","options":{"0":5,"1":"a"}}"#)
    );
    assert_eq!(decoded(&fields::ICON, r#"{"name":"mdi:-cat"}"#), None);
}

#[test]
fn a_workflow_trims_state_names_and_needs_a_state() {
    assert_eq!(
        decoded(
            &fields::STATUSES,
            "{\"states\":[{\"id\":\"a\",\"name\":\" A\u{a0}\",\"color\":{\"r\":0,\"g\":0,\"b\":0,\"a\":1}}],\"preset\":\"p\"}"
        )
        .as_deref(),
        Some(r#"{"preset":"p","states":[{"id":"a","name":"A","color":{"r":0,"g":0,"b":0,"a":1}}]}"#)
    );
    assert_eq!(decoded(&fields::STATUSES, r#"{"states":[]}"#), None);
}

#[test]
fn a_behaviour_drops_proto_keys_and_defaults_its_texts() {
    assert_eq!(
        decoded(
            &fields::BEHAVIOUR,
            r#"{"kind":"button","booleans":{"__proto__":{"propertyId":"x"},"b":{"propertyId":"y"}},"numbers":{},"parts":{"2":"b","1":"a"}}"#
        )
        .as_deref(),
        Some(r#"{"kind":"button","booleans":{"b":{"propertyId":"y"}},"texts":{},"numbers":{},"parts":{"1":"a","2":"b"}}"#)
    );
}
