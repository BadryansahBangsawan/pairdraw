//! Areas without a graphics engine: the result of a boolean operation, and the band a mask's
//! stroke covers. Curves become short straight pieces first.

use core_svg_export::{StrokeOutlinePath, node_outline_path};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, StrokeStyle};
use scene_graph::matrix::{Mat3, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::types::{GeometryPath, NodeType, SceneNode, Stroke};

type Contour = Vec<[f64; 2]>;
/// Contours whose holes are open under the even-odd rule.
type Area = Vec<Contour>;

/// The farthest a straight piece may stand off its curve, in the layer's pixels.
const FLAT: f64 = 0.02;
/// Nested booleans deeper than this are damage, not design.
const DEEPEST: usize = 64;

fn pieces(size: f64) -> usize {
    ((size / FLAT).sqrt().ceil()).clamp(1.0, 200.0) as usize
}

struct Tracer {
    done: Vec<(Contour, bool)>,
    now: Contour,
}

impl Tracer {
    fn end(&mut self, closed: bool) {
        if self.now.len() > 1 {
            self.done.push((std::mem::take(&mut self.now), closed));
        } else {
            self.now.clear();
        }
    }
    fn cubic(&mut self, a: [f64; 2], b: [f64; 2], c: [f64; 2]) {
        let Some(&s) = self.now.last() else { return };
        let bend = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
            (p[0] - 2.0 * q[0] + r[0]).hypot(p[1] - 2.0 * q[1] + r[1])
        };
        let n = pieces(bend(s, a, b).max(bend(a, b, c)) * 0.75);
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let at = |k: usize| {
                u * u * u * s[k]
                    + 3.0 * u * u * t * a[k]
                    + 3.0 * u * t * t * b[k]
                    + t * t * t * c[k]
            };
            self.now.push([at(0), at(1)]);
        }
    }
    fn quad(&mut self, a: [f64; 2], c: [f64; 2]) {
        let Some(&s) = self.now.last() else { return };
        let third = |p: [f64; 2]| {
            [
                p[0] + (a[0] - p[0]) * 2.0 / 3.0,
                p[1] + (a[1] - p[1]) * 2.0 / 3.0,
            ]
        };
        self.cubic(third(s), third(c), c);
    }
}

/// Reads path data this program wrote itself: absolute M, L, H, V, Q, C, A and Z.
fn trace(d: &str) -> Vec<(Contour, bool)> {
    let mut t = Tracer {
        done: Vec::new(),
        now: Vec::new(),
    };
    let mut numbers: Vec<f64> = Vec::new();
    let run = |t: &mut Tracer, command: char, numbers: &[f64]| {
        let here = t.now.last().copied().unwrap_or([0.0, 0.0]);
        match command {
            'Z' | 'z' => {
                let start = t.now.first().copied();
                t.end(true);
                t.now.extend(start);
            }
            'M' => {
                for (i, p) in numbers.as_chunks::<2>().0.iter().enumerate() {
                    if i == 0 {
                        t.end(false);
                    }
                    t.now.push([p[0], p[1]]);
                }
            }
            'L' => t
                .now
                .extend(numbers.as_chunks::<2>().0.iter().map(|p| [p[0], p[1]])),
            'H' => t.now.extend(numbers.iter().map(|x| [*x, here[1]])),
            'V' => t.now.extend(numbers.iter().map(|y| [here[0], *y])),
            'Q' => numbers
                .as_chunks::<4>()
                .0
                .iter()
                .for_each(|p| t.quad([p[0], p[1]], [p[2], p[3]])),
            'C' => numbers
                .as_chunks::<6>()
                .0
                .iter()
                .for_each(|p| t.cubic([p[0], p[1]], [p[2], p[3]], [p[4], p[5]])),
            'A' => numbers.as_chunks::<7>().0.iter().for_each(|p| arc(t, p)),
            _ => {}
        }
    };
    let bytes = d.as_bytes();
    let (mut at, mut command) = (0, ' ');
    while at < bytes.len() {
        let c = char::from(bytes[at]);
        if c.is_ascii_alphabetic() && c != 'e' {
            run(&mut t, command, &numbers);
            numbers.clear();
            command = c;
            at += 1;
        } else if c.is_ascii_digit() || matches!(c, '-' | '+' | '.') {
            let start = at;
            at += 1;
            while let Some(&b) = bytes.get(at) {
                let exponent = matches!(b, b'-' | b'+') && bytes[at - 1] == b'e';
                let dot = b == b'.' && !d[start..at].contains('.');
                if !(b.is_ascii_digit() || dot || b == b'e' || exponent) {
                    break;
                }
                at += 1;
            }
            numbers.push(d[start..at].parse().unwrap_or(0.0));
        } else {
            at += 1;
        }
    }
    run(&mut t, command, &numbers);
    t.end(false);
    t.done
}

