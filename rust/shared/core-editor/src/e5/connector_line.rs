//! `editor/connectors/line.ts`: dragging a selected connector's line, as FigJam does. An elbow
//! segment moves across itself to whole pixels, a curve bends so the point midway along it
//! follows the pointer, and the label slides along the line or off to one side of it. One undo
//! step puts the result back.
//!
//! The helpers it uses from `connectors/controls.ts` and `label.ts` (`elbowJoints`,
//! `dragElbowSegment`, `curveControlPoints`, `dragCurve`, `connectorLabelPositionAt`) are not
//! exported by the Rust graph, so they are written out here over its [`Piece`] type.

use ferrigura_jsmath::node::hypot;
use scene_graph::matrix::{IDENTITY, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::{Piece, Pt, RouteEnd, Side, elbow_control_points};
use scene_graph::types::{
    ConnectorControlPoint, ConnectorControlPointDirection, ConnectorLabelPosition,
    ConnectorLabelPositionOffAxis, ConnectorLabelPositionSection, JsString, NodeField, NodePatch,
    Slot, Vector,
};

use super::align::{js_max, js_min};
use crate::{Editor, R};

const EPSILON: f64 = 1e-6;
/// `ELBOW_STUB`: how far an elbow leaves a layer before it turns.
const ELBOW_STUB: f64 = 48.0;
const CURVE_SAMPLES: u32 = 32;
const OFF_AXIS_SLACK: f64 = 12.0;

/// What a drag on a connector's line holds (`ConnectorLinePart`).
#[derive(Clone, Copy, Debug)]
pub enum LinePart {
    Segment(f64),
    Curve,
    Label,
}

/// A drag on a connector's line (`LineDrag`).
#[derive(Clone, Debug)]
pub struct LineDrag {
    connector: JsString,
    part: LinePart,
    /// Where the press was, in the connector's parent's axes.
    press: Pt,
    pieces: Vec<Piece>,
    joints: (Pt, Pt),
    handles: Option<(Pt, Pt)>,
    /// The label's plate as the drag found it: `x`, `y`, `width`, `height`.
    plate: Option<[f64; 4]>,
}

/// `Math.round`.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `array.at(index)`: the index is truncated (NaN is 0) and a negative one counts from the end.
fn js_at(len: usize, index: f64) -> Option<usize> {
    let at = if index.is_nan() { 0.0 } else { index.trunc() };
    let len = len as f64;
    let at = if at < 0.0 { at + len } else { at };
    (at >= 0.0 && at < len).then_some(at as usize)
}

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn is_straight(piece: &Piece) -> bool {
    let (a, b) = (piece.handle_from, piece.handle_to);
    a.x == 0.0 && a.y == 0.0 && b.x == 0.0 && b.y == 0.0
}

fn controls(piece: &Piece) -> (Pt, Pt) {
    (
        pt(
            piece.from.x + piece.handle_from.x,
            piece.from.y + piece.handle_from.y,
        ),
        pt(
            piece.to.x + piece.handle_to.x,
            piece.to.y + piece.handle_to.y,
        ),
    )
}

/// `pointAt(piece, t)`.
fn point_at(piece: &Piece, t: f64) -> Pt {
    let (a, b) = (piece.from, piece.to);
    if is_straight(piece) {
        return pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    }
    let (c1, c2) = controls(piece);
    let u = 1.0 - t;
    pt(
        u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x,
        u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y,
    )
}

fn length_of(piece: &Piece) -> f64 {
    if is_straight(piece) {
        return hypot(piece.to.x - piece.from.x, piece.to.y - piece.from.y);
    }
    let mut length = 0.0;
    let mut last = piece.from;
    for step in 1..=CURVE_SAMPLES {
        let point = point_at(piece, f64::from(step) / f64::from(CURVE_SAMPLES));
        length += hypot(point.x - last.x, point.y - last.y);
        last = point;
    }
    length
}

fn direction_at(piece: &Piece, t: f64) -> Pt {
    let a = point_at(piece, js_max(0.0, t - 0.001));
    let b = point_at(piece, js_min(1.0, t + 0.001));
    let length = hypot(b.x - a.x, b.y - a.y);
    if length > 0.0 {
        pt((b.x - a.x) / length, (b.y - a.y) / length)
    } else {
        pt(1.0, 0.0)
    }
}

/// `connectorLabelPositionAt(pieces, size, point)` (label.ts:165).
fn label_position_at(
    pieces: &[Piece],
    size: (f64, f64),
    point: Pt,
) -> Option<ConnectorLabelPosition> {
    struct Best {
        distance: f64,
        along: f64,
        direction: Pt,
        across: f64,
    }
    let mut best: Option<Best> = None;
    let mut before = 0.0;
    for piece in pieces {
        let length = length_of(piece);
        let samples = if is_straight(piece) { 1 } else { CURVE_SAMPLES };
        for step in 0..samples {
            let (s, n) = (f64::from(step), f64::from(samples));
            let a = point_at(piece, s / n);
            let b = point_at(piece, (s + 1.0) / n);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let span = hypot(dx, dy);
            let u = if span > 0.0 {
                js_max(
                    0.0,
                    js_min(
                        1.0,
                        ((point.x - a.x) * dx + (point.y - a.y) * dy) / (span * span),
                    ),
                )
            } else {
                0.0
            };
            let near = pt(a.x + dx * u, a.y + dy * u);
            let distance = hypot(point.x - near.x, point.y - near.y);
            if best
                .as_ref()
                .is_some_and(|b| distance >= b.distance - EPSILON)
            {
                continue;
            }
            let direction = if span > 0.0 {
                pt(dx / span, dy / span)
            } else {
                direction_at(piece, s / n)
            };
            // `above(direction)`: the side to the left of a run along it.
            let side = pt(direction.y, -direction.x);
            best = Some(Best {
                distance,
                along: before + (length * (s + u)) / n,
                direction,
                across: (point.x - near.x) * side.x + (point.y - near.y) * side.y,
            });
        }
        before += length;
    }
    let best = best.filter(|_| before > 0.0)?;
    let half = before / 2.0;
    let extent = best.direction.y.abs() * size.0 + best.direction.x.abs() * size.1;
    let beside = best.distance > extent / 2.0 + OFF_AXIS_SLACK;
    let side = if best.across > 0.0 {
        ConnectorLabelPositionOffAxis::Above
    } else {
        ConnectorLabelPositionOffAxis::Below
    };
    Some(ConnectorLabelPosition {
        section: if best.along > half + EPSILON {
            ConnectorLabelPositionSection::MiddleToEnd
        } else {
            ConnectorLabelPositionSection::MiddleToStart
        },
        offset: js_min(1.0, (best.along - half).abs() / half),
        off_axis: if beside {
            side
        } else {
            ConnectorLabelPositionOffAxis::None
        },
    })
}

/// `routeSide(end, side).joint`: a stub's length out of the layer, or the free end's point.
fn joint(end: &RouteEnd, side: Side) -> Pt {
    let at = match &end.r#box {
        Some(b) => {
            let o = side.outward();
            pt(
                b.x + (b.width * (o.x + 1.0)) / 2.0,
                b.y + (b.height * (o.y + 1.0)) / 2.0,
            )
        }
        None => end.point,
    };
    if end.r#box.is_some() {
        let o = side.outward();
        pt(at.x + o.x * ELBOW_STUB, at.y + o.y * ELBOW_STUB)
    } else {
        at
    }
}

