//! `packages/core/src/io/formats/svg/paths.ts` and `canvas/paths/smooth-corners.ts`.

use scene_graph::scene::polygon::{outline_svg_path, polygon_outline};
use scene_graph::types::{NodeType, SceneNode, VectorNetwork};
use serde_json::{Value, json};

use crate::shape_with_text::shape_with_text_geometry;

const CMD_CLOSE: u8 = 0;
const CMD_MOVE_TO: u8 = 1;
const CMD_LINE_TO: u8 = 2;
const CMD_QUAD_TO: u8 = 3;
const CMD_CUBIC_TO: u8 = 4;

pub fn js_round(x: f64) -> f64 {
    let r = (x + 0.5).floor();
    if r == 0.0 { 0.0 } else { r }
}

pub fn round(n: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    js_round(n * factor) / factor
}

pub fn round2(n: f64) -> f64 {
    round(n, 2)
}

pub fn fmt_num(n: f64) -> String {
    js_json::number_to_string(n)
}

pub fn fmt2(n: f64) -> String {
    fmt_num(round2(n))
}

fn coordinate(value: f64, decimals: Option<i32>) -> String {
    match decimals {
        None => fmt_num(value),
        Some(d) => fmt_num(round(value, d)),
    }
}

pub fn geometry_blob_to_svg_path(blob: &[u8], decimals: Option<i32>) -> String {
    if blob.is_empty() {
        return String::new();
    }
    let mut o = 0usize;
    let mut parts: Vec<String> = Vec::new();
    let f32_at = |offset: usize| -> Option<f64> {
        let bytes: [u8; 4] = blob.get(offset..offset + 4)?.try_into().ok()?;
        Some(f64::from(f32::from_le_bytes(bytes)))
    };

    while o < blob.len() {
        let cmd = blob[o];
        o += 1;
        match cmd {
            CMD_CLOSE => parts.push("Z".to_owned()),
            CMD_MOVE_TO => {
                let (Some(x), Some(y)) = (f32_at(o), f32_at(o + 4)) else {
                    break;
                };
                o += 8;
                parts.push(format!(
                    "M{} {}",
                    coordinate(x, decimals),
                    coordinate(y, decimals)
                ));
            }
            CMD_LINE_TO => {
                let (Some(x), Some(y)) = (f32_at(o), f32_at(o + 4)) else {
                    break;
                };
                o += 8;
                parts.push(format!(
                    "L{} {}",
                    coordinate(x, decimals),
                    coordinate(y, decimals)
                ));
            }
            CMD_QUAD_TO => {
                let (Some(x1), Some(y1), Some(x), Some(y)) =
                    (f32_at(o), f32_at(o + 4), f32_at(o + 8), f32_at(o + 12))
                else {
                    break;
                };
                o += 16;
                parts.push(format!(
                    "Q{} {} {} {}",
                    coordinate(x1, decimals),
                    coordinate(y1, decimals),
                    coordinate(x, decimals),
                    coordinate(y, decimals)
                ));
            }
            CMD_CUBIC_TO => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    f32_at(o),
                    f32_at(o + 4),
                    f32_at(o + 8),
                    f32_at(o + 12),
                    f32_at(o + 16),
                    f32_at(o + 20),
                ) else {
                    break;
                };
                o += 24;
                parts.push(format!(
                    "C{} {} {} {} {} {}",
                    coordinate(x1, decimals),
                    coordinate(y1, decimals),
                    coordinate(x2, decimals),
                    coordinate(y2, decimals),
                    coordinate(x, decimals),
                    coordinate(y, decimals)
                ));
            }
            _ => return parts.concat(),
        }
    }
    parts.concat()
}

