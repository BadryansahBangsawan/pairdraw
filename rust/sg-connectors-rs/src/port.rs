//! The Rust port of `packages/scene-graph/src/connectors/`: connector routing, route pieces,
//! label placement and endpoint helpers. Every export that takes a `SceneGraph` or a
//! `SceneNode` stays in TypeScript.
//!
//! The originals run as plain JavaScript on whatever they are given, so each export takes its
//! arguments as JavaScript values ([`jsv::J`]) and fails, or computes `NaN`, where they do.

#![forbid(unsafe_code)]

mod geo;
mod jsv;
mod label;
mod route;

use serde_json::Value;

use geo::{jp, xy};
use jsv::{J, R, obj, pt, s};

fn v(value: &Value) -> J {
    J::from(value)
}

/// A parameter with a default: only `undefined` takes the default, `null` does not.
fn opt(value: Value) -> Option<J> {
    Some(J::from(&value)).filter(|j| !matches!(j, J::Undef))
}

fn out(result: R<J>) -> Result<Value, String> {
    result.map(|j| j.to_value())
}

/// Port of `controlledElbowRoute` (`packages/scene-graph/src/connectors/controls.ts:62`).
pub fn controlled_elbow_route(
    start: Value,
    end: Value,
    sides: Value,
    gaps: Value,
    controls: Value,
) -> Result<Value, String> {
    out(route::controlled_elbow_route(
        &v(&start),
        &v(&end),
        &v(&sides),
        &v(&gaps),
        &v(&controls),
    ))
}

/// Port of `controlledCurveRoute` (`packages/scene-graph/src/connectors/controls.ts:113`).
pub fn controlled_curve_route(
    start: Value,
    end: Value,
    sides: Value,
    gaps: Value,
    handles: Value,
) -> Result<Value, String> {
    out(route::controlled_curve_route(
        &v(&start),
        &v(&end),
        &v(&sides),
        &v(&gaps),
        &v(&handles),
    ))
}

/// Port of `elbowControlPoints` (`packages/scene-graph/src/connectors/controls.ts:147`).
pub fn elbow_control_points(pieces: Value) -> Result<Value, String> {
    out(route::elbow_control_points(&v(&pieces)))
}

/// Port of `elbowJoints` (`packages/scene-graph/src/connectors/controls.ts:164`).
pub fn elbow_joints(start: Value, end: Value, sides: Value) -> Result<Value, String> {
    out(route::elbow_joints(&v(&start), &v(&end), &v(&sides)))
}

/// Port of `dragElbowSegment` (`packages/scene-graph/src/connectors/controls.ts:178`).
pub fn drag_elbow_segment(
    pieces: Value,
    joints: Value,
    index: Value,
    offset: Value,
) -> Result<Value, String> {
    out(route::drag_elbow_segment(
        &v(&pieces),
        &v(&joints),
        &v(&index),
        &v(&offset),
    ))
}

/// Port of `curveControlPoints` (`packages/scene-graph/src/connectors/controls.ts:207`).
pub fn curve_control_points(piece: Value) -> Result<Value, String> {
    let piece = v(&piece);
    out((|| {
        let from = piece.get("from")?;
        let hf = piece.get("handleFrom")?;
        let to = piece.get("to")?;
        let ht = piece.get("handleTo")?;
        Ok(J::Arr(vec![
            pt(from.x()? + hf.x()?, from.y()? + hf.y()?),
            pt(to.x()? + ht.x()?, to.y()? + ht.y()?),
        ]))
    })())
}

/// Port of `curveMidpoint` (`packages/scene-graph/src/connectors/controls.ts:215`).
pub fn curve_midpoint(piece: Value) -> Result<Value, String> {
    out(geo::point_at(&v(&piece), 0.5).map(jp))
}

/// Port of `dragCurve` (`packages/scene-graph/src/connectors/controls.ts:223`).
pub fn drag_curve(handles: Value, delta: Value) -> Result<Value, String> {
    let (handles, delta) = (v(&handles), v(&delta));
    out((|| {
        let shift = |point: &J| -> R<J> {
            Ok(pt(
                point.x()? + (delta.x()? * 4.0) / 3.0,
                point.y()? + (delta.y()? * 4.0) / 3.0,
            ))
        };
        let a = shift(&handles.at(0)?)?;
        let b = shift(&handles.at(1)?)?;
        Ok(J::Arr(vec![a, b]))
    })())
}

