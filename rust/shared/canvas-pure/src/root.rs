//! Port of root-level CanvasKit-free functions in `packages/core/src/canvas/`:
//! `blend.ts`, `color-space.ts`, `node-edit-overlay.ts`, `rulers.ts`, `strokes.ts`.

use serde_json::{Map, Value};

use crate::js_helpers::{is_nullish, js_math_round, js_num_value, prop, value_to_f64};

/// `EDGE_BADGE_GAP` (`rulers.ts:285`).
const EDGE_BADGE_GAP: f64 = 2.0;

/// `needsIsolatedBlendLayer` (`blend.ts:90`).
pub fn needs_isolated_blend_layer(mode: Option<&str>) -> bool {
    matches!(mode, Some(m) if m != "NORMAL" && m != "PASS_THROUGH")
}

pub fn needs_isolated_blend_layer_value(mode: &Value) -> bool {
    if crate::js_helpers::is_js_undefined(mode) {
        return false;
    }
    mode.as_str() != Some("NORMAL") && mode.as_str() != Some("PASS_THROUGH")
}

fn is_software_renderer_str(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("swiftshader")
        || lower.contains("llvmpipe")
        || lower.contains("softpipe")
        || lower.contains("software")
        || lower.contains("basic render")
}

/// `isHardwareRenderer` (`color-space.ts:35`).
pub fn is_hardware_renderer(renderer: Option<&str>) -> bool {
    match renderer {
        Some(s) if !s.is_empty() => !is_software_renderer_str(s),
        _ => false,
    }
}

/// `isSoftwareRenderer` (`color-space.ts:41`).
pub fn is_software_renderer(renderer: Option<&str>) -> bool {
    renderer.is_some_and(is_software_renderer_str)
}

fn extract_set_items(val: &Value) -> Result<&[Value], String> {
    if is_nullish(val) {
        return Err("TypeError: value is not iterable".to_owned());
    }
    if let Some(m) = val.as_object()
        && let Some(Value::Array(items)) = m.get("$set")
    {
        return Ok(items);
    }
    if let Some(arr) = val.as_array() {
        return Ok(arr);
    }
    Err("TypeError: value is not iterable".to_owned())
}

fn is_safe_nonneg_int(x: f64) -> Option<u64> {
    if !x.is_finite() || x < 0.0 || x.fract() != 0.0 || x > 9_007_199_254_740_991.0 {
        return None;
    }
    Some(x as u64)
}

fn js_same_value_zero(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    // -0 === +0 in Set SameValueZero
    let is_zero = |v: &Value| match v {
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::Object(m) => m.len() == 1 && m.get("$num") == Some(&Value::String("-0".to_owned())),
        _ => false,
    };
    is_zero(a) && is_zero(b)
}

fn set_add(set: &mut Vec<Value>, item: Value) {
    // Normalize -0 to 0 as JS Set does (SameValueZero)
    let normalized = if let Value::Object(m) = &item
        && m.len() == 1
        && m.get("$num") == Some(&Value::String("-0".to_owned()))
    {
        Value::from(0)
    } else {
        item
    };
    if !set
        .iter()
        .any(|existing| js_same_value_zero(existing, &normalized))
    {
        set.push(normalized);
    }
}

fn extract_segments(val: &Value) -> Result<Vec<Value>, String> {
    if is_nullish(val) {
        return Err("TypeError: segments is not iterable".to_owned());
    }
    match val {
        Value::Array(arr) => Ok(arr.clone()),
        Value::String(s) => Ok(s.chars().map(|c| Value::String(c.to_string())).collect()),
        _ => Err("TypeError: segments is not iterable".to_owned()),
    }
}

/// `computeHandleVisibleVertices` (`node-edit-overlay.ts:53`).
pub fn compute_handle_visible_vertices_value(
    selected_vertex_indices: &Value,
    selected_handles: &Value,
    segments_val: &Value,
) -> Result<Value, String> {
    let mut seed: Vec<Value> = Vec::new();
    for item in extract_set_items(selected_vertex_indices)? {
        set_add(&mut seed, item.clone());
    }
    let segments_for_index = extract_segments(segments_val).ok();
    let seg_len = segments_for_index.as_ref().map_or(0, Vec::len);
    for handle_val in extract_set_items(selected_handles)? {
        if let Some(handle_id) = is_safe_nonneg_int(value_to_f64(handle_val)) {
            let seg_idx = (handle_id / 2) as usize;
            if let Some(ref segs) = segments_for_index
                && seg_idx < seg_len
            {
                let seg = &segs[seg_idx];
                let field = if handle_id.is_multiple_of(2) {
                    "start"
                } else {
                    "end"
                };
                let v = prop(seg, field)?
                    .cloned()
                    .unwrap_or_else(crate::js_helpers::js_undefined);
                set_add(&mut seed, v);
            }
        }
    }
    let segments = extract_segments(segments_val)?;
    let mut visible = seed.clone();
    for seg in &segments {
        let start = prop(seg, "start")?
            .cloned()
            .unwrap_or_else(crate::js_helpers::js_undefined);
        let end = prop(seg, "end")?
            .cloned()
            .unwrap_or_else(crate::js_helpers::js_undefined);
        if seed.iter().any(|s| js_same_value_zero(s, &start)) {
            set_add(&mut visible, end.clone());
        }
        if seed.iter().any(|s| js_same_value_zero(s, &end)) {
            set_add(&mut visible, start);
        }
    }
    let mut out = Map::new();
    out.insert("$set".to_owned(), Value::Array(visible));
    Ok(Value::Object(out))
}

