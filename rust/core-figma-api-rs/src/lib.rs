//! JS bindings for `packages/core/src/figma-api/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `firstTextureOnly`.
#[napi(js_name = "firstTextureOnly")]
pub fn first_texture_only(effects: String) -> napi::Result<String> {
    run(move || {
        let effects = crate::js::from_json(&effects)?;
        let out = port::first_texture_only(effects)?;
        crate::js::to_json(&out)
    })
}

/// `parseFigmaEffects`.
#[napi(js_name = "parseFigmaEffects")]
pub fn parse_figma_effects(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::parse_figma_effects(value)?;
        crate::js::to_json(&out)
    })
}

/// `tryParseFigmaEffects`.
#[napi(js_name = "tryParseFigmaEffects")]
pub fn try_parse_figma_effects(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::try_parse_figma_effects(value)?;
        crate::js::to_json(&out)
    })
}

/// `parseFigmaPaints`.
#[napi(js_name = "parseFigmaPaints")]
pub fn parse_figma_paints(
    value: String,
    method: Option<String>,
    property: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::parse_figma_paints(value, method, property)?;
        crate::js::to_json(&out)
    })
}

/// `invalidSetterValue`.
#[napi(js_name = "invalidSetterValue")]
pub fn invalid_setter_value(
    method: String,
    property: String,
    problem: String,
) -> napi::Result<String> {
    run(move || {
        let out = port::invalid_setter_value(method, property, problem)?;
        crate::js::to_json(&out)
    })
}

/// `finiteNumber`.
#[napi(js_name = "finiteNumber")]
pub fn finite_number(
    value: String,
    property: String,
    method: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::finite_number(value, property, method)?;
        crate::js::to_json(&out)
    })
}

/// `finiteOrNull`.
#[napi(js_name = "finiteOrNull")]
pub fn finite_or_null(
    value: String,
    property: String,
    method: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::finite_or_null(value, property, method)?;
        crate::js::to_json(&out)
    })
}

/// `layoutGrowChoice`.
#[napi(js_name = "layoutGrowChoice")]
pub fn layout_grow_choice(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::layout_grow_choice(value)?;
        crate::js::to_json(&out)
    })
}

/// `dashPatternValues`.
#[napi(js_name = "dashPatternValues")]
pub fn dash_pattern_values(
    value: String,
    method: Option<String>,
    property: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::dash_pattern_values(value, method, property)?;
        crate::js::to_json(&out)
    })
}

/// `finiteTransform`.
#[napi(js_name = "finiteTransform")]
pub fn finite_transform(
    value: String,
    method: Option<String>,
    property: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::finite_transform(value, method, property)?;
        crate::js::to_json(&out)
    })
}

/// `overrideRecordedKeys`.
#[napi(js_name = "overrideRecordedKeys")]
pub fn override_recorded_keys(fields: Vec<String>) -> napi::Result<Vec<String>> {
    run(move || {
        let out = port::override_recorded_keys(fields)?;
        Ok(out)
    })
}

/// `isOverrideMarkerField`.
#[napi(js_name = "isOverrideMarkerField")]
pub fn is_override_marker_field(field: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_override_marker_field(field)?;
        Ok(out)
    })
}

/// `mergeSlotSettings`.
#[napi(js_name = "mergeSlotSettings")]
pub fn merge_slot_settings(current: String, changes: String) -> napi::Result<String> {
    run(move || {
        let current = crate::js::from_json(&current)?;
        let changes = crate::js::from_json(&changes)?;
        let out = port::merge_slot_settings(current, changes)?;
        crate::js::to_json(&out)
    })
}

/// `figmaSlotSettings`.
#[napi(js_name = "figmaSlotSettings")]
pub fn figma_slot_settings(settings: String) -> napi::Result<String> {
    run(move || {
        let settings = crate::js::from_json(&settings)?;
        let out = port::figma_slot_settings(settings)?;
        crate::js::to_json(&out)
    })
}

/// `withFigmaRotation`.
#[napi(js_name = "withFigmaRotation")]
pub fn with_figma_rotation(matrix: Vec<f64>, degrees: f64) -> napi::Result<String> {
    run(move || {
        let out = port::with_figma_rotation(matrix, degrees)?;
        crate::js::to_json(&out)
    })
}

/// `withOrigin`.
#[napi(js_name = "withOrigin")]
pub fn with_origin(matrix: Vec<f64>, x: f64, y: f64) -> napi::Result<String> {
    run(move || {
        let out = port::with_origin(matrix, x, y)?;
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

static S_FIRST_TEXTURE_ONLY_0: wire::Schema = wire::Schema::Dyn;
static S_FIRST_TEXTURE_ONLY_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[("type", wire::Schema::Str16)]));

/// `firstTextureOnly` over the binary wire.
#[napi(js_name = "firstTextureOnlyWire")]
pub fn first_texture_only_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effects: serde_json::Value = wire::read_value(r, &S_FIRST_TEXTURE_ONLY_0)?;
        let out = &port::first_texture_only(effects)?;
        wire::write_value(w, out, &S_FIRST_TEXTURE_ONLY_OUT)?;
        Ok(())
    })
}

