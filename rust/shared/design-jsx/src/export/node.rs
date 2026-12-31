//! `export/index.ts`: a layer and its descendants as Design JSX (`sceneNodeToJSX`).

use std::cmp::Ordering;

use emit::jsx;
use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode, spell_units};
use serde_json::Value;

use super::icons::icon_props;
use super::props::{collect_props, position_props, presence_props};
use super::reka::{RekaExport, reka_export};
use super::text::text_children;
use super::value::prop_attribute;
use super::variables::VariableExport;
use crate::connectors::{Scope, connector_export_scope, connector_label, connector_props};
use crate::elements::element_tag;
use crate::shapes::{shape_with_text_label_text, shape_with_text_props};
use crate::stickies::{sticky_body, sticky_props};
use crate::values::{plain_value, prop, s};

/// `a.localeCompare(b)` with V8's default (ICU root) collator.
fn locale_order(a: &[u16], b: &[u16]) -> Ordering {
    match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => collator.compare_utf16(a, b),
        Err(_) => a.cmp(b),
    }
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// What an element written its own way holds: its props, and the text it writes as children.
pub struct OwnElement {
    pub props: Vec<JsValue>,
    pub text: Vec<u16>,
}

/// `textNamedName(node)`: none while the layer still follows its text, its name once renamed.
fn text_named_name(node: &SceneNode) -> Vec<JsValue> {
    if node.auto_rename.value() == Some(&true) {
        return Vec::new();
    }
    vec![prop(
        "name",
        JsValue::String(node.name.value().cloned().unwrap_or_default().0),
    )]
}

fn plain_pairs(pairs: Vec<JsValue>) -> Result<Vec<JsValue>, String> {
    pairs
        .into_iter()
        .map(|pair| match pair {
            JsValue::Array(parts) => {
                let key = parts.first().cloned().unwrap_or(JsValue::Undefined);
                let value = parts.get(1).cloned().unwrap_or(JsValue::Undefined);
                Ok(JsValue::Array(vec![key, plain_value(&value)?]))
            }
            other => Ok(other),
        })
        .collect()
}

fn text_units(value: JsValue) -> Vec<u16> {
    match value {
        JsValue::String(units) => units,
        _ => Vec::new(),
    }
}

/// `ownElement(graph, node, scope)`: `None` for a layer that is not a generated frame.
pub fn own_element(
    graph: &Graph,
    node: &SceneNode,
    scope: Option<&Scope>,
    profile: &str,
) -> Result<Option<OwnElement>, String> {
    Ok(match kind(node) {
        "STICKY" => {
            let mut props = text_named_name(node);
            props.extend(position_props(node, graph)?);
            props.extend(plain_pairs(sticky_props(graph, node)?)?);
            props.extend(presence_props(node)?);
            Some(OwnElement {
                props,
                text: text_units(sticky_body(graph, node)),
            })
        }
        "SHAPE_WITH_TEXT" => {
            let mut props = text_named_name(node);
            props.extend(position_props(node, graph)?);
            props.extend(shape_with_text_props(graph, node, profile)?);
            props.extend(presence_props(node)?);
            Some(OwnElement {
                props,
                text: text_units(shape_with_text_label_text(graph, node)),
            })
        }
        "CONNECTOR" => Some(OwnElement {
            props: plain_pairs(connector_props(graph, node, scope)?)?,
            text: text_units(connector_label(graph, node)),
        }),
        _ => None,
    })
}

fn syntax(value: &JsValue) -> Result<Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| format!("Error: {e}"))
}

/// A string as the text the printer takes; a lone surrogate, which a `String` cannot hold, is
/// spelled (`spell_units`) and unspelled where the source leaves the crate.
fn text_of(units: &[u16]) -> String {
    spell_units(units)
}

struct Export<'g> {
    graph: &'g Graph,
    scope: Option<Scope>,
    variables: VariableExport,
    profile: String,
    /// The levels of layers to write below each root, or all of them.
    levels: Option<f64>,
}

