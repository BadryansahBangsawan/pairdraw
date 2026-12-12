//! The shared pieces of `CalculateLayout.cpp`, `AbsoluteLayout.cpp`, `FlexLine.cpp`,
//! `Baseline.cpp`, `Align.h`, `BoundAxis.h`, `TrailingPosition.h` and `SizingMode.h` of the
//! OpenPencil fork (grid branch `d96884e`).
//!
//! P2 owns this folder's flexbox code; P3 adds `grid.rs`. The layout pass mutates the tree through
//! node ids because Rust cannot hold the C++ `Node*` parent/child aliases at once; every read and
//! write is the same operation the C++ performs, in the same order.

use crate::config::Errata;
use crate::enums::{
    Align, Dimension, Direction, Display, FlexDirection, Justify, MeasureMode, PhysicalEdge,
    PositionType, SizingMode,
};
use crate::node::{NodeId, Tree};
use crate::numeric::{FloatOptional, is_defined, max_or_defined};
use crate::style::{StyleLength, StyleSizeLength};

pub mod absolute;
pub mod calculate;
pub mod flex;
#[cfg(feature = "grid")]
pub mod grid;

/// `LayoutData`: the counters the C++ reports to layout events. They never change layout output;
/// the driver records the measure calls instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutCounts {
    pub layouts: u32,
    pub measures: u32,
    pub cached_layouts: u32,
    pub cached_measures: u32,
    pub measure_callbacks: u32,
    pub max_measure_cache: u32,
}

/// `measureMode(SizingMode)`.
pub fn measure_mode(mode: SizingMode) -> MeasureMode {
    match mode {
        SizingMode::StretchFit => MeasureMode::Exactly,
        SizingMode::MaxContent => MeasureMode::Undefined,
        SizingMode::FitContent => MeasureMode::AtMost,
    }
}

/// `resolveChildAlignment`.
pub fn resolve_child_alignment(tree: &Tree<'_>, node: NodeId, child: NodeId) -> Align {
    let Some(parent) = tree.node(node) else {
        return Align::Auto;
    };
    let Some(child_node) = tree.node(child) else {
        return Align::Auto;
    };
    let align = if child_node.style().align_self() == Align::Auto {
        parent.style().align_items()
    } else {
        child_node.style().align_self()
    };
    if parent.style().display() == Display::Flex
        && align == Align::Baseline
        && crate::enums::is_column(parent.style().flex_direction())
    {
        Align::FlexStart
    } else {
        align
    }
}

/// `resolveChildJustification`.
pub fn resolve_child_justification(tree: &Tree<'_>, node: NodeId, child: NodeId) -> Justify {
    let Some(parent) = tree.node(node) else {
        return Justify::Auto;
    };
    let Some(child_node) = tree.node(child) else {
        return Justify::Auto;
    };
    if child_node.style().justify_self() == Justify::Auto {
        parent.style().justify_items()
    } else {
        child_node.style().justify_self()
    }
}

/// `fallbackAlignment(Align)`.
pub fn fallback_alignment_align(align: Align) -> Align {
    match align {
        Align::SpaceBetween | Align::Stretch | Align::SpaceAround | Align::SpaceEvenly => {
            Align::FlexStart
        }
        other => other,
    }
}

/// `fallbackAlignment(Justify)`.
pub fn fallback_alignment_justify(justify: Justify) -> Justify {
    match justify {
        Justify::SpaceBetween | Justify::SpaceAround | Justify::SpaceEvenly => Justify::FlexStart,
        other => other,
    }
}

/// `paddingAndBorderForAxis`.
pub fn padding_and_border_for_axis(
    tree: &Tree<'_>,
    node: NodeId,
    axis: FlexDirection,
    direction: Direction,
    width_size: f32,
) -> f32 {
    let Some(node_ref) = tree.node(node) else {
        return 0.0;
    };
    let style = node_ref.style();
    style.compute_inline_start_padding_and_border(axis, direction, width_size)
        + style.compute_inline_end_padding_and_border(axis, direction, width_size)
}

