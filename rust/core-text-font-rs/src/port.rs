//! The Rust port of `packages/core/src/text/font/`: the exports that take plain values.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::Value;

fn js(value: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn back(value: &JsValue) -> Result<Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("TypeError: {e}"))
}

/// `/\.(ttf|otf|woff|woff2)$/i`: without the `u` flag, case folds ASCII letters only.
pub fn is_document_font_file_name(name: String) -> Result<bool, String> {
    let lower = name.to_ascii_lowercase();
    Ok([".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| lower.ends_with(ext)))
}

/// Port of `hasFamilyFace` (`packages/core/src/text/font/faces.ts:47`).
pub fn has_family_face(faces: Vec<Value>, weight: f64, italic: bool) -> Result<Value, String> {
    for face in &faces {
        let face = js(face)?;
        if ops::strict_equals(&ops::get(&face, "weight")?, &JsValue::Number(weight))
            && ops::get(&face, "italic")? == JsValue::Bool(italic)
        {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

/// `ToPrimitive` with no hint, as `<` applies it to the values faces hold.
fn primitive(value: JsValue) -> Result<JsValue, String> {
    Ok(match value {
        JsValue::Array(_)
        | JsValue::Object(_)
        | JsValue::Map(_)
        | JsValue::Set(_)
        | JsValue::Bytes(_)
        | JsValue::Buffer(_) => JsValue::String(ops::to_js_string(&value)?),
        other => other,
    })
}

/// `a < b`: strings compare by code units, anything else as numbers.
fn less_than(a: JsValue, b: JsValue) -> Result<bool, String> {
    match (primitive(a)?, primitive(b)?) {
        (JsValue::String(x), JsValue::String(y)) => Ok(x < y),
        (x, y) => Ok(ops::to_number(&x)? < ops::to_number(&y)?),
    }
}

/// Port of `nearestFamilyFace` (`packages/core/src/text/font/faces.ts:56`).
pub fn nearest_family_face(
    faces: Vec<Value>,
    weight: f64,
    italic: bool,
) -> Result<Option<Value>, String> {
    let mut all = Vec::with_capacity(faces.len());
    for face in &faces {
        all.push((face, js(face)?));
    }
    let mut same_slant = Vec::new();
    for (raw, face) in &all {
        if ops::get(face, "italic")? == JsValue::Bool(italic) {
            same_slant.push((*raw, face.clone()));
        }
    }
    let candidates = if same_slant.is_empty() {
        all.iter().map(|(raw, face)| (*raw, face.clone())).collect()
    } else {
        same_slant
    };
    let mut nearest: Option<(&Value, JsValue)> = None;
    for (raw, face) in candidates {
        let face_weight = ops::get(&face, "weight")?;
        let distance = (ops::to_number(&face_weight)? - weight).abs();
        let best = match &nearest {
            Some((_, n)) => (ops::to_number(&ops::get(n, "weight")?)? - weight).abs(),
            None => f64::INFINITY,
        };
        let replace = distance < best
            || (distance == best
                && match &nearest {
                    Some((_, n)) => less_than(face_weight, ops::get(n, "weight")?)?,
                    None => false,
                });
        if replace {
            nearest = Some((raw, face));
        }
    }
    nearest.map(|(_, face)| back(&face)).transpose()
}

/// `[^a-z0-9_-]` under the `iu` flags: Unicode simple case folding also keeps the letters that
/// fold to ASCII ones, `ſ` (to `s`) and the Kelvin sign (to `k`).
fn render_part(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        let kept = c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\u{17F}' | '\u{212A}');
        if kept {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('_');
            in_run = true;
        }
    }
    out
}

/// Port of `fontFaceRenderFamily` (`packages/core/src/text/font/faces.ts:94`).
pub fn font_face_render_family(family: String, style: String) -> Result<String, String> {
    Ok(format!(
        "__pairdraw_font__{}__{}",
        render_part(&family),
        render_part(&style)
    ))
}

/// The keys of `FONT_WEIGHT_NAMES` (`packages/scene-graph/src/font-style.ts:15`), ascending.
const FONT_WEIGHTS: [f64; 9] = [
    100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0,
];

/// Port of `fontWeightMatchOrder` (`packages/core/src/text/font/style.ts:22`).
pub fn font_weight_match_order(weight: f64) -> Result<Vec<f64>, String> {
    let lighter: Vec<f64> = FONT_WEIGHTS
        .iter()
        .rev()
        .copied()
        .filter(|w| *w < weight)
        .collect();
    let heavier: Vec<f64> = FONT_WEIGHTS
        .iter()
        .copied()
        .filter(|w| *w > weight)
        .collect();
    let own: Vec<f64> = FONT_WEIGHTS
        .iter()
        .copied()
        .filter(|w| *w == weight)
        .collect();
    Ok(if weight > 500.0 {
        [own, heavier, lighter].concat()
    } else if weight < 400.0 {
        [own, lighter, heavier].concat()
    } else {
        let (up_to_500, above): (Vec<f64>, Vec<f64>) = heavier.iter().partition(|w| **w <= 500.0);
        [own, up_to_500, lighter, above].concat()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn file_names() {
        assert_eq!(is_document_font_file_name("A.WOFF2".into()), Ok(true));
        assert_eq!(is_document_font_file_name("a.ttf.zip".into()), Ok(false));
    }

    #[test]
    fn render_family() {
        assert_eq!(
            font_face_render_family("Noto Sans ſ".into(), "Bold!!x".into()),
            Ok("__pairdraw_font__Noto_Sans_ſ__Bold_x".into())
        );
    }

    #[test]
    fn match_order() {
        assert_eq!(
            font_weight_match_order(450.0),
            Ok(vec![
                500.0, 400.0, 300.0, 200.0, 100.0, 600.0, 700.0, 800.0, 900.0
            ])
        );
        assert_eq!(font_weight_match_order(f64::NAN), Ok(vec![]));
    }

    #[test]
    fn nearest_takes_lighter_tie() {
        let faces = vec![
            json!({"weight": 500, "italic": false}),
            json!({"weight": 300, "italic": false}),
        ];
        assert_eq!(
            nearest_family_face(faces.clone(), 400.0, false),
            Ok(Some(json!({"weight": 300, "italic": false})))
        );
        assert_eq!(has_family_face(faces, 300.0, false), Ok(Value::Bool(true)));
    }
}
