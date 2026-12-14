//! `canvas/masks.ts`: a mask draws the children under it, through its own alpha, luminance or
//! shape.

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, MaskType, SceneNode};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{BlendMode, Canvas, ColorFilter, ImageFilter, Rect};

use crate::SkiaState;
use crate::effects::reset_effect_layer_paint;
use crate::scene::RenderOverlays;

/// A box in a layer's own coordinates, as the mask layer bounds take it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectBox {
    fn ltrb(&self) -> Rect {
        Rect::new(
            self.x as f32,
            self.y as f32,
            (self.x + self.width) as f32,
            (self.y + self.height) as f32,
        )
    }
}

fn union_bounds(bounds: &[Option<RectBox>]) -> Option<RectBox> {
    let mut result: Option<RectBox> = None;
    for bound in bounds.iter().flatten() {
        let Some(current) = result else {
            result = Some(*bound);
            continue;
        };
        let min_x = current.x.min(bound.x);
        let min_y = current.y.min(bound.y);
        let max_x = (current.x + current.width).max(bound.x + bound.width);
        let max_y = (current.y + current.height).max(bound.y + bound.height);
        result = Some(RectBox {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        });
    }
    result
}

/// A mask's type for a child, when it is a visible mask.
pub type MaskTypeLookup<'a> = &'a dyn Fn(&Graph, &JsString) -> Option<MaskType>;
/// One child drawn by the masked loop.
pub type ChildRender<'a> = &'a mut dyn FnMut(&mut SkiaState, &Canvas, &Graph, &JsString);
/// The box a masked child's silhouette can cover.
pub type ChildBounds<'a> = &'a dyn Fn(&Graph, &JsString) -> Option<RectBox>;

/// `renderMaskedChildIds(r, canvas, childIds, getVisibleMaskType, renderChild, renderMask,
/// getChildBounds)` (`masks.ts:25`): every run of masks draws the children under it through them.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/masks.ts's renderMaskedChildIds"
)]
pub fn render_masked_child_ids(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    child_ids: &[JsString],
    get_visible_mask_type: MaskTypeLookup<'_>,
    render_child: ChildRender<'_>,
    render_mask: ChildRender<'_>,
    get_child_bounds: Option<ChildBounds<'_>>,
) {
    let mut index = 0;
    while index < child_ids.len() {
        let child_id = &child_ids[index];
        if get_visible_mask_type(graph, child_id).is_none() {
            render_child(state, canvas, graph, child_id);
            index += 1;
            continue;
        };

        let mut masks: Vec<(JsString, MaskType)> = Vec::new();
        let mut mask_index = index;
        while mask_index < child_ids.len() {
            let Some(mask_type) = get_visible_mask_type(graph, &child_ids[mask_index]) else {
                break;
            };
            masks.push((child_ids[mask_index].clone(), mask_type));
            mask_index += 1;
        }

        let start = mask_index;
        let mut end = start;
        while end < child_ids.len() && get_visible_mask_type(graph, &child_ids[end]).is_none() {
            end += 1;
        }
        if start == end {
            index = mask_index;
            continue;
        }

        let luma_filter = masks
            .iter()
            .any(|(_, mask_type)| *mask_type == MaskType::Luminance)
            .then(ColorFilter::luma);
        let bounds = get_child_bounds.and_then(|get_bounds| {
            let mut boxes: Vec<Option<RectBox>> = Vec::new();
            for (mask_id, _) in &masks {
                boxes.push(get_bounds(graph, mask_id));
            }
            for id in &child_ids[start..end] {
                boxes.push(get_bounds(graph, id));
            }
            union_bounds(&boxes)
        });
        let layer_bounds = bounds.map(|bounds| bounds.ltrb());

        reset_effect_layer_paint(state);
        canvas.save();
        match &layer_bounds {
            Some(layer_bounds) => {
                let record = SaveLayerRec::default()
                    .paint(&state.paints.effect_layer)
                    .bounds(layer_bounds);
                canvas.save_layer(&record);
            }
            None => {
                let record = SaveLayerRec::default().paint(&state.paints.effect_layer);
                canvas.save_layer(&record);
            }
        }
        for child_id in &child_ids[start..end] {
            render_child(state, canvas, graph, child_id);
        }

        reset_effect_layer_paint(state);
        state.paints.effect_layer.set_blend_mode(BlendMode::DstIn);
        match &layer_bounds {
            Some(layer_bounds) => {
                let record = SaveLayerRec::default()
                    .paint(&state.paints.effect_layer)
                    .bounds(layer_bounds);
                canvas.save_layer(&record);
            }
            None => {
                let record = SaveLayerRec::default().paint(&state.paints.effect_layer);
                canvas.save_layer(&record);
            }
        }
        for (mask_id, mask_type) in &masks {
            if *mask_type == MaskType::Luminance
                && let Some(luma) = &luma_filter
            {
                reset_effect_layer_paint(state);
                state
                    .paints
                    .effect_layer
                    .set_color_filter(Some(luma.clone()));
                match &layer_bounds {
                    Some(layer_bounds) => {
                        let record = SaveLayerRec::default()
                            .paint(&state.paints.effect_layer)
                            .bounds(layer_bounds);
                        canvas.save_layer(&record);
                    }
                    None => {
                        let record = SaveLayerRec::default().paint(&state.paints.effect_layer);
                        canvas.save_layer(&record);
                    }
                }
                render_mask(state, canvas, graph, mask_id);
                // Skia's luma is that of the premultiplied color; Figma also scales it by the
                // mask's alpha, so a mask at half opacity shows a quarter of what it masks.
                reset_effect_layer_paint(state);
                state.paints.effect_layer.set_blend_mode(BlendMode::DstIn);
                match &layer_bounds {
                    Some(layer_bounds) => {
                        let record = SaveLayerRec::default()
                            .paint(&state.paints.effect_layer)
                            .bounds(layer_bounds);
                        canvas.save_layer(&record);
                    }
                    None => {
                        let record = SaveLayerRec::default().paint(&state.paints.effect_layer);
                        canvas.save_layer(&record);
                    }
                }
                render_mask(state, canvas, graph, mask_id);
                canvas.restore();
                canvas.restore();
                continue;
            }
            render_mask(state, canvas, graph, mask_id);
        }
        canvas.restore();

        canvas.restore();
        canvas.restore();
        reset_effect_layer_paint(state);
        index = end;
    }
}

