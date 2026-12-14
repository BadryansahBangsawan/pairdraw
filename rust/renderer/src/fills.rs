//! `canvas/fills.ts`: a layer's fills, and the shape they draw on.

use std::collections::HashSet;

use scene_graph::scene::Graph;
use scene_graph::types::{Color, Fill, JsString, SceneNode};
use skia_safe::{Canvas, Color4f};

use crate::SkiaState;
use crate::blend::set_paint_blend_mode;
use crate::colors::{resolve_fill_color, resolve_fill_color_in_document_space};
use crate::gradients::{apply_gradient_fill, apply_mesh_fill};
use crate::images::{apply_image_fill, draw_user_shader_fill};
use crate::noise::{noise_effect_of, render_figma_noise_effects};
use crate::patterns::apply_pattern_fill;
use crate::shapes::{clip_node_shape, draw_outline, get_fill_geometry, node_outline};

/// The closure a noise fill's grain clips to (`PaintFillsOptions.clip`).
pub type NoiseClip<'a> = dyn Fn(&mut SkiaState, &Canvas) + 'a;

/// `PaintFillsOptions` (`canvas/fills.ts:18`).
pub struct PaintFillsOptions<'a> {
    pub bind_to_node_fills: bool,
    pub pattern_stack: Option<&'a mut HashSet<JsString>>,
    /// The canvas a noise fill grains; without it the fill stays its own colour.
    pub canvas: Option<&'a Canvas>,
    /// Clips a noise fill's grain: the layer's shape unless the fill covers only one of its paths.
    pub clip: Option<&'a NoiseClip<'a>>,
}

impl Default for PaintFillsOptions<'_> {
    fn default() -> Self {
        Self {
            bind_to_node_fills: true,
            pattern_stack: None,
            canvas: None,
            clip: None,
        }
    }
}

fn draw_noise_fill_grain(
    state: &mut SkiaState,
    fill: &Fill,
    color: Color,
    node: &SceneNode,
    canvas: Option<&Canvas>,
    clip: Option<&NoiseClip<'_>>,
) -> bool {
    if fill.type_.as_str() != "NOISE" {
        return false;
    }
    let Some(canvas) = canvas else {
        return false;
    };
    let kind = node.type_.value().map_or("", |k| k.as_str());
    if kind == "TEXT" || kind == "LINE" {
        return false;
    }
    let effect = noise_effect_of(fill, color);
    let blend = fill.blend_mode.value().map(|m| m.as_str());
    match clip {
        Some(clip_fn) => render_figma_noise_effects(
            state,
            canvas,
            node,
            clip_fn,
            &[effect],
            Some(fill.opacity),
            blend,
        ),
        None => render_figma_noise_effects(
            state,
            canvas,
            node,
            |state, target| {
                let _ = clip_node_shape(state, target, node);
            },
            &[effect],
            Some(fill.opacity),
            blend,
        ),
    }
}

/// `paintFills(r, fills, node, graph, draw)` (`fills.ts:63`) with default options.
pub fn paint_fills(
    state: &mut SkiaState,
    fills: &[Fill],
    node: &SceneNode,
    graph: &Graph,
    draw: &mut dyn FnMut(&mut SkiaState, &Fill),
) {
    paint_fills_with_options(
        state,
        fills,
        node,
        graph,
        draw,
        PaintFillsOptions::default(),
    );
}

/// `paintFills(r, fills, node, graph, draw, options)` (`fills.ts:63`): every visible fill, with
/// its colour, its opacity, its blend mode, and noise grain when `canvas` is supplied.
pub fn paint_fills_with_options(
    state: &mut SkiaState,
    fills: &[Fill],
    node: &SceneNode,
    graph: &Graph,
    draw: &mut dyn FnMut(&mut SkiaState, &Fill),
    mut options: PaintFillsOptions<'_>,
) {
    let mut local_stack = HashSet::new();
    let kind = node.type_.value().map_or("", |k| k.as_str());
    for (index, fill) in fills.iter().enumerate() {
        if !fill.visible {
            continue;
        }
        let fill_index = if options.bind_to_node_fills {
            index
        } else {
            usize::MAX
        };

        if fill.type_.as_str() == "NOISE" {
            let can_grain = options.canvas.is_some() && kind != "TEXT" && kind != "LINE";
            if can_grain {
                let color = resolve_fill_color_in_document_space(fill, fill_index, node, graph);
                if draw_noise_fill_grain(state, fill, color, node, options.canvas, options.clip) {
                    state.paints.fill.set_shader(None);
                    state
                        .paints
                        .fill
                        .set_blend_mode(skia_safe::BlendMode::SrcOver);
                    continue;
                }
            }
            let drawn = resolve_fill_color(fill, fill_index, node, graph);
            state.paints.fill.set_shader(None);
            state.paints.fill.set_color4f(
                Color4f::new(
                    drawn.r as f32,
                    drawn.g as f32,
                    drawn.b as f32,
                    drawn.a as f32,
                ),
                None,
            );
            state.paints.fill.set_alpha_f(fill.opacity as f32);
            let blend = fill.blend_mode.value().map(|mode| mode.as_str());
            set_paint_blend_mode(&mut state.blenders, &mut state.paints.fill, blend);
            draw(state, fill);
            state.paints.fill.set_shader(None);
            state
                .paints
                .fill
                .set_blend_mode(skia_safe::BlendMode::SrcOver);
            continue;
        }

        let applied = match options.pattern_stack.as_deref_mut() {
            Some(stack) => apply_fill_with_stack(state, fill, fill_index, node, graph, stack),
            None => apply_fill_with_stack(state, fill, fill_index, node, graph, &mut local_stack),
        };
        if !applied {
            continue;
        }
        state.paints.fill.set_alpha_f(fill.opacity as f32);
        let blend = fill.blend_mode.value().map(|mode| mode.as_str());
        set_paint_blend_mode(&mut state.blenders, &mut state.paints.fill, blend);
        draw(state, fill);
        state.paints.fill.set_shader(None);
        state
            .paints
            .fill
            .set_blend_mode(skia_safe::BlendMode::SrcOver);
    }
}

