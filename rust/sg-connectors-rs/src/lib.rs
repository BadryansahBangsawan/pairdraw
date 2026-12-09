//! JS bindings for `packages/scene-graph/src/connectors/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `controlledElbowRoute`.
#[napi(js_name = "controlledElbowRoute")]
pub fn controlled_elbow_route(
    start: String,
    end: String,
    sides: String,
    gaps: String,
    controls: String,
) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let sides = crate::js::from_json(&sides)?;
        let gaps = crate::js::from_json(&gaps)?;
        let controls = crate::js::from_json(&controls)?;
        let out = port::controlled_elbow_route(start, end, sides, gaps, controls)?;
        crate::js::to_json(&out)
    })
}

/// `controlledCurveRoute`.
#[napi(js_name = "controlledCurveRoute")]
pub fn controlled_curve_route(
    start: String,
    end: String,
    sides: String,
    gaps: String,
    handles: String,
) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let sides = crate::js::from_json(&sides)?;
        let gaps = crate::js::from_json(&gaps)?;
        let handles = crate::js::from_json(&handles)?;
        let out = port::controlled_curve_route(start, end, sides, gaps, handles)?;
        crate::js::to_json(&out)
    })
}

/// `elbowControlPoints`.
#[napi(js_name = "elbowControlPoints")]
pub fn elbow_control_points(pieces: String) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let out = port::elbow_control_points(pieces)?;
        crate::js::to_json(&out)
    })
}

/// `elbowJoints`.
#[napi(js_name = "elbowJoints")]
pub fn elbow_joints(start: String, end: String, sides: String) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let sides = crate::js::from_json(&sides)?;
        let out = port::elbow_joints(start, end, sides)?;
        crate::js::to_json(&out)
    })
}

/// `dragElbowSegment`.
#[napi(js_name = "dragElbowSegment")]
pub fn drag_elbow_segment(
    pieces: String,
    joints: String,
    index: String,
    offset: String,
) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let joints = crate::js::from_json(&joints)?;
        let index = crate::js::from_json(&index)?;
        let offset = crate::js::from_json(&offset)?;
        let out = port::drag_elbow_segment(pieces, joints, index, offset)?;
        crate::js::to_json(&out)
    })
}

/// `curveControlPoints`.
#[napi(js_name = "curveControlPoints")]
pub fn curve_control_points(piece: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let out = port::curve_control_points(piece)?;
        crate::js::to_json(&out)
    })
}

/// `curveMidpoint`.
#[napi(js_name = "curveMidpoint")]
pub fn curve_midpoint(piece: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let out = port::curve_midpoint(piece)?;
        crate::js::to_json(&out)
    })
}

/// `dragCurve`.
#[napi(js_name = "dragCurve")]
pub fn drag_curve(handles: String, delta: String) -> napi::Result<String> {
    run(move || {
        let handles = crate::js::from_json(&handles)?;
        let delta = crate::js::from_json(&delta)?;
        let out = port::drag_curve(handles, delta)?;
        crate::js::to_json(&out)
    })
}

/// `simplify`.
#[napi(js_name = "simplify")]
pub fn simplify(points: String) -> napi::Result<String> {
    run(move || {
        let points = crate::js::from_json(&points)?;
        let out = port::simplify(points)?;
        crate::js::to_json(&out)
    })
}

/// `elbowRoute`.
#[napi(js_name = "elbowRoute")]
pub fn elbow_route(
    start: String,
    end: String,
    sides: String,
    gaps: String,
) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let sides = crate::js::from_json(&sides)?;
        let gaps = crate::js::from_json(&gaps)?;
        let out = port::elbow_route(start, end, sides, gaps)?;
        crate::js::to_json(&out)
    })
}

/// `connectorEndGap`.
#[napi(js_name = "connectorEndGap")]
pub fn connector_end_gap(end: String, stroke_weight: String, at: String) -> napi::Result<String> {
    run(move || {
        let end = crate::js::from_json(&end)?;
        let stroke_weight = crate::js::from_json(&stroke_weight)?;
        let at = crate::js::from_json(&at)?;
        let out = port::connector_end_gap(end, stroke_weight, at)?;
        crate::js::to_json(&out)
    })
}

