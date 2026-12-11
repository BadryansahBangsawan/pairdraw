//! JS bindings for `design-tokens-css.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `readTokens`.
#[napi(js_name = "readTokens")]
pub fn read_tokens(input: String) -> napi::Result<String> {
    run(move || {
        let input = crate::js::from_json(&input)?;
        let out = port::read_tokens(input)?;
        crate::js::to_json(&out)
    })
}

/// `readCSSTokenValue`.
#[napi(js_name = "readCSSTokenValue")]
pub fn read_css_token_value_json(css: String, options: String) -> napi::Result<String> {
    run(move || {
        let options = crate::js::from_json(&options)?;
        let out = port::read_css_token_value_json(css, options)?;
        crate::js::to_json(&out)
    })
}

/// `sameCSSTokenValue`.
#[napi(js_name = "sameCSSTokenValue")]
pub fn same_css_token_value_json(a: String, b: String) -> napi::Result<bool> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::same_css_token_value_json(a, b)?;
        Ok(out)
    })
}

/// `rewriteCSSTokenValue`.
#[napi(js_name = "rewriteCSSTokenValue")]
pub fn rewrite_css_token_value_json(
    previous: String,
    next: String,
    next_css: String,
    profile: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let previous = crate::js::from_json(&previous)?;
        let next = crate::js::from_json(&next)?;
        let out = port::rewrite_css_token_value_json(previous, next, next_css, profile)?;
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

static S_READ_TOKENS_0: wire::Schema = wire::Schema::Dyn;
static S_READ_TOKENS_OUT: wire::Schema = wire::Schema::Dyn;

/// `readTokens` over the binary wire.
#[napi(js_name = "readTokensWire")]
pub fn read_tokens_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: serde_json::Value = wire::read_value(r, &S_READ_TOKENS_0)?;
        let out = &port::read_tokens(input)?;
        wire::write_value(w, out, &S_READ_TOKENS_OUT)?;
        Ok(())
    })
}

static S_READ_CSS_TOKEN_VALUE_1: wire::Schema = wire::Schema::Dyn;
static S_READ_CSS_TOKEN_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `readCSSTokenValue` over the binary wire.
#[napi(js_name = "readCSSTokenValueWire")]
pub fn read_css_token_value_json_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let css: String = r.string16()?;
        let options: serde_json::Value = wire::read_value(r, &S_READ_CSS_TOKEN_VALUE_1)?;
        let out = &port::read_css_token_value_json(css, options)?;
        wire::write_value(w, out, &S_READ_CSS_TOKEN_VALUE_OUT)?;
        Ok(())
    })
}

static S_SAME_CSS_TOKEN_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_SAME_CSS_TOKEN_VALUE_1: wire::Schema = wire::Schema::Dyn;

/// `sameCSSTokenValue` over the binary wire.
#[napi(js_name = "sameCSSTokenValueWire")]
pub fn same_css_token_value_json_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_SAME_CSS_TOKEN_VALUE_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_SAME_CSS_TOKEN_VALUE_1)?;
        let out = &port::same_css_token_value_json(a, b)?;
        w.bool(*out);
        Ok(())
    })
}

static S_REWRITE_CSS_TOKEN_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_REWRITE_CSS_TOKEN_VALUE_1: wire::Schema = wire::Schema::Dyn;

/// `rewriteCSSTokenValue` over the binary wire.
#[napi(js_name = "rewriteCSSTokenValueWire")]
pub fn rewrite_css_token_value_json_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let previous: serde_json::Value = wire::read_value(r, &S_REWRITE_CSS_TOKEN_VALUE_0)?;
        let next: serde_json::Value = wire::read_value(r, &S_REWRITE_CSS_TOKEN_VALUE_1)?;
        let next_css: String = r.string16()?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::rewrite_css_token_value_json(previous, next, next_css, profile)?;
        w.string16(out);
        Ok(())
    })
}
