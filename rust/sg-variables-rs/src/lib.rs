//! JS bindings for `packages/scene-graph/src/variables/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `boundNumberValue`.
#[napi(js_name = "boundNumberValue")]
pub fn bound_number_value(field: String, value: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let value = crate::js::from_json(&value)?;
        let out = port::bound_number_value(field, value)?;
        crate::js::to_json(&out)
    })
}

/// `listBindingsAfterEdit`.
#[napi(js_name = "listBindingsAfterEdit")]
pub fn list_bindings_after_edit(
    bound_variables: String,
    list: String,
    sources: String,
) -> napi::Result<String> {
    run(move || {
        let bound_variables = crate::js::from_json(&bound_variables)?;
        let list = crate::js::from_json(&list)?;
        let sources = crate::js::from_json(&sources)?;
        let out = port::list_bindings_after_edit(bound_variables, list, sources)?;
        crate::js::to_json(&out)
    })
}

/// `effectColorBindingTarget`.
#[napi(js_name = "effectColorBindingTarget")]
pub fn effect_color_binding_target(field: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::effect_color_binding_target(field)?;
        crate::js::to_json(&out)
    })
}

/// `effectBindingTarget`.
#[napi(js_name = "effectBindingTarget")]
pub fn effect_binding_target(field: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::effect_binding_target(field)?;
        crate::js::to_json(&out)
    })
}

/// `layoutGridBindingTarget`.
#[napi(js_name = "layoutGridBindingTarget")]
pub fn layout_grid_binding_target(field: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::layout_grid_binding_target(field)?;
        crate::js::to_json(&out)
    })
}

/// `isNumericVariableBindingField`.
#[napi(js_name = "isNumericVariableBindingField")]
pub fn is_numeric_variable_binding_field(field: String) -> napi::Result<bool> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::is_numeric_variable_binding_field(field)?;
        Ok(out)
    })
}

/// `paintBindingTarget`.
#[napi(js_name = "paintBindingTarget")]
pub fn paint_binding_target(field: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::paint_binding_target(field)?;
        crate::js::to_json(&out)
    })
}

/// `uniformBindingTarget`.
#[napi(js_name = "uniformBindingTarget")]
pub fn uniform_binding_target(field: String) -> napi::Result<String> {
    run(move || {
        let field = crate::js::from_json(&field)?;
        let out = port::uniform_binding_target(field)?;
        crate::js::to_json(&out)
    })
}

/// `tokenNumberFromUnit`.
#[napi(js_name = "tokenNumberFromUnit")]
pub fn token_number_from_unit(value: f64, unit: String) -> napi::Result<f64> {
    run(move || {
        let out = port::token_number_from_unit(value, unit)?;
        Ok(out)
    })
}

/// `tokenNumberInUnit`.
#[napi(js_name = "tokenNumberInUnit")]
pub fn token_number_in_unit(value: f64, unit: String) -> napi::Result<f64> {
    run(move || {
        let out = port::token_number_in_unit(value, unit)?;
        Ok(out)
    })
}

/// `runBindingScale`.
#[napi(js_name = "runBindingScale")]
pub fn run_binding_scale(node: String, style: String, field: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let style = crate::js::from_json(&style)?;
        let field = crate::js::from_json(&field)?;
        let out = port::run_binding_scale(node, style, field)?;
        crate::js::to_json(&out)
    })
}

/// `modesDefaultFirst`.
#[napi(js_name = "modesDefaultFirst")]
pub fn modes_default_first(collection: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let out = port::modes_default_first(collection)?;
        crate::js::to_json(&out)
    })
}

/// `modesInListedOrder`.
#[napi(js_name = "modesInListedOrder")]
pub fn modes_in_listed_order(collection: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let out = port::modes_in_listed_order(collection)?;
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

static S_BOUND_NUMBER_VALUE_0: wire::Schema = wire::Schema::Dyn;
static S_BOUND_NUMBER_VALUE_1: wire::Schema = wire::Schema::Dyn;
static S_BOUND_NUMBER_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `boundNumberValue` over the binary wire.
#[napi(js_name = "boundNumberValueWire")]
pub fn bound_number_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_BOUND_NUMBER_VALUE_0)?;
        let value: serde_json::Value = wire::read_value(r, &S_BOUND_NUMBER_VALUE_1)?;
        let out = &port::bound_number_value(field, value)?;
        wire::write_value(w, out, &S_BOUND_NUMBER_VALUE_OUT)?;
        Ok(())
    })
}

static S_LIST_BINDINGS_AFTER_EDIT_0: wire::Schema = wire::Schema::Dyn;
static S_LIST_BINDINGS_AFTER_EDIT_1: wire::Schema = wire::Schema::Dyn;
static S_LIST_BINDINGS_AFTER_EDIT_2: wire::Schema = wire::Schema::Dyn;
static S_LIST_BINDINGS_AFTER_EDIT_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Str16);

