//! JS bindings for `packages/emit/src/estree.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseModule`.
#[napi(js_name = "parseModule")]
pub fn parse_module(source: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_module(source)?;
        crate::js::to_json(&out)
    })
}

/// `parseExpression`.
#[napi(js_name = "parseExpression")]
pub fn parse_expression(source: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_expression(source)?;
        crate::js::to_json(&out)
    })
}

/// `parseType`.
#[napi(js_name = "parseType")]
pub fn parse_type(source: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_type(source)?;
        crate::js::to_json(&out)
    })
}

/// `isNode`.
#[napi(js_name = "isNode")]
pub fn is_node(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::is_node(value)?;
        Ok(out)
    })
}

/// `child`.
#[napi(js_name = "child")]
pub fn child(node: String, key: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::child(node, key)?;
        crate::js::to_json(&out)
    })
}

/// `children`.
#[napi(js_name = "children")]
pub fn children(node: String, key: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::children(node, key)?;
        crate::js::to_json(&out)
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

/// `printExpression`.
#[napi(js_name = "printExpression")]
pub fn print_expression(expression: String) -> napi::Result<String> {
    run(move || {
        let expression = crate::js::from_json(&expression)?;
        port::print_expression(expression)
    })
}

/// `fill`.
#[napi(js_name = "fill")]
pub fn fill(template: String, holes: String) -> napi::Result<String> {
    run(move || {
        let template = crate::js::from_json(&template)?;
        let holes = crate::js::from_json(&holes)?;
        let out = port::fill(template, holes)?;
        crate::js::to_json(&out)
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

/// `string`.
#[napi(js_name = "string")]
pub fn string(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::string(value)?;
        crate::js::to_json(&out)
    })
}

/// `number`.
#[napi(js_name = "number")]
pub fn number(value: f64) -> napi::Result<String> {
    run(move || {
        let out = port::number(value)?;
        crate::js::to_json(&out)
    })
}

/// `isIdentifierName`.
#[napi(js_name = "isIdentifierName")]
pub fn is_identifier_name(name: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_identifier_name(name)?;
        Ok(out)
    })
}

/// `object`.
#[napi(js_name = "object")]
pub fn object(entries: String) -> napi::Result<String> {
    run(move || {
        let entries = crate::js::from_json(&entries)?;
        let out = port::object(entries)?;
        crate::js::to_json(&out)
    })
}

/// `array`.
#[napi(js_name = "array")]
pub fn array(elements: String) -> napi::Result<String> {
    run(move || {
        let elements = crate::js::from_json(&elements)?;
        let out = port::array(elements)?;
        crate::js::to_json(&out)
    })
}

/// `member`.
#[napi(js_name = "member")]
pub fn member(object: String, key: String) -> napi::Result<String> {
    run(move || {
        let object = crate::js::from_json(&object)?;
        let out = port::member(object, key)?;
        crate::js::to_json(&out)
    })
}

/// `json`.
#[napi(js_name = "json")]
pub fn json(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::json(value)?;
        crate::js::to_json(&out)
    })
}

/// `call`.
#[napi(js_name = "call")]
pub fn call(callee: String, args: String) -> napi::Result<String> {
    run(move || {
        let args = crate::js::from_json(&args)?;
        let out = port::call(callee, args)?;
        crate::js::to_json(&out)
    })
}

/// `stringUnionType`.
#[napi(js_name = "stringUnionType")]
pub fn string_union_type(values: Vec<String>) -> napi::Result<String> {
    run(move || {
        let out = port::string_union_type(values)?;
        crate::js::to_json(&out)
    })
}

/// `objectType`.
#[napi(js_name = "objectType")]
pub fn object_type(entries: String) -> napi::Result<String> {
    run(move || {
        let entries = crate::js::from_json(&entries)?;
        let out = port::object_type(entries)?;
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

static S_IS_NODE_0: wire::Schema = wire::Schema::Dyn;

/// `isNode` over the binary wire.
#[napi(js_name = "isNodeWire")]
pub fn is_node_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_IS_NODE_0)?;
        let out = &port::is_node(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_CHILD_OUT: wire::Schema = wire::Schema::Dyn;

/// `child` over the binary wire.
#[napi(js_name = "childWire")]
pub fn child_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let key: String = r.string16()?;
        let out = &port::child(node, key)?;
        wire::write_value(w, out, &S_CHILD_OUT)?;
        Ok(())
    })
}

