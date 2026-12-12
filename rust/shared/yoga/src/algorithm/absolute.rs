//! `yoga/algorithm/AbsoluteLayout.cpp` of the OpenPencil fork (grid branch `d96884e`): absolute
//! children are sized and positioned after their containing block's flex pass.

use crate::algorithm::calculate::Ctx;
use crate::algorithm::{
    bound_axis, get_position_of_opposite_edge, needs_trailing_position, resolve_child_alignment,
    resolve_child_justification, set_child_trailing_position,
};
use crate::config::Errata;
use crate::enums::{
    Align, Direction, Display, FlexDirection, Justify, PositionType, SizingMode, Wrap,
};
use crate::node::NodeId;
use crate::numeric::{is_defined, is_undefined};

/// `setFlexStartLayoutPosition` (`AbsoluteLayout.cpp:17`).
fn set_flex_start_layout_position(
    ctx: &mut Ctx<'_, '_>,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let Some(child_ref) = ctx.tree.node(child) else {
        return;
    };
    let mut position =
        child_ref
            .style()
            .compute_flex_start_margin(axis, direction, containing_block_width);
    if let Some(parent_ref) = ctx.tree.node(parent) {
        position += parent_ref
            .layout()
            .border(crate::enums::flex_start_edge(axis));
        let no_errata = !parent_ref.has_errata(
            ctx.tree.config(),
            Errata::ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING,
        );
        let parent_is_grid = parent_ref.style().display() == Display::Grid;
        let _ = no_errata && !parent_is_grid;
        // Re-read the child style through the immutable borrow before the mutable one below.
        position += 0.0;
    }
    let child_no_errata = ctx.tree.node(child).is_some_and(|n| {
        !n.has_errata(
            ctx.tree.config(),
            Errata::ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING,
        )
    });
    let parent_is_grid = ctx
        .tree
        .node(parent)
        .is_some_and(|n| n.style().display() == Display::Grid);
    if child_no_errata && !parent_is_grid {
        position += ctx
            .tree
            .node(parent)
            .map(|n| n.layout().padding(crate::enums::flex_start_edge(axis)))
            .unwrap_or(0.0);
    }
    if let Some(child_ref) = ctx.tree.node_mut(child) {
        child_ref.set_layout_position(position, crate::enums::flex_start_edge(axis));
    }
}

/// `setFlexEndLayoutPosition`.
fn set_flex_end_layout_position(
    ctx: &mut Ctx<'_, '_>,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut flex_end_position = ctx
        .tree
        .node(parent)
        .map(|n| n.layout().border(crate::enums::flex_end_edge(axis)))
        .unwrap_or(0.0)
        + ctx
            .tree
            .node(child)
            .map(|n| {
                n.style()
                    .compute_flex_end_margin(axis, direction, containing_block_width)
            })
            .unwrap_or(0.0);
    let child_no_errata = ctx.tree.node(child).is_some_and(|n| {
        !n.has_errata(
            ctx.tree.config(),
            Errata::ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING,
        )
    });
    let parent_is_grid = ctx
        .tree
        .node(parent)
        .is_some_and(|n| n.style().display() == Display::Grid);
    if child_no_errata && !parent_is_grid {
        flex_end_position += ctx
            .tree
            .node(parent)
            .map(|n| n.layout().padding(crate::enums::flex_end_edge(axis)))
            .unwrap_or(0.0);
    }
    let position = get_position_of_opposite_edge(ctx.tree, flex_end_position, axis, parent, child);
    if let Some(child_ref) = ctx.tree.node_mut(child) {
        child_ref.set_layout_position(position, crate::enums::flex_start_edge(axis));
    }
}

