//! `canvas/texture.ts`: displacement-map texture effects on a layer.

use canvas_pure::noise::cell_value;
use scene_graph::scene::values::num;
use scene_graph::types::{Effect, SceneNode, TextureEffect};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{
    AlphaType, Canvas, ColorChannel, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode,
    Paint, Rect, SamplingOptions, TileMode, image_filters, images as sk_images,
};

use crate::SkiaState;
use crate::noise::sk_color_space;
use crate::shapes::clip_node_shape;

/// `TEXTURE_TILE_CELLS` (`canvas/texture.ts:10`).
const TEXTURE_TILE_CELLS: usize = 256;

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn wrap_cell(value: i64) -> f64 {
    let m = TEXTURE_TILE_CELLS as i64;
    (((value % m) + m) % m) as f64
}

fn displacement(x: f64, y: f64, frequency: f64, seed: f64, salt: f64) -> f64 {
    let gx = x * frequency;
    let gy = y * frequency;
    let x0 = gx.floor() as i64;
    let y0 = gy.floor() as i64;
    let x1 = ((x0 + 1) % (TEXTURE_TILE_CELLS as i64)) as f64;
    let y1 = ((y0 + 1) % (TEXTURE_TILE_CELLS as i64)) as f64;
    let tx = smooth(gx - (x0 as f64));
    let ty = smooth(gy - (y0 as f64));
    let v00 = cell_value(wrap_cell(x0), wrap_cell(y0), seed, salt);
    let v10 = cell_value(x1, wrap_cell(y0), seed, salt);
    let v01 = cell_value(wrap_cell(x0), y1, seed, salt);
    let v11 = cell_value(x1, y1, seed, salt);
    let top = v00 + (v10 - v00) * tx;
    let bottom = v01 + (v11 - v01) * tx;
    top + (bottom - top) * ty
}

/// `textureDisplacementTile(r, texture, seed)` (`canvas/texture.ts:44`).
pub fn texture_displacement_tile(
    state: &mut SkiaState,
    texture: &TextureEffect,
    seed: f64,
) -> Option<Image> {
    let freq = |size: f64| if size > 0.0 { 1.0 / size } else { 0.0 };
    let fx = freq(texture.texture.noise_size.x);
    let fy = freq(texture.texture.noise_size.y);
    let key = format!("texture:{fx}:{fy}:{seed}");
    if let Some(kept) = state.texture_noise_cache.get(&key) {
        return Some(kept.clone());
    }
    let mut pixels = vec![0u8; TEXTURE_TILE_CELLS * TEXTURE_TILE_CELLS * 4];
    for y in 0..TEXTURE_TILE_CELLS {
        for x in 0..TEXTURE_TILE_CELLS {
            let at = (y * TEXTURE_TILE_CELLS + x) * 4;
            pixels[at] = (displacement(x as f64, y as f64, fx, seed, 1.0) * 256.0).floor() as u8;
            pixels[at + 1] =
                (displacement(x as f64, y as f64, fy, seed, 2.0) * 256.0).floor() as u8;
            pixels[at + 2] = 0;
            pixels[at + 3] = 255;
        }
    }
    let info = ImageInfo::new(
        (TEXTURE_TILE_CELLS as i32, TEXTURE_TILE_CELLS as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(sk_color_space(state.document_color_space)),
    );
    let image =
        sk_images::raster_from_data(&info, Data::new_copy(&pixels), TEXTURE_TILE_CELLS * 4)?;
    state.texture_noise_cache.insert(key, image.clone());
    Some(image)
}

/// `textureEffectOf(node)` (`canvas/texture.ts:82`).
pub fn texture_effect_of(node: &SceneNode) -> Option<&TextureEffect> {
    let effects = node.effects.value()?;
    effects.iter().find_map(|effect| match effect {
        Effect::TextureEffect(t) if t.visible && t.radius > 0.0 => Some(t),
        _ => None,
    })
}

/// `withTextureEffect(r, canvas, node, draw)` (`canvas/texture.ts:94`).
pub fn with_texture_effect(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    draw: impl FnOnce(&mut SkiaState, &Canvas) -> Result<(), String>,
) -> Result<bool, String> {
    let Some(texture) = texture_effect_of(node).cloned() else {
        return Ok(false);
    };
    let seed = texture.texture.seed.value().copied().unwrap_or(0.0);
    let Some(tile) = texture_displacement_tile(state, &texture, seed) else {
        return Ok(false);
    };
    let Some(shader) = tile.to_shader(
        (TileMode::Repeat, TileMode::Repeat),
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
        None,
    ) else {
        return Ok(false);
    };
    let Some(displacement_filter) = image_filters::shader(shader, None) else {
        return Ok(false);
    };
    let Some(filter) = image_filters::displacement_map(
        (ColorChannel::R, ColorChannel::G),
        (texture.radius * 2.0) as f32,
        displacement_filter,
        None,
        None,
    ) else {
        return Ok(false);
    };
    let mut paint = Paint::default();
    paint.set_image_filter(filter);
    let rect = Rect::from_ltrb(0.0, 0.0, num(&node.width) as f32, num(&node.height) as f32);
    if texture.texture.clip_to_shape {
        clip_node_shape(state, canvas, node)?;
    }
    let rec = SaveLayerRec::default().bounds(&rect).paint(&paint);
    canvas.save_layer(&rec);
    let result = draw(state, canvas);
    canvas.restore();
    result.map(|()| true)
}
