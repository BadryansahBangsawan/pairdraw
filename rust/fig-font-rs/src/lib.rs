//! JS bindings for `packages/fig/src/node-change/font/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `convertFontFeatures`.
#[napi(js_name = "convertFontFeatures")]
pub fn convert_font_features(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::convert_font_features(nc)?;
        crate::js::to_json(&out)
    })
}

/// `applyFontFeaturesToKiwi`.
#[napi(js_name = "applyFontFeaturesToKiwi")]
pub fn apply_font_features_to_kiwi(nc: String, features: String) -> napi::Result<String> {
    run(move || {
        let mut nc = crate::js::from_json(&nc)?;
        let features = crate::js::from_json(&features)?;
        let (ret, error): (serde_json::Value, Option<String>) =
            match port::apply_font_features_to_kiwi(&mut nc, features) {
                Ok(_) => (crate::js::undefined(), None),
                Err(e) => (crate::js::undefined(), Some(e)),
            };
        let mut after = serde_json::Map::new();
        after.insert(
            "0".to_string(),
            serde_json::to_value(&nc).map_err(|e| e.to_string())?,
        );
        crate::js::to_json(
            &serde_json::json!({ "ret": ret, "after": after, "error": error, "stdout": String::new() }),
        )
    })
}

/// `standardStyleNamer`.
#[napi(js_name = "standardStyleNamer")]
pub fn standard_style_namer(
    _family: String,
    weight: String,
    italic: String,
) -> napi::Result<String> {
    run(move || {
        let _family = crate::js::from_json(&_family)?;
        let weight = crate::js::from_json(&weight)?;
        let italic = crate::js::from_json(&italic)?;
        let out = port::standard_style_namer(_family, weight, italic)?;
        crate::js::to_json(&out)
    })
}

/// `savedFace`.
#[napi(js_name = "savedFace")]
pub fn saved_face(text: String, font_name: String) -> napi::Result<String> {
    run(move || {
        let text = crate::js::from_json(&text)?;
        let font_name = crate::js::from_json(&font_name)?;
        let out = port::saved_face(text, font_name)?;
        crate::js::to_json(&out)
    })
}

/// `figmaAxisTagToString`.
#[napi(js_name = "figmaAxisTagToString")]
pub fn figma_axis_tag_to_string(axis_tag: f64) -> napi::Result<String> {
    run(move || {
        let out = port::figma_axis_tag_to_string(axis_tag)?;
        Ok(out)
    })
}

/// `stringToFigmaAxisTag`.
#[napi(js_name = "stringToFigmaAxisTag")]
pub fn string_to_figma_axis_tag(
    axis: String,
) -> napi::Result<napi::bindgen_prelude::Either<f64, ()>> {
    run(move || {
        let out = port::string_to_figma_axis_tag(axis)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `convertFontVariations`.
#[napi(js_name = "convertFontVariations")]
pub fn convert_font_variations(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::convert_font_variations(nc)?;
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

static S_CONVERT_FONT_FEATURES_0: wire::Schema = wire::Schema::Dyn;
static S_CONVERT_FONT_FEATURES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("tag", wire::Schema::Str16),
    ("enabled", wire::Schema::Bool),
]));

/// `convertFontFeatures` over the binary wire.
#[napi(js_name = "convertFontFeaturesWire")]
pub fn convert_font_features_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_CONVERT_FONT_FEATURES_0)?;
        let out = &port::convert_font_features(nc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_CONVERT_FONT_FEATURES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_STANDARD_STYLE_NAMER_0: wire::Schema = wire::Schema::Dyn;
static S_STANDARD_STYLE_NAMER_1: wire::Schema = wire::Schema::Dyn;
static S_STANDARD_STYLE_NAMER_2: wire::Schema = wire::Schema::Dyn;
static S_STANDARD_STYLE_NAMER_OUT: wire::Schema = wire::Schema::Dyn;

/// `standardStyleNamer` over the binary wire.
#[napi(js_name = "standardStyleNamerWire")]
pub fn standard_style_namer_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let _family: serde_json::Value = wire::read_value(r, &S_STANDARD_STYLE_NAMER_0)?;
        let weight: serde_json::Value = wire::read_value(r, &S_STANDARD_STYLE_NAMER_1)?;
        let italic: serde_json::Value = wire::read_value(r, &S_STANDARD_STYLE_NAMER_2)?;
        let out = &port::standard_style_namer(_family, weight, italic)?;
        wire::write_value(w, out, &S_STANDARD_STYLE_NAMER_OUT)?;
        Ok(())
    })
}

static S_SAVED_FACE_0: wire::Schema = wire::Schema::Dyn;
static S_SAVED_FACE_1: wire::Schema = wire::Schema::Dyn;
static S_SAVED_FACE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("fontWeight", wire::Schema::Num),
    ("italic", wire::Schema::Bool),
]);

/// `savedFace` over the binary wire.
#[napi(js_name = "savedFaceWire")]
pub fn saved_face_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: serde_json::Value = wire::read_value(r, &S_SAVED_FACE_0)?;
        let font_name: serde_json::Value = wire::read_value(r, &S_SAVED_FACE_1)?;
        let out = &port::saved_face(text, font_name)?;
        wire::write_value(w, out, &S_SAVED_FACE_OUT)?;
        Ok(())
    })
}

/// `figmaAxisTagToString` over the binary wire.
#[napi(js_name = "figmaAxisTagToStringWire")]
pub fn figma_axis_tag_to_string_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let axis_tag: f64 = r.f64()?;
        let out = &port::figma_axis_tag_to_string(axis_tag)?;
        w.string16(out);
        Ok(())
    })
}

/// `stringToFigmaAxisTag` over the binary wire.
#[napi(js_name = "stringToFigmaAxisTagWire")]
pub fn string_to_figma_axis_tag_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let axis: String = r.string16()?;
        let out = &port::string_to_figma_axis_tag(axis)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.f64(*x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_CONVERT_FONT_VARIATIONS_0: wire::Schema = wire::Schema::Dyn;
static S_CONVERT_FONT_VARIATIONS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("axis", wire::Schema::Str16),
    ("value", wire::Schema::Num),
]));

/// `convertFontVariations` over the binary wire.
#[napi(js_name = "convertFontVariationsWire")]
pub fn convert_font_variations_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_CONVERT_FONT_VARIATIONS_0)?;
        let out = &port::convert_font_variations(nc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_CONVERT_FONT_VARIATIONS_OUT.inner())?;
        }
        Ok(())
    })
}