/// `setCenterLayoutPosition`.
fn set_center_layout_position(
    ctx: &mut Ctx<'_, '_>,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut parent_content_box_size = ctx
        .tree
        .node(parent)
        .map(|n| {
            n.layout()
                .measured_dimension(crate::enums::dimension_for(axis))
                - n.layout().border(crate::enums::flex_start_edge(axis))
                - n.layout().border(crate::enums::flex_end_edge(axis))
        })
        .unwrap_or(f32::NAN);
    let child_no_errata = ctx.tree.node(child).is_some_and(|n| {
        !n.has_errata(
            ctx.tree.config(),
            Errata::ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING,
        )
    });
    let parent_is_grid = ctx
        .tree
        .node(parent)
        .is_some_and(|n| n.style().display() == Display::Grid);
    if child_no_errata && !parent_is_grid {
        parent_content_box_size -= ctx
            .tree
            .node(parent)
            .map(|n| n.layout().padding(crate::enums::flex_start_edge(axis)))
            .unwrap_or(0.0);
        parent_content_box_size -= ctx
            .tree
            .node(parent)
            .map(|n| n.layout().padding(crate::enums::flex_end_edge(axis)))
            .unwrap_or(0.0);
    }
    let child_outer_size = ctx
        .tree
        .node(child)
        .map(|n| {
            n.layout()
                .measured_dimension(crate::enums::dimension_for(axis))
                + n.style()
                    .compute_margin_for_axis(axis, containing_block_width)
        })
        .unwrap_or(f32::NAN);
    let mut position = (parent_content_box_size - child_outer_size) / 2.0
        + ctx
            .tree
            .node(parent)
            .map(|n| n.layout().border(crate::enums::flex_start_edge(axis)))
            .unwrap_or(0.0)
        + ctx
            .tree
            .node(child)
            .map(|n| {
                n.style()
                    .compute_flex_start_margin(axis, direction, containing_block_width)
            })
            .unwrap_or(0.0);
    if child_no_errata && !parent_is_grid {
        position += ctx
            .tree
            .node(parent)
            .map(|n| n.layout().padding(crate::enums::flex_start_edge(axis)))
            .unwrap_or(0.0);
    }
    if let Some(child_ref) = ctx.tree.node_mut(child) {
        child_ref.set_layout_position(position, crate::enums::flex_start_edge(axis));
    }
}

/// `justifyAbsoluteChild`.
fn justify_absolute_child(
    ctx: &mut Ctx<'_, '_>,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    main_axis: FlexDirection,
    containing_block_width: f32,
) {
    let justify = if ctx
        .tree
        .node(parent)
        .is_some_and(|n| n.style().display() == Display::Grid)
    {
        resolve_child_justification(ctx.tree, parent, child)
    } else {
        ctx.tree
            .node(parent)
            .map(|n| n.style().justify_content())
            .unwrap_or(Justify::FlexStart)
    };
    match justify {
        Justify::Start
        | Justify::Auto
        | Justify::Stretch
        | Justify::FlexStart
        | Justify::SpaceBetween => {
            set_flex_start_layout_position(
                ctx,
                parent,
                child,
                direction,
                main_axis,
                containing_block_width,
            );
        }
        Justify::End | Justify::FlexEnd => {
            set_flex_end_layout_position(
                ctx,
                parent,
                child,
                direction,
                main_axis,
                containing_block_width,
            );
        }
        Justify::Center | Justify::SpaceAround | Justify::SpaceEvenly => {
            set_center_layout_position(
                ctx,
                parent,
                child,
                direction,
                main_axis,
                containing_block_width,
            );
        }
    }
}

