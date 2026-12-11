//! The Rust port of `packages/core/src/io/formats/code/`: the functions live in the shared `core-code-format` crate, which the
//! editor's Rust reader also uses.

#![forbid(unsafe_code)]

pub use core_code_format::{code_stylesheet, detect_code_text};
