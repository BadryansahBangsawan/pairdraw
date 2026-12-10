//! JS bindings for `packages/scene-graph/src/color/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `compositeOver`.
#[napi(js_name = "compositeOver")]
pub fn composite_over(
    foreground: String,
    background: String,
    alpha: String,
) -> napi::Result<String> {
    run(move || {
        let foreground = crate::js::from_json(&foreground)?;
        let background = crate::js::from_json(&background)?;
        let alpha = crate::js::from_json(&alpha)?;
        let out = port::composite_over(foreground, background, alpha)?;
        crate::js::to_json(&out)
    })
}

/// `contrastRatio`.
#[napi(js_name = "contrastRatio")]
pub fn contrast_ratio(a: String, b: String) -> napi::Result<f64> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::contrast_ratio(a, b)?;
        Ok(out)
    })
}

/// `darkenForContrast`.
#[napi(js_name = "darkenForContrast")]
pub fn darken_for_contrast(
    background: String,
    text: String,
    ratio: Option<f64>,
) -> napi::Result<String> {
    run(move || {
        let background = crate::js::from_json(&background)?;
        let text = crate::js::from_json(&text)?;
        let out = port::darken_for_contrast(background, text, ratio)?;
        crate::js::to_json(&out)
    })
}

/// `readableForeground`.
#[napi(js_name = "readableForeground")]
pub fn readable_foreground(background: String) -> napi::Result<String> {
    run(move || {
        let background = crate::js::from_json(&background)?;
        let out = port::readable_foreground(background)?;
        crate::js::to_json(&out)
    })
}

/// `tryParseColor`.
#[napi(js_name = "tryParseColor")]
pub fn try_parse_color(input: String, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::try_parse_color(input, profile)?;
        crate::js::to_json(&out)
    })
}

/// `parseColor`.
#[napi(js_name = "parseColor")]
pub fn parse_color(input: String, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_color(input, profile)?;
        crate::js::to_json(&out)
    })
}

/// `colorToHex`.
#[napi(js_name = "colorToHex")]
pub fn color_to_hex(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_hex(color)?;
        Ok(out)
    })
}

/// `colorToHex8`.
#[napi(js_name = "colorToHex8")]
pub fn color_to_hex8(color: String, alpha: Option<f64>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_hex8(color, alpha)?;
        Ok(out)
    })
}

/// `colorToHexRaw`.
#[napi(js_name = "colorToHexRaw")]
pub fn color_to_hex_raw(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_hex_raw(color)?;
        Ok(out)
    })
}

/// `colorToRgba255`.
#[napi(js_name = "colorToRgba255")]
pub fn color_to_rgba255(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_rgba255(color)?;
        crate::js::to_json(&out)
    })
}

/// `colorToCSS`.
#[napi(js_name = "colorToCSS")]
pub fn color_to_css(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_css(color)?;
        Ok(out)
    })
}

/// `colorToCSSCompact`.
#[napi(js_name = "colorToCSSCompact")]
pub fn color_to_css_compact(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_css_compact(color)?;
        Ok(out)
    })
}

/// `colorToDocumentCSS`.
#[napi(js_name = "colorToDocumentCSS")]
pub fn color_to_document_css(color: String, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_document_css(color, profile)?;
        Ok(out)
    })
}

/// `colorToPreviewCSS`.
#[napi(js_name = "colorToPreviewCSS")]
pub fn color_to_preview_css(color: String, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_preview_css(color, profile)?;
        Ok(out)
    })
}

/// `rgba255ToColor`.
#[napi(js_name = "rgba255ToColor")]
pub fn rgba255_to_color(r: f64, g: f64, b: f64, a: Option<f64>) -> napi::Result<String> {
    run(move || {
        let out = port::rgba255_to_color(r, g, b, a)?;
        crate::js::to_json(&out)
    })
}