/// An SVG arc, by its centre (SVG 1.1, appendix F.6).
fn arc(t: &mut Tracer, p: &[f64]) {
    let Some(&s) = t.now.last() else { return };
    let (mut rx, mut ry, turn, end) = (p[0].abs(), p[1].abs(), p[2].to_radians(), [p[5], p[6]]);
    if rx == 0.0 || ry == 0.0 || s == end {
        t.now.push(end);
        return;
    }
    let (sin, cos) = turn.sin_cos();
    let (dx, dy) = ((s[0] - end[0]) / 2.0, (s[1] - end[1]) / 2.0);
    let (x, y) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let grow = (x / rx).powi(2) + (y / ry).powi(2);
    if grow > 1.0 {
        rx *= grow.sqrt();
        ry *= grow.sqrt();
    }
    let under = (rx * y).powi(2) + (ry * x).powi(2);
    let k = (((rx * ry).powi(2) - under) / under).max(0.0).sqrt()
        * if (p[3] != 0.0) == (p[4] != 0.0) {
            -1.0
        } else {
            1.0
        };
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let centre = [
        cos * cx - sin * cy + (s[0] + end[0]) / 2.0,
        sin * cx + cos * cy + (s[1] + end[1]) / 2.0,
    ];
    let from = ((y - cy) / ry).atan2((x - cx) / rx);
    let to = ((-y - cy) / ry).atan2((-x - cx) / rx);
    let mut sweep = to - from;
    if p[4] != 0.0 && sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    } else if p[4] == 0.0 && sweep > 0.0 {
        sweep -= std::f64::consts::TAU;
    }
    let n = pieces(rx.max(ry) * sweep * sweep / 8.0);
    for i in 1..n {
        let (sin_a, cos_a) = (from + sweep * i as f64 / n as f64).sin_cos();
        t.now.push([
            centre[0] + cos * rx * cos_a - sin * ry * sin_a,
            centre[1] + sin * rx * cos_a + cos * ry * sin_a,
        ]);
    }
    t.now.push(end);
}

