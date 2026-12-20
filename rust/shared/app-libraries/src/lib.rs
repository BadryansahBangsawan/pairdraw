//! `src/app/libraries/**`: the component library manager of the native app: catalogs over the
//! injectable key/value string store and object-store seams, preferences, relink, update groups,
//! the service (`LibraryService`) and the review/publish-dialog state.

#![forbid(unsafe_code)]

pub mod active_storage;
pub mod catalog;
pub mod catalog_local;
pub mod catalog_routed;
pub mod catalog_storage;
pub mod preferences;
pub mod relink;
pub mod revision;
pub mod schema;
pub mod service;
pub mod store;
pub mod ui;
pub mod update_groups;
pub mod util;

pub use core_library::validate::LibraryError;

pub type Result<T, E = LibraryError> = std::result::Result<T, E>;