/// `colorToFill`.
#[napi(js_name = "colorToFill")]
pub fn color_to_fill(color: String, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_fill(color, profile)?;
        crate::js::to_json(&out)
    })
}

/// `colorDistance`.
#[napi(js_name = "colorDistance")]
pub fn color_distance(c1: String, c2: String) -> napi::Result<f64> {
    run(move || {
        let c1 = crate::js::from_json(&c1)?;
        let c2 = crate::js::from_json(&c2)?;
        let out = port::color_distance(c1, c2)?;
        Ok(out)
    })
}

/// `resolveOkHCLForPreview`.
#[napi(js_name = "resolveOkHCLForPreview")]
pub fn resolve_ok_hcl_for_preview(color: String, options: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let options = crate::js::from_json(&options)?;
        let out = port::resolve_ok_hcl_for_preview(color, options)?;
        crate::js::to_json(&out)
    })
}

/// `parseDisplayableColor`.
#[napi(js_name = "parseDisplayableColor")]
pub fn parse_displayable_color(input: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_displayable_color(input)?;
        crate::js::to_json(&out)
    })
}

/// `resolveRGBAForPreview`.
#[napi(js_name = "resolveRGBAForPreview")]
pub fn resolve_rgba_for_preview(color: String, options: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let options = crate::js::from_json(&options)?;
        let out = port::resolve_rgba_for_preview(color, options)?;
        crate::js::to_json(&out)
    })
}

/// `colorToDisplayCSS`.
#[napi(js_name = "colorToDisplayCSS")]
pub fn color_to_display_css(color: String, options: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let options = crate::js::from_json(&options)?;
        let out = port::color_to_display_css(color, options)?;
        Ok(out)
    })
}

/// `getDefaultRenderColorSpace`.
#[napi(js_name = "getDefaultRenderColorSpace")]
pub fn get_default_render_color_space() -> napi::Result<String> {
    run(move || {
        let out = port::get_default_render_color_space()?;
        Ok(out)
    })
}

/// `normalizeColor`.
#[napi(js_name = "normalizeColor")]
pub fn normalize_color(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::normalize_color(color)?;
        crate::js::to_json(&out)
    })
}

/// `okhclToRGBA`.
#[napi(js_name = "okhclToRGBA")]
pub fn okhcl_to_rgba(color: String, color_space: Option<String>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::okhcl_to_rgba(color, color_space)?;
        crate::js::to_json(&out)
    })
}

/// `rgbaToOkHCL`.
#[napi(js_name = "rgbaToOkHCL")]
pub fn rgba_to_ok_hcl(color: String, color_space: Option<String>) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::rgba_to_ok_hcl(color, color_space)?;
        crate::js::to_json(&out)
    })
}

/// `serializeOkHCLPayload`.
#[napi(js_name = "serializeOkHCLPayload")]
pub fn serialize_ok_hcl_payload(payload: String) -> napi::Result<String> {
    run(move || {
        let payload = crate::js::from_json(&payload)?;
        let out = port::serialize_ok_hcl_payload(payload)?;
        Ok(out)
    })
}

/// `parseOkHCLPayload`.
#[napi(js_name = "parseOkHCLPayload")]
pub fn parse_ok_hcl_payload(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_ok_hcl_payload(value)?;
        crate::js::to_json(&out)
    })
}

/// `fitsGamut`.
#[napi(js_name = "fitsGamut")]
pub fn fits_gamut(color: String) -> napi::Result<bool> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::fits_gamut(color)?;
        Ok(out)
    })
}

/// `convertColor`.
#[napi(js_name = "convertColor")]
pub fn convert_color(
    color: String,
    from: String,
    to: String,
    gamut: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::convert_color(color, from, to, gamut)?;
        crate::js::to_json(&out)
    })
}

/// `colorToProfileCSS`.
#[napi(js_name = "colorToProfileCSS")]
pub fn color_to_profile_css(color: String, from: String, to: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::color_to_profile_css(color, from, to)?;
        Ok(out)
    })
}

