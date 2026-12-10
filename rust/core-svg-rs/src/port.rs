//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/svg/`.
//!
//! Everything that takes a `SceneGraph`, a `SceneNode`, an export context or a filter builder
//! stays in TypeScript; `formatColor` and `formatSolidColor` convert colors with the shared
//! `sg-color` crate. Arguments arrive as [`JsValue`]s so that a
//! malformed one fails, or is converted, as JavaScript does it.

#![forbid(unsafe_code)]

use std::sync::LazyLock;

use js_value::{JsValue, ops, units};
use regex::Regex;
use serde_json::json;

use crate::js;

fn value(arg: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&arg.to_string())
}

/// V8's longest string, in UTF-16 code units.
const MAX_STRING_LENGTH: f64 = 536_870_888.0;

/// `'  '.repeat(count)`.
fn pad(count: f64) -> Result<Vec<u16>, String> {
    let n = if count.is_nan() { 0.0 } else { count.trunc() };
    if n < 0.0 || n.is_infinite() {
        return Err(format!(
            "RangeError: Invalid count value: {}",
            js::number_to_string(count)
        ));
    }
    if n * 2.0 > MAX_STRING_LENGTH {
        return Err("RangeError: Invalid string length".into());
    }
    Ok(vec![u16::from(b' '); n as usize * 2])
}

/// The code points of UTF-16 text, a lone surrogate as its own unit.
fn code_points(text: &[u16]) -> Vec<&[u16]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let pair = (0xD800..0xDC00).contains(&text[i])
            && text
                .get(i + 1)
                .is_some_and(|u| (0xDC00..0xE000).contains(u));
        let len = if pair { 2 } else { 1 };
        out.push(&text[i..i + len]);
        i += len;
    }
    out
}

/// `escapeXML`: XML 1.0's forbidden characters dropped (a vertical tab or form feed becomes a
/// line feed), then `escapeUTF8` from `entities`.
fn escape_xml(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    for point in code_points(text) {
        let unit = point[0];
        if point.len() == 1 {
            let allowed = matches!(unit, 0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD);
            if !allowed {
                if unit == 0x0B || unit == 0x0C {
                    out.push(u16::from(b'\n'));
                }
                continue;
            }
        }
        let entity = match unit {
            0x22 => "&quot;",
            0x26 => "&amp;",
            0x27 => "&apos;",
            0x3C => "&lt;",
            0x3E => "&gt;",
            _ => {
                out.extend_from_slice(point);
                continue;
            }
        };
        out.extend(units(entity));
    }
    out
}

/// `Object.entries(value)`; `null` and `undefined` throw.
fn entries(value: &JsValue) -> Result<Vec<(Vec<u16>, JsValue)>, String> {
    let indexed = |n: usize| units(&n.to_string());
    Ok(match value {
        JsValue::Undefined | JsValue::Null => {
            return Err("TypeError: Cannot convert undefined or null to object".into());
        }
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        JsValue::String(s) => s
            .iter()
            .enumerate()
            .map(|(i, u)| (indexed(i), JsValue::String(vec![*u])))
            .collect(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (indexed(i), v.clone()))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .enumerate()
            .map(|(i, b)| (indexed(i), JsValue::Number(f64::from(*b))))
            .collect(),
        _ => Vec::new(),
    })
}

fn render_attrs(attrs: &JsValue) -> Result<Vec<u16>, String> {
    let mut out = Vec::new();
    for (key, value) in entries(attrs)? {
        out.push(u16::from(b' '));
        out.extend(key);
        out.extend(units("=\""));
        out.extend(escape_xml(&ops::to_js_string(&value)?));
        out.push(u16::from(b'"'));
    }
    Ok(out)
}

fn is_text_content_tag(tag: &JsValue) -> bool {
    ["text", "tspan", "textPath"]
        .iter()
        .any(|t| *tag == JsValue::string(t))
}

