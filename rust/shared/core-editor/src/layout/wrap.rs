//! `wrapInAutoLayout(ctx, selectedNodes)` (`editor/structure/auto-layout-wrap.ts:50`): sibling
//! layers go into a new auto layout frame that takes the slot of the topmost one, and undo puts
//! every layer back in its old slot, place and size.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    AxisSizingMode, JsString, LayoutAlign, LayoutCounterAlign, LayoutMode, NodeField, NodePatch,
    SceneNode, Slot,
};

use crate::{Act, Editor, R, child_ids, index_of, node_id, patch, slot};

/// What a wrap's redo and undo need (auto-layout-wrap.ts:84-:110).
#[derive(Debug)]
pub struct AutoWrap {
    parent_id: JsString,
    frame_id: JsString,
    fields: NodePatch,
    sorted: Vec<JsString>,
    slot: f64,
    order: Vec<JsString>,
    geometry: Vec<(JsString, NodePatch)>,
    prev_selection: Vec<JsString>,
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// es-toolkit `median(nums)`: NaN for none, the mean of the middle two for an even count.
fn median(mut nums: Vec<f64>) -> f64 {
    if nums.is_empty() {
        return f64::NAN;
    }
    nums.sort_by(|a, b| {
        (a - b)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let middle = nums.len() / 2;
    if nums.len().is_multiple_of(2) {
        (nums[middle - 1] + nums[middle]) / 2.0
    } else {
        nums[middle]
    }
}

/// `a - b || c - d` as a sort comparator: NaN and zero fall through to the second key.
fn by_two(a: f64, b: f64, c: f64, d: f64) -> std::cmp::Ordering {
    let first = a - b;
    let diff = if first != 0.0 && !first.is_nan() {
        first
    } else {
        c - d
    };
    diff.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
}

fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

/// `captureGeometry(ctx, nodes)`: each layer and everything inside it, in visiting order.
fn capture_geometry(g: &Graph, nodes: &[SceneNode]) -> Vec<(JsString, NodePatch)> {
    fn visit(g: &Graph, node: &SceneNode, out: &mut Vec<(JsString, NodePatch)>) {
        let id = node_id(node);
        let rect = patch(vec![
            NodeField::X(slot(&node.x)),
            NodeField::Y(slot(&node.y)),
            NodeField::Width(slot(&node.width)),
            NodeField::Height(slot(&node.height)),
        ]);
        match out.iter_mut().find(|(at, _)| *at == id) {
            Some(entry) => entry.1 = rect,
            None => out.push((id, rect)),
        }
        for child in child_ids(node) {
            if let Some(child) = g.node(child) {
                visit(g, child, out);
            }
        }
    }
    let mut out = Vec::new();
    for node in nodes {
        visit(g, node, &mut out);
    }
    out
}

impl Editor {
    /// `inferGap(ctx, nodes, direction)`: the spacing the layers already have, rounded.
    fn infer_gap(g: &mut Graph, nodes: &[SceneNode], horizontal: bool) -> f64 {
        let mut placed: Vec<((f64, f64), f64)> = nodes
            .iter()
            .map(|node| {
                let position = g.get_absolute_position(&node_id(node));
                let size = if horizontal {
                    number(&node.width)
                } else {
                    number(&node.height)
                };
                (position, size)
            })
            .collect();
        placed.sort_by(|((ax, ay), _), ((bx, by), _)| {
            if horizontal {
                by_two(*ax, *bx, *ay, *by)
            } else {
                by_two(*ay, *by, *ax, *bx)
            }
        });
        let gaps: Vec<f64> = placed
            .windows(2)
            .map(|pair| {
                let (((px, py), size), ((x, y), _)) = (pair[0], pair[1]);
                if horizontal {
                    x - (px + size)
                } else {
                    y - (py + size)
                }
            })
            .collect();
        if gaps.is_empty() {
            0.0
        } else {
            js_round(median(gaps))
        }
    }

    /// `wrapInAutoLayout(ctx, selectedNodes)`: the new frame, or `None` when the layers are not
    /// siblings.
    pub(crate) fn wrap_in_auto_layout(
        &mut self,
        g: &mut Graph,
        nodes: &[SceneNode],
    ) -> R<Option<JsString>> {
        let Some(parent_id) = self.wrap_parent_id(g, nodes)? else {
            return Ok(None);
        };
        let Some(parent) = g.node(&parent_id) else {
            return Ok(None);
        };
        let prev_selection = self.state.selected_ids.clone();
        let order = child_ids(parent).to_vec();
        let geometry = capture_geometry(g, nodes);
        let refs: Vec<&SceneNode> = nodes.iter().collect();
        let bounds = g.axis_aligned_bounds_in_parent(&refs, &parent_id);
        let horizontal = !(nodes.len() <= 1 || bounds.height > bounds.width);
        let direction = if horizontal {
            LayoutMode::Horizontal
        } else {
            LayoutMode::Vertical
        };
        let gap = Self::infer_gap(g, nodes, horizontal);
        let fields = patch(vec![
            NodeField::Name(Slot::Value(JsString::from("Frame"))),
            NodeField::X(Slot::Value(bounds.x)),
            NodeField::Y(Slot::Value(bounds.y)),
            NodeField::Width(Slot::Value(bounds.width)),
            NodeField::Height(Slot::Value(bounds.height)),
            NodeField::Layoutmode(Slot::Value(direction)),
            NodeField::Primaryaxissizing(Slot::Value(AxisSizingMode::Hug)),
            NodeField::Counteraxissizing(Slot::Value(AxisSizingMode::Hug)),
            NodeField::Itemspacing(Slot::Value(gap)),
            NodeField::Primaryaxisalign(Slot::Value(LayoutAlign::Min)),
            NodeField::Counteraxisalign(Slot::Value(LayoutCounterAlign::Min)),
            NodeField::Fills(Slot::Value(Vec::new())),
        ]);
        let mut placed: Vec<(JsString, (f64, f64))> = nodes
            .iter()
            .map(|n| {
                let id = node_id(n);
                let position = g.get_absolute_position(&id);
                (id, position)
            })
            .collect();
        placed.sort_by(|(_, (ax, ay)), (_, (bx, by))| by_two(*ay, *by, *ax, *bx));
        let sorted = placed.into_iter().map(|(id, _)| id).collect();
        let slot = nodes
            .iter()
            .map(|n| index_of(&order, &node_id(n)))
            .fold(f64::NEG_INFINITY, f64::max)
            + 1.0;
        let mut wrap = AutoWrap {
            parent_id,
            frame_id: JsString::default(),
            fields,
            sorted,
            slot,
            order,
            geometry,
            prev_selection,
        };
        wrap.frame_id = self.redo_auto_wrap(g, &wrap, None)?;
        let frame_id = wrap.frame_id.clone();
        let wrap = Rc::new(wrap);
        self.push(
            g,
            &JsString::from("Wrap in auto layout"),
            Program::Run(Act::AutoWrap(wrap.clone(), true)),
            Program::Run(Act::AutoWrap(wrap, false)),
        );
        Ok(Some(frame_id))
    }

    /// `wrap(frameId)` (auto-layout-wrap.ts:84).
    fn redo_auto_wrap(
        &mut self,
        g: &mut Graph,
        wrap: &AutoWrap,
        frame_id: Option<&JsString>,
    ) -> R<JsString> {
        let mut fields = wrap.fields.clone();
        if let Some(id) = frame_id {
            fields.0.push(NodeField::Id(Slot::Value(id.clone())));
        }
        let frame = g.create_node("FRAME", &wrap.parent_id, &fields)?;
        g.insert_child_at(&frame, &wrap.parent_id, wrap.slot)?;
        for id in &wrap.sorted {
            g.reparent_node(id, &frame)?;
        }
        super::compute_layout(&mut self.layout, g, &frame)?;
        self.run_layout_for_node(g, &frame)?;
        self.set_selected_ids(vec![frame.clone()]);
        Ok(frame)
    }

    /// The wrap's redo (`true`) or undo (`false`) (auto-layout-wrap.ts:100-:110).
    pub(crate) fn run_auto_wrap_act(
        &mut self,
        g: &mut Graph,
        wrap: &AutoWrap,
        redo: bool,
    ) -> R<()> {
        if redo {
            self.redo_auto_wrap(g, wrap, Some(&wrap.frame_id))?;
            return Ok(());
        }
        for id in &wrap.sorted {
            g.reparent_node(id, &wrap.parent_id)?;
        }
        g.delete_node(&wrap.frame_id)?;
        for (index, id) in wrap.order.iter().enumerate() {
            g.insert_child_at(id, &wrap.parent_id, index as f64)?;
        }
        for (id, rect) in &wrap.geometry {
            g.update_node(id, rect.clone())?;
        }
        self.run_layout_for_parents(g, std::slice::from_ref(&wrap.parent_id))?;
        self.set_selected_ids(wrap.prev_selection.clone());
        Ok(())
    }
}
