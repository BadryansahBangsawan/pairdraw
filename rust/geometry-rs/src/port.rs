//! The Rust port of `packages/pen/src/geometry.ts`.
//!
//! These functions run as plain JavaScript on whatever structured value reaches them, so the port
//! models the JavaScript values it reads (`J`): property reads that throw on `undefined` and
//! `null`, strict and SameValueZero equality, `String()`, `Number()` and `+`. Objects and arrays
//! keep their identity as references into the argument, so `===` on them compares references.

#![forbid(unsafe_code)]

mod svg_path;
mod trig;

use serde_json::{Value, json};

use crate::js;

/// A JavaScript value read from a structured argument.
#[derive(Clone, Debug)]
enum J<'a> {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Obj(&'a Value),
}

fn wrap(value: &Value) -> J<'_> {
    match value {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::String(s) => J::Str(s.clone()),
        Value::Number(_) => J::Num(js::as_number(value).unwrap_or(f64::NAN)),
        Value::Array(_) => J::Obj(value),
        Value::Object(_) => match js::as_number(value) {
            Some(n) => J::Num(n),
            None if js::is_undefined(value) => J::Undef,
            None => J::Obj(value),
        },
    }
}

/// `value[key]`.
fn get<'a>(value: &J<'a>, key: &str) -> Result<J<'a>, String> {
    Ok(match value {
        J::Undef => {
            return Err(format!(
                "TypeError: Cannot read properties of undefined (reading '{key}')"
            ));
        }
        J::Null => {
            return Err(format!(
                "TypeError: Cannot read properties of null (reading '{key}')"
            ));
        }
        J::Obj(Value::Object(o)) => o.get(key).map_or(J::Undef, wrap),
        J::Obj(Value::Array(items)) if key == "length" => J::Num(items.len() as f64),
        J::Obj(Value::Array(items)) => array_index(key)
            .and_then(|i| items.get(i))
            .map_or(J::Undef, wrap),
        J::Str(s) if key == "length" => J::Num(s.encode_utf16().count() as f64),
        J::Str(s) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            array_index(key)
                .and_then(|i| units.get(i))
                .map_or(J::Undef, |u| J::Str(String::from_utf16_lossy(&[*u])))
        }
        _ => J::Undef,
    })
}

/// The array index a property key names, if it is one.
fn array_index(key: &str) -> Option<usize> {
    let i: u32 = key.parse().ok()?;
    (i != u32::MAX && i.to_string() == key).then_some(i as usize)
}

/// `container[key]`, with `key` turned into a property key.
fn index<'a>(container: &J<'a>, key: &J<'_>) -> Result<J<'a>, String> {
    get(container, &to_string(key))
}

/// `String(value)`.
fn to_string(value: &J<'_>) -> String {
    match value {
        J::Undef => "undefined".into(),
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Num(n) => js::number_to_string(*n),
        J::Str(s) => s.clone(),
        J::Obj(Value::Array(items)) => items
            .iter()
            .map(|item| match wrap(item) {
                J::Undef | J::Null => String::new(),
                other => to_string(&other),
            })
            .collect::<Vec<_>>()
            .join(","),
        J::Obj(_) => "[object Object]".into(),
    }
}