/// `linearSRGBMatrix`.
#[napi(js_name = "linearSRGBMatrix")]
pub fn linear_srgb_matrix(profile: String) -> napi::Result<Vec<f64>> {
    run(move || {
        let out = port::linear_srgb_matrix(profile)?;
        Ok(out)
    })
}

/// `toExtendedSRGB`.
#[napi(js_name = "toExtendedSRGB")]
pub fn to_extended_srgb(color: String, profile: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::to_extended_srgb(color, profile)?;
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

static S_COMPOSITE_OVER_0: wire::Schema = wire::Schema::Dyn;
static S_COMPOSITE_OVER_1: wire::Schema = wire::Schema::Dyn;
static S_COMPOSITE_OVER_2: wire::Schema = wire::Schema::Dyn;
static S_COMPOSITE_OVER_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `compositeOver` over the binary wire.
#[napi(js_name = "compositeOverWire")]
pub fn composite_over_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let foreground: serde_json::Value = wire::read_value(r, &S_COMPOSITE_OVER_0)?;
        let background: serde_json::Value = wire::read_value(r, &S_COMPOSITE_OVER_1)?;
        let alpha: serde_json::Value = wire::read_value(r, &S_COMPOSITE_OVER_2)?;
        let out = &port::composite_over(foreground, background, alpha)?;
        wire::write_value(w, out, &S_COMPOSITE_OVER_OUT)?;
        Ok(())
    })
}

static S_CONTRAST_RATIO_0: wire::Schema = wire::Schema::Dyn;
static S_CONTRAST_RATIO_1: wire::Schema = wire::Schema::Dyn;

/// `contrastRatio` over the binary wire.
#[napi(js_name = "contrastRatioWire")]
pub fn contrast_ratio_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_CONTRAST_RATIO_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_CONTRAST_RATIO_1)?;
        let out = &port::contrast_ratio(a, b)?;
        w.f64(*out);
        Ok(())
    })
}

static S_DARKEN_FOR_CONTRAST_0: wire::Schema = wire::Schema::Dyn;
static S_DARKEN_FOR_CONTRAST_1: wire::Schema = wire::Schema::Dyn;
static S_DARKEN_FOR_CONTRAST_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `darkenForContrast` over the binary wire.
#[napi(js_name = "darkenForContrastWire")]
pub fn darken_for_contrast_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let background: serde_json::Value = wire::read_value(r, &S_DARKEN_FOR_CONTRAST_0)?;
        let text: serde_json::Value = wire::read_value(r, &S_DARKEN_FOR_CONTRAST_1)?;
        let ratio: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::darken_for_contrast(background, text, ratio)?;
        wire::write_value(w, out, &S_DARKEN_FOR_CONTRAST_OUT)?;
        Ok(())
    })
}

static S_READABLE_FOREGROUND_0: wire::Schema = wire::Schema::Dyn;
static S_READABLE_FOREGROUND_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `readableForeground` over the binary wire.
#[napi(js_name = "readableForegroundWire")]
pub fn readable_foreground_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let background: serde_json::Value = wire::read_value(r, &S_READABLE_FOREGROUND_0)?;
        let out = &port::readable_foreground(background)?;
        wire::write_value(w, out, &S_READABLE_FOREGROUND_OUT)?;
        Ok(())
    })
}

static S_TRY_PARSE_COLOR_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]));

/// `tryParseColor` over the binary wire.
#[napi(js_name = "tryParseColorWire")]
pub fn try_parse_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: String = r.string16()?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::try_parse_color(input, profile)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_TRY_PARSE_COLOR_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_COLOR_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `parseColor` over the binary wire.
#[napi(js_name = "parseColorWire")]
pub fn parse_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: String = r.string16()?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_color(input, profile)?;
        wire::write_value(w, out, &S_PARSE_COLOR_OUT)?;
        Ok(())
    })
}

static S_COLOR_TO_HEX_0: wire::Schema = wire::Schema::Dyn;