pub fn vector_network_to_json(network: &VectorNetwork) -> Value {
    let vertices: Vec<Value> = network
        .vertices
        .iter()
        .map(|v| {
            let mut obj = serde_json::Map::new();
            obj.insert("x".into(), json!(v.x));
            obj.insert("y".into(), json!(v.y));
            if let Some(cap) = v.stroke_cap.value().and_then(|cap| cap.to_rust()) {
                obj.insert("strokeCap".into(), json!(cap));
            }
            if let Some(join) = v.stroke_join.value().and_then(|join| join.to_rust()) {
                obj.insert("strokeJoin".into(), json!(join));
            }
            if let Some(r) = v.corner_radius.value() {
                obj.insert("cornerRadius".into(), json!(r));
            }
            Value::Object(obj)
        })
        .collect();
    let segments: Vec<Value> = network
        .segments
        .iter()
        .map(|s| {
            json!({
                "start": s.start,
                "end": s.end,
                "tangentStart": { "x": s.tangent_start.x, "y": s.tangent_start.y },
                "tangentEnd": { "x": s.tangent_end.x, "y": s.tangent_end.y },
            })
        })
        .collect();
    let regions: Vec<Value> = network
        .regions
        .iter()
        .map(|r| {
            json!({
                "windingRule": r.winding_rule.as_str(),
                "loops": r.loops,
            })
        })
        .collect();
    json!({
        "vertices": vertices,
        "segments": segments,
        "regions": regions,
    })
}

pub fn rounded_polygon_path(node: &SceneNode) -> String {
    outline_svg_path(&polygon_outline(node), &mut round2)
}

pub fn make_polygon_points(node: &SceneNode) -> String {
    scene_graph::scene::geometry::polygon_vertices(node)
        .into_iter()
        .map(|(x, y)| format!("{},{}", fmt2(x), fmt2(y)))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn has_radius(node: &SceneNode) -> bool {
    let cr = node.corner_radius.value().copied().unwrap_or(0.0);
    if cr > 0.0 {
        return true;
    }
    if node.independent_corners.value().copied().unwrap_or(false) {
        let tl = node.top_left_radius.value().copied().unwrap_or(0.0);
        let tr = node.top_right_radius.value().copied().unwrap_or(0.0);
        let br = node.bottom_right_radius.value().copied().unwrap_or(0.0);
        let bl = node.bottom_left_radius.value().copied().unwrap_or(0.0);
        return tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0;
    }
    false
}

pub fn has_smooth_corners(node: &SceneNode) -> bool {
    let cs = node.corner_smoothing.value().copied().unwrap_or(0.0);
    if cs.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return false;
    }
    if node.independent_corners.value().copied().unwrap_or(false) {
        let tl = node.top_left_radius.value().copied().unwrap_or(0.0);
        let tr = node.top_right_radius.value().copied().unwrap_or(0.0);
        let br = node.bottom_right_radius.value().copied().unwrap_or(0.0);
        let bl = node.bottom_left_radius.value().copied().unwrap_or(0.0);
        return tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0;
    }
    node.corner_radius.value().copied().unwrap_or(0.0) > 0.0
}

