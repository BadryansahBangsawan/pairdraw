//! JS bindings for `packages/scene-graph/src/instances/overrides.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `bindingOverrideField`.
#[napi(js_name = "bindingOverrideField")]
pub fn binding_override_field(field: String) -> napi::Result<String> {
    run(move || {
        let out = port::binding_override_field(field)?;
        Ok(out)
    })
}

/// `overriddenBindingField`.
#[napi(js_name = "overriddenBindingField")]
pub fn overridden_binding_field(field: String) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::overridden_binding_field(field)?;
        Ok(out)
    })
}

/// `variableModeOverrideField`.
#[napi(js_name = "variableModeOverrideField")]
pub fn variable_mode_override_field(collection_id: String) -> napi::Result<String> {
    run(move || {
        let out = port::variable_mode_override_field(collection_id)?;
        Ok(out)
    })
}

/// `overriddenVariableModeCollection`.
#[napi(js_name = "overriddenVariableModeCollection")]
pub fn overridden_variable_mode_collection(field: String) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::overridden_variable_mode_collection(field)?;
        Ok(out)
    })
}

/// `assignmentOverrideField`.
#[napi(js_name = "assignmentOverrideField")]
pub fn assignment_override_field(property_id: String) -> napi::Result<String> {
    run(move || {
        let out = port::assignment_override_field(property_id)?;
        Ok(out)
    })
}

/// `overriddenAssignmentId`.
#[napi(js_name = "overriddenAssignmentId")]
pub fn overridden_assignment_id(field: String) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::overridden_assignment_id(field)?;
        Ok(out)
    })
}

/// `isLayerReferenceOverride`.
#[napi(js_name = "isLayerReferenceOverride")]
pub fn is_layer_reference_override(field: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_layer_reference_override(field)?;
        Ok(out)
    })
}

/// `createInstanceOverrideState`.
#[napi(js_name = "createInstanceOverrideState")]
pub fn create_instance_override_state() -> napi::Result<String> {
    run(move || {
        let out = port::create_instance_override_state()?;
        crate::js::to_json(&out)
    })
}

/// `isEmptyInstanceOverrideState`.
#[napi(js_name = "isEmptyInstanceOverrideState")]
pub fn is_empty_instance_override_state(state: String) -> napi::Result<bool> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::is_empty_instance_override_state(state)?;
        Ok(out)
    })
}

/// `serializeInstanceOverrideState`.
#[napi(js_name = "serializeInstanceOverrideState")]
pub fn serialize_instance_override_state(state: String) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::serialize_instance_override_state(state)?;
        crate::js::to_json(&out)
    })
}

/// `deserializeInstanceOverrideState`.
#[napi(js_name = "deserializeInstanceOverrideState")]
pub fn deserialize_instance_override_state(state: String) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::deserialize_instance_override_state(state)?;
        crate::js::to_json(&out)
    })
}

/// `cloneInstanceOverrideState`.
#[napi(js_name = "cloneInstanceOverrideState")]
pub fn clone_instance_override_state(state: String) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::clone_instance_override_state(state)?;
        crate::js::to_json(&out)
    })
}

/// `getInstanceOverride`.
#[napi(js_name = "getInstanceOverride")]
pub fn get_instance_override(
    state: String,
    instance_id: String,
    node_id: String,
    field: String,
) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::get_instance_override(state, instance_id, node_id, field)?;
        crate::js::to_json(&out)
    })
}

/// `copiedComponentLayerId`.
#[napi(js_name = "copiedComponentLayerId")]
pub fn copied_component_layer_id(
    state: String,
    instance_id: String,
    node: String,
) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let node = crate::js::from_json(&node)?;
        let out = port::copied_component_layer_id(state, instance_id, node)?;
        crate::js::to_json(&out)
    })
}

/// `hasInstanceOverride`.
#[napi(js_name = "hasInstanceOverride")]
pub fn has_instance_override(
    state: String,
    instance_id: String,
    node_id: String,
    field: String,
) -> napi::Result<bool> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::has_instance_override(state, instance_id, node_id, field)?;
        Ok(out)
    })
}

