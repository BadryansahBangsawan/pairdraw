//! `canvas/scene.ts`: the scene traversal, and what each layer draws and how.
//!
//! Slice R1 draws a layer's box, rounded box (both corner kinds), oval and smoothed box with its
//! solid fills, inside the opacity and blend isolation layers `nodeIsolationLayerBounds` sizes and
//! the clip a frame's `clipsContent` needs.

use std::borrow::Cow;
use std::collections::BTreeSet;

use ferrigura_jsmath::hypot;
use scene_graph::matrix::{Mat3, invert, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{
    Bounds, Placement, axis_aligned_bounds_at, js_max, node_local_matrix,
};
use scene_graph::scene::draw_order::drawn_child_ids;
use scene_graph::scene::geometry::text_overflow::text_lines_reach;
use scene_graph::scene::values::num;
use scene_graph::types::{Field, JsString, SceneNode};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{Canvas, RRect, Rect, Vector};

use crate::SkiaState;
use crate::blend::{needs_isolated_blend_layer, set_paint_blend_mode};
use crate::fills::{
    PaintFillsOptions, draw_node_fill, draw_vector_multi_style_fills, paint_fills_with_options,
};
use crate::shapes::clip_node_shape;
use crate::strokes::render::{for_visible_strokes, paint_node_strokes};
use crate::texture::with_texture_effect;
use crate::visual_bounds::{clips_children, map_visual_bounds, sk_rect, subtree_visual_bounds};
use crate::{Viewport, sk_matrix};

/// The rotation a canvas previews on a node while it drags, which every draw reads as the node's
/// own (`projectedNode`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationPreview<'a> {
    pub node_id: &'a JsString,
    pub angle: f64,
}

/// What the scene traversal asks of a playing prototype about the frames it scrolled. The rules live
/// in `prototype/scroll.ts` (`core-prototype`), which sits above this crate, so play lends them.
pub trait PlayScroll {
    /// The frame's offset, when play scrolled it.
    fn offset(&self, frame_id: &JsString) -> Option<(f64, f64)>;
    /// `liftedChildIds(graph, childIds, scroll)`: the children in drawing order, the fixed and
    /// sticky ones above the scrolling content.
    fn lifted(&self, graph: &Graph, child_ids: &[JsString], offset: (f64, f64)) -> Vec<JsString>;
    /// `scrollShiftX` and `scrollShiftY`: how far a child moves against the content's offset.
    fn shift(&self, child: &SceneNode, offset: (f64, f64)) -> (f64, f64);
}

impl std::fmt::Debug for dyn PlayScroll + '_ {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PlayScroll")
    }
}

/// What a draw is told about the editing UI (`RenderOverlays`): R1 reads the three entries that
/// change which nodes draw and how.
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderOverlays<'a> {
    /// A canvas that previews a playing prototype.
    pub playing: bool,
    pub rotation_preview: Option<RotationPreview<'a>>,
    /// The node a node-edit tool draws live, which the scene leaves to it.
    pub node_edit_node_id: Option<&'a JsString>,
    /// Layers a previewing canvas leaves to its live islands.
    pub play_islands: Option<&'a BTreeSet<JsString>>,
    /// How far a playing prototype scrolled each frame, by frame id (`overlays.playScroll`).
    pub play_scroll: Option<&'a dyn PlayScroll>,
    /// `showLayoutGrids`: the View › Layout grids switch; `None` and `Some(true)` both show
    /// them, as `showLayoutGrids !== false` does in TS.
    pub show_layout_grids: Option<bool>,
}

/// `layoutGridsVisible(overlays)` (`layout-grids.ts:111`).
fn layout_grids_visible(overlays: &RenderOverlays<'_>) -> bool {
    overlays.show_layout_grids != Some(false)
}

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

#[cfg(test)]
fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn bool_field(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn blend_mode_of(node: &SceneNode) -> Option<&str> {
    node.blend_mode.value().map(|mode| mode.as_str())
}

/// `projectedNode(node, preview)` (`core/src/geometry/scene.ts:14`): the node as the canvas draws
/// it, with a rotation preview's angle in place of its own.
pub fn projected_node<'a>(
    node: &'a SceneNode,
    preview: Option<RotationPreview<'_>>,
) -> Cow<'a, SceneNode> {
    match preview {
        Some(preview) if node.id.value() == Some(preview.node_id) => {
            let mut projected = node.clone();
            projected.rotation = Field::Value(preview.angle);
            Cow::Owned(projected)
        }
        _ => Cow::Borrowed(node),
    }
}

/// `nodeOrientationMatrix(node, preview)` (`core/src/geometry/scene.ts:19`): the node's local
/// matrix without its position, so a layer opens before its rotation and flips.
pub fn orientation_matrix(node: &SceneNode, preview: Option<RotationPreview>) -> Mat3 {
    Placement::of(&projected_node(node, preview)).local_matrix(0.0, 0.0)
}

/// The angle the canvas draws `node` at.
fn rotation_of(node: &SceneNode, preview: Option<RotationPreview>) -> f64 {
    match preview {
        Some(preview) if node.id.value() == Some(preview.node_id) => preview.angle,
        _ => num(&node.rotation),
    }
}

/// `hasNodeTransform(node)` (`scene.ts:96`): a rotation or a flip that culls by the box around the
/// turned layer.
fn has_node_transform(node: &SceneNode, preview: Option<RotationPreview>) -> bool {
    rotation_of(node, preview) != 0.0 || bool_field(&node.flip_x) || bool_field(&node.flip_y)
}