impl Export<'_> {
    /// `withRef(props)`: a layer a connector joins by a ref is marked with it, after its props.
    fn with_ref(&self, node: &SceneNode, mut props: Vec<JsValue>) -> Result<Vec<JsValue>, String> {
        let Some(scope) = &self.scope else {
            return Ok(props);
        };
        if let Some(name) = scope.ref_of(&id_of(node))?
            && ops::truthy(name)
        {
            let mut reference = js_value::JsObject::new();
            reference.insert("$ref", name.clone());
            props.push(prop("ref", JsValue::Object(reference)));
        }
        Ok(props)
    }

    /// `nodeToJSX(node, graph, depth, scope, variables, layerIds, outer)`.
    fn node_to_jsx(
        &self,
        node: &SceneNode,
        depth: f64,
        outer: &RekaExport,
        layer_ids: &mut Vec<Option<JsString>>,
    ) -> Result<Vec<Value>, String> {
        let graph = self.graph;
        // A slice is an export region, not a layer the design exports draw.
        if kind(node) == "SLICE" {
            return Ok(Vec::new());
        }
        let reka = outer.merged(reka_export(graph, node).as_ref());
        let id = id_of(node);
        if reka.flatten.contains(&id) {
            return self.children_of(node, depth, &reka, layer_ids);
        }
        let attributes = |props: Vec<JsValue>| -> Result<Value, String> {
            let mut out = Vec::new();
            for entry in &props {
                out.push(prop_attribute(entry)?);
            }
            Ok(Value::Array(out))
        };
        // An icon is written by name; its paths are the icon set's to draw again.
        if let Some(icon) = icon_props(graph, node, &mut locale_order)? {
            layer_ids.push(Some(id.clone()));
            return Ok(vec![jsx::element(
                "Icon",
                attributes(self.with_ref(node, icon)?)?,
                Value::Array(Vec::new()),
                depth,
                None,
            )?]);
        }
        let tag = match reka.tags.get(&id) {
            Some(tag) => tag.clone(),
            None => match element_tag(kind(node)) {
                Some(tag) => tag.to_owned(),
                None => return Ok(Vec::new()),
            },
        };
        layer_ids.push(Some(id.clone()));
        if let Some(own) = own_element(graph, node, self.scope.as_ref(), &self.profile)? {
            let content = if own.text.is_empty() {
                Vec::new()
            } else {
                vec![jsx::text(text_of(&own.text))]
            };
            return Ok(vec![jsx::element(
                &tag,
                attributes(own.props)?,
                Value::Array(content),
                depth,
                Some(true),
            )?]);
        }
        let own_props = reka.props.get(&id);
        // An item names its component; the instance's own layers are the component's to write.
        if let Some(own_props) = own_props
            && own_props.iter().any(
                |entry| matches!(entry, JsValue::Array(parts) if parts.first() == Some(&s("of"))),
            )
        {
            return Ok(vec![jsx::element(
                &tag,
                attributes(self.with_ref(node, own_props.clone())?)?,
                Value::Array(Vec::new()),
                depth,
                None,
            )?]);
        }
        let mut props = collect_props(node, graph, &self.variables)?;
        props.extend(own_props.cloned().unwrap_or_default());
        let attributes = attributes(self.with_ref(node, props)?)?;
        if kind(node) == "TEXT" {
            let (content, inline) = text_children(node, depth, &self.profile)?;
            let content = content.iter().map(syntax).collect::<Result<Vec<_>, _>>()?;
            for _ in 0..element_count(&content) {
                layer_ids.push(None);
            }
            return Ok(vec![jsx::element(
                &tag,
                attributes,
                Value::Array(content),
                depth,
                Some(inline),
            )?]);
        }
        // A boolean's result path draws it, so its operands are not written as children.
        if kind(node) == "BOOLEAN_OPERATION" {
            return Ok(vec![jsx::element(
                &tag,
                attributes,
                Value::Array(Vec::new()),
                depth,
                None,
            )?]);
        }
        Ok(vec![jsx::element(
            &tag,
            attributes,
            Value::Array(self.children_of(node, depth + 1.0, &reka, layer_ids)?),
            depth,
            None,
        )?])
    }

    fn children_of(
        &self,
        node: &SceneNode,
        child_depth: f64,
        reka: &RekaExport,
        layer_ids: &mut Vec<Option<JsString>>,
    ) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        if self.levels.is_some_and(|levels| child_depth > levels) {
            return Ok(out);
        }
        for id in self.graph.get_children(&id_of(node)) {
            if let Some(child) = self.graph.node(&id) {
                out.extend(self.node_to_jsx(child, child_depth, reka, layer_ids)?);
            }
        }
        Ok(out)
    }
}

