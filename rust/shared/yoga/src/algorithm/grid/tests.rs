//! The grid algorithm's own tests: placement, fr/minmax sizing, lines, and nesting. They pin the
//! port's behaviour inside the crate; the exact-engine oracle is the P4 `yoga-rs` driver.

use crate::algorithm::grid::calculate_grid_layout_internal;
use crate::config::Config;
use crate::enums::{Dimension, Direction, SizingMode};
use crate::node::{NodeId, Tree};
use crate::numeric::UNDEFINED;
use crate::style::{GridLine, GridTrackSize, Style, StyleSizeLength};

fn grid_style(columns: Vec<GridTrackSize>, rows: Vec<GridTrackSize>) -> Style {
    let mut style = Style::default();
    style.set_display(crate::enums::Display::Grid);
    style.set_grid_template_columns(columns);
    style.set_grid_template_rows(rows);
    style
}

fn item(width: f32, height: f32) -> Style {
    let mut style = Style::default();
    style.set_dimension(Dimension::Width, StyleSizeLength::points(width));
    style.set_dimension(Dimension::Height, StyleSizeLength::points(height));
    style
}

fn laid_out(mut tree: Tree<'static>, page: NodeId, width: f32, height: f32) -> Tree<'static> {
    calculate_grid_layout_internal(
        &mut tree,
        page,
        width,
        height,
        Direction::Ltr,
        SizingMode::StretchFit,
        SizingMode::StretchFit,
        width,
        height,
        true,
        0,
        0,
    );
    tree
}

/// A pass with indefinite available sizes, the way `calculateLayout(undefined, undefined)` runs
/// a root that hugs its content.
fn laid_out_hugging(mut tree: Tree<'static>, page: NodeId) -> Tree<'static> {
    calculate_grid_layout_internal(
        &mut tree,
        page,
        UNDEFINED,
        UNDEFINED,
        Direction::Ltr,
        SizingMode::StretchFit,
        SizingMode::StretchFit,
        UNDEFINED,
        UNDEFINED,
        true,
        0,
        0,
    );
    tree
}

fn positions(tree: &Tree<'_>, page: NodeId) -> Vec<(f32, f32, f32, f32)> {
    tree.children(page)
        .unwrap()
        .iter()
        .map(|child| {
            let layout = tree.layout(*child).unwrap();
            (
                layout.position(crate::enums::PhysicalEdge::Left),
                layout.position(crate::enums::PhysicalEdge::Top),
                layout.measured_dimension(Dimension::Width),
                layout.measured_dimension(Dimension::Height),
            )
        })
        .collect()
}

#[test]
fn two_fr_columns_split_the_container() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![GridTrackSize::fr(1.0), GridTrackSize::fr(1.0)],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(root, page);
    for _ in 0..2 {
        let child = tree.new_node_with_style(item(10.0, 10.0));
        tree.append_child(page, child);
    }
    let tree = laid_out(tree, page, 300.0, 100.0);
    assert_eq!(
        positions(&tree, page),
        vec![(0.0, 0.0, 10.0, 10.0), (150.0, 0.0, 10.0, 10.0)]
    );
    assert_eq!(
        tree.layout(page)
            .unwrap()
            .measured_dimension(Dimension::Width),
        300.0
    );
}

#[test]
fn fixed_auto_and_percent_tracks_keep_their_sizes() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![
            GridTrackSize::length(40.0),
            GridTrackSize::auto(),
            GridTrackSize::percent(50.0),
        ],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(root, page);
    for _ in 0..3 {
        let child = tree.new_node_with_style(item(10.0, 10.0));
        tree.append_child(page, child);
    }
    let tree = laid_out(tree, page, 200.0, 100.0);
    assert_eq!(
        positions(&tree, page),
        vec![
            (0.0, 0.0, 10.0, 10.0),
            (40.0, 0.0, 10.0, 10.0),
            (50.0, 0.0, 10.0, 10.0)
        ]
    );
}

#[test]
fn an_item_spans_two_columns() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![GridTrackSize::auto(), GridTrackSize::auto()],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(root, page);
    let mut wide = item(10.0, 10.0);
    wide.set_grid_column_start(GridLine::from_integer(1));
    wide.set_grid_column_end(GridLine::span(2));
    let wide = tree.new_node_with_style(wide);
    tree.append_child(page, wide);
    let tree = laid_out(tree, page, 200.0, 100.0);
    assert_eq!(positions(&tree, page), vec![(0.0, 0.0, 10.0, 10.0)]);
}