/// `connectorLabelPositionAt`.
#[napi(js_name = "connectorLabelPositionAt")]
pub fn connector_label_position_at(
    pieces: String,
    size: String,
    point: String,
) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let size = crate::js::from_json(&size)?;
        let point = crate::js::from_json(&point)?;
        let out = port::connector_label_position_at(pieces, size, point)?;
        crate::js::to_json(&out)
    })
}

/// `placeConnectorLabel`.
#[napi(js_name = "placeConnectorLabel")]
pub fn place_connector_label(
    pieces: String,
    plate_size: String,
    position: String,
) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let plate_size = crate::js::from_json(&plate_size)?;
        let position = crate::js::from_json(&position)?;
        let out = port::place_connector_label(pieces, plate_size, position)?;
        crate::js::to_json(&out)
    })
}

/// `along`.
#[napi(js_name = "along")]
pub fn along(point: String, direction: String, distance: String) -> napi::Result<String> {
    run(move || {
        let point = crate::js::from_json(&point)?;
        let direction = crate::js::from_json(&direction)?;
        let distance = crate::js::from_json(&distance)?;
        let out = port::along(point, direction, distance)?;
        crate::js::to_json(&out)
    })
}

/// `isStraight`.
#[napi(js_name = "isStraight")]
pub fn is_straight(piece: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let out = port::is_straight(piece)?;
        crate::js::to_json(&out)
    })
}

/// `straightPieces`.
#[napi(js_name = "straightPieces")]
pub fn straight_pieces(points: String) -> napi::Result<String> {
    run(move || {
        let points = crate::js::from_json(&points)?;
        let out = port::straight_pieces(points)?;
        crate::js::to_json(&out)
    })
}

/// `pieceLength`.
#[napi(js_name = "pieceLength")]
pub fn piece_length(piece: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let out = port::piece_length(piece)?;
        crate::js::to_json(&out)
    })
}

/// `pointAt`.
#[napi(js_name = "pointAt")]
pub fn point_at(piece: String, t: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let t = crate::js::from_json(&t)?;
        let out = port::point_at(piece, t)?;
        crate::js::to_json(&out)
    })
}

/// `subPiece`.
#[napi(js_name = "subPiece")]
pub fn sub_piece(piece: String, t0: String, t1: String) -> napi::Result<String> {
    run(move || {
        let piece = crate::js::from_json(&piece)?;
        let t0 = crate::js::from_json(&t0)?;
        let t1 = crate::js::from_json(&t1)?;
        let out = port::sub_piece(piece, t0, t1)?;
        crate::js::to_json(&out)
    })
}

/// `exitPoint`.
#[napi(js_name = "exitPoint")]
pub fn exit_point(r#box: String, from: String, toward: String) -> napi::Result<String> {
    run(move || {
        let r#box = crate::js::from_json(&r#box)?;
        let from = crate::js::from_json(&from)?;
        let toward = crate::js::from_json(&toward)?;
        let out = port::exit_point(r#box, from, toward)?;
        crate::js::to_json(&out)
    })
}

/// `piecesBounds`.
#[napi(js_name = "piecesBounds")]
pub fn pieces_bounds(pieces: String) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let out = port::pieces_bounds(pieces)?;
        crate::js::to_json(&out)
    })
}

/// `connectorNetwork`.
#[napi(js_name = "connectorNetwork")]
pub fn connector_network(pieces: String, origin: String, caps: String) -> napi::Result<String> {
    run(move || {
        let pieces = crate::js::from_json(&pieces)?;
        let origin = crate::js::from_json(&origin)?;
        let caps = crate::js::from_json(&caps)?;
        let out = port::connector_network(pieces, origin, caps)?;
        crate::js::to_json(&out)
    })
}

/// `routeConnector`.
#[napi(js_name = "routeConnector")]
pub fn route_connector(
    line_type: String,
    start: String,
    end: String,
    stroke_weight: String,
    controls: String,
) -> napi::Result<String> {
    run(move || {
        let line_type = crate::js::from_json(&line_type)?;
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let stroke_weight = crate::js::from_json(&stroke_weight)?;
        let controls = crate::js::from_json(&controls)?;
        let out = port::route_connector(line_type, start, end, stroke_weight, controls)?;
        crate::js::to_json(&out)
    })
}

