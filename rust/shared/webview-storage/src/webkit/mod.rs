//! `localStorage` and IndexedDB as WebKit writes them (ADR-077).
//!
//! `root` is the folder the app gave its webview, and everything is looked for below it:
//!
//! - macOS (WKWebView): `~/Library/WebKit/engineer.badry.pairdraw`;
//! - Linux (WebKitGTK): `~/.local/share/engineer.badry.pairdraw` (`$XDG_DATA_HOME`).
//!
//! WebKit knows two layouts, and moves the older into the newer when it opens it (see `profile`):
//!
//! - one folder per kind, which WebKitGTK 4.1 still writes and macOS did before 14:
//!   `localstorage/tauri_localhost_0.localstorage` and
//!   `databases/indexeddb/v1/tauri_localhost_0/<hash of the database's name>/IndexedDB.sqlite3`;
//! - one folder per origin: `<hash>/<hash>/LocalStorage/localstorage.sqlite3` and
//!   `<hash>/<hash>/IndexedDB/<hash of the database's name>/IndexedDB.sqlite3`, where the hashes are
//!   salted and a file `origin` beside the two folders names the origin.
//!
//! The formats are those of WebKit's own source: `SQLiteStorageArea.cpp`,
//! `SQLiteIDBBackingStore.cpp`, `IDBSerialization.cpp` and JavaScriptCore's `StructuredCloneTags.h`
//! with `CloneDeserializerBase.h`.

mod bytes;
mod clone;
mod database;
mod key;
mod origin;
mod profile;
mod snapshot;

use std::path::Path;

use crate::{ReadError, Record};
use origin::Origin;

pub fn local_storage(root: &Path, origin: &str) -> Result<Vec<(String, String)>, ReadError> {
    let origin = Origin::parse(origin)?;
    match profile::local_storage(root, &origin)? {
        Some(path) => database::items(&path),
        None => Ok(Vec::new()),
    }
}

pub fn records(
    root: &Path,
    origin: &str,
    database: &str,
    store: &str,
) -> Result<Option<Vec<Record>>, ReadError> {
    let origin = Origin::parse(origin)?;
    match profile::indexed_db(root, &origin, database)? {
        Some(path) => database::records(&path, store),
        None => Ok(None),
    }
}
