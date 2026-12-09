//! The Rust port of `packages/scene-graph/src/arrow-caps.ts`.
//!
//! Networks and strokes arrive as JavaScript values, so property reads, `ToNumber` and the array
//! indexing of `degrees` behave as the original's do on malformed input too. Sine, cosine,
//! `atan2` and `hypot` are V8's own (`ferrigura-jsmath`), bit for bit.

#![forbid(unsafe_code)]

use std::f64::consts::PI;

use ferrigura_jsmath::{hypot, node};
use serde_json::{Map, Value, json};

use crate::js;

const ARROW_CAPS: [&str; 5] = [
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
const TRIANGLE_HEAD_DEPTH: f64 = 5.0;
const CIRCLE_HEAD_RADIUS: f64 = 8.0 / 3.0;
const WING_LENGTH: f64 = 4.5;
const WING_SWEEP: f64 = PI / 4.0;
const SHAFT_TRIM: f64 = TRIANGLE_HEAD_DEPTH - 0.5;

fn half_width() -> f64 {
    5.0 / 3f64.sqrt()
}

fn head_reach() -> f64 {
    let reach = hypot(TRIANGLE_HEAD_DEPTH, half_width());
    js_max(js_max(WING_LENGTH + 0.5, reach), CIRCLE_HEAD_RADIUS)
}

fn nullish(value: &Value) -> bool {
    value.is_null() || js::is_undefined(value)
}

fn what(value: &Value) -> &'static str {
    if value.is_null() { "null" } else { "undefined" }
}

/// The plain object inside a value, unless it is a marker for a JS primitive.
fn object(value: &Value) -> Option<&Map<String, Value>> {
    let o = value.as_object()?;
    let marker = js::is_undefined(value)
        || js::as_number(value).is_some()
        || js::string_units(value).is_some();
    (!marker).then_some(o)
}

/// `value[key]`, throwing on `null` and `undefined`.
fn get(value: &Value, key: &str) -> Result<Value, String> {
    if nullish(value) {
        return Err(format!(
            "TypeError: Cannot read properties of {} (reading '{key}')",
            what(value)
        ));
    }
    let index = key.parse::<usize>().ok().filter(|i| i.to_string() == key);
    let found = match (value, js::string_units(value)) {
        (_, Some(units)) => index
            .and_then(|i| units.get(i))
            .map(|&u| js::utf16_string(&[u])),
        (Value::Array(items), _) => index.and_then(|i| items.get(i)).cloned(),
        _ => object(value).and_then(|o| o.get(key)).cloned(),
    };
    Ok(found.unwrap_or_else(js::undefined))
}

/// `ToPropertyKey` of the values a network holds as indexes.
fn key(value: &Value) -> String {
    match (js::as_number(value), value) {
        (Some(n), _) => js::number_to_string(n),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Bool(b)) => b.to_string(),
        (_, Value::Null) => "null".into(),
        _ if js::is_undefined(value) => "undefined".into(),
        _ => "[object Object]".into(),
    }
}

