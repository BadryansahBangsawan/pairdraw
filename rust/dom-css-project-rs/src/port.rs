//! The Rust port of `project.ts`: the S1 interpreter with the `sceneNodesToDesignDocument` op,
//! a call into `rust/shared/dom-css-project`.

#![forbid(unsafe_code)]

use dom_css_project::{
    DesignNode, Document, Element, ProjectOptions, VectorElementRenderer,
    scene_graph_to_design_document, scene_nodes_to_design_document, scene_nodes_to_tailwind_jsx,
    scene_nodes_to_tailwind_jsx_with_layers,
};
use dom_css_states::layers::{LayerNode, layer_kind, project_variant};
use js_json::Json;

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::{field, optional_bool, text_list};
use sg_script::{Op, Script};

fn to_uint8(number: f64) -> u8 {
    if !number.is_finite() {
        return 0;
    }
    let truncated = number.trunc();
    (truncated.rem_euclid(256.0)) as u8
}

fn invalid(message: impl Into<String>) -> String {
    format!("InvalidOp: {}", message.into())
}

fn text_value(value: &str) -> Json {
    Json::Str(value.encode_utf16().collect())
}

fn style_value(style: &indexmap::IndexMap<String, String>) -> Json {
    Json::Obj(
        style
            .iter()
            .map(|(key, value)| (key.encode_utf16().collect(), text_value(value)))
            .collect(),
    )
}

fn node_value(node: &DesignNode) -> Json {
    match node {
        DesignNode::Text(text) => Json::Obj(vec![
            (key("type"), text_value("text")),
            (key("text"), text_value(text)),
        ]),
        DesignNode::Element(element) => element_value(element),
    }
}

fn element_value(element: &Element) -> Json {
    let mut members = vec![
        (key("type"), text_value("element")),
        (key("tagName"), text_value(&element.tag_name)),
        (key("attrs"), style_value(&element.attrs)),
    ];
    if let Some(style) = &element.inline_style {
        members.push((key("inlineStyle"), style_value(style)));
    }
    members.push((
        key("children"),
        Json::Arr(element.children.iter().map(node_value).collect()),
    ));
    if !element.source_id.is_empty() {
        members.push((key("sourceSceneNodeId"), text_value(&element.source_id)));
    }
    Json::Obj(members)
}

fn document_value(document: &Document) -> Json {
    Json::Obj(vec![
        (key("type"), text_value("document")),
        (
            key("children"),
            Json::Arr(document.children.iter().map(node_value).collect()),
        ),
    ])
}

fn options<'a>(op: Op<'_>) -> Result<ProjectOptions<'a>, String> {
    let tokens = match field(op, "tokens") {
        None => true,
        Some(Json::Bool(tokens)) => *tokens,
        Some(_) => return Err(invalid("\"tokens\" must be a boolean")),
    };
    let vector_element: Option<VectorElementRenderer<'a>> =
        match optional_bool(op, "vectorElement")? {
            Some(true) => Some(&dom_css_project::vector::vector_element),
            _ => None,
        };
    Ok(ProjectOptions {
        include_source_ids: optional_bool(op, "includeSourceIds")?.unwrap_or(true),
        include_layer_names: optional_bool(op, "includeLayerNames")?.unwrap_or(false),
        vector_element,
        tokens,
        shown: None,
    })
}

fn style_key_value(style: &indexmap::IndexMap<String, String>) -> Json {
    style_value(style)
}

fn layer_json(layer: &dom_css_states::layers::VariantLayer) -> Json {
    let mut members = vec![
        (key("key"), text_value(&layer.key)),
        (
            key("kind"),
            match &layer.kind {
                Some(kind) => text_value(kind),
                None => Json::Null,
            },
        ),
        (key("name"), text_value(&layer.name)),
        (key("tagName"), text_value(&layer.element.tag_name)),
        (key("attrs"), style_key_value(&layer.element.attrs)),
    ];
    if let Some(style) = &layer.element.inline_style {
        members.push((key("inlineStyle"), style_key_value(style)));
    }
    members.push((
        key("children"),
        Json::Arr(
            layer
                .children
                .iter()
                .map(|child| match child {
                    LayerNode::Text(text) => Json::Obj(vec![(key("text"), text_value(text))]),
                    LayerNode::Element(element) => layer_json(element),
                })
                .collect(),
        ),
    ));
    Json::Obj(members)
}

fn style_map(value: &Json) -> Result<indexmap::IndexMap<String, String>, String> {
    // `paintsSomething` reads the keys only; a non-text value still contributes its key.
    let mut style = indexmap::IndexMap::new();
    match value {
        Json::Obj(members) => {
            for (name, value) in members {
                let text = match value {
                    Json::Str(units) => String::from_utf16_lossy(units),
                    _ => String::new(),
                };
                style.insert(String::from_utf16_lossy(name), text);
            }
        }
        Json::Str(_) => {}
        Json::Null => {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
        _ => {}
    }
    Ok(style)
}

/// JavaScript truthiness for the values the driver can carry.
fn is_undefined(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Obj(members)) if members.len() == 1 && members[0].0 == key("$undefined"))
}

fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(flag) => *flag,
        Json::Num(number) => *number != 0.0 && !number.is_nan(),
        Json::Str(units) => !units.is_empty(),
        Json::Arr(items) => !items.is_empty(),
        Json::Obj(members) => !(members.len() == 1 && members[0].0 == key("$undefined")),
    }
}

/// The trimmed text is empty exactly when JavaScript's `trim()` finds nothing.
fn trims_empty(text: &str) -> bool {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .is_empty()
}

/// `designNodeDraws(node)` over the fields the design document carries.
fn design_node_draws(node: &Json) -> Result<bool, String> {
    let Json::Obj(members) = node else {
        return Err(invalid("\"node\" must be an object"));
    };
    let member = |name: &str| -> Option<&Json> {
        members
            .iter()
            .find(|(field, _)| field == &key(name))
            .map(|(_, value)| value)
    };
    let type_ = member("type").and_then(|value| match value {
        Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    });
    if type_.as_deref() == Some("text") {
        let text = match member("text") {
            Some(Json::Str(units)) => String::from_utf16_lossy(units),
            Some(Json::Obj(_)) if is_undefined(member("text")) => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'trim')".to_owned(),
                );
            }
            Some(_) => return Err("TypeError: node.text.trim is not a function".to_owned()),
            None => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'trim')".to_owned(),
                );
            }
        };
        return Ok(!trims_empty(&text));
    }
    if let Some(Json::Obj(fields)) = member("shader")
        && let Some((_, frame)) = fields.iter().find(|(field, _)| field == &key("frame"))
        && truthy(frame)
    {
        return Ok(true);
    }
    let tag = member("tagName")
        .and_then(|value| match value {
            Json::Str(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        })
        .unwrap_or_default();
    if matches!(tag.as_str(), "svg" | "img" | "canvas") {
        return Ok(true);
    }
    let mut paints = false;
    for name in ["computedStyle", "inlineStyle"] {
        if let Some(Json::Obj(style)) = member(name) {
            let map: indexmap::IndexMap<String, String> = style
                .iter()
                .map(|(name, value)| {
                    (
                        String::from_utf16_lossy(name),
                        match value {
                            Json::Str(units) => String::from_utf16_lossy(units),
                            _ => String::new(),
                        },
                    )
                })
                .collect();
            if dom_css_project::paints_something(&map) {
                paints = true;
            }
        }
    }
    if paints {
        return Ok(true);
    }
    let children = match member("children") {
        Some(Json::Arr(items)) => items,
        _ => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'some')".to_owned(),
            );
        }
    };
    for child in children {
        if design_node_draws(child)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if name == "setImage" {
        return Some((|| {
            let hash = match field(op, "hash") {
                Some(Json::Str(units)) => JsString(units.clone()),
                _ => return Err("\"hash\" must be a string".to_owned()),
            };
            let bytes = match field(op, "bytes") {
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|item| match item {
                        Json::Num(n) => Ok(to_uint8(*n)),
                        Json::Null => Ok(0),
                        Json::Bool(flag) => Ok(u8::from(*flag)),
                        _ => Err("\"bytes\" must hold bytes".to_owned()),
                    })
                    .collect::<Result<Vec<u8>, String>>()?,
                _ => return Err("\"bytes\" must be an array".to_owned()),
            };
            g.images.insert(hash, bytes);
            Ok(String::from_utf16_lossy(&js_json::stringify(&Json::Obj(
                vec![(key("ok"), Json::Bool(true))],
            ))))
        })());
    }
    if name == "layerKind" {
        return Some((|| {
            let id = field(op, "id")
                .and_then(|value| match value {
                    Json::Str(units) => Some(JsString(units.clone())),
                    _ => None,
                })
                .ok_or_else(|| invalid("\"id\" must be a string"))?;
            let node = g.node(&id);
            Ok(String::from_utf16_lossy(&js_json::stringify(
                &match layer_kind(g, node) {
                    Some(kind) => Json::Str(kind.encode_utf16().collect()),
                    None => Json::Null,
                },
            )))
        })());
    }
    if name == "projectVariant" {
        return Some((|| {
            let id = field(op, "id")
                .and_then(|value| match value {
                    Json::Str(units) => Some(JsString(units.clone())),
                    _ => None,
                })
                .ok_or_else(|| invalid("\"id\" must be a string"))?;
            let Some(node) = g.node(&id) else {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'id')".to_owned(),
                );
            };
            let layer = project_variant(g, node)?;
            Ok(String::from_utf16_lossy(&js_json::stringify(
                &match layer {
                    Some(layer) => layer_json(&layer),
                    None => Json::Null,
                },
            )))
        })());
    }
    if name == "diamondFillToCSS" || name == "gradientFillToCSS" {
        return Some((|| {
            let Some(fill) = sg_script::read::field(op, "fill") else {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'type')".to_owned(),
                );
            };
            let fill = String::from_utf16_lossy(&js_json::stringify(fill));
            let Ok(patch) =
                scene_graph::types::decode_node_patch(&format!("{{\"fills\":[{fill}]}}"))
            else {
                return Ok("null".to_owned());
            };
            let Some(fill) = patch.0.iter().find_map(|field| match field {
                scene_graph::types::NodeField::Fills(scene_graph::types::Slot::Value(fills)) => {
                    fills.first()
                }
                _ => None,
            }) else {
                return Err(sg_script::read::invalid("\"fill\" must be a paint"));
            };
            let css = if name == "diamondFillToCSS" {
                dom_css_project::css::diamond_fill_to_css(fill)?
            } else {
                let width = sg_script::read::num(op, "width")?;
                let height = sg_script::read::num(op, "height")?;
                dom_css_project::css::gradient_fill_to_css(fill, width, height)?
            };
            Ok(match css {
                Some(css) => String::from_utf16_lossy(&js_json::stringify(&js_json::Json::Str(
                    css.encode_utf16().collect(),
                ))),
                None => "null".to_owned(),
            })
        })());
    }
    if name == "paintsSomething" {
        return Some((|| {
            let value = field(op, "style").ok_or_else(|| {
                "TypeError: Cannot convert undefined or null to object".to_owned()
            })?;
            let style = style_map(value)?;
            Ok(if dom_css_project::paints_something(&style) {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })());
    }
    if name == "designNodeDraws" {
        return Some((|| {
            let value = field(op, "node").ok_or_else(|| {
                "TypeError: Cannot read properties of undefined (reading 'type')".to_owned()
            })?;
            Ok(if design_node_draws(value)? {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })());
    }
    if name == "sceneNodesToTailwindJSX" || name == "sceneNodesToTailwindJSXWithLayers" {
        return Some((|| {
            let vector_element: Option<VectorElementRenderer<'_>> =
                match optional_bool(op, "vectorElement")? {
                    Some(true) => Some(&dom_css_project::vector::vector_element),
                    _ => None,
                };
            let options = ProjectOptions {
                include_source_ids: false,
                include_layer_names: false,
                vector_element,
                tokens: false,
                shown: None,
            };
            let node_ids = text_list(op, "nodeIds")?
                .into_iter()
                .map(|id| JsString::from(id.as_str()))
                .collect::<Vec<_>>();
            if name == "sceneNodesToTailwindJSX" {
                let code = scene_nodes_to_tailwind_jsx(g, &node_ids, &options)?;
                return Ok(String::from_utf16_lossy(&js_json::stringify(&Json::Str(
                    code.encode_utf16().collect(),
                ))));
            }
            let result = scene_nodes_to_tailwind_jsx_with_layers(g, &node_ids, &options)?;
            Ok(String::from_utf16_lossy(&js_json::stringify(&Json::Obj(
                vec![
                    (key("code"), Json::Str(result.code.encode_utf16().collect())),
                    (
                        key("layerIds"),
                        Json::Arr(
                            result
                                .layer_ids
                                .into_iter()
                                .map(|id| match id {
                                    Some(id) => Json::Str(id.encode_utf16().collect()),
                                    None => Json::Null,
                                })
                                .collect(),
                        ),
                    ),
                ],
            ))))
        })());
    }
    if name == "sceneGraphToDesignDocument" {
        return Some((|| {
            let options = options(op)?;
            let root = match field(op, "rootId") {
                None => None,
                Some(Json::Str(units)) => Some(JsString(units.clone())),
                Some(_) => return Err(invalid("\"rootId\" must be a string")),
            };
            let document = scene_graph_to_design_document(g, root.as_ref(), &options)?;
            Ok(String::from_utf16_lossy(&js_json::stringify(
                &document_value(&document),
            )))
        })());
    }
    if name == "sceneNodesToDesignDocument" {
        return Some((|| {
            let options = options(op)?;
            let node_ids = text_list(op, "nodeIds")?
                .into_iter()
                .map(|id| JsString::from(id.as_str()))
                .collect::<Vec<_>>();
            let document = scene_nodes_to_design_document(g, &node_ids, &options)?;
            Ok(String::from_utf16_lossy(&js_json::stringify(
                &document_value(&document),
            )))
        })());
    }
    sg_variable_ops::variable_ops(script, g, name, op)
}

/// Port of `runProjectScript` (`project.ts`).
pub fn run_project_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
