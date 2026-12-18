//! `canvas/shadows.ts`: the passes a layer's effects draw in, the drop and inner shadows of a
//! shape and of a container's children.

pub mod shape;
pub mod silhouette;

use scene_graph::scene::geometry::visual::blur_sigma;
use scene_graph::scene::values::num;
use scene_graph::types::{Effect, Field, SceneNode, ShadowEffect};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::image_filters::{self, CropRect};
use skia_safe::{BlendMode as SkBlendMode, Canvas, Color4f, ImageFilter, Paint, Rect};

use crate::SkiaState;
use crate::blend::{needs_isolated_blend_layer, set_paint_blend_mode};
use crate::colors::render_color;
use crate::effects::{get_cached_drop_shadow, reset_effect_layer_paint};
use crate::masks::RectBox;

use shape::{
    casts_from_own_shape, casts_own_shape_drop_shadow, clip_out_shape_knockout,
    draw_outline_drop_shadow, draw_ring_drop_shadow, draw_shape_drop_shadow,
    draw_shape_inner_shadow, regular_stroke_outline, stroke_grows_outline,
};
use silhouette::{
    SilhouetteMode, draw_silhouette, fills_cast_shadow, is_layer_container, paints_cast_shadow,
    paints_over_knockout, separate_shadow_children, shadow_includes_children, silhouette_bounds,
};

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `behind` draws drop shadows and background blur, `inner` inner shadows over fills, `front`
/// noise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectPass {
    Behind,
    Inner,
    Front,
}

/// `renderLayerShadows`' pass: a container's drops before it and its inner shadows over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerPass {
    Behind,
    Front,
}

/// `effectsReduced` (`renderer.ts:692`): a canvas that draws effects cheaply, unless an export
/// asked for every effect.
pub fn effects_reduced(state: &SkiaState) -> bool {
    state.reduced_effects && !state.drawing_full_effects
}

/// Layers whose shadows Figma 126 never spreads: only boxes and ellipses take a spread.
fn is_unspread_type(node: &SceneNode) -> bool {
    matches!(
        kind_of(node),
        "TEXT" | "BOOLEAN_OPERATION" | "STAR" | "POLYGON" | "VECTOR"
    )
}

/// `shadowSpread(node, effect)` (`shadows.ts:53`).
fn shadow_spread(node: &SceneNode, effect: &ShadowEffect) -> f64 {
    if is_unspread_type(node) {
        return 0.0;
    }
    if !is_layer_container(node) {
        return effect.spread;
    }
    if silhouette::clips_children(node) && fills_cast_shadow(node) {
        effect.spread
    } else {
        0.0
    }
}

/// `innerShadowSpread(node, effect)` (`shadows.ts:61`).
fn inner_shadow_spread(node: &SceneNode, effect: &ShadowEffect) -> f64 {
    if is_unspread_type(node) {
        0.0
    } else {
        effect.spread
    }
}

/// `shadowLayerBounds(r, graph, node, effect, spread, includeChildren)` (`shadows.ts:66`).
fn shadow_layer_bounds(
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
    effect: &ShadowEffect,
    spread: f64,
    include_children: bool,
) -> Rect {
    let box_ = silhouette_bounds(graph, node, include_children).unwrap_or(RectBox {
        x: 0.0,
        y: 0.0,
        width: num(&node.width),
        height: num(&node.height),
    });
    let offset = &effect.offset;
    let padding = effect.radius * 2.0 + spread.abs();
    Rect::new(
        (box_.x + offset.x.min(0.0) - padding) as f32,
        (box_.y + offset.y.min(0.0) - padding) as f32,
        (box_.x + box_.width + offset.x.max(0.0) + padding) as f32,
        (box_.y + box_.height + offset.y.max(0.0) + padding) as f32,
    )
}

/// `spreadFilter(r, spread)` (`shadows.ts:83`): a silhouette grown or shrunk by the spread.
fn spread_filter(spread: f64) -> Option<ImageFilter> {
    if spread > 0.0 {
        return image_filters::dilate((spread as f32, spread as f32), None, CropRect::NO_CROP_RECT);
    }
    if spread < 0.0 {
        return image_filters::erode(
            (-spread as f32, -spread as f32),
            None,
            CropRect::NO_CROP_RECT,
        );
    }
    None
}

fn save_layer(canvas: &Canvas, paint: &Paint, bounds: &Rect) {
    let record = SaveLayerRec::default().paint(paint).bounds(bounds);
    canvas.save_layer(&record);
}