/// `sideMidpoint`.
#[napi(js_name = "sideMidpoint")]
pub fn side_midpoint(r#box: String, side: String) -> napi::Result<String> {
    run(move || {
        let r#box = crate::js::from_json(&r#box)?;
        let side = crate::js::from_json(&side)?;
        let out = port::side_midpoint(r#box, side)?;
        crate::js::to_json(&out)
    })
}

/// `opposite`.
#[napi(js_name = "opposite")]
pub fn opposite(side: String) -> napi::Result<String> {
    run(move || {
        let side = crate::js::from_json(&side)?;
        let out = port::opposite(side)?;
        crate::js::to_json(&out)
    })
}

/// `sidesFor`.
#[napi(js_name = "sidesFor")]
pub fn sides_for(magnet: String) -> napi::Result<String> {
    run(move || {
        let magnet = crate::js::from_json(&magnet)?;
        let out = port::sides_for(magnet)?;
        crate::js::to_json(&out)
    })
}

/// `attachment`.
#[napi(js_name = "attachment")]
pub fn attachment(end: String, side: String) -> napi::Result<String> {
    run(move || {
        let end = crate::js::from_json(&end)?;
        let side = crate::js::from_json(&side)?;
        let out = port::attachment(end, side)?;
        crate::js::to_json(&out)
    })
}

/// `connectorSides`.
#[napi(js_name = "connectorSides")]
pub fn connector_sides(start: String, end: String) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let out = port::connector_sides(start, end)?;
        crate::js::to_json(&out)
    })
}

/// `connectorDash`.
#[napi(js_name = "connectorDash")]
pub fn connector_dash(weight: String) -> napi::Result<String> {
    run(move || {
        let weight = crate::js::from_json(&weight)?;
        let out = port::connector_dash(weight)?;
        crate::js::to_json(&out)
    })
}

/// `connectorStroke`.
#[napi(js_name = "connectorStroke")]
pub fn connector_stroke(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::connector_stroke(color)?;
        crate::js::to_json(&out)
    })
}

/// `freeEndpoint`.
#[napi(js_name = "freeEndpoint")]
pub fn free_endpoint(x: String, y: String) -> napi::Result<String> {
    run(move || {
        let x = crate::js::from_json(&x)?;
        let y = crate::js::from_json(&y)?;
        let out = port::free_endpoint(x, y)?;
        crate::js::to_json(&out)
    })
}

/// `boundEndpoint`.
#[napi(js_name = "boundEndpoint")]
pub fn bound_endpoint(node_id: String, magnet: String) -> napi::Result<String> {
    run(move || {
        let node_id = crate::js::from_json(&node_id)?;
        let magnet = crate::js::from_json(&magnet)?;
        let out = port::bound_endpoint(node_id, magnet)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_CONTROLLED_ELBOW_ROUTE_0: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_ELBOW_ROUTE_1: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_ELBOW_ROUTE_2: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_ELBOW_ROUTE_3: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_ELBOW_ROUTE_4: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_ELBOW_ROUTE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "from",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "to",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleFrom",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleTo",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));

/// `controlledElbowRoute` over the binary wire.
#[napi(js_name = "controlledElbowRouteWire")]
pub fn controlled_elbow_route_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_CONTROLLED_ELBOW_ROUTE_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_CONTROLLED_ELBOW_ROUTE_1)?;
        let sides: serde_json::Value = wire::read_value(r, &S_CONTROLLED_ELBOW_ROUTE_2)?;
        let gaps: serde_json::Value = wire::read_value(r, &S_CONTROLLED_ELBOW_ROUTE_3)?;
        let controls: serde_json::Value = wire::read_value(r, &S_CONTROLLED_ELBOW_ROUTE_4)?;
        let out = &port::controlled_elbow_route(start, end, sides, gaps, controls)?;
        wire::write_value(w, out, &S_CONTROLLED_ELBOW_ROUTE_OUT)?;
        Ok(())
    })
}

static S_CONTROLLED_CURVE_ROUTE_0: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_CURVE_ROUTE_1: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_CURVE_ROUTE_2: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_CURVE_ROUTE_3: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_CURVE_ROUTE_4: wire::Schema = wire::Schema::Dyn;
static S_CONTROLLED_CURVE_ROUTE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "from",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "to",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleFrom",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleTo",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));