fn combine(a: &Area, b: &Area, rule: OverlayRule) -> Area {
    a.overlay(b, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect()
}

/// Contours under their own rule, as an area whose holes the even-odd rule keeps.
fn settle(contours: Area, rule: FillRule) -> Area {
    let none: Area = Vec::new();
    contours
        .overlay(&none, OverlayRule::Subject, rule)
        .into_iter()
        .flatten()
        .collect()
}

fn saved(regions: &[GeometryPath]) -> Area {
    regions.iter().fold(Vec::new(), |all, region| {
        let d = core_svg_export::geometry_blob_to_svg_path(&region.commands_blob, None);
        let rule = if region.winding_rule.as_str() == "EVENODD" {
            FillRule::EvenOdd
        } else {
            FillRule::NonZero
        };
        combine(
            &all,
            &settle(trace(&d).into_iter().map(|c| c.0).collect(), rule),
            OverlayRule::Union,
        )
    })
}

/// A layer's outline: its contours and whether each is closed.
fn outline(node: &SceneNode) -> Vec<(Contour, bool)> {
    let boxed = matches!(
        node.type_.value(),
        Some(NodeType::Frame | NodeType::Component | NodeType::Instance)
    );
    if boxed {
        let mut plain = node.clone();
        plain.type_ = scene_graph::types::Field::Value(NodeType::Rectangle);
        return node_outline_path(&plain).map_or_else(Vec::new, |d| trace(&d));
    }
    node_outline_path(node).map_or_else(Vec::new, |d| trace(&d))
}

fn paints(stroke: &Stroke) -> bool {
    stroke.visible && stroke.opacity > 0.0 && stroke.weight > 0.0
}

/// The band a stroke covers along `contours`, on its own side of `inside`.
fn band(node: &SceneNode, stroke: &Stroke, contours: &[(Contour, bool)], inside: &Area) -> Area {
    let side = stroke.align.as_str();
    let open = contours.iter().all(|c| !c.1);
    let side = if open { "CENTER" } else { side };
    let width = if side == "CENTER" {
        stroke.weight
    } else {
        stroke.weight * 2.0
    };
    let join = stroke
        .join
        .value()
        .or(node.stroke_join.value())
        .map_or("MITER", |j| j.as_str());
    let cap = stroke
        .cap
        .value()
        .or(node.stroke_cap.value())
        .map_or("NONE", |c| c.as_str());
    let end = || match cap {
        "ROUND" => LineCap::Round(0.1),
        "SQUARE" => LineCap::Square,
        _ => LineCap::Butt,
    };
    let style = || {
        StrokeStyle::new(width)
            .start_cap(end())
            .end_cap(end())
            .line_join(match join {
                "ROUND" => LineJoin::Round(0.1),
                "BEVEL" => LineJoin::Bevel,
                // A miter limit of 4 is a corner of 29 degrees.
                _ => LineJoin::Miter(0.505),
            })
    };
    let mut all: Area = Vec::new();
    for (contour, closed) in contours {
        let mut contour = contour.clone();
        contour.dedup();
        if *closed && contour.len() > 1 && contour.first() == contour.last() {
            contour.pop();
        }
        if contour.len() < 2 {
            continue;
        }
        let one: Area = contour
            .stroke(style(), *closed)
            .into_iter()
            .flatten()
            .collect();
        all = combine(&all, &one, OverlayRule::Union);
    }
    match side {
        "INSIDE" => combine(&all, inside, OverlayRule::Intersect),
        "OUTSIDE" => combine(&all, inside, OverlayRule::Difference),
        _ => all,
    }
}

fn moved(area: Area, m: &Mat3) -> Area {
    area.into_iter()
        .map(|c| {
            c.into_iter()
                .map(|p| {
                    let (x, y) = map_point(m, p[0], p[1]);
                    [x, y]
                })
                .collect()
        })
        .collect()
}

/// What a layer gives a boolean operation: its fill, its strokes, or its children's shapes.
fn operand(graph: &Graph, node: &SceneNode, depth: usize) -> Area {
    if depth > DEEPEST {
        return Vec::new();
    }
    match node.type_.value() {
        Some(NodeType::BooleanOperation) => return result(graph, node, depth),
        Some(NodeType::Frame | NodeType::Group | NodeType::Component | NodeType::Instance) => {
            return children(graph, node).fold(Vec::new(), |all, child| {
                combine(&all, &placed(graph, child, depth), OverlayRule::Union)
            });
        }
        _ => {}
    }
    let contours = outline(node);
    let geometry = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    let inside = if geometry.is_empty() {
        settle(
            contours.iter().map(|c| c.0.clone()).collect(),
            FillRule::EvenOdd,
        )
    } else {
        saved(geometry)
    };
    let strokes: Vec<&Stroke> = node
        .strokes
        .value()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|s| paints(s))
        .collect();
    if strokes.is_empty() {
        return inside;
    }
    let filled = node
        .fills
        .value()
        .is_some_and(|f| f.iter().any(|f| f.visible && f.opacity > 0.0));
    let contours = if contours.is_empty() {
        inside.iter().map(|c| (c.clone(), true)).collect()
    } else {
        contours
    };
    let start = if filled { inside.clone() } else { Vec::new() };
    strokes.into_iter().fold(start, |all, stroke| {
        combine(
            &all,
            &band(node, stroke, &contours, &inside),
            OverlayRule::Union,
        )
    })
}