/// `alignAbsoluteChild`.
fn align_absolute_child(
    ctx: &mut Ctx<'_, '_>,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    cross_axis: FlexDirection,
    containing_block_width: f32,
) {
    let mut item_align = resolve_child_alignment(ctx.tree, parent, child);
    let parent_wrap = ctx
        .tree
        .node(parent)
        .map(|n| n.style().flex_wrap())
        .unwrap_or(Wrap::NoWrap);
    if parent_wrap == Wrap::WrapReverse {
        if item_align == Align::FlexEnd {
            item_align = Align::FlexStart;
        } else if item_align != Align::Center {
            item_align = Align::FlexEnd;
        }
    }
    match item_align {
        Align::Start
        | Align::Auto
        | Align::FlexStart
        | Align::Baseline
        | Align::SpaceAround
        | Align::SpaceBetween
        | Align::Stretch
        | Align::SpaceEvenly => {
            set_flex_start_layout_position(
                ctx,
                parent,
                child,
                direction,
                cross_axis,
                containing_block_width,
            );
        }
        Align::End | Align::FlexEnd => {
            set_flex_end_layout_position(
                ctx,
                parent,
                child,
                direction,
                cross_axis,
                containing_block_width,
            );
        }
        Align::Center => {
            set_center_layout_position(
                ctx,
                parent,
                child,
                direction,
                cross_axis,
                containing_block_width,
            );
        }
    }
}

/// `positionAbsoluteChild`.
#[allow(clippy::too_many_arguments)]
fn position_absolute_child(
    ctx: &mut Ctx<'_, '_>,
    containing_node: NodeId,
    parent: NodeId,
    child: NodeId,
    direction: Direction,
    axis: FlexDirection,
    is_main_axis: bool,
    containing_block_width: f32,
    containing_block_height: f32,
) {
    let is_axis_row = crate::enums::is_row(axis);
    let containing_block_size = if is_axis_row {
        containing_block_width
    } else {
        containing_block_height
    };
    let Some(child_ref) = ctx.tree.node(child) else {
        return;
    };
    let child_style = child_ref.style().clone();
    if child_style.is_inline_start_position_defined(axis, direction)
        && !child_style.is_inline_start_position_auto(axis, direction)
    {
        let position_relative_to_inline_start =
            child_style.compute_inline_start_position(axis, direction, containing_block_size)
                + ctx
                    .tree
                    .node(containing_node)
                    .map(|n| n.style().compute_inline_start_border(axis, direction))
                    .unwrap_or(0.0)
                + child_style.compute_inline_start_margin(axis, direction, containing_block_size);
        let position_relative_to_flex_start = if crate::enums::inline_start_edge(axis, direction)
            != crate::enums::flex_start_edge(axis)
        {
            get_position_of_opposite_edge(
                ctx.tree,
                position_relative_to_inline_start,
                axis,
                containing_node,
                child,
            )
        } else {
            position_relative_to_inline_start
        };
        if let Some(child_ref) = ctx.tree.node_mut(child) {
            child_ref.set_layout_position(
                position_relative_to_flex_start,
                crate::enums::flex_start_edge(axis),
            );
        }
    } else if child_style.is_inline_end_position_defined(axis, direction)
        && !child_style.is_inline_end_position_auto(axis, direction)
    {
        let containing_measured = ctx
            .tree
            .node(containing_node)
            .map(|n| {
                n.layout()
                    .measured_dimension(crate::enums::dimension_for(axis))
            })
            .unwrap_or(f32::NAN);
        let child_measured = ctx
            .tree
            .node(child)
            .map(|n| {
                n.layout()
                    .measured_dimension(crate::enums::dimension_for(axis))
            })
            .unwrap_or(f32::NAN);
        let position_relative_to_inline_start = containing_measured
            - child_measured
            - ctx
                .tree
                .node(containing_node)
                .map(|n| n.style().compute_inline_end_border(axis, direction))
                .unwrap_or(0.0)
            - child_style.compute_inline_end_margin(axis, direction, containing_block_size)
            - child_style.compute_inline_end_position(axis, direction, containing_block_size);
        let position_relative_to_flex_start = if crate::enums::inline_start_edge(axis, direction)
            != crate::enums::flex_start_edge(axis)
        {
            get_position_of_opposite_edge(
                ctx.tree,
                position_relative_to_inline_start,
                axis,
                containing_node,
                child,
            )
        } else {
            position_relative_to_inline_start
        };
        if let Some(child_ref) = ctx.tree.node_mut(child) {
            child_ref.set_layout_position(
                position_relative_to_flex_start,
                crate::enums::flex_start_edge(axis),
            );
        }
    } else if is_main_axis {
        justify_absolute_child(ctx, parent, child, direction, axis, containing_block_width);
    } else {
        align_absolute_child(ctx, parent, child, direction, axis, containing_block_width);
    }
}