/// `controlledCurveRoute` over the binary wire.
#[napi(js_name = "controlledCurveRouteWire")]
pub fn controlled_curve_route_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_CONTROLLED_CURVE_ROUTE_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_CONTROLLED_CURVE_ROUTE_1)?;
        let sides: serde_json::Value = wire::read_value(r, &S_CONTROLLED_CURVE_ROUTE_2)?;
        let gaps: serde_json::Value = wire::read_value(r, &S_CONTROLLED_CURVE_ROUTE_3)?;
        let handles: serde_json::Value = wire::read_value(r, &S_CONTROLLED_CURVE_ROUTE_4)?;
        let out = &port::controlled_curve_route(start, end, sides, gaps, handles)?;
        wire::write_value(w, out, &S_CONTROLLED_CURVE_ROUTE_OUT)?;
        Ok(())
    })
}

static S_ELBOW_CONTROL_POINTS_0: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_CONTROL_POINTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "position",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    ("direction", wire::Schema::Str16),
]));

/// `elbowControlPoints` over the binary wire.
#[napi(js_name = "elbowControlPointsWire")]
pub fn elbow_control_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_ELBOW_CONTROL_POINTS_0)?;
        let out = &port::elbow_control_points(pieces)?;
        wire::write_value(w, out, &S_ELBOW_CONTROL_POINTS_OUT)?;
        Ok(())
    })
}

static S_ELBOW_JOINTS_0: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_JOINTS_1: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_JOINTS_2: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_JOINTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `elbowJoints` over the binary wire.
#[napi(js_name = "elbowJointsWire")]
pub fn elbow_joints_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_ELBOW_JOINTS_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_ELBOW_JOINTS_1)?;
        let sides: serde_json::Value = wire::read_value(r, &S_ELBOW_JOINTS_2)?;
        let out = &port::elbow_joints(start, end, sides)?;
        wire::write_value(w, out, &S_ELBOW_JOINTS_OUT)?;
        Ok(())
    })
}

static S_DRAG_ELBOW_SEGMENT_0: wire::Schema = wire::Schema::Dyn;
static S_DRAG_ELBOW_SEGMENT_1: wire::Schema = wire::Schema::Dyn;
static S_DRAG_ELBOW_SEGMENT_2: wire::Schema = wire::Schema::Dyn;
static S_DRAG_ELBOW_SEGMENT_3: wire::Schema = wire::Schema::Dyn;
static S_DRAG_ELBOW_SEGMENT_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "position",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    ("direction", wire::Schema::Str16),
]));

/// `dragElbowSegment` over the binary wire.
#[napi(js_name = "dragElbowSegmentWire")]
pub fn drag_elbow_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_DRAG_ELBOW_SEGMENT_0)?;
        let joints: serde_json::Value = wire::read_value(r, &S_DRAG_ELBOW_SEGMENT_1)?;
        let index: serde_json::Value = wire::read_value(r, &S_DRAG_ELBOW_SEGMENT_2)?;
        let offset: serde_json::Value = wire::read_value(r, &S_DRAG_ELBOW_SEGMENT_3)?;
        let out = &port::drag_elbow_segment(pieces, joints, index, offset)?;
        wire::write_value(w, out, &S_DRAG_ELBOW_SEGMENT_OUT)?;
        Ok(())
    })
}

static S_CURVE_CONTROL_POINTS_0: wire::Schema = wire::Schema::Dyn;
static S_CURVE_CONTROL_POINTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `curveControlPoints` over the binary wire.
#[napi(js_name = "curveControlPointsWire")]
pub fn curve_control_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_CURVE_CONTROL_POINTS_0)?;
        let out = &port::curve_control_points(piece)?;
        wire::write_value(w, out, &S_CURVE_CONTROL_POINTS_OUT)?;
        Ok(())
    })
}

static S_CURVE_MIDPOINT_0: wire::Schema = wire::Schema::Dyn;
static S_CURVE_MIDPOINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `curveMidpoint` over the binary wire.
#[napi(js_name = "curveMidpointWire")]
pub fn curve_midpoint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_CURVE_MIDPOINT_0)?;
        let out = &port::curve_midpoint(piece)?;
        wire::write_value(w, out, &S_CURVE_MIDPOINT_OUT)?;
        Ok(())
    })
}

static S_DRAG_CURVE_0: wire::Schema = wire::Schema::Dyn;
static S_DRAG_CURVE_1: wire::Schema = wire::Schema::Dyn;
static S_DRAG_CURVE_OUT: wire::Schema = wire::Schema::Dyn;

