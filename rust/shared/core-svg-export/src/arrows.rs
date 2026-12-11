//! `packages/core/src/io/formats/svg/arrows.ts` and `vector/path-helpers.ts` open segments.

use std::collections::{HashMap, HashSet};

use scene_graph::scene::geometry::arrow_caps::{
    SHAFT_TRIM, arrow_lines_wings, circle_cap_radius, cubic_at, cubic_head, diamond_cap_points,
    equilateral_arrow_points, head_axes, is_arrow_cap, triangle_cap_points,
};
use scene_graph::types::{
    SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap, VectorNetwork, VectorSegment, VectorVertex,
};

use crate::node::{AttrVal, SvgNode, svg};
use crate::paths::{PathSink, SvgPathSink, fmt2, round2};

/// The error a network read raises, as the JS TypeError the original throws at the first
/// property read of a missing vertex (fractional or out-of-range segment indexes included).
pub const VERTEX_TYPEERROR: &str = "TypeError: Cannot read properties of undefined (reading 'x')";

thread_local! {
    static NETWORK_ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Clears a previous draw's network error; every top-level render calls this first.
pub fn clear_network_error() {
    NETWORK_ERROR.with(|slot| *slot.borrow_mut() = None);
}

/// The network error recorded during the last render, taken so the next render starts clean.
pub fn take_network_error() -> Option<String> {
    NETWORK_ERROR.with(|slot| slot.borrow_mut().take())
}

/// Records the TypeError JS throws on a missing vertex; the first one is the one reported.
pub fn record_network_error() {
    NETWORK_ERROR.with(|slot| {
        if slot.borrow().is_none() {
            *slot.borrow_mut() = Some(VERTEX_TYPEERROR.to_owned());
        }
    });
}

/// `vertices[index]` as JS reads it: `undefined` for a missing, fractional, negative, NaN or
/// infinite index, which is a TypeError at the first property read.
pub fn vertex_at(vertices: &[VectorVertex], index: f64) -> Option<&VectorVertex> {
    let valid = index.trunc() == index && index >= 0.0 && (index as usize) < vertices.len();
    if !valid {
        record_network_error();
        return None;
    }
    Some(&vertices[index as usize])
}

/// A stand-in vertex so a recorded error leaves the rest of the geometry harmless.
fn zero_vertex() -> VectorVertex {
    VectorVertex {
        corner_radius: scene_graph::types::Field::Absent,
        handle_mirroring: scene_graph::types::Field::Absent,
        stroke_cap: scene_graph::types::Field::Absent,
        stroke_join: scene_graph::types::Field::Absent,
        x: 0.0,
        y: 0.0,
    }
}

/// Whether every segment of a drawn network names a vertex; records the TypeError otherwise.
pub fn network_has_vertices(network: &VectorNetwork) -> bool {
    let vertices = &network.vertices;
    let valid =
        |index: f64| index.trunc() == index && index >= 0.0 && (index as usize) < vertices.len();
    let whole = network
        .segments
        .iter()
        .all(|segment| valid(segment.start) && valid(segment.end));
    if !whole {
        record_network_error();
    }
    whole
}

pub struct ArrowEndpoint {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub cap: StrokeCap,
}

fn is_trimmed_cap(cap: StrokeCap) -> bool {
    matches!(cap, StrokeCap::TriangleFilled | StrokeCap::ArrowEquilateral)
}

/// A vector vertex's cap is a plain string (`VectorVertex.strokeCap`), which may name no enum case.
fn vertex_cap_text(vertex: &VectorVertex) -> Option<String> {
    vertex.stroke_cap.value().and_then(|cap| cap.to_rust())
}

fn cap_from_text(text: &str) -> Option<StrokeCap> {
    StrokeCap::ALL.into_iter().find(|cap| cap.as_str() == text)
}

pub fn loose_segments(network: &VectorNetwork) -> Vec<VectorSegment> {
    let mut in_region = HashSet::new();
    for region in &network.regions {
        for lp in &region.loops {
            for &seg in lp {
                in_region.insert(seg as usize);
            }
        }
    }
    network
        .segments
        .iter()
        .enumerate()
        .filter(|(i, _)| !in_region.contains(i))
        .map(|(_, s)| s.clone())
        .collect()
}

/// A whole index inside `degrees`, as JS array indexing sees one; a fractional, negative or
/// out-of-range index has no slot, so its degree reads `undefined` and never equals 1.
fn degree_slot(index: f64, len: usize) -> Option<usize> {
    (index.trunc() == index && index >= 0.0 && (index as usize) < len).then_some(index as usize)
}

fn open_arrow_ends(network: &VectorNetwork, fallback: StrokeCap) -> Vec<(usize, bool, StrokeCap)> {
    let mut degrees = vec![0usize; network.vertices.len()];
    for seg in &network.segments {
        for index in [seg.start, seg.end] {
            if let Some(slot) = degree_slot(index, degrees.len()) {
                degrees[slot] += 1;
            }
        }
    }
    let mut ends = Vec::new();
    for (n, seg) in network.segments.iter().enumerate() {
        for (idx, at_end) in [(seg.start, false), (seg.end, true)] {
            let degree = degree_slot(idx, degrees.len()).and_then(|slot| degrees.get(slot));
            if degree != Some(&1) {
                continue;
            }
            let text = vertex_at(&network.vertices, idx)
                .and_then(vertex_cap_text)
                .unwrap_or_else(|| fallback.as_str().to_owned());
            if is_arrow_cap(&text)
                && let Some(cap) = cap_from_text(&text)
            {
                ends.push((n, at_end, cap));
            }
        }
    }
    ends
}

pub fn has_trimmed_shaft(network: &VectorNetwork, fallback: StrokeCap) -> bool {
    if is_trimmed_cap(fallback) {
        return true;
    }
    network.vertices.iter().any(|v| {
        v.stroke_cap
            .value()
            .and_then(|cap| cap.to_rust())
            .is_some_and(|text| cap_from_text(&text).is_some_and(is_trimmed_cap))
    })
}

fn trim_segment_end(network: &mut VectorNetwork, n: usize, at_end: bool, distance: f64) {
    let seg = &network.segments[n];
    let (from_idx, to_idx) = if at_end {
        (seg.start, seg.end)
    } else {
        (seg.end, seg.start)
    };
    let Some(from) = vertex_at(&network.vertices, from_idx) else {
        return;
    };
    let Some(to) = vertex_at(&network.vertices, to_idx) else {
        return;
    };
    // `vertex_at` accepted `to_idx`, so it names a vertex.
    let to_index = to_idx as usize;
    let (out_t, back_t) = if at_end {
        (seg.tangent_start.clone(), seg.tangent_end.clone())
    } else {
        (seg.tangent_end.clone(), seg.tangent_start.clone())
    };
    let (fx, fy) = (from.x, from.y);
    let (tx, ty) = (to.x, to.y);
    let cubic = [
        (fx, fy),
        (fx + out_t.x, fy + out_t.y),
        (tx + back_t.x, ty + back_t.y),
        (tx, ty),
    ];
    let length = (tx - fx).hypot(ty - fy);
    if length <= distance {
        return;
    }
    let straight = out_t.x == 0.0 && out_t.y == 0.0 && back_t.x == 0.0 && back_t.y == 0.0;
    let (tip, tangents) = if straight {
        let keep = (length - distance) / length;
        ((fx + (tx - fx) * keep, fy + (ty - fy) * keep), None)
    } else {
        let mut low = 0.0;
        let mut high = 1.0;
        for _ in 0..40 {
            let t = (low + high) / 2.0;
            let (px, py) = cubic_at(&cubic, t);
            if (px - tx).hypot(py - ty) > distance {
                low = t;
            } else {
                high = t;
            }
        }
        let [_, c1, c2, tip] = cubic_head(&cubic, low);
        (
            tip,
            Some((
                scene_graph::types::Vector {
                    x: c1.0 - fx,
                    y: c1.1 - fy,
                },
                scene_graph::types::Vector {
                    x: c2.0 - tip.0,
                    y: c2.1 - tip.1,
                },
            )),
        )
    };
    if let Some(vertex) = network.vertices.get_mut(to_index) {
        vertex.x = tip.0;
        vertex.y = tip.1;
    }
    if let Some((kept, trimmed)) = tangents {
        if at_end {
            network.segments[n].tangent_start = kept;
            network.segments[n].tangent_end = trimmed;
        } else {
            network.segments[n].tangent_end = kept;
            network.segments[n].tangent_start = trimmed;
        }
    }
}

pub fn trim_arrow_shafts(
    network: &VectorNetwork,
    fallback: StrokeCap,
    weight: f64,
) -> VectorNetwork {
    let mut copy = network.clone();
    for (n, at_end, cap) in open_arrow_ends(network, fallback) {
        if is_trimmed_cap(cap) {
            // A negative weight extends the shaft past its ends, as the original's trim does.
            trim_segment_end(&mut copy, n, at_end, SHAFT_TRIM * weight);
        }
    }
    copy
}

pub fn collect_arrow_endpoints(network: &VectorNetwork, fallback: StrokeCap) -> Vec<ArrowEndpoint> {
    let mut out = Vec::new();
    for (n, at_end, cap) in open_arrow_ends(network, fallback) {
        let seg = &network.segments[n];
        let (from_idx, to_idx) = if at_end {
            (seg.start, seg.end)
        } else {
            (seg.end, seg.start)
        };
        let zero = zero_vertex();
        let from = vertex_at(&network.vertices, from_idx).unwrap_or(&zero);
        let to = vertex_at(&network.vertices, to_idx).unwrap_or(&zero);
        let back_t = if at_end {
            seg.tangent_end.clone()
        } else {
            seg.tangent_start.clone()
        };
        let (dx, dy) = if back_t.x != 0.0 || back_t.y != 0.0 {
            (-back_t.x, -back_t.y)
        } else {
            (to.x - from.x, to.y - from.y)
        };
        if dx == 0.0 && dy == 0.0 {
            continue;
        }
        out.push(ArrowEndpoint {
            x: to.x,
            y: to.y,
            angle: dy.atan2(dx),
            cap,
        });
    }
    out
}

fn is_straight(seg: &VectorSegment) -> bool {
    seg.tangent_start.x == 0.0
        && seg.tangent_start.y == 0.0
        && seg.tangent_end.x == 0.0
        && seg.tangent_end.y == 0.0
}

fn add_segment_directed(
    path: &mut impl PathSink,
    seg: &VectorSegment,
    vertices: &[VectorVertex],
    forward: bool,
) {
    let zero = zero_vertex();
    let p0 = if forward {
        vertex_at(vertices, seg.start)
    } else {
        vertex_at(vertices, seg.end)
    }
    .unwrap_or(&zero);
    let p3 = if forward {
        vertex_at(vertices, seg.end)
    } else {
        vertex_at(vertices, seg.start)
    }
    .unwrap_or(&zero);
    let ts = &seg.tangent_start;
    let te = &seg.tangent_end;
    if is_straight(seg) {
        path.line_to(p3.x, p3.y);
    } else if forward {
        path.cubic_to(
            p0.x + ts.x,
            p0.y + ts.y,
            p3.x + te.x,
            p3.y + te.y,
            p3.x,
            p3.y,
        );
    } else {
        path.cubic_to(
            p0.x + te.x,
            p0.y + te.y,
            p3.x + ts.x,
            p3.y + ts.y,
            p3.x,
            p3.y,
        );
    }
}

fn find_chain_start(chain: &[usize], segments: &[VectorSegment]) -> f64 {
    if chain.len() < 2 {
        return segments[chain[0]].start;
    }
    let first = &segments[chain[0]];
    let second = &segments[chain[1]];
    if first.start == second.start || first.start == second.end {
        first.end
    } else {
        first.start
    }
}

struct RoundedCorner {
    start: (f64, f64),
    end: (f64, f64),
    handle_in: (f64, f64),
    handle_out: (f64, f64),
}

fn rounded_corner(
    from: &VectorVertex,
    corner: &VectorVertex,
    after: &VectorVertex,
    radius: f64,
) -> Option<RoundedCorner> {
    let in_len = (corner.x - from.x).hypot(corner.y - from.y);
    let out_len = (after.x - corner.x).hypot(after.y - corner.y);
    if radius <= 0.0 || in_len == 0.0 || out_len == 0.0 {
        return None;
    }
    let in_dir = ((corner.x - from.x) / in_len, (corner.y - from.y) / in_len);
    let out_dir = (
        (after.x - corner.x) / out_len,
        (after.y - corner.y) / out_len,
    );
    let dot = (in_dir.0 * out_dir.0 + in_dir.1 * out_dir.1).clamp(-1.0, 1.0);
    let turn = dot.acos();
    if turn <= 1e-6 {
        return None;
    }
    let reach = (radius * (turn / 2.0).tan())
        .min(in_len / 2.0)
        .min(out_len / 2.0);
    let arc_handle = (4.0 / 3.0) * (turn / 4.0).tan();
    let handle = arc_handle * (reach / (turn / 2.0).tan());
    let start = (corner.x - in_dir.0 * reach, corner.y - in_dir.1 * reach);
    let end = (corner.x + out_dir.0 * reach, corner.y + out_dir.1 * reach);
    Some(RoundedCorner {
        start,
        end,
        handle_in: (start.0 + in_dir.0 * handle, start.1 + in_dir.1 * handle),
        handle_out: (end.0 - out_dir.0 * handle, end.1 - out_dir.1 * handle),
    })
}

fn draw_corner(path: &mut impl PathSink, c: &RoundedCorner) {
    path.line_to(c.start.0, c.start.1);
    path.cubic_to(
        c.handle_in.0,
        c.handle_in.1,
        c.handle_out.0,
        c.handle_out.1,
        c.end.0,
        c.end.1,
    );
}

fn add_chain_to_path(
    path: &mut impl PathSink,
    chain: &[usize],
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
    corner_radius: f64,
) {
    let first = find_chain_start(chain, segments);
    let mut order = vec![first];
    for &seg_idx in chain {
        let seg = &segments[seg_idx];
        let last = *order.last().unwrap_or(&first);
        order.push(if seg.start == last {
            seg.end
        } else {
            seg.start
        });
    }
    let closed = chain.len() > 2 && order.last() == Some(&first);
    let corner_at = |index: usize| -> Option<RoundedCorner> {
        let incoming = &segments[chain[index - 1]];
        let outgoing = &segments[chain[index % chain.len()]];
        if !is_straight(incoming) || !is_straight(outgoing) {
            return None;
        }
        let zero = zero_vertex();
        let corner = vertex_at(vertices, order[index]).unwrap_or(&zero);
        rounded_corner(
            vertex_at(vertices, order[index - 1]).unwrap_or(&zero),
            corner,
            vertex_at(vertices, order[(index % chain.len()) + 1]).unwrap_or(&zero),
            corner
                .corner_radius
                .value()
                .copied()
                .unwrap_or(corner_radius),
        )
    };
    let wrap = if closed { corner_at(chain.len()) } else { None };
    let begin = wrap.as_ref().map_or_else(
        || {
            let zero = zero_vertex();
            let vertex = vertex_at(vertices, first).unwrap_or(&zero);
            (vertex.x, vertex.y)
        },
        |c| c.end,
    );
    path.move_to(begin.0, begin.1);
    for index in 0..chain.len() {
        let last = index == chain.len() - 1;
        let corner = if last { wrap.as_ref() } else { None };
        let computed;
        let corner_ref = if last {
            corner
        } else {
            computed = corner_at(index + 1);
            computed.as_ref()
        };
        if let Some(c) = corner_ref {
            draw_corner(path, c);
            continue;
        }
        let seg = &segments[chain[index]];
        add_segment_directed(path, seg, vertices, seg.start == order[index]);
    }
    if closed {
        path.close();
    }
}

fn build_chains(segments: &[VectorSegment]) -> Vec<Vec<usize>> {
    if segments.is_empty() {
        return Vec::new();
    }
    let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut key_order: Vec<usize> = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        let start = s.start as usize;
        let end = s.end as usize;
        if !adj.contains_key(&start) {
            key_order.push(start);
        }
        adj.entry(start).or_default().push(i);
        if !adj.contains_key(&end) {
            key_order.push(end);
        }
        adj.entry(end).or_default().push(i);
    }

    let mut visited = HashSet::new();
    let mut chains = Vec::new();
    let mut start_vertices: Vec<usize> = key_order
        .iter()
        .copied()
        .filter(|v| adj.get(v).is_some_and(|segs| segs.len() == 1))
        .collect();
    start_vertices.extend(segments.iter().map(|s| s.start as usize));

    for start_vertex in start_vertices {
        let mut current = start_vertex;
        let mut chain = Vec::new();
        while let Some(segs) = adj.get(&current) {
            let Some(&next_seg) = segs.iter().find(|s| !visited.contains(*s)) else {
                break;
            };
            visited.insert(next_seg);
            chain.push(next_seg);
            let seg = &segments[next_seg];
            current = if seg.start as usize == current {
                seg.end as usize
            } else {
                seg.start as usize
            };
        }
        if !chain.is_empty() {
            chains.push(chain);
        }
    }
    chains
}

