//! `styleTokens` (`packages/core/src/io/formats/design-tokens/styles.ts`): text and effect styles
//! as typography and shadow tokens, nested by their names.

use std::collections::HashMap;

use scene_graph::types::SceneNode;
use scene_graph::types::{
    BlendMode, Effect, KeyOrder, ShadowEffect, SharedStyleType, TextLength, TextLengthUnit,
};
use serde_json::{Map, Value, json};

use crate::export::{PAIRDRAW_EXTENSION, place_tokens, text_of, token_path, token_reference};
use crate::port;

/// Figma's auto line height, written as the multiplier browsers use for `normal`.
const AUTO_LINE_HEIGHT: f64 = 1.2;

const TEXT_BINDING_FIELDS: [&str; 4] = ["fontFamily", "fontSize", "letterSpacing", "lineHeight"];

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn node_name(node: &SceneNode) -> String {
    String::from_utf16_lossy(&node.name.value().map(|n| n.0.clone()).unwrap_or_default())
}

fn length_pixels(length: &TextLength, font_size: f64) -> f64 {
    match length.unit {
        TextLengthUnit::Pixels => length.value,
        TextLengthUnit::Percent => (length.value / 100.0) * font_size,
    }
}

fn dimension(value: f64) -> Value {
    port::dimension_token_value(value).unwrap_or(Value::Null)
}

fn trim(value: f64) -> f64 {
    port::trim_number(value).unwrap_or(value)
}

fn bound_id(node: &SceneNode, field: &str) -> Option<String> {
    node.bound_variables
        .value()?
        .0
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(field.encode_utf16()))
        .map(|(_, id)| text_of(id))
}

/// A style field bound to a variable the export wrote a reference for.
fn binding_references(
    node: &SceneNode,
    references: &HashMap<String, Vec<String>>,
) -> Map<String, Value> {
    let mut bound = Map::new();
    for field in TEXT_BINDING_FIELDS {
        let Some(path) = bound_id(node, field).and_then(|id| references.get(&id)) else {
            continue;
        };
        bound.insert(field.into(), Value::String(token_reference(path)));
    }
    bound
}

fn binding_targets(
    node: &SceneNode,
    bound: &Map<String, Value>,
    graph: &scene_graph::scene::Graph,
) -> Value {
    let mut targets = Map::new();
    for field in bound.keys() {
        let Some(id) = bound_id(node, field) else {
            continue;
        };
        let Some(variable) = graph
            .vars()
            .variables()
            .get(&scene_graph::types::JsString(units(&id)))
        else {
            continue;
        };
        let Some(collection) = graph.vars().collections().get(&variable.collection_id) else {
            continue;
        };
        targets.insert(
            field.clone(),
            json!({
                "targetVariableSetName": text_of(&collection.name),
                "targetVariableName": text_of(&variable.name),
            }),
        );
    }
    Value::Object(targets)
}

fn own_bindings(
    node: &SceneNode,
    bound: &Map<String, Value>,
    graph: &scene_graph::scene::Graph,
) -> Option<Value> {
    if bound.is_empty() {
        return None;
    }
    let mut own = Map::new();
    own.insert("bindings".into(), Value::Object(bound.clone()));
    own.insert("aliasData".into(), binding_targets(node, bound, graph));
    Some(Value::Object(own))
}

fn typography_value(node: &SceneNode, bound: &Map<String, Value>) -> Value {
    let font_size = node.font_size.value().cloned().unwrap_or(0.0);
    let line_height = match node.line_height.value().cloned().flatten() {
        None => AUTO_LINE_HEIGHT,
        Some(_) if font_size <= 0.0 => AUTO_LINE_HEIGHT,
        Some(length) => trim(length_pixels(&length, font_size) / font_size),
    };
    let letter_spacing = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Pixels,
        value: 0.0,
    });
    let bound_get = |field: &str| bound.get(field).cloned();
    json!({
        "fontFamily": bound_get("fontFamily").unwrap_or_else(|| match node.font_family.value() {
            Some(family) => Value::String(text_of(family)),
            None => Value::Null,
        }),
        "fontSize": bound_get("fontSize").unwrap_or_else(|| dimension(font_size)),
        "fontWeight": node.font_weight.value().cloned().unwrap_or(400.0),
        "lineHeight": line_height,
        "letterSpacing": bound_get("letterSpacing").unwrap_or_else(|| {
            dimension(length_pixels(&letter_spacing, font_size))
        }),
    })
}

