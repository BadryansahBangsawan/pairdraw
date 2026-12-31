//! Node transforms on typed nodes (`coordinate.ts`), over the matrices of `matrix.rs`.

use ferrigura_jsmath::node::atan2;

use super::values::{bool_truthy, num, num_truthy};
use crate::matrix::{Mat3, multiply, rotated, scaled};
use crate::types::SceneNode;

/// What `getNodeLocalMatrix` reads besides the position.
pub struct Placement {
    pub rotation: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub width: f64,
    pub height: f64,
    pub line: bool,
}

impl Placement {
    pub fn of(node: &SceneNode) -> Self {
        Placement {
            rotation: if num_truthy(&node.rotation) {
                num(&node.rotation)
            } else {
                0.0
            },
            flip_x: bool_truthy(&node.flip_x),
            flip_y: bool_truthy(&node.flip_y),
            width: num(&node.width),
            height: num(&node.height),
            line: node.type_.value().is_some_and(|t| t.as_str() == "LINE"),
        }
    }

    /// `getNodeLocalMatrix(n, {x, y})` (coordinate.ts:182).
    pub fn local_matrix(&self, x: f64, y: f64) -> Mat3 {
        let mut matrix = [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0];
        if self.flip_x || self.flip_y {
            let sx = if self.flip_x { -1.0 } else { 1.0 };
            let sy = if self.flip_y { -1.0 } else { 1.0 };
            matrix = multiply(
                &matrix,
                &scaled(sx, sy, self.width / 2.0, self.height / 2.0),
            );
        }
        if self.rotation != 0.0 && !self.rotation.is_nan() {
            let (px, py) = if self.line {
                (0.0, 0.0)
            } else {
                (self.width / 2.0, self.height / 2.0)
            };
            matrix = multiply(
                &matrix,
                &rotated((self.rotation * std::f64::consts::PI) / 180.0, px, py),
            );
        }
        matrix
    }
}

/// `getNodeLocalMatrix(node)`.
pub fn node_local_matrix(node: &SceneNode) -> Mat3 {
    Placement::of(node).local_matrix(num(&node.x), num(&node.y))
}

/// What `localTransformFromWorld` returns.
pub struct LocalTransform {
    pub rotation: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub x: f64,
    pub y: f64,
}

/// `localTransformFromWorld(node, world, parentWorld)`.
pub fn local_transform_from_world(
    node: &SceneNode,
    world: &Mat3,
    parent_world: &Mat3,
) -> Option<LocalTransform> {
    let parent_inverse = crate::matrix::invert(parent_world)?;
    let local = multiply(&parent_inverse, world);
    let (a, b, c, d) = (local[0], local[1], local[3], local[4]);
    let sx: f64 = if bool_truthy(&node.flip_x) { -1.0 } else { 1.0 };
    let sy = if a * d - b * c < 0.0 { -sx } else { sx };
    let mut rotation = (atan2(sy * c, sx * a) * 180.0) / std::f64::consts::PI;
    if rotation.abs() < 1e-9 {
        rotation = 0.0;
    }
    let placement = Placement {
        rotation,
        flip_x: sx < 0.0,
        flip_y: sy < 0.0,
        ..Placement::of(node)
    };
    let origin = placement.local_matrix(0.0, 0.0);
    Some(LocalTransform {
        rotation,
        flip_x: sx < 0.0,
        flip_y: sy < 0.0,
        x: local[2] - origin[2],
        y: local[5] - origin[5],
    })
}

// --- Graph readers of `coordinate.ts` (slice S2) ---------------------------------------------

use std::collections::{HashMap, HashSet};

use super::{Graph, Layers, kind_of, truthy_id};
use crate::matrix::{IDENTITY, invert, map_point};
use crate::types::{JsString, Rect, Vector};

