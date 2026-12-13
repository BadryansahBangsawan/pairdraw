//! Expected results come from the TS decoder under Node, through the parity driver
//! `rust/parity/kiwi/decode.ts`: `cases.json` is written by `generate.mjs` next to this file
//! (run from the worktree root: `node --import="$(sh rust/parity/node-tools.sh)"
//! rust/shared/kiwi/tests/generate.mjs`).

use js_value::{JsObject, JsValue};
use kiwi::{Compiled, HeaderValue, Headers, decode_binary_schema};
use serde_json::Value;

fn bytes(value: &Value) -> Vec<u8> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|n| n.as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0))
                .collect()
        })
        .unwrap_or_default()
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn headers(value: &Value) -> Option<Headers> {
    let object = value.as_object()?;
    let entry = |value: &Value| match value {
        Value::Array(items) => {
            HeaderValue::Names(items.iter().filter_map(Value::as_str).map(units).collect())
        }
        Value::String(text) => HeaderValue::Text(units(text)),
        _ => HeaderValue::Other,
    };
    Some(object.iter().map(|(k, v)| (units(k), entry(v))).collect())
}

fn json(value: &JsValue) -> Value {
    serde_json::from_str(&js_value::to_marker_json(value)).unwrap()
}

fn run(case: &Value) -> Result<Value, String> {
    let schema = decode_binary_schema(&bytes(&case["schemaBytes"]))?;
    let Some(root) = case["root"].as_str() else {
        return Ok(json(&schema.to_js()));
    };
    let header_fields = headers(&case["headers"]);
    let tables = Compiled::new(&schema, header_fields.as_ref())?;
    let definition = tables.definition(&units(root))?;
    let message = bytes(&case["message"]);
    let decoded = tables.decode(definition, &message)?;
    let wholes = tables.wholes(&decoded, &message)?;
    Ok(json(&JsValue::Object(JsObject::from_iter([
        ("message", decoded.to_js()),
        (
            "wholes",
            JsValue::Array(wholes.iter().map(kiwi::Decoded::to_js).collect()),
        ),
    ]))))
}

#[test]
fn decodes_as_the_ts_decoder_does() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("cases.json")).unwrap();
    assert_eq!(cases.len(), 14);
    for case in &cases {
        let actual = match run(case) {
            Ok(value) => serde_json::json!({ "ok": value }),
            Err(error) if error.contains(": ") && error.starts_with("TypeError") => {
                serde_json::json!({ "error": error })
            }
            Err(error) => serde_json::json!({ "error": format!("Error: {error}") }),
        };
        assert_eq!(actual, case["expected"], "{}", case["name"]);
    }
}

fn hand_schema(definitions: Vec<kiwi::Definition>) -> kiwi::Schema {
    kiwi::Schema { definitions }
}

fn message(name: &str, fields: Vec<kiwi::Field>) -> kiwi::Definition {
    kiwi::Definition {
        name: name.into(),
        kind: Some(kiwi::Kind::Message),
        fields,
    }
}

fn field(name: &str, ty: &str, value: u32) -> kiwi::Field {
    kiwi::Field {
        name: name.into(),
        ty: Some(ty.into()),
        is_array: false,
        value,
    }
}

#[test]
fn proto_field_sets_the_prototype_and_adds_no_own_property() {
    let schema = hand_schema(vec![
        message("Proto", vec![field("__proto__", "Child", 1)]),
        message("Child", vec![field("x", "uint", 1)]),
    ]);
    let compiled = Compiled::new(&schema, None).unwrap();
    let root = compiled.definition(&units("Proto")).unwrap();
    // field 1: Child { x: 7 }, then both ends.
    let decoded = compiled.decode(root, &[1, 1, 7, 0, 0]).unwrap();
    assert!(matches!(decoded, kiwi::Decoded::Object { ref entries, .. } if entries.is_empty()));
    let proto = decoded.prototype().expect("prototype set");
    let kiwi::Decoded::Object { entries, .. } = proto else {
        panic!("prototype is an object");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, units("x"));
}

#[test]
fn deep_nesting_reports_the_stack_overflow_error() {
    let schema = hand_schema(vec![message("Node", vec![field("child", "Node", 1)])]);
    let compiled = Compiled::new(&schema, None).unwrap();
    let root = compiled.definition(&units("Node")).unwrap();
    let mut bytes = vec![1u8; kiwi::MAX_DECODE_DEPTH + 2];
    bytes.push(0);
    assert_eq!(
        match compiled.decode(root, &bytes) {
            Ok(_) => panic!("expected a depth error"),
            Err(error) => error,
        },
        "RangeError: Maximum call stack size exceeded"
    );
}
