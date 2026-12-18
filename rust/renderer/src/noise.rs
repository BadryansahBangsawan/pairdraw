//! `canvas/noise/{shader,tile,render}.ts` and the noise-effect helpers of `canvas/effects.ts`
//! and `canvas/fills.ts`. Pure math and tables come from `canvas_pure::noise`.

use canvas_pure::noise::{
    CELL_VALUE_STEP, LEVEL_STEP, NOISE_TILE_CELLS, cell_value, noise_cell, noise_contrast,
    noise_level_shares, noise_mean_level,
};
use scene_graph::scene::values::num;
use scene_graph::types::{
    Color, Effect, Field, Fill, NoiseEffect, NoiseEffectParams, NoiseEffectType, NoiseType,
    SceneNode, Vector,
};
use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, CubicResampler, Data, FilterMode, Image, ImageInfo,
    MipmapMode, Paint, Rect, RuntimeEffect, SamplingOptions, Shader, TileMode, images as sk_images,
    named_gamut, named_transfer_fn,
};

use crate::SkiaState;
use crate::blend::set_paint_blend_mode;
use crate::colors::ColorProfile;
use crate::shapes::clip_node_shape;

/// `NOISE_GRAIN_SOURCE` (`canvas/noise/shader.ts:19`): verbatim SkSL source.
const NOISE_GRAIN_SOURCE: &str = "
uniform shader levels;
uniform shader colors;
uniform float2 cell;
uniform float contrast;
uniform float center;
uniform float mode;
uniform half4 primary;
uniform half4 secondary;
uniform float opacity;
uniform float snap;
uniform float2 toOutputX;
uniform float2 toOutputY;
uniform float2 toOutputOrigin;
uniform float2 fromOutputX;
uniform float2 fromOutputY;
uniform float2 fromOutputOrigin;

/** A level, 0 to 1, stretched around the mean and quantised to Figma's 17 steps. */
float shaped(float level) {
  float v = clamp(center + (level - center) * contrast, 0.0, 1.0);
  return floor(v * 16.0 + 0.5) / 16.0;
}

half4 main(float2 p) {
  if (snap > 0.5) {
    float2 q = floor(toOutputOrigin + p.x * toOutputX + p.y * toOutputY) + 0.5;
    p = fromOutputOrigin + q.x * fromOutputX + q.y * fromOutputY;
  }
  float2 c = p / cell;
  // 15 to a level in a byte: 255 / 240 turns a channel back into sixteenths.
  half2 l = levels.eval(c).rg * half(255.0 / 240.0);
  if (mode > 1.5) {
    // Figma's multitone colours keep near grey: each channel strays 0.56 as far as a uniform one.
    half3 rgb = half3(0.5) + (colors.eval(floor(c) + 0.5).rgb - half3(0.5)) * 0.56;
    half a = half(shaped(l.r) * opacity);
    return half4(rgb * a, a);
  }
  half a1 = half(shaped(l.r)) * primary.a;
  if (mode < 0.5) return half4(primary.rgb * a1, a1);
  half a2 = half(shaped(l.g)) * secondary.a;
  return half4(primary.rgb * a1 + secondary.rgb * a2, min(half(1.0), a1 + a2));
}
";

/// `skColorSpace(ck, space)` (`canvas/renderer/colors.ts:19`).
pub fn sk_color_space(profile: ColorProfile) -> ColorSpace {
    match profile {
        ColorProfile::DisplayP3 => {
            ColorSpace::new_rgb(&named_transfer_fn::SRGB, &named_gamut::DISPLAY_P3)
                .unwrap_or_else(ColorSpace::new_srgb)
        }
        ColorProfile::Srgb => ColorSpace::new_srgb(),
    }
}

/// `noiseEffectOf(fill, color)` (`canvas/fills.ts:28`).
pub fn noise_effect_of(fill: &Fill, color: Color) -> NoiseEffect {
    let noise_type = fill
        .noise_type
        .value()
        .copied()
        .unwrap_or(NoiseType::Monotone);
    let noise_size = fill
        .noise_size
        .value()
        .cloned()
        .unwrap_or(Vector { x: 0.5, y: 0.5 });
    let density = fill.density.value().copied().unwrap_or(0.4);
    let opacity = if noise_type == NoiseType::Multitone {
        Field::Value(1.0)
    } else {
        Field::Absent
    };
    let secondary_color = if noise_type == NoiseType::Duotone {
        Field::Value(Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        })
    } else {
        Field::Absent
    };
    NoiseEffect {
        blend_mode: Field::Absent,
        color,
        visible: true,
        type_: NoiseEffectType::Noise,
        noise: NoiseEffectParams {
            noise_type,
            noise_size,
            density,
            opacity,
            secondary_color,
            seed: Field::Absent,
            key_order: scene_graph::types::KeyOrder::default(),
        },
        key_order: scene_graph::types::KeyOrder::default(),
    }
}

