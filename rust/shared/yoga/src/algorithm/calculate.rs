//! `yoga/algorithm/CalculateLayout.cpp` of the OpenPencil fork (grid branch `d96884e`), flexbox
//! path, including the entry (`calculateLayout`, `:2184-2471`) and the main routine
//! (`calculateLayoutImpl`, `:1203-2160`).
//!
//! The arithmetic order is part of the contract (ADR-035): every expression keeps the C++ order
//! and stays `f32`. Comments cite the C++ line where an order matters.

use crate::algorithm::absolute::layout_absolute_descendants;
use crate::algorithm::flex::{calculate_flex_line, justify_main_axis, resolve_flexible_length};
use crate::algorithm::{
    LayoutCounts, bound_axis, bound_axis_within_min_and_max, is_baseline_layout, is_fixed_size,
    measure_mode, needs_trailing_position, padding_and_border_for_axis, resolve_child_alignment,
    set_child_trailing_position,
};
use crate::config::Errata;
use crate::enums::{
    Align, Dimension, Direction, Display, FlexDirection, Overflow, PhysicalEdge, PositionType,
    SizingMode, Wrap,
};
use crate::node::{NodeId, Tree};
use crate::numeric::{FloatOptional, is_defined, is_undefined, max_or_defined, min_or_defined};

/// The layout pass context: the tree being laid out, the event counters, and the generation.
pub struct Ctx<'t, 'a> {
    pub tree: &'t mut Tree<'a>,
    pub counts: LayoutCounts,
    pub generation: u32,
}

/// `constrainMaxSizeForMode`: returns the (mode, size) pair the C++ writes through its pointers.
#[allow(clippy::too_many_arguments)]
pub fn constrain_max_size_for_mode(
    tree: &Tree<'_>,
    node: NodeId,
    direction: Direction,
    axis: FlexDirection,
    owner_axis_size: f32,
    owner_width: f32,
    mode: SizingMode,
    size: f32,
) -> (SizingMode, f32) {
    let Some(node_ref) = tree.node(node) else {
        return (mode, size);
    };
    let max_size = crate::numeric::add_optional(
        node_ref.style().resolved_max_dimension(
            direction,
            crate::enums::dimension_for(axis),
            owner_axis_size,
            owner_width,
        ),
        FloatOptional::new(node_ref.style().compute_margin_for_axis(axis, owner_width)),
    );
    match mode {
        SizingMode::StretchFit | SizingMode::FitContent => {
            if max_size.is_undefined() || size < max_size.unwrap() {
                (mode, size)
            } else {
                (mode, max_size.unwrap())
            }
        }
        SizingMode::MaxContent => {
            if max_size.is_defined() {
                (SizingMode::FitContent, max_size.unwrap())
            } else {
                (mode, size)
            }
        }
    }
}

/// `Node::setPosition`: both leading and trailing edges of both axes, in the C++ order
/// (`Node.cpp:282-325`).
pub fn set_node_position(
    tree: &mut Tree<'_>,
    node: NodeId,
    direction: Direction,
    owner_width: f32,
    owner_height: f32,
) {
    let owner_is_none = tree.owner(node).is_none();
    let direction_respecting_root = if owner_is_none {
        Direction::Ltr
    } else {
        direction
    };
    // Borrow the style only while deriving the positions; the C++ keeps a `Node*` and does the
    // same work without copying a `Style`. Cloning it here cost a 528-byte memcpy per node.
    let positions = {
        let Some(style) = tree.style(node) else {
            return;
        };
        let main_axis =
            crate::enums::resolve_direction(style.flex_direction(), direction_respecting_root);
        let cross_axis =
            crate::enums::resolve_cross_direction(main_axis, direction_respecting_root);
        let relative_main = relative_position(
            style,
            main_axis,
            direction_respecting_root,
            if crate::enums::is_row(main_axis) {
                owner_width
            } else {
                owner_height
            },
        );
        let relative_cross = relative_position(
            style,
            cross_axis,
            direction_respecting_root,
            if crate::enums::is_row(main_axis) {
                owner_height
            } else {
                owner_width
            },
        );
        let main_start = crate::enums::inline_start_edge(main_axis, direction);
        let main_end = crate::enums::inline_end_edge(main_axis, direction);
        let cross_start = crate::enums::inline_start_edge(cross_axis, direction);
        let cross_end = crate::enums::inline_end_edge(cross_axis, direction);
        [
            (
                style.compute_inline_start_margin(main_axis, direction, owner_width)
                    + relative_main,
                main_start,
            ),
            (
                style.compute_inline_end_margin(main_axis, direction, owner_width) + relative_main,
                main_end,
            ),
            (
                style.compute_inline_start_margin(cross_axis, direction, owner_width)
                    + relative_cross,
                cross_start,
            ),
            (
                style.compute_inline_end_margin(cross_axis, direction, owner_width)
                    + relative_cross,
                cross_end,
            ),
        ]
    };
    if let Some(node_ref) = tree.node_mut(node) {
        for (position, edge) in positions {
            node_ref.set_layout_position(position, edge);
        }
    }
}

/// `Node::relativePosition` as a free function over a style.
fn relative_position(
    style: &crate::style::Style,
    axis: FlexDirection,
    direction: Direction,
    axis_size: f32,
) -> f32 {
    if style.position_type() == PositionType::Static {
        return 0.0;
    }
    if style.is_inline_start_position_defined(axis, direction)
        && !style.is_inline_start_position_auto(axis, direction)
    {
        return style.compute_inline_start_position(axis, direction, axis_size);
    }
    -style.compute_inline_end_position(axis, direction, axis_size)
}

impl<'t, 'a> Ctx<'t, 'a> {
    /// `zeroOutLayoutRecursively`.
    fn zero_out_layout_recursively(&mut self, node: NodeId) {
        if let Some(node_ref) = self.tree.node_mut(node) {
            *node_ref.layout_mut() = crate::node::LayoutResults::default();
            node_ref.set_layout_dimension(0.0, Dimension::Width);
            node_ref.set_layout_dimension(0.0, Dimension::Height);
            node_ref.set_has_new_layout(true);
        }
        let child_count = self.tree.children(node).map_or(0, <[NodeId]>::len);
        for index in 0..child_count {
            let Some(child) = self.tree.children(node).and_then(|c| c.get(index)).copied() else {
                break;
            };
            self.zero_out_layout_recursively(child);
        }
    }

