//! `packages/core/src/library/`: the library revision codec, schemas, validation and the
//! graph-taking library operations, as the TS sources implement them.

#![forbid(unsafe_code)]

pub mod asset_keys;
pub mod builtin;
pub mod copied_references;
pub mod create;
pub mod definitions;
pub mod diff;
pub mod hash;
pub mod identity;
pub mod instance_updates;
pub mod materialize;
pub mod registry;
pub mod revision;
pub mod schemas;
pub mod selective;
pub mod snapshot;
pub mod source_publication;
pub mod stored;
pub mod update;
pub mod util;
pub mod validate;
