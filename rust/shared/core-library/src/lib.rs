//! The value-level functions of `packages/core/src/library/`: the tagged JSON codec a catalog
//! writes revisions with (`encodeStoredLibraryRevision`, `decodeStoredLibraryValue`) and the
//! stored revision/summary schemas. Graph-taking functions live with their engine slice.

#![forbid(unsafe_code)]

pub mod builtin;
pub mod create;
pub mod hash;
pub mod identity;
pub mod revision;
pub mod schemas;
pub mod snapshot;
pub mod stored;
pub mod validate;
