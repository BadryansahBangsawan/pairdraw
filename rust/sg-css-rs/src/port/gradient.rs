//! `css/gradient.ts`: CSS `background-image` layers as gradient paints, with the transforms of
//! `gradient.ts` it calls.

use super::culori::{js_max, js_min};
use super::vp::{self, Kind, Node};
use super::{
    color_json, css_dimension, css_layers, js_trim, lower16, parse_displayable_color, s16,
};
use crate::js;
use ferrigura_jsmath::node::{atan2, cos, hypot, sin};
use serde_json::{Value, json};
use std::f64::consts::{PI, SQRT_2};

#[derive(Clone, Copy)]
struct V {
    x: f64,
    y: f64,
}

fn layers_of(nodes: &[Node]) -> Vec<Vec<&Node>> {
    css_layers(nodes)
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect()
}

fn word_lower(node: &Node) -> Option<String> {
    (node.kind == Kind::Word).then(|| lower16(&node.value))
}

fn angle_of(node: Option<&Node>) -> Option<f64> {
    let (value, unit) = css_dimension(node)?;
    match unit.as_str() {
        "deg" => Some(value),
        "grad" => Some(value * 0.9),
        "rad" => Some((value * 180.0) / PI),
        "turn" => Some(value * 360.0),
        "" => (value == 0.0).then_some(0.0),
        _ => None,
    }
}

fn length_of(node: Option<&Node>, basis: f64) -> Option<f64> {
    let (value, unit) = css_dimension(node)?;
    match unit.as_str() {
        "px" => Some(value),
        "%" => Some((value / 100.0) * basis),
        "" => (value == 0.0).then_some(0.0),
        _ => None,
    }
}

fn direction_of(nodes: &[&Node], width: f64, height: f64) -> Option<f64> {
    let first = nodes[0];
    if word_lower(first).as_deref() == Some("to") {
        let sides: Vec<String> = nodes[1..]
            .iter()
            .map(|n| word_lower(n).unwrap_or_default())
            .collect();
        if sides.len() == 1 {
            match sides[0].as_str() {
                "top" => return Some(0.0),
                "right" => return Some(90.0),
                "bottom" => return Some(180.0),
                "left" => return Some(270.0),
                _ => {}
            }
        }
        if sides.len() == 2 {
            let vertical = sides.iter().find(|s| *s == "top" || *s == "bottom");
            let horizontal = sides.iter().find(|s| *s == "left" || *s == "right");
            if let (Some(v), Some(h)) = (vertical, horizontal)
                && width > 0.0
                && height > 0.0
            {
                let corner = (atan2(width, height) * 180.0) / PI;
                if v == "top" {
                    return Some(if h == "right" { corner } else { 360.0 - corner });
                }
                return Some(if h == "right" {
                    180.0 - corner
                } else {
                    180.0 + corner
                });
            }
        }
        return None;
    }
    angle_of(Some(first))
}

fn stop_fraction(node: &Node, pixel_basis: Option<f64>) -> Option<f64> {
    let (value, unit) = css_dimension(Some(node))?;
    match unit.as_str() {
        "px" => match pixel_basis {
            Some(b) if b > 0.0 => Some(value / b),
            _ => None,
        },
        "%" => Some(value / 100.0),
        "" => (value == 0.0).then_some(0.0),
        _ => None,
    }
}

fn stops_of(args: &[Vec<&Node>], pixel_basis: Option<f64>) -> Result<Option<Vec<Value>>, String> {
    let mut drafts: Vec<([f64; 4], Vec<f64>)> = Vec::new();
    for arg in args {
        let Some(color) =
            parse_displayable_color(&s16(&vp::stringify(std::slice::from_ref(arg[0]))))?
        else {
            return Ok(None);
        };
        let mut positions = Vec::new();
        for node in &arg[1..] {
            let Some(f) = stop_fraction(node, pixel_basis) else {
                return Ok(None);
            };
            positions.push(f);
        }
        if positions.len() > 2 {
            return Ok(None);
        }
        drafts.push((color, positions));
    }
    if drafts.len() < 2 {
        return Ok(None);
    }
    let mut resolved: Vec<Option<f64>> = drafts.iter().map(|d| d.1.first().copied()).collect();
    let n = resolved.len();
    resolved[0] = resolved[0].or(Some(0.0));
    resolved[n - 1] = resolved[n - 1].or(Some(1.0));
    let mut anchor = 0;
    for index in 1..n - 1 {
        if resolved[index].is_some() {
            anchor = index;
            continue;
        }
        let mut next = index + 1;
        while resolved[next].is_none() {
            next += 1;
        }
        let from = resolved[anchor].unwrap_or(0.0);
        let to = resolved[next].unwrap_or(1.0);
        resolved[index] =
            Some(from + ((to - from) * (index - anchor) as f64) / (next - anchor) as f64);
    }
    let mut previous = 0.0;
    let mut stops = Vec::new();
    for (index, (c, positions)) in drafts.iter().enumerate() {
        let position = js_max(resolved[index].unwrap_or(0.0), previous);
        previous = position;
        let color = color_json(c[0], c[1], c[2], c[3]);
        stops.push(json!({ "color": color.clone(), "position": js::number(position) }));
        if positions.len() == 2 {
            previous = js_max(positions[1], position);
            stops.push(json!({ "color": color, "position": js::number(previous) }));
        }
    }
    Ok(Some(stops))
}

