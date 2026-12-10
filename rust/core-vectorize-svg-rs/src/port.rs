//! The Rust port of `packages/core/src/vector/vectorize/svg/transform.ts`, on the shared svgpath
//! 2.6.0 mirror (`rust/shared/svgpath`) and xmldom mirror (`rust/shared/xmldom`).
//! `mapSVGPathToViewport`, `mapSVGPointToViewport`, `parseSVGGradients` and `resolveGradientFill`
//! stay in TS for now (see `rust-anything.json`).

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::{Map, Value};
use svgpath::SvgPath;

use crate::js;

fn decode(value: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

/// `value[key]` read as a number, as arithmetic reads it.
fn num(value: &JsValue, key: &str) -> Result<f64, String> {
    ops::to_number(&ops::get(value, key)?)
}

fn point(x: f64, y: f64) -> Value {
    let mut o = Map::new();
    o.insert("x".into(), js::number(x));
    o.insert("y".into(), js::number(y));
    Value::Object(o)
}

/// `svgpath(`M${x} ${y}`)`.
fn point_path(x: f64, y: f64) -> SvgPath {
    let text = format!(
        "M{} {}",
        js_json::number_to_string(x),
        js_json::number_to_string(y)
    );
    SvgPath::new(&js_value::units(&text))
}

/// The first `M` of the path, made absolute.
fn first_move(path: &mut SvgPath) -> Option<(f64, f64)> {
    path.abs();
    path.segments
        .iter()
        .find(|s| s.cmd == b'M')
        .map(|s| (param(s, 0), param(s, 1)))
}

fn param(seg: &svgpath::Seg, i: usize) -> f64 {
    seg.params.get(i).copied().unwrap_or(f64::NAN)
}

/// `/\s+/` on JavaScript's whitespace, dropping empty tokens (`compact`).
fn tokens(value: &[u16]) -> Vec<Vec<u16>> {
    value
        .split(|&u| char::from_u32(u32::from(u)).is_some_and(ops::is_js_space))
        .filter(|t| !t.is_empty())
        .map(<[u16]>::to_vec)
        .collect()
}

/// `parseSVGDocument(svg)?.documentElement?.getAttribute('preserveAspectRatio')?.trim() ?? ''`.
fn preserve_aspect_ratio(svg: &str) -> Vec<u16> {
    let markup = svg.strip_prefix('\u{FEFF}').unwrap_or(svg);
    let Ok(doc) = xmldom::parse_from_string(markup) else {
        return Vec::new();
    };
    let Some(root) = doc.document_element().and_then(|id| doc.element(id)) else {
        return Vec::new();
    };
    if root.local_name != "svg" {
        return Vec::new();
    }
    root.get_attribute("preserveAspectRatio")
        .map(<[u16]>::to_vec)
        .unwrap_or_default()
}

/// `alignmentOffset(align, remaining, axis)`.
fn alignment_offset(align: &[u16], remaining: f64, x_axis: bool) -> f64 {
    let token = if x_axis {
        &align[..align.len().min(4)]
    } else {
        &align[align.len().min(4)..]
    };
    if token.ends_with(&js_value::units("Mid")) {
        remaining / 2.0
    } else if token.ends_with(&js_value::units("Max")) {
        remaining
    } else {
        0.0
    }
}

/// `Math.max` and `Math.min` of two numbers: NaN wins, and `+0` is above `-0`.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

fn mapping(space: &Value, scale: (f64, f64), offset: (f64, f64)) -> Value {
    let mut o = Map::new();
    o.insert("space".into(), space.clone());
    o.insert("scaleX".into(), js::number(scale.0));
    o.insert("scaleY".into(), js::number(scale.1));
    o.insert("offsetX".into(), js::number(offset.0));
    o.insert("offsetY".into(), js::number(offset.1));
    Value::Object(o)
}

/// Port of `resolveSVGViewportMapping` (`packages/core/src/vector/vectorize/svg/transform.ts:23`).
pub fn resolve_svg_viewport_mapping(
    svg: String,
    space: Value,
    bounds: Value,
    preserve_aspect_ratio: bool,
) -> Result<Value, String> {
    let (s, b) = (decode(&space)?, decode(&bounds)?);
    let scale_x = num(&b, "width")? / num(&s, "width")?;
    let scale_y = num(&b, "height")? / num(&s, "height")?;
    if !preserve_aspect_ratio {
        return Ok(mapping(&space, (scale_x, scale_y), (0.0, 0.0)));
    }
    let value = preserve_aspect_ratio_value(&svg);
    let tokens = tokens(&value);
    let has = |word: &str| tokens.iter().any(|t| *t == js_value::units(word));
    if has("none") {
        return Ok(mapping(&space, (scale_x, scale_y), (0.0, 0.0)));
    }
    let align = tokens
        .iter()
        .find(|t| t.first() == Some(&u16::from(b'x')))
        .cloned()
        .unwrap_or_else(|| js_value::units("xMidYMid"));
    let uniform = if has("slice") {
        js_max(scale_x, scale_y)
    } else {
        js_min(scale_x, scale_y)
    };
    let remaining_x = num(&b, "width")? - num(&s, "width")? * uniform;
    let remaining_y = num(&b, "height")? - num(&s, "height")? * uniform;
    Ok(mapping(
        &space,
        (uniform, uniform),
        (
            alignment_offset(&align, remaining_x, true),
            alignment_offset(&align, remaining_y, false),
        ),
    ))
}

/// The attribute, trimmed of JavaScript's whitespace.
fn preserve_aspect_ratio_value(svg: &str) -> Vec<u16> {
    let value = preserve_aspect_ratio(svg);
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space);
    let start = value.iter().position(|u| !space(u)).unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    value[start..end].to_vec()
}

/// Port of `transformSVGPoint` (`packages/core/src/vector/vectorize/svg/transform.ts:62`).
pub fn transform_svg_point(x: f64, y: f64, transform: Option<String>) -> Result<Value, String> {
    let Some(transform) = transform.filter(|t| !t.is_empty()) else {
        return Ok(point(x, y));
    };
    let mut path = point_path(x, y);
    path.transform(&transform);
    let (px, py) = first_move(&mut path).unwrap_or((x, y));
    Ok(point(px, py))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_points_and_viewports() {
        assert_eq!(
            transform_svg_point(1.0, 2.0, Some("translate(10) scale(2)".into())),
            Ok(json!({ "x": 12, "y": 4 }))
        );
        assert_eq!(
            transform_svg_point(1.0, 2.0, None),
            Ok(json!({ "x": 1, "y": 2 }))
        );
        let space = json!({ "x": 0, "y": 0, "width": 100, "height": 50 });
        let bounds = json!({ "width": 200, "height": 200 });
        let svg = r#"<svg preserveAspectRatio="xMinYMax"/>"#;
        assert_eq!(
            resolve_svg_viewport_mapping(svg.into(), space.clone(), bounds, true),
            Ok(json!({ "space": space, "scaleX": 2, "scaleY": 2, "offsetX": 0, "offsetY": 100 }))
        );
    }
}
