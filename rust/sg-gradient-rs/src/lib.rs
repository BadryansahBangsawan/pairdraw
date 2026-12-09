//! JS bindings for `packages/scene-graph/src/gradient.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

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

/// `meshPointCount`.
#[napi(js_name = "meshPointCount")]
pub fn mesh_point_count(columns: f64, rows: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::mesh_point_count(columns, rows)?;
        Ok(out)
    })
}

/// `isMeshFill`.
#[napi(js_name = "isMeshFill")]
pub fn is_mesh_fill(fill: String) -> napi::Result<bool> {
    run(move || {
        let fill = crate::js::from_json(&fill)?;
        let out = port::is_mesh_fill(fill)?;
        Ok(out)
    })
}

/// `defaultMeshPoints`.
#[napi(js_name = "defaultMeshPoints")]
pub fn default_mesh_points(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::default_mesh_points(color)?;
        crate::js::to_json(&out)
    })
}

/// `isGradientFill`.
#[napi(js_name = "isGradientFill")]
pub fn is_gradient_fill(r#type: String) -> napi::Result<bool> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let out = port::is_gradient_fill(r#type)?;
        Ok(out)
    })
}

/// `gradientTransformRows`.
#[napi(js_name = "gradientTransformRows")]
pub fn gradient_transform_rows(t: String) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let out = port::gradient_transform_rows(t)?;
        crate::js::to_json(&out)
    })
}

/// `defaultGradientStops`.
#[napi(js_name = "defaultGradientStops")]
pub fn default_gradient_stops(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::default_gradient_stops(color)?;
        crate::js::to_json(&out)
    })
}

/// `isIdentityGradientTransform`.
#[napi(js_name = "isIdentityGradientTransform")]
pub fn is_identity_gradient_transform(t: String) -> napi::Result<bool> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let out = port::is_identity_gradient_transform(t)?;
        Ok(out)
    })
}

/// `invertGradientTransform`.
#[napi(js_name = "invertGradientTransform")]
pub fn invert_gradient_transform(t: String) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let out = port::invert_gradient_transform(t)?;
        crate::js::to_json(&out)
    })
}

/// `applyGradientTransform`.
#[napi(js_name = "applyGradientTransform")]
pub fn apply_gradient_transform(t: String, point: String) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let point = crate::js::from_json(&point)?;
        let out = port::apply_gradient_transform(t, point)?;
        crate::js::to_json(&out)
    })
}

/// `gradientPoint`.
#[napi(js_name = "gradientPoint")]
pub fn gradient_point(t: String, point: String) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let point = crate::js::from_json(&point)?;
        let out = port::gradient_point(t, point)?;
        crate::js::to_json(&out)
    })
}

/// `linearGradientTransformFromAxes`.
#[napi(js_name = "linearGradientTransformFromAxes")]
pub fn linear_gradient_transform_from_axes(
    start: String,
    end: String,
    across: String,
) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let across = crate::js::from_json(&across)?;
        let out = port::linear_gradient_transform_from_axes(start, end, across)?;
        crate::js::to_json(&out)
    })
}

/// `linearGradientTransform`.
#[napi(js_name = "linearGradientTransform")]
pub fn linear_gradient_transform(
    start: String,
    end: String,
    width: Option<f64>,
    height: Option<f64>,
    ratio: String,
) -> napi::Result<String> {
    run(move || {
        let start = crate::js::from_json(&start)?;
        let end = crate::js::from_json(&end)?;
        let ratio = crate::js::from_json(&ratio)?;
        let out = port::linear_gradient_transform(start, end, width, height, ratio)?;
        crate::js::to_json(&out)
    })
}

/// `ellipticalGradientTransform`.
#[napi(js_name = "ellipticalGradientTransform")]
pub fn elliptical_gradient_transform(
    center: String,
    radius_x: String,
    radius_y: String,
) -> napi::Result<String> {
    run(move || {
        let center = crate::js::from_json(&center)?;
        let radius_x = crate::js::from_json(&radius_x)?;
        let radius_y = crate::js::from_json(&radius_y)?;
        let out = port::elliptical_gradient_transform(center, radius_x, radius_y)?;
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

/// `meshPointCount` over the binary wire.
#[napi(js_name = "meshPointCountWire")]
pub fn mesh_point_count_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let columns: f64 = r.f64()?;
        let rows: f64 = r.f64()?;
        let out = &port::mesh_point_count(columns, rows)?;
        w.f64(*out);
        Ok(())
    })
}

static S_IS_MESH_FILL_0: wire::Schema = wire::Schema::Dyn;

/// `isMeshFill` over the binary wire.
#[napi(js_name = "isMeshFillWire")]
pub fn is_mesh_fill_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let fill: serde_json::Value = wire::read_value(r, &S_IS_MESH_FILL_0)?;
        let out = &port::is_mesh_fill(fill)?;
        w.bool(*out);
        Ok(())
    })
}

static S_DEFAULT_MESH_POINTS_0: wire::Schema = wire::Schema::Dyn;
static S_DEFAULT_MESH_POINTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "position",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "color",
        wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ]),
    ),
]));

/// `defaultMeshPoints` over the binary wire.
#[napi(js_name = "defaultMeshPointsWire")]
pub fn default_mesh_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_DEFAULT_MESH_POINTS_0)?;
        let out = &port::default_mesh_points(color)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_DEFAULT_MESH_POINTS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_IS_GRADIENT_FILL_0: wire::Schema = wire::Schema::Dyn;

