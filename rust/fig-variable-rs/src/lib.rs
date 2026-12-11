//! JS bindings for `packages/fig/src/node-change/variable/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `referencesVariable`.
#[napi(js_name = "referencesVariable")]
pub fn references_variable(data_type: Option<String>) -> napi::Result<bool> {
    run(move || {
        let out = port::references_variable(data_type)?;
        Ok(out)
    })
}

/// `variableConsumptionEntries`.
#[napi(js_name = "variableConsumptionEntries")]
pub fn variable_consumption_entries(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::variable_consumption_entries(node)?;
        crate::js::to_json(&out)
    })
}

/// `mergeVariableConsumptionMaps`.
#[napi(js_name = "mergeVariableConsumptionMaps")]
pub fn merge_variable_consumption_maps(base: String, patch: String) -> napi::Result<String> {
    run(move || {
        let base = crate::js::from_json(&base)?;
        let patch = crate::js::from_json(&patch)?;
        let out = port::merge_variable_consumption_maps(base, patch)?;
        crate::js::to_json(&out)
    })
}

/// `linearVariableExpression`.
#[napi(js_name = "linearVariableExpression")]
pub fn linear_variable_expression(data: String, depth: Option<f64>) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::linear_variable_expression(data, depth)?;
        crate::js::to_json(&out)
    })
}

/// `resolveVariableConsumptionEntry`.
#[napi(js_name = "resolveVariableConsumptionEntry")]
pub fn resolve_variable_consumption_entry(entry: String) -> napi::Result<String> {
    run(move || {
        let entry = crate::js::from_json(&entry)?;
        let out = port::resolve_variable_consumption_entry(entry)?;
        crate::js::to_json(&out)
    })
}

/// `unsupportedExpressionData`.
#[napi(js_name = "unsupportedExpressionData")]
pub fn unsupported_expression_data(raw: String) -> napi::Result<String> {
    run(move || {
        let raw = crate::js::from_json(&raw)?;
        let out = port::unsupported_expression_data(raw)?;
        crate::js::to_json(&out)
    })
}

/// `numericVariableAssignmentScales`.
#[napi(js_name = "numericVariableAssignmentScales")]
pub fn numeric_variable_assignment_scales(layout_scale: Option<f64>) -> napi::Result<String> {
    run(move || {
        let out = port::numeric_variable_assignment_scales(layout_scale)?;
        crate::js::to_json(&out)
    })
}

/// `numericVariableBindingScales`.
#[napi(js_name = "numericVariableBindingScales")]
pub fn numeric_variable_binding_scales(
    bindings: String,
    layout_scale: f64,
    declaration_scales: String,
) -> napi::Result<String> {
    run(move || {
        let bindings = crate::js::from_json(&bindings)?;
        let declaration_scales = crate::js::from_json(&declaration_scales)?;
        let out =
            port::numeric_variable_binding_scales(bindings, layout_scale, declaration_scales)?;
        crate::js::to_json(&out)
    })
}

/// `sourceVariableBindingScales`.
#[napi(js_name = "sourceVariableBindingScales")]
pub fn source_variable_binding_scales(source: String) -> napi::Result<String> {
    run(move || {
        let source = crate::js::from_json(&source)?;
        let out = port::source_variable_binding_scales(source)?;
        crate::js::to_json(&out)
    })
}

/// `pluginDataNodeChange`.
#[napi(js_name = "pluginDataNodeChange")]
pub fn plugin_data_node_change(plugin_data: String) -> napi::Result<String> {
    run(move || {
        let plugin_data = crate::js::from_json(&plugin_data)?;
        let out = port::plugin_data_node_change(plugin_data)?;
        crate::js::to_json(&out)
    })
}

/// `withoutTokenPluginData`.
#[napi(js_name = "withoutTokenPluginData")]
pub fn without_token_plugin_data(plugin_data: String) -> napi::Result<String> {
    run(move || {
        let plugin_data = crate::js::from_json(&plugin_data)?;
        let out = port::without_token_plugin_data(plugin_data)?;
        crate::js::to_json(&out)
    })
}

/// `readModeConditions`.
#[napi(js_name = "readModeConditions")]
pub fn read_mode_conditions(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::read_mode_conditions(nc)?;
        crate::js::to_json(&out)
    })
}

/// `readModeAttribute`.
#[napi(js_name = "readModeAttribute")]
pub fn read_mode_attribute(nc: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let out = port::read_mode_attribute(nc)?;
        crate::js::to_json(&out)
    })
}

