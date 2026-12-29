//! The storage of a Chromium profile (`EBWebView\Default` of WebView2). Both `localStorage` and
//! IndexedDB lie in LevelDB databases, large binary values beside them in files of their own.
//!
//! Chromium has SQLite stores for both too, off unless an experiment turns them on
//! (`kDomStorageSqlite…`, `kIdbSqlite…`), which may also move what is in LevelDB there. With the
//! experiment over it keeps using them where they are. Each store decides for itself which of the two
//! it uses, so `local_storage` and `idb` do.

mod blink;
mod cursor;
mod idb;
mod leveldb;
mod local_storage;
mod sqlite;
mod v8;

pub use idb::records;
pub use local_storage::local_storage;

use crate::ReadError;

fn error<T>(message: impl Into<String>) -> Result<T, ReadError> {
    Err(ReadError(message.into()))
}
