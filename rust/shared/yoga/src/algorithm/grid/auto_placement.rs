//! `algorithm/grid/AutoPlacement.h`: the grid item placement algorithm (CSS Grid §8.5) and the
//! resolved placement the sizing pass reads, ported line by line from the pinned fork.

use std::collections::{BTreeMap, HashMap};

use crate::enums::{Align, Display, GridLineType, PositionType};
use crate::node::{NodeId, Tree};
use crate::style::GridLine;

/// `OccupancyGrid`: the column intervals each row already holds.
#[derive(Default)]
pub struct OccupancyGrid {
    pub row_intervals: HashMap<i32, Vec<(i32, i32)>>,
}

impl OccupancyGrid {
    /// `markOccupied`.
    pub fn mark_occupied(&mut self, row_start: i32, row_end: i32, col_start: i32, col_end: i32) {
        for row in row_start..row_end {
            self.row_intervals
                .entry(row)
                .or_default()
                .push((col_start, col_end));
        }
    }

    /// `hasOverlap`.
    pub fn has_overlap(&self, row_start: i32, row_end: i32, col_start: i32, col_end: i32) -> bool {
        for row in row_start..row_end {
            let Some(intervals) = self.row_intervals.get(&row) else {
                continue;
            };
            for interval in intervals {
                if interval.0 < col_end && interval.1 > col_start {
                    return true;
                }
            }
        }
        false
    }
}

/// `GridItemTrackPlacement`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridItemTrackPlacement {
    pub start: i32,
    pub end: i32,
    pub span: i32,
}

impl GridItemTrackPlacement {
    /// `resolveLinePlacement` (CSS Grid §8.3.1 placement errors).
    pub fn resolve_line_placement(
        start_line: GridLine,
        end_line: GridLine,
        explicit_line_count: i32,
    ) -> Self {
        let resolve_negative_line_value = |line_value: i32, explicit_line_count: i32| -> i32 {
            if line_value < 0 {
                explicit_line_count + line_value + 1
            } else {
                line_value
            }
        };

        let mut placement = GridItemTrackPlacement::default();

        // If the placement for a grid item contains two lines
        if start_line.kind == GridLineType::Integer && end_line.kind == GridLineType::Integer {
            // if lines are negative, we count it from the last line. e.g. -1 is the last line
            let normalized_start_line =
                resolve_negative_line_value(start_line.integer, explicit_line_count);
            let normalized_end_line =
                resolve_negative_line_value(end_line.integer, explicit_line_count);
            // and the start line is further end-ward than the end line, swap the two lines.
            if normalized_start_line > normalized_end_line {
                placement.start = normalized_end_line;
                placement.end = normalized_start_line;
                placement.span = placement.end - placement.start;
            }
            // If the start line is equal to the end line, remove the end line.
            else if normalized_start_line == normalized_end_line {
                placement.start = normalized_start_line;
                placement.end = normalized_start_line + 1;
                placement.span = 1;
            } else {
                placement.start = normalized_start_line;
                placement.end = normalized_end_line;
                placement.span = placement.end - placement.start;
            }
        }
        // If the placement contains two spans, remove the one contributed by the end
        // grid-placement property.
        else if start_line.kind == GridLineType::Span && end_line.kind == GridLineType::Span {
            placement.start = 0;
            placement.end = 0;
            placement.span = start_line.integer;
        } else if start_line.kind == GridLineType::Integer && end_line.kind == GridLineType::Span {
            let normalized_start_line =
                resolve_negative_line_value(start_line.integer, explicit_line_count);
            placement.start = normalized_start_line;
            placement.span = end_line.integer;
            placement.end = placement.start + placement.span;
        } else if start_line.kind == GridLineType::Span && end_line.kind == GridLineType::Integer {
            let normalized_end_line =
                resolve_negative_line_value(end_line.integer, explicit_line_count);
            placement.end = normalized_end_line;
            placement.span = start_line.integer;
            placement.start = placement.end - placement.span;
        } else if start_line.kind == GridLineType::Integer {
            let normalized_start_line =
                resolve_negative_line_value(start_line.integer, explicit_line_count);
            placement.start = normalized_start_line;
            placement.span = 1;
            placement.end = placement.start + placement.span;
        } else if start_line.kind == GridLineType::Span {
            placement.span = start_line.integer;
            placement.start = 0;
            placement.end = 0;
        } else if end_line.kind == GridLineType::Integer {
            let normalized_end_line =
                resolve_negative_line_value(end_line.integer, explicit_line_count);
            placement.end = normalized_end_line;
            placement.span = 1;
            placement.start = placement.end - placement.span;
        } else if end_line.kind == GridLineType::Span {
            placement.span = end_line.integer;
            placement.start = 0;
            placement.end = 0;
        } else {
            placement.start = 0;
            placement.end = 0;
            placement.span = 1;
        }

        // we want 0 based indexing, so we subtract 1. Negative values will imply
        // auto implicit grid lines
        placement.start -= 1;
        placement.end -= 1;

        placement
    }
}

