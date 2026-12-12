//! `yoga/algorithm/FlexLine.cpp` and the line helpers of `CalculateLayout.cpp`:
//! `calculateFlexLine` (`:1395`), `resolveFlexibleLength` / `distributeFreeSpaceFirstPass` /
//! `distributeFreeSpaceSecondPass` (`:610-930`) and `justifyMainAxis` (`:1013-1180`) of the
//! OpenPencil fork (grid branch `d96884e`).

use crate::algorithm::calculate::{Ctx, constrain_max_size_for_mode};
use crate::algorithm::{
    FlexLine, FlexLineRunningLayout, bound_axis, bound_axis_within_min_and_max, calculate_baseline,
    fallback_alignment_justify, is_baseline_layout, resolve_child_alignment,
};
use crate::enums::{
    Align, Dimension, Direction, Display, FlexDirection, Justify, PositionType, SizingMode, Wrap,
};
use crate::node::{NodeId, Tree};
use crate::numeric::{is_defined, max_or_defined};

/// `calculateFlexLine` (`FlexLine.cpp`). `start_of_line` is the C++ iterator; the function leaves
/// it at the first child of the next line.
#[allow(clippy::too_many_arguments)]
pub fn calculate_flex_line(
    tree: &Tree<'_>,
    node: NodeId,
    owner_direction: Direction,
    owner_width: f32,
    main_axis_owner_size: f32,
    available_inner_width: f32,
    available_inner_main_dim: f32,
    children: &[NodeId],
    start_of_line: &mut usize,
    line_count: usize,
) -> FlexLine {
    let mut items_in_flow = Vec::new();
    let mut size_consumed = 0.0;
    let mut total_flex_grow_factors = 0.0;
    let mut total_flex_shrink_scaled_factors = 0.0;
    let mut number_of_auto_margins = 0usize;
    let mut first_element_in_line: Option<NodeId> = None;
    let mut size_consumed_including_min_constraint = 0.0;

    let Some(node_ref) = tree.node(node) else {
        return FlexLine::default();
    };
    let direction = node_ref.resolve_direction(owner_direction);
    let main_axis = crate::enums::resolve_direction(node_ref.style().flex_direction(), direction);
    let is_node_flex_wrap = node_ref.style().flex_wrap() != Wrap::NoWrap;
    let gap = node_ref
        .style()
        .compute_gap_for_axis(main_axis, available_inner_main_dim);

    while *start_of_line < children.len() {
        let child = children[*start_of_line];
        let Some(child_ref) = tree.node(child) else {
            *start_of_line += 1;
            continue;
        };
        if child_ref.style().display() == Display::None
            || child_ref.style().position_type() == PositionType::Absolute
        {
            *start_of_line += 1;
            continue;
        }
        if first_element_in_line.is_none() {
            first_element_in_line = Some(child);
        }
        if child_ref
            .style()
            .flex_start_margin_is_auto(main_axis, owner_direction)
        {
            number_of_auto_margins += 1;
        }
        if child_ref
            .style()
            .flex_end_margin_is_auto(main_axis, owner_direction)
        {
            number_of_auto_margins += 1;
        }

        let child_margin_main_axis = child_ref
            .style()
            .compute_margin_for_axis(main_axis, available_inner_width);
        let child_leading_gap_main_axis = if first_element_in_line == Some(child) {
            0.0
        } else {
            gap
        };
        let flex_basis_with_min_and_max_constraints = bound_axis_within_min_and_max(
            tree,
            child,
            direction,
            main_axis,
            child_ref.layout().computed_flex_basis,
            main_axis_owner_size,
            owner_width,
        )
        .unwrap();

        if size_consumed_including_min_constraint
            + flex_basis_with_min_and_max_constraints
            + child_margin_main_axis
            + child_leading_gap_main_axis
            > available_inner_main_dim
            && is_node_flex_wrap
            && !items_in_flow.is_empty()
        {
            break;
        }

        size_consumed_including_min_constraint += flex_basis_with_min_and_max_constraints
            + child_margin_main_axis
            + child_leading_gap_main_axis;
        size_consumed += flex_basis_with_min_and_max_constraints
            + child_margin_main_axis
            + child_leading_gap_main_axis;

        if child_ref.is_node_flexible(tree.config()) {
            total_flex_grow_factors += child_ref.resolve_flex_grow(tree.config());
            total_flex_shrink_scaled_factors += -child_ref.resolve_flex_shrink(tree.config())
                * child_ref.layout().computed_flex_basis.unwrap();
        }
        items_in_flow.push(child);
        *start_of_line += 1;
    }

    let _ = line_count;

    if total_flex_grow_factors > 0.0 && total_flex_grow_factors < 1.0 {
        total_flex_grow_factors = 1.0;
    }
    if total_flex_shrink_scaled_factors > 0.0 && total_flex_shrink_scaled_factors < 1.0 {
        total_flex_shrink_scaled_factors = 1.0;
    }

    FlexLine {
        items_in_flow,
        size_consumed,
        number_of_auto_margins,
        layout: FlexLineRunningLayout {
            total_flex_grow_factors,
            total_flex_shrink_scaled_factors,
            ..FlexLineRunningLayout::default()
        },
    }
}

