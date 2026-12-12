//! `layout/arrange/routes.ts`: bending a connector through points, over the graph. The driver's
//! `bendConnectorThrough` operation (`rust/parity/core-engine/e5.ts`).

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::connectors::{Piece, Pt, Side};
use scene_graph::types::{
    ConnectorControlPoint, ConnectorControlPointDirection, ConnectorLineType, NodePatch, SceneNode,
    Vector, decode_node_patch,
};
use sg_script::read::{field, invalid, text};
use sg_script::{Op, Script};

use crate::R;
use sg_script::encode::UNDEFINED;

fn patch(entries: Vec<(&str, JsValue)>) -> R<NodePatch> {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    decode_node_patch(&js_value::to_marker_json(&JsValue::Object(object)))
}

fn point_value(point: Pt) -> JsValue {
    let mut object = JsObject::new();
    object.insert("x", JsValue::Number(point.x));
    object.insert("y", JsValue::Number(point.y));
    JsValue::Object(object)
}

/// `pointAt(piece, t)` (`connectors/pieces.ts:46`), whose module does not export it.
fn point_at(piece: &Piece, t: f64) -> Pt {
    let (a, b) = (piece.from, piece.to);
    let straight = piece.handle_from.x == 0.0
        && piece.handle_from.y == 0.0
        && piece.handle_to.x == 0.0
        && piece.handle_to.y == 0.0;
    if straight {
        return Pt {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
        };
    }
    let c1 = Pt {
        x: a.x + piece.handle_from.x,
        y: a.y + piece.handle_from.y,
    };
    let c2 = Pt {
        x: b.x + piece.handle_to.x,
        y: b.y + piece.handle_to.y,
    };
    let u = 1.0 - t;
    Pt {
        x: u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x,
        y: u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y,
    }
}

/// `curveControlPoints` (`connectors/controls.ts:207`): where a curve's handles reach.
fn curve_control_points(piece: &Piece) -> (Pt, Pt) {
    (
        Pt {
            x: piece.from.x + piece.handle_from.x,
            y: piece.from.y + piece.handle_from.y,
        },
        Pt {
            x: piece.to.x + piece.handle_to.x,
            y: piece.to.y + piece.handle_to.y,
        },
    )
}

/// `dragCurve` (`connectors/controls.ts:223`): handles moved by 4/3 of a midpoint's drag.
fn drag_curve(handles: (Pt, Pt), delta: Pt) -> (Pt, Pt) {
    let shift = |point: Pt| Pt {
        x: point.x + (delta.x * 4.0) / 3.0,
        y: point.y + (delta.y * 4.0) / 3.0,
    };
    (shift(handles.0), shift(handles.1))
}

/// `elbowThrough(points, leavesAcross)`: the control lines an elbow takes through `points`.
fn elbow_through(points: &[Vector], leaves_across: bool) -> Vec<ConnectorControlPoint> {
    let mut controls: Vec<ConnectorControlPoint> = Vec::new();
    for point in points {
        let vertical = ConnectorControlPoint {
            position: point.clone(),
            direction: ConnectorControlPointDirection::Vertical,
        };
        let horizontal = ConnectorControlPoint {
            position: point.clone(),
            direction: ConnectorControlPointDirection::Horizontal,
        };
        let pair = if leaves_across {
            [vertical, horizontal]
        } else {
            [horizontal, vertical]
        };
        for control in pair {
            if let Some(last) = controls.last_mut()
                && last.direction == control.direction
            {
                last.position = control.position;
                continue;
            }
            controls.push(control);
        }
    }
    controls
}

/// `local(node, point)`: a point in the connector's parent's axes as one in its own.
fn local(node: &SceneNode, point: Pt) -> Pt {
    let x = node.x.value().copied().unwrap_or(f64::NAN);
    let y = node.y.value().copied().unwrap_or(f64::NAN);
    Pt {
        x: point.x - x,
        y: point.y - y,
    }
}

fn relayout(graph: &mut Graph, id: &scene_graph::types::JsString) -> R<()> {
    graph.layout_connector(id, false, false)?;
    Ok(())
}

/// Port of `bendConnectorThrough` (`packages/core/src/layout/arrange/routes.ts:53`).
pub fn bend_connector_through(
    graph: &mut Graph,
    connector: &SceneNode,
    points: &[Vector],
) -> R<()> {
    if points.is_empty() {
        return Ok(());
    }
    let Some(id) = connector.id.value().cloned() else {
        return Ok(());
    };
    let Some(node) = graph.node(&id).cloned() else {
        return Ok(());
    };
    let Some(route) = graph.connector_route(&node)? else {
        return Ok(());
    };
    if node.connector_line_type.value() == Some(&ConnectorLineType::Curved) {
        let Some(curve) = route.pieces.first().copied() else {
            return Ok(());
        };
        let through = &points[points.len() / 2];
        let middle = point_at(&curve, 0.5);
        let handles = curve_control_points(&curve);
        let (first, second) = drag_curve(
            handles,
            Pt {
                x: through.x - middle.x,
                y: through.y - middle.y,
            },
        );
        graph.update_node(
            &id,
            patch(vec![(
                "connectorCurveHandles",
                JsValue::Array(vec![
                    point_value(local(&node, first)),
                    point_value(local(&node, second)),
                ]),
            )])?,
        )?;
    } else {
        let across = matches!(route.sides.0, Side::Left | Side::Right);
        let controls: Vec<JsValue> = elbow_through(points, across)
            .into_iter()
            .map(|control| {
                let mut object = JsObject::new();
                object.insert(
                    "position",
                    point_value(local(&node, Pt::of(&control.position))),
                );
                object.insert(
                    "direction",
                    JsValue::string(match control.direction {
                        ConnectorControlPointDirection::Horizontal => "HORIZONTAL",
                        ConnectorControlPointDirection::Vertical => "VERTICAL",
                    }),
                );
                JsValue::Object(object)
            })
            .collect();
        graph.update_node(
            &id,
            patch(vec![("connectorControlPoints", JsValue::Array(controls))])?,
        )?;
    }
    relayout(graph, &id)?;
    Ok(())
}

fn point_list(op: Op<'_>) -> R<Vec<Vector>> {
    let bad = || invalid("\"points\" must be a list of {x, y}");
    let Some(Json::Arr(items)) = field(op, "points") else {
        return Err(bad());
    };
    items
        .iter()
        .map(|item| match (item.get("x"), item.get("y")) {
            (Some(Json::Num(x)), Some(Json::Num(y))) => Ok(Vector { x: *x, y: *y }),
            _ => Err(bad()),
        })
        .collect()
}

/// The driver's `bendConnectorThrough` operation (`connectorId`, `points`).
pub fn bend_op(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let _ = script;
    let id = text(op, "connectorId")?;
    // The layer is named before the points are read, as `bendConnectorThrough` orders them.
    let Some(node) = g.node(&id).cloned() else {
        return Err(invalid("\"connectorId\" must name a layer"));
    };
    let points = point_list(op)?;
    bend_connector_through(g, &node, &points)?;
    Ok(UNDEFINED.to_owned())
}