/// `getWorldMatrix(projectedNode(node), graph)` with a preview's angle on the node itself.
pub(crate) fn world_matrix(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview>,
) -> Mat3 {
    match preview {
        None => graph.world_matrix_of(node),
        Some(_) => {
            let local = node_local_matrix(&projected_node(node, preview));
            let parent =
                graph.parent_world_matrix_of(node.parent_id.value().and_then(Option::as_ref));
            multiply(&parent, &local)
        }
    }
}

/// `createSceneGeometry(graph, preview).bounds(node)`: the axis-aligned box the node's own box
/// covers.
fn world_bounds(graph: &Graph, node: &SceneNode, preview: Option<RotationPreview>) -> Bounds {
    match preview {
        None => graph.axis_aligned_world_bounds(node),
        Some(_) => {
            let projected = projected_node(node, preview);
            let local = node_local_matrix(&projected);
            let parent =
                graph.parent_world_matrix_of(node.parent_id.value().and_then(Option::as_ref));
            axis_aligned_bounds_at(&projected, &multiply(&parent, &local))
        }
    }
}

/// `hasOverflowPathTextPaint(node)` (`scene.ts:100`): text on a path that draws past its box.
fn has_overflow_path_text_paint(node: &SceneNode) -> bool {
    node.text_path_data.value().is_some_and(Option::is_some)
        && (node
            .derived_text_glyphs
            .value()
            .and_then(Option::as_ref)
            .map_or(0, Vec::len)
            > 0
            || !items(&node.stroke_geometry).is_empty())
}

/// `isCulled(r, graph, node, absX, absY, hasTransformedAncestor, preview)` (`scene.ts:108`).
pub fn is_culled(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    abs_x: f64,
    abs_y: f64,
    has_transformed_ancestor: bool,
    preview: Option<RotationPreview>,
) -> bool {
    let can_cull = items(&node.child_ids).is_empty()
        || (matches!(kind_of(node), "FRAME" | "COMPONENT" | "INSTANCE") && clips_children(node));
    if !can_cull || has_overflow_path_text_paint(node) {
        return false;
    }
    // Text lines past a fixed-size box still draw, as in Figma.
    let reach = text_lines_reach(node);
    let height = num(&node.height);
    let lines_out_of_box = reach.0 < 0.0 || reach.1 > height;

    let viewport = state.world_viewport;
    if has_transformed_ancestor {
        if lines_out_of_box {
            return false;
        }
        let bounds = world_bounds(graph, node, preview);
        return bounds.x > viewport.x + viewport.w
            || bounds.y > viewport.y + viewport.h
            || bounds.x + bounds.width < viewport.x
            || bounds.y + bounds.height < viewport.y;
    }
    let box_width = num(&node.width);
    let box_height = height + js_max(0.0, reach.1 - height) + js_max(0.0, -reach.0) * 0.0;
    if rotation_of(node, preview) != 0.0 {
        let diagonal = hypot(box_width, box_height);
        let (center_x, center_y) = map_point(
            &world_matrix(graph, node, preview),
            box_width / 2.0,
            box_height / 2.0,
        );
        return center_x - diagonal / 2.0 > viewport.x + viewport.w
            || center_y - diagonal / 2.0 > viewport.y + viewport.h
            || center_x + diagonal / 2.0 < viewport.x
            || center_y + diagonal / 2.0 < viewport.y;
    }
    abs_x > viewport.x + viewport.w
        || abs_y > viewport.y + viewport.h
        || abs_x + box_width < viewport.x
        || abs_y + box_height < viewport.y
}

/// `applyNodeTransforms(canvas, node, overlays)` (`scene.ts:156`).
pub(crate) fn apply_node_transforms(canvas: &Canvas, node: &SceneNode, overlays: &RenderOverlays) {
    canvas.concat(&sk_matrix(&orientation_matrix(
        node,
        overlays.rotation_preview,
    )));
}

/// `drawsNode(node, overlays)` (`scene.ts:421`): whether the canvas draws the node itself.
fn draws_node(node: &SceneNode, overlays: &RenderOverlays) -> bool {
    if bool_field(&node.internal_only)
        || !bool_field(&node.visible)
        || bool_field(&node.is_mask)
        || kind_of(node) == "SLICE"
    {
        return false;
    }
    // `fontManager.isNodeBlocked(node.id)` belongs to the font host (piece T).
    let live_in_node_edit = overlays.node_edit_node_id == node.id.value();
    let left_to_an_island = overlays
        .play_islands
        .is_some_and(|islands| node.id.value().is_some_and(|id| islands.contains(id)));
    !live_in_node_edit && !left_to_an_island
}

/// `viewportLayerBounds(r, graph, node, padding, preview)` (`scene.ts:361`): a screen canvas clips
/// a layer's effects to the viewport.
fn viewport_layer_bounds(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    padding: f64,
    preview: Option<RotationPreview>,
) -> Option<Rect> {
    if !state.bound_effect_layers_to_viewport {
        return None;
    }
    let inverse = invert(&world_matrix(graph, node, preview))?;
    let viewport = state.world_viewport;
    let bounds = map_visual_bounds(
        &inverse,
        &scene_graph::scene::geometry::ancestor_turn::VisualBounds {
            min_x: viewport.x,
            min_y: viewport.y,
            max_x: viewport.x + viewport.w,
            max_y: viewport.y + viewport.h,
        },
    );
    Some(Rect::new(
        (bounds.min_x - padding) as f32,
        (bounds.min_y - padding) as f32,
        (bounds.max_x + padding) as f32,
        (bounds.max_y + padding) as f32,
    ))
}

