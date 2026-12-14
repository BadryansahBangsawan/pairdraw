//! Port of `packages/core/src/canvas/paths/smooth-corners.ts`.

/// What a rectangle's smoothed corners are drawn from (`SmoothRectNode`).
#[derive(Debug, Clone, Copy)]
pub struct SmoothRectNode {
    pub corner_radius: f64,
    pub corner_smoothing: f64,
    pub independent_corners: bool,
    pub top_left_radius: f64,
    pub top_right_radius: f64,
    pub bottom_right_radius: f64,
    pub bottom_left_radius: f64,
}

/// Bounding box for `trace_smooth_rect`.
#[derive(Debug, Clone, Copy)]
pub struct SmoothRectBox {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Where a smoothed rectangle is traced (`SmoothCornerSink`): a Skia `PathBuilder` or SVG writer.
pub trait SmoothCornerSink {
    fn move_to(&mut self, x: f64, y: f64);
    fn line_to(&mut self, x: f64, y: f64);
    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    #[expect(
        clippy::too_many_arguments,
        reason = "matches CanvasKit/SVG arcToRotated signature"
    )]
    fn arc_to_rotated(
        &mut self,
        rx: f64,
        ry: f64,
        x_axis_rotate: f64,
        use_small_arc: bool,
        is_ccw: bool,
        x: f64,
        y: f64,
    );
    fn close(&mut self);
}

#[derive(Clone, Copy)]
struct SmoothCorner {
    radius: f64,
    budget: f64,
}

#[derive(Clone, Copy)]
struct SmoothCornerPathParams {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    p: f64,
    radius: f64,
}

fn smooth_corner_radii(
    node: &SmoothRectNode,
    width: f64,
    height: f64,
    spread: f64,
) -> [SmoothCorner; 4] {
    let radius = |v: f64| (v + spread).max(0.0);
    let mut radii = if node.independent_corners {
        [
            radius(node.top_left_radius),
            radius(node.top_right_radius),
            radius(node.bottom_right_radius),
            radius(node.bottom_left_radius),
        ]
    } else {
        let r = radius(node.corner_radius);
        [r, r, r, r]
    };

    if radii[0] == radii[1] && radii[1] == radii[2] && radii[2] == radii[3] {
        let budget = width.min(height) / 2.0;
        let clamped = radii[0].min(budget);
        let c = SmoothCorner {
            radius: clamped,
            budget,
        };
        return [c, c, c, c];
    }

    let mut budgets = [-1.0_f64; 4];
    // Order: 0=topLeft, 1=topRight, 2=bottomRight, 3=bottomLeft
    let adjacent: [[(usize, f64); 2]; 4] = [
        [(1, width), (3, height)],
        [(0, width), (2, height)],
        [(3, width), (1, height)],
        [(2, width), (0, height)],
    ];

    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| radii[b].total_cmp(&radii[a]));

    for corner in order {
        let corner_radius = radii[corner];
        let mut budget = f64::INFINITY;
        for (adj, side_len) in adjacent[corner] {
            let adj_r = radii[adj];
            let cand = if corner_radius == 0.0 && adj_r == 0.0 {
                0.0
            } else if budgets[adj] >= 0.0 {
                side_len - budgets[adj]
            } else {
                (corner_radius / (corner_radius + adj_r)) * side_len
            };
            if cand < budget {
                budget = cand;
            }
        }
        budgets[corner] = budget;
        radii[corner] = corner_radius.min(budget);
    }

    [
        SmoothCorner {
            radius: radii[0],
            budget: budgets[0],
        },
        SmoothCorner {
            radius: radii[1],
            budget: budgets[1],
        },
        SmoothCorner {
            radius: radii[2],
            budget: budgets[2],
        },
        SmoothCorner {
            radius: radii[3],
            budget: budgets[3],
        },
    ]
}

fn degrees_to_radians(degrees: f64) -> f64 {
    (degrees * std::f64::consts::PI) / 180.0
}

fn smooth_corner_path_params(corner: SmoothCorner, smoothing: f64) -> SmoothCornerPathParams {
    let mut corner_smoothing = smoothing;
    let mut p = (1.0 + corner_smoothing) * corner.radius;
    if corner.radius > 0.0 {
        let max_smoothing = corner.budget / corner.radius - 1.0;
        corner_smoothing = corner_smoothing.min(max_smoothing);
        p = p.min(corner.budget);
    }

    let arc_measure = 90.0 * (1.0 - corner_smoothing);
    let arc_section_length = ferrigura_jsmath::node::sin(degrees_to_radians(arc_measure / 2.0))
        * corner.radius
        * std::f64::consts::SQRT_2;
    let angle_alpha = (90.0 - arc_measure) / 2.0;
    let p3_to_p4 =
        corner.radius * ferrigura_jsmath::node::tan(degrees_to_radians(angle_alpha / 2.0));
    let angle_beta = 45.0 * corner_smoothing;
    let c = p3_to_p4 * ferrigura_jsmath::node::cos(degrees_to_radians(angle_beta));
    let d = c * ferrigura_jsmath::node::tan(degrees_to_radians(angle_beta));
    let b = (p - arc_section_length - c - d) / 3.0;

    SmoothCornerPathParams {
        a: 2.0 * b,
        b,
        c,
        d,
        p,
        radius: corner.radius,
    }
}