/// `drawSilhouetteDropShadow(...)` (`shadows.ts:90`): a shadow cast by whatever `draw` paints.
fn draw_silhouette_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    effect: &ShadowEffect,
    spread: f64,
    bounds: &Rect,
    blend_mode: Option<&str>,
    draw: &mut dyn FnMut(&mut SkiaState) -> Result<(), String>,
) -> Result<(), String> {
    // Stored in the document's profile, as every paint is; Skia converts it to its surface.
    let drawn = render_color(state, &effect.color);
    let color = Color4f::new(
        drawn.r as f32,
        drawn.g as f32,
        drawn.b as f32,
        drawn.a as f32,
    );
    let sigma = blur_sigma(effect.radius);
    let morphology = spread_filter(spread);
    let filter = match &morphology {
        Some(morphology) => image_filters::drop_shadow_only(
            (effect.offset.x as f32, effect.offset.y as f32),
            (sigma as f32, sigma as f32),
            color,
            None,
            Some(morphology.clone()),
            CropRect::NO_CROP_RECT,
        ),
        None => get_cached_drop_shadow(state, effect.offset.x, effect.offset.y, sigma, color),
    };
    let mut paint = Paint::default();
    paint.set_image_filter(filter);
    set_paint_blend_mode(&mut state.blenders, &mut paint, blend_mode);
    save_layer(canvas, &paint, bounds);
    let result = draw(state);
    canvas.restore();
    result
}

/// `drawKnockout(r, canvas, bounds, draw)` (`shadows.ts:120`).
fn draw_knockout(
    canvas: &Canvas,
    bounds: &Rect,
    draw: &mut dyn FnMut(&mut SkiaState) -> Result<(), String>,
    state: &mut SkiaState,
) -> Result<(), String> {
    let mut paint = Paint::default();
    paint.set_blend_mode(SkBlendMode::DstOut);
    save_layer(canvas, &paint, bounds);
    let result = draw(state);
    canvas.restore();
    result
}

/// `drawOwnShapeDropShadow(...)` (`shadows.ts:134`): the shadow cast by the node's own outline
/// without a layer; false when the node needs its silhouette drawn instead.
fn draw_own_shape_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    effect: &ShadowEffect,
    spread: f64,
    blend_mode: Option<&str>,
    knockout: bool,
) -> Result<bool, String> {
    let outline = regular_stroke_outline(node, spread);
    if outline.is_none() && !casts_from_own_shape(node) {
        return Ok(false);
    }
    let casts_fill = fills_cast_shadow(node);
    canvas.save();
    // `finally`: the clip must not outlive this shadow, even when a draw fails.
    let result = (|| -> Result<(), String> {
        if knockout {
            clip_out_shape_knockout(state, canvas, node, outline.as_ref())?;
        }
        if casts_fill {
            match &outline {
                Some(outline) if stroke_grows_outline(outline) => draw_outline_drop_shadow(
                    state, canvas, node, effect, outline, spread, blend_mode,
                ),
                _ => draw_shape_drop_shadow(state, canvas, node, effect, spread, blend_mode),
            }
        } else if let Some(outline) = &outline {
            draw_ring_drop_shadow(state, canvas, node, effect, outline, spread, blend_mode);
        }
        Ok(())
    })();
    canvas.restore();
    result?;
    Ok(true)
}

/// `shadowGap(effect, spread)` (`shadows.ts:186`): how far apart a container's children must be
/// for their shadows to reach neither each other nor another child.
fn shadow_gap(effect: &ShadowEffect, spread: f64) -> f64 {
    let reach = 3.0 * blur_sigma(effect.radius) + spread.abs() + 1.0;
    2.0 * reach + effect.offset.x.hypot(effect.offset.y)
}

/// `withChildCoordinates(canvas, child, effect, draw)` (`shadows.ts:196`): the parent's effect
/// drawn in the child's own space, its offset turned back by the child's rotation and flips.
fn with_child_coordinates<T>(
    canvas: &Canvas,
    child: &SceneNode,
    effect: &ShadowEffect,
    draw: impl FnOnce(&ShadowEffect) -> T,
) -> T {
    let orientation = crate::scene::orientation_matrix(child, None);
    let inverse = scene_graph::matrix::invert(&orientation)
        .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    let origin = scene_graph::matrix::map_point(&inverse, 0.0, 0.0);
    let offset = scene_graph::matrix::map_point(&inverse, effect.offset.x, effect.offset.y);
    canvas.save();
    canvas.translate((num(&child.x) as f32, num(&child.y) as f32));
    canvas.concat(&crate::sk_matrix(&orientation));
    let mut local = effect.clone();
    local.offset.x = offset.0 - origin.0;
    local.offset.y = offset.1 - origin.1;
    // `finally`: the child's own coordinates must not outlive the call.
    let result = draw(&local);
    canvas.restore();
    result
}

