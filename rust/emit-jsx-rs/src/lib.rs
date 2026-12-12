//! JS bindings for `packages/emit/src/jsx.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `printJSX`.
#[napi(js_name = "printJSX")]
pub fn print_jsx(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        port::print_jsx(node)
    })
}

/// `printModule`.
#[napi(js_name = "printModule")]
pub fn print_module(program: String) -> napi::Result<String> {
    run(move || {
        let program = crate::js::from_json(&program)?;
        port::print_module(program)
    })
}

/// `identifier`.
#[napi(js_name = "identifier")]
pub fn identifier(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::identifier(name)?;
        crate::js::to_json(&out)
    })
}

/// `literal`.
#[napi(js_name = "literal")]
pub fn literal(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::literal(value)?;
        crate::js::to_json(&out)
    })
}

/// `container`.
#[napi(js_name = "container")]
pub fn container(expression: String) -> napi::Result<String> {
    run(move || {
        let expression = crate::js::from_json(&expression)?;
        let out = port::container(expression)?;
        crate::js::to_json(&out)
    })
}

/// `whitespace`.
#[napi(js_name = "whitespace")]
pub fn whitespace(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::whitespace(value)?;
        crate::js::to_json(&out)
    })
}

/// `stringValue`.
#[napi(js_name = "stringValue")]
pub fn string_value(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::string_value(value)?;
        crate::js::to_json(&out)
    })
}

/// `spread`.
#[napi(js_name = "spread")]
pub fn spread(argument: String) -> napi::Result<String> {
    run(move || {
        let argument = crate::js::from_json(&argument)?;
        let out = port::spread(argument)?;
        crate::js::to_json(&out)
    })
}

/// `attribute`.
#[napi(js_name = "attribute")]
pub fn attribute(name: String, value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::attribute(name, value)?;
        crate::js::to_json(&out)
    })
}

/// `text`.
#[napi(js_name = "text")]
pub fn text(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::text(value)?;
        crate::js::to_json(&out)
    })
}

/// `inlineText`.
#[napi(js_name = "inlineText")]
pub fn inline_text(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::inline_text(value)?;
        crate::js::to_json(&out)
    })
}

/// `element`.
#[napi(js_name = "element")]
pub fn element(
    tag: String,
    attributes: String,
    children: String,
    depth: f64,
    inline: Option<bool>,
) -> napi::Result<String> {
    run(move || {
        let attributes = crate::js::from_json(&attributes)?;
        let children = crate::js::from_json(&children)?;
        let out = port::element(tag, attributes, children, depth, inline)?;
        crate::js::to_json(&out)
    })
}

/// `fragment`.
#[napi(js_name = "fragment")]
pub fn fragment(children: String, depth: f64) -> napi::Result<String> {
    run(move || {
        let children = crate::js::from_json(&children)?;
        let out = port::fragment(children, depth)?;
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

static S_IDENTIFIER_OUT: wire::Schema = wire::Schema::Dyn;

/// `identifier` over the binary wire.
#[napi(js_name = "identifierWire")]
pub fn identifier_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::identifier(name)?;
        wire::write_value(w, out, &S_IDENTIFIER_OUT)?;
        Ok(())
    })
}

static S_LITERAL_0: wire::Schema = wire::Schema::Dyn;
static S_LITERAL_OUT: wire::Schema = wire::Schema::Dyn;

/// `literal` over the binary wire.
#[napi(js_name = "literalWire")]
pub fn literal_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_LITERAL_0)?;
        let out = &port::literal(value)?;
        wire::write_value(w, out, &S_LITERAL_OUT)?;
        Ok(())
    })
}

static S_CONTAINER_0: wire::Schema = wire::Schema::Dyn;
static S_CONTAINER_OUT: wire::Schema = wire::Schema::Dyn;

/// `container` over the binary wire.
#[napi(js_name = "containerWire")]
pub fn container_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let expression: serde_json::Value = wire::read_value(r, &S_CONTAINER_0)?;
        let out = &port::container(expression)?;
        wire::write_value(w, out, &S_CONTAINER_OUT)?;
        Ok(())
    })
}

static S_WHITESPACE_OUT: wire::Schema = wire::Schema::Dyn;

/// `whitespace` over the binary wire.
#[napi(js_name = "whitespaceWire")]
pub fn whitespace_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::whitespace(value)?;
        wire::write_value(w, out, &S_WHITESPACE_OUT)?;
        Ok(())
    })
}

static S_STRING_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `stringValue` over the binary wire.
#[napi(js_name = "stringValueWire")]
pub fn string_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::string_value(value)?;
        wire::write_value(w, out, &S_STRING_VALUE_OUT)?;
        Ok(())
    })
}

static S_SPREAD_0: wire::Schema = wire::Schema::Dyn;
static S_SPREAD_OUT: wire::Schema = wire::Schema::Dyn;

/// `spread` over the binary wire.
#[napi(js_name = "spreadWire")]
pub fn spread_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let argument: serde_json::Value = wire::read_value(r, &S_SPREAD_0)?;
        let out = &port::spread(argument)?;
        wire::write_value(w, out, &S_SPREAD_OUT)?;
        Ok(())
    })
}

static S_ATTRIBUTE_OUT: wire::Schema = wire::Schema::Dyn;

/// `attribute` over the binary wire.
#[napi(js_name = "attributeWire")]
pub fn attribute_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let value: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::attribute(name, value)?;
        wire::write_value(w, out, &S_ATTRIBUTE_OUT)?;
        Ok(())
    })
}

static S_TEXT_OUT: wire::Schema = wire::Schema::Dyn;

/// `text` over the binary wire.
#[napi(js_name = "textWire")]
pub fn text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::text(value)?;
        wire::write_value(w, out, &S_TEXT_OUT)?;
        Ok(())
    })
}

static S_INLINE_TEXT_OUT: wire::Schema = wire::Schema::Dyn;

/// `inlineText` over the binary wire.
#[napi(js_name = "inlineTextWire")]
pub fn inline_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::inline_text(value)?;
        wire::write_value(w, out, &S_INLINE_TEXT_OUT)?;
        Ok(())
    })
}

static S_ELEMENT_1: wire::Schema = wire::Schema::Dyn;
static S_ELEMENT_2: wire::Schema = wire::Schema::Dyn;
static S_ELEMENT_OUT: wire::Schema = wire::Schema::Dyn;

/// `element` over the binary wire.
#[napi(js_name = "elementWire")]
pub fn element_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tag: String = r.string16()?;
        let attributes: serde_json::Value = wire::read_value(r, &S_ELEMENT_1)?;
        let children: serde_json::Value = wire::read_value(r, &S_ELEMENT_2)?;
        let depth: f64 = r.f64()?;
        let inline: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::element(tag, attributes, children, depth, inline)?;
        wire::write_value(w, out, &S_ELEMENT_OUT)?;
        Ok(())
    })
}

static S_FRAGMENT_0: wire::Schema = wire::Schema::Dyn;
static S_FRAGMENT_OUT: wire::Schema = wire::Schema::Dyn;

/// `fragment` over the binary wire.
#[napi(js_name = "fragmentWire")]
pub fn fragment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let children: serde_json::Value = wire::read_value(r, &S_FRAGMENT_0)?;
        let depth: f64 = r.f64()?;
        let out = &port::fragment(children, depth)?;
        wire::write_value(w, out, &S_FRAGMENT_OUT)?;
        Ok(())
    })
}
