//! JS bindings for `packages/core/src/text/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `transformTextCase`.
#[napi(js_name = "transformTextCase")]
pub fn transform_text_case(
    text: String,
    text_case: String,
    continues_word: Option<bool>,
) -> napi::Result<String> {
    run(move || {
        let out = port::transform_text_case(text, text_case, continues_word)?;
        Ok(out)
    })
}

/// `emojiText`.
#[napi(js_name = "emojiText")]
pub fn emoji_text(glyph: String) -> napi::Result<String> {
    run(move || {
        let glyph = crate::js::from_json(&glyph)?;
        let out = port::emoji_text(glyph)?;
        crate::js::to_json(&out)
    })
}

/// `mayHoldEmoji`.
#[napi(js_name = "mayHoldEmoji")]
pub fn may_hold_emoji(text: String) -> napi::Result<bool> {
    run(move || {
        let out = port::may_hold_emoji(text)?;
        Ok(out)
    })
}

/// `nextGraphemeBoundary`.
#[napi(js_name = "nextGraphemeBoundary")]
pub fn next_grapheme_boundary(text: String, index: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::next_grapheme_boundary(text, index)?;
        Ok(out)
    })
}

/// `previousGraphemeBoundary`.
#[napi(js_name = "previousGraphemeBoundary")]
pub fn previous_grapheme_boundary(text: String, index: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::previous_grapheme_boundary(text, index)?;
        Ok(out)
    })
}

/// `normalizeLinkURL`.
#[napi(js_name = "normalizeLinkURL")]
pub fn normalize_link_url(input: String) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::normalize_link_url(input)?;
        Ok(out)
    })
}

/// `isOpenableLinkURL`.
#[napi(js_name = "isOpenableLinkURL")]
pub fn is_openable_link_url(url: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_openable_link_url(url)?;
        Ok(out)
    })
}

/// `textHasFallbackScript`.
#[napi(js_name = "textHasFallbackScript")]
pub fn text_has_fallback_script(text: String) -> napi::Result<bool> {
    run(move || {
        let out = port::text_has_fallback_script(text)?;
        Ok(out)
    })
}

/// `fallbackDrawsCharacter`.
#[napi(js_name = "fallbackDrawsCharacter")]
pub fn fallback_draws_character(script: String, character: String) -> napi::Result<bool> {
    run(move || {
        let out = port::fallback_draws_character(script, character)?;
        Ok(out)
    })
}

/// `isTraditionalOnlyHan`.
#[napi(js_name = "isTraditionalOnlyHan")]
pub fn is_traditional_only_han(character: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_traditional_only_han(character)?;
        Ok(out)
    })
}

/// `fontFallbackScriptForCharacter`.
#[napi(js_name = "fontFallbackScriptForCharacter")]
pub fn font_fallback_script_for_character(
    char: String,
    language: Option<String>,
) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::font_fallback_script_for_character(char, language)?;
        Ok(out)
    })
}

/// `cjkFallbackScriptForLanguage`.
#[napi(js_name = "cjkFallbackScriptForLanguage")]
pub fn cjk_fallback_script_for_language(language: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::cjk_fallback_script_for_language(language)?;
        crate::js::to_json(&out)
    })
}

/// `cjkLocalFallbackFamilies`.
#[napi(js_name = "cjkLocalFallbackFamilies")]
pub fn cjk_local_fallback_families(user_agent: Option<String>) -> napi::Result<Vec<String>> {
    run(move || {
        let out = port::cjk_local_fallback_families(user_agent)?;
        Ok(out)
    })
}

/// `fontFallbackManifest`.
#[napi(js_name = "fontFallbackManifest")]
pub fn font_fallback_manifest(user_agent: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::font_fallback_manifest(user_agent)?;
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

/// `transformTextCase` over the binary wire.
#[napi(js_name = "transformTextCaseWire")]
pub fn transform_text_case_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let text_case: String = r.string16()?;
        let continues_word: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::transform_text_case(text, text_case, continues_word)?;
        w.string16(out);
        Ok(())
    })
}

static S_EMOJI_TEXT_0: wire::Schema = wire::Schema::Dyn;
static S_EMOJI_TEXT_OUT: wire::Schema = wire::Schema::Str16;

