//! The paint tools of `tools/modify/paint.ts` and `tools/css/gradient.ts`: `set_fill`,
//! `set_stroke` and `set_image_fill`. A fill named by token (`var(--color/brand)`) paints the
//! colour the variable holds and binds the fill to it.

use js_value::JsValue;
use regex::Regex;
use scene_graph::scene::variables::VarValue;
use scene_graph::types::JsString;
use sg_gradient::{elliptical_gradient_transform, linear_gradient_transform};

use super::args;
use super::host::Host;
use super::json::not_found;
use crate::R;
use crate::driver::with_editor;
use crate::e7::Scope;
use crate::e8::value::{self, V, obj, s, units};

/// JavaScript's `\s`.
const WS: &str = r"[\t\n\x0B\x0C\r    -     　﻿]";
/// JavaScript's `.`.
const DOT: &str = r"[^\n\r  ]";

fn error_value(message: &str) -> V {
    obj(vec![("error", s(message))])
}

fn js_to_v(v: &JsValue) -> V {
    value::decode(&js_value::to_json(v), true)
}

/// `parseToolColor(text, profile)`: the colour, or the refusal object.
fn parse_color(host: &Host<'_>, text: &[u16]) -> R<Result<V, V>> {
    let profile = String::from_utf16_lossy(&host.g.document_color_space.0);
    let parsed = core_tool_color::tool_color(&JsValue::String(text.to_vec()), Some(profile))?;
    if matches!(&parsed, JsValue::Object(o) if o.contains_key("error")) {
        return Ok(Err(js_to_v(&parsed)));
    }
    Ok(Ok(js_to_v(&parsed)))
}

fn channel(color: &V, key: &str) -> f64 {
    match color.get(key) {
        V::Num(n) => n,
        _ => f64::NAN,
    }
}

/// `toFigmaPaint(solidFillPaint(color))`: the alpha moves to the paint's opacity.
fn solid_paint(color: &V) -> V {
    obj(vec![
        ("type", s("SOLID")),
        ("visible", V::Bool(true)),
        ("opacity", color.get("a")),
        ("blendMode", s("NORMAL")),
        (
            "color",
            obj(vec![
                ("r", V::Num(channel(color, "r"))),
                ("g", V::Num(channel(color, "g"))),
                ("b", V::Num(channel(color, "b"))),
            ]),
        ),
        ("boundVariables", obj(Vec::new())),
    ])
}

fn rows(t: [f64; 6]) -> V {
    V::Arr(vec![
        V::Arr(vec![V::Num(t[0]), V::Num(t[1]), V::Num(t[2])]),
        V::Arr(vec![V::Num(t[3]), V::Num(t[4]), V::Num(t[5])]),
    ])
}

fn stop(position: f64, color: V) -> V {
    obj(vec![("position", V::Num(position)), ("color", color)])
}

/// `String.prototype.trim` over text.
fn trim(text: &str) -> &str {
    text.trim_matches(js_value::ops::is_js_space)
}

/// `splitStops(text)`: a top-level comma splits; colour functions carry their own commas.
fn split_stops(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0_i64;
    let mut quote = None;
    for character in text.chars() {
        if let Some(open) = quote {
            if character == open {
                quote = None;
            }
        } else if character == '"' || character == '\'' {
            quote = Some(character);
        } else if character == '(' {
            depth += 1;
        } else if character == ')' {
            depth = (depth - 1).max(0);
        } else if character == ',' && depth == 0 {
            parts.push(trim(&current).to_owned());
            current.clear();
            continue;
        }
        current.push(character);
    }
    if !trim(&current).is_empty() {
        parts.push(trim(&current).to_owned());
    }
    parts
}

struct Stop {
    color: V,
    position: Option<f64>,
}

fn regex(pattern: &str) -> R<Regex> {
    Regex::new(pattern).map_err(|e| format!("InvalidOp: {e}"))
}

