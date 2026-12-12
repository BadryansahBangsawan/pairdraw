//! `packages/fig/src/document/read.ts` and what it reads through: the document reader of a
//! `.fig` archive. Records are marker JSON (`serde_json::Value`, `{"$undefined":true}` for
//! `undefined`), as the occurrence interpreter of `fig-graph` takes them; only well-typed Kiwi
//! records are covered. The reader prepares each record as `createArchiveDocumentReader` does:
//! binding references resolved, property definitions inherited from the ancestors, style
//! references applied.

#![forbid(unsafe_code)]

pub mod bindings;
pub mod closure;
pub mod decoded_map;
pub mod reader;
pub mod styles;
mod value;
