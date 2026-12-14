//! `packages/core/src/vector/{index,path-helpers,centerline}.ts`: a vector network as the paths
//! the renderer draws, saved geometry blobs as paths, and the centre line a dashed vector stroke
//! runs along.

pub mod arrows;
pub mod cache;
/// `packages/scene-graph/src/shape-with-text/geometry.ts`, copied from `core-svg-export`'s private
/// module because the renderer needs the same outline and details.
pub mod shape_with_text;

use std::collections::{HashMap, HashSet};

use ferrigura_jsmath::{hypot, node::acos, node::atan2};
use scene_graph::scene::coordinate::{js_max, js_min};
use scene_graph::types::{
    ArcData, VectorNetwork, VectorRegion, VectorSegment, VectorVertex, WindingRule,
};
use skia_safe::{Path, PathBuilder, PathFillType, Point, Rect};

/// The message JS throws reading a vertex of a segment that does not name one, as the first
/// property read of `undefined`.
pub const VERTEX_TYPEERROR: &str = "TypeError: Cannot read properties of undefined (reading 'x')";

/// `FULL_TURN` (`geometry/handles/arc.ts:25`).
pub const FULL_TURN: f64 = 2.0 * std::f64::consts::PI;
/// `WHOLE_TOLERANCE` (`geometry/handles/arc.ts:27`).
pub const WHOLE_TOLERANCE: f64 = (0.01 * std::f64::consts::PI) / 180.0;

/// `isWholeArc(arc)` (`geometry/handles/arc.ts:35`).
pub fn is_whole_arc(arc: &ArcData) -> bool {
    (arc.ending_angle - arc.starting_angle).abs() >= FULL_TURN - WHOLE_TOLERANCE
}

/// `fillType(ck, windingRule)` (`vector/index.ts:53`).
fn fill_type(winding_rule: &WindingRule) -> PathFillType {
    match winding_rule {
        WindingRule::Evenodd => PathFillType::EvenOdd,
        WindingRule::Nonzero => PathFillType::Winding,
    }
}

/// A JS array read at a number index: the entry, or the TypeError reading one of its fields.
fn at<T>(items: &[T], index: f64) -> Result<&T, String> {
    if index.trunc() != index || index < 0.0 {
        return Err(VERTEX_TYPEERROR.to_owned());
    }
    items
        .get(index as usize)
        .ok_or_else(|| VERTEX_TYPEERROR.to_owned())
}

fn vertex_at(vertices: &[VectorVertex], index: f64) -> Result<&VectorVertex, String> {
    at(vertices, index)
}

fn segment_at(segments: &[VectorSegment], index: f64) -> Result<&VectorSegment, String> {
    at(segments, index)
}

/// `isStraight(seg)` with the zero tangents a line stores.
fn is_straight(segment: &VectorSegment) -> bool {
    let ts = &segment.tangent_start;
    let te = &segment.tangent_end;
    ts.x == 0.0 && ts.y == 0.0 && te.x == 0.0 && te.y == 0.0
}

/// `addSegmentDirected(path, seg, vertices, forward)` (`path-helpers.ts:9`).
pub fn add_segment_directed(
    builder: &mut PathBuilder,
    segment: &VectorSegment,
    vertices: &[VectorVertex],
    forward: bool,
) -> Result<(), String> {
    let p0 = vertex_at(vertices, if forward { segment.start } else { segment.end })?;
    let p3 = vertex_at(vertices, if forward { segment.end } else { segment.start })?;
    let ts = &segment.tangent_start;
    let te = &segment.tangent_end;
    if is_straight(segment) {
        builder.line_to(Point::new(p3.x as f32, p3.y as f32));
    } else if forward {
        builder.cubic_to(
            Point::new((p0.x + ts.x) as f32, (p0.y + ts.y) as f32),
            Point::new((p3.x + te.x) as f32, (p3.y + te.y) as f32),
            Point::new(p3.x as f32, p3.y as f32),
        );
    } else {
        builder.cubic_to(
            Point::new((p0.x + te.x) as f32, (p0.y + te.y) as f32),
            Point::new((p3.x + ts.x) as f32, (p3.y + ts.y) as f32),
            Point::new(p3.x as f32, p3.y as f32),
        );
    }
    Ok(())
}

/// `findChainStart(chain, segments)` (`path-helpers.ts:25`).
pub fn find_chain_start(chain: &[usize], segments: &[VectorSegment]) -> f64 {
    let first = &segments[chain[0]];
    if chain.len() < 2 {
        return first.start;
    }
    let second = &segments[chain[1]];
    if first.start == second.start || first.start == second.end {
        return first.end;
    }
    first.start
}