/// `dragCurve` over the binary wire.
#[napi(js_name = "dragCurveWire")]
pub fn drag_curve_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handles: serde_json::Value = wire::read_value(r, &S_DRAG_CURVE_0)?;
        let delta: serde_json::Value = wire::read_value(r, &S_DRAG_CURVE_1)?;
        let out = &port::drag_curve(handles, delta)?;
        wire::write_value(w, out, &S_DRAG_CURVE_OUT)?;
        Ok(())
    })
}

static S_SIMPLIFY_0: wire::Schema = wire::Schema::Dyn;
static S_SIMPLIFY_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
]));

/// `simplify` over the binary wire.
#[napi(js_name = "simplifyWire")]
pub fn simplify_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let points: serde_json::Value = wire::read_value(r, &S_SIMPLIFY_0)?;
        let out = &port::simplify(points)?;
        wire::write_value(w, out, &S_SIMPLIFY_OUT)?;
        Ok(())
    })
}

static S_ELBOW_ROUTE_0: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_ROUTE_1: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_ROUTE_2: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_ROUTE_3: wire::Schema = wire::Schema::Dyn;
static S_ELBOW_ROUTE_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
        (
            "from",
            wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
        ),
        (
            "to",
            wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
        ),
        (
            "handleFrom",
            wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
        ),
        (
            "handleTo",
            wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
        ),
    ])));

/// `elbowRoute` over the binary wire.
#[napi(js_name = "elbowRouteWire")]
pub fn elbow_route_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_ELBOW_ROUTE_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_ELBOW_ROUTE_1)?;
        let sides: serde_json::Value = wire::read_value(r, &S_ELBOW_ROUTE_2)?;
        let gaps: serde_json::Value = wire::read_value(r, &S_ELBOW_ROUTE_3)?;
        let out = &port::elbow_route(start, end, sides, gaps)?;
        wire::write_value(w, out, &S_ELBOW_ROUTE_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_END_GAP_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_END_GAP_1: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_END_GAP_2: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_END_GAP_OUT: wire::Schema = wire::Schema::Num;

/// `connectorEndGap` over the binary wire.
#[napi(js_name = "connectorEndGapWire")]
pub fn connector_end_gap_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let end: serde_json::Value = wire::read_value(r, &S_CONNECTOR_END_GAP_0)?;
        let stroke_weight: serde_json::Value = wire::read_value(r, &S_CONNECTOR_END_GAP_1)?;
        let at: serde_json::Value = wire::read_value(r, &S_CONNECTOR_END_GAP_2)?;
        let out = &port::connector_end_gap(end, stroke_weight, at)?;
        wire::write_value(w, out, &S_CONNECTOR_END_GAP_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_LABEL_POSITION_AT_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_LABEL_POSITION_AT_1: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_LABEL_POSITION_AT_2: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_LABEL_POSITION_AT_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[
        ("section", wire::Schema::Str16),
        ("offset", wire::Schema::Num),
        ("offAxis", wire::Schema::Str16),
    ]));

/// `connectorLabelPositionAt` over the binary wire.
#[napi(js_name = "connectorLabelPositionAtWire")]
pub fn connector_label_position_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_CONNECTOR_LABEL_POSITION_AT_0)?;
        let size: serde_json::Value = wire::read_value(r, &S_CONNECTOR_LABEL_POSITION_AT_1)?;
        let point: serde_json::Value = wire::read_value(r, &S_CONNECTOR_LABEL_POSITION_AT_2)?;
        let out = &port::connector_label_position_at(pieces, size, point)?;
        wire::write_value(w, out, &S_CONNECTOR_LABEL_POSITION_AT_OUT)?;
        Ok(())
    })
}

static S_PLACE_CONNECTOR_LABEL_0: wire::Schema = wire::Schema::Dyn;
static S_PLACE_CONNECTOR_LABEL_1: wire::Schema = wire::Schema::Dyn;
static S_PLACE_CONNECTOR_LABEL_2: wire::Schema = wire::Schema::Dyn;
static S_PLACE_CONNECTOR_LABEL_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "pieces",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("from", wire::Schema::Dyn),
            ("to", wire::Schema::Dyn),
            ("handleFrom", wire::Schema::Dyn),
            ("handleTo", wire::Schema::Dyn),
        ])),
    ),
    (
        "plate",
        wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("width", wire::Schema::Num),
            ("height", wire::Schema::Num),
        ]),
    ),
]));

