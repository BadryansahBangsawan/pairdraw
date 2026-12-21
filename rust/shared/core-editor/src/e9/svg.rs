//! Reading SVG markup into layers: `io/formats/svg/import.ts` (`createSVGNodes`,
//! `prepareSVGImport`), `io/formats/svg/text/import.ts` (`createSVGText`),
//! `io/formats/svg/metadata.ts` (size, view box, root id), `vector/vectorize/svg/to-vectors.ts`
//! (`svgToVectorPaths`), `vector/vectorize/svg/gradients.ts` and `transform.ts`, and
//! `vector/vectorize/placement.ts` (`createPlacedVector`, `vectorizedPathPaints`).
//!
//! What an SVG draws is read by `core_svg_element::extract` (`icons/svg.ts`'s
//! `extractSVGContent`); its paths and texts are JSON in that crate's marker spelling.

use core_svg_element::extract::svg_content;
use core_svg_paint::parse_float;
use js_json::Json;
use js_value::{JsObject, JsValue, ops};
use pen::read::js::{array_at, from_serde, get, n, obj, s};
use scene_graph::matrix::{self, Mat3};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::local_transform_from_world;
use scene_graph::types::{Field, JsString, decode_node_patch};
use serde_json::Value;
use svgpath::SvgPath;

use crate::R;

/// What `createSVGNodes` is given besides the markup (`SVGImportOptions`).
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub name: Option<String>,
    pub default_color: Option<String>,
    pub profile: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub keep_empty: bool,
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `SVGViewportMapping`.
#[derive(Clone, Copy, Debug)]
struct Viewport {
    space: Rect,
    scale_x: f64,
    scale_y: f64,
    offset_x: f64,
    offset_y: f64,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn path_of(d: &str) -> SvgPath {
    SvgPath::new(&units(d))
}

// --- metadata.ts -----------------------------------------------------------------------------

/// `parseSVGDocument(svg)`: the document when it parses and its root is an `<svg>`.
fn svg_document(svg: &str) -> Option<xmldom::Document> {
    let markup = svg.strip_prefix('\u{FEFF}').unwrap_or(svg);
    let doc = xmldom::parse_from_string(markup).ok()?;
    let root = doc.document_element().and_then(|id| doc.element(id))?;
    (root.local_name == "svg").then_some(doc)
}

fn root_attribute(doc: &xmldom::Document, name: &str) -> Option<String> {
    let root = doc.document_element().and_then(|id| doc.element(id))?;
    root.get_attribute(name).map(String::from_utf16_lossy)
}

fn is_separator(c: char) -> bool {
    c == ',' || ops::is_js_space(c)
}

/// `Number(text)`.
fn js_number(text: &str) -> f64 {
    ops::to_number(&JsValue::string(text)).unwrap_or(f64::NAN)
}

/// `parseViewBoxValue(value)`.
fn view_box_of(value: Option<&str>) -> Option<Rect> {
    let value = value.filter(|v| !v.is_empty())?;
    let trimmed = value.trim_matches(ops::is_js_space);
    // `.split(/[\s,]+/)`: a run of separators splits once, and may leave an empty end.
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_separator = false;
    for c in trimmed.chars() {
        if is_separator(c) {
            if !in_separator {
                tokens.push(std::mem::take(&mut current));
                in_separator = true;
            }
        } else {
            in_separator = false;
            current.push(c);
        }
    }
    tokens.push(current);
    let numbers: Vec<f64> = tokens.iter().map(|t| js_number(t)).collect();
    if numbers.len() != 4 || numbers.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (width, height) = (numbers[2], numbers[3]);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some(Rect {
        x: numbers[0],
        y: numbers[1],
        width,
        height,
    })
}

fn dimension_of(doc: &xmldom::Document, name: &str) -> Option<f64> {
    let value = root_attribute(doc, name).filter(|v| !v.is_empty())?;
    let parsed = parse_float(&value);
    (parsed.is_finite() && parsed > 0.0).then_some(parsed)
}

/// `parseSVGViewBox(svg)`.
fn parse_view_box(doc: &xmldom::Document) -> Option<Rect> {
    view_box_of(root_attribute(doc, "viewBox").as_deref())
}

/// `parseSVGSize(svg, fallback)`.
fn parse_size(doc: &xmldom::Document, fallback: (f64, f64)) -> (f64, f64) {
    if let (Some(width), Some(height)) = (dimension_of(doc, "width"), dimension_of(doc, "height")) {
        return (width, height);
    }
    match parse_view_box(doc) {
        Some(view_box) => (view_box.width, view_box.height),
        None => fallback,
    }
}

// --- Values of the extractor's output -----------------------------------------------------------

/// A number field, in the marker spelling (`{"$num": "NaN"}` and so on).
fn num(value: &Value, key: &str) -> f64 {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::Object(o)) => match o.get("$num").and_then(Value::as_str) {
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            Some("-0") => -0.0,
            _ => f64::NAN,
        },
        _ => f64::NAN,
    }
}

fn string_at<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn is_undefined(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.contains_key("$undefined"))
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value.get(key) {
        Some(Value::Array(items)) => items,
        _ => &[],
    }
}

// --- transform.ts --------------------------------------------------------------------------------

/// `resolveSVGViewportMapping(svg, space, bounds, preserveAspectRatio)`.
fn viewport_mapping(
    doc: Option<&xmldom::Document>,
    space: Rect,
    bounds: (f64, f64),
    preserve_aspect_ratio: bool,
) -> Viewport {
    let scale_x = bounds.0 / space.width;
    let scale_y = bounds.1 / space.height;
    let plain = Viewport {
        space,
        scale_x,
        scale_y,
        offset_x: 0.0,
        offset_y: 0.0,
    };
    if !preserve_aspect_ratio {
        return plain;
    }
    let value = doc
        .and_then(|d| root_attribute(d, "preserveAspectRatio"))
        .unwrap_or_default();
    let value = value.trim_matches(ops::is_js_space);
    let tokens: Vec<&str> = value
        .split(ops::is_js_space)
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.contains(&"none") {
        return plain;
    }
    let align = tokens
        .iter()
        .find(|t| t.starts_with('x'))
        .copied()
        .unwrap_or("xMidYMid");
    let uniform = if tokens.contains(&"slice") {
        js_max(scale_x, scale_y)
    } else {
        js_min(scale_x, scale_y)
    };
    let remaining_x = bounds.0 - space.width * uniform;
    let remaining_y = bounds.1 - space.height * uniform;
    Viewport {
        space,
        scale_x: uniform,
        scale_y: uniform,
        offset_x: alignment_offset(align, remaining_x, true),
        offset_y: alignment_offset(align, remaining_y, false),
    }
}

