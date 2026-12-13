//! The Rust port of `packages/core/src/text/path/`.
//!
//! The functions run as plain JavaScript on whatever arguments they get, so every structured
//! argument is read as a [`JsValue`]: property reads throw where V8 throws, numbers convert as
//! arithmetic converts them, and `+` concatenates when an operand is a string. A path sampled
//! here is kept as plain values too, so the internal and exported lookups share one code path.
//! `pathTextCaret` (a `LineSegment` result), `getTextPathData` (a `SceneNode`) and `sampleTextPath`
//! (its `Float64Array` and `Uint32Array` fields cannot cross the bindings) stay in TS.

#![forbid(unsafe_code)]
#![expect(
    clippy::neg_cmp_op_on_partial_ord,
    reason = "`!(a > b)` keeps the source's NaN handling"
)]

use std::borrow::Cow;
use std::f64::consts::PI;

use ferrigura_jsmath::node::{atan2, cos, hypot, pow, sin};
use js_value::{JsObject, JsValue as V, ops};

use crate::js;

type R<T> = Result<T, String>;

static UNDEFINED: V = V::Undefined;
const TWO_PI: f64 = PI * 2.0;
const MIN_SAMPLES: f64 = 64.0;
const MAX_SAMPLES: f64 = 2048.0;
const MIN_CURVE_STEPS: f64 = 4.0;

// --- JavaScript semantics -------------------------------------------------------------------

/// A binding argument (marker JSON) as the JavaScript value it stands for.
fn arg(value: &serde_json::Value) -> R<V> {
    js_value::from_marker_json(&value.to_string())
}

/// A JavaScript value as the marker JSON the bindings revive.
fn out(value: &V) -> R<serde_json::Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("Error: {e}"))
}

fn type_error(what: &str) -> String {
    format!("TypeError: {what}")
}

/// `value[key]`, borrowing an object's own value.
fn prop<'a>(value: &'a V, key: &str) -> R<Cow<'a, V>> {
    ops::check_readable(value, key)?;
    Ok(match value {
        V::Object(object) => Cow::Borrowed(object.get(key).unwrap_or(&UNDEFINED)),
        _ => Cow::Owned(ops::get(value, key)?),
    })
}

/// `value[n]` for a number `n`, borrowing an array's item.
fn item(value: &V, n: f64) -> R<Cow<'_, V>> {
    if let V::Array(items) = value
        && n >= 0.0
        && n.fract() == 0.0
        && (n as usize) < items.len()
    {
        return Ok(Cow::Borrowed(&items[n as usize]));
    }
    ops::check_readable(value, &js::number_to_string(n))?;
    match value {
        V::Object(object) => Ok(Cow::Borrowed(
            object
                .get(js::number_to_string(n).as_str())
                .unwrap_or(&UNDEFINED),
        )),
        _ => Ok(Cow::Owned(ops::get_at(value, n)?)),
    }
}

/// `value[key]` for a key that is itself a JavaScript value.
fn item_by<'a>(value: &'a V, key: &V) -> R<Cow<'a, V>> {
    match key {
        V::Number(n) => item(value, *n),
        _ => {
            let key = String::from_utf16_lossy(&ops::to_js_string(key)?);
            prop(value, &key)
        }
    }
}

fn num(value: &V) -> R<f64> {
    ops::to_number(value)
}

fn num_at(value: &V, key: &str) -> R<f64> {
    num(&*prop(value, key)?)
}

fn num_item(value: &V, n: f64) -> R<f64> {
    num(&*item(value, n)?)
}

/// `a ?? b`.
fn or_else(value: Cow<'_, V>, fallback: impl FnOnce() -> R<V>) -> R<V> {
    if ops::nullish(&value) {
        fallback()
    } else {
        Ok(value.into_owned())
    }
}

fn to_primitive(value: &V) -> R<V> {
    Ok(match value {
        V::Undefined | V::Null | V::Bool(_) | V::Number(_) | V::String(_) | V::BigInt(_) => {
            value.clone()
        }
        _ => V::String(ops::to_js_string(value)?),
    })
}

/// `a + b`.
fn add(a: &V, b: &V) -> R<V> {
    if let (V::Number(x), V::Number(y)) = (a, b) {
        return Ok(V::Number(x + y));
    }
    let (a, b) = (to_primitive(a)?, to_primitive(b)?);
    if matches!(a, V::String(_)) || matches!(b, V::String(_)) {
        let mut text = ops::to_js_string(&a)?;
        text.extend(ops::to_js_string(&b)?);
        return Ok(V::String(text));
    }
    Ok(V::Number(num(&a)? + num(&b)?))
}

fn add_n(a: &V, b: f64) -> R<V> {
    add(a, &V::Number(b))
}

/// `a < b` for two JavaScript values.
fn less(a: &V, b: &V) -> R<bool> {
    let (a, b) = (to_primitive(a)?, to_primitive(b)?);
    if let (V::String(x), V::String(y)) = (&a, &b) {
        return Ok(x < y);
    }
    Ok(num(&a)? < num(&b)?)
}

/// `a >= b` for two JavaScript values.
fn greater_eq(a: &V, b: &V) -> R<bool> {
    let (a, b) = (to_primitive(a)?, to_primitive(b)?);
    if let (V::String(x), V::String(y)) = (&a, &b) {
        return Ok(x >= y);
    }
    Ok(num(&a)? >= num(&b)?)
}

