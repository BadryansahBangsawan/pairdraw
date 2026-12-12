//! The outer layers of a `.fig` file, ported from `packages/fig/src/zip.ts`,
//! `packages/fig/src/archive.ts` and `packages/kiwi/src/fig/{container,parse}.ts`: the verified
//! ZIP reader, the fig-kiwi container (header, chunks, data decompression within limits), and the
//! archive's parts with the Kiwi message still encoded.
//!
//! Inflating goes through the shared `fflate` mirror, not another inflater: a corrupt stream then
//! fails with fflate's own message and a lax stream decodes as fflate decodes it.

#![forbid(unsafe_code)]

pub mod archive;
pub mod canvas;
pub mod container;
pub mod fig_schema;
pub mod pages;
pub mod text;
pub mod write;
pub mod zip;