/// `placeConnectorLabel` over the binary wire.
#[napi(js_name = "placeConnectorLabelWire")]
pub fn place_connector_label_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_PLACE_CONNECTOR_LABEL_0)?;
        let plate_size: serde_json::Value = wire::read_value(r, &S_PLACE_CONNECTOR_LABEL_1)?;
        let position: serde_json::Value = wire::read_value(r, &S_PLACE_CONNECTOR_LABEL_2)?;
        let out = &port::place_connector_label(pieces, plate_size, position)?;
        wire::write_value(w, out, &S_PLACE_CONNECTOR_LABEL_OUT)?;
        Ok(())
    })
}

static S_ALONG_0: wire::Schema = wire::Schema::Dyn;
static S_ALONG_1: wire::Schema = wire::Schema::Dyn;
static S_ALONG_2: wire::Schema = wire::Schema::Dyn;
static S_ALONG_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `along` over the binary wire.
#[napi(js_name = "alongWire")]
pub fn along_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let point: serde_json::Value = wire::read_value(r, &S_ALONG_0)?;
        let direction: serde_json::Value = wire::read_value(r, &S_ALONG_1)?;
        let distance: serde_json::Value = wire::read_value(r, &S_ALONG_2)?;
        let out = &port::along(point, direction, distance)?;
        wire::write_value(w, out, &S_ALONG_OUT)?;
        Ok(())
    })
}

static S_IS_STRAIGHT_0: wire::Schema = wire::Schema::Dyn;
static S_IS_STRAIGHT_OUT: wire::Schema = wire::Schema::Bool;

/// `isStraight` over the binary wire.
#[napi(js_name = "isStraightWire")]
pub fn is_straight_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_IS_STRAIGHT_0)?;
        let out = &port::is_straight(piece)?;
        wire::write_value(w, out, &S_IS_STRAIGHT_OUT)?;
        Ok(())
    })
}

static S_STRAIGHT_PIECES_0: wire::Schema = wire::Schema::Dyn;
static S_STRAIGHT_PIECES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "from",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "to",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleFrom",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleTo",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));

/// `straightPieces` over the binary wire.
#[napi(js_name = "straightPiecesWire")]
pub fn straight_pieces_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let points: serde_json::Value = wire::read_value(r, &S_STRAIGHT_PIECES_0)?;
        let out = &port::straight_pieces(points)?;
        wire::write_value(w, out, &S_STRAIGHT_PIECES_OUT)?;
        Ok(())
    })
}

static S_PIECE_LENGTH_0: wire::Schema = wire::Schema::Dyn;
static S_PIECE_LENGTH_OUT: wire::Schema = wire::Schema::Num;

/// `pieceLength` over the binary wire.
#[napi(js_name = "pieceLengthWire")]
pub fn piece_length_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_PIECE_LENGTH_0)?;
        let out = &port::piece_length(piece)?;
        wire::write_value(w, out, &S_PIECE_LENGTH_OUT)?;
        Ok(())
    })
}

static S_POINT_AT_0: wire::Schema = wire::Schema::Dyn;
static S_POINT_AT_1: wire::Schema = wire::Schema::Dyn;
static S_POINT_AT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `pointAt` over the binary wire.
#[napi(js_name = "pointAtWire")]
pub fn point_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_POINT_AT_0)?;
        let t: serde_json::Value = wire::read_value(r, &S_POINT_AT_1)?;
        let out = &port::point_at(piece, t)?;
        wire::write_value(w, out, &S_POINT_AT_OUT)?;
        Ok(())
    })
}

static S_SUB_PIECE_0: wire::Schema = wire::Schema::Dyn;
static S_SUB_PIECE_1: wire::Schema = wire::Schema::Dyn;
static S_SUB_PIECE_2: wire::Schema = wire::Schema::Dyn;
static S_SUB_PIECE_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "from",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "to",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleFrom",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleTo",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]);

/// `subPiece` over the binary wire.
#[napi(js_name = "subPieceWire")]
pub fn sub_piece_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let piece: serde_json::Value = wire::read_value(r, &S_SUB_PIECE_0)?;
        let t0: serde_json::Value = wire::read_value(r, &S_SUB_PIECE_1)?;
        let t1: serde_json::Value = wire::read_value(r, &S_SUB_PIECE_2)?;
        let out = &port::sub_piece(piece, t0, t1)?;
        wire::write_value(w, out, &S_SUB_PIECE_OUT)?;
        Ok(())
    })
}

