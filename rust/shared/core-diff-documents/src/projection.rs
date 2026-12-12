//! `projection.ts`: a node as the diff sees it, its JSX attributes and its children.

use std::collections::HashMap;

use design_jsx::elements::element_tag;
use design_jsx::export::node::scene_node_to_jsx;
use design_jsx::export::props::collect_props;
use design_jsx::export::value::prop_attribute;
use design_jsx::export::variables::VariableExport;
use emit::print::print_jsx;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::text::{js_string, js_text};

/// How nodes find their counterparts: by ID between two states of one document, or by name
/// path between copies and files, whose IDs differ.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DiffMatch {
    Id,
    Path,
}

/// A node as the diff sees it: its JSX attributes and its children.
pub struct ProjectedNode {
    pub id: String,
    /// Matches the node to its counterpart: its ID, or its type and name, counting repeats.
    pub key: String,
    pub node_type: String,
    pub name: String,
    /// Attribute sources by name, as the JSX export prints them; empty for nodes it skips.
    pub attributes: Vec<(String, String)>,
    /// `None` past the depth limit, so children that were not visited never read as removed.
    pub children: Option<Vec<ProjectedNode>>,
}

pub struct ProjectOptions {
    pub match_: DiffMatch,
    /// Levels of children to include (default: unlimited).
    pub depth: f64,
}

/// `sceneNodeAttributes(id, graph)`: attribute sources in the order JSX prints them.
///
/// # Errors
/// A reader's or printer's error, or a value JSX cannot write.
pub fn scene_node_attributes(
    graph: &Graph,
    id: &JsString,
) -> Result<Option<Vec<(String, String)>>, String> {
    let Some(node) = graph.node(id) else {
        return Ok(None);
    };
    let node_type = kind(node);
    if element_tag(node_type).is_none() {
        return Ok(None);
    }
    // Sticky notes, shapes with text and connectors export through `ownElement`, which is not
    // reachable here; their `collectProps` differs from what JSX writes for them.
    let mut props = collect_props(node, graph, &VariableExport::References)?;
    if node_type == "TEXT" {
        props.push(JsValue::Array(vec![
            JsValue::String("text".encode_utf16().collect()),
            JsValue::String(
                node.text
                    .value()
                    .map_or_else(Vec::new, |text| text.0.clone()),
            ),
        ]));
    }
    let mut out = Vec::new();
    for prop in &props {
        let name = match prop {
            JsValue::Array(parts) => match parts.first() {
                Some(JsValue::String(units)) => String::from_utf16_lossy(units),
                _ => continue,
            },
            _ => continue,
        };
        let attribute = prop_attribute_with_non_finite(prop)?;
        let source = print_jsx(&attribute)?;
        out.push((name, one_line(&source)));
    }
    Ok(Some(out))
}

/// `oneLine`: whitespace around a line break becomes one space.
pub fn one_line(source: &str) -> String {
    let mut out = String::new();
    for (index, part) in source.split('\n').enumerate() {
        let part = if index == 0 {
            part.trim_end()
        } else {
            part.trim_start().trim_end()
        };
        if index > 0 {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// `valueSyntax` writes a non-finite number as the identifier JavaScript prints for it.
fn prop_attribute_with_non_finite(entry: &JsValue) -> Result<serde_json::Value, String> {
    if let JsValue::Array(parts) = entry {
        let name = match parts.first() {
            Some(JsValue::String(units)) => String::from_utf16_lossy(units),
            _ => String::new(),
        };
        if let Some(JsValue::Number(number)) = parts.get(1)
            && !number.is_finite()
        {
            let expression = if number.is_nan() {
                emit::estree::identifier("NaN")
            } else if number.is_sign_positive() {
                emit::estree::identifier("Infinity")
            } else {
                serde_json::json!({
                    "type": "UnaryExpression",
                    "operator": "-",
                    "prefix": true,
                    "argument": emit::estree::identifier("Infinity"),
                })
            };
            return Ok(emit::jsx::attribute(
                &name,
                Some(emit::jsx::container(expression)),
            ));
        }
    }
    prop_attribute(entry)
}

fn field_text(field: &scene_graph::types::Field<JsString>) -> String {
    field.value().map_or_else(String::new, js_text)
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_
        .value()
        .map_or("", |node_type| node_type.as_str())
}

fn project_node(
    graph: &Graph,
    id: &JsString,
    key: String,
    match_: DiffMatch,
    depth: f64,
) -> Result<Option<ProjectedNode>, String> {
    let Some(node) = graph.node(id) else {
        return Ok(None);
    };
    let attributes = scene_node_attributes(graph, id)?.unwrap_or_default();
    let mut children = None;
    if depth > 0.0 {
        // Number repeated names so each sibling matches its counterpart, not its namesake.
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut projected = Vec::new();
        for child_id in graph.get_children(id) {
            let Some(child) = graph.node(&child_id) else {
                continue;
            };
            let base = format!("{}:{}", kind(child), field_text(&child.name));
            let count = seen.entry(base.clone()).or_insert(0);
            *count += 1;
            let path_key = if *count > 1 {
                format!("{base}[{count}]")
            } else {
                base
            };
            let child_key = match match_ {
                DiffMatch::Id => js_text(&child_id),
                DiffMatch::Path => path_key,
            };
            if let Some(child) = project_node(graph, &child_id, child_key, match_, depth - 1.0)? {
                projected.push(child);
            }
        }
        children = Some(projected);
    }
    Ok(Some(ProjectedNode {
        id: js_text(id),
        key,
        node_type: kind(node).to_owned(),
        name: field_text(&node.name),
        attributes,
        children,
    }))
}

/// `projectTree(graph, rootId, options)`.
///
/// # Errors
/// A reader's or printer's error.
pub fn project_tree(
    graph: &Graph,
    root_id: &JsString,
    options: &ProjectOptions,
) -> Result<Option<ProjectedNode>, String> {
    project_node(
        graph,
        root_id,
        js_text(root_id),
        options.match_,
        options.depth,
    )
}

/// The JSX an added node is written as, by its ID in the new tree.
pub fn jsx_for(graph: &Graph, id: &str) -> Result<String, String> {
    scene_node_to_jsx(graph, &js_string(id))
}