/// `alignmentOffset(align, remaining, axis)`: the token is a slice of UTF-16 units.
fn alignment_offset(align: &str, remaining: f64, x_axis: bool) -> f64 {
    let units: Vec<u16> = align.encode_utf16().collect();
    let cut = units.len().min(4);
    let token = if x_axis { &units[..cut] } else { &units[cut..] };
    let token = String::from_utf16_lossy(token);
    if token.ends_with("Mid") {
        remaining / 2.0
    } else if token.ends_with("Max") {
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

/// `mapSVGPathToViewport(d, mapping)`.
fn map_path_to_viewport(d: &str, mapping: &Viewport) -> String {
    let mut path = path_of(d);
    path.translate(-mapping.space.x, Some(-mapping.space.y))
        .scale(mapping.scale_x, Some(mapping.scale_y))
        .translate(mapping.offset_x, Some(mapping.offset_y));
    path.to_js_string()
}

/// `applySVGTransformToPath(d, transform)`.
fn apply_transform_to_path(d: &str, transform: Option<&str>) -> String {
    match transform {
        None | Some("") | Some("none") => d.to_owned(),
        Some(transform) => {
            let mut path = path_of(d);
            path.transform(transform);
            path.to_js_string()
        }
    }
}

fn first_move(path: &mut SvgPath) -> Option<(f64, f64)> {
    path.abs();
    path.segments.iter().find(|seg| seg.cmd == b'M').map(|seg| {
        (
            seg.params.first().copied().unwrap_or(f64::NAN),
            seg.params.get(1).copied().unwrap_or(f64::NAN),
        )
    })
}

fn point_path(x: f64, y: f64) -> SvgPath {
    path_of(&format!(
        "M{} {}",
        js_json::number_to_string(x),
        js_json::number_to_string(y)
    ))
}

/// `transformSVGPoint(x, y, transform)`.
fn transform_point(x: f64, y: f64, transform: Option<&str>) -> (f64, f64) {
    let Some(transform) = transform.filter(|t| !t.is_empty()) else {
        return (x, y);
    };
    let mut path = point_path(x, y);
    path.transform(transform);
    first_move(&mut path).unwrap_or((x, y))
}

/// `mapSVGPointToViewport(x, y, elementTransform, gradientTransform, mapping)`.
fn map_point_to_viewport(
    x: f64,
    y: f64,
    element_transform: Option<&str>,
    gradient_transform: Option<&str>,
    mapping: &Viewport,
) -> (f64, f64) {
    let mut path = point_path(x, y);
    if let Some(t) = gradient_transform.filter(|t| !t.is_empty()) {
        path.transform(t);
    }
    if let Some(t) = element_transform.filter(|t| !t.is_empty()) {
        path.transform(t);
    }
    path.translate(-mapping.space.x, Some(-mapping.space.y))
        .scale(mapping.scale_x, Some(mapping.scale_y))
        .translate(mapping.offset_x, Some(mapping.offset_y));
    first_move(&mut path).unwrap_or((x, y))
}

// --- gradients.ts ----------------------------------------------------------------------------------

struct Gradient {
    radial: bool,
    user_space: bool,
    transform: Option<String>,
    /// `(offset, color)`, sorted by offset.
    stops: Vec<(f64, Value)>,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    cx: f64,
    cy: f64,
    r: f64,
}

fn trim_units(value: &[u16]) -> String {
    String::from_utf16_lossy(value)
        .trim_matches(ops::is_js_space)
        .to_owned()
}

/// `coord(value, fallback)`: a bare number, or a percentage as a fraction.
fn coord(value: Option<&[u16]>, fallback: f64) -> f64 {
    let Some(value) = value else {
        return fallback;
    };
    let trimmed = trim_units(value);
    if trimmed.ends_with('%') {
        return parse_float(&trimmed) / 100.0;
    }
    let parsed = parse_float(&trimmed);
    if parsed.is_finite() { parsed } else { fallback }
}

/// `getElementsByTagName(name)` under `base`, in document order, `base` itself left out.
fn elements_by_tag(doc: &xmldom::Document, base: usize, name: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut stack: Vec<usize> = doc.children(base).iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        if doc.element(id).is_some_and(|el| el.tag_name == name) {
            found.push(id);
        }
        stack.extend(doc.children(id).iter().rev());
    }
    found
}

fn read_stops(doc: &xmldom::Document, gradient: usize, profile: &str) -> R<Vec<(f64, Value)>> {
    let mut stops = Vec::new();
    for (i, stop) in elements_by_tag(doc, gradient, "stop")
        .into_iter()
        .enumerate()
    {
        let Some(stop) = doc.element(stop) else {
            continue;
        };
        let offset = coord(stop.get_attribute("offset"), if i == 0 { 0.0 } else { 1.0 });
        let input = stop
            .get_attribute("stop-color")
            .map_or_else(|| "#000000".to_owned(), String::from_utf16_lossy);
        let mut color = sg_color::parse_color(input, Some(profile.to_owned()))?;
        if let Some(opacity) = stop.get_attribute("stop-opacity") {
            let a = parse_float(&String::from_utf16_lossy(opacity));
            if let (true, Some(fields)) = (a.is_finite(), color.as_object_mut()) {
                fields.insert("a".into(), serde_json::json!(a));
            }
        }
        stops.push((js_min(1.0, js_max(0.0, offset)), color));
    }
    // `Array.prototype.sort` is stable.
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(stops)
}

/// `parseSVGGradients(svg, profile)`: by id, a later definition replacing an earlier one in place.
fn parse_gradients(doc: &xmldom::Document, profile: &str) -> R<Vec<(String, Gradient)>> {
    let mut map: Vec<(String, Gradient)> = Vec::new();
    for kind in ["linear", "radial"] {
        let name = format!("{kind}Gradient");
        for id in elements_by_tag(doc, xmldom::Document::ROOT, &name) {
            let Some(el) = doc.element(id) else { continue };
            let Some(key) = el
                .get_attribute("id")
                .filter(|v| !v.is_empty())
                .map(String::from_utf16_lossy)
            else {
                continue;
            };
            let user = el.get_attribute("gradientUnits") == Some(&units("userSpaceOnUse")[..]);
            let at = |name: &str, fallback: f64| coord(el.get_attribute(name), fallback);
            let gradient = Gradient {
                radial: kind == "radial",
                user_space: user,
                transform: el
                    .get_attribute("gradientTransform")
                    .map(String::from_utf16_lossy),
                stops: read_stops(doc, id, profile)?,
                x1: at("x1", 0.0),
                y1: at("y1", 0.0),
                x2: at("x2", if user { 0.0 } else { 1.0 }),
                y2: at("y2", 0.0),
                cx: at("cx", 0.5),
                cy: at("cy", 0.5),
                r: at("r", 0.5),
            };
            match map.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = gradient,
                None => map.push((key, gradient)),
            }
        }
    }
    Ok(map)
}

/// `gradientIdFromFill(fill)`.
fn gradient_id(fill: Option<&str>) -> Option<String> {
    let value = fill?.trim_matches(ops::is_js_space);
    if !value.starts_with("url(") || !value.ends_with(')') {
        return None;
    }
    let reference = value[4..value.len() - 1].trim_matches(ops::is_js_space);
    let id = reference.strip_prefix('#')?.trim_matches(ops::is_js_space);
    (!id.is_empty() && !id.contains(' ')).then(|| id.to_owned())
}

fn gradient_transform_value(t: sg_gradient::GradientTransform) -> JsValue {
    obj(sg_gradient::KEYS
        .iter()
        .zip(t)
        .map(|(key, value)| (*key, n(value)))
        .collect())
}

/// `resolveGradientFill(fillRef, gradients, elementTransform, viewport, nodeBounds)`.
fn resolve_gradient_fill(
    fill_ref: Option<&str>,
    gradients: &[(String, Gradient)],
    element_transform: Option<&str>,
    viewport: &Viewport,
    bounds: Rect,
) -> Option<JsValue> {
    let id = gradient_id(fill_ref)?;
    let (_, grad) = gradients.iter().find(|(key, _)| *key == id)?;
    if grad.stops.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }
    let to_local = |px: f64, py: f64| -> (f64, f64) {
        let mapped = if grad.user_space {
            map_point_to_viewport(
                px,
                py,
                element_transform,
                grad.transform.as_deref(),
                viewport,
            )
        } else {
            let boxed = transform_point(px, py, grad.transform.as_deref());
            (
                bounds.x + boxed.0 * bounds.width,
                bounds.y + boxed.1 * bounds.height,
            )
        };
        (
            (mapped.0 - bounds.x) / bounds.width,
            (mapped.1 - bounds.y) / bounds.height,
        )
    };
    let base_color = from_serde(&grad.stops[0].1);
    let stops = JsValue::Array(
        grad.stops
            .iter()
            .map(|(offset, color)| {
                obj(vec![("color", from_serde(color)), ("position", n(*offset))])
            })
            .collect(),
    );
    let (kind, transform) = if grad.radial {
        let center = to_local(grad.cx, grad.cy);
        let edge_x = to_local(grad.cx + grad.r, grad.cy);
        let edge_y = to_local(grad.cx, grad.cy + grad.r);
        (
            "GRADIENT_RADIAL",
            sg_gradient::elliptical_gradient_transform(center, edge_x, edge_y),
        )
    } else {
        let start = to_local(grad.x1, grad.y1);
        let end = to_local(grad.x2, grad.y2);
        // SVG bands run square to the line in the gradient's own units.
        let across_end = to_local(grad.x1 - (grad.y2 - grad.y1), grad.y1 + (grad.x2 - grad.x1));
        (
            "GRADIENT_LINEAR",
            sg_gradient::linear_gradient_transform_from_axes(
                start,
                end,
                (across_end.0 - start.0, across_end.1 - start.1),
            ),
        )
    };
    Some(obj(vec![
        ("type", s(kind)),
        ("color", base_color),
        ("opacity", n(1.0)),
        ("visible", JsValue::Bool(true)),
        ("gradientStops", stops),
        ("gradientTransform", gradient_transform_value(transform)),
    ]))
}

