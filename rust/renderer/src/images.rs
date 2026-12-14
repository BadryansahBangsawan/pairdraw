//! `canvas/images/{sampling,adjustments}.ts`, `canvas/shaders/{draw,compile,sdf}.ts`, and the
//! image paint branch of `canvas/fills.ts`.

use std::f64::consts::PI;

use ferrigura_jsmath::node::{cos, sin};
use scene_graph::matrix::{Mat3, invert, multiply, rotated, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Fill, ImageFilters, JsString, Matrix as SgMatrix, SceneNode, Stroke};
use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{
    CubicResampler, Data, FilterMode, Image, MipmapMode, Paint, RuntimeEffect, SamplingOptions,
    Shader, TileMode,
};

use crate::effects::js_round;
use crate::{SkiaState, sk_matrix};

const SCALE_TOLERANCE: f64 = 1e-6;
const PIXEL_TOLERANCE: f64 = 1e-3;

fn translated(dx: f64, dy: f64) -> Mat3 {
    [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0]
}

fn is_unit_scale(value: f64) -> bool {
    (value.abs() - 1.0).abs() < SCALE_TOLERANCE
}

fn is_zero(value: f64) -> bool {
    value.abs() < SCALE_TOLERANCE
}

fn is_whole_pixel(value: f64) -> bool {
    (value - js_round(value)).abs() < PIXEL_TOLERANCE
}

/// `makeImageFillLocalMatrix(fill, node, imgW, imgH, size)` (`scene-graph/src/images.ts:23`).
#[expect(
    clippy::too_many_arguments,
    reason = "matches makeImageFillLocalMatrix so Fill and Stroke share one implementation"
)]
pub fn make_image_fill_local_matrix(
    scale_mode: &str,
    image_transform: Option<&SgMatrix>,
    image_rotation: Option<f64>,
    scale_opt: Option<f64>,
    node_w: f64,
    node_h: f64,
    img_w: f64,
    img_h: f64,
    preview_size: Option<(f64, f64)>,
) -> Mat3 {
    let (size_w, size_h) = preview_size.unwrap_or((img_w, img_h));
    if scale_mode == "CROP" {
        if let Some(t) = image_transform {
            let mat: Mat3 = [t.m00, t.m01, t.m02, t.m10, t.m11, t.m12, 0.0, 0.0, 1.0];
            if let Some(inv) = invert(&mat) {
                return multiply(
                    &multiply(&scaled(node_w, node_h, 0.0, 0.0), &inv),
                    &scaled(1.0 / img_w, 1.0 / img_h, 0.0, 0.0),
                );
            }
        }
        return scaled(node_w / img_w, node_h / img_h, 0.0, 0.0);
    }

    let radians = (image_rotation.unwrap_or(0.0) * PI) / 180.0;
    let c = cos(radians).abs();
    let s = sin(radians).abs();
    let turned_w = size_w * c + size_h * s;
    let turned_h = size_w * s + size_h * c;
    let turned = multiply(
        &multiply(
            &multiply(
                &translated(turned_w / 2.0, turned_h / 2.0),
                &rotated(radians, 0.0, 0.0),
            ),
            &translated(-size_w / 2.0, -size_h / 2.0),
        ),
        &scaled(size_w / img_w, size_h / img_h, 0.0, 0.0),
    );
    if scale_mode == "TILE" {
        let tile_scale = match scale_opt {
            Some(v) if v > 0.0 => v,
            _ => 1.0,
        };
        return multiply(&scaled(tile_scale, tile_scale, 0.0, 0.0), &turned);
    }
    let fit = scale_mode == "FIT";
    let sx = node_w / turned_w;
    let sy = node_h / turned_h;
    let factor = if fit { sx.min(sy) } else { sx.max(sy) };
    multiply(
        &multiply(
            &translated(
                (node_w - turned_w * factor) / 2.0,
                (node_h - turned_h * factor) / 2.0,
            ),
            &scaled(factor, factor, 0.0, 0.0),
        ),
        &turned,
    )
}