type Direction = ConnectorControlPointDirection;

fn control(position: Pt, direction: Direction) -> ConnectorControlPoint {
    ConnectorControlPoint {
        direction,
        position: position.vector(),
    }
}

/// `dragElbowSegment(pieces, joints, index, offset)` (controls.ts:178).
fn drag_elbow_segment(
    pieces: &[Piece],
    (start_joint, end_joint): (Pt, Pt),
    index: f64,
    offset: f64,
) -> Vec<ConnectorControlPoint> {
    // `pieces.at(index)`, but `index < 0` is refused.
    let found = js_at(pieces.len(), index).filter(|_| index >= 0.0 || index.is_nan());
    let Some(i) = found else {
        return elbow_control_points(pieces);
    };
    let piece = &pieces[i];
    let direction = if (piece.from.x - piece.to.x).abs() < EPSILON {
        Direction::Vertical
    } else {
        Direction::Horizontal
    };
    let across = if direction == Direction::Vertical {
        Direction::Horizontal
    } else {
        Direction::Vertical
    };
    let x = (piece.from.x + piece.to.x) / 2.0;
    let y = (piece.from.y + piece.to.y) / 2.0;
    let moved = control(
        if direction == Direction::Vertical {
            pt(offset, y)
        } else {
            pt(x, offset)
        },
        direction,
    );
    // The comparisons and slices use the index as given: a fractional one is neither first nor
    // last, and `slice(0, index + 1)` truncates the sum.
    let upto = if index.is_nan() {
        0
    } else {
        (index + 1.0).trunc().min(pieces.len() as f64) as usize
    };
    let mut points = if index == 0.0 {
        vec![control(start_joint, across)]
    } else {
        elbow_control_points(&pieces[..upto])
    };
    points.push(moved);
    if index == (pieces.len() - 1) as f64 {
        points.push(control(end_joint, across));
    } else {
        points.extend(elbow_control_points(&pieces[i..]));
    }
    points
}

fn shifted(point: Pt, by: Pt) -> Vector {
    Vector {
        x: point.x + by.x,
        y: point.y + by.y,
    }
}