// --- to-vectors.ts -------------------------------------------------------------------------------

fn black() -> JsValue {
    pen::read::js::black()
}

fn network_rect(network: &JsValue) -> R<Rect> {
    let json: Value = serde_json::from_str(&js_value::to_marker_json(network))
        .map_err(|error| error.to_string())?;
    let bounds = core_vector::compute_accurate_bounds(json)?;
    Ok(Rect {
        x: num(&bounds, "x"),
        y: num(&bounds, "y"),
        width: num(&bounds, "width"),
        height: num(&bounds, "height"),
    })
}

fn parse_path_network(d: &str, fill_rule: &str, include_open: bool) -> R<JsValue> {
    let network = sg_parse_path::parse_svg_path(
        d.to_owned(),
        Value::from(fill_rule),
        serde_json::json!({ "includeOpenRegions": include_open }),
    )?;
    Ok(from_serde(&network))
}

fn color_of(text: &str, profile: &str) -> R<JsValue> {
    Ok(from_serde(&sg_color::parse_color(
        text.to_owned(),
        Some(profile.to_owned()),
    )?))
}

/// `resolveFill(path, defaultColor, profile)`.
fn resolve_fill(path: &Value, default_color: &str, profile: &str) -> R<Vec<JsValue>> {
    let fill = string_at(path, "fill");
    let solid = |color: JsValue, opacity: f64| {
        obj(vec![
            ("type", s("SOLID")),
            ("color", color),
            ("opacity", n(opacity)),
            ("visible", JsValue::Bool(true)),
        ])
    };
    match fill {
        Some(fill) if !fill.is_empty() && fill != "none" => {
            let color = if fill == "currentColor" {
                color_of(default_color, profile)?
            } else {
                color_of(fill, profile)?
            };
            Ok(vec![solid(color, num(path, "fillOpacity"))])
        }
        None if string_at(path, "stroke").is_none_or(str::is_empty) => {
            Ok(vec![solid(color_of(default_color, profile)?, 1.0)])
        }
        _ => Ok(Vec::new()),
    }
}

/// `STROKE_CAP_MAP` and `STROKE_JOIN_MAP` of `icons/path-style.ts`.
fn stroke_cap(cap: &str) -> &'static str {
    match cap {
        "round" => "ROUND",
        "square" => "SQUARE",
        _ => "NONE",
    }
}

fn stroke_join(join: &str) -> &'static str {
    match join {
        "round" => "ROUND",
        "bevel" => "BEVEL",
        _ => "MITER",
    }
}

/// `resolveStrokes(path, defaultColor, strokeScale, profile)`.
fn resolve_strokes(
    path: &Value,
    default_color: &str,
    stroke_scale: f64,
    profile: &str,
) -> R<Vec<JsValue>> {
    let Some(stroke) = string_at(path, "stroke").filter(|v| !v.is_empty() && *v != "none") else {
        return Ok(Vec::new());
    };
    let color = if stroke == "currentColor" {
        color_of(default_color, profile)?
    } else {
        color_of(stroke, profile)?
    };
    Ok(vec![obj(vec![
        ("type", s("SOLID")),
        ("color", color),
        ("weight", n(num(path, "strokeWidth") * stroke_scale)),
        ("opacity", n(num(path, "strokeOpacity"))),
        ("visible", JsValue::Bool(true)),
        ("align", s("CENTER")),
        (
            "cap",
            s(stroke_cap(string_at(path, "strokeCap").unwrap_or(""))),
        ),
        (
            "join",
            s(stroke_join(string_at(path, "strokeJoin").unwrap_or(""))),
        ),
    ])])
}

/// A clip region as networks in the target space (`VectorizedClip`).
struct Clip {
    id: String,
    visible: bool,
    shapes: Vec<(JsValue, bool)>,
}

/// `clipNetwork(clipPath, units, viewport, objectBounds)`.
fn clip_network(
    clip_path: &Value,
    units_name: &str,
    viewport: &Viewport,
    object_bounds: Option<Rect>,
) -> R<JsValue> {
    let d = string_at(clip_path, "d").unwrap_or("");
    let fill_rule = string_at(clip_path, "fillRule").unwrap_or("NONZERO");
    let transform = string_at(clip_path, "transform");
    let mut data = apply_transform_to_path(d, transform);
    if let (true, Some(bounds)) = (units_name == "objectBoundingBox", object_bounds) {
        let mut path = path_of(&data);
        path.scale(bounds.width, Some(bounds.height))
            .translate(bounds.x, Some(bounds.y));
        data = path.to_js_string();
        return parse_path_network(&data, fill_rule, true);
    }
    parse_path_network(&map_path_to_viewport(&data, viewport), fill_rule, true)
}

/// `vectorizeClips(clipPaths, viewport, objectBounds)`, without the cache: a cached result equals
/// the one computed again.
fn vectorize_clips(
    clip_paths: &Value,
    viewport: &Viewport,
    object_bounds: Option<Rect>,
) -> R<Option<Vec<Clip>>> {
    let Value::Array(regions) = clip_paths else {
        return Ok(None);
    };
    let mut clips = Vec::new();
    for region in regions {
        let units_name = string_at(region, "units").unwrap_or("userSpaceOnUse");
        let mut shapes = Vec::new();
        if !(units_name == "objectBoundingBox" && object_bounds.is_none()) {
            for clip_path in list(region, "paths") {
                shapes.push((
                    clip_network(clip_path, units_name, viewport, object_bounds)?,
                    clip_path.get("visible") == Some(&Value::Bool(true)),
                ));
            }
        }
        clips.push(Clip {
            id: string_at(region, "id").unwrap_or("").to_owned(),
            visible: region.get("visible") == Some(&Value::Bool(true)),
            shapes,
        });
    }
    Ok(Some(clips))
}

/// An element a layer is made of (`SVGElementLayer`).
struct Layer {
    key: f64,
    name: Option<String>,
    opacity: f64,
    visible: bool,
    clip: Option<usize>,
    source: Value,
}

fn layers_of(value: &Value) -> Vec<Layer> {
    list(value, "elements")
        .iter()
        .map(|element| Layer {
            key: num(element, "key"),
            name: string_at(element, "name").map(str::to_owned),
            opacity: num(element, "opacity"),
            visible: element.get("visible") == Some(&Value::Bool(true)),
            clip: match element.get("clip") {
                Some(Value::Number(i)) => i.as_u64().and_then(|i| usize::try_from(i).ok()),
                _ => None,
            },
            source: element.clone(),
        })
        .collect()
}

struct Path {
    network: JsValue,
    fills: Vec<JsValue>,
    strokes: Vec<JsValue>,
    clips: Option<Vec<Clip>>,
    elements: Vec<Layer>,
}

struct Run {
    text: String,
    font_family: Option<String>,
    font_size: f64,
    font_weight: f64,
    italic: bool,
    letter_spacing: f64,
    text_decoration: String,
    fills: Vec<JsValue>,
    source: Value,
}

struct Piece {
    x: f64,
    y: f64,
    anchor: String,
    runs: Vec<Run>,
    source: Value,
}

struct Text {
    pieces: Vec<Piece>,
    matrix: Mat3,
    clips: Option<Vec<Clip>>,
    elements: Vec<Layer>,
    path_index: usize,
}

/// What `prepareSVGImport` returns (`SVGImportData`, without the content bounds an import never reads).
struct Prepared {
    width: f64,
    height: f64,
    name: Option<String>,
    sized: bool,
    paths: Vec<Path>,
    texts: Vec<Text>,
}

/// `transformMatrix(transform, viewport)`.
fn transform_matrix(transform: Option<&str>, viewport: &Viewport) -> Mat3 {
    let mapped = map_path_to_viewport(
        &apply_transform_to_path("M0 0M1 0M0 1", transform),
        viewport,
    );
    let mut path = path_of(&mapped);
    path.abs();
    let points: Vec<(f64, f64)> = path
        .segments
        .iter()
        .filter(|seg| seg.cmd == b'M')
        .map(|seg| {
            (
                seg.params.first().copied().unwrap_or(f64::NAN),
                seg.params.get(1).copied().unwrap_or(f64::NAN),
            )
        })
        .collect();
    let origin = points.first().copied().unwrap_or((0.0, 0.0));
    let unit_x = points.get(1).copied().unwrap_or((1.0, 0.0));
    let unit_y = points.get(2).copied().unwrap_or((0.0, 1.0));
    [
        unit_x.0 - origin.0,
        unit_y.0 - origin.0,
        origin.0,
        unit_x.1 - origin.1,
        unit_y.1 - origin.1,
        origin.1,
        0.0,
        0.0,
        1.0,
    ]
}

