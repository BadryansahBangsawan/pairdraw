//! The Kiwi schema text parser and binary encoder of `packages/kiwi/src/schema-runtime/`.
//!
//! Moved out of the `schema-runtime-rs` napi crate so build scripts can derive a binary schema
//! from the text schema the TypeScript uses, instead of embedding the encoded result.

#![forbid(unsafe_code)]

pub mod js;
pub mod port;

/// The binary schema `encodeBinarySchema(parseSchema(text))` writes.
///
/// # Errors
/// The parse or encode error, as the original throws it.
pub fn schema_bytes(text: &str) -> Result<Vec<u8>, String> {
    let schema = port::parse_schema(text.to_owned())?;
    let encoded = port::encode_binary_schema(schema)?;
    let Some(bytes) = encoded.get("$bytes").and_then(serde_json::Value::as_array) else {
        return Err("encodeBinarySchema did not return bytes".to_owned());
    };
    bytes
        .iter()
        .map(|value| {
            value
                .as_u64()
                .and_then(|byte| u8::try_from(byte).ok())
                .ok_or_else(|| "encodeBinarySchema returned a byte outside 0..=255".to_owned())
        })
        .collect()
}