/// `boundAxisWithinMinAndMax`.
pub fn bound_axis_within_min_and_max(
    tree: &Tree<'_>,
    node: NodeId,
    direction: Direction,
    axis: FlexDirection,
    value: FloatOptional,
    axis_size: f32,
    width_size: f32,
) -> FloatOptional {
    let Some(node_ref) = tree.node(node) else {
        return value;
    };
    let style = node_ref.style();
    let (min, max) = match crate::enums::dimension_for(axis) {
        Dimension::Height => (
            style.resolved_min_dimension(direction, Dimension::Height, axis_size, width_size),
            style.resolved_max_dimension(direction, Dimension::Height, axis_size, width_size),
        ),
        Dimension::Width => (
            style.resolved_min_dimension(direction, Dimension::Width, axis_size, width_size),
            style.resolved_max_dimension(direction, Dimension::Width, axis_size, width_size),
        ),
    };
    // The C++ compares FloatOptionals, where an undefined max/min never wins.
    if max.is_defined() && max.unwrap() >= 0.0 && value.unwrap() > max.unwrap() {
        return max;
    }
    if min.is_defined() && min.unwrap() >= 0.0 && value.unwrap() < min.unwrap() {
        return min;
    }
    value
}

/// `boundAxis`: bound within min/max, then never below padding and border.
pub fn bound_axis(
    tree: &Tree<'_>,
    node: NodeId,
    axis: FlexDirection,
    direction: Direction,
    value: f32,
    axis_size: f32,
    width_size: f32,
) -> f32 {
    max_or_defined(
        bound_axis_within_min_and_max(
            tree,
            node,
            direction,
            axis,
            FloatOptional::new(value),
            axis_size,
            width_size,
        )
        .unwrap(),
        padding_and_border_for_axis(tree, node, axis, direction, width_size),
    )
}

/// `getPositionOfOppositeEdge`.
pub fn get_position_of_opposite_edge(
    tree: &Tree<'_>,
    position: f32,
    axis: FlexDirection,
    containing_node: NodeId,
    node: NodeId,
) -> f32 {
    let containing_dimension = tree
        .node(containing_node)
        .map(|n| {
            n.layout()
                .measured_dimension(crate::enums::dimension_for(axis))
        })
        .unwrap_or(f32::NAN);
    let node_dimension = tree
        .node(node)
        .map(|n| {
            n.layout()
                .measured_dimension(crate::enums::dimension_for(axis))
        })
        .unwrap_or(f32::NAN);
    containing_dimension - node_dimension - position
}

/// `setChildTrailingPosition`.
pub fn set_child_trailing_position(
    tree: &mut Tree<'_>,
    node: NodeId,
    child: NodeId,
    axis: FlexDirection,
) {
    let position = tree
        .node(child)
        .map(|n| n.layout().position(crate::enums::flex_start_edge(axis)))
        .unwrap_or(f32::NAN);
    let trailing = get_position_of_opposite_edge(tree, position, axis, node, child);
    if let Some(child_node) = tree.node_mut(child) {
        child_node.set_layout_position(trailing, crate::enums::flex_end_edge(axis));
    }
}

/// `needsTrailingPosition`.
pub fn needs_trailing_position(axis: FlexDirection) -> bool {
    matches!(
        axis,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    )
}

/// `calculateBaseline`.
pub fn calculate_baseline(tree: &Tree<'_>, node: NodeId) -> f32 {
    let Some(node_ref) = tree.node(node) else {
        return f32::NAN;
    };
    if node_ref.has_baseline_func() {
        return node_ref.baseline(
            node_ref.layout().measured_dimension(Dimension::Width),
            node_ref.layout().measured_dimension(Dimension::Height),
        );
    }
    let mut baseline_child: Option<NodeId> = None;
    for child in tree.layout_children(node) {
        let Some(child_ref) = tree.node(child) else {
            continue;
        };
        if child_ref.line_index() > 0 {
            break;
        }
        if child_ref.style().position_type() == PositionType::Absolute {
            continue;
        }
        if resolve_child_alignment(tree, node, child) == Align::Baseline
            || child_ref.is_reference_baseline()
        {
            baseline_child = Some(child);
            break;
        }
        if baseline_child.is_none() {
            baseline_child = Some(child);
        }
    }
    let Some(baseline_child) = baseline_child else {
        return node_ref.layout().measured_dimension(Dimension::Height);
    };
    let baseline = calculate_baseline(tree, baseline_child);
    let position = tree
        .node(baseline_child)
        .map(|n| n.layout().position(PhysicalEdge::Top))
        .unwrap_or(0.0);
    baseline + position
}

