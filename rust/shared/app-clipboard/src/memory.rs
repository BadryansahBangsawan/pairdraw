//! The last copy kept in memory (`src/app/editor/clipboard/memory.ts`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::html::figma_clipboard_payload;

/// `ClipboardPayload` (`packages/core/src/editor/clipboard/copy.ts:15`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardPayload<S = Value> {
    pub html: String,
    #[serde(default)]
    pub plain_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<S>,
}

impl<S> ClipboardPayload<S> {
    #[must_use]
    pub fn new(html: String, plain_text: String, snapshot: Option<S>) -> Self {
        Self {
            html,
            plain_text,
            snapshot,
        }
    }
}

/// What identifies a copy: its Base64 metadata and buffer. Browsers rewrite clipboard HTML when
/// reading it back, changing quotes and escaping, but leave the Base64 alone.
fn payload_key(html: &str) -> Option<String> {
    figma_clipboard_payload(html).map(|(meta, buffer)| format!("{meta}:{buffer}"))
}

/// The in-memory clipboard of `memory.ts`: the last payload copied (or HTML set), used when the
/// system clipboard cannot be read back.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipboardMemory<S = Value> {
    html: String,
    plain_text: String,
    snapshot: Option<S>,
}

impl<S> Default for ClipboardMemory<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> ClipboardMemory<S> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            html: String::new(),
            plain_text: String::new(),
            snapshot: None,
        }
    }

    #[must_use]
    pub fn html(&self) -> &str {
        &self.html
    }

    #[must_use]
    pub fn plain_text(&self) -> &str {
        &self.plain_text
    }

    #[must_use]
    pub fn snapshot(&self) -> Option<&S> {
        self.snapshot.as_ref()
    }

    /// The current payload, as `prepareCopy` returned it.
    #[must_use]
    pub fn payload(&self) -> ClipboardPayload<S>
    where
        S: Clone,
    {
        ClipboardPayload {
            html: self.html.clone(),
            plain_text: self.plain_text.clone(),
            snapshot: self.snapshot.clone(),
        }
    }

    /// `setInMemoryClipboardPayload(payload)`.
    pub fn set_payload(&mut self, payload: ClipboardPayload<S>) {
        self.html = payload.html;
        self.plain_text = payload.plain_text;
        self.snapshot = payload.snapshot;
    }

    /// `setInMemoryClipboardHTML(html, plainText = '')`.
    pub fn set_html(&mut self, html: String, plain_text: String) {
        self.html = html;
        self.plain_text = plain_text;
        self.snapshot = None;
    }

    /// `getInMemoryClipboardHTML(matchingPlainText?)`.
    #[must_use]
    pub fn get_html(&self, matching_plain_text: Option<&str>) -> String {
        if let Some(matching) = matching_plain_text
            && (self.plain_text.is_empty() || self.plain_text != matching)
        {
            return String::new();
        }
        self.html.clone()
    }

    /// `hasInMemoryClipboardHTML()`.
    #[must_use]
    pub fn has_html(&self) -> bool {
        !self.html.is_empty()
    }

    /// `clearInMemoryClipboardHTML()`.
    pub fn clear(&mut self) {
        self.html.clear();
        self.plain_text.clear();
        self.snapshot = None;
    }
}

impl<S: Clone> ClipboardMemory<S> {
    /// `matchingClipboardSnapshot(html)`: the snapshot of the last copy when `html` is that copy,
    /// however the clipboard rewrote it.
    #[must_use]
    pub fn matching_snapshot(&self, html: &str) -> Option<S> {
        let snapshot = self.snapshot.as_ref()?;
        if html.is_empty() {
            return None;
        }
        if html == self.html {
            return Some(snapshot.clone());
        }
        let key = payload_key(html)?;
        (payload_key(&self.html).as_deref() == Some(key.as_str())).then(|| snapshot.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_snapshots_by_html_and_payload() {
        let mut memory: ClipboardMemory<Value> = ClipboardMemory::new();
        assert_eq!(memory.matching_snapshot("x"), None);
        memory.set_payload(ClipboardPayload {
            html: "<!--(figmeta)M(/figmeta)--><!--(figma)B(/figma)-->".into(),
            plain_text: "Layers".into(),
            snapshot: Some(json!({"a": 1})),
        });
        assert_eq!(
            memory.matching_snapshot("<!--(figmeta)M(/figmeta)--><!--(figma)B(/figma)-->"),
            Some(json!({"a": 1}))
        );
        assert_eq!(
            memory
                .matching_snapshot("<div><!--(figmeta)M(/figmeta)--><!--(figma)B(/figma)--></div>"),
            Some(json!({"a": 1}))
        );
        assert_eq!(memory.matching_snapshot("other"), None);
        assert_eq!(memory.matching_snapshot(""), None);
    }

    #[test]
    fn reads_html_by_matching_plain_text() {
        let mut memory: ClipboardMemory<Value> = ClipboardMemory::new();
        memory.set_payload(ClipboardPayload::new("html".into(), "text".into(), None));
        assert_eq!(memory.get_html(None), "html");
        assert_eq!(memory.get_html(Some("text")), "html");
        assert_eq!(memory.get_html(Some("other")), "");
        memory.clear();
        assert!(!memory.has_html());
        memory.set_html("plain".into(), String::new());
        assert_eq!(memory.get_html(Some("anything")), "");
    }
}
