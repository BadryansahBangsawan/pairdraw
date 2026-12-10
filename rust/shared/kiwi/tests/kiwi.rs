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