fn run_of(value: &Value, default_color: &str, profile: &str) -> R<Run> {
    let fill = string_at(value, "fill");
    let color = match fill {
        None | Some("currentColor") => color_of(default_color, profile)?,
        Some(fill) => color_of(fill, profile)?,
    };
    Ok(Run {
        text: string_at(value, "text").unwrap_or("").to_owned(),
        font_family: string_at(value, "fontFamily").map(str::to_owned),
        font_size: num(value, "fontSize"),
        font_weight: num(value, "fontWeight"),
        italic: value.get("italic") == Some(&Value::Bool(true)),
        letter_spacing: num(value, "letterSpacing"),
        text_decoration: string_at(value, "textDecoration")
            .unwrap_or("NONE")
            .to_owned(),
        fills: vec![obj(vec![
            ("type", s("SOLID")),
            ("color", color),
            ("opacity", n(num(value, "fillOpacity"))),
            ("visible", JsValue::Bool(true)),
        ])],
        source: value.clone(),
    })
}

/// `svgToVectorPaths(svgText, bounds, { defaultColor, preserveAspectRatio, profile })`, the
/// extraction half: the paths and texts before serialization.
fn to_vectors(
    source: &str,
    doc: Option<&xmldom::Document>,
    bounds: (f64, f64),
    default_color: &str,
    preserve_aspect_ratio: bool,
    profile: &str,
) -> R<Option<(Vec<Path>, Vec<Text>)>> {
    let (paths, texts) = svg_content(source);
    if paths.is_empty() && texts.is_empty() {
        return Ok(None);
    }
    let space = match doc.and_then(parse_view_box) {
        Some(view_box) => view_box,
        None => {
            let (width, height) = doc.map_or((24.0, 24.0), |d| parse_size(d, (24.0, 24.0)));
            Rect {
                x: 0.0,
                y: 0.0,
                width,
                height,
            }
        }
    };
    if space.width <= 0.0 || space.height <= 0.0 {
        return Ok(None);
    }
    let gradients = match doc {
        Some(doc) => parse_gradients(doc, profile)?,
        None => Vec::new(),
    };
    let viewport = viewport_mapping(doc, space, bounds, preserve_aspect_ratio);
    let stroke_scale = js_min(viewport.scale_x, viewport.scale_y);

    let mut vectorized = Vec::new();
    for path in &paths {
        let fill_rule = string_at(path, "fillRule").unwrap_or("NONZERO");
        let transform = string_at(path, "transform");
        let path_data = apply_transform_to_path(string_at(path, "d").unwrap_or(""), transform);
        let scaled = map_path_to_viewport(&path_data, &viewport);
        let solid_fills = resolve_fill(path, default_color, profile)?;
        let strokes = resolve_strokes(path, default_color, stroke_scale, profile)?;
        let network = parse_path_network(
            &scaled,
            fill_rule,
            !solid_fills.is_empty() && strokes.is_empty(),
        )?;
        let path_bounds = network_rect(&network)?;
        let gradient_fill = if gradients.is_empty() {
            None
        } else {
            resolve_gradient_fill(
                string_at(path, "fill"),
                &gradients,
                transform,
                &viewport,
                path_bounds,
            )
        };
        let clips = match path.get("clipPaths") {
            Some(clip_paths) if !is_undefined(clip_paths) => {
                vectorize_clips(clip_paths, &viewport, Some(path_bounds))?
            }
            _ => None,
        };
        let fills = match gradient_fill {
            Some(mut fill) => {
                pen::read::js::set(&mut fill, "opacity", n(num(path, "fillOpacity")));
                vec![fill]
            }
            None => solid_fills,
        };
        vectorized.push(Path {
            network,
            fills,
            strokes,
            clips,
            elements: layers_of(path),
        });
    }

    let mut vector_texts = Vec::new();
    for text in &texts {
        let mut pieces = Vec::new();
        for piece in list(text, "pieces") {
            let mut runs = Vec::new();
            for run in list(piece, "runs") {
                runs.push(run_of(run, default_color, profile)?);
            }
            pieces.push(Piece {
                x: num(piece, "x"),
                y: num(piece, "y"),
                anchor: string_at(piece, "anchor").unwrap_or("start").to_owned(),
                runs,
                source: piece.clone(),
            });
        }
        let clips = match text.get("clipPaths") {
            Some(clip_paths) if !is_undefined(clip_paths) => {
                vectorize_clips(clip_paths, &viewport, None)?
            }
            _ => None,
        };
        vector_texts.push(Text {
            pieces,
            matrix: transform_matrix(string_at(text, "transform"), &viewport),
            clips,
            elements: layers_of(text),
            path_index: match text.get("pathIndex") {
                Some(Value::Number(i)) => i
                    .as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .unwrap_or(0),
                _ => 0,
            },
        });
    }
    Ok(Some((vectorized, vector_texts)))
}

/// `SVGVectorizeResult`'s paths and tight content bounds (`svgToVectorPaths`), as the vectorize
/// service's apply path reads them (`core_editor::e5::vectorize::Vectorized`).
#[derive(Clone, Debug)]
pub struct SvgVectorizeResult {
    /// `js_json::Json` objects shaped like TS `VectorizedPath`: `vectorNetwork`, `fills`,
    /// `strokes`, optional `clips`, `elements`.
    pub paths: Vec<Json>,
    /// `contentBounds`: `{ x, y, width, height }`.
    pub content_bounds: (f64, f64, f64, f64),
}

/// `isSVGPathShown(path)`: every element of the path is visible.
fn path_shown(path: &Path) -> bool {
    path.elements.iter().all(|element| element.visible)
}

/// `unionPathBounds(paths)`: `computeBounds` of the shown paths with positive width and height.
fn union_path_bounds(paths: &[Path]) -> R<Rect> {
    let mut rects = Vec::new();
    for path in paths.iter().filter(|path| path_shown(path)) {
        let rect = network_rect(&path.network)?;
        if rect.width > 0.0 && rect.height > 0.0 {
            rects.push(scene_graph::scene::coordinate::Bounds {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            });
        }
    }
    let bounds = scene_graph::scene::geometry::compute_bounds(&rects);
    Ok(Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
    })
}

/// `Path` as a `VectorizedPath` JS value: the driver's `encode` writes `clips` as `undefined`
/// when there are none, as TS's object literal holds it.
fn path_value(path: &Path) -> JsValue {
    obj(vec![
        ("vectorNetwork", path.network.clone()),
        ("fills", JsValue::Array(path.fills.clone())),
        ("strokes", JsValue::Array(path.strokes.clone())),
        (
            "clips",
            match &path.clips {
                Some(clips) => clips_value(clips),
                None => JsValue::Undefined,
            },
        ),
        ("elements", elements_value(&path.elements)),
    ])
}