/// A corner rounded between two straight runs: where the arc starts and ends, and its handles.
#[derive(Clone, Copy)]
struct RoundedCorner {
    start: (f64, f64),
    end: (f64, f64),
    handle_in: (f64, f64),
    handle_out: (f64, f64),
}

/// `arcHandle(angle)` (`path-helpers.ts:118`).
fn arc_handle(angle: f64) -> f64 {
    (4.0 / 3.0) * ferrigura_jsmath::node::tan(angle / 4.0)
}

/// `roundedCorner(from, corner, after, radius)` (`path-helpers.ts:132`).
fn rounded_corner(
    from: &VectorVertex,
    corner: &VectorVertex,
    after: &VectorVertex,
    radius: f64,
) -> Option<RoundedCorner> {
    let in_length = hypot(corner.x - from.x, corner.y - from.y);
    let out_length = hypot(after.x - corner.x, after.y - corner.y);
    if radius <= 0.0 || in_length == 0.0 || out_length == 0.0 {
        return None;
    }
    let in_dir = (
        (corner.x - from.x) / in_length,
        (corner.y - from.y) / in_length,
    );
    let out_dir = (
        (after.x - corner.x) / out_length,
        (after.y - corner.y) / out_length,
    );
    let turn = acos(js_max(
        -1.0,
        js_min(1.0, in_dir.0 * out_dir.0 + in_dir.1 * out_dir.1),
    ));
    if turn <= 1e-6 {
        return None;
    }
    let reach = js_min(
        js_min(
            radius * ferrigura_jsmath::node::tan(turn / 2.0),
            in_length / 2.0,
        ),
        out_length / 2.0,
    );
    let handle = arc_handle(turn) * (reach / ferrigura_jsmath::node::tan(turn / 2.0));
    let start = (corner.x - in_dir.0 * reach, corner.y - in_dir.1 * reach);
    let end = (corner.x + out_dir.0 * reach, corner.y + out_dir.1 * reach);
    Some(RoundedCorner {
        start,
        end,
        handle_in: (start.0 + in_dir.0 * handle, start.1 + in_dir.1 * handle),
        handle_out: (end.0 - out_dir.0 * handle, end.1 - out_dir.1 * handle),
    })
}

/// `drawCorner(path, corner)` (`path-helpers.ts:158`).
fn draw_corner(builder: &mut PathBuilder, corner: &RoundedCorner) {
    builder.line_to(Point::new(corner.start.0 as f32, corner.start.1 as f32));
    builder.cubic_to(
        Point::new(corner.handle_in.0 as f32, corner.handle_in.1 as f32),
        Point::new(corner.handle_out.0 as f32, corner.handle_out.1 as f32),
        Point::new(corner.end.0 as f32, corner.end.1 as f32),
    );
}

/// `addLoopToPath(path, loop, segments, vertices, cornerRadius)` (`path-helpers.ts:36`).
pub fn add_loop_to_path(
    builder: &mut PathBuilder,
    loop_: &[f64],
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
    corner_radius: f64,
) -> Result<(), String> {
    if loop_.is_empty() {
        return Ok(());
    }
    let first = segment_at(segments, loop_[0])?;
    let mut current = if loop_.len() == 1 {
        first.start
    } else {
        let second = segment_at(segments, loop_[1])?;
        if first.end == second.start || first.end == second.end {
            first.start
        } else {
            first.end
        }
    };
    let mut order = vec![current];
    for index in loop_ {
        let segment = segment_at(segments, *index)?;
        current = if segment.start == current {
            segment.end
        } else {
            segment.start
        };
        order.push(current);
    }
    let corner_at = |index: usize| -> Result<Option<RoundedCorner>, String> {
        let incoming = segment_at(segments, loop_[(index + loop_.len() - 1) % loop_.len()])?;
        let outgoing = segment_at(segments, loop_[index % loop_.len()])?;
        if !is_straight(incoming) || !is_straight(outgoing) {
            return Ok(None);
        }
        let corner = vertex_at(vertices, order[index])?;
        let before = vertex_at(vertices, order[(index + loop_.len() - 1) % loop_.len()])?;
        let after = vertex_at(vertices, order[(index + 1) % loop_.len()])?;
        Ok(rounded_corner(
            before,
            corner,
            after,
            corner
                .corner_radius
                .value()
                .copied()
                .unwrap_or(corner_radius),
        ))
    };
    let wrap = corner_at(loop_.len())?;
    let begin = match &wrap {
        Some(corner) => corner.end,
        None => {
            let first_vertex = vertex_at(vertices, order[0])?;
            (first_vertex.x, first_vertex.y)
        }
    };
    builder.move_to(Point::new(begin.0 as f32, begin.1 as f32));
    for index in 0..loop_.len() {
        let last = index == loop_.len() - 1;
        let corner = if last { wrap } else { corner_at(index + 1)? };
        if let Some(corner) = corner {
            draw_corner(builder, &corner);
            continue;
        }
        let segment = segment_at(segments, loop_[index])?;
        add_segment_directed(builder, segment, vertices, segment.start == order[index])?;
    }
    builder.close();
    Ok(())
}

