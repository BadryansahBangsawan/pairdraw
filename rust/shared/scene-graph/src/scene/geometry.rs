//! The graph-reading parts of `geometry.ts` (slice S2): boxes around layers, polygon vertices and
//! the outlines of geometry blobs. The plain-value exports are gated in `sg-geometry-rs`.

pub mod ancestor_turn;
pub mod arrow_caps;
pub mod text_overflow;
pub mod visual;

use ferrigura_jsmath::node::{cos, sin};

use super::Graph;
use super::coordinate::{Bounds, js_max, js_min};
use super::values::num;
use crate::types::{GeometryPath, SceneNode};

/// `createBoundsAccumulator()` and its helpers (geometry.ts:76).
#[derive(Clone, Copy)]
pub struct Accumulator {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Default for Accumulator {
    fn default() -> Self {
        Accumulator {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        }
    }
}

impl Accumulator {
    /// `includePoint` (geometry.ts:80).
    pub fn point(&mut self, x: f64, y: f64) {
        self.min_x = js_min(self.min_x, x);
        self.min_y = js_min(self.min_y, y);
        self.max_x = js_max(self.max_x, x);
        self.max_y = js_max(self.max_y, y);
    }

    /// `includeRect` (geometry.ts:87).
    pub fn rect(&mut self, r: &Bounds) {
        self.point(r.x, r.y);
        self.point(r.x + r.width, r.y + r.height);
    }

    /// `boundsToRect` (geometry.ts:92).
    pub fn to_rect(self) -> Bounds {
        if self.min_x == f64::INFINITY {
            return Bounds {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            };
        }
        Bounds {
            x: self.min_x,
            y: self.min_y,
            width: self.max_x - self.min_x,
            height: self.max_y - self.min_y,
        }
    }
}

/// `computeBounds(items)` (geometry.ts:105).
pub fn compute_bounds(items: &[Bounds]) -> Bounds {
    let mut acc = Accumulator::default();
    for item in items {
        acc.rect(item);
    }
    acc.to_rect()
}

/// `polygonVertices(node)` (geometry.ts:111).
pub fn polygon_vertices(node: &SceneNode) -> Vec<(f64, f64)> {
    let (w, h) = (num(&node.width), num(&node.height));
    let (cx, cy, rx, ry) = (w / 2.0, h / 2.0, w / 2.0, h / 2.0);
    let point_count = js_max(3.0, num(&node.point_count));
    let is_star = super::kind_of(node) == "STAR";
    let inner = if is_star {
        num(&node.star_inner_radius)
    } else {
        1.0
    };
    let total = if is_star {
        point_count * 2.0
    } else {
        point_count
    };
    // `Array.from({ length })` reads the length as an integer.
    let length = if total.is_nan() { 0.0 } else { total.trunc() };
    let offset = -std::f64::consts::PI / 2.0;
    let mut out = Vec::new();
    let mut index = 0.0;
    while index < length {
        let angle = offset + (2.0 * std::f64::consts::PI * index) / total;
        let radius = if is_star && index % 2.0 == 1.0 {
            inner
        } else {
            1.0
        };
        out.push((cx + rx * radius * cos(angle), cy + ry * radius * sin(angle)));
        index += 1.0;
    }
    out
}

/// `geometryCommandCoordCount(command)` (geometry.ts:348).
fn coord_count(command: u8) -> Option<usize> {
    match command {
        0 => Some(0),
        1 | 2 => Some(1),
        3 => Some(2),
        4 => Some(3),
        _ => None,
    }
}

fn read_point(blob: &[u8], offset: &mut usize) -> Option<(f64, f64)> {
    let x = blob.get(*offset..*offset + 4)?;
    let y = blob.get(*offset + 4..*offset + 8)?;
    let f = |b: &[u8]| f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    *offset += 8;
    Some((f(x), f(y)))
}

/// `curvePoints(command, start, points, steps)` (geometry.ts:388).
fn curve_points(
    command: u8,
    start: (f64, f64),
    points: &[(f64, f64)],
    steps: f64,
) -> Vec<(f64, f64)> {
    let Some(&end) = points.last() else {
        return Vec::new();
    };
    let mut sampled = Vec::new();
    let mut step = 1.0;
    while step <= steps {
        let t = step / steps;
        let u = 1.0 - t;
        if command == 3 {
            let c = points[0];
            sampled.push((
                u * u * start.0 + 2.0 * u * t * c.0 + t * t * end.0,
                u * u * start.1 + 2.0 * u * t * c.1 + t * t * end.1,
            ));
        } else {
            let (f, s) = (points[0], points[1]);
            sampled.push((
                u * u * u * start.0
                    + 3.0 * u * u * t * f.0
                    + 3.0 * u * t * t * s.0
                    + t * t * t * end.0,
                u * u * u * start.1
                    + 3.0 * u * u * t * f.1
                    + 3.0 * u * t * t * s.1
                    + t * t * t * end.1,
            ));
        }
        step += 1.0;
    }
    sampled
}

/// `blobPolylines(blob, curveSteps)` (geometry.ts:421).
fn blob_polylines(blob: &[u8], steps: f64) -> Vec<Vec<(f64, f64)>> {
    let mut polylines = Vec::new();
    let mut offset = 0;
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut cursor = (0.0, 0.0);
    while offset < blob.len() {
        let command = blob[offset];
        offset += 1;
        let Some(coords) = coord_count(command) else {
            break;
        };
        if command == 0 {
            if !current.is_empty() {
                polylines.push(std::mem::take(&mut current));
            }
            continue;
        }
        let mut points = Vec::new();
        for _ in 0..coords.max(1) {
            match read_point(blob, &mut offset) {
                Some(point) => points.push(point),
                None => break,
            }
        }
        if points.len() < coords.max(1) {
            break;
        }
        let Some(&end) = points.last() else { break };
        if command == 1 {
            if !current.is_empty() {
                polylines.push(std::mem::take(&mut current));
            }
            current = vec![end];
        } else {
            if current.is_empty() {
                current.push(cursor);
            }
            if command == 2 {
                current.push(end);
            } else {
                current.extend(curve_points(command, cursor, &points, steps));
            }
        }
        cursor = end;
    }
    if !current.is_empty() {
        polylines.push(current);
    }
    polylines
}

/// `geometryBlobPolylines(paths)` (geometry.ts:474), eight steps per curve.
pub fn geometry_blob_polylines(paths: &[GeometryPath]) -> Vec<Vec<(f64, f64)>> {
    paths
        .iter()
        .flat_map(|p| blob_polylines(&p.commands_blob, 8.0))
        .collect()
}

impl Graph {
    /// `computeAbsoluteBounds(nodes, graph)` (geometry.ts:258).
    pub fn compute_absolute_bounds(&self, nodes: &[&SceneNode]) -> Bounds {
        let mut acc = Accumulator::default();
        for node in nodes {
            acc.rect(&self.axis_aligned_world_bounds(node));
        }
        acc.to_rect()
    }
}
