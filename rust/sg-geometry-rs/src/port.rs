//! The Rust port of `packages/scene-graph/src/geometry.ts`: its pure helpers. Arguments that
//! cross as JSON are read with JS semantics (`port/value.rs`), so malformed input fails or
//! converts where the original does; the arithmetic on the numbers read is the shared
//! `scene_graph::scene::geometry` (corners, boxes, unions, intersections, arrow-head reach).

#![forbid(unsafe_code)]

mod value;

use ferrigura_jsmath::node;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::{arrow_caps, visual};
use serde_json::{Value, json};

use crate::js;
use value::{array_for, get, get_by, is_nullish, iterate, max, min, num, same_value_zero, truthy};

fn point(x: f64, y: f64) -> Value {
    json!({ "x": js::number(x), "y": js::number(y) })
}

/// Port of `radToDeg` (`packages/scene-graph/src/geometry.ts:23`).
pub fn rad_to_deg(radians: f64) -> Result<f64, String> {
    Ok((radians * 180.0) / std::f64::consts::PI)
}

/// `a + b` for two raw JS values: a string on either side concatenates.
fn add_values(a: &Value, b: &Value) -> Value {
    if js::string_units(a).is_some() || js::string_units(b).is_some() {
        return Value::String(format!("{}{}", to_text(a), to_text(b)));
    }
    js::number(num(a) + num(b))
}

/// `String(value)` for a value that crossed as JSON.
fn to_text(value: &Value) -> String {
    if js::is_undefined(value) {
        return "undefined".into();
    }
    if let Some(n) = js::as_number(value) {
        return js::number_to_string(n);
    }
    if let Some(units) = js::string_units(value) {
        return String::from_utf16_lossy(&units);
    }
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() || js::is_undefined(item) {
                    String::new()
                } else {
                    to_text(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".into(),
    }
}

/// `a + b` where `a` is the raw JS value and `b` a JS number: a string `a` concatenates.
fn add_number(a: &Value, b: f64) -> Value {
    if let Some(units) = js::string_units(a) {
        return Value::String(format!(
            "{}{}",
            String::from_utf16_lossy(&units),
            js::number_to_string(b)
        ));
    }
    js::number(num(a) + b)
}

/// Port of `rotatedCorners` (`packages/scene-graph/src/geometry.ts:27`). The plain numbers keep
/// JS `+` semantics, so a string coordinate concatenates.
pub fn rotated_corners(
    cx: Value,
    cy: Value,
    hw: Value,
    hh: Value,
    rotation_deg: Value,
) -> Result<serde_json::Value, String> {
    let (hw, hh) = (num(&hw), num(&hh));
    let rad = (num(&rotation_deg) * std::f64::consts::PI) / 180.0;
    let (cos, sin) = (node::cos(rad), node::sin(rad));
    let corner = |hwx: f64, hhx: f64| -> Value {
        let ax = hwx * hw * cos;
        let bx = hhx * hh * sin;
        let ay = hwx * hw * sin;
        let by = hhx * hh * cos;
        json!({
            "x": js::number(num(&add_number(&cx, ax)) - bx),
            "y": add_number(&add_number(&cy, ay), by),
        })
    };
    Ok(Value::Array(vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]))
}

