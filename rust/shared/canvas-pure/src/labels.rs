//! Port of `packages/core/src/canvas/labels/{color,layout,status}.ts` pure helpers.

use serde_json::{Map, Value, json};

use crate::js_helpers::{is_js_undefined, js_num_value, js_undefined, prop, prop_f64};

/// `LABEL_REACH = Math.max(8 + 11, 24 + 6, 6 + 11) = 30`.
pub const LABEL_REACH: f64 = 30.0;

/// Status dot geometry constants (`labels/status.ts:19-20`).
pub const DOT_RADIUS: f64 = 3.5;
pub const DOT_GAP: f64 = 5.0;

/// `canvasLabelForeground` (`labels/color.ts:5`).
pub fn canvas_label_foreground_value(
    background: Value,
    canvas_background: Option<Value>,
) -> Result<Value, String> {
    let bg = match canvas_background {
        Some(v) if !is_js_undefined(&v) => v,
        _ => json!({"r": 1, "g": 1, "b": 1, "a": 1}),
    };
    let composited = sg_color::composite_over(background, bg, js_undefined())?;
    sg_color::readable_foreground(composited)
}

/// `labelViewport` (`labels/layout.ts:150`).
pub fn label_viewport_value(viewport: &Value, zoom: f64) -> Result<Value, String> {
    let reach = LABEL_REACH / zoom;
    let vx = prop_f64(viewport, "x")?;
    let vy = prop_f64(viewport, "y")?;
    let vw = prop_f64(viewport, "w")?;
    let vh = prop_f64(viewport, "h")?;
    let mut out = match viewport {
        Value::Object(m) => m.clone(),
        Value::Array(arr) => {
            let mut m = Map::new();
            for (idx, v) in arr.iter().enumerate() {
                m.insert(idx.to_string(), v.clone());
            }
            m
        }
        Value::String(s) => {
            let mut m = Map::new();
            for (idx, cu) in s.encode_utf16().enumerate() {
                let ch = char::from_u32(u32::from(cu)).unwrap_or('\u{FFFD}');
                m.insert(idx.to_string(), Value::String(ch.to_string()));
            }
            m
        }
        _ => Map::new(),
    };
    out.insert("x".to_owned(), js_num_value(vx - reach));
    out.insert("y".to_owned(), js_num_value(vy - reach));
    out.insert("w".to_owned(), js_num_value(vw + reach * 2.0));
    out.insert("h".to_owned(), js_num_value(vh + reach * 2.0));
    Ok(Value::Object(out))
}

/// `hitTestStatusLabels` (`labels/status.ts:47`).
pub fn hit_test_status_labels_value(
    placed: &[Value],
    x: f64,
    y: f64,
) -> Result<Option<Value>, String> {
    for item in placed.iter().rev() {
        let rect = prop(item, "rect")?.ok_or_else(|| {
            "TypeError: Cannot read properties of undefined (reading 'x')".to_owned()
        })?;
        let rx = prop_f64(rect, "x")?;
        let rw = prop_f64(rect, "width")?;
        if x >= rx && x <= rx + rw {
            let ry = prop_f64(rect, "y")?;
            let rh = prop_f64(rect, "height")?;
            if y >= ry && y <= ry + rh {
                return Ok(Some(item.clone()));
            }
        }
    }
    Ok(None)
}

/// `statusDotCenter` (`labels/status.ts:101`).
pub fn status_dot_center(
    text_x: f64,
    text_y: f64,
    text_width: f64,
    font_size: f64,
    screen_width: f64,
) -> Option<(f64, f64)> {
    let x = text_x + text_width + DOT_GAP + DOT_RADIUS;
    if x + DOT_RADIUS > screen_width {
        return None;
    }
    Some((x, text_y + font_size / 2.0 + 1.0))
}

pub fn status_dot_center_value(
    text_x: f64,
    text_y: f64,
    text_width: f64,
    font_size: f64,
    screen_width: f64,
) -> Option<Value> {
    let (x, y) = status_dot_center(text_x, text_y, text_width, font_size, screen_width)?;
    let mut out = Map::new();
    out.insert("x".to_owned(), js_num_value(x));
    out.insert("y".to_owned(), js_num_value(y));
    Some(Value::Object(out))
}

/// `statusDotHitRect` (`labels/status.ts:114`).
pub fn status_dot_hit_rect_value(center: &Value) -> Result<Value, String> {
    let reach = DOT_RADIUS + 3.0;
    let cx = prop_f64(center, "x")?;
    let cy = prop_f64(center, "y")?;
    let mut out = Map::new();
    out.insert("x".to_owned(), js_num_value(cx - reach));
    out.insert("y".to_owned(), js_num_value(cy - reach));
    out.insert("width".to_owned(), js_num_value(reach * 2.0));
    out.insert("height".to_owned(), js_num_value(reach * 2.0));
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_helpers() {
        assert!(status_dot_center(10.0, 20.0, 40.0, 11.0, 100.0).is_some());
        assert!(status_dot_center(10.0, 20.0, 90.0, 11.0, 100.0).is_none());
        let r = status_dot_hit_rect_value(&json!({"x": 50, "y": 30}));
        assert!(r.is_ok());
    }
}
