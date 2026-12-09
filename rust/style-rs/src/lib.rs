//! JS bindings for `packages/drawio/src/style.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseStyle`.
#[napi(js_name = "parseStyle")]
pub fn parse_style(style: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_style(style)?;
        crate::js::to_json(&out)
    })
}

/// `formatStyle`.
#[napi(js_name = "formatStyle")]
pub fn format_style(arg0: String) -> napi::Result<String> {
    run(move || {
        let arg0 = crate::js::from_json(&arg0)?;
        let out = port::format_style(arg0)?;
        Ok(out)
    })
}

/// `styleNumber`.
#[napi(js_name = "styleNumber")]
pub fn style_number(style: String, key: String, fallback: f64) -> napi::Result<f64> {
    run(move || {
        let style = crate::js::from_json(&style)?;
        let out = port::style_number(style, key, fallback)?;
        Ok(out)
    })
}

/// `styleFlag`.
#[napi(js_name = "styleFlag")]
pub fn style_flag(style: String, key: String) -> napi::Result<bool> {
    run(move || {
        let style = crate::js::from_json(&style)?;
        let out = port::style_flag(style, key)?;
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

static S_PARSE_STYLE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("names", wire::Schema::List(&wire::Schema::Str16)),
    ("values", wire::Schema::Dyn),
]);

/// `parseStyle` over the binary wire.
#[napi(js_name = "parseStyleWire")]
pub fn parse_style_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: String = r.string16()?;
        let out = &port::parse_style(style)?;
        wire::write_value(w, out, &S_PARSE_STYLE_OUT)?;
        Ok(())
    })
}

static S_FORMAT_STYLE_0: wire::Schema = wire::Schema::Dyn;

/// `formatStyle` over the binary wire.
#[napi(js_name = "formatStyleWire")]
pub fn format_style_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arg0: serde_json::Value = wire::read_value(r, &S_FORMAT_STYLE_0)?;
        let out = &port::format_style(arg0)?;
        w.string16(out);
        Ok(())
    })
}

static S_STYLE_NUMBER_0: wire::Schema = wire::Schema::Dyn;

/// `styleNumber` over the binary wire.
#[napi(js_name = "styleNumberWire")]
pub fn style_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: serde_json::Value = wire::read_value(r, &S_STYLE_NUMBER_0)?;
        let key: String = r.string16()?;
        let fallback: f64 = r.f64()?;
        let out = &port::style_number(style, key, fallback)?;
        w.f64(*out);
        Ok(())
    })
}

static S_STYLE_FLAG_0: wire::Schema = wire::Schema::Dyn;

/// `styleFlag` over the binary wire.
#[napi(js_name = "styleFlagWire")]
pub fn style_flag_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: serde_json::Value = wire::read_value(r, &S_STYLE_FLAG_0)?;
        let key: String = r.string16()?;
        let out = &port::style_flag(style, key)?;
        w.bool(*out);
        Ok(())
    })
}
