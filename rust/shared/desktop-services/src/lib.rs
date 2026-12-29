//! Desktop document services for the native Pairdraw app (milestone 4, slice U5).
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no bindings. Every rule follows the TS app at
//! `003ed1ce49` and `rust/research/persistence.md`; the pure pieces are also proven by `diff`
//! through `rust/desktop-services-rs`.

pub mod atomic_write;
pub mod autosave;
mod bring_in;
pub mod close;
pub mod credentials;
pub mod drafts;
pub mod identity;
#[cfg(feature = "keyring")]
pub mod keychain;
pub mod recovery;
pub mod save;
pub mod scope;
pub mod settings_file;
pub mod time;
pub mod watch;

pub use atomic_write::{
    WriteDocumentError, WriteDocumentErrorCode, classify_write_error, write_document_bytes,
};
pub use scope::{
    BUNDLE_IDENTIFIER, DATA_MARK, INSTALLED_IDENTIFIER, WriteRoots, app_data_dir, system_roots,
};
