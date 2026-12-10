//! The Rust port of `packages/core/src/vector/vectorize/svg/transform.ts`, on the shared svgpath
//! 2.6.0 mirror (`rust/shared/svgpath`) and xmldom mirror (`rust/shared/xmldom`).
//! `parseSVGGradients` is on the shared `sg-color`; `mapSVGPathToViewport`, `mapSVGPointToViewport`
//! and `resolveGradientFill` stay in TS (see `rust-anything.json`).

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

/// `parseSVGDocument(svg)`: the document when it parses and its root is an `<svg>`.
fn svg_document(svg: &str) -> Option<xmldom::Document> {
    let markup = svg.strip_prefix('\u{FEFF}').unwrap_or(svg);
    let doc = xmldom::parse_from_string(markup).ok()?;
    let root = doc.document_element().and_then(|id| doc.element(id))?;
    (root.local_name == "svg").then_some(doc)
}

/// `getElementsByTagName(name)` under `base`, in document order, `base` itself left out.
fn elements_by_tag<'a>(
    doc: &'a xmldom::Document,
    base: usize,
    name: &str,
) -> Vec<&'a xmldom::Element> {
    let mut found = Vec::new();
    let mut stack: Vec<usize> = doc.children(base).iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        if let Some(el) = doc.element(id).filter(|el| el.tag_name == name) {
            found.push(el);
        }
        stack.extend(doc.children(id).iter().rev());
    }
    found
}

fn element_ids(doc: &xmldom::Document, name: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut stack = vec![xmldom::Document::ROOT];
    while let Some(id) = stack.pop() {
        if doc.element(id).is_some_and(|el| el.tag_name == name) {
            found.push(id);
        }
        stack.extend(doc.children(id).iter().rev());
    }
    found
}

/// `String.prototype.trim`.
fn trim(value: &[u16]) -> &[u16] {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space);
    let start = value.iter().position(|u| !space(u)).unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    &value[start..end]
}

