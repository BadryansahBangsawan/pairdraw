//! `withRoundedCorners` (`canvas/boolean.ts:497`) and the contour walk it needs
//! (`vector/path-helpers.ts`): a battery of straight-line junctions rebuilt with rounded corners.
//!
//! The renderer and the engine share this one copy: the renderer draws its rounded boolean from
//! here, and the editor's path backend rounds the same way when no renderer is present.

use std::collections::{HashMap, HashSet};

use ferrigura_jsmath::{hypot, node::acos, node::tan};
use scene_graph::scene::coordinate::{js_max, js_min};
use scene_graph::types::{
    KeyOrder, Vector, VectorNetwork, VectorRegion, VectorSegment, VectorVertex, WindingRule,
};
use skia_safe::{Path, PathBuilder, Point};

use crate::to_svg;

/// The message JS throws reading a vertex of a segment that does not name one, as the first
/// property read of `undefined`.
pub const VERTEX_TYPEERROR: &str = "TypeError: Cannot read properties of undefined (reading 'x')";

/// A JS array read at a number index: the entry, or the TypeError reading one of its fields.
pub(crate) fn at<T>(items: &[T], index: f64) -> Result<&T, String> {
    if index.trunc() != index || index < 0.0 {
        return Err(VERTEX_TYPEERROR.to_owned());
    }
    items
        .get(index as usize)
        .ok_or_else(|| VERTEX_TYPEERROR.to_owned())
}

pub(crate) fn vertex_at(vertices: &[VectorVertex], index: f64) -> Result<&VectorVertex, String> {
    at(vertices, index)
}

/// `isStraight(seg)` with the zero tangents a line stores.
pub(crate) fn is_straight(segment: &VectorSegment) -> bool {
    let ts = &segment.tangent_start;
    let te = &segment.tangent_end;
    ts.x == 0.0 && ts.y == 0.0 && te.x == 0.0 && te.y == 0.0
}