/// `drawNodeFill(r, canvas, node, fill)` (`fills.ts:146`): a fill on the layer's own outline.
pub fn draw_node_fill(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, fill: &Fill) {
    let kind = node.type_.value().map_or("", |kind| kind.as_str());
    match kind {
        // `renderText` draws a text's glyphs (`canvas/text/index.ts`).
        "TEXT" => crate::text::render_text(state, canvas, node, Some(fill)),
        // A line draws no fill.
        "LINE" => {}
        _ => {
            if let Ok(outline) = node_outline(state, node, 0.0) {
                draw_outline(canvas, &outline, &state.paints.fill);
            }
        }
    }
}

/// `applyFill(r, fill, node, graph, fillIndex)` (`fills.ts:153`).
pub fn apply_fill(
    state: &mut SkiaState,
    fill: &Fill,
    fill_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let mut stack = HashSet::new();
    apply_fill_with_stack(state, fill, fill_index, node, graph, &mut stack)
}

/// `applyFill(r, fill, node, graph, fillIndex, patternStack)` (`fills.ts:153`).
pub fn apply_fill_with_stack(
    state: &mut SkiaState,
    fill: &Fill,
    fill_index: usize,
    node: &SceneNode,
    graph: &Graph,
    pattern_stack: &mut HashSet<JsString>,
) -> bool {
    state.paints.fill.set_shader(None);
    let kind = fill.type_.as_str();

    if kind == "SOLID" {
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

    if kind.starts_with("GRADIENT")
        && fill.gradient_stops.value().is_some()
        && fill.gradient_transform.value().is_some()
    {
        return apply_gradient_fill(state, fill, node, graph);
    }

    if kind == "IMAGE" && fill.image_hash.value().is_some() {
        if draw_user_shader_fill(state, fill, node, graph) {
            return true;
        }
        return apply_image_fill(state, fill, node, graph);
    }

    if kind == "PATTERN" && apply_pattern_fill(state, fill, node, graph, pattern_stack) {
        return true;
    }

    if kind == "MESH" {
        return apply_mesh_fill(state, fill, node, graph);
    }

    if matches!(kind, "PATTERN" | "NOISE" | "CUSTOM") {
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

    false
}

/// `drawVectorMultiStyleFills(r, canvas, node, graph, patternStack)` (`fills.ts:112`): a vector
/// drawn from its saved regions, each with the fills it stores, and reports whether it drew them.
pub fn draw_vector_multi_style_fills(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let mut stack = HashSet::new();
    draw_vector_multi_style_fills_with_stack(state, canvas, node, graph, &mut stack)
}

/// `drawVectorMultiStyleFills(r, canvas, node, graph, patternStack)` (`fills.ts:112`) with the
/// caller's pattern stack, so a pattern over one of the regions keeps the recursion guard.
pub fn draw_vector_multi_style_fills_with_stack(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    pattern_stack: &mut HashSet<JsString>,
) -> bool {
    let geometry = node.fill_geometry.value().map_or(&[][..], Vec::as_slice);
    let uses_path_fills = |path: &scene_graph::types::GeometryPath| {
        path.fills.value().is_some_and(|fills| !fills.is_empty())
    };
    let kind = node.type_.value().map_or("", |kind| kind.as_str());
    if kind != "VECTOR" || !geometry.iter().any(uses_path_fills) {
        return false;
    }
    let Some(paths) = get_fill_geometry(state, node) else {
        return false;
    };
    for (index, path_geometry) in geometry.iter().enumerate() {
        let Some(path) = paths.get(index) else {
            continue;
        };
        let path_fills = path_geometry
            .fills
            .value()
            .filter(|fills| !fills.is_empty());
        let fills: &[Fill] = match path_fills {
            Some(fills) => fills,
            None => node.fills.value().map_or(&[], Vec::as_slice),
        };
        let clip = |_state: &mut SkiaState, target: &Canvas| {
            target.clip_path(path, skia_safe::ClipOp::Intersect, true);
        };
        paint_fills_with_options(
            state,
            fills,
            node,
            graph,
            &mut |state, _fill| {
                canvas.draw_path(path, &state.paints.fill);
            },
            PaintFillsOptions {
                bind_to_node_fills: path_fills.is_none(),
                pattern_stack: Some(&mut *pattern_stack),
                canvas: Some(canvas),
                clip: Some(&clip),
            },
        );
    }
    true
}
