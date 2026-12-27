//! `createFigDocumentSession` of `packages/fig/src/document/materialize.ts` and what
//! `parseFigFileMainThread` (`packages/core/src/io/formats/fig/read.ts`) does with it: an archive's
//! records read through `fig-document` into a `Graph` (pages, layers, components, instances,
//! variables, bindings), one page at a time, with the session checkpoint and the reader
//! diagnostics. Font registration and the archive registries are not part of the graph.

#![forbid(unsafe_code)]

mod assemble;
mod codecs;
mod ids;
pub mod records;
mod session;

pub use ids::reset_generated_ids;
pub use session::{Archive, Checkpoint, Populate, Session, error_text};

pub type R<T> = Result<T, String>;
