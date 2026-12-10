//! The shader paint schemas (`packages/scene-graph/src/shaders/schema.ts`) on the shared Valibot
//! mirror, and the pure model functions of `shaders/model.ts` and `shaders/directives.ts`.
//!
//! Not here: the functions that read or write a node's plugin data (`readShaderPaints`,
//! `shaderOfPaint`, `hasShaderPaint`, `withShaderPaints`), which take a `SceneNode`, and
//! `shaderPresetKey`, `shaderFrameKey` and `isShaderFrameCurrent`, which hash `JSON.stringify` of
//! a preset. `createShaderPaint` and `createShaderSourcePaint` take the paint's image name from
//! the caller: the TS draws it with `randomHex(20)` (ADR-024).

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue};
use sha1::{Digest, Sha1};
use valibot::{self as vb, Item, Schema};

/// `SHADER_SOURCE_MAX_BYTES`: the most UTF-8 bytes of shader code a paint holds.
pub const SHADER_SOURCE_MAX_BYTES: usize = 16 * 1024;

fn piped(first: Schema, actions: Vec<Item>) -> Schema {
    vb::pipe(first, actions)
}

/// `v.pipe(v.string(), v.nonEmpty())`, as `shaderImageSchema` and the frame's `preset`.
fn non_empty_string() -> Schema {
    piped(vb::string(), vec![vb::non_empty().into()])
}

/// `shaderComponentSchema`: one effect, with the effects it holds.
pub fn shader_component_schema() -> Schema {
    let kind = vec![vb::non_empty().into(), vb::max_length(100.0).into()];
    let children = vb::array(vb::lazy(|_| shader_component_schema()));
    vb::object([
        ("type", piped(vb::string(), kind)),
        ("id", vb::optional(vb::string())),
        (
            "props",
            vb::optional(vb::record(vb::string(), vb::unknown())),
        ),
        ("children", vb::optional(children)),
    ])
}

/// `shaderPresetSchema`: a tree of effects, at least one.
pub fn shader_preset_schema() -> Schema {
    let components = piped(
        vb::array(shader_component_schema()),
        vec![vb::min_length(1.0).into()],
    );
    vb::object([
        ("components", components),
        ("structureVersion", vb::optional(vb::number())),
    ])
}

/// `shaderFrameSchema`: the layer size a still frame was rendered for and what it was rendered from.
pub fn shader_frame_schema() -> Schema {
    let size = || {
        let actions = vec![vb::finite().into(), vb::min_value(0.0).into()];
        piped(vb::number(), actions)
    };
    vb::object([
        ("width", size()),
        ("height", size()),
        ("preset", non_empty_string()),
    ])
}

/// `shaderUniformValueSchema`: a number, a boolean, a hex color, or 2–4 numbers.
pub fn shader_uniform_value_schema() -> Schema {
    vb::union([
        vb::number(),
        vb::boolean(),
        vb::string(),
        vb::array(vb::number()),
    ])
}

/// `shaderPresetPaintSchema`.
pub fn shader_preset_paint_schema() -> Schema {
    vb::object([
        ("image", non_empty_string()),
        ("preset", shader_preset_schema()),
        ("frame", vb::optional(shader_frame_schema())),
    ])
}

/// `shaderSourcePaintSchema`.
pub fn shader_source_paint_schema() -> Schema {
    vb::object([
        ("image", non_empty_string()),
        ("source", non_empty_string()),
        (
            "uniforms",
            vb::optional(vb::record(vb::string(), shader_uniform_value_schema())),
        ),
        (
            "uniformBindings",
            vb::optional(vb::record(vb::string(), vb::string())),
        ),
        ("frame", vb::optional(shader_frame_schema())),
    ])
}

/// `shaderPaintSchema`: a source paint or a preset paint, in that order.
pub fn shader_paint_schema() -> Schema {
    vb::union([shader_source_paint_schema(), shader_preset_paint_schema()])
}

/// The image fill a new shader paint draws: `TRANSPARENT`, fully opaque, filling the layer.
fn image_paint(image: &[u16]) -> JsValue {
    let mut color = JsObject::new();
    for key in ["r", "g", "b", "a"] {
        color.insert(key, JsValue::Number(0.0));
    }
    let mut paint = JsObject::new();
    paint.insert("type", JsValue::string("IMAGE"));
    paint.insert("color", JsValue::Object(color));
    paint.insert("opacity", JsValue::Number(1.0));
    paint.insert("visible", JsValue::Bool(true));
    paint.insert("imageHash", JsValue::String(image.to_vec()));
    paint.insert("imageScaleMode", JsValue::string("FILL"));
    JsValue::Object(paint)
}

