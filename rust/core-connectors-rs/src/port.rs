//! The Rust port of `packages/core/src/editor/connectors/`: `magnetAt`, the one export that takes
//! plain values. The box and point cross as JSON; their fields are read as arithmetic reads them.

#![forbid(unsafe_code)]

use ferrigura_jsmath::hypot;
use js_value::{JsValue, ops};

const OUTLINE_OUTSIDE: f64 = 8.0;
const CENTRE_REACH: f64 = 24.0;
const OUTLINE_INSIDE: f64 = 12.0;
const MIDPOINT_SNAP: f64 = 16.0;

struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// `Math.max(a, b)`.
fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else {
        a.max(b)
    }
}

fn outline_distance(b: &Rect, (px, py): (f64, f64)) -> f64 {
    let dx = max(b.x - px, px - (b.x + b.width));
    let dy = max(b.y - py, py - (b.y + b.height));
    if dx <= 0.0 && dy <= 0.0 {
        return max(dx, dy);
    }
    hypot(max(dx, 0.0), max(dy, 0.0))
}

/// es-toolkit `minBy`: the first entry whose value is NaN, else the first smallest below
/// Infinity, else the first entry.
fn min_by<'a>(items: &[(&'a str, f64)]) -> Option<&'a str> {
    let mut best = items.first()?.0;
    let mut least = f64::INFINITY;
    for &(name, value) in items {
        if value.is_nan() {
            return Some(name);
        }
        if value < least {
            least = value;
            best = name;
        }
    }
    Some(best)
}

fn section_magnet(b: &Rect, (px, py): (f64, f64), zoom: f64, distance: f64) -> &'static str {
    let cx = b.x + b.width / 2.0;
    let cy = b.y + b.height / 2.0;
    let points = [
        ("TOP", cx, b.y),
        ("RIGHT", b.x + b.width, cy),
        ("BOTTOM", cx, b.y + b.height),
        ("LEFT", b.x, cy),
        ("AUTO", cx, cy),
    ];
    let candidates = points.map(|(magnet, x, y)| (magnet, hypot(x - px, y - py)));
    if distance >= -OUTLINE_INSIDE / zoom {
        let near: Vec<(&str, f64)> = candidates
            .iter()
            .copied()
            .filter(|&(magnet, d)| magnet != "AUTO" && d <= MIDPOINT_SNAP / zoom)
            .collect();
        return min_by(&near).unwrap_or("AUTO_HORIZONTAL");
    }
    if candidates[4].1 > MIDPOINT_SNAP / zoom {
        return "ABSOLUTE";
    }
    let mut best = candidates[0];
    for candidate in &candidates[1..4] {
        if candidate.1 < best.1 {
            best = *candidate;
        }
    }
    best.0
}

/// Port of `magnetAt` (`packages/core/src/editor/connectors/attach.ts:87`).
pub fn magnet_at(
    r#box: serde_json::Value,
    point: serde_json::Value,
    zoom: f64,
    pins: Option<bool>,
) -> Result<Option<String>, String> {
    let read = |v: &serde_json::Value| js_value::from_marker_json(&v.to_string());
    let (b, p) = (read(&r#box)?, read(&point)?);
    let num = |v: &JsValue, key: &str| ops::to_number(&ops::get(v, key)?);
    let point = (num(&p, "x")?, num(&p, "y")?);
    let b = Rect {
        x: num(&b, "x")?,
        y: num(&b, "y")?,
        width: num(&b, "width")?,
        height: num(&b, "height")?,
    };
    let distance = outline_distance(&b, point);
    if distance > OUTLINE_OUTSIDE / zoom {
        return Ok(None);
    }
    if pins != Some(true) {
        let centre = (b.x + b.width / 2.0, b.y + b.height / 2.0);
        if distance <= 0.0 && hypot(point.0 - centre.0, point.1 - centre.1) < CENTRE_REACH {
            return Ok(Some("AUTO".into()));
        }
        let depths = [
            ("TOP", point.1 - b.y),
            ("RIGHT", b.x + b.width - point.0),
            ("BOTTOM", b.y + b.height - point.1),
            ("LEFT", point.0 - b.x),
        ];
        return Ok(Some(min_by(&depths).unwrap_or("AUTO").into()));
    }
    Ok(Some(section_magnet(&b, point, zoom, distance).into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn square() -> serde_json::Value {
        json!({ "x": 0, "y": 0, "width": 200, "height": 200 })
    }

    #[test]
    fn picks_sides_and_centre() {
        let at = |x: i32, y: i32, pins| magnet_at(square(), json!({ "x": x, "y": y }), 1.0, pins);
        assert_eq!(at(100, 100, None), Ok(Some("AUTO".into())));
        assert_eq!(at(100, -4, None), Ok(Some("TOP".into())));
        assert_eq!(at(100, -20, None), Ok(None));
        assert_eq!(at(100, 2, Some(true)), Ok(Some("TOP".into())));
        assert_eq!(at(40, 60, Some(true)), Ok(Some("ABSOLUTE".into())));
    }
}
