//! Connectors: the graph-taking reads of `connectors/` (slice S5) — which connectors an edit
//! touches (`layout.ts`), a connector's sublayers and line style (`sublayers.ts`). Routing and
//! `layoutConnector` live in the modules below.

mod elbow;
mod label;
mod layout;
mod pieces;
mod route;
mod sides;

pub use label::{CONNECTOR_LABEL_PADDING, LabelLayout, place_connector_label};
pub(crate) use layout::hits_connector_line_in;
pub use layout::{CONNECTOR_NAME, ConnectorRoute};
pub use pieces::{Piece, Pt, connector_network};
pub use route::{RouteControls, elbow_control_points, route_connector};
pub use sides::{RouteEnd, Side, connector_end_gap, connector_sides};

use super::{Graph, kind_of};
use crate::types::{ConnectorEndpoint, Field, JsString, SceneNode};

/// A connector's sublayers by id: line, label plate, label.
pub struct ConnectorSublayers {
    pub line: JsString,
    pub label_background: JsString,
    pub label: JsString,
}

/// `CONNECTOR_COLOR` (sublayers.ts:12) and `CONNECTOR_STROKE_WEIGHT`.
const CONNECTOR_GREY: f64 = 117.0 / 255.0;
const CONNECTOR_STROKE_WEIGHT: f64 = 4.0;

/// `connectorLineStyle(line)` (sublayers.ts:33): `[r, g, b, a]`, weight, dashed.
pub fn connector_line_style(line: &SceneNode) -> Result<([f64; 4], f64, bool), String> {
    let strokes = line
        .strokes
        .value()
        .ok_or("TypeError: Cannot read properties of undefined (reading 'at')")?;
    Ok(match strokes.first() {
        Some(stroke) => {
            let c = &stroke.color;
            let dashed = stroke.dash_pattern.value().is_some_and(|d| !d.is_empty());
            ([c.r, c.g, c.b, c.a], stroke.weight, dashed)
        }
        None => (
            [CONNECTOR_GREY, CONNECTOR_GREY, CONNECTOR_GREY, 1.0],
            CONNECTOR_STROKE_WEIGHT,
            false,
        ),
    })
}

fn end_id(end: &Field<Option<ConnectorEndpoint>>) -> Option<&JsString> {
    end.value()
        .and_then(Option::as_ref)
        .and_then(|e| e.node_id.as_ref())
        .filter(|id| !id.0.is_empty())
}

impl Graph {
    /// `withinAny(graph, id, ids)` (layout.ts:237).
    fn within_any(&self, id: &JsString, ids: &[JsString]) -> bool {
        matches!(
            self.closest(id, &mut |_, node| Ok(node
                .id
                .value()
                .is_some_and(|i| ids.contains(i)))),
            Ok(Some(_))
        )
    }

    /// `connectorsIn(graph)` (layout.ts:242).
    fn connectors_in(&self) -> impl Iterator<Item = &SceneNode> {
        self.connector_ids
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .filter(|node| kind_of(node) == "CONNECTOR")
    }

    /// `attachedConnectors(graph, ids)` (layout.ts:254): their ids.
    pub fn attached_connectors(&self, ids: &[JsString]) -> Vec<JsString> {
        let own = |n: &SceneNode| n.id.value().cloned().unwrap_or_default();
        self.connectors_in()
            .filter(|node| !self.within_any(&own(node), ids))
            .filter(|node| {
                [end_id(&node.connector_start), end_id(&node.connector_end)]
                    .into_iter()
                    .flatten()
                    .any(|id| self.within_any(id, ids))
            })
            .map(own)
            .collect()
    }

    /// `connectorsAffectedBy(graph, ids)` (layout.ts:269): their ids.
    pub fn connectors_affected_by(&self, ids: &[JsString]) -> Vec<JsString> {
        if ids.is_empty() {
            return Vec::new();
        }
        self.connectors_in()
            .filter(|node| {
                let watched = [
                    node.id.value().filter(|id| !id.0.is_empty()),
                    end_id(&node.connector_start),
                    end_id(&node.connector_end),
                ];
                watched
                    .into_iter()
                    .flatten()
                    .any(|id| self.within_any(id, ids))
                    || node
                        .child_ids
                        .value()
                        .is_some_and(|c| c.iter().any(|id| ids.contains(id)))
            })
            .map(|n| n.id.value().cloned().unwrap_or_default())
            .collect()
    }

    /// `connectorSublayers(graph, connector)` (sublayers.ts:89).
    pub fn connector_sublayers(&self, connector: &SceneNode) -> Option<ConnectorSublayers> {
        let id = connector.id.value()?;
        let children: Vec<&SceneNode> = self
            .get_children(id)
            .iter()
            .filter_map(|c| self.nodes.get(c))
            .collect();
        let [line, background, label] = children.as_slice() else {
            return None;
        };
        if kind_of(line) != "VECTOR" || kind_of(label) != "TEXT" {
            return None;
        }
        let id = |n: &SceneNode| n.id.value().cloned().unwrap_or_default();
        Some(ConnectorSublayers {
            line: id(line),
            label_background: id(background),
            label: id(label),
        })
    }

    /// `labelledConnector(graph, node)` (sublayers.ts:199): the connector's id.
    pub fn labelled_connector(&self, node: &SceneNode) -> Option<JsString> {
        if kind_of(node) != "TEXT" {
            return None;
        }
        let parent = node
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .filter(|p| !p.0.is_empty())?;
        let owner = self.nodes.get(parent)?;
        if kind_of(owner) != "CONNECTOR" {
            return None;
        }
        let label = self.connector_sublayers(owner)?.label;
        (node.id.value() == Some(&label)).then(|| owner.id.value().cloned().unwrap_or_default())
    }
}
