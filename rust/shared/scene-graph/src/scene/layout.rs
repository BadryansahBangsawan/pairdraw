//! Graph-taking layout helpers: `layout/` except draw order (slice S5): the aspect-ratio lock
//! (`aspect-ratio.ts`) and Figma's layout sizing (`sizing.ts`).

use super::{Graph, kind_of};
use crate::types::{
    AxisSizingMode, Field, LayoutAlignSelf, NodeField, NodePatch, SceneNode, Slot, TextAutoResize,
    Vector,
};

fn text_of<T: Copy>(field: &Field<T>, name: fn(T) -> &'static str) -> Option<&'static str> {
    field.value().copied().map(name)
}

fn layout_mode(node: &SceneNode) -> Option<&'static str> {
    text_of(&node.layout_mode, |m| m.as_str())
}

/// A truthy parent id.
fn parent_id(node: &SceneNode) -> Option<&crate::types::JsString> {
    node.parent_id
        .value()
        .and_then(Option::as_ref)
        .filter(|p| !p.0.is_empty())
}

/// `primaryAxis(mode)` (sizing.ts:17).
fn primary_axis(mode: Option<&str>) -> &'static str {
    if mode == Some("VERTICAL") {
        "VERTICAL"
    } else {
        "HORIZONTAL"
    }
}

fn grows(node: &SceneNode) -> bool {
    node.layout_grow.value().is_some_and(|g| *g > 0.0)
}

fn align_self(node: &SceneNode) -> Option<&'static str> {
    text_of(&node.layout_align_self, |a| a.as_str())
}

/// `enforcedAspectRatio(node)` (aspect-ratio.ts:21).
pub fn enforced_aspect_ratio(node: &SceneNode) -> Option<f64> {
    let target = node.target_aspect_ratio.value()?.as_ref()?;
    if !positive(target.x) || !positive(target.y) {
        return None;
    }
    if kind_of(node) == "TEXT" && text_of(&node.text_auto_resize, |t| t.as_str()) != Some("NONE") {
        return None;
    }
    Some(target.x / target.y)
}

/// `recapturedAspectRatio(node, width, height)` (aspect-ratio.ts:33).
pub fn recaptured_aspect_ratio(node: &SceneNode, width: f64, height: f64) -> NodePatch {
    let Some(Some(target)) = node.target_aspect_ratio.value() else {
        return NodePatch::default();
    };
    if target.x == width && target.y == height {
        return NodePatch::default();
    }
    NodePatch(vec![NodeField::Targetaspectratio(Slot::Value(Some(
        Vector {
            x: width,
            y: height,
        },
    )))])
}

/// `fillingParent(parent, node)` (sizing.ts:22).
fn filling_parent<'g>(parent: Option<&'g SceneNode>, node: &SceneNode) -> Option<&'g SceneNode> {
    let parent = parent?;
    let absolute = text_of(&node.layout_positioning, |p| p.as_str()) == Some("ABSOLUTE");
    (layout_mode(parent) != Some("NONE") && !absolute).then_some(parent)
}

/// `fills(parent, node, axis)` (sizing.ts:32).
fn fills(parent: &SceneNode, node: &SceneNode, axis: &str) -> bool {
    let mode = layout_mode(parent);
    if mode == Some("NONE") {
        return false;
    }
    if axis == primary_axis(mode) {
        return grows(node);
    }
    if align_self(node) == Some("STRETCH") {
        return true;
    }
    align_self(node) == Some("AUTO")
        && mode != Some("GRID")
        && text_of(&parent.counter_axis_align, |a| a.as_str()) == Some("STRETCH")
}

/// `ownSizingField(node, axis)` (sizing.ts:43): true for the primary axis field.
fn own_sizing_field(node: &SceneNode, axis: &str) -> Option<bool> {
    let mode = layout_mode(node);
    if mode == Some("NONE") {
        return None;
    }
    Some(axis == primary_axis(mode))
}

fn own_sizing(node: &SceneNode, primary: bool) -> Option<&'static str> {
    let field = if primary {
        &node.primary_axis_sizing
    } else {
        &node.counter_axis_sizing
    };
    text_of(field, |s| s.as_str())
}

/// `hugs(node, axis)` (sizing.ts:56).
fn hugs(node: &SceneNode, axis: &str) -> bool {
    if kind_of(node) == "TEXT" {
        return match text_of(&node.text_auto_resize, |t| t.as_str()) {
            Some("WIDTH_AND_HEIGHT") => true,
            Some("HEIGHT") => axis == "VERTICAL",
            _ => false,
        };
    }
    own_sizing_field(node, axis).is_some_and(|primary| own_sizing(node, primary) == Some("HUG"))
}

/// `layoutSizingInParent(parent, node, axis)` (sizing.ts:73).
pub fn layout_sizing_in_parent(
    parent: Option<&SceneNode>,
    node: &SceneNode,
    axis: &str,
) -> &'static str {
    let parent = filling_parent(parent, node);
    if parent.is_some_and(|p| fills(p, node, axis)) {
        return "FILL";
    }
    if hugs(node, axis) && (parent.is_some() || layout_mode(node) != Some("NONE")) {
        return "HUG";
    }
    "FIXED"
}

/// `textAutoResizeFor(hugsWidth, hugsHeight)` (sizing.ts:118).
fn text_auto_resize_for(width: bool, height: bool) -> TextAutoResize {
    if width && height {
        TextAutoResize::WidthAndHeight
    } else if height {
        TextAutoResize::Height
    } else {
        TextAutoResize::None
    }
}