impl Editor {
    /// A canvas point in the connector's parent's axes.
    fn in_parent(g: &Graph, parent: Option<&JsString>, x: f64, y: f64) -> Pt {
        let to_parent = invert(&g.parent_world_matrix_of(parent)).unwrap_or(IDENTITY);
        let (px, py) = map_point(&to_parent, x, y);
        pt(px, py)
    }

    /// `connectorLineBegin(connectorId, part, x, y)`.
    pub fn connector_line_begin(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        part: LinePart,
        x: f64,
        y: f64,
    ) -> R<()> {
        self.connector_line_cancel(g)?;
        let Some(connector) = g.node(id).cloned() else {
            return Ok(());
        };
        let Some(route) = g.connector_route(&connector)? else {
            return Ok(());
        };
        let plate = g
            .connector_sublayers(&connector)
            .and_then(|parts| g.node(&parts.label_background))
            .map(|p| {
                [
                    crate::layout::num(&connector.x) + crate::layout::num(&p.x),
                    crate::layout::num(&connector.y) + crate::layout::num(&p.y),
                    crate::layout::num(&p.width),
                    crate::layout::num(&p.height),
                ]
            });
        let curve = route.pieces.first();
        let handles = route.controls.curve.or_else(|| {
            curve.map(|piece| {
                let (a, b) = controls(piece);
                (a, b)
            })
        });
        let joints = (
            joint(&route.start, route.sides.0),
            joint(&route.end, route.sides.1),
        );
        let parent = crate::truthy_parent(&connector).cloned();
        self.e5.line = Some(LineDrag {
            connector: id.clone(),
            part,
            press: Self::in_parent(g, parent.as_ref(), x, y),
            pieces: route.pieces,
            joints,
            handles,
            plate,
        });
        let label = match part {
            LinePart::Segment(_) => "Move connector segment",
            LinePart::Curve => "Bend connector",
            LinePart::Label => "Move connector label",
        };
        self.begin_node_preview(g, JsString::from(label))
    }

    /// `connectorLineDrag(x, y)`.
    pub fn connector_line_drag(&mut self, g: &mut Graph, x: f64, y: f64) -> R<()> {
        let Some(current) = self.e5.line.clone() else {
            return Ok(());
        };
        let Some(connector) = g.node(&current.connector).cloned() else {
            return Ok(());
        };
        let parent = crate::truthy_parent(&connector).cloned();
        let point = Self::in_parent(g, parent.as_ref(), x, y);
        let delta = pt(point.x - current.press.x, point.y - current.press.y);
        // Control points sit in the connector's own axes.
        let local = pt(
            -crate::layout::num(&connector.x),
            -crate::layout::num(&connector.y),
        );
        let patch = match current.part {
            LinePart::Label => {
                let Some([px, py, width, height]) = current.plate else {
                    return Ok(());
                };
                // The label's centre follows the pointer, wherever the plate was grabbed.
                let centre = pt(px + width / 2.0 + delta.x, py + height / 2.0 + delta.y);
                match label_position_at(&current.pieces, (width, height), centre) {
                    Some(position) => {
                        NodeField::Connectorlabelposition(Slot::Value(Some(position)))
                    }
                    None => return Ok(()),
                }
            }
            LinePart::Curve => {
                let Some((first, second)) = current.handles else {
                    return Ok(());
                };
                let shift = |p: Pt| pt(p.x + (delta.x * 4.0) / 3.0, p.y + (delta.y * 4.0) / 3.0);
                NodeField::Connectorcurvehandles(Slot::Value(Some((
                    shifted(shift(first), local),
                    shifted(shift(second), local),
                ))))
            }
            LinePart::Segment(index) => {
                let found = js_at(current.pieces.len(), index).and_then(|i| current.pieces.get(i));
                let Some(piece) = found else {
                    return Ok(());
                };
                let vertical = piece.from.x == piece.to.x;
                let offset = js_round(if vertical {
                    piece.from.x + delta.x
                } else {
                    piece.from.y + delta.y
                });
                let points = drag_elbow_segment(&current.pieces, current.joints, index, offset);
                NodeField::Connectorcontrolpoints(Slot::Value(
                    points
                        .into_iter()
                        .map(|c| ConnectorControlPoint {
                            position: shifted(Pt::of(&c.position), local),
                            ..c
                        })
                        .collect(),
                ))
            }
        };
        self.preview_update(g, &current.connector, NodePatch(vec![patch]))
    }

    /// `connectorLineCommit()`.
    pub fn connector_line_commit(&mut self, g: &mut Graph) -> R<()> {
        if self.e5.line.take().is_some() {
            self.commit_preview(g)?;
        }
        self.request_render();
        Ok(())
    }

    /// `connectorLineCancel()`.
    pub fn connector_line_cancel(&mut self, g: &mut Graph) -> R<()> {
        if self.e5.line.take().is_some() {
            self.cancel_preview(g)?;
        }
        self.request_render();
        Ok(())
    }
}