pub fn rounded_rect_path(node: &SceneNode) -> String {
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    let (mut tl, mut tr, mut br, mut bl) =
        if node.independent_corners.value().copied().unwrap_or(false) {
            (
                node.top_left_radius.value().copied().unwrap_or(0.0),
                node.top_right_radius.value().copied().unwrap_or(0.0),
                node.bottom_right_radius.value().copied().unwrap_or(0.0),
                node.bottom_left_radius.value().copied().unwrap_or(0.0),
            )
        } else {
            let r = node.corner_radius.value().copied().unwrap_or(0.0);
            (r, r, r, r)
        };
    tl = tl.min(w / 2.0).min(h / 2.0);
    tr = tr.min(w / 2.0).min(h / 2.0);
    br = br.min(w / 2.0).min(h / 2.0);
    bl = bl.min(w / 2.0).min(h / 2.0);

    let mut parts = vec![format!("M{} 0", fmt2(tl)), format!("L{} 0", fmt2(w - tr))];
    if tr > 0.0 {
        parts.push(format!(
            "A{} {} 0 0 1 {} {}",
            fmt2(tr),
            fmt2(tr),
            fmt2(w),
            fmt2(tr)
        ));
    }
    parts.push(format!("L{} {}", fmt2(w), fmt2(h - br)));
    if br > 0.0 {
        parts.push(format!(
            "A{} {} 0 0 1 {} {}",
            fmt2(br),
            fmt2(br),
            fmt2(w - br),
            fmt2(h)
        ));
    }
    parts.push(format!("L{} {}", fmt2(bl), fmt2(h)));
    if bl > 0.0 {
        parts.push(format!(
            "A{} {} 0 0 1 0 {}",
            fmt2(bl),
            fmt2(bl),
            fmt2(h - bl)
        ));
    }
    parts.push(format!("L0 {}", fmt2(tl)));
    if tl > 0.0 {
        parts.push(format!("A{} {} 0 0 1 {} 0", fmt2(tl), fmt2(tl), fmt2(tl)));
    }
    parts.push("Z".to_owned());
    parts.concat()
}

pub fn arc_path(node: &SceneNode) -> String {
    let Some(Some(arc)) = node.arc_data.value() else {
        return String::new();
    };
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    arc_path_with(w, h, arc.starting_angle, arc.ending_angle, arc.inner_radius)
}

fn arc_path_with(w: f64, h: f64, start: f64, end: f64, inner_radius: f64) -> String {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;

    let full_circle = (end - start).abs() >= std::f64::consts::PI * 2.0 - 0.001;
    let ring = |rx: f64, ry: f64, sweep: u8| {
        format!(
            "M{} {}A{} {} 0 1 {sweep} {} {}A{} {} 0 1 {sweep} {} {}Z",
            fmt2(cx - rx),
            fmt2(cy),
            fmt2(rx),
            fmt2(ry),
            fmt2(cx + rx),
            fmt2(cy),
            fmt2(rx),
            fmt2(ry),
            fmt2(cx - rx),
            fmt2(cy)
        )
    };
    if full_circle {
        let outer = ring(rx, ry, 1);
        return if inner_radius > 0.0 {
            format!("{outer}{}", ring(rx * inner_radius, ry * inner_radius, 0))
        } else {
            outer
        };
    }

    let x1 = fmt2(cx + rx * start.cos());
    let y1 = fmt2(cy + ry * start.sin());
    let x2 = fmt2(cx + rx * end.cos());
    let y2 = fmt2(cy + ry * end.sin());
    let large_arc = if (end - start).abs() > std::f64::consts::PI {
        1
    } else {
        0
    };
    let sweep = if end > start { 1 } else { 0 };
    let mut parts = vec![
        format!("M{x1} {y1}"),
        format!("A{} {} 0 {large_arc} {sweep} {x2} {y2}", fmt2(rx), fmt2(ry)),
    ];
    if inner_radius > 0.0 {
        let irx = rx * inner_radius;
        let iry = ry * inner_radius;
        let ix1 = fmt2(cx + irx * end.cos());
        let iy1 = fmt2(cy + iry * end.sin());
        let ix2 = fmt2(cx + irx * start.cos());
        let iy2 = fmt2(cy + iry * start.sin());
        parts.push(format!("L{ix1} {iy1}"));
        let rev = if sweep == 1 { 0 } else { 1 };
        parts.push(format!(
            "A{} {} 0 {large_arc} {rev} {ix2} {iy2}",
            fmt2(irx),
            fmt2(iry)
        ));
        parts.push("Z".to_owned());
    } else {
        parts.push(format!("L{} {}Z", fmt2(cx), fmt2(cy)));
    }
    parts.concat()
}

pub trait PathSink {
    fn move_to(&mut self, x: f64, y: f64);
    fn line_to(&mut self, x: f64, y: f64);
    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    fn close(&mut self);
}

pub struct SvgPathSink {
    pub parts: Vec<String>,
}

