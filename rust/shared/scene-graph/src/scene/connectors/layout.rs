//! `connectors/layout.ts`, `create.ts` and `hit.ts`: routing a connector from its graph, laying
//! out its line and label, making one, and picking it by its line.

use ferrigura_jsmath::node::hypot;

use super::label::{CONNECTOR_LABEL_PADDING, place_connector_label};
use super::pieces::{Piece, Pt, connector_network, is_straight, pieces_bounds, point_at, v};
use super::route::{RouteControls, elbow_control_points, route_connector};
use super::sides::{RouteEnd, Side, connector_sides};
use crate::matrix::{IDENTITY, invert, map_point, multiply};
use indexmap::IndexMap;

use crate::scene::coordinate::{Bounds, js_max, js_min, world_matrix_in};
use crate::scene::geometry::compute_bounds;
use crate::scene::{Graph, GraphResult, fields, kind_of};
use crate::types::{
    ConnectorControlPoint, ConnectorEndpoint, ConnectorLineType, ConnectorMagnet, Field, JsString,
    NodeField, NodePatch, SceneNode, Slot, StrokeCap, decode_node_patch, encode_node_patch,
};

const CONNECTOR_HIT_SLOP: f64 = 4.0;
const CURVE_SAMPLES: u32 = 24;
/// `CONNECTOR_NAME` (create.ts:25).
pub const CONNECTOR_NAME: &str = "Connector line";

