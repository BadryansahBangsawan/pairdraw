//! The native app's `localStorage`: the string keys the Vue app keeps in the webview's storage
//! (`pairdraw:preferences:v1`, `pairdraw:theme`, `pairdraw:locale`, `pairdraw:recent-documents`,
//! `pairdraw:home-files-sort`, `pairdraw:home-files-view`), kept in one JSON object file in the
//! app data folder (`desktop_services::app_data_dir`).

use std::path::PathBuf;

use serde_json::{Map, Value};

/// A string key-value store, backed by a file or held in memory (headless runs and tests).
pub struct LocalStorage {
    path: Option<PathBuf>,
    values: Map<String, Value>,
}

impl LocalStorage {
    /// An empty store that is never written to disk.
    pub fn memory() -> Self {
        Self {
            path: None,
            values: Map::new(),
        }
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
        Self {
            path: Some(path),
            values,
        }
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
        self.values
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `localStorage.setItem(key, value)`; the file is rewritten at once.
    pub fn set(&mut self, key: &str, value: &str) {
        self.values
            .insert(key.to_owned(), Value::String(value.to_owned()));
        self.flush();
    }

    /// `localStorage.removeItem(key)`.
    pub fn remove(&mut self, key: &str) {
        if self.values.remove(key).is_some() {
            self.flush();
        }
    }

    /// All stored keys in iteration order.
    pub fn keys(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    fn flush(&self) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&Value::Object(self.values.clone())) else {
            return;
        };
        // Write beside the file, then rename over it, so a crash never leaves half a file.
        let temporary = path.with_extension("json.tmp");
        let written =
            std::fs::write(&temporary, &bytes).and_then(|()| std::fs::rename(&temporary, path));
        if let Err(error) = written {
            eprintln!("Could not save settings: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
