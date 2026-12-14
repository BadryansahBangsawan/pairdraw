//! `canvas/shapes.ts`: a layer's outline as Skia draws it fastest, and the smoothed box Figma
//! rounds.

use ferrigura_jsmath::node::{sin, tan};
use scene_graph::scene::coordinate::js_max;
use scene_graph::scene::values::num;
use scene_graph::types::SceneNode;
use skia_safe::{Canvas, ClipOp, Paint, Path, PathBuilder, RRect, Rect, Vector};

/// A layer's outline: its box, its rounded box, its oval, or paths.
pub enum NodeOutline {
    Rect(Rect),
    RRect(RRect),
    Oval(Rect),
    Paths(Vec<Path>),
}

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `nodeHasRadius(node)` (`shapes.ts:13`).
pub fn node_has_radius(node: &SceneNode) -> bool {
    num(&node.corner_radius) > 0.0
        || (bool_field(&node.independent_corners)
            && (num(&node.top_left_radius) > 0.0
                || num(&node.top_right_radius) > 0.0
                || num(&node.bottom_right_radius) > 0.0
                || num(&node.bottom_left_radius) > 0.0))
}

/// `nodeHasSmoothCorners(node)` (`shapes.ts:24`).
pub fn node_has_smooth_corners(node: &SceneNode) -> bool {
    let smoothing = num(&node.corner_smoothing);
    if smoothing.is_nan() || smoothing <= 0.0 {
        return false;
    }
    if bool_field(&node.independent_corners) {
        return num(&node.top_left_radius) > 0.0
            || num(&node.top_right_radius) > 0.0
            || num(&node.bottom_right_radius) > 0.0
            || num(&node.bottom_left_radius) > 0.0;
    }
    num(&node.corner_radius) > 0.0
}

