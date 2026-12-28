//! The blob table of an archive: outlines and vector networks that records name by index.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use crate::workers;

/// `blobs` of `parseFigBuffer`. The bytes stay bytes: as the marker values that the converters
/// read, each byte takes 72, so only the blobs of the record at hand are written out.
#[derive(Clone)]
pub struct Blobs(Arc<Kept>);

enum Kept {
    Bytes {
        bytes: Vec<Vec<u8>>,
        /// Tables as the converters read them, `null` where a blob is not written out: one for each record that is
        /// read at the same time.
        tables: Mutex<Vec<Value>>,
    },
    Written(Value),
}

impl Default for Blobs {
    fn default() -> Blobs {
        Blobs::from(Value::Array(Vec::new()))
    }
}

impl From<Vec<Vec<u8>>> for Blobs {
    fn from(bytes: Vec<Vec<u8>>) -> Blobs {
        Blobs(Arc::new(Kept::Bytes {
            bytes,
            tables: Mutex::default(),
        }))
    }
}

/// A table that is all written out already, `{"$bytes": [..]}` each.
impl From<Value> for Blobs {
    fn from(table: Value) -> Blobs {
        Blobs(Arc::new(Kept::Written(table)))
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
        match &*self.0 {
            Kept::Bytes { bytes, .. } => bytes.len(),
            Kept::Written(table) => table.as_array().map_or(0, Vec::len),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Calls `read` with the table, in which the blobs that `record` names are written out.
    pub fn with<R>(&self, record: &Value, read: impl FnOnce(&Value) -> R) -> R {
        let (bytes, tables) = match &*self.0 {
            Kept::Bytes { bytes, tables } => (bytes, tables),
            Kept::Written(table) => return read(table),
        };
        let mut found = Vec::new();
        named(record, &mut found);
        let spare = tables.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let mut table = spare.unwrap_or_else(|| Value::Array(vec![Value::Null; bytes.len()]));
        let put = |table: &mut Value, make: &dyn Fn(&[u8]) -> Value| {
            for &at in &found {
                if let (Some(slot), Some(bytes)) = (table.get_mut(at), bytes.get(at)) {
                    *slot = make(bytes);
                }
            }
        };
        put(&mut table, &|bytes| json!({ "$bytes": bytes }));
        let result = read(&table);
        put(&mut table, &|_| Value::Null);
        tables
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(table);
        result
    }

    /// What `make` makes of each item with this table, in the order of the items, on several
    /// threads.
    pub fn make_all<I: Send + 'static, T: Send + 'static>(
        &self,
        items: Vec<I>,
        make: impl Fn(I, &Blobs) -> T + Send + Sync + 'static,
    ) -> Vec<T> {
        let count = items.len();
        let part = count.div_ceil(4 * workers::count()).max(4);
        if count <= part {
            return items.into_iter().map(|item| make(item, self)).collect();
        }
        let make = Arc::new(make);
        let (done, news) = channel();
        let mut items = items.into_iter();
        let mut jobs: Vec<workers::Job> = Vec::new();
        for at in 0..count.div_ceil(part) {
            let mine: Vec<I> = items.by_ref().take(part).collect();
            let (blobs, make, done) = (self.clone(), Arc::clone(&make), done.clone());
            jobs.push(Box::new(move || {
                let made: Vec<T> = mine.into_iter().map(|item| make(item, &blobs)).collect();
                let _ = done.send((at, made));
            }));
        }
        drop(done);
        workers::run(jobs);
        let mut parts: Vec<(usize, Vec<T>)> = news.into_iter().collect();
        parts.sort_by_key(|(at, _)| *at);
        let made: Vec<T> = parts.into_iter().flat_map(|(_, part)| part).collect();
        assert_eq!(made.len(), count, "a thread that worked on records ended");
        made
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

    #[test]
    fn many_records_are_read_as_one_after_the_other() {
        let blobs = Blobs::from((0..500).map(|at| vec![at as u8; 3]).collect::<Vec<_>>());
        let records: Vec<Value> = (0..500)
            .map(|at| json!({ "at": at, "commandsBlob": at }))
            .collect();
        let read = |record: &Value, table: &Value| {
            let at = record["at"].as_u64().expect("a number") as usize;
            assert_eq!(
                table
                    .as_array()
                    .expect("a table")
                    .iter()
                    .filter(|one| !one.is_null())
                    .count(),
                1
            );
            (at, table[at].clone())
        };
        let alone: Vec<_> = records
            .iter()
            .map(|one| blobs.with(one, |table| read(one, table)))
            .collect();
        let make = move |record: Value, blobs: &Blobs| {
            let table = |table: &Value| read(&record, table);
            blobs.with(&record, table)
        };
        for _ in 0..20 {
            assert_eq!(blobs.make_all(records.clone(), make), alone);
        }
        assert!(blobs.make_all(Vec::new(), make).is_empty());
    }
}
