//! `canvas/shaders/compile.ts`: compiles a user shader once per source and packs its uniforms for
//! drawing, following the effect's own slot table so the panel and the draw cannot drift.

use std::collections::HashMap;
use std::rc::Rc;

use canvas_pure::shaders::translate_shader;
use sg_shaders::directives::{
    ShaderAutomaticInput, ShaderUniform, ShaderUniformKind, ShaderUniformValue,
    parse_shader_uniforms,
};
use skia_safe::RuntimeEffect;

use crate::SkiaState;

use super::{ShaderFrame, bound_uniform_values};

/// `SHADER_CACHE_ENTRIES`: sources compiled per renderer; the shader library and edits share this
/// budget.
pub const SHADER_CACHE_ENTRIES: usize = 64;

/// A shader source with its compiled effect, or why it could not compile.
#[derive(Clone, Debug)]
pub struct CompiledShader {
    pub source: String,
    pub uniforms: Vec<ShaderUniform>,
    pub effect: Option<RuntimeEffect>,
    pub error: Option<String>,
}

/// The floats of one uniform value, in its declared component count (`uniformFloats`).
fn uniform_floats(uniform: &ShaderUniform, value: Option<&ShaderUniformValue>) -> Vec<f64> {
    let fallback = uniform.default.clone().unwrap_or(match uniform.kind {
        ShaderUniformKind::Color => ShaderUniformValue::String("#000000".to_owned()),
        _ => ShaderUniformValue::Number(0.0),
    });
    let read = value.cloned().unwrap_or(fallback);
    if uniform.kind == ShaderUniformKind::Color {
        let text = match &read {
            ShaderUniformValue::String(text) => text.clone(),
            _ => "#000000".to_owned(),
        };
        let hex = text.replace('#', "");
        let digits: Vec<char> = if hex.chars().count() == 3 {
            hex.chars().flat_map(|ch| [ch, ch]).collect()
        } else {
            hex.chars().collect()
        };
        let channel = |at: usize| -> f64 {
            let slice: String = digits.iter().skip(at).take(2).collect();
            (i64::from_str_radix(&slice, 16).unwrap_or(0) as f64) / 255.0
        };
        let alpha = if digits.len() >= 8 { channel(6) } else { 1.0 };
        return vec![channel(0), channel(2), channel(4), alpha];
    }
    if uniform.kind == ShaderUniformKind::Boolean {
        return vec![match read {
            ShaderUniformValue::Boolean(true) => 1.0,
            _ => 0.0,
        }];
    }
    match read {
        ShaderUniformValue::Array(values) => (0..uniform.components)
            .map(|at| values.get(at).copied().unwrap_or(0.0))
            .collect(),
        ShaderUniformValue::Number(number) => vec![number],
        ShaderUniformValue::Boolean(flag) => vec![if flag { 1.0 } else { 0.0 }],
        _ => vec![0.0],
    }
}

/// `packShaderUniforms(compiled, values, frame)` (`compile.ts:57`): the uniform array, with the
/// frame's own values for the translator's uniforms and the automatic inputs.
pub fn pack_shader_uniforms(
    compiled: &CompiledShader,
    values: &scene_graph::types::Record<ShaderUniformValue>,
    frame: ShaderFrame,
) -> Vec<f32> {
    let Some(effect) = &compiled.effect else {
        return Vec::new();
    };
    let mut packed = vec![0.0_f32; effect.uniform_size() / 4];
    let declared: HashMap<&str, &ShaderUniform> = compiled
        .uniforms
        .iter()
        .map(|uniform| (uniform.name.as_str(), uniform))
        .collect();
    for uniform in effect.uniforms() {
        let name = uniform.name();
        let slot = uniform.offset() / 4;
        // The translator's own uniforms, which the user never declares.
        if name == canvas_pure::shaders::FRAME_HEIGHT_UNIFORM {
            if slot < packed.len() {
                packed[slot] = frame.height as f32;
            }
            continue;
        }
        if name == canvas_pure::shaders::OBJECT_SIZE_UNIFORM {
            if slot < packed.len() {
                packed[slot] = frame.width as f32;
            }
            if slot + 1 < packed.len() {
                packed[slot + 1] = frame.height as f32;
            }
            continue;
        }
        let Some(declared) = declared.get(name) else {
            continue;
        };
        let floats = match declared.automatic {
            Some(ShaderAutomaticInput::Resolution) => vec![frame.width, frame.height],
            Some(ShaderAutomaticInput::Time) => vec![frame.time],
            Some(ShaderAutomaticInput::Mouse) => vec![frame.mouse_x, frame.mouse_y],
            _ => uniform_floats(declared, values.get(name)),
        };
        for (at, value) in floats.iter().enumerate() {
            if slot + at < packed.len() {
                packed[slot + at] = *value as f32;
            }
        }
    }
    packed
}

