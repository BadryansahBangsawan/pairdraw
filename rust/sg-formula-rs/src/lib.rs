//! JS bindings for `packages/scene-graph/src/variables/formula/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isFormulaOperation`.
#[napi(js_name = "isFormulaOperation")]
pub fn is_formula_operation(node: String) -> napi::Result<bool> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::is_formula_operation(node)?;
        Ok(out)
    })
}

/// `formulaOverloads`.
#[napi(js_name = "formulaOverloads")]
pub fn formula_overloads(operator: String) -> napi::Result<String> {
    run(move || {
        let out = port::formula_overloads(operator)?;
        crate::js::to_json(&out)
    })
}

/// `isFormulaReference`.
#[napi(js_name = "isFormulaReference")]
pub fn is_formula_reference(node: String) -> napi::Result<bool> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::is_formula_reference(node)?;
        Ok(out)
    })
}

/// `formulaValueType`.
#[napi(js_name = "formulaValueType")]
pub fn formula_value_type(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::formula_value_type(value)?;
        Ok(out)
    })
}

/// `readFormulaToken`.
#[napi(js_name = "readFormulaToken")]
pub fn read_formula_token(source: String, at: f64) -> napi::Result<String> {
    run(move || {
        let out = port::read_formula_token(source, at)?;
        crate::js::to_json(&out)
    })
}

/// `formulaTokens`.
#[napi(js_name = "formulaTokens")]
pub fn formula_tokens(source: String) -> napi::Result<String> {
    run(move || {
        let out = port::formula_tokens(source)?;
        crate::js::to_json(&out)
    })
}

/// `formulaTokenName`.
#[napi(js_name = "formulaTokenName")]
pub fn formula_token_name(token: String) -> napi::Result<String> {
    run(move || {
        let token = crate::js::from_json(&token)?;
        let out = port::formula_token_name(token)?;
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

static S_IS_FORMULA_OPERATION_0: wire::Schema = wire::Schema::Dyn;

/// `isFormulaOperation` over the binary wire.
#[napi(js_name = "isFormulaOperationWire")]
pub fn is_formula_operation_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_IS_FORMULA_OPERATION_0)?;
        let out = &port::is_formula_operation(node)?;
        w.bool(*out);
        Ok(())
    })
}

static S_FORMULA_OVERLOADS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("operands", wire::Schema::List(&wire::Schema::Dyn)),
    ("result", wire::Schema::Dyn),
]));

/// `formulaOverloads` over the binary wire.
#[napi(js_name = "formulaOverloadsWire")]
pub fn formula_overloads_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        // `formulaOverloads` looks the name up first, so an argument that is not a string fails
        // on the lookup rather than in the wire decode.
        let operator = match wire::read_dyn(r)? {
            Value::String(name) => name,
            _ => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'overloads')".into(),
                );
            }
        };
        let out = &port::formula_overloads(operator)?;
        wire::write_value(w, out, &S_FORMULA_OVERLOADS_OUT)?;
        Ok(())
    })
}

static S_IS_FORMULA_REFERENCE_0: wire::Schema = wire::Schema::Dyn;

/// `isFormulaReference` over the binary wire.
#[napi(js_name = "isFormulaReferenceWire")]
pub fn is_formula_reference_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_IS_FORMULA_REFERENCE_0)?;
        let out = &port::is_formula_reference(node)?;
        w.bool(*out);
        Ok(())
    })
}

static S_FORMULA_VALUE_TYPE_0: wire::Schema = wire::Schema::Dyn;

/// `formulaValueType` over the binary wire.
#[napi(js_name = "formulaValueTypeWire")]
pub fn formula_value_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_FORMULA_VALUE_TYPE_0)?;
        let out = &port::formula_value_type(value)?;
        w.string16(out);
        Ok(())
    })
}

static S_READ_FORMULA_TOKEN_OUT: wire::Schema = wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("text", wire::Schema::Str16),
    ("from", wire::Schema::Num),
    ("to", wire::Schema::Num),
]);

/// `readFormulaToken` over the binary wire.
#[napi(js_name = "readFormulaTokenWire")]
pub fn read_formula_token_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let source: String = r.string16()?;
        let at: f64 = r.f64()?;
        let out = &port::read_formula_token(source, at)?;
        wire::write_value(w, out, &S_READ_FORMULA_TOKEN_OUT)?;
        Ok(())
    })
}

static S_FORMULA_TOKENS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("text", wire::Schema::Str16),
    ("from", wire::Schema::Num),
    ("to", wire::Schema::Num),
]));

/// `formulaTokens` over the binary wire.
#[napi(js_name = "formulaTokensWire")]
pub fn formula_tokens_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let source: String = r.string16()?;
        let out = &port::formula_tokens(source)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_FORMULA_TOKENS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_FORMULA_TOKEN_NAME_0: wire::Schema = wire::Schema::Dyn;
static S_FORMULA_TOKEN_NAME_OUT: wire::Schema = wire::Schema::Dyn;

/// `formulaTokenName` over the binary wire.
#[napi(js_name = "formulaTokenNameWire")]
pub fn formula_token_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let token: serde_json::Value = wire::read_value(r, &S_FORMULA_TOKEN_NAME_0)?;
        let out = &port::formula_token_name(token)?;
        wire::write_value(w, out, &S_FORMULA_TOKEN_NAME_OUT)?;
        Ok(())
    })
}