impl Graph {
    fn graph_parent(&self, node: &SceneNode) -> Option<&SceneNode> {
        parent_id(node).and_then(|p| self.nodes.get(p))
    }

    /// `aspectRatioLockEditable(graph, node)` (aspect-ratio.ts:13).
    pub fn aspect_ratio_lock_editable(&self, node: &SceneNode) -> bool {
        let Some(parent) = parent_id(node) else {
            return true;
        };
        !matches!(
            self.closest(parent, &mut |_, layer| Ok(kind_of(layer) == "INSTANCE")),
            Ok(Some(_))
        )
    }

    /// `layoutSizing(graph, node, axis)` (sizing.ts:66).
    pub fn layout_sizing(&self, node: &SceneNode, axis: &str) -> &'static str {
        layout_sizing_in_parent(self.graph_parent(node), node, axis)
    }

    /// `layoutSizingError(graph, node, value)` (sizing.ts:92).
    pub fn layout_sizing_error(&self, node: &SceneNode, value: &str) -> Option<&'static str> {
        let in_auto_layout = self
            .graph_parent(node)
            .is_some_and(|p| layout_mode(p) != Some("NONE"));
        let none = layout_mode(node) == Some("NONE");
        if !in_auto_layout && none {
            return Some("node must be an auto-layout frame or a child of an auto-layout frame");
        }
        if value == "FILL" {
            if !in_auto_layout {
                return Some("FILL can only be set on children of auto-layout frames");
            }
            if text_of(&node.layout_positioning, |p| p.as_str()) == Some("ABSOLUTE") {
                return Some("FILL cannot be set on absolute positioned auto-layout children");
            }
        }
        if value == "HUG" && none && kind_of(node) != "TEXT" {
            return Some(
                "HUG can only be set on auto-layout frames or text children of auto-layout frames",
            );
        }
        None
    }

    /// `layoutSizingOptions(graph, node)` (sizing.ts:84).
    pub fn layout_sizing_options(&self, node: &SceneNode) -> Vec<&'static str> {
        ["FIXED", "HUG", "FILL"]
            .into_iter()
            .filter(|value| self.layout_sizing_error(node, value).is_none())
            .collect()
    }

    /// `textSizingUpdates(graph, node, axis, value)` (sizing.ts:124).
    fn text_sizing_updates(&self, node: &SceneNode, axis: &str, value: &str) -> Option<NodeField> {
        let other = if axis == "HORIZONTAL" {
            "VERTICAL"
        } else {
            "HORIZONTAL"
        };
        let hugs_axis = value == "HUG";
        let hugs_other = self.layout_sizing(node, other) == "HUG";
        let auto_resize = if axis == "HORIZONTAL" {
            text_auto_resize_for(hugs_axis, hugs_other)
        } else {
            text_auto_resize_for(hugs_other, hugs_axis)
        };
        let current = node.text_auto_resize.value().copied();
        if auto_resize == TextAutoResize::None && current == Some(TextAutoResize::Truncate) {
            return None;
        }
        (current != Some(auto_resize))
            .then_some(NodeField::Textautoresize(Slot::Value(auto_resize)))
    }

    /// `layoutSizingUpdates(graph, node, axis, value)` (sizing.ts:146).
    pub fn layout_sizing_updates(&self, node: &SceneNode, axis: &str, value: &str) -> NodePatch {
        let mut updates = Vec::new();
        if self.layout_sizing_error(node, value).is_some() {
            return NodePatch(updates);
        }
        if let Some(parent) = filling_parent(self.graph_parent(node), node)
            && layout_mode(parent) != Some("NONE")
        {
            let fill = value == "FILL";
            if axis == primary_axis(layout_mode(parent)) {
                if fill != grows(node) {
                    updates.push(NodeField::Layoutgrow(Slot::Value(if fill {
                        1.0
                    } else {
                        0.0
                    })));
                }
            } else if fill && align_self(node) != Some("STRETCH") {
                updates.push(NodeField::Layoutalignself(Slot::Value(
                    LayoutAlignSelf::Stretch,
                )));
            } else if !fill && fills(parent, node, axis) {
                let inherits = layout_mode(parent) != Some("GRID")
                    && text_of(&parent.counter_axis_align, |a| a.as_str()) == Some("STRETCH");
                updates.push(NodeField::Layoutalignself(Slot::Value(if inherits {
                    LayoutAlignSelf::Min
                } else {
                    LayoutAlignSelf::Auto
                })));
            }
        }
        if let Some(primary) = own_sizing_field(node, axis) {
            let own = if value == "HUG" {
                AxisSizingMode::Hug
            } else {
                AxisSizingMode::Fixed
            };
            if own_sizing(node, primary) != Some(own.as_str()) {
                updates.push(if primary {
                    NodeField::Primaryaxissizing(Slot::Value(own))
                } else {
                    NodeField::Counteraxissizing(Slot::Value(own))
                });
            }
        }
        if kind_of(node) == "TEXT"
            && let Some(field) = self.text_sizing_updates(node, axis, value)
        {
            updates.push(field);
        }
        NodePatch(updates)
    }
}

/// `x > 0`, false for NaN.
fn positive(x: f64) -> bool {
    x > 0.0
}
