//! JS bindings for `packages/fig/src/node-change/plugin-data.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `remapEffectBindings`.
#[napi(js_name = "remapEffectBindings")]
pub fn remap_effect_bindings(bindings: String, effects: String) -> napi::Result<String> {
    run(move || {
        let bindings = crate::js::from_json(&bindings)?;
        let effects = crate::js::from_json(&effects)?;
        let out = port::remap_effect_bindings(bindings, effects)?;
        crate::js::to_json(&out)
    })
}

/// `remapEffectBindingsToRaw`.
#[napi(js_name = "remapEffectBindingsToRaw")]
pub fn remap_effect_bindings_to_raw(bindings: String, effects: String) -> napi::Result<String> {
    run(move || {
        let bindings = crate::js::from_json(&bindings)?;
        let effects = crate::js::from_json(&effects)?;
        let out = port::remap_effect_bindings_to_raw(bindings, effects)?;
        crate::js::to_json(&out)
    })
}

/// `extractPluginData`.
#[napi(js_name = "extractPluginData")]
pub fn extract_plugin_data(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::extract_plugin_data(nc)?;
        crate::js::to_json(&out)
    })
}

/// `extractPluginRelaunchData`.
#[napi(js_name = "extractPluginRelaunchData")]
pub fn extract_plugin_relaunch_data(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::extract_plugin_relaunch_data(nc)?;
        crate::js::to_json(&out)
    })
}

/// `mergePluginData`.
#[napi(js_name = "mergePluginData")]
pub fn merge_plugin_data(plugin_data: String) -> napi::Result<String> {
    run(move || {
        let plugin_data = crate::js::from_json(&plugin_data)?;
        let out = port::merge_plugin_data(plugin_data)?;
        crate::js::to_json(&out)
    })
}

/// `serializePluginRelaunchData`.
#[napi(js_name = "serializePluginRelaunchData")]
pub fn serialize_plugin_relaunch_data(entries: String) -> napi::Result<String> {
    run(move || {
        let entries = crate::js::from_json(&entries)?;
        let out = port::serialize_plugin_relaunch_data(entries)?;
        crate::js::to_json(&out)
    })
}

/// `applyTextPathBoxPluginData`.
#[napi(js_name = "applyTextPathBoxPluginData")]
pub fn apply_text_path_box_plugin_data(
    node: String,
    saved_in_figma_box: bool,
) -> napi::Result<String> {
    run(move || {
        let mut node = crate::js::from_json(&node)?;
        let (ret, error): (serde_json::Value, Option<String>) =
            match port::apply_text_path_box_plugin_data(&mut node, saved_in_figma_box) {
                Ok(_) => (crate::js::undefined(), None),
                Err(e) => (crate::js::undefined(), Some(e)),
            };
        let mut after = serde_json::Map::new();
        after.insert(
            "0".to_string(),
            serde_json::to_value(&node).map_err(|e| e.to_string())?,
        );
        crate::js::to_json(
            &serde_json::json!({ "ret": ret, "after": after, "error": error, "stdout": String::new() }),
        )
    })
}

/// `extractTextPathBox`.
#[napi(js_name = "extractTextPathBox")]
pub fn extract_text_path_box(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::extract_text_path_box(nc)?;
        crate::js::to_json(&out)
    })
}

/// `extractMeshFills`.
#[napi(js_name = "extractMeshFills")]
pub fn extract_mesh_fills(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::extract_mesh_fills(nc)?;
        crate::js::to_json(&out)
    })
}

/// `extractBoundVariables`.
#[napi(js_name = "extractBoundVariables")]
pub fn extract_bound_variables(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::extract_bound_variables(nc)?;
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

static S_REMAP_EFFECT_BINDINGS_0: wire::Schema = wire::Schema::Dyn;
static S_REMAP_EFFECT_BINDINGS_1: wire::Schema = wire::Schema::Dyn;
static S_REMAP_EFFECT_BINDINGS_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Str16);

/// `remapEffectBindings` over the binary wire.
#[napi(js_name = "remapEffectBindingsWire")]
pub fn remap_effect_bindings_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bindings: serde_json::Value = wire::read_value(r, &S_REMAP_EFFECT_BINDINGS_0)?;
        let effects: serde_json::Value = wire::read_value(r, &S_REMAP_EFFECT_BINDINGS_1)?;
        let out = &port::remap_effect_bindings(bindings, effects)?;
        wire::write_value(w, out, &S_REMAP_EFFECT_BINDINGS_OUT)?;
        Ok(())
    })
}

static S_REMAP_EFFECT_BINDINGS_TO_RAW_0: wire::Schema = wire::Schema::Dyn;
static S_REMAP_EFFECT_BINDINGS_TO_RAW_1: wire::Schema = wire::Schema::Dyn;
static S_REMAP_EFFECT_BINDINGS_TO_RAW_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Str16);

