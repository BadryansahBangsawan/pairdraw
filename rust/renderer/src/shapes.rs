//! `canvas/shapes.ts`: a layer's outline as Skia draws it fastest, and the smoothed box Figma
//! rounds.

use std::rc::Rc;

use scene_graph::scene::coordinate::js_max;
use scene_graph::scene::polygon::{OutlineCommand, polygon_outline};
use scene_graph::scene::values::num;
use scene_graph::types::{GeometryPath, SceneNode, ShapeWithTextType};
use skia_safe::path_builder::ArcSize;
use skia_safe::{
    Canvas, ClipOp, Paint, Path, PathBuilder, PathDirection, Point, RRect, Rect, Vector,
};

use crate::SkiaState;
use crate::paths::shape_with_text::shape_with_text_geometry;
use crate::paths::{geometry_blob_to_path, is_whole_arc, vector_network_to_path};
use crate::strokes::{StrokeOptions, make_stroked};

/// A layer's outline: its box, its rounded box, its oval, or paths. Paths the renderer caches are
/// shared, as `NodeOutline`'s borrowed ones are.
pub enum NodeOutline {
    Rect(Rect),
    RRect(RRect),
    Oval(Rect),
    Paths(Rc<Vec<Path>>),
}

/// The node's id as its path cache key.
pub(crate) fn node_key(node: &SceneNode) -> String {
    node.id
        .value()
        .and_then(|id| id.to_rust())
        .unwrap_or_default()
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

/// `makeSmoothRRectPath(r, node, spread)` (`shapes.ts:37`): the rectangle with Figma's smoothed
/// corners, traced by `shared/canvas-pure`'s `traceSmoothRect`.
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
    let box_ = canvas_pure::paths::SmoothRectBox {
        left,
        top,
        right,
        bottom,
    };
    let traced = canvas_pure::paths::trace_smooth_rect(
        &mut PathSink(&mut path),
        &smooth_node(node),
        box_,
        spread,
    );
    if !traced {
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

/// `pathWithSpread(r, path, spread)` (`shapes.ts:53`): `path` grown by `spread`, or shrunk when
/// it is negative, by a round-joined ring around it. Null when Skia cannot build the ring.
fn path_with_spread(path: &Path, spread: f64) -> Option<Path> {
    if spread == 0.0 {
        return Some(path.clone());
    }
    let ring = make_stroked(
        path,
        &StrokeOptions {
            width: (spread.abs() * 2.0) as f32,
            join: skia_safe::paint::Join::Round,
            ..StrokeOptions::default()
        },
    )?;
    skia_safe::op(
        path,
        &ring,
        if spread > 0.0 {
            skia_safe::PathOp::Union
        } else {
            skia_safe::PathOp::Difference
        },
    )
}

/// `pathsOutline(r, paths, spread, owned)` (`shapes.ts:67`): `paths` grown by `spread`.
fn paths_outline_cached(paths: Rc<Vec<Path>>, spread: f64) -> NodeOutline {
    if spread == 0.0 {
        return NodeOutline::Paths(paths);
    }
    let grown: Vec<Path> = paths
        .iter()
        .filter_map(|path| path_with_spread(path, spread))
        .collect();
    NodeOutline::Paths(Rc::new(grown))
}

/// `pathsOutline` over paths a call built: null entries, which it filters, are absent here.
fn paths_outline(paths: Vec<Path>, spread: f64) -> NodeOutline {
    paths_outline_cached(Rc::new(paths), spread)
}

/// The outline a layer fills and clips to, grown by `spread` (`shapes.ts:102`): saved fill
/// geometry first, as Figma gave it, then an arc, a polygon, star, or shape with text, a vector's
/// paths, and a box with its corners. Boxes and ovals grow as boxes and ovals; paths grow by a
/// round-joined ring.
pub fn node_outline(
    state: &mut SkiaState,
    node: &SceneNode,
    spread: f64,
) -> Result<NodeOutline, String> {
    // `0 - spread` rather than `-spread`: a spread of 0 must not put -0 into flattened geometry.
    let rect = Rect::new(
        (0.0 - spread) as f32,
        (0.0 - spread) as f32,
        (num(&node.width) + spread) as f32,
        (num(&node.height) + spread) as f32,
    );
    match kind_of(node) {
        "VECTOR" => {
            let paths = match get_fill_geometry(state, node) {
                Some(paths) => Some(paths),
                None => get_vector_paths(state, node)?,
            };
            Ok(match paths {
                Some(paths) => paths_outline_cached(paths, spread),
                None => NodeOutline::Paths(Rc::new(Vec::new())),
            })
        }
        "ELLIPSE" => {
            if let Some(geometry) = get_fill_geometry(state, node) {
                return Ok(paths_outline_cached(geometry, spread));
            }
            if node.arc_data.value().and_then(|arc| arc.as_ref()).is_some() {
                let paths = make_arc_path(node).into_iter().collect();
                return Ok(paths_outline(paths, spread));
            }
            Ok(NodeOutline::Oval(rect))
        }
        "POLYGON" | "STAR" | "SHAPE_WITH_TEXT" => {
            Ok(paths_outline(vec![make_polygon_path(node)], spread))
        }
        _ => {
            if node_has_smooth_corners(node) {
                return Ok(NodeOutline::Paths(Rc::new(vec![make_smooth_rrect_path(
                    node, spread,
                )])));
            }
            if node_has_radius(node) {
                return Ok(NodeOutline::RRect(make_rrect_with_spread(node, spread)));
            }
            Ok(NodeOutline::Rect(rect))
        }
    }
}

/// `withNodeOutline(r, node, use, spread)` (`shapes.ts:137`): runs `use` with the layer's outline
/// grown by `spread`. A Rust path frees itself, so the `finally` has nothing to do.
pub fn with_node_outline<T>(
    state: &mut SkiaState,
    node: &SceneNode,
    spread: f64,
    use_: impl FnOnce(&NodeOutline) -> T,
) -> Result<T, String> {
    let outline = node_outline(state, node, spread)?;
    Ok(use_(&outline))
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
            for path in paths.iter() {
                canvas.draw_path(path, paint);
            }
        }
    }
}