/// `renderDropShadow(r, canvas, graph, node, effect, includeChildren)` (`shadows.ts:215`).
fn render_drop_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
    effect: &ShadowEffect,
    include_children: bool,
) -> Result<(), String> {
    if !include_children && !paints_cast_shadow(node) {
        return Ok(());
    }
    let spread = shadow_spread(node, effect);
    let blend_mode = effect.blend_mode.value().map(|mode| mode.as_str());
    let knockout = effect.show_shadow_behind_node.value().copied() == Some(false)
        && !paints_over_knockout(graph, node, include_children);
    let children = if include_children {
        separate_shadow_children(graph, node, shadow_gap(effect, spread))
    } else {
        None
    };
    if let Some(children) = &children
        && children
            .iter()
            .all(|child| casts_own_shape_drop_shadow(child, spread))
    {
        for child in children {
            with_child_coordinates(canvas, child, effect, |local| {
                draw_own_shape_drop_shadow(
                    state, canvas, child, local, spread, blend_mode, knockout,
                )
            })?;
        }
        return Ok(());
    }
    if !include_children
        && draw_own_shape_drop_shadow(state, canvas, node, effect, spread, blend_mode, knockout)?
    {
        return Ok(());
    }

    let bounds = shadow_layer_bounds(graph, node, effect, spread, include_children);
    let isolation = if knockout {
        Some(Paint::default())
    } else {
        None
    };
    if let Some(mut paint) = isolation.clone() {
        set_paint_blend_mode(&mut state.blenders, &mut paint, blend_mode);
        save_layer(canvas, &paint, &bounds);
    }
    let mut cast = |state: &mut SkiaState| {
        draw_silhouette(
            state,
            canvas,
            graph,
            node,
            SilhouetteMode::Cast,
            include_children,
        )
    };
    draw_silhouette_drop_shadow(
        state,
        canvas,
        effect,
        spread,
        &bounds,
        if isolation.is_some() {
            Some("NORMAL")
        } else {
            blend_mode
        },
        &mut cast,
    )?;
    if knockout {
        let mut knock = |state: &mut SkiaState| {
            draw_silhouette(
                state,
                canvas,
                graph,
                node,
                SilhouetteMode::Knockout,
                include_children,
            )
        };
        draw_knockout(canvas, &bounds, &mut knock, state)?;
    }
    if isolation.is_some() {
        canvas.restore();
    }
    reset_effect_layer_paint(state);
    Ok(())
}

/// `drawSilhouetteInnerShadow(r, canvas, effect, bounds, draw)` (`shadows.ts:288`): an inner shadow
/// cut from an offset, blurred inverse of what lies inside.
fn draw_silhouette_inner_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    effect: &ShadowEffect,
    bounds: &Rect,
    draw: &mut dyn FnMut(&mut SkiaState) -> Result<(), String>,
) -> Result<(), String> {
    reset_effect_layer_paint(state);
    let mut restore_count = 0;
    let result;
    {
        set_paint_blend_mode(
            &mut state.blenders,
            &mut state.paints.effect_layer,
            effect.blend_mode.value().map(|mode| mode.as_str()),
        );
        save_layer(canvas, &state.paints.effect_layer, bounds);
        restore_count += 1;
        state
            .paints
            .effect_layer
            .set_blend_mode(SkBlendMode::SrcOver);
        if let Err(error) = draw(state) {
            restore(canvas, restore_count);
            state.paints.effect_layer.set_color_filter(None);
            reset_effect_layer_paint(state);
            return Err(error);
        }

        state.paints.effect_layer.set_blend_mode(SkBlendMode::SrcIn);
        let drawn = render_color(state, &effect.color);
        let tint = skia_safe::color_filters::blend_with_color_space(
            Color4f::new(
                drawn.r as f32,
                drawn.g as f32,
                drawn.b as f32,
                drawn.a as f32,
            ),
            None,
            SkBlendMode::SrcIn,
        );
        state.paints.effect_layer.set_color_filter(tint);
        save_layer(canvas, &state.paints.effect_layer, bounds);
        restore_count += 1;

        canvas.save();
        restore_count += 1;
        canvas.translate((effect.offset.x as f32, effect.offset.y as f32));

        // The inverse is drawn in offset coordinates, so it covers `bounds` once shifted back.
        let inverse = Rect::new(
            bounds.left - effect.offset.x as f32,
            bounds.top - effect.offset.y as f32,
            bounds.right - effect.offset.x as f32,
            bounds.bottom - effect.offset.y as f32,
        );
        state
            .paints
            .effect_layer
            .set_blend_mode(SkBlendMode::SrcOver);
        state.paints.effect_layer.set_color_filter(None);
        let decal = crate::effects::get_cached_decal_blur(state, blur_sigma(effect.radius));
        state.paints.effect_layer.set_image_filter(decal);
        save_layer(canvas, &state.paints.effect_layer, &inverse);
        restore_count += 1;

        state
            .paints
            .aux_fill
            .set_color4f(Color4f::new(0.0, 0.0, 0.0, 1.0), None);
        canvas.draw_rect(inverse, &state.paints.aux_fill);

        state
            .paints
            .effect_layer
            .set_image_filter(None::<ImageFilter>);
        state
            .paints
            .effect_layer
            .set_blend_mode(SkBlendMode::DstOut);
        let solid_black = skia_safe::color_filters::blend_with_color_space(
            Color4f::new(0.0, 0.0, 0.0, 1.0),
            None,
            SkBlendMode::SrcIn,
        );
        state.paints.effect_layer.set_color_filter(solid_black);
        save_layer(canvas, &state.paints.effect_layer, bounds);
        restore_count += 1;
        result = draw(state);
    }
    restore(canvas, restore_count);
    state.paints.effect_layer.set_color_filter(None);
    reset_effect_layer_paint(state);
    result
}

