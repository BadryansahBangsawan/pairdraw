//! JS bindings for `packages/scene-graph/src/arrow-caps.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `isArrowCap`.
#[napi(js_name = "isArrowCap")]
pub fn is_arrow_cap(cap: Option<String>) -> napi::Result<bool> {
    run(move || {
        let out = port::is_arrow_cap(cap)?;
        Ok(out)
    })
}

/// `arrowCapOverflow`.
#[napi(js_name = "arrowCapOverflow")]
pub fn arrow_cap_overflow(
    strokes: String,
    fallback_cap: Option<String>,
    network: String,
) -> napi::Result<f64> {
    run(move || {
        let strokes = crate::js::from_json(&strokes)?;
        let network = crate::js::from_json(&network)?;
        let out = port::arrow_cap_overflow(strokes, fallback_cap, network)?;
        Ok(out)
    })
}

/// `collectArrowEndpoints`.
#[napi(js_name = "collectArrowEndpoints")]
pub fn collect_arrow_endpoints(network: String, fallback_cap: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::collect_arrow_endpoints(network, fallback_cap)?;
        crate::js::to_json(&out)
    })
}

/// `equilateralArrowPoints`.
#[napi(js_name = "equilateralArrowPoints")]
pub fn equilateral_arrow_points(x: f64, y: f64, angle: f64, weight: f64) -> napi::Result<String> {
    run(move || {
        let out = port::equilateral_arrow_points(x, y, angle, weight)?;
        crate::js::to_json(&out)
    })
}

/// `arrowLinesSegments`.
#[napi(js_name = "arrowLinesSegments")]
pub fn arrow_lines_segments(x: f64, y: f64, angle: f64, weight: f64) -> napi::Result<String> {
    run(move || {
        let out = port::arrow_lines_segments(x, y, angle, weight)?;
        crate::js::to_json(&out)
    })
}

/// `triangleCapPoints`.
#[napi(js_name = "triangleCapPoints")]
pub fn triangle_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> napi::Result<String> {
    run(move || {
        let out = port::triangle_cap_points(x, y, angle, weight)?;
        crate::js::to_json(&out)
    })
}

/// `diamondCapPoints`.
#[napi(js_name = "diamondCapPoints")]
pub fn diamond_cap_points(x: f64, y: f64, angle: f64, weight: f64) -> napi::Result<String> {
    run(move || {
        let out = port::diamond_cap_points(x, y, angle, weight)?;
        crate::js::to_json(&out)
    })
}

/// `circleCapRadius`.
#[napi(js_name = "circleCapRadius")]
pub fn circle_cap_radius(weight: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::circle_cap_radius(weight)?;
        Ok(out)
    })
}

/// `hasTrimmedShaft`.
#[napi(js_name = "hasTrimmedShaft")]
pub fn has_trimmed_shaft(network: String, fallback_cap: String) -> napi::Result<bool> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::has_trimmed_shaft(network, fallback_cap)?;
        Ok(out)
    })
}

/// `trimArrowShafts`.
#[napi(js_name = "trimArrowShafts")]
pub fn trim_arrow_shafts(
    network: String,
    fallback_cap: String,
    weight: f64,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::trim_arrow_shafts(network, fallback_cap, weight)?;
        crate::js::to_json(&out)
    })
}

/// `lineStrokeEnds`.
#[napi(js_name = "lineStrokeEnds")]
pub fn line_stroke_ends(width: f64, height: f64, weight: f64, cap: String) -> napi::Result<String> {
    run(move || {
        let cap = crate::js::from_json(&cap)?;
        let out = port::line_stroke_ends(width, height, weight, cap)?;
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

/// `isArrowCap` over the binary wire.
#[napi(js_name = "isArrowCapWire")]
pub fn is_arrow_cap_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let cap: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::is_arrow_cap(cap)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_ARROW_CAP_OVERFLOW_0: wire::Schema = wire::Schema::Dyn;

/// `arrowCapOverflow` over the binary wire.
#[napi(js_name = "arrowCapOverflowWire")]
pub fn arrow_cap_overflow_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let strokes: serde_json::Value = wire::read_value(r, &S_ARROW_CAP_OVERFLOW_0)?;
        let fallback_cap: Option<String> = r.opt_js(|r| r.string16())?;
        let network: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::arrow_cap_overflow(strokes, fallback_cap, network)?;
        w.f64(*out);
        Ok(())
    })
}

static S_COLLECT_ARROW_ENDPOINTS_0: wire::Schema = wire::Schema::Dyn;
static S_COLLECT_ARROW_ENDPOINTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("angle", wire::Schema::Num),
    ("cap", wire::Schema::Str16),
]));

