//! JS bindings for `packages/fig/src/node-change/paint.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `safeColor`.
#[napi(js_name = "safeColor")]
pub fn safe_color(color: String) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::safe_color(color)?;
        crate::js::to_json(&out)
    })
}

/// `fillToKiwiPaint`.
#[napi(js_name = "fillToKiwiPaint")]
pub fn fill_to_kiwi_paint(fill: String) -> napi::Result<String> {
    run(move || {
        let fill = crate::js::from_json(&fill)?;
        let out = port::fill_to_kiwi_paint(fill)?;
        crate::js::to_json(&out)
    })
}

/// `convertStrokeAlign`.
#[napi(js_name = "convertStrokeAlign")]
pub fn convert_stroke_align(align: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::convert_stroke_align(align)?;
        crate::js::to_json(&out)
    })
}

/// `modeledEffectType`.
#[napi(js_name = "modeledEffectType")]
pub fn modeled_effect_type(r#type: String) -> napi::Result<String> {
    run(move || {
        let out = port::modeled_effect_type(r#type)?;
        crate::js::to_json(&out)
    })
}

/// `modeledEffectIndexes`.
#[napi(js_name = "modeledEffectIndexes")]
pub fn modeled_effect_indexes(effects: String) -> napi::Result<String> {
    run(move || {
        let effects = crate::js::from_json(&effects)?;
        let out = port::modeled_effect_indexes(effects)?;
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

static S_SAFE_COLOR_0: wire::Schema = wire::Schema::Dyn;
static S_SAFE_COLOR_OUT: wire::Schema = wire::Schema::Obj(&[
    ("r", wire::Schema::Num),
    ("g", wire::Schema::Num),
    ("b", wire::Schema::Num),
    ("a", wire::Schema::Num),
]);

/// `safeColor` over the binary wire.
#[napi(js_name = "safeColorWire")]
pub fn safe_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_SAFE_COLOR_0)?;
        let out = &port::safe_color(color)?;
        wire::write_value(w, out, &S_SAFE_COLOR_OUT)?;
        Ok(())
    })
}

static S_FILL_TO_KIWI_PAINT_0: wire::Schema = wire::Schema::Dyn;
static S_FILL_TO_KIWI_PAINT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("type", wire::Schema::Str16),
    (
        "color",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
    ("opacity", wire::Schema::OptJs(&wire::Schema::Num)),
    ("visible", wire::Schema::OptJs(&wire::Schema::Bool)),
    ("blendMode", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "stops",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            (
                "color",
                wire::Schema::Obj(&[
                    ("r", wire::Schema::Num),
                    ("g", wire::Schema::Num),
                    ("b", wire::Schema::Num),
                    ("a", wire::Schema::Num),
                ]),
            ),
            ("position", wire::Schema::Num),
        ]))),
    ),
    (
        "transform",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("m00", wire::Schema::Num),
            ("m01", wire::Schema::Num),
            ("m02", wire::Schema::Num),
            ("m10", wire::Schema::Num),
            ("m11", wire::Schema::Num),
            ("m12", wire::Schema::Num),
        ])),
    ),
    (
        "image",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("hash", wire::Schema::Dyn),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("dataBlob", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
    (
        "imageThumbnail",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("hash", wire::Schema::Dyn),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("dataBlob", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
    (
        "animatedImage",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("hash", wire::Schema::Dyn),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("dataBlob", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
    ("imageScaleMode", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("rotation", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "paintFilter",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("tint", wire::Schema::OptJs(&wire::Schema::Num)),
            ("shadows", wire::Schema::OptJs(&wire::Schema::Num)),
            ("highlights", wire::Schema::OptJs(&wire::Schema::Num)),
            ("detail", wire::Schema::OptJs(&wire::Schema::Num)),
            ("exposure", wire::Schema::OptJs(&wire::Schema::Num)),
            ("vignette", wire::Schema::OptJs(&wire::Schema::Num)),
            ("temperature", wire::Schema::OptJs(&wire::Schema::Num)),
            ("vibrance", wire::Schema::OptJs(&wire::Schema::Num)),
            ("contrast", wire::Schema::OptJs(&wire::Schema::Num)),
            ("brightness", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
    (
        "sourceNodeId",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("sessionID", wire::Schema::Num),
            ("localID", wire::Schema::Num),
        ])),
    ),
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
    (
        "id",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("sessionID", wire::Schema::Num),
            ("localID", wire::Schema::Num),
        ])),
    ),
    ("altText", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("noiseType", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("density", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "noiseSize",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
        ])),
    ),
    (
        "customEffectId",
        wire::Schema::OptJs(&wire::Schema::Obj(&[(
            "guid",
            wire::Schema::OptJs(&wire::Schema::Obj(&[
                ("sessionID", wire::Schema::Num),
                ("localID", wire::Schema::Num),
            ])),
        )])),
    ),
    (
        "colorVar",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            (
                "value",
                wire::Schema::OptJs(&wire::Schema::Obj(&[(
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
                )])),
            ),
            ("dataType", wire::Schema::OptJs(&wire::Schema::Str16)),
            (
                "resolvedDataType",
                wire::Schema::OptJs(&wire::Schema::Str16),
            ),
        ])),
    ),
]);

/// `fillToKiwiPaint` over the binary wire.
#[napi(js_name = "fillToKiwiPaintWire")]
pub fn fill_to_kiwi_paint_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let fill: serde_json::Value = wire::read_value(r, &S_FILL_TO_KIWI_PAINT_0)?;
        let out = &port::fill_to_kiwi_paint(fill)?;
        wire::write_value(w, out, &S_FILL_TO_KIWI_PAINT_OUT)?;
        Ok(())
    })
}

static S_CONVERT_STROKE_ALIGN_OUT: wire::Schema = wire::Schema::Dyn;

/// `convertStrokeAlign` over the binary wire.
#[napi(js_name = "convertStrokeAlignWire")]
pub fn convert_stroke_align_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let align: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::convert_stroke_align(align)?;
        wire::write_value(w, out, &S_CONVERT_STROKE_ALIGN_OUT)?;
        Ok(())
    })
}

/// `modeledEffectType` over the binary wire.
#[napi(js_name = "modeledEffectTypeWire")]
pub fn modeled_effect_type_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: String = r.string16()?;
        let out = &port::modeled_effect_type(r#type)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_MODELED_EFFECT_INDEXES_0: wire::Schema = wire::Schema::Dyn;

/// `modeledEffectIndexes` over the binary wire.
#[napi(js_name = "modeledEffectIndexesWire")]
pub fn modeled_effect_indexes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let effects: serde_json::Value = wire::read_value(r, &S_MODELED_EFFECT_INDEXES_0)?;
        let out = &port::modeled_effect_indexes(effects)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            match x0 {
                Some(x1) => {
                    w.tag(1);
                    w.f64(*x1);
                }
                None => w.tag(2),
            }
        }
        Ok(())
    })
}
