//! JS string conversions shared by the diff modules.

use scene_graph::types::JsString;

/// A Rust string from JavaScript text.
#[must_use]
pub fn js_text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

/// JavaScript text from a Rust string.
#[must_use]
pub fn js_string(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}