/// `colorToHex` over the binary wire.
#[napi(js_name = "colorToHexWire")]
pub fn color_to_hex_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_HEX_0)?;
        let out = &port::color_to_hex(color)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_HEX8_0: wire::Schema = wire::Schema::Dyn;

/// `colorToHex8` over the binary wire.
#[napi(js_name = "colorToHex8Wire")]
pub fn color_to_hex8_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_HEX8_0)?;
        let alpha: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::color_to_hex8(color, alpha)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_HEX_RAW_0: wire::Schema = wire::Schema::Dyn;

/// `colorToHexRaw` over the binary wire.
#[napi(js_name = "colorToHexRawWire")]
pub fn color_to_hex_raw_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_HEX_RAW_0)?;
        let out = &port::color_to_hex_raw(color)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_RGBA255_0: wire::Schema = wire::Schema::Dyn;
static S_COLOR_TO_RGBA255_OUT: wire::Schema = wire::Schema::Dyn;

/// `colorToRgba255` over the binary wire.
#[napi(js_name = "colorToRgba255Wire")]
pub fn color_to_rgba255_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_RGBA255_0)?;
        let out = &port::color_to_rgba255(color)?;
        wire::write_value(w, out, &S_COLOR_TO_RGBA255_OUT)?;
        Ok(())
    })
}

static S_COLOR_TO_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `colorToCSS` over the binary wire.
#[napi(js_name = "colorToCSSWire")]
pub fn color_to_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_CSS_0)?;
        let out = &port::color_to_css(color)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_CSS_COMPACT_0: wire::Schema = wire::Schema::Dyn;

/// `colorToCSSCompact` over the binary wire.
#[napi(js_name = "colorToCSSCompactWire")]
pub fn color_to_css_compact_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_CSS_COMPACT_0)?;
        let out = &port::color_to_css_compact(color)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_DOCUMENT_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `colorToDocumentCSS` over the binary wire.
#[napi(js_name = "colorToDocumentCSSWire")]
pub fn color_to_document_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_DOCUMENT_CSS_0)?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::color_to_document_css(color, profile)?;
        w.string16(out);
        Ok(())
    })
}

static S_COLOR_TO_PREVIEW_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `colorToPreviewCSS` over the binary wire.
#[napi(js_name = "colorToPreviewCSSWire")]
pub fn color_to_preview_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_PREVIEW_CSS_0)?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::color_to_preview_css(color, profile)?;
        w.string16(out);
        Ok(())
    })
}

static S_RGBA255_TO_COLOR_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `rgba255ToColor` over the binary wire.
#[napi(js_name = "rgba255ToColorWire")]
pub fn rgba255_to_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r_: f64 = r.f64()?;
        let g: f64 = r.f64()?;
        let b: f64 = r.f64()?;
        let a: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::rgba255_to_color(r_, g, b, a)?;
        wire::write_value(w, out, &S_RGBA255_TO_COLOR_OUT)?;
        Ok(())
    })
}

static S_COLOR_TO_FILL_0: wire::Schema = wire::Schema::Dyn;
static S_COLOR_TO_FILL_OUT: wire::Schema = wire::Schema::Dyn;

/// `colorToFill` over the binary wire.
#[napi(js_name = "colorToFillWire")]
pub fn color_to_fill_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_FILL_0)?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::color_to_fill(color, profile)?;
        wire::write_value(w, out, &S_COLOR_TO_FILL_OUT)?;
        Ok(())
    })
}

static S_COLOR_DISTANCE_0: wire::Schema = wire::Schema::Dyn;
static S_COLOR_DISTANCE_1: wire::Schema = wire::Schema::Dyn;

/// `colorDistance` over the binary wire.
#[napi(js_name = "colorDistanceWire")]
pub fn color_distance_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let c1: serde_json::Value = wire::read_value(r, &S_COLOR_DISTANCE_0)?;
        let c2: serde_json::Value = wire::read_value(r, &S_COLOR_DISTANCE_1)?;
        let out = &port::color_distance(c1, c2)?;
        w.f64(*out);
        Ok(())
    })
}

