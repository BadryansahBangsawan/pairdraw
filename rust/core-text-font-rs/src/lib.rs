//! JS bindings for `packages/core/src/text/font/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isDocumentFontFileName`.
#[napi(js_name = "isDocumentFontFileName")]
pub fn is_document_font_file_name(name: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_document_font_file_name(name)?;
        Ok(out)
    })
}

/// `hasFamilyFace`.
#[napi(js_name = "hasFamilyFace")]
pub fn has_family_face(faces: String, weight: f64, italic: bool) -> napi::Result<String> {
    run(move || {
        let faces = crate::js::from_json(&faces)?;
        let out = port::has_family_face(faces, weight, italic)?;
        crate::js::to_json(&out)
    })
}

/// `nearestFamilyFace`.
#[napi(js_name = "nearestFamilyFace")]
pub fn nearest_family_face(faces: String, weight: f64, italic: bool) -> napi::Result<String> {
    run(move || {
        let faces = crate::js::from_json(&faces)?;
        let out = port::nearest_family_face(faces, weight, italic)?;
        crate::js::to_json(&out)
    })
}

/// `fontFaceRenderFamily`.
#[napi(js_name = "fontFaceRenderFamily")]
pub fn font_face_render_family(family: String, style: String) -> napi::Result<String> {
    run(move || {
        let out = port::font_face_render_family(family, style)?;
        Ok(out)
    })
}

/// `fontWeightMatchOrder`.
#[napi(js_name = "fontWeightMatchOrder")]
pub fn font_weight_match_order(weight: f64) -> napi::Result<Vec<f64>> {
    run(move || {
        let out = port::font_weight_match_order(weight)?;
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

/// `isDocumentFontFileName` over the binary wire.
#[napi(js_name = "isDocumentFontFileNameWire")]
pub fn is_document_font_file_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::is_document_font_file_name(name)?;
        w.bool(*out);
        Ok(())
    })
}

static S_HAS_FAMILY_FACE_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("weight", wire::Schema::Num),
    ("italic", wire::Schema::Bool),
]));
static S_HAS_FAMILY_FACE_OUT: wire::Schema = wire::Schema::Dyn;

/// `hasFamilyFace` over the binary wire.
#[napi(js_name = "hasFamilyFaceWire")]
pub fn has_family_face_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let faces: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_HAS_FAMILY_FACE_0.inner()))?;
        let weight: f64 = r.f64()?;
        let italic: bool = r.bool()?;
        let out = &port::has_family_face(faces, weight, italic)?;
        wire::write_value(w, out, &S_HAS_FAMILY_FACE_OUT)?;
        Ok(())
    })
}

static S_NEAREST_FAMILY_FACE_0: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[("style", wire::Schema::Str16)]));
static S_NEAREST_FAMILY_FACE_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[("style", wire::Schema::Str16)]));

/// `nearestFamilyFace` over the binary wire.
#[napi(js_name = "nearestFamilyFaceWire")]
pub fn nearest_family_face_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let faces: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_NEAREST_FAMILY_FACE_0.inner()))?;
        let weight: f64 = r.f64()?;
        let italic: bool = r.bool()?;
        let out = &port::nearest_family_face(faces, weight, italic)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_NEAREST_FAMILY_FACE_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `fontFaceRenderFamily` over the binary wire.
#[napi(js_name = "fontFaceRenderFamilyWire")]
pub fn font_face_render_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let family: String = r.string16()?;
        let style: String = r.string16()?;
        let out = &port::font_face_render_family(family, style)?;
        w.string16(out);
        Ok(())
    })
}

/// `fontWeightMatchOrder` over the binary wire.
#[napi(js_name = "fontWeightMatchOrderWire")]
pub fn font_weight_match_order_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weight: f64 = r.f64()?;
        let out = &port::font_weight_match_order(weight)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.f64(*x0);
        }
        Ok(())
    })
}