fn n(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn no_map() -> String {
    "TypeError: Cannot read properties of undefined (reading 'map')".into()
}

/// A connector's route (`ConnectorRoute`).
pub struct ConnectorRoute {
    pub start: RouteEnd,
    pub end: RouteEnd,
    pub sides: (Side, Side),
    pub pieces: Vec<Piece>,
    pub controls: RouteControls,
}

fn shift_controls(
    points: &[ConnectorControlPoint],
    curve: &RouteControls,
    by: Pt,
) -> RouteControls {
    let shifted = |p: Pt| v(p.x + by.x, p.y + by.y);
    RouteControls {
        points: points
            .iter()
            .map(|p| ConnectorControlPoint {
                position: shifted(Pt::of(&p.position)).vector(),
                direction: p.direction,
            })
            .collect(),
        curve: curve.curve.map(|(a, b)| (shifted(a), shifted(b))),
        curve_undefined: curve.curve_undefined,
    }
}

/// The stroke weight a line is drawn at: its first stroke's, else its own.
fn line_weight(line: &SceneNode) -> GraphResult<f64> {
    let strokes = line
        .strokes
        .value()
        .ok_or("TypeError: Cannot read properties of undefined (reading '0')")?;
    Ok(strokes
        .first()
        .map_or_else(|| n(&line.stroke_weight), |s| s.weight))
}

/// One field as canonical text, `-0` read as `0`, for `isEqual`.
fn same_field(a: &NodeField, b: &NodeField) -> bool {
    let text = |f: &NodeField| {
        encode_node_patch(&NodePatch(vec![f.clone()])).replace("{\"$num\":\"-0\"}", "0")
    };
    text(a) == text(b)
}

/// `changesFor(node, changes)` (layout.ts:62).
fn changes_for(node: &SceneNode, changes: NodePatch) -> Option<NodePatch> {
    let differing: Vec<NodeField> = changes
        .0
        .into_iter()
        .filter(|change| {
            let name = change.name();
            let current = fields::get(node, name).or_else(|| fields::undefined_field(name));
            !current.is_some_and(|c| same_field(&c, change))
        })
        .collect();
    (!differing.is_empty()).then_some(NodePatch(differing))
}

impl Graph {
    fn route_end(
        &self,
        connector: &SceneNode,
        endpoint: &ConnectorEndpoint,
        cap: Option<StrokeCap>,
        fallback: Option<Pt>,
    ) -> Option<RouteEnd> {
        let parent = match &connector.parent_id {
            Field::Value(Some(p)) if !p.0.is_empty() => p,
            _ => return None,
        };
        let bound = endpoint.node_id.as_ref().filter(|id| !id.0.is_empty());
        let Some(node) = bound.and_then(|id| self.nodes.get(id)) else {
            if bound.is_some() && fallback.is_none() {
                return None;
            }
            let point = match (bound, fallback) {
                (Some(_), Some(f)) => f,
                _ => Pt::of(&endpoint.position),
            };
            return Some(RouteEnd {
                r#box: None,
                point,
                magnet: ConnectorMagnet::None,
                cap,
                outline: 0.0,
            });
        };
        let straight = connector.connector_line_type.value() == Some(&ConnectorLineType::Straight);
        let centred = endpoint.magnet == ConnectorMagnet::Center && !straight;
        if matches!(
            endpoint.magnet,
            ConnectorMagnet::None | ConnectorMagnet::Absolute
        ) || centred
        {
            let to_parent = invert(&self.parent_world_matrix_of(Some(parent))).unwrap_or(IDENTITY);
            let local = if centred {
                v(n(&node.width) / 2.0, n(&node.height) / 2.0)
            } else {
                Pt::of(&endpoint.position)
            };
            let (x, y) = map_point(
                &multiply(&to_parent, &self.world_matrix_of(node)),
                local.x,
                local.y,
            );
            return Some(RouteEnd {
                r#box: None,
                point: v(x, y),
                magnet: endpoint.magnet,
                cap,
                outline: 0.0,
            });
        }
        let stroked = node.strokes.value().is_some_and(|s| !s.is_empty());
        Some(RouteEnd {
            r#box: Some(self.axis_aligned_bounds_in_parent(&[node], parent)),
            point: v(0.0, 0.0),
            magnet: endpoint.magnet,
            cap,
            outline: if kind_of(node) == "SHAPE_WITH_TEXT" && stroked {
                n(&node.stroke_weight) / 2.0
            } else {
                0.0
            },
        })
    }

    /// `connectorRouteEnds(graph, connector)` (sublayers.ts:166).
    pub fn connector_route_ends(&self, connector: &SceneNode) -> Option<(Pt, Pt)> {
        let parts = self.connector_sublayers(connector)?;
        let line = self.nodes.get(&parts.line)?;
        let vertices = match &line.vector_network {
            Field::Value(Some(network)) => &network.vertices,
            _ => return None,
        };
        let (first, last) = (vertices.first()?, vertices.last()?);
        let at = |x: f64, y: f64| {
            v(
                n(&connector.x) + n(&line.x) + x,
                n(&connector.y) + n(&line.y) + y,
            )
        };
        Some((at(first.x, first.y), at(last.x, last.y)))
    }

    /// `connectorRoute(graph, connector)` (layout.ts:113).
    pub fn connector_route(&self, connector: &SceneNode) -> GraphResult<Option<ConnectorRoute>> {
        let Some(parts) = self.connector_sublayers(connector) else {
            return Ok(None);
        };
        let (Field::Value(Some(start_point)), Field::Value(Some(end_point))) =
            (&connector.connector_start, &connector.connector_end)
        else {
            return Ok(None);
        };
        let drawn = self.connector_route_ends(connector);
        let start = self.route_end(
            connector,
            start_point,
            connector.connector_start_cap.value().copied(),
            drawn.map(|d| d.0),
        );
        let end = self.route_end(
            connector,
            end_point,
            connector.connector_end_cap.value().copied(),
            drawn.map(|d| d.1),
        );
        let (Some(start), Some(end)) = (start, end) else {
            return Ok(None);
        };
        let Some(line) = self.nodes.get(&parts.line) else {
            return Ok(None);
        };
        let weight = line_weight(line)?;
        let points = connector
            .connector_control_points
            .value()
            .ok_or_else(no_map)?;
        let curve = RouteControls {
            points: Vec::new(),
            curve: connector
                .connector_curve_handles
                .value()
                .and_then(Option::as_ref)
                .map(|(a, b)| (Pt::of(a), Pt::of(b))),
            curve_undefined: connector.connector_curve_handles.value().is_none(),
        };
        let controls = shift_controls(points, &curve, v(n(&connector.x), n(&connector.y)));
        let line_type = connector.connector_line_type.value().copied();
        let pieces = route_connector(line_type, &start, &end, weight, &controls)?;
        Ok(Some(ConnectorRoute {
            sides: connector_sides(&start, &end),
            start,
            end,
            pieces,
            controls,
        }))
    }

    /// `layoutConnector(graph, connector, update, { keepBox, capture })` (layout.ts:200), with
    /// `update` writing through `updateNode`.
    pub fn layout_connector(
        &mut self,
        connector_id: &JsString,
        keep_box: bool,
        capture: bool,
    ) -> GraphResult<bool> {
        let Some(writes) = self.connector_writes(connector_id, keep_box, capture)? else {
            return Ok(false);
        };
        self.with_layout_mutations(|g| {
            let mut moved = false;
            for (id, changes) in writes {
                let Some(node) = g.nodes.get(&id) else {
                    continue;
                };
                let Some(differing) = changes_for(node, changes) else {
                    continue;
                };
                g.update_node(&id, differing)?;
                moved = true;
            }
            Ok(moved)
        })
    }

    /// The writes `layoutConnector` makes, `routeWrites` (layout.ts:142) included; `None` when
    /// the connector cannot be routed.
    fn connector_writes(
        &self,
        connector_id: &JsString,
        keep_box: bool,
        capture: bool,
    ) -> GraphResult<Option<Vec<(JsString, NodePatch)>>> {
        let Some(connector) = self.nodes.get(connector_id) else {
            return Ok(None);
        };
        let Some(parts) = self.connector_sublayers(connector) else {
            return Ok(None);
        };
        let Some(route) = self.connector_route(connector)? else {
            return Ok(None);
        };
        let (Some(label), Some(_)) = (self.nodes.get(&parts.label), self.nodes.get(&parts.line))
        else {
            return Ok(None);
        };
        let pieces = &route.pieces;
        let mut controls = route.controls.clone();
        if capture
            && connector.connector_line_type.value() == Some(&ConnectorLineType::Elbowed)
            && !route.controls.points.is_empty()
        {
            controls.points = elbow_control_points(pieces);
        }
        let labelled = !matches!(&label.text, Field::Value(t) if t.0.is_empty());
        let size = (
            n(&label.width) + CONNECTOR_LABEL_PADDING * 2.0,
            n(&label.height) + CONNECTOR_LABEL_PADDING * 2.0,
        );
        let position = match &connector.connector_label_position {
            Field::Value(Some(p)) => Some(p),
            _ => None,
        };
        let placed = place_connector_label(pieces, size, position);
        let routed: &[Piece] = match &placed {
            Some(p) if labelled => &p.pieces,
            _ => pieces,
        };
        let line_box = (!routed.is_empty()).then(|| pieces_bounds(routed));
        let mut boxes = Vec::new();
        if let Some(b) = &line_box {
            boxes.push(*b);
        }
        if labelled && let Some(p) = &placed {
            boxes.push(p.plate);
        }
        if boxes.is_empty() {
            return Ok(Some(Vec::new()));
        }
        let bounds = compute_bounds(&boxes);
        let frame = if keep_box {
            Bounds {
                x: n(&connector.x),
                y: n(&connector.y),
                width: n(&connector.width),
                height: n(&connector.height),
            }
        } else {
            bounds
        };
        let line_origin = line_box.unwrap_or(bounds);
        let local = shift_controls(&controls.points, &controls, v(-frame.x, -frame.y));
        let mut own = Vec::new();
        if !keep_box {
            own.extend([
                NodeField::X(Slot::Value(frame.x)),
                NodeField::Y(Slot::Value(frame.y)),
                NodeField::Width(Slot::Value(frame.width)),
                NodeField::Height(Slot::Value(frame.height)),
            ]);
        }
        own.push(NodeField::Connectorcontrolpoints(Slot::Value(local.points)));
        own.push(NodeField::Connectorcurvehandles(if local.curve_undefined {
            Slot::Undefined
        } else {
            Slot::Value(local.curve.map(|(a, b)| (a.vector(), b.vector())))
        }));
        let network = connector_network(
            routed,
            v(line_origin.x, line_origin.y),
            connector.connector_start_cap.value().copied(),
            connector.connector_end_cap.value().copied(),
        );
        let mut writes = vec![
            (connector_id.clone(), NodePatch(own)),
            (
                parts.line.clone(),
                NodePatch(vec![
                    NodeField::X(Slot::Value(line_origin.x - frame.x)),
                    NodeField::Y(Slot::Value(line_origin.y - frame.y)),
                    NodeField::Width(Slot::Value(line_origin.width)),
                    NodeField::Height(Slot::Value(line_origin.height)),
                    NodeField::Vectornetwork(Slot::Value(Some(network))),
                ]),
            ),
        ];
        let Some(placed) = placed else {
            writes.push((
                parts.label_background.clone(),
                NodePatch(vec![NodeField::Visible(Slot::Value(false))]),
            ));
            return Ok(Some(writes));
        };
        let x = placed.plate.x - frame.x;
        let y = placed.plate.y - frame.y;
        writes.push((
            parts.label_background.clone(),
            NodePatch(vec![
                NodeField::X(Slot::Value(x)),
                NodeField::Y(Slot::Value(y)),
                NodeField::Width(Slot::Value(placed.plate.width)),
                NodeField::Height(Slot::Value(placed.plate.height)),
                NodeField::Visible(Slot::Value(labelled)),
            ]),
        ));
        writes.push((
            parts.label.clone(),
            NodePatch(vec![
                NodeField::X(Slot::Value(x + CONNECTOR_LABEL_PADDING)),
                NodeField::Y(Slot::Value(y + CONNECTOR_LABEL_PADDING)),
                NodeField::Visible(Slot::Value(true)),
            ]),
        ));
        Ok(Some(writes))
    }

    /// `createConnector(graph, parentId, content, props)` (create.ts:27): the connector's id.
    #[expect(clippy::too_many_arguments, reason = "ConnectorContent's members")]
    pub fn create_connector(
        &mut self,
        parent_id: &JsString,
        start: ConnectorEndpoint,
        end: ConnectorEndpoint,
        line_type: Option<ConnectorLineType>,
        start_cap: Option<StrokeCap>,
        end_cap: Option<StrokeCap>,
        text: Option<&JsString>,
        props: NodePatch,
    ) -> GraphResult<JsString> {
        let mut fields = vec![
            NodeField::Name(Slot::Value(JsString::from(CONNECTOR_NAME))),
            NodeField::Fills(Slot::Value(Vec::new())),
            NodeField::Strokes(Slot::Value(Vec::new())),
            NodeField::Connectorstart(Slot::Value(Some(start))),
            NodeField::Connectorend(Slot::Value(Some(end))),
        ];
        if let Some(t) = line_type {
            fields.push(NodeField::Connectorlinetype(Slot::Value(t)));
        }
        if let Some(c) = start_cap {
            fields.push(NodeField::Connectorstartcap(Slot::Value(c)));
        }
        if let Some(c) = end_cap {
            fields.push(NodeField::Connectorendcap(Slot::Value(c)));
        }
        for prop in props.0 {
            match fields.iter_mut().find(|f| f.name() == prop.name()) {
                Some(slot) => *slot = prop,
                None => fields.push(prop),
            }
        }
        let id = self.create_node("CONNECTOR", parent_id, &NodePatch(fields))?;
        let empty = JsString::default();
        let text = text.unwrap_or(&empty);
        self.build_connector_sublayers(&id, text)?;
        self.layout_connector(&id, false, false)?;
        Ok(id)
    }

    /// `buildConnectorSublayers(graph, connector, { label: { text }, labelBackground: { visible } })`
    /// (sublayers.ts:120).
    fn build_connector_sublayers(
        &mut self,
        connector: &JsString,
        text: &JsString,
    ) -> GraphResult<()> {
        let grey = js_json::number_to_string(117.0 / 255.0);
        let line = format!(
            "{{\"name\":\"Line\",\"vectorNetwork\":{{\"vertices\":[],\"segments\":[],\"regions\":[]}},\"fills\":[],\"strokes\":[{{\"type\":\"SOLID\",\"color\":{{\"r\":{grey},\"g\":{grey},\"b\":{grey},\"a\":1}},\"opacity\":1,\"visible\":true,\"weight\":4,\"align\":\"CENTER\",\"cap\":\"ROUND\",\"join\":\"ROUND\"}}],\"strokeWeight\":4,\"cornerRadius\":24}}"
        );
        let visible = !text.0.is_empty();
        let background = format!(
            "{{\"name\":\"Label background\",\"fills\":[{{\"type\":\"SOLID\",\"color\":{{\"r\":1,\"g\":1,\"b\":1,\"a\":1}},\"opacity\":1,\"visible\":true}}],\"cornerRadius\":3,\"visible\":{visible}}}"
        );
        let mut quoted = Vec::new();
        js_json::quote(&text.0, &mut quoted);
        let label = format!(
            "{{\"name\":\"Label\",\"text\":{},\"fontFamily\":\"Inter\",\"fontWeight\":500,\"fontSize\":16,\"lineHeight\":{{\"value\":24,\"unit\":\"PIXELS\"}},\"textAlignHorizontal\":\"CENTER\",\"textAutoResize\":\"WIDTH_AND_HEIGHT\",\"fills\":[{{\"type\":\"SOLID\",\"color\":{{\"r\":0,\"g\":0,\"b\":0,\"a\":1}},\"opacity\":1,\"visible\":true}}],\"visible\":false}}",
            String::from_utf16_lossy(&quoted)
        );
        let patch = |json: &str| decode_node_patch(json);
        let line = patch(&line)?;
        let background = patch(&background)?;
        // Lone surrogates do not survive Rust text; set the label's text from its units.
        let mut label = patch(&label)?;
        for field in &mut label.0 {
            if let NodeField::Text(slot) = field {
                *slot = Slot::Value(text.clone());
            }
        }
        self.create_node("VECTOR", connector, &line)?;
        self.create_node("RECTANGLE", connector, &background)?;
        self.create_node("TEXT", connector, &label)?;
        Ok(())
    }

    /// `hitsConnectorLine(graph, connector, px, py, pad)` (hit.ts:29).
    pub fn hits_connector_line(
        &self,
        connector: &SceneNode,
        px: f64,
        py: f64,
        pad: f64,
    ) -> GraphResult<bool> {
        hits_connector_line_in(&self.nodes, connector, px, py, pad)
    }
}

/// The line of a connector whose children are a vector, a plate and a text
/// (`connectorSublayers(graph, connector)?.line`, sublayers.ts:89), from the graph's nodes.
fn line_in<'n>(
    nodes: &'n IndexMap<JsString, SceneNode>,
    connector: &SceneNode,
) -> Option<&'n SceneNode> {
    let children: Vec<&SceneNode> = connector
        .child_ids
        .value()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|id| nodes.get(id))
        .collect();
    let [line, _, label] = children.as_slice() else {
        return None;
    };
    (kind_of(line) == "VECTOR" && kind_of(label) == "TEXT").then_some(*line)
}

