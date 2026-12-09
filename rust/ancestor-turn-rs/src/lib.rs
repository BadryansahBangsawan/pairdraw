//! JS bindings for `packages/scene-graph/src/ancestor-turn.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `degToRad`.
#[napi(js_name = "degToRad")]
pub fn deg_to_rad(degrees: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::deg_to_rad(degrees)?;
        Ok(out)
    })
}

/// `rotatePoint`.
#[napi(js_name = "rotatePoint")]
pub fn rotate_point(px: f64, py: f64, cx: f64, cy: f64, rad: f64) -> napi::Result<String> {
    run(move || {
        let out = port::rotate_point(px, py, cx, cy, rad)?;
        crate::js::to_json(&out)
    })
}

/// `isTurned`.
#[napi(js_name = "isTurned")]
pub fn is_turned(node: String) -> napi::Result<bool> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::is_turned(node)?;
        Ok(out)
    })
}

/// `transformLocalPoint`.
#[napi(js_name = "transformLocalPoint")]
pub fn transform_local_point(node: String, point: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let point = crate::js::from_json(&point)?;
        let out = port::transform_local_point(node, point)?;
        crate::js::to_json(&out)
    })
}

/// `unturnedTopLeft`.
#[napi(js_name = "unturnedTopLeft")]
pub fn unturned_top_left(node: String, origin: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let origin = crate::js::from_json(&origin)?;
        let out = port::unturned_top_left(node, origin)?;
        crate::js::to_json(&out)
    })
}

/// `childrenTurn`.
#[napi(js_name = "childrenTurn")]
pub fn children_turn(node: String, ancestors: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let ancestors = crate::js::from_json(&ancestors)?;
        let out = port::children_turn(node, ancestors)?;
        crate::js::to_json(&out)
    })
}

/// `turnedLocalPoint`.
#[napi(js_name = "turnedLocalPoint")]
pub fn turned_local_point(node: String, point: String, ancestors: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let point = crate::js::from_json(&point)?;
        let ancestors = crate::js::from_json(&ancestors)?;
        let out = port::turned_local_point(node, point, ancestors)?;
        crate::js::to_json(&out)
    })
}

/// `transformedLocalBounds`.
#[napi(js_name = "transformedLocalBounds")]
pub fn transformed_local_bounds(
    node: String,
    local: String,
    abs: String,
    ancestors: String,
) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let local = crate::js::from_json(&local)?;
        let abs = crate::js::from_json(&abs)?;
        let ancestors = crate::js::from_json(&ancestors)?;
        let out = port::transformed_local_bounds(node, local, abs, ancestors)?;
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

/// `degToRad` over the binary wire.
#[napi(js_name = "degToRadWire")]
pub fn deg_to_rad_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let degrees: f64 = r.f64()?;
        let out = &port::deg_to_rad(degrees)?;
        w.f64(*out);
        Ok(())
    })
}

static S_ROTATE_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `rotatePoint` over the binary wire.
#[napi(js_name = "rotatePointWire")]
pub fn rotate_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let px: f64 = r.f64()?;
        let py: f64 = r.f64()?;
        let cx: f64 = r.f64()?;
        let cy: f64 = r.f64()?;
        let rad: f64 = r.f64()?;
        let out = &port::rotate_point(px, py, cx, cy, rad)?;
        wire::write_value(w, out, &S_ROTATE_POINT_OUT)?;
        Ok(())
    })
}

static S_IS_TURNED_0: wire::Schema = wire::Schema::Dyn;

/// `isTurned` over the binary wire.
#[napi(js_name = "isTurnedWire")]
pub fn is_turned_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_IS_TURNED_0)?;
        let out = &port::is_turned(node)?;
        w.bool(*out);
        Ok(())
    })
}

static S_TRANSFORM_LOCAL_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_LOCAL_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_LOCAL_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `transformLocalPoint` over the binary wire.
#[napi(js_name = "transformLocalPointWire")]
pub fn transform_local_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_TRANSFORM_LOCAL_POINT_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_TRANSFORM_LOCAL_POINT_1)?;
        let out = &port::transform_local_point(node, point)?;
        wire::write_value(w, out, &S_TRANSFORM_LOCAL_POINT_OUT)?;
        Ok(())
    })
}

static S_UNTURNED_TOP_LEFT_0: wire::Schema = wire::Schema::Dyn;
static S_UNTURNED_TOP_LEFT_1: wire::Schema = wire::Schema::Dyn;
static S_UNTURNED_TOP_LEFT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `unturnedTopLeft` over the binary wire.
#[napi(js_name = "unturnedTopLeftWire")]
pub fn unturned_top_left_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_UNTURNED_TOP_LEFT_0)?;
        let origin: serde_json::Value = wire::read_value(r, &S_UNTURNED_TOP_LEFT_1)?;
        let out = &port::unturned_top_left(node, origin)?;
        wire::write_value(w, out, &S_UNTURNED_TOP_LEFT_OUT)?;
        Ok(())
    })
}

static S_CHILDREN_TURN_0: wire::Schema = wire::Schema::Dyn;
static S_CHILDREN_TURN_1: wire::Schema = wire::Schema::Dyn;
static S_CHILDREN_TURN_OUT: wire::Schema = wire::Schema::Dyn;

/// `childrenTurn` over the binary wire.
#[napi(js_name = "childrenTurnWire")]
pub fn children_turn_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_CHILDREN_TURN_0)?;
        let ancestors: serde_json::Value = wire::read_value(r, &S_CHILDREN_TURN_1)?;
        let out = &port::children_turn(node, ancestors)?;
        wire::write_value(w, out, &S_CHILDREN_TURN_OUT)?;
        Ok(())
    })
}

static S_TURNED_LOCAL_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_TURNED_LOCAL_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_TURNED_LOCAL_POINT_2: wire::Schema = wire::Schema::Dyn;
static S_TURNED_LOCAL_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `turnedLocalPoint` over the binary wire.
#[napi(js_name = "turnedLocalPointWire")]
pub fn turned_local_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_TURNED_LOCAL_POINT_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_TURNED_LOCAL_POINT_1)?;
        let ancestors: serde_json::Value = wire::read_value(r, &S_TURNED_LOCAL_POINT_2)?;
        let out = &port::turned_local_point(node, point, ancestors)?;
        wire::write_value(w, out, &S_TURNED_LOCAL_POINT_OUT)?;
        Ok(())
    })
}

static S_TRANSFORMED_LOCAL_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORMED_LOCAL_BOUNDS_1: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORMED_LOCAL_BOUNDS_2: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORMED_LOCAL_BOUNDS_3: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORMED_LOCAL_BOUNDS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("minX", wire::Schema::Num),
    ("minY", wire::Schema::Num),
    ("maxX", wire::Schema::Num),
    ("maxY", wire::Schema::Num),
]);

/// `transformedLocalBounds` over the binary wire.
#[napi(js_name = "transformedLocalBoundsWire")]
pub fn transformed_local_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_TRANSFORMED_LOCAL_BOUNDS_0)?;
        let local: serde_json::Value = wire::read_value(r, &S_TRANSFORMED_LOCAL_BOUNDS_1)?;
        let abs: serde_json::Value = wire::read_value(r, &S_TRANSFORMED_LOCAL_BOUNDS_2)?;
        let ancestors: serde_json::Value = wire::read_value(r, &S_TRANSFORMED_LOCAL_BOUNDS_3)?;
        let out = &port::transformed_local_bounds(node, local, abs, ancestors)?;
        wire::write_value(w, out, &S_TRANSFORMED_LOCAL_BOUNDS_OUT)?;
        Ok(())
    })
}