    /// `computeFlexBasisForChild`.
    #[allow(clippy::too_many_arguments)]
    fn compute_flex_basis_for_child(
        &mut self,
        node: NodeId,
        child: NodeId,
        width: f32,
        width_mode: SizingMode,
        height: f32,
        owner_width: f32,
        owner_height: f32,
        height_mode: SizingMode,
        direction: Direction,
        depth: u32,
        generation_count: u32,
    ) {
        let Some(node_ref) = self.tree.node(node) else {
            return;
        };
        let main_axis =
            crate::enums::resolve_direction(node_ref.style().flex_direction(), direction);
        let is_main_axis_row = crate::enums::is_row(main_axis);
        let main_axis_size = if is_main_axis_row { width } else { height };
        let main_axis_owner_size = if is_main_axis_row {
            owner_width
        } else {
            owner_height
        };

        if self.tree.node(child).is_none() {
            return;
        }

        let resolved_flex_basis = self
            .tree
            .node(child)
            .map(|n| {
                n.resolve_flex_basis(
                    self.tree.config(),
                    direction,
                    main_axis,
                    main_axis_owner_size,
                    owner_width,
                )
            })
            .unwrap_or_else(FloatOptional::undefined);
        let is_row_style_dim_defined = self
            .tree
            .node(child)
            .is_some_and(|n| n.has_definite_length(Dimension::Width, owner_width));
        let is_column_style_dim_defined = self
            .tree
            .node(child)
            .is_some_and(|n| n.has_definite_length(Dimension::Height, owner_height));

        if resolved_flex_basis.is_defined() && is_defined(main_axis_size) {
            let computed_flex_basis = self
                .tree
                .node(child)
                .map(|n| n.layout().computed_flex_basis)
                .unwrap_or_else(FloatOptional::undefined);
            if computed_flex_basis.is_undefined() {
                let padding_and_border = FloatOptional::new(padding_and_border_for_axis(
                    self.tree,
                    child,
                    main_axis,
                    direction,
                    owner_width,
                ));
                if let Some(child_ref) = self.tree.node_mut(child) {
                    child_ref.set_layout_computed_flex_basis(
                        crate::numeric::max_or_defined_optional(
                            resolved_flex_basis,
                            padding_and_border,
                        ),
                    );
                }
            }
        } else if is_main_axis_row && is_row_style_dim_defined {
            let padding_and_border = FloatOptional::new(padding_and_border_for_axis(
                self.tree,
                child,
                FlexDirection::Row,
                direction,
                owner_width,
            ));
            let resolved = self
                .tree
                .node(child)
                .map(|n| {
                    n.get_resolved_dimension(direction, Dimension::Width, owner_width, owner_width)
                })
                .unwrap_or_else(FloatOptional::undefined);
            if let Some(child_ref) = self.tree.node_mut(child) {
                child_ref.set_layout_computed_flex_basis(crate::numeric::max_or_defined_optional(
                    resolved,
                    padding_and_border,
                ));
            }
        } else if !is_main_axis_row && is_column_style_dim_defined {
            let padding_and_border = FloatOptional::new(padding_and_border_for_axis(
                self.tree,
                child,
                FlexDirection::Column,
                direction,
                owner_width,
            ));
            let resolved = self
                .tree
                .node(child)
                .map(|n| {
                    n.get_resolved_dimension(
                        direction,
                        Dimension::Height,
                        owner_height,
                        owner_width,
                    )
                })
                .unwrap_or_else(FloatOptional::undefined);
            if let Some(child_ref) = self.tree.node_mut(child) {
                child_ref.set_layout_computed_flex_basis(crate::numeric::max_or_defined_optional(
                    resolved,
                    padding_and_border,
                ));
            }
        } else {
            let mut child_width = f32::NAN;
            let mut child_height = f32::NAN;
            let mut child_width_sizing_mode = SizingMode::MaxContent;
            let mut child_height_sizing_mode = SizingMode::MaxContent;

            let (margin_row, margin_column, child_aspect_ratio) = {
                let Some(child_style) = self.tree.style(child) else {
                    return;
                };
                (
                    child_style.compute_margin_for_axis(FlexDirection::Row, owner_width),
                    child_style.compute_margin_for_axis(FlexDirection::Column, owner_width),
                    child_style.aspect_ratio(),
                )
            };

            if is_row_style_dim_defined {
                child_width = self
                    .tree
                    .node(child)
                    .and_then(|n| {
                        n.get_resolved_dimension(
                            direction,
                            Dimension::Width,
                            owner_width,
                            owner_width,
                        )
                        .is_defined()
                        .then(|| {
                            n.get_resolved_dimension(
                                direction,
                                Dimension::Width,
                                owner_width,
                                owner_width,
                            )
                            .unwrap()
                        })
                    })
                    .unwrap_or(f32::NAN)
                    + margin_row;
                child_width_sizing_mode = SizingMode::StretchFit;
            }
            if is_column_style_dim_defined {
                child_height = self
                    .tree
                    .node(child)
                    .and_then(|n| {
                        n.get_resolved_dimension(
                            direction,
                            Dimension::Height,
                            owner_height,
                            owner_width,
                        )
                        .is_defined()
                        .then(|| {
                            n.get_resolved_dimension(
                                direction,
                                Dimension::Height,
                                owner_height,
                                owner_width,
                            )
                            .unwrap()
                        })
                    })
                    .unwrap_or(f32::NAN)
                    + margin_column;
                child_height_sizing_mode = SizingMode::StretchFit;
            }

            // The overflow rule of `CalculateLayout.cpp:163-176`.
            if ((!is_main_axis_row && self.node_style_overflow(node) == Overflow::Scroll)
                || self.node_style_overflow(node) != Overflow::Scroll)
                && is_undefined(child_width)
                && is_defined(width)
            {
                child_width = width;
                child_width_sizing_mode = SizingMode::FitContent;
            }
            if ((is_main_axis_row && self.node_style_overflow(node) == Overflow::Scroll)
                || self.node_style_overflow(node) != Overflow::Scroll)
                && is_undefined(child_height)
                && is_defined(height)
            {
                child_height = height;
                child_height_sizing_mode = SizingMode::FitContent;
            }

            if child_aspect_ratio.is_defined() {
                if !is_main_axis_row && child_width_sizing_mode == SizingMode::StretchFit {
                    child_height =
                        margin_column + (child_width - margin_row) / child_aspect_ratio.unwrap();
                    child_height_sizing_mode = SizingMode::StretchFit;
                } else if is_main_axis_row && child_height_sizing_mode == SizingMode::StretchFit {
                    child_width =
                        margin_row + (child_height - margin_column) * child_aspect_ratio.unwrap();
                    child_width_sizing_mode = SizingMode::StretchFit;
                }
            }

            let has_exact_width = is_defined(width) && width_mode == SizingMode::StretchFit;
            let child_width_stretch = resolve_child_alignment(self.tree, node, child)
                == Align::Stretch
                && child_width_sizing_mode != SizingMode::StretchFit;
            if !is_main_axis_row
                && !is_row_style_dim_defined
                && has_exact_width
                && child_width_stretch
            {
                child_width = width;
                child_width_sizing_mode = SizingMode::StretchFit;
                if child_aspect_ratio.is_defined() {
                    child_height = (child_width - margin_row) / child_aspect_ratio.unwrap();
                    child_height_sizing_mode = SizingMode::StretchFit;
                }
            }

            let has_exact_height = is_defined(height) && height_mode == SizingMode::StretchFit;
            let child_height_stretch = resolve_child_alignment(self.tree, node, child)
                == Align::Stretch
                && child_height_sizing_mode != SizingMode::StretchFit;
            if is_main_axis_row
                && !is_column_style_dim_defined
                && has_exact_height
                && child_height_stretch
            {
                child_height = height;
                child_height_sizing_mode = SizingMode::StretchFit;
                if child_aspect_ratio.is_defined() {
                    child_width = (child_height - margin_column) * child_aspect_ratio.unwrap();
                    child_width_sizing_mode = SizingMode::StretchFit;
                }
            }

            let (mode, size) = constrain_max_size_for_mode(
                self.tree,
                child,
                direction,
                FlexDirection::Row,
                owner_width,
                owner_width,
                child_width_sizing_mode,
                child_width,
            );
            child_width_sizing_mode = mode;
            child_width = size;
            let (mode, size) = constrain_max_size_for_mode(
                self.tree,
                child,
                direction,
                FlexDirection::Column,
                owner_height,
                owner_width,
                child_height_sizing_mode,
                child_height,
            );
            child_height_sizing_mode = mode;
            child_height = size;

            self.calculate_layout_internal(
                child,
                child_width,
                child_height,
                direction,
                child_width_sizing_mode,
                child_height_sizing_mode,
                owner_width,
                owner_height,
                false,
                depth,
                generation_count,
            );

            let measured = self
                .tree
                .node(child)
                .map(|n| {
                    n.layout()
                        .measured_dimension(crate::enums::dimension_for(main_axis))
                })
                .unwrap_or(f32::NAN);
            let padding =
                padding_and_border_for_axis(self.tree, child, main_axis, direction, owner_width);
            if let Some(child_ref) = self.tree.node_mut(child) {
                child_ref.set_layout_computed_flex_basis(FloatOptional::new(max_or_defined(
                    measured, padding,
                )));
            }
        }
        if let Some(child_ref) = self.tree.node_mut(child) {
            child_ref.set_layout_computed_flex_basis_generation(generation_count);
        }
    }

    fn node_style_overflow(&self, node: NodeId) -> Overflow {
        self.tree
            .node(node)
            .map(|n| n.style().overflow())
            .unwrap_or(Overflow::Visible)
    }

