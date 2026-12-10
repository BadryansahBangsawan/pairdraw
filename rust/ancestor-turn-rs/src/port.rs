//! The Rust port of `packages/scene-graph/src/ancestor-turn.ts`.
//!
//! The arguments arrive as JavaScript values, so property reads, `ToNumber`, `+` and the values
//! passed through untouched behave as the original's do on any input, malformed ones included.
//! The turns on the numbers read are the shared `scene_graph::scene::geometry::ancestor_turn`.

#![forbid(unsafe_code)]

use scene_graph::scene::geometry::ancestor_turn::{self as shared, TurnedBox, max4, min4};
use serde_json::{Value, json};

use crate::js;

/// A JavaScript value seen through its markers.
enum Js<'a> {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Array(&'a [Value]),
    Object(&'a serde_json::Map<String, Value>),
}

fn view(value: &Value) -> Js<'_> {
    if js::is_undefined(value) {
        return Js::Undefined;
    }
    if let Some(n) = js::as_number(value) {
        return Js::Num(n);
    }
    if let Some(units) = js::string_units(value) {
        return Js::Str(units);
    }
    match value {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Array(items) => Js::Array(items),
        Value::Object(o) => match o.get("$object").and_then(Value::as_object) {
            Some(inner) if o.len() == 1 => Js::Object(inner),
            _ => Js::Object(o),
        },
        // Every number is a `Js::Num` above.
        Value::Number(_) | Value::String(_) => Js::Undefined,
    }
}

/// `value[key]`, throwing on `null` and `undefined` as JavaScript does.
fn get(value: &Value, key: &str) -> Result<Value, String> {
    let index = key.parse::<usize>().ok();
    match view(value) {
        Js::Undefined | Js::Null => {
            let what = if value.is_null() { "null" } else { "undefined" };
            Err(format!(
                "TypeError: Cannot read properties of {what} (reading '{key}')"
            ))
        }
        Js::Object(o) => Ok(o.get(key).cloned().unwrap_or_else(js::undefined)),
        Js::Array(items) => Ok(index
            .and_then(|i| items.get(i))
            .cloned()
            .unwrap_or_else(js::undefined)),
        Js::Str(units) => Ok(index
            .and_then(|i| units.get(i))
            .map_or_else(js::undefined, |&u| js::utf16_string(&[u]))),
        Js::Bool(_) | Js::Num(_) => Ok(js::undefined()),
    }
}

/// `let { x, y } = point`.
fn destructure(point: &Value) -> Result<(Value, Value), String> {
    if point.is_null() || js::is_undefined(point) {
        let what = if point.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot destructure property 'x' of 'point' as it is {what}."
        ));
    }
    Ok((get(point, "x")?, get(point, "y")?))
}