/// `createShaderPaint(preset)` with the paint's `image` given: `(paint, shader)`.
pub fn create_shader_paint(preset: &JsValue, image: &[u16]) -> (JsValue, JsValue) {
    let mut shader = JsObject::new();
    shader.insert("image", JsValue::String(image.to_vec()));
    shader.insert("preset", preset.clone());
    (image_paint(image), JsValue::Object(shader))
}

/// `createShaderSourcePaint(source, image)`: `(paint, shader)`.
pub fn create_shader_source_paint(source: &[u16], image: &[u16]) -> (JsValue, JsValue) {
    let mut shader = JsObject::new();
    shader.insert("image", JsValue::String(image.to_vec()));
    shader.insert("source", JsValue::String(source.to_vec()));
    shader.insert("uniforms", JsValue::Object(JsObject::new()));
    (image_paint(image), JsValue::Object(shader))
}

/// `shaderSourceKey`: the SHA-1 of the source's UTF-8 bytes in lowercase hex. A lone surrogate
/// encodes as U+FFFD, as `TextEncoder` does.
pub fn shader_source_key(source: &str) -> String {
    Sha1::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `isShaderPresetPaint`: whether the shader has a `preset` key.
pub fn is_shader_preset_paint(shader: &JsObject) -> bool {
    shader.contains_key("preset")
}

/// `isShaderSourcePaint`: whether the shader has a `source` key.
pub fn is_shader_source_paint(shader: &JsObject) -> bool {
    shader.contains_key("source")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> JsValue {
        js_value::from_marker_json(text).unwrap()
    }

    #[test]
    fn source_keys_match_node() {
        // Node: shaderSourceKey('abc'), shaderSourceKey('é\n')
        assert_eq!(
            shader_source_key("abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            shader_source_key("é\n"),
            "6ee66ed9126aa6d0e594acd7c5a70bf6d0b06b78"
        );
    }

    #[test]
    fn preset_schema_wants_one_component() {
        let ok = parse(r#"{"components":[{"type":"Aurora","children":[{"type":"Blur"}]}]}"#);
        assert!(vb::is(&shader_preset_schema(), &ok));
        let empty = parse(r#"{"components":[]}"#);
        let result = vb::safe_parse(&shader_preset_schema(), empty);
        assert!(!result.success);
        assert_eq!(
            result.issues.unwrap()[0].message,
            "Invalid length: Expected >=1 but received 0"
        );
    }

    #[test]
    fn paint_schema_takes_either_kind() {
        let source = parse(r#"{"image":"a","source":"x","uniforms":{"u":[1,2]}}"#);
        let preset = parse(r#"{"image":"a","preset":{"components":[{"type":"T"}]}}"#);
        let frame =
            parse(r#"{"image":"a","source":"x","frame":{"width":-1,"height":1,"preset":"k"}}"#);
        assert!(vb::is(&shader_paint_schema(), &source));
        assert!(vb::is(&shader_paint_schema(), &preset));
        assert!(!vb::is(&shader_paint_schema(), &frame));
        assert!(vb::is(&shader_uniform_value_schema(), &JsValue::Bool(true)));
    }

    #[test]
    fn created_paints_share_the_image() {
        let image = js_value::units("ab12");
        let preset = parse(r#"{"components":[{"type":"Aurora"}]}"#);
        let (paint, shader) = create_shader_paint(&preset, &image);
        assert_eq!(
            js_value::to_marker_json(&paint),
            r#"{"type":"IMAGE","color":{"r":0,"g":0,"b":0,"a":0},"opacity":1,"visible":true,"imageHash":"ab12","imageScaleMode":"FILL"}"#
        );
        assert_eq!(
            js_value::to_marker_json(&shader),
            r#"{"image":"ab12","preset":{"components":[{"type":"Aurora"}]}}"#
        );
        let (_, source) = create_shader_source_paint(&js_value::units("s"), &image);
        let JsValue::Object(source) = source else {
            unreachable!()
        };
        assert!(is_shader_source_paint(&source));
        assert!(!is_shader_preset_paint(&source));
    }
}
