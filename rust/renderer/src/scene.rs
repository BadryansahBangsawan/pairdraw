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
use skia_safe::{Canvas, Rect, Vector};

use crate::SkiaState;
use crate::blend::{needs_isolated_blend_layer, set_paint_blend_mode};
use crate::fills::{draw_node_fill, paint_fills};
use crate::shapes::clip_node_shape;
use crate::visual_bounds::{clips_children, map_visual_bounds, sk_rect, subtree_visual_bounds};
use crate::{Viewport, sk_matrix};

/// The rotation a canvas previews on a node while it drags, which every draw reads as the node's
/// own (`projectedNode`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationPreview<'a> {
    pub node_id: &'a JsString,
    pub angle: f64,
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
    /// Frames a playing prototype draws from its play scenes (milestone 4).
    pub play_islands: Option<&'a BTreeSet<JsString>>,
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
fn world_matrix(graph: &Graph, node: &SceneNode, preview: Option<RotationPreview>) -> Mat3 {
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
fn apply_node_transforms(canvas: &Canvas, node: &SceneNode, overlays: &RenderOverlays) {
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
fn render_node_content(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    overlays: &RenderOverlays,
) {
    // R7 draws a SECTION with `renderSection`, a COMPONENT_SET with `renderComponentSet` (its
    // dashed editing border) and a BOOLEAN_OPERATION with `renderBooleanOperation`; every other
    // type draws through `renderShape`, which is where all of them start.
    let _ = overlays;
    render_shape(state, canvas, node, graph);
}

/// `renderShape(r, canvas, node, graph)` (`scene.ts:685`). Its effect raster cache and node
/// picture cache key on the layer's effects and the canvas's zoom, which R5 adds with
/// `renderEffects`; a layer with no effects goes straight to `renderShapeUncached`, as it does in
/// the export renderer R1 is proven on.
pub fn render_shape(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, graph: &Graph) {
    render_shape_uncached(state, canvas, node, graph);
}

/// `renderShapeUncached(r, canvas, node, graph)` (`scene.ts:1166`): a shape with its own effects,
/// where Figma puts inner shadows over the fills and under the strokes.
pub fn render_shape_uncached(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) {
    // `renderEffects(behind)` and `renderEffects(front)` draw the drop and inner shadows (R5), and
    // `withTextureEffect` a texture fill (R4).
    paint_shape_content(state, canvas, node, graph);
}

/// `paintShapeContent(r, canvas, node, graph, afterFills)` (`scene.ts:1180`): a shape's fills, and
/// between them and the strokes the inner shadows of `afterFills` (R5).
pub fn paint_shape_content(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) {
    // `getStrokeGeometry`, `getVectorPaths` and `vectorStrokePaths` are R2's and R3's cached paths,
    // `paintNodeStrokes` draws a stroke with its alignment, dashes and arrow heads (R2), and
    // `drawVectorMultiStyleFills` a vector's per-region fills (R3). `drawTextEmoji` draws a text's
    // emoji over whatever fills it (R6).
    let fills = items(&node.fills);
    paint_fills(state, fills, node, graph, &mut |state, fill| {
        draw_node_fill(state, canvas, node, fill);
    });
}

/// `renderChildren(r, canvas, graph, node, overlays, absX, absY, hasTransformedAncestor)`
/// (`scene.ts:297`): a container's children, clipped to its shape when it clips its content.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's renderChildren, so the port stays a line-by-line match"
)]
fn render_children(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    overlays: &RenderOverlays,
    abs_x: f64,
    abs_y: f64,
    has_transformed_ancestor: bool,
) {
    if kind_of(node) == "BOOLEAN_OPERATION" {
        return;
    }
    let is_clippable_container = matches!(kind_of(node), "FRAME" | "COMPONENT" | "INSTANCE");
    let child_ids = drawn_child_ids(node);
    if is_clippable_container && clips_children(node) && !child_ids.is_empty() {
        canvas.save();
        clip_node_shape(canvas, node);
        // A frame a playing prototype scrolled draws its content moved by the offset, inside the
        // clip (`overlays.playScroll`, milestone 4).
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
}

/// `renderChildIds(r, canvas, graph, childIds, overlays, absX, absY, hasTransformedAncestor,
/// scroll)` (`scene.ts:224`).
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
    // R5 owns masks: `renderMaskedChildIds` (`canvas/masks.ts`) takes the five callbacks this loop
    // is (is the child a mask, draw a child, draw a mask, a mask's silhouette, the mask's run) and
    // draws a visible mask and the children it covers through them. With no mask it draws every
    // child in order, which is what R1 does; `liftedChildIds`, the order a scrolled prototype
    // frame draws its fixed children above the content, waits for milestone 4's play overlays.
    for child_id in child_ids {
        if let Err(message) = render_node(
            state,
            canvas,
            graph,
            child_id,
            overlays,
            abs_x,
            abs_y,
            has_transformed_ancestor,
        ) {
            state.report_draw_failure(child_id, &message);
        }
    }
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
    // `playSceneGraph` draws a frame a playing prototype changed from its play scene (milestone 4),
    // and `stickyPlaceholderNode` swaps a sticky's content for its placeholder while the canvas
    // asks for one (R7). R1 draws the node the document holds.
    let node = found;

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
                    return Err(message);
                }
            };
        state.paints.opacity.set_alpha_f(num(&node.opacity) as f32);
        set_paint_blend_mode(&mut state.paints.opacity, blend);
        let record = SaveLayerRec::default()
            .bounds(&layer_bounds)
            .paint(&state.paints.opacity);
        canvas.save_layer(&record);
    }

    // `layerBlur` opens a second layer whose paint carries `getCachedBlur(blurSigma(radius))`, with
    // the layer padding a fixed-size box's lines reach past it (R5, `shadows/`).
    apply_node_transforms(canvas, node, overlays);
    render_node_content(state, canvas, graph, node, overlays);
    render_children(
        state,
        canvas,
        graph,
        node,
        overlays,
        abs_x,
        abs_y,
        has_transformed_ancestor || has_node_transform(node, overlays.rotation_preview),
    );
    // `renderLayerShadows(r, canvas, graph, node, 'front')` draws a container's shadows over its
    // children (R5).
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
    // `r.nodePaths.releaseUncached()` is R2's path caches.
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
            if let Err(message) = render_node(
                state,
                canvas,
                graph,
                child_id,
                &RenderOverlays::default(),
                0.0,
                0.0,
                false,
            ) {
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
