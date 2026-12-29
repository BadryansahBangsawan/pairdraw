//! A value of the structured clone algorithm, as far as the app stored it.

use std::path::PathBuf;

/// What an object store holds under a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    /// Milliseconds since 1970.
    Date(f64),
    Array(Vec<Value>),
    /// In the order the page set them.
    Object(Vec<(String, Value)>),
    /// A `Blob`, an `ArrayBuffer` or the bytes a typed array shows.
    Bytes(Bytes),
    /// A `Map`, in the order the page set its entries.
    Map(Vec<(Value, Value)>),
}

/// The bytes of a binary value. A `Blob` is a file of its own where the engine keeps it in one, so that
/// a large document is not in memory until it is copied. Chromium's SQLite databases hold blobs too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bytes {
    Inline(Vec<u8>),
    /// The file that holds them, and how many of its bytes belong to the value.
    File {
        path: PathBuf,
        length: u64,
    },
}

impl Value {
    /// The member `name` of an object.
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => members
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }
}
