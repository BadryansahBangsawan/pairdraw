//! Saved tab session (`src/app/tabs/session.ts`).

use serde_json::{Map, Value};

pub const SESSION_STORAGE_KEY: &str = "pairdraw:session-tabs";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionTab {
    pub path: String,
    pub page_id: Option<String>,
    pub notified: Option<bool>,
}

impl SessionTab {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("path".into(), Value::String(self.path.clone()));
        if let Some(page_id) = &self.page_id {
            map.insert("pageId".into(), Value::String(page_id.clone()));
        }
        if let Some(notified) = self.notified {
            map.insert("notified".into(), Value::Bool(notified));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSession {
    pub tabs: Vec<SessionTab>,
    pub active_index: usize,
}

impl SavedSession {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "tabs".into(),
            Value::Array(self.tabs.iter().map(SessionTab::to_json).collect()),
        );
        map.insert(
            "activeIndex".into(),
            Value::Number(u64::try_from(self.active_index).unwrap_or(u64::MAX).into()),
        );
        Value::Object(map)
    }
}

/// The files and page each showed, in tab order; only document tabs with a file path.
pub fn session_of_tabs(
    tabs: &[(&str, &str, Option<&str>, Option<&str>)],
    active_tab_id: &str,
) -> SavedSession {
    let mut entries = Vec::new();
    let mut active_index: Option<usize> = None;
    for (id, kind, path, page_id) in tabs {
        if *kind != "document" {
            continue;
        }
        let Some(path) = path.filter(|path| !path.is_empty()) else {
            continue;
        };
        if *id == active_tab_id && active_index.is_none() {
            active_index = Some(entries.len());
        }
        entries.push(SessionTab {
            path: (*path).to_owned(),
            page_id: page_id.map(str::to_owned),
            notified: None,
        });
    }
    SavedSession {
        tabs: entries,
        active_index: active_index.unwrap_or(0),
    }
}

/// `rememberSessionTabs`: keeps preserved tabs whose path is not open now.
pub fn remember_session_tabs(
    tabs: &[(&str, &str, Option<&str>, Option<&str>)],
    active_tab_id: &str,
    preserved: &[SessionTab],
) -> SavedSession {
    let current = session_of_tabs(tabs, active_tab_id);
    if preserved.is_empty() {
        return current;
    }
    let mut next_tabs = current.tabs.clone();
    next_tabs.extend(
        preserved
            .iter()
            .filter(|entry| !current.tabs.iter().any(|open| open.path == entry.path))
            .cloned(),
    );
    SavedSession {
        tabs: next_tabs,
        active_index: current.active_index,
    }
}

/// `readStoredSession`: null when invalid; unknown keys are dropped.
pub fn read_stored_session(raw: &str) -> Option<SavedSession> {
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(raw) else {
        return None;
    };
    let Value::Array(tabs_value) = object.get("tabs")? else {
        return None;
    };
    let active_value = object.get("activeIndex")?;
    let active_number = active_value.as_f64()?;
    if !active_number.is_finite() || active_number < 0.0 {
        // `Math.max(activeIndex, 0)` accepts negatives and non-integers; keep the clamped value.
    }
    let active_index = if active_number > 0.0 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped non-negative index"
        )]
        let index = active_number as usize;
        index
    } else {
        0
    };
    let mut tabs = Vec::new();
    for entry in tabs_value {
        let Value::Object(entry) = entry else {
            return None;
        };
        let path = entry.get("path")?.as_str()?.to_owned();
        let page_id = match entry.get("pageId") {
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => return None,
            None => None,
        };
        let notified = match entry.get("notified") {
            Some(Value::Bool(value)) => Some(*value),
            Some(_) => return None,
            None => None,
        };
        tabs.push(SessionTab {
            path,
            page_id,
            notified,
        });
    }
    Some(SavedSession { tabs, active_index })
}

/// `withHomePinned`: Home stands first; existing Home is reused; otherwise `create_home` adds one.
pub fn with_home_pinned<K: Clone>(
    tabs: Vec<(String, K, bool)>,
    create_home: impl FnOnce() -> (String, K, bool),
) -> Vec<(String, K, bool)> {
    if tabs.first().is_some_and(|(_, _, is_home)| *is_home) {
        return tabs;
    }
    if let Some(at) = tabs.iter().position(|(_, _, is_home)| *is_home) {
        let mut pinned = Vec::with_capacity(tabs.len());
        let home = tabs[at].clone();
        pinned.push(home);
        pinned.extend(
            tabs.into_iter().enumerate().filter_map(
                |(index, tab)| {
                    if index == at { None } else { Some(tab) }
                },
            ),
        );
        return pinned;
    }
    let mut pinned = Vec::with_capacity(tabs.len() + 1);
    pinned.push(create_home());
    pinned.extend(tabs);
    pinned
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_of_tabs_keeps_only_document_files() {
        let tabs = [
            ("t1", "document", Some("/a.fig"), Some("0:1")),
            ("h", "home", None, None),
            ("t2", "document", None, Some("0:2")),
            ("t3", "document", Some("/c.fig"), Some("0:5")),
        ];
        let session = session_of_tabs(&tabs, "t3");
        assert_eq!(
            session.to_json(),
            json!({
                "tabs": [{"path": "/a.fig", "pageId": "0:1"}, {"path": "/c.fig", "pageId": "0:5"}],
                "activeIndex": 1
            })
        );
        let session = session_of_tabs(&tabs, "h");
        assert_eq!(session.active_index, 0);
    }

    #[test]
    fn reads_stored_session() {
        let session = read_stored_session(
            r#"{"tabs":[{"path":"/a.fig","pageId":"0:1","notified":true,"extra":1}],"activeIndex":2,"extra":1}"#,
        )
        .expect("valid");
        assert_eq!(
            session.to_json(),
            json!({"tabs":[{"path":"/a.fig","pageId":"0:1","notified":true}],"activeIndex":2})
        );
        assert!(read_stored_session("nope").is_none());
        assert!(read_stored_session(r#"{"tabs":[],"activeIndex":"x"}"#).is_none());
    }

    #[test]
    fn pins_home_first() {
        let tabs = vec![
            ("t1".to_owned(), "document", false),
            ("h".to_owned(), "home", true),
        ];
        let pinned = with_home_pinned(tabs, || ("new".to_owned(), "home", true));
        assert_eq!(pinned[0].0, "h");
        assert_eq!(pinned.len(), 2);
        let tabs = vec![("t1".to_owned(), "document", false)];
        let pinned = with_home_pinned(tabs, || ("new".to_owned(), "home", true));
        assert_eq!(pinned[0].0, "new");
        let tabs = vec![("h".to_owned(), "home", true)];
        let pinned = with_home_pinned(tabs, || ("new".to_owned(), "home", true));
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].0, "h");
    }
}
