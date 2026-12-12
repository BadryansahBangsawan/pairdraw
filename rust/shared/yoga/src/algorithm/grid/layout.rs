//! `algorithm/grid/GridLayout.cpp`: sizes a grid container and lays its items out, ported line by
//! line from the pinned fork.

use crate::algorithm::absolute::layout_absolute_descendants;
use crate::algorithm::calculate::{
    Ctx, calculate_available_inner_dimension, calculate_layout_internal,
    zero_out_layout_recursively,
};
use crate::algorithm::{
    bound_axis, get_position_of_opposite_edge, padding_and_border_for_axis,
    resolve_child_alignment, resolve_child_justification,
};
use crate::enums::{
    Align, Dimension, Direction, Display, FlexDirection, Justify, PhysicalEdge, PositionType,
    SizingMode,
};
use crate::node::{NodeId, Tree};
use crate::numeric::{UNDEFINED, is_defined};
use crate::style::GridTrackSize;

use super::auto_placement::ResolvedAutoPlacement;
use super::track_sizing::{GridTrack, GridTracks, TrackSizing};

/// `calculateGridLayoutInternal`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn calculate_grid_layout_internal(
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
) {
    let direction = tree.node(node).unwrap().resolve_direction(owner_direction);
    let node_style = tree.style(node).unwrap().clone();
    let margin_inline = node_style.compute_margin_for_axis(FlexDirection::Row, owner_width);
    let margin_block = node_style.compute_margin_for_axis(FlexDirection::Column, owner_width);
    let padding_and_border_inline =
        padding_and_border_for_axis(tree, node, FlexDirection::Row, direction, owner_width);
    let padding_and_border_block =
        padding_and_border_for_axis(tree, node, FlexDirection::Column, direction, owner_width);
    let available_inner_width = calculate_available_inner_dimension(
        tree,
        node,
        direction,
        Dimension::Width,
        available_width - margin_inline,
        padding_and_border_inline,
        owner_width,
        owner_width,
    );
    let available_inner_height = calculate_available_inner_dimension(
        tree,
        node,
        direction,
        Dimension::Height,
        available_height - margin_block,
        padding_and_border_block,
        owner_height,
        owner_width,
    );
    let width_is_definite =
        width_sizing_mode == SizingMode::StretchFit && is_defined(available_width);
    let height_is_definite =
        height_sizing_mode == SizingMode::StretchFit && is_defined(available_height);

    // 11. Grid Layout Algorithm
    // Step 1: Run the Grid Item Placement Algorithm to resolve the placement of
    // all grid items in the grid.
    let auto_placement = ResolvedAutoPlacement::resolve_grid_item_placements(tree, node);
    // `ResolvedAutoPlacement::resolveGridItemPlacements` calls `processDimensions` on each placed
    // item; this port does it here, before track sizing reads any processed dimension.
    for item in &auto_placement.grid_items {
        tree.node_mut(item.node).unwrap().process_dimensions();
    }
    // Create the grid tracks (auto and explicit = implicit grid)
    let grid_tracks = create_grid_tracks(tree, node, &auto_placement);
    // At this point, we have grid items final positions and implicit grid tracks

    // Step 2: Find the size of the grid container, per § 5.2 Sizing Grid
    // Containers. If grid container size is not definite, we have to run the
    // track sizing algorithm to find the size of the grid container. Note: During
    // this phase, cyclic <percentage>s in track sizes are treated as auto.
    let mut container_inner_width = if width_is_definite {
        available_inner_width
    } else {
        UNDEFINED
    };
    let mut container_inner_height = if height_is_definite {
        available_inner_height
    } else {
        UNDEFINED
    };
    let mut row_tracks = grid_tracks.row_tracks;
    let mut column_tracks = grid_tracks.column_tracks;
    let mut grid_items = auto_placement.grid_items;
    let baseline_item_groups = auto_placement.baseline_item_groups;
    let mut needs_second_track_sizing_pass = true;

    if !width_is_definite || !height_is_definite {
        let mut track_sizing = TrackSizing::new(
            tree,
            node,
            std::mem::take(&mut column_tracks),
            std::mem::take(&mut row_tracks),
            container_inner_width,
            container_inner_height,
            std::mem::take(&mut grid_items),
            width_sizing_mode,
            height_sizing_mode,
            direction,
            owner_width,
            owner_height,
            depth,
            generation_count,
            baseline_item_groups.clone(),
        );

        track_sizing.run_grid_sizing_algorithm();

        let mut container_size_changed = false;

        if !width_is_definite {
            let total_track_width = track_sizing.get_total_base_size(Dimension::Width);
            container_inner_width = bound_axis(
                track_sizing.tree,
                node,
                FlexDirection::Row,
                direction,
                total_track_width,
                owner_width,
                owner_width,
            );
            if container_inner_width != total_track_width {
                container_size_changed = true;
            }
        }

        if !height_is_definite {
            let total_track_height = track_sizing.get_total_base_size(Dimension::Height);
            container_inner_height = bound_axis(
                track_sizing.tree,
                node,
                FlexDirection::Column,
                direction,
                total_track_height,
                owner_height,
                owner_width,
            );
            if container_inner_height != total_track_height {
                container_size_changed = true;
            }
        }

        // We need to run track sizing again if:
        // 1. The container size changed due to min/max bounds or
        // 2. There are percentage tracks in indefinite dimensions that need
        // resolution
        let has_percentage_tracks_needing_resolution = (!width_is_definite
            && track_sizing.has_percentage_tracks(Dimension::Width))
            || (!height_is_definite && track_sizing.has_percentage_tracks(Dimension::Height));
        needs_second_track_sizing_pass =
            container_size_changed || has_percentage_tracks_needing_resolution;

        let (columns, rows, items) = track_sizing.into_parts();
        column_tracks = columns;
        row_tracks = rows;
        grid_items = items;
    }

    let bound_width = bound_axis(
        tree,
        node,
        FlexDirection::Row,
        direction,
        container_inner_width + padding_and_border_inline,
        owner_width,
        owner_width,
    );
    tree.layout_mut(node)
        .unwrap()
        .set_measured_dimension(Dimension::Width, bound_width);

    let bound_height = bound_axis(
        tree,
        node,
        FlexDirection::Column,
        direction,
        container_inner_height + padding_and_border_block,
        owner_height,
        owner_width,
    );
    tree.layout_mut(node)
        .unwrap()
        .set_measured_dimension(Dimension::Height, bound_height);

    // If we are not performing layout, we can return early after sizing the grid
    // container.
    if !perform_layout {
        return;
    }

    // Inititialize track sizing with the final container size
    let mut track_sizing = TrackSizing::new(
        tree,
        node,
        column_tracks,
        row_tracks,
        container_inner_width,
        container_inner_height,
        grid_items,
        width_sizing_mode,
        height_sizing_mode,
        direction,
        owner_width,
        owner_height,
        depth,
        generation_count,
        baseline_item_groups,
    );

    // Step 3: Given the resulting grid container size, run the Grid Sizing
    // Algorithm to size the grid. Run track sizing with the new container
    // dimensions Note: During this phase, <percentage>s in track sizes are
    // resolved against the grid container size.

    // We only need to run track sizing again if:
    // 1. Both dimensions were definite or
    // 2. The container size changed due to min/max constraints in Step 2, or
    // 3. There are percentage tracks in indefinite dimensions that need
    // resolution
    if needs_second_track_sizing_pass {
        track_sizing.run_grid_sizing_algorithm();
    }

    // Step 4: Lay out the grid items into their respective containing blocks.
    // Each grid area’s width and height are considered definite for this purpose.
    let grid_width = track_sizing.get_total_base_size(Dimension::Width);
    let grid_height = track_sizing.get_total_base_size(Dimension::Height);

    let leading_padding_and_border_inline =
        node_style.compute_inline_start_padding(FlexDirection::Row, direction, owner_width)
            + node_style.compute_inline_start_border(FlexDirection::Row, direction);
    let leading_padding_and_border_block =
        node_style.compute_inline_start_padding(FlexDirection::Column, direction, owner_width)
            + node_style.compute_inline_start_border(FlexDirection::Column, direction);

    // Align content/Justify content
    let free_space_inline_axis = container_inner_width - grid_width;
    let inline_distribution =
        track_sizing.calculate_content_distribution(Dimension::Width, free_space_inline_axis);
    let free_space_block_axis = container_inner_height - grid_height;
    let block_distribution =
        track_sizing.calculate_content_distribution(Dimension::Height, free_space_block_axis);

    if free_space_inline_axis < 0.0 || free_space_block_axis < 0.0 {
        track_sizing
            .tree
            .layout_mut(node)
            .unwrap()
            .set_had_overflow(true);
    }

    let grid_inline_start_offset = inline_distribution.start_offset;
    let grid_block_start_offset = block_distribution.start_offset;
    let final_effective_column_gap = inline_distribution.effective_gap;
    let final_effective_row_gap = block_distribution.effective_gap;

    let mut column_grid_line_offsets: Vec<f32> =
        Vec::with_capacity(track_sizing.column_tracks.len() + 1);
    column_grid_line_offsets.push(0.0);
    for i in 0..track_sizing.column_tracks.len() {
        let mut offset = column_grid_line_offsets[i] + track_sizing.column_tracks[i].base_size;
        if i < track_sizing.column_tracks.len() - 1 {
            offset += final_effective_column_gap;
        }
        column_grid_line_offsets.push(offset);
    }

    let mut row_grid_line_offsets: Vec<f32> = Vec::with_capacity(track_sizing.row_tracks.len() + 1);
    row_grid_line_offsets.push(0.0);
    for i in 0..track_sizing.row_tracks.len() {
        let mut offset = row_grid_line_offsets[i] + track_sizing.row_tracks[i].base_size;
        if i < track_sizing.row_tracks.len() - 1 {
            offset += final_effective_row_gap;
        }
        row_grid_line_offsets.push(offset);
    }

    for item in &track_sizing.grid_items {
        // grid line offsets include the gap after each track (except the last).
        // so we subtract the trailing gap for items that do not end at the last
        // track.
        let mut containing_block_width =
            column_grid_line_offsets[item.column_end] - column_grid_line_offsets[item.column_start];
        if item.column_end < track_sizing.column_tracks.len() {
            containing_block_width -= final_effective_column_gap;
        }
        let mut containing_block_height =
            row_grid_line_offsets[item.row_end] - row_grid_line_offsets[item.row_start];
        if item.row_end < track_sizing.row_tracks.len() {
            containing_block_height -= final_effective_row_gap;
        }
        let grid_item_inline_start = column_grid_line_offsets[item.column_start];
        let grid_item_block_start = row_grid_line_offsets[item.row_start];
        let item_style = track_sizing.tree.style(item.node).unwrap().clone();

        let margin_inline_start = item_style.compute_inline_start_margin(
            FlexDirection::Row,
            direction,
            containing_block_width,
        );
        let margin_inline_end = item_style.compute_inline_end_margin(
            FlexDirection::Row,
            direction,
            containing_block_width,
        );
        let margin_block_start = item_style.compute_inline_start_margin(
            FlexDirection::Column,
            direction,
            containing_block_width,
        );
        let margin_block_end = item_style.compute_inline_end_margin(
            FlexDirection::Column,
            direction,
            containing_block_width,
        );

        let item_constraints = track_sizing.calculate_item_constraints_for_layout(
            item,
            containing_block_width,
            containing_block_height,
        );

        calculate_layout_internal(
            track_sizing.tree,
            item.node,
            item_constraints.width,
            item_constraints.height,
            direction,
            item_constraints.width_sizing_mode,
            item_constraints.height_sizing_mode,
            containing_block_width,
            containing_block_height,
            true,
            depth,
            generation_count,
        );

        let justify_self = resolve_child_justification(track_sizing.tree, node, item.node);
        let align_self = resolve_child_alignment(track_sizing.tree, node, item.node);

        // since we know the item width and grid width, we can do the alignment
        // here. alignment of grid items happen in the grid area measured dimension
        // includes padding and border
        let actual_item_width = track_sizing
            .tree
            .layout(item.node)
            .unwrap()
            .measured_dimension(Dimension::Width);
        let mut free_space_inline_axis_item =
            containing_block_width - actual_item_width - margin_inline_start - margin_inline_end;
        let mut start_auto_margin_offset = 0.0f32;
        // https://www.w3.org/TR/css-grid-1/#auto-margins
        // auto margins in either axis absorb positive free space prior to alignment
        // via the box alignment properties, thereby disabling the effects of any
        // self-alignment properties in that axis.
        if free_space_inline_axis_item > 0.0 {
            if item_style.inline_start_margin_is_auto(FlexDirection::Row, direction)
                && item_style.inline_end_margin_is_auto(FlexDirection::Row, direction)
            {
                start_auto_margin_offset = free_space_inline_axis_item / 2.0;
                free_space_inline_axis_item = 0.0;
            } else if item_style.inline_start_margin_is_auto(FlexDirection::Row, direction) {
                start_auto_margin_offset = free_space_inline_axis_item;
                free_space_inline_axis_item = 0.0;
            } else if item_style.inline_end_margin_is_auto(FlexDirection::Row, direction) {
                start_auto_margin_offset = 0.0;
                free_space_inline_axis_item = 0.0;
            }
        }

        let mut justify_self_offset = 0.0f32;
        if justify_self == Justify::End {
            justify_self_offset = free_space_inline_axis_item;
        } else if justify_self == Justify::Center {
            justify_self_offset = free_space_inline_axis_item / 2.0;
        }

        let mut final_left = leading_padding_and_border_inline
            + grid_item_inline_start
            + margin_inline_start
            + start_auto_margin_offset
            + justify_self_offset
            + grid_inline_start_offset;

        if direction == Direction::Rtl {
            final_left = get_position_of_opposite_edge(
                track_sizing.tree,
                final_left,
                FlexDirection::Row,
                node,
                item.node,
            );
        }

        // Add relative position offset for relatively positioned items.
        // For RTL, the relative position is in logical coordinates so we subtract
        // it from the physical left.
        let relative_position_inline = track_sizing
            .tree
            .node(item.node)
            .unwrap()
            .relative_position(FlexDirection::Row, direction, containing_block_width);
        if direction == Direction::Rtl {
            track_sizing
                .tree
                .layout_mut(item.node)
                .unwrap()
                .set_position(PhysicalEdge::Left, final_left - relative_position_inline);
        } else {
            track_sizing
                .tree
                .layout_mut(item.node)
                .unwrap()
                .set_position(PhysicalEdge::Left, final_left + relative_position_inline);
        }

        let actual_item_height = track_sizing
            .tree
            .layout(item.node)
            .unwrap()
            .measured_dimension(Dimension::Height);
        let mut free_space_block_axis_item =
            containing_block_height - actual_item_height - margin_block_start - margin_block_end;
        let mut top_auto_margin_offset = 0.0f32;
        if free_space_block_axis_item > 0.0 {
            if item_style.inline_start_margin_is_auto(FlexDirection::Column, direction)
                && item_style.inline_end_margin_is_auto(FlexDirection::Column, direction)
            {
                top_auto_margin_offset = free_space_block_axis_item / 2.0;
                free_space_block_axis_item = 0.0;
            } else if item_style.inline_start_margin_is_auto(FlexDirection::Column, direction) {
                top_auto_margin_offset = free_space_block_axis_item;
                free_space_block_axis_item = 0.0;
            } else if item_style.inline_end_margin_is_auto(FlexDirection::Column, direction) {
                free_space_block_axis_item = 0.0;
            }
        }

        let mut align_self_offset = 0.0f32;
        if align_self == Align::End {
            align_self_offset = free_space_block_axis_item;
        } else if align_self == Align::Center {
            align_self_offset = free_space_block_axis_item / 2.0;
        } else if align_self == Align::Baseline {
            align_self_offset = item.baseline_shim;
        }

        let final_top = grid_item_block_start
            + margin_block_start
            + top_auto_margin_offset
            + align_self_offset
            + grid_block_start_offset
            + leading_padding_and_border_block;

        // Add relative position offset for relatively positioned items
        let relative_position_block = track_sizing
            .tree
            .node(item.node)
            .unwrap()
            .relative_position(FlexDirection::Column, direction, containing_block_height);
        track_sizing
            .tree
            .layout_mut(item.node)
            .unwrap()
            .set_position(PhysicalEdge::Top, final_top + relative_position_block);
    }

    // Perform layout of absolute children
    // https://www.w3.org/TR/css-grid-1/#abspos
    // TODO: support grid-[row|column]-[start|end] as containing blocks
    if node_style.position_type() != PositionType::Static
        || track_sizing
            .tree
            .node(node)
            .unwrap()
            .always_forms_containing_block()
        || depth == 1
    {
        let children: Vec<NodeId> = track_sizing
            .tree
            .children(node)
            .map(|c| c.to_vec())
            .unwrap_or_default();
        for child in children {
            if track_sizing.tree.style(child).unwrap().display() == Display::None {
                zero_out_layout_recursively(track_sizing.tree, child);
                track_sizing
                    .tree
                    .node_mut(child)
                    .unwrap()
                    .set_has_new_layout(true);
                track_sizing.tree.node_mut(child).unwrap().set_dirty(false);
                continue;
            }

            if track_sizing.tree.style(child).unwrap().position_type() == PositionType::Absolute {
                track_sizing
                    .tree
                    .node_mut(child)
                    .unwrap()
                    .process_dimensions();
            }
        }

        let mut ctx = Ctx {
            tree: track_sizing.tree,
            counts: Default::default(),
            generation: generation_count,
        };
        layout_absolute_descendants(
            &mut ctx,
            node,
            node,
            width_sizing_mode,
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

/// `createGridTracks`.
fn create_grid_tracks(
    tree: &Tree<'_>,
    node: NodeId,
    auto_placement: &ResolvedAutoPlacement,
) -> GridTracks {
    let style = tree.style(node).unwrap();
    let grid_explicit_columns = style.grid_template_columns().clone();
    let grid_explicit_rows = style.grid_template_rows().clone();

    let mut column_tracks: Vec<GridTrack> = Vec::with_capacity(
        (auto_placement.max_column_end - auto_placement.min_column_start) as usize,
    );
    let mut row_tracks: Vec<GridTrack> =
        Vec::with_capacity((auto_placement.max_row_end - auto_placement.min_row_start) as usize);

    // https://www.w3.org/TR/css-grid-1/#auto-tracks
    let auto_row_tracks = if style.grid_auto_rows().is_empty() {
        vec![GridTrackSize::auto()]
    } else {
        style.grid_auto_rows().clone()
    };
    let auto_column_tracks = if style.grid_auto_columns().is_empty() {
        vec![GridTrackSize::auto()]
    } else {
        style.grid_auto_columns().clone()
    };

    // The last implicit grid track before the explicit grid receives the last
    // specified size, and so on backwards. i.e. The pattern repeats backwards
    let negative_implicit_grid_column_track_count = -auto_placement.min_column_start;
    let auto_column_tracks_size = auto_column_tracks.len();
    for i in 0..negative_implicit_grid_column_track_count {
        let current_column_track_index =
            (negative_implicit_grid_column_track_count - i - 1) as usize % auto_column_tracks_size;
        let auto_column_track =
            auto_column_tracks[auto_column_tracks_size - current_column_track_index - 1];
        column_tracks.push(GridTrack::new(auto_column_track));
    }

    for explicit_column in &grid_explicit_columns {
        column_tracks.push(GridTrack::new(*explicit_column));
    }

    // The first track after the last explicitly-sized track receives the first
    // specified size i.e. the pattern repeats forwards
    let forward = auto_placement.max_column_end as usize - grid_explicit_columns.len();
    for i in 0..forward {
        let auto_column_track = auto_column_tracks[i % auto_column_tracks_size];
        column_tracks.push(GridTrack::new(auto_column_track));
    }

    let negative_implicit_grid_row_track_count = -auto_placement.min_row_start;
    let auto_row_tracks_size = auto_row_tracks.len();
    for i in 0..negative_implicit_grid_row_track_count {
        let current_row_track_index =
            (negative_implicit_grid_row_track_count - i - 1) as usize % auto_row_tracks_size;
        let auto_row_track = auto_row_tracks[auto_row_tracks_size - current_row_track_index - 1];
        row_tracks.push(GridTrack::new(auto_row_track));
    }
    for explicit_row in &grid_explicit_rows {
        row_tracks.push(GridTrack::new(*explicit_row));
    }
    let forward_rows = auto_placement.max_row_end as usize - grid_explicit_rows.len();
    for i in 0..forward_rows {
        let auto_row_track = auto_row_tracks[i % auto_row_tracks_size];
        row_tracks.push(GridTrack::new(auto_row_track));
    }

    GridTracks {
        column_tracks,
        row_tracks,
    }
}
