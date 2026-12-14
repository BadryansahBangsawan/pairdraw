//! `canvas/shaders/effect.ts`: a layer renders itself into an offscreen surface, that surface
//! becomes the `@object` texture, and the effect's shader draws over the layer's bounds.

use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{AlphaType, Canvas, Color, ColorSpace, ColorType, ImageInfo, Matrix};

use crate::SkiaState;
use crate::colors::ColorProfile;

use super::compile::{compile_shader, object_shader, pack_shader_uniforms, shader_samplers};
use super::sdf::sdf_shader;
use super::{ShaderFrame, bound_uniform_values, shader_seconds};

/// The largest snapshot a layer shader may make, per side, so a huge layer cannot exhaust memory.
const MAX_SIDE: f64 = 4096.0;

/// The colour space a snapshot surface draws in, as `skColorSpace(ck, profile)`.
fn surface_color_space(profile: ColorProfile) -> ColorSpace {
    match profile {
        ColorProfile::Srgb => ColorSpace::new_srgb(),
        ColorProfile::DisplayP3 => ColorSpace::new_rgb(
            &skia_safe::named_transfer_fn::SRGB,
            &skia_safe::named_gamut::DISPLAY_P3,
        )
        .unwrap_or_else(ColorSpace::new_srgb),
    }
}

/// `deviceScale(canvas)` (`effect.ts:49`): the device pixels one layer coordinate spans.
fn device_scale(canvas: &Canvas) -> f64 {
    let matrix: Matrix = canvas.local_to_device_as_3x3();
    let scale = (matrix.scale_x() as f64).hypot(matrix.skew_y() as f64);
    if scale == 0.0 { 1.0 } else { scale }
}

fn data_of(floats: &[f32]) -> skia_safe::Data {
    let mut bytes = Vec::with_capacity(floats.len() * 4);
    for value in floats {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
    skia_safe::Data::new_copy(&bytes)
}

/// `drawShaderEffectChain(...)` (`effect.ts:65`): `effects` applied in document order, each
/// sampling what the one before it drew.
pub fn draw_shader_effect_chain(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    node: &scene_graph::types::SceneNode,
    effects: &[scene_graph::types::ShaderEffect],
    render_content: &mut dyn FnMut(&mut SkiaState, &Canvas) -> Result<(), String>,
) -> Result<(), String> {
    let Some((effect, below)) = effects.split_last() else {
        return render_content(state, canvas);
    };
    let mut inner = |state: &mut SkiaState, offscreen: &Canvas| -> Result<(), String> {
        draw_shader_effect_chain(state, offscreen, graph, node, below, render_content)
    };
    let drawn = draw_shader_effect_layer(state, canvas, graph, node, effect, &mut inner)?;
    if drawn {
        Ok(())
    } else {
        draw_shader_effect_chain(state, canvas, graph, node, below, render_content)
    }
}

/// `drawShaderEffectLayer(...)` (`effect.ts:88`): `effect` drawn over `node`'s bounds, the layer
/// painted into an offscreen canvas. False when nothing compiled or the layer is too large.
fn draw_shader_effect_layer(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &scene_graph::scene::Graph,
    node: &scene_graph::types::SceneNode,
    effect: &scene_graph::types::ShaderEffect,
    render_content: &mut dyn FnMut(&mut SkiaState, &Canvas) -> Result<(), String>,
) -> Result<bool, String> {
    use scene_graph::scene::values::num;
    let width = num(&node.width);
    let height = num(&node.height);
    if width.is_nan() || width <= 0.0 || height.is_nan() || height <= 0.0 {
        return Ok(false);
    }
    let source = effect.source.to_rust().unwrap_or_default();
    let compiled = compile_shader(state, &source);
    let Some(runtime) = compiled.effect.clone() else {
        return Ok(false);
    };

    let scale = device_scale(canvas);
    let snapshot_w = (width * scale).ceil();
    let snapshot_h = (height * scale).ceil();
    if snapshot_w > MAX_SIDE || snapshot_h > MAX_SIDE {
        return Ok(false);
    }

    let info = ImageInfo::new(
        (snapshot_w as i32, snapshot_h as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        Some(surface_color_space(state.document_color_space)),
    );
    let Some(mut surface) = skia_safe::surfaces::raster(&info, None, None) else {
        return Ok(false);
    };
    {
        let offscreen = surface.canvas();
        offscreen.clear(Color::TRANSPARENT);
        offscreen.scale((scale as f32, scale as f32));
        if render_content(state, offscreen).is_err() {
            return Ok(false);
        }
    }
    let image = surface.image_snapshot();

    let mut children: Vec<ChildPtr> = Vec::new();
    let samplers = shader_samplers(&compiled);
    for name in &samplers {
        let automatic = compiled
            .uniforms
            .iter()
            .find(|uniform| &uniform.name == name)
            .and_then(|uniform| uniform.automatic);
        if automatic == Some(sg_shaders::directives::ShaderAutomaticInput::Object) {
            let Some(child) = object_shader(&image, scale) else {
                return Ok(false);
            };
            children.push(ChildPtr::Shader(child));
            continue;
        }
        let Some(child) = sdf_shader(state, node) else {
            return Ok(false);
        };
        children.push(ChildPtr::Shader(child));
    }

    let node_id = node.id.value().cloned().unwrap_or_default();
    let empty_bindings = scene_graph::types::Record::default();
    let effect_uniforms = super::effect_uniform_values(effect.uniforms.value());
    let values = bound_uniform_values(
        &effect_uniforms,
        effect.uniform_bindings.value().unwrap_or(&empty_bindings),
        graph,
        &node_id,
    );
    let uniforms = pack_shader_uniforms(
        &compiled,
        &values,
        ShaderFrame {
            width,
            height,
            time: shader_seconds(),
            mouse_x: 0.0,
            mouse_y: 0.0,
        },
    );
    let Some(drawn) = runtime.make_shader(data_of(&uniforms), &children, None) else {
        return Ok(false);
    };
    state.paints.aux_fill.set_shader(drawn);
    state.paints.aux_fill.set_alpha_f(1.0);
    crate::blend::set_paint_blend_mode(
        &mut state.blenders,
        &mut state.paints.aux_fill,
        effect.blend_mode.value().map(|mode| mode.as_str()),
    );
    canvas.draw_rect(
        skia_safe::Rect::new(0.0, 0.0, width as f32, height as f32),
        &state.paints.aux_fill,
    );
    state.paints.aux_fill.set_shader(None);
    Ok(true)
}
