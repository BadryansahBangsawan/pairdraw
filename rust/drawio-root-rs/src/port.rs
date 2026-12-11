//! The Rust port of `root.ts` (`drawioRoot`, `readDrawIORootFromBytes`), moved to
//! `shared/drawio-read/src/embedded.rs` so other crates can read draw.io exports too.

#![forbid(unsafe_code)]

pub use drawio_read::embedded::read_draw_io_root_from_bytes;