/// `landsOnOutputPixels(r, node, graph, localMatrix)` (`canvas/images/sampling.ts:25`).
pub fn lands_on_output_pixels(
    state: &SkiaState,
    node: &SceneNode,
    graph: &Graph,
    local_matrix: &Mat3,
) -> bool {
    let Some(output_from_world) = state.supersampled_output else {
        return false;
    };
    let world = graph.world_matrix_of(node);
    let m = multiply(&multiply(&output_from_world, &world), local_matrix);
    let [xx, xy, tx, yx, yy, ty, _, _, _] = m;
    let upright = is_unit_scale(xx) && is_unit_scale(yy) && is_zero(xy) && is_zero(yx);
    let quarter_turned = is_zero(xx) && is_zero(yy) && is_unit_scale(xy) && is_unit_scale(yx);
    (upright || quarter_turned) && is_whole_pixel(tx) && is_whole_pixel(ty)
}

/// `drawOffOutputGrid(r, draw)` (`canvas/images/sampling.ts:44`).
pub fn draw_off_output_grid<T>(state: &mut SkiaState, draw: impl FnOnce(&mut SkiaState) -> T) -> T {
    let output = state.supersampled_output.take();
    let result = draw(state);
    state.supersampled_output = output;
    result
}

fn image_tile_mode(scale_mode: &str) -> TileMode {
    match scale_mode {
        "TILE" => TileMode::Repeat,
        "FIT" => TileMode::Decal,
        _ => TileMode::Clamp,
    }
}

/// `makeImageShader(r, img, scaleMode, localMatrix, pixelExact)` (`canvas/images/sampling.ts:60`).
pub fn make_image_shader(
    img: &Image,
    scale_mode: &str,
    local_matrix: &Mat3,
    pixel_exact: bool,
) -> Option<Shader> {
    let tile_mode = image_tile_mode(scale_mode);
    let matrix = sk_matrix(local_matrix);
    let sampling = if pixel_exact {
        SamplingOptions::new(FilterMode::Nearest, MipmapMode::None)
    } else if scale_mode == "TILE" {
        SamplingOptions::from(CubicResampler {
            b: 1.0 / 3.0,
            c: 1.0 / 3.0,
        })
    } else {
        SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear)
    };
    img.to_shader((tile_mode, tile_mode), sampling, Some(&matrix))
}

/// `adjustmentsSource` (`canvas/images/adjustments.ts:24`): verbatim SkSL source.
const ADJUSTMENTS_SOURCE: &str = "
uniform shader image;

// The plugin API's values, each from -1 to 1; contrast is the panel's, not the archive's 0.3 of it.
uniform float exposure;
uniform float contrast;
uniform float saturation;
uniform float temperature;
uniform float tint;
uniform float highlights;
uniform float shadows;

const float GAMMA = 2.2;
const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
// Highlights act above, and shadows below, an encoded luminance of one half.
const float PIVOT = 0.21763764; // pow(0.5, 2.2)

float3 encodeSrgb(float3 l) {
  l = max(l, 0.0);
  return mix(12.92 * l, 1.055 * pow(l, float3(1.0 / 2.4)) - 0.055, step(0.0031308, l));
}

float3 decodeSrgb(float3 s) {
  return mix(s / 12.92, pow((s + 0.055) / 1.055, float3(2.4)), step(0.04045, s));
}

float3 toLinear(float3 s) { return pow(max(s, 0.0), float3(GAMMA)); }
float3 toEncoded(float3 l) { return pow(clamp(l, 0.0, 1.0), float3(1.0 / GAMMA)); }

// CIELab over D65 with a plain cube root, which has no linear segment near black.
const float3 WHITE = float3(0.95047, 1.0, 1.08883);
const float3x3 RGB_TO_XYZ = float3x3(
  0.4124564, 0.2126729, 0.0193339,
  0.3575761, 0.7151522, 0.1191920,
  0.1804375, 0.0721750, 0.9503041);
const float3x3 XYZ_TO_RGB = float3x3(
  3.2404542, -0.9692660, 0.0556434,
  -1.5371385, 1.8760108, -0.2040259,
  -0.4985314, 0.0415560, 1.0572252);

