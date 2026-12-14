//! JS bindings for `packages/core/src/canvas/overlays/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `computeMeasurementSegments`.
#[napi(js_name = "computeMeasurementSegments")]
pub fn compute_measurement_segments(from: String, to: String) -> napi::Result<String> {
    run(move || {
        let from = crate::js::from_json(&from)?;
        let to = crate::js::from_json(&to)?;
        let out = port::compute_measurement_segments(from, to)?;
        crate::js::to_json(&out)
    })
}

/// `pixelGridVisible`.
#[napi(js_name = "pixelGridVisible")]
pub fn pixel_grid_visible(zoom: f64, dpr: f64) -> napi::Result<bool> {
    run(move || {
        let out = port::pixel_grid_visible(zoom, dpr)?;
        Ok(out)
    })
}

/// `nextFocus`.
#[napi(js_name = "nextFocus")]
pub fn next_focus(state: String, focus: String, now: f64) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let focus = crate::js::from_json(&focus)?;
        let out = port::next_focus(state, focus, now)?;
        crate::js::to_json(&out)
    })
}

/// `focusOutlines`.
#[napi(js_name = "focusOutlines")]
pub fn focus_outlines(state: String, pulse: Option<bool>, now: f64) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::focus_outlines(state, pulse, now)?;
        crate::js::to_json(&out)
    })
}

/// `edgePoint`.
#[napi(js_name = "edgePoint")]
pub fn edge_point(rect: String, toward: String) -> napi::Result<String> {
    run(move || {
        let rect = crate::js::from_json(&rect)?;
        let toward = crate::js::from_json(&toward)?;
        let out = port::edge_point(rect, toward)?;
        crate::js::to_json(&out)
    })
}

/// `spacingGuideLabel`.
#[napi(js_name = "spacingGuideLabel")]
pub fn spacing_guide_label(guide: String) -> napi::Result<String> {
    run(move || {
        let guide = crate::js::from_json(&guide)?;
        let out = port::spacing_guide_label(guide)?;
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

static S_COMPUTE_MEASUREMENT_SEGMENTS_0: wire::Schema = wire::Schema::Dyn;
static S_COMPUTE_MEASUREMENT_SEGMENTS_1: wire::Schema = wire::Schema::Dyn;
static S_COMPUTE_MEASUREMENT_SEGMENTS_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("axis", wire::Schema::Str16),
        ("from", wire::Schema::Num),
        ("to", wire::Schema::Num),
        ("cross", wire::Schema::Num),
        ("value", wire::Schema::Num),
    ]));

/// `computeMeasurementSegments` over the binary wire.
#[napi(js_name = "computeMeasurementSegmentsWire")]
pub fn compute_measurement_segments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let from: serde_json::Value = wire::read_value(r, &S_COMPUTE_MEASUREMENT_SEGMENTS_0)?;
        let to: serde_json::Value = wire::read_value(r, &S_COMPUTE_MEASUREMENT_SEGMENTS_1)?;
        let out = &port::compute_measurement_segments(from, to)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_COMPUTE_MEASUREMENT_SEGMENTS_OUT.inner())?;
        }
        Ok(())
    })
}

/// `pixelGridVisible` over the binary wire.
#[napi(js_name = "pixelGridVisibleWire")]
pub fn pixel_grid_visible_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let zoom: f64 = r.f64()?;
        let dpr: f64 = r.f64()?;
        let out = &port::pixel_grid_visible(zoom, dpr)?;
        w.bool(*out);
        Ok(())
    })
}

static S_NEXT_FOCUS_0: wire::Schema = wire::Schema::Dyn;
static S_NEXT_FOCUS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "current",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("width", wire::Schema::Num),
            ("height", wire::Schema::Num),
        ])),
    ),
    (
        "previous",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("width", wire::Schema::Num),
            ("height", wire::Schema::Num),
        ])),
    ),
    ("since", wire::Schema::Num),
]);

/// `nextFocus` over the binary wire.
#[napi(js_name = "nextFocusWire")]
pub fn next_focus_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_NEXT_FOCUS_0)?;
        let focus: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let now: f64 = r.f64()?;
        let out = &port::next_focus(state, focus, now)?;
        wire::write_value(w, out, &S_NEXT_FOCUS_OUT)?;
        Ok(())
    })
}

static S_FOCUS_OUTLINES_0: wire::Schema = wire::Schema::Dyn;
static S_FOCUS_OUTLINES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    (
        "rect",
        wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("width", wire::Schema::Num),
            ("height", wire::Schema::Num),
        ]),
    ),
    ("alpha", wire::Schema::Num),
]));

/// `focusOutlines` over the binary wire.
#[napi(js_name = "focusOutlinesWire")]
pub fn focus_outlines_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: serde_json::Value = wire::read_value(r, &S_FOCUS_OUTLINES_0)?;
        let pulse: Option<bool> = r.opt_js(|r| r.bool())?;
        let now: f64 = r.f64()?;
        let out = &port::focus_outlines(state, pulse, now)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_FOCUS_OUTLINES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EDGE_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_EDGE_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_EDGE_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `edgePoint` over the binary wire.
#[napi(js_name = "edgePointWire")]
pub fn edge_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let rect: serde_json::Value = wire::read_value(r, &S_EDGE_POINT_0)?;
        let toward: serde_json::Value = wire::read_value(r, &S_EDGE_POINT_1)?;
        let out = &port::edge_point(rect, toward)?;
        wire::write_value(w, out, &S_EDGE_POINT_OUT)?;
        Ok(())
    })
}

static S_SPACING_GUIDE_LABEL_0: wire::Schema = wire::Schema::Dyn;

/// `spacingGuideLabel` over the binary wire.
#[napi(js_name = "spacingGuideLabelWire")]
pub fn spacing_guide_label_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let guide: serde_json::Value = wire::read_value(r, &S_SPACING_GUIDE_LABEL_0)?;
        let out = &port::spacing_guide_label(guide)?;
        w.string16(out);
        Ok(())
    })
}