static S_PARSE_FIGMA_EFFECTS_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_FIGMA_EFFECTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `parseFigmaEffects` over the binary wire.
#[napi(js_name = "parseFigmaEffectsWire")]
pub fn parse_figma_effects_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_PARSE_FIGMA_EFFECTS_0)?;
        let out = &port::parse_figma_effects(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_FIGMA_EFFECTS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_TRY_PARSE_FIGMA_EFFECTS_0: wire::Schema = wire::Schema::Dyn;
static S_TRY_PARSE_FIGMA_EFFECTS_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn));

/// `tryParseFigmaEffects` over the binary wire.
#[napi(js_name = "tryParseFigmaEffectsWire")]
pub fn try_parse_figma_effects_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_TRY_PARSE_FIGMA_EFFECTS_0)?;
        let out = &port::try_parse_figma_effects(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.tag(1);
                w.count(x0.len());
                for x1 in x0.iter() {
                    wire::write_value(w, x1, S_TRY_PARSE_FIGMA_EFFECTS_OUT.inner().inner())?;
                }
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_FIGMA_PAINTS_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_FIGMA_PAINTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("type", wire::Schema::Str16),
    (
        "color",
        wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ]),
    ),
    ("opacity", wire::Schema::Num),
    ("visible", wire::Schema::Bool),
    ("blendMode", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "gradientStops",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("color", wire::Schema::Dyn),
            ("position", wire::Schema::Num),
        ]))),
    ),
    ("gradientTransform", wire::Schema::Dyn),
    ("meshColumns", wire::Schema::OptJs(&wire::Schema::Num)),
    ("meshRows", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "meshPoints",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("position", wire::Schema::Dyn),
            ("color", wire::Schema::Dyn),
        ]))),
    ),
    ("imageHash", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("imageScaleMode", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("imageTransform", wire::Schema::Dyn),
    ("imageRotation", wire::Schema::OptJs(&wire::Schema::Num)),
    ("filters", wire::Schema::Dyn),
    ("sourceNodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("scale", wire::Schema::OptJs(&wire::Schema::Num)),
    ("spacing", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "patternSpacing",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
        ])),
    ),
    ("patternTileType", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "verticalAlignment",
        wire::Schema::OptJs(&wire::Schema::Str16),
    ),
    (
        "horizontalAlignment",
        wire::Schema::OptJs(&wire::Schema::Str16),
    ),
    ("noiseType", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("density", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "noiseSize",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
        ])),
    ),
    ("customEffectId", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `parseFigmaPaints` over the binary wire.
#[napi(js_name = "parseFigmaPaintsWire")]
pub fn parse_figma_paints_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_PARSE_FIGMA_PAINTS_0)?;
        let method: Option<String> = r.opt_js(|r| r.string16())?;
        let property: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_figma_paints(value, method, property)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_FIGMA_PAINTS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_INVALID_SETTER_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `invalidSetterValue` over the binary wire.
#[napi(js_name = "invalidSetterValueWire")]
pub fn invalid_setter_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let method: String = r.string16()?;
        let property: String = r.string16()?;
        let problem: String = r.string16()?;
        let out = &port::invalid_setter_value(method, property, problem)?;
        wire::write_value(w, out, &S_INVALID_SETTER_VALUE_OUT)?;
        Ok(())
    })
}

static S_FINITE_NUMBER_0: wire::Schema = wire::Schema::Dyn;
static S_FINITE_NUMBER_OUT: wire::Schema = wire::Schema::Num;

/// `finiteNumber` over the binary wire.
#[napi(js_name = "finiteNumberWire")]
pub fn finite_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_FINITE_NUMBER_0)?;
        let property: String = r.string16()?;
        let method: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::finite_number(value, property, method)?;
        wire::write_value(w, out, &S_FINITE_NUMBER_OUT)?;
        Ok(())
    })
}

static S_FINITE_OR_NULL_0: wire::Schema = wire::Schema::Dyn;
static S_FINITE_OR_NULL_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `finiteOrNull` over the binary wire.
#[napi(js_name = "finiteOrNullWire")]
pub fn finite_or_null_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_FINITE_OR_NULL_0)?;
        let property: String = r.string16()?;
        let method: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::finite_or_null(value, property, method)?;
        wire::write_value(w, out, &S_FINITE_OR_NULL_OUT)?;
        Ok(())
    })
}

static S_LAYOUT_GROW_CHOICE_0: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_GROW_CHOICE_OUT: wire::Schema = wire::Schema::Num;

/// `layoutGrowChoice` over the binary wire.
#[napi(js_name = "layoutGrowChoiceWire")]
pub fn layout_grow_choice_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_LAYOUT_GROW_CHOICE_0)?;
        let out = &port::layout_grow_choice(value)?;
        wire::write_value(w, out, &S_LAYOUT_GROW_CHOICE_OUT)?;
        Ok(())
    })
}

