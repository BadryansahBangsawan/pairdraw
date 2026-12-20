//! What create and refresh read about the built-in window (`src/app/browser/node/session.ts`).
//!
//! Tests pass a fake. The desktop command reads the live session. A closed window and a
//! browser-tab build both stay in this shape, so the caller can refuse before it asks the window
//! for a picture.

use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserNodeSession {
    /// This build can open the window.
    pub desktop: bool,
    /// The window session is open.
    pub open: bool,
    /// The address the window is showing, or none when it has none.
    pub url: Option<String>,
    /// Toolbar preset id, such as `desktop` or `iphone-14`.
    pub preset: String,
}

impl BrowserNodeSession {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("desktop".into(), Value::Bool(self.desktop));
        map.insert("open".into(), Value::Bool(self.open));
        map.insert(
            "url".into(),
            self.url
                .as_ref()
                .map_or(Value::Null, |url| Value::String(url.clone())),
        );
        map.insert("preset".into(), Value::String(self.preset.clone()));
        Value::Object(map)
    }
}

/// A picture of the open page. The address is read after the picture returns, with the pixels.
pub trait BrowserNodeActions {
    fn screenshot(&mut self) -> Result<Vec<u8>, String>;
    fn captured_address(&mut self) -> Option<String>;
}

/// The page-load wait a refresh arms before it moves the window. `begin` is called in the same
/// turn the navigation was requested: a report that arrived earlier is the previous page.
pub trait BrowserNodeLoadWait {
    /// Resolves once the page-report listener is attached.
    fn armed(&mut self) -> Result<(), String>;
    fn begin(&mut self);
    /// Resolves with the address the page finished on. Rejects when the deadline passes.
    fn done(&mut self) -> Result<String, String>;
    /// Drops the listener and the deadline. A later report does nothing.
    fn cancel(&mut self);
}

/// A refresh may also move the window that is already open. It never opens a closed one.
pub trait BrowserNodeRefreshActions<'a>: BrowserNodeActions {
    fn navigate(&mut self, url: &str) -> Result<(), String>;
    fn wait_for_load(&mut self) -> Result<Box<dyn BrowserNodeLoadWait + 'a>, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserNodeOutcome {
    Ok { id: String },
    Err { error: String },
}

impl BrowserNodeOutcome {
    pub fn ok(id: impl Into<String>) -> Self {
        Self::Ok { id: id.into() }
    }
    pub fn error(error: impl Into<String>) -> Self {
        Self::Err {
            error: error.into(),
        }
    }
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        match self {
            Self::Ok { id } => {
                map.insert("ok".into(), Value::Bool(true));
                map.insert("id".into(), Value::String(id.clone()));
            }
            Self::Err { error } => {
                map.insert("ok".into(), Value::Bool(false));
                map.insert("error".into(), Value::String(error.clone()));
            }
        }
        Value::Object(map)
    }
}
