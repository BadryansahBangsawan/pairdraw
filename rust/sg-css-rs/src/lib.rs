//! JS bindings for `packages/scene-graph/src/css/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseCSSNumber`.
#[napi(js_name = "parseCSSNumber")]
pub fn parse_css_number(value: Option<String>) -> napi::Result<Option<f64>> {
    run(move || {
        let out = port::parse_css_number(value)?;
        Ok(out)
    })
}

/// `parseCSSColor`.
#[napi(js_name = "parseCSSColor")]
pub fn parse_css_color(value: Option<String>, profile: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_color(value, profile)?;
        crate::js::to_json(&out)
    })
}

/// `splitCSSValue`.
#[napi(js_name = "splitCSSValue")]
pub fn split_css_value(value: String) -> napi::Result<Vec<String>> {
    run(move || {
        let out = port::split_css_value(value)?;
        Ok(out)
    })
}

/// `parseCSSFlexDirection`.
#[napi(js_name = "parseCSSFlexDirection")]
pub fn parse_css_flex_direction(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_css_flex_direction(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseCSSJustifyContent`.
#[napi(js_name = "parseCSSJustifyContent")]
pub fn parse_css_justify_content(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_css_justify_content(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseCSSAlignItems`.
#[napi(js_name = "parseCSSAlignItems")]
pub fn parse_css_align_items(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_css_align_items(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseCSSAlignSelf`.
#[napi(js_name = "parseCSSAlignSelf")]
pub fn parse_css_align_self(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_css_align_self(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseCSSGridTracks`.
#[napi(js_name = "parseCSSGridTracks")]
pub fn parse_css_grid_tracks(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_grid_tracks(value)?;
        crate::js::to_json(&out)
    })
}

/// `parseCSSFontFamily`.
#[napi(js_name = "parseCSSFontFamily")]
pub fn parse_css_font_family(value: Option<String>) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::parse_css_font_family(value)?;
        Ok(out)
    })
}

/// `formatCSSFontFamily`.
#[napi(js_name = "formatCSSFontFamily")]
pub fn format_css_font_family(family: String) -> napi::Result<String> {
    run(move || {
        let out = port::format_css_font_family(family)?;
        Ok(out)
    })
}

/// `parseCSSFontFamilies`.
#[napi(js_name = "parseCSSFontFamilies")]
pub fn parse_css_font_families(value: Option<String>) -> napi::Result<Vec<String>> {
    run(move || {
        let out = port::parse_css_font_families(value)?;
        Ok(out)
    })
}

/// `isGenericFontFamily`.
#[napi(js_name = "isGenericFontFamily")]
pub fn is_generic_font_family(family: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_generic_font_family(family)?;
        Ok(out)
    })
}

/// `genericFontFamilyClass`.
#[napi(js_name = "genericFontFamilyClass")]
pub fn generic_font_family_class(family: String) -> napi::Result<String> {
    run(move || {
        let out = port::generic_font_family_class(family)?;
        crate::js::to_json(&out)
    })
}

/// `parseCSSLineHeight`.
#[napi(js_name = "parseCSSLineHeight")]
pub fn parse_css_line_height(value: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_line_height(value)?;
        crate::js::to_json(&out)
    })
}

/// `parseCSSLetterSpacing`.
#[napi(js_name = "parseCSSLetterSpacing")]
pub fn parse_css_letter_spacing(value: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_letter_spacing(value)?;
        crate::js::to_json(&out)
    })
}

/// `parseCSSBackgroundImages`.
#[napi(js_name = "parseCSSBackgroundImages")]
pub fn parse_css_background_images(
    value: Option<String>,
    width: f64,
    height: f64,
) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_background_images(value, width, height)?;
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

/// `parseCSSNumber` over the binary wire.
#[napi(js_name = "parseCSSNumberWire")]
pub fn parse_css_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_number(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.f64(*x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_CSS_COLOR_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]));

