//! The Rust port of `packages/scene-graph/src/vector-network.ts`, shared by every crate that needs
//! it (ADR-026). The unit crate `rust/vector-network-rs` bridges it.
//!
//! Networks arrive as JavaScript values, so property reads, spreads, iteration, `===`, `Set` and
//! `Map` keys (SameValueZero) and template-literal printing behave as the original's do on
//! malformed input too. An object never equals another by reference here: values that cross from
//! JavaScript are fresh copies.

#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{Map, Value, json};

/// The marker values of the bindings (`emit::js`), plus `Math.round`.
mod js {
    pub use emit::js::*;

    /// JS `Math.round`: halves toward positive infinity, `-0` for negatives that round to zero.
    pub fn math_round(x: f64) -> f64 {
        if !x.is_finite() || x == x.trunc() {
            return x;
        }
        let floor = x.floor();
        let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
        if r == 0.0 && x < 0.0 { -0.0 } else { r }
    }
}

type Res<T> = Result<T, String>;

/// A JavaScript value seen through its markers.
enum Js<'a> {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Array(&'a [Value]),
    Object(&'a Map<String, Value>),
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
        Value::Object(o) => Js::Object(o),
        Value::Number(_) | Value::String(_) => Js::Undefined,
    }
}

fn nullish(value: &Value) -> bool {
    value.is_null() || js::is_undefined(value)
}

fn what(value: &Value) -> &'static str {
    if value.is_null() { "null" } else { "undefined" }
}

fn read_error(value: &Value, key: &str) -> String {
    format!(
        "TypeError: Cannot read properties of {} (reading '{key}')",
        what(value)
    )
}

/// `value[key]`, throwing on `null` and `undefined`.
fn get(value: &Value, key: &str) -> Res<Value> {
    let index = key.parse::<usize>().ok().filter(|i| i.to_string() == key);
    let found = match view(value) {
        Js::Undefined | Js::Null => return Err(read_error(value, key)),
        Js::Object(o) => o.get(key).cloned(),
        Js::Array(items) if key == "length" => Some(json!(items.len())),
        Js::Array(items) => index.and_then(|i| items.get(i)).cloned(),
        Js::Str(units) if key == "length" => Some(json!(units.len())),
        Js::Str(units) => index
            .and_then(|i| units.get(i))
            .map(|&u| js::utf16_string(&[u])),
        Js::Bool(_) | Js::Num(_) => None,
    };
    Ok(found.unwrap_or_else(js::undefined))
}

/// `value[key]` for a key held as a JavaScript value.
fn at(value: &Value, key: &Value) -> Res<Value> {
    get(value, &String::from_utf16_lossy(&to_js_string(key)))
}

/// `const { name } = value`, named `label` in the message.
fn destructure(value: &Value, name: &str, label: &str) -> Res<Value> {
    if nullish(value) {
        let it = what(value);
        return Err(format!(
            "TypeError: Cannot destructure property '{name}' of '{label}' as it is {it}."
        ));
    }
    get(value, name)
}

/// The values `for (const item of value)` visits.
fn iterate(value: &Value, label: &str) -> Res<Vec<Value>> {
    match (view(value), value) {
        (Js::Array(items), _) => Ok(items.to_vec()),
        (Js::Str(_), Value::String(s)) => Ok(s.chars().map(|c| json!(c.to_string())).collect()),
        _ => Err(format!("TypeError: {label} is not iterable")),
    }
}

/// The array a method such as `map` runs on, or the error calling it throws.
fn array(value: &Value, method: &str, label: &str) -> Res<Vec<Value>> {
    match view(value) {
        Js::Array(items) => Ok(items.to_vec()),
        Js::Undefined | Js::Null => Err(read_error(value, method)),
        _ => Err(format!("TypeError: {label}.{method} is not a function")),
    }
}

/// `{ ...value }`.
fn spread(value: &Value) -> Map<String, Value> {
    match view(value) {
        Js::Object(o) => o.clone(),
        Js::Array(items) => indexed(items.iter().cloned()),
        Js::Str(units) => indexed(units.iter().map(|&u| js::utf16_string(&[u]))),
        _ => Map::new(),
    }
}

fn indexed(items: impl Iterator<Item = Value>) -> Map<String, Value> {
    items.enumerate().map(|(i, v)| (i.to_string(), v)).collect()
}