/// `listBindingsAfterEdit` over the binary wire.
#[napi(js_name = "listBindingsAfterEditWire")]
pub fn list_bindings_after_edit_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bound_variables: serde_json::Value =
            wire::read_value(r, &S_LIST_BINDINGS_AFTER_EDIT_0)?;
        let list: serde_json::Value = wire::read_value(r, &S_LIST_BINDINGS_AFTER_EDIT_1)?;
        let sources: serde_json::Value = wire::read_value(r, &S_LIST_BINDINGS_AFTER_EDIT_2)?;
        let out = &port::list_bindings_after_edit(bound_variables, list, sources)?;
        wire::write_value(w, out, &S_LIST_BINDINGS_AFTER_EDIT_OUT)?;
        Ok(())
    })
}

static S_EFFECT_COLOR_BINDING_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_EFFECT_COLOR_BINDING_TARGET_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[("index", wire::Schema::Num)]));

/// `effectColorBindingTarget` over the binary wire.
#[napi(js_name = "effectColorBindingTargetWire")]
pub fn effect_color_binding_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_EFFECT_COLOR_BINDING_TARGET_0)?;
        let out = &port::effect_color_binding_target(field)?;
        wire::write_value(w, out, &S_EFFECT_COLOR_BINDING_TARGET_OUT)?;
        Ok(())
    })
}

static S_EFFECT_BINDING_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_EFFECT_BINDING_TARGET_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("index", wire::Schema::Num),
    ("field", wire::Schema::Str16),
]));

/// `effectBindingTarget` over the binary wire.
#[napi(js_name = "effectBindingTargetWire")]
pub fn effect_binding_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_EFFECT_BINDING_TARGET_0)?;
        let out = &port::effect_binding_target(field)?;
        wire::write_value(w, out, &S_EFFECT_BINDING_TARGET_OUT)?;
        Ok(())
    })
}

static S_LAYOUT_GRID_BINDING_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_GRID_BINDING_TARGET_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("index", wire::Schema::Num),
    ("field", wire::Schema::Str16),
]));

/// `layoutGridBindingTarget` over the binary wire.
#[napi(js_name = "layoutGridBindingTargetWire")]
pub fn layout_grid_binding_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_LAYOUT_GRID_BINDING_TARGET_0)?;
        let out = &port::layout_grid_binding_target(field)?;
        wire::write_value(w, out, &S_LAYOUT_GRID_BINDING_TARGET_OUT)?;
        Ok(())
    })
}

static S_IS_NUMERIC_VARIABLE_BINDING_FIELD_0: wire::Schema = wire::Schema::Dyn;

/// `isNumericVariableBindingField` over the binary wire.
#[napi(js_name = "isNumericVariableBindingFieldWire")]
pub fn is_numeric_variable_binding_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_IS_NUMERIC_VARIABLE_BINDING_FIELD_0)?;
        let out = &port::is_numeric_variable_binding_field(field)?;
        w.bool(*out);
        Ok(())
    })
}

static S_PAINT_BINDING_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_PAINT_BINDING_TARGET_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("list", wire::Schema::Str16),
    ("index", wire::Schema::Num),
]));

/// `paintBindingTarget` over the binary wire.
#[napi(js_name = "paintBindingTargetWire")]
pub fn paint_binding_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_PAINT_BINDING_TARGET_0)?;
        let out = &port::paint_binding_target(field)?;
        wire::write_value(w, out, &S_PAINT_BINDING_TARGET_OUT)?;
        Ok(())
    })
}

static S_UNIFORM_BINDING_TARGET_0: wire::Schema = wire::Schema::Dyn;
static S_UNIFORM_BINDING_TARGET_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("list", wire::Schema::Str16),
    ("index", wire::Schema::Num),
    ("name", wire::Schema::Str16),
]));

/// `uniformBindingTarget` over the binary wire.
#[napi(js_name = "uniformBindingTargetWire")]
pub fn uniform_binding_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: serde_json::Value = wire::read_value(r, &S_UNIFORM_BINDING_TARGET_0)?;
        let out = &port::uniform_binding_target(field)?;
        wire::write_value(w, out, &S_UNIFORM_BINDING_TARGET_OUT)?;
        Ok(())
    })
}

static S_MODES_DEFAULT_FIRST_0: wire::Schema = wire::Schema::Dyn;
static S_MODES_DEFAULT_FIRST_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("modeId", wire::Schema::Str16),
    ("name", wire::Schema::Str16),
    ("condition", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("sortPosition", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `modesDefaultFirst` over the binary wire.
#[napi(js_name = "modesDefaultFirstWire")]
pub fn modes_default_first_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_MODES_DEFAULT_FIRST_0)?;
        let out = &port::modes_default_first(collection)?;
        wire::write_value(w, out, &S_MODES_DEFAULT_FIRST_OUT)?;
        Ok(())
    })
}

static S_MODES_IN_LISTED_ORDER_0: wire::Schema = wire::Schema::Dyn;
static S_MODES_IN_LISTED_ORDER_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("modeId", wire::Schema::Str16),
    ("name", wire::Schema::Str16),
    ("condition", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("sortPosition", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `modesInListedOrder` over the binary wire.
#[napi(js_name = "modesInListedOrderWire")]
pub fn modes_in_listed_order_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_MODES_IN_LISTED_ORDER_0)?;
        let out = &port::modes_in_listed_order(collection)?;
        wire::write_value(w, out, &S_MODES_IN_LISTED_ORDER_OUT)?;
        Ok(())
    })
}