impl SvgPathSink {
    pub fn new() -> Self {
        Self { parts: Vec::new() }
    }

    pub fn into_string(self) -> String {
        self.parts.concat()
    }
}

impl PathSink for SvgPathSink {
    fn move_to(&mut self, x: f64, y: f64) {
        self.parts.push(format!("M{} {}", fmt2(x), fmt2(y)));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.parts.push(format!("L{} {}", fmt2(x), fmt2(y)));
    }
    fn cubic_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        self.parts.push(format!(
            "C{} {} {} {} {} {}",
            fmt2(x1),
            fmt2(y1),
            fmt2(x2),
            fmt2(y2),
            fmt2(x),
            fmt2(y)
        ));
    }
    fn close(&mut self) {
        self.parts.push("Z".to_owned());
    }
}

#[derive(Clone, Copy)]
struct SmoothCorner {
    radius: f64,
    budget: f64,
}

#[derive(Clone, Copy)]
struct SmoothCornerParams {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    p: f64,
    radius: f64,
}

fn smooth_corner_radii(
    node: &SceneNode,
    width: f64,
    height: f64,
    spread: f64,
) -> [SmoothCorner; 4] {
    let rad = |v: f64| (v + spread).max(0.0);
    let mut r = if node.independent_corners.value().copied().unwrap_or(false) {
        [
            rad(node.top_left_radius.value().copied().unwrap_or(0.0)),
            rad(node.top_right_radius.value().copied().unwrap_or(0.0)),
            rad(node.bottom_right_radius.value().copied().unwrap_or(0.0)),
            rad(node.bottom_left_radius.value().copied().unwrap_or(0.0)),
        ]
    } else {
        let cr = rad(node.corner_radius.value().copied().unwrap_or(0.0));
        [cr, cr, cr, cr]
    };

    if r[0] == r[1] && r[1] == r[2] && r[2] == r[3] {
        let budget = width.min(height) / 2.0;
        let clamped = r[0].min(budget);
        return [SmoothCorner {
            radius: clamped,
            budget,
        }; 4];
    }

    let mut budgets = [-1.0_f64; 4];
    let adjacent: [[(usize, f64); 2]; 4] = [
        [(1, width), (3, height)],
        [(0, width), (2, height)],
        [(3, width), (1, height)],
        [(2, width), (0, height)],
    ];
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| r[b].total_cmp(&r[a]));
    for corner in order {
        let cr = r[corner];
        let mut budget = f64::INFINITY;
        for &(adj, side_len) in &adjacent[corner] {
            let ar = r[adj];
            let b = if cr == 0.0 && ar == 0.0 {
                0.0
            } else if budgets[adj] >= 0.0 {
                side_len - budgets[adj]
            } else {
                (cr / (cr + ar)) * side_len
            };
            budget = budget.min(b);
        }
        budgets[corner] = budget;
        r[corner] = cr.min(budget);
    }
    [
        SmoothCorner {
            radius: r[0],
            budget: budgets[0],
        },
        SmoothCorner {
            radius: r[1],
            budget: budgets[1],
        },
        SmoothCorner {
            radius: r[2],
            budget: budgets[2],
        },
        SmoothCorner {
            radius: r[3],
            budget: budgets[3],
        },
    ]
}

fn smooth_corner_params(corner: SmoothCorner, smoothing: f64) -> SmoothCornerParams {
    let mut cs = smoothing;
    let mut p = (1.0 + cs) * corner.radius;
    if corner.radius > 0.0 {
        let max_cs = corner.budget / corner.radius - 1.0;
        cs = cs.min(max_cs);
        p = p.min(corner.budget);
    }
    let arc_measure = 90.0 * (1.0 - cs);
    let arc_section =
        (arc_measure / 2.0).to_radians().sin() * corner.radius * std::f64::consts::SQRT_2;
    let alpha = (90.0 - arc_measure) / 2.0;
    let p3_p4 = corner.radius * (alpha / 2.0).to_radians().tan();
    let beta = 45.0 * cs;
    let c = p3_p4 * beta.to_radians().cos();
    let d = c * beta.to_radians().tan();
    let b = (p - arc_section - c - d) / 3.0;
    SmoothCornerParams {
        a: 2.0 * b,
        b,
        c,
        d,
        p,
        radius: corner.radius,
    }
}

