//! JS bindings for `packages/core/src/canvas/shadows/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `strokeGrowsOutline`.
#[napi(js_name = "strokeGrowsOutline")]
pub fn stroke_grows_outline(outline: String) -> napi::Result<bool> {
    run(move || {
        let outline = crate::js::from_json(&outline)?;
        let out = port::stroke_grows_outline(outline)?;
        Ok(out)
    })
}

/// `paintCastsShadow`.
#[napi(js_name = "paintCastsShadow")]
pub fn paint_casts_shadow(paint: String) -> napi::Result<bool> {
    run(move || {
        let paint = crate::js::from_json(&paint)?;
        let out = port::paint_casts_shadow(paint)?;
        Ok(out)
    })
}

/// `strokeOutset`.
#[napi(js_name = "strokeOutset")]
pub fn stroke_outset(stroke: String) -> napi::Result<f64> {
    run(move || {
        let stroke = crate::js::from_json(&stroke)?;
        let out = port::stroke_outset(stroke)?;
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

static S_STROKE_GROWS_OUTLINE_0: wire::Schema = wire::Schema::Dyn;

/// `strokeGrowsOutline` over the binary wire.
#[napi(js_name = "strokeGrowsOutlineWire")]
pub fn stroke_grows_outline_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let outline: serde_json::Value = wire::read_value(r, &S_STROKE_GROWS_OUTLINE_0)?;
        let out = &port::stroke_grows_outline(outline)?;
        w.bool(*out);
        Ok(())
    })
}

static S_PAINT_CASTS_SHADOW_0: wire::Schema = wire::Schema::Dyn;

/// `paintCastsShadow` over the binary wire.
#[napi(js_name = "paintCastsShadowWire")]
pub fn paint_casts_shadow_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let paint: serde_json::Value = wire::read_value(r, &S_PAINT_CASTS_SHADOW_0)?;
        let out = &port::paint_casts_shadow(paint)?;
        w.bool(*out);
        Ok(())
    })
}

static S_STROKE_OUTSET_0: wire::Schema = wire::Schema::Dyn;

/// `strokeOutset` over the binary wire.
#[napi(js_name = "strokeOutsetWire")]
pub fn stroke_outset_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let stroke: serde_json::Value = wire::read_value(r, &S_STROKE_OUTSET_0)?;
        let out = &port::stroke_outset(stroke)?;
        w.f64(*out);
        Ok(())
    })
}