/// `deleteInstanceOverride`.
#[napi(js_name = "deleteInstanceOverride")]
pub fn delete_instance_override(
    state: String,
    instance_id: String,
    node_id: String,
    field: String,
) -> napi::Result<String> {
    run(move || {
        let mut state = crate::js::from_json(&state)?;
        let (ret, error): (serde_json::Value, Option<String>) =
            match port::delete_instance_override(&mut state, instance_id, node_id, field) {
                Ok(out) => (serde_json::to_value(&out).map_err(|e| e.to_string())?, None),
                Err(e) => (crate::js::undefined(), Some(e)),
            };
        let mut after = serde_json::Map::new();
        after.insert(
            "0".to_string(),
            serde_json::to_value(&state).map_err(|e| e.to_string())?,
        );
        crate::js::to_json(
            &serde_json::json!({ "ret": ret, "after": after, "error": error, "stdout": String::new() }),
        )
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

/// `bindingOverrideField` over the binary wire.
#[napi(js_name = "bindingOverrideFieldWire")]
pub fn binding_override_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::binding_override_field(field)?;
        w.string16(out);
        Ok(())
    })
}

/// `overriddenBindingField` over the binary wire.
#[napi(js_name = "overriddenBindingFieldWire")]
pub fn overridden_binding_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::overridden_binding_field(field)?;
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

/// `variableModeOverrideField` over the binary wire.
#[napi(js_name = "variableModeOverrideFieldWire")]
pub fn variable_mode_override_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection_id: String = r.string16()?;
        let out = &port::variable_mode_override_field(collection_id)?;
        w.string16(out);
        Ok(())
    })
}

/// `overriddenVariableModeCollection` over the binary wire.
#[napi(js_name = "overriddenVariableModeCollectionWire")]
pub fn overridden_variable_mode_collection_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::overridden_variable_mode_collection(field)?;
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

/// `assignmentOverrideField` over the binary wire.
#[napi(js_name = "assignmentOverrideFieldWire")]
pub fn assignment_override_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let property_id: String = r.string16()?;
        let out = &port::assignment_override_field(property_id)?;
        w.string16(out);
        Ok(())
    })
}

/// `overriddenAssignmentId` over the binary wire.
#[napi(js_name = "overriddenAssignmentIdWire")]
pub fn overridden_assignment_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::overridden_assignment_id(field)?;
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

/// `isLayerReferenceOverride` over the binary wire.
#[napi(js_name = "isLayerReferenceOverrideWire")]
pub fn is_layer_reference_override_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::is_layer_reference_override(field)?;
        w.bool(*out);
        Ok(())
    })
}

static S_CREATE_INSTANCE_OVERRIDE_STATE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("self", wire::Schema::Dyn),
    ("descendants", wire::Schema::Dyn),
]);

/// `createInstanceOverrideState` over the binary wire.
#[napi(js_name = "createInstanceOverrideStateWire")]
pub fn create_instance_override_state_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::create_instance_override_state()?;
        wire::write_value(w, out, &S_CREATE_INSTANCE_OVERRIDE_STATE_OUT)?;
        Ok(())
    })
}

static S_IS_EMPTY_INSTANCE_OVERRIDE_STATE_0: wire::Schema = wire::Schema::Dyn;

/// `isEmptyInstanceOverrideState` over the binary wire.
#[napi(js_name = "isEmptyInstanceOverrideStateWire")]
pub fn is_empty_instance_override_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_IS_EMPTY_INSTANCE_OVERRIDE_STATE_0)?;
        let out = &port::is_empty_instance_override_state(state)?;
        w.bool(*out);
        Ok(())
    })
}

static S_SERIALIZE_INSTANCE_OVERRIDE_STATE_0: wire::Schema = wire::Schema::Dyn;
static S_SERIALIZE_INSTANCE_OVERRIDE_STATE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("self", wire::Schema::List(&wire::Schema::Dyn)),
    ("descendants", wire::Schema::List(&wire::Schema::Dyn)),
]);