/// `renderMaskNodeContent(r, canvas, graph, node, overlays, absX, absY)` (`scene.ts:175`): a mask
/// draws its own content and its children, with its opacity and layer blur reaching what it covers.
pub fn render_mask_node_content(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    overlays: &RenderOverlays<'_>,
    abs_x: f64,
    abs_y: f64,
) -> Result<(), String> {
    canvas.save();
    canvas.translate((num(&node.x) as f32, num(&node.y) as f32));
    // As in Figma, a mask's opacity and layer blur reach what it masks; its blend mode does not.
    let blur = node.effects.value().and_then(|effects| {
        effects.iter().find_map(|effect| match effect {
            scene_graph::types::Effect::ShadowEffect(shadow)
                if shadow.visible
                    && matches!(shadow.type_.as_str(), "LAYER_BLUR" | "FOREGROUND_BLUR") =>
            {
                Some(shadow.clone())
            }
            _ => None,
        })
    });
    let opacity = num(&node.opacity);
    let layered = opacity < 1.0 || blur.is_some();
    if layered {
        let radius = blur.as_ref().map_or(0.0, |blur| blur.radius);
        let padding = radius * 2.0;
        // A fixed-size text's lines run past its box, and the mask covers them where they draw.
        let reach = scene_graph::scene::geometry::text_overflow::text_lines_reach(node);
        state.paints.opacity.set_alpha_f(opacity as f32);
        state.paints.opacity.set_blend_mode(BlendMode::SrcOver);
        match &blur {
            Some(blur) => {
                let sigma = scene_graph::scene::geometry::visual::blur_sigma(blur.radius);
                let filter = crate::effects::get_cached_blur(state, sigma);
                state.paints.opacity.set_image_filter(filter);
            }
            None => {
                state.paints.opacity.set_image_filter(None::<ImageFilter>);
            }
        }
        let bounds = Rect::new(
            (-padding) as f32,
            (reach.0 - padding) as f32,
            (num(&node.width) + padding) as f32,
            (reach.1 + padding) as f32,
        );
        {
            let record = SaveLayerRec::default()
                .paint(&state.paints.opacity)
                .bounds(&bounds);
            canvas.save_layer(&record);
        }
        state.paints.opacity.set_image_filter(None::<ImageFilter>);
    }
    crate::scene::apply_node_transforms(canvas, node, overlays);
    let mask_type = node.mask_type.value().copied().unwrap_or(MaskType::Alpha);
    if mask_type == MaskType::Vector {
        let opaque = opaque_fills(node);
        crate::scene::render_node_content(state, canvas, graph, &opaque, overlays)?;
    } else {
        crate::scene::render_node_content(state, canvas, graph, node, overlays)?;
    }
    // A group or frame used as a mask masks with what its layers draw, as in Figma.
    crate::scene::render_children(
        state,
        canvas,
        graph,
        node,
        overlays,
        abs_x + num(&node.x),
        abs_y + num(&node.y),
        true,
    )?;
    if layered {
        canvas.restore();
    }
    canvas.restore();
    Ok(())
}

/// `opaqueFills(node)` (`scene.ts:199`): an outline mask masks with its shape alone.
pub fn opaque_fills(node: &SceneNode) -> SceneNode {
    let mut proxy = node.clone();
    let fills = node.fills.value().cloned().unwrap_or_default();
    proxy.fills = scene_graph::types::Field::Value(
        fills
            .into_iter()
            .map(|mut fill| {
                fill.opacity = 1.0;
                fill.color.a = 1.0;
                fill
            })
            .collect(),
    );
    proxy
}
