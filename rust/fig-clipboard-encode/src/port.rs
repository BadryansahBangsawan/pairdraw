//! The Rust port of `packages/fig/src/clipboard/encode.ts`, on `rust/shared/fig-clipboard`.

#![forbid(unsafe_code)]

use js_value::JsValue;
use serde_json::Value;

fn js(value: &Value) -> Result<JsValue, String> {
    let text = serde_json::to_string(value).map_err(|error| error.to_string())?;
    js_value::from_marker_json(&text)
}

/// Port of `encodeFigmaClipboard` (`packages/fig/src/clipboard/encode.ts:9`).
pub fn encode_figma_clipboard(
    node_changes: Value,
    blobs: Value,
    paste_id: Value,
    asset_type: Value,
) -> Result<Value, String> {
    fig_clipboard::encode_figma_clipboard(
        js(&node_changes)?,
        js(&blobs)?,
        &js(&paste_id)?,
        js(&asset_type)?,
    )
    .map(Value::from)
}
