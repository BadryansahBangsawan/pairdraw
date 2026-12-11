//! `connectors.ts`: the graph readers of connector export and rendering.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::CONNECTOR_NAME;
use scene_graph::types::{ConnectorEndpoint, Field, JsString, SceneNode, Vector};

use crate::values::{hex, n, object, prop, s};

/// `CONNECTOR_STROKE_WEIGHT`.
const CONNECTOR_STROKE_WEIGHT: f64 = 4.0;

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

/// `isGeneratedFrame(node)`.
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

/// `connectorLabel(graph, node)`: the label a connector writes as its children.
#[must_use]
pub fn connector_label(graph: &Graph, node: &SceneNode) -> JsValue {
    let label = graph
        .connector_sublayers(node)
        .and_then(|parts| graph.node(&parts.label))
        .and_then(|label| label.text.value().cloned())
        .unwrap_or_default();
    JsValue::String(label.0)
}

/// `connectorBindingTarget(graph, connector, field)`: the layer a variable binding goes on.
#[must_use]
pub fn connector_binding_target(graph: &Graph, connector: &SceneNode, field: &[u16]) -> JsString {
    let starts = |prefix: &str| field.starts_with(&prefix.encode_utf16().collect::<Vec<u16>>());
    let on_line =
        starts("strokes/") || field == "strokeWeight".encode_utf16().collect::<Vec<u16>>();
    if on_line
        && let Some(parts) = graph.connector_sublayers(connector)
        && !parts.line.0.is_empty()
    {
        return parts.line;
    }
    id_of(connector)
}

/// `layersUnder(graph, rootIds)`: the layers JSX writes under `rootIds`, each before its
/// descendants; a generated frame's sublayers are not among them.
#[must_use]
pub fn layers_under<'g>(graph: &'g Graph, root_ids: &[JsString]) -> Vec<&'g SceneNode> {
    fn visit<'g>(graph: &'g Graph, id: &JsString, layers: &mut Vec<&'g SceneNode>) {
        let Some(node) = graph.node(id) else {
            return;
        };
        layers.push(node);
        if !is_generated_frame(node) {
            for child in node.child_ids.value().map_or(&[][..], Vec::as_slice) {
                visit(graph, child, layers);
            }
        }
    }
    let mut layers = Vec::new();
    for id in root_ids {
        visit(graph, id, &mut layers);
    }
    layers
}

/// `refName(layerName, taken)`: `card1` for a layer named "Card".
fn ref_name(layer_name: &JsString, taken: &mut Vec<Vec<u16>>) -> Vec<u16> {
    let camel = es_toolkit::camel_case(&layer_name.0);
    let base = if crate::export::variables::is_handle(&camel) {
        camel
    } else {
        "layer".encode_utf16().collect()
    };
    let mut count = 1;
    loop {
        let mut name = base.clone();
        name.extend(count.to_string().encode_utf16());
        if !taken.contains(&name) {
            taken.push(name.clone());
            return name;
        }
        count += 1;
    }
}

/// `connectorExportScope(graph, rootIds, declare)`: `{roots: Set, refs: Map}` as the parity codec
/// writes it.
#[must_use]
pub fn connector_export_scope(graph: &Graph, root_ids: &[JsString], declare: bool) -> JsValue {
    let mut roots: Vec<JsValue> = Vec::new();
    for id in root_ids {
        let value = JsValue::String(id.0.clone());
        if !roots.contains(&value) {
            roots.push(value);
        }
    }
    let layers = layers_under(graph, root_ids);
    let connectors: Vec<&SceneNode> = layers
        .iter()
        .copied()
        .filter(|layer| kind(layer) == "CONNECTOR")
        .collect();
    let mut refs: Vec<(JsValue, JsValue)> = Vec::new();
    if !connectors.is_empty() {
        let mut joined: Vec<JsString> = Vec::new();
        for connector in &connectors {
            for end in [&connector.connector_start, &connector.connector_end] {
                if let Some(Some(end)) = end.value()
                    && let Some(id) = &end.node_id
                {
                    joined.push(id.clone());
                }
            }
        }
        let mut named: Vec<(JsString, usize)> = Vec::new();
        for layer in layers.iter().filter(|layer| kind(layer) != "CONNECTOR") {
            let name = layer.name.value().cloned().unwrap_or_default();
            match named.iter_mut().find(|(known, _)| *known == name) {
                Some((_, count)) => *count += 1,
                None => named.push((name, 1)),
            }
        }
        let mut taken: Vec<Vec<u16>> = Vec::new();
        for layer in &layers {
            let id = id_of(layer);
            let name = layer.name.value().cloned().unwrap_or_default();
            // `named[name]` on a plain object: a name `Object.prototype` has is never below 2.
            let prototype_key = name
                .to_rust()
                .is_some_and(|text| js_object::is_object_prototype_key(&text));
            let count = named
                .iter()
                .find(|(known, _)| *known == name)
                .map_or(0, |(_, count)| *count);
            if !joined.contains(&id) || (!prototype_key && count < 2) {
                continue;
            }
            let written = if declare {
                JsValue::String(ref_name(&name, &mut taken))
            } else {
                JsValue::Null
            };
            refs.push((JsValue::String(id.0.clone()), written));
        }
    }
    let mut scope = js_value::JsObject::new();
    scope.insert("roots", JsValue::Set(roots));
    scope.insert("refs", JsValue::Map(refs));
    JsValue::Object(scope)
}

