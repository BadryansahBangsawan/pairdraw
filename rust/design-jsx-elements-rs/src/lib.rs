//! JS bindings for `packages/design-jsx/src/elements.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `elementNodeType`.
#[napi(js_name = "elementNodeType")]
pub fn element_node_type(runtime_type: String) -> napi::Result<String> {
    run(move || {
        let out = port::element_node_type(runtime_type)?;
        crate::js::to_json(&out)
    })
}

/// `elementTag`.
#[napi(js_name = "elementTag")]
pub fn element_tag(r#type: String) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::element_tag(r#type)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `elementProps`.
#[napi(js_name = "elementProps")]
pub fn element_props(runtime_type: String) -> napi::Result<String> {
    run(move || {
        let out = port::element_props(runtime_type)?;
        crate::js::to_json(&out)
    })
}

/// `elementPropsByName`.
#[napi(js_name = "elementPropsByName")]
pub fn element_props_by_name(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::element_props_by_name(name)?;
        crate::js::to_json(&out)
    })
}

/// `elementSchema`.
#[napi(js_name = "elementSchema")]
pub fn element_schema(runtime_type: String) -> napi::Result<String> {
    run(move || {
        let out = port::element_schema(runtime_type)?;
        crate::js::to_json(&out)
    })
}

/// `elementOwnLayer`.
#[napi(js_name = "elementOwnLayer")]
pub fn element_own_layer(runtime_type: String) -> napi::Result<String> {
    run(move || {
        let out = port::element_own_layer(runtime_type)?;
        crate::js::to_json(&out)
    })
}

/// `elementBindings`.
#[napi(js_name = "elementBindings")]
pub fn element_bindings() -> napi::Result<String> {
    run(move || {
        let out = port::element_bindings()?;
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

static S_ELEMENT_NODE_TYPE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `elementNodeType` over the binary wire.
#[napi(js_name = "elementNodeTypeWire")]
pub fn element_node_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let runtime_type: String = r.string16()?;
        let out = &port::element_node_type(runtime_type)?;
        wire::write_value(w, out, &S_ELEMENT_NODE_TYPE_OUT)?;
        Ok(())
    })
}

/// `elementTag` over the binary wire.
#[napi(js_name = "elementTagWire")]
pub fn element_tag_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: String = r.string16()?;
        let out = &port::element_tag(r#type)?;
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

static S_ELEMENT_PROPS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Str16);

/// `elementProps` over the binary wire.
#[napi(js_name = "elementPropsWire")]
pub fn element_props_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let runtime_type: String = r.string16()?;
        let out = &port::element_props(runtime_type)?;
        wire::write_value(w, out, &S_ELEMENT_PROPS_OUT)?;
        Ok(())
    })
}

static S_ELEMENT_PROPS_BY_NAME_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16));

/// `elementPropsByName` over the binary wire.
#[napi(js_name = "elementPropsByNameWire")]
pub fn element_props_by_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::element_props_by_name(name)?;
        wire::write_value(w, out, &S_ELEMENT_PROPS_BY_NAME_OUT)?;
        Ok(())
    })
}

static S_ELEMENT_SCHEMA_OUT: wire::Schema = wire::Schema::Dyn;

/// `elementSchema` over the binary wire.
#[napi(js_name = "elementSchemaWire")]
pub fn element_schema_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let runtime_type: String = r.string16()?;
        let out = &port::element_schema(runtime_type)?;
        wire::write_value(w, out, &S_ELEMENT_SCHEMA_OUT)?;
        Ok(())
    })
}

static S_ELEMENT_OWN_LAYER_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[("layer", wire::Schema::Dyn)]));

/// `elementOwnLayer` over the binary wire.
#[napi(js_name = "elementOwnLayerWire")]
pub fn element_own_layer_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let runtime_type: String = r.string16()?;
        let out = &port::element_own_layer(runtime_type)?;
        wire::write_value(w, out, &S_ELEMENT_OWN_LAYER_OUT)?;
        Ok(())
    })
}

/// `elementBindings` over the binary wire.
#[napi(js_name = "elementBindingsWire")]
pub fn element_bindings_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::element_bindings()?;
        w.string16(out);
        Ok(())
    })
}
