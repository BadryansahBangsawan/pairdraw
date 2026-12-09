//! The Rust port of `packages/scene-graph/src/clipping.ts`, with `computeBounds` from
//! `geometry.ts`. Points stay the caller's values: a point the clip keeps is returned as given.

#![forbid(unsafe_code)]

mod jsv;

use jsv::J;
use serde_json::{Value, json};

use crate::js;

/// A point as given, with its coordinates read as arithmetic reads them.
#[derive(Clone)]
struct Pt {
    raw: Value,
    x: f64,
    y: f64,
}

fn pt(j: &J) -> Result<Pt, String> {
    Ok(Pt {
        raw: j.to_value(),
        x: j.num("x")?,
        y: j.num("y")?,
    })
}

fn cross(a: &Pt, b: &Pt, p: &Pt) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn intersect(p1: &Pt, p2: &Pt, p3: &Pt, p4: &Pt) -> Result<Pt, String> {
    let (dx1, dy1) = (p2.x - p1.x, p2.y - p1.y);
    let (dx2, dy2) = (p4.x - p3.x, p4.y - p3.y);
    let denom = dx1 * dy2 - dy1 * dx2;
    if denom == 0.0 {
        return Ok(p1.clone());
    }
    let t = ((p3.x - p1.x) * dy2 - (p3.y - p1.y) * dx2) / denom;
    // `p1.x + t * dx1`: a string coordinate concatenates.
    let j = J::from(&p1.raw);
    let x = jsv::add_j(&j.get("x")?, &J::Num(t * dx1));
    let y = jsv::add_j(&j.get("y")?, &J::Num(t * dy1));
    pt(&J::Obj(json!({ "x": x.to_value(), "y": y.to_value() })))
}

fn clip_half_plane(polygon: &[Pt], a: &Pt, b: &Pt, want_positive: bool) -> Result<Vec<Pt>, String> {
    let inside = |p: &Pt| {
        let c = cross(a, b, p);
        if want_positive { c >= 0.0 } else { c <= 0.0 }
    };
    let mut output = Vec::new();
    for (i, curr) in polygon.iter().enumerate() {
        let prev = &polygon[if i == 0 { polygon.len() - 1 } else { i - 1 }];
        let (curr_in, prev_in) = (inside(curr), inside(prev));
        if curr_in {
            if !prev_in {
                output.push(intersect(prev, curr, a, b)?);
            }
            output.push(curr.clone());
        } else if prev_in {
            output.push(intersect(prev, curr, a, b)?);
        }
    }
    Ok(output)
}

/// `clipPolygon` once `clipCorners.length` is 3 or more (or not a number).
fn clip(subject: &J, corners: &J) -> Result<Option<Vec<Pt>>, String> {
    let (mut cx, mut cy) = (J::Num(0.0), J::Num(0.0));
    for c in jsv::iterate(corners)? {
        cx = jsv::add_j(&cx, &c.get("x")?);
        cy = jsv::add_j(&cy, &c.get("y")?);
    }
    let n = jsv::length(corners)?;
    let centroid = Pt {
        raw: Value::Null,
        x: cx.to_num() / n,
        y: cy.to_num() / n,
    };
    let corner_list = jsv::indexed(corners)?;
    // The subject is read point by point only once a clip edge reaches it.
    let mut polygon: Option<Vec<Pt>> = None;
    for i in 0..corner_list.len() {
        let current = match polygon.take() {
            Some(p) => p,
            None if jsv::length(subject)? == 0.0 => return Ok(None),
            None => jsv::indexed(subject)?
                .iter()
                .map(pt)
                .collect::<Result<_, _>>()?,
        };
        if current.is_empty() {
            return Ok(None);
        }
        let a = pt(&corner_list[i])?;
        let b = pt(&corner_list[(i + 1) % corner_list.len()])?;
        let positive = cross(&a, &b, &centroid) >= 0.0;
        polygon = Some(clip_half_plane(&current, &a, &b, positive)?);
    }
    Ok(polygon.filter(|p| !p.is_empty()))
}

