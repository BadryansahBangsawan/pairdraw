// The Kiwi decoder of `packages/kiwi/src/schema-runtime/` (`bb.ts`, `binary.ts`,
// `interpreter.ts`), ported to Rust. That runtime adapts Evan Wallace's Kiwi
// (https://github.com/evanw/kiwi), MIT License, Copyright (c) 2016-2023 Evan Wallace; the full
// notice is in LICENSE.

//! Bytes in, JavaScript values out: [`decode_binary_schema`] reads a binary schema as
//! `decodeBinarySchema` does, [`Compiled`] is `compileSchemaTables` over it (with the header
//! fields of `compileSchema(schema, headers)`), [`Compiled::decode`] reads a struct or message
//! through the tables, and [`Compiled::wholes`] is `decodeWhole` of every header a result holds.
//! Values are [`js_value::JsValue`]s as the TS decoder builds them: byte arrays as `Uint8Array`,
//! 64-bit integers as bigints, an enum value the schema lacks as `undefined`.
//!
//! Left out: the writer, schema text parsing (both in `schema-runtime-rs`), and deprecated
//! fields, which a binary schema cannot mark.

#![forbid(unsafe_code)]

mod compiled;
mod encode;
mod reader;
mod schema;

pub use compiled::{Build, Compiled, Decoded, HeaderValue, Headers, MAX_DECODE_DEPTH, RecordScan};
pub use encode::Encoder;
pub use schema::{Definition, Field, Kind, Schema, decode_binary_schema};