/// `nodeIsolationLayerBounds(r, graph, node, preview)` (`scene.ts:390`): the layer opens after the
/// node's x/y translation and before its rotation and flips, so the subtree is measured through
/// its orientation matrix.
fn node_isolation_layer_bounds(
    state: &SkiaState,
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview>,
) -> Result<Rect, String> {
    if let Some(bounds) = viewport_layer_bounds(state, graph, node, 0.0, preview) {
        return Ok(bounds);
    }
    let bounds = subtree_visual_bounds(graph, node, &orientation_matrix(node, preview), preview)?;
    Ok(sk_rect(&bounds))
}

/// `drawLayoutGrids` draws the layout grids of a frame the canvas shows them on (R10).
pub(crate) fn render_node_content(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    overlays: &RenderOverlays,
) -> Result<(), String> {
    match kind_of(node) {
        // A section fills and strokes its rounded bounds; its children draw as usual.
        "SECTION" => render_section(state, canvas, node, graph),
        // A previewing canvas draws a set as a plain frame.
        "COMPONENT_SET" if !overlays.playing => render_component_set(state, canvas, node, graph),
        "BOOLEAN_OPERATION" => crate::boolean::render_boolean_operation(state, canvas, node, graph),
        _ => render_shape(state, canvas, node, graph),
    }
}

/// `makeNodeRRect(r, node, radius)` (`scene.ts:563`): the node's rounded bounds in its own box.
fn make_node_rrect(node: &SceneNode, radius: f64) -> RRect {
    let rect = Rect::new(0.0, 0.0, num(&node.width) as f32, num(&node.height) as f32);
    RRect::new_rect_xy(rect, radius as f32, radius as f32)
}

