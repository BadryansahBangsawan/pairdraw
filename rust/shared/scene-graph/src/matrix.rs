//! Row-major 3x3 matrices (`matrix.ts`); the node transforms built on them are in `scene::coordinate`.

use ferrigura_jsmath::node::{cos, sin};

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