/// `AutoPlacement::AutoPlacementItem`.
#[derive(Clone, Copy, Debug)]
pub struct AutoPlacementItem {
    pub column_start: i32,
    pub column_end: i32,
    pub row_start: i32,
    pub row_end: i32,
    pub node: NodeId,
}

impl AutoPlacementItem {
    /// `overlaps`.
    pub fn overlaps(&self, other: &AutoPlacementItem) -> bool {
        self.column_start < other.column_end
            && self.column_end > other.column_start
            && self.row_start < other.row_end
            && self.row_end > other.row_start
    }
}

/// `AutoPlacement`.
#[derive(Default)]
pub struct AutoPlacement {
    pub grid_items: Vec<AutoPlacementItem>,
    pub min_column_start: i32,
    pub min_row_start: i32,
    pub max_column_end: i32,
    pub max_row_end: i32,
}

impl AutoPlacement {
    /// `performAutoPlacement`. Children are the node's layout children in document order.
    pub fn perform_auto_placement(tree: &Tree<'_>, node: NodeId) -> Self {
        let children = layout_children(tree, node);
        let mut grid_items: Vec<AutoPlacementItem> = Vec::with_capacity(children.len());
        let mut placed_items: Vec<NodeId> = Vec::with_capacity(children.len());
        let mut min_column_start = 0;
        let mut min_row_start = 0;
        let mut max_column_end = tree.style(node).unwrap().grid_template_columns().len() as i32;
        let mut max_row_end = tree.style(node).unwrap().grid_template_rows().len() as i32;
        let mut occupancy = OccupancyGrid::default();

        // function to push back a grid item placement and record the min/max column/row
        // start/end
        let record_grid_area = |grid_item_area: AutoPlacementItem,
                                grid_items: &mut Vec<AutoPlacementItem>,
                                placed_items: &mut Vec<NodeId>,
                                occupancy: &mut OccupancyGrid,
                                min_column_start: &mut i32,
                                min_row_start: &mut i32,
                                max_column_end: &mut i32,
                                max_row_end: &mut i32| {
            debug_assert!(
                grid_item_area.column_end > grid_item_area.column_start,
                "Grid item column end must be greater than column start"
            );
            debug_assert!(
                grid_item_area.row_end > grid_item_area.row_start,
                "Grid item row end must be greater than row start"
            );
            grid_items.push(grid_item_area);
            placed_items.push(grid_item_area.node);
            occupancy.mark_occupied(
                grid_item_area.row_start,
                grid_item_area.row_end,
                grid_item_area.column_start,
                grid_item_area.column_end,
            );
            *min_column_start = (*min_column_start).min(grid_item_area.column_start);
            *min_row_start = (*min_row_start).min(grid_item_area.row_start);
            *max_column_end = (*max_column_end).max(grid_item_area.column_end);
            *max_row_end = (*max_row_end).max(grid_item_area.row_end);
        };

        let explicit_column_line_count =
            tree.style(node).unwrap().grid_template_columns().len() as i32 + 1;
        let explicit_row_line_count =
            tree.style(node).unwrap().grid_template_rows().len() as i32 + 1;

        // Step 1: Position anything that's not auto-positioned.
        // In spec level 1, span is always definite. Default is 1.
        // So for grid position to be definite, we need either start or end to be definite.
        for child in &children {
            let style = tree.style(*child).unwrap();
            if style.position_type() == PositionType::Absolute || style.display() == Display::None {
                continue;
            }

            let grid_item_column_start = style.grid_column_start();
            let grid_item_column_end = style.grid_column_end();
            let grid_item_row_start = style.grid_row_start();
            let grid_item_row_end = style.grid_row_end();
            let has_definite_column = grid_item_column_start.kind == GridLineType::Integer
                || grid_item_column_end.kind == GridLineType::Integer;
            let has_definite_row = grid_item_row_start.kind == GridLineType::Integer
                || grid_item_row_end.kind == GridLineType::Integer;

            let has_definite_position = has_definite_column && has_definite_row;

            if has_definite_position {
                let column_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_column_start,
                    grid_item_column_end,
                    explicit_column_line_count,
                );
                let row_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_row_start,
                    grid_item_row_end,
                    explicit_row_line_count,
                );

                let grid_item_area = AutoPlacementItem {
                    column_start: column_placement.start,
                    column_end: column_placement.end,
                    row_start: row_placement.start,
                    row_end: row_placement.end,
                    node: *child,
                };
                record_grid_area(
                    grid_item_area,
                    &mut grid_items,
                    &mut placed_items,
                    &mut occupancy,
                    &mut min_column_start,
                    &mut min_row_start,
                    &mut max_column_end,
                    &mut max_row_end,
                );
            }
        }

        // Step 2: Process the items locked to a given row.
        // Definite row positions only, exclude items with definite column positions.
        let mut row_start_to_column_start_cache: HashMap<i32, i32> = HashMap::new();
        for child in &children {
            let style = tree.style(*child).unwrap();
            if style.position_type() == PositionType::Absolute || style.display() == Display::None {
                continue;
            }

            let grid_item_column_start = style.grid_column_start();
            let grid_item_column_end = style.grid_column_end();
            let grid_item_row_start = style.grid_row_start();
            let grid_item_row_end = style.grid_row_end();
            let has_definite_row = grid_item_row_start.kind == GridLineType::Integer
                || grid_item_row_end.kind == GridLineType::Integer;
            let has_definite_column = grid_item_column_start.kind == GridLineType::Integer
                || grid_item_column_end.kind == GridLineType::Integer;

            if has_definite_row && !has_definite_column {
                let row_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_row_start,
                    grid_item_row_end,
                    explicit_row_line_count,
                );

                let row_start = row_placement.start;
                let row_end = row_placement.end;

                let mut column_start = match row_start_to_column_start_cache.get(&row_start) {
                    Some(cached) => *cached,
                    None => min_column_start,
                };

                let column_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_column_start,
                    grid_item_column_end,
                    explicit_column_line_count,
                );
                let column_span = column_placement.span;
                let mut column_end = column_start + column_span;

                let mut placed = false;
                while !placed {
                    let grid_item_area = AutoPlacementItem {
                        column_start,
                        column_end,
                        row_start,
                        row_end,
                        node: *child,
                    };
                    if occupancy.has_overlap(row_start, row_end, column_start, column_end) {
                        column_start += 1;
                        column_end = column_start + column_span;
                    } else {
                        record_grid_area(
                            grid_item_area,
                            &mut grid_items,
                            &mut placed_items,
                            &mut occupancy,
                            &mut min_column_start,
                            &mut min_row_start,
                            &mut max_column_end,
                            &mut max_row_end,
                        );
                        row_start_to_column_start_cache.insert(row_start, column_end);
                        placed = true;
                    }
                }
            }
        }

        // Step 3: Determine the columns in the implicit grid.
        // TODO: we dont need this loop. we can do it in above steps. But keeping it
        // for now, to match the spec.
        let mut largest_column_span = 1;
        for child in &children {
            let style = tree.style(*child).unwrap();
            if style.position_type() == PositionType::Absolute || style.display() == Display::None {
                continue;
            }

            let grid_item_column_start = style.grid_column_start();
            let grid_item_column_end = style.grid_column_end();

            let has_definite_column = grid_item_column_start.kind == GridLineType::Integer
                || grid_item_column_end.kind == GridLineType::Integer;

            if has_definite_column {
                let column_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_column_start,
                    grid_item_column_end,
                    explicit_column_line_count,
                );

                let column_start = column_placement.start;
                let column_end = column_placement.end;

                min_column_start = min_column_start.min(column_start);
                max_column_end = max_column_end.max(column_end);
            } else {
                let column_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_column_start,
                    grid_item_column_end,
                    explicit_column_line_count,
                );
                largest_column_span = largest_column_span.max(column_placement.span);
            }
        }

        // If largest span is larger than current grid width, extend the end
        let current_grid_width = max_column_end - min_column_start;
        if largest_column_span > current_grid_width {
            max_column_end = min_column_start + largest_column_span;
        }

        // Step 4: Position the remaining grid items.
        let mut auto_placement_cursor = [min_column_start, min_row_start];
        for child in &children {
            let style = tree.style(*child).unwrap();
            if style.position_type() == PositionType::Absolute || style.display() == Display::None {
                continue;
            }

            if !placed_items.contains(child) {
                let grid_item_column_start = style.grid_column_start();
                let grid_item_column_end = style.grid_column_end();
                let has_definite_column = grid_item_column_start.kind == GridLineType::Integer
                    || grid_item_column_end.kind == GridLineType::Integer;

                let grid_item_row_start = style.grid_row_start();
                let grid_item_row_end = style.grid_row_end();
                let has_definite_row = grid_item_row_start.kind == GridLineType::Integer
                    || grid_item_row_end.kind == GridLineType::Integer;

                let column_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_column_start,
                    grid_item_column_end,
                    explicit_column_line_count,
                );
                let row_placement = GridItemTrackPlacement::resolve_line_placement(
                    grid_item_row_start,
                    grid_item_row_end,
                    explicit_row_line_count,
                );

                // If the item has a definite column position:
                if has_definite_column {
                    let column_start = column_placement.start;
                    let column_end = column_placement.end;

                    // Set cursor column position to item's column-start line
                    let previous_column_position = auto_placement_cursor[0];
                    auto_placement_cursor[0] = column_start;

                    // If this is less than previous column position, increment row
                    if auto_placement_cursor[0] < previous_column_position {
                        auto_placement_cursor[1] += 1;
                    }

                    // Find a row position where the item doesn't overlap occupied cells
                    let mut found_position = false;
                    let row_span = row_placement.span;
                    while !found_position {
                        let proposed_row_start = auto_placement_cursor[1];
                        let proposed_row_end = proposed_row_start + row_span;

                        // Check for overlaps with already placed items
                        let proposed_placement = AutoPlacementItem {
                            column_start,
                            column_end,
                            row_start: proposed_row_start,
                            row_end: proposed_row_end,
                            node: *child,
                        };

                        if occupancy.has_overlap(
                            proposed_row_start,
                            proposed_row_end,
                            column_start,
                            column_end,
                        ) {
                            auto_placement_cursor[1] += 1;
                        } else {
                            record_grid_area(
                                proposed_placement,
                                &mut grid_items,
                                &mut placed_items,
                                &mut occupancy,
                                &mut min_column_start,
                                &mut min_row_start,
                                &mut max_column_end,
                                &mut max_row_end,
                            );
                            found_position = true;
                        }
                    }
                }
                // If the item has an automatic grid position in both axes:
                else if !has_definite_row && !has_definite_column {
                    let item_column_span = column_placement.span;
                    let item_row_span = row_placement.span;

                    let mut found_position = false;
                    while !found_position {
                        // Try to find a position starting from current cursor position
                        while auto_placement_cursor[0] + item_column_span <= max_column_end {
                            let column_start = auto_placement_cursor[0];
                            let column_end = column_start + item_column_span;
                            let row_start = auto_placement_cursor[1];
                            let row_end = row_start + item_row_span;

                            let proposed_placement = AutoPlacementItem {
                                column_start,
                                column_end,
                                row_start,
                                row_end,
                                node: *child,
                            };

                            if occupancy.has_overlap(row_start, row_end, column_start, column_end) {
                                auto_placement_cursor[0] += 1;
                            } else {
                                record_grid_area(
                                    proposed_placement,
                                    &mut grid_items,
                                    &mut placed_items,
                                    &mut occupancy,
                                    &mut min_column_start,
                                    &mut min_row_start,
                                    &mut max_column_end,
                                    &mut max_row_end,
                                );
                                found_position = true;
                                break;
                            }
                        }

                        if !found_position {
                            // Cursor column position + span would overflow, move to next row
                            auto_placement_cursor[1] += 1;
                            auto_placement_cursor[0] = min_column_start;
                        }
                    }
                }
            }
        }

        AutoPlacement {
            grid_items,
            min_column_start,
            min_row_start,
            max_column_end,
            max_row_end,
        }
    }
}