/// `{ ...value, key: v, ... }`.
fn spread_with(value: &Value, fields: Vec<(&str, Value)>) -> Value {
    let mut out = spread(value);
    for (k, v) in fields {
        out.insert(k.into(), v);
    }
    Value::Object(out)
}

/// `String(value)` as code units.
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
                .map(|v| if nullish(v) { vec![] } else { to_js_string(v) })
                .collect();
            return parts.join(&u16::from(b','));
        }
    };
    text.encode_utf16().collect()
}

/// `ToNumber`.
fn num(value: &Value) -> f64 {
    match view(value) {
        Js::Undefined | Js::Object(_) => f64::NAN,
        Js::Null => 0.0,
        Js::Bool(b) => f64::from(u8::from(b)),
        Js::Num(n) => n,
        Js::Str(units) => {
            let text = String::from_utf16_lossy(&units);
            let t = text.trim();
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
        Js::Array(_) => {
            let text = String::from_utf16_lossy(&to_js_string(value));
            if text.is_empty() {
                0.0
            } else {
                text.trim().parse().unwrap_or(f64::NAN)
            }
        }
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

/// `a === b`.
fn strict_eq(a: &Value, b: &Value) -> bool {
    match (view(a), view(b)) {
        (Js::Undefined, Js::Undefined) | (Js::Null, Js::Null) => true,
        (Js::Bool(x), Js::Bool(y)) => x == y,
        (Js::Num(x), Js::Num(y)) => x == y,
        (Js::Str(x), Js::Str(y)) => x == y,
        _ => false,
    }
}

/// A `Set` or `Map` key under SameValueZero; every object is its own key.
#[derive(Hash, PartialEq, Eq)]
enum Key {
    Num(u64),
    Text(Vec<u16>),
    Other(String),
    Object(usize),
}

fn same_value_zero(value: &Value, fresh: &mut usize) -> Key {
    match view(value) {
        Js::Num(n) if n.is_nan() => Key::Num(f64::NAN.to_bits()),
        Js::Num(n) => Key::Num((n + 0.0).to_bits()),
        Js::Str(units) => Key::Text(units),
        Js::Undefined => Key::Other("undefined".into()),
        Js::Null => Key::Other("null".into()),
        Js::Bool(b) => Key::Other(b.to_string()),
        Js::Array(_) | Js::Object(_) => {
            *fresh += 1;
            Key::Object(*fresh)
        }
    }
}

/// The plain-number key of a segment index.
fn index_key(index: usize) -> Key {
    Key::Num((index as f64).to_bits())
}

/// es-toolkit's `isEqual` on values that crossed from JavaScript.
fn is_equal(a: &Value, b: &Value) -> bool {
    match (view(a), view(b)) {
        (Js::Num(x), Js::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Js::Array(x), Js::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is_equal(p, q))
        }
        (Js::Object(x), Js::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| is_equal(v, w)))
        }
        _ => strict_eq(a, b),
    }
}

fn is_record(value: &Value) -> bool {
    matches!(view(value), Js::Array(_) | Js::Object(_))
}

fn is_integer(value: &Value) -> Option<f64> {
    match view(value) {
        Js::Num(n) if n.is_finite() && n.trunc() == n => Some(n),
        _ => None,
    }
}

fn is_finite_vector(value: &Value) -> bool {
    let finite = |k| get(value, k).is_ok_and(|v| matches!(view(&v), Js::Num(n) if n.is_finite()));
    is_record(value) && finite("x") && finite("y")
}

fn text(n: f64) -> String {
    js::number_to_string(n)
}

/// The loops of `region` copied, as `r.loops.map((l) => [...l])` does.
fn copy_region(region: &Value) -> Res<Value> {
    let winding = get(region, "windingRule")?;
    let loops = array(&get(region, "loops")?, "map", "r.loops")?
        .iter()
        .map(|l| iterate(l, "l").map(Value::Array))
        .collect::<Res<Vec<_>>>()?;
    Ok(json!({ "windingRule": winding, "loops": loops }))
}