/// `addChainToPath(path, chain, segments, vertices, cornerRadius)` (`path-helpers.ts:172`).
fn add_chain_to_path(
    builder: &mut PathBuilder,
    chain: &[usize],
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
    corner_radius: f64,
) -> Result<(), String> {
    let first = find_chain_start(chain, segments);
    let mut order = vec![first];
    for index in chain {
        let segment = &segments[*index];
        let last = *order.last().unwrap_or(&first);
        order.push(if segment.start == last {
            segment.end
        } else {
            segment.start
        });
    }
    let closed = chain.len() > 2 && order.last() == Some(&first);
    let corner_at = |index: usize| -> Result<Option<RoundedCorner>, String> {
        let incoming = &segments[chain[index - 1]];
        let outgoing = &segments[chain[index % chain.len()]];
        if !is_straight(incoming) || !is_straight(outgoing) {
            return Ok(None);
        }
        let corner = vertex_at(vertices, order[index])?;
        let before = vertex_at(vertices, order[index - 1])?;
        let after = vertex_at(vertices, order[(index % chain.len()) + 1])?;
        Ok(rounded_corner(
            before,
            corner,
            after,
            corner
                .corner_radius
                .value()
                .copied()
                .unwrap_or(corner_radius),
        ))
    };
    let wrap = if closed {
        corner_at(chain.len())?
    } else {
        None
    };
    let begin = match &wrap {
        Some(corner) => corner.end,
        None => {
            let first_vertex = vertex_at(vertices, first)?;
            (first_vertex.x, first_vertex.y)
        }
    };
    builder.move_to(Point::new(begin.0 as f32, begin.1 as f32));
    for index in 0..chain.len() {
        let last = index == chain.len() - 1;
        let corner = if last { wrap } else { corner_at(index + 1)? };
        if let Some(corner) = corner {
            draw_corner(builder, &corner);
            continue;
        }
        let segment = &segments[chain[index]];
        add_segment_directed(builder, segment, vertices, segment.start == order[index])?;
    }
    if closed {
        builder.close();
    }
    Ok(())
}

/// `addOpenSegmentsToPath(path, segments, vertices, cornerRadius)` (`path-helpers.ts:217`).
pub fn add_open_segments_to_path(
    builder: &mut PathBuilder,
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
    corner_radius: f64,
) -> Result<(), String> {
    let mut visited = HashSet::new();
    let chains = build_chains(segments);
    for chain in &chains {
        if chain.is_empty() {
            continue;
        }
        for index in chain {
            visited.insert(*index);
        }
        add_chain_to_path(builder, chain, segments, vertices, corner_radius)?;
    }
    for (index, segment) in segments.iter().enumerate() {
        if visited.contains(&index) {
            continue;
        }
        let start = vertex_at(vertices, segment.start)?;
        builder.move_to(Point::new(start.x as f32, start.y as f32));
        add_segment_directed(builder, segment, vertices, true)?;
    }
    Ok(())
}

