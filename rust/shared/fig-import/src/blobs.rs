//! The blob table of an archive: outlines and vector networks that records name by index.

use std::cell::RefCell;

use serde_json::{Value, json};

/// `blobs` of `parseFigBuffer`. The bytes stay bytes: as the marker values that the converters
/// read, each byte takes 72, so only the blobs of the record at hand are written out.
pub struct Blobs {
    bytes: Vec<Vec<u8>>,
    /// The table as the converters read it: `null` where a blob is not written out.
    table: RefCell<Value>,
}

impl Default for Blobs {
    fn default() -> Blobs {
        Blobs::from(Value::Array(Vec::new()))
    }
}

impl From<Vec<Vec<u8>>> for Blobs {
    fn from(bytes: Vec<Vec<u8>>) -> Blobs {
        Blobs {
            table: RefCell::new(Value::Array(vec![Value::Null; bytes.len()])),
            bytes,
        }
    }
}

/// A table that is all written out already, `{"$bytes": [..]}` each.
impl From<Value> for Blobs {
    fn from(table: Value) -> Blobs {
        Blobs {
            bytes: Vec::new(),
            table: RefCell::new(table),
        }
    }
}

/// The blobs a record names, wherever in it.
fn named(value: &Value, found: &mut Vec<usize>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| named(item, found)),
        Value::Object(fields) => {
            for (key, value) in fields {
                match value.as_f64() {
                    Some(index) if key.ends_with("Blob") => found.push(index as usize),
                    _ => named(value, found),
                }
            }
        }
        _ => {}
    }
}

impl Blobs {
    pub fn len(&self) -> usize {
        self.table.borrow().as_array().map_or(0, Vec::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Calls `read` with the table, in which the blobs that `record` names are written out.
    pub fn with<R>(&self, record: &Value, read: impl FnOnce(&Value) -> R) -> R {
        let mut found = Vec::new();
        if !self.bytes.is_empty() {
            named(record, &mut found);
        }
        let put = |make: &dyn Fn(&[u8]) -> Value| {
            let mut table = self.table.borrow_mut();
            for &at in &found {
                if let (Some(slot), Some(bytes)) = (table.get_mut(at), self.bytes.get(at)) {
                    *slot = make(bytes);
                }
            }
        };
        put(&|bytes| json!({ "$bytes": bytes }));
        let result = read(&self.table.borrow());
        put(&|_| Value::Null);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_the_blobs_it_names_and_no_others() {
        let blobs = Blobs::from(vec![vec![1, 2], vec![3], vec![4]]);
        let record = json!({
            "vectorData": { "vectorNetworkBlob": 2 },
            "fillGeometry": [{ "commandsBlob": 0 }, { "commandsBlob": 9 }],
        });
        let read = |record: &Value| blobs.with(record, Value::clone);
        let all = json!([{ "$bytes": [1, 2] }, null, { "$bytes": [4] }]);
        assert_eq!(read(&record), all);
        assert_eq!(read(&json!({})), json!([null, null, null]));
        assert_eq!(blobs.len(), 3);
        // A table that came written out is read as it is.
        let written = Blobs::from(all.clone());
        assert_eq!(written.with(&json!({}), Value::clone), all);
    }
}