/// `serializeInstanceOverrideState` over the binary wire.
#[napi(js_name = "serializeInstanceOverrideStateWire")]
pub fn serialize_instance_override_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_SERIALIZE_INSTANCE_OVERRIDE_STATE_0)?;
        let out = &port::serialize_instance_override_state(state)?;
        wire::write_value(w, out, &S_SERIALIZE_INSTANCE_OVERRIDE_STATE_OUT)?;
        Ok(())
    })
}

static S_DESERIALIZE_INSTANCE_OVERRIDE_STATE_0: wire::Schema = wire::Schema::Dyn;
static S_DESERIALIZE_INSTANCE_OVERRIDE_STATE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("self", wire::Schema::Dyn),
    ("descendants", wire::Schema::Dyn),
]);

/// `deserializeInstanceOverrideState` over the binary wire.
#[napi(js_name = "deserializeInstanceOverrideStateWire")]
pub fn deserialize_instance_override_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value =
            wire::read_value(r, &S_DESERIALIZE_INSTANCE_OVERRIDE_STATE_0)?;
        let out = &port::deserialize_instance_override_state(state)?;
        wire::write_value(w, out, &S_DESERIALIZE_INSTANCE_OVERRIDE_STATE_OUT)?;
        Ok(())
    })
}

static S_CLONE_INSTANCE_OVERRIDE_STATE_0: wire::Schema = wire::Schema::Dyn;
static S_CLONE_INSTANCE_OVERRIDE_STATE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("self", wire::Schema::Dyn),
    ("descendants", wire::Schema::Dyn),
]);

/// `cloneInstanceOverrideState` over the binary wire.
#[napi(js_name = "cloneInstanceOverrideStateWire")]
pub fn clone_instance_override_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_CLONE_INSTANCE_OVERRIDE_STATE_0)?;
        let out = &port::clone_instance_override_state(state)?;
        wire::write_value(w, out, &S_CLONE_INSTANCE_OVERRIDE_STATE_OUT)?;
        Ok(())
    })
}

static S_GET_INSTANCE_OVERRIDE_0: wire::Schema = wire::Schema::Dyn;
static S_GET_INSTANCE_OVERRIDE_OUT: wire::Schema = wire::Schema::Dyn;

/// `getInstanceOverride` over the binary wire.
#[napi(js_name = "getInstanceOverrideWire")]
pub fn get_instance_override_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_GET_INSTANCE_OVERRIDE_0)?;
        let instance_id: String = r.string16()?;
        let node_id: String = r.string16()?;
        let field: String = r.string16()?;
        let out = &port::get_instance_override(state, instance_id, node_id, field)?;
        wire::write_value(w, out, &S_GET_INSTANCE_OVERRIDE_OUT)?;
        Ok(())
    })
}

static S_COPIED_COMPONENT_LAYER_ID_0: wire::Schema = wire::Schema::Dyn;
static S_COPIED_COMPONENT_LAYER_ID_2: wire::Schema = wire::Schema::Dyn;
static S_COPIED_COMPONENT_LAYER_ID_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `copiedComponentLayerId` over the binary wire.
#[napi(js_name = "copiedComponentLayerIdWire")]
pub fn copied_component_layer_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_COPIED_COMPONENT_LAYER_ID_0)?;
        let instance_id: String = r.string16()?;
        let node: serde_json::Value = wire::read_value(r, &S_COPIED_COMPONENT_LAYER_ID_2)?;
        let out = &port::copied_component_layer_id(state, instance_id, node)?;
        wire::write_value(w, out, &S_COPIED_COMPONENT_LAYER_ID_OUT)?;
        Ok(())
    })
}

static S_HAS_INSTANCE_OVERRIDE_0: wire::Schema = wire::Schema::Dyn;

/// `hasInstanceOverride` over the binary wire.
#[napi(js_name = "hasInstanceOverrideWire")]
pub fn has_instance_override_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_HAS_INSTANCE_OVERRIDE_0)?;
        let instance_id: String = r.string16()?;
        let node_id: String = r.string16()?;
        let field: String = r.string16()?;
        let out = &port::has_instance_override(state, instance_id, node_id, field)?;
        w.bool(*out);
        Ok(())
    })
}
