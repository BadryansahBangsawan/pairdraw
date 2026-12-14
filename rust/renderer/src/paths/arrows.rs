//! `packages/scene-graph/src/arrow-caps.ts`: the open path ends that carry an arrow head, where
//! each head sits and which way it points, and the shaft trimmed back from a triangle or
//! equilateral head.
//!
//! `core-svg-export` ports the same three functions for the SVG exporter; this copy is typed for
//! the renderer, which does not take that crate. `rust/target/lanes/lane-R23.md` asks the lead to
//! fold one of them into `shared/scene-graph`, which owns `arrow-caps`.

use ferrigura_jsmath::hypot;
use scene_graph::scene::geometry::arrow_caps::{
    SHAFT_TRIM, arrow_lines_wings, circle_cap_radius, diamond_cap_points, equilateral_arrow_points,
    triangle_cap_points,
};
use scene_graph::types::{StrokeCap, VectorNetwork, VectorSegment, VectorVertex};

/// The cap of an open end that draws a head, or `None` for a cap that does not.
pub fn arrow_cap_kind(cap: StrokeCap) -> Option<StrokeCap> {
    matches!(
        cap,
        StrokeCap::ArrowLines
            | StrokeCap::ArrowEquilateral
            | StrokeCap::CircleFilled
            | StrokeCap::DiamondFilled
            | StrokeCap::TriangleFilled
    )
    .then_some(cap)
}

/// `collectArrowEndpoints`'s endpoint: where the head sits and the angle it points away at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowEndpoint {
    pub x: f64,
    pub y: f64,
    /// Direction the arrow points, in radians, away from the path.
    pub angle: f64,
    pub cap: StrokeCap,
}

/// One open path end that carries a head: its segment, which end of it, and its cap.
struct OpenArrowEnd {
    segment: usize,
    at_end: bool,
    cap: StrokeCap,
}

/// `trimsShaft(cap)` (`arrow-caps.ts:222`).
fn trims_shaft(cap: StrokeCap) -> bool {
    matches!(cap, StrokeCap::TriangleFilled | StrokeCap::ArrowEquilateral)
}

fn vertex_of(vertices: &[VectorVertex], index: f64) -> Option<&VectorVertex> {
    if index.trunc() != index || index < 0.0 {
        return None;
    }
    vertices.get(index as usize)
}

/// `arrow-caps.ts`'s cap text as the enum, or `None` for a cap that draws no head.
fn cap_from_text(text: &str) -> Option<StrokeCap> {
    let cap = match text {
        "ARROW_EQUILATERAL" => StrokeCap::ArrowEquilateral,
        "ARROW_LINES" => StrokeCap::ArrowLines,
        "CIRCLE_FILLED" => StrokeCap::CircleFilled,
        "DIAMOND_FILLED" => StrokeCap::DiamondFilled,
        "NONE" => StrokeCap::None,
        "ROUND" => StrokeCap::Round,
        "SQUARE" => StrokeCap::Square,
        "TRIANGLE_FILLED" => StrokeCap::TriangleFilled,
        _ => return None,
    };
    Some(cap)
}

/// The cap a vertex overrides the stroke's own with.
fn vertex_cap(vertex: &VectorVertex, fallback: StrokeCap) -> StrokeCap {
    vertex
        .stroke_cap
        .value()
        .and_then(|cap| cap.to_rust())
        .and_then(|text| cap_from_text(&text))
        .unwrap_or(fallback)
}