/// `ToNumber`, for the values networks and strokes hold.
fn num(value: &Value) -> f64 {
    match (js::as_number(value), value) {
        (Some(n), _) => n,
        (_, Value::Null) => 0.0,
        (_, Value::Bool(b)) => f64::from(u8::from(*b)),
        (_, Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else if t
                .bytes()
                .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b))
            {
                t.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}

fn field(value: &Value, name: &str) -> Result<f64, String> {
    get(value, name).map(|v| num(&v))
}

fn truthy(value: &Value) -> bool {
    match (js::as_number(value), value) {
        (Some(n), _) => n != 0.0 && !n.is_nan(),
        (_, Value::Null) => false,
        (_, Value::Bool(b)) => *b,
        (_, Value::String(s)) => !s.is_empty(),
        _ => !js::is_undefined(value),
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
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

fn is_cap(cap: &Value) -> bool {
    cap.as_str().is_some_and(|c| ARROW_CAPS.contains(&c))
}

fn trims_shaft(cap: &Value) -> bool {
    matches!(cap.as_str(), Some("TRIANGLE_FILLED" | "ARROW_EQUILATERAL"))
}

/// `value ?? fallback`.
fn or(value: Value, fallback: &Value) -> Value {
    if nullish(&value) {
        fallback.clone()
    } else {
        value
    }
}

/// The items of `network.vertices` for `Array.prototype.some`.
fn some_vertex(
    network: &Value,
    mut test: impl FnMut(&Value) -> Result<bool, String>,
) -> Result<bool, String> {
    let vertices = get(network, "vertices")?;
    match vertices {
        Value::Array(items) => {
            for item in &items {
                if test(item)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        v if nullish(&v) => Err(format!(
            "TypeError: Cannot read properties of {} (reading 'some')",
            what(&v)
        )),
        _ => Err("TypeError: network.vertices.some is not a function".into()),
    }
}

fn point(x: f64, y: f64) -> Value {
    json!({ "x": js::number(x), "y": js::number(y) })
}

fn axes(angle: f64) -> ((f64, f64), (f64, f64)) {
    let dir = (node::cos(angle), node::sin(angle));
    (dir, (-dir.1, dir.0))
}

/// An open end that carries a head: segment index, whether it is the `end` side, and its cap.
type OpenEnd = (usize, bool, Value);

/// `openArrowEnds`.
fn open_arrow_ends(network: &Value, fallback: &Value) -> Result<Vec<OpenEnd>, String> {
    let vertices = get(network, "vertices")?;
    let length = match (&vertices, js::string_units(&vertices)) {
        (_, Some(units)) => units.len() as f64,
        (Value::Array(items), _) => items.len() as f64,
        _ => num(&get(&vertices, "length")?),
    };
    let length = if length.is_nan() || length < 0.0 {
        0.0
    } else {
        length.floor()
    };
    // Indexes past the array, or not indexes at all, start `undefined` and count as NaN.
    let index = |k: &str| {
        k.parse::<usize>()
            .ok()
            .filter(|&i| i.to_string() == k && (i as f64) < length)
    };
    let mut degrees: std::collections::HashMap<usize, f64> = Default::default();
    let segments = get(network, "segments")?;
    let items: Vec<Value> = match &segments {
        Value::Array(items) => items.clone(),
        Value::String(s) => s.chars().map(|c| json!(c.to_string())).collect(),
        _ => return Err("TypeError: network.segments is not iterable".into()),
    };
    for segment in &items {
        for side in ["start", "end"] {
            if let Some(i) = index(&key(&get(segment, side)?)) {
                *degrees.entry(i).or_insert(0.0) += 1.0;
            }
        }
    }
    if !segments.is_array() {
        return Err("TypeError: network.segments.forEach is not a function".into());
    }
    let mut ends = Vec::new();
    for (n, segment) in items.iter().enumerate() {
        for (side, at_end) in [("start", false), ("end", true)] {
            let k = key(&get(segment, side)?);
            let vertex = get(&vertices, &k)?;
            if index(&k).and_then(|i| degrees.get(&i)) != Some(&1.0) {
                continue;
            }
            let cap = or(get(&vertex, "strokeCap")?, fallback);
            if is_cap(&cap) {
                ends.push((n, at_end, cap));
            }
        }
    }
    Ok(ends)
}

/// `trimSegmentEnd`, on `network` in place.
fn trim_segment_end(
    network: &mut Value,
    n: usize,
    at_end: bool,
    distance: f64,
) -> Result<(), String> {
    let segment = get(&get(network, "segments")?, &n.to_string())?;
    let vertices = get(network, "vertices")?;
    let start = get(&vertices, &key(&get(&segment, "start")?))?;
    let end = get(&vertices, &key(&get(&segment, "end")?))?;
    let (from, to) = if at_end {
        (&start, &end)
    } else {
        (&end, &start)
    };
    let (out_name, back_name) = if at_end {
        ("tangentStart", "tangentEnd")
    } else {
        ("tangentEnd", "tangentStart")
    };
    let (out, back) = (get(&segment, out_name)?, get(&segment, back_name)?);
    let (fx, fy) = (field(from, "x")?, field(from, "y")?);
    let (ox, oy) = (field(&out, "x")?, field(&out, "y")?);
    let (tx, ty) = (field(to, "x")?, field(to, "y")?);
    let (bx, by) = (field(&back, "x")?, field(&back, "y")?);
    let cubic = [(fx, fy), (fx + ox, fy + oy), (tx + bx, ty + by), (tx, ty)];
    let length = hypot(tx - fx, ty - fy);
    if length <= distance {
        return Ok(());
    }
    let index = key(&get(&segment, if at_end { "end" } else { "start" })?);
    let zero = |v: &Value, k| get(v, k).is_ok_and(|x| js::as_number(&x) == Some(0.0));
    let straight = zero(&out, "x") && zero(&out, "y") && zero(&back, "x") && zero(&back, "y");
    let (tip, tangents) = if straight {
        let keep = (length - distance) / length;
        ((fx + (tx - fx) * keep, fy + (ty - fy) * keep), None)
    } else {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..40 {
            let t = (low + high) / 2.0;
            let (px, py) = cubic_at(&cubic, t);
            if hypot(px - tx, py - ty) > distance {
                low = t;
            } else {
                high = t;
            }
        }
        let [_, c1, c2, tip] = cubic_head(&cubic, low);
        let kept = point(c1.0 - fx, c1.1 - fy);
        let trimmed = point(c2.0 - tip.0, c2.1 - tip.1);
        (tip, Some((kept, trimmed)))
    };
    let vertex = get(&vertices, &index)?;
    let mut moved = object(&vertex).cloned().unwrap_or_default();
    moved.insert("x".into(), js::number(tip.0));
    moved.insert("y".into(), js::number(tip.1));
    set(network, &["vertices", &index], Value::Object(moved));
    if let Some((kept, trimmed)) = tangents {
        let segment_path = ["segments", &n.to_string()];
        set(network, &[segment_path[0], segment_path[1], out_name], kept);
        set(
            network,
            &[segment_path[0], segment_path[1], back_name],
            trimmed,
        );
    }
    Ok(())
}

/// Assigns `value` at `path`, where every step but the last already holds an array or object.
fn set(root: &mut Value, path: &[&str], value: Value) {
    let Some((last, steps)) = path.split_last() else {
        return;
    };
    let mut at = root;
    for step in steps {
        let next = match at {
            Value::Array(items) => step.parse::<usize>().ok().and_then(|i| items.get_mut(i)),
            Value::Object(o) => o.get_mut(*step),
            _ => None,
        };
        let Some(next) = next else { return };
        at = next;
    }
    match at {
        Value::Array(items) => {
            if let Some(slot) = last.parse::<usize>().ok().and_then(|i| items.get_mut(i)) {
                *slot = value;
            }
        }
        Value::Object(o) => {
            o.insert((*last).to_string(), value);
        }
        _ => {}
    }
}

type Cubic = [(f64, f64); 4];

fn cubic_at([a, b, c, d]: &Cubic, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let at = |a: f64, b: f64, c: f64, d: f64| {
        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
    };
    (at(a.0, b.0, c.0, d.0), at(a.1, b.1, c.1, d.1))
}

fn lerp(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn cubic_head(&[a, b, c, d]: &Cubic, t: f64) -> Cubic {
    let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
    let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
    [a, ab, abc, lerp(abc, bcd, t)]
}

/// Port of `isArrowCap` (`packages/scene-graph/src/arrow-caps.ts:56`).
pub fn is_arrow_cap(cap: Option<String>) -> Result<bool, String> {
    Ok(cap.is_some_and(|c| ARROW_CAPS.contains(&c.as_str())))
}

/// Port of `arrowCapOverflow` (`packages/scene-graph/src/arrow-caps.ts:65`).
pub fn arrow_cap_overflow(
    strokes: Value,
    fallback_cap: Option<String>,
    network: Option<Value>,
) -> Result<f64, String> {
    let fallback = fallback_cap.map_or(Value::Null, Value::String);
    let network_has_arrow = match network.filter(|n| !nullish(n)) {
        Some(n) => some_vertex(&n, |v| Ok(is_cap(&get(v, "strokeCap")?)))?,
        None => false,
    };
    let strokes: Vec<Value> = match strokes {
        Value::Array(items) => items,
        Value::String(s) => s.chars().map(|c| json!(c.to_string())).collect(),
        s if nullish(&s) => Vec::new(),
        _ => return Err("TypeError: (strokes ?? []) is not iterable".into()),
    };
    let mut overflow = 0.0;
    for stroke in &strokes {
        if !truthy(&get(stroke, "visible")?) {
            continue;
        }
        if network_has_arrow || is_cap(&or(get(stroke, "cap")?, &fallback)) {
            overflow = js_max(overflow, head_reach() * field(stroke, "weight")?);
        }
    }
    Ok(overflow)
}

/// Port of `collectArrowEndpoints` (`packages/scene-graph/src/arrow-caps.ts:113`).
pub fn collect_arrow_endpoints(network: Value, fallback_cap: String) -> Result<Vec<Value>, String> {
    let mut endpoints = Vec::new();
    for (n, at_end, cap) in open_arrow_ends(&network, &Value::String(fallback_cap))? {
        let segment = get(&get(&network, "segments")?, &n.to_string())?;
        let vertices = get(&network, "vertices")?;
        let side = if at_end { "end" } else { "start" };
        let vertex = get(&vertices, &key(&get(&segment, side)?))?;
        let tangent = get(&segment, if at_end { "tangentEnd" } else { "tangentStart" })?;
        let (tx, ty) = (field(&tangent, "x")?, field(&tangent, "y")?);
        let (vx, vy) = (get(&vertex, "x")?, get(&vertex, "y")?);
        let (cx, cy) = if tx.abs() > 0.001 || ty.abs() > 0.001 {
            (num(&vx) + tx, num(&vy) + ty)
        } else {
            let other_side = if at_end { "start" } else { "end" };
            let other = get(&vertices, &key(&get(&segment, other_side)?))?;
            (field(&other, "x")?, field(&other, "y")?)
        };
        let (dx, dy) = (num(&vx) - cx, num(&vy) - cy);
        if dx == 0.0 && dy == 0.0 {
            continue;
        }
        let angle = js::number(node::atan2(dy, dx));
        endpoints.push(json!({ "x": vx, "y": vy, "angle": angle, "cap": cap }));
    }
    Ok(endpoints)
}

/// Port of `equilateralArrowPoints` (`packages/scene-graph/src/arrow-caps.ts:146`).
pub fn equilateral_arrow_points(x: f64, y: f64, angle: f64, weight: f64) -> Result<Value, String> {
    let (dir, perp) = axes(angle);
    let half = half_width() * weight;
    let base_x = x - TRIANGLE_HEAD_DEPTH * weight * dir.0;
    let base_y = y - TRIANGLE_HEAD_DEPTH * weight * dir.1;
    Ok(json!([
        point(x, y),
        point(base_x - half * perp.0, base_y - half * perp.1),
        point(base_x + half * perp.0, base_y + half * perp.1)
    ]))
}

/// Port of `arrowLinesSegments` (`packages/scene-graph/src/arrow-caps.ts:164`).
pub fn arrow_lines_segments(x: f64, y: f64, angle: f64, weight: f64) -> Result<Value, String> {
    let wing_length = WING_LENGTH * weight;
    let wing = |a: f64| {
        let to = point(
            x + wing_length * node::cos(a),
            y + wing_length * node::sin(a),
        );
        json!({ "from": point(x, y), "to": to })
    };
    Ok(json!([
        wing(angle + PI - WING_SWEEP),
        wing(angle + PI + WING_SWEEP)
    ]))
}

/// Port of `triangleCapPoints` (`packages/scene-graph/src/arrow-caps.ts:188`).
pub fn triangle_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> Result<Value, String> {
    let (dir, perp) = axes(angle);
    let back = (
        x - TRIANGLE_HEAD_DEPTH * weight * dir.0,
        y - TRIANGLE_HEAD_DEPTH * weight * dir.1,
    );
    let at = |p: (f64, f64), side: f64| point(p.0 + side * perp.0, p.1 + side * perp.1);
    let half = half_width() * weight;
    Ok(json!([
        at(back, weight / 2.0),
        at((x, y), half),
        at((x, y), -half),
        at(back, -weight / 2.0)
    ]))
}

/// Port of `diamondCapPoints` (`packages/scene-graph/src/arrow-caps.ts:209`).
pub fn diamond_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> Result<Value, String> {
    let (dir, perp) = axes(angle);
    let reach = half_width() * weight;
    Ok(json!([
        point(x + reach * dir.0, y + reach * dir.1),
        point(x + reach * perp.0, y + reach * perp.1),
        point(x - reach * dir.0, y - reach * dir.1),
        point(x - reach * perp.0, y - reach * perp.1)
    ]))
}

/// Port of `circleCapRadius` (`packages/scene-graph/src/arrow-caps.ts:225`).
pub fn circle_cap_radius(weight: f64) -> Result<f64, String> {
    Ok(CIRCLE_HEAD_RADIUS * weight)
}

/// Port of `hasTrimmedShaft` (`packages/scene-graph/src/arrow-caps.ts:232`).
pub fn has_trimmed_shaft(network: Value, fallback_cap: String) -> Result<bool, String> {
    let fallback = Value::String(fallback_cap);
    some_vertex(&network, |v| {
        Ok(trims_shaft(&or(get(v, "strokeCap")?, &fallback)))
    })
}

/// Port of `trimArrowShafts` (`packages/scene-graph/src/arrow-caps.ts:242`).
pub fn trim_arrow_shafts(
    network: Value,
    fallback_cap: String,
    weight: f64,
) -> Result<Value, String> {
    let mut trimmed = network.clone();
    for (n, at_end, cap) in open_arrow_ends(&network, &Value::String(fallback_cap))? {
        if trims_shaft(&cap) {
            trim_segment_end(&mut trimmed, n, at_end, SHAFT_TRIM * weight)?;
        }
    }
    Ok(trimmed)
}

/// Port of `lineStrokeEnds` (`packages/scene-graph/src/arrow-caps.ts:340`).
pub fn line_stroke_ends(width: f64, height: f64, weight: f64, cap: Value) -> Result<Value, String> {
    let length = hypot(width, height);
    if length == 0.0 {
        return Ok(json!({ "start": point(0.0, 0.0), "end": point(0.0, 0.0) }));
    }
    let (ux, uy) = (width / length, height / length);
    let plain =
        js::is_undefined(&cap) || matches!(cap.as_str(), Some("NONE" | "ARROW_EQUILATERAL"));
    let inset = if plain {
        0.0
    } else {
        js_min(weight, length) / 2.0
    };
    let offset = ((uy * weight) / 2.0, (-ux * weight) / 2.0);
    Ok(json!({
        "start": point(ux * inset + offset.0, uy * inset + offset.1),
        "end": point(width - ux * inset + offset.0, height - uy * inset + offset.1),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ends_come_in_under_a_cap() {
        assert_eq!(
            line_stroke_ends(300.0, 0.0, 6.0, json!("ROUND")),
            Ok(json!({ "start": { "x": 3, "y": -3 }, "end": { "x": 297, "y": -3 } }))
        );
        assert_eq!(
            line_stroke_ends(300.0, 0.0, 6.0, js::undefined()),
            Ok(json!({ "start": { "x": 0, "y": -3 }, "end": { "x": 300, "y": -3 } }))
        );
    }

    #[test]
    fn open_ends_carry_heads_and_trim_the_shaft() {
        let network = json!({
            "vertices": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0, "strokeCap": "TRIANGLE_FILLED" }],
            "segments": [{
                "start": 0, "end": 1,
                "tangentStart": { "x": 0, "y": 0 }, "tangentEnd": { "x": 0, "y": 0 }
            }],
            "regions": []
        });
        let ends = collect_arrow_endpoints(network.clone(), "NONE".into());
        assert_eq!(
            ends,
            Ok(vec![
                json!({ "x": 100, "y": 0, "angle": 0, "cap": "TRIANGLE_FILLED" })
            ])
        );
        let trimmed = trim_arrow_shafts(network.clone(), "NONE".into(), 2.0);
        assert_eq!(
            trimmed.map(|t| t["vertices"][1]["x"].clone()),
            Ok(json!(91))
        );
        assert_eq!(has_trimmed_shaft(network, "NONE".into()), Ok(true));
        assert_eq!(arrow_cap_overflow(Value::Null, None, None), Ok(0.0));
        assert!(collect_arrow_endpoints(Value::Null, "NONE".into()).is_err());
    }
}