    /// `measureNodeWithMeasureFunc`.
    #[allow(clippy::too_many_arguments)]
    fn measure_node_with_measure_func(
        &mut self,
        node: NodeId,
        direction: Direction,
        mut available_width: f32,
        mut available_height: f32,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        owner_width: f32,
        owner_height: f32,
    ) {
        if width_sizing_mode == SizingMode::MaxContent {
            available_width = f32::NAN;
        }
        if height_sizing_mode == SizingMode::MaxContent {
            available_height = f32::NAN;
        }
        let Some(node_ref) = self.tree.node(node) else {
            return;
        };
        let layout = node_ref.layout();
        let padding_and_border_axis_row = layout.padding(PhysicalEdge::Left)
            + layout.padding(PhysicalEdge::Right)
            + layout.border(PhysicalEdge::Left)
            + layout.border(PhysicalEdge::Right);
        let padding_and_border_axis_column = layout.padding(PhysicalEdge::Top)
            + layout.padding(PhysicalEdge::Bottom)
            + layout.border(PhysicalEdge::Top)
            + layout.border(PhysicalEdge::Bottom);
        let inner_width = if is_undefined(available_width) {
            available_width
        } else {
            max_or_defined(0.0, available_width - padding_and_border_axis_row)
        };
        let inner_height = if is_undefined(available_height) {
            available_height
        } else {
            max_or_defined(0.0, available_height - padding_and_border_axis_column)
        };

        let (width, height) = if width_sizing_mode == SizingMode::StretchFit
            && height_sizing_mode == SizingMode::StretchFit
        {
            (
                bound_axis(
                    self.tree,
                    node,
                    FlexDirection::Row,
                    direction,
                    available_width,
                    owner_width,
                    owner_width,
                ),
                bound_axis(
                    self.tree,
                    node,
                    FlexDirection::Column,
                    direction,
                    available_height,
                    owner_height,
                    owner_width,
                ),
            )
        } else {
            let measured = self.tree.measure(
                node,
                inner_width,
                measure_mode(width_sizing_mode),
                inner_height,
                measure_mode(height_sizing_mode),
            );
            self.counts.measure_callbacks += 1;
            (
                bound_axis(
                    self.tree,
                    node,
                    FlexDirection::Row,
                    direction,
                    if width_sizing_mode == SizingMode::MaxContent
                        || width_sizing_mode == SizingMode::FitContent
                    {
                        measured.width + padding_and_border_axis_row
                    } else {
                        available_width
                    },
                    owner_width,
                    owner_width,
                ),
                bound_axis(
                    self.tree,
                    node,
                    FlexDirection::Column,
                    direction,
                    if height_sizing_mode == SizingMode::MaxContent
                        || height_sizing_mode == SizingMode::FitContent
                    {
                        measured.height + padding_and_border_axis_column
                    } else {
                        available_height
                    },
                    owner_height,
                    owner_width,
                ),
            )
        };
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_measured_dimension(width, Dimension::Width);
            node_ref.set_layout_measured_dimension(height, Dimension::Height);
        }
    }

    /// `measureNodeWithoutChildren`.
    #[allow(clippy::too_many_arguments)]
    fn measure_node_without_children(
        &mut self,
        node: NodeId,
        direction: Direction,
        available_width: f32,
        available_height: f32,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        owner_width: f32,
        owner_height: f32,
    ) {
        let (
            padding_left,
            padding_right,
            border_left,
            border_right,
            padding_top,
            padding_bottom,
            border_top,
            border_bottom,
        ) = {
            let Some(node_ref) = self.tree.node(node) else {
                return;
            };
            let layout = node_ref.layout();
            (
                layout.padding(PhysicalEdge::Left),
                layout.padding(PhysicalEdge::Right),
                layout.border(PhysicalEdge::Left),
                layout.border(PhysicalEdge::Right),
                layout.padding(PhysicalEdge::Top),
                layout.padding(PhysicalEdge::Bottom),
                layout.border(PhysicalEdge::Top),
                layout.border(PhysicalEdge::Bottom),
            )
        };
        let mut width = available_width;
        if width_sizing_mode == SizingMode::MaxContent
            || width_sizing_mode == SizingMode::FitContent
        {
            width = padding_left + padding_right + border_left + border_right;
        }
        let mut height = available_height;
        if height_sizing_mode == SizingMode::MaxContent
            || height_sizing_mode == SizingMode::FitContent
        {
            height = padding_top + padding_bottom + border_top + border_bottom;
        }
        let width = bound_axis(
            self.tree,
            node,
            FlexDirection::Row,
            direction,
            width,
            owner_width,
            owner_width,
        );
        let height = bound_axis(
            self.tree,
            node,
            FlexDirection::Column,
            direction,
            height,
            owner_height,
            owner_width,
        );
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_measured_dimension(width, Dimension::Width);
            node_ref.set_layout_measured_dimension(height, Dimension::Height);
        }
    }

    /// `measureNodeWithFixedSize`, returning whether it handled the node.
    #[allow(clippy::too_many_arguments)]
    fn measure_node_with_fixed_size(
        &mut self,
        node: NodeId,
        direction: Direction,
        available_width: f32,
        available_height: f32,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        owner_width: f32,
        owner_height: f32,
    ) -> bool {
        if is_fixed_size(available_width, width_sizing_mode)
            && is_fixed_size(available_height, height_sizing_mode)
        {
            let width = if is_undefined(available_width)
                || (width_sizing_mode == SizingMode::FitContent && available_width < 0.0)
            {
                0.0
            } else {
                available_width
            };
            let height = if is_undefined(available_height)
                || (height_sizing_mode == SizingMode::FitContent && available_height < 0.0)
            {
                0.0
            } else {
                available_height
            };
            let width = bound_axis(
                self.tree,
                node,
                FlexDirection::Row,
                direction,
                width,
                owner_width,
                owner_width,
            );
            let height = bound_axis(
                self.tree,
                node,
                FlexDirection::Column,
                direction,
                height,
                owner_height,
                owner_width,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref.set_layout_measured_dimension(width, Dimension::Width);
                node_ref.set_layout_measured_dimension(height, Dimension::Height);
            }
            return true;
        }
        false
    }

    /// `computeFlexBasisForChildren`, returning the total outer flex basis.
    #[allow(clippy::too_many_arguments)]
    fn compute_flex_basis_for_children(
        &mut self,
        node: NodeId,
        available_inner_width: f32,
        available_inner_height: f32,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        direction: Direction,
        main_axis: FlexDirection,
        perform_layout: bool,
        depth: u32,
        generation_count: u32,
    ) -> f32 {
        let mut total_outer_flex_basis = 0.0;
        let mut single_flex_child: Option<NodeId> = None;
        let children = self.tree.layout_children(node);
        let sizing_mode_main_dim = if crate::enums::is_row(main_axis) {
            width_sizing_mode
        } else {
            height_sizing_mode
        };
        if sizing_mode_main_dim == SizingMode::StretchFit {
            for child in &children {
                let Some(child_ref) = self.tree.node(*child) else {
                    continue;
                };
                if child_ref.is_node_flexible(self.tree.config()) {
                    if single_flex_child.is_some()
                        || crate::numeric::inexact_equals(
                            child_ref.resolve_flex_grow(self.tree.config()),
                            0.0,
                        )
                        || crate::numeric::inexact_equals(
                            child_ref.resolve_flex_shrink(self.tree.config()),
                            0.0,
                        )
                    {
                        single_flex_child = None;
                        break;
                    } else {
                        single_flex_child = Some(*child);
                    }
                }
            }
        }

        for child in children {
            if let Some(child_ref) = self.tree.node_mut(child) {
                child_ref.process_dimensions();
            }
            // One lookup for the three style values this loop reads; the C++ holds the `Node*`.
            let (child_hidden, child_direction, child_absolute) = {
                let Some(child_ref) = self.tree.node(child) else {
                    continue;
                };
                (
                    child_ref.style().display() == Display::None,
                    child_ref.resolve_direction(direction),
                    child_ref.style().position_type() == PositionType::Absolute,
                )
            };
            if child_hidden {
                self.zero_out_layout_recursively(child);
                if let Some(child_ref) = self.tree.node_mut(child) {
                    child_ref.set_has_new_layout(true);
                    child_ref.set_dirty(false);
                }
                continue;
            }
            if perform_layout {
                set_node_position(
                    self.tree,
                    child,
                    child_direction,
                    available_inner_width,
                    available_inner_height,
                );
            }
            if child_absolute {
                continue;
            }
            if single_flex_child == Some(child) {
                if let Some(child_ref) = self.tree.node_mut(child) {
                    child_ref.set_layout_computed_flex_basis_generation(generation_count);
                    child_ref.set_layout_computed_flex_basis(FloatOptional::new(0.0));
                }
            } else {
                self.compute_flex_basis_for_child(
                    node,
                    child,
                    available_inner_width,
                    width_sizing_mode,
                    available_inner_height,
                    available_inner_width,
                    available_inner_height,
                    height_sizing_mode,
                    direction,
                    depth,
                    generation_count,
                );
            }
            let basis = self
                .tree
                .node(child)
                .map(|n| n.layout().computed_flex_basis.unwrap())
                .unwrap_or(f32::NAN);
            let margin = self
                .tree
                .node(child)
                .map(|n| {
                    n.style()
                        .compute_margin_for_axis(main_axis, available_inner_width)
                })
                .unwrap_or(0.0);
            total_outer_flex_basis += basis + margin;
        }
        total_outer_flex_basis
    }

    /// `calculateAvailableInnerDimension`.
    #[allow(clippy::too_many_arguments)]
    fn calculate_available_inner_dimension(
        &self,
        node: NodeId,
        direction: Direction,
        dimension: Dimension,
        available_dim: f32,
        padding_and_border: f32,
        owner_dim: f32,
        owner_width: f32,
    ) -> f32 {
        calculate_available_inner_dimension(
            self.tree,
            node,
            direction,
            dimension,
            available_dim,
            padding_and_border,
            owner_dim,
            owner_width,
        )
    }

    /// `calculateLayoutImpl` (`CalculateLayout.cpp:1203`).
    #[allow(clippy::too_many_arguments)]
    pub fn calculate_layout_impl(
        &mut self,
        node: NodeId,
        available_width: f32,
        available_height: f32,
        owner_direction: Direction,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        owner_width: f32,
        owner_height: f32,
        perform_layout: bool,
        depth: u32,
        generation_count: u32,
    ) {
        if perform_layout {
            self.counts.layouts += 1;
        } else {
            self.counts.measures += 1;
        }

        let direction = self
            .tree
            .node(node)
            .map(|n| n.resolve_direction(owner_direction))
            .unwrap_or(Direction::Ltr);
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_direction(direction);
        }

        let flex_row_direction = crate::enums::resolve_direction(FlexDirection::Row, direction);
        let flex_column_direction =
            crate::enums::resolve_direction(FlexDirection::Column, direction);
        let start_edge = if direction == Direction::Ltr {
            PhysicalEdge::Left
        } else {
            PhysicalEdge::Right
        };
        let end_edge = if direction == Direction::Ltr {
            PhysicalEdge::Right
        } else {
            PhysicalEdge::Left
        };

        // The C++ keeps a `Node*`; borrow the style to read what steps 2-3 need instead of
        // copying all 528 bytes once per node visit.
        let (
            style_display,
            style_flex_direction,
            style_flex_wrap,
            style_position_type,
            margin_row_leading,
            margin_row_trailing,
            margin_column_leading,
            margin_column_trailing,
            border_row_leading,
            border_row_trailing,
            border_column_leading,
            border_column_trailing,
            padding_row_leading,
            padding_row_trailing,
            padding_column_leading,
            padding_column_trailing,
        ) = {
            let Some(style) = self.tree.style(node) else {
                return;
            };
            (
                style.display(),
                style.flex_direction(),
                style.flex_wrap(),
                style.position_type(),
                style.compute_inline_start_margin(flex_row_direction, direction, owner_width),
                style.compute_inline_end_margin(flex_row_direction, direction, owner_width),
                style.compute_inline_start_margin(flex_column_direction, direction, owner_width),
                style.compute_inline_end_margin(flex_column_direction, direction, owner_width),
                style.compute_inline_start_border(flex_row_direction, direction),
                style.compute_inline_end_border(flex_row_direction, direction),
                style.compute_inline_start_border(flex_column_direction, direction),
                style.compute_inline_end_border(flex_column_direction, direction),
                style.compute_inline_start_padding(flex_row_direction, direction, owner_width),
                style.compute_inline_end_padding(flex_row_direction, direction, owner_width),
                style.compute_inline_start_padding(flex_column_direction, direction, owner_width),
                style.compute_inline_end_padding(flex_column_direction, direction, owner_width),
            )
        };
        let margin_axis_row = margin_row_leading + margin_row_trailing;
        let margin_axis_column = margin_column_leading + margin_column_trailing;
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_margin(margin_row_leading, start_edge);
            node_ref.set_layout_margin(margin_row_trailing, end_edge);
            node_ref.set_layout_margin(margin_column_leading, PhysicalEdge::Top);
            node_ref.set_layout_margin(margin_column_trailing, PhysicalEdge::Bottom);
            node_ref.set_layout_border(border_row_leading, start_edge);
            node_ref.set_layout_border(border_row_trailing, end_edge);
            node_ref.set_layout_border(border_column_leading, PhysicalEdge::Top);
            node_ref.set_layout_border(border_column_trailing, PhysicalEdge::Bottom);
            node_ref.set_layout_padding(padding_row_leading, start_edge);
            node_ref.set_layout_padding(padding_row_trailing, end_edge);
            node_ref.set_layout_padding(padding_column_leading, PhysicalEdge::Top);
            node_ref.set_layout_padding(padding_column_trailing, PhysicalEdge::Bottom);
        }

        if self.tree.node(node).is_some_and(|n| n.has_measure_func()) {
            self.measure_node_with_measure_func(
                node,
                direction,
                available_width - margin_axis_row,
                available_height - margin_axis_column,
                width_sizing_mode,
                height_sizing_mode,
                owner_width,
                owner_height,
            );
            return;
        }

        let child_count = self.tree.layout_child_count(node);
        if child_count == 0 {
            self.measure_node_without_children(
                node,
                direction,
                available_width - margin_axis_row,
                available_height - margin_axis_column,
                width_sizing_mode,
                height_sizing_mode,
                owner_width,
                owner_height,
            );
            return;
        }

        if !perform_layout
            && self.measure_node_with_fixed_size(
                node,
                direction,
                available_width - margin_axis_row,
                available_height - margin_axis_column,
                width_sizing_mode,
                height_sizing_mode,
                owner_width,
                owner_height,
            )
        {
            return;
        }

        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_had_overflow(false);
        }

        // P3 owns the grid algorithm; the `grid` feature is enabled when `algorithm/grid.rs`
        // lands, before P6 replaces taffy.
        #[cfg(feature = "grid")]
        {
            if style_display == Display::Grid {
                crate::algorithm::grid::calculate_grid_layout_internal(
                    self.tree,
                    node,
                    available_width,
                    available_height,
                    owner_direction,
                    width_sizing_mode,
                    height_sizing_mode,
                    owner_width,
                    owner_height,
                    perform_layout,
                    depth,
                    generation_count,
                );
                return;
            }
        }

        let main_axis = crate::enums::resolve_direction(style_flex_direction, direction);
        let cross_axis = crate::enums::resolve_cross_direction(main_axis, direction);
        let is_main_axis_row = crate::enums::is_row(main_axis);
        let is_node_flex_wrap = style_flex_wrap != Wrap::NoWrap;

        let main_axis_owner_size = if is_main_axis_row {
            owner_width
        } else {
            owner_height
        };
        let cross_axis_owner_size = if is_main_axis_row {
            owner_height
        } else {
            owner_width
        };
        let padding_and_border_axis_main =
            padding_and_border_for_axis(self.tree, node, main_axis, direction, owner_width);
        let padding_and_border_axis_cross =
            padding_and_border_for_axis(self.tree, node, cross_axis, direction, owner_width);
        let leading_padding_and_border_cross = {
            let Some(style) = self.tree.style(node) else {
                return;
            };
            style.compute_flex_start_padding_and_border(cross_axis, direction, owner_width)
        };

        let mut sizing_mode_main_dim = if is_main_axis_row {
            width_sizing_mode
        } else {
            height_sizing_mode
        };
        let sizing_mode_cross_dim = if is_main_axis_row {
            height_sizing_mode
        } else {
            width_sizing_mode
        };
        let padding_and_border_axis_row = if is_main_axis_row {
            padding_and_border_axis_main
        } else {
            padding_and_border_axis_cross
        };
        let padding_and_border_axis_column = if is_main_axis_row {
            padding_and_border_axis_cross
        } else {
            padding_and_border_axis_main
        };

        let available_inner_width = self.calculate_available_inner_dimension(
            node,
            direction,
            Dimension::Width,
            available_width - margin_axis_row,
            padding_and_border_axis_row,
            owner_width,
            owner_width,
        );
        let available_inner_height = self.calculate_available_inner_dimension(
            node,
            direction,
            Dimension::Height,
            available_height - margin_axis_column,
            padding_and_border_axis_column,
            owner_height,
            owner_width,
        );
        let mut available_inner_main_dim = if is_main_axis_row {
            available_inner_width
        } else {
            available_inner_height
        };
        let available_inner_cross_dim = if is_main_axis_row {
            available_inner_height
        } else {
            available_inner_width
        };

        let mut total_main_dim = 0.0;
        total_main_dim += self.compute_flex_basis_for_children(
            node,
            available_inner_width,
            available_inner_height,
            width_sizing_mode,
            height_sizing_mode,
            direction,
            main_axis,
            perform_layout,
            depth,
            generation_count,
        );

        let (gap_main, gap_cross) = {
            let Some(style) = self.tree.style(node) else {
                return;
            };
            (
                style.compute_gap_for_axis(main_axis, available_inner_main_dim),
                style.compute_gap_for_axis(cross_axis, available_inner_cross_dim),
            )
        };
        if child_count > 1 {
            total_main_dim += gap_main * (child_count - 1) as f32;
        }

        let main_axis_overflows = sizing_mode_main_dim != SizingMode::MaxContent
            && total_main_dim > available_inner_main_dim;

        if is_node_flex_wrap
            && main_axis_overflows
            && sizing_mode_main_dim == SizingMode::FitContent
        {
            sizing_mode_main_dim = SizingMode::StretchFit;
        }

        let children = self.tree.layout_children(node);
        let mut start_of_line_index = 0;
        let mut line_count = 0usize;
        let mut total_line_cross_dim = 0.0;
        let cross_axis_gap = gap_cross;
        let mut max_line_main_dim = 0.0;

        while start_of_line_index < children.len() {
            let mut flex_line = calculate_flex_line(
                self.tree,
                node,
                owner_direction,
                owner_width,
                main_axis_owner_size,
                available_inner_width,
                available_inner_main_dim,
                &children,
                &mut start_of_line_index,
                line_count,
            );
            // `FlexLine.cpp:56` writes the line index as each child joins the line; the result is
            // the same after the loop.
            for item in &flex_line.items_in_flow {
                if let Some(item_ref) = self.tree.node_mut(*item) {
                    item_ref.set_line_index(line_count);
                }
            }

            let can_skip_flex = !perform_layout && sizing_mode_cross_dim == SizingMode::StretchFit;

            let mut size_based_on_content = false;
            if sizing_mode_main_dim != SizingMode::StretchFit {
                let (min_inner_width, max_inner_width, min_inner_height, max_inner_height) = {
                    let Some(style_ref) = self.tree.style(node) else {
                        break;
                    };
                    (
                        style_ref
                            .resolved_min_dimension(
                                direction,
                                Dimension::Width,
                                owner_width,
                                owner_width,
                            )
                            .unwrap()
                            - padding_and_border_axis_row,
                        style_ref
                            .resolved_max_dimension(
                                direction,
                                Dimension::Width,
                                owner_width,
                                owner_width,
                            )
                            .unwrap()
                            - padding_and_border_axis_row,
                        style_ref
                            .resolved_min_dimension(
                                direction,
                                Dimension::Height,
                                owner_height,
                                owner_width,
                            )
                            .unwrap()
                            - padding_and_border_axis_column,
                        style_ref
                            .resolved_max_dimension(
                                direction,
                                Dimension::Height,
                                owner_height,
                                owner_width,
                            )
                            .unwrap()
                            - padding_and_border_axis_column,
                    )
                };
                let min_inner_main_dim = if is_main_axis_row {
                    min_inner_width
                } else {
                    min_inner_height
                };
                let max_inner_main_dim = if is_main_axis_row {
                    max_inner_width
                } else {
                    max_inner_height
                };

                if is_defined(min_inner_main_dim) && flex_line.size_consumed < min_inner_main_dim {
                    available_inner_main_dim = min_inner_main_dim;
                } else if is_defined(max_inner_main_dim)
                    && flex_line.size_consumed > max_inner_main_dim
                {
                    available_inner_main_dim = max_inner_main_dim;
                } else {
                    let use_legacy_stretch_behaviour =
                        crate::algorithm::has_errata(self.tree, Errata::STRETCH_FLEX_BASIS);
                    if !use_legacy_stretch_behaviour {
                        let grow = self
                            .tree
                            .node(node)
                            .map(|n| n.resolve_flex_grow(self.tree.config()))
                            .unwrap_or(0.0);
                        if (is_defined(flex_line.layout.total_flex_grow_factors)
                            && flex_line.layout.total_flex_grow_factors == 0.0)
                            || (is_defined(grow) && grow == 0.0)
                        {
                            available_inner_main_dim = flex_line.size_consumed;
                        }
                    }
                    size_based_on_content = !use_legacy_stretch_behaviour;
                }
            }

            if !size_based_on_content && is_defined(available_inner_main_dim) {
                flex_line.layout.remaining_free_space =
                    available_inner_main_dim - flex_line.size_consumed;
            } else if flex_line.size_consumed < 0.0 {
                flex_line.layout.remaining_free_space = -flex_line.size_consumed;
            }

            if !can_skip_flex {
                resolve_flexible_length(
                    self,
                    node,
                    &mut flex_line,
                    main_axis,
                    cross_axis,
                    direction,
                    owner_width,
                    main_axis_owner_size,
                    available_inner_main_dim,
                    available_inner_cross_dim,
                    available_inner_width,
                    available_inner_height,
                    main_axis_overflows,
                    sizing_mode_cross_dim,
                    perform_layout,
                    depth,
                    generation_count,
                );
            }

            if let Some(node_ref) = self.tree.node_mut(node) {
                let had_overflow =
                    node_ref.layout().had_overflow() || flex_line.layout.remaining_free_space < 0.0;
                node_ref.set_layout_had_overflow(had_overflow);
            }

            justify_main_axis(
                self,
                node,
                &mut flex_line,
                main_axis,
                cross_axis,
                direction,
                sizing_mode_main_dim,
                sizing_mode_cross_dim,
                main_axis_owner_size,
                owner_width,
                available_inner_main_dim,
                available_inner_cross_dim,
                available_inner_width,
                perform_layout,
            );

            let mut container_cross_axis = available_inner_cross_dim;
            if sizing_mode_cross_dim == SizingMode::MaxContent
                || sizing_mode_cross_dim == SizingMode::FitContent
            {
                container_cross_axis = bound_axis(
                    self.tree,
                    node,
                    cross_axis,
                    direction,
                    flex_line.layout.cross_dim + padding_and_border_axis_cross,
                    cross_axis_owner_size,
                    owner_width,
                ) - padding_and_border_axis_cross;
            }

            if !is_node_flex_wrap && sizing_mode_cross_dim == SizingMode::StretchFit {
                flex_line.layout.cross_dim = available_inner_cross_dim;
            }
            if !is_node_flex_wrap {
                flex_line.layout.cross_dim = bound_axis(
                    self.tree,
                    node,
                    cross_axis,
                    direction,
                    flex_line.layout.cross_dim + padding_and_border_axis_cross,
                    cross_axis_owner_size,
                    owner_width,
                ) - padding_and_border_axis_cross;
            }

            if perform_layout {
                let line_items = flex_line.items_in_flow.len();
                for line_index in 0..line_items {
                    let child = flex_line.items_in_flow[line_index];
                    let align_item = resolve_child_alignment(self.tree, node, child);
                    let (
                        child_start_auto_cross,
                        child_end_auto_cross,
                        child_aspect_ratio,
                        child_has_definite,
                        child_measured_main,
                        cross_with_margin,
                        margin_cross,
                        margin_main,
                    ) = {
                        let Some(n) = self.tree.node(child) else {
                            continue;
                        };
                        let child_style = n.style();
                        (
                            child_style.flex_start_margin_is_auto(cross_axis, direction),
                            child_style.flex_end_margin_is_auto(cross_axis, direction),
                            child_style.aspect_ratio(),
                            n.has_definite_length(
                                crate::enums::dimension_for(cross_axis),
                                available_inner_cross_dim,
                            ),
                            n.layout()
                                .measured_dimension(crate::enums::dimension_for(main_axis)),
                            n.dimension_with_margin(cross_axis, available_inner_width),
                            child_style.compute_margin_for_axis(cross_axis, available_inner_width),
                            child_style.compute_margin_for_axis(main_axis, available_inner_width),
                        )
                    };
                    let mut leading_cross_dim = leading_padding_and_border_cross;
                    if align_item == Align::Stretch
                        && !child_start_auto_cross
                        && !child_end_auto_cross
                    {
                        if !child_has_definite {
                            let mut child_main_size = child_measured_main;
                            let child_cross_size = if child_aspect_ratio.is_defined() {
                                margin_cross
                                    + if is_main_axis_row {
                                        child_main_size / child_aspect_ratio.unwrap()
                                    } else {
                                        child_main_size * child_aspect_ratio.unwrap()
                                    }
                            } else {
                                flex_line.layout.cross_dim
                            };
                            child_main_size += margin_main;
                            let (_child_main_sizing_mode, child_main_size) =
                                constrain_max_size_for_mode(
                                    self.tree,
                                    child,
                                    direction,
                                    main_axis,
                                    available_inner_main_dim,
                                    available_inner_width,
                                    SizingMode::StretchFit,
                                    child_main_size,
                                );
                            let (_child_cross_sizing_mode, child_cross_size) =
                                constrain_max_size_for_mode(
                                    self.tree,
                                    child,
                                    direction,
                                    cross_axis,
                                    available_inner_cross_dim,
                                    available_inner_width,
                                    SizingMode::StretchFit,
                                    child_cross_size,
                                );
                            let child_width = if is_main_axis_row {
                                child_main_size
                            } else {
                                child_cross_size
                            };
                            let child_height = if !is_main_axis_row {
                                child_main_size
                            } else {
                                child_cross_size
                            };
                            let parent_align_content = self
                                .tree
                                .node(node)
                                .map(|n| n.style().align_content())
                                .unwrap_or(Align::FlexStart);
                            let cross_axis_does_not_grow =
                                parent_align_content != Align::Stretch && is_node_flex_wrap;
                            let child_width_sizing_mode = if is_undefined(child_width)
                                || (!is_main_axis_row && cross_axis_does_not_grow)
                            {
                                SizingMode::MaxContent
                            } else {
                                SizingMode::StretchFit
                            };
                            let child_height_sizing_mode = if is_undefined(child_height)
                                || (is_main_axis_row && cross_axis_does_not_grow)
                            {
                                SizingMode::MaxContent
                            } else {
                                SizingMode::StretchFit
                            };
                            self.calculate_layout_internal(
                                child,
                                child_width,
                                child_height,
                                direction,
                                child_width_sizing_mode,
                                child_height_sizing_mode,
                                available_inner_width,
                                available_inner_height,
                                true,
                                depth,
                                generation_count,
                            );
                        }
                    } else {
                        let remaining_cross_dim = container_cross_axis - cross_with_margin;
                        if child_start_auto_cross && child_end_auto_cross {
                            leading_cross_dim += max_or_defined(0.0, remaining_cross_dim / 2.0);
                        } else if child_end_auto_cross {
                            // No-op.
                        } else if child_start_auto_cross {
                            leading_cross_dim += max_or_defined(0.0, remaining_cross_dim);
                        } else if align_item == Align::FlexStart {
                            // No-op.
                        } else if align_item == Align::Center {
                            leading_cross_dim += remaining_cross_dim / 2.0;
                        } else {
                            leading_cross_dim += remaining_cross_dim;
                        }
                    }
                    let child_position = self
                        .tree
                        .node(child)
                        .map(|n| {
                            n.layout()
                                .position(crate::enums::flex_start_edge(cross_axis))
                        })
                        .unwrap_or(f32::NAN);
                    let position = child_position + total_line_cross_dim + leading_cross_dim;
                    if let Some(child_ref) = self.tree.node_mut(child) {
                        child_ref.set_layout_position(
                            position,
                            crate::enums::flex_start_edge(cross_axis),
                        );
                    }
                }
            }

            let applied_cross_gap = if line_count != 0 { cross_axis_gap } else { 0.0 };
            total_line_cross_dim += flex_line.layout.cross_dim + applied_cross_gap;
            max_line_main_dim = max_or_defined(max_line_main_dim, flex_line.layout.main_dim);
            line_count += 1;
        }

        self.align_multiline_content(
            node,
            &children,
            line_count,
            direction,
            main_axis,
            cross_axis,
            is_main_axis_row,
            is_node_flex_wrap,
            owner_width,
            cross_axis_owner_size,
            available_inner_cross_dim,
            available_inner_width,
            available_inner_height,
            leading_padding_and_border_cross,
            padding_and_border_axis_cross,
            cross_axis_gap,
            total_line_cross_dim,
            sizing_mode_cross_dim,
            perform_layout,
            depth,
            generation_count,
        );

        // STEP 9: COMPUTING FINAL DIMENSIONS.
        let width = bound_axis(
            self.tree,
            node,
            FlexDirection::Row,
            direction,
            available_width - margin_axis_row,
            owner_width,
            owner_width,
        );
        let height = bound_axis(
            self.tree,
            node,
            FlexDirection::Column,
            direction,
            available_height - margin_axis_column,
            owner_height,
            owner_width,
        );
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.set_layout_measured_dimension(width, Dimension::Width);
            node_ref.set_layout_measured_dimension(height, Dimension::Height);
        }

        let overflow = {
            let Some(style) = self.tree.style(node) else {
                return;
            };
            style.overflow()
        };
        if sizing_mode_main_dim == SizingMode::MaxContent
            || (overflow != Overflow::Scroll && sizing_mode_main_dim == SizingMode::FitContent)
        {
            let value = bound_axis(
                self.tree,
                node,
                main_axis,
                direction,
                max_line_main_dim,
                main_axis_owner_size,
                owner_width,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref
                    .set_layout_measured_dimension(value, crate::enums::dimension_for(main_axis));
            }
        } else if sizing_mode_main_dim == SizingMode::FitContent && overflow == Overflow::Scroll {
            let value = max_or_defined(
                min_or_defined(
                    available_inner_main_dim + padding_and_border_axis_main,
                    bound_axis_within_min_and_max(
                        self.tree,
                        node,
                        direction,
                        main_axis,
                        FloatOptional::new(max_line_main_dim),
                        main_axis_owner_size,
                        owner_width,
                    )
                    .unwrap(),
                ),
                padding_and_border_axis_main,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref
                    .set_layout_measured_dimension(value, crate::enums::dimension_for(main_axis));
            }
        }

        if sizing_mode_cross_dim == SizingMode::MaxContent
            || (overflow != Overflow::Scroll && sizing_mode_cross_dim == SizingMode::FitContent)
        {
            let value = bound_axis(
                self.tree,
                node,
                cross_axis,
                direction,
                total_line_cross_dim + padding_and_border_axis_cross,
                cross_axis_owner_size,
                owner_width,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref
                    .set_layout_measured_dimension(value, crate::enums::dimension_for(cross_axis));
            }
        } else if sizing_mode_cross_dim == SizingMode::FitContent && overflow == Overflow::Scroll {
            let value = max_or_defined(
                min_or_defined(
                    available_inner_cross_dim + padding_and_border_axis_cross,
                    bound_axis_within_min_and_max(
                        self.tree,
                        node,
                        direction,
                        cross_axis,
                        FloatOptional::new(total_line_cross_dim + padding_and_border_axis_cross),
                        cross_axis_owner_size,
                        owner_width,
                    )
                    .unwrap(),
                ),
                padding_and_border_axis_cross,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref
                    .set_layout_measured_dimension(value, crate::enums::dimension_for(cross_axis));
            }
        }

        if perform_layout && style_flex_wrap == Wrap::WrapReverse {
            let measured = self
                .tree
                .node(node)
                .map(|n| {
                    n.layout()
                        .measured_dimension(crate::enums::dimension_for(cross_axis))
                })
                .unwrap_or(f32::NAN);
            for child in self.tree.layout_children(node) {
                let is_absolute = self
                    .tree
                    .node(child)
                    .is_some_and(|n| n.style().position_type() == PositionType::Absolute);
                if !is_absolute {
                    // `CalculateLayout.cpp:2080` subtracts in this order: measured - position -
                    // child measured. Factoring the last two changes the f32 result near the
                    // saturation range.
                    let child_position = self
                        .tree
                        .node(child)
                        .map(|n| {
                            n.layout()
                                .position(crate::enums::flex_start_edge(cross_axis))
                        })
                        .unwrap_or(f32::NAN);
                    let child_dimension = self
                        .tree
                        .node(child)
                        .map(|n| {
                            n.layout()
                                .measured_dimension(crate::enums::dimension_for(cross_axis))
                        })
                        .unwrap_or(f32::NAN);
                    if let Some(child_ref) = self.tree.node_mut(child) {
                        child_ref.set_layout_position(
                            measured - child_position - child_dimension,
                            crate::enums::flex_start_edge(cross_axis),
                        );
                    }
                }
            }
        }

        if perform_layout {
            self.set_trailing_positions(node, main_axis, cross_axis);
            if style_position_type != PositionType::Static
                || self
                    .tree
                    .node(node)
                    .is_some_and(|n| n.always_forms_containing_block())
                || depth == 1
            {
                layout_absolute_descendants(
                    self,
                    node,
                    node,
                    if is_main_axis_row {
                        sizing_mode_main_dim
                    } else {
                        sizing_mode_cross_dim
                    },
                    direction,
                    depth,
                    generation_count,
                    0.0,
                    0.0,
                    available_inner_width,
                    available_inner_height,
                );
            }
        }
    }

    fn set_trailing_positions(
        &mut self,
        node: NodeId,
        main_axis: FlexDirection,
        cross_axis: FlexDirection,
    ) {
        let needs_main = needs_trailing_position(main_axis);
        let needs_cross = needs_trailing_position(cross_axis);
        if !needs_main && !needs_cross {
            return;
        }
        for child in self.tree.layout_children(node) {
            let Some(child_ref) = self.tree.node(child) else {
                continue;
            };
            if child_ref.style().display() == Display::None
                || child_ref.style().position_type() == PositionType::Absolute
            {
                continue;
            }
            if needs_main {
                set_child_trailing_position(self.tree, node, child, main_axis);
            }
            if needs_cross {
                set_child_trailing_position(self.tree, node, child, cross_axis);
            }
        }
    }

    /// STEP 8: multi-line content alignment (`CalculateLayout.cpp:1795-2100`).
    #[allow(clippy::too_many_arguments)]
    fn align_multiline_content(
        &mut self,
        node: NodeId,
        children: &[NodeId],
        line_count: usize,
        direction: Direction,
        main_axis: FlexDirection,
        cross_axis: FlexDirection,
        is_main_axis_row: bool,
        is_node_flex_wrap: bool,
        owner_width: f32,
        cross_axis_owner_size: f32,
        available_inner_cross_dim: f32,
        available_inner_width: f32,
        available_inner_height: f32,
        leading_padding_and_border_cross: f32,
        padding_and_border_axis_cross: f32,
        cross_axis_gap: f32,
        total_line_cross_dim: f32,
        sizing_mode_cross_dim: SizingMode,
        perform_layout: bool,
        depth: u32,
        generation_count: u32,
    ) {
        let baseline_layout = is_baseline_layout(self.tree, node);
        if !(perform_layout && (is_node_flex_wrap || baseline_layout)) {
            return;
        }
        let Some(align_content_raw) = self.tree.style(node).map(|s| s.align_content()) else {
            return;
        };
        let mut lead_per_line = 0.0;
        let mut current_lead = leading_padding_and_border_cross;
        let mut extra_space_per_line = 0.0;

        let unclamped_cross_dim = if sizing_mode_cross_dim == SizingMode::StretchFit {
            available_inner_cross_dim + padding_and_border_axis_cross
        } else if self.tree.node(node).is_some_and(|n| {
            n.has_definite_length(
                crate::enums::dimension_for(cross_axis),
                cross_axis_owner_size,
            )
        }) {
            self.tree
                .node(node)
                .and_then(|n| {
                    n.get_resolved_dimension(
                        direction,
                        crate::enums::dimension_for(cross_axis),
                        cross_axis_owner_size,
                        owner_width,
                    )
                    .is_defined()
                    .then(|| {
                        n.get_resolved_dimension(
                            direction,
                            crate::enums::dimension_for(cross_axis),
                            cross_axis_owner_size,
                            owner_width,
                        )
                        .unwrap()
                    })
                })
                .unwrap_or(f32::NAN)
        } else {
            total_line_cross_dim + padding_and_border_axis_cross
        };

        let inner_cross_dim = bound_axis(
            self.tree,
            node,
            cross_axis,
            direction,
            unclamped_cross_dim,
            cross_axis_owner_size,
            owner_width,
        ) - padding_and_border_axis_cross;
        let remaining_align_content_dim = inner_cross_dim - total_line_cross_dim;
        let align_content = if remaining_align_content_dim >= 0.0 {
            align_content_raw
        } else {
            crate::algorithm::fallback_alignment_align(align_content_raw)
        };
        match align_content {
            Align::Start | Align::End => {}
            Align::FlexEnd => current_lead += remaining_align_content_dim,
            Align::Center => current_lead += remaining_align_content_dim / 2.0,
            Align::Stretch => {
                extra_space_per_line = remaining_align_content_dim / line_count as f32;
            }
            Align::SpaceAround => {
                current_lead += remaining_align_content_dim / (2.0 * line_count as f32);
                lead_per_line = remaining_align_content_dim / line_count as f32;
            }
            Align::SpaceEvenly => {
                current_lead += remaining_align_content_dim / (line_count + 1) as f32;
                lead_per_line = remaining_align_content_dim / (line_count + 1) as f32;
            }
            Align::SpaceBetween => {
                if line_count > 1 {
                    lead_per_line = remaining_align_content_dim / (line_count - 1) as f32;
                }
            }
            Align::Auto | Align::FlexStart | Align::Baseline => {}
        }

        let mut start_index = 0usize;
        for line in 0..line_count {
            let start_iterator = start_index;
            let mut iterator = start_iterator;
            let mut line_height = 0.0;
            let mut max_ascent_for_current_line = 0.0;
            let mut max_descent_for_current_line = 0.0;
            while iterator < children.len() {
                let child = children[iterator];
                let Some(child_ref) = self.tree.node(child) else {
                    iterator += 1;
                    continue;
                };
                if child_ref.style().display() == Display::None {
                    iterator += 1;
                    continue;
                }
                if child_ref.style().position_type() != PositionType::Absolute {
                    if child_ref.line_index() != line {
                        break;
                    }
                    if child_ref.is_layout_dimension_defined(cross_axis) {
                        line_height = max_or_defined(
                            line_height,
                            child_ref
                                .layout()
                                .measured_dimension(crate::enums::dimension_for(cross_axis))
                                + child_ref
                                    .style()
                                    .compute_margin_for_axis(cross_axis, available_inner_width),
                        );
                    }
                    if resolve_child_alignment(self.tree, node, child) == Align::Baseline {
                        let ascent = crate::algorithm::calculate_baseline(self.tree, child)
                            + child_ref.style().compute_flex_start_margin(
                                FlexDirection::Column,
                                direction,
                                available_inner_width,
                            );
                        let descent = child_ref.layout().measured_dimension(Dimension::Height)
                            + child_ref.style().compute_margin_for_axis(
                                FlexDirection::Column,
                                available_inner_width,
                            )
                            - ascent;
                        max_ascent_for_current_line =
                            max_or_defined(max_ascent_for_current_line, ascent);
                        max_descent_for_current_line =
                            max_or_defined(max_descent_for_current_line, descent);
                        line_height = max_or_defined(
                            line_height,
                            max_ascent_for_current_line + max_descent_for_current_line,
                        );
                    }
                }
                iterator += 1;
            }
            start_index = iterator;
            current_lead += if line != 0 { cross_axis_gap } else { 0.0 };
            line_height += extra_space_per_line;

            for child in children[start_iterator..start_index].iter().copied() {
                let Some(child_ref) = self.tree.node(child) else {
                    continue;
                };
                if child_ref.style().display() == Display::None
                    || child_ref.style().position_type() == PositionType::Absolute
                {
                    continue;
                }
                let align = resolve_child_alignment(self.tree, node, child);
                let position = match align {
                    Align::Start | Align::End => continue,
                    Align::FlexStart => {
                        current_lead
                            + child_ref.style().compute_flex_start_position(
                                cross_axis,
                                direction,
                                available_inner_width,
                            )
                    }
                    Align::FlexEnd => {
                        current_lead + line_height
                            - child_ref.style().compute_flex_end_margin(
                                cross_axis,
                                direction,
                                available_inner_width,
                            )
                            - child_ref
                                .layout()
                                .measured_dimension(crate::enums::dimension_for(cross_axis))
                    }
                    Align::Center => {
                        let child_height = child_ref
                            .layout()
                            .measured_dimension(crate::enums::dimension_for(cross_axis));
                        current_lead + (line_height - child_height) / 2.0
                    }
                    Align::Stretch => {
                        let position = current_lead
                            + child_ref.style().compute_flex_start_margin(
                                cross_axis,
                                direction,
                                available_inner_width,
                            );
                        if !child_ref.has_definite_length(
                            crate::enums::dimension_for(cross_axis),
                            available_inner_cross_dim,
                        ) {
                            let child_width = if is_main_axis_row {
                                child_ref.layout().measured_dimension(Dimension::Width)
                                    + child_ref
                                        .style()
                                        .compute_margin_for_axis(main_axis, available_inner_width)
                            } else {
                                lead_per_line + line_height
                            };
                            let child_height = if !is_main_axis_row {
                                child_ref.layout().measured_dimension(Dimension::Height)
                                    + child_ref
                                        .style()
                                        .compute_margin_for_axis(cross_axis, available_inner_width)
                            } else {
                                lead_per_line + line_height
                            };
                            if !(crate::numeric::inexact_equals(
                                child_width,
                                child_ref.layout().measured_dimension(Dimension::Width),
                            ) && crate::numeric::inexact_equals(
                                child_height,
                                child_ref.layout().measured_dimension(Dimension::Height),
                            )) {
                                self.calculate_layout_internal(
                                    child,
                                    child_width,
                                    child_height,
                                    direction,
                                    SizingMode::StretchFit,
                                    SizingMode::StretchFit,
                                    available_inner_width,
                                    available_inner_height,
                                    true,
                                    depth,
                                    generation_count,
                                );
                            }
                        }
                        position
                    }
                    Align::Baseline => {
                        let position = current_lead + max_ascent_for_current_line
                            - crate::algorithm::calculate_baseline(self.tree, child)
                            + child_ref.style().compute_flex_start_position(
                                FlexDirection::Column,
                                direction,
                                available_inner_cross_dim,
                            );
                        if let Some(child_ref) = self.tree.node_mut(child) {
                            child_ref.set_layout_position(position, PhysicalEdge::Top);
                        }
                        continue;
                    }
                    Align::Auto | Align::SpaceBetween | Align::SpaceAround | Align::SpaceEvenly => {
                        continue;
                    }
                };
                if let Some(child_ref) = self.tree.node_mut(child) {
                    child_ref
                        .set_layout_position(position, crate::enums::flex_start_edge(cross_axis));
                }
            }
            current_lead = current_lead + lead_per_line + line_height;
        }
    }

    /// `calculateLayoutInternal` (`CalculateLayout.cpp:2184`): the cache wrapper.
    #[allow(clippy::too_many_arguments)]
    pub fn calculate_layout_internal(
        &mut self,
        node: NodeId,
        available_width: f32,
        available_height: f32,
        owner_direction: Direction,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        owner_width: f32,
        owner_height: f32,
        perform_layout: bool,
        depth_in: u32,
        generation_count: u32,
    ) -> bool {
        let depth = depth_in + 1;
        let config_version = self.tree.config().version();
        let Some(node_ref) = self.tree.node(node) else {
            return false;
        };
        let need_to_visit_node = (node_ref.is_dirty()
            && node_ref.layout().generation_count != generation_count)
            || node_ref.layout().config_version != config_version
            || node_ref.layout().last_owner_direction != owner_direction;

        if need_to_visit_node && let Some(node_ref) = self.tree.node_mut(node) {
            let layout = node_ref.layout_mut();
            layout.next_cached_measurements_index = 0;
            layout.cached_layout.available_width = -1.0;
            layout.cached_layout.available_height = -1.0;
            layout.cached_layout.width_sizing_mode = SizingMode::MaxContent;
            layout.cached_layout.height_sizing_mode = SizingMode::MaxContent;
            layout.cached_layout.computed_width = -1.0;
            layout.cached_layout.computed_height = -1.0;
        }

        let node_ref = self.tree.node(node);
        let Some(node_ref) = node_ref else {
            return false;
        };
        let has_measure_func = node_ref.has_measure_func();
        let mut cached_results: Option<crate::node::CachedMeasurement> = None;
        if has_measure_func {
            let margin_axis_row = node_ref
                .style()
                .compute_margin_for_axis(FlexDirection::Row, owner_width);
            let margin_axis_column = node_ref
                .style()
                .compute_margin_for_axis(FlexDirection::Column, owner_width);
            let layout = node_ref.layout();
            let config = self.tree.config();
            if crate::measure::can_use_cached_measurement(
                width_sizing_mode,
                available_width,
                height_sizing_mode,
                available_height,
                layout.cached_layout.width_sizing_mode,
                layout.cached_layout.available_width,
                layout.cached_layout.height_sizing_mode,
                layout.cached_layout.available_height,
                layout.cached_layout.computed_width,
                layout.cached_layout.computed_height,
                margin_axis_row,
                margin_axis_column,
                config,
            ) {
                cached_results = Some(layout.cached_layout);
            } else {
                for i in 0..layout.next_cached_measurements_index {
                    let entry = layout.cached_measurements[i];
                    if crate::measure::can_use_cached_measurement(
                        width_sizing_mode,
                        available_width,
                        height_sizing_mode,
                        available_height,
                        entry.width_sizing_mode,
                        entry.available_width,
                        entry.height_sizing_mode,
                        entry.available_height,
                        entry.computed_width,
                        entry.computed_height,
                        margin_axis_row,
                        margin_axis_column,
                        config,
                    ) {
                        cached_results = Some(entry);
                        break;
                    }
                }
            }
        } else if perform_layout {
            let layout = node_ref.layout();
            if crate::numeric::inexact_equals(layout.cached_layout.available_width, available_width)
                && crate::numeric::inexact_equals(
                    layout.cached_layout.available_height,
                    available_height,
                )
                && layout.cached_layout.width_sizing_mode == width_sizing_mode
                && layout.cached_layout.height_sizing_mode == height_sizing_mode
            {
                cached_results = Some(layout.cached_layout);
            }
        } else {
            let layout = node_ref.layout();
            for i in 0..layout.next_cached_measurements_index {
                let entry = layout.cached_measurements[i];
                if crate::numeric::inexact_equals(entry.available_width, available_width)
                    && crate::numeric::inexact_equals(entry.available_height, available_height)
                    && entry.width_sizing_mode == width_sizing_mode
                    && entry.height_sizing_mode == height_sizing_mode
                {
                    cached_results = Some(entry);
                    break;
                }
            }
        }

        if !need_to_visit_node && let Some(cached) = cached_results {
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref.set_layout_measured_dimension(cached.computed_width, Dimension::Width);
                node_ref.set_layout_measured_dimension(cached.computed_height, Dimension::Height);
            }
            if perform_layout {
                self.counts.cached_layouts += 1;
            } else {
                self.counts.cached_measures += 1;
            }
        } else {
            self.calculate_layout_impl(
                node,
                available_width,
                available_height,
                owner_direction,
                width_sizing_mode,
                height_sizing_mode,
                owner_width,
                owner_height,
                perform_layout,
                depth,
                generation_count,
            );
            if let Some(node_ref) = self.tree.node_mut(node) {
                let layout = node_ref.layout_mut();
                layout.last_owner_direction = owner_direction;
                layout.config_version = config_version;
            }
            if cached_results.is_none() {
                let next_index = self
                    .tree
                    .node(node)
                    .map(|n| n.layout().next_cached_measurements_index)
                    .unwrap_or(0);
                self.counts.max_measure_cache =
                    self.counts.max_measure_cache.max((next_index + 1) as u32);
                if next_index == crate::node::LayoutResults::MAX_CACHED_MEASUREMENTS
                    && let Some(node_ref) = self.tree.node_mut(node)
                {
                    node_ref.layout_mut().next_cached_measurements_index = 0;
                }
                let measured_width = self
                    .tree
                    .node(node)
                    .map(|n| n.layout().measured_dimension(Dimension::Width))
                    .unwrap_or(f32::NAN);
                let measured_height = self
                    .tree
                    .node(node)
                    .map(|n| n.layout().measured_dimension(Dimension::Height))
                    .unwrap_or(f32::NAN);
                if let Some(node_ref) = self.tree.node_mut(node) {
                    if perform_layout {
                        let entry = &mut node_ref.layout_mut().cached_layout;
                        entry.available_width = available_width;
                        entry.available_height = available_height;
                        entry.width_sizing_mode = width_sizing_mode;
                        entry.height_sizing_mode = height_sizing_mode;
                        entry.computed_width = measured_width;
                        entry.computed_height = measured_height;
                    } else {
                        let index = node_ref.layout().next_cached_measurements_index;
                        node_ref.layout_mut().next_cached_measurements_index = index + 1;
                        let entry = &mut node_ref.layout_mut().cached_measurements[index];
                        entry.available_width = available_width;
                        entry.available_height = available_height;
                        entry.width_sizing_mode = width_sizing_mode;
                        entry.height_sizing_mode = height_sizing_mode;
                        entry.computed_width = measured_width;
                        entry.computed_height = measured_height;
                    }
                }
            }
        }

        if perform_layout {
            let width = self
                .tree
                .node(node)
                .map(|n| n.layout().measured_dimension(Dimension::Width))
                .unwrap_or(f32::NAN);
            let height = self
                .tree
                .node(node)
                .map(|n| n.layout().measured_dimension(Dimension::Height))
                .unwrap_or(f32::NAN);
            if let Some(node_ref) = self.tree.node_mut(node) {
                node_ref.set_layout_dimension(width, Dimension::Width);
                node_ref.set_layout_dimension(height, Dimension::Height);
                node_ref.set_has_new_layout(true);
                node_ref.set_dirty(false);
            }
        }
        if let Some(node_ref) = self.tree.node_mut(node) {
            node_ref.layout_mut().generation_count = generation_count;
        }
        need_to_visit_node || cached_results.is_none()
    }
}

