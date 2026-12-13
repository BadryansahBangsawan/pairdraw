//! The Rust port of `packages/core/src/editor/`.
//!
//! Only the two exports that take plain values; the editor itself stays in TypeScript.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops};

/// Port of `scenePixelColor` (`packages/core/src/editor/eyedropper.ts:98`).
pub fn scene_pixel_color(
    pixels: serde_json::Value,
    column: f64,
    row: f64,
) -> Result<serde_json::Value, String> {
    let pixels = js_value::from_marker_json(&pixels.to_string())?;
    let size = ops::get(&pixels, "size")?;
    if matches!(size, js_value::JsValue::BigInt(_)) {
        return Err(
            "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
        );
    }
    let size = ops::to_number(&size)?;
    let at = (row * size + column) * 4.0;
    let data = ops::get(&pixels, "data")?;
    let channel = |offset: f64| -> Result<JsValue, String> {
        let channel = ops::get_at(&data, at + offset)?;
        if matches!(channel, js_value::JsValue::BigInt(_)) {
            return Err(
                "TypeError: Cannot mix BigInt and other types, use explicit conversions".into(),
            );
        }
        Ok(JsValue::Number(ops::to_number(&channel)? / 255.0))
    };
    let color: JsObject = [
        ("r", channel(0.0)?),
        ("g", channel(1.0)?),
        ("b", channel(2.0)?),
        ("a", JsValue::Number(1.0)),
    ]
    .into_iter()
    .collect();
    serde_json::from_str(&js_value::to_marker_json(&JsValue::Object(color)))
        .map_err(|e| e.to_string())
}

/// Port of `opacityFromBuffer` (`packages/core/src/editor/nodes.ts:35`).
pub fn opacity_from_buffer(buffer: String) -> Result<f64, String> {
    if buffer == "0" {
        return Ok(1.0);
    }
    if buffer.is_empty() || !buffer.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(1.0);
    }
    let n = ops::parse_int10(&js_value::units(&buffer));
    if !n.is_finite() {
        return Ok(1.0);
    }
    let percent = if buffer.len() == 1 { n * 10.0 } else { n };
    Ok(percent.clamp(0.0, 100.0) / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_typed_buffers() {
        assert_eq!(opacity_from_buffer("5".into()), Ok(0.5));
        assert_eq!(opacity_from_buffer("0".into()), Ok(1.0));
        assert_eq!(opacity_from_buffer("150".into()), Ok(1.0));
        assert_eq!(opacity_from_buffer("05".into()), Ok(0.05));
        assert_eq!(opacity_from_buffer("x".into()), Ok(1.0));
    }

    #[test]
    fn reads_one_pixel() {
        let pixels = json!({"size": 1, "data": {"$bytes": [255, 0, 51, 9]}});
        assert_eq!(
            scene_pixel_color(pixels, 0.0, 0.0),
            Ok(json!({"r": 1, "g": 0, "b": 0.2, "a": 1}))
        );
    }
}
