//! `canvas/shaders/draw.ts`: a fill whose paint is shader code the user wrote. The code compiles
//! to a Skia runtime effect, the SDF uniforms become child shaders, and the result replaces the
//! fill's image shader. A source that stops compiling keeps the effect it had while it did.

use std::rc::Rc;

use skia_safe::runtime_effect::ChildPtr;
use skia_safe::{Data, Shader};

use crate::SkiaState;

use super::compile::{
    CompiledShader, compile_shader, pack_shader_uniforms, paint_uniform_values, shader_samplers,
};
use super::sdf::sdf_shader;
use super::{ShaderFrame, ShaderSourcePaint, shader_of_paint, shader_seconds};

/// How many paints keep a last good effect, so a long session does not hold every one forever.
const KEEP_LAST_GOOD: usize = 32;

/// The effect to draw `shader` with: its own compile, or the one it last compiled with (`effectFor`).
fn effect_for(state: &mut SkiaState, shader: &ShaderSourcePaint) -> Option<Rc<CompiledShader>> {
    let compiled = compile_shader(state, &shader.source);
    if compiled.effect.is_some() {
        state.shader_last_good.remove(&shader.image);
        state
            .shader_last_good
            .insert(shader.image.clone(), shader.source.clone());
        state
            .shader_last_good_order
            .retain(|image| image != &shader.image);
        state.shader_last_good_order.push(shader.image.clone());
        while state.shader_last_good_order.len() > KEEP_LAST_GOOD {
            let oldest = state.shader_last_good_order.remove(0);
            state.shader_last_good.remove(&oldest);
        }
        return Some(compiled);
    }
    let good_source = state.shader_last_good.get(&shader.image)?.clone();
    let good = compile_shader(state, &good_source);
    if good.effect.is_some() {
        Some(good)
    } else {
        None
    }
}

/// `Data` holding the float array a runtime effect reads as its uniforms.
fn data_of(floats: &[f32]) -> Data {
    let mut bytes = Vec::with_capacity(floats.len() * 4);
    for value in floats {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
    Data::new_copy(&bytes)
}

/// `drawUserShaderFill(r, fill, node, graph)` (`draw.ts:67`): draws `fill` as the shader it names.
/// Returns false when the fill is not a source shader or nothing compiled, so the caller draws the
/// image it holds.
pub fn draw_user_shader_fill(
    state: &mut SkiaState,
    fill: &scene_graph::types::Fill,
    node: &scene_graph::types::SceneNode,
    graph: &scene_graph::scene::Graph,
) -> bool {
    let Some(shader) = shader_of_paint(node, fill) else {
        return false;
    };
    let Some(compiled) = effect_for(state, &shader) else {
        return false;
    };
    let Some(effect) = compiled.effect.clone() else {
        return false;
    };

    let node_id = node.id.value().cloned().unwrap_or_default();
    let values = paint_uniform_values(&shader, graph, &node_id);
    let uniforms = pack_shader_uniforms(
        &compiled,
        &values,
        ShaderFrame {
            width: scene_graph::scene::values::num(&node.width),
            height: scene_graph::scene::values::num(&node.height),
            time: shader_seconds(),
            mouse_x: 0.0,
            mouse_y: 0.0,
        },
    );

    let mut children: Vec<ChildPtr> = Vec::new();
    for _ in shader_samplers(&compiled) {
        let Some(child): Option<Shader> = sdf_shader(state, node) else {
            return false;
        };
        children.push(ChildPtr::Shader(child));
    }
    let Some(drawn) = effect.make_shader(data_of(&uniforms), &children, None) else {
        return false;
    };
    state.paints.fill.set_shader(drawn);
    true
}