/// `calculateLayout` (`CalculateLayout.cpp:2393`): the entry point.
pub fn calculate_layout(
    tree: &mut Tree<'_>,
    node: NodeId,
    owner_width: f32,
    owner_height: f32,
    owner_direction: Direction,
) -> LayoutCounts {
    let generation = tree.bump_generation();
    if let Some(node_ref) = tree.node_mut(node) {
        node_ref.process_dimensions();
    }
    let direction = tree
        .node(node)
        .map(|n| n.resolve_direction(owner_direction))
        .unwrap_or(Direction::Ltr);
    let definite_width = tree
        .node(node)
        .is_some_and(|n| n.has_definite_length(Dimension::Width, owner_width));
    let margin_row = tree
        .node(node)
        .map(|n| {
            n.style()
                .compute_margin_for_axis(FlexDirection::Row, owner_width)
        })
        .unwrap_or_default();
    let margin_column = tree
        .node(node)
        .map(|n| {
            n.style()
                .compute_margin_for_axis(FlexDirection::Column, owner_width)
        })
        .unwrap_or_default();
    let (width, width_sizing_mode) = if definite_width {
        let resolved = tree
            .node(node)
            .and_then(|n| {
                n.get_resolved_dimension(direction, Dimension::Width, owner_width, owner_width)
                    .is_defined()
                    .then(|| {
                        n.get_resolved_dimension(
                            direction,
                            Dimension::Width,
                            owner_width,
                            owner_width,
                        )
                        .unwrap()
                    })
            })
            .unwrap_or(f32::NAN)
            + margin_row;
        (resolved, SizingMode::StretchFit)
    } else if let Some(max) = tree.node(node).and_then(|n| {
        n.style()
            .resolved_max_dimension(direction, Dimension::Width, owner_width, owner_width)
            .is_defined()
            .then(|| {
                n.style()
                    .resolved_max_dimension(direction, Dimension::Width, owner_width, owner_width)
                    .unwrap()
            })
    }) {
        (max, SizingMode::FitContent)
    } else {
        (
            owner_width,
            if is_undefined(owner_width) {
                SizingMode::MaxContent
            } else {
                SizingMode::StretchFit
            },
        )
    };

    let definite_height = tree
        .node(node)
        .is_some_and(|n| n.has_definite_length(Dimension::Height, owner_height));
    let (height, height_sizing_mode) = if definite_height {
        let resolved = tree
            .node(node)
            .and_then(|n| {
                n.get_resolved_dimension(direction, Dimension::Height, owner_height, owner_width)
                    .is_defined()
                    .then(|| {
                        n.get_resolved_dimension(
                            direction,
                            Dimension::Height,
                            owner_height,
                            owner_width,
                        )
                        .unwrap()
                    })
            })
            .unwrap_or(f32::NAN)
            + margin_column;
        (resolved, SizingMode::StretchFit)
    } else if let Some(max) = tree.node(node).and_then(|n| {
        n.style()
            .resolved_max_dimension(direction, Dimension::Height, owner_height, owner_width)
            .is_defined()
            .then(|| {
                n.style()
                    .resolved_max_dimension(direction, Dimension::Height, owner_height, owner_width)
                    .unwrap()
            })
    }) {
        (max, SizingMode::FitContent)
    } else {
        (
            owner_height,
            if is_undefined(owner_height) {
                SizingMode::MaxContent
            } else {
                SizingMode::StretchFit
            },
        )
    };

    let mut ctx = Ctx {
        tree,
        counts: LayoutCounts::default(),
        generation,
    };
    let performed = ctx.calculate_layout_internal(
        node,
        width,
        height,
        owner_direction,
        width_sizing_mode,
        height_sizing_mode,
        owner_width,
        owner_height,
        true,
        0,
        generation,
    );
    if performed {
        let layout_direction = ctx
            .tree
            .node(node)
            .map(|n| n.layout().direction())
            .unwrap_or(owner_direction);
        set_node_position(ctx.tree, node, layout_direction, owner_width, owner_height);
        crate::pixel_grid::round_layout_results_to_pixel_grid(ctx.tree, node, 0.0, 0.0);
    }
    ctx.counts
}

