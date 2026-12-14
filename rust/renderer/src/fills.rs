//! `canvas/fills.ts`: a layer's fills, and the shape they draw on.

use scene_graph::scene::Graph;
use scene_graph::types::{Fill, SceneNode};
use skia_safe::{Canvas, Color4f};

use crate::SkiaState;
use crate::blend::set_paint_blend_mode;
use crate::colors::resolve_fill_color;
use crate::shapes::{draw_outline, node_outline};

/// `paintFills(r, fills, node, graph, draw, options)` (`fills.ts:63`): every visible fill, with
/// its colour, its opacity and its blend mode set on the shared fill paint while `draw` runs.
///
/// R4 adds the noise grain, the pattern stack and the per-region fills of
/// `drawVectorMultiStyleFills`; the fills a slice cannot draw yet draw nothing, as one whose
/// shader Skia cannot build does.
pub fn paint_fills(
    state: &mut SkiaState,
    fills: &[Fill],
    node: &SceneNode,
    graph: &Graph,
    draw: &mut dyn FnMut(&mut SkiaState, &Fill),
) {
    for (index, fill) in fills.iter().enumerate() {
        if !fill.visible {
            continue;
        }
        if !apply_fill(state, fill, index, node, graph) {
            continue;
        }
        state.paints.fill.set_alpha_f(fill.opacity as f32);
        let blend = fill.blend_mode.value().map(|mode| mode.as_str());
        set_paint_blend_mode(&mut state.paints.fill, blend);
        draw(state, fill);
        state.paints.fill.set_shader(None);
        state
            .paints
            .fill
            .set_blend_mode(skia_safe::BlendMode::SrcOver);
    }
}

/// `drawNodeFill(r, canvas, node, fill)` (`fills.ts:146`): a fill on the layer's own outline.
pub fn draw_node_fill(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, _fill: &Fill) {
    let kind = node.type_.value().map_or("", |kind| kind.as_str());
    match kind {
        // `renderText` draws a text's glyphs (R6).
        "TEXT" => {}
        // A line draws no fill.
        "LINE" => {}
        _ => {
            let outline = node_outline(node, 0.0);
            draw_outline(canvas, &outline, &state.paints.fill);
        }
    }
}

/// `applyFill(r, fill, node, graph, fillIndex, patternStack)` (`fills.ts:153`): sets the shared
/// fill paint up for `fill` and reports whether it has something to draw.
pub fn apply_fill(
    state: &mut SkiaState,
    fill: &Fill,
    fill_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    state.paints.fill.set_shader(None);
    if fill.type_.as_str() == "SOLID" {
        let color = resolve_fill_color(fill, fill_index, node, graph);
        state.paints.fill.set_color4f(
            Color4f::new(
                color.r as f32,
                color.g as f32,
                color.b as f32,
                color.a as f32,
            ),
            None,
        );
        return true;
    }
    // R4 draws gradients (`applyGradientFill`), image fills (`applyImageFill`), the user's shader
    // fills (`drawUserShaderFill`), patterns (`applyPatternFill`) and mesh fills
    // (`applyMeshFill`); each sets the paint's shader and returns true there.
    false
}