/// `buildChains(segments)` (`path-helpers.ts:237`): open runs first, each closed loop whole.
pub fn build_chains(segments: &[VectorSegment]) -> Vec<Vec<usize>> {
    if segments.is_empty() {
        return Vec::new();
    }
    // A JS Map keeps insertion order, which decides the order the chains are drawn in: the first
    // vertex each segment touches, then the rest.
    let mut order: Vec<usize> = Vec::new();
    let mut adjacent: HashMap<usize, Vec<usize>> = HashMap::new();
    let meet = |vertex: usize, segment: usize, adjacent: &mut HashMap<usize, Vec<usize>>| {
        let list = adjacent.entry(vertex).or_default();
        list.push(segment);
    };
    for (index, segment) in segments.iter().enumerate() {
        for vertex in [segment.start, segment.end] {
            let vertex_index = vertex as usize;
            let first_time = !adjacent.contains_key(&vertex_index);
            meet(vertex_index, index, &mut adjacent);
            if first_time {
                order.push(vertex_index);
            }
        }
    }
    let mut visited = HashSet::new();
    let mut chains = Vec::new();
    let mut start_vertices: Vec<usize> = order
        .iter()
        .copied()
        .filter(|vertex| adjacent.get(vertex).is_some_and(|list| list.len() == 1))
        .collect();
    start_vertices.extend(segments.iter().map(|segment| segment.start as usize));
    for start_vertex in start_vertices {
        let mut current = start_vertex;
        let mut chain = Vec::new();
        while let Some(list) = adjacent.get(&current) {
            let Some(next) = list.iter().copied().find(|index| !visited.contains(index)) else {
                break;
            };
            visited.insert(next);
            chain.push(next);
            let segment = &segments[next];
            current = if segment.start as usize == current {
                segment.end as usize
            } else {
                segment.start as usize
            };
        }
        if !chain.is_empty() {
            chains.push(chain);
        }
    }
    chains
}

/// `StrokeRun` (`path-helpers.ts:303`): a stretch of a network's segments stroked as one contour.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeRun {
    /// The vertex the run starts at.
    pub start: usize,
    /// Segment indices in drawing order.
    pub segments: Vec<usize>,
    /// Whether the run comes back to its start.
    pub closed: bool,
}

/// `strokeRuns(segments)` (`path-helpers.ts:315`).
pub fn stroke_runs(segments: &[VectorSegment]) -> Result<Vec<StrokeRun>, String> {
    let mut incident: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, segment) in segments.iter().enumerate() {
        incident
            .entry(segment.start as usize)
            .or_default()
            .push(index);
        if segment.end != segment.start {
            incident
                .entry(segment.end as usize)
                .or_default()
                .push(index);
        }
    }
    let across = |index: usize, vertex: usize| -> usize {
        if segments[index].start as usize == vertex {
            segments[index].end as usize
        } else {
            segments[index].start as usize
        }
    };
    let extend = |mut vertex: usize,
                  mut from: usize,
                  used: &mut HashSet<usize>,
                  add: &mut dyn FnMut(usize)|
     -> usize {
        loop {
            let Some(meeting) = incident.get(&vertex) else {
                return vertex;
            };
            if meeting.len() != 2 {
                return vertex;
            }
            let next = if meeting[0] == from {
                meeting[1]
            } else {
                meeting[0]
            };
            if used.contains(&next) {
                return vertex;
            }
            used.insert(next);
            add(next);
            vertex = across(next, vertex);
            from = next;
        }
    };
    let mut used = HashSet::new();
    let mut runs = Vec::new();
    for (first, segment) in segments.iter().enumerate() {
        if used.contains(&first) {
            continue;
        }
        used.insert(first);
        let mut run = vec![first];
        let end = extend(segment.end as usize, first, &mut used, &mut |index| {
            run.push(index)
        });
        if end == segment.start as usize {
            runs.push(StrokeRun {
                start: segment.start as usize,
                segments: run,
                closed: true,
            });
            continue;
        }
        let mut before = Vec::new();
        let start = extend(segment.start as usize, first, &mut used, &mut |index| {
            before.push(index)
        });
        before.reverse();
        before.extend(run);
        runs.push(StrokeRun {
            start,
            segments: before,
            closed: start == end,
        });
    }
    Ok(runs)
}

/// `addStrokeRunToPath(path, run, segments, vertices)` (`path-helpers.ts:341`).
pub fn add_stroke_run_to_path(
    builder: &mut PathBuilder,
    run: &StrokeRun,
    segments: &[VectorSegment],
    vertices: &[VectorVertex],
) -> Result<(), String> {
    let mut current = run.start;
    let start = vertex_at(vertices, current as f64)?;
    builder.move_to(Point::new(start.x as f32, start.y as f32));
    for index in &run.segments {
        let segment = &segments[*index];
        let forward = segment.start as usize == current;
        add_segment_directed(builder, segment, vertices, forward)?;
        current = if forward {
            segment.end as usize
        } else {
            segment.start as usize
        };
    }
    if run.closed {
        builder.close();
    }
    Ok(())
}