fn typography_token(
    node: &SceneNode,
    references: &HashMap<String, Vec<String>>,
    graph: &scene_graph::scene::Graph,
) -> Value {
    let bound = binding_references(node, references);
    let mut pairdraw = Map::new();
    pairdraw.insert(
        "text".into(),
        json!({
            "fontFamily": node.font_family.value().map(text_of),
            "fontWeight": node.font_weight.value().cloned().unwrap_or(400.0),
            "italic": node.italic.value().cloned().unwrap_or(false),
            "fontSize": node.font_size.value().cloned().unwrap_or(0.0),
            "lineHeight": node.line_height.value().cloned().flatten().map(|l| stored_length(&l, &node.text_length_orders.line_height)),
            "letterSpacing": node.letter_spacing.value().map(|l| stored_length(l, &node.text_length_orders.letter_spacing)),
            "textDecoration": node.text_decoration.value().map(|t| format!("{t:?}").to_uppercase()),
            "textCase": node.text_case.value().map(|t| format!("{t:?}").to_uppercase()),
        }),
    );
    if let Some(Value::Object(own)) = own_bindings(node, &bound, graph) {
        for (key, value) in own {
            pairdraw.insert(key, value);
        }
    }
    let extensions = json!({ PAIRDRAW_EXTENSION: pairdraw });
    json!({ "$type": "typography", "$value": typography_value(node, &bound), "$extensions": extensions })
}

/// A text length as the node holds it, its keys in the order they were stored in.
fn stored_length(length: &TextLength, order: &KeyOrder) -> Value {
    let unit = ("unit".to_owned(), Value::from(unit_name(&length.unit)));
    let value = ("value".to_owned(), json!(length.value));
    let members = if order.0.first() == Some(&"unit") {
        [unit, value]
    } else {
        [value, unit]
    };
    Value::Object(members.into_iter().collect())
}

fn unit_name(unit: &TextLengthUnit) -> &'static str {
    match unit {
        TextLengthUnit::Pixels => "PIXELS",
        TextLengthUnit::Percent => "PERCENT",
    }
}

fn is_shadow(effect: &Effect) -> Option<&ShadowEffect> {
    match effect {
        Effect::ShadowEffect(shadow) => Some(shadow),
        _ => None,
    }
}

fn shadow_value(effect: &ShadowEffect, profile: &str) -> Value {
    let mut value = json!({
        "color": port::color_token_value(
            json!({"r": effect.color.r, "g": effect.color.g, "b": effect.color.b, "a": effect.color.a}),
            Value::String(profile.into()),
        ).unwrap_or(Value::Null),
        "offsetX": dimension(effect.offset.x),
        "offsetY": dimension(effect.offset.y),
        "blur": dimension(effect.radius),
        "spread": dimension(effect.spread),
    });
    if effect.type_ == scene_graph::types::ShadowEffectType::InnerShadow {
        value["inset"] = Value::Bool(true);
    }
    value
}

fn shadow_token(node: &SceneNode, profile: &str) -> Option<Value> {
    let effects: &[Effect] = node.effects.value().map(Vec::as_slice).unwrap_or(&[]);
    let visible: Vec<&ShadowEffect> = effects
        .iter()
        .filter(|effect| is_shadow(effect).is_some_and(|shadow| shadow.visible))
        .filter_map(is_shadow)
        .collect();
    let values: Vec<Value> = visible
        .iter()
        .map(|effect| shadow_value(effect, profile))
        .collect();
    let value = match values.len() {
        0 => return None,
        1 => values[0].clone(),
        _ => Value::Array(values),
    };
    let exact = effects.iter().all(|effect| {
        is_shadow(effect).is_some_and(|shadow| {
            shadow.visible
                && matches!(
                    shadow
                        .blend_mode
                        .value()
                        .cloned()
                        .unwrap_or(BlendMode::Normal),
                    BlendMode::Normal
                )
                && shadow.show_shadow_behind_node.value().cloned() != Some(true)
        })
    });
    if exact {
        Some(json!({ "$type": "shadow", "$value": value }))
    } else {
        let kept: Vec<Value> = effects
            .iter()
            .filter(|effect| matches!(effect, Effect::ShadowEffect(_)))
            .map(effect_plugin_json)
            .collect();
        Some(json!({
            "$type": "shadow",
            "$value": value,
            "$extensions": { PAIRDRAW_EXTENSION: { "effects": kept } },
        }))
    }
}