fn bool_field(field: &scene_graph::types::Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

/// `makeSmoothRRectPath(r, node, spread)` (`shapes.ts:37`).
pub fn make_smooth_rrect_path(node: &SceneNode, spread: f64) -> Path {
    let mut path = PathBuilder::new();
    let left = 0.0 - spread;
    let top = 0.0 - spread;
    let right = num(&node.width) + spread;
    let bottom = num(&node.height) + spread;
    let width = right - left;
    let height = bottom - top;
    if width <= 0.0 || height <= 0.0 {
        let rect = Rect::new(
            left as f32,
            top as f32,
            js_max(left, right) as f32,
            js_max(top, bottom) as f32,
        );
        path.add_rect(rect, None, None);
        return path.detach();
    }
    let box_ = SmoothRectBox {
        left,
        top,
        right,
        bottom,
    };
    if !trace_smooth_rect(&mut path, node, &box_, spread) {
        path.add_rect(
            Rect::new(left as f32, top as f32, right as f32, bottom as f32),
            None,
            None,
        );
    }
    path.detach()
}

/// `makeRRect(r, node)` (`shapes.ts:210`).
pub fn make_rrect(node: &SceneNode) -> RRect {
    make_rrect_with_spread(node, 0.0)
}

/// `makeRRectWithSpread(r, node, spread)` (`shapes.ts:234`).
pub fn make_rrect_with_spread(node: &SceneNode, spread: f64) -> RRect {
    let radius = |value: f64| js_max(0.0, value + spread);
    let rect = Rect::new(
        (0.0 - spread) as f32,
        (0.0 - spread) as f32,
        (num(&node.width) + spread) as f32,
        (num(&node.height) + spread) as f32,
    );
    if bool_field(&node.independent_corners) {
        let radii = [
            Vector::new(
                radius(num(&node.top_left_radius)) as f32,
                radius(num(&node.top_left_radius)) as f32,
            ),
            Vector::new(
                radius(num(&node.top_right_radius)) as f32,
                radius(num(&node.top_right_radius)) as f32,
            ),
            Vector::new(
                radius(num(&node.bottom_right_radius)) as f32,
                radius(num(&node.bottom_right_radius)) as f32,
            ),
            Vector::new(
                radius(num(&node.bottom_left_radius)) as f32,
                radius(num(&node.bottom_left_radius)) as f32,
            ),
        ];
        return RRect::new_rect_radii(rect, &radii);
    }
    let corner = radius(num(&node.corner_radius)) as f32;
    RRect::new_rect_xy(rect, corner, corner)
}

/// The outline a layer fills and clips to, grown by `spread` (`shapes.ts:102`): saved fill
/// geometry first, as Figma gave it, then an arc, a polygon, star, or shape with text, a vector's
/// paths, and a box with its corners. Boxes and ovals grow as boxes and ovals.
///
/// R3 fills in the geometry branches: a vector's paths (`getVectorPaths`), saved fill geometry
/// (`getFillGeometry`), arcs (`makeArcPath`) and polygons (`makePolygonPath`).
pub fn node_outline(node: &SceneNode, spread: f64) -> NodeOutline {
    // `0 - spread` rather than `-spread`: a spread of 0 must not put -0 into flattened geometry.
    let rect = Rect::new(
        (0.0 - spread) as f32,
        (0.0 - spread) as f32,
        (num(&node.width) + spread) as f32,
        (num(&node.height) + spread) as f32,
    );
    match kind_of(node) {
        "VECTOR" | "ELLIPSE" | "POLYGON" | "STAR" | "SHAPE_WITH_TEXT" => {
            if kind_of(node) == "ELLIPSE" {
                return NodeOutline::Oval(rect);
            }
            NodeOutline::Paths(Vec::new())
        }
        _ => {
            if node_has_smooth_corners(node) {
                return NodeOutline::Paths(vec![make_smooth_rrect_path(node, spread)]);
            }
            if node_has_radius(node) {
                return NodeOutline::RRect(make_rrect_with_spread(node, spread));
            }
            NodeOutline::Rect(rect)
        }
    }
}

/// `drawOutline(canvas, outline, paint)` (`shapes.ts:144`).
pub fn draw_outline(canvas: &Canvas, outline: &NodeOutline, paint: &Paint) {
    match outline {
        NodeOutline::Rect(rect) => {
            canvas.draw_rect(rect, paint);
        }
        NodeOutline::RRect(rrect) => {
            canvas.draw_rrect(rrect, paint);
        }
        NodeOutline::Oval(rect) => {
            canvas.draw_oval(rect, paint);
        }
        NodeOutline::Paths(paths) => {
            for path in paths {
                canvas.draw_path(path, paint);
            }
        }
    }
}

/// `outlineToPath(r, outline)` (`shapes.ts:161`): `outline` as one path the caller owns.
fn outline_to_path(outline: &NodeOutline) -> Path {
    if let NodeOutline::Paths(paths) = outline
        && paths.len() == 1
    {
        return paths[0].clone();
    }
    let mut path = PathBuilder::new();
    match outline {
        NodeOutline::Rect(rect) => {
            path.add_rect(rect, None, None);
        }
        NodeOutline::RRect(rrect) => {
            path.add_rrect(rrect, None, None);
        }
        NodeOutline::Oval(rect) => {
            path.add_oval(rect, None, None);
        }
        NodeOutline::Paths(paths) => {
            for source in paths {
                path.add_path(source, None);
            }
        }
    }
    path.detach()
}

/// `clipNodeShape(r, canvas, node)` (`shapes.ts:262`).
pub fn clip_node_shape(canvas: &Canvas, node: &SceneNode) {
    let outline = node_outline(node, 0.0);
    match &outline {
        NodeOutline::Rect(rect) => {
            canvas.clip_rect(rect, ClipOp::Intersect, true);
        }
        NodeOutline::RRect(rrect) => {
            canvas.clip_rrect(rrect, ClipOp::Intersect, true);
        }
        NodeOutline::Paths(paths) if paths.len() == 1 => {
            canvas.clip_path(&paths[0], ClipOp::Intersect, true);
        }
        _ => {
            let path = outline_to_path(&outline);
            canvas.clip_path(&path, ClipOp::Intersect, true);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// `paths/smooth-corners.ts`

/// Where a smoothed rectangle is traced: `paths/smooth-corners.ts`'s `SmoothCornerSink`, for the
/// `PathBuilder` the fill and clip paths are built in.
pub struct SmoothRectBox {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// One corner's clipped radius and the budget its smoothing may spend.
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

/// The four corners in the order `smoothCornerRadii` sorts and indexes them.
#[derive(Clone, Copy)]
struct SmoothCorners {
    top_left: SmoothCorner,
    top_right: SmoothCorner,
    bottom_right: SmoothCorner,
    bottom_left: SmoothCorner,
}

fn degrees_to_radians(degrees: f64) -> f64 {
    (degrees * std::f64::consts::PI) / 180.0
}

/// `smoothCornerRadii(node, width, height, spread)` (`smooth-corners.ts:52`).
fn smooth_corner_radii(node: &SceneNode, width: f64, height: f64, spread: f64) -> SmoothCorners {
    let radius = |value: f64| js_max(0.0, value + spread);
    let mut radii = if bool_field(&node.independent_corners) {
        [
            radius(num(&node.top_left_radius)),
            radius(num(&node.top_right_radius)),
            radius(num(&node.bottom_right_radius)),
            radius(num(&node.bottom_left_radius)),
        ]
    } else {
        let corner = radius(num(&node.corner_radius));
        [corner, corner, corner, corner]
    };

    if radii[0] == radii[1] && radii[1] == radii[2] && radii[2] == radii[3] {
        let budget = width.min(height) / 2.0;
        let clamped = radii[0].min(budget);
        let corner = SmoothCorner {
            radius: clamped,
            budget,
        };
        return SmoothCorners {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        };
    }

    let mut budgets = [-1.0; 4];
    // `adjacentByCorner`: each corner with its two neighbours and the side they share.
    let adjacent: [[(usize, f64); 2]; 4] = [
        [(1, width), (3, height)],
        [(0, width), (2, height)],
        [(3, width), (1, height)],
        [(2, width), (0, height)],
    ];
    let mut order = [0, 1, 2, 3];
    // `sort((a, b) => radii[b] - radii[a])`: the largest radius first, ties in corner order.
    order.sort_by(|a, b| {
        let diff = radii[*b] - radii[*a];
        if diff.is_nan() {
            std::cmp::Ordering::Equal
        } else {
            diff.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        }
    });
    for corner in order {
        let corner_radius = radii[corner];
        let mut budget = f64::INFINITY;
        for (neighbour, side_length) in adjacent[corner] {
            let adjacent_radius = radii[neighbour];
            let candidate = if corner_radius == 0.0 && adjacent_radius == 0.0 {
                0.0
            } else if budgets[neighbour] >= 0.0 {
                side_length - budgets[neighbour]
            } else {
                (corner_radius / (corner_radius + adjacent_radius)) * side_length
            };
            budget = budget.min(candidate);
        }
        budgets[corner] = budget;
        radii[corner] = corner_radius.min(budget);
    }

    SmoothCorners {
        top_left: SmoothCorner {
            radius: radii[0],
            budget: budgets[0],
        },
        top_right: SmoothCorner {
            radius: radii[1],
            budget: budgets[1],
        },
        bottom_right: SmoothCorner {
            radius: radii[2],
            budget: budgets[2],
        },
        bottom_left: SmoothCorner {
            radius: radii[3],
            budget: budgets[3],
        },
    }
}

/// `smoothCornerPathParams(corner, smoothing)` (`smooth-corners.ts:144`).
fn smooth_corner_path_params(corner: SmoothCorner, smoothing: f64) -> SmoothCornerPathParams {
    let mut corner_smoothing = smoothing;
    let mut p = (1.0 + corner_smoothing) * corner.radius;
    if corner.radius > 0.0 {
        let max_smoothing = corner.budget / corner.radius - 1.0;
        corner_smoothing = corner_smoothing.min(max_smoothing);
        p = p.min(corner.budget);
    }

    let arc_measure = 90.0 * (1.0 - corner_smoothing);
    let arc_section_length =
        sin(degrees_to_radians(arc_measure / 2.0)) * corner.radius * 2.0_f64.sqrt();
    let angle_alpha = (90.0 - arc_measure) / 2.0;
    let p3_to_p4_distance = corner.radius * tan(degrees_to_radians(angle_alpha / 2.0));
    let angle_beta = 45.0 * corner_smoothing;
    let c = p3_to_p4_distance * ferrigura_jsmath::node::cos(degrees_to_radians(angle_beta));
    let d = c * tan(degrees_to_radians(angle_beta));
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

/// `arcToRotated(radius, radius, 0, true, false, x, y)` of the smooth-corner sink.
fn arc_to_rotated(builder: &mut PathBuilder, radius: f64, x: f64, y: f64) {
    builder.arc_to_radius(
        Vector::new(radius as f32, radius as f32),
        0.0,
        skia_safe::path_builder::ArcSize::Small,
        skia_safe::path_types::PathDirection::CW,
        Vector::new(x as f32, y as f32),
    );
}

fn draw_top_right_smooth_corner(
    builder: &mut PathBuilder,
    corner: SmoothCornerPathParams,
    x: f64,
    y: f64,
) {
    if corner.radius == 0.0 {
        builder.line_to(Vector::new((x + corner.p) as f32, y as f32));
        return;
    }
    builder.cubic_to(
        Vector::new((x + corner.a) as f32, y as f32),
        Vector::new((x + corner.a + corner.b) as f32, y as f32),
        Vector::new(
            (x + corner.a + corner.b + corner.c) as f32,
            (y + corner.d) as f32,
        ),
    );
    arc_to_rotated(
        builder,
        corner.radius,
        x + corner.p - corner.d,
        y + corner.p - corner.a - corner.b - corner.c,
    );
    builder.cubic_to(
        Vector::new(
            (x + corner.p) as f32,
            (y + corner.p - corner.a - corner.b) as f32,
        ),
        Vector::new((x + corner.p) as f32, (y + corner.p - corner.a) as f32),
        Vector::new((x + corner.p) as f32, (y + corner.p) as f32),
    );
}

fn draw_bottom_right_smooth_corner(
    builder: &mut PathBuilder,
    corner: SmoothCornerPathParams,
    x: f64,
    y: f64,
) {
    if corner.radius == 0.0 {
        builder.line_to(Vector::new(x as f32, (y + corner.p) as f32));
        return;
    }
    builder.cubic_to(
        Vector::new(x as f32, (y + corner.a) as f32),
        Vector::new(x as f32, (y + corner.a + corner.b) as f32),
        Vector::new(
            (x - corner.d) as f32,
            (y + corner.a + corner.b + corner.c) as f32,
        ),
    );
    arc_to_rotated(
        builder,
        corner.radius,
        x - corner.p + corner.a + corner.b + corner.c,
        y + corner.p - corner.d,
    );
    builder.cubic_to(
        Vector::new(
            (x - corner.p + corner.a + corner.b) as f32,
            (y + corner.p) as f32,
        ),
        Vector::new((x - corner.p + corner.a) as f32, (y + corner.p) as f32),
        Vector::new((x - corner.p) as f32, (y + corner.p) as f32),
    );
}

fn draw_bottom_left_smooth_corner(
    builder: &mut PathBuilder,
    corner: SmoothCornerPathParams,
    x: f64,
    y: f64,
) {
    if corner.radius == 0.0 {
        builder.line_to(Vector::new((x - corner.p) as f32, y as f32));
        return;
    }
    builder.cubic_to(
        Vector::new((x - corner.a) as f32, y as f32),
        Vector::new((x - corner.a - corner.b) as f32, y as f32),
        Vector::new(
            (x - corner.a - corner.b - corner.c) as f32,
            (y - corner.d) as f32,
        ),
    );
    arc_to_rotated(
        builder,
        corner.radius,
        x - corner.p + corner.d,
        y - corner.p + corner.a + corner.b + corner.c,
    );
    builder.cubic_to(
        Vector::new(
            (x - corner.p) as f32,
            (y - corner.p + corner.a + corner.b) as f32,
        ),
        Vector::new((x - corner.p) as f32, (y - corner.p + corner.a) as f32),
        Vector::new((x - corner.p) as f32, (y - corner.p) as f32),
    );
}

fn draw_top_left_smooth_corner(
    builder: &mut PathBuilder,
    corner: SmoothCornerPathParams,
    x: f64,
    y: f64,
) {
    if corner.radius == 0.0 {
        builder.line_to(Vector::new(x as f32, (y - corner.p) as f32));
        return;
    }
    builder.cubic_to(
        Vector::new(x as f32, (y - corner.a) as f32),
        Vector::new(x as f32, (y - corner.a - corner.b) as f32),
        Vector::new(
            (x + corner.d) as f32,
            (y - corner.a - corner.b - corner.c) as f32,
        ),
    );
    arc_to_rotated(
        builder,
        corner.radius,
        x + corner.p - corner.a - corner.b - corner.c,
        y - corner.p + corner.d,
    );
    builder.cubic_to(
        Vector::new(
            (x + corner.p - corner.a - corner.b) as f32,
            (y - corner.p) as f32,
        ),
        Vector::new((x + corner.p - corner.a) as f32, (y - corner.p) as f32),
        Vector::new((x + corner.p) as f32, (y - corner.p) as f32),
    );
}

/// `traceSmoothRect(path, node, box, spread)` (`smooth-corners.ts:325`): a rectangle with smoothed
/// corners, traced into `path` as Figma rounds them. False, with nothing traced, when no corner is
/// rounded, so the caller can draw a plain rectangle.
pub fn trace_smooth_rect(
    builder: &mut PathBuilder,
    node: &SceneNode,
    box_: &SmoothRectBox,
    spread: f64,
) -> bool {
    let smoothing = num(&node.corner_smoothing).clamp(0.0, 1.0);
    let corners = smooth_corner_radii(node, box_.right - box_.left, box_.bottom - box_.top, spread);
    let top_left = smooth_corner_path_params(corners.top_left, smoothing);
    let top_right = smooth_corner_path_params(corners.top_right, smoothing);
    let bottom_right = smooth_corner_path_params(corners.bottom_right, smoothing);
    let bottom_left = smooth_corner_path_params(corners.bottom_left, smoothing);

    if top_left.radius == 0.0
        && top_right.radius == 0.0
        && bottom_right.radius == 0.0
        && bottom_left.radius == 0.0
    {
        return false;
    }

    builder.move_to(Vector::new(
        (box_.right - top_right.p) as f32,
        box_.top as f32,
    ));
    draw_top_right_smooth_corner(builder, top_right, box_.right - top_right.p, box_.top);
    builder.line_to(Vector::new(
        box_.right as f32,
        (box_.bottom - bottom_right.p) as f32,
    ));
    draw_bottom_right_smooth_corner(
        builder,
        bottom_right,
        box_.right,
        box_.bottom - bottom_right.p,
    );
    builder.line_to(Vector::new(
        (box_.left + bottom_left.p) as f32,
        box_.bottom as f32,
    ));
    draw_bottom_left_smooth_corner(builder, bottom_left, box_.left + bottom_left.p, box_.bottom);
    builder.line_to(Vector::new(
        box_.left as f32,
        (box_.top + top_left.p) as f32,
    ));
    draw_top_left_smooth_corner(builder, top_left, box_.left, box_.top + top_left.p);
    builder.close();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::defaults::create_default_node;
    use scene_graph::types::{Field, JsString, NodePatch};

    fn node_with(radius: f64, smoothing: f64) -> SceneNode {
        let mut node =
            create_default_node(JsString::from("0:3"), "RECTANGLE", &NodePatch::default())
                .expect("a default rectangle");
        node.width = Field::Value(120.0);
        node.height = Field::Value(80.0);
        node.corner_radius = Field::Value(radius);
        node.corner_smoothing = Field::Value(smoothing);
        node
    }

    #[test]
    fn a_box_without_corners_is_a_rect() {
        let node = node_with(0.0, 0.6);
        assert!(!node_has_radius(&node));
        assert!(!node_has_smooth_corners(&node));
        assert!(matches!(node_outline(&node, 0.0), NodeOutline::Rect(_)));
    }

    #[test]
    fn a_rounded_box_without_smoothing_is_an_rrect() {
        let node = node_with(12.0, 0.0);
        assert!(node_has_radius(&node));
        assert!(!node_has_smooth_corners(&node));
        assert!(matches!(node_outline(&node, 0.0), NodeOutline::RRect(_)));
    }

    #[test]
    fn a_smoothed_box_is_a_path() {
        let node = node_with(12.0, 0.6);
        assert!(node_has_smooth_corners(&node));
        let NodeOutline::Paths(paths) = node_outline(&node, 0.0) else {
            panic!("a smoothed box traces a path");
        };
        assert_eq!(paths.len(), 1);
        assert!(paths[0].count_points() > 4, "the corners are curves");
    }

    #[test]
    fn spread_grows_a_rounded_box_and_its_corners() {
        let node = node_with(12.0, 0.0);
        let base = make_rrect_with_spread(&node, 0.0);
        let grown = make_rrect_with_spread(&node, 3.0);
        assert_eq!(grown.rect().width(), base.rect().width() + 6.0);
        assert_eq!(grown.radii_ref()[0].x, 15.0);
    }

    #[test]
    fn a_smooth_path_of_no_size_is_an_empty_rect() {
        let mut node = node_with(0.0, 0.0);
        node.width = scene_graph::types::Field::Value(0.0);
        let path = make_smooth_rrect_path(&node, 0.0);
        assert_eq!(path.count_points(), 4);
    }
}