#[test]
fn negative_and_infinity_lines() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![
            GridTrackSize::length(30.0),
            GridTrackSize::length(30.0),
            GridTrackSize::length(30.0),
        ],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(root, page);
    let mut last = item(10.0, 10.0);
    last.set_grid_column_start(GridLine::from_integer(-1));
    last.set_grid_column_end(GridLine::from_integer(-1));
    let last = tree.new_node_with_style(last);
    tree.append_child(page, last);
    // `Infinity` reaches the fork as `ToInt32(Infinity) = 0`, an integer line, not auto.
    let inf = crate::style::js_to_int32(f64::INFINITY);
    let mut auto_from_inf = item(10.0, 10.0);
    auto_from_inf.set_grid_column_start(GridLine::from_integer(inf));
    auto_from_inf.set_grid_column_end(GridLine::from_integer(inf));
    let auto_from_inf = tree.new_node_with_style(auto_from_inf);
    tree.append_child(page, auto_from_inf);
    let resolved =
        crate::algorithm::grid::ResolvedAutoPlacement::resolve_grid_item_placements(&tree, page);
    let places: Vec<(usize, usize, usize, usize)> = resolved
        .grid_items
        .iter()
        .map(|i| (i.column_start, i.column_end, i.row_start, i.row_end))
        .collect();
    // `-1` is the last line, so the item lands past the explicit grid; the integer `0` of the
    // converted infinity resolves to a line before the grid, which shifts both items by one
    // column through `minColumnStart`.
    assert_eq!(places, vec![(4, 5, 0, 1), (0, 1, 1, 2)]);
    let tree = laid_out(tree, page, 200.0, 100.0);
    assert_eq!(
        positions(&tree, page),
        vec![(100.0, 0.0, 10.0, 10.0), (0.0, 10.0, 10.0, 10.0)]
    );
}

#[test]
fn nested_grid_in_hugging_row() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let row = {
        let mut style = Style::default();
        style.set_flex_direction(crate::enums::FlexDirection::Row);
        style
    };
    let row = tree.new_node_with_style(row);
    tree.append_child(root, row);
    let nested = tree.new_node_with_style(grid_style(
        vec![GridTrackSize::length(20.0), GridTrackSize::length(30.0)],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(row, nested);
    for _ in 0..2 {
        let cell = tree.new_node_with_style(item(10.0, 10.0));
        tree.append_child(nested, cell);
    }
    let tree = laid_out_hugging(tree, row);
    assert_eq!(
        positions(&tree, nested),
        vec![(0.0, 0.0, 10.0, 10.0), (20.0, 0.0, 10.0, 10.0)]
    );
    assert_eq!(
        tree.layout(nested)
            .unwrap()
            .measured_dimension(Dimension::Width),
        50.0
    );
    assert_eq!(
        tree.layout(row)
            .unwrap()
            .measured_dimension(Dimension::Width),
        50.0
    );
}

#[test]
fn absolute_child_is_positioned_by_the_absolute_pass() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![GridTrackSize::length(50.0)],
        vec![GridTrackSize::length(50.0)],
    ));
    tree.append_child(root, page);
    let mut absolute = item(10.0, 10.0);
    absolute.set_position_type(crate::enums::PositionType::Absolute);
    let absolute = tree.new_node_with_style(absolute);
    tree.append_child(page, absolute);
    let tree = laid_out(tree, page, 200.0, 100.0);
    assert_eq!(positions(&tree, page), vec![(0.0, 0.0, 10.0, 10.0)]);
}

#[test]
fn percentage_track_in_definite_container() {
    let mut tree = Tree::new(Config::default());
    let root = tree.new_node_with_style(Style::default());
    let page = tree.new_node_with_style(grid_style(
        vec![GridTrackSize::percent(25.0), GridTrackSize::fr(1.0)],
        vec![GridTrackSize::auto()],
    ));
    tree.append_child(root, page);
    for _ in 0..2 {
        let child = tree.new_node_with_style(item(10.0, 10.0));
        tree.append_child(page, child);
    }
    let tree = laid_out(tree, page, 200.0, 100.0);
    assert_eq!(
        positions(&tree, page),
        vec![(0.0, 0.0, 10.0, 10.0), (50.0, 0.0, 10.0, 10.0)]
    );
}