/// `fillRoundedBounds(r, canvas, node, graph)` (`scene.ts:592`): fills a section's or set's
/// rounded bounds and returns them, for its strokes to follow.
fn fill_rounded_bounds(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> RRect {
    let rrect = make_node_rrect(node, num(&node.corner_radius));
    let fills = node.fills.value().map(Vec::as_slice).unwrap_or_default();
    crate::fills::paint_fills_with_options(
        state,
        fills,
        node,
        graph,
        &mut |state, _fill| {
            canvas.draw_rrect(rrect, &state.paints.fill);
        },
        crate::fills::PaintFillsOptions {
            canvas: Some(canvas),
            ..crate::fills::PaintFillsOptions::default()
        },
    );
    rrect
}

/// `renderSection(r, canvas, node, graph)` (`scene.ts:606`).
fn render_section(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    let rrect = fill_rounded_bounds(state, canvas, node, graph);
    crate::strokes::render::for_visible_strokes(state, node, graph, &mut |state, stroke, color| {
        crate::strokes::render::section_stroke(state, canvas, node, stroke, color, &rrect)
    })
}

/// `renderComponentSet(r, canvas, node, graph)` (`scene.ts:623`).
fn render_component_set(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    let rrect = fill_rounded_bounds(state, canvas, node, graph);
    crate::strokes::render::for_visible_strokes(state, node, graph, &mut |state, stroke, color| {
        crate::strokes::render::component_set_stroke(state, canvas, node, stroke, color, &rrect);
        Ok(())
    })
}

fn node_id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `shapeEffects(node)`'s rasterizable subset: a layer whose only effects are its own shadows can
/// keep a picture of them (`canRasterCacheEffects`, `scene.ts:668`).
fn can_raster_cache_effects(node: &SceneNode) -> bool {
    let effects = crate::shadows::silhouette::shape_effects(node);
    !effects.is_empty()
        && effects.iter().all(|effect| match effect {
            scene_graph::types::Effect::ShadowEffect(shadow) => {
                matches!(shadow.type_.as_str(), "DROP_SHADOW" | "INNER_SHADOW")
            }
            _ => false,
        })
}

/// `effectOverflow(node)` (`renderer.ts:475`): how far a layer's effects draw past its box.
fn effect_overflow(node: &SceneNode) -> f64 {
    let mut expand = 0.0_f64;
    for effect in items(&node.effects) {
        match effect {
            scene_graph::types::Effect::ShadowEffect(shadow) => {
                if !shadow.visible {
                    continue;
                }
                let blur = shadow.radius;
                let spread = shadow.spread;
                let ox = shadow.offset.x.abs();
                let oy = shadow.offset.y.abs();
                expand = expand.max(blur + spread + ox).max(blur + spread + oy);
            }
            scene_graph::types::Effect::TextureEffect(texture) => {
                if !texture.visible {
                    continue;
                }
                if !texture.texture.clip_to_shape {
                    expand = expand.max(texture.radius);
                }
            }
            _ => {}
        }
    }
    expand
}

/// `renderShape(r, canvas, node, graph)` (`scene.ts:685`): a layer with effects keeps the picture
/// it drew, and a canvas that draws its scene on backing may rasterize the layer instead.
pub fn render_shape(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    let has_effects = !crate::shadows::silhouette::shape_effects(node).is_empty();
    // A reduced-effects canvas and an export draw these nodes differently, so neither may reuse
    // the other's picture.
    if state.viewport_image_rendering
        || !has_effects
        || (crate::shadows::effects_reduced(state) && crate::effects::has_reducible_effects(node))
    {
        return render_shape_uncached(state, canvas, node, graph);
    }

    let paint_key = crate::colors::bound_paint_key(node, graph);
    let can_raster_cache = state.rendering_scene_backing && can_raster_cache_effects(node);
    // Cheap effects keep their cached shadows at one pixel per unit however far the scene zooms.
    let target_scale =
        canvas_pure::renderer::effect_raster_scale(if crate::shadows::effects_reduced(state) {
            1.0
        } else {
            state.zoom * state.dpr
        });
    let key = node_id_of(node);
    if can_raster_cache && let Some(cached) = state.effect_raster_cache.get(&key) {
        let matches = cached.font_generation == state.font_generation
            && cached.paint_key == paint_key
            && canvas_pure::renderer::effect_raster_scale_matches(cached.scale, target_scale);
        if !matches {
            state.effect_raster_cache.remove(&key);
        } else {
            let image = cached.image.clone();
            let (left, top, width, height) = (cached.left, cached.top, cached.width, cached.height);
            draw_cached_effect(canvas, &image, left, top, width, height);
            return Ok(());
        }
    }

    let margin = effect_overflow(node).max(
        scene_graph::scene::geometry::arrow_caps::arrow_cap_overflow(
            items(&node.strokes),
            &node.stroke_cap,
            node.vector_network.value().and_then(Option::as_ref),
        ),
    );
    let width = num(&node.width) + margin * 2.0;
    let height = num(&node.height) + margin * 2.0;
    let scale = target_scale;
    if can_raster_cache
        && canvas_pure::renderer::can_cache_effect_raster(width, height, scale)
        && let Some(mut surface) = state.surface.clone()
    {
        let info = skia_safe::ImageInfo::new(
            (
                (width * scale).ceil() as i32,
                (height * scale).ceil() as i32,
            ),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            Some(crate::noise::sk_color_space(state.document_color_space)),
        );
        if let Some(mut raster_surface) = surface.new_surface(&info) {
            {
                let raster_canvas = raster_surface.canvas();
                raster_canvas.clear(skia_safe::Color::TRANSPARENT);
                raster_canvas.scale((scale as f32, scale as f32));
                raster_canvas.translate((margin as f32, margin as f32));
                render_shape_uncached(state, raster_canvas, node, graph)?;
            }
            let image = raster_surface.image_snapshot();
            draw_cached_effect(canvas, &image, -margin, -margin, width, height);
            state.effect_raster_cache.insert(
                key,
                crate::EffectRaster {
                    image,
                    left: -margin,
                    top: -margin,
                    width,
                    height,
                    scale,
                    font_generation: state.font_generation,
                    paint_key,
                },
            );
            return Ok(());
        }
    }

    let cached = state.node_picture_cache.get(&key).cloned();
    let cached_generation = state.node_picture_cache_generations.get(&key).copied();
    let cached_paint_key = state
        .node_picture_cache_paint_keys
        .get(&key)
        .cloned()
        .unwrap_or(None);
    if let Some(picture) = cached
        && cached_generation == Some(state.font_generation)
        && cached_paint_key == paint_key
    {
        canvas.draw_picture(&picture, None, None);
        return Ok(());
    }
    state.node_picture_cache.remove(&key);
    state.node_picture_cache_generations.remove(&key);
    state.node_picture_cache_paint_keys.remove(&key);

    let bounds = Rect::new(
        (-margin) as f32,
        (-margin) as f32,
        (num(&node.width) + margin) as f32,
        (num(&node.height) + margin) as f32,
    );
    let mut recorder = skia_safe::PictureRecorder::new();
    {
        let rec_canvas = recorder.begin_recording(bounds, false);
        render_shape_uncached(state, rec_canvas, node, graph)?;
    }
    if let Some(picture) = recorder.finish_recording_as_picture(Some(&bounds)) {
        state
            .node_picture_cache
            .insert(key.clone(), picture.clone());
        state
            .node_picture_cache_generations
            .insert(key.clone(), state.font_generation);
        state.node_picture_cache_paint_keys.insert(key, paint_key);
        canvas.draw_picture(&picture, None, None);
    }
    Ok(())
}

/// `drawImageRectOptions(image, ..., FilterMode.Linear, MipmapMode.None, null)`.
fn draw_cached_effect(
    canvas: &Canvas,
    image: &skia_safe::Image,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
) {
    let src = Rect::new(0.0, 0.0, image.width() as f32, image.height() as f32);
    let dst = Rect::new(
        left as f32,
        top as f32,
        (left + width) as f32,
        (top + height) as f32,
    );
    let paint = skia_safe::Paint::default();
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)),
        dst,
        skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None),
        &paint,
    );
}

/// `renderShapeUncached(r, canvas, node, graph)` (`scene.ts:1166`): a shape with its own effects,
/// where Figma puts inner shadows over the fills and under the strokes.
pub fn render_shape_uncached(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    crate::shadows::render_effects(
        state,
        canvas,
        node,
        graph,
        crate::shadows::EffectPass::Behind,
    )?;
    if !with_texture_effect(state, canvas, node, |state, canvas| {
        paint_shape_content_with_effects(state, canvas, node, graph)
    })? {
        paint_shape_content_with_effects(state, canvas, node, graph)?;
    }
    crate::shadows::render_effects(
        state,
        canvas,
        node,
        graph,
        crate::shadows::EffectPass::Front,
    )?;
    Ok(())
}

