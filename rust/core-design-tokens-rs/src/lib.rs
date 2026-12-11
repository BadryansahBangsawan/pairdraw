//! JS bindings for `packages/core/src/io/formats/design-tokens/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub use design_tokens::js;
pub mod port;
pub mod wire;

pub use design_tokens::utf16;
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

/// `referencePath`.
#[napi(js_name = "referencePath")]
pub fn reference_path(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::reference_path(value)?;
        crate::js::to_json(&out)
    })
}

/// `decodeColor`.
#[napi(js_name = "decodeColor")]
pub fn decode_color(value: String, profile: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let profile = crate::js::from_json(&profile)?;
        let out = port::decode_color(value, profile)?;
        crate::js::to_json(&out)
    })
}

/// `decodeFontWeight`.
#[napi(js_name = "decodeFontWeight")]
pub fn decode_font_weight(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::decode_font_weight(value)?;
        crate::js::to_json(&out)
    })
}

/// `decodeFontFamily`.
#[napi(js_name = "decodeFontFamily")]
pub fn decode_font_family(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::decode_font_family(value)?;
        crate::js::to_json(&out)
    })
}

/// `variableTypeOf`.
#[napi(js_name = "variableTypeOf")]
pub fn variable_type_of(token: String) -> napi::Result<String> {
    run(move || {
        let token = crate::js::from_json(&token)?;
        let out = port::variable_type_of(token)?;
        crate::js::to_json(&out)
    })
}

/// `tokenPath`.
#[napi(js_name = "tokenPath")]
pub fn token_path(name: String) -> napi::Result<Vec<String>> {
    run(move || {
        let out = port::token_path(name)?;
        Ok(out)
    })
}

/// `pathName`.
#[napi(js_name = "pathName")]
pub fn path_name(path: Vec<String>) -> napi::Result<String> {
    run(move || {
        let out = port::path_name(path)?;
        Ok(out)
    })
}

/// `fileSegment`.
#[napi(js_name = "fileSegment")]
pub fn file_segment(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::file_segment(name)?;
        Ok(out)
    })
}

/// `tokenTree`.
#[napi(js_name = "tokenTree")]
pub fn token_tree(tokens: String) -> napi::Result<String> {
    run(move || {
        let mut tokens = crate::js::from_json(&tokens)?;
        let (ret, error): (serde_json::Value, Option<String>) = match port::token_tree(&mut tokens)
        {
            Ok(out) => (serde_json::to_value(&out).map_err(|e| e.to_string())?, None),
            Err(e) => (crate::js::undefined(), Some(e)),
        };
        let mut after = serde_json::Map::new();
        after.insert(
            "0".to_string(),
            serde_json::to_value(&tokens).map_err(|e| e.to_string())?,
        );
        crate::js::to_json(
            &serde_json::json!({ "ret": ret, "after": after, "error": error, "stdout": String::new() }),
        )
    })
}

/// `tokenReference`.
#[napi(js_name = "tokenReference")]
pub fn token_reference(path: Vec<String>) -> napi::Result<String> {
    run(move || {
        let out = port::token_reference(path)?;
        Ok(out)
    })
}

/// `confinedDesignSystemPath`.
#[napi(js_name = "confinedDesignSystemPath")]
pub fn confined_design_system_path(path: String) -> napi::Result<bool> {
    run(move || {
        let out = port::confined_design_system_path(path)?;
        Ok(out)
    })
}

/// `documentTokens`.
#[napi(js_name = "documentTokens")]
pub fn document_tokens(parsed: String) -> napi::Result<String> {
    run(move || {
        let parsed = crate::js::from_json(&parsed)?;
        let out = port::document_tokens(parsed)?;
        crate::js::to_json(&out)
    })
}

/// `readDesignTokens`.
#[napi(js_name = "readDesignTokens")]
pub fn read_design_tokens(files: String) -> napi::Result<String> {
    run(move || {
        let files = crate::js::from_json(&files)?;
        let out = port::read_design_tokens(files)?;
        crate::js::to_json(&out)
    })
}

/// `isShadow`.
#[napi(js_name = "isShadow")]
pub fn is_shadow(effect: String) -> napi::Result<bool> {
    run(move || {
        let effect = crate::js::from_json(&effect)?;
        let out = port::is_shadow(effect)?;
        Ok(out)
    })
}

/// `withOriginalName`.
#[napi(js_name = "withOriginalName")]
pub fn with_original_name(token: String, name: String, path: Vec<String>) -> napi::Result<String> {
    run(move || {
        let token = crate::js::from_json(&token)?;
        let out = port::with_original_name(token, name, path)?;
        crate::js::to_json(&out)
    })
}

/// `designTokenIssueMessage`.
#[napi(js_name = "designTokenIssueMessage")]
pub fn design_token_issue_message(issue: String) -> napi::Result<String> {
    run(move || {
        let issue = crate::js::from_json(&issue)?;
        let out = port::design_token_issue_message(issue)?;
        crate::js::to_json(&out)
    })
}

/// `trimNumber`.
#[napi(js_name = "trimNumber")]
pub fn trim_number(value: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::trim_number(value)?;
        Ok(out)
    })
}