pub fn add_open_segments_to_path(
    path: &mut impl PathSink,
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
    corner_radius: f64,
) {
    let mut visited = HashSet::new();
    let chains = build_chains(segments);
    for chain in &chains {
        if chain.is_empty() {
            continue;
        }
        for &seg_idx in chain {
            visited.insert(seg_idx);
        }
        add_chain_to_path(path, chain, segments, vertices, corner_radius);
    }
    for (i, seg) in segments.iter().enumerate() {
        if visited.contains(&i) {
            continue;
        }
        let zero = zero_vertex();
        let from = vertex_at(vertices, seg.start).unwrap_or(&zero);
        path.move_to(from.x, from.y);
        add_segment_directed(path, seg, vertices, true);
    }
}

fn open_stroke_path(
    node: &SceneNode,
    network: &VectorNetwork,
    stroke: Option<&Stroke>,
    loose_only: bool,
) -> String {
    let cap = stroke
        .and_then(|s| s.cap.value().copied())
        .or_else(|| node.stroke_cap.value().copied())
        .unwrap_or(StrokeCap::None);
    let trimmed = if stroke.is_some_and(|s| s.align == SceneNodeStrokeAlign::Center)
        && has_trimmed_shaft(network, cap)
    {
        let w = stroke.map_or(0.0, |s| s.weight);
        Some(trim_arrow_shafts(network, cap, w))
    } else {
        None
    };
    let active = trimmed.as_ref().unwrap_or(network);
    let segments = if loose_only {
        loose_segments(active)
    } else {
        active.segments.clone()
    };
    let cr = node.corner_radius.value().copied().unwrap_or(0.0);
    let mut sink = SvgPathSink::new();
    add_open_segments_to_path(&mut sink, &segments, &active.vertices, cr);
    sink.into_string()
}

