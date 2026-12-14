//! JS bindings for `packages/core/src/canvas/text/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `snapDerivedGlyphBaseline`.
#[napi(js_name = "snapDerivedGlyphBaseline")]
pub fn snap_derived_glyph_baseline(y: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::snap_derived_glyph_baseline(y)?;
        Ok(out)
    })
}

/// `drawnFontVariations`.
#[napi(js_name = "drawnFontVariations")]
pub fn drawn_font_variations(font: String) -> napi::Result<String> {
    run(move || {
        let font = crate::js::from_json(&font)?;
        let out = port::drawn_font_variations(font)?;
        crate::js::to_json(&out)
    })
}

/// `paragraphSourceFamilies`.
#[napi(js_name = "paragraphSourceFamilies")]
pub fn paragraph_source_families(
    primary: String,
    letter_fallbacks: String,
    cjk_fallbacks: String,
) -> napi::Result<Vec<String>> {
    run(move || {
        let letter_fallbacks = crate::js::from_json(&letter_fallbacks)?;
        let cjk_fallbacks = crate::js::from_json(&cjk_fallbacks)?;
        let out = port::paragraph_source_families(primary, letter_fallbacks, cjk_fallbacks)?;
        Ok(out)
    })
}

/// `resolveParagraphFontFamilies`.
#[napi(js_name = "resolveParagraphFontFamilies")]
pub fn resolve_paragraph_font_families(
    primary: String,
    face: String,
    letter_fallbacks: String,
    cjk_fallbacks: String,
) -> napi::Result<Vec<String>> {
    run(move || {
        let face = crate::js::from_json(&face)?;
        let letter_fallbacks = crate::js::from_json(&letter_fallbacks)?;
        let cjk_fallbacks = crate::js::from_json(&cjk_fallbacks)?;
        let out =
            port::resolve_paragraph_font_families(primary, face, letter_fallbacks, cjk_fallbacks)?;
        Ok(out)
    })
}

/// `savedGlyphInk`.
#[napi(js_name = "savedGlyphInk")]
pub fn saved_glyph_ink(blob: String, glyph: String, top: f64, bottom: f64) -> napi::Result<String> {
    run(move || {
        let blob = crate::js::from_json(&blob)?;
        let glyph = crate::js::from_json(&glyph)?;
        let out = port::saved_glyph_ink(blob, glyph, top, bottom)?;
        crate::js::to_json(&out)
    })
}

/// `laidOutText`.
#[napi(js_name = "laidOutText")]
pub fn laid_out_text(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::laid_out_text(text)?;
        Ok(out)
    })
}

/// `utf8Length`.
#[napi(js_name = "utf8Length")]
pub fn utf8_length(text: String) -> napi::Result<f64> {
    run(move || {
        let out = port::utf8_length(text)?;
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

/// `snapDerivedGlyphBaseline` over the binary wire.
#[napi(js_name = "snapDerivedGlyphBaselineWire")]
pub fn snap_derived_glyph_baseline_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let y: f64 = r.f64()?;
        let out = &port::snap_derived_glyph_baseline(y)?;
        w.f64(*out);
        Ok(())
    })
}

static S_DRAWN_FONT_VARIATIONS_0: wire::Schema = wire::Schema::Dyn;
static S_DRAWN_FONT_VARIATIONS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("axis", wire::Schema::Str16),
    ("value", wire::Schema::Num),
]));

/// `drawnFontVariations` over the binary wire.
#[napi(js_name = "drawnFontVariationsWire")]
pub fn drawn_font_variations_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let font: serde_json::Value = wire::read_value(r, &S_DRAWN_FONT_VARIATIONS_0)?;
        let out = &port::drawn_font_variations(font)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_DRAWN_FONT_VARIATIONS_OUT.inner())?;
        }
        Ok(())
    })
}

/// `paragraphSourceFamilies` over the binary wire.
#[napi(js_name = "paragraphSourceFamiliesWire")]
pub fn paragraph_source_families_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let primary: String = r.string16()?;
        let letter_fallbacks: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let cjk_fallbacks: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let out = &port::paragraph_source_families(primary, letter_fallbacks, cjk_fallbacks)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_RESOLVE_PARAGRAPH_FONT_FAMILIES_1: wire::Schema = wire::Schema::Dyn;

/// `resolveParagraphFontFamilies` over the binary wire.
#[napi(js_name = "resolveParagraphFontFamiliesWire")]
pub fn resolve_paragraph_font_families_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let primary: String = r.string16()?;
        let face: serde_json::Value = wire::read_value(r, &S_RESOLVE_PARAGRAPH_FONT_FAMILIES_1)?;
        let letter_fallbacks: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let cjk_fallbacks: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let out =
            &port::resolve_paragraph_font_families(primary, face, letter_fallbacks, cjk_fallbacks)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_SAVED_GLYPH_INK_0: wire::Schema = wire::Schema::Dyn;
static S_SAVED_GLYPH_INK_1: wire::Schema = wire::Schema::Dyn;

/// `savedGlyphInk` over the binary wire.
#[napi(js_name = "savedGlyphInkWire")]
pub fn saved_glyph_ink_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let blob: serde_json::Value = wire::read_value(r, &S_SAVED_GLYPH_INK_0)?;
        let glyph: serde_json::Value = wire::read_value(r, &S_SAVED_GLYPH_INK_1)?;
        let top: f64 = r.f64()?;
        let bottom: f64 = r.f64()?;
        let out = &port::saved_glyph_ink(blob, glyph, top, bottom)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `laidOutText` over the binary wire.
#[napi(js_name = "laidOutTextWire")]
pub fn laid_out_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::laid_out_text(text)?;
        w.string16(out);
        Ok(())
    })
}

/// `utf8Length` over the binary wire.
#[napi(js_name = "utf8LengthWire")]
pub fn utf8_length_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::utf8_length(text)?;
        w.f64(*out);
        Ok(())
    })
}
