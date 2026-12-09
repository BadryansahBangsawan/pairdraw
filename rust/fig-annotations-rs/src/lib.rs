//! JS bindings for `packages/fig/src/node-change/annotations.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `annotationFromChange`.
#[napi(js_name = "annotationFromChange")]
pub fn annotation_from_change(change: String) -> napi::Result<String> {
    run(move || {
        let change = crate::js::from_json(&change)?;
        let out = port::annotation_from_change(change)?;
        crate::js::to_json(&out)
    })
}

/// `annotationToChange`.
#[napi(js_name = "annotationToChange")]
pub fn annotation_to_change(annotation: String) -> napi::Result<String> {
    run(move || {
        let annotation = crate::js::from_json(&annotation)?;
        let out = port::annotation_to_change(annotation)?;
        crate::js::to_json(&out)
    })
}

/// `measurementFromChange`.
#[napi(js_name = "measurementFromChange")]
pub fn measurement_from_change(change: String) -> napi::Result<String> {
    run(move || {
        let change = crate::js::from_json(&change)?;
        let out = port::measurement_from_change(change)?;
        crate::js::to_json(&out)
    })
}

/// `categoryFromChange`.
#[napi(js_name = "categoryFromChange")]
pub fn category_from_change(change: String) -> napi::Result<String> {
    run(move || {
        let change = crate::js::from_json(&change)?;
        let out = port::category_from_change(change)?;
        crate::js::to_json(&out)
    })
}

/// `categoryToChange`.
#[napi(js_name = "categoryToChange")]
pub fn category_to_change(category: String) -> napi::Result<String> {
    run(move || {
        let category = crate::js::from_json(&category)?;
        let out = port::category_to_change(category)?;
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

static S_ANNOTATION_FROM_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_ANNOTATION_FROM_CHANGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("label", wire::Schema::Str16),
    ("labelMarkdown", wire::Schema::Str16),
    ("properties", wire::Schema::List(&wire::Schema::Str16)),
    ("categoryId", wire::Schema::OptJs(&wire::Schema::Str16)),
]);

/// `annotationFromChange` over the binary wire.
#[napi(js_name = "annotationFromChangeWire")]
pub fn annotation_from_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let change: serde_json::Value = wire::read_value(r, &S_ANNOTATION_FROM_CHANGE_0)?;
        let out = &port::annotation_from_change(change)?;
        wire::write_value(w, out, &S_ANNOTATION_FROM_CHANGE_OUT)?;
        Ok(())
    })
}

static S_ANNOTATION_TO_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_ANNOTATION_TO_CHANGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("label", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("labelV2", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "properties",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[(
            "type",
            wire::Schema::OptJs(&wire::Schema::Str16),
        )]))),
    ),
    (
        "categoryId",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("sessionID", wire::Schema::Num),
            ("localID", wire::Schema::Num),
        ])),
    ),
]);

/// `annotationToChange` over the binary wire.
#[napi(js_name = "annotationToChangeWire")]
pub fn annotation_to_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let annotation: serde_json::Value = wire::read_value(r, &S_ANNOTATION_TO_CHANGE_0)?;
        let out = &port::annotation_to_change(annotation)?;
        wire::write_value(w, out, &S_ANNOTATION_TO_CHANGE_OUT)?;
        Ok(())
    })
}

static S_MEASUREMENT_FROM_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_MEASUREMENT_FROM_CHANGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("fromNodeId", wire::Schema::Str16),
    ("toNodeId", wire::Schema::Str16),
    ("fromNodeSide", wire::Schema::Str16),
    ("toSameSide", wire::Schema::Bool),
    ("innerOffsetRelative", wire::Schema::Num),
    ("outerOffsetFixed", wire::Schema::Num),
    ("freeText", wire::Schema::Str16),
]);

/// `measurementFromChange` over the binary wire.
#[napi(js_name = "measurementFromChangeWire")]
pub fn measurement_from_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let change: serde_json::Value = wire::read_value(r, &S_MEASUREMENT_FROM_CHANGE_0)?;
        let out = &port::measurement_from_change(change)?;
        wire::write_value(w, out, &S_MEASUREMENT_FROM_CHANGE_OUT)?;
        Ok(())
    })
}

static S_CATEGORY_FROM_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_CATEGORY_FROM_CHANGE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("label", wire::Schema::Str16),
    ("color", wire::Schema::Str16),
    ("isPreset", wire::Schema::Bool),
    (
        "customColor",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("r", wire::Schema::Num),
            ("g", wire::Schema::Num),
            ("b", wire::Schema::Num),
            ("a", wire::Schema::Num),
        ])),
    ),
]);

/// `categoryFromChange` over the binary wire.
#[napi(js_name = "categoryFromChangeWire")]
pub fn category_from_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let change: serde_json::Value = wire::read_value(r, &S_CATEGORY_FROM_CHANGE_0)?;
        let out = &port::category_from_change(change)?;
        wire::write_value(w, out, &S_CATEGORY_FROM_CHANGE_OUT)?;
        Ok(())
    })
}

static S_CATEGORY_TO_CHANGE_0: wire::Schema = wire::Schema::Dyn;
static S_CATEGORY_TO_CHANGE_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "id",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("sessionID", wire::Schema::Num),
            ("localID", wire::Schema::Num),
        ])),
    ),
    ("preset", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "custom",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("color", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("label", wire::Schema::OptJs(&wire::Schema::Str16)),
            (
                "customColor",
                wire::Schema::OptJs(&wire::Schema::Obj(&[
                    ("r", wire::Schema::Num),
                    ("g", wire::Schema::Num),
                    ("b", wire::Schema::Num),
                    ("a", wire::Schema::Num),
                ])),
            ),
        ])),
    ),
]);

/// `categoryToChange` over the binary wire.
#[napi(js_name = "categoryToChangeWire")]
pub fn category_to_change_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let category: serde_json::Value = wire::read_value(r, &S_CATEGORY_TO_CHANGE_0)?;
        let out = &port::category_to_change(category)?;
        wire::write_value(w, out, &S_CATEGORY_TO_CHANGE_OUT)?;
        Ok(())
    })
}
