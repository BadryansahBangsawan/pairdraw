//! Graph-level `.fig` patched write, variable export, archive change tracking, and parity
//! driver ops (`packages/core/src/io/formats/fig/export/**`,
//! `packages/core/src/kiwi/fig/session/archive/changes.ts`).

#![forbid(unsafe_code)]

pub mod io_util;
pub mod meta;
pub mod patch;
pub mod write;

pub type R<T> = Result<T, String>;
