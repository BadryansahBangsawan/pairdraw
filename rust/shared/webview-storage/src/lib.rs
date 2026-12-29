//! Reads what the web-based Pairdraw 0.22.5 kept in its webview: `localStorage` and IndexedDB, from
//! the files WebKit (macOS, Linux) and Chromium (WebView2 on Windows) wrote (ADR-077).
//!
//! Neither format has a specification and the files are a person's only copy of a draft. So nothing
//! here writes to them, no input may cause a panic, and a record that cannot be read is reported
//! beside those that can.

mod chromium;
mod sqlite;
mod value;
mod webkit;

use std::fmt;
use std::path::Path;

pub use value::{Bytes, Value};

/// Which engine wrote a profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// WebKit's website data folder: macOS and WebKitGTK.
    WebKit,
    /// Chromium's profile folder (`EBWebView/Default`): WebView2.
    Chromium,
}

/// Why something could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadError(pub String);

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReadError {}

/// One record of an object store. A key or value that could not be read is an error of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub key: Value,
    pub value: Result<Value, ReadError>,
}

/// `localStorage` of `origin` (`tauri://localhost`) in the profile at `root`, in no fixed order.
/// `Ok` and empty when the profile holds none.
pub fn local_storage(
    engine: Engine,
    root: &Path,
    origin: &str,
) -> Result<Vec<(String, String)>, ReadError> {
    match engine {
        Engine::WebKit => webkit::local_storage(root, origin),
        Engine::Chromium => chromium::local_storage(root, origin),
    }
}

/// Every record of the object store `store` in the IndexedDB database `database` of `origin`. `None`
/// when the profile has no such database or store.
pub fn records(
    engine: Engine,
    root: &Path,
    origin: &str,
    database: &str,
    store: &str,
) -> Result<Option<Vec<Record>>, ReadError> {
    match engine {
        Engine::WebKit => webkit::records(root, origin, database, store),
        Engine::Chromium => chromium::records(root, origin, database, store),
    }
}
