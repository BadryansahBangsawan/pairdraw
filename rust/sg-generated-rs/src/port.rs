//! The Rust port of `packages/scene-graph/src/generated/`: the sticky helpers that take plain
//! values.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

const STICKY_SIZE: f64 = 240.0;
const STICKY_WIDE_WIDTH: f64 = 416.0;

/// `dropShadow` in `sticky.ts`: a black shadow straight down.
fn drop_shadow(y: f64, radius: f64, alpha: f64) -> Value {
    json!({
        "type": "DROP_SHADOW",
        "color": { "r": 0, "g": 0, "b": 0, "a": js::number(alpha) },
        "offset": { "x": 0, "y": js::number(y) },
        "radius": js::number(radius),
        "spread": 0,
        "visible": true,
        "blendMode": "NORMAL",
        "showShadowBehindNode": true
    })
}

/// Port of `stickyShadows` (`packages/scene-graph/src/generated/sticky.ts:58`).
pub fn sticky_shadows() -> Result<Vec<serde_json::Value>, String> {
    Ok(vec![
        drop_shadow(2.5, 2.0, 0.02),
        drop_shadow(3.0, 5.0, 0.04),
        drop_shadow(8.0, 10.0, 0.08),
    ])
}

/// Port of `stickyWidth` (`packages/scene-graph/src/generated/sticky.ts:120`).
pub fn sticky_width(scale: f64, wide: bool) -> Result<f64, String> {
    Ok((if wide { STICKY_WIDE_WIDTH } else { STICKY_SIZE }) * scale)
}

/// Port of `layerStrokesAndEffects` (`generated/index.ts:75`): a sticky note keeps none, every
/// other type (generated or not) keeps them.
pub fn layer_strokes_and_effects(node: serde_json::Value) -> Result<bool, String> {
    let type_name = match &node {
        serde_json::Value::Object(object) => object
            .get("type")
            .and_then(|v| v.as_str())
            .map(str::to_owned),
        serde_json::Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'type')".into());
        }
        _ => None,
    };
    Ok(!matches!(type_name.as_deref(), Some("STICKY")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticky_sizes() {
        assert_eq!(sticky_width(2.0, true), Ok(832.0));
        assert_eq!(sticky_width(1.0, false), Ok(240.0));
        assert_eq!(sticky_shadows().map(|s| s.len()), Ok(3));
    }
}