/// `modeAttributePluginData`.
#[napi(js_name = "modeAttributePluginData")]
pub fn mode_attribute_plugin_data(collection: String) -> napi::Result<String> {
    run(move || {
        let collection = crate::js::from_json(&collection)?;
        let out = port::mode_attribute_plugin_data(collection)?;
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

/// `referencesVariable` over the binary wire.
#[napi(js_name = "referencesVariableWire")]
pub fn references_variable_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data_type: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::references_variable(data_type)?;
        w.bool(*out);
        Ok(())
    })
}

static S_VARIABLE_CONSUMPTION_ENTRIES_0: wire::Schema = wire::Schema::Dyn;
static S_VARIABLE_CONSUMPTION_ENTRIES_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("nodeField", wire::Schema::OptJs(&wire::Schema::Num)),
        (
            "variableData",
            wire::Schema::OptJs(&wire::Schema::Obj(&[
                (
                    "value",
                    wire::Schema::OptJs(&wire::Schema::Obj(&[
                        ("boolValue", wire::Schema::Dyn),
                        ("textValue", wire::Schema::Dyn),
                        ("floatValue", wire::Schema::Dyn),
                        ("colorValue", wire::Schema::Dyn),
                        ("alias", wire::Schema::Dyn),
                        ("symbolIdValue", wire::Schema::Dyn),
                        ("propRefValue", wire::Schema::Dyn),
                        ("mapValue", wire::Schema::Dyn),
                        ("colorArrayValue", wire::Schema::Dyn),
                        ("fontStyleValue", wire::Schema::Dyn),
                        ("expressionValue", wire::Schema::Dyn),
                    ])),
                ),
                ("dataType", wire::Schema::OptJs(&wire::Schema::Str16)),
                (
                    "resolvedDataType",
                    wire::Schema::OptJs(&wire::Schema::Str16),
                ),
            ])),
        ),
        ("variableField", wire::Schema::OptJs(&wire::Schema::Str16)),
    ]));

/// `variableConsumptionEntries` over the binary wire.
#[napi(js_name = "variableConsumptionEntriesWire")]
pub fn variable_consumption_entries_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_VARIABLE_CONSUMPTION_ENTRIES_0)?;
        let out = &port::variable_consumption_entries(node)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_VARIABLE_CONSUMPTION_ENTRIES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MERGE_VARIABLE_CONSUMPTION_MAPS_0: wire::Schema = wire::Schema::Dyn;
static S_MERGE_VARIABLE_CONSUMPTION_MAPS_1: wire::Schema = wire::Schema::Dyn;
static S_MERGE_VARIABLE_CONSUMPTION_MAPS_OUT: wire::Schema =
    wire::Schema::Map16(&wire::Schema::Dyn);

/// `mergeVariableConsumptionMaps` over the binary wire.
#[napi(js_name = "mergeVariableConsumptionMapsWire")]
pub fn merge_variable_consumption_maps_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let base: serde_json::Value = wire::read_value(r, &S_MERGE_VARIABLE_CONSUMPTION_MAPS_0)?;
        let patch: serde_json::Value = wire::read_value(r, &S_MERGE_VARIABLE_CONSUMPTION_MAPS_1)?;
        let out = &port::merge_variable_consumption_maps(base, patch)?;
        wire::write_value(w, out, &S_MERGE_VARIABLE_CONSUMPTION_MAPS_OUT)?;
        Ok(())
    })
}

static S_LINEAR_VARIABLE_EXPRESSION_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("multiplier", wire::Schema::Num),
    ("reference", wire::Schema::Dyn),
]));

/// `linearVariableExpression` over the binary wire.
#[napi(js_name = "linearVariableExpressionWire")]
pub fn linear_variable_expression_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let depth: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::linear_variable_expression(data, depth)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_LINEAR_VARIABLE_EXPRESSION_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_RESOLVE_VARIABLE_CONSUMPTION_ENTRY_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_VARIABLE_CONSUMPTION_ENTRY_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[
        ("field", wire::Schema::Str16),
        ("variableId", wire::Schema::Str16),
        ("multiplier", wire::Schema::Num),
    ]));

/// `resolveVariableConsumptionEntry` over the binary wire.
#[napi(js_name = "resolveVariableConsumptionEntryWire")]
pub fn resolve_variable_consumption_entry_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let entry: serde_json::Value =
            wire::read_value(r, &S_RESOLVE_VARIABLE_CONSUMPTION_ENTRY_0)?;
        let out = &port::resolve_variable_consumption_entry(entry)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_RESOLVE_VARIABLE_CONSUMPTION_ENTRY_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