/// `calculateAvailableInnerDimension` as a free function, for `GridLayout.cpp`.
#[allow(clippy::too_many_arguments)]
pub fn calculate_available_inner_dimension(
    tree: &Tree<'_>,
    node: NodeId,
    direction: Direction,
    dimension: Dimension,
    available_dim: f32,
    padding_and_border: f32,
    owner_dim: f32,
    owner_width: f32,
) -> f32 {
    let mut available_inner_dim = available_dim - padding_and_border;
    if is_defined(available_inner_dim) {
        let Some(node_ref) = tree.node(node) else {
            return available_inner_dim;
        };
        let min_dimension_optional =
            node_ref
                .style()
                .resolved_min_dimension(direction, dimension, owner_dim, owner_width);
        let min_inner_dim = if min_dimension_optional.is_undefined() {
            0.0
        } else {
            min_dimension_optional.unwrap() - padding_and_border
        };
        let max_dimension_optional =
            node_ref
                .style()
                .resolved_max_dimension(direction, dimension, owner_dim, owner_width);
        let max_inner_dim = if max_dimension_optional.is_undefined() {
            f32::MAX
        } else {
            max_dimension_optional.unwrap() - padding_and_border
        };
        available_inner_dim = max_or_defined(
            min_or_defined(available_inner_dim, max_inner_dim),
            min_inner_dim,
        );
    }
    available_inner_dim
}