/// `mergeVectorNetworks` (`packages/scene-graph/src/vector-network.ts:9`).
pub fn merge_vector_networks(networks: Value) -> Result<Value, String> {
    let (mut vertices, mut segments, mut regions) = (Vec::new(), Vec::new(), Vec::new());
    let (mut vertex_offset, mut segment_offset) = (json!(0), json!(0));
    for network in iterate(&networks, "networks")? {
        for vertex in iterate(&get(&network, "vertices")?, "network.vertices")? {
            vertices.push(Value::Object(spread(&vertex)));
        }
        for segment in iterate(&get(&network, "segments")?, "network.segments")? {
            let start = add(&get(&segment, "start")?, &vertex_offset);
            let end = add(&get(&segment, "end")?, &vertex_offset);
            let tangent_start = Value::Object(spread(&get(&segment, "tangentStart")?));
            let tangent_end = Value::Object(spread(&get(&segment, "tangentEnd")?));
            segments.push(spread_with(
                &segment,
                vec![
                    ("start", start),
                    ("end", end),
                    ("tangentStart", tangent_start),
                    ("tangentEnd", tangent_end),
                ],
            ));
        }
        for region in iterate(&get(&network, "regions")?, "network.regions")? {
            let mut loops = Vec::new();
            for l in iterate(&get(&region, "loops")?, "region.loops")? {
                let shifted: Vec<Value> = iterate(&l, "loop")?
                    .iter()
                    .map(|i| add(i, &segment_offset))
                    .collect();
                loops.push(Value::Array(shifted));
            }
            let winding = get(&region, "windingRule")?;
            regions.push(json!({ "windingRule": winding, "loops": loops }));
        }
        vertex_offset = add(&vertex_offset, &get(&get(&network, "vertices")?, "length")?);
        segment_offset = add(
            &segment_offset,
            &get(&get(&network, "segments")?, "length")?,
        );
    }
    Ok(json!({ "vertices": vertices, "segments": segments, "regions": regions }))
}

/// `transformVectorNetwork` (`packages/scene-graph/src/vector-network.ts:49`).
pub fn transform_vector_network(m: Vec<f64>, vn: Value) -> Result<Value, String> {
    let m = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
    let map_vector = |v: &Value| -> Res<Value> {
        let (x, y) = (num(&get(v, "x")?), num(&get(v, "y")?));
        Ok(json!({ "x": js::number(m(0) * x + m(1) * y), "y": js::number(m(3) * x + m(4) * y) }))
    };
    let mut vertices = Vec::new();
    for v in array(&get(&vn, "vertices")?, "map", "vn.vertices")? {
        let (x, y) = (num(&get(&v, "x")?), num(&get(&v, "y")?));
        let fields = vec![
            ("x", js::number(m(0) * x + m(1) * y + m(2))),
            ("y", js::number(m(3) * x + m(4) * y + m(5))),
        ];
        vertices.push(spread_with(&v, fields));
    }
    let mut segments = Vec::new();
    for s in array(&get(&vn, "segments")?, "map", "vn.segments")? {
        let tangent_start = map_vector(&get(&s, "tangentStart")?)?;
        let tangent_end = map_vector(&get(&s, "tangentEnd")?)?;
        let fields = vec![("tangentStart", tangent_start), ("tangentEnd", tangent_end)];
        segments.push(spread_with(&s, fields));
    }
    let regions = array(&get(&vn, "regions")?, "map", "vn.regions")?
        .iter()
        .map(copy_region)
        .collect::<Res<Vec<_>>>()?;
    Ok(json!({ "vertices": vertices, "segments": segments, "regions": regions }))
}