/// Port of `simplify` (`packages/scene-graph/src/connectors/elbow.ts:193`).
pub fn simplify(points: Value) -> Result<Value, String> {
    out(v(&points)
        .iter_named("points")
        .and_then(route::simplify)
        .map(J::Arr))
}

/// Port of `elbowRoute` (`packages/scene-graph/src/connectors/elbow.ts:218`).
pub fn elbow_route(start: Value, end: Value, sides: Value, gaps: Value) -> Result<Value, String> {
    out(route::elbow_route(
        &v(&start),
        &v(&end),
        &v(&sides),
        &v(&gaps),
    ))
}

/// Port of `connectorEndGap` (`packages/scene-graph/src/connectors/gaps.ts:65`).
pub fn connector_end_gap(end: Value, stroke_weight: Value, at: Value) -> Result<Value, String> {
    out(geo::connector_end_gap(&v(&end), v(&stroke_weight).num(), &v(&at)).map(J::Num))
}

/// Port of `connectorLabelPositionAt` (`packages/scene-graph/src/connectors/label.ts:165`).
pub fn connector_label_position_at(
    pieces: Value,
    size: Value,
    point: Value,
) -> Result<Value, String> {
    out(label::connector_label_position_at(
        &v(&pieces),
        &v(&size),
        &v(&point),
    ))
}

/// Port of `placeConnectorLabel` (`packages/scene-graph/src/connectors/label.ts:218`).
pub fn place_connector_label(
    pieces: Value,
    plate_size: Value,
    position: Value,
) -> Result<Value, String> {
    out(label::place_connector_label(
        &v(&pieces),
        &v(&plate_size),
        opt(position),
    ))
}

/// Port of `along` (`packages/scene-graph/src/connectors/pieces.ts:18`).
pub fn along(point: Value, direction: Value, distance: Value) -> Result<Value, String> {
    let (point, direction) = (v(&point), v(&direction));
    out((|| {
        let distance = v(&distance).num();
        let x = point.x()? + direction.x()? * distance;
        let y = point.y()? + direction.y()? * distance;
        Ok(pt(x, y))
    })())
}

/// Port of `isStraight` (`packages/scene-graph/src/connectors/pieces.ts:22`).
pub fn is_straight(piece: Value) -> Result<Value, String> {
    out(geo::is_straight(&v(&piece)).map(J::Bool))
}

/// Port of `straightPieces` (`packages/scene-graph/src/connectors/pieces.ts:27`).
pub fn straight_pieces(points: Value) -> Result<Value, String> {
    out((|| {
        let points = v(&points);
        let items = match &points {
            J::Arr(items) => items.clone(),
            J::Str(_) => {
                return Err("TypeError: points.slice(...).map is not a function".into());
            }
            J::Null => {
                return Err("TypeError: Cannot read properties of null (reading 'slice')".into());
            }
            J::Undef => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'slice')".into(),
                );
            }
            _ => return Err("TypeError: points.slice is not a function".into()),
        };
        Ok(geo::straight_pieces(&items))
    })())
}

/// Port of `pieceLength` (`packages/scene-graph/src/connectors/pieces.ts:33`).
pub fn piece_length(piece: Value) -> Result<Value, String> {
    out(geo::piece_length(&v(&piece)).map(J::Num))
}

/// Port of `pointAt` (`packages/scene-graph/src/connectors/pieces.ts:46`).
pub fn point_at(piece: Value, t: Value) -> Result<Value, String> {
    out(geo::point_at(&v(&piece), v(&t).num()).map(jp))
}

/// Port of `subPiece` (`packages/scene-graph/src/connectors/pieces.ts:68`).
pub fn sub_piece(piece: Value, t0: Value, t1: Value) -> Result<Value, String> {
    out(geo::sub_piece(&v(&piece), v(&t0).num(), v(&t1).num()))
}