static S_RESOLVE_OK_HCL_FOR_PREVIEW_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_OK_HCL_FOR_PREVIEW_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "color",
        wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ]),
    ),
    ("cssColor", wire::Schema::Str16),
    ("sourceSpace", wire::Schema::Str16),
    ("targetSpace", wire::Schema::Str16),
    ("clipped", wire::Schema::Bool),
]);

/// `resolveOkHCLForPreview` over the binary wire.
#[napi(js_name = "resolveOkHCLForPreviewWire")]
pub fn resolve_ok_hcl_for_preview_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_RESOLVE_OK_HCL_FOR_PREVIEW_0)?;
        let options: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::resolve_ok_hcl_for_preview(color, options)?;
        wire::write_value(w, out, &S_RESOLVE_OK_HCL_FOR_PREVIEW_OUT)?;
        Ok(())
    })
}

static S_PARSE_DISPLAYABLE_COLOR_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]));

/// `parseDisplayableColor` over the binary wire.
#[napi(js_name = "parseDisplayableColorWire")]
pub fn parse_displayable_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: String = r.string16()?;
        let out = &port::parse_displayable_color(input)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_DISPLAYABLE_COLOR_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_RESOLVE_RGBA_FOR_PREVIEW_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_RGBA_FOR_PREVIEW_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "color",
        wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ]),
    ),
    ("cssColor", wire::Schema::Str16),
    ("sourceSpace", wire::Schema::Str16),
    ("targetSpace", wire::Schema::Str16),
    ("clipped", wire::Schema::Bool),
]);

/// `resolveRGBAForPreview` over the binary wire.
#[napi(js_name = "resolveRGBAForPreviewWire")]
pub fn resolve_rgba_for_preview_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_RESOLVE_RGBA_FOR_PREVIEW_0)?;
        let options: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::resolve_rgba_for_preview(color, options)?;
        wire::write_value(w, out, &S_RESOLVE_RGBA_FOR_PREVIEW_OUT)?;
        Ok(())
    })
}

static S_COLOR_TO_DISPLAY_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `colorToDisplayCSS` over the binary wire.
#[napi(js_name = "colorToDisplayCSSWire")]
pub fn color_to_display_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_DISPLAY_CSS_0)?;
        let options: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::color_to_display_css(color, options)?;
        w.string16(out);
        Ok(())
    })
}

/// `getDefaultRenderColorSpace` over the binary wire.
#[napi(js_name = "getDefaultRenderColorSpaceWire")]
pub fn get_default_render_color_space_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::get_default_render_color_space()?;
        w.string16(out);
        Ok(())
    })
}

static S_NORMALIZE_COLOR_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `normalizeColor` over the binary wire.
#[napi(js_name = "normalizeColorWire")]
pub fn normalize_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::normalize_color(color)?;
        wire::write_value(w, out, &S_NORMALIZE_COLOR_OUT)?;
        Ok(())
    })
}

static S_OKHCL_TO_RGBA_0: wire::Schema = wire::Schema::Dyn;
static S_OKHCL_TO_RGBA_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `okhclToRGBA` over the binary wire.
#[napi(js_name = "okhclToRGBAWire")]
pub fn okhcl_to_rgba_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_OKHCL_TO_RGBA_0)?;
        let color_space: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::okhcl_to_rgba(color, color_space)?;
        wire::write_value(w, out, &S_OKHCL_TO_RGBA_OUT)?;
        Ok(())
    })
}

static S_RGBA_TO_OK_HCL_0: wire::Schema = wire::Schema::Dyn;
static S_RGBA_TO_OK_HCL_OUT: wire::Schema = wire::Schema::Obj(&[
    ("h", wire::Schema::Num),
    ("c", wire::Schema::Num),
    ("l", wire::Schema::Num),
    ("a", wire::Schema::OptJs(&wire::Schema::Num)),
]);

