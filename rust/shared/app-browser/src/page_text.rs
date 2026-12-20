//! The open page as text (`src/app/browser/page-text.ts` and `src/app/browser/node/*`).

use serde_json::Value;

/// The open page as text. `browser_page_text` returns a JSON string of `{url, title, text}`.
/// A string that is not JSON stays characters.
pub fn page_text_payload(value: &Value) -> Value {
    let Value::String(text) = value else {
        return value.clone();
    };
    match crate::js::parse_json(text) {
        Some(parsed) => parsed,
        None => value.clone(),
    }
}