#[allow(clippy::too_many_arguments)] // `arcToRotated` (paths.ts) takes the same eight values.
fn arc_to_rotated(
    sink: &mut SvgPathSink,
    rx: f64,
    ry: f64,
    rot: f64,
    small: bool,
    ccw: bool,
    x: f64,
    y: f64,
) {
    sink.parts.push(format!(
        "A{} {} {} {} {} {} {}",
        fmt2(rx),
        fmt2(ry),
        fmt_num(rot),
        if small { 0 } else { 1 },
        if ccw { 0 } else { 1 },
        fmt2(x),
        fmt2(y)
    ));
}

fn trace_smooth_rect(sink: &mut SvgPathSink, node: &SceneNode, w: f64, h: f64) -> bool {
    let smoothing = node
        .corner_smoothing
        .value()
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let corners = smooth_corner_radii(node, w, h, 0.0);
    let tl = smooth_corner_params(corners[0], smoothing);
    let tr = smooth_corner_params(corners[1], smoothing);
    let br = smooth_corner_params(corners[2], smoothing);
    let bl = smooth_corner_params(corners[3], smoothing);
    if tl.radius == 0.0 && tr.radius == 0.0 && br.radius == 0.0 && bl.radius == 0.0 {
        return false;
    }

    sink.move_to(w - tr.p, 0.0);
    // top-right
    {
        let (x, y) = (w - tr.p, 0.0);
        if tr.radius == 0.0 {
            sink.line_to(x + tr.p, y);
        } else {
            sink.cubic_to(
                x + tr.a,
                y,
                x + tr.a + tr.b,
                y,
                x + tr.a + tr.b + tr.c,
                y + tr.d,
            );
            arc_to_rotated(
                sink,
                tr.radius,
                tr.radius,
                0.0,
                true,
                false,
                x + tr.p - tr.d,
                y + tr.p - tr.a - tr.b - tr.c,
            );
            sink.cubic_to(
                x + tr.p,
                y + tr.p - tr.a - tr.b,
                x + tr.p,
                y + tr.p - tr.a,
                x + tr.p,
                y + tr.p,
            );
        }
    }
    sink.line_to(w, h - br.p);
    // bottom-right
    {
        let (x, y) = (w, h - br.p);
        if br.radius == 0.0 {
            sink.line_to(x, y + br.p);
        } else {
            sink.cubic_to(
                x,
                y + br.a,
                x,
                y + br.a + br.b,
                x - br.d,
                y + br.a + br.b + br.c,
            );
            arc_to_rotated(
                sink,
                br.radius,
                br.radius,
                0.0,
                true,
                false,
                x - br.p + br.a + br.b + br.c,
                y + br.p - br.d,
            );
            sink.cubic_to(
                x - br.p + br.a + br.b,
                y + br.p,
                x - br.p + br.a,
                y + br.p,
                x - br.p,
                y + br.p,
            );
        }
    }
    sink.line_to(bl.p, h);
    // bottom-left
    {
        let (x, y) = (bl.p, h);
        if bl.radius == 0.0 {
            sink.line_to(x - bl.p, y);
        } else {
            sink.cubic_to(
                x - bl.a,
                y,
                x - bl.a - bl.b,
                y,
                x - bl.a - bl.b - bl.c,
                y - bl.d,
            );
            arc_to_rotated(
                sink,
                bl.radius,
                bl.radius,
                0.0,
                true,
                false,
                x - bl.p + bl.d,
                y - bl.p + bl.a + bl.b + bl.c,
            );
            sink.cubic_to(
                x - bl.p,
                y - bl.p + bl.a + bl.b,
                x - bl.p,
                y - bl.p + bl.a,
                x - bl.p,
                y - bl.p,
            );
        }
    }
    sink.line_to(0.0, tl.p);
    // top-left
    {
        let (x, y) = (0.0, tl.p);
        if tl.radius == 0.0 {
            sink.line_to(x, y - tl.p);
        } else {
            sink.cubic_to(
                x,
                y - tl.a,
                x,
                y - tl.a - tl.b,
                x + tl.d,
                y - tl.a - tl.b - tl.c,
            );
            arc_to_rotated(
                sink,
                tl.radius,
                tl.radius,
                0.0,
                true,
                false,
                x + tl.p - tl.a - tl.b - tl.c,
                y - tl.p + tl.d,
            );
            sink.cubic_to(
                x + tl.p - tl.a - tl.b,
                y - tl.p,
                x + tl.p - tl.a,
                y - tl.p,
                x + tl.p,
                y - tl.p,
            );
        }
    }
    sink.close();
    true
}

