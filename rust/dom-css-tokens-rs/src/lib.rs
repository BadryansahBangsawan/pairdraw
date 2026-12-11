//! JS bindings for `packages/dom-css/src/tokens/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `featureConditionCSS`.
#[napi(js_name = "featureConditionCSS")]
pub fn feature_condition_css(arg0: String) -> napi::Result<String> {
    run(move || {
        let arg0 = crate::js::from_json(&arg0)?;
        let out = port::feature_condition_css(arg0)?;
        Ok(out)
    })
}

/// `cssValueTokens`.
#[napi(js_name = "cssValueTokens")]
pub fn css_value_tokens(source: String) -> napi::Result<String> {
    run(move || {
        let out = port::css_value_tokens(source)?;
        crate::js::to_json(&out)
    })
}

/// `cssTokenProperty`.
#[napi(js_name = "cssTokenProperty")]
pub fn css_token_property(token: String) -> napi::Result<String> {
    run(move || {
        let token = crate::js::from_json(&token)?;
        let out = port::css_token_property(token)?;
        crate::js::to_json(&out)
    })
}

/// `tokenSlug`.
#[napi(js_name = "tokenSlug")]
pub fn token_slug(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::token_slug(text)?;
        Ok(out)
    })
}

/// `parseCSSName`.
#[napi(js_name = "parseCSSName")]
pub fn parse_css_name(snippet: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_css_name(snippet)?;
        crate::js::to_json(&out)
    })
}

/// `cssNameCodeSyntax`.
#[napi(js_name = "cssNameCodeSyntax")]
pub fn css_name_code_syntax(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::css_name_code_syntax(name)?;
        Ok(out)
    })
}

/// `cssNameVariableName`.
#[napi(js_name = "cssNameVariableName")]
pub fn css_name_variable_name(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::css_name_variable_name(name)?;
        Ok(out)
    })
}

/// `defaultModeAttributeName`.
#[napi(js_name = "defaultModeAttributeName")]
pub fn default_mode_attribute_name(collection: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let out = port::default_mode_attribute_name(collection)?;
        Ok(out)
    })
}

/// `modeAttribute`.
#[napi(js_name = "modeAttribute")]
pub fn mode_attribute(collection: String, mode: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let mode = crate::js::from_json(&mode)?;
        let out = port::mode_attribute(collection, mode)?;
        crate::js::to_json(&out)
    })
}

/// `defaultModeCondition`.
#[napi(js_name = "defaultModeCondition")]
pub fn default_mode_condition(collection: String, mode: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let mode = crate::js::from_json(&mode)?;
        let out = port::default_mode_condition(collection, mode)?;
        Ok(out)
    })
}

/// `parseFeatureCondition`.
#[napi(js_name = "parseFeatureCondition")]
pub fn parse_feature_condition(css: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_feature_condition(css)?;
        crate::js::to_json(&out)
    })
}

/// `modeConditionName`.
#[napi(js_name = "modeConditionName")]
pub fn mode_condition_name(condition: String, attribute: String) -> napi::Result<String> {
    run(move || {
        let attribute = crate::js::from_json(&attribute)?;
        let out = port::mode_condition_name(condition, attribute)?;
        crate::js::to_json(&out)
    })
}

/// `readCustomProperties`.
#[napi(js_name = "readCustomProperties")]
pub fn read_custom_properties(css: String) -> napi::Result<String> {
    run(move || {
        let out = port::read_custom_properties(css)?;
        crate::js::to_json(&out)
    })
}

/// `modeConditionKey`.
#[napi(js_name = "modeConditionKey")]
pub fn mode_condition_key(condition: String) -> napi::Result<String> {
    run(move || {
        let out = port::mode_condition_key(condition)?;
        Ok(out)
    })
}

/// `parseWithBrowser`.
#[napi(js_name = "parseWithBrowser")]
pub fn parse_with_browser(css_text: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_with_browser(css_text)?;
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

static S_FEATURE_CONDITION_CSS_0: wire::Schema = wire::Schema::Dyn;

/// `featureConditionCSS` over the binary wire.
#[napi(js_name = "featureConditionCSSWire")]
pub fn feature_condition_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arg0: serde_json::Value = wire::read_value(r, &S_FEATURE_CONDITION_CSS_0)?;
        let out = &port::feature_condition_css(arg0)?;
        w.string16(out);
        Ok(())
    })
}

static S_CSS_VALUE_TOKENS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("text", wire::Schema::Str16),
    ("from", wire::Schema::Num),
    ("to", wire::Schema::Num),
]));

/// `cssValueTokens` over the binary wire.
#[napi(js_name = "cssValueTokensWire")]
pub fn css_value_tokens_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let source: String = r.string16()?;
        let out = &port::css_value_tokens(source)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_CSS_VALUE_TOKENS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_CSS_TOKEN_PROPERTY_0: wire::Schema = wire::Schema::Dyn;
static S_CSS_TOKEN_PROPERTY_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `cssTokenProperty` over the binary wire.
#[napi(js_name = "cssTokenPropertyWire")]
pub fn css_token_property_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let token: serde_json::Value = wire::read_value(r, &S_CSS_TOKEN_PROPERTY_0)?;
        let out = &port::css_token_property(token)?;
        wire::write_value(w, out, &S_CSS_TOKEN_PROPERTY_OUT)?;
        Ok(())
    })
}

