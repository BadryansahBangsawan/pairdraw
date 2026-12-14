//! `canvas/effects.ts`: the image and mask filters a shadow or blur draws with, cached per
//! renderer, the clipped background blur, and the effects a reduced-effects canvas leaves out.

use scene_graph::scene::values::num;
use scene_graph::types::{Effect, SceneNode};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::image_filters::{self, CropRect};
use skia_safe::{
    BlendMode, BlurStyle, Canvas, ClipOp, Color4f, ColorFilter, ImageFilter, MaskFilter, Path,
    Rect, TileMode,
};

use crate::SkiaState;
use crate::shapes::clip_node_shape;

/// `Math.round(x)`, as the noise, SDF and shader-colour byte conversions read it.
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// The cache key of a shadow or blur, as `ds:${dx},...` reads in TypeScript.
fn number_key(value: f64) -> String {
    format!("{value:?}")
}

/// `getCachedDropShadow(r, dx, dy, sigma, color)` (`effects.ts:19`).
pub fn get_cached_drop_shadow(
    state: &mut SkiaState,
    dx: f64,
    dy: f64,
    sigma: f64,
    color: Color4f,
) -> Option<ImageFilter> {
    let key = format!(
        "ds:{},{},{},{},{},{},{}",
        number_key(dx),
        number_key(dy),
        number_key(sigma),
        number_key(color.r as f64),
        number_key(color.g as f64),
        number_key(color.b as f64),
        number_key(color.a as f64)
    );
    if let Some(cached) = state.image_filter_cache.get(&key) {
        return Some(cached.clone());
    }
    // CanvasKit answers a zero sigma with null, and the cache disposes what it holds.
    let made = image_filters::drop_shadow_only(
        (dx as f32, dy as f32),
        (sigma as f32, sigma as f32),
        color,
        None,
        None,
        CropRect::NO_CROP_RECT,
    );
    if let Some(filter) = &made {
        state.image_filter_cache.insert(key, filter.clone());
    }
    made
}

/// `getCachedBlur(r, sigma)` (`effects.ts:37`).
pub fn get_cached_blur(state: &mut SkiaState, sigma: f64) -> Option<ImageFilter> {
    let key = format!("blur:{}", number_key(sigma));
    if let Some(cached) = state.image_filter_cache.get(&key) {
        return Some(cached.clone());
    }
    let made = image_filters::blur(
        (sigma as f32, sigma as f32),
        TileMode::Clamp,
        None,
        CropRect::NO_CROP_RECT,
    );
    if let Some(filter) = &made {
        state.image_filter_cache.insert(key, filter.clone());
    }
    made
}

/// `getCachedDecalBlur(r, sigma)` (`effects.ts:48`).
pub fn get_cached_decal_blur(state: &mut SkiaState, sigma: f64) -> Option<ImageFilter> {
    let key = format!("dblur:{}", number_key(sigma));
    if let Some(cached) = state.image_filter_cache.get(&key) {
        return Some(cached.clone());
    }
    let made = image_filters::blur(
        (sigma as f32, sigma as f32),
        TileMode::Decal,
        None,
        CropRect::NO_CROP_RECT,
    );
    if let Some(filter) = &made {
        state.image_filter_cache.insert(key, filter.clone());
    }
    made
}

/// `getCachedMaskBlur(r, sigma)` (`effects.ts:59`).
pub fn get_cached_mask_blur(state: &mut SkiaState, sigma: f64) -> Option<MaskFilter> {
    let key = sigma.to_bits();
    if let Some(cached) = state.mask_filter_cache.get(&key) {
        return Some(cached.clone());
    }
    if sigma <= 0.0 {
        return None;
    }
    let made = MaskFilter::blur(BlurStyle::Normal, sigma as f32, true);
    if let Some(filter) = &made {
        state.mask_filter_cache.insert(key, filter.clone());
    }
    made
}

/// `resetEffectLayerPaint(r)` (`shadows.ts:43`), the shared layer paint back to a known state.
pub fn reset_effect_layer_paint(state: &mut SkiaState) {
    state
        .paints
        .effect_layer
        .set_image_filter(None::<ImageFilter>);
    state
        .paints
        .effect_layer
        .set_color_filter(None::<ColorFilter>);
    state.paints.effect_layer.set_blend_mode(BlendMode::SrcOver);
}

/// `applyClippedBlur(r, canvas, node, sigma, shape)` (`effects.ts:72`): blurs what lies behind the
/// layer, inside its outline, or inside `shape` when the layer's outline is not its box.
pub fn apply_clipped_blur(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    sigma: f64,
    shape: Option<&Path>,
) -> Result<(), String> {
    let rect = Rect::new(0.0, 0.0, num(&node.width) as f32, num(&node.height) as f32);
    // Entry guard: reset shared paint to known state.
    reset_effect_layer_paint(state);

    canvas.save();
    if let Some(shape) = shape {
        canvas.clip_path(shape, ClipOp::Intersect, true);
    } else {
        clip_node_shape(state, canvas, node)?;
    }
    match get_cached_blur(state, sigma) {
        Some(filter) => {
            let record = SaveLayerRec::default()
                .bounds(&rect)
                .backdrop(&filter)
                .backdrop_tile_mode(TileMode::Clamp);
            canvas.save_layer(&record);
        }
        None => {
            let record = SaveLayerRec::default().bounds(&rect);
            canvas.save_layer(&record);
        }
    }
    canvas.restore();
    // Exit guard: ensure shared paint is in clean state.
    reset_effect_layer_paint(state);
    canvas.restore();
    Ok(())
}

/// Whether a node carries an effect a reduced-effects canvas leaves out, so a picture recorded on
/// one would not match an export (`hasReducibleEffects`, `effects.ts:149`).
pub fn has_reducible_effects(node: &SceneNode) -> bool {
    let effects = node.effects.value().map_or(&[][..], Vec::as_slice);
    effects.iter().any(|effect| match effect {
        Effect::ShadowEffect(shadow) => {
            shadow.visible && shadow.type_.as_str() == "BACKGROUND_BLUR"
        }
        Effect::NoiseEffect(noise) => noise.visible,
        _ => false,
    })
}
