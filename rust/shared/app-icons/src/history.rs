//! `src/app/editor/icons/history.ts`: the icons picked last and the set searched last, stored in
//! local storage.

use serde_json::Value;

/// The most recent icons kept (`MAX_RECENT_ICONS`, history.ts:7).
pub const MAX_RECENT_ICONS: usize = 24;
pub const RECENT_ICONS_STORAGE_KEY: &str = "pairdraw:recent-icons";
pub const ICON_SET_STORAGE_KEY: &str = "pairdraw:icon-set";

fn is_word(unit: u16) -> bool {
    matches!(unit, 0x61..=0x7a | 0x30..=0x39)
}

/// `[a-z0-9]+` runs joined by single separators from `seps` (`ICON_NAME`, scene-graph schema.ts:7).
fn is_joined(part: &[u16], seps: &[u8]) -> bool {
    let mut previous_word = false;
    for unit in part {
        if is_word(*unit) {
            previous_word = true;
        } else if seps.iter().any(|s| u16::from(*s) == *unit) && previous_word {
            previous_word = false;
        } else {
            return false;
        }
    }
    previous_word
}

/// Whether `name` matches `ICON_NAME`: `prefix:name`.
pub fn is_icon_name(name: &str) -> bool {
    let units: Vec<u16> = name.encode_utf16().collect();
    let Some(colon) = units.iter().position(|unit| *unit == u16::from(b':')) else {
        return false;
    };
    is_joined(&units[..colon], b"-") && is_joined(&units[colon + 1..], b"-_.")
}

/// The stored recent icons (`recentIconsSchema`): JSON list of valid icon names; anything else
/// reads as none.
pub fn parse_recent_icons(raw: &str) -> Vec<String> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut names = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(name) = item else {
            return Vec::new();
        };
        if !is_icon_name(&name) {
            return Vec::new();
        }
        names.push(name);
    }
    names
}

/// `JSON.stringify(names)` for storage.
pub fn serialize_recent_icons(names: &[String]) -> String {
    serde_json::to_string(names).unwrap_or_else(|_| "[]".to_owned())
}

/// The icons picked last, newest first, and the set the picker searched last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IconHistory {
    pub recent: Vec<String>,
    /// Empty for every set, as `lastIconSet` stores ''.
    pub last_set: String,
}

impl IconHistory {
    /// Reads both local-storage values; unreadable recent icons read as none.
    pub fn from_storage(recent_raw: Option<&str>, set_raw: Option<&str>) -> Self {
        Self {
            recent: recent_raw.map(parse_recent_icons).unwrap_or_default(),
            last_set: set_raw.unwrap_or_default().to_owned(),
        }
    }

    /// The value to write under [`RECENT_ICONS_STORAGE_KEY`].
    pub fn recent_json(&self) -> String {
        serialize_recent_icons(&self.recent)
    }

    /// The value to write under [`ICON_SET_STORAGE_KEY`].
    pub fn last_set_value(&self) -> String {
        self.last_set.clone()
    }

    /// `rememberIcon(name)`: puts `name` first among the recent icons.
    pub fn remember(&mut self, name: &str) {
        let mut next: Vec<String> = Vec::with_capacity(self.recent.len() + 1);
        next.push(name.to_owned());
        for existing in &self.recent {
            if existing != name {
                next.push(existing.clone());
            }
        }
        next.truncate(MAX_RECENT_ICONS);
        self.recent = next;
    }

    /// The set chosen in the picker, by prefix; `None` is every set (stored as '').
    pub fn set_last_set(&mut self, prefix: Option<&str>) {
        self.last_set = prefix.unwrap_or_default().to_owned();
    }

    /// `lastIconSet.value || null`: the prefix to open on, or `None` for every set.
    pub fn remembered_set(&self) -> Option<&str> {
        if self.last_set.is_empty() {
            None
        } else {
            Some(&self.last_set)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_keys_and_limits_match_the_app() {
        assert_eq!(RECENT_ICONS_STORAGE_KEY, "pairdraw:recent-icons");
        assert_eq!(ICON_SET_STORAGE_KEY, "pairdraw:icon-set");
        assert_eq!(MAX_RECENT_ICONS, 24);
    }

    #[test]
    fn unreadable_recent_icons_read_as_none() {
        assert_eq!(parse_recent_icons("not json"), Vec::<String>::new());
        assert_eq!(parse_recent_icons("[\"nope\"]"), Vec::<String>::new());
        assert_eq!(parse_recent_icons("[1]"), Vec::<String>::new());
        assert_eq!(
            parse_recent_icons("[\"lucide:home\",\"mdi:star-2\"]"),
            vec!["lucide:home".to_owned(), "mdi:star-2".to_owned()]
        );
        let history = IconHistory::from_storage(Some("bad"), Some("lucide"));
        assert!(history.recent.is_empty());
        assert_eq!(history.remembered_set(), Some("lucide"));
        assert_eq!(
            IconHistory::from_storage(None, Some("")).remembered_set(),
            None
        );
    }

    #[test]
    fn remember_puts_the_name_first_once_and_keeps_24() {
        let mut history = IconHistory::default();
        history.remember("lucide:home");
        history.remember("mdi:star");
        history.remember("lucide:home");
        assert_eq!(
            history.recent,
            vec!["lucide:home".to_owned(), "mdi:star".to_owned()]
        );
        for index in 0..30 {
            history.remember(&format!("set:i{index}"));
        }
        assert_eq!(history.recent.len(), MAX_RECENT_ICONS);
        assert_eq!(history.recent[0], "set:i29");
    }
}