/// `openArrowEnds(network, fallbackCap)` (`arrow-caps.ts:86`): the open ends of `network` that
/// carry a head, in segment order.
fn open_arrow_ends(network: &VectorNetwork, fallback: StrokeCap) -> Vec<OpenArrowEnd> {
    let mut degrees = vec![0u32; network.vertices.len()];
    for segment in &network.segments {
        for index in [segment.start, segment.end] {
            if let Some(count) = degrees.get_mut(index as usize) {
                *count += 1;
            }
        }
    }
    let mut ends = Vec::new();
    for (index, segment) in network.segments.iter().enumerate() {
        for at_end in [false, true] {
            let vertex_index = if at_end { segment.end } else { segment.start };
            if degrees.get(vertex_index as usize) != Some(&1) {
                continue;
            }
            let Some(vertex) = vertex_of(&network.vertices, vertex_index) else {
                continue;
            };
            let cap = vertex_cap(vertex, fallback);
            if arrow_cap_kind(cap).is_some() {
                ends.push(OpenArrowEnd {
                    segment: index,
                    at_end,
                    cap,
                });
            }
        }
    }
    ends
}

/// `collectArrowEndpoints(network, fallbackCap)` (`arrow-caps.ts:113`).
pub fn collect_arrow_endpoints(network: &VectorNetwork, fallback: StrokeCap) -> Vec<ArrowEndpoint> {
    let mut endpoints = Vec::new();
    for end in open_arrow_ends(network, fallback) {
        let segment = &network.segments[end.segment];
        let vertex_index = if end.at_end {
            segment.end
        } else {
            segment.start
        };
        let Some(vertex) = vertex_of(&network.vertices, vertex_index) else {
            continue;
        };
        let tangent = if end.at_end {
            &segment.tangent_end
        } else {
            &segment.tangent_start
        };
        let (control_x, control_y) = if tangent.x.abs() > 0.001 || tangent.y.abs() > 0.001 {
            (vertex.x + tangent.x, vertex.y + tangent.y)
        } else {
            let other_index = if end.at_end {
                segment.start
            } else {
                segment.end
            };
            match vertex_of(&network.vertices, other_index) {
                Some(other) => (other.x, other.y),
                None => continue,
            }
        };
        let dx = vertex.x - control_x;
        let dy = vertex.y - control_y;
        if dx == 0.0 && dy == 0.0 {
            continue;
        }
        endpoints.push(ArrowEndpoint {
            x: vertex.x,
            y: vertex.y,
            angle: dy.atan2(dx),
            cap: end.cap,
        });
    }
    endpoints
}

/// `hasTrimmedShaft(network, fallbackCap)` (`arrow-caps.ts:232`).
pub fn has_trimmed_shaft(network: &VectorNetwork, fallback: StrokeCap) -> bool {
    network
        .vertices
        .iter()
        .any(|vertex| trims_shaft(vertex_cap(vertex, fallback)))
}

/// The part of a cubic from its start to `t`, by de Casteljau: `cubicHead`.
fn cubic_head([a, b, c, d]: [(f64, f64); 4], t: f64) -> [(f64, f64); 4] {
    let lerp = |one: (f64, f64), two: (f64, f64)| -> (f64, f64) {
        (one.0 + (two.0 - one.0) * t, one.1 + (two.1 - one.1) * t)
    };
    let ab = lerp(a, b);
    let bc = lerp(b, c);
    let cd = lerp(c, d);
    let abc = lerp(ab, bc);
    let bcd = lerp(bc, cd);
    [a, ab, abc, lerp(abc, bcd)]
}

/// `cubicAt(cubic, t)`.
fn cubic_at([a, b, c, d]: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    (
        u * u * u * a.0 + 3.0 * u * u * t * b.0 + 3.0 * u * t * t * c.0 + t * t * t * d.0,
        u * u * u * a.1 + 3.0 * u * u * t * b.1 + 3.0 * u * t * t * c.1 + t * t * t * d.1,
    )
}