/// `isGradientFill` over the binary wire.
#[napi(js_name = "isGradientFillWire")]
pub fn is_gradient_fill_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: serde_json::Value = wire::read_value(r, &S_IS_GRADIENT_FILL_0)?;
        let out = &port::is_gradient_fill(r#type)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_GRADIENT_TRANSFORM_ROWS_0: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_TRANSFORM_ROWS_OUT: wire::Schema = wire::Schema::Dyn;

/// `gradientTransformRows` over the binary wire.
#[napi(js_name = "gradientTransformRowsWire")]
pub fn gradient_transform_rows_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_GRADIENT_TRANSFORM_ROWS_0)?;
        let out = &port::gradient_transform_rows(t)?;
        wire::write_value(w, out, &S_GRADIENT_TRANSFORM_ROWS_OUT)?;
        Ok(())
    })
}

static S_DEFAULT_GRADIENT_STOPS_0: wire::Schema = wire::Schema::Dyn;
static S_DEFAULT_GRADIENT_STOPS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "color",
        wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ]),
    ),
    ("position", wire::Schema::Num),
]));

/// `defaultGradientStops` over the binary wire.
#[napi(js_name = "defaultGradientStopsWire")]
pub fn default_gradient_stops_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_DEFAULT_GRADIENT_STOPS_0)?;
        let out = &port::default_gradient_stops(color)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_DEFAULT_GRADIENT_STOPS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_IS_IDENTITY_GRADIENT_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;

/// `isIdentityGradientTransform` over the binary wire.
#[napi(js_name = "isIdentityGradientTransformWire")]
pub fn is_identity_gradient_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_IS_IDENTITY_GRADIENT_TRANSFORM_0)?;
        let out = &port::is_identity_gradient_transform(t)?;
        w.bool(*out);
        Ok(())
    })
}

static S_INVERT_GRADIENT_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_INVERT_GRADIENT_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `invertGradientTransform` over the binary wire.
#[napi(js_name = "invertGradientTransformWire")]
pub fn invert_gradient_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_INVERT_GRADIENT_TRANSFORM_0)?;
        let out = &port::invert_gradient_transform(t)?;
        wire::write_value(w, out, &S_INVERT_GRADIENT_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_APPLY_GRADIENT_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_APPLY_GRADIENT_TRANSFORM_1: wire::Schema = wire::Schema::Dyn;
static S_APPLY_GRADIENT_TRANSFORM_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `applyGradientTransform` over the binary wire.
#[napi(js_name = "applyGradientTransformWire")]
pub fn apply_gradient_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_APPLY_GRADIENT_TRANSFORM_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_APPLY_GRADIENT_TRANSFORM_1)?;
        let out = &port::apply_gradient_transform(t, point)?;
        wire::write_value(w, out, &S_APPLY_GRADIENT_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_GRADIENT_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `gradientPoint` over the binary wire.
#[napi(js_name = "gradientPointWire")]
pub fn gradient_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_GRADIENT_POINT_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_GRADIENT_POINT_1)?;
        let out = &port::gradient_point(t, point)?;
        wire::write_value(w, out, &S_GRADIENT_POINT_OUT)?;
        Ok(())
    })
}

static S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_0: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_1: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_2: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `linearGradientTransformFromAxes` over the binary wire.
#[napi(js_name = "linearGradientTransformFromAxesWire")]
pub fn linear_gradient_transform_from_axes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value =
            wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_1)?;
        let across: serde_json::Value =
            wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_2)?;
        let out = &port::linear_gradient_transform_from_axes(start, end, across)?;
        wire::write_value(w, out, &S_LINEAR_GRADIENT_TRANSFORM_FROM_AXES_OUT)?;
        Ok(())
    })
}

static S_LINEAR_GRADIENT_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_1: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_4: wire::Schema = wire::Schema::Dyn;
static S_LINEAR_GRADIENT_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `linearGradientTransform` over the binary wire.
#[napi(js_name = "linearGradientTransformWire")]
pub fn linear_gradient_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let start: serde_json::Value = wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_0)?;
        let end: serde_json::Value = wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_1)?;
        let width: Option<f64> = r.opt_js(|r| r.f64())?;
        let height: Option<f64> = r.opt_js(|r| r.f64())?;
        let ratio: serde_json::Value = wire::read_value(r, &S_LINEAR_GRADIENT_TRANSFORM_4)?;
        let out = &port::linear_gradient_transform(start, end, width, height, ratio)?;
        wire::write_value(w, out, &S_LINEAR_GRADIENT_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_ELLIPTICAL_GRADIENT_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_ELLIPTICAL_GRADIENT_TRANSFORM_1: wire::Schema = wire::Schema::Dyn;
static S_ELLIPTICAL_GRADIENT_TRANSFORM_2: wire::Schema = wire::Schema::Dyn;
static S_ELLIPTICAL_GRADIENT_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `ellipticalGradientTransform` over the binary wire.
#[napi(js_name = "ellipticalGradientTransformWire")]
pub fn elliptical_gradient_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let center: serde_json::Value = wire::read_value(r, &S_ELLIPTICAL_GRADIENT_TRANSFORM_0)?;
        let radius_x: serde_json::Value = wire::read_value(r, &S_ELLIPTICAL_GRADIENT_TRANSFORM_1)?;
        let radius_y: serde_json::Value = wire::read_value(r, &S_ELLIPTICAL_GRADIENT_TRANSFORM_2)?;
        let out = &port::elliptical_gradient_transform(center, radius_x, radius_y)?;
        wire::write_value(w, out, &S_ELLIPTICAL_GRADIENT_TRANSFORM_OUT)?;
        Ok(())
    })
}