/// `vectorNetworkToPath(ck, network, cornerRadius)` (`vector/index.ts:62`): a path per region, then
/// one for the segments no region claims.
pub fn vector_network_to_path(
    network: &VectorNetwork,
    corner_radius: f64,
) -> Result<Vec<Path>, String> {
    let VectorNetwork {
        vertices,
        segments,
        regions,
    } = network;
    if !regions.is_empty() {
        let mut paths = Vec::new();
        let mut region_segment_indexes: HashSet<u64> = HashSet::new();
        for region in regions {
            let mut builder = PathBuilder::new();
            for loop_ in &region.loops {
                for index in loop_ {
                    region_segment_indexes.insert(index.to_bits());
                }
                add_loop_to_path(&mut builder, loop_, segments, vertices, corner_radius)?;
            }
            let mut path = builder.detach();
            path.set_fill_type(fill_type(&region.winding_rule));
            paths.push(path);
        }
        let open: Vec<VectorSegment> = segments
            .iter()
            .enumerate()
            .filter(|(index, _)| !region_segment_indexes.contains(&(*index as f64).to_bits()))
            .map(|(_, segment)| segment.clone())
            .collect();
        if !open.is_empty() {
            let mut builder = PathBuilder::new();
            add_open_segments_to_path(&mut builder, &open, vertices, corner_radius)?;
            paths.push(builder.detach());
        }
        return Ok(paths);
    }
    let mut builder = PathBuilder::new();
    add_open_segments_to_path(&mut builder, segments, vertices, corner_radius)?;
    Ok(vec![builder.detach()])
}

/// `isOpenVectorNetwork(network)` (`vector/connectivity.ts:111`): any vertex used by exactly one
/// segment.
pub fn is_open_vector_network(network: &VectorNetwork) -> bool {
    let mut counts = vec![0u16; network.vertices.len()];
    let mut touch = |index: f64| {
        if let Some(count) = counts.get_mut(index as usize) {
            *count = count.wrapping_add(1);
        }
    };
    for segment in &network.segments {
        touch(segment.start);
        touch(segment.end);
    }
    counts.contains(&1)
}

/// `CMD_CLOSE` (`vector/index.ts:101`).
const CMD_CLOSE: u8 = 0;
const CMD_MOVE_TO: u8 = 1;
const CMD_LINE_TO: u8 = 2;
const CMD_QUAD_TO: u8 = 3;
const CMD_CUBIC_TO: u8 = 4;

