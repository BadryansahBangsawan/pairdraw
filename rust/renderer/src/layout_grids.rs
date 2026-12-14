//! `canvas/layout-grids.ts`: Figma's layout grids, drawn over a frame when the canvas shows
//! them (slice R10). The section geometry is `scene_graph::scene::layout`'s port of
//! `packages/scene-graph/src/layout/guides.ts`.

use scene_graph::scene::layout::{layout_grid_count, layout_guide_sections};
use scene_graph::scene::values::num;
use scene_graph::types::{
    Color, Field, LayoutGrid, LayoutGridAlignment, LayoutGridPattern, SceneNode,
};
use skia_safe::{Canvas, Color4f, Rect};

use crate::SkiaState;

/// `SELECTION_COLOR` (`core/src/constants.ts`), the colour a grid without one draws in.
const SELECTION_COLOR: Color = Color {
    r: 0.23,
    g: 0.51,
    b: 0.96,
    a: 1.0,
};

/// What `gridGeometry(grid)` keeps for the drawing: the pattern, the square grid's offset and
/// size, and the colour.
struct GridGeometry {
    pattern: LayoutGridPattern,
    offset: f64,
    section_size: f64,
    color: Color,
}

fn or0(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

/// `rawGridPattern(grid)` (`layout-grids.ts:46`).
fn raw_grid_pattern(grid: &LayoutGrid) -> LayoutGridPattern {
    match grid.pattern.value() {
        Some(pattern @ (LayoutGridPattern::Grid | LayoutGridPattern::Rows)) => *pattern,
        _ => LayoutGridPattern::Columns,
    }
}

/// `rawGridAlignment(grid)`: `alignment ?? type`, then MIN for anything not CENTER/MAX/STRETCH.
fn raw_grid_alignment(grid: &LayoutGrid) -> LayoutGridAlignment {
    let value = grid
        .alignment
        .value()
        .copied()
        .or_else(|| grid.type_.value().copied());
    match value {
        Some(
            value @ (LayoutGridAlignment::Center
            | LayoutGridAlignment::Max
            | LayoutGridAlignment::Stretch),
        ) => value,
        _ => LayoutGridAlignment::Min,
    }
}

/// `gridGeometry(grid)` (`layout-grids.ts:56`): the grid to draw, or `None` when it draws none.
fn grid_geometry(grid: &LayoutGrid) -> Option<GridGeometry> {
    if grid.visible.value() == Some(&false) {
        return None;
    }
    // An Auto count stays as it is: the sections drawn are as many as fit.
    let count = layout_grid_count(grid);
    let section_size = or0(&grid.section_size);
    let alignment = raw_grid_alignment(grid);
    let pattern = raw_grid_pattern(grid);
    if count <= 0.0 {
        return None;
    }
    if pattern == LayoutGridPattern::Grid && section_size <= 0.0 {
        return None;
    }
    if alignment != LayoutGridAlignment::Stretch && section_size <= 0.0 {
        return None;
    }
    Some(GridGeometry {
        pattern,
        offset: or0(&grid.offset),
        section_size,
        color: grid.color.value().cloned().unwrap_or(Color {
            a: 0.1,
            ..SELECTION_COLOR
        }),
    })
}

fn draw_rect(state: &mut SkiaState, canvas: &Canvas, rect: Rect) {
    canvas.draw_rect(rect, &state.paints.aux_fill);
}

/// `drawSquareGrid` (`layout-grids.ts:110`): one-pixel lines every `sectionSize`, from `offset`.
fn draw_square_grid(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, grid: &GridGeometry) {
    let width = num(&node.width);
    let height = num(&node.height);
    let mut x = grid.offset;
    while x < width {
        draw_rect(
            state,
            canvas,
            Rect::new(x as f32, 0.0, (x + 1.0) as f32, height as f32),
        );
        x += grid.section_size;
    }
    let mut y = grid.offset;
    while y < height {
        draw_rect(
            state,
            canvas,
            Rect::new(0.0, y as f32, width as f32, (y + 1.0) as f32),
        );
        y += grid.section_size;
    }
}

/// `drawLayoutGrids(r, canvas, node, overlays)` (`layout-grids.ts:117`): the `layoutGrids` the
/// node models, when the canvas's View › Layout grids switch is on.
pub fn draw_layout_grids(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    show_layout_grids: bool,
) {
    if !show_layout_grids {
        return;
    }
    let grids = node.layout_grids.value().map_or(&[][..], Vec::as_slice);
    for grid_item in grids {
        let Some(grid) = grid_geometry(grid_item) else {
            continue;
        };
        state.paints.aux_fill.set_color4f(
            Color4f::new(
                grid.color.r as f32,
                grid.color.g as f32,
                grid.color.b as f32,
                grid.color.a as f32,
            ),
            None,
        );
        match grid.pattern {
            LayoutGridPattern::Grid => draw_square_grid(state, canvas, node, &grid),
            // `drawRowGrid`: each section crosses the node's width.
            LayoutGridPattern::Rows => {
                let width = num(&node.width);
                for section in layout_guide_sections(node, grid_item) {
                    draw_rect(
                        state,
                        canvas,
                        Rect::new(0.0, section.start as f32, width as f32, section.end as f32),
                    );
                }
            }
            // `drawColumnGrid`: each section crosses the node's height; a pattern the TS type
            // reads as neither GRID nor ROWS draws as columns there.
            LayoutGridPattern::Columns | LayoutGridPattern::Stripes => {
                let height = num(&node.height);
                for section in layout_guide_sections(node, grid_item) {
                    draw_rect(
                        state,
                        canvas,
                        Rect::new(section.start as f32, 0.0, section.end as f32, height as f32),
                    );
                }
            }
        }
    }
}