pub fn box_outline_path(node: &SceneNode) -> String {
    let cs = node.corner_smoothing.value().copied().unwrap_or(0.0);
    if cs > 0.0 {
        let w = node.width.value().copied().unwrap_or(0.0);
        let h = node.height.value().copied().unwrap_or(0.0);
        let mut sink = SvgPathSink::new();
        if trace_smooth_rect(&mut sink, node, w, h) {
            return sink.into_string();
        }
    }
    rounded_rect_path(node)
}

pub fn node_outline_path(node: &SceneNode) -> Option<String> {
    let kind = *node.type_.value()?;
    match kind {
        NodeType::Rectangle => Some(box_outline_path(node)),
        NodeType::Ellipse => {
            let w = node.width.value().copied().unwrap_or(0.0);
            let h = node.height.value().copied().unwrap_or(0.0);
            if let Some(Some(arc)) = node.arc_data.value() {
                Some(arc_path_with(
                    w,
                    h,
                    arc.starting_angle,
                    arc.ending_angle,
                    arc.inner_radius,
                ))
            } else {
                Some(arc_path_with(w, h, 0.0, std::f64::consts::PI * 2.0, 0.0))
            }
        }
        NodeType::Line => {
            let w = node.width.value().copied().unwrap_or(0.0);
            let h = node.height.value().copied().unwrap_or(0.0);
            Some(format!("M0 0L{} {}", fmt2(w), fmt2(h)))
        }
        NodeType::Polygon | NodeType::Star => Some(rounded_polygon_path(node)),
        NodeType::Vector => {
            let net = node.vector_network.value().and_then(|v| v.as_ref())?;
            let paths = sg_vector_network::vector_network_to_svg_paths(
                vector_network_to_json(net),
                json!(2),
            )
            .ok()?;
            Some(paths.concat())
        }
        _ => None,
    }
}

pub fn shape_with_text_outline_path(node: &SceneNode) -> String {
    let kind = node
        .shape_with_text_type
        .value()
        .copied()
        .unwrap_or(scene_graph::types::ShapeWithTextType::Square);
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    let cr = node.corner_radius.value().copied().unwrap_or(0.0);
    let geom = shape_with_text_geometry(kind, w, h, cr);
    outline_svg_path(&geom.outline, &mut round2)
}

pub fn shape_with_text_details_path(node: &SceneNode) -> Option<String> {
    let kind = node
        .shape_with_text_type
        .value()
        .copied()
        .unwrap_or(scene_graph::types::ShapeWithTextType::Square);
    let w = node.width.value().copied().unwrap_or(0.0);
    let h = node.height.value().copied().unwrap_or(0.0);
    let geom = shape_with_text_geometry(kind, w, h, 0.0);
    if geom.details.is_empty() {
        None
    } else {
        Some(outline_svg_path(&geom.details, &mut round2))
    }
}