static S_UNSUPPORTED_EXPRESSION_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_UNSUPPORTED_EXPRESSION_DATA_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "value",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("boolValue", wire::Schema::OptJs(&wire::Schema::Bool)),
            ("textValue", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("floatValue", wire::Schema::OptJs(&wire::Schema::Num)),
            (
                "colorValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Num),
                    ("g", wire::Schema::Num),
                    ("b", wire::Schema::Num),
                    ("a", wire::Schema::Num),
                ])),
            ),
            (
                "alias",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    (
                        "guid",
                        wire::Schema::OptJs(&wire::Schema::Obj(&[
                            ("sessionID", wire::Schema::Dyn),
                            ("localID", wire::Schema::Dyn),
                        ])),
                    ),
                    (
                        "assetRef",
                        wire::Schema::OptJs(&wire::Schema::Obj(&[
                            ("key", wire::Schema::Str16),
                            ("version", wire::Schema::OptJs(&wire::Schema::Str16)),
                        ])),
                    ),
                ])),
            ),
            (
                "symbolIdValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[(
                    "guid",
                    wire::Schema::OptJs(&wire::Schema::Obj(&[
                        ("sessionID", wire::Schema::Dyn),
                        ("localID", wire::Schema::Dyn),
                    ])),
                )])),
            ),
            (
                "propRefValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[(
                    "defId",
                    wire::Schema::OptJs(&wire::Schema::Obj(&[
                        ("sessionID", wire::Schema::Dyn),
                        ("localID", wire::Schema::Dyn),
                    ])),
                )])),
            ),
            (
                "mapValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[(
                    "values",
                    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
                        ("key", wire::Schema::Dyn),
                        ("guidKey", wire::Schema::Dyn),
                        ("value", wire::Schema::Dyn),
                    ]))),
                )])),
            ),
            (
                "colorArrayValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[(
                    "colors",
                    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
                )])),
            ),
            (
                "fontStyleValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    (
                        "asString",
                        wire::Schema::OptJs(&wire::Schema::Obj(&[
                            ("value", wire::Schema::Dyn),
                            ("dataType", wire::Schema::Dyn),
                            ("resolvedDataType", wire::Schema::Dyn),
                        ])),
                    ),
                    (
                        "asFloat",
                        wire::Schema::OptJs(&wire::Schema::Obj(&[
                            ("value", wire::Schema::Dyn),
                            ("dataType", wire::Schema::Dyn),
                            ("resolvedDataType", wire::Schema::Dyn),
                        ])),
                    ),
                    (
                        "asVariations",
                        wire::Schema::OptJs(&wire::Schema::Obj(&[
                            ("value", wire::Schema::Dyn),
                            ("dataType", wire::Schema::Dyn),
                            ("resolvedDataType", wire::Schema::Dyn),
                        ])),
                    ),
                ])),
            ),
            (
                "expressionValue",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    (
                        "expressionFunction",
                        wire::Schema::OptJs(&wire::Schema::Str16),
                    ),
                    (
                        "expressionArguments",
                        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
                    ),
                ])),
            ),
        ])),
    ),
    ("dataType", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "resolvedDataType",
        wire::Schema::OptJs(&wire::Schema::Str16),
    ),
]);

/// `unsupportedExpressionData` over the binary wire.
#[napi(js_name = "unsupportedExpressionDataWire")]
pub fn unsupported_expression_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: serde_json::Value = wire::read_value(r, &S_UNSUPPORTED_EXPRESSION_DATA_0)?;
        let out = &port::unsupported_expression_data(raw)?;
        wire::write_value(w, out, &S_UNSUPPORTED_EXPRESSION_DATA_OUT)?;
        Ok(())
    })
}

static S_NUMERIC_VARIABLE_ASSIGNMENT_SCALES_OUT: wire::Schema =
    wire::Schema::Map16(&wire::Schema::Num);

/// `numericVariableAssignmentScales` over the binary wire.
#[napi(js_name = "numericVariableAssignmentScalesWire")]
pub fn numeric_variable_assignment_scales_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let layout_scale: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::numeric_variable_assignment_scales(layout_scale)?;
        wire::write_value(w, out, &S_NUMERIC_VARIABLE_ASSIGNMENT_SCALES_OUT)?;
        Ok(())
    })
}

static S_NUMERIC_VARIABLE_BINDING_SCALES_0: wire::Schema = wire::Schema::Dyn;
static S_NUMERIC_VARIABLE_BINDING_SCALES_2: wire::Schema = wire::Schema::Dyn;
static S_NUMERIC_VARIABLE_BINDING_SCALES_OUT: wire::Schema =
    wire::Schema::Map16(&wire::Schema::Num);

