//! `ConnectorNode`'s members of a layer proxy (`figma-api/accessors/connector.ts`) and the `text`
//! of a generated frame (`accessors/sticky.ts`): the ends, line type and caps, each edit routing
//! the connector again.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use super::value::{self, V, obj, s, units};
use super::{error, unported};
use crate::{Editor, R, kind};

/// The members this file answers for.
pub(super) fn handles(prop: &str) -> bool {
    matches!(
        prop,
        "connectorStart"
            | "connectorEnd"
            | "connectorStartStrokeCap"
            | "connectorEndStrokeCap"
            | "connectorLineType"
            | "textBackground"
            | "text"
    )
}

/// Magnets Figma's plugin API takes with an `endpointNodeId`.
const PLUGIN_MAGNETS: [&str; 7] = ["NONE", "AUTO", "TOP", "LEFT", "BOTTOM", "RIGHT", "CENTER"];
const CONNECTOR_CAPS: [&str; 6] = [
    "NONE",
    "ARROW_EQUILATERAL",
    "ARROW_LINES",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
];
const CONNECTOR_LINE_TYPES: [&str; 3] = ["ELBOWED", "STRAIGHT", "CURVED"];
const ENTITY_RELATIONSHIP_CAPS: [&str; 6] = [
    "ERD_ZERO_OR_ONE",
    "ERD_EXACTLY_ONE",
    "ERD_ZERO_OR_MORE",
    "ERD_ONE_OR_MORE",
    "ERD_ONE",
    "ERD_MANY",
];