/// `makeNodeShapePath(r, node, spread)` (`shapes.ts:181`): the layer's outline grown by `spread`,
/// as one path the caller owns.
pub fn make_node_shape_path(
    state: &mut SkiaState,
    node: &SceneNode,
    spread: f64,
) -> Result<Path, String> {
    with_node_outline(state, node, spread, outline_to_path)
}

/// `outlinePath(r, commands)` (`shapes.ts:186`).
fn outline_path(commands: &[OutlineCommand]) -> Path {
    let mut builder = PathBuilder::new();
    for command in commands {
        match command {
            OutlineCommand::M(x, y) => {
                builder.move_to(Vector::new(*x as f32, *y as f32));
            }
            OutlineCommand::L(x, y) => {
                builder.line_to(Vector::new(*x as f32, *y as f32));
            }
            OutlineCommand::C(points) => {
                builder.cubic_to(
                    Vector::new(points[0] as f32, points[1] as f32),
                    Vector::new(points[2] as f32, points[3] as f32),
                    Vector::new(points[4] as f32, points[5] as f32),
                );
            }
            OutlineCommand::Z => {
                builder.close();
            }
        }
    }
    builder.detach()
}

/// The shape a shape with text's `shapeWithTextType` asks the geometry for; a node without one is
/// the rectangle its type falls back to.
fn shape_with_text_kind(node: &SceneNode) -> ShapeWithTextType {
    node.shape_with_text_type
        .value()
        .copied()
        .unwrap_or(ShapeWithTextType::Square)
}

/// `makePolygonPath(r, node)` (`shapes.ts:196`): the polygon or star with its corner radius and
/// smoothing, as Figma draws it, or the outline of a shape with text.
pub fn make_polygon_path(node: &SceneNode) -> Path {
    if kind_of(node) == "SHAPE_WITH_TEXT" {
        let geometry = shape_with_text_geometry(
            shape_with_text_kind(node),
            num(&node.width),
            num(&node.height),
            num(&node.corner_radius),
        );
        return outline_path(&geometry.outline);
    }
    outline_path(&polygon_outline(node))
}

/// `makeShapeWithTextDetailsPath(r, node)` (`shapes.ts:210`): a shape with text's stroke-only
/// inner lines, such as a database's front rim, if it has any.
pub fn make_shape_with_text_details_path(node: &SceneNode) -> Option<Path> {
    if kind_of(node) != "SHAPE_WITH_TEXT" {
        return None;
    }
    let geometry = shape_with_text_geometry(
        shape_with_text_kind(node),
        num(&node.width),
        num(&node.height),
        0.0,
    );
    (!geometry.details.is_empty()).then(|| outline_path(&geometry.details))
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
            for source in paths.iter() {
                path.add_path(source, None);
            }
        }
    }
    path.detach()
}

/// `clipNodeShape(r, canvas, node)` (`shapes.ts:262`).
pub fn clip_node_shape(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
) -> Result<(), String> {
    let outline = node_outline(state, node, 0.0)?;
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
    Ok(())
}