/// `isBaselineLayout`.
pub fn is_baseline_layout(tree: &Tree<'_>, node: NodeId) -> bool {
    let Some(node_ref) = tree.node(node) else {
        return false;
    };
    if crate::enums::is_column(node_ref.style().flex_direction()) {
        return false;
    }
    if node_ref.style().align_items() == Align::Baseline {
        return true;
    }
    for child in tree.layout_children(node) {
        if let Some(child_ref) = tree.node(child)
            && child_ref.style().position_type() != PositionType::Absolute
            && child_ref.style().align_self() == Align::Baseline
        {
            return true;
        }
    }
    false
}

/// `FlexLineRunningLayout`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlexLineRunningLayout {
    pub total_flex_grow_factors: f32,
    pub total_flex_shrink_scaled_factors: f32,
    pub remaining_free_space: f32,
    pub main_dim: f32,
    pub cross_dim: f32,
}

/// `FlexLine`.
#[derive(Clone, Debug, Default)]
pub struct FlexLine {
    pub items_in_flow: Vec<NodeId>,
    pub size_consumed: f32,
    pub number_of_auto_margins: usize,
    pub layout: FlexLineRunningLayout,
}

impl FlexLine {
    /// A `FlexLine` with the grow and shrink factors already set.
    pub fn with_layout(layout: FlexLineRunningLayout) -> Self {
        FlexLine {
            layout,
            ..FlexLine::default()
        }
    }
}

/// `isFixedSize` (file-local in `CalculateLayout.cpp`).
pub fn is_fixed_size(dim: f32, sizing_mode: SizingMode) -> bool {
    sizing_mode == SizingMode::StretchFit
        || (is_defined(dim) && sizing_mode == SizingMode::FitContent && dim <= 0.0)
}

/// `isMainAxisRow` style helper kept next to the values it reads.
pub fn is_main_axis_row(axis: FlexDirection) -> bool {
    crate::enums::is_row(axis)
}

/// `Style::computeInlineStartPaddingAndBorder` through a node id, for the C++ call sites that pass
/// the node around.
pub fn inline_start_padding_and_border(
    tree: &Tree<'_>,
    node: NodeId,
    axis: FlexDirection,
    direction: Direction,
    width_size: f32,
) -> f32 {
    tree.node(node)
        .map(|n| {
            n.style()
                .compute_inline_start_padding_and_border(axis, direction, width_size)
        })
        .unwrap_or(0.0)
}

/// `Style::computeInlineEndPaddingAndBorder`.
pub fn inline_end_padding_and_border(
    tree: &Tree<'_>,
    node: NodeId,
    axis: FlexDirection,
    direction: Direction,
    width_size: f32,
) -> f32 {
    tree.node(node)
        .map(|n| {
            n.style()
                .compute_inline_end_padding_and_border(axis, direction, width_size)
        })
        .unwrap_or(0.0)
}

/// `node->hasErrata` through the tree config.
pub fn has_errata(tree: &Tree<'_>, errata: Errata) -> bool {
    tree.config().has_errata(errata)
}