/// A `ConnectorExportScope`: the roots, and the `ref()` name each joined layer has. A member that
/// is not a `Set` or `Map` fails where the export reads it, as the TS call does.
pub struct Scope {
    roots: Result<Vec<JsValue>, String>,
    refs: Result<Vec<(JsValue, JsValue)>, String>,
}

impl Scope {
    /// Reads `{roots: Set, refs: Map}`; `None` for a value `!scope` holds for.
    ///
    /// # Errors
    /// A property read of the value fails.
    pub fn read(value: &JsValue) -> Result<Option<Self>, String> {
        let falsy = match value {
            JsValue::Undefined | JsValue::Null | JsValue::Bool(false) => true,
            JsValue::Number(x) => *x == 0.0 || x.is_nan(),
            JsValue::String(units) => units.is_empty(),
            _ => false,
        };
        if falsy {
            return Ok(None);
        }
        let member = |name: &str, method: &str| match ops::get(value, name) {
            Ok(JsValue::Undefined) => Err(format!(
                "TypeError: Cannot read properties of undefined (reading '{method}')"
            )),
            other => other,
        };
        Ok(Some(Self {
            roots: match member("roots", "has") {
                Ok(JsValue::Set(items)) => Ok(items),
                Ok(_) => Err("TypeError: scope.roots.has is not a function".to_owned()),
                Err(message) => Err(message),
            },
            refs: match member("refs", "get") {
                Ok(JsValue::Map(entries)) => Ok(entries),
                Ok(_) => Err("TypeError: scope.refs.get is not a function".to_owned()),
                Err(message) => Err(message),
            },
        }))
    }

    pub(crate) fn ref_of(&self, id: &JsString) -> Result<Option<&JsValue>, String> {
        let wanted = JsValue::String(id.0.clone());
        let refs = self.refs.as_ref().map_err(Clone::clone)?;
        Ok(refs.iter().find(|(key, _)| *key == wanted).map(|(_, v)| v))
    }

    /// The `ref()` names, in the map's order.
    pub(crate) fn ref_names(&self) -> Result<Vec<&JsValue>, String> {
        let refs = self.refs.as_ref().map_err(Clone::clone)?;
        Ok(refs.iter().map(|(_, name)| name).collect())
    }

    fn has_root(&self, id: &JsString) -> Result<bool, String> {
        let roots = self.roots.as_ref().map_err(Clone::clone)?;
        Ok(roots.contains(&JsValue::String(id.0.clone())))
    }
}

/// How a connector end is written.
enum EndTarget<'g> {
    Layer {
        layer: &'g SceneNode,
        reference: Option<JsValue>,
    },
    Point(Vector),
}

fn end_target<'g>(
    graph: &'g Graph,
    endpoint: &ConnectorEndpoint,
    drawn: Option<Vector>,
    scope: Option<&Scope>,
) -> Result<EndTarget<'g>, String> {
    let layer = endpoint
        .node_id
        .as_ref()
        .filter(|id| !id.0.is_empty())
        .and_then(|id| graph.node(id));
    let Some(layer) = layer else {
        return Ok(EndTarget::Point(endpoint.position.clone()));
    };
    let exported = match scope {
        None => true,
        Some(scope) => graph
            .closest(&id_of(layer), &mut |_, ancestor| {
                scope.has_root(&id_of(ancestor))
            })?
            .is_some(),
    };
    let reference = match scope {
        Some(scope) => scope.ref_of(&id_of(layer))?,
        None => None,
    };
    if exported && reference != Some(&JsValue::Null) {
        return Ok(EndTarget::Layer {
            layer,
            reference: reference.cloned(),
        });
    }
    Ok(EndTarget::Point(
        drawn.unwrap_or_else(|| endpoint.position.clone()),
    ))
}

/// `connectorRouteEnds(graph, node)`: where the line starts and ends in the parent's axes.
fn route_ends(graph: &Graph, node: &SceneNode) -> Option<(Vector, Vector)> {
    let parts = graph.connector_sublayers(node)?;
    let line = graph.node(&parts.line)?;
    let vertices = match &line.vector_network {
        Field::Value(Some(network)) => &network.vertices,
        _ => return None,
    };
    let (first, last) = (vertices.first()?, vertices.last()?);
    let num = |f: &Field<f64>| f.value().copied().unwrap_or(f64::NAN);
    let at = |x: f64, y: f64| Vector {
        x: num(&node.x) + num(&line.x) + x,
        y: num(&node.y) + num(&line.y) + y,
    };
    Some((at(first.x, first.y), at(last.x, last.y)))
}