/// `shaderSamplers(compiled)` (`compile.ts:100`): the sampler uniforms in child order.
pub fn shader_samplers(compiled: &CompiledShader) -> Vec<String> {
    compiled
        .uniforms
        .iter()
        .filter(|uniform| uniform.kind == ShaderUniformKind::Sampler)
        .map(|uniform| uniform.name.clone())
        .collect()
}

/// The uniforms a source declares, and the samplers it takes from the canvas.
fn sampler_kinds(uniforms: &[ShaderUniform]) -> HashMap<String, String> {
    let mut kinds = HashMap::new();
    for uniform in uniforms {
        if uniform.kind != ShaderUniformKind::Sampler {
            continue;
        }
        if let Some(automatic) = uniform.automatic {
            kinds.insert(uniform.name.clone(), automatic_str(automatic).to_owned());
        }
    }
    kinds
}

fn automatic_str(automatic: ShaderAutomaticInput) -> &'static str {
    match automatic {
        ShaderAutomaticInput::Resolution => "resolution",
        ShaderAutomaticInput::Time => "time",
        ShaderAutomaticInput::Mouse => "mouse",
        ShaderAutomaticInput::Sdf => "sdf",
        ShaderAutomaticInput::Object => "object",
    }
}

/// `compileShader(ck, source)` (`compile.ts:110`), cached per renderer. A translation or SkSL
/// error returns `effect: None` with its message; the uniforms parsed before it stay.
pub fn compile_shader(state: &mut SkiaState, source: &str) -> Rc<CompiledShader> {
    if let Some(cached) = state.shader_cache.get(source) {
        return Rc::clone(cached);
    }

    let parsed = parse_shader_uniforms(source);
    let compiled = if let Some(error) = parsed.error {
        CompiledShader {
            source: source.to_owned(),
            uniforms: parsed.uniforms,
            effect: None,
            error: Some(error),
        }
    } else {
        let translation = translate_shader(source, &sampler_kinds(&parsed.uniforms));
        match translation.error {
            Some(error) => CompiledShader {
                source: source.to_owned(),
                uniforms: parsed.uniforms,
                effect: None,
                error: Some(error),
            },
            None => {
                let effect = RuntimeEffect::make_for_shader(&translation.sksl, None).ok();
                let error = effect
                    .is_none()
                    .then(|| "The shader could not compile".to_owned());
                CompiledShader {
                    source: source.to_owned(),
                    uniforms: parsed.uniforms,
                    effect,
                    error,
                }
            }
        }
    };

    let compiled = Rc::new(compiled);
    state
        .shader_cache
        .insert(source.to_owned(), Rc::clone(&compiled));
    state.shader_cache_order.push(source.to_owned());
    while state.shader_cache_order.len() > SHADER_CACHE_ENTRIES {
        let oldest = state.shader_cache_order.remove(0);
        state.shader_cache.remove(&oldest);
    }
    compiled
}

/// `boundUniformValues(shader.uniforms, shader.uniformBindings, graph, node.id)` for a paint.
pub fn paint_uniform_values(
    shader: &super::ShaderSourcePaint,
    graph: &scene_graph::scene::Graph,
    node_id: &scene_graph::types::JsString,
) -> scene_graph::types::Record<ShaderUniformValue> {
    bound_uniform_values(&shader.uniforms, &shader.uniform_bindings, graph, node_id)
}

/// The `@object` shader for `image`, sampling it in the layer's own pixels (`effect.ts:52`).
pub fn object_shader(image: &skia_safe::Image, scale: f64) -> Option<skia_safe::Shader> {
    let local = [
        scale as f32,
        0.0,
        0.0,
        0.0,
        scale as f32,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let matrix = skia_safe::Matrix::new_all(
        local[0], local[1], local[2], local[3], local[4], local[5], local[6], local[7], local[8],
    );
    image.to_shader(
        (skia_safe::TileMode::Clamp, skia_safe::TileMode::Clamp),
        skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None),
        Some(&matrix),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_shader_compiles_and_packs_the_frame_height() {
        let mut state = crate::SkiaState::default();
        let compiled = compile_shader(&mut state, "void main() { gl_FragColor = vec4(1.0); }");
        assert_eq!(compiled.error, None);
        assert!(compiled.effect.is_some());
        let packed = pack_shader_uniforms(
            &compiled,
            &scene_graph::types::Record::default(),
            ShaderFrame {
                width: 10.0,
                height: 20.0,
                time: 0.0,
                mouse_x: 0.0,
                mouse_y: 0.0,
            },
        );
        assert_eq!(packed, vec![20.0]);
    }

    #[test]
    fn a_broken_source_keeps_its_error() {
        let mut state = crate::SkiaState::default();
        let compiled = compile_shader(&mut state, "uniform sampler2D u_obj; void main() {}");
        assert!(compiled.effect.is_none());
        assert!(
            compiled
                .error
                .as_deref()
                .is_some_and(|error| error.contains("Sampler uniform u_obj"))
        );
    }
}