/// `resolveFlexibleLength` (`CalculateLayout.cpp:940`).
#[allow(clippy::too_many_arguments)]
pub fn resolve_flexible_length(
    ctx: &mut Ctx<'_, '_>,
    node: NodeId,
    flex_line: &mut FlexLine,
    main_axis: FlexDirection,
    cross_axis: FlexDirection,
    direction: Direction,
    owner_width: f32,
    main_axis_owner_size: f32,
    available_inner_main_dim: f32,
    available_inner_cross_dim: f32,
    available_inner_width: f32,
    available_inner_height: f32,
    main_axis_overflows: bool,
    sizing_mode_cross_dim: SizingMode,
    perform_layout: bool,
    depth: u32,
    generation_count: u32,
) {
    let original_free_space = flex_line.layout.remaining_free_space;
    distribute_free_space_first_pass(
        ctx.tree,
        flex_line,
        direction,
        main_axis,
        owner_width,
        main_axis_owner_size,
        available_inner_main_dim,
        available_inner_width,
    );
    let distributed_free_space = distribute_free_space_second_pass(
        ctx,
        node,
        flex_line,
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
    flex_line.layout.remaining_free_space = original_free_space - distributed_free_space;
}

/// `distributeFreeSpaceFirstPass` (`CalculateLayout.cpp:827`).
#[allow(clippy::too_many_arguments)]
pub fn distribute_free_space_first_pass(
    tree: &Tree<'_>,
    flex_line: &mut FlexLine,
    direction: Direction,
    main_axis: FlexDirection,
    owner_width: f32,
    main_axis_owner_size: f32,
    available_inner_main_dim: f32,
    available_inner_width: f32,
) {
    let mut delta_free_space = 0.0;
    for line_index in 0..flex_line.items_in_flow.len() {
        let current_line_child = flex_line.items_in_flow[line_index];
        let Some(child) = tree.node(current_line_child) else {
            continue;
        };
        let child_flex_basis = bound_axis_within_min_and_max(
            tree,
            current_line_child,
            direction,
            main_axis,
            child.layout().computed_flex_basis,
            main_axis_owner_size,
            owner_width,
        )
        .unwrap();

        if flex_line.layout.remaining_free_space < 0.0 {
            let flex_shrink_scaled_factor =
                -child.resolve_flex_shrink(tree.config()) * child_flex_basis;
            if is_defined(flex_shrink_scaled_factor) && flex_shrink_scaled_factor != 0.0 {
                let base_main_size = child_flex_basis
                    + flex_line.layout.remaining_free_space
                        / flex_line.layout.total_flex_shrink_scaled_factors
                        * flex_shrink_scaled_factor;
                let bound_main_size = bound_axis(
                    tree,
                    current_line_child,
                    main_axis,
                    direction,
                    base_main_size,
                    available_inner_main_dim,
                    available_inner_width,
                );
                if is_defined(base_main_size)
                    && is_defined(bound_main_size)
                    && base_main_size != bound_main_size
                {
                    delta_free_space += bound_main_size - child_flex_basis;
                    flex_line.layout.total_flex_shrink_scaled_factors -= -child
                        .resolve_flex_shrink(tree.config())
                        * child.layout().computed_flex_basis.unwrap();
                }
            }
        } else if is_defined(flex_line.layout.remaining_free_space)
            && flex_line.layout.remaining_free_space > 0.0
        {
            let flex_grow_factor = child.resolve_flex_grow(tree.config());
            if is_defined(flex_grow_factor) && flex_grow_factor != 0.0 {
                let base_main_size = child_flex_basis
                    + flex_line.layout.remaining_free_space
                        / flex_line.layout.total_flex_grow_factors
                        * flex_grow_factor;
                let bound_main_size = bound_axis(
                    tree,
                    current_line_child,
                    main_axis,
                    direction,
                    base_main_size,
                    available_inner_main_dim,
                    available_inner_width,
                );
                if is_defined(base_main_size)
                    && is_defined(bound_main_size)
                    && base_main_size != bound_main_size
                {
                    delta_free_space += bound_main_size - child_flex_basis;
                    flex_line.layout.total_flex_grow_factors -= flex_grow_factor;
                }
            }
        }
    }
    flex_line.layout.remaining_free_space -= delta_free_space;
}

/// `distributeFreeSpaceSecondPass` (`CalculateLayout.cpp:610`).
#[allow(clippy::too_many_arguments)]
pub fn distribute_free_space_second_pass(
    ctx: &mut Ctx<'_, '_>,
    node: NodeId,
    flex_line: &mut FlexLine,
    main_axis: FlexDirection,
    cross_axis: FlexDirection,
    direction: Direction,
    owner_width: f32,
    main_axis_owner_size: f32,
    available_inner_main_dim: f32,
    available_inner_cross_dim: f32,
    available_inner_width: f32,
    available_inner_height: f32,
    main_axis_overflows: bool,
    sizing_mode_cross_dim: SizingMode,
    perform_layout: bool,
    depth: u32,
    generation_count: u32,
) -> f32 {
    let mut delta_free_space = 0.0;
    let is_main_axis_row = crate::enums::is_row(main_axis);
    let is_node_flex_wrap = ctx
        .tree
        .node(node)
        .is_some_and(|n| n.style().flex_wrap() != Wrap::NoWrap);
    let node_direction = ctx
        .tree
        .node(node)
        .map(|n| n.layout().direction())
        .unwrap_or(direction);

    for line_index in 0..flex_line.items_in_flow.len() {
        let current_line_child = flex_line.items_in_flow[line_index];
        let Some(child) = ctx.tree.node(current_line_child) else {
            continue;
        };
        let child_flex_basis = bound_axis_within_min_and_max(
            ctx.tree,
            current_line_child,
            direction,
            main_axis,
            child.layout().computed_flex_basis,
            main_axis_owner_size,
            owner_width,
        )
        .unwrap();
        let mut updated_main_size = child_flex_basis;

        if is_defined(flex_line.layout.remaining_free_space)
            && flex_line.layout.remaining_free_space < 0.0
        {
            let flex_shrink_scaled_factor =
                -child.resolve_flex_shrink(ctx.tree.config()) * child_flex_basis;
            if flex_shrink_scaled_factor != 0.0 {
                let child_size = if is_defined(flex_line.layout.total_flex_shrink_scaled_factors)
                    && flex_line.layout.total_flex_shrink_scaled_factors == 0.0
                {
                    child_flex_basis + flex_shrink_scaled_factor
                } else {
                    child_flex_basis
                        + flex_line.layout.remaining_free_space
                            / flex_line.layout.total_flex_shrink_scaled_factors
                            * flex_shrink_scaled_factor
                };
                updated_main_size = bound_axis(
                    ctx.tree,
                    current_line_child,
                    main_axis,
                    direction,
                    child_size,
                    available_inner_main_dim,
                    available_inner_width,
                );
            }
        } else if is_defined(flex_line.layout.remaining_free_space)
            && flex_line.layout.remaining_free_space > 0.0
        {
            let flex_grow_factor = child.resolve_flex_grow(ctx.tree.config());
            if !flex_grow_factor.is_nan() && flex_grow_factor != 0.0 {
                updated_main_size = bound_axis(
                    ctx.tree,
                    current_line_child,
                    main_axis,
                    direction,
                    child_flex_basis
                        + flex_line.layout.remaining_free_space
                            / flex_line.layout.total_flex_grow_factors
                            * flex_grow_factor,
                    available_inner_main_dim,
                    available_inner_width,
                );
            }
        }
        delta_free_space += updated_main_size - child_flex_basis;

        let (margin_main, margin_cross, child_aspect_ratio, start_auto_cross, end_auto_cross) = {
            let Some(child_style) = ctx.tree.style(current_line_child) else {
                continue;
            };
            (
                child_style.compute_margin_for_axis(main_axis, available_inner_width),
                child_style.compute_margin_for_axis(cross_axis, available_inner_width),
                child_style.aspect_ratio(),
                child_style.flex_start_margin_is_auto(cross_axis, direction),
                child_style.flex_end_margin_is_auto(cross_axis, direction),
            )
        };
        let child_main_size = updated_main_size + margin_main;
        let mut child_cross_size;
        let child_cross_sizing_mode;
        let child_main_sizing_mode = SizingMode::StretchFit;
        if child_aspect_ratio.is_defined() {
            child_cross_size = if is_main_axis_row {
                (child_main_size - margin_main) / child_aspect_ratio.unwrap()
            } else {
                (child_main_size - margin_main) * child_aspect_ratio.unwrap()
            };
            child_cross_sizing_mode = SizingMode::StretchFit;
            child_cross_size += margin_cross;
        } else if !available_inner_cross_dim.is_nan()
            && !ctx.tree.node(current_line_child).is_some_and(|n| {
                n.has_definite_length(
                    crate::enums::dimension_for(cross_axis),
                    available_inner_cross_dim,
                )
            })
            && sizing_mode_cross_dim == SizingMode::StretchFit
            && !(is_node_flex_wrap && main_axis_overflows)
            && resolve_child_alignment(ctx.tree, node, current_line_child) == Align::Stretch
            && !start_auto_cross
            && !end_auto_cross
        {
            child_cross_size = available_inner_cross_dim;
            child_cross_sizing_mode = SizingMode::StretchFit;
        } else if !ctx.tree.node(current_line_child).is_some_and(|n| {
            n.has_definite_length(
                crate::enums::dimension_for(cross_axis),
                available_inner_cross_dim,
            )
        }) {
            child_cross_size = available_inner_cross_dim;
            child_cross_sizing_mode = if child_cross_size.is_nan() {
                SizingMode::MaxContent
            } else {
                SizingMode::FitContent
            };
        } else {
            child_cross_size = ctx
                .tree
                .node(current_line_child)
                .and_then(|n| {
                    n.get_resolved_dimension(
                        direction,
                        crate::enums::dimension_for(cross_axis),
                        available_inner_cross_dim,
                        available_inner_width,
                    )
                    .is_defined()
                    .then(|| {
                        n.get_resolved_dimension(
                            direction,
                            crate::enums::dimension_for(cross_axis),
                            available_inner_cross_dim,
                            available_inner_width,
                        )
                        .unwrap()
                    })
                })
                .unwrap_or(f32::NAN)
                + margin_cross;
            let is_loose_percentage_measurement = ctx
                .tree
                .node(current_line_child)
                .map(|n| {
                    n.processed_dimension(crate::enums::dimension_for(cross_axis))
                        .is_percent()
                })
                .unwrap_or(false)
                && sizing_mode_cross_dim != SizingMode::StretchFit;
            child_cross_sizing_mode =
                if child_cross_size.is_nan() || is_loose_percentage_measurement {
                    SizingMode::MaxContent
                } else {
                    SizingMode::StretchFit
                };
        }

        let (mode, size) = constrain_max_size_for_mode(
            ctx.tree,
            current_line_child,
            direction,
            main_axis,
            available_inner_main_dim,
            available_inner_width,
            child_main_sizing_mode,
            child_main_size,
        );
        let child_main_sizing_mode = mode;
        let child_main_size = size;
        let (mode, size) = constrain_max_size_for_mode(
            ctx.tree,
            current_line_child,
            direction,
            cross_axis,
            available_inner_cross_dim,
            available_inner_width,
            child_cross_sizing_mode,
            child_cross_size,
        );
        let child_cross_sizing_mode = mode;
        let child_cross_size = size;

        let requires_stretch_layout =
            !ctx.tree.node(current_line_child).is_some_and(|n| {
                n.has_definite_length(
                    crate::enums::dimension_for(cross_axis),
                    available_inner_cross_dim,
                )
            }) && resolve_child_alignment(ctx.tree, node, current_line_child) == Align::Stretch
                && !start_auto_cross
                && !end_auto_cross;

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
        let child_width_sizing_mode = if is_main_axis_row {
            child_main_sizing_mode
        } else {
            child_cross_sizing_mode
        };
        let child_height_sizing_mode = if !is_main_axis_row {
            child_main_sizing_mode
        } else {
            child_cross_sizing_mode
        };

        let is_layout_pass = perform_layout && !requires_stretch_layout;
        ctx.calculate_layout_internal(
            current_line_child,
            child_width,
            child_height,
            node_direction,
            child_width_sizing_mode,
            child_height_sizing_mode,
            available_inner_width,
            available_inner_height,
            is_layout_pass,
            depth,
            generation_count,
        );
        let child_had_overflow = ctx
            .tree
            .node(current_line_child)
            .map(|n| n.layout().had_overflow())
            .unwrap_or(false);
        if let Some(node_ref) = ctx.tree.node_mut(node) {
            let had_overflow = node_ref.layout().had_overflow() || child_had_overflow;
            node_ref.set_layout_had_overflow(had_overflow);
        }
    }
    delta_free_space
}

/// `justifyMainAxis` (`CalculateLayout.cpp:1013`).
#[allow(clippy::too_many_arguments)]
pub fn justify_main_axis(
    ctx: &mut Ctx<'_, '_>,
    node: NodeId,
    flex_line: &mut FlexLine,
    main_axis: FlexDirection,
    cross_axis: FlexDirection,
    direction: Direction,
    sizing_mode_main_dim: SizingMode,
    sizing_mode_cross_dim: SizingMode,
    main_axis_owner_size: f32,
    owner_width: f32,
    available_inner_main_dim: f32,
    available_inner_cross_dim: f32,
    available_inner_width: f32,
    perform_layout: bool,
) {
    let (
        leading_padding_and_border_main,
        trailing_padding_and_border_main,
        gap,
        min_defined,
        resolved_min,
    ) = {
        let Some(style) = ctx.tree.style(node) else {
            return;
        };
        (
            style.compute_flex_start_padding_and_border(main_axis, direction, owner_width),
            style.compute_flex_end_padding_and_border(main_axis, direction, owner_width),
            style.compute_gap_for_axis(main_axis, available_inner_main_dim),
            style
                .min_dimension(crate::enums::dimension_for(main_axis))
                .is_defined(),
            style.resolved_min_dimension(
                direction,
                crate::enums::dimension_for(main_axis),
                main_axis_owner_size,
                owner_width,
            ),
        )
    };

    if sizing_mode_main_dim == SizingMode::FitContent && flex_line.layout.remaining_free_space > 0.0
    {
        if min_defined && resolved_min.is_defined() {
            let min_available_main_dim = resolved_min.unwrap()
                - leading_padding_and_border_main
                - trailing_padding_and_border_main;
            let occupied_space_by_child_nodes =
                available_inner_main_dim - flex_line.layout.remaining_free_space;
            flex_line.layout.remaining_free_space =
                max_or_defined(0.0, min_available_main_dim - occupied_space_by_child_nodes);
        } else {
            flex_line.layout.remaining_free_space = 0.0;
        }
    }

    let mut leading_main_dim = 0.0;
    let mut between_main_dim = gap;
    let justify_content_raw = ctx
        .tree
        .style(node)
        .map(crate::style::Style::justify_content)
        .unwrap_or_default();
    let justify_content = if flex_line.layout.remaining_free_space >= 0.0 {
        justify_content_raw
    } else {
        fallback_alignment_justify(justify_content_raw)
    };

    if flex_line.number_of_auto_margins == 0 {
        match justify_content {
            Justify::Start | Justify::End | Justify::Auto => {}
            Justify::Stretch => {}
            Justify::Center => leading_main_dim = flex_line.layout.remaining_free_space / 2.0,
            Justify::FlexEnd => leading_main_dim = flex_line.layout.remaining_free_space,
            Justify::SpaceBetween => {
                if flex_line.items_in_flow.len() > 1 {
                    between_main_dim += flex_line.layout.remaining_free_space
                        / (flex_line.items_in_flow.len() - 1) as f32;
                }
            }
            Justify::SpaceEvenly => {
                leading_main_dim = flex_line.layout.remaining_free_space
                    / (flex_line.items_in_flow.len() + 1) as f32;
                between_main_dim += leading_main_dim;
            }
            Justify::SpaceAround => {
                leading_main_dim = 0.5 * flex_line.layout.remaining_free_space
                    / flex_line.items_in_flow.len() as f32;
                between_main_dim += leading_main_dim * 2.0;
            }
            Justify::FlexStart => {}
        }
    }

    flex_line.layout.main_dim = leading_padding_and_border_main + leading_main_dim;
    flex_line.layout.cross_dim = 0.0;

    let mut max_ascent_for_current_line = 0.0;
    let mut max_descent_for_current_line = 0.0;
    let baseline_layout = is_baseline_layout(ctx.tree, node);
    let items_len = flex_line.items_in_flow.len();
    for index in 0..items_len {
        let child = flex_line.items_in_flow[index];
        let (
            start_auto,
            end_auto,
            margin_main,
            basis,
            position,
            height,
            start_margin_column,
            margin_column,
        ) = {
            let Some(child_ref) = ctx.tree.node(child) else {
                continue;
            };
            let child_style = child_ref.style();
            let child_layout = child_ref.layout();
            let (start_margin_column, margin_column) = if baseline_layout {
                (
                    child_style.compute_flex_start_margin(
                        FlexDirection::Column,
                        direction,
                        available_inner_width,
                    ),
                    child_style
                        .compute_margin_for_axis(FlexDirection::Column, available_inner_width),
                )
            } else {
                (0.0, 0.0)
            };
            (
                child_style.flex_start_margin_is_auto(main_axis, direction),
                child_style.flex_end_margin_is_auto(main_axis, direction),
                child_style.compute_margin_for_axis(main_axis, available_inner_width),
                child_layout.computed_flex_basis,
                child_layout.position(crate::enums::flex_start_edge(main_axis)),
                child_layout.measured_dimension(Dimension::Height),
                start_margin_column,
                margin_column,
            )
        };
        if start_auto && flex_line.layout.remaining_free_space > 0.0 {
            flex_line.layout.main_dim +=
                flex_line.layout.remaining_free_space / flex_line.number_of_auto_margins as f32;
        }
        if perform_layout {
            let new_position = position + flex_line.layout.main_dim;
            if let Some(child_ref) = ctx.tree.node_mut(child) {
                child_ref
                    .set_layout_position(new_position, crate::enums::flex_start_edge(main_axis));
            }
        }
        if index + 1 != items_len {
            flex_line.layout.main_dim += between_main_dim;
        }
        if end_auto && flex_line.layout.remaining_free_space > 0.0 {
            flex_line.layout.main_dim +=
                flex_line.layout.remaining_free_space / flex_line.number_of_auto_margins as f32;
        }
        let can_skip_flex = !perform_layout && sizing_mode_cross_dim == SizingMode::StretchFit;
        if can_skip_flex {
            flex_line.layout.main_dim += margin_main + basis.unwrap();
            flex_line.layout.cross_dim = available_inner_cross_dim;
        } else {
            let dimension_with_margin = ctx
                .tree
                .node(child)
                .map(|n| n.dimension_with_margin(main_axis, available_inner_width))
                .unwrap_or(f32::NAN);
            flex_line.layout.main_dim += dimension_with_margin;
            if baseline_layout {
                let ascent = calculate_baseline(ctx.tree, child) + start_margin_column;
                let descent = height + margin_column - ascent;
                max_ascent_for_current_line = max_or_defined(max_ascent_for_current_line, ascent);
                max_descent_for_current_line =
                    max_or_defined(max_descent_for_current_line, descent);
            } else {
                let cross_with_margin = ctx
                    .tree
                    .node(child)
                    .map(|n| n.dimension_with_margin(cross_axis, available_inner_width))
                    .unwrap_or(f32::NAN);
                flex_line.layout.cross_dim =
                    max_or_defined(flex_line.layout.cross_dim, cross_with_margin);
            }
        }
    }
    flex_line.layout.main_dim += trailing_padding_and_border_main;
    if baseline_layout {
        flex_line.layout.cross_dim = max_ascent_for_current_line + max_descent_for_current_line;
    }
}