fn children<'g>(graph: &'g Graph, node: &'g SceneNode) -> impl Iterator<Item = &'g SceneNode> {
    let ids = node.child_ids.value().map_or(&[][..], Vec::as_slice);
    ids.iter()
        .filter_map(|id| graph.node(id))
        .filter(|n| n.visible.value().copied().unwrap_or(true))
}

fn placed(graph: &Graph, node: &SceneNode, depth: usize) -> Area {
    moved(operand(graph, node, depth + 1), &node_local_matrix(node))
}

fn result(graph: &Graph, node: &SceneNode, depth: usize) -> Area {
    let rule = match node.boolean_operation.value().map(|o| o.as_str()) {
        Some("SUBTRACT") => OverlayRule::Difference,
        Some("INTERSECT") => OverlayRule::Intersect,
        Some("EXCLUDE") => OverlayRule::Xor,
        _ => OverlayRule::Union,
    };
    let mut operands = children(graph, node);
    let Some(first) = operands.next() else {
        return Vec::new();
    };
    let first = placed(graph, first, depth);
    operands.fold(first, |all, child| {
        combine(&all, &placed(graph, child, depth), rule)
    })
}

fn written(area: &Area) -> String {
    let mut d = String::new();
    for contour in area {
        for (i, p) in contour.iter().enumerate() {
            let round = |n: f64| (n * 1000.0).round() / 1000.0;
            d.push_str(&format!(
                "{}{} {}",
                if i == 0 { 'M' } else { 'L' },
                round(p[0]),
                round(p[1])
            ));
        }
        d.push('Z');
    }
    d
}

/// A boolean operation's result as path data for the even-odd rule, `None` when it is empty.
pub fn boolean_path(graph: &Graph, node: &SceneNode) -> Option<String> {
    let area = result(graph, node, 0);
    (!area.is_empty()).then(|| written(&area))
}

/// A layer's strokes as one filled area.
pub fn stroke_outline(graph: &Graph, node: &SceneNode) -> Option<StrokeOutlinePath> {
    let contours = if node.type_.value() == Some(&NodeType::BooleanOperation) {
        result(graph, node, 0)
            .into_iter()
            .map(|c| (c, true))
            .collect()
    } else {
        outline(node)
    };
    let inside = settle(
        contours.iter().map(|c| c.0.clone()).collect(),
        FillRule::EvenOdd,
    );
    let strokes = node.strokes.value().map_or(&[][..], Vec::as_slice);
    let area = strokes
        .iter()
        .filter(|s| paints(s))
        .fold(Vec::new(), |all, stroke| {
            combine(
                &all,
                &band(node, stroke, &contours, &inside),
                OverlayRule::Union,
            )
        });
    (!area.is_empty()).then(|| StrokeOutlinePath {
        d: written(&area),
        even_odd: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(area: &Area) -> f64 {
        let one = |c: &Contour| {
            c.iter()
                .zip(c.iter().cycle().skip(1))
                .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                .sum::<f64>()
                / 2.0
        };
        area.iter().map(one).sum::<f64>().abs()
    }

    fn read(d: &str) -> Area {
        settle(
            trace(d).into_iter().map(|c| c.0).collect(),
            FillRule::EvenOdd,
        )
    }

    #[test]
    fn a_circle_of_arcs_keeps_its_area() {
        let circle = read("M0 50A50 50 0 1 1 100 50A50 50 0 1 1 0 50Z");
        assert!(
            (size(&circle) - std::f64::consts::PI * 2500.0).abs() < 8.0,
            "{}",
            size(&circle)
        );
    }

    #[test]
    fn a_union_keeps_the_hole_of_its_first_operand() {
        let ring = read("M0 0L80 0L80 80L0 80ZM20 20L60 20L60 60L20 60Z");
        let beside = read("M100 0L160 0L160 80L100 80Z");
        let both = combine(&ring, &beside, OverlayRule::Union);
        assert!(
            (size(&both) - (6400.0 - 1600.0 + 4800.0)).abs() < 0.1,
            "{}",
            size(&both)
        );
        assert_eq!(both.len(), 3);
    }

    #[test]
    fn path_numbers_may_touch() {
        assert_eq!(trace("M-1.5.5L10-2")[0].0, vec![[-1.5, 0.5], [10.0, -2.0]]);
    }
}
