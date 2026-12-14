//! Pattern fills from `canvas/fills.ts`: `patternTileLayout`, `recordPatternSource`,
//! `resolvePatternSource`, and `applyPatternFill`.

use std::collections::HashSet;

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Fill, JsString, PatternAlignment, PatternTileType, SceneNode, Vector};
use skia_safe::{FilterMode, Picture, PictureRecorder, Rect, TileMode};

use crate::SkiaState;
use crate::fills::{
    PaintFillsOptions, draw_node_fill, draw_vector_multi_style_fills_with_stack,
    paint_fills_with_options,
};
use crate::images::draw_off_output_grid;

/// `PatternTileLayout` (`canvas/fills.ts:191`).
#[derive(Clone, Debug, PartialEq)]
pub struct PatternTileLayout {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub positions: Vec<Vector>,
}

fn pattern_alignment_offset(alignment: Option<PatternAlignment>, tile: f64) -> f64 {
    match alignment {
        Some(PatternAlignment::Center) => -tile / 2.0,
        Some(PatternAlignment::End) => -tile,
        _ => 0.0,
    }
}

/// `patternTileLayout(source, fill)` (`canvas/fills.ts:216`).
pub fn pattern_tile_layout(source: &SceneNode, fill: &Fill) -> PatternTileLayout {
    let scale = match fill.scale.value().copied() {
        Some(s) if s > 0.0 => s,
        _ => 1.0,
    };
    let spacing = fill
        .pattern_spacing
        .value()
        .cloned()
        .unwrap_or(Vector { x: 0.0, y: 0.0 });
    let scaled_width = num(&source.width) * scale;
    let scaled_height = num(&source.height) * scale;
    let gap_x = scaled_width * spacing.x;
    let gap_y = scaled_height * spacing.y;
    let width = scaled_width + gap_x;
    let height = scaled_height + gap_y;
    let x = pattern_alignment_offset(fill.horizontal_alignment.value().copied(), width);
    let y = pattern_alignment_offset(fill.vertical_alignment.value().copied(), height);
    let mut positions = vec![Vector { x: 0.0, y: 0.0 }];

    match fill.pattern_tile_type.value().copied() {
        Some(PatternTileType::HorizontalHexagonal) => {
            positions.push(Vector {
                x: width / 2.0,
                y: height / 2.0,
            });
        }
        Some(PatternTileType::VerticalHexagonal) => {
            positions.push(Vector {
                x: width / 2.0,
                y: -height / 2.0,
            });
        }
        _ => {}
    }

    PatternTileLayout {
        x,
        y,
        width,
        height,
        scale,
        positions,
    }
}

fn resolve_pattern_source<'g>(graph: &'g Graph, source_id: &JsString) -> Option<&'g SceneNode> {
    if let Some(direct) = graph.node(source_id) {
        return Some(direct);
    }
    graph.nodes().find(|node| {
        node.source
            .value()
            .and_then(|s| s.id.as_ref())
            .is_some_and(|id| id == source_id)
    })
}

fn wrap_period(value: f64, size: f64) -> f64 {
    ((value % size) + size) % size
}

/// `recordPatternSource(r, source, graph, layout, patternStack)` (`canvas/fills.ts:238`).
pub fn record_pattern_source(
    state: &mut SkiaState,
    source: &SceneNode,
    graph: &Graph,
    layout: &PatternTileLayout,
    pattern_stack: &mut HashSet<JsString>,
) -> Option<Picture> {
    let width = layout.width;
    let height = layout.height;
    let bounds = Rect::from_ltrb(0.0, 0.0, width as f32, height as f32);
    let mut recorder = PictureRecorder::new();
    let canvas = recorder.begin_recording(bounds, false);

    let origin_x = wrap_period(layout.x, width);
    let origin_y = wrap_period(layout.y, height);
    let source_width = num(&source.width) * layout.scale;
    let source_height = num(&source.height) * layout.scale;
    let source_fills = source.fills.value().map_or(&[][..], Vec::as_slice);

    for position in &layout.positions {
        for turn_x in [-1.0_f64, 0.0, 1.0] {
            for turn_y in [-1.0_f64, 0.0, 1.0] {
                let x = origin_x + position.x + turn_x * width;
                let y = origin_y + position.y + turn_y * height;
                if x + source_width <= 0.0 || x >= width || y + source_height <= 0.0 || y >= height
                {
                    continue;
                }
                canvas.save();
                canvas.translate((x as f32, y as f32));
                canvas.scale((layout.scale as f32, layout.scale as f32));
                if !draw_vector_multi_style_fills_with_stack(
                    state,
                    canvas,
                    source,
                    graph,
                    pattern_stack,
                ) {
                    paint_fills_with_options(
                        state,
                        source_fills,
                        source,
                        graph,
                        &mut |state, source_fill| {
                            draw_node_fill(state, canvas, source, source_fill);
                        },
                        PaintFillsOptions {
                            bind_to_node_fills: true,
                            pattern_stack: Some(pattern_stack),
                            canvas: Some(canvas),
                            clip: None,
                        },
                    );
                }
                canvas.restore();
            }
        }
    }

    recorder.finish_recording_as_picture(None)
}

/// `applyPatternFill(r, fill, node, graph, patternStack)` (`canvas/fills.ts:373`).
pub fn apply_pattern_fill(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
    pattern_stack: &mut HashSet<JsString>,
) -> bool {
    let Some(source_id) = fill.source_node_id.value() else {
        return false;
    };
    if node.id.value() == Some(source_id) {
        return false;
    }
    if node
        .source
        .value()
        .and_then(|s| s.id.as_ref())
        .is_some_and(|id| id == source_id)
    {
        return false;
    }
    let Some(source) = resolve_pattern_source(graph, source_id) else {
        return false;
    };
    if num(&source.width) <= 0.0 || num(&source.height) <= 0.0 {
        return false;
    }
    let Some(source_node_id) = source.id.value().cloned() else {
        return false;
    };
    if pattern_stack.contains(&source_node_id) {
        return false;
    }

    pattern_stack.insert(source_node_id.clone());
    let layout = pattern_tile_layout(source, fill);
    let picture = draw_off_output_grid(state, |state| {
        record_pattern_source(state, source, graph, &layout, pattern_stack)
    });
    pattern_stack.remove(&source_node_id);

    let Some(picture) = picture else {
        return false;
    };
    let tile_rect = Rect::from_ltrb(0.0, 0.0, layout.width as f32, layout.height as f32);
    let shader = picture.to_shader(
        (TileMode::Repeat, TileMode::Repeat),
        FilterMode::Linear,
        None,
        Some(&tile_rect),
    );
    state.paints.fill.set_shader(shader);
    true
}