/// `remapEffectBindingsToRaw` over the binary wire.
#[napi(js_name = "remapEffectBindingsToRawWire")]
pub fn remap_effect_bindings_to_raw_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bindings: serde_json::Value = wire::read_value(r, &S_REMAP_EFFECT_BINDINGS_TO_RAW_0)?;
        let effects: serde_json::Value = wire::read_value(r, &S_REMAP_EFFECT_BINDINGS_TO_RAW_1)?;
        let out = &port::remap_effect_bindings_to_raw(bindings, effects)?;
        wire::write_value(w, out, &S_REMAP_EFFECT_BINDINGS_TO_RAW_OUT)?;
        Ok(())
    })
}

static S_EXTRACT_PLUGIN_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_PLUGIN_DATA_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("pluginId", wire::Schema::Str16),
    ("key", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
]));

/// `extractPluginData` over the binary wire.
#[napi(js_name = "extractPluginDataWire")]
pub fn extract_plugin_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_EXTRACT_PLUGIN_DATA_0)?;
        let out = &port::extract_plugin_data(nc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTRACT_PLUGIN_DATA_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EXTRACT_PLUGIN_RELAUNCH_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_PLUGIN_RELAUNCH_DATA_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("pluginId", wire::Schema::Str16),
        ("command", wire::Schema::Str16),
        ("message", wire::Schema::Str16),
        ("isDeleted", wire::Schema::Bool),
    ]));

/// `extractPluginRelaunchData` over the binary wire.
#[napi(js_name = "extractPluginRelaunchDataWire")]
pub fn extract_plugin_relaunch_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_EXTRACT_PLUGIN_RELAUNCH_DATA_0)?;
        let out = &port::extract_plugin_relaunch_data(nc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTRACT_PLUGIN_RELAUNCH_DATA_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MERGE_PLUGIN_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_MERGE_PLUGIN_DATA_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("pluginID", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
    ("key", wire::Schema::Str16),
]));

/// `mergePluginData` over the binary wire.
#[napi(js_name = "mergePluginDataWire")]
pub fn merge_plugin_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let plugin_data: serde_json::Value = wire::read_value(r, &S_MERGE_PLUGIN_DATA_0)?;
        let out = &port::merge_plugin_data(plugin_data)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_MERGE_PLUGIN_DATA_OUT.inner())?;
        }
        Ok(())
    })
}

static S_SERIALIZE_PLUGIN_RELAUNCH_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_SERIALIZE_PLUGIN_RELAUNCH_DATA_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("pluginID", wire::Schema::Str16),
        ("message", wire::Schema::Str16),
        ("command", wire::Schema::Str16),
        ("isDeleted", wire::Schema::Bool),
    ]));

/// `serializePluginRelaunchData` over the binary wire.
#[napi(js_name = "serializePluginRelaunchDataWire")]
pub fn serialize_plugin_relaunch_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let entries: serde_json::Value = wire::read_value(r, &S_SERIALIZE_PLUGIN_RELAUNCH_DATA_0)?;
        let out = &port::serialize_plugin_relaunch_data(entries)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_SERIALIZE_PLUGIN_RELAUNCH_DATA_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EXTRACT_TEXT_PATH_BOX_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_TEXT_PATH_BOX_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]));

/// `extractTextPathBox` over the binary wire.
#[napi(js_name = "extractTextPathBoxWire")]
pub fn extract_text_path_box_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_EXTRACT_TEXT_PATH_BOX_0)?;
        let out = &port::extract_text_path_box(nc)?;
        wire::write_value(w, out, &S_EXTRACT_TEXT_PATH_BOX_OUT)?;
        Ok(())
    })
}

static S_EXTRACT_MESH_FILLS_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_MESH_FILLS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("index", wire::Schema::Num),
    ("columns", wire::Schema::Num),
    ("rows", wire::Schema::Num),
    (
        "points",
        wire::Schema::List(&wire::Schema::Obj(&[
            (
                "position",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "color",
                wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ]),
            ),
        ])),
    ),
]));

/// `extractMeshFills` over the binary wire.
#[napi(js_name = "extractMeshFillsWire")]
pub fn extract_mesh_fills_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_EXTRACT_MESH_FILLS_0)?;
        let out = &port::extract_mesh_fills(nc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTRACT_MESH_FILLS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EXTRACT_BOUND_VARIABLES_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_BOUND_VARIABLES_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Str16);

/// `extractBoundVariables` over the binary wire.
#[napi(js_name = "extractBoundVariablesWire")]
pub fn extract_bound_variables_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_EXTRACT_BOUND_VARIABLES_0)?;
        let out = &port::extract_bound_variables(nc)?;
        wire::write_value(w, out, &S_EXTRACT_BOUND_VARIABLES_OUT)?;
        Ok(())
    })
}
