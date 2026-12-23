//! Edit handles of gradients, image crops and connectors (`geometry/gradient.ts`,
//! `geometry/image-crop.ts`, `geometry/connectors.ts`, `editor/image-edit.ts`).

use core_editor::Editor;
use core_editor::e5::gradient_edit::{self, GradientEdit};
use core_editor::e5::image_edit::{self, Edited};
use ferrigura_jsmath::node::{atan2, cos, hypot, sin};
use scene_graph::matrix::{Mat3, invert, map_point, multiply, scaled};
use scene_graph::scene::connectors::{
    CONNECTOR_LABEL_PADDING, Piece, Pt, connector_network, elbow_control_points,
    place_connector_label,
};
use scene_graph::scene::coordinate::{Bounds, Placement, node_local_matrix};
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::{Graph, connectors};
use scene_graph::types::{
    ConnectorControlPoint, ConnectorLineType, Field, Fill, GradientStop, ImageScaleMode, JsString,
    Matrix, NodeField, NodePatch, SceneNode, Slot, Vector,
};
use sg_gradient::{
    GradientTransform, apply_gradient_transform, elliptical_gradient_transform,
    invert_gradient_transform, linear_gradient_transform,
};

use crate::snap::js_round;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}
fn v(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}
fn translated(dx: f64, dy: f64) -> Mat3 {
    [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0]
}
fn matrix_of(m: &Mat3) -> Matrix {
    Matrix {
        m00: m[0],
        m01: m[1],
        m02: m[2],
        m10: m[3],
        m11: m[4],
        m12: m[5],
    }
}
fn transform_of(m: &Matrix) -> GradientTransform {
    [m.m00, m.m01, m.m02, m.m10, m.m11, m.m12]
}
fn mat3_of(t: GradientTransform) -> Mat3 {
    [t[0], t[1], t[2], t[3], t[4], t[5], 0.0, 0.0, 1.0]
}

const SNAP_ANGLE: f64 = std::f64::consts::PI / 12.0;

pub fn gradient_stop_position(
    kind: &str,
    t: GradientTransform,
    width: f64,
    height: f64,
    local: Vec2,
) -> f64 {
    if kind == "GRADIENT_ANGULAR" {
        if width <= 0.0 || height <= 0.0 {
            return 0.0;
        }
        let (gx, gy) = apply_gradient_transform(t, (local.x / width, local.y / height));
        let turn = atan2(gy - 0.5, gx - 0.5) / (2.0 * std::f64::consts::PI);
        return if turn < 0.0 { turn + 1.0 } else { turn };
    }
    let (start, end, _, _) = gradient_edit::handles(kind, t, width, height);
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let length = dx * dx + dy * dy;
    if length < 1e-12 {
        return 0.0;
    }
    let along = ((local.x - start.0) * dx + (local.y - start.1) * dy) / length;
    along.clamp(0.0, 1.0)
}

fn snap_direction(origin: Vec2, position: Vec2, snap: bool) -> Vec2 {
    if !snap {
        return position;
    }
    let dx = position.x - origin.x;
    let dy = position.y - origin.y;
    let angle = js_round(atan2(dy, dx) / SNAP_ANGLE) * SNAP_ANGLE;
    let length = hypot(dx, dy);
    v(
        origin.x + cos(angle) * length,
        origin.y + sin(angle) * length,
    )
}

fn unit(p: Vec2, width: f64, height: f64) -> (f64, f64) {
    (p.x / width, p.y / height)
}

pub fn move_gradient_handle(
    kind: &str,
    original: GradientTransform,
    width: f64,
    height: f64,
    handle: &str,
    position: Vec2,
    snap: bool,
) -> GradientTransform {
    if width <= 0.0 || height <= 0.0 {
        return original;
    }
    let ((sx, sy), (ex, ey), (cx, cy), radius_y) =
        gradient_edit::handles(kind, original, width, height);
    let start = v(sx, sy);
    let end = v(ex, ey);
    let center = v(cx, cy);
    if handle == "center" {
        let dx = (position.x - center.x) / width;
        let dy = (position.y - center.y) / height;
        return [
            original[0],
            original[1],
            original[2] - (original[0] * dx + original[1] * dy),
            original[3],
            original[4],
            original[5] - (original[3] * dx + original[4] * dy),
        ];
    }
    if kind == "GRADIENT_LINEAR" {
        let start = if handle == "start" {
            snap_direction(end, position, snap)
        } else {
            start
        };
        let end = if handle == "end" {
            snap_direction(start, position, snap)
        } else {
            end
        };
        if hypot(start.x - end.x, start.y - end.y) < 0.001 {
            return original;
        }
        let to_layer = invert_gradient_transform(original);
        let along = hypot(to_layer[0] * width, to_layer[3] * height);
        let across = hypot(to_layer[1] * width, to_layer[4] * height);
        return linear_gradient_transform(
            unit(start, width, height),
            unit(end, width, height),
            width,
            height,
            Some(if along > 1e-9 {
                across / along
            } else {
                height / width
            }),
        );
    }
    let mut radius_x = end;
    let mut radius_y = radius_y.map_or(center, |(x, y)| v(x, y));
    if handle == "radius-x" || handle == "end" {
        radius_x = snap_direction(center, position, snap);
        let angle = atan2(radius_x.y - center.y, radius_x.x - center.x)
            - atan2(end.y - center.y, end.x - center.x);
        let dx = radius_y.x - center.x;
        let dy = radius_y.y - center.y;
        radius_y = v(
            center.x + dx * cos(angle) - dy * sin(angle),
            center.y + dx * sin(angle) + dy * cos(angle),
        );
    } else if handle == "radius-y" {
        radius_y = snap_direction(center, position, snap);
    }
    let ax = radius_x.x - center.x;
    let ay = radius_x.y - center.y;
    let bx = radius_y.x - center.x;
    let by = radius_y.y - center.y;
    if (ax * by - ay * bx).abs() < 1e-6 {
        return original;
    }
    elliptical_gradient_transform(
        unit(center, width, height),
        unit(radius_x, width, height),
        unit(radius_y, width, height),
    )
}