/// `colorTokenValue`.
#[napi(js_name = "colorTokenValue")]
pub fn color_token_value(color: String, profile: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let profile = crate::js::from_json(&profile)?;
        let out = port::color_token_value(color, profile)?;
        crate::js::to_json(&out)
    })
}

/// `dimensionTokenValue`.
#[napi(js_name = "dimensionTokenValue")]
pub fn dimension_token_value(px: f64) -> napi::Result<String> {
    run(move || {
        let out = port::dimension_token_value(px)?;
        crate::js::to_json(&out)
    })
}

/// `shadowTokenValue`.
#[napi(js_name = "shadowTokenValue")]
pub fn shadow_token_value(effects: String, profile: String) -> napi::Result<String> {
    run(move || {
        let effects = crate::js::from_json(&effects)?;
        let profile = crate::js::from_json(&profile)?;
        let out = port::shadow_token_value(effects, profile)?;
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

static S_REFERENCE_PATH_0: wire::Schema = wire::Schema::Dyn;
static S_REFERENCE_PATH_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16));

/// `referencePath` over the binary wire.
#[napi(js_name = "referencePathWire")]
pub fn reference_path_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_REFERENCE_PATH_0)?;
        let out = &port::reference_path(value)?;
        wire::write_value(w, out, &S_REFERENCE_PATH_OUT)?;
        Ok(())
    })
}

static S_DECODE_COLOR_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_COLOR_1: wire::Schema = wire::Schema::Dyn;
static S_DECODE_COLOR_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]));

/// `decodeColor` over the binary wire.
#[napi(js_name = "decodeColorWire")]
pub fn decode_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_DECODE_COLOR_0)?;
        let profile: serde_json::Value = wire::read_value(r, &S_DECODE_COLOR_1)?;
        let out = &port::decode_color(value, profile)?;
        wire::write_value(w, out, &S_DECODE_COLOR_OUT)?;
        Ok(())
    })
}

static S_DECODE_FONT_WEIGHT_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_FONT_WEIGHT_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `decodeFontWeight` over the binary wire.
#[napi(js_name = "decodeFontWeightWire")]
pub fn decode_font_weight_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_DECODE_FONT_WEIGHT_0)?;
        let out = &port::decode_font_weight(value)?;
        wire::write_value(w, out, &S_DECODE_FONT_WEIGHT_OUT)?;
        Ok(())
    })
}

static S_DECODE_FONT_FAMILY_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_FONT_FAMILY_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `decodeFontFamily` over the binary wire.
#[napi(js_name = "decodeFontFamilyWire")]
pub fn decode_font_family_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_DECODE_FONT_FAMILY_0)?;
        let out = &port::decode_font_family(value)?;
        wire::write_value(w, out, &S_DECODE_FONT_FAMILY_OUT)?;
        Ok(())
    })
}

static S_VARIABLE_TYPE_OF_0: wire::Schema = wire::Schema::Dyn;
static S_VARIABLE_TYPE_OF_OUT: wire::Schema = wire::Schema::Dyn;

/// `variableTypeOf` over the binary wire.
#[napi(js_name = "variableTypeOfWire")]
pub fn variable_type_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let token: serde_json::Value = wire::read_value(r, &S_VARIABLE_TYPE_OF_0)?;
        let out = &port::variable_type_of(token)?;
        wire::write_value(w, out, &S_VARIABLE_TYPE_OF_OUT)?;
        Ok(())
    })
}

/// `tokenPath` over the binary wire.
#[napi(js_name = "tokenPathWire")]
pub fn token_path_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::token_path(name)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `pathName` over the binary wire.
#[napi(js_name = "pathNameWire")]
pub fn path_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::path_name(path)?;
        w.string16(out);
        Ok(())
    })
}

/// `fileSegment` over the binary wire.
#[napi(js_name = "fileSegmentWire")]
pub fn file_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::file_segment(name)?;
        w.string16(out);
        Ok(())
    })
}

/// `tokenReference` over the binary wire.
#[napi(js_name = "tokenReferenceWire")]
pub fn token_reference_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::token_reference(path)?;
        w.string16(out);
        Ok(())
    })
}

/// `confinedDesignSystemPath` over the binary wire.
#[napi(js_name = "confinedDesignSystemPathWire")]
pub fn confined_design_system_path_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: String = r.string16()?;
        let out = &port::confined_design_system_path(path)?;
        w.bool(*out);
        Ok(())
    })
}

static S_DOCUMENT_TOKENS_0: wire::Schema = wire::Schema::Dyn;
static S_DOCUMENT_TOKENS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("path", wire::Schema::List(&wire::Schema::Str16)),
    ("name", wire::Schema::Str16),
    ("type", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("value", wire::Schema::Dyn),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("extensions", wire::Schema::Map16(&wire::Schema::Dyn)),
]));

/// `documentTokens` over the binary wire.
#[napi(js_name = "documentTokensWire")]
pub fn document_tokens_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let parsed: serde_json::Value = wire::read_value(r, &S_DOCUMENT_TOKENS_0)?;
        let out = &port::document_tokens(parsed)?;
        wire::write_value(w, out, &S_DOCUMENT_TOKENS_OUT)?;
        Ok(())
    })
}