pub fn open_path_elements(
    node: &SceneNode,
    network: &VectorNetwork,
    common: &[(String, AttrVal)],
    loose_only: bool,
) -> Vec<SvgNode> {
    let stroke = node
        .strokes
        .value()
        .and_then(|list| list.iter().find(|s| s.visible));
    let d = open_stroke_path(node, network, stroke, loose_only);
    let whole = open_stroke_path(node, network, None, loose_only);
    let make_path = |path_d: String, attrs: &[(String, AttrVal)]| {
        let mut node = svg("path", vec![("d", Some(AttrVal::Str(path_d)))], Vec::new());
        for (k, v) in attrs {
            node.set_attr(k, v.clone());
        }
        node
    };
    if d == whole {
        return vec![make_path(d, common)];
    }
    let mut shaft = make_path(d, common);
    shaft.set_attr("fill", AttrVal::Str("none".into()));
    if common
        .iter()
        .any(|(k, v)| k == "fill" && v.as_str() == "none")
    {
        return vec![shaft];
    }
    let fill_attrs: Vec<(String, AttrVal)> = common
        .iter()
        .filter(|(k, _)| {
            !matches!(
                k.as_str(),
                "stroke"
                    | "stroke-width"
                    | "stroke-opacity"
                    | "stroke-linecap"
                    | "stroke-linejoin"
                    | "stroke-dasharray"
            )
        })
        .cloned()
        .collect();
    vec![make_path(whole, &fill_attrs), shaft]
}