/// Port of `rotatedBBox` (`packages/scene-graph/src/geometry.ts:45`).
pub fn rotated_b_box(
    x: Value,
    y: Value,
    w: Value,
    h: Value,
    rotation_deg: Value,
) -> Result<serde_json::Value, String> {
    let rotation_deg = num(&rotation_deg);
    if rotation_deg == 0.0 {
        return Ok(json!({
            "left": x.clone(),
            "right": add_values(&x, &w),
            "top": y.clone(),
            "bottom": add_values(&y, &h),
            "centerX": add_number(&x, num(&w) / 2.0),
            "centerY": add_number(&y, num(&h) / 2.0),
        }));
    }
    let (w, h) = (num(&w), num(&h));
    let cx = add_number(&x, w / 2.0);
    let cy = add_number(&y, h / 2.0);
    let corners = rotated_corners(
        cx,
        cy,
        js::number(w / 2.0),
        js::number(h / 2.0),
        js::number(rotation_deg),
    )?;
    let (mut left, mut right, mut top, mut bottom) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    if let Value::Array(points) = &corners {
        for point in points {
            left = min(left, num(&get(point, "x")?));
            right = max(right, num(&get(point, "x")?));
            top = min(top, num(&get(point, "y")?));
            bottom = max(bottom, num(&get(point, "y")?));
        }
    }
    let (center_x, center_y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    Ok(json!({
        "left": js::number(left),
        "right": js::number(right),
        "top": js::number(top),
        "bottom": js::number(bottom),
        "centerX": js::number(center_x),
        "centerY": js::number(center_y)
    }))
}

const ARROW_CAPS: [&str; 5] = [
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];

fn is_arrow_cap(cap: &Value) -> bool {
    cap.as_str().is_some_and(|c| ARROW_CAPS.contains(&c))
}

/// `HEAD_REACH` from `arrow-caps.ts`: the farthest an arrow head reaches, per stroke weight.
fn head_reach() -> f64 {
    arrow_caps::head_reach()
}

/// `a ?? b`.
fn or_else(a: Value, b: impl FnOnce() -> Value) -> Value {
    if is_nullish(&a) { b() } else { a }
}

fn optional(value: Option<Value>) -> Value {
    value.unwrap_or_else(js::undefined)
}

/// `value?.key`.
fn optional_get(value: &Value, key: &str) -> Value {
    if is_nullish(value) {
        js::undefined()
    } else {
        get(value, key).unwrap_or_else(|_| js::undefined())
    }
}

fn strokes_of(strokes: &Value) -> Result<Vec<Value>, String> {
    if is_nullish(strokes) {
        return Ok(Vec::new());
    }
    iterate(strokes).ok_or_else(|| "TypeError: (strokes ?? []) is not iterable".into())
}

/// Port of `arrowCapOverflow` (`packages/scene-graph/src/arrow-caps.ts:65`).
fn arrow_cap_overflow(
    strokes: &Value,
    fallback_cap: &Value,
    network: &Value,
) -> Result<f64, String> {
    let mut network_has_arrow = false;
    if !is_nullish(network) {
        for vertex in array_for(&get(network, "vertices")?, "some")? {
            if is_arrow_cap(&get(vertex, "strokeCap")?) {
                network_has_arrow = true;
                break;
            }
        }
    }
    let mut overflow = 0.0;
    for stroke in strokes_of(strokes)? {
        if !truthy(&get(&stroke, "visible")?) {
            continue;
        }
        let cap = or_else(get(&stroke, "cap")?, || fallback_cap.clone());
        if network_has_arrow || is_arrow_cap(&cap) {
            overflow = max(overflow, head_reach() * num(&get(&stroke, "weight")?));
        }
    }
    Ok(overflow)
}

/// The direction a segment leaves `vertex` in, along its handle when it has one.
fn leaving(network: &Value, index: usize, vertex: &Value) -> Result<(f64, f64), String> {
    let segment = get(&get(network, "segments")?, &index.to_string())?;
    let at_start = value::strict_equals(&get(&segment, "start")?, vertex);
    let handle = get(
        &segment,
        if at_start {
            "tangentStart"
        } else {
            "tangentEnd"
        },
    )?;
    let (hx, hy) = (get(&handle, "x")?, get(&handle, "y")?);
    let zero = json!(0);
    if !value::strict_equals(&hx, &zero) || !value::strict_equals(&get(&handle, "y")?, &zero) {
        return Ok((num(&hx), num(&hy)));
    }
    let vertices = get(network, "vertices")?;
    let from = get_by(&vertices, vertex)?;
    let other = get(&segment, if at_start { "end" } else { "start" })?;
    let to = get_by(&vertices, &other)?;
    let x = num(&get(&to, "x")?) - num(&get(&from, "x")?);
    let y = num(&get(&to, "y")?) - num(&get(&from, "y")?);
    Ok((x, y))
}

/// Port of `miterRatio` (`packages/scene-graph/src/geometry.ts:189`).
fn miter_ratio(network: &Value, join: &Value, limit: &Value) -> Result<f64, String> {
    let limit = if js::is_undefined(limit) {
        4.0
    } else {
        num(limit)
    };
    let mut meeting: Vec<(Value, Vec<usize>)> = Vec::new();
    for (index, segment) in array_for(&get(network, "segments")?, "entries")?
        .iter()
        .enumerate()
    {
        let start = get(segment, "start")?;
        let end = get(segment, "end")?;
        let mut ends = vec![start];
        if !same_value_zero(&ends[0], &end) {
            ends.push(end);
        }
        for vertex in ends {
            match meeting
                .iter_mut()
                .find(|(key, _)| same_value_zero(key, &vertex))
            {
                Some((_, indices)) => indices.push(index),
                None => meeting.push((vertex, vec![index])),
            }
        }
    }
    let mut ratio = 1.0;
    for (vertex, indices) in &meeting {
        if indices.len() != 2 {
            continue;
        }
        let corner = get_by(&get(network, "vertices")?, vertex)?;
        let join = or_else(get(&corner, "strokeJoin")?, || join.clone());
        if join.as_str() != Some("MITER") && !is_nullish(&join) {
            continue;
        }
        let a = leaving(network, indices[0], vertex)?;
        let b = leaving(network, indices[1], vertex)?;
        let lengths = node::hypot(a.0, a.1) * node::hypot(b.0, b.1);
        if lengths == 0.0 {
            continue;
        }
        let cosine = max(-1.0, min(1.0, (a.0 * b.0 + a.1 * b.1) / lengths));
        let miter = 1.0 / node::sin(node::acos(cosine) / 2.0);
        if miter <= limit {
            ratio = max(ratio, miter);
        }
    }
    Ok(ratio)
}

/// `network.regions.flatMap((region) => region.loops.flat())`.
fn enclosed_indices(network: &Value) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for region in array_for(&get(network, "regions")?, "flatMap")? {
        for item in array_for(&get(region, "loops")?, "flat")? {
            match item {
                Value::Array(inner) => out.extend(inner.iter().cloned()),
                item => out.push(item.clone()),
            }
        }
    }
    Ok(out)
}