fn quoted_list(items: &[&str]) -> String {
    items
        .iter()
        .map(|item| format!("'{item}'"))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A string as `${value}` writes it in a message.
fn shown(value: &V) -> String {
    value.js_string()
}

fn is_text(value: &V, wanted: &str) -> bool {
    matches!(value, V::Str(t) if *t == units(wanted))
}

impl Editor {
    /// `connector(target, internals)`: the layer when it is a connector.
    fn connector(&mut self, g: &mut Graph, id: &JsString) -> R<Option<SceneNode>> {
        let node = self.raw(g, id)?;
        Ok((kind(&node) == "CONNECTOR").then_some(node))
    }

    /// `editConnector`: the edit, then the connector routed again.
    fn edit_connector(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        changes: Vec<(Vec<u16>, V)>,
    ) -> R<()> {
        Self::edit_node(g, id, changes)?;
        if g.node(id).is_some_and(|n| kind(n) == "CONNECTOR") {
            g.layout_connector(id, false, false)?;
        }
        Ok(())
    }

    pub(super) fn connector_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        match prop {
            "connectorStart" | "connectorEnd" => {
                let Some(node) = self.connector(g, id)? else {
                    return Ok(V::Undef);
                };
                let endpoint = value::node_field(&node, prop);
                if matches!(endpoint, V::Null | V::Undef) {
                    return Ok(V::Undef);
                }
                let position = endpoint.get("position");
                let position = obj(vec![("x", position.get("x")), ("y", position.get("y"))]);
                let node_id = endpoint.get("nodeId");
                if matches!(node_id, V::Null | V::Undef) {
                    let page = g.page_of(id).map_or_else(Vec::new, |page| page.0);
                    return Ok(obj(vec![
                        ("endpointNodeId", V::Str(page)),
                        ("position", position),
                    ]));
                }
                let magnet = endpoint.get("magnet");
                if is_text(&magnet, "NONE") {
                    return Ok(obj(vec![
                        ("endpointNodeId", node_id),
                        ("position", position),
                    ]));
                }
                let magnet = if is_text(&magnet, "ABSOLUTE") {
                    s("EDGE")
                } else {
                    magnet
                };
                Ok(obj(vec![("endpointNodeId", node_id), ("magnet", magnet)]))
            }
            "connectorStartStrokeCap" | "connectorEndStrokeCap" => {
                let Some(node) = self.connector(g, id)? else {
                    return Ok(V::Undef);
                };
                let field = if prop == "connectorStartStrokeCap" {
                    "connectorStartCap"
                } else {
                    "connectorEndCap"
                };
                Ok(value::node_field(&node, field))
            }
            "connectorLineType" => Ok(match self.connector(g, id)? {
                Some(node) => value::node_field(&node, "connectorLineType"),
                None => V::Undef,
            }),
            "textBackground" => {
                let Some(node) = self.connector(g, id)? else {
                    return Ok(V::Undef);
                };
                match g.connector_sublayers(&node) {
                    Some(layers) => self.wrap_node(g, &layers.label_background),
                    None => Ok(V::Undef),
                }
            }
            // `text`: the text a generated frame edits in place.
            _ => {
                let node = self.raw(g, id)?;
                match kind(&node) {
                    "CONNECTOR" => match g.connector_sublayers(&node) {
                        Some(layers) => self.wrap_node(g, &layers.label),
                        None => Ok(V::Undef),
                    },
                    "STICKY" | "SHAPE_WITH_TEXT" => Err(unported("the text of a generated frame")),
                    _ => Ok(V::Undef),
                }
            }
        }
    }

    pub(super) fn connector_set(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        prop: &str,
        input: V,
    ) -> R<()> {
        match prop {
            "connectorStart" | "connectorEnd" => {
                if self.connector(g, id)?.is_none() {
                    return Ok(());
                }
                let endpoint = self.scene_endpoint(g, id, prop, &input)?;
                self.edit_connector(g, id, vec![(units(prop), endpoint)])
            }
            "connectorStartStrokeCap" | "connectorEndStrokeCap" => {
                if self.connector(g, id)?.is_none() {
                    return Ok(());
                }
                let text = shown(&input);
                if ENTITY_RELATIONSHIP_CAPS.contains(&text.as_str()) {
                    return Err(error(format!("in set_{prop}: {text} is not supported")));
                }
                if !CONNECTOR_CAPS.contains(&text.as_str()) || !matches!(input, V::Str(_)) {
                    return Err(error(format!(
                        "in set_{prop}: Property \"{prop}\" failed validation: Invalid enum value. Expected {}, received '{text}'",
                        quoted_list(&CONNECTOR_CAPS)
                    )));
                }
                let field = if prop == "connectorStartStrokeCap" {
                    "connectorStartCap"
                } else {
                    "connectorEndCap"
                };
                self.edit_connector(g, id, vec![(units(field), input)])
            }
            "connectorLineType" => {
                let Some(node) = self.connector(g, id)? else {
                    return Ok(());
                };
                let text = shown(&input);
                if !CONNECTOR_LINE_TYPES.contains(&text.as_str()) || !matches!(input, V::Str(_)) {
                    return Err(error(format!(
                        "in set_connectorLineType: Property \"connectorLineType\" failed validation: Invalid enum value. Expected {}, received '{text}'",
                        quoted_list(&CONNECTOR_LINE_TYPES)
                    )));
                }
                let mut changes = vec![(units("connectorLineType"), input.clone())];
                if is_text(&input, "STRAIGHT") {
                    for end in ["connectorStart", "connectorEnd"] {
                        changes.push((units(end), straight_end(value::node_field(&node, end))));
                    }
                }
                self.edit_connector(g, id, changes)
            }
            // `textBackground` has only a getter; `text` too.
            _ => Err(super::type_error(format!(
                "Cannot set property {prop} of [object Object] which has only a getter"
            ))),
        }
    }

    /// `sceneEndpoint(target, internals, end, value)`: an end a script sets.
    fn scene_endpoint(&mut self, g: &mut Graph, id: &JsString, end: &str, given: &V) -> R<V> {
        let setter = format!("in set_{end}");
        let node = self.raw(g, id)?;
        // Destructuring `value`: a missing or non-object value throws as JavaScript does.
        if matches!(given, V::Undef | V::Null) {
            return Err(super::type_error(format!(
                "Cannot destructure property 'endpointNodeId' of 'value' as it is {}.",
                shown(given)
            )));
        }
        let endpoint_node_id = given.get("endpointNodeId");
        let magnet = given.get("magnet");
        let position = given.get("position");
        let page = g.page_of(id);
        let page_text = page.as_ref().map(|p| V::Str(p.0.clone()));
        let on_page = matches!(endpoint_node_id, V::Undef)
            || page_text
                .as_ref()
                .is_some_and(|p| p.same(&endpoint_node_id));
        let has_position = position.truthy();
        if on_page {
            if !has_position {
                return Err(error(format!("{setter}: Invalid endpoint")));
            }
            return Ok(free_endpoint(&position.get("x"), &position.get("y")));
        }
        let bound = match &endpoint_node_id {
            V::Str(text) => g.node(&JsString(text.clone())).cloned(),
            _ => None,
        };
        let bound = bound.filter(|b| {
            let bound_id = b.id.value().cloned().unwrap_or_default();
            bound_id != *id && g.page_of(&bound_id) == page
        });
        let Some(bound) = bound else {
            return Err(error(format!("{setter}: Invalid endpointNodeId")));
        };
        let bound_id = V::Str(bound.id.value().cloned().unwrap_or_default().0);
        if has_position {
            return Ok(obj(vec![
                ("nodeId", bound_id),
                ("magnet", s("NONE")),
                (
                    "position",
                    obj(vec![("x", position.get("x")), ("y", position.get("y"))]),
                ),
            ]));
        }
        let magnet_text = shown(&magnet);
        if !matches!(magnet, V::Str(_)) || !PLUGIN_MAGNETS.contains(&magnet_text.as_str()) {
            return Err(error(format!("{setter}: Invalid magnet")));
        }
        if is_text(&value::node_field(&node, "connectorLineType"), "STRAIGHT")
            && magnet_text != "CENTER"
            && magnet_text != "NONE"
        {
            return Err(error(format!(
                "{setter}: Straight connector endpoints may only use the CENTER or NONE magnets."
            )));
        }
        Ok(obj(vec![
            ("nodeId", bound_id),
            ("magnet", magnet),
            (
                "position",
                obj(vec![("x", V::Num(0.0)), ("y", V::Num(0.0))]),
            ),
        ]))
    }
}

/// `freeEndpoint(x, y)`.
fn free_endpoint(x: &V, y: &V) -> V {
    obj(vec![
        ("nodeId", V::Null),
        ("magnet", s("NONE")),
        ("position", obj(vec![("x", x.clone()), ("y", y.clone())])),
    ])
}

/// `straightEnd(endpoint)`: a connector made straight attaches by its layers' centres.
fn straight_end(endpoint: V) -> V {
    if matches!(endpoint, V::Null | V::Undef) {
        return endpoint;
    }
    let node_id = endpoint.get("nodeId");
    if !node_id.truthy() || is_text(&endpoint.get("magnet"), "NONE") {
        return endpoint;
    }
    obj(vec![
        ("nodeId", node_id),
        ("magnet", s("CENTER")),
        ("position", endpoint.get("position")),
    ])
}