/// `rgbaToOkHCL` over the binary wire.
#[napi(js_name = "rgbaToOkHCLWire")]
pub fn rgba_to_ok_hcl_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_RGBA_TO_OK_HCL_0)?;
        let color_space: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::rgba_to_ok_hcl(color, color_space)?;
        wire::write_value(w, out, &S_RGBA_TO_OK_HCL_OUT)?;
        Ok(())
    })
}

static S_SERIALIZE_OK_HCL_PAYLOAD_0: wire::Schema = wire::Schema::Dyn;

/// `serializeOkHCLPayload` over the binary wire.
#[napi(js_name = "serializeOkHCLPayloadWire")]
pub fn serialize_ok_hcl_payload_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let payload: serde_json::Value = wire::read_value(r, &S_SERIALIZE_OK_HCL_PAYLOAD_0)?;
        let out = &port::serialize_ok_hcl_payload(payload)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_OK_HCL_PAYLOAD_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("version", wire::Schema::Num),
    ("kind", wire::Schema::Str16),
    ("index", wire::Schema::Num),
    (
        "color",
        wire::Schema::Obj(&[
            ("h", wire::Schema::Num),
            ("c", wire::Schema::Num),
            ("l", wire::Schema::Num),
            ("a", wire::Schema::OptJs(&wire::Schema::Num)),
        ]),
    ),
]));

/// `parseOkHCLPayload` over the binary wire.
#[napi(js_name = "parseOkHCLPayloadWire")]
pub fn parse_ok_hcl_payload_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::parse_ok_hcl_payload(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_OK_HCL_PAYLOAD_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_FITS_GAMUT_0: wire::Schema = wire::Schema::Dyn;

/// `fitsGamut` over the binary wire.
#[napi(js_name = "fitsGamutWire")]
pub fn fits_gamut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_FITS_GAMUT_0)?;
        let out = &port::fits_gamut(color)?;
        w.bool(*out);
        Ok(())
    })
}

static S_CONVERT_COLOR_0: wire::Schema = wire::Schema::Dyn;
static S_CONVERT_COLOR_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `convertColor` over the binary wire.
#[napi(js_name = "convertColorWire")]
pub fn convert_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_CONVERT_COLOR_0)?;
        let from: String = r.string16()?;
        let to: String = r.string16()?;
        let gamut: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::convert_color(color, from, to, gamut)?;
        wire::write_value(w, out, &S_CONVERT_COLOR_OUT)?;
        Ok(())
    })
}

static S_COLOR_TO_PROFILE_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `colorToProfileCSS` over the binary wire.
#[napi(js_name = "colorToProfileCSSWire")]
pub fn color_to_profile_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TO_PROFILE_CSS_0)?;
        let from: String = r.string16()?;
        let to: String = r.string16()?;
        let out = &port::color_to_profile_css(color, from, to)?;
        w.string16(out);
        Ok(())
    })
}

/// `linearSRGBMatrix` over the binary wire.
#[napi(js_name = "linearSRGBMatrixWire")]
pub fn linear_srgb_matrix_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let profile: String = r.string16()?;
        let out = &port::linear_srgb_matrix(profile)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.f64(*x0);
        }
        Ok(())
    })
}

static S_TO_EXTENDED_SRGB_0: wire::Schema = wire::Schema::Dyn;
static S_TO_EXTENDED_SRGB_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `toExtendedSRGB` over the binary wire.
#[napi(js_name = "toExtendedSRGBWire")]
pub fn to_extended_srgb_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_TO_EXTENDED_SRGB_0)?;
        let profile: String = r.string16()?;
        let out = &port::to_extended_srgb(color, profile)?;
        wire::write_value(w, out, &S_TO_EXTENDED_SRGB_OUT)?;
        Ok(())
    })
}