/// `Number.parseFloat(text)`.
fn parse_float(text: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(text);
    let s = text.trim_start_matches(ops::is_js_space);
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    if s[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let int = digits(i);
    i += int;
    let mut frac = 0;
    if b.get(i) == Some(&b'.') {
        frac = digits(i + 1);
        if int > 0 || frac > 0 {
            i += 1 + frac;
        }
    }
    if int == 0 && frac == 0 {
        return f64::NAN;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
        let exp = digits(i + 1 + sign);
        if exp > 0 {
            i += 1 + sign + exp;
        }
    }
    let literal = s[..i].replace(".e", ".0e").replace(".E", ".0E");
    literal.parse().unwrap_or(f64::NAN)
}

/// `coord(value, fallback)`: a bare number, or a percentage as a fraction.
fn coord(value: Option<&[u16]>, fallback: f64) -> f64 {
    let Some(value) = value else {
        return fallback;
    };
    let trimmed = trim(value);
    if trimmed.last() == Some(&u16::from(b'%')) {
        return parse_float(trimmed) / 100.0;
    }
    let n = parse_float(trimmed);
    if n.is_finite() { n } else { fallback }
}

/// `readStops(gradient, profile)`, sorted by offset.
fn read_stops(
    doc: &xmldom::Document,
    gradient: usize,
    profile: &Option<String>,
) -> Result<Vec<(f64, Value)>, String> {
    let mut stops = Vec::new();
    for (i, stop) in elements_by_tag(doc, gradient, "stop")
        .into_iter()
        .enumerate()
    {
        let offset = coord(stop.get_attribute("offset"), if i == 0 { 0.0 } else { 1.0 });
        let input = stop
            .get_attribute("stop-color")
            .map_or_else(|| "#000000".to_owned(), String::from_utf16_lossy);
        let mut color = sg_color::parse_color(input, profile.clone())?;
        if let Some(opacity) = stop.get_attribute("stop-opacity") {
            let a = parse_float(opacity);
            if let (true, Some(fields)) = (a.is_finite(), color.as_object_mut()) {
                fields.insert("a".into(), js::number(a));
            }
        }
        stops.push((js_min(1.0, js_max(0.0, offset)), color));
    }
    js::sort(&mut stops, |a, b| a.0 - b.0);
    Ok(stops)
}

fn attr_value(value: Option<&[u16]>) -> Value {
    value.map_or(Value::Null, js::utf16_string)
}

/// Port of `parseSVGGradients` (`packages/core/src/vector/vectorize/svg/gradients.ts:83`).
pub fn parse_svg_gradients(svg: String, profile: Option<String>) -> Result<Value, String> {
    let mut entries: Vec<(Vec<u16>, Value)> = Vec::new();
    let Some(doc) = svg_document(&svg) else {
        return Ok(serde_json::json!({ "$map": [] }));
    };
    for kind in ["linear", "radial"] {
        for id in element_ids(&doc, &format!("{kind}Gradient")) {
            let Some(el) = doc.element(id) else { continue };
            let Some(key) = el.get_attribute("id").filter(|v| !v.is_empty()) else {
                continue;
            };
            let user =
                el.get_attribute("gradientUnits") == Some(&js_value::units("userSpaceOnUse"));
            let at =
                |name: &str, fallback: f64| js::number(coord(el.get_attribute(name), fallback));
            let stops = read_stops(&doc, id, &profile)?
                .into_iter()
                .map(|(offset, color)| serde_json::json!({ "offset": js::number(offset), "color": color }))
                .collect();
            let mut g = Map::new();
            g.insert("kind".into(), Value::from(kind));
            g.insert(
                "units".into(),
                Value::from(if user {
                    "userSpaceOnUse"
                } else {
                    "objectBoundingBox"
                }),
            );
            g.insert(
                "transform".into(),
                attr_value(el.get_attribute("gradientTransform")),
            );
            g.insert("stops".into(), Value::Array(stops));
            g.insert("x1".into(), at("x1", 0.0));
            g.insert("y1".into(), at("y1", 0.0));
            g.insert("x2".into(), at("x2", if user { 0.0 } else { 1.0 }));
            g.insert("y2".into(), at("y2", 0.0));
            g.insert("cx".into(), at("cx", 0.5));
            g.insert("cy".into(), at("cy", 0.5));
            g.insert("r".into(), at("r", 0.5));
            match entries.iter_mut().find(|(k, _)| k.as_slice() == key) {
                Some(entry) => entry.1 = Value::Object(g),
                None => entries.push((key.to_vec(), Value::Object(g))),
            }
        }
    }
    let pairs = entries
        .into_iter()
        .map(|(k, v)| Value::Array(vec![js::utf16_string(&k), v]))
        .collect();
    Ok(serde_json::json!({ "$map": Value::Array(pairs) }))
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

    #[test]
    fn reads_gradient_defs_by_id() {
        let svg = r#"<svg><linearGradient id="g"><stop offset="60%" stop-color="red"/><stop offset="0.2" stop-opacity="0.5"/></linearGradient></svg>"#;
        let map = parse_svg_gradients(svg.into(), None).unwrap_or_default();
        let gradient = &map["$map"][0][1];
        assert_eq!(map["$map"][0][0], json!("g"));
        assert_eq!(gradient["units"], json!("objectBoundingBox"));
        assert_eq!(gradient["x2"], json!(1));
        assert_eq!(gradient["stops"][0]["offset"], json!(0.2));
        assert_eq!(gradient["stops"][0]["color"]["a"], json!(0.5));
        assert_eq!(
            gradient["stops"][1]["color"],
            json!({ "r": 1, "g": 0, "b": 0, "a": 1 })
        );
        assert_eq!(
            parse_svg_gradients("<html/>".into(), None),
            Ok(json!({ "$map": [] }))
        );
    }
}