/// A canvas box (`Rect`), with its fields in the order `coordinate.ts` builds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<&Rect> for Bounds {
    fn from(r: &Rect) -> Self {
        Bounds {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

/// `Math.min(a, b)`: NaN wins, and -0 is below 0.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// `Math.max(a, b)`: NaN wins, and 0 is above -0.
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

/// The depth past which `world_matrix_in` looks for a cycle in a set.
const SHORT_CHAIN: usize = 32;

/// `getWorldMatrix(node, graph)` (coordinate.ts:7) over a node table; a parent cycle ends the walk.
pub fn world_matrix_in(nodes: &Layers, node: &SceneNode) -> Mat3 {
    let mut chain: Vec<&SceneNode> = Vec::new();
    // Searched along the chain while it is short, as most are; a long one in a set, or a walk
    // costs the square of its depth and a file of nested groups the cube.
    let mut long: HashSet<Option<&JsString>> = HashSet::new();
    let mut current = Some(node);
    while let Some(n) = current {
        let id = n.id.value();
        let seen = if chain.len() < SHORT_CHAIN {
            chain.iter().any(|n| n.id.value() == id)
        } else {
            if long.is_empty() {
                long.extend(chain.iter().map(|n| n.id.value()));
            }
            !long.insert(id)
        };
        if seen {
            break;
        }
        chain.push(n);
        let Some(parent) = truthy_id(&n.parent_id) else {
            break;
        };
        current = nodes.get(parent);
    }
    chain
        .iter()
        .rev()
        .fold(IDENTITY, |m, n| multiply(&m, &node_local_matrix(n)))
}

/// `boundsOfPoints(points)` (coordinate.ts:33).
pub fn bounds_of_points(points: &[(f64, f64)]) -> Bounds {
    if points.is_empty() {
        return Bounds {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    }
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(x, y) in points {
        min_x = js_min(min_x, x);
        min_y = js_min(min_y, y);
        max_x = js_max(max_x, x);
        max_y = js_max(max_y, y);
    }
    Bounds {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    }
}

/// `cornersOf(node)` mapped through `m` (coordinate.ts:47).
fn mapped_corners(m: &Mat3, width: f64, height: f64) -> [(f64, f64); 4] {
    [
        map_point(m, 0.0, 0.0),
        map_point(m, width, 0.0),
        map_point(m, width, height),
        map_point(m, 0.0, height),
    ]
}

/// `getAxisAlignedBoundsAt(node, world)` (coordinate.ts:58).
pub fn axis_aligned_bounds_at(node: &SceneNode, world: &Mat3) -> Bounds {
    bounds_of_points(&mapped_corners(world, num(&node.width), num(&node.height)))
}

/// `getNodeRotationOrigin(node)` (coordinate.ts:169).
pub fn node_rotation_origin(node: &SceneNode) -> Vector {
    if kind_of(node) == "LINE" {
        Vector { x: 0.0, y: 0.0 }
    } else {
        Vector {
            x: num(&node.width) / 2.0,
            y: num(&node.height) / 2.0,
        }
    }
}

/// `getNodeWorldBounds(node)` (coordinate.ts:196).
pub fn node_world_bounds(node: &SceneNode) -> Bounds {
    axis_aligned_bounds_at(node, &node_local_matrix(node))
}

/// [`node_world_bounds`] of an unturned layer at `bounds`, which rounds its size as the corners do.
pub fn placed_bounds(bounds: &Bounds) -> Bounds {
    let world = [1.0, 0.0, bounds.x, 0.0, 1.0, bounds.y, 0.0, 0.0, 1.0];
    bounds_of_points(&mapped_corners(&world, bounds.width, bounds.height))
}

/// What `getAbsolutePositionFull` returns (coordinate.ts:110).
pub struct PositionFull {
    pub x: f64,
    pub y: f64,
    pub bound_x: f64,
    pub bound_y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub center_x: f64,
    pub center_y: f64,
}

/// The eight handles of `getWorldHandles`, in the order it returns them: nw, n, ne, e, se, s, sw, w.
pub type Handles = [(f64, f64); 8];

/// `getAbsoluteRotation` from a world matrix (coordinate.ts:99).
pub fn rotation_of(matrix: &Mat3) -> f64 {
    let deg = (atan2(matrix[1], matrix[0]) * 180.0) / std::f64::consts::PI;
    (deg + 360.0) % 360.0
}

impl Graph {
    /// `getWorldMatrix(node, graph)` (coordinate.ts:7).
    pub fn world_matrix_of(&self, node: &SceneNode) -> Mat3 {
        world_matrix_in(&self.nodes, node)
    }

    /// `getAxisAlignedWorldBounds(node, graph)` (coordinate.ts:50).
    pub fn axis_aligned_world_bounds(&self, node: &SceneNode) -> Bounds {
        axis_aligned_bounds_at(node, &self.world_matrix_of(node))
    }

    /// `getParentWorldMatrix(graph.getNode(parent), graph)` (coordinate.ts:63).
    pub fn parent_world_matrix_of(&self, parent: Option<&JsString>) -> Mat3 {
        match parent.and_then(|id| self.nodes.get(id)) {
            Some(node) if node.id.value() != Some(&self.root_id) => self.world_matrix_of(node),
            _ => IDENTITY,
        }
    }

    /// `getAxisAlignedBoundsInParent(nodes, parentId, graph)` (coordinate.ts:77).
    pub fn axis_aligned_bounds_in_parent(&self, nodes: &[&SceneNode], parent: &JsString) -> Bounds {
        let to_parent = invert(&self.parent_world_matrix_of(Some(parent))).unwrap_or(IDENTITY);
        let points: Vec<(f64, f64)> = nodes
            .iter()
            .flat_map(|node| {
                let m = multiply(&to_parent, &self.world_matrix_of(node));
                mapped_corners(&m, num(&node.width), num(&node.height))
            })
            .collect();
        bounds_of_points(&points)
    }

    /// `getAbsolutePosition(node, graph)` of `coordinate.ts:90`, which caches nothing.
    pub fn absolute_position_of(&self, node: &SceneNode) -> (f64, f64) {
        map_point(&self.world_matrix_of(node), 0.0, 0.0)
    }

    /// `getAbsoluteRotation(node, graph)` (coordinate.ts:99).
    pub fn absolute_rotation(&self, node: &SceneNode) -> f64 {
        rotation_of(&self.world_matrix_of(node))
    }

    /// `getAbsolutePositionFull(node, graph)` (coordinate.ts:110).
    pub fn absolute_position_full(&self, node: &SceneNode) -> PositionFull {
        let m = self.world_matrix_of(node);
        let (w, h) = (num(&node.width), num(&node.height));
        let (x, y) = map_point(&m, 0.0, 0.0);
        let [(x1, y1), (x2, y2), (x3, y3), (x4, y4)] = mapped_corners(&m, w, h);
        let min4 = |a, b, c, d| js_min(js_min(js_min(a, b), c), d);
        let max4 = |a, b, c, d| js_max(js_max(js_max(a, b), c), d);
        let (min_x, max_x) = (min4(x1, x2, x3, x4), max4(x1, x2, x3, x4));
        let (min_y, max_y) = (min4(y1, y2, y3, y4), max4(y1, y2, y3, y4));
        let mut angle = atan2(m[3], m[0]);
        if m[0] * m[4] - m[1] * m[3] < 0.0 {
            angle = -angle;
        }
        let (center_x, center_y) = map_point(&m, w / 2.0, h / 2.0);
        PositionFull {
            x,
            y,
            bound_x: min_x,
            bound_y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
            rotation: angle * (180.0 / std::f64::consts::PI),
            center_x,
            center_y,
        }
    }

    /// `getWorldHandles(node, graph, localRect)` (coordinate.ts:207).
    pub fn world_handles(&self, node: &SceneNode, local: Option<&Bounds>) -> Handles {
        let m = self.world_matrix_of(node);
        let x0 = local.map_or(0.0, |r| r.x);
        let y0 = local.map_or(0.0, |r| r.y);
        let w = local.map_or_else(|| num(&node.width), |r| r.width);
        let h = local.map_or_else(|| num(&node.height), |r| r.height);
        let (mx, my) = (x0 + w / 2.0, y0 + h / 2.0);
        let (x1, y1) = (x0 + w, y0 + h);
        [
            (x0, y0),
            (mx, y0),
            (x1, y0),
            (x1, my),
            (x1, y1),
            (mx, y1),
            (x0, y1),
            (x0, my),
        ]
        .map(|(x, y)| map_point(&m, x, y))
    }

    /// `getParentToContainerMatrix(node, graph)` (coordinate.ts:290).
    pub fn parent_to_container_matrix(&self, node: &SceneNode) -> Mat3 {
        let mut matrix = IDENTITY;
        let mut parent = truthy_id(&node.parent_id).and_then(|id| self.nodes.get(id));
        while let Some(p) = parent {
            if !matches!(kind_of(p), "GROUP" | "BOOLEAN_OPERATION") {
                break;
            }
            matrix = multiply(&node_local_matrix(p), &matrix);
            parent = truthy_id(&p.parent_id).and_then(|id| self.nodes.get(id));
        }
        matrix
    }

    /// The node table and the position cache, split so a walk can read nodes while it caches.
    pub(super) fn spatial(&mut self) -> Spatial<'_> {
        Spatial {
            nodes: &self.nodes,
            cache: &mut self.abs_pos_cache,
        }
    }
}

/// A read of the graph that may fill the absolute-position cache, as `graph.getAbsolutePosition`
/// does while hit-testing.
pub(super) struct Spatial<'a> {
    pub nodes: &'a Layers,
    cache: &'a mut HashMap<JsString, (f64, f64)>,
}

impl<'a> Spatial<'a> {
    pub fn node(&self, id: &JsString) -> Option<&'a SceneNode> {
        self.nodes.get(id)
    }

    pub fn world_matrix(&self, node: &SceneNode) -> Mat3 {
        world_matrix_in(self.nodes, node)
    }

    /// `graph.getAbsolutePosition(id)` (graph.ts:441); a cached position outlives its node.
    pub fn absolute_position(&mut self, id: &JsString) -> (f64, f64) {
        if let Some(cached) = self.cache.get(id) {
            return *cached;
        }
        let Some(node) = self.nodes.get(id) else {
            return (0.0, 0.0);
        };
        let position = map_point(&world_matrix_in(self.nodes, node), 0.0, 0.0);
        self.cache.insert(id.clone(), position);
        position
    }
}
