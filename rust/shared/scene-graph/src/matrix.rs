//! Row-major 3x3 matrices (`matrix.ts`) and the node transforms built on them (`coordinate.ts`).

use ferrigura_jsmath::node::{atan2, cos, sin};

use crate::js::Js;
use crate::node::{Node, field, type_is};

pub type Mat3 = [f64; 9];

pub const IDENTITY: Mat3 = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

pub fn multiply(a: &Mat3, b: &Mat3) -> Mat3 {
    let cell = |row: usize, col: usize| {
        a[row * 3] * b[col] + a[row * 3 + 1] * b[3 + col] + a[row * 3 + 2] * b[6 + col]
    };
    [
        cell(0, 0),
        cell(0, 1),
        cell(0, 2),
        cell(1, 0),
        cell(1, 1),
        cell(1, 2),
        cell(2, 0),
        cell(2, 1),
        cell(2, 2),
    ]
}

pub fn rotated(radians: f64, px: f64, py: f64) -> Mat3 {
    let s = sin(radians);
    let c = cos(radians);
    [
        c,
        -s,
        s * py + (1.0 - c) * px,
        s,
        c,
        -s * px + (1.0 - c) * py,
        0.0,
        0.0,
        1.0,
    ]
}

pub fn scaled(sx: f64, sy: f64, px: f64, py: f64) -> Mat3 {
    [sx, 0.0, px - sx * px, 0.0, sy, py - sy * py, 0.0, 0.0, 1.0]
}

/// `Matrix.invert`: `None` for a zero or NaN determinant.
pub fn invert(m: &Mat3) -> Option<Mat3> {
    let det = m[0] * m[4] * m[8] + m[1] * m[5] * m[6] + m[2] * m[3] * m[7]
        - m[2] * m[4] * m[6]
        - m[1] * m[3] * m[8]
        - m[0] * m[5] * m[7];
    if det == 0.0 || det.is_nan() {
        return None;
    }
    Some([
        (m[4] * m[8] - m[5] * m[7]) / det,
        (m[2] * m[7] - m[1] * m[8]) / det,
        (m[1] * m[5] - m[2] * m[4]) / det,
        (m[5] * m[6] - m[3] * m[8]) / det,
        (m[0] * m[8] - m[2] * m[6]) / det,
        (m[2] * m[3] - m[0] * m[5]) / det,
        (m[3] * m[7] - m[4] * m[6]) / det,
        (m[1] * m[6] - m[0] * m[7]) / det,
        (m[0] * m[4] - m[1] * m[3]) / det,
    ])
}

/// `Matrix.mapPoints(matrix, [x, y])`.
pub fn map_point(m: &Mat3, x: f64, y: f64) -> (f64, f64) {
    let denom = m[6] * x + m[7] * y + m[8];
    (
        (m[0] * x + m[1] * y + m[2]) / denom,
        (m[3] * x + m[4] * y + m[5]) / denom,
    )
}

pub fn is_translation_only(m: &Mat3) -> bool {
    m[0] == 1.0 && m[1] == 0.0 && m[3] == 0.0 && m[4] == 1.0
}

/// What places a layer: the fields `getNodeLocalMatrix` reads.
pub struct Placement<'a> {
    pub node: &'a Node,
    pub rotation: Js,
    pub flip_x: Js,
    pub flip_y: Js,
}

impl<'a> Placement<'a> {
    pub fn of(node: &'a Node) -> Self {
        Placement {
            node,
            rotation: field(node, "rotation").clone(),
            flip_x: field(node, "flipX").clone(),
            flip_y: field(node, "flipY").clone(),
        }
    }

    /// `getNodeLocalMatrix(n, position)`. The translation is coerced here; every caller
    /// multiplies it, which coerces it in JavaScript too.
    pub fn local_matrix(&self, x: f64, y: f64) -> Mat3 {
        let mut matrix = [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0];
        let width = field(self.node, "width").to_number();
        let height = field(self.node, "height").to_number();
        let (flip_x, flip_y) = (self.flip_x.truthy(), self.flip_y.truthy());
        if flip_x || flip_y {
            let sx = if flip_x { -1.0 } else { 1.0 };
            let sy = if flip_y { -1.0 } else { 1.0 };
            matrix = multiply(&matrix, &scaled(sx, sy, width / 2.0, height / 2.0));
        }
        if self.rotation.truthy() {
            let (px, py) = if type_is(self.node, "LINE") {
                (0.0, 0.0)
            } else {
                (width / 2.0, height / 2.0)
            };
            let radians = (self.rotation.to_number() * std::f64::consts::PI) / 180.0;
            matrix = multiply(&matrix, &rotated(radians, px, py));
        }
        matrix
    }
}

/// `getNodeLocalMatrix(node)` at the node's own position.
pub fn node_local_matrix(node: &Node) -> Mat3 {
    Placement::of(node).local_matrix(field(node, "x").to_number(), field(node, "y").to_number())
}

/// The fields `localTransformFromWorld` returns.
pub struct LocalTransform {
    pub rotation: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub x: f64,
    pub y: f64,
}

/// `localTransformFromWorld(node, world, parentWorld)`.
pub fn local_transform_from_world(
    node: &Node,
    world: &Mat3,
    parent_world: &Mat3,
) -> Option<LocalTransform> {
    let parent_inverse = invert(parent_world)?;
    let local = multiply(&parent_inverse, world);
    let (a, b, c, d) = (local[0], local[1], local[3], local[4]);
    let sx: f64 = if field(node, "flipX").truthy() {
        -1.0
    } else {
        1.0
    };
    let sy = if a * d - b * c < 0.0 { -sx } else { sx };
    let mut rotation = (atan2(sy * c, sx * a) * 180.0) / std::f64::consts::PI;
    if rotation.abs() < 1e-9 {
        rotation = 0.0;
    }
    let placement = Placement {
        node,
        rotation: Js::Num(rotation),
        flip_x: Js::Bool(sx < 0.0),
        flip_y: Js::Bool(sy < 0.0),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invert_undoes_a_translation() {
        let m = [1.0, 0.0, 5.0, 0.0, 1.0, -3.0, 0.0, 0.0, 1.0];
        let inverse = invert(&m).unwrap_or(IDENTITY);
        assert_eq!(multiply(&m, &inverse), IDENTITY);
        assert!(invert(&[0.0; 9]).is_none());
        assert_eq!(map_point(&m, 1.0, 1.0), (6.0, -2.0));
    }
}