static S_CHILDREN_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `children` over the binary wire.
#[napi(js_name = "childrenWire")]
pub fn children_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let key: String = r.string16()?;
        let out = &port::children(node, key)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_CHILDREN_OUT.inner())?;
        }
        Ok(())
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

static S_STRING_OUT: wire::Schema = wire::Schema::Dyn;

/// `string` over the binary wire.
#[napi(js_name = "stringWire")]
pub fn string_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::string(value)?;
        wire::write_value(w, out, &S_STRING_OUT)?;
        Ok(())
    })
}

static S_NUMBER_OUT: wire::Schema = wire::Schema::Dyn;

/// `number` over the binary wire.
#[napi(js_name = "numberWire")]
pub fn number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: f64 = r.f64()?;
        let out = &port::number(value)?;
        wire::write_value(w, out, &S_NUMBER_OUT)?;
        Ok(())
    })
}

/// `isIdentifierName` over the binary wire.
#[napi(js_name = "isIdentifierNameWire")]
pub fn is_identifier_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::is_identifier_name(name)?;
        w.bool(*out);
        Ok(())
    })
}

static S_OBJECT_0: wire::Schema = wire::Schema::Dyn;
static S_OBJECT_OUT: wire::Schema = wire::Schema::Dyn;

/// `object` over the binary wire.
#[napi(js_name = "objectWire")]
pub fn object_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let entries: serde_json::Value = wire::read_value(r, &S_OBJECT_0)?;
        let out = &port::object(entries)?;
        wire::write_value(w, out, &S_OBJECT_OUT)?;
        Ok(())
    })
}

static S_ARRAY_0: wire::Schema = wire::Schema::Dyn;
static S_ARRAY_OUT: wire::Schema = wire::Schema::Dyn;

/// `array` over the binary wire.
#[napi(js_name = "arrayWire")]
pub fn array_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let elements: serde_json::Value = wire::read_value(r, &S_ARRAY_0)?;
        let out = &port::array(elements)?;
        wire::write_value(w, out, &S_ARRAY_OUT)?;
        Ok(())
    })
}

static S_MEMBER_0: wire::Schema = wire::Schema::Dyn;
static S_MEMBER_OUT: wire::Schema = wire::Schema::Dyn;

/// `member` over the binary wire.
#[napi(js_name = "memberWire")]
pub fn member_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let object: serde_json::Value = wire::read_value(r, &S_MEMBER_0)?;
        let key: String = r.string16()?;
        let out = &port::member(object, key)?;
        wire::write_value(w, out, &S_MEMBER_OUT)?;
        Ok(())
    })
}

static S_JSON_0: wire::Schema = wire::Schema::Dyn;
static S_JSON_OUT: wire::Schema = wire::Schema::Dyn;

/// `json` over the binary wire.
#[napi(js_name = "jsonWire")]
pub fn json_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_JSON_0)?;
        let out = &port::json(value)?;
        wire::write_value(w, out, &S_JSON_OUT)?;
        Ok(())
    })
}

static S_CALL_1: wire::Schema = wire::Schema::Dyn;
static S_CALL_OUT: wire::Schema = wire::Schema::Dyn;

/// `call` over the binary wire.
#[napi(js_name = "callWire")]
pub fn call_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let callee: String = r.string16()?;
        let args: serde_json::Value = wire::read_value(r, &S_CALL_1)?;
        let out = &port::call(callee, args)?;
        wire::write_value(w, out, &S_CALL_OUT)?;
        Ok(())
    })
}

static S_STRING_UNION_TYPE_OUT: wire::Schema = wire::Schema::Dyn;

/// `stringUnionType` over the binary wire.
#[napi(js_name = "stringUnionTypeWire")]
pub fn string_union_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let values: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::string_union_type(values)?;
        wire::write_value(w, out, &S_STRING_UNION_TYPE_OUT)?;
        Ok(())
    })
}

static S_OBJECT_TYPE_0: wire::Schema = wire::Schema::Dyn;
static S_OBJECT_TYPE_OUT: wire::Schema = wire::Schema::Dyn;

/// `objectType` over the binary wire.
#[napi(js_name = "objectTypeWire")]
pub fn object_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let entries: serde_json::Value = wire::read_value(r, &S_OBJECT_TYPE_0)?;
        let out = &port::object_type(entries)?;
        wire::write_value(w, out, &S_OBJECT_TYPE_OUT)?;
        Ok(())
    })
}