fn polygon_data(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        out.push(if i == 0 { 'M' } else { 'L' });
        out.push_str(&format!("{} {}", fmt2(x), fmt2(y)));
    }
    out.push('Z');
    out
}

fn head_element(
    endpoint: &ArrowEndpoint,
    weight: f64,
    stroke_attrs: &[(String, AttrVal)],
) -> SvgNode {
    let color = stroke_attrs
        .iter()
        .find(|(k, _)| k == "stroke")
        .map(|(_, v)| v.clone());
    let opacity = stroke_attrs
        .iter()
        .find(|(k, _)| k == "stroke-opacity")
        .map(|(_, v)| v.clone());
    let filled = |points: &[(f64, f64)]| {
        svg(
            "path",
            vec![
                ("d", Some(AttrVal::Str(polygon_data(points)))),
                ("fill", color.clone()),
                ("fill-opacity", opacity.clone()),
            ],
            Vec::new(),
        )
    };
    let _ = head_axes;
    match endpoint.cap {
        StrokeCap::ArrowLines => {
            let [w1, w2] = arrow_lines_wings(endpoint.x, endpoint.y, endpoint.angle, weight);
            let pt = |(px, py): (f64, f64)| format!("{} {}", fmt2(px), fmt2(py));
            svg(
                "path",
                vec![
                    (
                        "d",
                        Some(AttrVal::Str(format!(
                            "M{}L{}L{}",
                            pt(w1),
                            pt((endpoint.x, endpoint.y)),
                            pt(w2)
                        ))),
                    ),
                    ("fill", Some(AttrVal::Str("none".into()))),
                    ("stroke", color),
                    ("stroke-opacity", opacity),
                    ("stroke-width", Some(AttrVal::Num(round2(weight)))),
                    ("stroke-linecap", Some(AttrVal::Str("round".into()))),
                    ("stroke-linejoin", Some(AttrVal::Str("round".into()))),
                ],
                Vec::new(),
            )
        }
        StrokeCap::CircleFilled => svg(
            "circle",
            vec![
                ("cx", Some(AttrVal::Num(round2(endpoint.x)))),
                ("cy", Some(AttrVal::Num(round2(endpoint.y)))),
                ("r", Some(AttrVal::Num(round2(circle_cap_radius(weight))))),
                ("fill", color),
                ("fill-opacity", opacity),
            ],
            Vec::new(),
        ),
        StrokeCap::ArrowEquilateral => filled(&equilateral_arrow_points(
            endpoint.x,
            endpoint.y,
            endpoint.angle,
            weight,
        )),
        StrokeCap::TriangleFilled => filled(&triangle_cap_points(
            endpoint.x,
            endpoint.y,
            endpoint.angle,
            weight,
        )),
        _ => filled(&diamond_cap_points(
            endpoint.x,
            endpoint.y,
            endpoint.angle,
            weight,
        )),
    }
}

pub fn arrow_head_elements(
    node: &SceneNode,
    network: &VectorNetwork,
    stroke: Option<&Stroke>,
    stroke_attrs: &[(String, AttrVal)],
) -> Vec<SvgNode> {
    let Some(s) = stroke else {
        return Vec::new();
    };
    let has_stroke = stroke_attrs
        .iter()
        .find(|(k, _)| k == "stroke")
        .is_some_and(|(_, v)| v.as_str() != "none");
    if !has_stroke {
        return Vec::new();
    }
    let cap = s
        .cap
        .value()
        .copied()
        .or_else(|| node.stroke_cap.value().copied())
        .unwrap_or(StrokeCap::None);
    collect_arrow_endpoints(network, cap)
        .iter()
        .map(|ep| head_element(ep, s.weight, stroke_attrs))
        .collect()
}

pub fn vector_arrow_heads(
    node: &SceneNode,
    network: &VectorNetwork,
    stroke_attrs: &[(String, AttrVal)],
) -> Vec<SvgNode> {
    let stroke = node
        .strokes
        .value()
        .and_then(|list| list.iter().find(|s| s.visible));
    arrow_head_elements(node, network, stroke, stroke_attrs)
}
