//! The Rust port of `packages/core/src/io/formats/drawio/`: the functions live in the shared `core-drawio-style` crate, which the
//! editor's Rust reader also uses.

#![forbid(unsafe_code)]

pub use core_drawio_style::{dash_of, label_format, label_position_of, line_color, shape_name};