/// Port of `strokeOverflow` (`packages/scene-graph/src/geometry.ts:143`).
pub fn stroke_overflow(
    strokes: Option<serde_json::Value>,
    fallback_cap: Option<serde_json::Value>,
    network: Option<serde_json::Value>,
    shape: Option<serde_json::Value>,
) -> Result<f64, String> {
    let (strokes, fallback_cap) = (optional(strokes), optional(fallback_cap));
    let (network, shape) = (optional(network), optional(shape));
    let line = optional_get(&shape, "type").as_str() == Some("LINE");
    let has_network = !is_nullish(&network);
    let enclosed = if has_network {
        enclosed_indices(&network)?
    } else {
        Vec::new()
    };
    let open = has_network
        && (0..array_for(&get(&network, "segments")?, "some")?.len())
            .any(|i| !enclosed.iter().any(|e| same_value_zero(e, &json!(i))));
    let sided = !truthy(&network) || num(&get(&get(&network, "regions")?, "length")?) > 0.0;
    let mut overflow = 0.0;
    for stroke in strokes_of(&strokes)? {
        if !truthy(&get(&stroke, "visible")?) {
            continue;
        }
        let align = if sided {
            get(&stroke, "align")?
        } else {
            json!("CENTER")
        };
        let weight = get(&stroke, "weight")?;
        let mut extra = if open { num(&weight) / 2.0 } else { 0.0 };
        if line || align.as_str() == Some("OUTSIDE") {
            extra = num(&weight);
        } else if align.as_str() == Some("CENTER") {
            extra = num(&weight) / 2.0;
        }
        let miter = if truthy(&network) {
            let join = or_else(get(&stroke, "join")?, || optional_get(&shape, "strokeJoin"));
            miter_ratio(&network, &join, &optional_get(&shape, "strokeMiterLimit"))?
        } else {
            1.0
        };
        overflow = max(overflow, extra * miter);
    }
    let heads = arrow_cap_overflow(&strokes, &fallback_cap, &network)?;
    Ok(max(
        overflow,
        if heads > 0.0 && line {
            heads + overflow / 2.0
        } else {
            heads
        },
    ))
}

const BLUR_SIGMA_PER_RADIUS: f64 = 0.43;

/// Port of `blurSigma` (`packages/scene-graph/src/geometry.ts:220`).
pub fn blur_sigma(radius: f64) -> Result<f64, String> {
    Ok(max(0.0, radius) * BLUR_SIGMA_PER_RADIUS)
}

/// Port of `blurRadiusForSigma` (`packages/scene-graph/src/geometry.ts:225`).
pub fn blur_radius_for_sigma(sigma: f64) -> Result<f64, String> {
    Ok(max(0.0, sigma) / BLUR_SIGMA_PER_RADIUS)
}