/// `zeroOutLayoutRecursively` as a free function, for `GridLayout.cpp`.
pub fn zero_out_layout_recursively(tree: &mut Tree<'_>, node: NodeId) {
    if let Some(node_ref) = tree.node_mut(node) {
        *node_ref.layout_mut() = crate::node::LayoutResults::default();
        node_ref.set_layout_dimension(0.0, Dimension::Width);
        node_ref.set_layout_dimension(0.0, Dimension::Height);
        node_ref.set_has_new_layout(true);
    }
    let child_count = tree.children(node).map_or(0, <[NodeId]>::len);
    for index in 0..child_count {
        let Some(child) = tree.children(node).and_then(|c| c.get(index)).copied() else {
            break;
        };
        zero_out_layout_recursively(tree, child);
    }
}

/// `calculateLayoutInternal` as a free function, for `GridLayout.cpp`. The counters are local to
/// the call; they feed events in the C++, never layout output.
#[allow(clippy::too_many_arguments)]
pub fn calculate_layout_internal(
    tree: &mut Tree<'_>,
    node: NodeId,
    available_width: f32,
    available_height: f32,
    owner_direction: Direction,
    width_sizing_mode: SizingMode,
    height_sizing_mode: SizingMode,
    owner_width: f32,
    owner_height: f32,
    perform_layout: bool,
    depth: u32,
    generation_count: u32,
) -> bool {
    let mut ctx = Ctx {
        tree,
        counts: LayoutCounts::default(),
        generation: generation_count,
    };
    ctx.calculate_layout_internal(
        node,
        available_width,
        available_height,
        owner_direction,
        width_sizing_mode,
        height_sizing_mode,
        owner_width,
        owner_height,
        perform_layout,
        depth,
        generation_count,
    )
}

pub use crate::algorithm::get_position_of_opposite_edge;