/// `Math.max(a, b)`.
fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`.
fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    min(max(value, low), high)
}

/// The items `for (const x of value)` visits.
fn iterate(value: &V) -> R<Vec<V>> {
    Ok(match value {
        V::Array(items) => items.clone(),
        V::String(units) => char::decode_utf16(units.iter().copied())
            .scan(0usize, |at, c| {
                let len = c.as_ref().map_or(1, |c| c.len_utf16());
                let piece = units[*at..*at + len].to_vec();
                *at += len;
                Some(V::String(piece))
            })
            .collect(),
        V::Bytes(bytes) | V::Buffer(bytes) => {
            bytes.iter().map(|b| V::Number(f64::from(*b))).collect()
        }
        V::Set(items) => items.clone(),
        V::Map(entries) => entries
            .iter()
            .map(|(k, v)| V::Array(vec![k.clone(), v.clone()]))
            .collect(),
        _ => return Err(type_error("value is not iterable")),
    })
}

/// What `value.map(f)` calls `f` with, or the `TypeError` when `value` has no `map`.
enum Mapped {
    Array(Vec<V>),
    /// A `Uint8Array`'s `map` stores each result as a byte: an object becomes 0.
    Bytes(Vec<V>),
}

fn mappable(value: &V) -> R<Mapped> {
    mappable_named(value, "value")
}

fn mappable_named(value: &V, name: &str) -> R<Mapped> {
    ops::check_readable(value, "map")?;
    match value {
        V::Array(items) => Ok(Mapped::Array(items.clone())),
        V::Bytes(bytes) => Ok(Mapped::Bytes(
            bytes.iter().map(|b| V::Number(f64::from(*b))).collect(),
        )),
        _ => Err(type_error(&format!("{name}.map is not a function"))),
    }
}

/// `value.map(f)` where `f` returns an object.
fn map_objects(value: &V, mut f: impl FnMut(&V, usize) -> R<V>) -> R<V> {
    match mappable(value)? {
        Mapped::Array(items) => Ok(V::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, x)| f(x, i))
                .collect::<R<_>>()?,
        )),
        Mapped::Bytes(items) => {
            for (i, x) in items.iter().enumerate() {
                f(x, i)?;
            }
            Ok(V::Bytes(vec![0; items.len()]))
        }
    }
}

/// `ToIntegerOrInfinity`.
fn integer(n: f64) -> f64 {
    if n.is_nan() { 0.0 } else { n.trunc() + 0.0 }
}

/// `value.at(index)`.
fn at_method(value: &V, index: &V) -> R<V> {
    ops::check_readable(value, "at")?;
    let len = match value {
        V::Array(items) => items.len(),
        V::String(units) => units.len(),
        V::Bytes(bytes) => bytes.len(),
        _ => return Err(type_error("value.at is not a function")),
    } as f64;
    let i = integer(num(index)?);
    let k = if i >= 0.0 { i } else { len + i };
    if k < 0.0 || k >= len {
        return Ok(V::Undefined);
    }
    Ok(item(value, k)?.into_owned())
}

/// `new Uint8Array(value)`.
fn new_bytes(value: &V) -> R<V> {
    let length = |n: f64| -> R<V> {
        let n = integer(n);
        if !(0.0..=4_294_967_296.0).contains(&n) {
            return Err("RangeError: Invalid typed array length".into());
        }
        Ok(V::Bytes(vec![0; n as usize]))
    };
    match value {
        V::Bytes(bytes) | V::Buffer(bytes) => Ok(V::Bytes(bytes.clone())),
        V::Array(items) => Ok(V::Bytes(
            items
                .iter()
                .map(|x| num(x).map(ops::to_uint8))
                .collect::<R<_>>()?,
        )),
        V::Object(object) => match object.get("length") {
            None => Ok(V::Bytes(Vec::new())),
            Some(len) => {
                let n = num(len)?;
                let n = if n.is_nan() || n <= 0.0 {
                    0.0
                } else {
                    n.trunc()
                };
                (0..n as usize)
                    .map(|i| num(object.get(i.to_string().as_str()).unwrap_or(&UNDEFINED)))
                    .map(|x| x.map(ops::to_uint8))
                    .collect::<R<_>>()
                    .map(V::Bytes)
            }
        },
        V::Undefined => Ok(V::Bytes(Vec::new())),
        V::Map(_) | V::Set(_) | V::Date(_) => Ok(V::Bytes(Vec::new())),
        _ => length(num(value)?),
    }
}

/// `{ ...value }`.
fn spread(value: &V) -> JsObject {
    let mut object = JsObject::new();
    match value {
        V::Object(source) => {
            for (k, v) in source.iter() {
                object.insert(k, v.clone());
            }
        }
        V::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                object.insert(i.to_string().as_str(), v.clone());
            }
        }
        V::String(units) => {
            for (i, u) in units.iter().enumerate() {
                object.insert(i.to_string().as_str(), V::String(vec![*u]));
            }
        }
        V::Bytes(bytes) | V::Buffer(bytes) => {
            for (i, b) in bytes.iter().enumerate() {
                object.insert(i.to_string().as_str(), V::Number(f64::from(*b)));
            }
        }
        _ => {}
    }
    object
}

fn point(x: V, y: V) -> V {
    V::Object([("x", x), ("y", y)].into_iter().collect())
}

fn numbers(values: &[f64]) -> V {
    V::Array(values.iter().map(|n| V::Number(*n)).collect())
}

// --- caret.ts ---------------------------------------------------------------------------------

struct Placed {
    origin: (V, V),
    along: (f64, f64),
    up: (f64, f64),
    advance: f64,
    ascent: f64,
    descent: f64,
    start: V,
    end: f64,
}

fn placed_glyphs(glyphs: &V, text_length: f64, metrics: &V) -> R<Vec<Placed>> {
    let items = match mappable_named(glyphs, "glyphs")? {
        Mapped::Array(items) => items,
        Mapped::Bytes(items) if items.is_empty() => return Ok(Vec::new()),
        Mapped::Bytes(_) => return Err(type_error("Cannot read properties of undefined")),
    };
    let mut placed = Vec::with_capacity(items.len());
    for (index, glyph) in items.iter().enumerate() {
        let rotation = num(&or_else(prop(glyph, "rotation")?, || Ok(V::Number(0.0)))?)?;
        let along = (cos(rotation), -sin(rotation));
        let next = items.get(index + 1).filter(|n| ops::truthy(n));
        let advance = or_else(prop(glyph, "advance")?, || {
            Ok(V::Number(match next {
                Some(next) => {
                    (num_at(next, "x")? - num_at(glyph, "x")?) * along.0
                        + (num_at(next, "y")? - num_at(glyph, "y")?) * along.1
                }
                None => 0.0,
            }))
        })?;
        let start = or_else(prop(glyph, "firstCharacter")?, || {
            Ok(V::Number(index as f64))
        })?;
        let origin = (
            prop(glyph, "x")?.into_owned(),
            prop(glyph, "y")?.into_owned(),
        );
        let advance = max(0.0, num(&advance)?);
        let ascent = num_at(metrics, "ascent")? * num_at(glyph, "fontSize")?;
        let descent = num_at(metrics, "descent")? * num_at(glyph, "fontSize")?;
        let end = match next {
            Some(next) => num(&or_else(prop(next, "firstCharacter")?, || {
                Ok(V::Number(index as f64 + 1.0))
            })?)?,
            None => num(&add_n(&start, 1.0)?)?,
        };
        placed.push(Placed {
            origin,
            along,
            up: (-sin(rotation), -cos(rotation)),
            advance,
            ascent,
            descent,
            start,
            end: min(end, text_length),
        });
    }
    Ok(placed)
}

fn glyph_at(glyph: &Placed, distance: f64, height: f64) -> R<V> {
    let x = add_n(
        &add_n(&glyph.origin.0, glyph.along.0 * distance)?,
        glyph.up.0 * height,
    )?;
    let y = add_n(
        &add_n(&glyph.origin.1, glyph.along.1 * distance)?,
        glyph.up.1 * height,
    )?;
    Ok(point(x, y))
}

fn distance_of(glyph: &Placed, index: f64) -> R<f64> {
    let start = num(&glyph.start)?;
    let count = glyph.end - start;
    if count <= 0.0 {
        return Ok(0.0);
    }
    Ok((glyph.advance * min(max(index - start, 0.0), count)) / count)
}

/// Port of `pathTextIndexAt` (`packages/core/src/text/path/caret.ts:90`).
pub fn path_text_index_at(
    glyphs: serde_json::Value,
    text_length: f64,
    point: serde_json::Value,
    metrics: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (glyphs, point, metrics) = (arg(&glyphs)?, arg(&point)?, arg(&metrics)?);
    let mut best: Option<(Placed, f64)> = None;
    let mut best_gap = f64::INFINITY;
    for glyph in placed_glyphs(&glyphs, text_length, &metrics)? {
        let dx = num_at(&point, "x")? - num(&glyph.origin.0)?;
        let dy = num_at(&point, "y")? - num(&glyph.origin.1)?;
        let distance = dx * glyph.along.0 + dy * glyph.along.1;
        let height = dx * glyph.up.0 + dy * glyph.up.1;
        let gap = hypot(
            max(max(0.0, -distance), distance - glyph.advance),
            max(max(0.0, -glyph.descent - height), height - glyph.ascent),
        );
        if gap < best_gap {
            best_gap = gap;
            best = Some((glyph, distance));
        }
    }
    let Some((glyph, distance)) = best else {
        return out(&V::Number(text_length));
    };
    let count = glyph.end - num(&glyph.start)?;
    if count <= 0.0 || glyph.advance <= 0.0 {
        return out(&glyph.start);
    }
    let step = glyph.advance / count;
    let offset = min(max(js::math_round(distance / step), 0.0), count);
    out(&add_n(&glyph.start, offset)?)
}

/// Port of `pathTextSelectionQuads` (`packages/core/src/text/path/caret.ts:121`).
pub fn path_text_selection_quads(
    glyphs: serde_json::Value,
    text_length: f64,
    from: f64,
    to: f64,
    metrics: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (glyphs, metrics) = (arg(&glyphs)?, arg(&metrics)?);
    let mut quads = Vec::new();
    for glyph in placed_glyphs(&glyphs, text_length, &metrics)? {
        if glyph.end <= from || num(&glyph.start)? >= to {
            continue;
        }
        let start = distance_of(&glyph, from)?;
        let end = distance_of(&glyph, to)?;
        if !(end > start) {
            continue;
        }
        quads.push(V::Array(vec![
            glyph_at(&glyph, start, -glyph.descent)?,
            glyph_at(&glyph, end, -glyph.descent)?,
            glyph_at(&glyph, end, glyph.ascent)?,
            glyph_at(&glyph, start, glyph.ascent)?,
        ]));
    }
    out(&V::Array(quads))
}

// --- sampling.ts ------------------------------------------------------------------------------

/// A cubic's control points as values and as the numbers arithmetic reads from them.
struct Cubic {
    value: V,
    n: [f64; 8],
}

/// A path sampled here: the plain-value form `pointAtArc` reads, and the numbers.
struct Sampled {
    value: V,
    xs: Vec<f64>,
    ys: Vec<f64>,
    length: f64,
    closed: bool,
}

fn path_curves(data: &V, rect: &V) -> R<Option<Vec<Cubic>>> {
    let size = prop(data, "normalizedSize")?;
    let (nx, ny) = (num_at(&size, "x")?, num_at(&size, "y")?);
    if !(nx > 0.0) || !(ny > 0.0) {
        return Ok(None);
    }
    let sx = num_at(rect, "width")? / nx;
    let sy = num_at(rect, "height")? / ny;
    let at = |x: &V, y: &V| -> R<V> {
        Ok(point(
            add_n(&*prop(rect, "x")?, num(x)? * sx)?,
            add_n(&*prop(rect, "y")?, num(y)? * sy)?,
        ))
    };
    let network = prop(data, "network")?;
    let mut curves = Vec::new();
    for segment in iterate(&*prop(&network, "segments")?)? {
        let start = at_method(&*prop(&network, "vertices")?, &*prop(&segment, "start")?)?;
        let end = at_method(&*prop(&network, "vertices")?, &*prop(&segment, "end")?)?;
        if !ops::truthy(&start) || !ops::truthy(&end) {
            return Ok(None);
        }
        let (sx_, sy_) = (prop(&start, "x")?, prop(&start, "y")?);
        let (ex, ey) = (prop(&end, "x")?, prop(&end, "y")?);
        let ts = prop(&segment, "tangentStart")?;
        let p1 = at(
            &add(&sx_, &*prop(&ts, "x")?)?,
            &add(&sy_, &*prop(&ts, "y")?)?,
        )?;
        let te = prop(&segment, "tangentEnd")?;
        let p2 = at(&add(&ex, &*prop(&te, "x")?)?, &add(&ey, &*prop(&te, "y")?)?)?;
        let points = [at(&sx_, &sy_)?, p1, p2, at(&ex, &ey)?];
        let mut n = [0.0; 8];
        for (i, p) in points.iter().enumerate() {
            n[2 * i] = num_at(p, "x")?;
            n[2 * i + 1] = num_at(p, "y")?;
        }
        let [p0, p1, p2, p3] = points;
        let value = V::Object(
            [("p0", p0), ("p1", p1), ("p2", p2), ("p3", p3)]
                .into_iter()
                .collect(),
        );
        curves.push(Cubic { value, n });
    }
    Ok((!curves.is_empty()).then_some(curves))
}

fn cubic_point(n: &[f64; 8], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * n[0] + b * n[2] + c * n[4] + d * n[6],
        a * n[1] + b * n[3] + c * n[5] + d * n[7],
    )
}

fn cubic_derivative(n: &[f64; 8], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = 3.0 * u * u;
    let b = 6.0 * u * t;
    let c = 3.0 * t * t;
    (
        a * (n[2] - n[0]) + b * (n[4] - n[2]) + c * (n[6] - n[4]),
        a * (n[3] - n[1]) + b * (n[5] - n[3]) + c * (n[7] - n[5]),
    )
}

fn hull_length(n: &[f64; 8]) -> f64 {
    hypot(n[2] - n[0], n[3] - n[1])
        + hypot(n[4] - n[2], n[5] - n[3])
        + hypot(n[6] - n[4], n[7] - n[5])
}

fn sample(data: &V, rect: &V) -> R<Option<Sampled>> {
    let Some(curves) = path_curves(data, rect)? else {
        return Ok(None);
    };
    let hulls: Vec<f64> = curves.iter().map(|c| hull_length(&c.n)).collect();
    let hull = hulls.iter().fold(0.0, |sum, v| sum + v);
    if !(hull > 0.0) || !hull.is_finite() {
        return Ok(None);
    }
    let target = clamp((hull * 2.0).ceil(), MIN_SAMPLES, MAX_SAMPLES);
    let steps: Vec<f64> = hulls
        .iter()
        .map(|v| max(MIN_CURVE_STEPS, js::math_round((target * v) / hull)))
        .collect();
    let count = steps.iter().map(|s| *s as usize + 1).sum();
    let (mut xs, mut ys, mut cum) = (
        Vec::with_capacity(count),
        Vec::with_capacity(count),
        Vec::with_capacity(count),
    );
    let (mut curve_index, mut ts) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut length = 0.0;
    for (curve, cubic) in curves.iter().enumerate() {
        let n = steps[curve] as usize;
        for step in 0..=n {
            let t = step as f64 / steps[curve];
            let (x, y) = cubic_point(&cubic.n, t);
            if let (Some(px), Some(py)) = (xs.last(), ys.last())
                && step > 0
            {
                length += hypot(x - px, y - py);
            }
            xs.push(x);
            ys.push(y);
            cum.push(length);
            curve_index.push(curve as f64);
            ts.push(t);
        }
    }
    if !(length > 0.0) {
        return Ok(None);
    }
    let last = count - 1;
    let closed = hypot(xs[last] - xs[0], ys[last] - ys[0]) < length / 1024.0 + 1e-6;
    let value = V::Object(
        [
            (
                "curves",
                V::Array(curves.into_iter().map(|c| c.value).collect()),
            ),
            ("xs", numbers(&xs)),
            ("ys", numbers(&ys)),
            ("cum", numbers(&cum)),
            ("curveIndex", numbers(&curve_index)),
            ("ts", numbers(&ts)),
            ("length", V::Number(length)),
            ("closed", V::Bool(closed)),
        ]
        .into_iter()
        .collect(),
    );
    Ok(Some(Sampled {
        value,
        xs,
        ys,
        length,
        closed,
    }))
}

/// A point on the path with its unit tangent and arc length.
#[derive(Clone, Copy)]
struct PathPoint {
    x: f64,
    y: f64,
    tx: f64,
    ty: f64,
    s: f64,
}

impl PathPoint {
    fn value(self) -> V {
        V::Object(
            [
                ("x", V::Number(self.x)),
                ("y", V::Number(self.y)),
                ("tx", V::Number(self.tx)),
                ("ty", V::Number(self.ty)),
                ("s", V::Number(self.s)),
            ]
            .into_iter()
            .collect(),
        )
    }
}

fn cubic_numbers(curve: &V) -> R<[f64; 8]> {
    if let V::Undefined | V::Null = curve {
        let kind = if matches!(curve, V::Undefined) {
            "undefined"
        } else {
            "null"
        };
        return Err(format!(
            "TypeError: Cannot destructure property 'p0' of 'undefined' as it is {kind}."
        ));
    }
    ops::check_readable(curve, "p0")?;
    let mut n = [0.0; 8];
    for (i, key) in ["p0", "p1", "p2", "p3"].iter().enumerate() {
        let p = prop(curve, key)?;
        n[2 * i] = num_at(&p, "x")?;
        n[2 * i + 1] = num_at(&p, "y")?;
    }
    Ok(n)
}

fn point_at_arc_value(path: &V, s_in: f64) -> R<PathPoint> {
    let closed = ops::truthy(&*prop(path, "closed")?);
    let s = if closed {
        let length = num_at(path, "length")?;
        ((s_in % length) + length) % length
    } else {
        min(max(s_in, 0.0), num_at(path, "length")?)
    };
    let cum = prop(path, "cum")?;
    let curve_index = prop(path, "curveIndex")?;
    let ts = prop(path, "ts")?;
    let mut lo = 0.0;
    let mut hi = num_at(&cum, "length")? - 1.0;
    while hi - lo > 1.0 {
        let mid = f64::from(ops::to_int32(lo + hi) >> 1);
        if num_item(&cum, mid)? < s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = num_item(&cum, hi)? - num_item(&cum, lo)?;
    let (ci_lo, ci_hi) = (item(&curve_index, lo)?, item(&curve_index, hi)?);
    let same_curve = ops::strict_equals(&ci_lo, &ci_hi);
    let curves = prop(path, "curves")?;
    let curve = item_by(&curves, if same_curve { &ci_lo } else { &ci_hi })?;
    let t = if same_curve && span > 0.0 {
        let rise = (num_item(&ts, hi)? - num_item(&ts, lo)?) * (s - num_item(&cum, lo)?);
        num(&add_n(&*item(&ts, lo)?, rise / span)?)?
    } else {
        num_item(&ts, hi)?
    };
    let n = cubic_numbers(&curve)?;
    let (x, y) = cubic_point(&n, t);
    let (mut dx, mut dy) = cubic_derivative(&n, t);
    if hypot(dx, dy) < 1e-9 {
        let xs = prop(path, "xs")?;
        dx = num_item(&xs, hi)? - num_item(&xs, lo)?;
        let ys = prop(path, "ys")?;
        dy = num_item(&ys, hi)? - num_item(&ys, lo)?;
    }
    if hypot(dx, dy) < 1e-9 {
        dx = n[6] - n[0];
        dy = n[7] - n[1];
    }
    let h = hypot(dx, dy);
    let norm = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    Ok(PathPoint {
        x,
        y,
        tx: dx / norm,
        ty: dy / norm,
        s,
    })
}

fn nearest_arc_point_value(path: &V, px: f64, py: f64) -> R<PathPoint> {
    let mut best = 0.0;
    let mut best_d = f64::INFINITY;
    let mut index = 0.0;
    loop {
        let xs = prop(path, "xs")?;
        if !(index < num_at(&xs, "length")?) {
            break;
        }
        let ys = prop(path, "ys")?;
        let d = pow(num_item(&xs, index)? - px, 2.0) + pow(num_item(&ys, index)? - py, 2.0);
        if d < best_d {
            best_d = d;
            best = index;
        }
        index += 1.0;
    }
    let start = num_item(&*prop(path, "cum")?, best)?;
    let point = point_at_arc_value(path, start)?;
    let along = (px - point.x) * point.tx + (py - point.y) * point.ty;
    point_at_arc_value(path, point.s + along)
}

/// Port of `pointAtArc` (`packages/core/src/text/path/sampling.ts:133`).
pub fn point_at_arc(path: serde_json::Value, s_in: f64) -> Result<serde_json::Value, String> {
    out(&point_at_arc_value(&arg(&path)?, s_in)?.value())
}

/// Port of `nearestArcPoint` (`packages/core/src/text/path/sampling.ts:167`).
pub fn nearest_arc_point(
    path: serde_json::Value,
    px: f64,
    py: f64,
) -> Result<serde_json::Value, String> {
    out(&nearest_arc_point_value(&arg(&path)?, px, py)?.value())
}

fn start_distance(data: &V, path: &V) -> R<V> {
    let start_segment = or_else(prop(data, "startSegment")?, || Ok(V::Number(0.0)))?;
    if less(&start_segment, &V::Number(0.0))?
        || greater_eq(&start_segment, &*prop(&*prop(path, "curves")?, "length")?)?
    {
        return Ok(V::Null);
    }
    let t = clamp(num_at(data, "tValue")?, 0.0, 1.0);
    let cum = prop(path, "cum")?;
    let curve_index = prop(path, "curveIndex")?;
    let ts = prop(path, "ts")?;
    let mut index = 1.0;
    while index < num_at(&cum, "length")? {
        if !ops::strict_equals(&*item(&curve_index, index)?, &start_segment)
            || num_item(&ts, index)? < t
        {
            index += 1.0;
            continue;
        }
        let span = num_item(&ts, index)? - num_item(&ts, index - 1.0)?;
        let f = if span > 0.0 {
            (t - num_item(&ts, index - 1.0)?) / span
        } else {
            0.0
        };
        let rise = (num_item(&cum, index)? - num_item(&cum, index - 1.0)?) * f;
        return add_n(&*item(&cum, index - 1.0)?, rise);
    }
    Ok(V::Null)
}

/// Port of `textPathStartDistance` (`packages/core/src/text/path/sampling.ts:186`).
pub fn text_path_start_distance(
    data: serde_json::Value,
    path: serde_json::Value,
) -> Result<serde_json::Value, String> {
    out(&start_distance(&arg(&data)?, &arg(&path)?)?)
}

/// Port of `textPathStartArc` (`packages/core/src/text/path/sampling.ts:205`).
pub fn text_path_start_arc(
    data: serde_json::Value,
    path: serde_json::Value,
) -> Result<f64, String> {
    let (data, path) = (arg(&data)?, arg(&path)?);
    let start = if matches!(*prop(&data, "startSegment")?, V::Undefined) {
        V::Null
    } else {
        start_distance(&data, &path)?
    };
    let start = if ops::nullish(&start) {
        num_at(&data, "tValue")? * num_at(&path, "length")?
    } else {
        num(&start)?
    };
    Ok(clamp(start, 0.0, num_at(&path, "length")?))
}

// --- fitting.ts -------------------------------------------------------------------------------

/// `cx0 + c * a + t` with `cx0` a value that may be a string.
fn shifted(centre: &V, scaled: f64, t: f64) -> R<f64> {
    match centre {
        V::Number(c) => Ok(c + scaled + t),
        _ => num(&add_n(&add_n(centre, scaled)?, t)?),
    }
}

/// Port of `fitTextPathBoxToGlyphs` (`packages/core/src/text/path/fitting.ts:24`).
pub fn fit_text_path_box_to_glyphs(
    data: serde_json::Value,
    box0: serde_json::Value,
    glyphs: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (data, box0, glyphs) = (arg(&data)?, arg(&box0)?, arg(&glyphs)?);
    let length = match &glyphs {
        V::Undefined | V::Null => V::Undefined,
        _ => prop(&glyphs, "length")?.into_owned(),
    };
    if !ops::truthy(&length) {
        return Ok(None);
    }
    let result = fitted_box(&data, &box0, &glyphs)?;
    // The memo is a `WeakMap` keyed by the glyphs: a primitive key throws.
    if matches!(
        glyphs,
        V::String(_) | V::Number(_) | V::Bool(_) | V::BigInt(_)
    ) {
        return Err(type_error("Invalid value used as weak map key"));
    }
    result.map(|r| out(&r)).transpose()
}

fn fitted_box(data: &V, box0: &V, glyphs: &V) -> R<Option<V>> {
    let (bw, bh) = (num_at(box0, "width")?, num_at(box0, "height")?);
    if !(bw > 0.0) || !(bh > 0.0) {
        return Ok(None);
    }
    let Some(reference) = sample(data, box0)? else {
        return Ok(None);
    };
    let cx0 = add_n(&*prop(box0, "x")?, bw / 2.0)?;
    let cy0 = add_n(&*prop(box0, "y")?, bh / 2.0)?;
    let (cx, cy) = (num(&cx0)?, num(&cy0)?);
    let (mut c, mut tx, mut ty) = (1.0, 0.0, 0.0);
    for _ in 0..8 {
        let (mut saa, mut sab, mut sax, mut say, mut sbx, mut sby) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for g in iterate(glyphs)? {
            let (gx, gy) = (num_at(&g, "x")?, num_at(&g, "y")?);
            let mut best_d = f64::INFINITY;
            let (mut ai, mut aj) = (0.0, 0.0);
            for (x, y) in reference.xs.iter().zip(&reference.ys) {
                let px = shifted(&cx0, c * (x - cx), tx)?;
                let py = shifted(&cy0, c * (y - cy), ty)?;
                let d = pow(px - gx, 2.0) + pow(py - gy, 2.0);
                if d < best_d {
                    best_d = d;
                    ai = x - cx;
                    aj = y - cy;
                }
            }
            let (bx, by) = (gx - cx, gy - cy);
            saa += ai * ai + aj * aj;
            sab += ai * bx + aj * by;
            sax += ai;
            say += aj;
            sbx += bx;
            sby += by;
        }
        let n = num_at(glyphs, "length")?;
        let (a_bar_x, a_bar_y, b_bar_x, b_bar_y) = (sax / n, say / n, sbx / n, sby / n);
        let var_a = saa - n * (a_bar_x * a_bar_x + a_bar_y * a_bar_y);
        let cov_ab = sab - n * (a_bar_x * b_bar_x + a_bar_y * b_bar_y);
        let fitted_c = if var_a > 1e-6 { cov_ab / var_a } else { c };
        let new_c = min(max(fitted_c, 0.5), 2.0);
        let new_tx = b_bar_x - new_c * a_bar_x;
        let new_ty = b_bar_y - new_c * a_bar_y;
        let converged =
            (new_c - c).abs() < 1e-4 && (new_tx - tx).abs() < 0.05 && (new_ty - ty).abs() < 0.05;
        (c, tx, ty) = (new_c, new_tx, new_ty);
        if converged {
            break;
        }
    }
    Ok(Some(V::Object(
        [
            ("x", V::Number(cx - (bw * c) / 2.0 + tx)),
            ("y", V::Number(cy - (bh * c) / 2.0 + ty)),
            ("width", V::Number(bw * c)),
            ("height", V::Number(bh * c)),
        ]
        .into_iter()
        .collect(),
    )))
}

// --- layout.ts --------------------------------------------------------------------------------

fn normalize_angle(a: f64) -> f64 {
    let mut r = a % TWO_PI;
    if r > PI {
        r -= TWO_PI;
    }
    if r < -PI {
        r += TWO_PI;
    }
    r
}

fn base_rotation(p: PathPoint, forward: bool) -> f64 {
    let (tx, ty) = if forward {
        (p.tx, p.ty)
    } else {
        (-p.tx, -p.ty)
    };
    -atan2(ty, tx)
}

fn chord_rotation(start: PathPoint, end: PathPoint, forward: bool) -> f64 {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    if hypot(dx, dy) < 1e-6 {
        return base_rotation(start, forward);
    }
    -atan2(dy, dx)
}

/// `glyphSpan` over a deltas value of any shape.
fn glyph_span(deltas: &V, index: f64) -> R<f64> {
    if index + 1.0 < num_at(deltas, "length")? {
        return Ok(num_item(deltas, index + 1.0)? - num_item(deltas, index)?);
    }
    Ok(if index > 0.0 {
        num_item(deltas, index)? - num_item(deltas, index - 1.0)?
    } else {
        0.0
    })
}

/// Port of `calibratePathTextLayout` (`packages/core/src/text/path/layout.ts:61`).
pub fn calibrate_path_text_layout(
    glyphs: serde_json::Value,
    data: serde_json::Value,
    r#box: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (glyphs, data, rect) = (arg(&glyphs)?, arg(&data)?, arg(&r#box)?);
    if ops::strict_equals(&*prop(&glyphs, "length")?, &V::Number(0.0)) {
        return Ok(None);
    }
    let Some(path) = sample(&data, &rect)? else {
        return Ok(None);
    };
    let items = iterate(&glyphs)?;
    let mut positions = Vec::with_capacity(items.len());
    let mut offsets = Vec::with_capacity(items.len());
    for g in &items {
        let p = nearest_arc_point_value(&path.value, num_at(g, "x")?, num_at(g, "y")?)?;
        offsets.push((num_at(g, "x")? - p.x) * -p.ty + (num_at(g, "y")? - p.y) * p.tx);
        positions.push(p);
    }
    let s0 = positions
        .first()
        .ok_or_else(|| type_error("Cannot read properties of undefined (reading 's')"))?
        .s;
    let forward = || -> R<bool> { Ok(ops::truthy(&*prop(&data, "forward")?)) };
    let mut deltas = Vec::with_capacity(positions.len());
    for p in &positions {
        let mut d = p.s - s0;
        if path.closed {
            if forward()? && d < -path.length / 2.0 {
                d += path.length;
            }
            if !forward()? && d > path.length / 2.0 {
                d -= path.length;
            }
        }
        deltas.push(d);
    }
    let deltas_value = numbers(&deltas);
    if !matches!(glyphs, V::Array(_) | V::Bytes(_)) {
        return Err(type_error("glyphs.entries is not a function"));
    }
    let mut phases = Vec::with_capacity(items.len());
    for (index, g) in items.iter().enumerate() {
        let p = positions[index];
        let end = point_at_arc_value(&path.value, p.s + glyph_span(&deltas_value, index as f64)?)?;
        let rotation = num(&or_else(prop(g, "rotation")?, || Ok(V::Number(0.0)))?)?;
        phases.push(normalize_angle(
            rotation - chord_rotation(p, end, forward()?),
        ));
    }
    let layout = V::Object(
        [
            ("anchor", V::Number(s0 / path.length)),
            ("deltas", deltas_value),
            ("offsets", numbers(&offsets)),
            ("phases", numbers(&phases)),
        ]
        .into_iter()
        .collect(),
    );
    out(&layout).map(Some)
}

/// Port of `layoutPathTextFromAdvances` (`packages/core/src/text/path/layout.ts:114`).
pub fn layout_path_text_from_advances(
    data: serde_json::Value,
    r#box: serde_json::Value,
    anchor: f64,
    offset: f64,
    glyph_sources: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (data, rect, sources) = (arg(&data)?, arg(&r#box)?, arg(&glyph_sources)?);
    let Some(path) = sample(&data, &rect)? else {
        return Ok(None);
    };
    let forward = ops::truthy(&*prop(&data, "forward")?);
    let dir = if forward { 1.0 } else { -1.0 };
    let mut s = anchor * path.length;
    let glyphs = map_objects(&sources, |src, _| {
        let p = point_at_arc_value(&path.value, s)?;
        let advance = num_at(src, "advance")? * num_at(src, "fontSize")?;
        s += dir * advance;
        let end = point_at_arc_value(&path.value, s)?;
        Ok(V::Object(
            [
                ("commandsBlob", prop(src, "commandsBlob")?.into_owned()),
                ("x", V::Number(p.x + -p.ty * offset)),
                ("y", V::Number(p.y + p.tx * offset)),
                ("fontSize", prop(src, "fontSize")?.into_owned()),
                (
                    "rotation",
                    V::Number(normalize_angle(chord_rotation(p, end, forward))),
                ),
                ("advance", V::Number(advance)),
            ]
            .into_iter()
            .collect(),
        ))
    })?;
    out(&glyphs).map(Some)
}

/// Port of `reflowPathTextGlyphs` (`packages/core/src/text/path/layout.ts:140`).
pub fn reflow_path_text_glyphs(
    glyphs: serde_json::Value,
    data: serde_json::Value,
    layout: serde_json::Value,
    r#box: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (glyphs, data, layout, rect) = (arg(&glyphs)?, arg(&data)?, arg(&layout)?, arg(&r#box)?);
    let count = prop(&glyphs, "length")?.into_owned();
    if !ops::strict_equals(&count, &*prop(&*prop(&layout, "deltas")?, "length")?) {
        return Ok(None);
    }
    let Some(path) = sample(&data, &rect)? else {
        return Ok(None);
    };
    let s0 = num_at(&layout, "anchor")? * path.length;
    let reflowed = map_objects(&glyphs, |g, i| {
        let i = i as f64;
        let deltas = prop(&layout, "deltas")?;
        let p = point_at_arc_value(
            &path.value,
            num(&add(&V::Number(s0), &*item(&deltas, i)?)?)?,
        )?;
        let end = point_at_arc_value(&path.value, p.s + glyph_span(&deltas, i)?)?;
        let off = num_item(&*prop(&layout, "offsets")?, i)?;
        let mut object = spread(g);
        object.insert("commandsBlob", new_bytes(&*prop(g, "commandsBlob")?)?);
        object.insert("x", V::Number(p.x + -p.ty * off));
        object.insert("y", V::Number(p.y + p.tx * off));
        let forward = ops::truthy(&*prop(&data, "forward")?);
        let phase = num_item(&*prop(&layout, "phases")?, i)?;
        object.insert(
            "rotation",
            V::Number(normalize_angle(chord_rotation(p, end, forward) + phase)),
        );
        object.insert("scaleX", V::Undefined);
        object.insert("scaleY", V::Undefined);
        Ok(V::Object(object))
    })?;
    out(&reflowed).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_concatenates_strings_and_adds_numbers() {
        // Node: "1" + 2 === "12", null + 1 === 1, [5] + 1 === "51".
        assert_eq!(add_n(&V::string("1"), 2.0), Ok(V::string("12")));
        assert_eq!(add_n(&V::Null, 1.0), Ok(V::Number(1.0)));
        assert_eq!(
            add_n(&V::Array(vec![V::Number(5.0)]), 1.0),
            Ok(V::string("51"))
        );
    }

    #[test]
    fn math_max_and_min_order_signed_zeros() {
        // Node: Object.is(Math.max(-0, 0), 0), Object.is(Math.min(0, -0), -0).
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(max(f64::NAN, 1.0).is_nan());
    }

    #[test]
    fn at_counts_from_the_end_for_negative_indexes() {
        let list = V::Array(vec![V::Number(1.0), V::Number(2.0)]);
        assert_eq!(at_method(&list, &V::Number(-1.0)), Ok(V::Number(2.0)));
        assert_eq!(at_method(&list, &V::Undefined), Ok(V::Number(1.0)));
        assert_eq!(at_method(&list, &V::Number(2.0)), Ok(V::Undefined));
        assert!(at_method(&V::Object(JsObject::new()), &V::Number(0.0)).is_err());
    }
}