/// JavaScript's white space and line terminators, which `Number()` trims.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `Number(text)`.
fn string_to_number(text: &str) -> f64 {
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if rest.is_empty() || !rest.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return rest.chars().fold(0.0, |n, c| {
                n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let exponent_ok = exponent.is_none_or(|e| {
        let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
        !unsigned.is_empty() && digits(unsigned)
    });
    if (int.is_empty() && frac.is_empty()) || !digits(int) || !digits(frac) || !exponent_ok {
        return f64::NAN;
    }
    let normal = format!(
        "{}.{}e{}",
        if int.is_empty() { "0" } else { int },
        frac,
        exponent.unwrap_or("0")
    );
    sign * normal.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Number(value)`.
fn to_number(value: &J<'_>) -> f64 {
    match value {
        J::Undef => f64::NAN,
        J::Null => 0.0,
        J::Bool(b) => f64::from(u8::from(*b)),
        J::Num(n) => *n,
        J::Str(_) | J::Obj(_) => string_to_number(&to_string(value)),
    }
}

/// `String(a + b)`, the way `pathNumber` prints a sum.
fn add_to_string(a: &J<'_>, b: &J<'_>) -> String {
    match (a, b) {
        (J::Str(_) | J::Obj(_), _) | (_, J::Str(_) | J::Obj(_)) => to_string(a) + &to_string(b),
        _ => js::number_to_string(to_number(a) + to_number(b)),
    }
}

/// JavaScript truthiness.
fn truthy(value: &J<'_>) -> bool {
    match value {
        J::Undef | J::Null => false,
        J::Bool(b) => *b,
        J::Num(n) => *n != 0.0 && !n.is_nan(),
        J::Str(s) => !s.is_empty(),
        J::Obj(_) => true,
    }
}

/// `a === b`, or SameValueZero (`Set` and `Map` keys) when `zero` is set.
fn equal(a: &J<'_>, b: &J<'_>, zero: bool) -> bool {
    match (a, b) {
        (J::Undef, J::Undef) | (J::Null, J::Null) => true,
        (J::Bool(a), J::Bool(b)) => a == b,
        (J::Num(a), J::Num(b)) => a == b || (zero && a.is_nan() && b.is_nan()),
        (J::Str(a), J::Str(b)) => a == b,
        (J::Obj(a), J::Obj(b)) => std::ptr::eq(*a, *b),
        _ => false,
    }
}

fn strict_eq(a: &J<'_>, b: &J<'_>) -> bool {
    equal(a, b, false)
}

/// `for (const item of value)`.
fn iterate<'a>(value: &J<'a>, name: &str) -> Result<Vec<J<'a>>, String> {
    match value {
        J::Obj(Value::Array(items)) => Ok(items.iter().map(wrap).collect()),
        J::Str(s) => Ok(s.chars().map(|c| J::Str(c.to_string())).collect()),
        _ => Err(format!("TypeError: {name} is not iterable")),
    }
}

/// `Math.min` and `Math.max`: NaN wins, and -0 is below 0.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

fn network_json(net: &svg_path::Network, winding: &str) -> Value {
    let point = |(x, y): (f64, f64)| json!({ "x": js::number(x), "y": js::number(y) });
    let regions = if net.loops.is_empty() {
        json!([])
    } else {
        json!([{ "windingRule": winding, "loops": net.loops }])
    };
    json!({
        "vertices": net.vertices.iter().map(|v| point(*v)).collect::<Vec<_>>(),
        "segments": net.segments.iter().map(|&(start, end, ts, te)| json!({
            "start": start, "end": end, "tangentStart": point(ts), "tangentEnd": point(te)
        })).collect::<Vec<_>>(),
        "regions": regions,
    })
}

/// Port of `pathNetwork` (`packages/pen/src/geometry.ts:43`).
pub fn path_network(
    pen: serde_json::Value,
    width: f64,
    height: f64,
) -> Result<Option<serde_json::Value>, String> {
    let pen = wrap(&pen);
    let geometry = get(&pen, "geometry")?;
    if !truthy(&geometry) {
        return Ok(None);
    }
    let winding = if strict_eq(&get(&pen, "fillRule")?, &J::Str("evenodd".into())) {
        "EVENODD"
    } else {
        "NONZERO"
    };
    let mut net = match &geometry {
        J::Str(d) => svg_path::parse_svg_path(&d.encode_utf16().collect::<Vec<_>>())?,
        // `svgpath` reads `path.length` and calls `path.charCodeAt` while there is any.
        J::Obj(_) if to_number(&get(&geometry, "length")?) > 0.0 => {
            return Err("TypeError: state.path.charCodeAt is not a function".into());
        }
        _ => svg_path::Network {
            vertices: Vec::new(),
            segments: Vec::new(),
            loops: Vec::new(),
        },
    };
    if net.vertices.is_empty() {
        return Ok(Some(network_json(&net, winding)));
    }
    let view_box = match get(&pen, "viewBox")? {
        J::Undef | J::Null => {
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            );
            for &(x, y) in &net.vertices {
                min_x = js_min(min_x, x);
                min_y = js_min(min_y, y);
                max_x = js_max(max_x, x);
                max_y = js_max(max_y, y);
            }
            [min_x, min_y, max_x - min_x, max_y - min_y]
        }
        other => {
            let items = iterate(&other, "value")?;
            let at = |i: usize| items.get(i).map_or(f64::NAN, to_number);
            [at(0), at(1), at(2), at(3)]
        }
    };
    let [vx, vy, vw, vh] = view_box;
    let sx = if vw > 0.0 { width / vw } else { 1.0 };
    let sy = if vh > 0.0 { height / vh } else { 1.0 };
    for vertex in &mut net.vertices {
        *vertex = ((vertex.0 - vx) * sx, (vertex.1 - vy) * sy);
    }
    for segment in &mut net.segments {
        segment.2 = (segment.2.0 * sx, segment.2.1 * sy);
        segment.3 = (segment.3.0 * sx, segment.3.1 * sy);
    }
    Ok(Some(network_json(&net, winding)))
}

/// Port of `lineNetwork` (`packages/pen/src/geometry.ts:62`).
pub fn line_network(width: f64, height: f64) -> Result<serde_json::Value, String> {
    Ok(json!({
        "vertices": [{ "x": 0, "y": 0 }, { "x": js::number(width), "y": js::number(height) }],
        "segments": [{ "start": 0, "end": 1, "tangentStart": { "x": 0, "y": 0 }, "tangentEnd": { "x": 0, "y": 0 } }],
        "regions": []
    }))
}

/// `directedSegment`: the command that draws segment `index` and the vertex it ends on.
fn directed_segment<'a>(
    network: &J<'a>,
    index_key: &J<'_>,
    forward: bool,
) -> Result<(String, J<'a>), String> {
    let segment = index(&get(network, "segments")?, index_key)?;
    let (from, to) = if forward {
        (get(&segment, "start")?, get(&segment, "end")?)
    } else {
        (get(&segment, "end")?, get(&segment, "start")?)
    };
    let vertices = get(network, "vertices")?;
    let start = index(&vertices, &from)?;
    let end = index(&get(network, "vertices")?, &to)?;
    let (ts, te) = if forward {
        (get(&segment, "tangentStart")?, get(&segment, "tangentEnd")?)
    } else {
        (get(&segment, "tangentEnd")?, get(&segment, "tangentStart")?)
    };
    let zero = J::Num(0.0);
    let straight = strict_eq(&get(&ts, "x")?, &zero)
        && strict_eq(&get(&ts, "y")?, &zero)
        && strict_eq(&get(&te, "x")?, &zero)
        && strict_eq(&get(&te, "y")?, &zero);
    let command = if straight {
        format!(
            "L{} {}",
            to_string(&get(&end, "x")?),
            to_string(&get(&end, "y")?)
        )
    } else {
        let c1x = add_to_string(&get(&start, "x")?, &get(&ts, "x")?);
        let c1y = add_to_string(&get(&start, "y")?, &get(&ts, "y")?);
        let c2x = add_to_string(&get(&end, "x")?, &get(&te, "x")?);
        let c2y = add_to_string(&get(&end, "y")?, &get(&te, "y")?);
        let (ex, ey) = (to_string(&get(&end, "x")?), to_string(&get(&end, "y")?));
        format!("C{c1x} {c1y} {c2x} {c2y} {ex} {ey}")
    };
    Ok((command, to))
}

fn move_to(vertex: &J<'_>) -> Result<String, String> {
    Ok(format!(
        "M{} {}",
        to_string(&get(vertex, "x")?),
        to_string(&get(vertex, "y")?)
    ))
}

/// Port of `networkToSVGPath` (`packages/pen/src/geometry.ts:106`).
pub fn network_to_svg_path(network: serde_json::Value) -> Result<String, String> {
    let net = wrap(&network);
    let mut parts = String::new();
    let mut in_region: Vec<J<'_>> = Vec::new();
    let has = |set: &[J<'_>], value: &J<'_>| set.iter().any(|item| equal(item, value, true));
    for region in iterate(&get(&net, "regions")?, "network.regions")? {
        for lp in iterate(&get(&region, "loops")?, "region.loops")? {
            if strict_eq(&get(&lp, "length")?, &J::Num(0.0)) {
                continue;
            }
            let first = index(&get(&net, "segments")?, &get(&lp, "0")?)?;
            let mut current = if strict_eq(&get(&lp, "length")?, &J::Num(1.0)) {
                get(&first, "start")?
            } else {
                let second = index(&get(&net, "segments")?, &get(&lp, "1")?)?;
                let first_end = get(&first, "end")?;
                if strict_eq(&first_end, &get(&second, "start")?)
                    || strict_eq(&first_end, &get(&second, "end")?)
                {
                    get(&first, "start")?
                } else {
                    first_end
                }
            };
            parts += &move_to(&index(&get(&net, "vertices")?, &current)?)?;
            for segment_index in iterate(&lp, "loop")? {
                let segment = index(&get(&net, "segments")?, &segment_index)?;
                let forward = strict_eq(&get(&segment, "start")?, &current);
                let (command, end) = directed_segment(&net, &segment_index, forward)?;
                parts += &command;
                current = end;
                if !has(&in_region, &segment_index) {
                    in_region.push(segment_index);
                }
            }
            parts.push('Z');
        }
    }
    let mut used = in_region.clone();
    let mut degree: Vec<(J<'_>, Vec<J<'_>>)> = Vec::new();
    let segments = get(&net, "segments")?;
    let J::Obj(Value::Array(items)) = segments else {
        return Err("TypeError: network.segments.entries is not a function".into());
    };
    for (i, segment) in items.iter().enumerate() {
        let i = J::Num(i as f64);
        if has(&in_region, &i) {
            continue;
        }
        let segment = wrap(segment);
        for vertex in [get(&segment, "start")?, get(&segment, "end")?] {
            match degree.iter_mut().find(|(key, _)| equal(key, &vertex, true)) {
                Some((_, list)) => list.push(i.clone()),
                None => degree.push((vertex, vec![i.clone()])),
            }
        }
    }
    loop {
        let unused: Vec<&(J<'_>, Vec<J<'_>>)> = degree
            .iter()
            .filter(|(_, indexes)| indexes.iter().any(|index| !has(&used, index)))
            .collect();
        let Some(&first) = unused.first() else {
            break;
        };
        let start = unused
            .iter()
            .find(|(_, indexes)| indexes.len() == 1)
            .copied()
            .unwrap_or(first);
        let start = start.0.clone();
        parts += &move_to(&index(&get(&net, "vertices")?, &start)?)?;
        let mut current = start;
        loop {
            let next = degree
                .iter()
                .find(|(key, _)| equal(key, &current, true))
                .and_then(|(_, indexes)| indexes.iter().find(|index| !has(&used, index)))
                .cloned();
            let Some(next) = next else {
                break;
            };
            let segment = index(&get(&net, "segments")?, &next)?;
            used.push(next.clone());
            let forward = strict_eq(&get(&segment, "start")?, &current);
            let (command, end) = directed_segment(&net, &next, forward)?;
            parts += &command;
            current = end;
        }
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_a_triangle_and_walks_an_open_chain() {
        let net = path_network(
            json!({ "geometry": "M0 0L10 0L10 10Z M20 0L30 0" }),
            30.0,
            10.0,
        )
        .ok()
        .flatten();
        let Some(net) = net else { panic!("no network") };
        assert_eq!(net["regions"][0]["loops"], json!([[0, 1, 2]]));
        assert_eq!(
            network_to_svg_path(net),
            Ok("M0 0L10 0L10 10L0 0ZM20 0L30 0".into())
        );
    }

    #[test]
    fn arcs_become_curves() {
        let net = path_network(json!({ "geometry": "M0 0a5 5 0 0 1 10 0" }), 10.0, 5.0)
            .ok()
            .flatten();
        let Some(net) = net else { panic!("no network") };
        assert_eq!(net["segments"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            path_network(json!({ "geometry": "x" }), 1.0, 1.0)
                .ok()
                .flatten()
                .map(|n| n["vertices"].clone()),
            Some(json!([]))
        );
        assert!(path_network(Value::Null, 1.0, 1.0).is_err());
        assert_eq!(path_network(json!({}), 1.0, 1.0), Ok(None));
    }

    #[test]
    fn javascript_values() {
        assert!(strict_eq(&J::Num(-0.0), &J::Num(0.0)));
        assert!(!strict_eq(&J::Num(f64::NAN), &J::Num(f64::NAN)));
        assert!(equal(&J::Num(f64::NAN), &J::Num(f64::NAN), true));
        assert_eq!(string_to_number(" 0x1f "), 31.0);
        assert_eq!(add_to_string(&J::Num(1.0), &J::Str("a".into())), "1a");
        assert!(js_min(0.0, -0.0).is_sign_negative());
    }
}
