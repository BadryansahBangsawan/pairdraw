//! `packages/vue/src/shared/input/shape-handles.ts`, `geometry.ts`'s cursors, and the core
//! shape-handle and transform-zone geometry they call (`packages/core/src/geometry/handles/*`,
//! `transform-zones.ts`, `scene.ts`).

use ferrigura_jsmath::node::{atan2 as js_atan2, cos as js_cos, hypot as js_hypot, sin as js_sin};
use scene_graph::matrix::{invert, map_point, multiply, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::polygon::polygon_corners;
use scene_graph::types::{Field, SceneNode};

use crate::world::{f64_field, kind_of};

pub const POINT_COUNT_MIN: f64 = 3.0;
pub const POINT_COUNT_MAX: f64 = 60.0;
const HALF_DIAGONAL: f64 = std::f64::consts::FRAC_1_SQRT_2;
const FULL_TURN: f64 = 2.0 * std::f64::consts::PI;
const WHOLE_TOLERANCE: f64 = (0.01 * std::f64::consts::PI) / 180.0;
const ARC_MIN_SHAPE_SIZE: f64 = 75.0;
const ARC_EDGE_INSET: f64 = 10.0;
const ARC_ANGLE_STEP: f64 = std::f64::consts::PI / 12.0;
const ARC_RATIO_STEP: f64 = 0.1;
const SHAPE_MIN_SIZE: f64 = 108.0;
const SHAPE_MIN_INSET: f64 = 12.5;
const SHAPE_HIT_RADIUS: f64 = 7.0;
const SHAPE_SNAP_STEP: f64 = 10.0;

pub const TRANSFORM_RESIZE_REACH: f64 = 7.5;
pub const TRANSFORM_INNER_SHARE: f64 = 0.1;
pub const TRANSFORM_INNER_MAX: f64 = 8.0;
pub const TRANSFORM_INNER_MIN_SIDE: f64 = 24.0;
pub const TRANSFORM_MIN_SIDE: f64 = 10.0;
pub const TRANSFORM_TINY_HIT_SPAN: f64 = 16.0;
pub const TRANSFORM_ROTATE_REACH: f64 = 16.0;

fn width_of(node: &SceneNode) -> f64 {
    f64_field(&node.width)
}
fn height_of(node: &SceneNode) -> f64 {
    f64_field(&node.height)
}

fn js_round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

// ---------------------------------------------------------------------------------------------
// Transform zones (`transform-zones.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransformZone {
    Resize(&'static str),
    Rotate(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The box a layer's resize and rotation handles sit on, in its own space.
pub fn rect_of(node: &scene_graph::types::SceneNode) -> Rect {
    let rect = scene_graph::text_path::selection_handle_rect(node);
    Rect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

pub fn has_transform_handles(width: f64, height: f64) -> bool {
    width >= TRANSFORM_MIN_SIDE || height >= TRANSFORM_MIN_SIDE
}

fn inner_reach(frame_w: f64, frame_h: f64, small: bool, edge: &str) -> f64 {
    if small {
        return 0.0;
    }
    let side = if edge == "w" || edge == "e" {
        frame_w
    } else {
        frame_h
    };
    TRANSFORM_INNER_MAX.min(side * TRANSFORM_INNER_SHARE)
}

fn in_band(
    frame_w: f64,
    frame_h: f64,
    x: f64,
    y: f64,
    outside: &[(&str, f64); 4],
    small: bool,
    edge: &str,
) -> bool {
    let vertical = edge == "w" || edge == "e";
    let along = if vertical { y } else { x };
    let across = outside
        .iter()
        .find(|(name, _)| *name == edge)
        .map_or(0.0, |(_, v)| *v);
    let limit = inner_reach(frame_w, frame_h, small, edge);
    let starts_beyond = if edge == "e" || edge == "s" {
        across >= 0.0
    } else {
        across > 0.0
    };
    across <= TRANSFORM_RESIZE_REACH
        && (if limit == 0.0 {
            starts_beyond
        } else {
            -across < limit
        })
        && along >= 0.0
        && along <= if vertical { frame_h } else { frame_w }
}

const CORNERS: [(&str, &str, &str); 4] = [
    ("nw", "w", "n"),
    ("ne", "e", "n"),
    ("se", "e", "s"),
    ("sw", "w", "s"),
];

/// `transformZoneAt(point, rect, zoom)`.
pub fn transform_zone_at(point: (f64, f64), rect: Rect, zoom: f64) -> Option<TransformZone> {
    let frame_w = rect.width * zoom;
    let frame_h = rect.height * zoom;
    if !has_transform_handles(frame_w, frame_h) {
        return None;
    }
    let x = (point.0 - rect.x) * zoom;
    let y = (point.1 - rect.y) * zoom;
    let outside = [("w", -x), ("e", x - frame_w), ("n", -y), ("s", y - frame_h)];
    let small = frame_w < TRANSFORM_INNER_MIN_SIDE || frame_h < TRANSFORM_INNER_MIN_SIDE;
    let resizes_corner = |corner: &(&str, &str, &str)| {
        let dx = outside
            .iter()
            .find(|(n, _)| *n == corner.1)
            .map_or(0.0, |(_, v)| *v);
        let dy = outside
            .iter()
            .find(|(n, _)| *n == corner.2)
            .map_or(0.0, |(_, v)| *v);
        let distance = js_hypot(dx, dy);
        if small {
            dx > 0.0 && dy > 0.0 && distance <= TRANSFORM_RESIZE_REACH
        } else {
            distance <= TRANSFORM_RESIZE_REACH
                || (in_band(frame_w, frame_h, x, y, &outside, small, corner.1)
                    && dy.abs() <= TRANSFORM_RESIZE_REACH)
                || (in_band(frame_w, frame_h, x, y, &outside, small, corner.2)
                    && dx.abs() <= TRANSFORM_RESIZE_REACH)
        }
    };
    if let Some(corner) = CORNERS.iter().find(|corner| resizes_corner(corner)) {
        return Some(TransformZone::Resize(corner.0));
    }
    for edge in ["w", "e", "n", "s"] {
        if in_band(frame_w, frame_h, x, y, &outside, small, edge) {
            return Some(TransformZone::Resize(edge));
        }
    }
    let any_outside = outside.iter().any(|(_, v)| *v > 0.0);
    if !any_outside {
        return None;
    }
    let distance = |corner: &(&str, &str, &str)| {
        let dx = outside
            .iter()
            .find(|(n, _)| *n == corner.1)
            .map_or(0.0, |(_, v)| *v);
        let dy = outside
            .iter()
            .find(|(n, _)| *n == corner.2)
            .map_or(0.0, |(_, v)| *v);
        js_hypot(dx, dy)
    };
    let mut best: Option<(&(&str, &str, &str), f64)> = None;
    for corner in &CORNERS {
        let d = distance(corner);
        if best.is_none_or(|(_, best_d)| d < best_d) {
            best = Some((corner, d));
        }
    }
    match best {
        Some((corner, d)) if d <= TRANSFORM_ROTATE_REACH => Some(TransformZone::Rotate(corner.0)),
        _ => None,
    }
}

/// `pressesTinyLayer(point, rect, zoom)`.
pub fn presses_tiny_layer(point: (f64, f64), rect: Rect, zoom: f64) -> bool {
    let frame_w = rect.width * zoom;
    let frame_h = rect.height * zoom;
    if has_transform_handles(frame_w, frame_h) {
        return false;
    }
    let x = (point.0 - rect.x) * zoom;
    let y = (point.1 - rect.y) * zoom;
    let half = TRANSFORM_TINY_HIT_SPAN / 2.0;
    let across = |offset: f64, side: f64| (offset - side / 2.0).abs() <= half.max(side / 2.0);
    let within = |offset: f64, side: f64| offset >= 0.0 && offset <= side;
    (across(x, frame_w) && within(y, frame_h)) || (within(x, frame_w) && across(y, frame_h))
}

// ---------------------------------------------------------------------------------------------
// Cursors (`geometry.ts`)
// ---------------------------------------------------------------------------------------------

const RESIZE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 1024 1024">
    <path d="M781.33 239.94 781.33 381.12 600.77 381.12 600.77 381.12 238.68 381.12 239.94 242.00 58.93 422.94 239.94 603.94 239.94 462.75 758.89 462.75 783.77 462.75 783.77 604.80 964.77 423.80Z" fill="black" stroke="white" stroke-width="33.33"/>
</svg>

"#;

const ROTATE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="680 1800 640 620">
  <path d="M1113.142,1956.331C1008.608,1982.71 887.611,2049.487 836.035,2213.487L891.955,2219.403L779,2396L705.496,2199.678L772.745,2206.792C832.051,1999.958 984.143,1921.272 1110.63,1892.641L1107.952,1824.711L1299,1911L1115.34,2012.065L1113.142,1956.331Z" fill="black" stroke="white" stroke-width="33.33"/>
</svg>
"#;

const MOVE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
  <path d="M12 2 15.5 5.5 13 5.5 13 11 18.5 11 18.5 8.5 22 12 18.5 15.5 18.5 13 13 13 13 18.5 15.5 18.5 12 22 8.5 18.5 11 18.5 11 13 5.5 13 5.5 15.5 2 12 5.5 8.5 5.5 11 11 11 11 5.5 8.5 5.5Z" fill="black" stroke="white" stroke-width="0.8" stroke-linejoin="round"/>
</svg>
"#;

/// `encodeURIComponent`: everything but `A-Z a-z 0-9 - _ . ! ~ * ' ( )`.
pub(crate) fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn js_number_string(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// `buildResizeCursor(angleDeg)`.
pub fn build_resize_cursor(angle_deg: f64) -> String {
    let normalized = ((js_round(angle_deg) % 360.0) + 360.0) % 360.0;
    let rotated = RESIZE_SVG
        .replacen(
            "<path",
            &format!(
                "<g transform='translate(512 512) rotate({}) translate(-512 -512)'><path",
                js_number_string(normalized)
            ),
            1,
        )
        .replacen("</svg>", "</g></svg>", 1);
    format!(
        "url(\"data:image/svg+xml,{}\") 12 12, auto",
        encode_uri_component(&rotated)
    )
}

/// `buildRotationCursor(angleDeg)`.
pub fn build_rotation_cursor(angle_deg: f64) -> String {
    let key = js_round(angle_deg) % 360.0;
    let svg = if key == 0.0 {
        ROTATE_SVG.to_owned()
    } else {
        ROTATE_SVG
            .replacen(
                "<path",
                &format!(
                    "<g transform='translate(1002 2110) rotate({}) translate(-1002 -2110)'><path",
                    js_number_string(key)
                ),
                1,
            )
            .replacen("</svg>", "</g></svg>", 1)
    };
    format!(
        "url(\"data:image/svg+xml,{}\") 12 12, auto",
        encode_uri_component(&svg)
    )
}

/// `MOVE_CURSOR`.
pub fn move_cursor() -> String {
    format!(
        "url(\"data:image/svg+xml,{}\") 12 12, auto",
        encode_uri_component(MOVE_SVG)
    )
}

// ---------------------------------------------------------------------------------------------
// Shape handles (`packages/core/src/geometry/handles/{arc,shape}.ts`)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadiusCorner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
    Point,
}

impl RadiusCorner {
    pub fn name(self) -> &'static str {
        match self {
            RadiusCorner::TopLeft => "topLeft",
            RadiusCorner::TopRight => "topRight",
            RadiusCorner::BottomRight => "bottomRight",
            RadiusCorner::BottomLeft => "bottomLeft",
            RadiusCorner::Point => "point",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    Corner(RadiusCorner),
    Count,
    Ratio,
    ArcStart,
    ArcEnd,
    ArcRatio,
}

impl HandleKind {
    pub fn name(self) -> &'static str {
        match self {
            HandleKind::Corner(c) => c.name(),
            HandleKind::Count => "count",
            HandleKind::Ratio => "ratio",
            HandleKind::ArcStart => "arcStart",
            HandleKind::ArcEnd => "arcEnd",
            HandleKind::ArcRatio => "arcRatio",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "topLeft" => HandleKind::Corner(RadiusCorner::TopLeft),
            "topRight" => HandleKind::Corner(RadiusCorner::TopRight),
            "bottomRight" => HandleKind::Corner(RadiusCorner::BottomRight),
            "bottomLeft" => HandleKind::Corner(RadiusCorner::BottomLeft),
            "point" => HandleKind::Corner(RadiusCorner::Point),
            "count" => HandleKind::Count,
            "ratio" => HandleKind::Ratio,
            "arcStart" => HandleKind::ArcStart,
            "arcEnd" => HandleKind::ArcEnd,
            "arcRatio" => HandleKind::ArcRatio,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ArcData {
    pub starting_angle: f64,
    pub ending_angle: f64,
    pub inner_radius: f64,
}

pub fn arc_of(node: &SceneNode) -> ArcData {
    match node.arc_data.value() {
        Some(Some(arc)) => ArcData {
            starting_angle: arc.starting_angle,
            ending_angle: arc.ending_angle,
            inner_radius: arc.inner_radius,
        },
        _ => ArcData {
            starting_angle: 0.0,
            ending_angle: FULL_TURN,
            inner_radius: 0.0,
        },
    }
}

pub fn is_whole_arc(arc: ArcData) -> bool {
    (arc.ending_angle - arc.starting_angle).abs() >= FULL_TURN - WHOLE_TOLERANCE
}

fn on_ellipse(node: &SceneNode, angle: f64, share: f64) -> (f64, f64) {
    let rx = width_of(node) / 2.0;
    let ry = height_of(node) / 2.0;
    (
        rx + rx * share * js_cos(angle),
        ry + ry * share * js_sin(angle),
    )
}

fn inside_edge(node: &SceneNode, angle: f64, inset: f64) -> (f64, f64) {
    let edge = on_ellipse(node, angle, 1.0);
    let dx = edge.0 - width_of(node) / 2.0;
    let dy = edge.1 - height_of(node) / 2.0;
    let length = js_hypot(dx, dy);
    if length == 0.0 {
        return edge;
    }
    let share = (length - inset).max(0.0) / length;
    (
        width_of(node) / 2.0 + dx * share,
        height_of(node) / 2.0 + dy * share,
    )
}

/// `arcHandles(node, zoom)`.
pub fn arc_handles(node: &SceneNode, zoom: f64) -> Vec<(HandleKind, (f64, f64))> {
    let arc = arc_of(node);
    let middle = (1.0 + arc.inner_radius) / 2.0;
    let ratio = (
        HandleKind::ArcRatio,
        on_ellipse(
            node,
            (arc.starting_angle + arc.ending_angle) / 2.0,
            arc.inner_radius,
        ),
    );
    if is_whole_arc(arc) {
        if arc.inner_radius == 0.0 {
            return vec![(
                HandleKind::ArcEnd,
                inside_edge(node, arc.starting_angle, ARC_EDGE_INSET / zoom),
            )];
        }
        return vec![
            (
                HandleKind::ArcEnd,
                on_ellipse(node, arc.starting_angle, middle),
            ),
            ratio,
        ];
    }
    vec![
        (
            HandleKind::ArcEnd,
            on_ellipse(node, arc.ending_angle, middle),
        ),
        (
            HandleKind::ArcStart,
            on_ellipse(node, arc.starting_angle, middle),
        ),
        ratio,
    ]
}

pub fn unit_offset(node: &SceneNode, local: (f64, f64)) -> (f64, f64) {
    (
        (local.0 - width_of(node) / 2.0) / (width_of(node) / 2.0),
        (local.1 - height_of(node) / 2.0) / (height_of(node) / 2.0),
    )
}

fn snapped(value: f64, step: f64, snap: bool) -> f64 {
    if snap {
        js_round(value / step) * step
    } else {
        value
    }
}

fn angle_at(node: &SceneNode, local: (f64, f64), snap: bool) -> f64 {
    let (x, y) = unit_offset(node, local);
    snapped(js_atan2(y, x), ARC_ANGLE_STEP, snap)
}

/// `arcAtPoint(node, handle, local, snap)`.
pub fn arc_at_point(
    node: &SceneNode,
    handle: HandleKind,
    local: (f64, f64),
    snap: bool,
) -> ArcData {
    let arc = arc_of(node);
    if handle == HandleKind::ArcRatio {
        let (x, y) = unit_offset(node, local);
        let ratio = snapped(js_hypot(x, y), ARC_RATIO_STEP, snap).clamp(0.0, 1.0);
        return ArcData {
            inner_radius: ratio,
            ..arc
        };
    }
    let angle = angle_at(node, local, snap);
    if handle == HandleKind::ArcStart {
        let turned = ((angle % FULL_TURN) + FULL_TURN) % FULL_TURN;
        return ArcData {
            starting_angle: turned,
            ending_angle: turned + arc.ending_angle - arc.starting_angle,
            inner_radius: arc.inner_radius,
        };
    }
    let mut next = angle + js_round((arc.ending_angle - angle) / FULL_TURN) * FULL_TURN;
    if next - arc.starting_angle > FULL_TURN {
        next -= 2.0 * FULL_TURN;
    } else if next - arc.starting_angle < -FULL_TURN {
        next += 2.0 * FULL_TURN;
    }
    ArcData {
        ending_angle: next,
        ..arc
    }
}

pub fn has_shape_handles(node: &SceneNode) -> bool {
    matches!(kind_of(node), "RECTANGLE" | "POLYGON" | "STAR" | "ELLIPSE")
}

pub fn corner_radii(node: &SceneNode) -> [f64; 4] {
    if !node.independent_corners.value().copied().unwrap_or(false) {
        let radius = f64_field(&node.corner_radius);
        return [radius, radius, radius, radius];
    }
    [
        f64_field(&node.top_left_radius),
        f64_field(&node.top_right_radius),
        f64_field(&node.bottom_right_radius),
        f64_field(&node.bottom_left_radius),
    ]
}

fn corner_radius_of(node: &SceneNode, corner: RadiusCorner) -> f64 {
    match corner {
        RadiusCorner::Point => f64_field(&node.corner_radius),
        RadiusCorner::TopLeft => corner_radii(node)[0],
        RadiusCorner::TopRight => corner_radii(node)[1],
        RadiusCorner::BottomRight => corner_radii(node)[2],
        RadiusCorner::BottomLeft => corner_radii(node)[3],
    }
}

pub fn drags_single_corner(node: &SceneNode, alt_key: bool) -> bool {
    if kind_of(node) != "RECTANGLE" {
        return false;
    }
    let radii = corner_radii(node);
    let differ = radii.iter().any(|radius| *radius != radii[0]);
    differ != alt_key
}

struct RadiusCornerShape {
    corner: RadiusCorner,
    vertex: (f64, f64),
    inward: (f64, f64),
    factor: f64,
    radius: f64,
    max: f64,
}

fn rectangle_corners(node: &SceneNode) -> Vec<RadiusCornerShape> {
    let max = width_of(node).min(height_of(node)) / 2.0;
    let radii = corner_radii(node);
    [
        (RadiusCorner::TopLeft, true, true, radii[0]),
        (RadiusCorner::TopRight, false, true, radii[1]),
        (RadiusCorner::BottomRight, false, false, radii[2]),
        (RadiusCorner::BottomLeft, true, false, radii[3]),
    ]
    .into_iter()
    .map(|(corner, left, top, radius)| RadiusCornerShape {
        corner,
        vertex: (
            if left { 0.0 } else { width_of(node) },
            if top { 0.0 } else { height_of(node) },
        ),
        inward: (
            (if left { 1.0 } else { -1.0 }) * HALF_DIAGONAL,
            (if top { 1.0 } else { -1.0 }) * HALF_DIAGONAL,
        ),
        factor: HALF_DIAGONAL,
        radius: radius.min(max),
        max,
    })
    .collect()
}

fn polygon_point(node: &SceneNode) -> Vec<RadiusCornerShape> {
    let corners = polygon_corners(node);
    let Some(top) = corners.first() else {
        return Vec::new();
    };
    let mut wide_node = node.clone();
    wide_node.corner_radius = Field::Value(f64::INFINITY);
    let widest = polygon_corners(&wide_node);
    let widest_radius = widest.first().map_or(0.0, |c| c.radius);
    let bisector = (
        top.outgoing.0 - top.incoming.0,
        top.outgoing.1 - top.incoming.1,
    );
    let length = js_hypot(bisector.0, bisector.1);
    vec![RadiusCornerShape {
        corner: RadiusCorner::Point,
        vertex: top.vertex,
        inward: (bisector.0 / length, bisector.1 / length),
        factor: js_cos(top.turn / 2.0),
        radius: top.radius,
        max: widest_radius,
    }]
}

fn radius_corners(node: &SceneNode) -> Vec<RadiusCornerShape> {
    if kind_of(node) == "RECTANGLE" {
        rectangle_corners(node)
    } else {
        polygon_point(node)
    }
}

fn point_handles(node: &SceneNode) -> Vec<(HandleKind, (f64, f64))> {
    if kind_of(node) != "POLYGON" && kind_of(node) != "STAR" {
        return Vec::new();
    }
    let corners = polygon_corners(node);
    let on_outline = |index: usize| {
        let corner = &corners[index];
        let bisector = (
            corner.outgoing.0 - corner.incoming.0,
            corner.outgoing.1 - corner.incoming.1,
        );
        let length = js_hypot(bisector.0, bisector.1);
        let inset = if length > 0.0 {
            corner.radius / js_cos(corner.turn / 2.0) - corner.radius
        } else {
            0.0
        };
        (
            corner.vertex.0
                + if length > 0.0 {
                    (bisector.0 / length) * inset
                } else {
                    0.0
                },
            corner.vertex.1
                + if length > 0.0 {
                    (bisector.1 / length) * inset
                } else {
                    0.0
                },
        )
    };
    if kind_of(node) == "POLYGON" {
        vec![(HandleKind::Count, on_outline(1))]
    } else {
        vec![
            (HandleKind::Ratio, on_outline(1)),
            (HandleKind::Count, on_outline(2)),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Scene geometry (the parts shape handles read)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
}

fn viewport_matrix(viewport: Viewport) -> [f64; 9] {
    let translate = [
        1.0,
        0.0,
        viewport.pan_x,
        0.0,
        1.0,
        viewport.pan_y,
        0.0,
        0.0,
        1.0,
    ];
    multiply(&translate, &scaled(viewport.zoom, viewport.zoom, 0.0, 0.0))
}

fn world_matrix(graph: &Graph, node: &SceneNode) -> [f64; 9] {
    graph.world_matrix_of(node)
}

fn screen_matrix(graph: &Graph, node: &SceneNode, viewport: Viewport) -> [f64; 9] {
    multiply(&viewport_matrix(viewport), &world_matrix(graph, node))
}

fn to_screen(graph: &Graph, node: &SceneNode, local: (f64, f64), viewport: Viewport) -> (f64, f64) {
    map_point(&screen_matrix(graph, node, viewport), local.0, local.1)
}

pub fn screen_to_local(
    graph: &Graph,
    node: &SceneNode,
    screen: (f64, f64),
    viewport: Viewport,
) -> Option<(f64, f64)> {
    let inverse = invert(&screen_matrix(graph, node, viewport))?;
    Some(map_point(&inverse, screen.0, screen.1))
}

/// `shapeHandleLayout(node, geometry, viewport)`.
pub fn shape_handle_layout(
    graph: &Graph,
    node: &SceneNode,
    viewport: Viewport,
) -> Option<Vec<(HandleKind, (f64, f64))>> {
    if !has_shape_handles(node) {
        return None;
    }
    let min_size = if kind_of(node) == "ELLIPSE" {
        ARC_MIN_SHAPE_SIZE
    } else {
        SHAPE_MIN_SIZE
    };
    if width_of(node).min(height_of(node)) * viewport.zoom < min_size {
        return None;
    }
    if kind_of(node) == "ELLIPSE" {
        return Some(
            arc_handles(node, viewport.zoom)
                .into_iter()
                .map(|(handle, local)| (handle, to_screen(graph, node, local, viewport)))
                .collect(),
        );
    }
    let min_distance = SHAPE_MIN_INSET / HALF_DIAGONAL / viewport.zoom;
    let radii: Vec<(HandleKind, (f64, f64))> = radius_corners(node)
        .into_iter()
        .map(|shape| {
            let distance = (shape.radius / shape.factor).max(min_distance);
            let local = (
                shape.vertex.0 + shape.inward.0 * distance,
                shape.vertex.1 + shape.inward.1 * distance,
            );
            (
                HandleKind::Corner(shape.corner),
                to_screen(graph, node, local, viewport),
            )
        })
        .collect();
    let points: Vec<(HandleKind, (f64, f64))> = point_handles(node)
        .into_iter()
        .map(|(handle, local)| (handle, to_screen(graph, node, local, viewport)))
        .collect();
    let mut all = radii;
    all.extend(points);
    Some(all)
}

/// `hitTestShapeHandles(handles, screen)`.
pub fn hit_test_shape_handles(
    handles: &[(HandleKind, (f64, f64))],
    screen: (f64, f64),
) -> Option<HandleKind> {
    handles
        .iter()
        .find(|(_, point)| js_hypot(screen.0 - point.0, screen.1 - point.1) <= SHAPE_HIT_RADIUS)
        .map(|(handle, _)| *handle)
}

/// `pointCountAtPoint(node, local)`.
pub fn point_count_at_point(node: &SceneNode, local: (f64, f64)) -> f64 {
    let (x, y) = unit_offset(node, local);
    let mut angle = js_atan2(x, -y);
    if angle <= 0.0 {
        angle += FULL_TURN;
    }
    let count = js_round(FULL_TURN / angle);
    count.clamp(POINT_COUNT_MIN, POINT_COUNT_MAX)
}

/// `starRatioAtPoint(node, local)`.
pub fn star_ratio_at_point(node: &SceneNode, local: (f64, f64)) -> f64 {
    let (x, y) = unit_offset(node, local);
    (js_round(js_hypot(x, y) * 100.0) / 100.0).min(1.0)
}

/// `cornerRadiusAtPoint(node, corner, local, snap)`.
pub fn corner_radius_at_point(
    node: &SceneNode,
    corner: RadiusCorner,
    local: (f64, f64),
    snap: bool,
) -> f64 {
    let Some(shape) = radius_corners(node)
        .into_iter()
        .find(|candidate| candidate.corner == corner)
    else {
        return 0.0;
    };
    let distance =
        (local.0 - shape.vertex.0) * shape.inward.0 + (local.1 - shape.vertex.1) * shape.inward.1;
    let step = if snap { SHAPE_SNAP_STEP } else { 1.0 };
    (js_round((distance * shape.factor) / step) * step)
        .max(0.0)
        .min(shape.max)
}

/// `cornerRadiusChanges(node, corner, radius, single)` as ordered `(field, value)` pairs.
pub fn corner_radius_changes(
    node: &SceneNode,
    corner: RadiusCorner,
    radius: f64,
    single: bool,
) -> Vec<(&'static str, f64)> {
    if corner == RadiusCorner::Point {
        return vec![("cornerRadius", radius)];
    }
    if !single {
        return vec![
            ("cornerRadius", radius),
            ("independentCorners", 0.0),
            ("topLeftRadius", radius),
            ("topRightRadius", radius),
            ("bottomRightRadius", radius),
            ("bottomLeftRadius", radius),
        ];
    }
    let independent = node.independent_corners.value().copied().unwrap_or(false);
    let mut out: Vec<(&'static str, f64)> = Vec::new();
    if !independent {
        out.push(("independentCorners", 1.0));
        let base = f64_field(&node.corner_radius);
        out.push(("topLeftRadius", base));
        out.push(("topRightRadius", base));
        out.push(("bottomLeftRadius", base));
        out.push(("bottomRightRadius", base));
    }
    let mut radii = corner_radii(node);
    let index = match corner {
        RadiusCorner::TopLeft => 0,
        RadiusCorner::TopRight => 1,
        RadiusCorner::BottomRight => 2,
        RadiusCorner::BottomLeft => 3,
        RadiusCorner::Point => 0,
    };
    radii[index] = radius;
    let set = |out: &mut Vec<(&'static str, f64)>, field: &'static str, value: f64| {
        if let Some(entry) = out.iter_mut().find(|(name, _)| *name == field) {
            entry.1 = value;
        } else {
            out.push((field, value));
        }
    };
    set(&mut out, "topLeftRadius", radii[0]);
    set(&mut out, "topRightRadius", radii[1]);
    set(&mut out, "bottomRightRadius", radii[2]);
    set(&mut out, "bottomLeftRadius", radii[3]);
    out
}

pub fn corner_radius_value(node: &SceneNode, corner: RadiusCorner) -> f64 {
    corner_radius_of(node, corner)
}

pub fn shape_handle_label(handle: Option<HandleKind>) -> &'static str {
    match handle {
        Some(HandleKind::ArcStart) => "Start",
        Some(HandleKind::ArcEnd) => "Sweep",
        Some(HandleKind::ArcRatio) => "Ratio",
        Some(HandleKind::Count) => "Count",
        Some(HandleKind::Ratio) => "Ratio",
        _ => "Radius",
    }
}

/// The hover `resolveShapeHandleHover` returns (`shape-handles.ts:48`), given that the editor
/// state passed its tool/selection/edit checks.
#[derive(Clone, Debug)]
pub struct ShapeHandleHover {
    pub node_id: String,
    pub single: bool,
    pub handle: Option<HandleKind>,
    pub label: &'static str,
    pub pointer: (f64, f64),
}

/// `resolveShapeHandleHover(editor, sx, sy, altKey)` (shape-handles.ts:48) for the selected node.
pub fn resolve_shape_handle_hover(
    graph: &Graph,
    node_id: &str,
    sx: f64,
    sy: f64,
    alt_key: bool,
    viewport: Viewport,
) -> Result<Option<ShapeHandleHover>, String> {
    let Some(node) = graph.node(&scene_graph::types::JsString::from(node_id)) else {
        return Ok(None);
    };
    if node.locked.value().copied().unwrap_or(false) {
        return Ok(None);
    }
    let Some(handles) = shape_handle_layout(graph, node, viewport) else {
        return Ok(None);
    };
    let pointer = (sx, sy);
    let handle = hit_test_shape_handles(&handles, pointer);
    if handle.is_none() {
        let inside = screen_to_local(graph, node, pointer, viewport).is_some_and(|local| {
            local.0 >= 0.0
                && local.1 >= 0.0
                && local.0 <= width_of(node)
                && local.1 <= height_of(node)
        });
        if !inside {
            return Ok(None);
        }
    }
    Ok(Some(ShapeHandleHover {
        node_id: node_id.to_owned(),
        single: drags_single_corner(node, alt_key),
        handle,
        label: shape_handle_label(handle),
        pointer,
    }))
}