/// `parseCSSColor` over the binary wire.
#[napi(js_name = "parseCSSColorWire")]
pub fn parse_css_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let profile: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_color(value, profile)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_CSS_COLOR_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `splitCSSValue` over the binary wire.
#[napi(js_name = "splitCSSValueWire")]
pub fn split_css_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::split_css_value(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `parseCSSFlexDirection` over the binary wire.
#[napi(js_name = "parseCSSFlexDirectionWire")]
pub fn parse_css_flex_direction_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_flex_direction(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseCSSJustifyContent` over the binary wire.
#[napi(js_name = "parseCSSJustifyContentWire")]
pub fn parse_css_justify_content_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_justify_content(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseCSSAlignItems` over the binary wire.
#[napi(js_name = "parseCSSAlignItemsWire")]
pub fn parse_css_align_items_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_align_items(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseCSSAlignSelf` over the binary wire.
#[napi(js_name = "parseCSSAlignSelfWire")]
pub fn parse_css_align_self_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_align_self(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_PARSE_CSS_GRID_TRACKS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("sizing", wire::Schema::Str16),
    ("value", wire::Schema::Num),
]));

/// `parseCSSGridTracks` over the binary wire.
#[napi(js_name = "parseCSSGridTracksWire")]
pub fn parse_css_grid_tracks_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::parse_css_grid_tracks(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_CSS_GRID_TRACKS_OUT.inner())?;
        }
        Ok(())
    })
}

/// `parseCSSFontFamily` over the binary wire.
#[napi(js_name = "parseCSSFontFamilyWire")]
pub fn parse_css_font_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_font_family(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `formatCSSFontFamily` over the binary wire.
#[napi(js_name = "formatCSSFontFamilyWire")]
pub fn format_css_font_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let family: String = r.string16()?;
        let out = &port::format_css_font_family(family)?;
        w.string16(out);
        Ok(())
    })
}

/// `parseCSSFontFamilies` over the binary wire.
#[napi(js_name = "parseCSSFontFamiliesWire")]
pub fn parse_css_font_families_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_font_families(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `isGenericFontFamily` over the binary wire.
#[napi(js_name = "isGenericFontFamilyWire")]
pub fn is_generic_font_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let family: String = r.string16()?;
        let out = &port::is_generic_font_family(family)?;
        w.bool(*out);
        Ok(())
    })
}

static S_GENERIC_FONT_FAMILY_CLASS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `genericFontFamilyClass` over the binary wire.
#[napi(js_name = "genericFontFamilyClassWire")]
pub fn generic_font_family_class_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let family: String = r.string16()?;
        let out = &port::generic_font_family_class(family)?;
        wire::write_value(w, out, &S_GENERIC_FONT_FAMILY_CLASS_OUT)?;
        Ok(())
    })
}

static S_PARSE_CSS_LINE_HEIGHT_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("value", wire::Schema::Num),
    ("unit", wire::Schema::Str16),
]));

/// `parseCSSLineHeight` over the binary wire.
#[napi(js_name = "parseCSSLineHeightWire")]
pub fn parse_css_line_height_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_line_height(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_CSS_LINE_HEIGHT_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_PARSE_CSS_LETTER_SPACING_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("value", wire::Schema::Num),
    ("unit", wire::Schema::Str16),
]));

/// `parseCSSLetterSpacing` over the binary wire.
#[napi(js_name = "parseCSSLetterSpacingWire")]
pub fn parse_css_letter_spacing_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_letter_spacing(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_CSS_LETTER_SPACING_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_PARSE_CSS_BACKGROUND_IMAGES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `parseCSSBackgroundImages` over the binary wire.
#[napi(js_name = "parseCSSBackgroundImagesWire")]
pub fn parse_css_background_images_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::parse_css_background_images(value, width, height)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_CSS_BACKGROUND_IMAGES_OUT.inner())?;
        }
        Ok(())
    })
}