/// A box's `minX`, `minY`, `maxX` and `maxY`, each read with `ToNumber`.
fn read_bounds(v: &Value) -> Result<VisualBounds, String> {
    let field = |key| get(v, key).map(|v| num(&v));
    Ok(VisualBounds {
        min_x: field("minX")?,
        min_y: field("minY")?,
        max_x: field("maxX")?,
        max_y: field("maxY")?,
    })
}

fn bounds_value(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Value {
    json!({
        "minX": js::number(min_x),
        "minY": js::number(min_y),
        "maxX": js::number(max_x),
        "maxY": js::number(max_y)
    })
}

/// Port of `unionVisualBounds` (`packages/scene-graph/src/geometry.ts:311`).
pub fn union_visual_bounds(
    a: serde_json::Value,
    b: serde_json::Value,
) -> Result<serde_json::Value, String> {
    if !truthy(&a) {
        return Ok(b);
    }
    if !truthy(&b) {
        return Ok(a);
    }
    let u = visual::union_visual_bounds(read_bounds(&a)?, read_bounds(&b)?);
    Ok(bounds_value(u.min_x, u.min_y, u.max_x, u.max_y))
}

/// Port of `intersectVisualBounds` (`packages/scene-graph/src/geometry.ts:325`).
pub fn intersect_visual_bounds(
    a: serde_json::Value,
    b: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (a, b) = (read_bounds(&a)?, read_bounds(&b)?);
    Ok(visual::intersect_visual_bounds(a, b)
        .map(|i| bounds_value(i.min_x, i.min_y, i.max_x, i.max_y)))
}

/// Port of `geometryCommandCoordCount` (`packages/scene-graph/src/geometry.ts:338`).
pub fn geometry_command_coord_count(command: f64) -> Result<Option<f64>, String> {
    Ok(coord_count(command).map(f64::from))
}

fn coord_count(command: f64) -> Option<u8> {
    match command {
        0.0 => Some(0),
        1.0 | 2.0 => Some(1),
        3.0 => Some(2),
        4.0 => Some(3),
        _ => None,
    }
}

/// Each path's `commandsBlob`, which must be a `Uint8Array` (`new DataView(blob.buffer, ...)`).
fn blobs(paths: &Value) -> Result<Vec<Vec<u8>>, String> {
    let items = iterate(paths).ok_or("TypeError: paths is not iterable")?;
    items
        .iter()
        .map(|path| {
            let blob = get(path, "commandsBlob")?;
            let bytes = blob
                .as_object()
                .filter(|o| o.len() == 1)
                .and_then(|o| o.get("$bytes"))
                .and_then(Value::as_array);
            match bytes {
                Some(bytes) => Ok(bytes
                    .iter()
                    .map(|b| b.as_u64().unwrap_or(0) as u8)
                    .collect()),
                None if is_nullish(&blob) => get(&blob, "buffer").map(|_| Vec::new()),
                None => Err(
                    "TypeError: First argument to DataView constructor must be an ArrayBuffer"
                        .into(),
                ),
            }
        })
        .collect()
}

fn read_point(blob: &[u8], offset: &mut usize) -> Option<(f64, f64)> {
    let bytes = blob.get(*offset..*offset + 8)?;
    let x = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let y = f32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    *offset += 8;
    Some((f64::from(x), f64::from(y)))
}

/// Port of `geometryBlobBounds` (`packages/scene-graph/src/geometry.ts:346`).
pub fn geometry_blob_bounds(paths: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    let mut b = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for blob in blobs(&paths)? {
        let mut offset = 0;
        while offset < blob.len() {
            let command = blob[offset];
            offset += 1;
            let Some(coords) = coord_count(f64::from(command)) else {
                break;
            };
            for _ in 0..coords {
                let Some((x, y)) = read_point(&blob, &mut offset) else {
                    break;
                };
                b = (min(b.0, x), min(b.1, y), max(b.2, x), max(b.3, y));
            }
        }
    }
    if b.0 == f64::INFINITY {
        return Ok(None);
    }
    Ok(Some(json!({
        "x": js::number(b.0),
        "y": js::number(b.1),
        "width": js::number(b.2 - b.0),
        "height": js::number(b.3 - b.1)
    })))
}

/// Port of `curvePoints` (`packages/scene-graph/src/geometry.ts:385`).
fn curve_points(
    command: u8,
    start: (f64, f64),
    points: &[(f64, f64)],
    steps: f64,
) -> Vec<(f64, f64)> {
    let end = points[points.len() - 1];
    let mut sampled = Vec::new();
    let mut step = 1.0;
    while step <= steps {
        let t = step / steps;
        let u = 1.0 - t;
        if command == 3 {
            let c = points[0];
            sampled.push((
                u * u * start.0 + 2.0 * u * t * c.0 + t * t * end.0,
                u * u * start.1 + 2.0 * u * t * c.1 + t * t * end.1,
            ));
        } else {
            let (f, s) = (points[0], points[1]);
            sampled.push((
                u * u * u * start.0
                    + 3.0 * u * u * t * f.0
                    + 3.0 * u * t * t * s.0
                    + t * t * t * end.0,
                u * u * u * start.1
                    + 3.0 * u * u * t * f.1
                    + 3.0 * u * t * t * s.1
                    + t * t * t * end.1,
            ));
        }
        step += 1.0;
    }
    sampled
}

/// Port of `blobPolylines` (`packages/scene-graph/src/geometry.ts:421`).
fn blob_polylines(blob: &[u8], steps: f64) -> Vec<Vec<(f64, f64)>> {
    let mut polylines = Vec::new();
    let mut offset = 0;
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut cursor = (0.0, 0.0);
    while offset < blob.len() {
        let command = blob[offset];
        offset += 1;
        let Some(coords) = coord_count(f64::from(command)) else {
            break;
        };
        if command == 0 {
            if !current.is_empty() {
                polylines.push(std::mem::take(&mut current));
            }
            continue;
        }
        let mut points = Vec::new();
        for _ in 0..coords.max(1) {
            match read_point(blob, &mut offset) {
                Some(point) => points.push(point),
                None => break,
            }
        }
        if points.len() < usize::from(coords.max(1)) {
            break;
        }
        let end = points[points.len() - 1];
        if command == 1 {
            if !current.is_empty() {
                polylines.push(std::mem::take(&mut current));
            }
            current = vec![end];
        } else if command == 2 {
            if current.is_empty() {
                current.push(cursor);
            }
            current.push(end);
        } else {
            if current.is_empty() {
                current.push(cursor);
            }
            current.extend(curve_points(command, cursor, &points, steps));
        }
        cursor = end;
    }
    if !current.is_empty() {
        polylines.push(current);
    }
    polylines
}

/// Port of `geometryBlobPolylines` (`packages/scene-graph/src/geometry.ts:474`).
pub fn geometry_blob_polylines(
    paths: serde_json::Value,
    curve_steps: Option<serde_json::Value>,
) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let steps = match curve_steps {
        Some(v) if !js::is_undefined(&v) => num(&v),
        _ => 8.0,
    };
    let mut out = Vec::new();
    for blob in blobs(&paths)? {
        for line in blob_polylines(&blob, steps) {
            out.push(line.into_iter().map(|(x, y)| point(x, y)).collect());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_blobs() {
        assert_eq!(rad_to_deg(std::f64::consts::PI), Ok(180.0));
        assert_eq!(blur_sigma(-1.0), Ok(0.0));
        assert_eq!(geometry_command_coord_count(4.0), Ok(Some(3.0)));
        let mut blob = vec![1u8];
        blob.extend(1f32.to_le_bytes());
        blob.extend(2f32.to_le_bytes());
        blob.push(2);
        blob.extend(3f32.to_le_bytes());
        blob.extend(5f32.to_le_bytes());
        let paths = json!([{ "commandsBlob": { "$bytes": blob } }]);
        assert_eq!(
            geometry_blob_bounds(paths.clone()),
            Ok(Some(json!({"x": 1, "y": 2, "width": 2, "height": 3})))
        );
        assert_eq!(
            geometry_blob_polylines(paths, None).map(|p| p[0].len()),
            Ok(2)
        );
        let a = json!({"minX": 0, "minY": 0, "maxX": 2, "maxY": 2});
        let b = json!({"minX": 1, "minY": 1, "maxX": 3, "maxY": 3});
        assert_eq!(
            intersect_visual_bounds(a.clone(), b.clone()),
            Ok(Some(json!({"minX": 1, "minY": 1, "maxX": 2, "maxY": 2})))
        );
        assert_eq!(
            union_visual_bounds(a, b),
            Ok(json!({"minX": 0, "minY": 0, "maxX": 3, "maxY": 3}))
        );
    }

    #[test]
    fn stroke_reach() {
        let strokes = json!([{ "visible": true, "weight": 2, "align": "OUTSIDE" }]);
        assert_eq!(stroke_overflow(Some(strokes), None, None, None), Ok(2.0));
    }
}
