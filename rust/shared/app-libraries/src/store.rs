//! The injectable key/value string seam (as `app-documents` reads stored preferences as strings)
//! and the clock seam the catalogs and the service use for `publishedAt`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A key/value string store: `localStorage` for preferences, and the revision cache of
/// `LocalLibraryCatalog` in the native app.
pub trait StringStore {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: String);
    fn remove(&mut self, key: &str);
    /// Every key, in the store's own order (`IndexedDB` `getAll` returns key order).
    fn keys(&self) -> Vec<String>;
}

/// A shared [StringStore], as the preferences and a local catalog in one service share it.
pub type SharedStore = Rc<RefCell<dyn StringStore>>;

/// An in-memory [StringStore], keyed in UTF-8 byte order (the same as UTF-16 for ASCII ids).
#[derive(Default)]
pub struct MemoryStringStore {
    entries: BTreeMap<String, String>,
}

impl MemoryStringStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// A shared handle to a fresh store.
    pub fn shared() -> SharedStore {
        Rc::new(RefCell::new(Self::new()))
    }
}

impl StringStore for MemoryStringStore {
    fn get(&self, key: &str) -> Option<String> {
        self.entries.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: String) {
        self.entries.insert(key.to_owned(), value);
    }

    fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }

    fn keys(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

/// The published-at clock: a real clock unless a fixed timestamp is given (the parity driver
/// pins it to the TS recording's `Date`).
#[derive(Clone, Debug, Default)]
pub struct Clock {
    pub fixed: Option<String>,
}

impl Clock {
    pub fn real() -> Self {
        Self::default()
    }

    pub fn fixed(iso: &str) -> Self {
        Self {
            fixed: Some(iso.to_owned()),
        }
    }

    pub fn now_iso(&self) -> String {
        self.fixed
            .clone()
            .unwrap_or_else(core_library::util::now_iso)
    }
}