/// `parseStop(text, input)`.
fn parse_stop(host: &Host<'_>, text: &str) -> R<Result<Stop, V>> {
    let positioned = regex(&format!(r"^({DOT}*?){WS}+(-?[0-9]+(?:\.[0-9]+)?)%$"))?;
    let caught = positioned.captures(text);
    let colour_text = trim(
        caught
            .as_ref()
            .map_or(text, |c| c.get(1).map_or("", |m| m.as_str())),
    );
    if regex(r"(?i)^var\(")?.is_match(colour_text) {
        return Ok(Err(error_value(&format!(
            "A gradient cannot take the token \"{colour_text}\": gradient stops have no variable binding. Pass colours for a gradient, or a token only for a solid fill."
        ))));
    }
    let units_text: Vec<u16> = colour_text.encode_utf16().collect();
    let color = match parse_color(host, &units_text)? {
        Ok(color) => color,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let position = caught.and_then(|c| {
        c.get(2)
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .map(|n| n / 100.0)
    });
    Ok(Ok(Stop { color, position }))
}

/// `stopsWithPositions(stops)`: the first starts at 0, the last ends at 1, gaps are spent evenly.
fn stops_with_positions(stops: &[Stop]) -> Vec<V> {
    let mut known: Vec<Option<f64>> = stops.iter().map(|stop| stop.position).collect();
    if let Some(first) = known.first_mut()
        && first.is_none()
    {
        *first = Some(0.0);
    }
    if let Some(last) = known.last_mut()
        && last.is_none()
    {
        *last = Some(1.0);
    }
    for index in 0..known.len() {
        if known[index].is_some() {
            continue;
        }
        let mut after = index + 1;
        while after < known.len() && known[after].is_none() {
            after += 1;
        }
        let before = index.wrapping_sub(1);
        let from = known.get(before).copied().flatten().unwrap_or(0.0);
        let to = known.get(after).copied().flatten().unwrap_or(1.0);
        known[index] = Some(
            from + ((to - from) * (index as f64 - before as f64)) / (after as f64 - before as f64),
        );
    }
    stops
        .iter()
        .zip(known)
        .map(|(item, position)| stop(position.unwrap_or(0.0), item.color.clone()))
        .collect()
}

/// `gradientFillFromCSS(input)`: the gradient a `set_fill` string names, or the refusal.
fn gradient_fill_from_css(host: &Host<'_>, text: &str, width: f64, height: f64) -> R<Result<V, V>> {
    let outer = regex(&format!(
        r"(?i)^{WS}*(linear-gradient|diamond-gradient)\(([\s\S]*)\){WS}*$"
    ))?;
    let Some(found) = outer.captures(text) else {
        return Ok(Err(error_value(
            "A gradient takes linear-gradient(<angle>deg, <stop>, …) or diamond-gradient(<stop>, …); radial-gradient and conic-gradient are read-only, written with the JSX helpers radialGradient/angularGradient.",
        )));
    };
    let name = found.get(1).map_or("", |m| m.as_str()).to_lowercase();
    let body = found.get(2).map_or("", |m| m.as_str());
    let parts = split_stops(body);
    let mut angle = 180.0;
    let mut stop_texts: &[String] = &parts;
    if name == "linear-gradient" {
        let head = regex(&format!(r"(?i)^{WS}*(-?[0-9]+(?:\.[0-9]+)?)deg{WS}*$"))?;
        let first = parts.first().map_or("", String::as_str);
        let Some(headed) = head.captures(first) else {
            return Ok(Err(error_value(
                "A linear-gradient starts with an angle in degrees, as get_css writes it.",
            )));
        };
        angle = headed
            .get(1)
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .unwrap_or(f64::NAN);
        stop_texts = &parts[1..];
    }
    if stop_texts.len() < 2 {
        return Ok(Err(error_value("A gradient needs at least two stops.")));
    }
    let mut parsed = Vec::new();
    for text in stop_texts {
        match parse_stop(host, text)? {
            Ok(stop) => parsed.push(stop),
            Err(refusal) => return Ok(Err(refusal)),
        }
    }
    let gradient_stops = V::Arr(stops_with_positions(&parsed));
    if name == "diamond-gradient" {
        return Ok(Ok(obj(vec![
            ("type", s("GRADIENT_DIAMOND")),
            ("visible", V::Bool(true)),
            ("gradientStops", gradient_stops),
            (
                "gradientTransform",
                rows(elliptical_gradient_transform(
                    (0.5, 0.5),
                    (1.0, 0.5),
                    (0.5, 1.0),
                )),
            ),
        ])));
    }
    // CSS measures its angle clockwise from up, on the layer's pixels.
    let radians = (angle * std::f64::consts::PI) / 180.0;
    let (sin, cos) = (radians.sin(), radians.cos());
    let length = (width * sin).abs() + (height * cos).abs();
    let u = (sin / width, -cos / height);
    let start = (0.5 - (u.0 * length) / 2.0, 0.5 - (u.1 * length) / 2.0);
    let end = (0.5 + (u.0 * length) / 2.0, 0.5 + (u.1 * length) / 2.0);
    Ok(Ok(obj(vec![
        ("type", s("GRADIENT_LINEAR")),
        ("visible", V::Bool(true)),
        ("gradientStops", gradient_stops),
        (
            "gradientTransform",
            rows(linear_gradient_transform(start, end, width, height, None)),
        ),
    ])))
}

const DIRECTIONS: [&str; 4] = ["top-bottom", "bottom-top", "left-right", "right-left"];

fn color_token(text: &str) -> R<Option<String>> {
    let pattern = regex(&format!(r"^var\({WS}*--([^,()]+?){WS}*(?:,({DOT}*))?\)$"))?;
    Ok(pattern
        .captures(text)
        .map(|c| c.get(1).map_or("", |m| m.as_str()).to_owned()))
}

/// What `tokenFill` answers: the refusal or result, or `None` for a plain colour.
fn token_fill(
    host: &mut Host<'_>,
    node: &JsString,
    color: &str,
    color_end: Option<&str>,
    gradient: bool,
) -> R<Option<V>> {
    let token = color_token(color)?;
    let end_token = match color_end {
        Some(end) => color_token(end)?,
        None => None,
    };
    if gradient && (token.is_some() || end_token.is_some()) {
        let named: Vec<String> = [&token, &end_token]
            .into_iter()
            .flatten()
            .map(|name| format!("\"{name}\""))
            .collect();
        return Ok(Some(error_value(&format!(
            "A gradient cannot take the token {}: gradient stops have no variable binding. Pass hex colours for a gradient, or a token only for a solid fill.",
            named.join(" and ")
        ))));
    }
    let Some(name) = token else {
        return Ok(None);
    };
    let name_units = units(&name);
    let matches: Vec<_> = host
        .g
        .vars()
        .variables()
        .values()
        .filter(|v| {
            v.type_ == scene_graph::scene::variables::VarType::Color && v.name.0 == name_units
        })
        .cloned()
        .collect();
    if matches.is_empty() {
        return Ok(Some(error_value(&format!(
            "No COLOR variable named \"{name}\". Call find_variables to list the document's tokens."
        ))));
    }
    if matches.len() > 1 {
        let where_: Vec<String> = matches
            .iter()
            .map(|variable| {
                host.g
                    .vars()
                    .collections()
                    .get(&variable.collection_id)
                    .map_or_else(|| variable.collection_id.spelled(), |c| c.name.spelled())
            })
            .collect();
        return Ok(Some(error_value(&format!(
            "{} variables named \"{name}\" ({}); bind one with bind_variable.",
            matches.len(),
            where_.join(", ")
        ))));
    }
    let variable = &matches[0];
    let collection = host.g.vars().collections().get(&variable.collection_id);
    let value = match collection {
        Some(c) => variable.values_by_mode.get(&c.default_mode_id.spelled()),
        None => variable.values_by_mode.0.first().map(|(_, v)| v),
    };
    let Some(VarValue::Color(held)) = value else {
        return Ok(Some(error_value(&format!(
            "Variable \"{name}\" holds no colour"
        ))));
    };
    let held = obj(vec![
        ("r", V::Num(held.r)),
        ("g", V::Num(held.g)),
        ("b", V::Num(held.b)),
        ("a", V::Num(held.a)),
    ]);
    host.set(node, "fills", &V::Arr(vec![solid_paint(&held)]))?;
    // `new PairdrawAPI(figma).bindVariable(node.id, 'fills/0/color', variable)`.
    host.fresh()?;
    let variable_id = variable.id.clone();
    let node_id = node.clone();
    let g = &mut *host.g;
    with_editor(host.script, |e| {
        if g.node(&node_id).is_none() {
            return Err(format!("Error: No node {}", node_id.spelled()));
        }
        g.bind_variable(&node_id, "fills/0/color", &variable_id)?;
        e.flush_pending_layout(g)?;
        e.reconcile_variable_layouts(g, &Scope::Subtrees(vec![node_id.clone()]))?;
        Ok(())
    })?;
    Ok(Some(obj(vec![
        ("id", V::Str(node.0.clone())),
        ("color", held),
        ("bound", s(&name)),
    ])))
}

pub fn set_fill(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let color = args::text(input, "color").map(|t| String::from_utf16_lossy(&t));
    let color_end = args::text(input, "color_end").map(|t| String::from_utf16_lossy(&t));
    let gradient_units = args::text(input, "gradient");
    let gradient = gradient_units.as_ref().map(|t| String::from_utf16_lossy(t));
    if let Some(text) = &gradient
        && !DIRECTIONS.contains(&text.as_str())
    {
        let width = host.get(&node, "width")?;
        let height = host.get(&node, "height")?;
        let (w, h) = match (&width, &height) {
            (V::Num(w), V::Num(h)) => (*w, *h),
            _ => (f64::NAN, f64::NAN),
        };
        if w.is_nan() || h.is_nan() || w <= 0.0 || h <= 0.0 {
            return Ok(error_value(
                "A gradient needs a layer with a width and a height.",
            ));
        }
        if color.is_some() || color_end.is_some() {
            return Ok(error_value(
                "A CSS gradient string carries its own colours; omit color and color_end. Use a direction word with color for a two-stop gradient.",
            ));
        }
        let fill = match gradient_fill_from_css(host, text, w, h)? {
            Ok(fill) => fill,
            Err(refusal) => return Ok(refusal),
        };
        host.set(&node, "fills", &V::Arr(vec![fill]))?;
        return Ok(obj(vec![
            ("id", V::Str(id.0)),
            ("gradient", V::Str(gradient_units.unwrap_or_default())),
        ]));
    }
    let Some(color) = color else {
        return Ok(error_value(
            "Provide color for a solid fill, or gradient for a gradient.",
        ));
    };
    if let Some(done) = token_fill(
        host,
        &node,
        &color,
        color_end.as_deref(),
        gradient.is_some(),
    )? {
        return Ok(done);
    }
    let color_units: Vec<u16> = color.encode_utf16().collect();
    let c = match parse_color(host, &color_units)? {
        Ok(c) => c,
        Err(refusal) => return Ok(refusal),
    };
    if let (Some(direction), Some(end)) = (&gradient, &color_end)
        && !end.is_empty()
    {
        let end_units: Vec<u16> = end.encode_utf16().collect();
        let c_end = match parse_color(host, &end_units)? {
            Ok(c) => c,
            Err(refusal) => return Ok(refusal),
        };
        let ends = match direction.as_str() {
            "bottom-top" => ((0.5, 1.0), (0.5, 0.0)),
            "left-right" => ((0.0, 0.5), (1.0, 0.5)),
            "right-left" => ((1.0, 0.5), (0.0, 0.5)),
            _ => ((0.5, 0.0), (0.5, 1.0)),
        };
        let fill = obj(vec![
            ("type", s("GRADIENT_LINEAR")),
            (
                "gradientStops",
                V::Arr(vec![stop(0.0, c.clone()), stop(1.0, c_end.clone())]),
            ),
            (
                "gradientTransform",
                rows(linear_gradient_transform(ends.0, ends.1, 1.0, 1.0, None)),
            ),
        ]);
        host.set(&node, "fills", &V::Arr(vec![fill]))?;
        return Ok(obj(vec![
            ("id", V::Str(id.0)),
            ("gradient", V::Str(gradient_units.unwrap_or_default())),
            ("start", c),
            ("end", c_end),
        ]));
    }
    host.set(&node, "fills", &V::Arr(vec![solid_paint(&c)]))?;
    Ok(obj(vec![("id", V::Str(id.0)), ("color", c)]))
}

pub fn set_stroke(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let color = args::text(input, "color").unwrap_or_default();
    let c = match parse_color(host, &color)? {
        Ok(c) => c,
        Err(refusal) => return Ok(refusal),
    };
    let weight = args::num(input, "weight").unwrap_or(1.0);
    let align = args::text(input, "align").unwrap_or_else(|| units("INSIDE"));
    host.set(&node, "strokes", &V::Arr(vec![solid_paint(&c)]))?;
    host.set(&node, "strokeWeight", &V::Num(weight))?;
    host.set(&node, "strokeAlign", &V::Str(align))?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("color", c),
        ("weight", V::Num(weight)),
    ]))
}