fn position_of(nodes: &[&Node], width: f64, height: f64) -> Option<V> {
    let mut point = V { x: 0.5, y: 0.5 };
    if nodes.is_empty() {
        return Some(point);
    }
    let mut axis = 0;
    for node in nodes {
        if let Some(word) = word_lower(node) {
            // `in` also finds Object.prototype's keys, whose values add no fields.
            let known = match word.as_str() {
                "left" => {
                    point.x = 0.0;
                    true
                }
                "right" => {
                    point.x = 1.0;
                    true
                }
                "top" => {
                    point.y = 0.0;
                    true
                }
                "bottom" => {
                    point.y = 1.0;
                    true
                }
                "center" | "constructor" | "__proto__" => true,
                _ => false,
            };
            if known {
                axis += 1;
                continue;
            }
        }
        let fraction = length_of(Some(node), if axis == 0 { width } else { height })?;
        if axis == 0 {
            point.x = if width > 0.0 { fraction / width } else { 0.5 };
        } else {
            point.y = if height > 0.0 { fraction / height } else { 0.5 };
        }
        axis += 1;
    }
    (axis > 0 && axis <= 2).then_some(point)
}

fn invert(t: [f64; 6]) -> Value {
    let [a00, a01, a02, a10, a11, a12] = t;
    let det = a00 * a11 - a01 * a10;
    let m = if det.abs() < 1e-12 {
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
    } else {
        let m00 = a11 / det;
        let m01 = -a01 / det;
        let m10 = -a10 / det;
        let m11 = a00 / det;
        [
            m00,
            m01,
            -(m00 * a02 + m01 * a12),
            m10,
            m11,
            -(m10 * a02 + m11 * a12),
        ]
    };
    json!({
        "m00": js::number(m[0]), "m01": js::number(m[1]), "m02": js::number(m[2]),
        "m10": js::number(m[3]), "m11": js::number(m[4]), "m12": js::number(m[5])
    })
}

fn linear_transform(start: V, end: V, width: f64, height: f64) -> Value {
    let ratio = height / width;
    let axis = V {
        x: end.x - start.x,
        y: end.y - start.y,
    };
    let across = V {
        x: (-axis.y * height * ratio) / width,
        y: (axis.x * width * ratio) / height,
    };
    invert([
        end.x - start.x,
        across.x,
        start.x - across.x / 2.0,
        end.y - start.y,
        across.y,
        start.y - across.y / 2.0,
    ])
}

fn elliptical_transform(center: V, rx: V, ry: V) -> Value {
    let xa = V {
        x: 2.0 * (rx.x - center.x),
        y: 2.0 * (rx.y - center.y),
    };
    let ya = V {
        x: 2.0 * (ry.x - center.x),
        y: 2.0 * (ry.y - center.y),
    };
    invert([
        xa.x,
        ya.x,
        center.x - (xa.x + ya.x) / 2.0,
        xa.y,
        ya.y,
        center.y - (xa.y + ya.y) / 2.0,
    ])
}

fn fill(kind: &str, stops: Vec<Value>, transform: Value) -> Value {
    json!({
        "type": kind,
        "color": color_json(0.0, 0.0, 0.0, 0.0),
        "gradientStops": stops,
        "gradientTransform": transform,
        "opacity": 1,
        "visible": true
    })
}