float3 toLab(float3 l) {
  float3 f = pow(max(RGB_TO_XYZ * l / WHITE, 0.0), float3(1.0 / 3.0));
  return float3(116.0 * f.y - 16.0, 500.0 * (f.x - f.y), 200.0 * (f.y - f.z));
}

float3 fromLab(float3 lab) {
  float fy = (lab.x + 16.0) / 116.0;
  float3 f = float3(fy + lab.y / 500.0, fy, fy - lab.z / 200.0);
  return clamp(XYZ_TO_RGB * (f * f * f * WHITE), 0.0, 1.0);
}

float smootherstep(float edge0, float edge1, float x) {
  float u = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0);
  return u * u * u * (u * (6.0 * u - 15.0) + 10.0);
}

// Temperature and tint move the colour along b* and a*, 30 at full strength. Contrast moves L* a
// stored 0.3 of the way: above 0 toward an S-curve from 20 to 80, below it toward 50 at 0.8 of that.
float3 adjustLab(float3 l) {
  float3 lab = toLab(l);
  float weight = 0.3 * contrast;
  lab.x += weight > 0.0
    ? weight * (100.0 * smootherstep(20.0, 80.0, lab.x) - lab.x)
    : 0.8 * weight * (lab.x - 50.0);
  return fromLab(lab + float3(0.0, 30.0 * tint, 30.0 * temperature));
}

// Exposure as strength w: the colour, desaturated to a quarter, goes through a Reinhard-type
// curve with gain 100^w per channel and is saturated again by 4 around the curved luminance.
// Darkening also lowers white and holds back the saturation of light colours.
float3 expose(float3 l, float luminance, float w) {
  float gain = pow(100.0, w);
  float scale = 1.0 + min(w, 0.0) / 16.0;
  float darken = -min(w, 0.0);
  float resaturation = 4.0 - 15.0 * darken * luminance * luminance / (1.0 + 5.0 * darken);
  float3 p = scale * (luminance + (l - luminance) / 4.0);
  float3 curved = gain * p / (1.0 + (gain - 1.0) * p);
  float y = scale * luminance;
  float curvedLuminance = gain * y / (1.0 + (gain - 1.0) * y);
  return clamp(curvedLuminance + resaturation * (curved - curvedLuminance), 0.0, 1.0);
}

// How much of highlights' strength reaches a pixel, from how far its luminance is from the pivot
// to white: about 0.59 of that just above the pivot, easing to 0.31 at white.
float highlightWeight(float luminance) {
  if (luminance <= PIVOT) return 0.0;
  float y = (luminance - PIVOT) / (1.0 - PIVOT);
  return y * (0.58594 + y * (0.02724 + y * (-0.98021 + y * (1.04097 - 0.35904 * y))));
}

// How much of shadows' strength reaches a pixel, from its luminance below the pivot.
float shadowWeight(float luminance) {
  if (luminance >= PIVOT) return 0.0;
  float t = 1.0 - luminance / PIVOT;
  return 0.14945 * t * (1.0 + 0.09266 * (1.0 - pow(t, 1.79578)));
}

// Saturation scales the distance from luminance: by 1 + saturation below 0, and above it moves a
// share of the way to the most saturated colour in gamut, at most twice as far out.
float3 applySaturation(float3 l) {
  float luminance = dot(l, LUMA);
  float k = 1.0 + saturation;
  if (saturation > 0.0) {
    // The furthest the colour can move from its luminance before a channel leaves [0, 1].
    float most = 1e9;
    for (int i = 0; i < 3; i++) {
      float d = l[i] - luminance;
      if (d > 1e-9) most = min(most, (1.0 - luminance) / d);
      if (d < -1e-9) most = min(most, luminance / -d);
    }
    k = min(2.0, 1.0 + saturation * (most - 1.0));
  }
  return clamp(luminance + k * (l - luminance), 0.0, 1.0);
}

