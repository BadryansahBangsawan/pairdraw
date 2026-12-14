//! `canvas/shaders/`: a user's GLSL as a Skia runtime effect, for a fill that names one and for a
//! layer shader effect that paints over the layer's own snapshot.

pub mod compile;
pub mod draw;
pub mod effect;
pub mod sdf;

use std::sync::LazyLock;
use std::time::Instant;

use js_value::JsValue;
use scene_graph::scene::plugin_data::{fields::SHADER, read_all_plugin_data};
use scene_graph::types::{Fill, FillType, JsString, Record, SceneNode};

use sg_shaders::directives::ShaderUniformValue;

/// The frame values the renderer supplies instead of the document.
#[derive(Clone, Copy, Debug)]
pub struct ShaderFrame {
    pub width: f64,
    pub height: f64,
    pub time: f64,
    pub mouse_x: f64,
    pub mouse_y: f64,
}

/// When the page started drawing shaders, which is what `@time` counts from (`startedAt`).
static STARTED_AT: LazyLock<Instant> = LazyLock::new(Instant::now);

/// `shaderSeconds()` (`shaders/draw.ts:36`): the seconds since the page started.
pub fn shader_seconds() -> f64 {
    STARTED_AT.elapsed().as_secs_f64()
}

/// A shader paint the user wrote, as `readShaderPaints` keeps a source paint.
#[derive(Clone, Debug)]
pub struct ShaderSourcePaint {
    pub image: String,
    pub source: String,
    pub uniforms: Record<ShaderUniformValue>,
    pub uniform_bindings: Record<JsString>,
}

fn string_of(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn uniform_value(value: &JsValue) -> Option<ShaderUniformValue> {
    Some(match value {
        JsValue::Bool(flag) => ShaderUniformValue::Boolean(*flag),
        JsValue::Number(number) => ShaderUniformValue::Number(*number),
        JsValue::String(units) => ShaderUniformValue::String(String::from_utf16(units).ok()?),
        JsValue::Array(items) => ShaderUniformValue::Array(
            items
                .iter()
                .map(|item| match item {
                    JsValue::Number(number) => Some(*number),
                    _ => None,
                })
                .collect::<Option<Vec<f64>>>()?,
        ),
        _ => return None,
    })
}

fn object_record(value: &JsValue) -> Option<&js_value::JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

/// `shaderOfPaint(node, paint)` (`shaders/model.ts:24`): the source shader a paint draws.
pub fn shader_of_paint(node: &SceneNode, paint: &Fill) -> Option<ShaderSourcePaint> {
    if paint.type_ != FillType::Image {
        return None;
    }
    let image_hash = paint.image_hash.value()?.to_rust()?;
    let entries = node.plugin_data.value().map(Vec::as_slice);
    for entry in read_all_plugin_data(entries, &SHADER) {
        let Some(object) = object_record(&entry) else {
            continue;
        };
        let Some(image) = object.get("image").and_then(string_of) else {
            continue;
        };
        if image != image_hash {
            continue;
        }
        let Some(source) = object.get("source").and_then(string_of) else {
            continue;
        };
        let mut uniforms = Record::default();
        if let Some(js_value::JsValue::Object(values)) = object.get("uniforms") {
            for (name, value) in values.iter() {
                let Ok(name) = String::from_utf16(name) else {
                    return None;
                };
                let value = uniform_value(value)?;
                uniforms.insert(JsString::from(name.as_str()), value);
            }
        }
        let mut uniform_bindings = Record::default();
        if let Some(js_value::JsValue::Object(bindings)) = object.get("uniformBindings") {
            for (name, value) in bindings.iter() {
                let (Ok(name), Some(value)) = (String::from_utf16(name), string_of(value)) else {
                    return None;
                };
                uniform_bindings.insert(
                    JsString::from(name.as_str()),
                    JsString::from(value.as_str()),
                );
            }
        }
        return Some(ShaderSourcePaint {
            image,
            source,
            uniforms,
            uniform_bindings,
        });
    }
    None
}

/// A shader effect's stored uniform values, in the record the renderer packs.
pub fn effect_uniform_values(
    uniforms: Option<&Record<scene_graph::types::ShaderEffectUniformsValue>>,
) -> Record<ShaderUniformValue> {
    use scene_graph::types::ShaderEffectUniformsValue;
    let mut values = Record::default();
    if let Some(uniforms) = uniforms {
        for (name, value) in &uniforms.0 {
            let value = match value {
                ShaderEffectUniformsValue::Boolean(flag) => ShaderUniformValue::Boolean(*flag),
                ShaderEffectUniformsValue::Number(number) => ShaderUniformValue::Number(*number),
                ShaderEffectUniformsValue::String(text) => {
                    ShaderUniformValue::String(text.to_rust().unwrap_or_default())
                }
                ShaderEffectUniformsValue::Array(items) => ShaderUniformValue::Array(items.clone()),
            };
            values.insert(name.clone(), value);
        }
    }
    values
}

/// `boundUniformValues(uniforms, bindings, graph, nodeId)` (`shaders/bindings.ts:11`): the values
/// the document stores, each replaced by the value its bound variable holds for `node_id`.
pub fn bound_uniform_values(
    uniforms: &Record<ShaderUniformValue>,
    bindings: &Record<JsString>,
    graph: &scene_graph::scene::Graph,
    node_id: &JsString,
) -> Record<ShaderUniformValue> {
    let mut values = uniforms.clone();
    for (name, variable) in &bindings.0 {
        let resolved = graph.resolve_variable_for_node(
            node_id,
            variable,
            scene_graph::scene::variables::Fallback::Active,
        );
        let Some(resolved) = resolved else {
            continue;
        };
        let value = match resolved {
            scene_graph::scene::variables::model::VarValue::Num(number) => {
                ShaderUniformValue::Number(number)
            }
            scene_graph::scene::variables::model::VarValue::Bool(flag) => {
                ShaderUniformValue::Boolean(flag)
            }
            scene_graph::scene::variables::model::VarValue::Str(text) => {
                ShaderUniformValue::String(text.to_rust().unwrap_or_default())
            }
            scene_graph::scene::variables::model::VarValue::Color(color) => {
                ShaderUniformValue::String(color_hex_raw(&color))
            }
            _ => continue,
        };
        values.insert(name.clone(), value);
    }
    values
}

/// `colorToHexRaw(color)`: the colour as `RRGGBB`, which a shader color uniform reads.
fn color_hex_raw(color: &scene_graph::types::Color) -> String {
    let channel = |value: f64| {
        let byte = crate::effects::js_round(value * 255.0);
        if byte.is_nan() { 0 } else { byte as u32 }
    };
    format!(
        "{:02X}{:02X}{:02X}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}