fn linear(f: &Node, width: f64, height: f64) -> Result<Option<Value>, String> {
    let args = layers_of(&f.nodes);
    if args.is_empty() {
        return Ok(None);
    }
    let mut stop_args = &args[..];
    let mut degrees = 180.0;
    let head = &args[0];
    let first = head[0];
    let is_direction =
        word_lower(first).is_some_and(|w| w == "to" || angle_of(Some(first)).is_some());
    if is_direction {
        let Some(direction) = direction_of(head, width, height) else {
            return Ok(None);
        };
        degrees = direction;
        stop_args = &args[1..];
    }
    let radians = (degrees * PI) / 180.0;
    let dir = V {
        x: sin(radians),
        y: -cos(radians),
    };
    let line = (width * dir.x).abs() + (height * dir.y).abs();
    let stops = stops_of(stop_args, Some(line))?;
    let Some(stops) = stops.filter(|_| width > 0.0 && height > 0.0) else {
        return Ok(None);
    };
    let half = line / 2.0;
    let start = V {
        x: 0.5 - (dir.x * half) / width,
        y: 0.5 - (dir.y * half) / height,
    };
    let end = V {
        x: 0.5 + (dir.x * half) / width,
        y: 0.5 + (dir.y * half) / height,
    };
    Ok(Some(fill(
        "GRADIENT_LINEAR",
        stops,
        linear_transform(start, end, width, height),
    )))
}

fn is_size_keyword(w: &str) -> bool {
    matches!(
        w,
        "closest-side" | "closest-corner" | "farthest-side" | "farthest-corner"
    )
}

fn is_radial_header(nodes: &[&Node], width: f64) -> Result<bool, String> {
    if nodes.is_empty() {
        return Ok(false);
    }
    let words: Vec<String> = nodes
        .iter()
        .map(|n| word_lower(n).unwrap_or_default())
        .collect();
    if words.iter().any(|w| w == "at") {
        return Ok(true);
    }
    if words
        .iter()
        .any(|w| w == "circle" || w == "ellipse" || is_size_keyword(w))
    {
        return Ok(true);
    }
    if parse_displayable_color(&s16(&vp::stringify(std::slice::from_ref(nodes[0]))))?.is_some() {
        return Ok(false);
    }
    Ok(nodes.len() <= 2 && nodes.iter().all(|n| length_of(Some(n), width).is_some()))
}

struct Shape {
    circle: bool,
    size: String,
    radii: Vec<f64>,
    center: V,
}

fn radial_header(head: &[&Node], width: f64, height: f64) -> Option<Shape> {
    let at = head
        .iter()
        .position(|n| word_lower(n).as_deref() == Some("at"));
    let (shape_part, position_part) = match at {
        Some(i) => (&head[..i], &head[i + 1..]),
        None => (head, &head[head.len()..]),
    };
    let mut circle = false;
    let mut size = String::from("farthest-corner");
    let mut radii = Vec::new();
    for node in shape_part {
        let word = word_lower(node)?;
        if word == "circle" {
            circle = true;
        } else if word == "ellipse" {
            circle = false;
        } else if is_size_keyword(&word) {
            size = word;
        } else {
            let radius = length_of(
                Some(node),
                if radii.is_empty() || circle {
                    width
                } else {
                    height
                },
            )?;
            if radius < 0.0 {
                return None;
            }
            radii.push(radius);
        }
    }
    if radii.len() == 1 {
        circle = true;
    }
    if radii.len() > 2 || (circle && radii.len() == 2) {
        return None;
    }
    let center = position_of(position_part, width, height)?;
    Some(Shape {
        circle,
        size,
        radii,
        center,
    })
}

fn radial_radii(shape: &Shape, width: f64, height: f64) -> V {
    let cx = shape.center.x * width;
    let cy = shape.center.y * height;
    let farthest = shape.size.starts_with("farthest");
    let pick = |a: f64, b: f64| if farthest { js_max(a, b) } else { js_min(a, b) };
    let dx = pick(cx, width - cx);
    let dy = pick(cy, height - cy);
    if let Some(&rx) = shape.radii.first() {
        return V {
            x: rx,
            y: if shape.circle {
                rx
            } else {
                shape.radii.get(1).copied().unwrap_or(0.0)
            },
        };
    }
    if shape.size.ends_with("corner") {
        let distance = hypot(dx, dy);
        return if shape.circle {
            V {
                x: distance,
                y: distance,
            }
        } else {
            V {
                x: dx * SQRT_2,
                y: dy * SQRT_2,
            }
        };
    }
    V {
        x: dx,
        y: if shape.circle { dx } else { dy },
    }
}