fn paint_shape_content_with_effects(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    paint_shape_content(state, canvas, node, graph, true)
}

/// `paintShapeContent(r, canvas, node, graph, afterFills)` (`scene.ts:1180`): a shape's fills, and
/// between them and the strokes the inner shadows of `afterFills`.
pub fn paint_shape_content(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    after_fills: bool,
) -> Result<(), String> {
    // `drawVectorMultiStyleFills` draws a vector's per-region fills (R3); otherwise the layer's own
    // fills paint. `paintNodeStrokes` draws a stroke with its alignment, dashes and arrow heads
    // (R2). A path text whose stroke was baked into its stroke geometry strokes before its fills,
    // and a reflowed path text draws its glyph stroke silhouettes before its fills.
    let path_text_stroke_first = crate::text::derived::is_path_text_with_stroke_geometry(node);
    if path_text_stroke_first {
        paint_node_strokes(state, canvas, node, graph);
    }
    let reflowed_path_text = crate::text::derived::is_reflowed_path_text(node);
    if reflowed_path_text
        && for_visible_strokes(state, node, graph, &mut |state, stroke, color| {
            crate::text::derived::draw_reflowed_path_text_silhouettes(
                state, canvas, node, stroke, color,
            );
            Ok(())
        })
        .is_err()
    {
        return Ok(());
    }
    let isolated = after_fills && crate::shadows::isolates_inner_shadows(node);
    if isolated {
        canvas.save_layer(&SaveLayerRec::default());
    }
    if !draw_vector_multi_style_fills(state, canvas, node, graph) {
        let fills = items(&node.fills);
        paint_fills_with_options(
            state,
            fills,
            node,
            graph,
            &mut |state, fill| {
                draw_node_fill(state, canvas, node, fill);
            },
            PaintFillsOptions {
                canvas: Some(canvas),
                ..PaintFillsOptions::default()
            },
        );
    }
    if kind_of(node) == "TEXT" {
        crate::text::emoji::draw_text_emoji(state, canvas, node);
    }
    if after_fills {
        crate::shadows::render_effects(
            state,
            canvas,
            node,
            graph,
            crate::shadows::EffectPass::Inner,
        )?;
    }
    if isolated {
        canvas.restore();
    }
    if !path_text_stroke_first && !reflowed_path_text {
        paint_node_strokes(state, canvas, node, graph);
    }
    Ok(())
}

/// `renderChildren(r, canvas, graph, node, overlays, absX, absY, hasTransformedAncestor)`
/// (`scene.ts:297`): a container's children, clipped to its shape when it clips its content.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's renderChildren, so the port stays a line-by-line match"
)]
pub(crate) fn render_children(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    overlays: &RenderOverlays,
    abs_x: f64,
    abs_y: f64,
    has_transformed_ancestor: bool,
) -> Result<(), String> {
    if kind_of(node) == "BOOLEAN_OPERATION" {
        return Ok(());
    }
    let is_clippable_container = matches!(kind_of(node), "FRAME" | "COMPONENT" | "INSTANCE");
    let child_ids = drawn_child_ids(node);
    if is_clippable_container && clips_children(node) && !child_ids.is_empty() {
        canvas.save();
        clip_node_shape(state, canvas, node)?;
        // A frame a playing prototype scrolled draws its content moved by the offset, inside the
        // clip.
        let scrolled = overlays
            .play_scroll
            .zip(node.id.value())
            .and_then(|(play, id)| play.offset(id));
        if let Some((x, y)) = scrolled {
            canvas.translate((-x as f32, -y as f32));
        }
        let (scroll_x, scroll_y) = scrolled.unwrap_or_default();
        render_scrolled_child_ids(
            state,
            canvas,
            graph,
            &child_ids,
            overlays,
            abs_x - scroll_x,
            abs_y - scroll_y,
            has_transformed_ancestor,
            scrolled,
        );
        canvas.restore();
    } else {
        render_child_ids(
            state,
            canvas,
            graph,
            &child_ids,
            overlays,
            abs_x,
            abs_y,
            has_transformed_ancestor,
        );
    }
    Ok(())
}

/// `renderChildIds` for content no prototype scrolled.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's renderChildIds, so the port stays a line-by-line match"
)]
pub fn render_child_ids(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    child_ids: &[JsString],
    overlays: &RenderOverlays,
    abs_x: f64,
    abs_y: f64,
    has_transformed_ancestor: bool,
) {
    render_scrolled_child_ids(
        state,
        canvas,
        graph,
        child_ids,
        overlays,
        abs_x,
        abs_y,
        has_transformed_ancestor,
        None,
    );
}