/// JS `Math.min` and `Math.max` of two numbers: NaN wins, and -0 is below 0.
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
        if a.is_sign_positive() { a } else { b }
    } else {
        a.max(b)
    }
}

/// Port of `clipPolygon` (`packages/scene-graph/src/clipping.ts:62`).
pub fn clip_polygon(
    subject: serde_json::Value,
    clip_corners: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let corners = J::from(&clip_corners);
    if jsv::length(&corners)? < 3.0 {
        return Ok(Some(subject));
    }
    let clipped = clip(&J::from(&subject), &corners)?;
    Ok(clipped.map(|p| Value::Array(p.into_iter().map(|p| p.raw).collect())))
}

/// Port of `clipBoundsToPolygon` (`packages/scene-graph/src/clipping.ts:97`).
pub fn clip_bounds_to_polygon(
    bounds: serde_json::Value,
    clip_corners: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let corners = J::from(&clip_corners);
    if jsv::length(&corners)? < 3.0 {
        return Ok(Some(bounds));
    }
    let b = J::from(&bounds);
    let (min_x, min_y, max_x, max_y) = (
        b.get("minX")?,
        b.get("minY")?,
        b.get("maxX")?,
        b.get("maxY")?,
    );
    let corner = |x: &J, y: &J| json!({ "x": x.to_value(), "y": y.to_value() });
    let subject = json!([
        corner(&min_x, &min_y),
        corner(&max_x, &min_y),
        corner(&max_x, &max_y),
        corner(&min_x, &max_y)
    ]);
    let Some(polygon) = clip(&J::Obj(subject), &corners)? else {
        return Ok(None);
    };
    // computeBounds over zero-size rects at each point.
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in &polygon {
        let j = J::from(&p.raw);
        let (x, y) = (j.get("x")?, j.get("y")?);
        let far_x = jsv::add_j(&x, &J::Num(0.0)).to_num();
        let far_y = jsv::add_j(&y, &J::Num(0.0)).to_num();
        for (px, py) in [(x.to_num(), y.to_num()), (far_x, far_y)] {
            lo_x = js_min(lo_x, px);
            lo_y = js_min(lo_y, py);
            hi_x = js_max(hi_x, px);
            hi_y = js_max(hi_y, py);
        }
    }
    let (bx, by, w, h) = if lo_x == f64::INFINITY {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        (lo_x, lo_y, hi_x - lo_x, hi_y - lo_y)
    };
    if w <= 0.0 || h <= 0.0 {
        return Ok(None);
    }
    Ok(Some(json!({
        "minX": js::number(bx),
        "minY": js::number(by),
        "maxX": js::number(bx + w),
        "maxY": js::number(by + h),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, s: f64) -> Value {
        json!([
            json!({"x": x, "y": y}),
            json!({"x": x + s, "y": y}),
            json!({"x": x + s, "y": y + s}),
            json!({"x": x, "y": y + s}),
        ])
    }

    #[test]
    fn clips_overlapping_squares() {
        let out = clip_bounds_to_polygon(
            json!({"minX": 5, "minY": 5, "maxX": 15, "maxY": 15}),
            square(0.0, 0.0, 10.0),
        );
        assert_eq!(
            out,
            Ok(Some(json!({"minX": 5, "minY": 5, "maxX": 10, "maxY": 10})))
        );
        assert_eq!(
            clip_polygon(square(100.0, 100.0, 5.0), square(0.0, 0.0, 10.0)),
            Ok(None)
        );
    }

    #[test]
    fn keeps_subject_without_a_clip() {
        assert_eq!(
            clip_polygon(square(0.0, 0.0, 1.0), json!([])),
            Ok(Some(square(0.0, 0.0, 1.0)))
        );
        assert_eq!(js_min(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
    }
}
