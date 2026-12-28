//! The storage of a Chromium profile (`EBWebView\Default` of WebView2). Both `localStorage` and
//! IndexedDB lie in LevelDB databases, large binary values beside them in files of their own.

mod blink;
mod cursor;
mod idb;
mod leveldb;
mod local_storage;
mod v8;

pub use idb::records;
pub use local_storage::local_storage;

use crate::ReadError;

fn error<T>(message: impl Into<String>) -> Result<T, ReadError> {
    Err(ReadError(message.into()))
}