/// `isValid(src)` of js-base64 for text.
fn base64_valid(text: &[u16]) -> bool {
    let mut kept: Vec<u16> = text
        .iter()
        .copied()
        .filter(|u| !char::from_u32(u32::from(*u)).is_some_and(js_value::ops::is_js_space))
        .collect();
    for _ in 0..2 {
        if kept.last() == Some(&u16::from(b'=')) {
            kept.pop();
        }
    }
    let standard = |u: &u16| matches!(u8::try_from(*u), Ok(b) if b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
    let url_safe = |u: &u16| matches!(u8::try_from(*u), Ok(b) if b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    kept.iter().all(standard) || kept.iter().all(url_safe)
}

/// `toUint8Array(text)` of js-base64 on text `isValid` accepted.
fn base64_bytes(text: &[u16]) -> Result<Vec<u8>, String> {
    let mut sextets = Vec::new();
    for unit in text {
        let mapped = match u8::try_from(*unit) {
            Ok(b'-') => b'+',
            Ok(b'_') => b'/',
            Ok(b) => b,
            Err(_) => continue,
        };
        let value = match mapped {
            b'A'..=b'Z' => mapped - b'A',
            b'a'..=b'z' => mapped - b'a' + 26,
            b'0'..=b'9' => mapped - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        sextets.push(value);
    }
    if sextets.len() % 4 == 1 {
        return Err(
            "SyntaxError: The base64 input terminates with a single character, excluding padding (=)."
                .to_owned(),
        );
    }
    let mut out = Vec::new();
    for chunk in sextets.chunks(4) {
        let mut bits = 0_u32;
        for (i, value) in chunk.iter().enumerate() {
            bits |= u32::from(*value) << (18 - 6 * i);
        }
        let bytes = [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
        out.extend_from_slice(&bytes[..chunk.len() - 1]);
    }
    Ok(out)
}

pub fn set_image_fill(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    if host.node_by_id(&id)?.is_none() {
        return Ok(not_found(&id));
    }
    let image_data = args::text(input, "image_data");
    let url = args::text(input, "url");
    if image_data.is_some() == url.is_some() {
        return Ok(error_value("Provide either image_data or url"));
    }
    if url.is_some() {
        return Err(crate::e8::unported("fetching an image URL (the network)"));
    }
    let data = image_data.unwrap_or_default();
    if data.is_empty() || !base64_valid(&data) {
        return Ok(error_value("image_data is not valid Base64"));
    }
    let bytes = base64_bytes(&data)?;
    let hash = sg_images::compute_image_hash(&bytes);
    host.g.set_image(JsString::from(hash.as_str()), bytes);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let mode = args::text(input, "scale_mode").unwrap_or_else(|| units("FILL"));
    let paint = if mode == units("STRETCH") {
        obj(vec![
            ("type", s("IMAGE")),
            ("imageHash", s(&hash)),
            ("scaleMode", s("CROP")),
            (
                "imageTransform",
                V::Arr(vec![
                    V::Arr(vec![V::Num(1.0), V::Num(0.0), V::Num(0.0)]),
                    V::Arr(vec![V::Num(0.0), V::Num(1.0), V::Num(0.0)]),
                ]),
            ),
        ])
    } else {
        obj(vec![
            ("type", s("IMAGE")),
            ("imageHash", s(&hash)),
            ("scaleMode", V::Str(mode.clone())),
        ])
    };
    host.set(&node, "fills", &V::Arr(vec![paint]))?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("imageHash", s(&hash)),
        ("scaleMode", V::Str(mode)),
    ]))
}