fn level_of(u: f64, shares: &[f64]) -> u8 {
    let mut at = 0usize;
    while at < shares.len() && u >= shares[at] {
        at += 1;
    }
    at as u8
}

fn cached_tile(
    state: &mut SkiaState,
    key: String,
    build: impl FnOnce() -> Vec<u8>,
) -> Option<Image> {
    if let Some(kept) = state.noise_tile_cache.get(&key) {
        return Some(kept.clone());
    }
    let pixels = build();
    let info = ImageInfo::new(
        (NOISE_TILE_CELLS as i32, NOISE_TILE_CELLS as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(sk_color_space(state.document_color_space)),
    );
    let image = sk_images::raster_from_data(&info, Data::new_copy(&pixels), NOISE_TILE_CELLS * 4)?;
    state.noise_tile_cache.insert(key, image.clone());
    Some(image)
}

/// `noiseLevelTile(r, shares, seed)` (`canvas/noise/tile.ts:59`).
pub fn noise_level_tile(state: &mut SkiaState, shares: &[f64], seed: f64) -> Option<Image> {
    let shares_key: String = shares
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let key = format!("levels:{seed}:{shares_key}");
    cached_tile(state, key, || {
        let mut pixels = vec![0u8; NOISE_TILE_CELLS * NOISE_TILE_CELLS * 4];
        for y in 0..NOISE_TILE_CELLS {
            for x in 0..NOISE_TILE_CELLS {
                let u = cell_value(x as f64, y as f64, seed, 0.0);
                let at = (y * NOISE_TILE_CELLS + x) * 4;
                pixels[at] = level_of(u, shares) * LEVEL_STEP;
                pixels[at + 1] = level_of(1.0 - u - CELL_VALUE_STEP, shares) * LEVEL_STEP;
                pixels[at + 3] = 255;
            }
        }
        pixels
    })
}

/// `noiseColorTile(r, seed)` (`canvas/noise/tile.ts:81`).
pub fn noise_color_tile(state: &mut SkiaState, seed: f64) -> Option<Image> {
    let key = format!("colors:{seed}");
    cached_tile(state, key, || {
        let mut pixels = vec![0u8; NOISE_TILE_CELLS * NOISE_TILE_CELLS * 4];
        for y in 0..NOISE_TILE_CELLS {
            for x in 0..NOISE_TILE_CELLS {
                let at = (y * NOISE_TILE_CELLS + x) * 4;
                for channel in 0..3 {
                    let v = (cell_value(x as f64, y as f64, seed, (channel + 1) as f64) * 256.0)
                        .floor();
                    pixels[at + channel] = v as u8;
                }
                pixels[at + 3] = 255;
            }
        }
        pixels
    })
}

fn tile_shader(tile: &Image, blend: bool) -> Option<Shader> {
    let sampling = if blend {
        SamplingOptions::from(CubicResampler { b: 0.0, c: 0.5 })
    } else {
        SamplingOptions::new(FilterMode::Nearest, MipmapMode::None)
    };
    tile.to_shader((TileMode::Repeat, TileMode::Repeat), sampling, None)
}

fn noise_grain_effect(state: &mut SkiaState) -> Option<RuntimeEffect> {
    if let Some(cached) = &state.noise_grain_effect {
        return cached.clone();
    }
    let compiled = RuntimeEffect::make_for_shader(NOISE_GRAIN_SOURCE, None).ok();
    state.noise_grain_effect = Some(compiled.clone());
    compiled
}

fn pack_noise_uniforms(effect: &RuntimeEffect, noise: &NoiseEffect, shares: &[f64]) -> Data {
    let grain = &noise.noise;
    let size = grain.noise_size.x.max(grain.noise_size.y);
    let primary = &noise.color;
    let secondary = grain.secondary_color.value().unwrap_or(primary);
    let cell_x = noise_cell(grain.noise_size.x) as f32;
    let cell_y = noise_cell(grain.noise_size.y) as f32;
    let contrast = noise_contrast(size).unwrap_or(1.0) as f32;
    let center = noise_mean_level(shares) as f32;
    let mode = match grain.noise_type {
        NoiseType::Monotone => 0.0_f32,
        NoiseType::Duotone => 1.0_f32,
        NoiseType::Multitone => 2.0_f32,
    };
    let opacity = grain.opacity.value().copied().unwrap_or(1.0) as f32;

    let mut bytes = vec![0u8; effect.uniform_size()];
    let write_floats = |buf: &mut [u8], off: usize, vals: &[f32]| {
        for (i, v) in vals.iter().enumerate() {
            let pos = off + i * 4;
            if pos + 4 <= buf.len() {
                buf[pos..pos + 4].copy_from_slice(&v.to_ne_bytes());
            }
        }
    };

    for uniform in effect.uniforms() {
        let off = uniform.offset();
        match uniform.name() {
            "cell" => write_floats(&mut bytes, off, &[cell_x, cell_y]),
            "contrast" => write_floats(&mut bytes, off, &[contrast]),
            "center" => write_floats(&mut bytes, off, &[center]),
            "mode" => write_floats(&mut bytes, off, &[mode]),
            "primary" => write_floats(
                &mut bytes,
                off,
                &[
                    primary.r as f32,
                    primary.g as f32,
                    primary.b as f32,
                    primary.a as f32,
                ],
            ),
            "secondary" => write_floats(
                &mut bytes,
                off,
                &[
                    secondary.r as f32,
                    secondary.g as f32,
                    secondary.b as f32,
                    secondary.a as f32,
                ],
            ),
            "opacity" => write_floats(&mut bytes, off, &[opacity]),
            _ => {}
        }
    }
    Data::new_copy(&bytes)
}

/// `renderFigmaNoiseEffects` (`canvas/noise/render.ts:59`).
pub fn render_figma_noise_effects(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    clip: impl FnOnce(&mut SkiaState, &Canvas),
    noises: &[NoiseEffect],
    opacity: Option<f64>,
    blend_mode: Option<&str>,
) -> bool {
    if noises.is_empty() {
        return true;
    }
    let Some(effect) = noise_grain_effect(state) else {
        return false;
    };

    canvas.save();
    clip(state, canvas);
    let mut paint = Paint::default();
    paint.set_anti_alias(false);
    set_paint_blend_mode(&mut state.blenders, &mut paint, blend_mode);
    if let Some(alpha) = opacity {
        paint.set_alpha_f(alpha as f32);
    }
    let box_rect = Rect::from_ltrb(0.0, 0.0, num(&node.width) as f32, num(&node.height) as f32);

    for noise in noises {
        let Ok(shares) = noise_level_shares(noise.noise.density) else {
            continue;
        };
        let seed = noise.noise.seed.value().copied().unwrap_or(0.0);
        let blend =
            noise_cell(noise.noise.noise_size.x).max(noise_cell(noise.noise.noise_size.y)) > 1.0;
        let Some(level_tile) = noise_level_tile(state, &shares, seed) else {
            continue;
        };
        let color_tile = if noise.noise.noise_type == NoiseType::Multitone {
            match noise_color_tile(state, seed) {
                Some(t) => t,
                None => continue,
            }
        } else {
            level_tile.clone()
        };
        let Some(levels_shader) = tile_shader(&level_tile, blend) else {
            continue;
        };
        let Some(colors_shader) = tile_shader(&color_tile, false) else {
            continue;
        };
        let uniforms = pack_noise_uniforms(&effect, noise, &shares);
        let Some(shader) = effect.make_shader(
            uniforms,
            &[
                ChildPtr::Shader(levels_shader),
                ChildPtr::Shader(colors_shader),
            ],
            None,
        ) else {
            continue;
        };
        paint.set_shader(shader);
        canvas.draw_rect(box_rect, &paint);
        paint.set_shader(None);
    }

    canvas.restore();
    true
}

/// `renderNoiseEffects(r, canvas, node)` (`canvas/effects.ts:162`).
pub fn render_noise_effects(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode) {
    let effects = node.effects.value().map_or(&[][..], Vec::as_slice);
    let noises: Vec<NoiseEffect> = effects
        .iter()
        .filter_map(|e| match e {
            Effect::NoiseEffect(n) if n.visible => Some(n.clone()),
            _ => None,
        })
        .collect();
    if noises.is_empty() {
        return;
    }
    render_figma_noise_effects(
        state,
        canvas,
        node,
        |state, target| {
            let _ = clip_node_shape(state, target, node);
        },
        &noises,
        None,
        None,
    );
}