/// `vectorNetworksEqual` (`packages/scene-graph/src/vector-network.ts:76`).
pub fn vector_networks_equal(a: Value, b: Value) -> Result<bool, String> {
    for key in ["vertices", "segments", "regions"] {
        if !is_equal(&get(&a, key)?, &get(&b, key)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `cloneVectorNetwork` (`packages/scene-graph/src/vector-network.ts:81`).
pub fn clone_vector_network(vn: Value) -> Result<Value, String> {
    let vertices: Vec<Value> = array(&get(&vn, "vertices")?, "map", "vn.vertices")?
        .iter()
        .map(|v| Value::Object(spread(v)))
        .collect();
    let mut segments = Vec::new();
    for s in array(&get(&vn, "segments")?, "map", "vn.segments")? {
        let tangent_start = Value::Object(spread(&get(&s, "tangentStart")?));
        let tangent_end = Value::Object(spread(&get(&s, "tangentEnd")?));
        let fields = vec![("tangentStart", tangent_start), ("tangentEnd", tangent_end)];
        segments.push(spread_with(&s, fields));
    }
    let regions = array(&get(&vn, "regions")?, "map", "vn.regions")?
        .iter()
        .map(copy_region)
        .collect::<Res<Vec<_>>>()?;
    Ok(json!({ "vertices": vertices, "segments": segments, "regions": regions }))
}

/// `validateVectorNetwork` (`packages/scene-graph/src/vector-network.ts:100`).
pub fn validate_vector_network(value: Value) -> Result<Vec<String>, String> {
    if !is_record(&value) {
        return Ok(vec!["network must be an object".into()]);
    }
    let field = |k| get(&value, k).unwrap_or_else(|_| js::undefined());
    let (vertices, segments, regions) = (field("vertices"), field("segments"), field("regions"));
    let (Value::Array(vertices), Value::Array(segments)) = (&vertices, &segments) else {
        let which = if vertices.is_array() {
            "segments"
        } else {
            "vertices"
        };
        return Ok(vec![format!("{which} must be an array")]);
    };
    let mut errors = Vec::new();
    for (index, vertex) in vertices.iter().enumerate() {
        if !is_finite_vector(vertex) {
            errors.push(format!("vertex[{index}]: x and y must be finite numbers"));
        }
    }
    let count = vertices.len() as f64;
    let mut typed = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        if !is_record(segment) {
            errors.push(format!("segment[{index}] must be an object"));
            continue;
        }
        let end_of = |k| get(segment, k).ok().and_then(|v| is_integer(&v));
        let (Some(start), Some(end)) = (end_of("start"), end_of("end")) else {
            errors.push(format!("segment[{index}]: start and end must be integers"));
            continue;
        };
        typed.push((start, end));
        for (name, at) in [("start", start), ("end", end)] {
            if at < 0.0 || at >= count {
                errors.push(format!(
                    "segment[{index}]: {name} index {} out of range",
                    text(at)
                ));
            }
        }
        for tangent in ["tangentStart", "tangentEnd"] {
            let t = get(segment, tangent).unwrap_or_else(|_| js::undefined());
            if !js::is_undefined(&t) && !is_finite_vector(&t) {
                errors.push(format!(
                    "segment[{index}]: {tangent} must contain finite x and y numbers"
                ));
            }
        }
    }
    if js::is_undefined(&regions) {
        return Ok(errors);
    }
    let Value::Array(regions) = &regions else {
        errors.push("regions must be an array when provided".into());
        return Ok(errors);
    };
    let chain = (typed.len() == segments.len()).then_some(&typed);
    for (r, region) in regions.iter().enumerate() {
        let loops = get(region, "loops").unwrap_or_else(|_| js::undefined());
        let Value::Array(loops) = loops.clone() else {
            errors.push(format!("region[{r}]: loops must be an array"));
            continue;
        };
        if !is_record(region) {
            errors.push(format!("region[{r}]: loops must be an array"));
            continue;
        }
        let winding = get(region, "windingRule").unwrap_or_else(|_| js::undefined());
        if !matches!(winding.as_str(), Some("NONZERO" | "EVENODD")) {
            errors.push(format!(
                "region[{r}]: windingRule must be NONZERO or EVENODD"
            ));
        }
        if loops.is_empty() {
            errors.push(format!("region[{r}]: loops must contain at least one loop"));
        }
        validate_loops(&loops, r, segments.len() as f64, chain, &mut errors);
    }
    Ok(errors)
}

fn validate_loops(
    loops: &[Value],
    r: usize,
    count: f64,
    chain: Option<&Vec<(f64, f64)>>,
    errors: &mut Vec<String>,
) {
    for (l, lp) in loops.iter().enumerate() {
        let Value::Array(lp) = lp else {
            errors.push(format!("region[{r}].loop[{l}] must be an array"));
            continue;
        };
        if lp.is_empty() {
            errors.push(format!(
                "region[{r}].loop[{l}] must contain at least one segment"
            ));
            continue;
        }
        let mut indices = Vec::new();
        for item in lp {
            match is_integer(item).filter(|&i| i >= 0.0 && i < count) {
                Some(i) => indices.push(i),
                None => errors.push(format!(
                    "region[{r}].loop[{l}]: segment index {} out of range",
                    String::from_utf16_lossy(&to_js_string(item))
                )),
            }
        }
        if indices.len() != lp.len() {
            continue;
        }
        let unique: HashSet<u64> = indices.iter().map(|i| (i + 0.0).to_bits()).collect();
        if unique.len() != indices.len() {
            errors.push(format!("region[{r}].loop[{l}] must not repeat segments"));
            continue;
        }
        if chain.is_some_and(|segments| !forms_chain(&indices, segments)) {
            errors.push(format!(
                "region[{r}].loop[{l}] segments must form a continuous chain"
            ));
        }
    }
}

fn forms_chain(indices: &[f64], segments: &[(f64, f64)]) -> bool {
    let segment = |i: f64| {
        segments
            .get(i as usize)
            .copied()
            .unwrap_or((f64::NAN, f64::NAN))
    };
    let follows = |mut current: f64| {
        indices[1..].iter().all(|&i| {
            let (start, end) = segment(i);
            if start == current {
                current = end;
            } else if end == current {
                current = start;
            } else {
                return false;
            }
            true
        })
    };
    let first = segment(indices[0]);
    indices.len() <= 1 || follows(first.1) || follows(first.0)
}

/// `normalizeVectorNetwork` (`packages/scene-graph/src/vector-network.ts:282`).
pub fn normalize_vector_network(vn: Value) -> Result<Value, String> {
    let vertices = get(&vn, "vertices")?;
    let or_zero = |v: Value| {
        if nullish(&v) {
            json!({ "x": 0, "y": 0 })
        } else {
            v
        }
    };
    let mut segments = Vec::new();
    for s in array(&get(&vn, "segments")?, "map", "vn.segments")? {
        segments.push(json!({
            "start": get(&s, "start")?,
            "end": get(&s, "end")?,
            "tangentStart": or_zero(get(&s, "tangentStart")?),
            "tangentEnd": or_zero(get(&s, "tangentEnd")?),
        }));
    }
    let regions = get(&vn, "regions")?;
    let regions = if nullish(&regions) {
        json!([])
    } else {
        regions
    };
    Ok(json!({ "vertices": vertices, "segments": segments, "regions": regions }))
}

/// `coordinate(value, decimals)`, printed as a template literal prints it.
fn coordinate(value: &Value, decimals: Option<f64>) -> String {
    let Some(decimals) = decimals else {
        return String::from_utf16_lossy(&to_js_string(value));
    };
    let factor = ferrigura_jsmath::pow(10.0, decimals);
    text(js::math_round(num(value) * factor) / factor)
}

fn point_text(vertex: &Value, decimals: Option<f64>) -> Res<String> {
    let x = coordinate(&get(vertex, "x")?, decimals);
    Ok(format!("{x} {}", coordinate(&get(vertex, "y")?, decimals)))
}

fn segment_to_svg(
    seg: &Value,
    vertices: &Value,
    forward: bool,
    decimals: Option<f64>,
) -> Res<String> {
    let (from, to) = if forward {
        ("start", "end")
    } else {
        ("end", "start")
    };
    let start = at(vertices, &get(seg, from)?)?;
    let end = at(vertices, &get(seg, to)?)?;
    let ts = get(
        seg,
        if forward {
            "tangentStart"
        } else {
            "tangentEnd"
        },
    )?;
    let te = get(
        seg,
        if forward {
            "tangentEnd"
        } else {
            "tangentStart"
        },
    )?;
    let small = |v: &Value, k| get(v, k).map(|n| num(&n).abs() < 0.001);
    let straight = small(&ts, "x")? && small(&ts, "y")? && small(&te, "x")? && small(&te, "y")?;
    if straight {
        return Ok(format!("L{}", point_text(&end, decimals)?));
    }
    let sum = |p: &Value, t: &Value, k| -> Res<String> {
        Ok(coordinate(&add(&get(p, k)?, &get(t, k)?), decimals))
    };
    let (c1x, c1y) = (sum(&start, &ts, "x")?, sum(&start, &ts, "y")?);
    let (c2x, c2y) = (sum(&end, &te, "x")?, sum(&end, &te, "y")?);
    Ok(format!(
        "C{c1x} {c1y} {c2x} {c2y} {}",
        point_text(&end, decimals)?
    ))
}

fn trace(
    indices: &Value,
    segments: &Value,
    vertices: &Value,
    decimals: Option<f64>,
) -> Res<String> {
    let length = num(&get(indices, "length")?);
    if length == 0.0 {
        return Ok(String::new());
    }
    let first = at(segments, &get(indices, "0")?)?;
    let second = if length > 1.0 {
        at(segments, &get(indices, "1")?)?
    } else {
        Value::Null
    };
    // `second?.start === first.start || second?.end === first.start`.
    let of_second = |k| {
        if nullish(&second) {
            Ok(js::undefined())
        } else {
            get(&second, k)
        }
    };
    let touches = |end: &str| -> Res<bool> {
        Ok(strict_eq(&of_second("start")?, &get(&first, end)?)
            || strict_eq(&of_second("end")?, &get(&first, end)?))
    };
    let connects_start = touches("start")?;
    let connects_end = touches("end")?;
    let first_forward = !truthy(&second) || connects_end || !connects_start;
    let start_index = get(&first, if first_forward { "start" } else { "end" })?;
    let mut current = start_index.clone();
    let mut parts = vec![format!(
        "M{}",
        point_text(&at(vertices, &start_index)?, decimals)?
    )];
    let items = iterate(indices, "segmentIndices")?;
    for index in &items {
        let segment = at(segments, index)?;
        let starts_here = strict_eq(&get(&segment, "start")?, &current);
        let connected = starts_here || strict_eq(&get(&segment, "end")?, &current);
        let forward = starts_here || !connected;
        if !connected {
            let begin = get(&segment, if forward { "start" } else { "end" })?;
            parts.push(format!(
                "M{}",
                point_text(&at(vertices, &begin)?, decimals)?
            ));
        }
        parts.push(segment_to_svg(&segment, vertices, forward, decimals)?);
        current = get(&segment, if forward { "end" } else { "start" })?;
    }
    if parts.len() as f64 == length + 1.0 && strict_eq(&current, &start_index) {
        parts.push("Z".into());
    }
    Ok(parts.concat())
}

fn unfilled_path(network: &Value, decimals: Option<f64>) -> Res<String> {
    let vertices = destructure(network, "vertices", "network")?;
    let segments = get(network, "segments")?;
    let items = array(&segments, "map", "segments")?;
    let mut remaining: BTreeSet<usize> = (0..items.len()).collect();
    let mut fresh = 0;
    let mut adjacency: HashMap<Key, Vec<usize>> = HashMap::new();
    for (index, segment) in items.iter().enumerate() {
        for side in ["start", "end"] {
            let key = same_value_zero(&get(segment, side)?, &mut fresh);
            adjacency.entry(key).or_default().push(index);
        }
    }
    let mut parts = Vec::new();
    while let Some(first_index) = remaining.pop_first() {
        let first = &items[first_index];
        let mut chains = [Vec::new(), Vec::new()];
        for (chain, side) in chains.iter_mut().zip(["start", "end"]) {
            let mut current = get(first, side)?;
            loop {
                let key = same_value_zero(&current, &mut fresh);
                let next = adjacency
                    .get(&key)
                    .and_then(|list| list.iter().find(|i| remaining.contains(i)).copied());
                let Some(next) = next else { break };
                chain.push(next);
                remaining.remove(&next);
                let segment = &items[next];
                let start = get(segment, "start")?;
                current = if strict_eq(&start, &current) {
                    get(segment, "end")?
                } else {
                    start
                };
            }
        }
        let [mut backward, forward] = chains;
        backward.reverse();
        backward.push(first_index);
        backward.extend(forward);
        let order = Value::Array(backward.into_iter().map(|i| json!(i)).collect());
        parts.push(trace(&order, &segments, &vertices, decimals)?);
    }
    Ok(parts.concat())
}

/// `decimals = 2`: a number, or `null` for full precision.
fn decimals(value: &Value) -> Option<f64> {
    if js::is_undefined(value) {
        Some(2.0)
    } else if value.is_null() {
        None
    } else {
        Some(num(value))
    }
}

/// `vectorNetworkToSVGPaths` (`packages/scene-graph/src/vector-network.ts:434`).
pub fn vector_network_to_svg_paths(network: Value, decimals: Value) -> Result<Vec<String>, String> {
    let places = self::decimals(&decimals);
    let vertices = destructure(&network, "vertices", "network")?;
    let regions = get(&network, "regions")?;
    if num(&get(&regions, "length")?) == 0.0 {
        let path = unfilled_path(&network, places)?;
        return Ok(if path.is_empty() { vec![] } else { vec![path] });
    }
    let mut paths = region_svg_paths(network.clone(), decimals)?;
    let open = loose_segments(network)?;
    if open.as_array().is_some_and(|o| !o.is_empty()) {
        let rest = json!({ "vertices": vertices, "segments": open, "regions": [] });
        let loose = unfilled_path(&rest, places)?;
        if !loose.is_empty() {
            paths.push(loose);
        }
    }
    Ok(paths)
}

/// `regionSVGPaths` (`packages/scene-graph/src/vector-network.ts:451`).
pub fn region_svg_paths(network: Value, decimals: Value) -> Result<Vec<String>, String> {
    let places = self::decimals(&decimals);
    let vertices = destructure(&network, "vertices", "network")?;
    let segments = get(&network, "segments")?;
    let regions = get(&network, "regions")?;
    array(&regions, "map", "regions")?
        .iter()
        .map(|region| {
            let loops = array(&get(region, "loops")?, "map", "region.loops")?;
            let traced = loops
                .iter()
                .map(|l| trace(l, &segments, &vertices, places))
                .collect::<Res<Vec<_>>>()?;
            Ok(traced.concat())
        })
        .collect()
}

/// `looseSegments` (`packages/scene-graph/src/vector-network.ts:459`).
pub fn loose_segments(arg0: Value) -> Result<Value, String> {
    let segments = destructure(&arg0, "segments", "object null")?;
    let regions = get(&arg0, "regions")?;
    let mut fresh = 0;
    let mut enclosed = HashSet::new();
    for region in array(&regions, "flatMap", "regions")? {
        for item in array(&get(&region, "loops")?, "flat", "region.loops")? {
            match &item {
                Value::Array(inner) => {
                    enclosed.extend(inner.iter().map(|v| same_value_zero(v, &mut fresh)));
                }
                v => {
                    enclosed.insert(same_value_zero(v, &mut fresh));
                }
            }
        }
    }
    let kept: Vec<Value> = array(&segments, "filter", "segments")?
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !enclosed.contains(&index_key(*i)))
        .map(|(_, s)| s)
        .collect();
    Ok(Value::Array(kept))
}

/// `vectorNetworkPaths` (`packages/scene-graph/src/vector-network.ts:477`).
pub fn vector_network_paths(network: Value) -> Result<Vec<Value>, String> {
    if num(&get(&get(&network, "segments")?, "length")?) == 0.0 {
        return Ok(vec![]);
    }
    let regions = get(&network, "regions")?;
    let mut paths = Vec::new();
    for (index, data) in region_svg_paths(network.clone(), Value::Null)?
        .into_iter()
        .enumerate()
    {
        if !data.is_empty() {
            let winding = get(&get(&regions, &index.to_string())?, "windingRule")?;
            paths.push(json!({ "windingRule": winding, "data": data }));
        }
    }
    let open = loose_segments(network.clone())?;
    if open.as_array().is_none_or(Vec::is_empty) {
        return Ok(paths);
    }
    let rest = json!({ "vertices": get(&network, "vertices")?, "segments": open, "regions": [] });
    let data = vector_network_to_svg_paths(rest, Value::Null)?.concat();
    if !data.is_empty() {
        paths.push(json!({ "windingRule": "NONE", "data": data }));
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Value {
        let zero = json!({ "x": 0, "y": 0 });
        let seg = |s: u8, e: u8| json!({ "start": s, "end": e, "tangentStart": zero, "tangentEnd": zero });
        json!({
            "vertices": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }],
            "segments": [seg(0, 1), seg(1, 2), seg(2, 0)],
            "regions": [{ "windingRule": "NONZERO", "loops": [[0, 1, 2]] }]
        })
    }

    #[test]
    fn regions_trace_closed_paths() {
        assert_eq!(
            region_svg_paths(square(), js::undefined()),
            Ok(vec!["M0 0L10 0L10 10L0 0Z".to_string()])
        );
        assert_eq!(validate_vector_network(square()), Ok(vec![]));
        assert_eq!(loose_segments(square()), Ok(json!([])));
        assert_eq!(vector_networks_equal(square(), square()), Ok(true));
        let open = json!({ "vertices": square()["vertices"], "segments": square()["segments"], "regions": [] });
        assert_eq!(
            vector_network_to_svg_paths(open, Value::Null),
            Ok(vec!["M10 0L10 10L0 0L10 0Z".to_string()])
        );
        assert!(clone_vector_network(Value::Null).is_err());
    }
}
