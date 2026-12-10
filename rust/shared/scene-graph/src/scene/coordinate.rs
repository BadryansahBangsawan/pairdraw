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