half4 main(float2 position) {
  float4 color = image.eval(position);
  if (color.a <= 0.0) return half4(color);
  float3 l = toLinear(encodeSrgb(toLinearSrgb(color.rgb / color.a)));
  // Highlights and shadows weigh each pixel by its luminance before contrast moves it.
  float original = dot(l, LUMA);
  if (contrast != 0.0 || temperature != 0.0 || tint != 0.0) l = adjustLab(l);
  float strength = exposure + highlights * highlightWeight(original) + shadows * shadowWeight(original);
  if (strength != 0.0) l = expose(l, dot(l, LUMA), strength);
  if (saturation != 0.0) l = applySaturation(l);
  return half4(float4(fromLinearSrgb(decodeSrgb(toEncoded(l))) * color.a, color.a));
}
";

/// `hasImageAdjustments(filters)` (`canvas/images/adjustments.ts:165`).
pub fn has_image_adjustments(filters: Option<&ImageFilters>) -> bool {
    let Some(f) = filters else {
        return false;
    };
    [
        f.exposure.value().copied(),
        f.contrast.value().copied(),
        f.saturation.value().copied(),
        f.temperature.value().copied(),
        f.tint.value().copied(),
        f.highlights.value().copied(),
        f.shadows.value().copied(),
    ]
    .into_iter()
    .any(|v| v.is_some_and(|n| n != 0.0))
}

/// `adjustedImageShader(r, image, filters)` (`canvas/images/adjustments.ts:200`).
pub fn adjusted_image_shader(
    state: &mut SkiaState,
    image: Shader,
    filters: &ImageFilters,
) -> Option<Shader> {
    if state.image_adjustments_effect.is_none() {
        let effect = RuntimeEffect::make_for_shader(ADJUSTMENTS_SOURCE, None).ok()?;
        state.image_adjustments_effect = Some(effect);
    }
    let effect = state.image_adjustments_effect.as_ref()?;
    let values = [
        (
            "exposure",
            filters.exposure.value().copied().unwrap_or(0.0) as f32,
        ),
        (
            "contrast",
            filters.contrast.value().copied().unwrap_or(0.0) as f32,
        ),
        (
            "saturation",
            filters.saturation.value().copied().unwrap_or(0.0) as f32,
        ),
        (
            "temperature",
            filters.temperature.value().copied().unwrap_or(0.0) as f32,
        ),
        ("tint", filters.tint.value().copied().unwrap_or(0.0) as f32),
        (
            "highlights",
            filters.highlights.value().copied().unwrap_or(0.0) as f32,
        ),
        (
            "shadows",
            filters.shadows.value().copied().unwrap_or(0.0) as f32,
        ),
    ];
    let mut bytes = vec![0u8; effect.uniform_size()];
    for uniform in effect.uniforms() {
        let name = uniform.name();
        if let Some((_, val)) = values.iter().find(|&&(k, _)| k == name) {
            let off = uniform.offset();
            if off + 4 <= bytes.len() {
                bytes[off..off + 4].copy_from_slice(&val.to_ne_bytes());
            }
        }
    }
    effect.make_shader(Data::new_copy(&bytes), &[ChildPtr::Shader(image)], None)
}