/// `renderChildIds(r, canvas, graph, childIds, overlays, absX, absY, hasTransformedAncestor,
/// scroll)` (`scene.ts:224`).
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's renderChildIds, so the port stays a line-by-line match"
)]
fn render_scrolled_child_ids(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    child_ids: &[JsString],
    overlays: &RenderOverlays,
    abs_x: f64,
    abs_y: f64,
    has_transformed_ancestor: bool,
    scroll: Option<(f64, f64)>,
) {
    let play = overlays.play_scroll.zip(scroll);
    let lifted = play.map(|(play, offset)| play.lifted(graph, child_ids, offset));
    let child_ids = lifted.as_deref().unwrap_or(child_ids);
    let shift_of = |child: Option<&SceneNode>| -> (f64, f64) {
        play.zip(child)
            .map_or((0.0, 0.0), |((play, offset), child)| {
                play.shift(child, offset)
            })
    };
    let get_mask_type =
        |graph: &Graph, child_id: &JsString| -> Option<scene_graph::types::MaskType> {
            let child = graph.node(child_id)?;
            (child.visible.value().copied().unwrap_or(false)
                && child.is_mask.value().copied().unwrap_or(false))
            .then(|| {
                child
                    .mask_type
                    .value()
                    .copied()
                    .unwrap_or(scene_graph::types::MaskType::Alpha)
            })
        };
    let mut draw_child =
        |state: &mut SkiaState, canvas: &Canvas, graph: &Graph, child_id: &JsString| {
            let (shift_x, shift_y) = shift_of(graph.node(child_id));
            let shifted = shift_x != 0.0 || shift_y != 0.0;
            if shifted {
                canvas.save();
                canvas.translate((shift_x as f32, shift_y as f32));
            }
            if let Err(message) = render_node(
                state,
                canvas,
                graph,
                child_id,
                overlays,
                abs_x + shift_x,
                abs_y + shift_y,
                has_transformed_ancestor,
            ) {
                state.report_draw_failure(child_id, &message);
            }
            if shifted {
                canvas.restore();
            }
        };
    let mut draw_mask =
        |state: &mut SkiaState, canvas: &Canvas, graph: &Graph, child_id: &JsString| {
            let Some(child) = graph.node(child_id) else {
                return;
            };
            let (shift_x, shift_y) = shift_of(Some(child));
            let shifted = shift_x != 0.0 || shift_y != 0.0;
            if shifted {
                canvas.save();
                canvas.translate((shift_x as f32, shift_y as f32));
            }
            if let Err(message) = crate::masks::render_mask_node_content(
                state,
                canvas,
                graph,
                child,
                overlays,
                abs_x + shift_x,
                abs_y + shift_y,
            ) {
                state.report_draw_failure(child_id, &message);
            }
            if shifted {
                canvas.restore();
            }
        };
    let get_child_bounds = |graph: &Graph, child_id: &JsString| -> Option<crate::masks::RectBox> {
        let child = graph.node(child_id)?;
        let (shift_x, shift_y) = shift_of(Some(child));
        // A mask covers what its silhouette does: a text's lines run past a fixed-size box.
        let silhouette = crate::shadows::silhouette::silhouette_bounds(graph, child, false)
            .unwrap_or(crate::masks::RectBox {
                x: 0.0,
                y: 0.0,
                width: num(&child.width),
                height: num(&child.height),
            });
        Some(crate::masks::RectBox {
            x: num(&child.x) + silhouette.x + shift_x,
            y: num(&child.y) + silhouette.y + shift_y,
            width: silhouette.width,
            height: silhouette.height,
        })
    };
    crate::masks::render_masked_child_ids(
        state,
        canvas,
        graph,
        child_ids,
        &get_mask_type,
        &mut draw_child,
        &mut draw_mask,
        Some(&get_child_bounds),
    );
}

