//! `src/app/libraries/preferences.ts`: the stored library preferences (`pairdraw:library-preferences`).

use crate::LibraryError;
use crate::store::SharedStore;
use crate::util::{js_json_parse, js_json_stringify, object, own, string_value};
use js_value::{JsObject, JsValue};

pub const PREFERENCES_KEY: &str = "pairdraw:library-preferences";
pub const DEFAULT_CATALOG_SOURCE: &str = "local";

/// `LibraryCatalogSource`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogSource {
    Local,
    Storage,
}

impl CatalogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Storage => "storage",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "local" => Some(Self::Local),
            "storage" => Some(Self::Storage),
            _ => None,
        }
    }
}

fn default_preferences() -> JsValue {
    object(vec![
        ("catalogSource", string_value(DEFAULT_CATALOG_SOURCE)),
        ("priorities", JsValue::Object(JsObject::new())),
    ])
}

fn read_preferences(store: &SharedStore) -> JsValue {
    let raw = store.borrow().get(PREFERENCES_KEY);
    match raw.as_deref().and_then(js_json_parse) {
        Some(JsValue::Object(_)) => raw
            .as_deref()
            .and_then(js_json_parse)
            .unwrap_or_else(default_preferences),
        _ => default_preferences(),
    }
}

fn write_preferences(store: &SharedStore, value: &JsValue) {
    store
        .borrow_mut()
        .set(PREFERENCES_KEY, js_json_stringify(value));
}

/// `readLibraryCatalogSource()`.
pub fn read_library_catalog_source(store: &SharedStore) -> CatalogSource {
    let preferences = read_preferences(store);
    own(&preferences, "catalogSource")
        .and_then(|value| crate::util::as_str(&value))
        .and_then(|value| CatalogSource::parse(&value))
        .unwrap_or(CatalogSource::Local)
}

/// `writeLibraryCatalogSource(source)`.
pub fn write_library_catalog_source(store: &SharedStore, source: CatalogSource) {
    let current = read_preferences(store);
    let priorities =
        own(&current, "priorities").unwrap_or_else(|| JsValue::Object(JsObject::new()));
    let next = object(vec![
        ("catalogSource", string_value(source.as_str())),
        ("priorities", priorities),
    ]);
    write_preferences(store, &next);
}

/// `readLibraryPriority(libraryId)`.
pub fn read_library_priority(store: &SharedStore, library_id: &str) -> f64 {
    let preferences = read_preferences(store);
    let Some(priorities) = own(&preferences, "priorities") else {
        return 0.0;
    };
    let Some(value) = own(&priorities, library_id) else {
        return 0.0;
    };
    match value {
        JsValue::Number(number) if number.is_finite() => number,
        _ => 0.0,
    }
}

/// `writeLibraryPriority(libraryId, priority)`.
pub fn write_library_priority(
    store: &SharedStore,
    library_id: &str,
    priority: f64,
) -> Result<(), LibraryError> {
    if !priority.is_finite() {
        return Err(LibraryError::Builtin {
            class: "TypeError",
            message: "Library priority must be finite".into(),
        });
    }
    let current = read_preferences(store);
    let mut priorities = match own(&current, "priorities") {
        Some(JsValue::Object(entries)) => entries,
        _ => JsObject::new(),
    };
    priorities.insert(library_id, JsValue::Number(priority));
    let next = object(vec![
        (
            "catalogSource",
            own(&current, "catalogSource").unwrap_or_else(|| string_value(DEFAULT_CATALOG_SOURCE)),
        ),
        ("priorities", JsValue::Object(priorities)),
    ]);
    write_preferences(store, &next);
    Ok(())
}