/// `Node::getLayoutChildren`: the node's children in document order, absolute ones included.
fn layout_children(tree: &Tree<'_>, node: NodeId) -> Vec<NodeId> {
    tree.children(node)
        .map(|children| children.to_vec())
        .unwrap_or_default()
}

/// `GridItem`.
#[derive(Clone, Debug)]
pub struct GridItem {
    pub column_start: usize,
    pub column_end: usize,
    pub row_start: usize,
    pub row_end: usize,
    pub node: NodeId,
    /// additional space added to align baselines
    /// https://www.w3.org/TR/css-grid-1/#algo-baseline-shims
    pub baseline_shim: f32,
    // Flags used for optimisations in TrackSizing
    pub crosses_intrinsic_row: bool,
    pub crosses_intrinsic_column: bool,
    pub crosses_flexible_row: bool,
    pub crosses_flexible_column: bool,
}

impl GridItem {
    pub fn new(
        column_start: usize,
        column_end: usize,
        row_start: usize,
        row_end: usize,
        node: NodeId,
    ) -> Self {
        GridItem {
            column_start,
            column_end,
            row_start,
            row_end,
            node,
            baseline_shim: 0.0,
            crosses_intrinsic_row: false,
            crosses_intrinsic_column: false,
            crosses_flexible_row: false,
            crosses_flexible_column: false,
        }
    }