/// `layoutAbsoluteChild`.
#[allow(clippy::too_many_arguments)]
pub fn layout_absolute_child(
    ctx: &mut Ctx<'_, '_>,
    containing_node: NodeId,
    node: NodeId,
    child: NodeId,
    containing_block_width: f32,
    containing_block_height: f32,
    width_mode: SizingMode,
    direction: Direction,
    depth: u32,
    generation_count: u32,
) {
    let parent_is_grid = ctx
        .tree
        .node(node)
        .is_some_and(|n| n.style().display() == Display::Grid);
    let main_axis = if parent_is_grid {
        crate::enums::resolve_direction(FlexDirection::Row, direction)
    } else {
        crate::enums::resolve_direction(
            ctx.tree
                .node(node)
                .map(|n| n.style().flex_direction())
                .unwrap_or(FlexDirection::Column),
            direction,
        )
    };
    let cross_axis = if parent_is_grid {
        FlexDirection::Column
    } else {
        crate::enums::resolve_cross_direction(main_axis, direction)
    };
    let is_main_axis_row = crate::enums::is_row(main_axis);

    let mut child_width = f32::NAN;
    let mut child_height = f32::NAN;

    let margin_row = ctx
        .tree
        .node(child)
        .map(|n| {
            n.style()
                .compute_margin_for_axis(FlexDirection::Row, containing_block_width)
        })
        .unwrap_or(0.0);
    let margin_column = ctx
        .tree
        .node(child)
        .map(|n| {
            n.style()
                .compute_margin_for_axis(FlexDirection::Column, containing_block_width)
        })
        .unwrap_or(0.0);

    if ctx.tree.node(child).is_some_and(|n| {
        n.has_definite_length(crate::enums::Dimension::Width, containing_block_width)
    }) {
        child_width = ctx
            .tree
            .node(child)
            .and_then(|n| {
                n.get_resolved_dimension(
                    direction,
                    crate::enums::Dimension::Width,
                    containing_block_width,
                    containing_block_width,
                )
                .is_defined()
                .then(|| {
                    n.get_resolved_dimension(
                        direction,
                        crate::enums::Dimension::Width,
                        containing_block_width,
                        containing_block_width,
                    )
                    .unwrap()
                })
            })
            .unwrap_or(f32::NAN)
            + margin_row;
    } else {
        let child_style = ctx
            .tree
            .node(child)
            .map(|n| n.style().clone())
            .unwrap_or_default();
        if child_style.is_flex_start_position_defined(FlexDirection::Row, direction)
            && child_style.is_flex_end_position_defined(FlexDirection::Row, direction)
            && !child_style.is_flex_start_position_auto(FlexDirection::Row, direction)
            && !child_style.is_flex_end_position_auto(FlexDirection::Row, direction)
        {
            child_width = ctx
                .tree
                .node(containing_node)
                .map(|n| {
                    n.layout()
                        .measured_dimension(crate::enums::Dimension::Width)
                })
                .unwrap_or(f32::NAN)
                - (ctx
                    .tree
                    .node(containing_node)
                    .map(|n| {
                        n.style()
                            .compute_flex_start_border(FlexDirection::Row, direction)
                    })
                    .unwrap_or(0.0)
                    + ctx
                        .tree
                        .node(containing_node)
                        .map(|n| {
                            n.style()
                                .compute_flex_end_border(FlexDirection::Row, direction)
                        })
                        .unwrap_or(0.0))
                - (child_style.compute_flex_start_position(
                    FlexDirection::Row,
                    direction,
                    containing_block_width,
                ) + child_style.compute_flex_end_position(
                    FlexDirection::Row,
                    direction,
                    containing_block_width,
                ));
            child_width = bound_axis(
                ctx.tree,
                child,
                FlexDirection::Row,
                direction,
                child_width,
                containing_block_width,
                containing_block_width,
            );
        }
    }

    if ctx.tree.node(child).is_some_and(|n| {
        n.has_definite_length(crate::enums::Dimension::Height, containing_block_height)
    }) {
        child_height = ctx
            .tree
            .node(child)
            .and_then(|n| {
                n.get_resolved_dimension(
                    direction,
                    crate::enums::Dimension::Height,
                    containing_block_height,
                    containing_block_width,
                )
                .is_defined()
                .then(|| {
                    n.get_resolved_dimension(
                        direction,
                        crate::enums::Dimension::Height,
                        containing_block_height,
                        containing_block_width,
                    )
                    .unwrap()
                })
            })
            .unwrap_or(f32::NAN)
            + margin_column;
    } else {
        let child_style = ctx
            .tree
            .node(child)
            .map(|n| n.style().clone())
            .unwrap_or_default();
        if child_style.is_flex_start_position_defined(FlexDirection::Column, direction)
            && child_style.is_flex_end_position_defined(FlexDirection::Column, direction)
            && !child_style.is_flex_start_position_auto(FlexDirection::Column, direction)
            && !child_style.is_flex_end_position_auto(FlexDirection::Column, direction)
        {
            child_height = ctx
                .tree
                .node(containing_node)
                .map(|n| {
                    n.layout()
                        .measured_dimension(crate::enums::Dimension::Height)
                })
                .unwrap_or(f32::NAN)
                - (ctx
                    .tree
                    .node(containing_node)
                    .map(|n| {
                        n.style()
                            .compute_flex_start_border(FlexDirection::Column, direction)
                    })
                    .unwrap_or(0.0)
                    + ctx
                        .tree
                        .node(containing_node)
                        .map(|n| {
                            n.style()
                                .compute_flex_end_border(FlexDirection::Column, direction)
                        })
                        .unwrap_or(0.0))
                - (child_style.compute_flex_start_position(
                    FlexDirection::Column,
                    direction,
                    containing_block_height,
                ) + child_style.compute_flex_end_position(
                    FlexDirection::Column,
                    direction,
                    containing_block_height,
                ));
            child_height = bound_axis(
                ctx.tree,
                child,
                FlexDirection::Column,
                direction,
                child_height,
                containing_block_height,
                containing_block_width,
            );
        }
    }

    let child_style = ctx
        .tree
        .node(child)
        .map(|n| n.style().clone())
        .unwrap_or_default();
    if (is_undefined(child_width) ^ is_undefined(child_height))
        && child_style.aspect_ratio().is_defined()
    {
        {
            if is_undefined(child_width) {
                child_width = margin_row
                    + (child_height - margin_column) * child_style.aspect_ratio().unwrap();
            } else if is_undefined(child_height) {
                child_height = margin_column
                    + (child_width - margin_row) / child_style.aspect_ratio().unwrap();
            }
        }
    }

    if is_undefined(child_width) || is_undefined(child_height) {
        let mut child_width_sizing_mode = if is_undefined(child_width) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
        let child_height_sizing_mode = if is_undefined(child_height) {
            SizingMode::MaxContent
        } else {
            SizingMode::StretchFit
        };
        if !is_main_axis_row
            && is_undefined(child_width)
            && width_mode != SizingMode::MaxContent
            && is_defined(containing_block_width)
            && containing_block_width > 0.0
        {
            child_width = containing_block_width;
            child_width_sizing_mode = SizingMode::FitContent;
        }
        ctx.calculate_layout_internal(
            child,
            child_width,
            child_height,
            direction,
            child_width_sizing_mode,
            child_height_sizing_mode,
            containing_block_width,
            containing_block_height,
            false,
            depth,
            generation_count,
        );
        child_width = ctx
            .tree
            .node(child)
            .map(|n| {
                n.layout()
                    .measured_dimension(crate::enums::Dimension::Width)
            })
            .unwrap_or(f32::NAN)
            + ctx
                .tree
                .node(child)
                .map(|n| {
                    n.style()
                        .compute_margin_for_axis(FlexDirection::Row, containing_block_width)
                })
                .unwrap_or(0.0);
        child_height = ctx
            .tree
            .node(child)
            .map(|n| {
                n.layout()
                    .measured_dimension(crate::enums::Dimension::Height)
            })
            .unwrap_or(f32::NAN)
            + ctx
                .tree
                .node(child)
                .map(|n| {
                    n.style()
                        .compute_margin_for_axis(FlexDirection::Column, containing_block_width)
                })
                .unwrap_or(0.0);
    }

    ctx.calculate_layout_internal(
        child,
        child_width,
        child_height,
        direction,
        SizingMode::StretchFit,
        SizingMode::StretchFit,
        containing_block_width,
        containing_block_height,
        true,
        depth,
        generation_count,
    );

    position_absolute_child(
        ctx,
        containing_node,
        node,
        child,
        direction,
        main_axis,
        true,
        containing_block_width,
        containing_block_height,
    );
    position_absolute_child(
        ctx,
        containing_node,
        node,
        child,
        direction,
        cross_axis,
        false,
        containing_block_width,
        containing_block_height,
    );
}

