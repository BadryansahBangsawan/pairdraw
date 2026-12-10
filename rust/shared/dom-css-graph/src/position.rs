//! `constraintSizes`, `placement` and `addPositioning` (`export/position.ts`).

use js_value::JsObject;
use scene_graph::types::{
    ConstraintType, LayoutMode, NodeType, SceneNode, SceneNodeLayoutPositioning,
};

use crate::border::border_widths;
use crate::num;
use crate::read::{R, number, set};

#[derive(Clone, Copy, PartialEq)]
pub enum Axis {
    Width,
    Height,
}

impl Axis {
    fn start(self) -> &'static str {
        match self {
            Axis::Width => "left",
            Axis::Height => "top",
        }
    }
    fn end(self) -> &'static str {
        match self {
            Axis::Width => "right",
            Axis::Height => "bottom",
        }
    }
    fn size(self) -> &'static str {
        match self {
            Axis::Width => "width",
            Axis::Height => "height",
        }
    }
    fn size_of(self, node: &SceneNode) -> f64 {
        number(match self {
            Axis::Width => &node.width,
            Axis::Height => &node.height,
        })
    }
    fn at_of(self, node: &SceneNode) -> f64 {
        number(match self {
            Axis::Width => &node.x,
            Axis::Height => &node.y,
        })
    }
    fn constraint_of(self, node: &SceneNode) -> Option<ConstraintType> {
        match self {
            Axis::Width => node.horizontal_constraint.value().copied(),
            Axis::Height => node.vertical_constraint.value().copied(),
        }
    }
    /// The border width on the start (or end) side of the axis, in `borderWidths` order.
    fn border(self, widths: &[f64; 4], end: bool) -> f64 {
        match (self, end) {
            (Axis::Width, false) => widths[3],
            (Axis::Width, true) => widths[1],
            (Axis::Height, false) => widths[0],
            (Axis::Height, true) => widths[2],
        }
    }
}

/// A percentage of the containing block moved by a length, as `calc()` when it moves.
fn shifted(base: &str, by: f64) -> String {
    if num::fixed(by, 3) == 0.0 {
        return base.to_owned();
    }
    format!(
        "calc({base} {} {})",
        if by < 0.0 { '-' } else { '+' },
        num::length(by.abs())
    )
}

struct Placed {
    kind: Option<ConstraintType>,
    room: f64,
    before: f64,
    after: f64,
}

/// `placedAxis(node, parent, axis)`.
fn placed_axis(node: &SceneNode, parent: Option<&SceneNode>, axis: Axis) -> R<Placed> {
    let border = parent.map(border_widths).transpose()?;
    let inset = border.map_or(0.0, |b| axis.border(&b, false));
    let parent_size = parent.map_or(0.0, |p| axis.size_of(p));
    let room = parent_size - inset - border.map_or(0.0, |b| axis.border(&b, true));
    let kind = if parent.is_some() && room > 0.0 {
        axis.constraint_of(node)
    } else {
        Some(ConstraintType::Min)
    };
    let before = axis.at_of(node) - inset;
    Ok(Placed {
        kind,
        room,
        before,
        after: room - before - axis.size_of(node),
    })
}

/// `constraintSizes(node, parent, axis)`.
pub fn constraint_sizes(node: &SceneNode, parent: Option<&SceneNode>, axis: Axis) -> R<bool> {
    let placed = placed_axis(node, parent, axis)?;
    Ok(matches!(
        placed.kind,
        Some(ConstraintType::Stretch | ConstraintType::Scale)
    ))
}

/// `placement(node, parent)`: `Some(frame)` when the parent leaves the layer to its coordinates.
pub fn placement<'a>(
    node: &SceneNode,
    parent: Option<&'a SceneNode>,
) -> Option<Option<&'a SceneNode>> {
    let frame = parent.filter(|p| p.type_.value() != Some(&NodeType::Canvas));
    let absolute = node.layout_positioning.value() == Some(&SceneNodeLayoutPositioning::Absolute);
    let none = frame.is_some_and(|f| f.layout_mode.value() == Some(&LayoutMode::None));
    (absolute || none).then_some(frame)
}

/// `addPositioning(style, node, parent)`.
pub fn add_positioning(
    style: &mut JsObject,
    node: &SceneNode,
    parent: Option<&SceneNode>,
) -> R<()> {
    if let Some(frame) = placement(node, parent) {
        set(style, "position", "absolute".into());
        add_constrained_placement(style, node, frame)?;
    } else if node.layout_mode.value() == Some(&LayoutMode::None)
        && node.type_.value() != Some(&NodeType::Text)
        && node.child_ids.value().is_some_and(|c| !c.is_empty())
    {
        set(style, "position", "relative".into());
    }
    Ok(())
}

/// `addConstrainedPlacement(style, node, parent)`.
fn add_constrained_placement(
    style: &mut JsObject,
    node: &SceneNode,
    parent: Option<&SceneNode>,
) -> R<()> {
    for axis in [Axis::Width, Axis::Height] {
        let placed = placed_axis(node, parent, axis)?;
        let (start, end) = (axis.start(), axis.end());
        match placed.kind {
            Some(ConstraintType::Max) => set(style, end, num::length(placed.after)),
            Some(ConstraintType::Center) => set(
                style,
                start,
                shifted("50%", placed.before - placed.room / 2.0),
            ),
            Some(ConstraintType::Stretch) => {
                set(style, start, num::length(placed.before));
                set(
                    style,
                    axis.size(),
                    shifted("100%", axis.size_of(node) - placed.room),
                );
            }
            Some(ConstraintType::Scale) => {
                set(style, start, num::percent(placed.before / placed.room));
                set(
                    style,
                    axis.size(),
                    num::percent(axis.size_of(node) / placed.room),
                );
            }
            _ => set(style, start, num::length(placed.before)),
        }
    }
    Ok(())
}