fn point(v: &Vector) -> JsValue {
    object([("x", n(v.x)), ("y", n(v.y))])
}

fn lower(text: &str) -> JsValue {
    s(&text.to_lowercase())
}

/// `connectorProps(graph, node, scope)`: the props `<Connector>` writes.
///
/// # Errors
/// The color helper's error.
pub fn connector_props(
    graph: &Graph,
    node: &SceneNode,
    scope: Option<&Scope>,
) -> Result<Vec<JsValue>, String> {
    let drawn = route_ends(graph, node);
    let target = |endpoint: &Field<Option<ConnectorEndpoint>>, at: Option<Vector>| match endpoint
        .value()
        .and_then(Option::as_ref)
    {
        Some(endpoint) => end_target(graph, endpoint, at, scope).map(Some),
        None => Ok(None),
    };
    let start = target(&node.connector_start, drawn.as_ref().map(|d| d.0.clone()))?;
    let end = target(&node.connector_end, drawn.as_ref().map(|d| d.1.clone()))?;
    let value = |written: &Option<EndTarget>| match written {
        None => JsValue::Null,
        Some(EndTarget::Point(p)) => point(p),
        Some(EndTarget::Layer { layer, reference }) => match reference {
            Some(JsValue::String(name)) if !name.is_empty() => {
                object([("$ref", JsValue::String(name.clone()))])
            }
            _ => JsValue::String(layer.name.value().cloned().unwrap_or_default().0),
        },
    };
    let side = |endpoint: &Field<Option<ConnectorEndpoint>>, written: &Option<EndTarget>| {
        let (Some(Some(endpoint)), Some(EndTarget::Layer { .. })) = (endpoint.value(), written)
        else {
            return JsValue::Undefined;
        };
        match endpoint.magnet.as_str() {
            magnet @ ("TOP" | "RIGHT" | "BOTTOM" | "LEFT") => lower(magnet),
            _ => JsValue::Undefined,
        }
    };
    let name = node.name.value().cloned().unwrap_or_default();
    let cap = |field: &Field<scene_graph::types::StrokeCap>, default: &str| match field.value() {
        Some(cap) if cap.as_str() != default => lower(cap.as_str()),
        Some(_) => JsValue::Undefined,
        None => JsValue::Undefined,
    };
    let mut props = vec![
        prop(
            "name",
            if name == *CONNECTOR_NAME {
                JsValue::Undefined
            } else {
                JsValue::String(name.0)
            },
        ),
        prop("from", value(&start)),
        prop("to", value(&end)),
        prop("fromSide", side(&node.connector_start, &start)),
        prop("toSide", side(&node.connector_end, &end)),
        prop(
            "line",
            match node.connector_line_type.value() {
                Some(line) if line.as_str() != "ELBOWED" => lower(line.as_str()),
                _ => JsValue::Undefined,
            },
        ),
        prop("startCap", cap(&node.connector_start_cap, "NONE")),
        prop("endCap", cap(&node.connector_end_cap, "ARROW_LINES")),
    ];
    let line = graph
        .connector_sublayers(node)
        .and_then(|parts| graph.node(&parts.line));
    let stroke = line
        .and_then(|line| line.strokes.value())
        .and_then(|strokes| strokes.first());
    if let Some(stroke) = stroke {
        let grey = scene_graph::types::Color {
            r: 117.0 / 255.0,
            g: 117.0 / 255.0,
            b: 117.0 / 255.0,
            a: 1.0,
        };
        let stroke_hex = hex(&stroke.color)?;
        if stroke_hex != hex(&grey)? {
            props.push(prop("stroke", s(&stroke_hex)));
        }
        if stroke.weight != CONNECTOR_STROKE_WEIGHT {
            props.push(prop("strokeWidth", n(stroke.weight)));
        }
    }
    if let Some(dashes) = line
        .and_then(|line| line.dash_pattern.value())
        .filter(|dashes| !dashes.is_empty())
    {
        props.push(prop(
            "dashPattern",
            JsValue::Array(dashes.iter().map(|d| n(*d)).collect()),
        ));
    }
    if let Some(opacity) = node.opacity.value().filter(|o| **o < 1.0) {
        props.push(prop(
            "opacity",
            n(crate::values::js_round(opacity * 100.0) / 100.0),
        ));
    }
    if node.visible.value() != Some(&true) {
        props.push(prop("visible", JsValue::Bool(false)));
    }
    Ok(props
        .into_iter()
        .filter(|p| matches!(p, JsValue::Array(pair) if !matches!(pair.get(1), Some(JsValue::Undefined | JsValue::Null))))
        .collect())
}
