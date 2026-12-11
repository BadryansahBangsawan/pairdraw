//! The Rust port of `project.ts`: the S1 interpreter with the `sceneNodesToDesignDocument` op,
//! a call into `rust/shared/dom-css-project`.

#![forbid(unsafe_code)]

use dom_css_project::{
    DesignNode, Document, Element, ProjectOptions, VectorElementRenderer,
    scene_nodes_to_design_document,
};
use js_json::Json;

fn key(name: &str) -> Vec<u16> {
    name.encode_utf16().collect()
}
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::{field, optional_bool, text_list};
use sg_script::{Op, Script};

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
        None => return Err(invalid("Unported: tokens")),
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
    })
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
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