pub(crate) fn decode_cached_image(
    state: &mut SkiaState,
    hash: &JsString,
    graph: &Graph,
) -> Option<Image> {
    if let Some(img) = state.image_cache.get(hash) {
        return Some(img.clone());
    }
    let data = graph.images.get(hash)?;
    // CanvasKit's `MakeImageFromEncoded` (`_decodeImage`) decodes eagerly through `SkCodec::
    // getImage`, whose image keeps the codec's own unpremultiplied pixels, and
    // `makeCopyWithDefaultMipmaps` then attaches the mip chain; matching both is what makes a
    // sampled image the same bytes (`rust/parity/render/capture.ts` records them this way).
    let mut codec = skia_safe::codec::Codec::from_data(Data::new_copy(data))?;
    let decoded = codec.get_image(None, None).ok()?;
    let mipmapped = decoded.with_default_mipmaps().unwrap_or(decoded);
    state.image_cache.insert(hash.clone(), mipmapped.clone());
    Some(mipmapped)
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors setImageShader so both Fill and Stroke share one implementation"
)]
fn set_image_shader_on_paint(
    state: &mut SkiaState,
    scale_mode: &str,
    image_transform: Option<&SgMatrix>,
    image_rotation: Option<f64>,
    scale_opt: Option<f64>,
    filters: Option<&ImageFilters>,
    node: &SceneNode,
    graph: &Graph,
    img: &Image,
    paint: &mut Paint,
) -> bool {
    let img_w = f64::from(img.width());
    let img_h = f64::from(img.height());
    let local_matrix = make_image_fill_local_matrix(
        scale_mode,
        image_transform,
        image_rotation,
        scale_opt,
        num(&node.width),
        num(&node.height),
        img_w,
        img_h,
        None,
    );
    let pixel_exact = lands_on_output_pixels(state, node, graph, &local_matrix);
    let Some(image_shader) = make_image_shader(img, scale_mode, &local_matrix, pixel_exact) else {
        return false;
    };
    let final_shader = if has_image_adjustments(filters) {
        if let Some(f) = filters {
            match adjusted_image_shader(state, image_shader.clone(), f) {
                Some(s) => s,
                None => image_shader,
            }
        } else {
            image_shader
        }
    } else {
        image_shader
    };
    paint.set_shader(final_shader);
    true
}

/// `applyImageFill(r, fill, node, graph, paint)` (`canvas/fills.ts:563`) on a caller's paint.
pub(crate) fn apply_image_fill_on_paint(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
    paint: &mut Paint,
) -> bool {
    let Some(hash) = fill.image_hash.value() else {
        return false;
    };
    let Some(img) = decode_cached_image(state, hash, graph) else {
        return false;
    };
    let scale_mode = fill.image_scale_mode.value().map_or("FILL", |m| m.as_str());
    set_image_shader_on_paint(
        state,
        scale_mode,
        fill.image_transform.value(),
        fill.image_rotation.value().copied(),
        fill.scale.value().copied(),
        fill.filters.value(),
        node,
        graph,
        &img,
        paint,
    )
}

/// `applyImageFill(r, fill, node, graph)` (`canvas/fills.ts:563`) on `state.paints.fill`.
pub fn apply_image_fill(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let mut paint = state.paints.fill.clone();
    let applied = apply_image_fill_on_paint(state, fill, node, graph, &mut paint);
    if applied {
        state.paints.fill = paint;
    }
    applied
}

/// Image stroke hook for `applyStrokeShader` (`canvas/strokes.ts:281`).
pub fn apply_image_stroke(
    state: &mut SkiaState,
    stroke: &Stroke,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let Some(hash) = stroke.image_hash.value() else {
        return false;
    };
    let Some(img) = decode_cached_image(state, hash, graph) else {
        return false;
    };
    let scale_mode = stroke
        .image_scale_mode
        .value()
        .map_or("FILL", |m| m.as_str());
    let mut stroke_paint = state.paints.stroke.clone();
    let mut fill_paint = state.paints.fill.clone();
    let a = set_image_shader_on_paint(
        state,
        scale_mode,
        stroke.image_transform.value(),
        stroke.image_rotation.value().copied(),
        stroke.scale.value().copied(),
        stroke.filters.value(),
        node,
        graph,
        &img,
        &mut stroke_paint,
    );
    let b = set_image_shader_on_paint(
        state,
        scale_mode,
        stroke.image_transform.value(),
        stroke.image_rotation.value().copied(),
        stroke.scale.value().copied(),
        stroke.filters.value(),
        node,
        graph,
        &img,
        &mut fill_paint,
    );
    if a {
        state.paints.stroke = stroke_paint;
    }
    if b {
        state.paints.fill = fill_paint;
    }
    a && b
}

/// `drawUserShaderFill(r, fill, node, graph)` (`canvas/shaders/draw.ts:67`): a fill whose paint is
/// shader code the user wrote, drawn by `canvas::shaders::draw`. Returns `false` when the fill is
/// not a user source shader or does not compile, so `apply_fill` falls through to
/// `apply_image_fill`.
pub fn draw_user_shader_fill(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    crate::shaders::draw::draw_user_shader_fill(state, fill, node, graph)
}
