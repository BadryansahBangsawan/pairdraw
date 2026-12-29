//! The native app's `localStorage`: the string keys the Vue app keeps in the webview's storage
//! (`pairdraw:preferences:v1`, `pairdraw:theme`, `pairdraw:locale`, `pairdraw:recent-documents`,
//! `pairdraw:home-files-sort`, `pairdraw:home-files-view`), kept in one JSON object file in the
//! app data folder (`desktop_services::app_data_dir`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::{Map, Value};

/// A string key-value store, backed by a file or held in memory (headless runs and tests). A
/// clone is another handle on the same store, as every window of the app shares one
/// `localStorage`.
#[derive(Clone)]
pub struct LocalStorage(Rc<RefCell<Store>>);

struct Store {
    path: Option<PathBuf>,
    values: Map<String, Value>,
    /// Told after a value changed: the app's `storage` event for its other windows.
    changed: Option<Rc<dyn Fn()>>,
}

impl LocalStorage {
    /// An empty store that is never written to disk.
    pub fn memory() -> Self {
        Self::over(None, Map::new())
    }

    /// The store in `path`; a missing or unreadable file starts empty, as a new profile does.
    pub fn file(path: PathBuf) -> Self {
        let values = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .and_then(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default();
        Self::over(Some(path), values)
    }

    fn over(path: Option<PathBuf>, values: Map<String, Value>) -> Self {
        Self(Rc::new(RefCell::new(Store {
            path,
            values,
            changed: None,
        })))
    }

    /// Calls `changed` after every change, from whichever window made it. It runs inside the
    /// write, so it may only schedule work.
    pub fn on_change(&self, changed: Rc<dyn Fn()>) {
        self.0.borrow_mut().changed = Some(changed);
    }

    /// The app's store: `PAIRDRAW_DESKTOP_STORAGE` when set, else `local-storage.json` in the app
    /// data folder (`desktop_services::app_data_dir`).
    pub fn system() -> Self {
        if let Some(path) = std::env::var_os("PAIRDRAW_DESKTOP_STORAGE") {
            return Self::file(PathBuf::from(path));
        }
        match desktop_services::system_roots() {
            Ok(roots) => {
                Self::file(desktop_services::app_data_dir(&roots).join("local-storage.json"))
            }
            Err(_) => Self::memory(),
        }
    }

    /// `localStorage.getItem(key)`.
    pub fn get(&self, key: &str) -> Option<String> {
        self.0
            .borrow()
            .values
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `localStorage.setItem(key, value)`; the file is rewritten at once.
    pub fn set(&mut self, key: &str, value: &str) {
        let previous = self
            .0
            .borrow_mut()
            .values
            .insert(key.to_owned(), Value::String(value.to_owned()));
        self.0.borrow().flush();
        if previous.as_ref().and_then(Value::as_str) != Some(value) {
            self.notify();
        }
    }

    /// Stores all `values` in one write. When that fails none of them is stored.
    pub fn set_all(&mut self, values: Vec<(String, String)>) -> std::io::Result<()> {
        if values.is_empty() {
            return Ok(());
        }
        let before = {
            let mut store = self.0.borrow_mut();
            let mut next = store.values.clone();
            next.extend(
                values
                    .into_iter()
                    .map(|(key, value)| (key, Value::String(value))),
            );
            std::mem::replace(&mut store.values, next)
        };
        let written = self.0.borrow().write();
        if written.is_err() {
            self.0.borrow_mut().values = before;
            return written;
        }
        self.notify();
        Ok(())
    }

    /// `localStorage.removeItem(key)`.
    pub fn remove(&mut self, key: &str) {
        let removed = self.0.borrow_mut().values.remove(key).is_some();
        if removed {
            self.0.borrow().flush();
            self.notify();
        }
    }

    /// All stored keys in iteration order.
    pub fn keys(&self) -> Vec<String> {
        self.0.borrow().values.keys().cloned().collect()
    }

    fn notify(&self) {
        let changed = self.0.borrow().changed.clone();
        if let Some(changed) = changed {
            changed();
        }
    }
}

impl Store {
    fn flush(&self) {
        if let Err(error) = self.write() {
            eprintln!("Could not save settings: {error}");
        }
    }

    fn write(&self) -> std::io::Result<()> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let bytes = serde_json::to_vec_pretty(&self.values)?;
        // Write beside the file, then rename over it, so a crash never leaves half a file.
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, &bytes).and_then(|()| std::fs::rename(&temporary, path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_shares_the_store_and_a_change_is_told_once() {
        let mut store = LocalStorage::memory();
        let other = store.clone();
        let told = Rc::new(std::cell::Cell::new(0));
        let count = Rc::clone(&told);
        store.on_change(Rc::new(move || count.set(count.get() + 1)));
        store.set("pairdraw:theme", "light");
        store.set("pairdraw:theme", "light");
        assert_eq!(other.get("pairdraw:theme").as_deref(), Some("light"));
        assert_eq!(told.get(), 1);
    }

    #[test]
    fn many_values_are_stored_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("pairdraw-set-all-{}", std::process::id()));
        let path = dir.join("local-storage.json");
        let values = || vec![("a".to_owned(), "1".to_owned()), ("b".into(), "2".into())];
        let mut store = LocalStorage::file(path.clone());
        // A folder in the place of the file that is written first refuses the write.
        std::fs::create_dir_all(path.with_extension("json.tmp")).unwrap();
        assert!(store.set_all(values()).is_err());
        assert!(store.keys().is_empty());
        std::fs::remove_dir(path.with_extension("json.tmp")).unwrap();
        store.set_all(values()).unwrap();
        assert_eq!(LocalStorage::file(path).keys(), ["a", "b"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_store_keeps_values_between_opens() {
        let dir = std::env::temp_dir().join(format!("pairdraw-storage-{}", std::process::id()));
        let path = dir.join("local-storage.json");
        let _ = std::fs::remove_file(&path);
        {
            let mut store = LocalStorage::file(path.clone());
            assert_eq!(store.get("pairdraw:theme"), None);
            store.set("pairdraw:theme", "light");
            store.set("other", "x");
            store.remove("other");
        }
        let store = LocalStorage::file(path.clone());
        assert_eq!(store.get("pairdraw:theme").as_deref(), Some("light"));
        assert_eq!(store.get("other"), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