/// Port of `exitPoint` (`packages/scene-graph/src/connectors/pieces.ts:84`).
pub fn exit_point(r#box: Value, from: Value, toward: Value) -> Result<Value, String> {
    let (b, from, toward) = (v(&r#box), v(&from), v(&toward));
    out((|| Ok(jp(geo::exit_point(&b, xy(&from)?, xy(&toward)?)?)))())
}

/// Port of `piecesBounds` (`packages/scene-graph/src/connectors/pieces.ts:94`).
pub fn pieces_bounds(pieces: Value) -> Result<Value, String> {
    out(geo::pieces_bounds(&v(&pieces)))
}

/// Port of `connectorNetwork` (`packages/scene-graph/src/connectors/pieces.ts:110`).
pub fn connector_network(pieces: Value, origin: Value, caps: Value) -> Result<Value, String> {
    out(geo::connector_network(&v(&pieces), &v(&origin), &v(&caps)))
}

/// Port of `routeConnector` (`packages/scene-graph/src/connectors/route.ts:118`).
pub fn route_connector(
    line_type: Value,
    start: Value,
    end: Value,
    stroke_weight: Value,
    controls: Value,
) -> Result<Value, String> {
    out(route::route_connector(
        &v(&line_type),
        &v(&start),
        &v(&end),
        &v(&stroke_weight),
        opt(controls),
    ))
}

/// Port of `sideMidpoint` (`packages/scene-graph/src/connectors/sides.ts:28`).
pub fn side_midpoint(r#box: Value, side: Value) -> Result<Value, String> {
    out(geo::side_midpoint_out(&v(&r#box), &v(&side)))
}

/// Port of `opposite` (`packages/scene-graph/src/connectors/sides.ts:33`).
pub fn opposite(side: Value) -> Result<Value, String> {
    Ok(Value::from(geo::opposite(&v(&side))))
}

/// Port of `sidesFor` (`packages/scene-graph/src/connectors/sides.ts:37`).
pub fn sides_for(magnet: Value) -> Result<Value, String> {
    Ok(Value::from(geo::sides_for(&v(&magnet))))
}

/// Port of `attachment` (`packages/scene-graph/src/connectors/sides.ts:48`).
pub fn attachment(end: Value, side: Value) -> Result<Value, String> {
    out(geo::attachment(&v(&end), &v(&side)))
}

/// Port of `connectorSides` (`packages/scene-graph/src/connectors/sides.ts:70`).
pub fn connector_sides(start: Value, end: Value) -> Result<Value, String> {
    out(geo::connector_sides(&v(&start), &v(&end)).map(|(a, b)| J::Arr(vec![s(a), s(b)])))
}

/// Port of `connectorDash` (`packages/scene-graph/src/connectors/sublayers.ts:21`).
pub fn connector_dash(weight: Value) -> Result<Value, String> {
    let dash = if v(&weight).num() >= 8.0 {
        [40, 24]
    } else {
        [16, 10]
    };
    Ok(Value::from(dash.to_vec()))
}

/// Port of `connectorStroke` (`packages/scene-graph/src/connectors/sublayers.ts:67`).
pub fn connector_stroke(color: Value) -> Result<Value, String> {
    let grey = 117.0 / 255.0;
    let color = opt(color).unwrap_or_else(|| {
        obj(vec![
            ("r", J::Num(grey)),
            ("g", J::Num(grey)),
            ("b", J::Num(grey)),
            ("a", J::Num(1.0)),
        ])
    });
    Ok(obj(vec![
        ("type", s("SOLID")),
        ("color", J::Obj(color.spread())),
        ("opacity", J::Num(1.0)),
        ("visible", J::Bool(true)),
        ("weight", J::Num(4.0)),
        ("align", s("CENTER")),
        ("cap", s("ROUND")),
        ("join", s("ROUND")),
    ])
    .to_value())
}

/// Port of `freeEndpoint` (`packages/scene-graph/src/connectors/sublayers.ts:186`).
pub fn free_endpoint(x: Value, y: Value) -> Result<Value, String> {
    Ok(obj(vec![
        ("nodeId", J::Null),
        ("magnet", s("NONE")),
        ("position", obj(vec![("x", v(&x)), ("y", v(&y))])),
    ])
    .to_value())
}

/// Port of `boundEndpoint` (`packages/scene-graph/src/connectors/sublayers.ts:191`).
pub fn bound_endpoint(node_id: Value, magnet: Value) -> Result<Value, String> {
    Ok(obj(vec![
        ("nodeId", v(&node_id)),
        ("magnet", opt(magnet).unwrap_or_else(|| s("AUTO"))),
        ("position", pt(0.0, 0.0)),
    ])
    .to_value())
}