/// `numericVariableBindingScales` over the binary wire.
#[napi(js_name = "numericVariableBindingScalesWire")]
pub fn numeric_variable_binding_scales_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bindings: serde_json::Value =
            wire::read_value(r, &S_NUMERIC_VARIABLE_BINDING_SCALES_0)?;
        let layout_scale: f64 = r.f64()?;
        let declaration_scales: serde_json::Value =
            wire::read_value(r, &S_NUMERIC_VARIABLE_BINDING_SCALES_2)?;
        let out =
            &port::numeric_variable_binding_scales(bindings, layout_scale, declaration_scales)?;
        wire::write_value(w, out, &S_NUMERIC_VARIABLE_BINDING_SCALES_OUT)?;
        Ok(())
    })
}

static S_SOURCE_VARIABLE_BINDING_SCALES_0: wire::Schema = wire::Schema::Dyn;
static S_SOURCE_VARIABLE_BINDING_SCALES_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Num);

/// `sourceVariableBindingScales` over the binary wire.
#[napi(js_name = "sourceVariableBindingScalesWire")]
pub fn source_variable_binding_scales_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let source: serde_json::Value = wire::read_value(r, &S_SOURCE_VARIABLE_BINDING_SCALES_0)?;
        let out = &port::source_variable_binding_scales(source)?;
        wire::write_value(w, out, &S_SOURCE_VARIABLE_BINDING_SCALES_OUT)?;
        Ok(())
    })
}

static S_PLUGIN_DATA_NODE_CHANGE_OUT: wire::Schema = wire::Schema::Dyn;

/// `pluginDataNodeChange` over the binary wire.
#[napi(js_name = "pluginDataNodeChangeWire")]
pub fn plugin_data_node_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let plugin_data: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::plugin_data_node_change(plugin_data)?;
        wire::write_value(w, out, &S_PLUGIN_DATA_NODE_CHANGE_OUT)?;
        Ok(())
    })
}

static S_WITHOUT_TOKEN_PLUGIN_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_WITHOUT_TOKEN_PLUGIN_DATA_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("pluginId", wire::Schema::Str16),
    ("key", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
]));

/// `withoutTokenPluginData` over the binary wire.
#[napi(js_name = "withoutTokenPluginDataWire")]
pub fn without_token_plugin_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let plugin_data: serde_json::Value = wire::read_value(r, &S_WITHOUT_TOKEN_PLUGIN_DATA_0)?;
        let out = &port::without_token_plugin_data(plugin_data)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_WITHOUT_TOKEN_PLUGIN_DATA_OUT.inner())?;
        }
        Ok(())
    })
}

static S_READ_MODE_CONDITIONS_0: wire::Schema = wire::Schema::Dyn;
static S_READ_MODE_CONDITIONS_OUT: wire::Schema = wire::Schema::Map16(&wire::Schema::Str16);

/// `readModeConditions` over the binary wire.
#[napi(js_name = "readModeConditionsWire")]
pub fn read_mode_conditions_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_READ_MODE_CONDITIONS_0)?;
        let out = &port::read_mode_conditions(nc)?;
        wire::write_value(w, out, &S_READ_MODE_CONDITIONS_OUT)?;
        Ok(())
    })
}

static S_READ_MODE_ATTRIBUTE_0: wire::Schema = wire::Schema::Dyn;
static S_READ_MODE_ATTRIBUTE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `readModeAttribute` over the binary wire.
#[napi(js_name = "readModeAttributeWire")]
pub fn read_mode_attribute_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_READ_MODE_ATTRIBUTE_0)?;
        let out = &port::read_mode_attribute(nc)?;
        wire::write_value(w, out, &S_READ_MODE_ATTRIBUTE_OUT)?;
        Ok(())
    })
}

static S_MODE_ATTRIBUTE_PLUGIN_DATA_0: wire::Schema = wire::Schema::Dyn;
static S_MODE_ATTRIBUTE_PLUGIN_DATA_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("pluginId", wire::Schema::Str16),
    ("key", wire::Schema::Str16),
    ("value", wire::Schema::Str16),
]));

/// `modeAttributePluginData` over the binary wire.
#[napi(js_name = "modeAttributePluginDataWire")]
pub fn mode_attribute_plugin_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let collection: serde_json::Value = wire::read_value(r, &S_MODE_ATTRIBUTE_PLUGIN_DATA_0)?;
        let out = &port::mode_attribute_plugin_data(collection)?;
        wire::write_value(w, out, &S_MODE_ATTRIBUTE_PLUGIN_DATA_OUT)?;
        Ok(())
    })
}
