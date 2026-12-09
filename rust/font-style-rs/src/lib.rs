//! JS bindings for `packages/scene-graph/src/font-style.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseFontStyle`.
#[napi(js_name = "parseFontStyle")]
pub fn parse_font_style(style: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_font_style(style)?;
        crate::js::to_json(&out)
    })
}

/// `namesWidth`.
#[napi(js_name = "namesWidth")]
pub fn names_width(style: String) -> napi::Result<bool> {
    run(move || {
        let out = port::names_width(style)?;
        Ok(out)
    })
}

/// `styleToWeight`.
#[napi(js_name = "styleToWeight")]
pub fn style_to_weight(style: Option<String>) -> napi::Result<f64> {
    run(move || {
        let out = port::style_to_weight(style)?;
        Ok(out)
    })
}

/// `normalizeFontFamily`.
#[napi(js_name = "normalizeFontFamily")]
pub fn normalize_font_family(family: String) -> napi::Result<String> {
    run(move || {
        let out = port::normalize_font_family(family)?;
        Ok(out)
    })
}

/// `faceLoadKey`.
#[napi(js_name = "faceLoadKey")]
pub fn face_load_key(weight: f64, italic: Option<bool>) -> napi::Result<String> {
    run(move || {
        let out = port::face_load_key(weight, italic)?;
        Ok(out)
    })
}

/// `standardStyleName`.
#[napi(js_name = "standardStyleName")]
pub fn standard_style_name(weight: f64, italic: Option<bool>) -> napi::Result<String> {
    run(move || {
        let out = port::standard_style_name(weight, italic)?;
        Ok(out)
    })
}

/// `styleSpelling`.
#[napi(js_name = "styleSpelling")]
pub fn style_spelling(style: String) -> napi::Result<String> {
    run(move || {
        let out = port::style_spelling(style)?;
        Ok(out)
    })
}

/// `namesWeight`.
#[napi(js_name = "namesWeight")]
pub fn names_weight(style: String) -> napi::Result<bool> {
    run(move || {
        let out = port::names_weight(style)?;
        Ok(out)
    })
}

/// `faceStyleKey`.
#[napi(js_name = "faceStyleKey")]
pub fn face_style_key(arg0: String) -> napi::Result<String> {
    run(move || {
        let arg0 = crate::js::from_json(&arg0)?;
        let out = port::face_style_key(arg0)?;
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

static S_PARSE_FONT_STYLE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("weight", wire::Schema::Num),
    ("italic", wire::Schema::Bool),
]);

/// `parseFontStyle` over the binary wire.
#[napi(js_name = "parseFontStyleWire")]
pub fn parse_font_style_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_font_style(style)?;
        wire::write_value(w, out, &S_PARSE_FONT_STYLE_OUT)?;
        Ok(())
    })
}

/// `namesWidth` over the binary wire.
#[napi(js_name = "namesWidthWire")]
pub fn names_width_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: String = r.string16()?;
        let out = &port::names_width(style)?;
        w.bool(*out);
        Ok(())
    })
}

/// `styleToWeight` over the binary wire.
#[napi(js_name = "styleToWeightWire")]
pub fn style_to_weight_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::style_to_weight(style)?;
        w.f64(*out);
        Ok(())
    })
}

/// `normalizeFontFamily` over the binary wire.
#[napi(js_name = "normalizeFontFamilyWire")]
pub fn normalize_font_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let family: String = r.string16()?;
        let out = &port::normalize_font_family(family)?;
        w.string16(out);
        Ok(())
    })
}

/// `faceLoadKey` over the binary wire.
#[napi(js_name = "faceLoadKeyWire")]
pub fn face_load_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weight: f64 = r.f64()?;
        let italic: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::face_load_key(weight, italic)?;
        w.string16(out);
        Ok(())
    })
}

/// `standardStyleName` over the binary wire.
#[napi(js_name = "standardStyleNameWire")]
pub fn standard_style_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weight: f64 = r.f64()?;
        let italic: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::standard_style_name(weight, italic)?;
        w.string16(out);
        Ok(())
    })
}

/// `styleSpelling` over the binary wire.
#[napi(js_name = "styleSpellingWire")]
pub fn style_spelling_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: String = r.string16()?;
        let out = &port::style_spelling(style)?;
        w.string16(out);
        Ok(())
    })
}

/// `namesWeight` over the binary wire.
#[napi(js_name = "namesWeightWire")]
pub fn names_weight_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style: String = r.string16()?;
        let out = &port::names_weight(style)?;
        w.bool(*out);
        Ok(())
    })
}

static S_FACE_STYLE_KEY_0: wire::Schema = wire::Schema::Dyn;

/// `faceStyleKey` over the binary wire.
#[napi(js_name = "faceStyleKeyWire")]
pub fn face_style_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arg0: serde_json::Value = wire::read_value(r, &S_FACE_STYLE_KEY_0)?;
        let out = &port::face_style_key(arg0)?;
        w.string16(out);
        Ok(())
    })
}
