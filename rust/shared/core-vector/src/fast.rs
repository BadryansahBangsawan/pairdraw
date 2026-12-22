//! Typed fast paths for `nearestPointOnNetwork` and `regionAtPoint` over a network already parsed
//! as JSON.
//!
//! When every value read is a plain finite number and every index is in range, the calculation runs
//! on plain structs with the same operations and order as `curve.rs` and `region_hit.rs`. Any other
//! input returns `None`, so the JavaScript-values path handles it with its exact results and error
//! texts.

use super::curve::eval;
use super::rt::*;
use serde_json::Value;

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn index(value: &Value, len: usize) -> Option<usize> {
    let n = number(value)?;
    if n.fract() != 0.0 || n < 0.0 || n >= len as f64 {
        return None;
    }
    Some(n as usize)
}

#[derive(Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
struct Segment {
    start: usize,
    end: usize,
    ts: Vertex,
    te: Vertex,
}

impl Segment {
    fn is_line(&self) -> bool {
        self.ts.x == 0.0 && self.ts.y == 0.0 && self.te.x == 0.0 && self.te.y == 0.0
    }
}

fn point(value: &Value) -> Option<Vertex> {
    let object = value.as_object()?;
    Some(Vertex {
        x: number(object.get("x")?)?,
        y: number(object.get("y")?)?,
    })
}

fn parse_vertices(network: &Value) -> Option<Vec<Vertex>> {
    let vertices = network.as_object()?.get("vertices")?.as_array()?;
    vertices.iter().map(point).collect()
}

fn parse_segments(network: &Value, vertices: &[Vertex]) -> Option<Vec<Segment>> {
    let segments = network.as_object()?.get("segments")?.as_array()?;
    let mut out = Vec::with_capacity(segments.len());
    for segment in segments {
        let object = segment.as_object()?;
        out.push(Segment {
            start: index(object.get("start")?, vertices.len())?,
            end: index(object.get("end")?, vertices.len())?,
            ts: point(object.get("tangentStart")?)?,
            te: point(object.get("tangentEnd")?)?,
        });
    }
    Some(out)
}

fn nearest_line(px: f64, py: f64, p0: Vertex, p1: Vertex) -> (f64, f64, f64, f64) {
    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq < 1e-12 {
        0.0
    } else {
        let along = ((px - p0.x) * dx + (py - p0.y) * dy) / len_sq;
        max(0.0, min(1.0, along))
    };
    let x = p0.x + t * dx;
    let y = p0.y + t * dy;
    let ddx = x - px;
    let ddy = y - py;
    (t, x, y, hypot(ddx, ddy))
}

fn nearest_cubic(px: f64, py: f64, p: [f64; 8]) -> (f64, f64, f64, f64) {
    let samples = 64.0;
    let mut best_t = 0.0;
    let mut best = f64::INFINITY;
    let mut i = 0.0;
    while i <= samples {
        let t = i / samples;
        let (x, y) = eval(p, t);
        let (dx, dy) = (x - px, y - py);
        let d = dx * dx + dy * dy;
        if d < best {
            best = d;
            best_t = t;
        }
        i += 1.0;
    }
    let mut lo = max(0.0, best_t - 1.0 / samples);
    let mut hi = min(1.0, best_t + 1.0 / samples);
    for _ in 0..5 {
        let step = (hi - lo) / 4.0;
        let mut local_t = lo;
        let mut local = f64::INFINITY;
        for i in 0..=4 {
            let t = lo + step * f64::from(i);
            let (x, y) = eval(p, t);
            let (dx, dy) = (x - px, y - py);
            let d = dx * dx + dy * dy;
            if d < local {
                local = d;
                local_t = t;
            }
        }
        best_t = local_t;
        best = local;
        lo = max(0.0, best_t - step);
        hi = min(1.0, best_t + step);
    }
    let (x, y) = eval(p, best_t);
    (best_t, x, y, best.sqrt())
}

pub fn nearest_point_on_network(
    px: &Value,
    py: &Value,
    network: &Value,
    threshold: &Value,
) -> Option<Result<Value, String>> {
    let px = number(px)?;
    let py = number(py)?;
    let threshold = number(threshold)?;
    let vertices = parse_vertices(network)?;
    let segments = parse_segments(network, &vertices)?;
    let mut best: Option<(f64, f64, f64, f64, usize)> = None;
    for (i, segment) in segments.iter().enumerate() {
        let v0 = vertices[segment.start];
        let v1 = vertices[segment.end];
        let (t, x, y, distance) = if segment.is_line() {
            nearest_line(px, py, v0, v1)
        } else {
            let p = [
                v0.x,
                v0.y,
                v0.x + segment.ts.x,
                v0.y + segment.ts.y,
                v1.x + segment.te.x,
                v1.y + segment.te.y,
                v1.x,
                v1.y,
            ];
            nearest_cubic(px, py, p)
        };
        if distance <= threshold && best.as_ref().is_none_or(|b| distance < b.3) {
            best = Some((t, x, y, distance, i));
        }
    }
    Some(match best {
        None => Ok(Value::Null),
        Some((t, x, y, distance, i)) => to_wire(&obj(vec![
            ("t", num(t)),
            ("x", num(x)),
            ("y", num(y)),
            ("distance", num(distance)),
            ("segmentIndex", num(i as f64)),
        ])),
    })
}

