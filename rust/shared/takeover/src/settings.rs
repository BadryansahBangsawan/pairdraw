//! Earlier settings over the person's own.

use std::collections::BTreeMap;

use app_documents::preferences::{
    APP_THEMES, AVAILABLE_LOCALES, DEFAULT_THEME, LOCALE_STORAGE_KEY, STORAGE_KEY,
    THEME_STORAGE_KEY,
};
use app_documents::recent::{RECENT_DOCUMENTS_STORAGE_KEY, resolve_recent_files_limit};
use app_documents::session::{SESSION_STORAGE_KEY, read_stored_session};
use app_documents::{
    RecentDocument, default_app_preferences, read_stored_app_preferences,
    read_stored_recent_documents,
};
use serde_json::Value;

use crate::Settings;

/// What this app holds now.
pub struct Own<'a> {
    pub values: &'a BTreeMap<String, String>,
    /// The interface's language while the person chose none.
    pub unchosen_locale: &'a str,
}

/// The entries to store so that `earlier` fills what the person left as it was. The app stores its
/// preferences, theme and language together, so one that has its first value counts as left.
pub fn merge(own: &Own<'_>, earlier: &[(String, String)]) -> Settings {
    let own_value = |key: &str| own.values.get(key).map(String::as_str);
    let find = |key: &str| {
        earlier
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    let mut changes = Settings::new();
    let mut change = |key: &str, value: String| {
        if own_value(key) != Some(value.as_str()) {
            changes.push((key.to_owned(), value));
        }
    };

    let mut preferences = own_value(STORAGE_KEY).map(read_stored_app_preferences);
    if let Some(earlier) = find(STORAGE_KEY).map(read_stored_app_preferences) {
        let merged = match &preferences {
            Some(own) => fill(own, &earlier, &default_app_preferences()),
            None => earlier,
        };
        change(STORAGE_KEY, merged.to_string());
        preferences = Some(merged);
    }
    for (key, first, valid) in [
        (THEME_STORAGE_KEY, DEFAULT_THEME, &APP_THEMES[..]),
        (LOCALE_STORAGE_KEY, own.unchosen_locale, &AVAILABLE_LOCALES),
    ] {
        if let Some(value) = find(key).filter(|value| valid.contains(value))
            && own_value(key).is_none_or(|own| own == first)
        {
            change(key, value.to_owned());
        }
    }
    if let Some(earlier) = find(RECENT_DOCUMENTS_STORAGE_KEY) {
        let own = own_value(RECENT_DOCUMENTS_STORAGE_KEY)
            .map(read_stored_recent_documents)
            .unwrap_or_default();
        let limit = resolve_recent_files_limit(
            preferences
                .as_ref()
                .and_then(|preferences| preferences.get("files")?.get("recentLimit")),
        );
        let limit = usize::try_from(limit).unwrap_or_default();
        let merged = recents(own, read_stored_recent_documents(earlier), limit);
        if !merged.is_empty() {
            let value = Value::Array(merged.iter().map(RecentDocument::to_json).collect());
            change(RECENT_DOCUMENTS_STORAGE_KEY, value.to_string());
        }
    }
    for (key, value) in earlier {
        let special = [
            STORAGE_KEY,
            THEME_STORAGE_KEY,
            LOCALE_STORAGE_KEY,
            RECENT_DOCUMENTS_STORAGE_KEY,
        ];
        // The app writes its list of open files as it starts: an empty one is nothing of the person's.
        let left = own_value(key).is_none_or(|own| {
            key == SESSION_STORAGE_KEY
                && read_stored_session(own).is_some_and(|own| own.tabs.is_empty())
        });
        if !special.contains(&key.as_str()) && left {
            change(key, value.clone());
        }
    }
    changes
}

/// `own` where it differs from `first`, `earlier` elsewhere.
fn fill(own: &Value, earlier: &Value, first: &Value) -> Value {
    let (Value::Object(own_fields), Value::Object(earlier_fields)) = (own, earlier) else {
        return if own == first { earlier } else { own }.clone();
    };
    let mut merged = own_fields.clone();
    for (key, value) in earlier_fields {
        let first = first.get(key).unwrap_or(&Value::Null);
        let value = match own_fields.get(key) {
            None => value.clone(),
            // One choice each, although of several fields.
            Some(own) if matches!(key.as_str(), "accent" | "toolbar") => {
                if own == first { value } else { own }.clone()
            }
            Some(own) => fill(own, value, first),
        };
        merged.insert(key.clone(), value);
    }
    Value::Object(merged)
}

/// All of the person's own, and earlier files as far as the list goes, the last used first. A
/// document in a cloud storage cannot be opened here and would only take the place of a file.
fn recents(
    own: Vec<RecentDocument>,
    earlier: Vec<RecentDocument>,
    limit: usize,
) -> Vec<RecentDocument> {
    let mut merged = own;
    for document in earlier {
        if merged.len() >= limit {
            break;
        }
        let new = merged.iter().all(|kept| kept.id() != document.id());
        if new && document.path().is_some() {
            merged.push(document);
        }
    }
    merged.sort_by(|left, right| right.updated_at().cmp(left.updated_at()));
    merged
}