/// `tokenSlug` over the binary wire.
#[napi(js_name = "tokenSlugWire")]
pub fn token_slug_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::token_slug(text)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_CSS_NAME_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `parseCSSName` over the binary wire.
#[napi(js_name = "parseCSSNameWire")]
pub fn parse_css_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let snippet: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_css_name(snippet)?;
        wire::write_value(w, out, &S_PARSE_CSS_NAME_OUT)?;
        Ok(())
    })
}

/// `cssNameCodeSyntax` over the binary wire.
#[napi(js_name = "cssNameCodeSyntaxWire")]
pub fn css_name_code_syntax_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::css_name_code_syntax(name)?;
        w.string16(out);
        Ok(())
    })
}

/// `cssNameVariableName` over the binary wire.
#[napi(js_name = "cssNameVariableNameWire")]
pub fn css_name_variable_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::css_name_variable_name(name)?;
        w.string16(out);
        Ok(())
    })
}

static S_DEFAULT_MODE_ATTRIBUTE_NAME_0: wire::Schema = wire::Schema::Dyn;

/// `defaultModeAttributeName` over the binary wire.
#[napi(js_name = "defaultModeAttributeNameWire")]
pub fn default_mode_attribute_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_DEFAULT_MODE_ATTRIBUTE_NAME_0)?;
        let out = &port::default_mode_attribute_name(collection)?;
        w.string16(out);
        Ok(())
    })
}

static S_MODE_ATTRIBUTE_0: wire::Schema = wire::Schema::Dyn;
static S_MODE_ATTRIBUTE_1: wire::Schema = wire::Schema::Dyn;
static S_MODE_ATTRIBUTE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("name", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
]);

/// `modeAttribute` over the binary wire.
#[napi(js_name = "modeAttributeWire")]
pub fn mode_attribute_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_MODE_ATTRIBUTE_0)?;
        let mode: serde_json::Value = wire::read_value(r, &S_MODE_ATTRIBUTE_1)?;
        let out = &port::mode_attribute(collection, mode)?;
        wire::write_value(w, out, &S_MODE_ATTRIBUTE_OUT)?;
        Ok(())
    })
}

static S_DEFAULT_MODE_CONDITION_0: wire::Schema = wire::Schema::Dyn;
static S_DEFAULT_MODE_CONDITION_1: wire::Schema = wire::Schema::Dyn;

/// `defaultModeCondition` over the binary wire.
#[napi(js_name = "defaultModeConditionWire")]
pub fn default_mode_condition_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_DEFAULT_MODE_CONDITION_0)?;
        let mode: serde_json::Value = wire::read_value(r, &S_DEFAULT_MODE_CONDITION_1)?;
        let out = &port::default_mode_condition(collection, mode)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_FEATURE_CONDITION_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("rule", wire::Schema::Str16),
    ("feature", wire::Schema::Str16),
    ("value", wire::Schema::Dyn),
]));

/// `parseFeatureCondition` over the binary wire.
#[napi(js_name = "parseFeatureConditionWire")]
pub fn parse_feature_condition_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let css: String = r.string16()?;
        let out = &port::parse_feature_condition(css)?;
        wire::write_value(w, out, &S_PARSE_FEATURE_CONDITION_OUT)?;
        Ok(())
    })
}

static S_MODE_CONDITION_NAME_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `modeConditionName` over the binary wire.
#[napi(js_name = "modeConditionNameWire")]
pub fn mode_condition_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let condition: String = r.string16()?;
        let attribute: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::mode_condition_name(condition, attribute)?;
        wire::write_value(w, out, &S_MODE_CONDITION_NAME_OUT)?;
        Ok(())
    })
}

static S_READ_CUSTOM_PROPERTIES_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "scopes",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("condition", wire::Schema::OptJs(&wire::Schema::Str16)),
            (
                "attribute",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("name", wire::Schema::Str16),
                    ("value", wire::Schema::Str16),
                ])),
            ),
            (
                "label",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("collection", wire::Schema::Str16),
                    ("mode", wire::Schema::Str16),
                ])),
            ),
            ("declarations", wire::Schema::List(&wire::Schema::Dyn)),
            ("insertAt", wire::Schema::Num),
            ("indent", wire::Schema::Str16),
        ])),
    ),
    ("skipped", wire::Schema::List(&wire::Schema::Str16)),
]);

/// `readCustomProperties` over the binary wire.
#[napi(js_name = "readCustomPropertiesWire")]
pub fn read_custom_properties_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let css: String = r.string16()?;
        let out = &port::read_custom_properties(css)?;
        wire::write_value(w, out, &S_READ_CUSTOM_PROPERTIES_OUT)?;
        Ok(())
    })
}

/// `modeConditionKey` over the binary wire.
#[napi(js_name = "modeConditionKeyWire")]
pub fn mode_condition_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let condition: String = r.string16()?;
        let out = &port::mode_condition_key(condition)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_WITH_BROWSER_OUT: wire::Schema =
    wire::Schema::Obj(&[("cssRules", wire::Schema::List(&wire::Schema::Dyn))]);

/// `parseWithBrowser` over the binary wire.
#[napi(js_name = "parseWithBrowserWire")]
pub fn parse_with_browser_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let css_text: String = r.string16()?;
        let out = &port::parse_with_browser(css_text)?;
        wire::write_value(w, out, &S_PARSE_WITH_BROWSER_OUT)?;
        Ok(())
    })
}
