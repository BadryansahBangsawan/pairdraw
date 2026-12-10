//! JS bindings for `packages/core/src/geometry/handles/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isWholeArc`.
#[napi(js_name = "isWholeArc")]
pub fn is_whole_arc(arc: String) -> napi::Result<bool> {
    run(move || {
        let arc = crate::js::from_json(&arc)?;
        let out = port::is_whole_arc(arc)?;
        Ok(out)
    })
}

/// `arcFieldValue`.
#[napi(js_name = "arcFieldValue")]
pub fn arc_field_value(arc: String, field: String) -> napi::Result<f64> {
    run(move || {
        let arc = crate::js::from_json(&arc)?;
        let out = port::arc_field_value(arc, field)?;
        Ok(out)
    })
}

/// `arcWithField`.
#[napi(js_name = "arcWithField")]
pub fn arc_with_field(arc: String, field: String, value: f64) -> napi::Result<String> {
    run(move || {
        let arc = crate::js::from_json(&arc)?;
        let out = port::arc_with_field(arc, field, value)?;
        crate::js::to_json(&out)
    })
}

/// `hitTestShapeHandles`.
#[napi(js_name = "hitTestShapeHandles")]
pub fn hit_test_shape_handles(handles: String, screen: String) -> napi::Result<String> {
    run(move || {
        let handles = crate::js::from_json(&handles)?;
        let screen = crate::js::from_json(&screen)?;
        let out = port::hit_test_shape_handles(handles, screen)?;
        crate::js::to_json(&out)
    })
}

/// `isArcHandle`.
#[napi(js_name = "isArcHandle")]
pub fn is_arc_handle(handle: String) -> napi::Result<bool> {
    run(move || {
        let handle = crate::js::from_json(&handle)?;
        let out = port::is_arc_handle(handle)?;
        Ok(out)
    })
}

/// `isRadiusHandle`.
#[napi(js_name = "isRadiusHandle")]
pub fn is_radius_handle(handle: String) -> napi::Result<bool> {
    run(move || {
        let handle = crate::js::from_json(&handle)?;
        let out = port::is_radius_handle(handle)?;
        Ok(out)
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

static S_IS_WHOLE_ARC_0: wire::Schema = wire::Schema::Dyn;

/// `isWholeArc` over the binary wire.
#[napi(js_name = "isWholeArcWire")]
pub fn is_whole_arc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arc: serde_json::Value = wire::read_value(r, &S_IS_WHOLE_ARC_0)?;
        let out = &port::is_whole_arc(arc)?;
        w.bool(*out);
        Ok(())
    })
}

static S_ARC_FIELD_VALUE_0: wire::Schema = wire::Schema::Dyn;

/// `arcFieldValue` over the binary wire.
#[napi(js_name = "arcFieldValueWire")]
pub fn arc_field_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arc: serde_json::Value = wire::read_value(r, &S_ARC_FIELD_VALUE_0)?;
        let field: String = r.string16()?;
        let out = &port::arc_field_value(arc, field)?;
        w.f64(*out);
        Ok(())
    })
}

static S_ARC_WITH_FIELD_0: wire::Schema = wire::Schema::Dyn;
static S_ARC_WITH_FIELD_OUT: wire::Schema = wire::Schema::Obj(&[
    ("startingAngle", wire::Schema::Num),
    ("endingAngle", wire::Schema::Num),
    ("innerRadius", wire::Schema::Num),
]);

/// `arcWithField` over the binary wire.
#[napi(js_name = "arcWithFieldWire")]
pub fn arc_with_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arc: serde_json::Value = wire::read_value(r, &S_ARC_WITH_FIELD_0)?;
        let field: String = r.string16()?;
        let value: f64 = r.f64()?;
        let out = &port::arc_with_field(arc, field, value)?;
        wire::write_value(w, out, &S_ARC_WITH_FIELD_OUT)?;
        Ok(())
    })
}

static S_HIT_TEST_SHAPE_HANDLES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("handle", wire::Schema::Dyn),
    (
        "point",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));
static S_HIT_TEST_SHAPE_HANDLES_1: wire::Schema = wire::Schema::Dyn;

/// `hitTestShapeHandles` over the binary wire.
#[napi(js_name = "hitTestShapeHandlesWire")]
pub fn hit_test_shape_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handles: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_HIT_TEST_SHAPE_HANDLES_0.inner()))?;
        let screen: serde_json::Value = wire::read_value(r, &S_HIT_TEST_SHAPE_HANDLES_1)?;
        let out = &port::hit_test_shape_handles(handles, screen)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_IS_ARC_HANDLE_0: wire::Schema = wire::Schema::Dyn;

/// `isArcHandle` over the binary wire.
#[napi(js_name = "isArcHandleWire")]
pub fn is_arc_handle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handle: serde_json::Value = wire::read_value(r, &S_IS_ARC_HANDLE_0)?;
        let out = &port::is_arc_handle(handle)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_IS_RADIUS_HANDLE_0: wire::Schema = wire::Schema::Dyn;

/// `isRadiusHandle` over the binary wire.
#[napi(js_name = "isRadiusHandleWire")]
pub fn is_radius_handle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handle: serde_json::Value = wire::read_value(r, &S_IS_RADIUS_HANDLE_0)?;
        let out = &port::is_radius_handle(handle)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}