/// `emojiText` over the binary wire.
#[napi(js_name = "emojiTextWire")]
pub fn emoji_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let glyph: serde_json::Value = wire::read_value(r, &S_EMOJI_TEXT_0)?;
        let out = &port::emoji_text(glyph)?;
        wire::write_value(w, out, &S_EMOJI_TEXT_OUT)?;
        Ok(())
    })
}

/// `mayHoldEmoji` over the binary wire.
#[napi(js_name = "mayHoldEmojiWire")]
pub fn may_hold_emoji_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::may_hold_emoji(text)?;
        w.bool(*out);
        Ok(())
    })
}

/// `nextGraphemeBoundary` over the binary wire.
#[napi(js_name = "nextGraphemeBoundaryWire")]
pub fn next_grapheme_boundary_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let index: f64 = r.f64()?;
        let out = &port::next_grapheme_boundary(text, index)?;
        w.f64(*out);
        Ok(())
    })
}

/// `previousGraphemeBoundary` over the binary wire.
#[napi(js_name = "previousGraphemeBoundaryWire")]
pub fn previous_grapheme_boundary_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let index: f64 = r.f64()?;
        let out = &port::previous_grapheme_boundary(text, index)?;
        w.f64(*out);
        Ok(())
    })
}

/// `normalizeLinkURL` over the binary wire.
#[napi(js_name = "normalizeLinkURLWire")]
pub fn normalize_link_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: String = r.string16()?;
        let out = &port::normalize_link_url(input)?;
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

/// `isOpenableLinkURL` over the binary wire.
#[napi(js_name = "isOpenableLinkURLWire")]
pub fn is_openable_link_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let url: String = r.string16()?;
        let out = &port::is_openable_link_url(url)?;
        w.bool(*out);
        Ok(())
    })
}

/// `textHasFallbackScript` over the binary wire.
#[napi(js_name = "textHasFallbackScriptWire")]
pub fn text_has_fallback_script_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::text_has_fallback_script(text)?;
        w.bool(*out);
        Ok(())
    })
}

/// `fallbackDrawsCharacter` over the binary wire.
#[napi(js_name = "fallbackDrawsCharacterWire")]
pub fn fallback_draws_character_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let character: String = r.string16()?;
        let out = &port::fallback_draws_character(script, character)?;
        w.bool(*out);
        Ok(())
    })
}

/// `isTraditionalOnlyHan` over the binary wire.
#[napi(js_name = "isTraditionalOnlyHanWire")]
pub fn is_traditional_only_han_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let character: String = r.string16()?;
        let out = &port::is_traditional_only_han(character)?;
        w.bool(*out);
        Ok(())
    })
}

/// `fontFallbackScriptForCharacter` over the binary wire.
#[napi(js_name = "fontFallbackScriptForCharacterWire")]
pub fn font_fallback_script_for_character_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let char: String = r.string16()?;
        let language: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::font_fallback_script_for_character(char, language)?;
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

/// `cjkFallbackScriptForLanguage` over the binary wire.
#[napi(js_name = "cjkFallbackScriptForLanguageWire")]
pub fn cjk_fallback_script_for_language_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let language: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::cjk_fallback_script_for_language(language)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `cjkLocalFallbackFamilies` over the binary wire.
#[napi(js_name = "cjkLocalFallbackFamiliesWire")]
pub fn cjk_local_fallback_families_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let user_agent: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::cjk_local_fallback_families(user_agent)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_FONT_FALLBACK_MANIFEST_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Obj(&[
    ("script", wire::Schema::Str16),
    ("localFamilies", wire::Schema::List(&wire::Schema::Str16)),
    ("remoteFamilies", wire::Schema::List(&wire::Schema::Str16)),
]));

/// `fontFallbackManifest` over the binary wire.
#[napi(js_name = "fontFallbackManifestWire")]
pub fn font_fallback_manifest_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let user_agent: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::font_fallback_manifest(user_agent)?;
        wire::write_value(w, out, &S_FONT_FALLBACK_MANIFEST_OUT)?;
        Ok(())
    })
}