fn read_f32(blob: &[u8], offset: usize) -> Option<f32> {
    let end = offset.checked_add(4)?;
    let bytes = blob.get(offset..end)?;
    Some(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// `geometryBlobToPath(ck, blob, windingRule)` (`vector/index.ts:103`): the commands a saved
/// geometry blob holds, as a path.
pub fn geometry_blob_to_path(blob: &[u8], winding_rule: &WindingRule) -> Path {
    let mut builder = PathBuilder::new();
    let mut offset = 0usize;
    while offset < blob.len() {
        let cmd = blob[offset];
        offset += 1;
        match cmd {
            CMD_CLOSE => {
                builder.close();
            }
            CMD_MOVE_TO | CMD_LINE_TO => {
                let Some((x, y)) = read_f32(blob, offset).zip(read_f32(blob, offset + 4)) else {
                    return builder.detach();
                };
                offset += 8;
                if cmd == CMD_MOVE_TO {
                    builder.move_to(Point::new(x, y));
                } else {
                    builder.line_to(Point::new(x, y));
                }
            }
            CMD_QUAD_TO => {
                let Some((x1, y1)) = read_f32(blob, offset).zip(read_f32(blob, offset + 4)) else {
                    return builder.detach();
                };
                let Some((x, y)) = read_f32(blob, offset + 8).zip(read_f32(blob, offset + 12))
                else {
                    return builder.detach();
                };
                offset += 16;
                builder.quad_to(Point::new(x1, y1), Point::new(x, y));
            }
            CMD_CUBIC_TO => {
                let Some((x1, y1)) = read_f32(blob, offset).zip(read_f32(blob, offset + 4)) else {
                    return builder.detach();
                };
                let Some((x2, y2)) = read_f32(blob, offset + 8).zip(read_f32(blob, offset + 12))
                else {
                    return builder.detach();
                };
                let Some((x, y)) = read_f32(blob, offset + 16).zip(read_f32(blob, offset + 20))
                else {
                    return builder.detach();
                };
                offset += 24;
                builder.cubic_to(Point::new(x1, y1), Point::new(x2, y2), Point::new(x, y));
            }
            _ => return builder.detach(),
        }
    }
    let mut path = builder.detach();
    path.set_fill_type(fill_type(winding_rule));
    path
}

/// A circle through a crescent's midpoints: `fitCircleArc`'s result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircleArc {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub start_angle_deg: f64,
    pub sweep_deg: f64,
}

/// `fitCircleArc(pts)` (`vector/centerline.ts:8`).
pub fn fit_circle_arc(points: &[(f64, f64)]) -> Option<CircleArc> {
    if points.len() < 3 {
        return None;
    }
    let p1 = points[0];
    let p2 = points[points.len() / 2];
    let p3 = points[points.len() - 1];
    let ax = p2.0 - p1.0;
    let ay = p2.1 - p1.1;
    let bx = p3.0 - p1.0;
    let by = p3.1 - p1.1;
    let d = 2.0 * (ax * by - ay * bx);
    if d.abs() < 1e-6 {
        return None;
    }
    let sq_a = ax * ax + ay * ay;
    let sq_b = bx * bx + by * by;
    let ux = (by * sq_a - ay * sq_b) / d;
    let uy = (ax * sq_b - bx * sq_a) / d;
    let cx = p1.0 + ux;
    let cy = p1.1 + uy;
    let r = hypot(ux, uy);
    if !r.is_finite() || r <= 0.0 {
        return None;
    }
    let tolerance = js_max(0.5, r * 0.01);
    for point in points {
        if (hypot(point.0 - cx, point.1 - cy) - r).abs() > tolerance {
            return None;
        }
    }
    let start_angle_deg = (atan2(p1.1 - cy, p1.0 - cx) * 180.0) / std::f64::consts::PI;
    let end_angle_deg = (atan2(p3.1 - cy, p3.0 - cx) * 180.0) / std::f64::consts::PI;
    let mid_angle_deg = (atan2(p2.1 - cy, p2.0 - cx) * 180.0) / std::f64::consts::PI;
    let norm = |angle: f64| ((angle % 360.0) + 360.0) % 360.0;
    let sweep_cw = norm(end_angle_deg - start_angle_deg);
    let sweep_ccw = -norm(start_angle_deg - end_angle_deg);
    let mid_on_cw = norm(mid_angle_deg - start_angle_deg) <= sweep_cw;
    Some(CircleArc {
        cx,
        cy,
        r,
        start_angle_deg,
        sweep_deg: if mid_on_cw { sweep_cw } else { sweep_ccw },
    })
}

/// `isClosedThinCrescent(network)` (`vector/centerline.ts:48`): the vertices in order round the
/// ring, when the network is a closed crescent thin enough to have a centre line.
pub fn is_closed_thin_crescent(network: &VectorNetwork) -> Option<Vec<usize>> {
    let VectorNetwork {
        vertices, segments, ..
    } = network;
    let n = vertices.len();
    if n < 6 || n % 2 != 0 || segments.len() != n {
        return None;
    }
    let mut adjacent: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (index, segment) in segments.iter().enumerate() {
        let start = segment.start as usize;
        let end = segment.end as usize;
        if start >= n || end >= n {
            return None;
        }
        adjacent[start].push(index);
        adjacent[end].push(index);
    }
    if adjacent.iter().any(|list| list.len() != 2) {
        return None;
    }
    let mut ordered = vec![0usize];
    let mut visited = HashSet::new();
    let mut current = 0usize;
    while ordered.len() < n {
        let next = *adjacent[current]
            .iter()
            .find(|index| !visited.contains(*index))?;
        visited.insert(next);
        let segment = &segments[next];
        let next_vertex = if segment.start as usize == current {
            segment.end as usize
        } else {
            segment.start as usize
        };
        ordered.push(next_vertex);
        current = next_vertex;
    }
    let half = n / 2;
    let mut paired = Vec::with_capacity(half);
    let mut along_sum = 0.0;
    for index in 0..half {
        let a = &vertices[ordered[index]];
        let b = &vertices[ordered[n - 1 - index]];
        paired.push(hypot(a.x - b.x, a.y - b.y));
    }
    for index in 0..half - 1 {
        let a = &vertices[ordered[index]];
        let b = &vertices[ordered[index + 1]];
        along_sum += hypot(a.x - b.x, a.y - b.y);
    }
    if along_sum <= 0.0 {
        return None;
    }
    let paired_average = paired.iter().sum::<f64>() / half as f64;
    if paired_average > along_sum * 0.5 {
        return None;
    }
    let variance = paired
        .iter()
        .map(|value| (value - paired_average) * (value - paired_average))
        .sum::<f64>()
        / half as f64;
    let deviation = variance.sqrt();
    if paired_average > 0.0 && deviation / paired_average > 0.5 {
        return None;
    }
    Some(ordered)
}

/// `buildCenterlineFromCrescent(ck, network, ordered)` (`vector/centerline.ts:111`).
fn build_centerline_from_crescent(network: &VectorNetwork, ordered: &[usize]) -> Option<Path> {
    let vertices = &network.vertices;
    let cycle_len = ordered.len();
    let segment_direction = |index: usize| -> (f64, f64) {
        let a = &vertices[ordered[index]];
        let b = &vertices[ordered[(index + 1) % cycle_len]];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let magnitude = hypot(dx, dy);
        let m = if magnitude == 0.0 { 1.0 } else { magnitude };
        (dx / m, dy / m)
    };
    let angle_change_at_vertex = |index: usize| -> f64 {
        let d_in = segment_direction((index + cycle_len - 1) % cycle_len);
        let d_out = segment_direction(index);
        let dot = d_in.0 * d_out.0 + d_in.1 * d_out.1;
        acos(js_max(-1.0, js_min(1.0, dot)))
    };
    let corner_threshold = std::f64::consts::PI / 3.0;
    let is_corner: Vec<bool> = (0..cycle_len)
        .map(|index| angle_change_at_vertex(index) > corner_threshold)
        .collect();
    let mut caps = Vec::new();
    for index in 0..cycle_len {
        let next = (index + 1) % cycle_len;
        if is_corner[index] && is_corner[next] {
            caps.push(index);
        }
    }
    if caps.len() != 2 {
        return None;
    }
    let (cap1, cap2) = (caps[0], caps[1]);
    let build_subchain = |after_cap: usize, before_cap: usize| -> Vec<usize> {
        let mut vertices_in = Vec::new();
        let mut index = (after_cap + 1) % cycle_len;
        vertices_in.push(ordered[index]);
        while index != before_cap {
            index = (index + 1) % cycle_len;
            vertices_in.push(ordered[index]);
        }
        vertices_in
    };
    let chain_a = build_subchain(cap1, cap2);
    let chain_b = build_subchain(cap2, cap1);
    let pair_count = chain_a.len().min(chain_b.len());
    if pair_count < 2 {
        return None;
    }
    let mut midpoints = Vec::with_capacity(pair_count);
    for index in 0..pair_count {
        let a = &vertices[chain_a[index]];
        let b = &vertices[chain_b[chain_b.len() - 1 - index]];
        midpoints.push(((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
    }
    if let Some(arc) = fit_circle_arc(&midpoints) {
        let mut builder = PathBuilder::new();
        builder.add_arc(
            Rect::new(
                (arc.cx - arc.r) as f32,
                (arc.cy - arc.r) as f32,
                (arc.cx + arc.r) as f32,
                (arc.cy + arc.r) as f32,
            ),
            arc.start_angle_deg as f32,
            arc.sweep_deg as f32,
        );
        return Some(builder.detach());
    }
    let mut builder = PathBuilder::new();
    builder.move_to(Point::new(midpoints[0].0 as f32, midpoints[0].1 as f32));
    for point in &midpoints[1..] {
        builder.line_to(Point::new(point.0 as f32, point.1 as f32));
    }
    Some(builder.detach())
}

/// `vectorNetworkToCenterlinePath(ck, network, cornerRadius)` (`vector/centerline.ts:193`): the
/// path a dashed stroke runs along.
pub fn vector_network_to_centerline_path(
    network: &VectorNetwork,
    corner_radius: f64,
) -> Result<Path, String> {
    if let Some(ordered) = is_closed_thin_crescent(network)
        && let Some(path) = build_centerline_from_crescent(network, &ordered)
    {
        return Ok(path);
    }
    let mut builder = PathBuilder::new();
    add_open_segments_to_path(
        &mut builder,
        &network.segments,
        &network.vertices,
        corner_radius,
    )?;
    Ok(builder.detach())
}

/// The regions of `network`, unused here but named so a reader of the port sees the shape.
pub fn region_count(region: &VectorRegion) -> usize {
    region.loops.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::Field;

    fn vertex(x: f64, y: f64) -> VectorVertex {
        VectorVertex {
            corner_radius: Field::Absent,
            handle_mirroring: Field::Absent,
            stroke_cap: Field::Absent,
            stroke_join: Field::Absent,
            x,
            y,
        }
    }

    fn line_segment(start: f64, end: f64) -> VectorSegment {
        VectorSegment {
            end,
            start,
            tangent_end: scene_graph::types::Vector { x: 0.0, y: 0.0 },
            tangent_start: scene_graph::types::Vector { x: 0.0, y: 0.0 },
        }
    }

    fn network(vertices: Vec<VectorVertex>, segments: Vec<VectorSegment>) -> VectorNetwork {
        VectorNetwork {
            regions: Vec::new(),
            segments,
            vertices,
        }
    }

    #[test]
    fn an_open_square_network_is_one_contour() {
        let network = network(
            vec![
                vertex(0.0, 0.0),
                vertex(10.0, 0.0),
                vertex(10.0, 10.0),
                vertex(0.0, 10.0),
            ],
            vec![
                line_segment(0.0, 1.0),
                line_segment(1.0, 2.0),
                line_segment(2.0, 3.0),
            ],
        );
        let paths = vector_network_to_path(&network, 0.0).expect("a path");
        assert_eq!(paths.len(), 1);
        assert!(is_open_vector_network(&network));
    }

    #[test]
    fn a_closed_loop_is_closed() {
        let network = network(
            vec![vertex(0.0, 0.0), vertex(10.0, 0.0), vertex(10.0, 10.0)],
            vec![
                line_segment(0.0, 1.0),
                line_segment(1.0, 2.0),
                line_segment(2.0, 0.0),
            ],
        );
        assert!(!is_open_vector_network(&network));
        let runs = stroke_runs(&network.segments).expect("runs");
        assert_eq!(runs.len(), 1);
        assert!(runs[0].closed);
        assert_eq!(runs[0].segments.len(), 3);
    }

    #[test]
    fn a_junction_splits_runs() {
        let segments = vec![
            line_segment(0.0, 1.0),
            line_segment(1.0, 2.0),
            line_segment(1.0, 3.0),
        ];
        let runs = stroke_runs(&segments).expect("runs");
        assert_eq!(runs.len(), 3);
        assert!(runs.iter().all(|run| !run.closed));
    }

    #[test]
    fn a_blob_reads_its_commands() {
        let mut blob = vec![CMD_MOVE_TO];
        blob.extend_from_slice(&0f32.to_le_bytes());
        blob.extend_from_slice(&0f32.to_le_bytes());
        blob.push(CMD_LINE_TO);
        blob.extend_from_slice(&10f32.to_le_bytes());
        blob.extend_from_slice(&0f32.to_le_bytes());
        blob.push(CMD_CLOSE);
        let path = geometry_blob_to_path(&blob, &WindingRule::Evenodd);
        assert_eq!(path.fill_type(), PathFillType::EvenOdd);
        assert!(path.count_points() >= 2);
    }

    #[test]
    fn an_unknown_blob_command_stops_before_the_fill_type() {
        let path = geometry_blob_to_path(&[9, 1, 2], &WindingRule::Evenodd);
        assert_eq!(path.fill_type(), PathFillType::Winding);
    }

    #[test]
    fn a_circle_fits_its_arc() {
        let points: Vec<(f64, f64)> = (0..5)
            .map(|step| {
                let angle = f64::from(step) * 0.2;
                (10.0 + 5.0 * angle.cos(), 10.0 + 5.0 * angle.sin())
            })
            .collect();
        let arc = fit_circle_arc(&points).expect("an arc");
        assert!((arc.cx - 10.0).abs() < 1e-6);
        assert!((arc.cy - 10.0).abs() < 1e-6);
        assert!((arc.r - 5.0).abs() < 1e-6);
    }

    #[test]
    fn a_straight_chain_rounds_its_corners() {
        let network = network(
            vec![vertex(0.0, 0.0), vertex(10.0, 0.0), vertex(10.0, 10.0)],
            vec![line_segment(0.0, 1.0), line_segment(1.0, 2.0)],
        );
        let straight = vector_network_to_path(&network, 0.0).expect("a path");
        let rounded = vector_network_to_path(&network, 2.0).expect("a path");
        assert!(rounded[0].count_points() > straight[0].count_points());
    }

    #[test]
    fn a_segment_naming_no_vertex_is_the_type_error() {
        let network = network(vec![vertex(0.0, 0.0)], vec![line_segment(0.0, 3.0)]);
        let error = vector_network_to_path(&network, 0.0).expect_err("a TypeError");
        assert_eq!(error, VERTEX_TYPEERROR);
    }
}