fn restore(canvas: &Canvas, mut count: i32) {
    while count > 0 {
        canvas.restore();
        count -= 1;
    }
}

/// `renderInnerShadow(r, canvas, graph, node, effect, includeChildren)` (`shadows.ts:359`).
fn render_inner_shadow(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
    effect: &ShadowEffect,
    include_children: bool,
) -> Result<(), String> {
    if !include_children && !paints_cast_shadow(node) {
        return Ok(());
    }
    let children = if include_children {
        separate_shadow_children(graph, node, shadow_gap(effect, 0.0))
    } else {
        None
    };
    if let Some(children) = &children
        && children.iter().all(casts_from_own_shape)
    {
        for child in children {
            with_child_coordinates(canvas, child, effect, |local| {
                draw_shape_inner_shadow(
                    state,
                    canvas,
                    child,
                    local,
                    inner_shadow_spread(child, local),
                    false,
                )
            });
        }
        return Ok(());
    }
    if !include_children && casts_from_own_shape(node) {
        let spread = inner_shadow_spread(node, effect);
        draw_shape_inner_shadow(
            state,
            canvas,
            node,
            effect,
            spread,
            isolates_inner_shadows(node),
        );
        return Ok(());
    }
    let bounds = shadow_layer_bounds(graph, node, effect, 0.0, include_children);
    let mut cast = |state: &mut SkiaState| {
        draw_silhouette(
            state,
            canvas,
            graph,
            node,
            SilhouetteMode::Cast,
            include_children,
        )
    };
    draw_silhouette_inner_shadow(state, canvas, effect, &bounds, &mut cast)
}

/// `isolatesInnerShadows(node)` (`shadows.ts:390`): a shape draws its fills and inner shadows in a
/// layer of their own, so the antialiased edge applies once.
pub fn isolates_inner_shadows(node: &SceneNode) -> bool {
    if is_layer_container(node) || !casts_from_own_shape(node) {
        return false;
    }
    let shadows: Vec<&ShadowEffect> = items(&node.effects)
        .iter()
        .filter_map(|effect| match effect {
            Effect::ShadowEffect(shadow)
                if shadow.visible && shadow.type_.as_str() == "INNER_SHADOW" =>
            {
                Some(shadow)
            }
            _ => None,
        })
        .collect();
    !shadows.is_empty()
        && shadows.iter().all(|effect| {
            !needs_isolated_blend_layer(effect.blend_mode.value().map(|mode| mode.as_str()))
        })
        && items(&node.fills)
            .iter()
            .chain(
                items(&node.fill_geometry)
                    .iter()
                    .flat_map(|geometry| geometry.fills.value().map_or(&[][..], Vec::as_slice)),
            )
            .all(|fill| {
                !fill.visible
                    || !needs_isolated_blend_layer(
                        fill.blend_mode.value().map(|mode| mode.as_str()),
                    )
            })
}

fn effect_visible(effect: &Effect) -> bool {
    match effect {
        Effect::ShadowEffect(shadow) => shadow.visible,
        Effect::NoiseEffect(noise) => noise.visible,
        Effect::ShaderEffect(shader) => shader.visible,
        Effect::TextureEffect(texture) => texture.visible,
    }
}