/// `addSegmentDirected(path, seg, vertices, forward)` (`path-helpers.ts:9`).
pub(crate) fn add_segment_directed(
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
pub(crate) fn find_chain_start(chain: &[usize], segments: &[VectorSegment]) -> f64 {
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
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoundedCorner {
    pub(crate) start: (f64, f64),
    pub(crate) end: (f64, f64),
    pub(crate) handle_in: (f64, f64),
    pub(crate) handle_out: (f64, f64),
}

/// `arcHandle(angle)` (`path-helpers.ts:118`).
fn arc_handle(angle: f64) -> f64 {
    (4.0 / 3.0) * tan(angle / 4.0)
}

/// `roundedCorner(from, corner, after, radius)` (`path-helpers.ts:132`).
pub(crate) fn rounded_corner(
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
        js_min(radius * tan(turn / 2.0), in_length / 2.0),
        out_length / 2.0,
    );
    let handle = arc_handle(turn) * (reach / tan(turn / 2.0));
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
pub(crate) fn draw_corner(builder: &mut PathBuilder, corner: &RoundedCorner) {
    builder.line_to(Point::new(corner.start.0 as f32, corner.start.1 as f32));
    builder.cubic_to(
        Point::new(corner.handle_in.0 as f32, corner.handle_in.1 as f32),
        Point::new(corner.handle_out.0 as f32, corner.handle_out.1 as f32),
        Point::new(corner.end.0 as f32, corner.end.1 as f32),
    );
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

/// `buildChains(segments)` (`path-helpers.ts:237`): open runs first, each closed loop whole.
pub(crate) fn build_chains(segments: &[VectorSegment]) -> Vec<Vec<usize>> {
    if segments.is_empty() {
        return Vec::new();
    }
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

/// `addOpenSegmentsToPath(path, segments, vertices, cornerRadius)` (`path-helpers.ts:217`).
pub(crate) fn add_open_segments_to_path(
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

/// The region's stored `windingRule`, as the enum it spells (`NONZERO` when absent).
fn winding_rule_of(region: &serde_json::Value) -> WindingRule {
    let rule = region["windingRule"].as_str();
    WindingRule::ALL
        .into_iter()
        .find(|value| Some(value.as_str()) == rule)
        .unwrap_or(WindingRule::Nonzero)
}

fn point_of(value: &serde_json::Value) -> Vector {
    Vector {
        x: value["x"].as_f64().unwrap_or(f64::NAN),
        y: value["y"].as_f64().unwrap_or(f64::NAN),
    }
}

/// The network `parse_svg_path` answers, or an empty one when the data does not parse, as the TS
/// parser answers.
fn parse_network(svg: &str) -> VectorNetwork {
    let empty = || VectorNetwork {
        regions: Vec::new(),
        segments: Vec::new(),
        vertices: Vec::new(),
    };
    let Ok(parsed) = sg_parse_path::parse_svg_path(
        svg.to_owned(),
        serde_json::Value::from("NONZERO"),
        serde_json::json!({ "includeOpenRegions": true }),
    ) else {
        return empty();
    };
    let mut network = empty();
    if let Some(vertices) = parsed["vertices"].as_array() {
        for vertex in vertices {
            network.vertices.push(VectorVertex {
                corner_radius: scene_graph::types::Field::Absent,
                handle_mirroring: scene_graph::types::Field::Absent,
                stroke_cap: scene_graph::types::Field::Absent,
                stroke_join: scene_graph::types::Field::Absent,
                x: vertex["x"].as_f64().unwrap_or(f64::NAN),
                y: vertex["y"].as_f64().unwrap_or(f64::NAN),
            });
        }
    }
    if let Some(segments) = parsed["segments"].as_array() {
        for segment in segments {
            network.segments.push(VectorSegment {
                start: segment["start"].as_f64().unwrap_or(f64::NAN),
                end: segment["end"].as_f64().unwrap_or(f64::NAN),
                tangent_start: point_of(&segment["tangentStart"]),
                tangent_end: point_of(&segment["tangentEnd"]),
            });
        }
    }
    if let Some(regions) = parsed["regions"].as_array() {
        for region in regions {
            let loops = region["loops"]
                .as_array()
                .map(|loops| {
                    loops
                        .iter()
                        .map(|loop_| {
                            loop_
                                .as_array()
                                .map(|indices| {
                                    indices
                                        .iter()
                                        .filter_map(serde_json::Value::as_f64)
                                        .collect()
                                })
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            network.regions.push(VectorRegion {
                loops,
                winding_rule: winding_rule_of(region),
                key_order: KeyOrder::default(),
            });
        }
    }
    network
}

/// `withRoundedCorners(r, path, radius)` (`canvas/boolean.ts:497`): every contour of `path`
/// rebuilt with its straight-line junctions rounded by `radius`. A path whose SVG data does not
/// parse keeps no contour, as TS's builder keeps none.
pub fn with_rounded_corners(path: &Path, radius: f64) -> Path {
    let parsed = parse_network(&to_svg(path));
    let mut builder = PathBuilder::default();
    for region in &parsed.regions {
        for loop_ in &region.loops {
            let contour: Vec<VectorSegment> = loop_
                .iter()
                .filter_map(|index| usize::try_from(*index as i64).ok())
                .filter_map(|index| parsed.segments.get(index).cloned())
                .collect();
            let _ = add_open_segments_to_path(&mut builder, &contour, &parsed.vertices, radius);
        }
    }
    let mut result = builder.detach();
    result.set_fill_type(path.fill_type());
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{PathBuilder, Rect};

    fn square() -> Path {
        let mut builder = PathBuilder::default();
        builder.add_rect(Rect::new(0.0, 0.0, 100.0, 100.0), None, None);
        builder.detach()
    }

    #[test]
    fn a_square_network_parses_to_one_closed_region() {
        let parsed = parse_network("M0 0L10 0L10 10L0 10L0 0Z");
        assert_eq!(parsed.vertices.len(), 4);
        assert_eq!(parsed.segments.len(), 4);
        assert_eq!(parsed.regions.len(), 1);
        assert_eq!(parsed.regions[0].loops, vec![vec![0.0, 1.0, 2.0, 3.0]]);
        assert_eq!(parsed.regions[0].winding_rule, WindingRule::Nonzero);
    }

    #[test]
    fn unparsable_path_data_is_an_empty_network() {
        let parsed = parse_network("not a path");
        assert!(parsed.vertices.is_empty());
        assert!(parsed.segments.is_empty());
        assert!(parsed.regions.is_empty());
    }

    #[test]
    fn rounded_corners_cut_the_corners_and_keep_the_box() {
        let rounded = with_rounded_corners(&square(), 10.0);
        let bounds = rounded.bounds();
        assert!((bounds.left - 0.0).abs() < 0.01);
        assert!((bounds.top - 0.0).abs() < 0.01);
        assert!((bounds.right - 100.0).abs() < 0.01);
        assert!((bounds.bottom - 100.0).abs() < 0.01);
        // A radius-10 corner leaves (0.5, 0.5) outside the contour; the middle stays inside.
        assert!(!rounded.contains((0.5, 0.5)));
        assert!(rounded.contains((50.0, 50.0)));
        assert_eq!(rounded.fill_type(), square().fill_type());
    }

    #[test]
    fn a_zero_radius_changes_nothing_visible() {
        let rounded = with_rounded_corners(&square(), 0.0);
        assert!(rounded.contains((0.5, 0.5)));
        assert!(rounded.contains((50.0, 50.0)));
    }
}
