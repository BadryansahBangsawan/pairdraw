//! The Rust port of `packages/kiwi/src/schema-runtime/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of `encodeBinarySchema` (`packages/kiwi/src/schema-runtime/binary.ts:72`).
pub fn encode_binary_schema(schema: serde_json::Value) -> Result<serde_json::Value, String> {
    let _ = &schema;
    unimplemented!("port `encodeBinarySchema` from packages/kiwi/src/schema-runtime/binary.ts")
}

/// Port of `parseSchema` (`packages/kiwi/src/schema-runtime/parser.ts:283`).
pub fn parse_schema(text: String) -> Result<serde_json::Value, String> {
    let _ = &text;
    unimplemented!("port `parseSchema` from packages/kiwi/src/schema-runtime/parser.ts")
}

/// Port of `quote` (`packages/kiwi/src/schema-runtime/util.ts:1`).
pub fn quote(text: String) -> Result<String, String> {
    let _ = &text;
    unimplemented!("port `quote` from packages/kiwi/src/schema-runtime/util.ts")
}

/// Port of `findDefinition` (`packages/kiwi/src/schema-runtime/validate.ts:4`).
pub fn find_definition(
    schema: serde_json::Value,
    name: String,
) -> Result<Option<serde_json::Value>, String> {
    let _ = (&schema, &name);
    unimplemented!("port `findDefinition` from packages/kiwi/src/schema-runtime/validate.ts")
}

/// Port of `findField` (`packages/kiwi/src/schema-runtime/validate.ts:8`).
pub fn find_field(
    schema: serde_json::Value,
    definition_name: String,
    field_name: String,
) -> Result<Option<serde_json::Value>, String> {
    let _ = (&schema, &definition_name, &field_name);
    unimplemented!("port `findField` from packages/kiwi/src/schema-runtime/validate.ts")
}