/// `trimSegmentEnd(network, segment, atEnd, distance)` (`arrow-caps.ts:296`).
fn trim_segment_end(
    network: &mut VectorNetwork,
    index: usize,
    at_end: bool,
    distance: f64,
) -> Result<(), String> {
    let segment = network.segments[index].clone();
    let (from_index, to_index) = if at_end {
        (segment.start, segment.end)
    } else {
        (segment.end, segment.start)
    };
    let (from, to) = {
        let from = vertex_of(&network.vertices, from_index)
            .ok_or_else(|| crate::paths::VERTEX_TYPEERROR.to_owned())?
            .clone();
        let to = vertex_of(&network.vertices, to_index)
            .ok_or_else(|| crate::paths::VERTEX_TYPEERROR.to_owned())?
            .clone();
        (from, to)
    };
    let (out, back) = if at_end {
        (segment.tangent_start.clone(), segment.tangent_end.clone())
    } else {
        (segment.tangent_end.clone(), segment.tangent_start.clone())
    };
    let cubic = [
        (from.x, from.y),
        (from.x + out.x, from.y + out.y),
        (to.x + back.x, to.y + back.y),
        (to.x, to.y),
    ];
    let length = hypot(to.x - from.x, to.y - from.y);
    if length <= distance {
        return Ok(());
    }
    let is_straight = out.x == 0.0 && out.y == 0.0 && back.x == 0.0 && back.y == 0.0;
    if is_straight {
        let keep = (length - distance) / length;
        if let Some(vertex) = network.vertices.get_mut(to_index as usize) {
            vertex.x = from.x + (to.x - from.x) * keep;
            vertex.y = from.y + (to.y - from.y) * keep;
        }
        return Ok(());
    }
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..40 {
        let t = (low + high) / 2.0;
        let point = cubic_at(cubic, t);
        if hypot(point.0 - to.x, point.1 - to.y) > distance {
            low = t;
        } else {
            high = t;
        }
    }
    let [_, c1, c2, tip] = cubic_head(cubic, low);
    if let Some(vertex) = network.vertices.get_mut(to_index as usize) {
        vertex.x = tip.0;
        vertex.y = tip.1;
    }
    let kept = scene_graph::types::Vector {
        x: c1.0 - from.x,
        y: c1.1 - from.y,
    };
    let trimmed_back = scene_graph::types::Vector {
        x: c2.0 - tip.0,
        y: c2.1 - tip.1,
    };
    if at_end {
        network.segments[index].tangent_start = kept;
        network.segments[index].tangent_end = trimmed_back;
    } else {
        network.segments[index].tangent_end = kept;
        network.segments[index].tangent_start = trimmed_back;
    }
    Ok(())
}

/// `trimArrowShafts(network, fallbackCap, weight)` (`arrow-caps.ts:242`): the network with its
/// line pulled back from each open end that carries a triangle or equilateral head.
pub fn trim_arrow_shafts(
    network: &VectorNetwork,
    fallback: StrokeCap,
    weight: f64,
) -> Result<VectorNetwork, String> {
    let mut trimmed = network.clone();
    for end in open_arrow_ends(network, fallback) {
        if !trims_shaft(end.cap) {
            continue;
        }
        trim_segment_end(&mut trimmed, end.segment, end.at_end, SHAFT_TRIM * weight)?;
    }
    Ok(trimmed)
}

/// The two wings of an open arrow head, each from the tip to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowWing {
    pub from: (f64, f64),
    pub to: (f64, f64),
}

/// `arrowLinesSegments(x, y, angle, weight)` (`arrow-caps.ts:162`).
pub fn arrow_lines_segments(x: f64, y: f64, angle: f64, weight: f64) -> [ArrowWing; 2] {
    let wings = arrow_lines_wings(x, y, angle, weight);
    [
        ArrowWing {
            from: (x, y),
            to: wings[0],
        },
        ArrowWing {
            from: (x, y),
            to: wings[1],
        },
    ]
}

/// The head's points as polygons the fill paint draws: an equilateral arrow, a filled triangle,
/// a filled diamond or a circle.
pub fn head_polygon(endpoint: &ArrowEndpoint, weight: f64) -> Option<Vec<(f64, f64)>> {
    let points = match endpoint.cap {
        StrokeCap::ArrowEquilateral => {
            equilateral_arrow_points(endpoint.x, endpoint.y, endpoint.angle, weight).to_vec()
        }
        StrokeCap::TriangleFilled => {
            triangle_cap_points(endpoint.x, endpoint.y, endpoint.angle, weight).to_vec()
        }
        StrokeCap::DiamondFilled => {
            diamond_cap_points(endpoint.x, endpoint.y, endpoint.angle, weight).to_vec()
        }
        _ => return None,
    };
    Some(points)
}