fn element_count(nodes: &[Value]) -> usize {
    let mut count = 0;
    for node in nodes {
        if node.get("type").and_then(Value::as_str) != Some("JSXElement") {
            continue;
        }
        count += 1;
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            count += element_count(children);
        }
    }
    count
}

/// A JSX attribute as the export prints it: its name and its source, such as `w={320}`.
pub struct JSXAttributeSource {
    pub name: String,
    pub source: String,
}

/// Printed values break lines only between tokens, never inside a string, so joining is lossless.
fn one_line(source: &str) -> String {
    source
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `sceneNodeAttributes(nodeId, graph)`: the attributes `sceneNodeToJSX` prints for one layer.
///
/// A source spells a lone surrogate (`spell_units`), which a `String` cannot hold; read it back
/// with `scene_graph::types::read_spelled` before handing it to JavaScript.
pub fn scene_node_attributes(
    graph: &Graph,
    id: &JsString,
) -> Result<Option<Vec<JSXAttributeSource>>, String> {
    let Some(node) = graph.node(id) else {
        return Ok(None);
    };
    if element_tag(kind(node)).is_none() {
        return Ok(None);
    }
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let own = own_element(graph, node, None, &profile)?;
    let props = match &own {
        Some(own) => own.props.clone(),
        None => {
            let variables = VariableExport::new(graph, std::slice::from_ref(id), true)?;
            collect_props(node, graph, &variables)?
        }
    };
    let mut props = props;
    if kind(node) == "TEXT" {
        props.push(prop(
            "text",
            JsValue::String(node.text.value().cloned().unwrap_or_default().0),
        ));
    }
    if let Some(own) = &own
        && !own.text.is_empty()
    {
        props.push(prop("text", JsValue::String(own.text.clone())));
    }
    let mut out = Vec::with_capacity(props.len());
    for entry in props {
        let name = match &entry {
            JsValue::Array(parts) => match parts.first() {
                Some(JsValue::String(units)) => spell_units(units),
                _ => String::new(),
            },
            _ => String::new(),
        };
        let source = emit::print::print_jsx(&prop_attribute(&entry)?)?;
        out.push(JSXAttributeSource {
            name,
            source: one_line(&source),
        });
    }
    Ok(Some(out))
}

/// One layer as Design JSX writes it, so an editor can patch the code a person has edited.
pub struct DesignJSXElement {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub text: Option<String>,
    pub child_ids: Vec<JsString>,
}

fn content_between(tag: &str, children: &[Value], inline: bool) -> Result<Option<String>, String> {
    if children.is_empty() {
        return Ok(None);
    }
    let printed = emit::print::print_jsx(&jsx::element(
        tag,
        Value::Array(Vec::new()),
        Value::Array(children.to_vec()),
        0.0,
        Some(inline),
    )?)?;
    let start = tag.len() + 2;
    let end = printed
        .rfind(&format!("</{tag}>"))
        .ok_or_else(|| "Error: printed element has no closing tag".to_owned())?;
    if start > end {
        return Ok(None);
    }
    Ok(Some(printed[start..end].to_owned()))
}

/// `designJSXElement(nodeId, graph)`.
pub fn design_jsx_element(
    graph: &Graph,
    id: &JsString,
) -> Result<Option<DesignJSXElement>, String> {
    let Some(node) = graph.node(id) else {
        return Ok(None);
    };
    let Some(tag) = element_tag(kind(node)) else {
        return Ok(None);
    };
    let Some(printed) = scene_node_attributes(graph, id)? else {
        return Ok(None);
    };
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let own = own_element(graph, node, None, &profile)?;
    let has_content = kind(node) == "TEXT" || own.is_some();
    let attributes: Vec<(String, String)> = printed
        .into_iter()
        .filter(|attribute| !has_content || attribute.name != "text")
        .map(|attribute| (attribute.name, attribute.source))
        .collect();
    if kind(node) == "TEXT" {
        let (children, inline) = text_children(node, 0.0, &profile)?;
        let children: Vec<Value> = children.iter().map(syntax).collect::<Result<_, String>>()?;
        return Ok(Some(DesignJSXElement {
            tag: tag.to_owned(),
            attributes,
            text: content_between(tag, &children, inline)?,
            child_ids: Vec::new(),
        }));
    }
    if let Some(own) = &own {
        let children = if own.text.is_empty() {
            Vec::new()
        } else {
            vec![jsx::text(text_of(&own.text))]
        };
        return Ok(Some(DesignJSXElement {
            tag: tag.to_owned(),
            attributes,
            text: content_between(tag, &children, true)?,
            child_ids: Vec::new(),
        }));
    }
    let child_ids = graph
        .get_children(&id_of(node))
        .into_iter()
        .filter_map(|child| graph.node(&child))
        .filter(|child| element_tag(kind(child)).is_some())
        .map(|child| child.id.value().cloned().unwrap_or_default())
        .collect();
    Ok(Some(DesignJSXElement {
        tag: tag.to_owned(),
        attributes,
        text: None,
        child_ids,
    }))
}

/// `selectionToJSX(nodeIds, graph)`: the layers as JSX with the declarations they use before it.
///
/// The source spells a lone surrogate (`spell_units`); read it back with `read_spelled`.
///
/// # Errors
/// A reader's or printer's error, or a value JSX cannot write.
pub fn selection_to_jsx_with_layers(
    graph: &Graph,
    node_ids: &[JsString],
    declare: bool,
) -> Result<(String, Vec<Option<JsString>>), String> {
    write_selection(graph, node_ids, declare, None)
}

fn write_selection(
    graph: &Graph,
    node_ids: &[JsString],
    declare: bool,
    levels: Option<f64>,
) -> Result<(String, Vec<Option<JsString>>), String> {
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let scope_value = connector_export_scope(graph, node_ids, declare);
    let export = Export {
        graph,
        scope: Scope::read(&scope_value)?,
        variables: VariableExport::new(graph, node_ids, declare)?,
        profile,
        levels,
    };
    let none = RekaExport::default();
    let mut layer_ids: Vec<Option<JsString>> = Vec::new();
    let mut roots: Vec<String> = Vec::new();
    for id in node_ids {
        let Some(node) = graph.node(id) else { continue };
        let first = export
            .node_to_jsx(node, 0.0, &none, &mut layer_ids)?
            .into_iter()
            .next();
        let printed = match first {
            Some(syntax) => emit::print::print_jsx(&syntax)?,
            None => String::new(),
        };
        if !printed.is_empty() {
            roots.push(printed);
        }
    }
    let elements = roots.join("\n\n");
    // Variables first: a ref names a layer, and nothing in a variable's definition refers to one.
    let variables = export.variables.declarations(graph, &export.profile)?;
    let refs = match &export.scope {
        Some(scope) => scope
            .ref_names()?
            .into_iter()
            .filter(|name| ops::truthy(name))
            .map(|name| {
                Ok(format!(
                    "const {} = ref()",
                    String::from_utf16_lossy(&ops::to_js_string(name)?)
                ))
            })
            .collect::<Result<Vec<_>, String>>()?
            .join("\n"),
        None => String::new(),
    };
    let declarations = [variables, refs]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if declarations.is_empty() || elements.is_empty() {
        return Ok((elements, layer_ids));
    }
    // Statements end with `return` and the JSX; several roots return as siblings in a fragment.
    let returned = if roots.len() > 1 {
        format!("<>\n{elements}\n</>")
    } else {
        elements
    };
    Ok((format!("{declarations}\n\nreturn {returned}"), layer_ids))
}

/// `selectionToJSX(nodeIds, graph)`.
pub fn selection_to_jsx(graph: &Graph, node_ids: &[JsString]) -> Result<String, String> {
    Ok(selection_to_jsx_with_layers(graph, node_ids, true)?.0)
}

/// [`selection_to_jsx`] with at most `levels` levels of layers below each of `node_ids`.
///
/// # Errors
/// See [`selection_to_jsx`].
pub fn selection_to_jsx_to_depth(
    graph: &Graph,
    node_ids: &[JsString],
    levels: Option<f64>,
) -> Result<String, String> {
    Ok(write_selection(graph, node_ids, true, levels)?.0)
}

/// `sceneNodeToJSX(nodeId, graph)`.
///
/// # Errors
/// See [`selection_to_jsx`].
pub fn scene_node_to_jsx(graph: &Graph, id: &JsString) -> Result<String, String> {
    selection_to_jsx(graph, std::slice::from_ref(id))
}
