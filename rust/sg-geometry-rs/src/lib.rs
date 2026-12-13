//! JS bindings for `packages/scene-graph/src/geometry.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `radToDeg`.
#[napi(js_name = "radToDeg")]
pub fn rad_to_deg(radians: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::rad_to_deg(radians)?;
        Ok(out)
    })
}

/// `rotatedCorners`.
#[napi(js_name = "rotatedCorners")]
pub fn rotated_corners(
    cx: String,
    cy: String,
    hw: String,
    hh: String,
    rotation_deg: String,
) -> napi::Result<String> {
    run(move || {
        let cx = crate::js::from_json(&cx)?;
        let cy = crate::js::from_json(&cy)?;
        let hw = crate::js::from_json(&hw)?;
        let hh = crate::js::from_json(&hh)?;
        let rotation_deg = crate::js::from_json(&rotation_deg)?;
        let out = port::rotated_corners(cx, cy, hw, hh, rotation_deg)?;
        crate::js::to_json(&out)
    })
}

/// `rotatedBBox`.
#[napi(js_name = "rotatedBBox")]
pub fn rotated_b_box(
    x: String,
    y: String,
    w: String,
    h: String,
    rotation_deg: String,
) -> napi::Result<String> {
    run(move || {
        let x = crate::js::from_json(&x)?;
        let y = crate::js::from_json(&y)?;
        let w = crate::js::from_json(&w)?;
        let h = crate::js::from_json(&h)?;
        let rotation_deg = crate::js::from_json(&rotation_deg)?;
        let out = port::rotated_b_box(x, y, w, h, rotation_deg)?;
        crate::js::to_json(&out)
    })
}

/// `strokeOverflow`.
#[napi(js_name = "strokeOverflow")]
pub fn stroke_overflow(
    strokes: String,
    fallback_cap: String,
    network: String,
    shape: String,
) -> napi::Result<f64> {
    run(move || {
        let strokes = crate::js::from_json(&strokes)?;
        let fallback_cap = crate::js::from_json(&fallback_cap)?;
        let network = crate::js::from_json(&network)?;
        let shape = crate::js::from_json(&shape)?;
        let out = port::stroke_overflow(strokes, fallback_cap, network, shape)?;
        Ok(out)
    })
}

/// `blurSigma`.
#[napi(js_name = "blurSigma")]
pub fn blur_sigma(radius: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::blur_sigma(radius)?;
        Ok(out)
    })
}

/// `blurRadiusForSigma`.
#[napi(js_name = "blurRadiusForSigma")]
pub fn blur_radius_for_sigma(sigma: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::blur_radius_for_sigma(sigma)?;
        Ok(out)
    })
}

/// `unionVisualBounds`.
#[napi(js_name = "unionVisualBounds")]
pub fn union_visual_bounds(a: String, b: String) -> napi::Result<String> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::union_visual_bounds(a, b)?;
        crate::js::to_json(&out)
    })
}

/// `intersectVisualBounds`.
#[napi(js_name = "intersectVisualBounds")]
pub fn intersect_visual_bounds(a: String, b: String) -> napi::Result<String> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::intersect_visual_bounds(a, b)?;
        crate::js::to_json(&out)
    })
}

/// `geometryCommandCoordCount`.
#[napi(js_name = "geometryCommandCoordCount")]
pub fn geometry_command_coord_count(command: f64) -> napi::Result<Option<f64>> {
    run(move || {
        let out = port::geometry_command_coord_count(command)?;
        Ok(out)
    })
}

/// `geometryBlobBounds`.
#[napi(js_name = "geometryBlobBounds")]
pub fn geometry_blob_bounds(paths: String) -> napi::Result<String> {
    run(move || {
        let paths = crate::js::from_json(&paths)?;
        let out = port::geometry_blob_bounds(paths)?;
        crate::js::to_json(&out)
    })
}

/// `geometryBlobPolylines`.
#[napi(js_name = "geometryBlobPolylines")]
pub fn geometry_blob_polylines(paths: String, curve_steps: String) -> napi::Result<String> {
    run(move || {
        let paths = crate::js::from_json(&paths)?;
        let curve_steps = crate::js::from_json(&curve_steps)?;
        let out = port::geometry_blob_polylines(paths, curve_steps)?;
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

/// `radToDeg` over the binary wire.
#[napi(js_name = "radToDegWire")]
pub fn rad_to_deg_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let radians: f64 = r.f64()?;
        let out = &port::rad_to_deg(radians)?;
        w.f64(*out);
        Ok(())
    })
}

static S_ROTATED_CORNERS_0: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_CORNERS_1: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_CORNERS_2: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_CORNERS_3: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_CORNERS_4: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_CORNERS_OUT: wire::Schema = wire::Schema::Dyn;

/// `rotatedCorners` over the binary wire.
#[napi(js_name = "rotatedCornersWire")]
pub fn rotated_corners_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let cx: serde_json::Value = wire::read_value(r, &S_ROTATED_CORNERS_0)?;
        let cy: serde_json::Value = wire::read_value(r, &S_ROTATED_CORNERS_1)?;
        let hw: serde_json::Value = wire::read_value(r, &S_ROTATED_CORNERS_2)?;
        let hh: serde_json::Value = wire::read_value(r, &S_ROTATED_CORNERS_3)?;
        let rotation_deg: serde_json::Value = wire::read_value(r, &S_ROTATED_CORNERS_4)?;
        let out = &port::rotated_corners(cx, cy, hw, hh, rotation_deg)?;
        wire::write_value(w, out, &S_ROTATED_CORNERS_OUT)?;
        Ok(())
    })
}