/// `renderNode(r, canvas, graph, nodeId, overlays, parentAbsX, parentAbsY, hasTransformedAncestor)`
/// (`scene.ts:433`): one layer, its isolation layers, and its children.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's renderNode, so the port stays a line-by-line match"
)]
pub fn render_node(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node_id: &JsString,
    overlays: &RenderOverlays,
    parent_abs_x: f64,
    parent_abs_y: f64,
    has_transformed_ancestor: bool,
) -> Result<(), String> {
    let Some(found) = graph.node(node_id) else {
        return Ok(());
    };
    if !draws_node(found, overlays) {
        return Ok(());
    }
    // For `playSceneGraph` the caller draws with the graph of the play scene itself; an editing
    // canvas swaps an empty sticky's body for its placeholder (`scene.ts:451`).
    let placeholder;
    let node = match crate::placeholder::sticky_placeholder_node(
        graph,
        found,
        state.sticky_placeholder.as_deref(),
    ) {
        Some(placeholder_node) => {
            placeholder = placeholder_node;
            &placeholder
        }
        None => found,
    };

    state.node_count += 1;

    let abs_x = parent_abs_x + num(&node.x);
    let abs_y = parent_abs_y + num(&node.y);

    if is_culled(
        state,
        graph,
        node,
        abs_x,
        abs_y,
        has_transformed_ancestor,
        overlays.rotation_preview,
    ) {
        state.culled_count += 1;
        return Ok(());
    }

    let depth = canvas.save();
    canvas.translate(Vector::new(num(&node.x) as f32, num(&node.y) as f32));

    let blend = blend_mode_of(node);
    let needs_node_layer = num(&node.opacity) < 1.0 || needs_isolated_blend_layer(blend);
    if needs_node_layer {
        let layer_bounds =
            match node_isolation_layer_bounds(state, graph, node, overlays.rotation_preview) {
                Ok(bounds) => bounds,
                Err(message) => {
                    // A throw skips the exit guards, so the next layer must not inherit their paints
                    // (`scene.ts:531`'s catch).
                    canvas.restore_to_count(depth);
                    state.paints.opacity.set_alpha_f(1.0);
                    state
                        .paints
                        .opacity
                        .set_blend_mode(skia_safe::BlendMode::SrcOver);
                    state
                        .paints
                        .effect_layer
                        .set_image_filter(None::<skia_safe::ImageFilter>);
                    state
                        .paints
                        .effect_layer
                        .set_color_filter(None::<skia_safe::ColorFilter>);
                    state
                        .paints
                        .effect_layer
                        .set_blend_mode(skia_safe::BlendMode::SrcOver);
                    state
                        .paints
                        .opacity
                        .set_image_filter(None::<skia_safe::ImageFilter>);
                    return Err(message);
                }
            };
        state.paints.opacity.set_alpha_f(num(&node.opacity) as f32);
        set_paint_blend_mode(&mut state.blenders, &mut state.paints.opacity, blend);
        let record = SaveLayerRec::default()
            .bounds(&layer_bounds)
            .paint(&state.paints.opacity);
        canvas.save_layer(&record);
    }

    let layer_blur = items(&node.effects).iter().find_map(|effect| match effect {
        scene_graph::types::Effect::ShadowEffect(shadow)
            if shadow.visible
                && matches!(shadow.type_.as_str(), "LAYER_BLUR" | "FOREGROUND_BLUR") =>
        {
            Some(shadow.clone())
        }
        _ => None,
    });
    if let Some(blur) = &layer_blur {
        // Entry guard: reset shared paint to known state.
        crate::effects::reset_effect_layer_paint(state);

        let sigma = scene_graph::scene::geometry::visual::blur_sigma(blur.radius);
        let filter = crate::effects::get_cached_blur(state, sigma);
        state.paints.effect_layer.set_image_filter(filter);
        let blur_padding = blur.radius * 2.0;
        // A fixed-size box lets its lines run past it, and the blur covers them where they draw.
        let lines_reach = text_lines_reach(node);
        let bounds =
            viewport_layer_bounds(state, graph, node, blur_padding, overlays.rotation_preview)
                .unwrap_or_else(|| {
                    Rect::new(
                        (-blur_padding) as f32,
                        (lines_reach.0 - blur_padding) as f32,
                        (num(&node.width) + blur_padding) as f32,
                        (lines_reach.1 + blur_padding) as f32,
                    )
                });
        let record = SaveLayerRec::default()
            .bounds(&bounds)
            .paint(&state.paints.effect_layer);
        canvas.save_layer(&record);
    }

    apply_node_transforms(canvas, node, overlays);
    crate::shadows::render_layer_shadows(
        state,
        canvas,
        graph,
        node,
        crate::shadows::LayerPass::Behind,
    )?;
    let shader_effects: Vec<scene_graph::types::ShaderEffect> = items(&node.effects)
        .iter()
        .filter_map(|effect| match effect {
            scene_graph::types::Effect::ShaderEffect(shader) if shader.visible => {
                Some(shader.clone())
            }
            _ => None,
        })
        .collect();
    let mut content = |state: &mut SkiaState, target: &Canvas| -> Result<(), String> {
        render_node_content(state, target, graph, node, overlays)?;
        crate::layout_grids::draw_layout_grids(state, target, node, layout_grids_visible(overlays));
        render_children(
            state,
            target,
            graph,
            node,
            overlays,
            abs_x,
            abs_y,
            has_transformed_ancestor || has_node_transform(node, overlays.rotation_preview),
        )
    };
    let drawn = if shader_effects.is_empty() {
        content(state, canvas)
    } else {
        crate::shaders::effect::draw_shader_effect_chain(
            state,
            canvas,
            graph,
            node,
            &shader_effects,
            &mut content,
        )
    };
    let drawn = drawn.and_then(|()| {
        crate::shadows::render_layer_shadows(
            state,
            canvas,
            graph,
            node,
            crate::shadows::LayerPass::Front,
        )
    });
    if let Err(message) = drawn {
        // A throw skips the exit guards, so the next layer must not inherit their paints
        // (`scene.ts:531`'s catch).
        canvas.restore_to_count(depth);
        state.paints.opacity.set_alpha_f(1.0);
        state
            .paints
            .opacity
            .set_blend_mode(skia_safe::BlendMode::SrcOver);
        state
            .paints
            .effect_layer
            .set_image_filter(None::<skia_safe::ImageFilter>);
        state
            .paints
            .effect_layer
            .set_color_filter(None::<skia_safe::ColorFilter>);
        state
            .paints
            .effect_layer
            .set_blend_mode(skia_safe::BlendMode::SrcOver);
        state
            .paints
            .opacity
            .set_image_filter(None::<skia_safe::ImageFilter>);
        return Err(message);
    }
    if layer_blur.is_some() {
        canvas.restore();
        // Exit guard: ensure shared paint is in clean state.
        crate::effects::reset_effect_layer_paint(state);
    }
    if needs_node_layer {
        canvas.restore();
        state.paints.opacity.set_alpha_f(1.0);
        state
            .paints
            .opacity
            .set_blend_mode(skia_safe::BlendMode::SrcOver);
    }
    canvas.restore();
    Ok(())
}

/// `renderSceneToCanvas(r, canvas, graph, pageId)` (`renderer/pipeline.ts:20`): every child of the
/// page, drawn with the viewport an export sees and every effect drawn whole.
pub fn render_scene_to_canvas(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    page_id: &JsString,
) {
    render_page_to_canvas(state, canvas, graph, page_id, &RenderOverlays::default());
}