#[derive(Clone, Debug)]
pub struct GradientStopLayout {
    pub index: usize,
    pub anchor: Vec2,
    pub center: Vec2,
    pub pointing: Vec2,
}
#[derive(Clone, Debug)]
pub struct GradientHandleLayout {
    pub kind: &'static str,
    pub dots: Vec<(&'static str, Vec2)>,
    pub line_from: Vec2,
    pub line_to: Vec2,
    pub ellipse: Option<(Vec2, Vec2, Vec2)>,
    pub stops: Vec<GradientStopLayout>,
}

pub fn gradient_handle_layout(
    kind: &'static str,
    t: GradientTransform,
    stops: &[GradientStop],
    width: f64,
    height: f64,
    to_screen: &dyn Fn(Vec2) -> Vec2,
) -> GradientHandleLayout {
    let ((sx, sy), (ex, ey), (cx, cy), radius_y) = gradient_edit::handles(kind, t, width, height);
    let start = to_screen(v(sx, sy));
    let end = to_screen(v(ex, ey));
    let center = to_screen(v(cx, cy));
    let radius_y = radius_y.map(|(x, y)| to_screen(v(x, y)));
    let offset = gradient_edit::STOP_GAP + gradient_edit::STOP_SIZE / 2.0;
    let along = v(end.x - start.x, end.y - start.y);
    let mut length = hypot(along.x, along.y);
    if length == 0.0 || length.is_nan() {
        length = 1.0;
    }
    let above = v(along.y / length, -along.x / length);
    let stop_layouts = stops
        .iter()
        .enumerate()
        .map(|(index, stop)| {
            let (px, py) = gradient_edit::stop_point(kind, t, width, height, stop.position);
            let anchor = to_screen(v(px, py));
            let mut outward = above;
            if kind == "GRADIENT_ANGULAR" {
                let dx = anchor.x - center.x;
                let dy = anchor.y - center.y;
                let mut distance = hypot(dx, dy);
                if distance == 0.0 || distance.is_nan() {
                    distance = 1.0;
                }
                outward = v(dx / distance, dy / distance);
            }
            GradientStopLayout {
                index,
                anchor,
                center: v(anchor.x + outward.x * offset, anchor.y + outward.y * offset),
                pointing: v(-outward.x, -outward.y),
            }
        })
        .collect();
    if kind == "GRADIENT_LINEAR" {
        return GradientHandleLayout {
            kind,
            dots: vec![("start", start), ("end", end)],
            line_from: start,
            line_to: end,
            ellipse: None,
            stops: stop_layouts,
        };
    }
    let mut dots = vec![("center", center), ("radius-x", end)];
    if let Some(r) = radius_y {
        dots.push(("radius-y", r));
    }
    GradientHandleLayout {
        kind,
        dots,
        line_from: center,
        line_to: end,
        ellipse: (kind == "GRADIENT_ANGULAR")
            .then_some(radius_y)
            .flatten()
            .map(|r| (center, end, r)),
        stops: stop_layouts,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GradientHit {
    Handle(&'static str),
    Stop(usize),
}

pub fn hit_test_gradient_handles(
    layout: &GradientHandleLayout,
    screen: Vec2,
) -> Option<GradientHit> {
    let half = gradient_edit::STOP_SIZE / 2.0;
    for stop in layout.stops.iter().rev() {
        if (screen.x - stop.center.x).abs() <= half && (screen.y - stop.center.y).abs() <= half {
            return Some(GradientHit::Stop(stop.index));
        }
    }
    for (handle, point) in &layout.dots {
        if hypot(screen.x - point.x, screen.y - point.y) <= 4.0 + 3.0 {
            return Some(GradientHit::Handle(handle));
        }
    }
    for stop in &layout.stops {
        if hypot(screen.x - stop.anchor.x, screen.y - stop.anchor.y) <= half {
            return Some(GradientHit::Stop(stop.index));
        }
    }
    None
}

/// The gradient layout of an edit state, or `None` when there is no live gradient paint.
pub fn edited_gradient_layout(
    g: &Graph,
    edit: Option<&GradientEdit>,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Option<GradientHandleLayout> {
    let edited = gradient_edit::edited_gradient(g, edit)?;
    let (width, height) = (
        edited.node.width.value().copied().unwrap_or(0.0),
        edited.node.height.value().copied().unwrap_or(0.0),
    );
    let matrix = gradient_edit::screen_matrix(g, edited.node, viewport, preview);
    let to_screen = |p: Vec2| {
        let (x, y) = map_point(&matrix, p.x, p.y);
        v(x, y)
    };
    Some(gradient_handle_layout(
        edited.kind,
        edited.transform,
        edited.stops,
        width,
        height,
        &to_screen,
    ))
}

// --- Image crop (`geometry/image-crop.ts`, `editor/image-edit.ts`) ---------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropHandle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}
impl CropHandle {
    pub fn name(self) -> &'static str {
        match self {
            Self::Nw => "nw",
            Self::N => "n",
            Self::Ne => "ne",
            Self::E => "e",
            Self::Se => "se",
            Self::S => "s",
            Self::Sw => "sw",
            Self::W => "w",
        }
    }
    fn sides(self) -> (i32, i32) {
        match self {
            Self::Nw => (-1, -1),
            Self::N => (0, -1),
            Self::Ne => (1, -1),
            Self::E => (1, 0),
            Self::Se => (1, 1),
            Self::S => (0, 1),
            Self::Sw => (-1, 1),
            Self::W => (-1, 0),
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "nw" => Self::Nw,
            "n" => Self::N,
            "ne" => Self::Ne,
            "e" => Self::E,
            "se" => Self::Se,
            "s" => Self::S,
            "sw" => Self::Sw,
            "w" => Self::W,
            _ => return None,
        })
    }
}

pub type Quad = [Vec2; 4];

fn layer_to_image(t: GradientTransform, width: f64, height: f64) -> Mat3 {
    multiply(&mat3_of(t), &scaled(1.0 / width, 1.0 / height, 0.0, 0.0))
}
fn transform_for(to_image: &Mat3, width: f64, height: f64) -> GradientTransform {
    let m = multiply(to_image, &scaled(width, height, 0.0, 0.0));
    [m[0], m[1], m[2], m[3], m[4], m[5]]
}

pub fn image_transform_from_local_matrix(
    local: &Mat3,
    width: f64,
    height: f64,
    image_w: f64,
    image_h: f64,
) -> Option<GradientTransform> {
    let unit = multiply(
        &multiply(&scaled(1.0 / width, 1.0 / height, 0.0, 0.0), local),
        &scaled(image_w, image_h, 0.0, 0.0),
    );
    invert(&unit).map(|m| [m[0], m[1], m[2], m[3], m[4], m[5]])
}

pub fn image_crop_quad(t: GradientTransform, width: f64, height: f64) -> Option<Quad> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let to_layer = invert(&layer_to_image(t, width, height))?;
    let map = |x, y| {
        let (px, py) = map_point(&to_layer, x, y);
        v(px, py)
    };
    Some([map(0.0, 0.0), map(1.0, 0.0), map(1.0, 1.0), map(0.0, 1.0)])
}

fn bounds_of(quad: &Quad) -> (f64, f64, f64, f64) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in quad {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x - min_x, max_y - min_y)
}

fn axis_aligned_bounds(quad: &Quad) -> Option<(f64, f64, f64, f64)> {
    let [a, b, c, d] = *quad;
    let near = |p: f64, q: f64| (p - q).abs() < 1e-4;
    let upright = near(a.y, b.y) && near(d.y, c.y) && near(a.x, d.x) && near(b.x, c.x);
    let quarter = near(a.x, b.x) && near(d.x, c.x) && near(a.y, d.y) && near(b.y, c.y);
    if upright || quarter {
        Some(bounds_of(quad))
    } else {
        None
    }
}

pub fn covering_image_bounds(
    t: GradientTransform,
    width: f64,
    height: f64,
) -> Option<(f64, f64, f64, f64)> {
    let quad = image_crop_quad(t, width, height)?;
    let (x, y, w, h) = axis_aligned_bounds(&quad)?;
    let covers = x <= 1e-4 && y <= 1e-4 && x + w >= width - 1e-4 && y + h >= height - 1e-4;
    covers.then_some((x, y, w, h))
}

pub fn cropped_image_transform(
    t: GradientTransform,
    width: f64,
    height: f64,
    rect: (f64, f64, f64, f64),
) -> GradientTransform {
    let moved = multiply(
        &layer_to_image(t, width, height),
        &translated(rect.0, rect.1),
    );
    transform_for(&moved, rect.2, rect.3)
}

pub fn panned_image_transform(
    t: GradientTransform,
    width: f64,
    height: f64,
    delta: Vec2,
) -> GradientTransform {
    let mut dx = delta.x;
    let mut dy = delta.y;
    if let Some((x, y, w, h)) = covering_image_bounds(t, width, height) {
        dx = js_clamp(dx, width - (x + w), -x);
        dy = js_clamp(dy, height - (y + h), -y);
    }
    let moved = multiply(&layer_to_image(t, width, height), &translated(-dx, -dy));
    transform_for(&moved, width, height)
}

fn min_cover_scale(bounds: (f64, f64, f64, f64), anchor: Vec2, width: f64, height: f64) -> f64 {
    let mut scale: f64 = 0.01;
    let sides = [
        (anchor.x, bounds.0, 0.0),
        (anchor.x, bounds.0 + bounds.2, width),
        (anchor.y, bounds.1, 0.0),
        (anchor.y, bounds.1 + bounds.3, height),
    ];
    for (from, to, edge) in sides {
        let span = to - from;
        if span.abs() > 1e-4 {
            scale = scale.max((edge - from) / span);
        }
    }
    scale
}

pub fn scaled_image_transform(
    t: GradientTransform,
    width: f64,
    height: f64,
    corner: usize,
    pointer: Vec2,
    from_center: bool,
) -> GradientTransform {
    let Some(quad) = image_crop_quad(t, width, height) else {
        return t;
    };
    let dragged = quad[corner % 4];
    let anchor = if from_center {
        v((quad[0].x + quad[2].x) / 2.0, (quad[0].y + quad[2].y) / 2.0)
    } else {
        quad[(corner + 2) % 4]
    };
    let dx = dragged.x - anchor.x;
    let dy = dragged.y - anchor.y;
    let length = dx * dx + dy * dy;
    if length < 1e-4 {
        return t;
    }
    let mut scale =
        0.01_f64.max(((pointer.x - anchor.x) * dx + (pointer.y - anchor.y) * dy) / length);
    if let Some(bounds) = covering_image_bounds(t, width, height) {
        scale = scale.max(min_cover_scale(bounds, anchor, width, height));
    }
    let about = multiply(
        &translated(anchor.x, anchor.y),
        &multiply(
            &scaled(1.0 / scale, 1.0 / scale, 0.0, 0.0),
            &translated(-anchor.x, -anchor.y),
        ),
    );
    let m = multiply(
        &multiply(&layer_to_image(t, width, height), &about),
        &scaled(width, height, 0.0, 0.0),
    );
    [m[0], m[1], m[2], m[3], m[4], m[5]]
}

fn js_clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

fn max_extent(anchor: f64, fraction: f64, low: f64, high: f64) -> f64 {
    let mut max = f64::INFINITY;
    if fraction > 0.0 {
        max = max.min((anchor - low) / fraction);
    }
    if fraction < 1.0 {
        max = max.min((high - anchor) / (1.0 - fraction));
    }
    max.max(1.0)
}
fn side_start(anchor: f64, fraction: f64, size: f64) -> f64 {
    anchor - fraction * size
}

pub fn resized_crop_rect(
    handle: CropHandle,
    width: f64,
    height: f64,
    pointer: Vec2,
    keep_ratio: bool,
    from_center: bool,
    limit: Option<(f64, f64, f64, f64)>,
) -> (f64, f64, f64, f64) {
    let (sx, sy) = handle.sides();
    let fraction = |side: i32| {
        if from_center || side == 0 {
            0.5
        } else if side < 0 {
            1.0
        } else {
            0.0
        }
    };
    let fx = fraction(sx);
    let fy = fraction(sy);
    let ax = fx * width;
    let ay = fy * height;
    let extent = |side: i32, f: f64, anchor: f64, value: f64, size: f64| {
        if side == 0 {
            size
        } else {
            1.0_f64.max((side as f64 * (value - anchor)) / if side < 0 { f } else { 1.0 - f })
        }
    };
    let mut w = extent(sx, fx, ax, pointer.x, width);
    let mut h = extent(sy, fy, ay, pointer.y, height);
    if keep_ratio && width > 0.0 && height > 0.0 {
        if sx != 0 && sy != 0 {
            let k = (w / width).max(h / height);
            w = width * k;
            h = height * k;
        } else if sx != 0 {
            h = (w * height) / width;
        } else {
            w = (h * width) / height;
        }
    }
    if let Some((lx, ly, lw, lh)) = limit {
        let max_w = max_extent(ax, fx, lx, lx + lw);
        let max_h = max_extent(ay, fy, ly, ly + lh);
        if keep_ratio {
            let k = 1.0_f64.min(max_w / w).min(max_h / h);
            w *= k;
            h *= k;
        } else {
            w = w.min(max_w);
            h = h.min(max_h);
        }
    }
    (side_start(ax, fx, w), side_start(ay, fy, h), w, h)
}

#[derive(Clone, Debug)]
pub struct ImageCropLayout {
    pub frame: Quad,
    pub image: Quad,
    pub croppable: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ImageCropHit {
    Crop(CropHandle),
    Scale(usize),
    Pan,
}

pub fn image_crop_layout(
    t: GradientTransform,
    width: f64,
    height: f64,
    croppable: bool,
    to_screen: &dyn Fn(Vec2) -> Vec2,
) -> Option<ImageCropLayout> {
    let quad = image_crop_quad(t, width, height)?;
    let map = |p: &Quad| -> Quad {
        [
            to_screen(p[0]),
            to_screen(p[1]),
            to_screen(p[2]),
            to_screen(p[3]),
        ]
    };
    let frame = [v(0.0, 0.0), v(width, 0.0), v(width, height), v(0.0, height)];
    Some(ImageCropLayout {
        frame: map(&frame),
        image: map(&quad),
        croppable,
    })
}

fn midpoint(a: Vec2, b: Vec2) -> Vec2 {
    v((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

pub fn image_crop_handles(frame: &Quad) -> Vec<(CropHandle, Vec2)> {
    let [nw, ne, se, sw] = *frame;
    vec![
        (CropHandle::Nw, nw),
        (CropHandle::Ne, ne),
        (CropHandle::Se, se),
        (CropHandle::Sw, sw),
        (CropHandle::N, midpoint(nw, ne)),
        (CropHandle::E, midpoint(ne, se)),
        (CropHandle::S, midpoint(se, sw)),
        (CropHandle::W, midpoint(sw, nw)),
    ]
}

fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length = dx * dx + dy * dy;
    let along = if length > 0.0 {
        (((point.x - a.x) * dx + (point.y - a.y) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hypot(point.x - (a.x + along * dx), point.y - (a.y + along * dy))
}

pub fn quad_contains(quad: &Quad, point: Vec2) -> bool {
    let mut sign = 0i32;
    for index in 0..4 {
        let a = quad[index];
        let b = quad[(index + 1) % 4];
        let cross = (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
        if cross.abs() < 1e-4 {
            continue;
        }
        let current = if cross > 0.0 { 1 } else { -1 };
        if sign == 0 {
            sign = current;
        } else if current != sign {
            return false;
        }
    }
    true
}

pub fn hit_test_image_crop(layout: &ImageCropLayout, point: Vec2) -> Option<ImageCropHit> {
    let near = |target: Vec2| hypot(point.x - target.x, point.y - target.y) <= 8.0;
    if layout.croppable {
        for (handle, corner) in image_crop_handles(&layout.frame).into_iter().take(4) {
            if near(corner) {
                return Some(ImageCropHit::Crop(handle));
            }
        }
    }
    for corner in 0..4 {
        if near(layout.image[corner]) {
            return Some(ImageCropHit::Scale(corner));
        }
    }
    if layout.croppable {
        let edges = [
            (CropHandle::N, 0usize, 1usize),
            (CropHandle::E, 1, 2),
            (CropHandle::S, 2, 3),
            (CropHandle::W, 3, 0),
        ];
        for (handle, from, to) in edges {
            if distance_to_segment(point, layout.frame[from], layout.frame[to]) <= 5.0 {
                return Some(ImageCropHit::Crop(handle));
            }
        }
    }
    if quad_contains(&layout.image, point) || quad_contains(&layout.frame, point) {
        return Some(ImageCropHit::Pan);
    }
    None
}

pub fn image_crop_hit_direction(layout: &ImageCropLayout, hit: &ImageCropHit) -> Option<Vec2> {
    let quad = match hit {
        ImageCropHit::Pan => return None,
        ImageCropHit::Crop(_) => layout.frame,
        ImageCropHit::Scale(_) => layout.image,
    };
    let center = midpoint(quad[0], quad[2]);
    let target = match hit {
        ImageCropHit::Crop(handle) => image_crop_handles(&quad)
            .into_iter()
            .find(|(h, _)| h == handle)
            .map_or(center, |(_, p)| p),
        ImageCropHit::Scale(corner) => quad[*corner],
        ImageCropHit::Pan => unreachable!(),
    };
    Some(v(target.x - center.x, target.y - center.y))
}

pub struct EditedImage<'a> {
    pub node: &'a SceneNode,
    pub fill: &'a Fill,
    pub index: usize,
    pub image: (f64, f64),
    pub transform: GradientTransform,
    pub croppable: bool,
}

pub fn edited_image<'a>(
    g: &'a Graph,
    state: Option<&(JsString, usize)>,
) -> Option<EditedImage<'a>> {
    let (node_id, index) = state?;
    let edited: Edited = image_edit::edited_image(g, node_id, *index)?;
    let node = g.node(node_id)?;
    let fills = node.fills.value()?;
    let fill = fills.get(*index)?;
    if fill.type_.as_str() != "IMAGE" {
        return None;
    }
    let hash = fill.image_hash.value().filter(|h| !h.0.is_empty())?;
    let bytes = g.images.get(hash)?;
    let (_, w, h) = sg_images::image_header(bytes)?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    Some(EditedImage {
        node,
        fill,
        index: *index,
        image: (w, h),
        transform: transform_of(&edited.transform),
        croppable: image_edit::image_edit_crops(g, node),
    })
}

pub fn edited_image_layout(
    g: &Graph,
    state: Option<&(JsString, usize)>,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Option<ImageCropLayout> {
    let edited = edited_image(g, state)?;
    let node = edited.node;
    let width = node.width.value().copied().unwrap_or(0.0);
    let height = node.height.value().copied().unwrap_or(0.0);
    let matrix = gradient_edit::screen_matrix(g, node, viewport, preview);
    let to_screen = |p: Vec2| {
        let (x, y) = map_point(&matrix, p.x, p.y);
        v(x, y)
    };
    image_crop_layout(
        edited.transform,
        width,
        height,
        edited.croppable,
        &to_screen,
    )
}

fn fills_with(edited: &EditedImage, transform: GradientTransform) -> Vec<Fill> {
    let mut fills = edited.node.fills.value().cloned().unwrap_or_default();
    if let Some(fill) = fills.get_mut(edited.index) {
        fill.image_scale_mode = Field::Value(ImageScaleMode::Crop);
        fill.image_transform = Field::Value(matrix_of(&mat3_of(transform)));
    }
    fills
}

pub fn image_edit_changes(
    edited: &EditedImage,
    hit: &ImageCropHit,
    from: Vec2,
    to: Vec2,
    shift: bool,
    alt: bool,
) -> NodePatch {
    let node = edited.node;
    let width = node.width.value().copied().unwrap_or(0.0);
    let height = node.height.value().copied().unwrap_or(0.0);
    let transform = edited.transform;
    if matches!(hit, ImageCropHit::Pan) {
        let mut dx = to.x - from.x;
        let mut dy = to.y - from.y;
        if shift {
            if dx.abs() >= dy.abs() {
                dy = 0.0;
            } else {
                dx = 0.0;
            }
        }
        return NodePatch(vec![NodeField::Fills(Slot::Value(fills_with(
            edited,
            panned_image_transform(transform, width, height, v(dx, dy)),
        )))]);
    }
    if let ImageCropHit::Scale(corner) = hit {
        let scaled = scaled_image_transform(transform, width, height, *corner, to, alt);
        return NodePatch(vec![NodeField::Fills(Slot::Value(fills_with(
            edited, scaled,
        )))]);
    }
    if !edited.croppable {
        return NodePatch::default();
    }
    let ImageCropHit::Crop(handle) = hit else {
        return NodePatch::default();
    };
    let rect = resized_crop_rect(
        *handle,
        width,
        height,
        to,
        shift,
        alt,
        covering_image_bounds(transform, width, height),
    );
    let old_matrix = node_local_matrix(node);
    let (cx, cy) = map_point(&old_matrix, rect.0, rect.1);
    let mut resized = node.clone();
    resized.width = Field::Value(rect.2);
    resized.height = Field::Value(rect.3);
    let new_matrix = Placement::of(&resized).local_matrix(0.0, 0.0);
    let (ox, oy) = map_point(&new_matrix, 0.0, 0.0);
    NodePatch(vec![
        NodeField::X(Slot::Value(cx - ox)),
        NodeField::Y(Slot::Value(cy - oy)),
        NodeField::Width(Slot::Value(rect.2)),
        NodeField::Height(Slot::Value(rect.3)),
        NodeField::Fills(Slot::Value(fills_with(
            edited,
            cropped_image_transform(transform, width, height, rect),
        ))),
    ])
}

// --- Connectors (`geometry/connectors.ts`) ---------------------------------------------------

pub fn connector_screen_ends(
    g: &Graph,
    connector: &SceneNode,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Option<(Vec2, Vec2)> {
    let (line_id, start, end) = g.connector_line_ends(connector)?;
    let line = g.node(&line_id)?;
    let matrix = gradient_edit::screen_matrix(g, line, viewport, preview);
    let (sx, sy) = map_point(&matrix, start.x, start.y);
    let (ex, ey) = map_point(&matrix, end.x, end.y);
    Some((v(sx, sy), v(ex, ey)))
}

pub const CONNECTOR_SEGMENT_HANDLE: (f64, f64) = (20.0, 6.0);

#[derive(Clone, Debug)]
pub enum ConnectorRouteHandle {
    Segment {
        index: usize,
        at: Vec2,
        vertical: bool,
        length: f64,
    },
    Curve {
        at: Vec2,
    },
}

fn curve_midpoint(piece: &connectors::Piece) -> connectors::Pt {
    let (a, b) = (piece.from, piece.to);
    let (h0, h1) = (piece.handle_from, piece.handle_to);
    if h0.x == 0.0 && h0.y == 0.0 && h1.x == 0.0 && h1.y == 0.0 {
        return connectors::Pt {
            x: a.x + (b.x - a.x) * 0.5,
            y: a.y + (b.y - a.y) * 0.5,
        };
    }
    let c1 = (a.x + h0.x, a.y + h0.y);
    let c2 = (b.x + h1.x, b.y + h1.y);
    let t = 0.5;
    let u = 1.0 - t;
    connectors::Pt {
        x: u * u * u * a.x + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.x,
        y: u * u * u * a.y + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.y,
    }
}

pub fn connector_route_handles(
    g: &Graph,
    connector: &SceneNode,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Vec<ConnectorRouteHandle> {
    let line_type = connector
        .connector_line_type
        .value()
        .map(|t| t.as_str())
        .unwrap_or("STRAIGHT");
    if line_type == "STRAIGHT" {
        return Vec::new();
    }
    let route = match g.connector_route(connector) {
        Ok(Some(route)) => route,
        _ => return Vec::new(),
    };
    let matrix = multiply(
        &gradient_edit::screen_matrix(g, connector, viewport, preview),
        &translated(
            -connector.x.value().copied().unwrap_or(0.0),
            -connector.y.value().copied().unwrap_or(0.0),
        ),
    );
    let screen = |p: connectors::Pt| {
        let (x, y) = map_point(&matrix, p.x, p.y);
        v(x, y)
    };
    if line_type == "CURVED" {
        return route.pieces.first().map_or_else(Vec::new, |curve| {
            vec![ConnectorRouteHandle::Curve {
                at: screen(curve_midpoint(curve)),
            }]
        });
    }
    route
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(index, piece)| {
            let from = screen(piece.from);
            let to = screen(piece.to);
            let length = hypot(to.x - from.x, to.y - from.y);
            if length == 0.0 {
                return None;
            }
            Some(ConnectorRouteHandle::Segment {
                index,
                at: v((from.x + to.x) / 2.0, (from.y + to.y) / 2.0),
                vertical: (to.x - from.x).abs() < (to.y - from.y).abs(),
                length,
            })
        })
        .collect()
}

pub fn connector_screen_label(
    g: &Graph,
    connector: &SceneNode,
    viewport: (f64, f64, f64),
    preview: Option<(&JsString, f64)>,
) -> Option<(f64, f64, f64, f64)> {
    let parts = g.connector_sublayers(connector)?;
    let label = g.node(&parts.label)?;
    if label.text.value().is_none_or(|text| text.0.is_empty()) {
        return None;
    }
    let bg = g.node(&parts.label_background)?;
    if !bg.visible.value().copied().unwrap_or(true) {
        return None;
    }
    let w = bg.width.value().copied().unwrap_or(0.0);
    let h = bg.height.value().copied().unwrap_or(0.0);
    let matrix = gradient_edit::screen_matrix(g, bg, viewport, preview);
    let pts = [
        map_point(&matrix, 0.0, 0.0),
        map_point(&matrix, w, 0.0),
        map_point(&matrix, w, h),
        map_point(&matrix, 0.0, h),
    ];
    let min_x = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let min_y = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_x = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let max_y = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

fn point_at_local(piece: &Piece, t: f64) -> Pt {
    let (a, b) = (piece.from, piece.to);
    if piece.handle_from.x == 0.0
        && piece.handle_from.y == 0.0
        && piece.handle_to.x == 0.0
        && piece.handle_to.y == 0.0
    {
        return Pt {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
        };
    }
    let c1 = (a.x + piece.handle_from.x, a.y + piece.handle_from.y);
    let c2 = (b.x + piece.handle_to.x, b.y + piece.handle_to.y);
    let u = 1.0 - t;
    Pt {
        x: u * u * u * a.x + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.x,
        y: u * u * u * a.y + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.y,
    }
}

fn pieces_bounds_local(pieces: &[Piece]) -> Bounds {
    let mut points = Vec::new();
    for piece in pieces {
        let straight = piece.handle_from.x == 0.0
            && piece.handle_from.y == 0.0
            && piece.handle_to.x == 0.0
            && piece.handle_to.y == 0.0;
        let samples = if straight { 1 } else { 16 };
        for step in 0..=samples {
            let p = point_at_local(piece, f64::from(step) / f64::from(samples));
            points.push(Bounds {
                x: p.x,
                y: p.y,
                width: 0.0,
                height: 0.0,
            });
        }
    }
    compute_bounds(&points)
}

fn shift_controls(
    points: &[ConnectorControlPoint],
    curve: &Option<(Pt, Pt)>,
    dx: f64,
    dy: f64,
) -> (Vec<ConnectorControlPoint>, Option<(Vector, Vector)>) {
    let shifted = |p: Pt| Vector {
        x: p.x + dx,
        y: p.y + dy,
    };
    let points = points
        .iter()
        .map(|c| ConnectorControlPoint {
            position: Vector {
                x: c.position.x + dx,
                y: c.position.y + dy,
            },
            ..c.clone()
        })
        .collect();
    let curve = curve.map(|(a, b)| (shifted(a), shifted(b)));
    (points, curve)
}

/// `layoutConnector(graph, connector, update, { keepBox, capture })` writes as node patches.
pub fn connector_layout_writes(
    g: &Graph,
    connector_id: &JsString,
    keep_box: bool,
    capture: bool,
) -> Option<Vec<(JsString, NodePatch)>> {
    let connector = g.node(connector_id)?;
    let parts = g.connector_sublayers(connector)?;
    let route = g.connector_route(connector).ok().flatten()?;
    let label = g.node(&parts.label)?;
    let line_type = connector.connector_line_type.value().copied();
    let mut controls = route.controls.clone();
    if capture && line_type == Some(ConnectorLineType::Elbowed) && !controls.points.is_empty() {
        controls.points = elbow_control_points(&route.pieces);
    }
    let labelled = label.text.value().is_some_and(|text| !text.0.is_empty());
    let size = (
        label.width.value().copied().unwrap_or(0.0) + CONNECTOR_LABEL_PADDING * 2.0,
        label.height.value().copied().unwrap_or(0.0) + CONNECTOR_LABEL_PADDING * 2.0,
    );
    let position = connector
        .connector_label_position
        .value()
        .and_then(Option::as_ref);
    let placed = place_connector_label(&route.pieces, size, position);
    let routed: &[Piece] = match &placed {
        Some(p) if labelled => &p.pieces,
        _ => &route.pieces,
    };
    let line_box = (!routed.is_empty()).then(|| pieces_bounds_local(routed));
    let mut boxes = Vec::new();
    if let Some(b) = &line_box {
        boxes.push(*b);
    }
    if labelled && let Some(p) = &placed {
        boxes.push(p.plate);
    }
    if boxes.is_empty() {
        return Some(Vec::new());
    }
    let bounds = compute_bounds(&boxes);
    let frame = if keep_box {
        Bounds {
            x: connector.x.value().copied().unwrap_or(0.0),
            y: connector.y.value().copied().unwrap_or(0.0),
            width: connector.width.value().copied().unwrap_or(0.0),
            height: connector.height.value().copied().unwrap_or(0.0),
        }
    } else {
        bounds
    };
    let line_origin = line_box.unwrap_or(bounds);
    let (points, curve) = shift_controls(&controls.points, &controls.curve, -frame.x, -frame.y);
    let mut connector_fields = vec![
        NodeField::Connectorcontrolpoints(Slot::Value(points)),
        NodeField::Connectorcurvehandles(Slot::Value(curve)),
    ];
    if !keep_box {
        connector_fields.push(NodeField::X(Slot::Value(frame.x)));
        connector_fields.push(NodeField::Y(Slot::Value(frame.y)));
        connector_fields.push(NodeField::Width(Slot::Value(frame.width)));
        connector_fields.push(NodeField::Height(Slot::Value(frame.height)));
    }
    let mut writes: Vec<(JsString, NodePatch)> = vec![
        (connector_id.clone(), NodePatch(connector_fields)),
        (
            parts.line.clone(),
            NodePatch(vec![
                NodeField::X(Slot::Value(line_origin.x - frame.x)),
                NodeField::Y(Slot::Value(line_origin.y - frame.y)),
                NodeField::Width(Slot::Value(line_origin.width)),
                NodeField::Height(Slot::Value(line_origin.height)),
                NodeField::Vectornetwork(Slot::Value(Some(connector_network(
                    routed,
                    Pt {
                        x: line_origin.x,
                        y: line_origin.y,
                    },
                    connector.connector_start_cap.value().copied(),
                    connector.connector_end_cap.value().copied(),
                )))),
            ]),
        ),
    ];
    let Some(placed) = placed else {
        writes.push((
            parts.label_background.clone(),
            NodePatch(vec![NodeField::Visible(Slot::Value(false))]),
        ));
        return Some(writes);
    };
    let x = placed.plate.x - frame.x;
    let y = placed.plate.y - frame.y;
    writes.push((
        parts.label_background.clone(),
        NodePatch(vec![
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
            NodeField::Width(Slot::Value(placed.plate.width)),
            NodeField::Height(Slot::Value(placed.plate.height)),
            NodeField::Visible(Slot::Value(labelled)),
        ]),
    ));
    writes.push((
        parts.label.clone(),
        NodePatch(vec![
            NodeField::X(Slot::Value(x + CONNECTOR_LABEL_PADDING)),
            NodeField::Y(Slot::Value(y + CONNECTOR_LABEL_PADDING)),
            NodeField::Visible(Slot::Value(true)),
        ]),
    ));
    Some(writes)
}

pub fn editor_image_edit(editor: &Editor) -> Option<(JsString, usize)> {
    editor.image_edit_state()
}
