//! The Rust port of `packages/core/src/text/font/`: the exports that take plain values.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::{Map, Value};
use sg_font_style as font_style;

use crate::js as wire;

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
fn list_or_error<'a>(value: &'a Value, method: &str) -> Result<&'a [Value], String> {
    match value {
        Value::Array(items) => Ok(items),
        Value::Null => Err(format!(
            "TypeError: Cannot read properties of null (reading '{method}')"
        )),
        Value::Object(map) if map.get("$undefined").is_some() => Err(format!(
            "TypeError: Cannot read properties of undefined (reading '{method}')"
        )),
        _ => Err(format!("TypeError: fonts.{method} is not a function")),
    }
}

pub fn has_family_face(faces: Value, weight: f64, italic: bool) -> Result<Value, String> {
    let faces = js(&faces)?;
    let JsValue::Array(faces) = &faces else {
        if let JsValue::Undefined | JsValue::Null = faces {
            let kind = if matches!(faces, JsValue::Undefined) {
                "undefined"
            } else {
                "null"
            };
            return Err(format!(
                "TypeError: Cannot read properties of {kind} (reading 'some')"
            ));
        }
        return Err("TypeError: faces.some is not a function".into());
    };
    for face in faces {
        if ops::strict_equals(&ops::get(face, "weight")?, &JsValue::Number(weight))
            && ops::get(face, "italic")? == JsValue::Bool(italic)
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
    faces: Value,
    weight: f64,
    italic: bool,
) -> Result<Option<Value>, String> {
    let faces = match &faces {
        Value::Array(items) => items,
        Value::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'filter')".into());
        }
        Value::Object(map) if map.get("$undefined").is_some() => {
            return Err("TypeError: Cannot read properties of undefined (reading 'filter')".into());
        }
        _ => return Err("TypeError: faces.filter is not a function".into()),
    };
    let mut all = Vec::with_capacity(faces.len());
    for face in faces {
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

// ---------------------------------------------------------------------------------------------
// The exports that use scene-graph `font-style` (`rust/shared/sg-font-style`).

/// A `{ weight, italic, style }` face.
fn face(weight: f64, italic: bool, style: Value) -> Value {
    let mut o = Map::new();
    o.insert("weight".into(), wire::number(weight));
    o.insert("italic".into(), Value::Bool(italic));
    o.insert("style".into(), style);
    Value::Object(o)
}

/// `facesFromStyles` on parsed faces: the indexes of the faces kept, in order.
fn kept_faces(styles: &[String]) -> Vec<(f64, bool, usize)> {
    let parsed: Vec<(f64, bool)> = styles.iter().map(|s| font_style::parse(s)).collect();
    let (normal, other): (Vec<usize>, Vec<usize>) =
        (0..styles.len()).partition(|&i| !font_style::names_width(&styles[i]));
    let mut slots = std::collections::HashSet::new();
    let mut kept = vec![false; styles.len()];
    for i in normal.into_iter().chain(other) {
        let (weight, italic) = parsed[i];
        if slots.insert((weight.to_bits(), italic)) {
            kept[i] = true;
        }
    }
    (0..styles.len())
        .filter(|&i| kept[i])
        .map(|i| (parsed[i].0, parsed[i].1, i))
        .collect()
}

/// Port of `facesFromStyles` (`packages/core/src/text/font/faces.ts:28`).
pub fn faces_from_styles(styles: Vec<String>) -> Result<Vec<Value>, String> {
    Ok(kept_faces(&styles)
        .into_iter()
        .map(|(weight, italic, i)| face(weight, italic, Value::String(styles[i].clone())))
        .collect())
}

/// Port of `standardFace` (`packages/core/src/text/font/faces.ts:38`).
pub fn standard_face(weight: f64, italic: bool) -> Result<Value, String> {
    let style = font_style::standard_style_name(weight, italic);
    Ok(face(weight, italic, Value::String(style)))
}

/// Port of `standardFaces` (`packages/core/src/text/font/faces.ts:43`).
pub fn standard_faces(styles: Vec<String>) -> Result<Vec<Value>, String> {
    kept_faces(&styles)
        .into_iter()
        .map(|(weight, italic, _)| standard_face(weight, italic))
        .collect()
}

/// A style the TS hands to `parseFontStyle`: `null` and `undefined` are `''`, any other
/// non-string throws at `style.toLowerCase()`.
fn style_text(value: &JsValue, method_of: &str) -> Result<String, String> {
    match value {
        JsValue::Undefined | JsValue::Null => Ok(String::new()),
        other => string_text(other, method_of),
    }
}

/// A string `toLowerCase` is called on.
fn string_text(value: &JsValue, method_of: &str) -> Result<String, String> {
    match value {
        JsValue::String(units) => Ok(String::from_utf16_lossy(units)),
        JsValue::Undefined | JsValue::Null => Err(format!(
            "TypeError: Cannot read properties of {} (reading 'toLowerCase')",
            if *value == JsValue::Null {
                "null"
            } else {
                "undefined"
            }
        )),
        _ => Err(format!(
            "TypeError: {method_of}.toLowerCase is not a function"
        )),
    }
}

/// Port of `fontFaceFromFigmaFontName` (`packages/core/src/text/font/faces.ts:80`).
pub fn font_face_from_figma_font_name(font_name: Value) -> Result<Value, String> {
    let font_name = js(&font_name)?;
    let style = match ops::get(&font_name, "style")? {
        JsValue::Undefined | JsValue::Null => JsValue::string("Regular"),
        other => other,
    };
    let family = match ops::get(&font_name, "family")? {
        JsValue::Undefined | JsValue::Null => JsValue::string("Inter"),
        other => other,
    };
    let postscript = ops::get(&font_name, "postscript")?;
    let (weight, italic) = font_style::parse(&style_text(&style, "raw")?);
    let mut out = Map::new();
    out.insert("family".into(), back(&family)?);
    out.insert("style".into(), back(&style)?);
    out.insert("postscriptName".into(), back(&postscript)?);
    out.insert("weight".into(), wire::number(weight));
    out.insert("italic".into(), Value::Bool(italic));
    Ok(Value::Object(out))
}

/// `font.family === family`.
fn family_is(font: &JsValue, family: &[u16]) -> Result<bool, String> {
    Ok(matches!(ops::get(font, "family")?, JsValue::String(s) if s == family))
}

/// `chooseLocalFontMatch`, giving the index of the font it picks.
fn choose(fonts: &[JsValue], family: &str, style: Option<&str>) -> Result<Option<usize>, String> {
    let mut families = vec![family.to_string()];
    let normalized = font_style::normalize_font_family(family);
    if normalized != family {
        families.push(normalized);
    }
    let requested = font_style::parse(style.unwrap_or(""));
    let asked = style.filter(|s| !s.is_empty());
    for candidate_family in &families {
        let wanted = js_value::units(candidate_family);
        if let Some(style) = asked {
            let style_units = js_value::units(style);
            for (i, font) in fonts.iter().enumerate() {
                if family_is(font, &wanted)?
                    && matches!(ops::get(font, "style")?, JsValue::String(s) if s == style_units)
                {
                    return Ok(Some(i));
                }
            }
            if !font_style::names_weight(style) {
                continue;
            }
        }
        let mut same_family = Vec::new();
        for (i, font) in fonts.iter().enumerate() {
            if family_is(font, &wanted)? {
                same_family.push((i, font));
            }
        }
        // normalWidthFirst: every style must be a string for `namesWidth`.
        let mut normal = Vec::new();
        let mut other = Vec::new();
        for (i, font) in same_family {
            let style = string_text(&ops::get(font, "style")?, "style")?;
            let parsed = font_style::parse(&style);
            if font_style::names_width(&style) {
                other.push((i, parsed));
            } else {
                normal.push((i, parsed));
            }
        }
        let candidates: Vec<(usize, (f64, bool))> = normal.into_iter().chain(other).collect();
        if let Some((i, _)) = candidates.iter().find(|(_, p)| *p == requested) {
            return Ok(Some(*i));
        }
        if asked.is_some() {
            continue;
        }
        for italic in [requested.1, !requested.1] {
            for weight in font_weight_match_order(requested.0)? {
                if let Some((i, _)) = candidates.iter().find(|(_, p)| *p == (weight, italic)) {
                    return Ok(Some(*i));
                }
            }
        }
        if let Some((i, _)) = candidates.first() {
            return Ok(Some(*i));
        }
    }
    Ok(None)
}

fn decode(fonts: &[Value]) -> Result<Vec<JsValue>, String> {
    fonts.iter().map(js).collect()
}

/// Port of `chooseLocalFontMatch` (`packages/core/src/text/font/style.ts:48`).
pub fn choose_local_font_match(
    fonts: Value,
    family: String,
    style: Option<String>,
) -> Result<Value, String> {
    let method = if style.as_deref().is_some_and(|s| !s.is_empty()) {
        "find"
    } else {
        "filter"
    };
    let fonts = list_or_error(&fonts, method)?;
    let decoded = decode(fonts)?;
    Ok(picked(fonts, choose(&decoded, &family, style.as_deref())?))
}

/// The font picked, or `undefined`.
fn picked(fonts: &[Value], index: Option<usize>) -> Value {
    index.map_or_else(wire::undefined, |i| fonts[i].clone())
}

/// `styleSpelling` over UTF-16: lone surrogates stay as they are.
fn spelling_units(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut Vec<u16>| {
        out.extend(font_style::style_spelling(run).encode_utf16());
        run.clear();
    };
    for unit in char::decode_utf16(units.iter().copied()) {
        match unit {
            Ok(c) => run.push(c),
            Err(lone) => {
                flush(&mut run, &mut out);
                out.push(lone.unpaired_surrogate());
            }
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Port of `findLocalFont` (`packages/core/src/text/font/style.ts:104`).
pub fn find_local_font(
    fonts: Value,
    family: String,
    style: Option<String>,
) -> Result<Value, String> {
    let method = if style.as_deref().is_some_and(|s| !s.is_empty()) {
        "find"
    } else {
        "filter"
    };
    let fonts = list_or_error(&fonts, method)?;
    let decoded = decode(fonts)?;
    let listed = choose(&decoded, &family, style.as_deref())?;
    let style = match style {
        Some(style) if listed.is_none() && !style.is_empty() => style,
        _ => return Ok(picked(fonts, listed)),
    };
    let normalized = font_style::normalize_font_family(&family);
    let mut families = vec![family.clone()];
    if normalized != family {
        families.push(normalized);
    }
    for named in families {
        let wanted = js_value::units(&font_style::style_spelling(&format!("{named} {style}")));
        for (i, font) in decoded.iter().enumerate() {
            let full_name = ops::get(font, "fullName")?;
            let JsValue::String(units) = &full_name else {
                string_text(&full_name, "style")?;
                continue;
            };
            if spelling_units(units) == wanted {
                return Ok(fonts[i].clone());
            }
        }
    }
    Ok(wire::undefined())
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
            nearest_family_face(Value::Array(faces.clone()), 400.0, false),
            Ok(Some(json!({"weight": 300, "italic": false})))
        );
        assert_eq!(
            has_family_face(Value::Array(faces), 300.0, false),
            Ok(Value::Bool(true))
        );
    }
}