fn draw_top_right(path: &mut impl SmoothCornerSink, c: SmoothCornerPathParams, x: f64, y: f64) {
    if c.radius == 0.0 {
        path.line_to(x + c.p, y);
        return;
    }
    path.cubic_to(x + c.a, y, x + c.a + c.b, y, x + c.a + c.b + c.c, y + c.d);
    path.arc_to_rotated(
        c.radius,
        c.radius,
        0.0,
        true,
        false,
        x + c.p - c.d,
        y + c.p - c.a - c.b - c.c,
    );
    path.cubic_to(
        x + c.p,
        y + c.p - c.a - c.b,
        x + c.p,
        y + c.p - c.a,
        x + c.p,
        y + c.p,
    );
}

fn draw_bottom_right(path: &mut impl SmoothCornerSink, c: SmoothCornerPathParams, x: f64, y: f64) {
    if c.radius == 0.0 {
        path.line_to(x, y + c.p);
        return;
    }
    path.cubic_to(x, y + c.a, x, y + c.a + c.b, x - c.d, y + c.a + c.b + c.c);
    path.arc_to_rotated(
        c.radius,
        c.radius,
        0.0,
        true,
        false,
        x - c.p + c.a + c.b + c.c,
        y + c.p - c.d,
    );
    path.cubic_to(
        x - c.p + c.a + c.b,
        y + c.p,
        x - c.p + c.a,
        y + c.p,
        x - c.p,
        y + c.p,
    );
}

fn draw_bottom_left(path: &mut impl SmoothCornerSink, c: SmoothCornerPathParams, x: f64, y: f64) {
    if c.radius == 0.0 {
        path.line_to(x - c.p, y);
        return;
    }
    path.cubic_to(x - c.a, y, x - c.a - c.b, y, x - c.a - c.b - c.c, y - c.d);
    path.arc_to_rotated(
        c.radius,
        c.radius,
        0.0,
        true,
        false,
        x - c.p + c.d,
        y - c.p + c.a + c.b + c.c,
    );
    path.cubic_to(
        x - c.p,
        y - c.p + c.a + c.b,
        x - c.p,
        y - c.p + c.a,
        x - c.p,
        y - c.p,
    );
}

fn draw_top_left(path: &mut impl SmoothCornerSink, c: SmoothCornerPathParams, x: f64, y: f64) {
    if c.radius == 0.0 {
        path.line_to(x, y - c.p);
        return;
    }
    path.cubic_to(x, y - c.a, x, y - c.a - c.b, x + c.d, y - c.a - c.b - c.c);
    path.arc_to_rotated(
        c.radius,
        c.radius,
        0.0,
        true,
        false,
        x + c.p - c.a - c.b - c.c,
        y - c.p + c.d,
    );
    path.cubic_to(
        x + c.p - c.a - c.b,
        y - c.p,
        x + c.p - c.a,
        y - c.p,
        x + c.p,
        y - c.p,
    );
}

/// `traceSmoothRect` (`paths/smooth-corners.ts:325`).
pub fn trace_smooth_rect(
    path: &mut impl SmoothCornerSink,
    node: &SmoothRectNode,
    box_: SmoothRectBox,
    spread: f64,
) -> bool {
    let SmoothRectBox {
        left,
        top,
        right,
        bottom,
    } = box_;
    let smoothing = node.corner_smoothing.clamp(0.0, 1.0);
    let corners = smooth_corner_radii(node, right - left, bottom - top, spread);
    let tl = smooth_corner_path_params(corners[0], smoothing);
    let tr = smooth_corner_path_params(corners[1], smoothing);
    let br = smooth_corner_path_params(corners[2], smoothing);
    let bl = smooth_corner_path_params(corners[3], smoothing);

    if tl.radius == 0.0 && tr.radius == 0.0 && br.radius == 0.0 && bl.radius == 0.0 {
        return false;
    }

    path.move_to(right - tr.p, top);
    draw_top_right(path, tr, right - tr.p, top);
    path.line_to(right, bottom - br.p);
    draw_bottom_right(path, br, right, bottom - br.p);
    path.line_to(left + bl.p, bottom);
    draw_bottom_left(path, bl, left + bl.p, bottom);
    path.line_to(left, top + tl.p);
    draw_top_left(path, tl, left, top + tl.p);
    path.close();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CountSink(usize);
    impl SmoothCornerSink for CountSink {
        fn move_to(&mut self, _: f64, _: f64) {
            self.0 += 1;
        }
        fn line_to(&mut self, _: f64, _: f64) {
            self.0 += 1;
        }
        fn cubic_to(&mut self, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {
            self.0 += 1;
        }
        fn arc_to_rotated(&mut self, _: f64, _: f64, _: f64, _: bool, _: bool, _: f64, _: f64) {
            self.0 += 1;
        }
        fn close(&mut self) {
            self.0 += 1;
        }
    }

    #[test]
    fn traces_smooth_rect() {
        let mut sink = CountSink(0);
        let node = SmoothRectNode {
            corner_radius: 12.0,
            corner_smoothing: 0.6,
            independent_corners: false,
            top_left_radius: 0.0,
            top_right_radius: 0.0,
            bottom_right_radius: 0.0,
            bottom_left_radius: 0.0,
        };
        assert!(trace_smooth_rect(
            &mut sink,
            &node,
            SmoothRectBox {
                left: 0.0,
                top: 0.0,
                right: 100.0,
                bottom: 50.0,
            },
            0.0,
        ));
        assert!(sink.0 > 10);
    }
}
