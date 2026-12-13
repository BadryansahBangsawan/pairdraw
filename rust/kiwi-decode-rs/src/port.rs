//! The Rust port of the Kiwi decoder driver `rust/parity/kiwi/decode.ts`, on the decoder in
//! `rust/shared/kiwi`. Arguments and results cross as the bindings' marker JSON, read as
//! [`JsValue`]s, so an argument of any shape reaches the decoder as it would in JavaScript.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue};
use kiwi::{Compiled, HeaderValue, Headers};

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// The bytes `new ByteBuffer(data)` reads: none for a falsy argument, which gets an empty
/// buffer, and an error for anything but a `Uint8Array`.
fn buffer(data: &JsValue) -> Result<Vec<u8>, String> {
    match data {
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => Ok(bytes.clone()),
        other if !js_value::ops::truthy(other) => Ok(Vec::new()),
        _ => Err("Must initialize a ByteBuffer with a Uint8Array".into()),
    }
}

/// The own keys and values of the header fields object; `undefined` and `null` give none.
fn headers(value: &JsValue) -> Option<Headers> {
    let JsValue::Object(object) = value else {
        return None;
    };
    let entry = |value: &JsValue| match value {
        JsValue::Array(items) => HeaderValue::Names(
            items
                .iter()
                .filter_map(|item| match item {
                    JsValue::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
        ),
        JsValue::String(text) => HeaderValue::Text(text.clone()),
        JsValue::Undefined => HeaderValue::Undefined,
        _ => HeaderValue::Other,
    };
    Some(object.iter().map(|(k, v)| (k.to_vec(), entry(v))).collect())
}

/// Port of `decodeSchema` (`decode.ts:22`).
pub fn decode_schema(schema_bytes: serde_json::Value) -> Result<serde_json::Value, String> {
    let bytes = buffer(&arg(&schema_bytes)?)?;
    out(&kiwi::decode_binary_schema(&bytes)?.to_js())
}

/// Port of `schemaTables` (`decode.ts`): the compiled instruction table as data.
pub fn schema_tables(
    schema_bytes: serde_json::Value,
    headers_value: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let schema = kiwi::decode_binary_schema(&buffer(&arg(&schema_bytes)?)?)?;
    let header_fields = headers(&arg(&headers_value)?);
    let tables = Compiled::new(&schema, header_fields.as_ref())?;
    out(&tables.tables_dump())
}

/// Port of `pageManifest` (`decode.ts`): `extractFigPageManifest` over a schema's bytes.
pub fn page_manifest(
    schema_bytes: serde_json::Value,
    data: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let schema = kiwi::decode_binary_schema(&buffer(&arg(&schema_bytes)?)?)?;
    let tables = Compiled::new(&schema, None)?;
    tables.check_page_manifest()?;
    let entries = tables.extract_page_manifest(&buffer(&arg(&data)?)?)?;
    let pages = entries
        .into_iter()
        .map(|entry| {
            let mut object = JsObject::new();
            object.insert(
                "sourceId",
                JsValue::String(entry.source_id.encode_utf16().collect()),
            );
            object.insert("name", JsValue::String(entry.name.encode_utf16().collect()));
            object.insert(
                "position",
                match entry.position {
                    Some(position) => JsValue::String(position.encode_utf16().collect()),
                    None => JsValue::Null,
                },
            );
            object.insert("internalOnly", JsValue::Bool(entry.internal_only));
            JsValue::Object(object)
        })
        .collect();
    out(&JsValue::Array(pages))
}

/// Port of `decodeMessage` (`decode.ts:26`).
pub fn decode_message(
    schema_bytes: serde_json::Value,
    message_bytes: serde_json::Value,
    root_type: serde_json::Value,
    headers_value: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let schema = kiwi::decode_binary_schema(&buffer(&arg(&schema_bytes)?)?)?;
    let header_fields = match &headers_value {
        Some(value) => headers(&arg(value)?),
        None => None,
    };
    let tables = Compiled::new(&schema, header_fields.as_ref())?;
    let root = arg(&root_type)?;
    let definition = match &root {
        JsValue::String(name) => tables.definition(name)?,
        // A `Map` keyed by names finds no definition for any other value.
        other => {
            let name = js_value::ops::to_js_string(other)?;
            return Err(format!("Invalid type {}", String::from_utf16_lossy(&name)));
        }
    };
    let bytes = buffer(&arg(&message_bytes)?)?;
    let message = tables.decode_checked(definition, &bytes)?;
    let wholes = tables.wholes(&message, &bytes)?;
    let result = JsObject::from_iter([
        ("message", message.to_js()),
        (
            "wholes",
            JsValue::Array(wholes.iter().map(kiwi::Decoded::to_js).collect()),
        ),
    ]);
    out(&JsValue::Object(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Expected values from the TS driver under Node.
    const SCHEMA: [u8; 10] = [1, 65, 0, 2, 1, 98, 0, 11, 0, 1];

    #[test]
    fn a_header_skips_unkept_fields_and_reads_whole() -> Result<(), String> {
        let decoded = decode_message(
            json!({ "$bytes": SCHEMA }),
            json!({ "$bytes": [1, 104, 105, 0, 0] }),
            json!("A"),
            Some(json!({ "A": [] })),
        )?;
        assert_eq!(decoded, json!({ "message": {}, "wholes": [{ "b": "hi" }] }));
        Ok(())
    }

    #[test]
    fn errors_surface_as_the_decoder_throws_them() {
        assert_eq!(
            decode_schema(json!({ "$bytes": [1] })),
            Err("Unterminated string in Kiwi message".into())
        );
        assert_eq!(
            decode_message(json!({ "$bytes": SCHEMA }), json!([1]), json!("A"), None),
            Err("Must initialize a ByteBuffer with a Uint8Array".into())
        );
    }
}