/// The edge list type used by the absolute layout, kept here so P3 can reuse it.
pub type EdgeList = [StyleLength; 4];
/// The size list type used by the layout passes.
pub type SizeList = [StyleSizeLength; 2];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::Edge;
    use crate::node::Tree;
    use crate::style::{StyleLength, StyleSizeLength};

    fn tree_with_node() -> (Tree<'static>, NodeId) {
        let mut tree = Tree::new(crate::config::Config::default());
        let node = tree.new_node();
        (tree, node)
    }

    #[test]
    fn measure_mode_maps_the_three_sizing_modes() {
        assert_eq!(measure_mode(SizingMode::StretchFit), MeasureMode::Exactly);
        assert_eq!(measure_mode(SizingMode::MaxContent), MeasureMode::Undefined);
        assert_eq!(measure_mode(SizingMode::FitContent), MeasureMode::AtMost);
    }

    #[test]
    fn bound_axis_respects_max_then_min_then_padding() {
        let (mut tree, node) = tree_with_node();
        if let Some(n) = tree.node_mut(node) {
            n.style_mut()
                .set_max_dimension(Dimension::Width, StyleSizeLength::points(25.0));
            n.style_mut()
                .set_padding(Edge::Left, StyleLength::points(4.0));
            n.style_mut()
                .set_padding(Edge::Right, StyleLength::points(4.0));
        }
        assert_eq!(
            bound_axis(
                &tree,
                node,
                FlexDirection::Row,
                Direction::Ltr,
                40.0,
                100.0,
                100.0
            ),
            25.0
        );
        assert_eq!(
            bound_axis(
                &tree,
                node,
                FlexDirection::Row,
                Direction::Ltr,
                2.0,
                100.0,
                100.0
            ),
            8.0
        );
        if let Some(n) = tree.node_mut(node) {
            n.style_mut()
                .set_min_dimension(Dimension::Width, StyleSizeLength::points(30.0));
        }
        assert_eq!(
            bound_axis(
                &tree,
                node,
                FlexDirection::Row,
                Direction::Ltr,
                20.0,
                100.0,
                100.0
            ),
            30.0
        );
    }

    #[test]
    fn opposite_edge_uses_the_containing_measured_size() {
        let (mut tree, root) = tree_with_node();
        let child = tree.new_node();
        assert!(tree.append_child(root, child));
        if let Some(n) = tree.node_mut(root) {
            n.layout_mut()
                .set_measured_dimension(Dimension::Width, 100.0);
        }
        if let Some(n) = tree.node_mut(child) {
            n.layout_mut()
                .set_measured_dimension(Dimension::Width, 20.0);
        }
        assert_eq!(
            get_position_of_opposite_edge(&tree, 10.0, FlexDirection::Row, root, child),
            70.0
        );
        if let Some(n) = tree.node_mut(child) {
            n.set_layout_position(10.0, PhysicalEdge::Left);
        }
        set_child_trailing_position(&mut tree, root, child, FlexDirection::Row);
        assert_eq!(
            tree.node(child)
                .map(|n| n.layout().position(PhysicalEdge::Right)),
            Some(70.0)
        );
        assert!(needs_trailing_position(FlexDirection::RowReverse));
        assert!(!needs_trailing_position(FlexDirection::Row));
    }

    #[test]
    fn alignment_fallbacks_match_the_cpp() {
        assert_eq!(fallback_alignment_align(Align::Stretch), Align::FlexStart);
        assert_eq!(fallback_alignment_align(Align::Center), Align::Center);
        assert_eq!(
            fallback_alignment_justify(Justify::SpaceAround),
            Justify::FlexStart
        );
        assert_eq!(fallback_alignment_justify(Justify::Center), Justify::Center);
    }

    #[test]
    fn baseline_falls_back_to_the_child_with_the_top_position() {
        let (mut tree, root) = tree_with_node();
        let child = tree.new_node();
        assert!(tree.append_child(root, child));
        if let Some(n) = tree.node_mut(root) {
            n.layout_mut()
                .set_measured_dimension(Dimension::Height, 40.0);
        }
        if let Some(n) = tree.node_mut(child) {
            n.layout_mut()
                .set_measured_dimension(Dimension::Height, 20.0);
            n.layout_mut().set_position(PhysicalEdge::Top, 5.0);
        }
        assert_eq!(calculate_baseline(&tree, root), 25.0);
        assert!(!is_baseline_layout(&tree, root));
        if let Some(n) = tree.node_mut(root) {
            n.style_mut().set_flex_direction(FlexDirection::Row);
            n.style_mut().set_align_items(Align::Baseline);
        }
        assert!(is_baseline_layout(&tree, root));
    }

    #[test]
    fn fixed_size_matches_the_cpp_rule() {
        assert!(is_fixed_size(f32::NAN, SizingMode::StretchFit));
        assert!(is_fixed_size(0.0, SizingMode::FitContent));
        assert!(is_fixed_size(-1.0, SizingMode::FitContent));
        assert!(!is_fixed_size(1.0, SizingMode::FitContent));
        assert!(!is_fixed_size(10.0, SizingMode::MaxContent));
    }

    #[test]
    fn styles_are_read_through_the_helpers() {
        let (tree, node) = tree_with_node();
        assert_eq!(
            inline_start_padding_and_border(&tree, node, FlexDirection::Row, Direction::Ltr, 10.0),
            0.0
        );
        let _ =
            inline_end_padding_and_border(&tree, node, FlexDirection::Row, Direction::Ltr, 10.0);
    }
}