static S_EXIT_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_EXIT_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_EXIT_POINT_2: wire::Schema = wire::Schema::Dyn;
static S_EXIT_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `exitPoint` over the binary wire.
#[napi(js_name = "exitPointWire")]
pub fn exit_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#box: serde_json::Value = wire::read_value(r, &S_EXIT_POINT_0)?;
        let from: serde_json::Value = wire::read_value(r, &S_EXIT_POINT_1)?;
        let toward: serde_json::Value = wire::read_value(r, &S_EXIT_POINT_2)?;
        let out = &port::exit_point(r#box, from, toward)?;
        wire::write_value(w, out, &S_EXIT_POINT_OUT)?;
        Ok(())
    })
}

static S_PIECES_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_PIECES_BOUNDS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]);

/// `piecesBounds` over the binary wire.
#[napi(js_name = "piecesBoundsWire")]
pub fn pieces_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_PIECES_BOUNDS_0)?;
        let out = &port::pieces_bounds(pieces)?;
        wire::write_value(w, out, &S_PIECES_BOUNDS_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_NETWORK_2: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `connectorNetwork` over the binary wire.
#[napi(js_name = "connectorNetworkWire")]
pub fn connector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let pieces: serde_json::Value = wire::read_value(r, &S_CONNECTOR_NETWORK_0)?;
        let origin: serde_json::Value = wire::read_value(r, &S_CONNECTOR_NETWORK_1)?;
        let caps: serde_json::Value = wire::read_value(r, &S_CONNECTOR_NETWORK_2)?;
        let out = &port::connector_network(pieces, origin, caps)?;
        wire::write_value(w, out, &S_CONNECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_ROUTE_CONNECTOR_0: wire::Schema = wire::Schema::Dyn;
static S_ROUTE_CONNECTOR_1: wire::Schema = wire::Schema::Dyn;
static S_ROUTE_CONNECTOR_2: wire::Schema = wire::Schema::Dyn;
static S_ROUTE_CONNECTOR_3: wire::Schema = wire::Schema::Dyn;
static S_ROUTE_CONNECTOR_4: wire::Schema = wire::Schema::Dyn;
static S_ROUTE_CONNECTOR_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "from",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "to",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleFrom",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "handleTo",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));

/// `routeConnector` over the binary wire.
#[napi(js_name = "routeConnectorWire")]
pub fn route_connector_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let line_type: serde_json::Value = wire::read_value(r, &S_ROUTE_CONNECTOR_0)?;
        let start: serde_json::Value = wire::read_value(r, &S_ROUTE_CONNECTOR_1)?;
        let end: serde_json::Value = wire::read_value(r, &S_ROUTE_CONNECTOR_2)?;
        let stroke_weight: serde_json::Value = wire::read_value(r, &S_ROUTE_CONNECTOR_3)?;
        let controls: serde_json::Value = wire::read_value(r, &S_ROUTE_CONNECTOR_4)?;
        let out = &port::route_connector(line_type, start, end, stroke_weight, controls)?;
        wire::write_value(w, out, &S_ROUTE_CONNECTOR_OUT)?;
        Ok(())
    })
}

static S_SIDE_MIDPOINT_0: wire::Schema = wire::Schema::Dyn;
static S_SIDE_MIDPOINT_1: wire::Schema = wire::Schema::Dyn;
static S_SIDE_MIDPOINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `sideMidpoint` over the binary wire.
#[napi(js_name = "sideMidpointWire")]
pub fn side_midpoint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#box: serde_json::Value = wire::read_value(r, &S_SIDE_MIDPOINT_0)?;
        let side: serde_json::Value = wire::read_value(r, &S_SIDE_MIDPOINT_1)?;
        let out = &port::side_midpoint(r#box, side)?;
        wire::write_value(w, out, &S_SIDE_MIDPOINT_OUT)?;
        Ok(())
    })
}

static S_OPPOSITE_0: wire::Schema = wire::Schema::Dyn;
static S_OPPOSITE_OUT: wire::Schema = wire::Schema::Str16;

/// `opposite` over the binary wire.
#[napi(js_name = "oppositeWire")]
pub fn opposite_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let side: serde_json::Value = wire::read_value(r, &S_OPPOSITE_0)?;
        let out = &port::opposite(side)?;
        wire::write_value(w, out, &S_OPPOSITE_OUT)?;
        Ok(())
    })
}