/// `circleCapRadius(weight)`.
pub fn circle_radius(weight: f64) -> f64 {
    circle_cap_radius(weight)
}

/// `lineStrokeEnds(width, height, weight, cap)` (`arrow-caps.ts:345`).
pub fn line_stroke_ends(
    width: f64,
    height: f64,
    weight: f64,
    cap: Option<StrokeCap>,
) -> ((f64, f64), (f64, f64)) {
    let plain = match &cap {
        None => true,
        Some(cap) => matches!(cap, StrokeCap::None | StrokeCap::ArrowEquilateral),
    };
    scene_graph::scene::geometry::arrow_caps::line_stroke_ends(width, height, weight, plain)
}

/// A one-segment network from `start` to `end`, the shape a LINE strokes.
pub fn line_network(start: (f64, f64), end: (f64, f64)) -> VectorNetwork {
    VectorNetwork {
        vertices: vec![
            VectorVertex {
                corner_radius: scene_graph::types::Field::Absent,
                handle_mirroring: scene_graph::types::Field::Absent,
                stroke_cap: scene_graph::types::Field::Absent,
                stroke_join: scene_graph::types::Field::Absent,
                x: start.0,
                y: start.1,
            },
            VectorVertex {
                corner_radius: scene_graph::types::Field::Absent,
                handle_mirroring: scene_graph::types::Field::Absent,
                stroke_cap: scene_graph::types::Field::Absent,
                stroke_join: scene_graph::types::Field::Absent,
                x: end.0,
                y: end.1,
            },
        ],
        segments: vec![VectorSegment {
            start: 0.0,
            end: 1.0,
            tangent_start: scene_graph::types::Vector { x: 0.0, y: 0.0 },
            tangent_end: scene_graph::types::Vector { x: 0.0, y: 0.0 },
        }],
        regions: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_end_with_a_triangle_head_points_away_from_the_path() {
        let network = line_network((0.0, 0.0), (10.0, 0.0));
        let mut network = network;
        network.vertices[1].stroke_cap =
            scene_graph::types::Field::Value(scene_graph::types::JsString::from("TRIANGLE_FILLED"));
        let endpoints = collect_arrow_endpoints(&network, StrokeCap::None);
        assert_eq!(endpoints.len(), 1);
        assert!((endpoints[0].x - 10.0).abs() < 1e-9);
        assert!(endpoints[0].angle.abs() < 1e-9);
        assert!(has_trimmed_shaft(&network, StrokeCap::None));
        let trimmed = trim_arrow_shafts(&network, StrokeCap::None, 2.0).expect("a network");
        assert!(
            trimmed.vertices[1].x < 10.0,
            "the shaft stops short of the head"
        );
    }

    #[test]
    fn a_plain_line_keeps_both_ends() {
        let network = line_network((0.0, 0.0), (10.0, 0.0));
        assert!(collect_arrow_endpoints(&network, StrokeCap::None).is_empty());
        assert!(!has_trimmed_shaft(&network, StrokeCap::None));
    }

    #[test]
    fn a_capped_line_comes_in_by_half_a_weight() {
        let (start, end) = line_stroke_ends(10.0, 0.0, 2.0, Some(StrokeCap::Round));
        assert!((start.0 - 1.0).abs() < 1e-9);
        assert!((end.0 - 9.0).abs() < 1e-9);
        let (plain_start, plain_end) = line_stroke_ends(10.0, 0.0, 2.0, Some(StrokeCap::None));
        assert!((plain_start.0).abs() < 1e-9);
        assert!((plain_end.0 - 10.0).abs() < 1e-9);
    }
}