fn clips_value(clips: &[Clip]) -> JsValue {
    JsValue::Array(
        clips
            .iter()
            .map(|clip| {
                obj(vec![
                    ("id", s(&clip.id)),
                    ("visible", JsValue::Bool(clip.visible)),
                    (
                        "shapes",
                        JsValue::Array(
                            clip.shapes
                                .iter()
                                .map(|(network, visible)| {
                                    obj(vec![
                                        ("network", network.clone()),
                                        ("visible", JsValue::Bool(*visible)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    )
}

fn elements_value(elements: &[Layer]) -> JsValue {
    JsValue::Array(
        elements
            .iter()
            .map(|layer| from_serde(&layer.source))
            .collect(),
    )
}

/// A `JsValue` as plain `js_json::Json` (numbers keep NaN, strings keep their UTF-16 units).
fn plain_json(value: &JsValue) -> Json {
    match value {
        JsValue::Null | JsValue::Undefined => Json::Null,
        JsValue::Bool(b) => Json::Bool(*b),
        JsValue::Number(n) => Json::Num(*n),
        JsValue::String(units) => Json::Str(units.clone()),
        JsValue::Array(items) => Json::Arr(items.iter().map(plain_json).collect()),
        JsValue::Object(object) => Json::Obj(
            object
                .iter()
                .map(|(key, value)| (key.to_vec(), plain_json(value)))
                .collect(),
        ),
        _ => Json::Null,
    }
}

/// `Path` as the public `js_json::Json` `VectorizedPath` (no `clips` key when there are none).
fn path_json(path: &Path) -> Json {
    let key = |name: &str| name.encode_utf16().collect::<Vec<u16>>();
    let mut entries = vec![
        (key("vectorNetwork"), plain_json(&path.network)),
        (
            key("fills"),
            plain_json(&JsValue::Array(path.fills.clone())),
        ),
        (
            key("strokes"),
            plain_json(&JsValue::Array(path.strokes.clone())),
        ),
    ];
    if let Some(clips) = &path.clips {
        entries.push((key("clips"), plain_json(&clips_value(clips))));
    }
    entries.push((key("elements"), plain_json(&elements_value(&path.elements))));
    Json::Obj(entries)
}

/// `{ ...piece, runs: [{ ...run, fills }] }` for one text piece.
fn piece_value(piece: &Piece) -> JsValue {
    let mut entries = JsObject::new();
    if let Value::Object(map) = &piece.source {
        for (key, value) in map {
            if key == "runs" {
                entries.insert(
                    key.as_str(),
                    JsValue::Array(piece.runs.iter().map(run_value).collect()),
                );
            } else {
                entries.insert(key.as_str(), from_serde(value));
            }
        }
    }
    JsValue::Object(entries)
}

/// `{ ...run, fills: resolveTextFill(run, defaultColor, profile) }`.
fn run_value(run: &Run) -> JsValue {
    let mut entries = JsObject::new();
    if let Value::Object(map) = &run.source {
        for (key, value) in map {
            entries.insert(key.as_str(), from_serde(value));
        }
    }
    entries.insert("fills", JsValue::Array(run.fills.clone()));
    JsValue::Object(entries)
}

/// `VectorizedText`, with its pieces, matrix, clips, elements and `pathIndex`.
fn text_value(text: &Text) -> JsValue {
    obj(vec![
        (
            "pieces",
            JsValue::Array(text.pieces.iter().map(piece_value).collect()),
        ),
        (
            "matrix",
            JsValue::Array(text.matrix.iter().map(|n| JsValue::Number(*n)).collect()),
        ),
        (
            "clips",
            match &text.clips {
                Some(clips) => clips_value(clips),
                None => JsValue::Undefined,
            },
        ),
        ("elements", elements_value(&text.elements)),
        ("pathIndex", JsValue::Number(text.path_index as f64)),
    ])
}

struct Vectorized {
    paths: Vec<Path>,
    texts: Vec<Text>,
    content_bounds: Rect,
}

fn vectorize(
    source: &str,
    width: f64,
    height: f64,
    default_color: &str,
    preserve_aspect_ratio: bool,
    profile: &str,
) -> R<Option<Vectorized>> {
    let doc = svg_document(source);
    let Some((paths, texts)) = to_vectors(
        source,
        doc.as_ref(),
        (width, height),
        default_color,
        preserve_aspect_ratio,
        profile,
    )?
    else {
        return Ok(None);
    };
    let content_bounds = union_path_bounds(&paths)?;
    Ok(Some(Vectorized {
        paths,
        texts,
        content_bounds,
    }))
}

/// `svgToVectorPaths(svgText, bounds, options)`: the vector networks of the SVG's paths and the
/// tight bounds of their geometry, or `None` when the markup draws nothing or has an empty
/// coordinate space. `preserve_aspect_ratio` defaults to `false` in TS; the caller passes it.
pub fn svg_to_vector_paths(
    source: &str,
    width: f64,
    height: f64,
    default_color: Option<&str>,
    preserve_aspect_ratio: bool,
    profile: Option<&str>,
) -> R<Option<SvgVectorizeResult>> {
    let default_color = default_color.unwrap_or("#000000");
    let profile = profile.unwrap_or("srgb");
    let Some(Vectorized {
        paths,
        content_bounds: bounds,
        ..
    }) = vectorize(
        source,
        width,
        height,
        default_color,
        preserve_aspect_ratio,
        profile,
    )?
    else {
        return Ok(None);
    };
    Ok(Some(SvgVectorizeResult {
        paths: paths.iter().map(path_json).collect(),
        content_bounds: (bounds.x, bounds.y, bounds.width, bounds.height),
    }))
}

/// The full `SVGVectorizeResult` value (`paths`, `texts`, `contentBounds`) for the E9 driver's
/// `svgToVectorPaths` op, with TS's `undefined` markers in the marker encoding.
pub(crate) fn svg_to_vector_paths_value(
    source: &str,
    width: f64,
    height: f64,
    default_color: Option<&str>,
    preserve_aspect_ratio: bool,
    profile: Option<&str>,
) -> R<JsValue> {
    let default_color = default_color.unwrap_or("#000000");
    let profile = profile.unwrap_or("srgb");
    let Some(Vectorized {
        paths,
        texts,
        content_bounds: bounds,
    }) = vectorize(
        source,
        width,
        height,
        default_color,
        preserve_aspect_ratio,
        profile,
    )?
    else {
        return Ok(JsValue::Null);
    };
    Ok(obj(vec![
        (
            "paths",
            JsValue::Array(paths.iter().map(path_value).collect()),
        ),
        (
            "texts",
            JsValue::Array(texts.iter().map(text_value).collect()),
        ),
        (
            "contentBounds",
            obj(vec![
                ("x", n(bounds.x)),
                ("y", n(bounds.y)),
                ("width", n(bounds.width)),
                ("height", n(bounds.height)),
            ]),
        ),
    ]))
}

/// `prepareSVGImport(source, options)`: the layers SVG markup draws, or `None` when it does not
/// parse as SVG.
fn prepare(source: &str, options: &Options) -> R<Option<Prepared>> {
    let Some(doc) = svg_document(source) else {
        return Ok(None);
    };
    let sized = parse_size(&doc, (0.0, 0.0)).0 > 0.0;
    let (width, height) = parse_size(&doc, (24.0, 24.0));
    let default_color = options.default_color.as_deref().unwrap_or("#000000");
    let profile = options.profile.as_deref().unwrap_or("srgb");
    let (paths, texts) = to_vectors(
        source,
        Some(&doc),
        (width, height),
        default_color,
        true,
        profile,
    )?
    .unwrap_or_default();
    Ok(Some(Prepared {
        width,
        height,
        name: root_attribute(&doc, "id").filter(|id| !id.is_empty()),
        sized,
        paths,
        texts,
    }))
}

// --- import.ts and text/import.ts ------------------------------------------------------------

fn patch(entries: Vec<(&str, JsValue)>) -> R<scene_graph::types::NodePatch> {
    decode_node_patch(&js_value::to_marker_json(&obj(entries)))
}

fn key(id: &str) -> JsString {
    pen::read::js::key(id)
}

fn id_text(id: &JsString) -> String {
    pen::read::js::units_text(&id.0)
}

fn create_group(g: &mut Graph, parent: &str, mut props: Vec<(&str, JsValue)>) -> R<String> {
    let mut entries = vec![("x", n(0.0)), ("y", n(0.0))];
    entries.append(&mut props);
    let id = g.create_node("GROUP", &key(parent), &patch(entries)?)?;
    Ok(id_text(&id))
}

/// Pushes `id` unless it is there (a `Set`).
fn remember(ids: &mut Vec<String>, id: &str) {
    if !ids.iter().any(|known| known == id) {
        ids.push(id.to_owned());
    }
}

/// `createClipGroup(graph, parentId, clip, parentIds)`.
fn create_clip_group(
    g: &mut Graph,
    parent: &str,
    clip: &Clip,
    parent_ids: &mut Vec<String>,
) -> R<String> {
    let group = create_group(g, parent, vec![("name", s("Clip path group"))])?;
    let mask = create_group(
        g,
        &group,
        vec![
            ("name", s(&clip.id)),
            ("isMask", JsValue::Bool(true)),
            ("maskType", s("VECTOR")),
            ("visible", JsValue::Bool(clip.visible)),
        ],
    )?;
    for (network, visible) in &clip.shapes {
        create_placed_vector(
            g,
            &mask,
            network,
            vec![
                ("name", s("Vector")),
                ("visible", JsValue::Bool(*visible)),
                (
                    "fills",
                    JsValue::Array(vec![obj(vec![
                        ("type", s("SOLID")),
                        ("color", black()),
                        ("opacity", n(1.0)),
                        ("visible", JsValue::Bool(true)),
                    ])]),
                ),
            ],
        )?;
    }
    remember(parent_ids, &mask);
    Ok(group)
}

/// `createPlacedVector(graph, parentId, network, props)`: the layer, or `None` for an empty network.
fn create_placed_vector(
    g: &mut Graph,
    parent: &str,
    network: &JsValue,
    props: Vec<(&str, JsValue)>,
) -> R<Option<String>> {
    let vertices = array_at(network, "vertices").unwrap_or(&[]);
    if vertices.is_empty() {
        return Ok(None);
    }
    let bounds = network_rect(network)?;
    let moved: Vec<JsValue> = vertices
        .iter()
        .map(|vertex| {
            let mut vertex = vertex.clone();
            let x = pen::read::js::number_at(&vertex, "x").unwrap_or(f64::NAN);
            let y = pen::read::js::number_at(&vertex, "y").unwrap_or(f64::NAN);
            pen::read::js::set(&mut vertex, "x", n(x - bounds.x));
            pen::read::js::set(&mut vertex, "y", n(y - bounds.y));
            vertex
        })
        .collect();
    let mut normalized = obj(vec![("vertices", JsValue::Array(moved))]);
    for field in ["segments", "regions"] {
        if let Some(value) = get(network, field) {
            pen::read::js::set(&mut normalized, field, value.clone());
        }
    }
    let mut entries = vec![
        ("x", n(bounds.x)),
        ("y", n(bounds.y)),
        ("width", n(bounds.width)),
        ("height", n(bounds.height)),
        ("vectorNetwork", normalized),
    ];
    entries.extend(props);
    let id = g.create_node("VECTOR", &key(parent), &patch(entries)?)?;
    Ok(Some(id_text(&id)))
}

/// `vectorizedPathPaints(path)`.
fn path_paints(path: &Path) -> Vec<(&'static str, JsValue)> {
    let mut paints = vec![
        ("fillGeometry", JsValue::Array(Vec::new())),
        ("fills", JsValue::Array(path.fills.clone())),
        ("strokes", JsValue::Array(path.strokes.clone())),
    ];
    if let Some(stroke) = path.strokes.first() {
        let cap = pen::read::js::text_at(stroke, "cap").unwrap_or_else(|| "NONE".into());
        let join = pen::read::js::text_at(stroke, "join").unwrap_or_else(|| "MITER".into());
        paints.push(("strokeCap", s(&cap)));
        paints.push(("strokeJoin", s(&join)));
    }
    paints
}

/// `ALIGN` of `text/import.ts`.
fn align_of(anchor: &str) -> &'static str {
    match anchor {
        "middle" => "CENTER",
        "end" => "RIGHT",
        _ => "LEFT",
    }
}

/// `ANCHOR_OFFSET`.
fn anchor_offset(anchor: &str) -> f64 {
    match anchor {
        "middle" => 0.5,
        "end" => 1.0,
        _ => 0.0,
    }
}

/// `runStyle(run, scale)`: the node fields a run sets, in the order the TS lists them.
fn run_style(run: &Run, scale: f64) -> Vec<(&'static str, JsValue)> {
    vec![
        (
            "fontFamily",
            s(run.font_family.as_deref().unwrap_or("Inter")),
        ),
        ("fontSize", n(run.font_size * scale)),
        ("fontWeight", n(run.font_weight)),
        ("italic", JsValue::Bool(run.italic)),
        (
            "letterSpacing",
            obj(vec![
                ("value", n(run.letter_spacing * scale)),
                ("unit", s("PIXELS")),
            ]),
        ),
        ("textDecoration", s(&run.text_decoration)),
        ("fills", JsValue::Array(run.fills.clone())),
    ]
}

/// `styleRuns(runs, scale)`: later runs as overrides of the first run's style.
fn style_runs(runs: &[Run], scale: f64) -> JsValue {
    let base = run_style(&runs[0], scale);
    let mut result = Vec::new();
    let mut start = 0.0;
    for run in runs {
        let style = run_style(run, scale);
        let override_: Vec<(&str, JsValue)> = style
            .into_iter()
            .zip(&base)
            .filter(|((_, value), (_, base_value))| value != base_value)
            .map(|((name, value), _)| (name, value))
            .collect();
        let length = run.text.encode_utf16().count() as f64;
        if !override_.is_empty() {
            result.push(obj(vec![
                ("start", n(start)),
                ("length", n(length)),
                ("style", obj(override_)),
            ]));
        }
        start += length;
    }
    JsValue::Array(result)
}

/// `textLayerName('TEXT', text)`.
fn text_layer_name(text: &str) -> String {
    let lines: Vec<&str> = text
        .split("\r\n")
        .flat_map(|part| part.split(['\r', '\n']))
        .map(|line| line.trim_matches(ops::is_js_space))
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        "Text".to_owned()
    } else {
        lines.join(" ")
    }
}

/// `createTextPiece(graph, parentId, piece, matrix, props)`.
fn create_text_piece(
    g: &mut Graph,
    parent: &str,
    piece: &Piece,
    matrix: &Mat3,
    props: Vec<(&str, JsValue)>,
) -> R<()> {
    let scale = match ferrigura_jsmath::node::hypot(matrix[0], matrix[3]) {
        v if v == 0.0 || v.is_nan() => 1.0,
        v => v,
    };
    let characters: String = piece.runs.iter().map(|run| run.text.as_str()).collect();
    let mut entries = vec![("name", s(&text_layer_name(&characters)))];
    entries.extend(props);
    entries.extend(run_style(&piece.runs[0], scale));
    entries.extend([
        ("text", s(&characters)),
        ("styleRuns", style_runs(&piece.runs, scale)),
        ("textAlignHorizontal", s(align_of(&piece.anchor))),
        ("textAutoResize", s("WIDTH_AND_HEIGHT")),
        ("lineHeight", JsValue::Null),
        ("width", n(0.0)),
    ]);
    let id = g.create_node("TEXT", &key(parent), &patch(entries)?)?;
    let Some(mut node) = g.node(&id).cloned() else {
        return Ok(());
    };
    let (width, height) = crate::e6::measure_text_for_layout(&node, None);
    let own_width = width / scale;
    let left = own_width * anchor_offset(&piece.anchor);
    let world = matrix::multiply(
        &matrix::multiply(
            matrix,
            &[
                1.0,
                0.0,
                piece.x - left,
                0.0,
                1.0,
                piece.y - piece.runs[0].font_size,
                0.0,
                0.0,
                1.0,
            ],
        ),
        &matrix::scaled(1.0 / scale, 1.0 / scale, 0.0, 0.0),
    );
    node.width = Field::Value(width);
    node.height = Field::Value(height);
    let mut changes = vec![("width", n(width)), ("height", n(height))];
    if let Some(place) = local_transform_from_world(&node, &world, &matrix::IDENTITY) {
        changes.extend([
            ("rotation", n(place.rotation)),
            ("flipX", JsValue::Bool(place.flip_x)),
            ("flipY", JsValue::Bool(place.flip_y)),
            ("x", n(place.x)),
            ("y", n(place.y)),
        ]);
    }
    g.update_node(&id, patch(changes)?)
}

/// What a drawable is made of.
enum Drawable<'a> {
    Path(&'a Path),
    Text(&'a Text),
}

impl Drawable<'_> {
    fn elements(&self) -> &[Layer] {
        match self {
            Drawable::Path(path) => &path.elements,
            Drawable::Text(text) => &text.elements,
        }
    }

    fn clips(&self) -> Option<&[Clip]> {
        match self {
            Drawable::Path(path) => path.clips.as_deref(),
            Drawable::Text(text) => text.clips.as_deref(),
        }
    }
}

/// `clipFor(clips, element)`.
fn clip_for<'a>(clips: Option<&'a [Clip]>, element: &Layer) -> Option<&'a Clip> {
    let index = element.clip?;
    clips?.get(index).filter(|clip| !clip.shapes.is_empty())
}

/// The layer props a group or shape takes from its element.
fn element_props(element: &Layer, fallback: Option<&str>) -> Vec<(&'static str, JsValue)> {
    let mut props = Vec::new();
    if let Some(name) = element.name.as_deref().or(fallback) {
        props.push(("name", s(name)));
    }
    props.push(("opacity", n(element.opacity)));
    props.push(("visible", JsValue::Bool(element.visible)));
    props
}

/// `drawables(graph, data, parentIds)`: paths and texts in drawing order, each text before the path
/// it preceded.
fn drawables(data: &Prepared) -> Vec<Drawable<'_>> {
    let texts_at = |index: usize| data.texts.iter().filter(move |t| t.path_index == index);
    let mut out = Vec::new();
    for (index, path) in data.paths.iter().enumerate() {
        out.extend(texts_at(index).map(Drawable::Text));
        out.push(Drawable::Path(path));
    }
    out.extend(texts_at(data.paths.len()).map(Drawable::Text));
    out
}

/// `createSVGText(graph, parentId, text, element, createGroup)`.
fn create_svg_text(
    g: &mut Graph,
    parent: &str,
    text: &Text,
    element: &Layer,
    parent_ids: &mut Vec<String>,
) -> R<()> {
    if text.pieces.len() == 1 {
        let props = match element.name.as_deref().filter(|n| !n.is_empty()) {
            Some(name) => vec![
                ("name", s(name)),
                ("opacity", n(element.opacity)),
                ("visible", JsValue::Bool(element.visible)),
            ],
            None => vec![
                ("opacity", n(element.opacity)),
                ("visible", JsValue::Bool(element.visible)),
            ],
        };
        return create_text_piece(g, parent, &text.pieces[0], &text.matrix, props);
    }
    let group = create_group(g, parent, element_props(element, Some("Group")))?;
    remember(parent_ids, &group);
    for piece in &text.pieces {
        create_text_piece(g, &group, piece, &text.matrix, Vec::new())?;
    }
    Ok(())
}

/// `createSVGLayers(graph, rootId, data)`.
fn create_layers(g: &mut Graph, root: &str, data: &Prepared) -> R<()> {
    let mut open: Vec<(f64, String)> = Vec::new();
    let mut parent_ids: Vec<String> = Vec::new();
    for drawable in drawables(data) {
        let elements = drawable.elements();
        let Some((shape, groups)) = elements.split_last() else {
            continue;
        };
        let mut depth = 0;
        while depth < open.len() && depth < groups.len() && open[depth].0 == groups[depth].key {
            depth += 1;
        }
        open.truncate(depth);
        let mut parent = open
            .last()
            .map_or_else(|| root.to_owned(), |(_, id)| id.clone());
        for element in &groups[depth..] {
            if let Some(clip) = clip_for(drawable.clips(), element) {
                parent = create_clip_group(g, &parent, clip, &mut parent_ids)?;
            }
            parent = create_group(g, &parent, element_props(element, Some("Group")))?;
            open.push((element.key, parent.clone()));
        }
        let target = match clip_for(drawable.clips(), shape) {
            Some(clip) => create_clip_group(g, &parent, clip, &mut parent_ids)?,
            None => parent.clone(),
        };
        match &drawable {
            Drawable::Path(path) => {
                let mut props = element_props(shape, Some("Vector"));
                props.extend(path_paints(path));
                if create_placed_vector(g, &target, &path.network, props)?.is_some() {
                    remember(&mut parent_ids, &target);
                }
            }
            Drawable::Text(text) => {
                create_svg_text(g, &target, text, shape, &mut parent_ids)?;
                remember(&mut parent_ids, &target);
            }
        }
    }
    let ids: Vec<JsString> = parent_ids.iter().map(|id| key(id)).collect();
    let mut fits = 0.0;
    g.fit_enclosing_groups(&ids, &mut fits)?;
    Ok(())
}

/// `createSVGNodesFromImport(graph, parentId, data, options)`.
fn create_from_import(
    g: &mut Graph,
    parent: &JsString,
    data: &Prepared,
    options: &Options,
) -> R<Option<JsString>> {
    let x = options.x.unwrap_or(0.0);
    let y = options.y.unwrap_or(0.0);
    let name = |fallback: &str| {
        options
            .name
            .clone()
            .or_else(|| data.name.clone())
            .unwrap_or_else(|| fallback.to_owned())
    };
    let root = if data.sized {
        g.create_node(
            "FRAME",
            parent,
            &patch(vec![
                ("name", s(&name("Frame"))),
                ("x", n(x)),
                ("y", n(y)),
                ("width", n(data.width)),
                ("height", n(data.height)),
                (
                    "fills",
                    JsValue::Array(vec![obj(vec![
                        ("type", s("SOLID")),
                        ("color", pen::read::js::color(1.0, 1.0, 1.0, 1.0)),
                        ("opacity", n(1.0)),
                        ("visible", JsValue::Bool(true)),
                    ])]),
                ),
                ("clipsContent", JsValue::Bool(true)),
            ])?,
        )?
    } else {
        g.create_node(
            "GROUP",
            parent,
            &patch(vec![("name", s(&name("Group"))), ("x", n(x)), ("y", n(y))])?,
        )?
    };
    let result = create_layers(g, &id_text(&root), data);
    if let Err(error) = result {
        let _ = g.delete_node(&root);
        return Err(error);
    }
    if g.node(&root).is_some() {
        if options.keep_empty || !g.get_children(&root).is_empty() {
            return Ok(Some(root));
        }
        g.delete_node(&root)?;
    }
    Ok(None)
}

/// Whether `prepareSVGImport` (`svg.ts`) returns import data for `source`'s markup.
pub fn has_import_data(source: &str, options: &Options) -> R<bool> {
    Ok(prepare(source, options)?.is_some())
}

/// `createSVGNodes(graph, parentId, source, options)`: the new layer's id, or `None`.
pub fn create_svg_nodes(
    g: &mut Graph,
    parent: &JsString,
    source: &str,
    options: &Options,
) -> R<Option<JsString>> {
    match prepare(source, options)? {
        Some(data) => create_from_import(g, parent, &data, options),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use core_text::measure::{TextMeasurer, TextSize, install};
    use scene_graph::types::SceneNode;

    use super::*;

    /// A measurer whose size differs from the glyph-width estimate, as an installed font host's
    /// would for a loaded face.
    struct Fixed;

    impl TextMeasurer for Fixed {
        fn measure(&self, _node: &SceneNode, _max_width: Option<f64>) -> Option<TextSize> {
            Some(TextSize {
                width: 20.0,
                height: 7.5,
            })
        }
    }

    #[test]
    fn svg_text_piece_takes_the_installed_measurer_size() {
        let mut g = super::super::pen_io::fresh_pen_graph().expect("graph");
        let page = g.get_pages(false).first().cloned().expect("a page");
        let installed = install(Rc::new(Fixed));
        let options = Options {
            name: None,
            default_color: None,
            profile: None,
            x: None,
            y: None,
            keep_empty: false,
        };
        let root = create_svg_nodes(
            &mut g,
            &page,
            "<svg width=\"80\" height=\"40\"><text x=\"4\" y=\"20\" font-size=\"12\">Hi</text></svg>",
            &options,
        )
        .expect("import")
        .expect("a frame");
        drop(installed);
        let text = g
            .get_children(&root)
            .into_iter()
            .find(|id| {
                g.node(id)
                    .and_then(|node| node.type_.value().map(|t| t.as_str() == "TEXT"))
                    .unwrap_or(false)
            })
            .expect("the text piece");
        let node = g.node(&text).expect("the text node");
        assert_eq!(node.width.value().copied(), Some(20.0));
        assert_eq!(node.height.value().copied(), Some(7.5));
    }

    fn keys_of(value: &Json) -> Vec<String> {
        match value {
            Json::Obj(entries) => entries
                .iter()
                .map(|(key, _)| String::from_utf16_lossy(key))
                .collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn public_vector_paths_match_the_ts_shape_and_content_bounds() {
        let source = "<svg viewBox=\"0 0 24 24\"><defs><clipPath id=\"c\"><rect x=\"0\" y=\"0\" width=\"1\" height=\"1\"/></clipPath></defs><path d=\"M2 2h6v6z\" fill=\"#f00\" clip-path=\"url(#c)\"/><path d=\"M12 12h8v8z\" fill=\"#0f0\" visibility=\"hidden\"/></svg>";
        let result = svg_to_vector_paths(source, 24.0, 24.0, None, false, None)
            .expect("no error")
            .expect("a result");
        assert_eq!(result.paths.len(), 2);
        assert_eq!(
            keys_of(&result.paths[0]),
            vec!["vectorNetwork", "fills", "strokes", "clips", "elements"]
        );
        assert_eq!(
            keys_of(&result.paths[1]),
            vec!["vectorNetwork", "fills", "strokes", "elements"]
        );
        // The hidden path stays in `paths` but not in `contentBounds`.
        assert_eq!(result.content_bounds, (2.0, 2.0, 6.0, 6.0));
        assert!(
            svg_to_vector_paths(
                "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
                24.0,
                24.0,
                None,
                false,
                None
            )
            .expect("no error")
            .is_none()
        );
    }

    fn string_json(text: &str) -> Json {
        Json::Str(text.encode_utf16().collect())
    }

    fn array_at<'a>(value: &'a Json, key: &str) -> &'a [Json] {
        match value.get(key) {
            Some(Json::Arr(items)) => items,
            _ => &[],
        }
    }

    fn without_undefined_clips(value: &JsValue) -> JsValue {
        match value {
            JsValue::Object(object) => {
                let mut out = JsObject::new();
                for (key, item) in object.iter() {
                    if String::from_utf16_lossy(key) == "clips"
                        && matches!(item, JsValue::Undefined)
                    {
                        continue;
                    }
                    out.insert(key, without_undefined_clips(item));
                }
                JsValue::Object(out)
            }
            JsValue::Array(items) => {
                JsValue::Array(items.iter().map(without_undefined_clips).collect())
            }
            other => other.clone(),
        }
    }

    /// The public result's paths and bounds equal the TS-verified driver value's (the driver
    /// marks absent `clips` as `undefined`, which the public `Json` omits).
    fn assert_public_matches_driver(source: &str, width: f64, height: f64) -> SvgVectorizeResult {
        let public = svg_to_vector_paths(source, width, height, None, false, None)
            .expect("no error")
            .expect("a result");
        let driver =
            svg_to_vector_paths_value(source, width, height, None, false, None).expect("no error");
        let (driver_paths, bounds) = match driver {
            JsValue::Object(object) => (
                match object.get("paths") {
                    Some(JsValue::Array(items)) => items.clone(),
                    _ => Vec::new(),
                },
                match object.get("contentBounds") {
                    Some(JsValue::Object(entries)) => Some(entries.clone()),
                    _ => None,
                },
            ),
            _ => (Vec::new(), None),
        };
        assert_eq!(public.paths.len(), driver_paths.len());
        for (path, driver_path) in public.paths.iter().zip(&driver_paths) {
            let converted = js_value::from_json(path).expect("a json value");
            assert_eq!(converted, without_undefined_clips(driver_path));
        }
        let bound = |key: &str| match bounds.as_ref().and_then(|b| b.get(key)) {
            Some(JsValue::Number(n)) => *n,
            _ => f64::NAN,
        };
        assert_eq!(
            public.content_bounds,
            (bound("x"), bound("y"), bound("width"), bound("height"))
        );
        public
    }

    #[test]
    fn public_vector_paths_match_recorded_ts_clips_and_hidden_paths() {
        // The recorded `svgToVectorPaths` clip case (`build-svg-inputs.ts`): clip c1 user space,
        // clip c2 objectBoundingBox on a group; geometry scaled from viewBox 0..24 to 32x32.
        let clip_source = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><defs><clipPath id=\"c1\"><rect x=\"1\" y=\"1\" width=\"10\" height=\"10\" visibility=\"hidden\"/></clipPath><clipPath id=\"c2\" clipPathUnits=\"objectBoundingBox\"><path d=\"M0 0h1v1z\"/></clipPath></defs><path d=\"M2 2h20v20z\" fill=\"#f00\" clip-path=\"url(#c1)\"/><g clip-path=\"url(#c2)\"><path d=\"M3 3h12v12z\" fill=\"#0f0\"/></g></svg>";
        let clip_result = assert_public_matches_driver(clip_source, 32.0, 32.0);
        assert_eq!(clip_result.paths.len(), 2);
        assert_eq!(
            clip_result.content_bounds,
            (
                2.6666666666666665,
                2.6666666666666665,
                26.666666666666664,
                26.666666666666664
            )
        );
        let clips0 = array_at(&clip_result.paths[0], "clips");
        assert_eq!(clips0.len(), 1);
        assert_eq!(clips0[0].get("id"), Some(&string_json("c1")));
        assert_eq!(clips0[0].get("visible"), Some(&Json::Bool(true)));
        let shapes0 = array_at(&clips0[0], "shapes");
        assert_eq!(shapes0.len(), 1);
        assert_eq!(shapes0[0].get("visible"), Some(&Json::Bool(false)));
        let elements0 = array_at(&clip_result.paths[0], "elements");
        assert_eq!(elements0.len(), 1);
        assert_eq!(elements0[0].get("key"), Some(&Json::Num(4.0)));
        assert_eq!(elements0[0].get("kind"), Some(&string_json("shape")));
        assert_eq!(elements0[0].get("name"), Some(&Json::Null));
        assert_eq!(elements0[0].get("opacity"), Some(&Json::Num(1.0)));
        assert_eq!(elements0[0].get("visible"), Some(&Json::Bool(true)));
        assert_eq!(elements0[0].get("clip"), Some(&Json::Num(0.0)));
        let elements1 = array_at(&clip_result.paths[1], "elements");
        assert_eq!(elements1.len(), 2);
        assert_eq!(elements1[0].get("key"), Some(&Json::Num(7.0)));
        assert_eq!(elements1[0].get("kind"), Some(&string_json("group")));
        assert_eq!(elements1[0].get("clip"), Some(&Json::Num(0.0)));
        assert_eq!(elements1[1].get("key"), Some(&Json::Num(8.0)));
        assert_eq!(elements1[1].get("kind"), Some(&string_json("shape")));
        assert_eq!(elements1[1].get("clip"), Some(&Json::Null));
        let clips1 = array_at(&clip_result.paths[1], "clips");
        assert_eq!(clips1.len(), 1);
        assert_eq!(clips1[0].get("id"), Some(&string_json("c2")));
        let shapes1 = array_at(&clips1[0], "shapes");
        assert_eq!(shapes1.len(), 1);
        assert_eq!(shapes1[0].get("visible"), Some(&Json::Bool(true)));

        // The recorded hidden-path case: 3 paths kept, bounds only from the shown path.
        let hidden_source = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"M2 2h6v6z\" fill=\"#f00\"/><path d=\"M12 12h9v9z\" fill=\"#0f0\" visibility=\"hidden\"/><g visibility=\"hidden\"><path d=\"M0 0h20v20z\" fill=\"#00f\"/></g></svg>";
        let hidden = assert_public_matches_driver(hidden_source, 24.0, 24.0);
        assert_eq!(hidden.paths.len(), 3);
        assert_eq!(hidden.content_bounds, (2.0, 2.0, 6.0, 6.0));
        for path in &hidden.paths {
            assert!(path.get("clips").is_none());
        }
        let shown = array_at(&hidden.paths[0], "elements");
        assert_eq!(shown[0].get("key"), Some(&Json::Num(2.0)));
        assert_eq!(shown[0].get("visible"), Some(&Json::Bool(true)));
        let hidden_path = array_at(&hidden.paths[1], "elements");
        assert_eq!(hidden_path[0].get("key"), Some(&Json::Num(3.0)));
        assert_eq!(hidden_path[0].get("visible"), Some(&Json::Bool(false)));
        let hidden_group = array_at(&hidden.paths[2], "elements");
        assert_eq!(hidden_group.len(), 2);
        assert_eq!(hidden_group[0].get("kind"), Some(&string_json("group")));
        assert_eq!(hidden_group[0].get("visible"), Some(&Json::Bool(false)));
        assert_eq!(hidden_group[1].get("kind"), Some(&string_json("shape")));
        assert_eq!(hidden_group[1].get("visible"), Some(&Json::Bool(false)));
    }
}
