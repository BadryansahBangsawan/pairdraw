//! Rust port of the gradient transform math in `packages/scene-graph/src/gradient.ts`, shared by
//! every crate that needs it. A transform is `[m00, m01, m02, m10, m11, m12]`.

#![forbid(unsafe_code)]

/// A gradient transform, `[m00, m01, m02, m10, m11, m12]`.
pub type GradientTransform = [f64; 6];

/// The keys of a `GradientTransform` object, in the order of the array.
pub const KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];

/// `IDENTITY_GRADIENT_TRANSFORM`.
pub const IDENTITY: GradientTransform = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// How dark a new gradient's second stop is next to the fill colour, as in Figma.
pub const DEFAULT_GRADIENT_SHADE: f64 = 0.6;

/// A point, `(x, y)`.
pub type Point = (f64, f64);

/// `invertGradientTransform`: the inverse affine map; a singular one falls back to the identity.
pub fn invert_gradient_transform(t: GradientTransform) -> GradientTransform {
    let [a, b, e, c, d, f] = t;
    let det = a * d - b * c;
    if det.abs() < 1e-12 {
        return IDENTITY;
    }
    let m00 = d / det;
    let m01 = -b / det;
    let m10 = -c / det;
    let m11 = a / det;
    [
        m00,
        m01,
        -(m00 * e + m01 * f),
        m10,
        m11,
        -(m10 * e + m11 * f),
    ]
}

/// `applyGradientTransform`: a point through an affine map.
pub fn apply_gradient_transform(t: GradientTransform, (x, y): Point) -> Point {
    (t[0] * x + t[1] * y + t[2], t[3] * x + t[4] * y + t[5])
}

/// `gradientPoint`: where a point of gradient space falls in the layer's unit square.
pub fn gradient_point(t: GradientTransform, point: Point) -> Point {
    apply_gradient_transform(invert_gradient_transform(t), point)
}

/// `linearGradientTransformFromAxes`.
pub fn linear_gradient_transform_from_axes(
    start: Point,
    end: Point,
    across: Point,
) -> GradientTransform {
    invert_gradient_transform([
        end.0 - start.0,
        across.0,
        start.0 - across.0 / 2.0,
        end.1 - start.1,
        across.1,
        start.1 - across.1 / 2.0,
    ])
}

/// `linearGradientTransform`; `ratio` `None` is the default `height / width`.
pub fn linear_gradient_transform(
    start: Point,
    end: Point,
    width: f64,
    height: f64,
    ratio: Option<f64>,
) -> GradientTransform {
    let ratio = ratio.unwrap_or(height / width);
    let (ax, ay) = (end.0 - start.0, end.1 - start.1);
    let across = (
        (-ay * height * ratio) / width,
        (ax * width * ratio) / height,
    );
    linear_gradient_transform_from_axes(start, end, across)
}

/// `ellipticalGradientTransform`: from the centre and the ends of the two radii.
pub fn elliptical_gradient_transform(
    center: Point,
    radius_x: Point,
    radius_y: Point,
) -> GradientTransform {
    let (xx, xy) = (2.0 * (radius_x.0 - center.0), 2.0 * (radius_x.1 - center.1));
    let (yx, yy) = (2.0 * (radius_y.0 - center.0), 2.0 * (radius_y.1 - center.1));
    invert_gradient_transform([
        xx,
        yx,
        center.0 - (xx + yx) / 2.0,
        xy,
        yy,
        center.1 - (xy + yy) / 2.0,
    ])
}

/// `meshPointCount`.
pub fn mesh_point_count(columns: f64, rows: f64) -> f64 {
    (columns + 1.0) * (rows + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverts_and_applies() {
        let t = [2.0, 0.0, 1.0, 0.0, 4.0, 2.0];
        let inv = invert_gradient_transform(t);
        assert_eq!(inv[0], 0.5);
        assert!(inv[1] == 0.0 && inv[1].is_sign_negative());
        assert_eq!(inv[5], -0.5);
        assert_eq!(gradient_point(t, (1.0, 2.0)), (0.0, 0.0));
        assert_eq!(
            invert_gradient_transform([1.0, 2.0, 3.0, 2.0, 4.0, 5.0]),
            IDENTITY
        );
    }

    #[test]
    fn builds_transforms() {
        let linear = linear_gradient_transform((0.0, 0.5), (1.0, 0.5), 1.0, 1.0, None);
        assert_eq!(linear, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let radial = elliptical_gradient_transform((0.5, 0.5), (1.0, 0.5), (0.5, 1.0));
        assert_eq!(radial, IDENTITY);
        assert_eq!(mesh_point_count(2.0, 3.0), 12.0);
    }
}
