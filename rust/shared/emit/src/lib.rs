//! The node builders of `@pairdraw/emit` (`packages/emit/src/estree.ts` and
//! `packages/emit/src/jsx.ts`), as plain Rust over `serde_json::Value`.
//!
//! The builders run as plain JavaScript, so a malformed argument reaches them; values JSON cannot
//! hold (`undefined`, `NaN`, lone surrogates, `Map`, ...) arrive as the one-key marker objects of
//! the rust-anything bindings (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$utf16": [...]}`),
//! which [`js`] reads and writes. Errors are `"TypeName: message"` strings, as JavaScript throws
//! them; `estree::number` throws a plain `Error` and returns its message without the type.
//!
//! The unit crates `rust/estree-rs` and `rust/emit-jsx-rs` bridge these builders, and units whose
//! TypeScript imports `@pairdraw/emit` call them from here (ADR-022).

#![forbid(unsafe_code)]

pub mod estree;
pub mod js;
pub mod jsx;
pub mod print;
pub mod vue;