/// `renderEffects(r, canvas, node, graph, pass)` (`shadows.ts:416`): a shape's own effects.
pub fn render_effects(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &scene_graph::scene::Graph,
    pass: EffectPass,
) -> Result<(), String> {
    // Noise draws per pixel and a background blur reads back what is behind; both are left out
    // while the renderer keeps effects cheap.
    if pass == EffectPass::Front && !effects_reduced(state) {
        crate::noise::render_noise_effects(state, canvas, node);
    }

    let own_shadows = !is_layer_container(node);
    for effect in items(&node.effects) {
        if !effect_visible(effect) {
            continue;
        }
        let Effect::ShadowEffect(shadow) = effect else {
            continue;
        };
        if pass == EffectPass::Behind && shadow.type_.as_str() == "DROP_SHADOW" && own_shadows {
            render_drop_shadow(state, canvas, graph, node, shadow, false)?;
        }
        if pass == EffectPass::Behind
            && shadow.type_.as_str() == "BACKGROUND_BLUR"
            && !effects_reduced(state)
        {
            // A boolean's outline is its result path; every other layer clips to its own shape.
            let shape = if crate::boolean::is_boolean_operation(node) {
                crate::boolean::make_boolean_operation_path(state, node, graph)
            } else {
                None
            };
            let sigma = blur_sigma(shadow.radius);
            let result =
                crate::effects::apply_clipped_blur(state, canvas, node, sigma, shape.as_ref());
            drop(shape);
            result?;
        }
        if pass == EffectPass::Inner && shadow.type_.as_str() == "INNER_SHADOW" && own_shadows {
            render_inner_shadow(state, canvas, graph, node, shadow, false)?;
        }
    }
    Ok(())
}

/// `renderLayerShadows(r, canvas, graph, node, pass)` (`shadows.ts:446`): a container's drop
/// shadows before it and its inner shadows over its fills, strokes, and children.
pub fn render_layer_shadows(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
    pass: LayerPass,
) -> Result<(), String> {
    if !is_layer_container(node) {
        return Ok(());
    }
    let wanted = match pass {
        LayerPass::Behind => "DROP_SHADOW",
        LayerPass::Front => "INNER_SHADOW",
    };
    let effects: Vec<&ShadowEffect> = items(&node.effects)
        .iter()
        .filter_map(|effect| match effect {
            Effect::ShadowEffect(shadow) if shadow.visible && shadow.type_.as_str() == wanted => {
                Some(shadow)
            }
            _ => None,
        })
        .collect();
    if effects.is_empty() {
        return Ok(());
    }
    let include_children = shadow_includes_children(graph, node);
    for effect in effects {
        match pass {
            LayerPass::Behind => {
                render_drop_shadow(state, canvas, graph, node, effect, include_children)?;
            }
            LayerPass::Front => {
                render_inner_shadow(state, canvas, graph, node, effect, include_children)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::{Color, Field, JsString, SceneNode, ShadowEffectType};
    use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo};

    fn a_node() -> SceneNode {
        let mut node = scene_graph::scene::defaults::create_default_node(
            JsString::from("0:3"),
            "RECTANGLE",
            &scene_graph::types::NodePatch::default(),
        )
        .expect("a default node");
        node.width = Field::Value(10.0);
        node.height = Field::Value(10.0);
        node
    }

    fn a_shadow() -> ShadowEffect {
        ShadowEffect {
            blend_mode: Field::Absent,
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            offset: scene_graph::types::Vector { x: 4.0, y: 6.0 },
            radius: 8.0,
            show_shadow_behind_node: Field::Absent,
            spread: 0.0,
            type_: ShadowEffectType::DropShadow,
            visible: true,
            key_order: scene_graph::types::KeyOrder::default(),
        }
    }

    #[test]
    fn a_childs_coordinates_leave_the_canvas_as_they_found_it() {
        // Every separate child's shadow saved the canvas for the child's own coordinates; a
        // missing restore shifted every node drawn after it (doc-gold-preview).
        let mut pixels = vec![0u8; 4 * 4 * 4];
        let info = ImageInfo::new((4, 4), ColorType::RGBA8888, AlphaType::Premul, None);
        let canvas =
            Canvas::from_raster_direct(&info, &mut pixels, None, None).expect("a raster canvas");
        let before = canvas.save_count();
        with_child_coordinates(&canvas, &a_node(), &a_shadow(), |_| ());
        assert_eq!(canvas.save_count(), before);
    }
}