struct Region {
    even_odd: bool,
    loops: Vec<Vec<usize>>,
}

fn curve_steps(p0: Vertex, p1: Vertex, p2: Vertex, p3: Vertex, tolerance: f64) -> f64 {
    let first = hypot(p0.x - 2.0 * p1.x + p2.x, p0.y - 2.0 * p1.y + p2.y);
    let second = hypot(p1.x - 2.0 * p2.x + p3.x, p1.y - 2.0 * p2.y + p3.y);
    let bend = max(first, second);
    let steps = ((6.0 * bend) / (8.0 * tolerance)).sqrt().ceil();
    min(1024.0, max(1.0, steps))
}

fn segment_points(
    segments: &[Segment],
    vertices: &[Vertex],
    index: usize,
    tolerance: f64,
) -> Vec<Vertex> {
    let segment = &segments[index];
    let p0 = vertices[segment.start];
    let p3 = vertices[segment.end];
    let (a, b) = (segment.ts, segment.te);
    if a.x == 0.0 && a.y == 0.0 && b.x == 0.0 && b.y == 0.0 {
        return vec![p0, p3];
    }
    let p1 = Vertex {
        x: p0.x + a.x,
        y: p0.y + a.y,
    };
    let p2 = Vertex {
        x: p3.x + b.x,
        y: p3.y + b.y,
    };
    let steps = curve_steps(p0, p1, p2, p3, tolerance);
    let mut points = Vec::new();
    let mut step = 0.0;
    while step <= steps {
        let t = step / steps;
        let u = 1.0 - t;
        points.push(Vertex {
            x: u * u * u * p0.x
                + 3.0 * u * u * t * p1.x
                + 3.0 * u * t * t * p2.x
                + t * t * t * p3.x,
            y: u * u * u * p0.y
                + 3.0 * u * u * t * p1.y
                + 3.0 * u * t * t * p2.y
                + t * t * t * p3.y,
        });
        step += 1.0;
    }
    points
}

fn winding(
    segments: &[Segment],
    vertices: &[Vertex],
    region: &Region,
    point: Vertex,
    tolerance: f64,
) -> f64 {
    let mut w = 0.0;
    for lp in &region.loops {
        let points = loop_points_with(segments, vertices, lp, tolerance);
        for i in 0..points.len().saturating_sub(1) {
            let a = points[i];
            let b = points[i + 1];
            let dx = b.x - a.x;
            let left = dx * (point.y - a.y);
            let px = point.x - a.x;
            let side = left - px * (b.y - a.y);
            if a.y <= point.y {
                if point.y < b.y && side > 0.0 {
                    w += 1.0;
                }
            } else if b.y <= point.y && side < 0.0 {
                w -= 1.0;
            }
        }
    }
    w
}

fn loop_points_with(
    segments: &[Segment],
    vertices: &[Vertex],
    lp: &[usize],
    tolerance: f64,
) -> Vec<Vertex> {
    let pick = |i: usize| lp.get(i).copied().or_else(|| segments.len().checked_sub(1));
    let Some(first) = pick(0) else {
        return vec![];
    };
    let first_seg = &segments[first];
    let forward = match pick(1) {
        None => true,
        Some(second) => {
            let second_seg = &segments[second];
            first_seg.end == second_seg.start || first_seg.end == second_seg.end
        }
    };
    let mut current = if forward {
        first_seg.start
    } else {
        first_seg.end
    };
    let mut points = Vec::new();
    for &index in lp {
        let segment = &segments[index];
        let mut along = segment_points(segments, vertices, index, tolerance);
        let forward = segment.start == current;
        if !forward {
            along.reverse();
        }
        points.extend(along);
        current = if forward { segment.end } else { segment.start };
    }
    points
}

pub fn region_at_point(
    network: &Value,
    point_value: &Value,
    tolerance: &Value,
) -> Option<Result<Value, String>> {
    let tolerance = number(tolerance)?;
    let target = point(point_value)?;
    let vertices = parse_vertices(network)?;
    let segments = parse_segments(network, &vertices)?;
    let regions_value = network.as_object()?.get("regions")?.as_array()?;
    let mut regions = Vec::with_capacity(regions_value.len());
    for region_value in regions_value {
        let object = region_value.as_object()?;
        let loops_value = object.get("loops")?.as_array()?;
        let mut loops = Vec::with_capacity(loops_value.len());
        for loop_value in loops_value {
            let items = loop_value.as_array()?;
            let mut indices = Vec::with_capacity(items.len());
            for item in items {
                indices.push(index(item, segments.len())?);
            }
            loops.push(indices);
        }
        let even_odd = matches!(object.get("windingRule"), Some(Value::String(rule)) if rule.as_str() == "EVENODD");
        regions.push(Region { even_odd, loops });
    }
    for index in (0..regions.len()).rev() {
        let region = &regions[index];
        let w = winding(&segments, &vertices, region, target, tolerance);
        let inside = if region.even_odd {
            w % 2.0 != 0.0
        } else {
            w != 0.0
        };
        if inside {
            return Some(to_wire(&num(index as f64)));
        }
    }
    Some(Ok(Value::Null))
}
