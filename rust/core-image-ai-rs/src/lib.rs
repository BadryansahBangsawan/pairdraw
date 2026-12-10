//! JS bindings for `packages/core/src/tools/image-ai/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `layerNameFromPrompt`.
#[napi(js_name = "layerNameFromPrompt")]
pub fn layer_name_from_prompt(prompt: String, fallback: String) -> napi::Result<String> {
    run(move || {
        let out = port::layer_name_from_prompt(prompt, fallback)?;
        crate::js::to_json(&out)
    })
}

/// `imageFill`.
#[napi(js_name = "imageFill")]
pub fn image_fill(image_hash: String) -> napi::Result<String> {
    run(move || {
        let out = port::image_fill(image_hash)?;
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

static S_LAYER_NAME_FROM_PROMPT_OUT: wire::Schema = wire::Schema::Str16;

/// `layerNameFromPrompt` over the binary wire.
#[napi(js_name = "layerNameFromPromptWire")]
pub fn layer_name_from_prompt_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let prompt: String = r.string16()?;
        let fallback: String = r.string16()?;
        let out = &port::layer_name_from_prompt(prompt, fallback)?;
        wire::write_value(w, out, &S_LAYER_NAME_FROM_PROMPT_OUT)?;
        Ok(())
    })
}

static S_IMAGE_FILL_OUT: wire::Schema = wire::Schema::Obj(&[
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
            (
                "color",
                wire::Schema::Obj(&[
                    ("r", wire::Schema::Dyn),
                    ("g", wire::Schema::Dyn),
                    ("b", wire::Schema::Dyn),
                    ("a", wire::Schema::Dyn),
                ]),
            ),
            ("position", wire::Schema::Num),
        ]))),
    ),
    ("gradientTransform", wire::Schema::Dyn),
    ("meshColumns", wire::Schema::OptJs(&wire::Schema::Num)),
    ("meshRows", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "meshPoints",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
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
        ]))),
    ),
    ("imageHash", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("imageScaleMode", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("imageTransform", wire::Schema::Dyn),
    ("imageRotation", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "filters",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("exposure", wire::Schema::OptJs(&wire::Schema::Num)),
            ("contrast", wire::Schema::OptJs(&wire::Schema::Num)),
            ("saturation", wire::Schema::OptJs(&wire::Schema::Num)),
            ("temperature", wire::Schema::OptJs(&wire::Schema::Num)),
            ("tint", wire::Schema::OptJs(&wire::Schema::Num)),
            ("highlights", wire::Schema::OptJs(&wire::Schema::Num)),
            ("shadows", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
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
]);

/// `imageFill` over the binary wire.
#[napi(js_name = "imageFillWire")]
pub fn image_fill_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let image_hash: String = r.string16()?;
        let out = &port::image_fill(image_hash)?;
        wire::write_value(w, out, &S_IMAGE_FILL_OUT)?;
        Ok(())
    })
}
