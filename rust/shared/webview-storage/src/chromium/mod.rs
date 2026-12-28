//! The storage of a Chromium profile (`EBWebView\Default` of WebView2). Both `localStorage` and
//! IndexedDB lie in LevelDB databases, large binary values beside them in files of their own.
//!
//! Chromium 162 has SQLite stores for both too, off unless an experiment turns them on
//! (`kDomStorageSqlite…`, `kIdbSqlite…`). They are not read, but recognised: a person whose data is
//! there must not be told that there is none.

mod blink;
mod cursor;
mod idb;
mod leveldb;
mod local_storage;
mod v8;

pub use idb::records;
pub use local_storage::local_storage;

use crate::ReadError;

const SQLITE: &str = "WebView2 keeps it in its newer SQLite format, which is not supported";

fn error<T>(message: impl Into<String>) -> Result<T, ReadError> {
    Err(ReadError(message.into()))
}