/// `collectArrowEndpoints` over the binary wire.
#[napi(js_name = "collectArrowEndpointsWire")]
pub fn collect_arrow_endpoints_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_COLLECT_ARROW_ENDPOINTS_0)?;
        let fallback_cap: String = r.string16()?;
        let out = &port::collect_arrow_endpoints(network, fallback_cap)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_COLLECT_ARROW_ENDPOINTS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EQUILATERAL_ARROW_POINTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `equilateralArrowPoints` over the binary wire.
#[napi(js_name = "equilateralArrowPointsWire")]
pub fn equilateral_arrow_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: f64 = r.f64()?;
        let y: f64 = r.f64()?;
        let angle: f64 = r.f64()?;
        let weight: f64 = r.f64()?;
        let out = &port::equilateral_arrow_points(x, y, angle, weight)?;
        wire::write_value(w, out, &S_EQUILATERAL_ARROW_POINTS_OUT)?;
        Ok(())
    })
}

static S_ARROW_LINES_SEGMENTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `arrowLinesSegments` over the binary wire.
#[napi(js_name = "arrowLinesSegmentsWire")]
pub fn arrow_lines_segments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: f64 = r.f64()?;
        let y: f64 = r.f64()?;
        let angle: f64 = r.f64()?;
        let weight: f64 = r.f64()?;
        let out = &port::arrow_lines_segments(x, y, angle, weight)?;
        wire::write_value(w, out, &S_ARROW_LINES_SEGMENTS_OUT)?;
        Ok(())
    })
}

static S_TRIANGLE_CAP_POINTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `triangleCapPoints` over the binary wire.
#[napi(js_name = "triangleCapPointsWire")]
pub fn triangle_cap_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: f64 = r.f64()?;
        let y: f64 = r.f64()?;
        let angle: f64 = r.f64()?;
        let weight: f64 = r.f64()?;
        let out = &port::triangle_cap_points(x, y, angle, weight)?;
        wire::write_value(w, out, &S_TRIANGLE_CAP_POINTS_OUT)?;
        Ok(())
    })
}

static S_DIAMOND_CAP_POINTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `diamondCapPoints` over the binary wire.
#[napi(js_name = "diamondCapPointsWire")]
pub fn diamond_cap_points_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let x: f64 = r.f64()?;
        let y: f64 = r.f64()?;
        let angle: f64 = r.f64()?;
        let weight: f64 = r.f64()?;
        let out = &port::diamond_cap_points(x, y, angle, weight)?;
        wire::write_value(w, out, &S_DIAMOND_CAP_POINTS_OUT)?;
        Ok(())
    })
}

/// `circleCapRadius` over the binary wire.
#[napi(js_name = "circleCapRadiusWire")]
pub fn circle_cap_radius_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let weight: f64 = r.f64()?;
        let out = &port::circle_cap_radius(weight)?;
        w.f64(*out);
        Ok(())
    })
}

static S_HAS_TRIMMED_SHAFT_0: wire::Schema = wire::Schema::Dyn;

/// `hasTrimmedShaft` over the binary wire.
#[napi(js_name = "hasTrimmedShaftWire")]
pub fn has_trimmed_shaft_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_HAS_TRIMMED_SHAFT_0)?;
        let fallback_cap: String = r.string16()?;
        let out = &port::has_trimmed_shaft(network, fallback_cap)?;
        w.bool(*out);
        Ok(())
    })
}

static S_TRIM_ARROW_SHAFTS_0: wire::Schema = wire::Schema::Dyn;
static S_TRIM_ARROW_SHAFTS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            (
                "tangentStart",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
            (
                "tangentEnd",
                wire::Schema::Obj(&[("x", wire::Schema::Dyn), ("y", wire::Schema::Dyn)]),
            ),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Str16),
            (
                "loops",
                wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
        ])),
    ),
]);

/// `trimArrowShafts` over the binary wire.
#[napi(js_name = "trimArrowShaftsWire")]
pub fn trim_arrow_shafts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_TRIM_ARROW_SHAFTS_0)?;
        let fallback_cap: String = r.string16()?;
        let weight: f64 = r.f64()?;
        let out = &port::trim_arrow_shafts(network, fallback_cap, weight)?;
        wire::write_value(w, out, &S_TRIM_ARROW_SHAFTS_OUT)?;
        Ok(())
    })
}

static S_LINE_STROKE_ENDS_3: wire::Schema = wire::Schema::Dyn;
static S_LINE_STROKE_ENDS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "start",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "end",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]);

/// `lineStrokeEnds` over the binary wire.
#[napi(js_name = "lineStrokeEndsWire")]
pub fn line_stroke_ends_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let weight: f64 = r.f64()?;
        let cap: serde_json::Value = wire::read_value(r, &S_LINE_STROKE_ENDS_3)?;
        let out = &port::line_stroke_ends(width, height, weight, cap)?;
        wire::write_value(w, out, &S_LINE_STROKE_ENDS_OUT)?;
        Ok(())
    })
}