    /// `crossesIntrinsicTrack`.
    pub fn crosses_intrinsic_track(&self, dimension: crate::enums::Dimension) -> bool {
        if dimension == crate::enums::Dimension::Width {
            self.crosses_intrinsic_column
        } else {
            self.crosses_intrinsic_row
        }
    }

    /// `crossesFlexibleTrack`.
    pub fn crosses_flexible_track(&self, dimension: crate::enums::Dimension) -> bool {
        if dimension == crate::enums::Dimension::Width {
            self.crosses_flexible_column
        } else {
            self.crosses_flexible_row
        }
    }
}

/// `BaselineItemGroups`: items grouped by their starting row. The C++ holds `GridItem*`; this
/// port holds indices into `ResolvedAutoPlacement::grid_items`, which is the same grouping.
pub type BaselineItemGroups = BTreeMap<usize, Vec<usize>>;

/// `ResolvedAutoPlacement`.
pub struct ResolvedAutoPlacement {
    pub grid_items: Vec<GridItem>,
    pub baseline_item_groups: BaselineItemGroups,
    pub min_column_start: i32,
    pub min_row_start: i32,
    pub max_column_end: i32,
    pub max_row_end: i32,
}

impl ResolvedAutoPlacement {
    /// `resolveGridItemPlacements`: offsets column and row so they start at index 0.
    /// `processDimensions` is not called here (it lives with P2's calculate module); the grid
    /// layout calls it for every item before any track is sized, the same order the C++ reads.
    pub fn resolve_grid_item_placements(tree: &Tree<'_>, node: NodeId) -> Self {
        let auto_placement = AutoPlacement::perform_auto_placement(tree, node);

        let min_column_start = auto_placement.min_column_start;
        let min_row_start = auto_placement.min_row_start;
        let max_column_end = auto_placement.max_column_end;
        let max_row_end = auto_placement.max_row_end;

        let mut resolved_areas: Vec<GridItem> = Vec::with_capacity(auto_placement.grid_items.len());
        let mut baseline_groups: BaselineItemGroups = BTreeMap::new();
        let align_items = tree.style(node).unwrap().align_items();

        for placement in &auto_placement.grid_items {
            resolved_areas.push(GridItem::new(
                (placement.column_start - min_column_start) as usize,
                (placement.column_end - min_column_start) as usize,
                (placement.row_start - min_row_start) as usize,
                (placement.row_end - min_row_start) as usize,
                placement.node,
            ));

            let item = resolved_areas.last().unwrap();
            let mut align_self = tree.style(item.node).unwrap().align_self();
            if align_self == Align::Auto {
                align_self = align_items;
            }
            let spans_one_row = (item.row_end - item.row_start) == 1;
            if align_self == Align::Baseline && spans_one_row {
                let index = resolved_areas.len() - 1;
                baseline_groups
                    .entry(item.row_start)
                    .or_default()
                    .push(index);
            }
        }

        ResolvedAutoPlacement {
            grid_items: resolved_areas,
            baseline_item_groups: baseline_groups,
            min_column_start,
            min_row_start,
            max_column_end,
            max_row_end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::enums::{Display, FlexDirection, PositionType};
    use crate::node::Tree;
    use crate::style::{GridTrackSize, Style, StyleSizeLength};

    fn frame() -> Style {
        let mut style = Style::default();
        style.set_flex_direction(FlexDirection::Row);
        style
    }

    fn tree_with(children: Vec<Style>) -> (Tree<'static>, NodeId) {
        let mut tree = Tree::new(Config::default());
        let root = tree.new_node_with_style(frame());
        let page = tree.new_node_with_style(frame());
        tree.append_child(root, page);
        for style in children {
            let child = tree.new_node_with_style(style);
            tree.append_child(page, child);
        }
        (tree, page)
    }

    fn grid_child(
        column_start: GridLine,
        column_end: GridLine,
        row_start: GridLine,
        row_end: GridLine,
    ) -> Style {
        let mut style = frame();
        style.set_grid_column_start(column_start);
        style.set_grid_column_end(column_end);
        style.set_grid_row_start(row_start);
        style.set_grid_row_end(row_end);
        style
    }

    #[test]
    fn resolve_line_placement_matches_the_cpp_table() {
        use crate::style::GridLine;
        let p = GridItemTrackPlacement::resolve_line_placement(
            GridLine::from_integer(2),
            GridLine::from_integer(-1),
            4,
        );
        assert_eq!((p.start, p.end, p.span), (1, 3, 2));

        let p = GridItemTrackPlacement::resolve_line_placement(
            GridLine::from_integer(-1),
            GridLine::from_integer(-2),
            4,
        );
        assert_eq!((p.start, p.end, p.span), (2, 3, 1));

        let p = GridItemTrackPlacement::resolve_line_placement(
            GridLine::from_integer(3),
            GridLine::span(2),
            4,
        );
        assert_eq!((p.start, p.end, p.span), (2, 4, 2));

        let p = GridItemTrackPlacement::resolve_line_placement(
            GridLine::span(3),
            GridLine::from_integer(2),
            4,
        );
        assert_eq!((p.start, p.end, p.span), (-2, 1, 3));

        let p =
            GridItemTrackPlacement::resolve_line_placement(GridLine::auto(), GridLine::auto(), 4);
        assert_eq!((p.start, p.end, p.span), (-1, -1, 1));
    }

    #[test]
    fn definite_items_are_placed_and_grid_bounds_grow() {
        use crate::style::GridLine;
        let (tree, page) = tree_with(vec![
            grid_child(
                GridLine::from_integer(1),
                GridLine::from_integer(3),
                GridLine::from_integer(1),
                GridLine::from_integer(2),
            ),
            grid_child(
                GridLine::from_integer(3),
                GridLine::from_integer(4),
                GridLine::from_integer(1),
                GridLine::from_integer(3),
            ),
        ]);
        let resolved = ResolvedAutoPlacement::resolve_grid_item_placements(&tree, page);
        assert_eq!(resolved.grid_items.len(), 2);
        assert_eq!(
            (
                resolved.grid_items[0].column_start,
                resolved.grid_items[0].column_end,
                resolved.grid_items[0].row_start,
                resolved.grid_items[0].row_end
            ),
            (0, 2, 0, 1)
        );
        assert_eq!(
            (
                resolved.grid_items[1].column_start,
                resolved.grid_items[1].column_end,
                resolved.grid_items[1].row_start,
                resolved.grid_items[1].row_end
            ),
            (2, 3, 0, 2)
        );
        assert_eq!(resolved.max_column_end, 3);
        assert_eq!(resolved.max_row_end, 2);
    }

    #[test]
    fn auto_items_wrap_in_document_order() {
        use crate::style::GridLine;
        let mut auto = frame();
        auto.set_grid_column_start(GridLine::auto());
        auto.set_grid_column_end(GridLine::auto());
        // Explicit grid of two columns makes the auto cursor wrap after two items.
        let mut explicit = frame();
        explicit.set_grid_template_columns(vec![GridTrackSize::auto(), GridTrackSize::auto()]);
        let mut tree = Tree::new(Config::default());
        let root = tree.new_node_with_style(frame());
        let page = tree.new_node_with_style(explicit);
        tree.append_child(root, page);
        for _ in 0..3 {
            let child = tree.new_node_with_style(auto.clone());
            tree.append_child(page, child);
        }
        let resolved = ResolvedAutoPlacement::resolve_grid_item_placements(&tree, page);
        let places: Vec<(usize, usize, usize, usize)> = resolved
            .grid_items
            .iter()
            .map(|i| (i.column_start, i.column_end, i.row_start, i.row_end))
            .collect();
        assert_eq!(places, vec![(0, 1, 0, 1), (1, 2, 0, 1), (0, 1, 1, 2)]);
    }

    #[test]
    fn absolute_and_hidden_children_are_skipped() {
        use crate::style::GridLine;
        let mut absolute = frame();
        absolute.set_position_type(PositionType::Absolute);
        let mut hidden = frame();
        hidden.set_display(Display::None);
        let (tree, page) = tree_with(vec![absolute, hidden]);
        let resolved = ResolvedAutoPlacement::resolve_grid_item_placements(&tree, page);
        assert!(resolved.grid_items.is_empty());
        let _ = StyleSizeLength::auto();
        let _ = GridLine::from_integer(1);
    }
}