static S_READ_DESIGN_TOKENS_0: wire::Schema = wire::Schema::Dyn;
static S_READ_DESIGN_TOKENS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "collections",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("modes", wire::Schema::List(&wire::Schema::Dyn)),
            ("modeAttribute", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "composites",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("path", wire::Schema::List(&wire::Schema::Str16)),
            ("name", wire::Schema::Str16),
            ("type", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("value", wire::Schema::Dyn),
            ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("extensions", wire::Schema::Map16(&wire::Schema::Dyn)),
        ])),
    ),
    ("issues", wire::Schema::List(&wire::Schema::Dyn)),
]);

/// `readDesignTokens` over the binary wire.
#[napi(js_name = "readDesignTokensWire")]
pub fn read_design_tokens_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let files: serde_json::Value = wire::read_value(r, &S_READ_DESIGN_TOKENS_0)?;
        let out = &port::read_design_tokens(files)?;
        wire::write_value(w, out, &S_READ_DESIGN_TOKENS_OUT)?;
        Ok(())
    })
}

static S_IS_SHADOW_0: wire::Schema = wire::Schema::Dyn;

/// `isShadow` over the binary wire.
#[napi(js_name = "isShadowWire")]
pub fn is_shadow_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effect: serde_json::Value = wire::read_value(r, &S_IS_SHADOW_0)?;
        let out = &port::is_shadow(effect)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_WITH_ORIGINAL_NAME_0: wire::Schema = wire::Schema::Dyn;
static S_WITH_ORIGINAL_NAME_OUT: wire::Schema = wire::Schema::Obj(&[
    ("$type", wire::Schema::Str16),
    ("$value", wire::Schema::Dyn),
    ("$description", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "$extensions",
        wire::Schema::OptJs(&wire::Schema::Map16(&wire::Schema::Dyn)),
    ),
]);

/// `withOriginalName` over the binary wire.
#[napi(js_name = "withOriginalNameWire")]
pub fn with_original_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let token: serde_json::Value = wire::read_value(r, &S_WITH_ORIGINAL_NAME_0)?;
        let name: String = r.string16()?;
        let path: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::with_original_name(token, name, path)?;
        wire::write_value(w, out, &S_WITH_ORIGINAL_NAME_OUT)?;
        Ok(())
    })
}

static S_DESIGN_TOKEN_ISSUE_MESSAGE_0: wire::Schema = wire::Schema::Dyn;
static S_DESIGN_TOKEN_ISSUE_MESSAGE_OUT: wire::Schema = wire::Schema::Str16;

/// `designTokenIssueMessage` over the binary wire.
#[napi(js_name = "designTokenIssueMessageWire")]
pub fn design_token_issue_message_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let issue: serde_json::Value = wire::read_value(r, &S_DESIGN_TOKEN_ISSUE_MESSAGE_0)?;
        let out = &port::design_token_issue_message(issue)?;
        wire::write_value(w, out, &S_DESIGN_TOKEN_ISSUE_MESSAGE_OUT)?;
        Ok(())
    })
}

/// `trimNumber` over the binary wire.
#[napi(js_name = "trimNumberWire")]
pub fn trim_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: f64 = r.f64()?;
        let out = &port::trim_number(value)?;
        w.f64(*out);
        Ok(())
    })
}

static S_COLOR_TOKEN_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_COLOR_TOKEN_VALUE_1: wire::Schema = wire::Schema::Dyn;
static S_COLOR_TOKEN_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `colorTokenValue` over the binary wire.
#[napi(js_name = "colorTokenValueWire")]
pub fn color_token_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_COLOR_TOKEN_VALUE_0)?;
        let profile: serde_json::Value = wire::read_value(r, &S_COLOR_TOKEN_VALUE_1)?;
        let out = &port::color_token_value(color, profile)?;
        wire::write_value(w, out, &S_COLOR_TOKEN_VALUE_OUT)?;
        Ok(())
    })
}

static S_DIMENSION_TOKEN_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `dimensionTokenValue` over the binary wire.
#[napi(js_name = "dimensionTokenValueWire")]
pub fn dimension_token_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let px: f64 = r.f64()?;
        let out = &port::dimension_token_value(px)?;
        wire::write_value(w, out, &S_DIMENSION_TOKEN_VALUE_OUT)?;
        Ok(())
    })
}

static S_SHADOW_TOKEN_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_SHADOW_TOKEN_VALUE_1: wire::Schema = wire::Schema::Dyn;
static S_SHADOW_TOKEN_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `shadowTokenValue` over the binary wire.
#[napi(js_name = "shadowTokenValueWire")]
pub fn shadow_token_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effects: serde_json::Value = wire::read_value(r, &S_SHADOW_TOKEN_VALUE_0)?;
        let profile: serde_json::Value = wire::read_value(r, &S_SHADOW_TOKEN_VALUE_1)?;
        let out = &port::shadow_token_value(effects, profile)?;
        wire::write_value(w, out, &S_SHADOW_TOKEN_VALUE_OUT)?;
        Ok(())
    })
}