fn is_js_space(c: u16) -> bool {
    matches!(
        c,
        0x09..=0x0D
            | 0x20
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// `ToNumber` of a string.
fn string_to_number(units: &[u16]) -> f64 {
    let start = units.iter().position(|&c| !is_js_space(c));
    let end = units.iter().rposition(|&c| !is_js_space(c));
    let (Some(start), Some(end)) = (start, end) else {
        return 0.0;
    };
    let Ok(text) = String::from_utf16(&units[start..=end]) else {
        return f64::NAN;
    };
    let radix = |prefix: [&str; 2], radix| {
        prefix
            .iter()
            .find_map(|p| text.strip_prefix(p))
            .map(|digits| {
                digits.chars().try_fold(0.0, |n: f64, c| {
                    c.to_digit(radix)
                        .map(|d| n * f64::from(radix) + f64::from(d))
                })
            })
    };
    for (prefix, base) in [(["0x", "0X"], 16), (["0o", "0O"], 8), (["0b", "0B"], 2)] {
        if let Some(n) = radix(prefix, base) {
            return n.filter(|_| text.len() > 2).unwrap_or(f64::NAN);
        }
    }
    match text.as_str() {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let digits = text.trim_start_matches(['+', '-']);
    let decimal = digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && text.len() - digits.len() <= 1
        && digits
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
    if decimal {
        text.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `String(value)` as code units, for `+` with a string on either side.
fn to_js_string(value: &Value) -> Vec<u16> {
    let text = match view(value) {
        Js::Str(units) => return units,
        Js::Undefined => "undefined".to_string(),
        Js::Null => "null".to_string(),
        Js::Bool(b) => b.to_string(),
        Js::Num(n) => js::number_to_string(n),
        Js::Object(_) => "[object Object]".to_string(),
        Js::Array(items) => {
            let parts: Vec<Vec<u16>> = items
                .iter()
                .map(|item| match view(item) {
                    Js::Undefined | Js::Null => Vec::new(),
                    _ => to_js_string(item),
                })
                .collect();
            return parts.join(&u16::from(b','));
        }
    };
    text.encode_utf16().collect()
}

/// `ToNumber` of a received value.
fn num(value: &Value) -> f64 {
    match view(value) {
        Js::Undefined | Js::Object(_) => f64::NAN,
        Js::Null => 0.0,
        Js::Bool(b) => f64::from(u8::from(b)),
        Js::Num(n) => n,
        Js::Str(units) => string_to_number(&units),
        Js::Array(_) => string_to_number(&to_js_string(value)),
    }
}

/// JavaScript's `a + b`.
fn add(a: &Value, b: &Value) -> Value {
    let stringish = |v: &Value| matches!(view(v), Js::Str(_) | Js::Array(_) | Js::Object(_));
    if stringish(a) || stringish(b) {
        return js::utf16_string(&[to_js_string(a), to_js_string(b)].concat());
    }
    js::number(num(a) + num(b))
}

fn truthy(value: &Value) -> bool {
    match view(value) {
        Js::Undefined | Js::Null => false,
        Js::Bool(b) => b,
        Js::Num(n) => n != 0.0 && !n.is_nan(),
        Js::Str(units) => !units.is_empty(),
        Js::Array(_) | Js::Object(_) => true,
    }
}

fn nullish(value: &Value) -> bool {
    value.is_null() || js::is_undefined(value)
}

fn point(x: f64, y: f64) -> Value {
    json!({ "x": js::number(x), "y": js::number(y) })
}

/// `isTurned`.
fn turned(node: &Value) -> Result<bool, String> {
    let rotation = get(node, "rotation")?;
    let unrotated = nullish(&rotation) || matches!(view(&rotation), Js::Num(n) if n == 0.0);
    Ok(!unrotated || truthy(&get(node, "flipX")?) || truthy(&get(node, "flipY")?))
}

/// `transformLocalPoint` after `point` is destructured: unturned coordinates pass through as given.
fn transform(node: &Value, x: Value, y: Value) -> Result<(Value, Value), String> {
    let rotation = get(node, "rotation")?;
    let rotated = !(nullish(&rotation) || matches!(view(&rotation), Js::Num(n) if n == 0.0));
    let line = rotated
        && matches!(view(&get(node, "type")?), Js::Str(t) if t == "LINE".encode_utf16().collect::<Vec<_>>());
    let flip_x = truthy(&get(node, "flipX")?);
    let flip_y = truthy(&get(node, "flipY")?);
    let size = |key| -> Result<f64, String> {
        Ok(
            if rotated || (key == "width" && flip_x) || (key == "height" && flip_y) {
                num(&get(node, key)?)
            } else {
                f64::NAN
            },
        )
    };
    let turned = TurnedBox {
        line,
        width: size("width")?,
        height: size("height")?,
        rotation: rotated.then(|| num(&rotation)),
        flip_x,
        flip_y,
    };
    let (tx, ty) = turned.transform_local_point(num(&x), num(&y));
    Ok((
        if rotated || flip_x { js::number(tx) } else { x },
        if rotated || flip_y { js::number(ty) } else { y },
    ))
}

/// The local point `(x, y)` turned, as numbers.
fn transform_num(node: &Value, x: f64, y: f64) -> Result<(f64, f64), String> {
    let (x, y) = transform(node, js::number(x), js::number(y))?;
    Ok((num(&x), num(&y)))
}

fn apply_turn(turn: &Value, x: f64, y: f64) -> Result<(f64, f64), String> {
    let t = |i: &str| get(turn, i).map(|v| num(&v));
    let turn = [t("0")?, t("1")?, t("2")?, t("3")?];
    Ok(shared::apply_turn(&turn, x, y))
}

/// `turnedLocalPoint`; `unturned` is `ancestors === UNTURNED`.
fn turned_point(
    node: &Value,
    at: &Value,
    ancestors: &Value,
    unturned: bool,
) -> Result<(Value, Value), String> {
    let (x, y) = destructure(at)?;
    let (tx, ty) = transform(node, x, y)?;
    if unturned {
        return Ok((tx, ty));
    }
    let (ox, oy) = transform_num(node, 0.0, 0.0)?;
    let (mx, my) = apply_turn(ancestors, num(&tx) - ox, num(&ty) - oy)?;
    Ok((js::number(ox + mx), js::number(oy + my)))
}

/// Port of `degToRad` (`packages/scene-graph/src/ancestor-turn.ts:29`).
pub fn deg_to_rad(degrees: f64) -> Result<f64, String> {
    Ok(shared::deg_to_rad(degrees))
}

/// Port of `rotatePoint` (`packages/scene-graph/src/ancestor-turn.ts:33`).
pub fn rotate_point(px: f64, py: f64, cx: f64, cy: f64, rad: f64) -> Result<Value, String> {
    let (x, y) = shared::rotate_point(px, py, cx, cy, rad);
    Ok(point(x, y))
}

/// Port of `isTurned` (`packages/scene-graph/src/ancestor-turn.ts:42`).
pub fn is_turned(node: Value) -> Result<bool, String> {
    turned(&node)
}

/// Port of `transformLocalPoint` (`packages/scene-graph/src/ancestor-turn.ts:51`).
pub fn transform_local_point(node: Value, point: Value) -> Result<Value, String> {
    let (x, y) = destructure(&point)?;
    let (x, y) = transform(&node, x, y)?;
    Ok(json!({ "x": x, "y": y }))
}

/// Port of `unturnedTopLeft` (`packages/scene-graph/src/ancestor-turn.ts:69`).
pub fn unturned_top_left(node: Value, origin: Value) -> Result<Value, String> {
    let (ox, oy) = transform_num(&node, 0.0, 0.0)?;
    let x = num(&get(&origin, "x")?) - ox;
    let y = num(&get(&origin, "y")?) - oy;
    Ok(point(x, y))
}

/// Port of `childrenTurn` (`packages/scene-graph/src/ancestor-turn.ts:83`).
pub fn children_turn(node: Value, ancestors: Value) -> Result<Value, String> {
    if !turned(&node)? {
        return Ok(ancestors);
    }
    let (ox, oy) = transform_num(&node, 0.0, 0.0)?;
    let (ax, ay) = transform_num(&node, 1.0, 0.0)?;
    let (bx, by) = transform_num(&node, 0.0, 1.0)?;
    let x = apply_turn(&ancestors, ax - ox, ay - oy)?;
    let y = apply_turn(&ancestors, bx - ox, by - oy)?;
    Ok(json!([
        js::number(x.0),
        js::number(y.0),
        js::number(x.1),
        js::number(y.1)
    ]))
}

/// Port of `turnedLocalPoint` (`packages/scene-graph/src/ancestor-turn.ts:142`). An array that
/// crossed from JavaScript is never the `UNTURNED` reference itself.
pub fn turned_local_point(node: Value, point: Value, ancestors: Value) -> Result<Value, String> {
    let (x, y) = turned_point(&node, &point, &ancestors, false)?;
    Ok(json!({ "x": x, "y": y }))
}

/// Port of `transformedLocalBounds` (`packages/scene-graph/src/ancestor-turn.ts:154`). A missing
/// `ancestors` is the default `UNTURNED` reference.
pub fn transformed_local_bounds(
    node: Value,
    local: Value,
    abs: Value,
    ancestors: Value,
) -> Result<Value, String> {
    let unturned = js::is_undefined(&ancestors);
    let (lx, ly) = (get(&local, "x")?, get(&local, "y")?);
    let right = add(&lx, &get(&local, "width")?);
    let bottom = add(&ly, &get(&local, "height")?);
    let corners = [
        (lx.clone(), ly.clone()),
        (right.clone(), ly),
        (right, bottom.clone()),
        (lx, bottom),
    ];
    let mut xs = Vec::with_capacity(4);
    let mut ys = Vec::with_capacity(4);
    for (x, y) in corners {
        let at = json!({ "x": x, "y": y });
        let (px, py) = turned_point(&node, &at, &ancestors, unturned)?;
        xs.push(num(&px));
        ys.push(num(&py));
    }
    let (xs, ys) = ([xs[0], xs[1], xs[2], xs[3]], [ys[0], ys[1], ys[2], ys[3]]);
    let side = |axis: &str, values: [f64; 4], max: bool| -> Result<Value, String> {
        let extreme = if max { max4(values) } else { min4(values) };
        Ok(add(&get(&abs, axis)?, &js::number(extreme)))
    };
    Ok(json!({
        "minX": side("x", xs, false)?,
        "minY": side("y", ys, false)?,
        "maxX": side("x", xs, true)?,
        "maxY": side("y", ys, true)?,
    }))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    #[test]
    fn turns_compose_and_bounds_cover_the_box() {
        assert_eq!(deg_to_rad(180.0), Ok(PI));
        let flipped = json!({ "width": 10, "height": 4, "flipX": true });
        assert_eq!(is_turned(flipped.clone()), Ok(true));
        assert_eq!(
            transform_local_point(flipped.clone(), json!({ "x": 2, "y": 1 })),
            Ok(json!({ "x": 8, "y": 1 }))
        );
        assert_eq!(
            children_turn(flipped.clone(), json!([1, 0, 0, 1])),
            Ok(json!([-1, 0, 0, 1]))
        );
        let local = json!({ "x": 0, "y": 0, "width": 10, "height": 4 });
        assert_eq!(
            transformed_local_bounds(flipped, local, json!({ "x": 5, "y": 5 }), js::undefined()),
            Ok(json!({ "minX": 5, "minY": 5, "maxX": 15, "maxY": 9 }))
        );
        assert!(is_turned(Value::Null).is_err());
        assert!(transform_local_point(json!({}), Value::Null).is_err());
    }

    #[test]
    fn strings_convert_as_javascript_does() {
        let n = |s: &str| string_to_number(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(n(" 12 "), 12.0);
        assert_eq!(n(""), 0.0);
        assert_eq!(n("0x1f"), 31.0);
        assert!(n("1px").is_nan());
        assert!(n("inf").is_nan());
        assert_eq!(min4([0.0, -0.0, 0.0, 0.0]).to_bits(), (-0.0f64).to_bits());
    }
}