/// `getVectorPaths(r, node)` (`shapes.ts:281`): a vector network's paths, cached by node id.
pub fn get_vector_paths(
    state: &mut SkiaState,
    node: &SceneNode,
) -> Result<Option<Rc<Vec<Path>>>, String> {
    let Some(network) = node
        .vector_network
        .value()
        .and_then(|network| network.as_ref())
    else {
        return Ok(None);
    };
    let key = node_key(node);
    if let Some(cached) = state.node_paths.vector.get(&key) {
        return Ok(Some(cached));
    }
    let paths = vector_network_to_path(network, num(&node.corner_radius))?;
    Ok(Some(state.node_paths.vector.store(key, paths)))
}

/// `getFillGeometry(r, node)` (`shapes.ts:289`): the saved fill geometry as paths.
pub fn get_fill_geometry(state: &mut SkiaState, node: &SceneNode) -> Option<Rc<Vec<Path>>> {
    let geometry = node.fill_geometry.value()?;
    if geometry.is_empty() {
        return None;
    }
    let key = node_key(node);
    if let Some(cached) = state.node_paths.fill_geometry.get(&key) {
        return Some(cached);
    }
    let paths = geometry_paths(geometry);
    Some(state.node_paths.fill_geometry.store(key, paths))
}

/// `getStrokeGeometry(r, node)` (`shapes.ts:298`): the saved stroke geometry as paths.
pub fn get_stroke_geometry(state: &mut SkiaState, node: &SceneNode) -> Option<Rc<Vec<Path>>> {
    let geometry = node.stroke_geometry.value()?;
    if geometry.is_empty() {
        return None;
    }
    let key = node_key(node);
    if let Some(cached) = state.node_paths.stroke_geometry.get(&key) {
        return Some(cached);
    }
    let paths = geometry_paths(geometry);
    Some(state.node_paths.stroke_geometry.store(key, paths))
}

/// `node.fillGeometry.map(g => geometryBlobToPath(...))`.
fn geometry_paths(geometry: &[GeometryPath]) -> Vec<Path> {
    geometry
        .iter()
        .map(|path| geometry_blob_to_path(&path.commands_blob, &path.winding_rule))
        .collect()
}

/// `makeArcPath(r, node)` (`shapes.ts:307`): an arc or a ring, or null without arc data.
pub fn make_arc_path(node: &SceneNode) -> Option<Path> {
    let arc = node.arc_data.value().and_then(|arc| arc.as_ref())?;
    let width = num(&node.width);
    let height = num(&node.height);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let rx = width / 2.0;
    let ry = height / 2.0;
    let inner_rx = rx * arc.inner_radius;
    let inner_ry = ry * arc.inner_radius;
    let start_deg = arc.starting_angle * (180.0 / std::f64::consts::PI);
    let end_deg = arc.ending_angle * (180.0 / std::f64::consts::PI);
    let sweep_deg = end_deg - start_deg;
    let mut builder = PathBuilder::new();
    let oval = Rect::new(0.0, 0.0, width as f32, height as f32);
    let whole = is_whole_arc(arc);
    if arc.inner_radius > 0.0 {
        let inner_oval = Rect::new(
            (cx - inner_rx) as f32,
            (cy - inner_ry) as f32,
            (cx + inner_rx) as f32,
            (cy + inner_ry) as f32,
        );
        if whole {
            // Two loops wound in opposite directions, so the hole stays empty under nonzero fill.
            builder.add_oval(oval, PathDirection::CW, 1);
            builder.add_oval(inner_oval, PathDirection::CCW, 1);
        } else {
            // One outline whose ends run straight across the ring.
            builder.arc_to(oval, start_deg as f32, sweep_deg as f32, true);
            builder.arc_to(
                inner_oval,
                (start_deg + sweep_deg) as f32,
                -sweep_deg as f32,
                false,
            );
        }
        builder.close();
        return Some(builder.detach());
    }
    if whole {
        builder.add_oval(oval, PathDirection::CW, 1);
    } else {
        builder.move_to(Vector::new(cx as f32, cy as f32));
        builder.arc_to(oval, start_deg as f32, sweep_deg as f32, false);
        builder.close();
    }
    Some(builder.detach())
}

// ---------------------------------------------------------------------------------------------
// `paths/smooth-corners.ts`, which `shared/canvas-pure` owns