/// [`render_scene_to_canvas`] with what `overlays` changes in it, such as the layers a playing
/// canvas leaves to its live islands.
pub fn render_page_to_canvas(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    page_id: &JsString,
    overlays: &RenderOverlays<'_>,
) {
    // `r.nodePaths.releaseUncached()` frees the paths a cache refused; this port keeps every
    // built path for the renderer's life, so an export has nothing to release.
    let prev_viewport = state.world_viewport;
    let preview_mode = state.viewport_image_rendering;
    let previous_full_effects = state.drawing_full_effects;
    state.viewport_image_rendering = false;
    // An export matches the document even when the canvas draws effects cheaply.
    state.drawing_full_effects = true;
    state.world_viewport = Viewport {
        x: -1e9,
        y: -1e9,
        w: 2e9,
        h: 2e9,
    };
    let page_node = graph.node(page_id);
    if let Some(page) = page_node {
        for child_id in items(&page.child_ids) {
            if let Err(message) =
                render_node(state, canvas, graph, child_id, overlays, 0.0, 0.0, false)
            {
                state.report_draw_failure(child_id, &message);
            }
        }
    }
    state.world_viewport = prev_viewport;
    state.viewport_image_rendering = preview_mode;
    state.drawing_full_effects = previous_full_effects;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::ColorProfile;

    /// A graph with a counting id generator, as the SceneGraph's own tests make one.
    fn empty_graph() -> Graph {
        use std::cell::RefCell;
        use std::rc::Rc;
        let counter = Rc::new(RefCell::new(0u32));
        let generator = {
            let counter = Rc::clone(&counter);
            move |_: &Graph| {
                *counter.borrow_mut() += 1;
                let next = *counter.borrow();
                format!("0:{next}")
            }
        };
        Graph::new(Rc::new(RefCell::new(generator))).expect("a graph")
    }

    fn node(kind: &str, width: f64, height: f64) -> SceneNode {
        let mut node = scene_graph::scene::defaults::create_default_node(
            JsString::from("0:3"),
            kind,
            &scene_graph::types::NodePatch::default(),
        )
        .expect("a default node");
        node.width = Field::Value(width);
        node.height = Field::Value(height);
        node.x = Field::Value(0.0);
        node.y = Field::Value(0.0);
        node
    }

    fn viewport(state: &mut SkiaState) {
        state.world_viewport = Viewport {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
    }

    #[test]
    fn a_box_inside_the_viewport_is_drawn() {
        let mut state = SkiaState::new();
        viewport(&mut state);
        let graph = empty_graph();
        let node = node("RECTANGLE", 50.0, 50.0);
        assert!(!is_culled(&state, &graph, &node, 0.0, 0.0, false, None));
    }

    #[test]
    fn a_box_past_the_viewport_is_culled() {
        let mut state = SkiaState::new();
        viewport(&mut state);
        let graph = empty_graph();
        let node = node("RECTANGLE", 50.0, 50.0);
        assert!(is_culled(&state, &graph, &node, 200.0, 0.0, false, None));
        assert!(is_culled(&state, &graph, &node, 0.0, 200.0, false, None));
        assert!(is_culled(&state, &graph, &node, -80.0, 0.0, false, None));
    }

    #[test]
    fn a_container_with_children_is_not_culled_on_its_own_box() {
        let mut state = SkiaState::new();
        viewport(&mut state);
        let graph = empty_graph();
        let mut frame = node("FRAME", 50.0, 50.0);
        frame.child_ids = Field::Value(vec![JsString::from("0:4")]);
        assert!(!is_culled(
            &state, &graph, &frame, 200.0, 200.0, false, None
        ));
        frame.clips_content = Field::Value(true);
        assert!(is_culled(&state, &graph, &frame, 200.0, 200.0, false, None));
    }

    #[test]
    fn a_rotation_preview_turns_the_node_itself() {
        let node = node("RECTANGLE", 50.0, 50.0);
        let id = id_of(&node);
        let preview = RotationPreview {
            node_id: &id,
            angle: 90.0,
        };
        assert!(!has_node_transform(&node, None));
        assert!(has_node_transform(&node, Some(preview)));
        assert_eq!(rotation_of(&node, Some(preview)), 90.0);
    }

    #[test]
    fn a_hidden_or_masked_node_is_not_drawn() {
        let mut node = node("RECTANGLE", 50.0, 50.0);
        let overlays = RenderOverlays::default();
        node.visible = Field::Value(true);
        assert!(draws_node(&node, &overlays));
        node.visible = Field::Value(false);
        assert!(!draws_node(&node, &overlays));
        node.visible = Field::Value(true);
        node.is_mask = Field::Value(true);
        assert!(!draws_node(&node, &overlays));
    }

    #[test]
    fn the_document_colour_space_decides_the_conversion() {
        let mut state = SkiaState::new();
        state.use_document_color_space(Some(&JsString::from("display-p3")));
        assert_eq!(state.document_color_space, ColorProfile::DisplayP3);
        state.use_document_color_space(Some(&JsString::from("srgb")));
        assert_eq!(state.document_color_space, ColorProfile::Srgb);
        state.use_document_color_space(None);
        assert_eq!(state.document_color_space, ColorProfile::Srgb);
    }
}