static S_ROTATED_B_BOX_0: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_B_BOX_1: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_B_BOX_2: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_B_BOX_3: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_B_BOX_4: wire::Schema = wire::Schema::Dyn;
static S_ROTATED_B_BOX_OUT: wire::Schema = wire::Schema::Obj(&[
    ("left", wire::Schema::Num),
    ("right", wire::Schema::Num),
    ("top", wire::Schema::Num),
    ("bottom", wire::Schema::Num),
    ("centerX", wire::Schema::Num),
    ("centerY", wire::Schema::Num),
]);

/// `rotatedBBox` over the binary wire.
#[napi(js_name = "rotatedBBoxWire")]
pub fn rotated_b_box_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: serde_json::Value = wire::read_value(r, &S_ROTATED_B_BOX_0)?;
        let y: serde_json::Value = wire::read_value(r, &S_ROTATED_B_BOX_1)?;
        let w_: serde_json::Value = wire::read_value(r, &S_ROTATED_B_BOX_2)?;
        let h: serde_json::Value = wire::read_value(r, &S_ROTATED_B_BOX_3)?;
        let rotation_deg: serde_json::Value = wire::read_value(r, &S_ROTATED_B_BOX_4)?;
        let out = &port::rotated_b_box(x, y, w_, h, rotation_deg)?;
        wire::write_value(w, out, &S_ROTATED_B_BOX_OUT)?;
        Ok(())
    })
}

/// `strokeOverflow` over the binary wire.
#[napi(js_name = "strokeOverflowWire")]
pub fn stroke_overflow_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let strokes: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let fallback_cap: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let network: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let shape: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::stroke_overflow(strokes, fallback_cap, network, shape)?;
        w.f64(*out);
        Ok(())
    })
}

/// `blurSigma` over the binary wire.
#[napi(js_name = "blurSigmaWire")]
pub fn blur_sigma_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let radius: f64 = r.f64()?;
        let out = &port::blur_sigma(radius)?;
        w.f64(*out);
        Ok(())
    })
}

/// `blurRadiusForSigma` over the binary wire.
#[napi(js_name = "blurRadiusForSigmaWire")]
pub fn blur_radius_for_sigma_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sigma: f64 = r.f64()?;
        let out = &port::blur_radius_for_sigma(sigma)?;
        w.f64(*out);
        Ok(())
    })
}

static S_UNION_VISUAL_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_UNION_VISUAL_BOUNDS_1: wire::Schema = wire::Schema::Dyn;
static S_UNION_VISUAL_BOUNDS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("minX", wire::Schema::Num),
    ("minY", wire::Schema::Num),
    ("maxX", wire::Schema::Num),
    ("maxY", wire::Schema::Num),
]));

/// `unionVisualBounds` over the binary wire.
#[napi(js_name = "unionVisualBoundsWire")]
pub fn union_visual_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_UNION_VISUAL_BOUNDS_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_UNION_VISUAL_BOUNDS_1)?;
        let out = &port::union_visual_bounds(a, b)?;
        wire::write_value(w, out, &S_UNION_VISUAL_BOUNDS_OUT)?;
        Ok(())
    })
}

static S_INTERSECT_VISUAL_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_INTERSECT_VISUAL_BOUNDS_1: wire::Schema = wire::Schema::Dyn;
static S_INTERSECT_VISUAL_BOUNDS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("minX", wire::Schema::Num),
    ("minY", wire::Schema::Num),
    ("maxX", wire::Schema::Num),
    ("maxY", wire::Schema::Num),
]));

/// `intersectVisualBounds` over the binary wire.
#[napi(js_name = "intersectVisualBoundsWire")]
pub fn intersect_visual_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_INTERSECT_VISUAL_BOUNDS_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_INTERSECT_VISUAL_BOUNDS_1)?;
        let out = &port::intersect_visual_bounds(a, b)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_INTERSECT_VISUAL_BOUNDS_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `geometryCommandCoordCount` over the binary wire.
#[napi(js_name = "geometryCommandCoordCountWire")]
pub fn geometry_command_coord_count_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let command: f64 = r.f64()?;
        let out = &port::geometry_command_coord_count(command)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.f64(*x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_GEOMETRY_BLOB_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_GEOMETRY_BLOB_BOUNDS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]));

/// `geometryBlobBounds` over the binary wire.
#[napi(js_name = "geometryBlobBoundsWire")]
pub fn geometry_blob_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let paths: serde_json::Value = wire::read_value(r, &S_GEOMETRY_BLOB_BOUNDS_0)?;
        let out = &port::geometry_blob_bounds(paths)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_GEOMETRY_BLOB_BOUNDS_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_GEOMETRY_BLOB_POLYLINES_0: wire::Schema = wire::Schema::Dyn;
static S_GEOMETRY_BLOB_POLYLINES_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::List(&wire::Schema::Obj(&[
        ("x", wire::Schema::Num),
        ("y", wire::Schema::Num),
    ])));

/// `geometryBlobPolylines` over the binary wire.
#[napi(js_name = "geometryBlobPolylinesWire")]
pub fn geometry_blob_polylines_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let paths: serde_json::Value = wire::read_value(r, &S_GEOMETRY_BLOB_POLYLINES_0)?;
        let curve_steps: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::geometry_blob_polylines(paths, curve_steps)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.tag(1);
            w.count(x0.len());
            for x1 in x0.iter() {
                wire::write_value(w, x1, S_GEOMETRY_BLOB_POLYLINES_OUT.inner().inner())?;
            }
        }
        Ok(())
    })
}
