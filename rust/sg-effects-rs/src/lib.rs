//! JS bindings for `packages/scene-graph/src/effects.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isShadowEffect`.
#[napi(js_name = "isShadowEffect")]
pub fn is_shadow_effect(effect: String) -> napi::Result<bool> {
    run(move || {
        let effect = crate::js::from_json(&effect)?;
        let out = port::is_shadow_effect(effect)?;
        Ok(out)
    })
}

/// `effectSupportsBinding`.
#[napi(js_name = "effectSupportsBinding")]
pub fn effect_supports_binding(effect: String, field: String) -> napi::Result<bool> {
    run(move || {
        let effect = crate::js::from_json(&effect)?;
        let out = port::effect_supports_binding(effect, field)?;
        Ok(out)
    })
}

/// `normalizeEffects`.
#[napi(js_name = "normalizeEffects")]
pub fn normalize_effects(effects: String) -> napi::Result<String> {
    run(move || {
        // `normalizeEffects` spreads `effects`, so a non-iterable argument fails on
        // `effects.entries`, not while the argument is decoded.
        let effects: Value = crate::js::from_json(&effects)?;
        if effects.is_null() {
            return Err("TypeError: Cannot read properties of null (reading 'entries')".into());
        }
        if crate::js::is_undefined(&effects) {
            return Err("TypeError: Cannot read properties of undefined (reading 'entries')".into());
        }
        let Value::Array(items) = effects else {
            return Err(
                "TypeError: effects.entries is not a function or its return value is not iterable"
                    .into(),
            );
        };
        let out = port::normalize_effects(items)?;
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

static S_IS_SHADOW_EFFECT_0: wire::Schema = wire::Schema::Dyn;

/// `isShadowEffect` over the binary wire.
#[napi(js_name = "isShadowEffectWire")]
pub fn is_shadow_effect_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effect: serde_json::Value = wire::read_value(r, &S_IS_SHADOW_EFFECT_0)?;
        let out = &port::is_shadow_effect(effect)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_EFFECT_SUPPORTS_BINDING_0: wire::Schema = wire::Schema::Dyn;

/// `effectSupportsBinding` over the binary wire.
#[napi(js_name = "effectSupportsBindingWire")]
pub fn effect_supports_binding_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effect: serde_json::Value = wire::read_value(r, &S_EFFECT_SUPPORTS_BINDING_0)?;
        let field: String = r.string16()?;
        let out = &port::effect_supports_binding(effect, field)?;
        w.bool(*out);
        Ok(())
    })
}

static S_NORMALIZE_EFFECTS_0: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);
static S_NORMALIZE_EFFECTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `normalizeEffects` over the binary wire.
#[napi(js_name = "normalizeEffectsWire")]
pub fn normalize_effects_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effects: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_NORMALIZE_EFFECTS_0.inner()))?;
        let out = &port::normalize_effects(effects)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_NORMALIZE_EFFECTS_OUT.inner())?;
        }
        Ok(())
    })
}
