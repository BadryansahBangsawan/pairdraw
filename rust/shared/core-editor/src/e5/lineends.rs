//! `editor/line-ends.ts` and `geometry/line-ends.ts`: dragging an end of a line.

use ferrigura_jsmath::node::{atan2, cos, hypot, sin};
use scene_graph::matrix::{Mat3, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::local_transform_from_world;
use scene_graph::scene::resize::scale_vector_network;
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::layout::num;
use crate::{Editor, R, kind, patch, truthy_parent};

type Point = (f64, f64);

/// A line drag in progress (`drag` in `createLineEndActions`).
#[derive(Clone, Debug)]
pub struct LineDrag {
    line: SceneNode,
    id: JsString,
    moving_end: bool,
    ends: [Point; 2],
    press: Point,
}

/// `isLineLike(node)` (geometry/line-ends.ts:20): exactly one side is zero.
fn is_line_like(node: &SceneNode) -> bool {
    (num(&node.width) == 0.0) != (num(&node.height) == 0.0)
}

/// `lineEndPoints(node)`.
fn line_end_points(node: &SceneNode) -> [Point; 2] {
    if num(&node.height) == 0.0 {
        [(0.0, 0.0), (num(&node.width), 0.0)]
    } else {
        [(0.0, 0.0), (0.0, num(&node.height))]
    }
}

/// `snapped(vector)`: along the nearest 45 degree direction, as far as it reaches along it.
fn snapped(v: Point) -> Point {
    let step = std::f64::consts::PI / 4.0;
    let angle = (atan2(v.1, v.0) / step).round_ties_up() * step;
    let direction = (cos(angle), sin(angle));
    let reach = v.0 * direction.0 + v.1 * direction.1;
    (direction.0 * reach, direction.1 * reach)
}

/// `draggedLineEnds(ends, end, delta, modifiers)`.
fn dragged_line_ends(
    ends: [Point; 2],
    moving_end: bool,
    delta: Point,
    shift: bool,
    alt: bool,
) -> [Point; 2] {
    let moving = usize::from(moving_end);
    let fixed = ends[1 - moving];
    let anchor = if alt {
        ((ends[0].0 + ends[1].0) / 2.0, (ends[0].1 + ends[1].1) / 2.0)
    } else {
        fixed
    };
    let mut reach = (
        ends[moving].0 + delta.0 - anchor.0,
        ends[moving].1 + delta.1 - anchor.1,
    );
    if shift {
        reach = snapped(reach);
    }
    let dragged = (anchor.0 + reach.0, anchor.1 + reach.1);
    let other = if alt {
        (anchor.0 - reach.0, anchor.1 - reach.1)
    } else {
        fixed
    };
    if moving == 1 {
        [other, dragged]
    } else {
        [dragged, other]
    }
}

/// `f64::round` as JavaScript's `Math.round` (halves go up).
trait RoundTiesUp {
    fn round_ties_up(self) -> f64;
}

impl RoundTiesUp for f64 {
    fn round_ties_up(self) -> f64 {
        let floor = self.floor();
        if self - floor >= 0.5 {
            floor + 1.0
        } else {
            floor
        }
    }
}

impl Editor {
    /// `aimLine(graph, line, start, end)` (geometry/line-ends.ts:93): the changes that run `line`
    /// from `start` to `end` in world space, `None` when the ends meet.
    fn aim_line(g: &Graph, line: &SceneNode, start: Point, end: Point) -> R<Option<NodePatch>> {
        let (dx, dy) = (end.0 - start.0, end.1 - start.1);
        let length = hypot(dx, dy);
        if length < 1e-6 {
            return Ok(None);
        }
        let along_width = num(&line.height) == 0.0;
        let angle = if along_width {
            atan2(dy, dx)
        } else {
            atan2(-dx, dy)
        };
        let (c, s) = (cos(angle), sin(angle));
        let world: Mat3 = [c, -s, start.0, s, c, start.1, 0.0, 0.0, 1.0];
        let (width, height) = if along_width {
            (length, 0.0)
        } else {
            (0.0, length)
        };
        let mut sized = line.clone();
        sized.width = scene_graph::types::Field::Value(width);
        sized.height = scene_graph::types::Field::Value(height);
        let parent_world = g.parent_world_matrix_of(truthy_parent(line));
        let Some(t) = local_transform_from_world(&sized, &world, &parent_world) else {
            return Ok(None);
        };
        let mut fields = vec![
            NodeField::Rotation(Slot::Value(t.rotation)),
            NodeField::Flipx(Slot::Value(t.flip_x)),
            NodeField::Flipy(Slot::Value(t.flip_y)),
            NodeField::X(Slot::Value(t.x)),
            NodeField::Y(Slot::Value(t.y)),
            NodeField::Width(Slot::Value(width)),
            NodeField::Height(Slot::Value(height)),
        ];
        let network = line.vector_network.value().and_then(Option::as_ref);
        if let Some(scaled) =
            scale_vector_network(network, num(&line.width), num(&line.height), width, height)
        {
            fields.push(NodeField::Vectornetwork(Slot::Value(Some(scaled))));
        }
        Ok(Some(patch(fields)))
    }

    /// `lineEndBegin(nodeId, end, x, y)` (line-ends.ts:30).
    pub fn line_end_begin(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        moving_end: bool,
        x: f64,
        y: f64,
    ) -> R<()> {
        self.line_end_cancel(g)?;
        let Some(line) = g.node(id).cloned() else {
            return Ok(());
        };
        // `layerRotates`: a sticky keeps its angle.
        if !is_line_like(&line) || kind(&line) == "STICKY" {
            return Ok(());
        }
        let world = g.world_matrix_of(&line);
        let [a, b] = line_end_points(&line);
        let ends = [map_point(&world, a.0, a.1), map_point(&world, b.0, b.1)];
        self.e5.drag = Some(LineDrag {
            line,
            id: id.clone(),
            moving_end,
            ends,
            press: (x, y),
        });
        self.begin_node_preview(g, JsString::from("Move line end"))
    }

    /// `lineEndDrag(x, y, modifiers)` (line-ends.ts:44).
    pub fn line_end_drag(
        &mut self,
        g: &mut Graph,
        x: f64,
        y: f64,
        shift: bool,
        alt: bool,
    ) -> R<()> {
        let Some(drag) = self.e5.drag.clone() else {
            return Ok(());
        };
        let delta = (x - drag.press.0, y - drag.press.1);
        let [start, end] = dragged_line_ends(drag.ends, drag.moving_end, delta, shift, alt);
        if let Some(changes) = Self::aim_line(g, &drag.line, start, end)? {
            self.preview_update(g, &drag.id, changes)?;
        }
        self.request_render();
        Ok(())
    }

    /// `lineEndCommit()` (line-ends.ts:54).
    pub fn line_end_commit(&mut self, g: &mut Graph) -> R<()> {
        if self.e5.drag.take().is_some() {
            self.commit_preview(g)?;
        }
        self.request_render();
        Ok(())
    }

    /// `lineEndCancel()` (line-ends.ts:60).
    pub fn line_end_cancel(&mut self, g: &mut Graph) -> R<()> {
        if self.e5.drag.take().is_some() {
            self.cancel_preview(g)?;
        }
        self.request_render();
        Ok(())
    }
}