/// `separatedBadgeCenters` (`rulers.ts:291`).
pub fn separated_badge_centers(edges: (f64, f64), widths: (f64, f64)) -> (f64, f64) {
    let (near, far) = edges;
    let overlap = near + widths.0 / 2.0 + EDGE_BADGE_GAP - (far - widths.1 / 2.0);
    if overlap <= 0.0 {
        (near, far)
    } else {
        (near - overlap / 2.0, far + overlap / 2.0)
    }
}

pub fn separated_badge_centers_value(edges: &Value, widths: &Value) -> Result<Value, String> {
    let (near, far) = match edges {
        Value::Array(e) => (
            e.first().map_or(f64::NAN, value_to_f64),
            e.get(1).map_or(f64::NAN, value_to_f64),
        ),
        Value::String(s) => {
            let mut chars = s.chars();
            let c0 = chars
                .next()
                .map_or(f64::NAN, |c| value_to_f64(&Value::String(c.to_string())));
            let c1 = chars
                .next()
                .map_or(f64::NAN, |c| value_to_f64(&Value::String(c.to_string())));
            (c0, c1)
        }
        _ => return Err("TypeError: edges is not iterable".to_owned()),
    };
    if is_nullish(widths) {
        return Err("TypeError: Cannot read properties of null (reading '0')".to_owned());
    }
    let (w0, w1) = match widths {
        Value::Array(w) => (
            w.first().map_or(f64::NAN, value_to_f64),
            w.get(1).map_or(f64::NAN, value_to_f64),
        ),
        Value::String(s) => {
            let mut chars = s.chars();
            let c0 = chars
                .next()
                .map_or(f64::NAN, |c| value_to_f64(&Value::String(c.to_string())));
            let c1 = chars
                .next()
                .map_or(f64::NAN, |c| value_to_f64(&Value::String(c.to_string())));
            (c0, c1)
        }
        Value::Object(m) => (
            m.get("0").map_or(f64::NAN, value_to_f64),
            m.get("1").map_or(f64::NAN, value_to_f64),
        ),
        _ => (f64::NAN, f64::NAN),
    };
    let (a, b) = separated_badge_centers((near, far), (w0, w1));
    Ok(Value::Array(vec![js_num_value(a), js_num_value(b)]))
}

/// `rulerEdgeLabel` (`rulers.ts:386`).
pub fn ruler_edge_label(value: f64) -> String {
    let v = js_math_round(value * 1000.0) / 1000.0 + 0.0;
    js_json::number_to_string(v)
}

/// `rulerLabel` (`rulers.ts:390`).
pub fn ruler_label(value: f64) -> String {
    js_json::number_to_string(js_math_round(value))
}

/// `normalizeDashPattern` (`strokes.ts:46`).
pub fn normalize_dash_pattern(dash: Option<&[f64]>) -> Vec<f64> {
    let Some(d) = dash else {
        return Vec::new();
    };
    if d.is_empty() {
        return Vec::new();
    }
    if d.len().is_multiple_of(2) {
        d.to_vec()
    } else {
        let mut out = Vec::with_capacity(d.len() * 2);
        out.extend_from_slice(d);
        out.extend_from_slice(d);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_helpers() {
        assert!(!needs_isolated_blend_layer(None));
        assert!(!needs_isolated_blend_layer(Some("NORMAL")));
        assert!(needs_isolated_blend_layer(Some("MULTIPLY")));
        assert!(is_hardware_renderer(Some("Apple M1")));
        assert!(!is_hardware_renderer(Some("Google SwiftShader")));
        assert!(is_software_renderer(Some("llvmpipe")));
        assert_eq!(ruler_edge_label(8000.375), "8000.375");
        assert_eq!(ruler_label(12.4), "12");
        assert_eq!(normalize_dash_pattern(Some(&[5.0])), vec![5.0, 5.0]);
    }
}
