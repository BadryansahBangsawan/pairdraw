//! Graph-taking layout helpers: `layout/` except draw order (slice S5): the aspect-ratio lock
//! (`aspect-ratio.ts`), Figma's layout sizing (`sizing.ts`) and layout guides (`guides.ts`).

use super::coordinate::{js_max, js_min};
use super::{Graph, kind_of};
use crate::types::{
    AxisSizingMode, Field, LayoutAlignSelf, LayoutGrid, LayoutGridAlignment, LayoutGridAxis,
    LayoutGridPattern, NodeField, NodePatch, SceneNode, Slot, TextAutoResize, Vector,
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

// --- Layout guides (`guides.ts`) ------------------------------------------------------------------

/// `MAX_LAYOUT_GUIDE_LINES` (guides.ts:8).
const MAX_GUIDE_LINES: f64 = 10_000.0;
/// `AUTO_LAYOUT_GRID_COUNT` (guides.ts:11).
pub const AUTO_LAYOUT_GRID_COUNT: f64 = 2_147_483_647.0;

/// `isAutoGridCount(count)` (guides.ts:14): `None` is `null`, an absent count is `undefined`.
pub fn is_auto_grid_count(count: Option<Option<f64>>) -> bool {
    match count {
        Some(None) => true,
        Some(Some(c)) => c == f64::INFINITY || c >= AUTO_LAYOUT_GRID_COUNT,
        None => false,
    }
}

/// `layoutGridCount(grid)` (guides.ts:22).
pub fn layout_grid_count(grid: &LayoutGrid) -> f64 {
    let count = match &grid.count {
        Field::Value(c) => Some(*c),
        _ => grid.num_sections.value().map(|n| Some(*n)),
    };
    if is_auto_grid_count(count) {
        AUTO_LAYOUT_GRID_COUNT
    } else {
        count.flatten().unwrap_or(1.0)
    }
}

fn grid_pattern(grid: &LayoutGrid) -> LayoutGridPattern {
    match grid.pattern.value() {
        Some(p @ (LayoutGridPattern::Grid | LayoutGridPattern::Rows)) => *p,
        _ if grid.axis.value() == Some(&LayoutGridAxis::Y) => LayoutGridPattern::Rows,
        _ => LayoutGridPattern::Columns,
    }
}

fn grid_alignment(grid: &LayoutGrid) -> LayoutGridAlignment {
    let value = match &grid.alignment {
        Field::Value(a) => Some(*a),
        _ => grid.type_.value().copied(),
    };
    match value {
        Some(
            a @ (LayoutGridAlignment::Center
            | LayoutGridAlignment::Max
            | LayoutGridAlignment::Stretch),
        ) => a,
        _ => LayoutGridAlignment::Min,
    }
}

fn or0(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

/// `sectionCount(nodeSize, grid)` (guides.ts:44).
fn section_count(node_size: f64, grid: &LayoutGrid) -> f64 {
    let value = layout_grid_count(grid);
    if value == AUTO_LAYOUT_GRID_COUNT {
        let size = or0(&grid.section_size);
        let alignment = grid_alignment(grid);
        if alignment == LayoutGridAlignment::Stretch || size <= 0.0 {
            return 0.0;
        }
        let gutter = or0(&grid.gutter_size);
        let offset = if alignment == LayoutGridAlignment::Center {
            0.0
        } else {
            or0(&grid.offset)
        };
        return js_min(
            MAX_GUIDE_LINES,
            js_max(
                0.0,
                ((node_size - offset + gutter) / (size + gutter)).floor(),
            ),
        );
    }
    if !value.is_finite() {
        return 0.0;
    }
    js_min(MAX_GUIDE_LINES, js_max(0.0, value.floor()))
}

fn section_size(node_size: f64, grid: &LayoutGrid, count: f64) -> f64 {
    let fixed = or0(&grid.section_size);
    if grid_alignment(grid) != LayoutGridAlignment::Stretch {
        return fixed;
    }
    let gutter = or0(&grid.gutter_size);
    let offset = or0(&grid.offset);
    (node_size - offset * 2.0 - js_max(0.0, count - 1.0) * gutter) / count
}

fn section_start(node_size: f64, grid: &LayoutGrid, size: f64, count: f64) -> f64 {
    let gutter = or0(&grid.gutter_size);
    let offset = or0(&grid.offset);
    let span = count * size + js_max(0.0, count - 1.0) * gutter;
    match grid_alignment(grid) {
        LayoutGridAlignment::Center => (node_size - span) / 2.0 + offset,
        LayoutGridAlignment::Max => node_size - span - offset,
        _ => offset,
    }
}

/// One guide section (`LayoutGuideSection`): `'x'` or `'y'`, start, end.
pub struct LayoutGuideSection {
    pub axis: char,
    pub start: f64,
    pub end: f64,
}

fn size_of(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

/// `layoutGuideSections(node, grid)` (guides.ts:86).
pub fn layout_guide_sections(node: &SceneNode, grid: &LayoutGrid) -> Vec<LayoutGuideSection> {
    let pattern = grid_pattern(grid);
    if grid.visible.value() == Some(&false) || pattern == LayoutGridPattern::Grid {
        return Vec::new();
    }
    let axis = if pattern == LayoutGridPattern::Rows {
        'y'
    } else {
        'x'
    };
    let node_size = if axis == 'x' {
        size_of(&node.width)
    } else {
        size_of(&node.height)
    };
    let count = section_count(node_size, grid);
    let size = section_size(node_size, grid, count);
    if count <= 0.0 || size <= 0.0 {
        return Vec::new();
    }
    let first = section_start(node_size, grid, size, count);
    let step = size + or0(&grid.gutter_size);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "count is 1..=10000"
    )]
    let n = count as usize;
    (0..n)
        .map(|index| {
            #[expect(clippy::cast_precision_loss, reason = "index is at most 10000")]
            let start = first + index as f64 * step;
            LayoutGuideSection {
                axis,
                start,
                end: start + size,
            }
        })
        .collect()
}

/// `layoutGuideLines(node, grid)` (guides.ts:105): `(axis, position)` pairs.
pub fn layout_guide_lines(node: &SceneNode, grid: &LayoutGrid) -> Vec<(char, f64)> {
    if grid.visible.value() == Some(&false) {
        return Vec::new();
    }
    let mut lines = Vec::new();
    if grid_pattern(grid) == LayoutGridPattern::Grid {
        let size = or0(&grid.section_size);
        if size <= 0.0 {
            return lines;
        }
        for (axis, extent) in [('x', size_of(&node.width)), ('y', size_of(&node.height))] {
            let mut at = or0(&grid.offset);
            let mut index = 0.0;
            while at <= extent && index < MAX_GUIDE_LINES {
                lines.push((axis, at));
                index += 1.0;
                at += size;
            }
        }
        return lines;
    }
    for section in layout_guide_sections(node, grid) {
        lines.push((section.axis, section.start));
        lines.push((section.axis, section.end));
    }
    lines
}