fn radial(f: &Node, width: f64, height: f64) -> Result<Option<Value>, String> {
    let args = layers_of(&f.nodes);
    if args.is_empty() || width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    let mut shape = Shape {
        circle: false,
        size: "farthest-corner".into(),
        radii: Vec::new(),
        center: V { x: 0.5, y: 0.5 },
    };
    let mut stop_args = &args[..];
    if is_radial_header(&args[0], width)? {
        let Some(parsed) = radial_header(&args[0], width, height) else {
            return Ok(None);
        };
        shape = parsed;
        stop_args = &args[1..];
    }
    let radii = radial_radii(&shape, width, height);
    let Some(stops) = stops_of(stop_args, Some(radii.x))? else {
        return Ok(None);
    };
    let c = shape.center;
    if radii.x <= 0.0 || radii.y <= 0.0 {
        return Ok(None);
    }
    let transform = elliptical_transform(
        c,
        V {
            x: c.x + radii.x / width,
            y: c.y,
        },
        V {
            x: c.x,
            y: c.y + radii.y / height,
        },
    );
    Ok(Some(fill("GRADIENT_RADIAL", stops, transform)))
}

fn conic(f: &Node, width: f64, height: f64) -> Result<Option<Value>, String> {
    let args = layers_of(&f.nodes);
    if args.is_empty() || width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    let mut stop_args = &args[..];
    let mut degrees = 0.0;
    let mut center = V { x: 0.5, y: 0.5 };
    let head = &args[0];
    let from = head
        .iter()
        .position(|n| word_lower(n).as_deref() == Some("from"));
    let at = head
        .iter()
        .position(|n| word_lower(n).as_deref() == Some("at"));
    if from.is_some() || at.is_some() {
        if let Some(i) = from {
            let Some(angle) = angle_of(head.get(i + 1).copied()) else {
                return Ok(None);
            };
            degrees = angle;
        }
        if let Some(i) = at {
            let Some(p) = position_of(&head[i + 1..], width, height) else {
                return Ok(None);
            };
            center = p;
        }
        stop_args = &args[1..];
    }
    let Some(stops) = stops_of(stop_args, None)? else {
        return Ok(None);
    };
    let radians = ((degrees - 90.0) * PI) / 180.0;
    let rx = V {
        x: center.x + (cos(radians) * 0.5) / width,
        y: center.y + (sin(radians) * 0.5) / height,
    };
    let ry = V {
        x: center.x - (sin(radians) * 0.5) / width,
        y: center.y + (cos(radians) * 0.5) / height,
    };
    Ok(Some(fill(
        "GRADIENT_ANGULAR",
        stops,
        elliptical_transform(center, rx, ry),
    )))
}

fn url_of(f: &Node) -> Option<String> {
    let mut inner = Vec::new();
    for node in f
        .nodes
        .iter()
        .filter(|n| n.kind != Kind::Space && n.kind != Kind::Comment)
    {
        if node.kind == Kind::Str {
            inner.extend_from_slice(&node.value);
        } else {
            vp::stringify_node(node, &mut inner);
        }
    }
    let text = s16(&inner);
    let trimmed = js_trim(&text);
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub fn background_images(
    value: Option<&str>,
    width: f64,
    height: f64,
) -> Result<Vec<Value>, String> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(Vec::new());
    };
    let nodes = vp::parse(&vp::units(value));
    let mut layers = Vec::new();
    for layer in layers_of(&nodes) {
        let f = layer[0];
        if f.kind != Kind::Function || layer.len() > 1 {
            continue;
        }
        let name = lower16(&f.value);
        if name == "url" {
            if let Some(url) = url_of(f) {
                layers.push(json!({ "kind": "image", "url": url }));
            }
            continue;
        }
        let built = match name.as_str() {
            "linear-gradient" => linear(f, width, height)?,
            "radial-gradient" => radial(f, width, height)?,
            "conic-gradient" => conic(f, width, height)?,
            // `GRADIENT_BUILDERS[name]` finds Object.prototype's keys too: `Object(fn)` returns
            // the parsed node itself, and `__proto__` is no function.
            "constructor" => Some(vp::to_json(f)),
            "__proto__" => return Err("TypeError: build is not a function".into()),
            _ => None,
        };
        if let Some(fill) = built {
            layers.push(json!({ "kind": "gradient", "fill": fill }));
        }
    }
    Ok(layers)
}
