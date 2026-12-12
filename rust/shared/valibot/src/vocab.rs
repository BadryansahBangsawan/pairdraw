//! The Valibot 1.x vocabulary a ported schema reports (issue kinds, types and message templates),
//! so a port spells the library's constants once here instead of as recorded values in each port.
// Source: `valibot` (`dist/index.mjs`, `_addIssue` and the schemas this repository uses).

pub const KIND_SCHEMA: &str = "schema";
pub const KIND_VALIDATION: &str = "validation";
pub const KIND_TRANSFORMATION: &str = "transformation";

pub const TYPE_ARRAY: &str = "array";
pub const TYPE_ISO_TIMESTAMP: &str = "iso_timestamp";
pub const TYPE_NUMBER: &str = "number";
pub const TYPE_PARSE_JSON: &str = "parse_json";
pub const TYPE_STRING: &str = "string";
pub const TYPE_STRICT_OBJECT: &str = "strict_object";

pub const EXPECTED_ARRAY: &str = "Array";
pub const EXPECTED_NUMBER: &str = "number";
pub const EXPECTED_OBJECT: &str = "Object";
pub const EXPECTED_STRING: &str = "string";
pub const EXPECTED_NEVER: &str = "never";
pub const RECEIVED_UNDEFINED: &str = "undefined";

/// `isoTimestamp`'s `requirement.regexp`, `String(regex)`.
pub const ISO_TIMESTAMP_REGEXP: &str = "/^\\d{4}-(?:0[1-9]|1[0-2])-(?:[12]\\d|0[1-9]|3[01])[T ](?:0\\d|1\\d|2[0-3])(?::[0-5]\\d){2}(?:\\.\\d{1,9})?(?:Z| ?[+-](?:0\\d|1\\d|2[0-3])(?::?[0-5]\\d)?)$/u";

/// `_stringify(value)` for a string: Valibot wraps it raw, without escaping.
pub fn quote_string(text: &str) -> String {
    format!("\"{text}\"")
}

/// `Invalid type: Expected {expected} but received {received}`.
pub fn invalid_type(expected: &str, received: &str) -> String {
    format!("Invalid type: Expected {expected} but received {received}")
}

/// `Invalid key: Expected {expected} but received {received}`.
pub fn invalid_key(expected: &str, received: &str) -> String {
    format!("Invalid key: Expected {expected} but received {received}")
}

/// `Invalid timestamp: Received {received}`.
pub fn invalid_timestamp(received: &str) -> String {
    format!("Invalid timestamp: Received {received}")
}

/// `Invalid JSON: Received {received}`.
pub fn invalid_json(received: &str) -> String {
    format!("Invalid JSON: Received {received}")
}