static S_DASH_PATTERN_VALUES_0: wire::Schema = wire::Schema::Dyn;
static S_DASH_PATTERN_VALUES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `dashPatternValues` over the binary wire.
#[napi(js_name = "dashPatternValuesWire")]
pub fn dash_pattern_values_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_DASH_PATTERN_VALUES_0)?;
        let method: Option<String> = r.opt_js(|r| r.string16())?;
        let property: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::dash_pattern_values(value, method, property)?;
        wire::write_value(w, out, &S_DASH_PATTERN_VALUES_OUT)?;
        Ok(())
    })
}

static S_FINITE_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_FINITE_TRANSFORM_OUT: wire::Schema =
    wire::Schema::Obj(&[("first", wire::Schema::Dyn), ("second", wire::Schema::Dyn)]);

/// `finiteTransform` over the binary wire.
#[napi(js_name = "finiteTransformWire")]
pub fn finite_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_FINITE_TRANSFORM_0)?;
        let method: Option<String> = r.opt_js(|r| r.string16())?;
        let property: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::finite_transform(value, method, property)?;
        wire::write_value(w, out, &S_FINITE_TRANSFORM_OUT)?;
        Ok(())
    })
}

/// `overrideRecordedKeys` over the binary wire.
#[napi(js_name = "overrideRecordedKeysWire")]
pub fn override_recorded_keys_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let fields: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::override_recorded_keys(fields)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `isOverrideMarkerField` over the binary wire.
#[napi(js_name = "isOverrideMarkerFieldWire")]
pub fn is_override_marker_field_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let field: String = r.string16()?;
        let out = &port::is_override_marker_field(field)?;
        w.bool(*out);
        Ok(())
    })
}

static S_MERGE_SLOT_SETTINGS_1: wire::Schema = wire::Schema::Dyn;
static S_MERGE_SLOT_SETTINGS_OUT: wire::Schema = wire::Schema::Obj(&[
    ("minChildren", wire::Schema::OptJs(&wire::Schema::Num)),
    ("maxChildren", wire::Schema::OptJs(&wire::Schema::Num)),
    ("allowPreferredValuesOnly", wire::Schema::Bool),
    ("displayEmptyByDefault", wire::Schema::Bool),
    ("stretchChildOnInsert", wire::Schema::Bool),
]);

/// `mergeSlotSettings` over the binary wire.
#[napi(js_name = "mergeSlotSettingsWire")]
pub fn merge_slot_settings_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let current: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let changes: serde_json::Value = wire::read_value(r, &S_MERGE_SLOT_SETTINGS_1)?;
        let out = &port::merge_slot_settings(current, changes)?;
        wire::write_value(w, out, &S_MERGE_SLOT_SETTINGS_OUT)?;
        Ok(())
    })
}

static S_FIGMA_SLOT_SETTINGS_0: wire::Schema = wire::Schema::Dyn;
static S_FIGMA_SLOT_SETTINGS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "stretchChildOnInsert",
        wire::Schema::OptJs(&wire::Schema::Bool),
    ),
    (
        "displayEmptyByDefault",
        wire::Schema::OptJs(&wire::Schema::Bool),
    ),
    ("minChildren", wire::Schema::OptJs(&wire::Schema::Num)),
    ("maxChildren", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "allowPreferredValuesOnly",
        wire::Schema::OptJs(&wire::Schema::Bool),
    ),
]);

/// `figmaSlotSettings` over the binary wire.
#[napi(js_name = "figmaSlotSettingsWire")]
pub fn figma_slot_settings_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let settings: serde_json::Value = wire::read_value(r, &S_FIGMA_SLOT_SETTINGS_0)?;
        let out = &port::figma_slot_settings(settings)?;
        wire::write_value(w, out, &S_FIGMA_SLOT_SETTINGS_OUT)?;
        Ok(())
    })
}

static S_WITH_FIGMA_ROTATION_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `withFigmaRotation` over the binary wire.
#[napi(js_name = "withFigmaRotationWire")]
pub fn with_figma_rotation_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let matrix: Vec<f64> = r.list(|r| r.f64())?;
        let degrees: f64 = r.f64()?;
        let out = &port::with_figma_rotation(matrix, degrees)?;
        wire::write_value(w, out, &S_WITH_FIGMA_ROTATION_OUT)?;
        Ok(())
    })
}

static S_WITH_ORIGIN_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `withOrigin` over the binary wire.
#[napi(js_name = "withOriginWire")]
pub fn with_origin_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let matrix: Vec<f64> = r.list(|r| r.f64())?;
        let x: f64 = r.f64()?;
        let y: f64 = r.f64()?;
        let out = &port::with_origin(matrix, x, y)?;
        wire::write_value(w, out, &S_WITH_ORIGIN_OUT)?;
        Ok(())
    })
}
