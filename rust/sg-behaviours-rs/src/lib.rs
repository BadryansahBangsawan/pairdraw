//! JS bindings for `packages/scene-graph/src/behaviours/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isNumberRange`.
#[napi(js_name = "isNumberRange")]
pub fn is_number_range(settings: String) -> napi::Result<bool> {
    run(move || {
        let settings = crate::js::from_json(&settings)?;
        let out = port::is_number_range(settings)?;
        Ok(out)
    })
}

/// `guessOnOff`.
#[napi(js_name = "guessOnOff")]
pub fn guess_on_off(options: Vec<String>, explicit: String) -> napi::Result<String> {
    run(move || {
        let explicit = crate::js::from_json(&explicit)?;
        let out = port::guess_on_off(options, explicit)?;
        crate::js::to_json(&out)
    })
}

/// `booleanBinding`.
#[napi(js_name = "booleanBinding")]
pub fn boolean_binding(behaviour: String, value_id: String) -> napi::Result<String> {
    run(move || {
        let behaviour = crate::js::from_json(&behaviour)?;
        let out = port::boolean_binding(behaviour, value_id)?;
        crate::js::to_json(&out)
    })
}

/// `numberSettings`.
#[napi(js_name = "numberSettings")]
pub fn number_settings(behaviour: String, value_id: String) -> napi::Result<String> {
    run(move || {
        let behaviour = crate::js::from_json(&behaviour)?;
        let out = port::number_settings(behaviour, value_id)?;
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

static S_IS_NUMBER_RANGE_0: wire::Schema = wire::Schema::Dyn;

/// `isNumberRange` over the binary wire.
#[napi(js_name = "isNumberRangeWire")]
pub fn is_number_range_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let settings: serde_json::Value = wire::read_value(r, &S_IS_NUMBER_RANGE_0)?;
        let out = &port::is_number_range(settings)?;
        w.bool(*out);
        Ok(())
    })
}

static S_GUESS_ON_OFF_1: wire::Schema = wire::Schema::Dyn;
static S_GUESS_ON_OFF_OUT: wire::Schema = wire::Schema::Obj(&[
    ("on", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("off", wire::Schema::OptJs(&wire::Schema::Str16)),
]);

/// `guessOnOff` over the binary wire.
#[napi(js_name = "guessOnOffWire")]
pub fn guess_on_off_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let options: Vec<String> = r.list(|r| r.string16())?;
        let explicit: serde_json::Value = wire::read_value(r, &S_GUESS_ON_OFF_1)?;
        let out = &port::guess_on_off(options, explicit)?;
        wire::write_value(w, out, &S_GUESS_ON_OFF_OUT)?;
        Ok(())
    })
}

static S_BOOLEAN_BINDING_0: wire::Schema = wire::Schema::Dyn;
static S_BOOLEAN_BINDING_OUT: wire::Schema = wire::Schema::Dyn;

/// `booleanBinding` over the binary wire.
#[napi(js_name = "booleanBindingWire")]
pub fn boolean_binding_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let behaviour: serde_json::Value = wire::read_value(r, &S_BOOLEAN_BINDING_0)?;
        let value_id: String = r.string16()?;
        let out = &port::boolean_binding(behaviour, value_id)?;
        wire::write_value(w, out, &S_BOOLEAN_BINDING_OUT)?;
        Ok(())
    })
}

static S_NUMBER_SETTINGS_0: wire::Schema = wire::Schema::Dyn;
static S_NUMBER_SETTINGS_OUT: wire::Schema = wire::Schema::Dyn;

/// `numberSettings` over the binary wire.
#[napi(js_name = "numberSettingsWire")]
pub fn number_settings_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let behaviour: serde_json::Value = wire::read_value(r, &S_NUMBER_SETTINGS_0)?;
        let value_id: String = r.string16()?;
        let out = &port::number_settings(behaviour, value_id)?;
        wire::write_value(w, out, &S_NUMBER_SETTINGS_OUT)?;
        Ok(())
    })
}