fn render(node: &JsValue, indent: f64) -> Result<Vec<u16>, String> {
    let pad_units = pad(indent)?;
    let attrs = render_attrs(&ops::get(node, "attrs")?)?;
    let children = ops::get(node, "children")?;
    let length = ops::get(&children, "length")?;
    let tag_value = ops::get(node, "tag")?;
    let open = |tag: &[u16]| [pad_units.as_slice(), &[u16::from(b'<')], tag, &attrs].concat();
    let close = |tag: &[u16]| [units("</").as_slice(), tag, &[u16::from(b'>')]].concat();

    if ops::strict_equals(&length, &JsValue::Number(0.0)) {
        let tag = ops::to_js_string(&tag_value)?;
        return Ok([open(&tag), units("/>")].concat());
    }

    if is_text_content_tag(&tag_value) {
        let items = match &children {
            JsValue::Array(items) => items.clone(),
            JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
                .iter()
                .map(|b| JsValue::Number(f64::from(*b)))
                .collect(),
            _ => return Err("TypeError: node.children.map is not a function".into()),
        };
        let mut content = Vec::new();
        for child in &items {
            match child {
                JsValue::String(s) => content.extend(escape_xml(s)),
                _ => content.extend(render(child, 0.0)?),
            }
        }
        let tag = ops::to_js_string(&tag_value)?;
        return Ok([open(&tag), vec![u16::from(b'>')], content, close(&tag)].concat());
    }

    let first = ops::get(&children, "0")?;
    if ops::strict_equals(&length, &JsValue::Number(1.0))
        && let JsValue::String(text) = &first
    {
        let tag = ops::to_js_string(&tag_value)?;
        return Ok([
            open(&tag),
            vec![u16::from(b'>')],
            escape_xml(text),
            close(&tag),
        ]
        .concat());
    }

    let tag = ops::to_js_string(&tag_value)?;
    let mut lines = vec![[open(&tag), vec![u16::from(b'>')]].concat()];
    let items: Vec<JsValue> = match &children {
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::String(s) => code_points(s)
            .into_iter()
            .map(|p| JsValue::String(p.to_vec()))
            .collect(),
        JsValue::Map(map) => map
            .iter()
            .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        _ => return Err("TypeError: node.children is not iterable".into()),
    };
    for child in &items {
        match child {
            JsValue::String(s) => lines.push([pad(indent + 1.0)?, escape_xml(s)].concat()),
            _ => lines.push(render(child, indent + 1.0)?),
        }
    }
    lines.push([pad_units.clone(), close(&tag)].concat());
    Ok(lines.join(&u16::from(b'\n')))
}

/// Port of `solidFillOpacity` (`packages/core/src/io/formats/svg/defs.ts:109`).
pub fn solid_fill_opacity(
    fill: serde_json::Value,
    color_space: String,
    separate: Option<bool>,
) -> Result<serde_json::Value, String> {
    let fill = value(&fill)?;
    let solid = ops::get(&fill, "type")? == JsValue::string("SOLID");
    if !solid || (color_space == "display-p3" && !separate.unwrap_or(false)) {
        return Ok(js::undefined());
    }
    let alpha = round(ops::to_number(&ops::get(&fill, "opacity")?)?, None)?;
    Ok(if alpha < 1.0 {
        js::number(alpha)
    } else {
        js::undefined()
    })
}

/// Port of `noiseDensityTable` (`packages/core/src/io/formats/svg/grain.ts:30`).
pub fn noise_density_table(density: f64, mirrored: Option<bool>) -> Result<String, String> {
    let stored = f64::from(density as f32);
    let start = (25.0 - 25.0 * stored).floor();
    let count = (50.0 * stored).floor() + 1.0;
    let mut steps: Vec<&str> = (0..100)
        .map(|step| {
            let step = f64::from(step);
            if step >= start && step < start + count {
                "1"
            } else {
                "0"
            }
        })
        .collect();
    if mirrored.unwrap_or(false) {
        steps.reverse();
    }
    Ok(steps.join(" "))
}

/// `parseSVGDocument(svg)?.documentElement`, as an element of its document.
fn root_element(svg: &str) -> Option<xmldom::Element> {
    let markup = svg.strip_prefix('\u{FEFF}').unwrap_or(svg);
    let document = xmldom::parse_from_string(markup).ok()?;
    let root = document.element(document.document_element()?)?.clone();
    (root.local_name == "svg").then_some(root)
}

fn attribute(root: Option<&xmldom::Element>, name: &str) -> Option<Vec<u16>> {
    root?
        .get_attribute(name)
        .map(<[u16]>::to_vec)
        .filter(|v| !v.is_empty())
}

