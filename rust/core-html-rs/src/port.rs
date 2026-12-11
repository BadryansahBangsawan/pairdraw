//! The Rust port of `packages/core/src/io/formats/html/`: the functions live in the shared `core-html-layers` crate, which the
//! editor's Rust reader also uses.

#![forbid(unsafe_code)]

pub use core_html_layers::{html_class_names, html_element_count};