/// The plugin API's effect shape for an effect a shadow token cannot express.
fn effect_plugin_json(effect: &Effect) -> Value {
    match effect {
        Effect::ShadowEffect(shadow) => {
            let mut object = Map::new();
            object.insert(
                "type".into(),
                Value::String(
                    if shadow.type_ == scene_graph::types::ShadowEffectType::InnerShadow {
                        "INNER_SHADOW".into()
                    } else {
                        "DROP_SHADOW".into()
                    },
                ),
            );
            object.insert("visible".into(), Value::Bool(shadow.visible));
            object.insert("color".into(), json!({"r": shadow.color.r, "g": shadow.color.g, "b": shadow.color.b, "a": shadow.color.a}));
            object.insert(
                "offset".into(),
                json!({"x": shadow.offset.x, "y": shadow.offset.y}),
            );
            object.insert("radius".into(), json!(shadow.radius));
            object.insert("spread".into(), json!(shadow.spread));
            object.insert(
                "blendMode".into(),
                Value::String(
                    format!(
                        "{:?}",
                        shadow
                            .blend_mode
                            .value()
                            .cloned()
                            .unwrap_or(BlendMode::Normal)
                    )
                    .to_uppercase(),
                ),
            );
            object.insert(
                "showShadowBehindNode".into(),
                Value::Bool(
                    shadow
                        .show_shadow_behind_node
                        .value()
                        .cloned()
                        .unwrap_or(false),
                ),
            );
            Value::Object(object)
        }
        _ => Value::Null,
    }
}

/// The text and effect style tokens, nested by name; the path a resolver refers to them by.
pub fn style_tokens(
    graph: &scene_graph::scene::Graph,
    references: &HashMap<String, Vec<String>>,
    issues: &mut Vec<Value>,
) -> Option<(String, Value)> {
    let profile = text_of(&graph.document_color_space);
    let mut candidates: Vec<(usize, Vec<String>, Value, String)> = Vec::new();
    let mut nodes: Vec<&SceneNode> = Vec::new();
    for node in graph.nodes() {
        let style = node.shared_style_type.value().cloned().flatten();
        let named = node
            .source
            .value()
            .and_then(|source| source.id.clone())
            .is_some();
        if named && matches!(style, Some(SharedStyleType::Text | SharedStyleType::Effect)) {
            nodes.push(node);
        }
    }
    for (index, node) in nodes.iter().enumerate() {
        let style = node.shared_style_type.value().cloned().flatten();
        let token = match style {
            Some(SharedStyleType::Text) => Some(typography_token(node, references, graph)),
            Some(SharedStyleType::Effect) => shadow_token(node, &profile),
            _ => None,
        };
        let Some(token) = token else {
            issues.push(json!({ "kind": "unsupported-effect", "style": node_name(node) }));
            continue;
        };
        candidates.push((index, token_path(&node_name(node)), token, node_name(node)));
    }
    let entries: Vec<(usize, Vec<String>)> = candidates
        .iter()
        .map(|(index, path, _, _)| (*index, path.clone()))
        .collect();
    let (placed, duplicates) = place_tokens(&entries);
    for index in duplicates {
        issues.push(json!({ "kind": "duplicate-path", "collection": "Styles", "token": candidates[index].3 }));
    }
    let mut tokens = Vec::new();
    for (index, path) in placed {
        let mut token = candidates[index].2.clone();
        token = crate::export::with_original_name(token, &candidates[index].3, &path);
        tokens.push((path, token));
    }
    if tokens.is_empty() {
        return None;
    }
    let mut content = crate::export::token_tree(&tokens);
    let _ = &mut content;
    Some((
        crate::export::STYLES_FILE.to_owned(),
        Value::Object(content),
    ))
}
