//! `components/shaders.ts`: the shader a layer fills with, its canvas, and the style that puts it
//! behind the layer's content.

use crate::model_types::{ComponentElement, ComponentNode, ShaderLayer};
use dom_css_states::layers::StateElement;
use js_value::{JsValue, to_json as js_to_json};
use scene_graph::scene::Graph;
use scene_graph::types::{Fill, JsString, SceneNode};

/// Whether a `position` value makes an element the containing block of what it places.
fn is_positioned(position: Option<&str>) -> bool {
    matches!(position, Some("relative" | "absolute" | "fixed" | "sticky"))
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn text(value: Option<&JsValue>) -> Option<String> {
    match value {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// The shader paints the node's plugin data holds.
fn read_shader_paints(node: &SceneNode) -> Vec<JsValue> {
    scene_graph::scene::plugin_data::read_all_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &scene_graph::scene::plugin_data::fields::SHADER,
    )
}

/// `shaderOfPaint(node, paint)`: the shader an image paint draws, if any.
fn shader_of_paint(node: &SceneNode, paint: &Fill) -> Option<JsValue> {
    if !matches!(paint.type_, scene_graph::types::FillType::Image) {
        return None;
    }
    let image = paint.image_hash.value()?.clone();
    read_shader_paints(node)
        .into_iter()
        .find(|shader| {
            text(member(shader, "image"))
                .is_some_and(|name| name == String::from_utf16_lossy(&image.0))
        })
        .filter(|shader| match shader {
            JsValue::Object(object) => {
                sg_shaders::is_shader_preset_paint(object)
                    || sg_shaders::is_shader_source_paint(object)
            }
            _ => false,
        })
}

/// A shader a layer fills with, drawn behind the layer's content.
pub fn shader_layer(
    node: &StateElement,
    class_name: &str,
    preset: Option<&JsValue>,
) -> Option<ShaderLayer> {
    let preset = preset?;
    let position = node.base.get("position").map(String::as_str);
    Some(ShaderLayer {
        preset: preset.clone(),
        class_name: format!("{class_name}-shader"),
        positioned: is_positioned(position),
    })
}

/// The shader each element's layer fills with in the rest variant.
pub fn shader_layers(
    graph: &Graph,
    rest_id: &str,
    elements: &[StateElement],
) -> Vec<(String, JsValue)> {
    let mut shaders = Vec::new();
    let rest = JsString(rest_id.encode_utf16().collect());
    for element in elements {
        let path = element.key.split('\0').next().unwrap_or_default();
        let Ok(Some(id)) =
            graph.find_layer_by_path(&rest, &JsString(path.encode_utf16().collect()))
        else {
            continue;
        };
        let Some(layer) = graph.node(&id) else {
            continue;
        };
        let shader = layer.fills.value().and_then(|fills| {
            fills
                .iter()
                .filter(|fill| fill.visible)
                .filter_map(|fill| shader_of_paint(layer, fill))
                .next_back()
        });
        if let Some(shader) = shader
            && let Some(preset) = member(&shader, "preset")
        {
            shaders.push((element.key.clone(), preset.clone()));
        }
    }
    shaders
}

/// The elements of a component's tree that fill with a shader, from its root.
pub fn shader_elements_of(root: &ComponentElement) -> Vec<&ComponentElement> {
    fn walk<'a>(element: &'a ComponentElement, out: &mut Vec<&'a ComponentElement>) {
        if element.shader.is_some() {
            out.push(element);
        }
        for child in &element.children {
            if let ComponentNode::Element(child) = child {
                walk(child, out);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, &mut found);
    found
}

/// The elements of a component's tree that fill with a shader.
pub fn shader_elements(node: &ComponentNode) -> Vec<&ComponentElement> {
    match node {
        ComponentNode::Element(element) => {
            let element: &ComponentElement = element;
            let mut found: Vec<&ComponentElement> = element
                .shader
                .as_ref()
                .map(|_| vec![element])
                .unwrap_or_default();
            found.extend(element.children.iter().flat_map(shader_elements));
            found
        }
        _ => Vec::new(),
    }
}

/// The style that puts each shader behind its layer's content.
pub fn shader_css(tree: &ComponentElement) -> String {
    shader_elements(&ComponentNode::Element(Box::new(tree.clone())))
        .into_iter()
        .filter_map(|element| {
            let shader = element.shader.as_ref()?;
            let positioned = if shader.positioned { "" } else { " position: relative;" };
            Some(format!(
                ".{} {{ isolation: isolate;{positioned} }}\n.{} {{ position: absolute; inset: 0; z-index: -1; border-radius: inherit; overflow: hidden; pointer-events: none; }}",
                element.class_name, shader.class_name
            ))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The local name of the `shaders` library's canvas.
pub const SHADER_CANVAS: &str = "ShaderCanvas";

/// The local name a generated component imports effect `type` as.
pub fn shader_effect_name(kind: &str) -> String {
    format!("Shader{kind}")
}

/// Whether an effect's name can be imported, as every effect the library has can.
pub fn is_effect_name(kind: &str) -> bool {
    emit::estree::is_identifier_name(kind)
}

/// The effects of `components` a generated component draws: those it can import by name.
pub fn drawn_effects(components: Option<&JsValue>) -> Vec<JsValue> {
    match components {
        Some(JsValue::Array(items)) => items
            .iter()
            .filter(|item| {
                member(item, "type")
                    .and_then(|value| match value {
                        JsValue::String(text) => Some(String::from_utf16_lossy(text)),
                        _ => None,
                    })
                    .is_some_and(|kind| is_effect_name(&kind))
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    }
}

/// `import { Shader as ShaderCanvas, Aurora as ShaderAurora } from 'shaders/react'`: the canvas
/// and effects a component draws, under names apart from its own.
pub fn shader_import(source: &str, effects: &[String]) -> serde_json::Value {
    let mut names: Vec<String> = effects.to_vec();
    names.sort();
    names.insert(0, "Shader".to_owned());
    serde_json::json!({
        "type": "ImportDeclaration",
        "importKind": "value",
        "specifiers": names
            .iter()
            .map(|name| {
                let local = if name == "Shader" {
                    SHADER_CANVAS.to_owned()
                } else {
                    shader_effect_name(name)
                };
                serde_json::json!({
                    "type": "ImportSpecifier",
                    "imported": emit::estree::identifier(name),
                    "local": emit::estree::identifier(&local)
                })
            })
            .collect::<Vec<_>>(),
        "source": emit::estree::string(source.to_owned())
    })
}

/// An effect's props as JSX attributes: strings as they are, anything else as JSON.
pub fn shader_effect_attributes(component: &JsValue) -> Result<Vec<serde_json::Value>, String> {
    let Some(JsValue::Object(props)) = member(component, "props") else {
        return Ok(Vec::new());
    };
    let mut attributes = Vec::new();
    for (key, value) in props.iter() {
        let key = String::from_utf16_lossy(key);
        let attribute = match value {
            JsValue::String(text) => emit::jsx::attribute(
                &key,
                Some(emit::jsx::string_value(String::from_utf16_lossy(text))),
            ),
            other => {
                let json = js_to_json(other);
                let text = String::from_utf16_lossy(&js_json::stringify(&json));
                let value: serde_json::Value =
                    serde_json::from_str(&text).map_err(|_| format!("Invalid JSON: {text}"))?;
                emit::jsx::attribute(
                    &key,
                    Some(emit::jsx::container(emit::estree::json(&value)?)),
                )
            }
        };
        attributes.push(attribute);
    }
    Ok(attributes)
}