fn is_separator(u: u16) -> bool {
    u == u16::from(b',') || char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

/// `parseViewBoxValue`: four finite numbers, split on whitespace and commas, with a positive size.
fn parse_view_box_value(value: Option<Vec<u16>>) -> Option<[f64; 4]> {
    let value = value?;
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(ops::is_js_space);
    let start = value.iter().position(|u| !space(u)).unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |i| i + 1);
    let trimmed = &value[start..end.max(start)];
    let mut values = Vec::new();
    let (mut i, mut from) = (0, 0);
    while i < trimmed.len() {
        if is_separator(trimmed[i]) {
            values.push(ops::string_to_number(&trimmed[from..i]));
            while i < trimmed.len() && is_separator(trimmed[i]) {
                i += 1;
            }
            from = i;
        } else {
            i += 1;
        }
    }
    values.push(ops::string_to_number(&trimmed[from..]));
    if values.len() != 4 || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let [x, y, width, height] = [values[0], values[1], values[2], values[3]];
    (width > 0.0 && height > 0.0).then_some([x, y, width, height])
}

/// `Number.parseFloat(text)`.
fn parse_float(text: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(text);
    let s = text.trim_start_matches(ops::is_js_space);
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let negative = b.first() == Some(&b'-');
    if s[i..].starts_with("Infinity") {
        return if negative {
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

fn parse_svg_dimension(root: Option<&xmldom::Element>, name: &str) -> Option<f64> {
    let parsed = parse_float(&attribute(root, name)?);
    (parsed.is_finite() && parsed > 0.0).then_some(parsed)
}

fn rect_json([x, y, width, height]: [f64; 4]) -> serde_json::Value {
    json!({ "x": js::number(x), "y": js::number(y), "width": js::number(width), "height": js::number(height) })
}

/// Port of `parseSVGViewBox` (`packages/core/src/io/formats/svg/metadata.ts:23`).
pub fn parse_svg_view_box(svg: String) -> Result<Option<serde_json::Value>, String> {
    let root = root_element(&svg);
    Ok(parse_view_box_value(attribute(root.as_ref(), "viewBox")).map(rect_json))
}

/// Port of `parseSVGSize` (`packages/core/src/io/formats/svg/metadata.ts:34`).
pub fn parse_svg_size(
    svg: String,
    fallback: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let root = root_element(&svg);
    let view_box = parse_view_box_value(attribute(root.as_ref(), "viewBox"));
    let width = parse_svg_dimension(root.as_ref(), "width");
    let height = parse_svg_dimension(root.as_ref(), "height");
    if let (Some(width), Some(height)) = (width, height) {
        return Ok(json!({ "width": js::number(width), "height": js::number(height) }));
    }
    if let Some([_, _, width, height]) = view_box {
        return Ok(json!({ "width": js::number(width), "height": js::number(height) }));
    }
    if js::is_undefined(&fallback) {
        return Ok(json!({ "width": 24, "height": 24 }));
    }
    Ok(fallback)
}

/// Port of `svgRootId` (`packages/core/src/io/formats/svg/metadata.ts:45`).
pub fn svg_root_id(svg: String) -> Result<serde_json::Value, String> {
    let root = root_element(&svg);
    Ok(attribute(root.as_ref(), "id").map_or(serde_json::Value::Null, |id| js::utf16_string(&id)))
}

/// The start `isSVGMarkup` accepts: optional XML declaration, comments and doctype, then `<svg`.
/// JavaScript's `\s` and ASCII-only case folding are spelled out.
static SVG_START: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    let s = r"[\t\n\x0B\x0C\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]";
    Regex::new(&format!(
        r"^{s}*(?:<\?[xX][mM][lL][^>]*>{s}*)?(?:<!--(?s:.)*?-->{s}*)*(?:<![dD][oO][cC][tT][yY][pP][eE][^>]*>{s}*)?<[sS][vV][gG](?:{s}|>)"
    ))
});

/// Port of `isSVGMarkup` (`packages/core/src/io/formats/svg/metadata.ts:50`).
pub fn is_svg_markup(text: String) -> Result<bool, String> {
    let start = SVG_START.as_ref().map_err(ToString::to_string)?;
    Ok(start.is_match(&text) && root_element(&text).is_some())
}

/// Port of `renderSVGNode` (`packages/core/src/io/formats/svg/node.ts:52`).
pub fn render_svg_node(
    node: serde_json::Value,
    indent: Option<f64>,
) -> Result<serde_json::Value, String> {
    let node = value(&node)?;
    Ok(js::utf16_string(&render(&node, indent.unwrap_or(0.0))?))
}

/// Port of `round` (`packages/core/src/io/formats/svg/paths.ts:19`).
pub fn round(n: f64, decimals: Option<f64>) -> Result<f64, String> {
    let factor = ferrigura_jsmath::pow(10.0, decimals.unwrap_or(2.0));
    Ok(js::math_round(n * factor) / factor)
}

const CMD_CLOSE: u8 = 0;
const CMD_MOVE_TO: u8 = 1;
const CMD_LINE_TO: u8 = 2;
const CMD_QUAD_TO: u8 = 3;
const CMD_CUBIC_TO: u8 = 4;

/// Port of `geometryBlobToSVGPath` (`packages/core/src/io/formats/svg/paths.ts:28`).
pub fn geometry_blob_to_svg_path(
    blob: serde_json::Value,
    decimals: Option<f64>,
) -> Result<String, String> {
    let blob = value(&blob)?;
    if ops::strict_equals(&ops::get(&blob, "length")?, &JsValue::Number(0.0)) {
        return Ok(String::new());
    }
    let (JsValue::Bytes(bytes) | JsValue::Buffer(bytes)) = &blob else {
        return Err(
            "TypeError: First argument to DataView constructor must be an ArrayBuffer".into(),
        );
    };
    let decimals = decimals.unwrap_or(2.0);
    let float = |o: usize| -> Result<String, String> {
        let raw = bytes
            .get(o..o + 4)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .ok_or("RangeError: Offset is outside the bounds of the DataView")?;
        let v = f64::from(f32::from_le_bytes(raw));
        Ok(js::number_to_string(round(v, Some(decimals))?))
    };
    let points = |o: usize, n: usize| -> Result<String, String> {
        let coords = (0..n)
            .map(|i| float(o + 4 * i))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(coords.join(" "))
    };
    let mut parts = String::new();
    let mut o = 0;
    while o < bytes.len() {
        let cmd = bytes[o];
        o += 1;
        let (letter, count) = match cmd {
            CMD_CLOSE => ("Z", 0),
            CMD_MOVE_TO => ("M", 2),
            CMD_LINE_TO => ("L", 2),
            CMD_QUAD_TO => ("Q", 4),
            CMD_CUBIC_TO => ("C", 6),
            _ => return Ok(parts),
        };
        parts.push_str(letter);
        parts.push_str(&points(o, count)?);
        o += 4 * count;
    }
    Ok(parts)
}

/// `{ ...color, a }`: the own enumerable properties a spread copies, then `a`.
fn with_alpha(color: &JsValue, a: impl FnOnce() -> Result<f64, String>) -> Result<JsValue, String> {
    let mut painted = js_value::JsObject::new();
    let mut put = |i: usize, item: JsValue| {
        painted.insert(i.to_string().as_str(), item);
    };
    match color {
        JsValue::Object(o) => painted = o.clone(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .for_each(|(i, v)| put(i, v.clone())),
        JsValue::String(text) => text
            .iter()
            .enumerate()
            .for_each(|(i, u)| put(i, JsValue::String(vec![*u]))),
        JsValue::Bytes(b) | JsValue::Buffer(b) => {
            b.iter()
                .enumerate()
                .for_each(|(i, x)| put(i, JsValue::Number(f64::from(*x))));
        }
        _ => {}
    }
    painted.insert("a", JsValue::Number(a()?));
    Ok(JsValue::Object(painted))
}

fn marker(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

fn format_painted(
    color: &JsValue,
    opacity: f64,
    space: Option<&str>,
    document: String,
) -> Result<String, String> {
    let painted = with_alpha(color, || {
        Ok(ops::to_number(&ops::get(color, "a")?)? * opacity)
    })?;
    let painted = marker(&painted)?;
    if space.unwrap_or("srgb") == "display-p3" {
        return sg_color::color_to_profile_css(painted, document, "display-p3".into());
    }
    sg_color::color_to_hex(sg_color::convert_color(
        painted,
        document,
        "srgb".into(),
        None,
    )?)
}

/// Port of `formatColor` (`packages/core/src/io/formats/svg/defs.ts:73`).
pub fn format_color(
    color: serde_json::Value,
    opacity: serde_json::Value,
    color_space: Option<String>,
    document_space: Option<String>,
) -> Result<String, String> {
    let document = document_space.unwrap_or_else(|| "srgb".into());
    let color = value(&color)?;
    let opacity = match value(&opacity)? {
        JsValue::Undefined => 1.0,
        other => ops::to_number(&other)?,
    };
    format_painted(&color, opacity, color_space.as_deref(), document)
}

/// Port of `formatSolidColor` (`packages/core/src/io/formats/svg/defs.ts:92`).
pub fn format_solid_color(
    color: serde_json::Value,
    opacity: f64,
    color_space: String,
    document_space: Option<String>,
) -> Result<String, String> {
    let document = document_space.unwrap_or_else(|| "srgb".into());
    let color = value(&color)?;
    if color_space == "display-p3" {
        let opaque = with_alpha(&color, || Ok(1.0))?;
        return format_painted(&opaque, round(opacity, None)?, Some(&color_space), document);
    }
    format_painted(&color, 1.0, Some(&color_space), document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_as_js() {
        assert_eq!(round(-48.638388533945914, None), Ok(-48.64));
        assert_eq!(round(2.5, Some(0.0)), Ok(3.0));
        assert_eq!(round(-2.5, Some(0.0)), Ok(-2.0));
    }

    #[test]
    fn parses_floats_as_js() {
        let p = |s: &str| parse_float(&units(s));
        assert_eq!(p("  12.5px"), 12.5);
        assert_eq!(p("1.e2"), 100.0);
        assert_eq!(p(".5e"), 0.5);
        assert!(p(".e1").is_nan());
        assert_eq!(p("-Infinity"), f64::NEG_INFINITY);
    }

    #[test]
    fn splits_view_boxes() {
        let v = |s: &str| parse_view_box_value(Some(units(s)));
        assert_eq!(v("0 0 24 24"), Some([0.0, 0.0, 24.0, 24.0]));
        assert_eq!(v(" 0,0 , 24 24 "), Some([0.0, 0.0, 24.0, 24.0]));
        assert_eq!(v(",0 24 24"), Some([0.0, 0.0, 24.0, 24.0]));
        assert_eq!(v("0 24 24,"), None);
        assert_eq!(v("0 0 24"), None);
    }

    #[test]
    fn recognizes_svg_markup() {
        assert_eq!(is_svg_markup("<svg/>".into()), Ok(false));
        assert_eq!(
            is_svg_markup("<!-- a --> b --> <SVG xmlns='x'/>".into()),
            Ok(false)
        );
        assert_eq!(
            is_svg_markup("<?xml version='1.0'?>\n<svg></svg>".into()),
            Ok(true)
        );
        assert_eq!(is_svg_markup("<div/>".into()), Ok(false));
    }

    #[test]
    fn escapes_and_renders() {
        let node = json!({"tag": "text", "attrs": {"a": "<&>"}, "children": ["x\u{b}y"]});
        assert_eq!(
            render_svg_node(node, None),
            Ok(json!("<text a=\"&lt;&amp;&gt;\">x\ny</text>"))
        );
        let node = json!({"tag": "g", "attrs": {}, "children": [{"tag": "p", "attrs": {}, "children": []}]});
        assert_eq!(
            render_svg_node(node, Some(1.0)),
            Ok(json!("  <g>\n    <p/>\n  </g>"))
        );
    }

    #[test]
    fn colors_format_as_hex_or_display_p3() {
        let red = json!({ "r": 1, "g": 0, "b": 0, "a": 1 });
        let undefined = json!({ "$undefined": true });
        assert_eq!(
            format_color(red.clone(), undefined, None, None),
            Ok("#FF0000".into())
        );
        let p3 = format_solid_color(
            red.clone(),
            0.5,
            "display-p3".into(),
            Some("display-p3".into()),
        );
        assert_eq!(p3, Ok("color(display-p3 1 0 0 / 0.5)".into()));
        assert!(format_color(json!(null), json!(1), None, None).is_err());
    }
}