/// The corners `traceSmoothRect` reads off a node (`SmoothRectNode`).
fn smooth_node(node: &SceneNode) -> canvas_pure::paths::SmoothRectNode {
    canvas_pure::paths::SmoothRectNode {
        corner_radius: num(&node.corner_radius),
        corner_smoothing: num(&node.corner_smoothing),
        independent_corners: bool_field(&node.independent_corners),
        top_left_radius: num(&node.top_left_radius),
        top_right_radius: num(&node.top_right_radius),
        bottom_right_radius: num(&node.bottom_right_radius),
        bottom_left_radius: num(&node.bottom_left_radius),
    }
}

/// A `PathBuilder` as the sink `traceSmoothRect` traces into.
struct PathSink<'a>(&'a mut PathBuilder);

impl canvas_pure::paths::SmoothCornerSink for PathSink<'_> {
    fn move_to(&mut self, x: f64, y: f64) {
        self.0.move_to(Point::new(x as f32, y as f32));
    }

    fn line_to(&mut self, x: f64, y: f64) {
        self.0.line_to(Point::new(x as f32, y as f32));
    }

    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        self.0.cubic_to(
            Point::new(x1 as f32, y1 as f32),
            Point::new(x2 as f32, y2 as f32),
            Point::new(x as f32, y as f32),
        );
    }

    fn arc_to_rotated(
        &mut self,
        rx: f64,
        ry: f64,
        x_axis_rotate: f64,
        use_small_arc: bool,
        is_ccw: bool,
        x: f64,
        y: f64,
    ) {
        self.0.arc_to_radius(
            Vector::new(rx as f32, ry as f32),
            x_axis_rotate as f32,
            if use_small_arc {
                ArcSize::Small
            } else {
                ArcSize::Large
            },
            if is_ccw {
                PathDirection::CCW
            } else {
                PathDirection::CW
            },
            Point::new(x as f32, y as f32),
        );
    }

    fn close(&mut self) {
        self.0.close();
    }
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

    fn outline(node: &SceneNode) -> NodeOutline {
        let mut state = SkiaState::new();
        node_outline(&mut state, node, 0.0).expect("an outline")
    }

    #[test]
    fn a_box_without_corners_is_a_rect() {
        let node = node_with(0.0, 0.6);
        assert!(!node_has_radius(&node));
        assert!(!node_has_smooth_corners(&node));
        assert!(matches!(outline(&node), NodeOutline::Rect(_)));
    }

    #[test]
    fn a_rounded_box_without_smoothing_is_an_rrect() {
        let node = node_with(12.0, 0.0);
        assert!(node_has_radius(&node));
        assert!(!node_has_smooth_corners(&node));
        assert!(matches!(outline(&node), NodeOutline::RRect(_)));
    }

    #[test]
    fn a_smoothed_box_is_a_path() {
        let node = node_with(12.0, 0.6);
        assert!(node_has_smooth_corners(&node));
        let NodeOutline::Paths(paths) = outline(&node) else {
            panic!("a smoothed box traces a path");
        };
        assert_eq!(paths.len(), 1);
        assert!(paths[0].count_points() > 4, "the corners are curves");
    }

    fn geometry_node(kind: &str) -> SceneNode {
        let mut node = create_default_node(JsString::from("0:3"), kind, &NodePatch::default())
            .expect("a default node");
        node.width = Field::Value(100.0);
        node.height = Field::Value(80.0);
        node
    }

    #[test]
    fn an_ellipse_with_arc_data_is_a_path() {
        use scene_graph::types::ArcData;
        let mut node = geometry_node("ELLIPSE");
        node.arc_data = Field::Value(Some(ArcData {
            ending_angle: std::f64::consts::PI,
            inner_radius: 0.0,
            starting_angle: 0.0,
        }));
        let NodeOutline::Paths(paths) = outline(&node) else {
            panic!("an arc is a path");
        };
        assert_eq!(paths.len(), 1);
        assert!(paths[0].count_points() >= 3);
    }

    #[test]
    fn a_ring_keeps_its_hole() {
        use scene_graph::types::ArcData;
        let mut node = geometry_node("ELLIPSE");
        node.arc_data = Field::Value(Some(ArcData {
            ending_angle: std::f64::consts::TAU,
            inner_radius: 0.5,
            starting_angle: 0.0,
        }));
        let path = make_arc_path(&node).expect("a ring");
        // Two ovals wound the other way round, so the hole stays empty under the nonzero fill.
        assert!(path.count_points() > 8, "the ring holds an inner oval");
    }

    #[test]
    fn a_polygon_outlines_its_points() {
        let mut node = geometry_node("POLYGON");
        node.point_count = Field::Value(6.0);
        let path = make_polygon_path(&node);
        assert!(path.count_points() >= 6);
        assert!(matches!(outline(&node), NodeOutline::Paths(_)));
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
