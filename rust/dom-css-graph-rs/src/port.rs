//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! dom-css export ops of `rust/shared/dom-css-graph`, chained with the S4 and S6 operations of
//! `rust/shared/sg-instance-ops` and the variable operations of `rust/shared/sg-variable-ops`.

#![forbid(unsafe_code)]

use dom_css_states::layers::StateElement;
use dom_css_states::layers::StateNode;
use dom_css_states::model::{rest_layer_of, state_styles};
use dom_css_states::names::layer_class_names;
use dom_css_states::tailwind::{state_styles_to_tailwind, state_tailwind_classes};
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, spell_units};
use sg_script::read::{field, text, text_list};
use sg_script::{Op, Script};

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}

fn id_of(op: Op<'_>) -> Result<JsString, String> {
    let id = text(op, "id")?;
    Ok(id)
}

fn state_json(element: &StateElement) -> Json {
    let members = vec![
        (key("key"), Json::Str(element.key.encode_utf16().collect())),
        (
            key("kind"),
            match &element.kind {
                Some(kind) => Json::Str(kind.encode_utf16().collect()),
                None => Json::Null,
            },
        ),
        (
            key("name"),
            Json::Str(element.name.encode_utf16().collect()),
        ),
        (
            key("tagName"),
            Json::Str(element.tag_name.encode_utf16().collect()),
        ),
        (
            key("attrs"),
            Json::Obj(
                element
                    .attrs
                    .iter()
                    .map(|(name, value)| {
                        (
                            name.encode_utf16().collect(),
                            Json::Str(value.encode_utf16().collect()),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            key("base"),
            Json::Obj(
                element
                    .base
                    .iter()
                    .map(|(name, value)| {
                        (
                            name.encode_utf16().collect(),
                            Json::Str(value.encode_utf16().collect()),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            key("rules"),
            Json::Arr(
                element
                    .rules
                    .iter()
                    .map(|rule| {
                        Json::Obj(vec![
                            (key("conditions"), js_value::to_json(&rule.conditions)),
                            (
                                key("style"),
                                Json::Obj(
                                    rule.style
                                        .iter()
                                        .map(|(name, value)| {
                                            (
                                                name.encode_utf16().collect(),
                                                Json::Str(value.encode_utf16().collect()),
                                            )
                                        })
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            key("children"),
            Json::Arr(
                element
                    .children
                    .iter()
                    .map(|child| match child {
                        StateNode::Text(text) => Json::Obj(vec![(
                            key("text"),
                            Json::Str(text.encode_utf16().collect()),
                        )]),
                        StateNode::Element(element) => state_json(element),
                    })
                    .collect(),
            ),
        ),
    ];
    Json::Obj(members)
}

fn theme_variables(op: Op<'_>) -> Result<Vec<String>, String> {
    if field(op, "themeVariables").is_none() {
        return Ok(Vec::new());
    }
    text_list(op, "themeVariables")
}

fn state_tailwind_classes_op(g: &Graph, op: Op<'_>) -> Result<String, String> {
    let id = id_of(op)?;
    let set = g
        .node(&id)
        .ok_or_else(|| format!("InvalidOp: unknown node \"{}\"", spell_units(&id.0)))?;
    let styles = state_styles(g, set)?;
    let value = match styles {
        Some(styles) => Json::Arr(
            state_tailwind_classes(&styles, &theme_variables(op)?)
                .into_iter()
                .map(|(key, class)| {
                    Json::Arr(vec![
                        Json::Str(key.encode_utf16().collect()),
                        Json::Str(class.encode_utf16().collect()),
                    ])
                })
                .collect(),
        ),
        None => Json::Null,
    };
    Ok(String::from_utf16_lossy(&js_json::stringify(&value)))
}

fn state_styles_to_tailwind_op(g: &Graph, op: Op<'_>) -> Result<String, String> {
    let id = id_of(op)?;
    let set = g
        .node(&id)
        .ok_or_else(|| format!("InvalidOp: unknown node \"{}\"", spell_units(&id.0)))?;
    let styles = state_styles(g, set)?;
    let value = match styles {
        Some(styles) => {
            serde_json::to_string(&state_styles_to_tailwind(&styles, &theme_variables(op)?))
                .map_err(|error| error.to_string())?
        }
        None => "null".to_owned(),
    };
    Ok(value)
}

fn rest_layer_of_op(g: &Graph, op: Op<'_>) -> Result<String, String> {
    let id = id_of(op)?;
    let set = g
        .node(&id)
        .ok_or_else(|| format!("InvalidOp: unknown node \"{}\"", spell_units(&id.0)))?;
    let Some(styles) = state_styles(g, set)? else {
        return Ok("null".to_owned());
    };
    let path = match field(op, "path") {
        Some(Json::Arr(items)) => items
            .iter()
            .map(|step| match step {
                Json::Num(number) => Ok(*number as usize),
                _ => Err("InvalidOp: \"path\" must be a list of indexes".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err("InvalidOp: \"path\" must be a list of indexes".to_owned()),
    };
    let mut element = &styles.root;
    for step in &path {
        let Some(dom_css_states::layers::StateNode::Element(child)) = element.children.get(*step)
        else {
            return Err("InvalidOp: path leaves the tree".to_owned());
        };
        element = child;
    }
    let value = rest_layer_of(g, &styles.rest_id, element);
    Ok(String::from_utf16_lossy(&js_json::stringify(
        &match value {
            Some(id) => Json::Str(id.encode_utf16().collect()),
            None => Json::Null,
        },
    )))
}

fn layer_class_names_op(g: &Graph, op: Op<'_>) -> Result<String, String> {
    let id = id_of(op)?;
    let set = g
        .node(&id)
        .ok_or_else(|| format!("InvalidOp: unknown node \"{}\"", spell_units(&id.0)))?;
    let styles = state_styles(g, set)?;
    let value = match styles {
        Some(styles) => Json::Arr(
            layer_class_names(&styles)
                .into_iter()
                .map(|(key, class)| {
                    Json::Arr(vec![
                        Json::Str(key.encode_utf16().collect()),
                        Json::Str(class.encode_utf16().collect()),
                    ])
                })
                .collect(),
        ),
        None => Json::Null,
    };
    Ok(String::from_utf16_lossy(&js_json::stringify(&value)))
}

fn state_styles_op(g: &Graph, op: Op<'_>) -> Result<String, String> {
    let id = id_of(op)?;
    let set = g
        .node(&id)
        .ok_or_else(|| format!("InvalidOp: unknown node \"{}\"", spell_units(&id.0)))?;
    let styles = state_styles(g, set)?;
    let value = match styles {
        Some(styles) => Json::Obj(vec![
            (key("name"), Json::Str(styles.name.encode_utf16().collect())),
            (
                key("restId"),
                Json::Str(styles.rest_id.encode_utf16().collect()),
            ),
            (key("root"), state_json(&styles.root)),
        ]),
        None => Json::Null,
    };
    Ok(String::from_utf16_lossy(&js_json::stringify(&value)))
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    dom_css_graph::dom_css_ops(script, g, name, op)
        .or_else(|| (name == "stateStyles").then(|| state_styles_op(g, op)))
        .or_else(|| (name == "layerClassNames").then(|| layer_class_names_op(g, op)))
        .or_else(|| (name == "restLayerOf").then(|| rest_layer_of_op(g, op)))
        .or_else(|| (name == "stateTailwindClasses").then(|| state_tailwind_classes_op(g, op)))
        .or_else(|| (name == "stateStylesToTailwind").then(|| state_styles_to_tailwind_op(g, op)))
        .or_else(|| {
            (name == "backgroundPaint").then(|| crate::background::background_paint_op(g, op))
        })
        .or_else(|| sg_instance_ops::instance_ops(script, g, name, op))
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runDomCssScript` (`graph.ts`).
pub fn run_dom_css_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
