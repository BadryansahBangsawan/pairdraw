//! `canvas/shaders/sdf.ts`: one 128 px square image of a layer's signed distance, so a shader can
//! outline, bevel, or fade from its edge without knowing the geometry.

use crate::effects::js_round;
use scene_graph::scene::values::num;
use scene_graph::types::SceneNode;
use skia_safe::{
    AlphaType, ColorSpace, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode,
    SamplingOptions, Shader, TileMode, images as sk_images,
};

use crate::SkiaState;

/// The SDF texture's edge, in pixels.
pub const SDF_SIZE: usize = 128;

/// How many SDF shaders one renderer keeps, so a document with many layers still settles.
const CACHE_LIMIT: usize = 64;

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// The shape an SDF approximates: an ellipse as an oval, corners as a rounded box (`shapeOf`).
fn shape_of(node: &SceneNode) -> &'static str {
    if kind_of(node) == "ELLIPSE" {
        return "oval";
    }
    if num(&node.corner_radius) > 0.0 {
        "rrect"
    } else {
        "rect"
    }
}

/// The distance to `shape` at a point in the layer's own pixels, positive inside (`shapeDistance`).
fn shape_distance(node: &SceneNode, shape: &str, radius: f64, x: f64, y: f64) -> f64 {
    let half_w = num(&node.width) / 2.0;
    let half_h = num(&node.height) / 2.0;
    let px = x - half_w;
    let py = y - half_h;
    if shape == "oval" {
        if half_w <= 0.0 || half_h <= 0.0 {
            return -px.hypot(py);
        }
        let k1 = (px / half_w).hypot(py / half_h);
        let k2 = (px / (half_w * half_w)).hypot(py / (half_h * half_h));
        return if k2 == 0.0 {
            -half_w.min(half_h)
        } else {
            (k1 * (k1 - 1.0)) / k2
        };
    }
    let r = if shape == "rrect" {
        radius.min(half_w).min(half_h)
    } else {
        0.0
    };
    let qx = px.abs() - (half_w - r);
    let qy = py.abs() - (half_h - r);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - r
}

/// The SDF image of `node`'s shape (`makeSdfImage`).
fn make_sdf_image(node: &SceneNode) -> Option<Image> {
    let shape = shape_of(node);
    let radius = num(&node.corner_radius);
    let width = num(&node.width);
    let height = num(&node.height);
    let scale = width.max(height).max(1.0);
    let step = (scale / SDF_SIZE as f64).max(0.5);
    let pixel_w = width / SDF_SIZE as f64;
    let pixel_h = height / SDF_SIZE as f64;
    let mut bytes = vec![0u8; SDF_SIZE * SDF_SIZE * 4];
    for y in 0..SDF_SIZE {
        for x in 0..SDF_SIZE {
            // Row zero is the image's top and a shader's uv counts y up, so rows run bottom first.
            let sx = (x as f64 + 0.5) * pixel_w;
            let sy = height - (y as f64 + 0.5) * pixel_h;
            let distance = shape_distance(node, shape, radius, sx, sy);
            let dx = shape_distance(node, shape, radius, sx + step, sy)
                - shape_distance(node, shape, radius, sx - step, sy);
            let dy = shape_distance(node, shape, radius, sx, sy + step)
                - shape_distance(node, shape, radius, sx, sy - step);
            let length = dx.hypot(dy);
            let length = if length == 0.0 { 1.0 } else { length };
            let red = (0.5 - distance / scale).clamp(0.0, 1.0);
            let green = 0.5 + dx / length / 2.0;
            // Shader uv counts y up, while a point here counts it down, so the outward direction
            // flips.
            let blue = 0.5 - dy / length / 2.0;
            let at = (y * SDF_SIZE + x) * 4;
            bytes[at] = js_round(red * 255.0) as u8;
            bytes[at + 1] = js_round(green * 255.0) as u8;
            bytes[at + 2] = js_round(blue * 255.0) as u8;
            bytes[at + 3] = 255;
        }
    }
    let info = ImageInfo::new(
        (SDF_SIZE as i32, SDF_SIZE as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        Some(ColorSpace::new_srgb()),
    );
    sk_images::raster_from_data(&info, Data::new_copy(&bytes), SDF_SIZE * 4)
}

/// `sdfKey(node)` (`sdf.ts:133`).
fn sdf_key(node: &SceneNode) -> String {
    format!(
        "{}:{}x{}:{}",
        kind_of(node),
        js_round(num(&node.width)),
        js_round(num(&node.height)),
        js_round(num(&node.corner_radius))
    )
}

fn image_shader(image: &Image) -> Option<Shader> {
    image.to_shader(
        (TileMode::Clamp, TileMode::Clamp),
        SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
        None,
    )
}

/// `sdfShader(ck, owner, node)` (`sdf.ts:145`): a shader of the layer's SDF, cached by shape.
pub fn sdf_shader(state: &mut SkiaState, node: &SceneNode) -> Option<Shader> {
    let key = sdf_key(node);
    if let Some(image) = state.sdf_cache.get(&key) {
        return image_shader(&image.clone());
    }
    let image = make_sdf_image(node)?;
    state.sdf_cache.insert(key.clone(), image.clone());
    state.sdf_cache_order.push(key);
    while state.sdf_cache_order.len() > CACHE_LIMIT {
        let oldest = state.sdf_cache_order.remove(0);
        state.sdf_cache.remove(&oldest);
    }
    image_shader(&image)
}