/// `layoutAbsoluteDescendants`.
#[allow(clippy::too_many_arguments)]
pub fn layout_absolute_descendants(
    ctx: &mut Ctx<'_, '_>,
    containing_node: NodeId,
    current_node: NodeId,
    width_sizing_mode: SizingMode,
    current_node_direction: Direction,
    current_depth: u32,
    generation_count: u32,
    current_node_left_offset_from_containing_block: f32,
    current_node_top_offset_from_containing_block: f32,
    containing_node_available_inner_width: f32,
    containing_node_available_inner_height: f32,
) -> bool {
    let mut has_new_layout = false;
    for child in ctx.tree.layout_children(current_node) {
        let Some(child_snapshot) = ctx.tree.node(child).map(|n| {
            (
                n.style().clone(),
                n.layout().clone(),
                n.always_forms_containing_block(),
                n.has_new_layout(),
            )
        }) else {
            continue;
        };
        let (child_style_snapshot, child_layout_snapshot, always_forms, had_new_layout) =
            child_snapshot;
        if child_style_snapshot.display() == Display::None {
            continue;
        }
        let is_absolute = child_style_snapshot.position_type() == PositionType::Absolute;
        if is_absolute {
            let absolute_errata = current_node.pipe(|n| {
                ctx.tree.node(n).is_some_and(|node| {
                    node.has_errata(
                        ctx.tree.config(),
                        Errata::ABSOLUTE_PERCENT_AGAINST_INNER_SIZE,
                    )
                })
            });
            let containing_block_width = if absolute_errata {
                containing_node_available_inner_width
            } else {
                ctx.tree
                    .node(containing_node)
                    .map(|n| {
                        n.layout()
                            .measured_dimension(crate::enums::Dimension::Width)
                    })
                    .unwrap_or(f32::NAN)
                    - ctx
                        .tree
                        .node(containing_node)
                        .map(|n| n.style().compute_border_for_axis(FlexDirection::Row))
                        .unwrap_or(0.0)
            };
            let containing_block_height = if absolute_errata {
                containing_node_available_inner_height
            } else {
                ctx.tree
                    .node(containing_node)
                    .map(|n| {
                        n.layout()
                            .measured_dimension(crate::enums::Dimension::Height)
                    })
                    .unwrap_or(f32::NAN)
                    - ctx
                        .tree
                        .node(containing_node)
                        .map(|n| n.style().compute_border_for_axis(FlexDirection::Column))
                        .unwrap_or(0.0)
            };
            layout_absolute_child(
                ctx,
                containing_node,
                current_node,
                child,
                containing_block_width,
                containing_block_height,
                width_sizing_mode,
                current_node_direction,
                current_depth,
                generation_count,
            );
            has_new_layout = has_new_layout || had_new_layout;

            let parent_main_axis = crate::enums::resolve_direction(
                ctx.tree
                    .node(current_node)
                    .map(|n| n.style().flex_direction())
                    .unwrap_or(FlexDirection::Column),
                current_node_direction,
            );
            let parent_cross_axis =
                crate::enums::resolve_cross_direction(parent_main_axis, current_node_direction);
            if needs_trailing_position(parent_main_axis) {
                let main_insets_defined = if crate::enums::is_row(parent_main_axis) {
                    child_style_snapshot.horizontal_insets_defined()
                } else {
                    child_style_snapshot.vertical_insets_defined()
                };
                set_child_trailing_position(
                    ctx.tree,
                    if main_insets_defined {
                        containing_node
                    } else {
                        current_node
                    },
                    child,
                    parent_main_axis,
                );
            }
            if needs_trailing_position(parent_cross_axis) {
                let cross_insets_defined = if crate::enums::is_row(parent_cross_axis) {
                    child_style_snapshot.horizontal_insets_defined()
                } else {
                    child_style_snapshot.vertical_insets_defined()
                };
                set_child_trailing_position(
                    ctx.tree,
                    if cross_insets_defined {
                        containing_node
                    } else {
                        current_node
                    },
                    child,
                    parent_cross_axis,
                );
            }
            let child_left_position = ctx
                .tree
                .node(child)
                .map(|n| n.layout().position(crate::enums::PhysicalEdge::Left))
                .unwrap_or(0.0);
            let child_top_position = ctx
                .tree
                .node(child)
                .map(|n| n.layout().position(crate::enums::PhysicalEdge::Top))
                .unwrap_or(0.0);
            let child_left_offset_from_parent = if child_style_snapshot.horizontal_insets_defined()
            {
                child_left_position - current_node_left_offset_from_containing_block
            } else {
                child_left_position
            };
            let child_top_offset_from_parent = if child_style_snapshot.vertical_insets_defined() {
                child_top_position - current_node_top_offset_from_containing_block
            } else {
                child_top_position
            };
            if let Some(child_ref) = ctx.tree.node_mut(child) {
                child_ref.set_layout_position(
                    child_left_offset_from_parent,
                    crate::enums::PhysicalEdge::Left,
                );
                child_ref.set_layout_position(
                    child_top_offset_from_parent,
                    crate::enums::PhysicalEdge::Top,
                );
            }
        } else if child_style_snapshot.position_type() == PositionType::Static && !always_forms {
            let child_direction = ctx
                .tree
                .node(child)
                .map(|n| n.resolve_direction(current_node_direction))
                .unwrap_or(current_node_direction);
            let child_left_offset_from_containing_block =
                current_node_left_offset_from_containing_block
                    + child_layout_snapshot.position(crate::enums::PhysicalEdge::Left);
            let child_top_offset_from_containing_block =
                current_node_top_offset_from_containing_block
                    + child_layout_snapshot.position(crate::enums::PhysicalEdge::Top);
            let descendant_has_new_layout = layout_absolute_descendants(
                ctx,
                containing_node,
                child,
                width_sizing_mode,
                child_direction,
                current_depth + 1,
                generation_count,
                child_left_offset_from_containing_block,
                child_top_offset_from_containing_block,
                containing_node_available_inner_width,
                containing_node_available_inner_height,
            );
            has_new_layout = descendant_has_new_layout || has_new_layout;
            if has_new_layout && let Some(child_ref) = ctx.tree.node_mut(child) {
                child_ref.set_has_new_layout(has_new_layout);
            }
        }
    }
    has_new_layout
}

/// Rust has no method pipe; a free helper keeps the errata read readable.
trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}

impl<T> Pipe for T {}