static S_SIDES_FOR_0: wire::Schema = wire::Schema::Dyn;
static S_SIDES_FOR_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Str16);

/// `sidesFor` over the binary wire.
#[napi(js_name = "sidesForWire")]
pub fn sides_for_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let magnet: serde_json::Value = wire::read_value(r, &S_SIDES_FOR_0)?;
        let out = &port::sides_for(magnet)?;
        wire::write_value(w, out, &S_SIDES_FOR_OUT)?;
        Ok(())
    })
}

static S_ATTACHMENT_0: wire::Schema = wire::Schema::Dyn;
static S_ATTACHMENT_1: wire::Schema = wire::Schema::Dyn;
static S_ATTACHMENT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `attachment` over the binary wire.
#[napi(js_name = "attachmentWire")]
pub fn attachment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let end: serde_json::Value = wire::read_value(r, &S_ATTACHMENT_0)?;
        let side: serde_json::Value = wire::read_value(r, &S_ATTACHMENT_1)?;
        let out = &port::attachment(end, side)?;
        wire::write_value(w, out, &S_ATTACHMENT_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_SIDES_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_SIDES_1: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_SIDES_OUT: wire::Schema = wire::Schema::Dyn;

/// `connectorSides` over the binary wire.
#[napi(js_name = "connectorSidesWire")]
pub fn connector_sides_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_CONNECTOR_SIDES_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_CONNECTOR_SIDES_1)?;
        let out = &port::connector_sides(start, end)?;
        wire::write_value(w, out, &S_CONNECTOR_SIDES_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_DASH_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_DASH_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `connectorDash` over the binary wire.
#[napi(js_name = "connectorDashWire")]
pub fn connector_dash_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weight: serde_json::Value = wire::read_value(r, &S_CONNECTOR_DASH_0)?;
        let out = &port::connector_dash(weight)?;
        wire::write_value(w, out, &S_CONNECTOR_DASH_OUT)?;
        Ok(())
    })
}

static S_CONNECTOR_STROKE_0: wire::Schema = wire::Schema::Dyn;
static S_CONNECTOR_STROKE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("weight", wire::Schema::Num),
    ("align", wire::Schema::Str16),
    ("cap", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("join", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "dashPattern",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Num)),
    ),
]);

/// `connectorStroke` over the binary wire.
#[napi(js_name = "connectorStrokeWire")]
pub fn connector_stroke_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_CONNECTOR_STROKE_0)?;
        let out = &port::connector_stroke(color)?;
        wire::write_value(w, out, &S_CONNECTOR_STROKE_OUT)?;
        Ok(())
    })
}

static S_FREE_ENDPOINT_0: wire::Schema = wire::Schema::Dyn;
static S_FREE_ENDPOINT_1: wire::Schema = wire::Schema::Dyn;
static S_FREE_ENDPOINT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("magnet", wire::Schema::Str16),
    (
        "position",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]);

/// `freeEndpoint` over the binary wire.
#[napi(js_name = "freeEndpointWire")]
pub fn free_endpoint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: serde_json::Value = wire::read_value(r, &S_FREE_ENDPOINT_0)?;
        let y: serde_json::Value = wire::read_value(r, &S_FREE_ENDPOINT_1)?;
        let out = &port::free_endpoint(x, y)?;
        wire::write_value(w, out, &S_FREE_ENDPOINT_OUT)?;
        Ok(())
    })
}

static S_BOUND_ENDPOINT_0: wire::Schema = wire::Schema::Dyn;
static S_BOUND_ENDPOINT_1: wire::Schema = wire::Schema::Dyn;
static S_BOUND_ENDPOINT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("nodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("magnet", wire::Schema::Str16),
    (
        "position",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]);

/// `boundEndpoint` over the binary wire.
#[napi(js_name = "boundEndpointWire")]
pub fn bound_endpoint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node_id: serde_json::Value = wire::read_value(r, &S_BOUND_ENDPOINT_0)?;
        let magnet: serde_json::Value = wire::read_value(r, &S_BOUND_ENDPOINT_1)?;
        let out = &port::bound_endpoint(node_id, magnet)?;
        wire::write_value(w, out, &S_BOUND_ENDPOINT_OUT)?;
        Ok(())
    })
}