/// [`Graph::hits_connector_line`] over the graph's nodes, for walks that hold them apart from the
/// graph (hit testing).
pub(crate) fn hits_connector_line_in(
    nodes: &IndexMap<JsString, SceneNode>,
    connector: &SceneNode,
    px: f64,
    py: f64,
    pad: f64,
) -> GraphResult<bool> {
    {
        let Some(line) = line_in(nodes, connector) else {
            return Ok(false);
        };
        let Field::Value(Some(network)) = &line.vector_network else {
            return Ok(false);
        };
        let Some(inverse) = invert(&world_matrix_in(nodes, line)) else {
            return Ok(false);
        };
        let (x, y) = map_point(&inverse, px, py);
        let point = v(x, y);
        let reach = line_weight(line)? / 2.0 + CONNECTOR_HIT_SLOP + pad;
        let vertex = |index: f64| -> GraphResult<Pt> {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked integral"
            )]
            let found = (index >= 0.0 && index.fract() == 0.0)
                .then(|| network.vertices.get(index as usize))
                .flatten();
            found.map(|v| Pt { x: v.x, y: v.y }).ok_or_else(|| {
                "TypeError: Cannot read properties of undefined (reading 'x')".into()
            })
        };
        for segment in &network.segments {
            let handle_from = Pt::of(&segment.tangent_start);
            let handle_to = Pt::of(&segment.tangent_end);
            let straight_handles = Piece {
                from: v(0.0, 0.0),
                to: v(0.0, 0.0),
                handle_from,
                handle_to,
            };
            let piece = Piece {
                from: vertex(segment.start)?,
                to: vertex(segment.end)?,
                handle_from,
                handle_to,
            };
            if is_straight(&straight_handles) {
                if distance_to_segment(point, piece.from, piece.to) <= reach {
                    return Ok(true);
                }
                continue;
            }
            let mut previous = piece.from;
            for step in 1..=CURVE_SAMPLES {
                let current = point_at(&piece, f64::from(step) / f64::from(CURVE_SAMPLES));
                if distance_to_segment(point, previous, current) <= reach {
                    return Ok(true);
                }
                previous = current;
            }
        }
        Ok(false)
    }
}

fn distance_to_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        js_max(
            0.0,
            js_min(1.0, ((p.x - a.x) * dx + (p.y - a.y) * dy) / length_squared),
        )
    };
    hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}
