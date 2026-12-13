//! JS bindings for `packages/scene-graph/src/layout/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `lockedAspectRatioTarget`.
#[napi(js_name = "lockedAspectRatioTarget")]
pub fn locked_aspect_ratio_target(width: f64, height: f64) -> napi::Result<String> {
    run(move || {
        let out = port::locked_aspect_ratio_target(width, height)?;
        crate::js::to_json(&out)
    })
}

/// `sizeKeepingAspectRatio`.
#[napi(js_name = "sizeKeepingAspectRatio")]
pub fn size_keeping_aspect_ratio(ratio: f64, axis: String, value: f64) -> napi::Result<String> {
    run(move || {
        let out = port::size_keeping_aspect_ratio(ratio, axis, value)?;
        crate::js::to_json(&out)
    })
}

/// `isAutoGridCount`.
#[napi(js_name = "isAutoGridCount")]
pub fn is_auto_grid_count(count: String) -> napi::Result<bool> {
    run(move || {
        let count = crate::js::from_json(&count)?;
        let out = port::is_auto_grid_count(count)?;
        Ok(out)
    })
}

/// `layoutGridCount`.
#[napi(js_name = "layoutGridCount")]
pub fn layout_grid_count(grid: String) -> napi::Result<String> {
    run(move || {
        let grid = crate::js::from_json(&grid)?;
        let out = port::layout_grid_count(grid)?;
        crate::js::to_json(&out)
    })
}

/// `parseAutoLayoutDirection`.
#[napi(js_name = "parseAutoLayoutDirection")]
pub fn parse_auto_layout_direction(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_auto_layout_direction(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parsePrimaryAxisAlign`.
#[napi(js_name = "parsePrimaryAxisAlign")]
pub fn parse_primary_axis_align(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_primary_axis_align(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseCounterAxisAlign`.
#[napi(js_name = "parseCounterAxisAlign")]
pub fn parse_counter_axis_align(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_counter_axis_align(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseLayoutAlignSelf`.
#[napi(js_name = "parseLayoutAlignSelf")]
pub fn parse_layout_align_self(
    value: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_layout_align_self(value)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `textAutoResizeFor`.
#[napi(js_name = "textAutoResizeFor")]
pub fn text_auto_resize_for(hugs_width: bool, hugs_height: bool) -> napi::Result<String> {
    run(move || {
        let out = port::text_auto_resize_for(hugs_width, hugs_height)?;
        Ok(out)
    })
}

/// `autoLayoutSizingFields`.
#[napi(js_name = "autoLayoutSizingFields")]
pub fn auto_layout_sizing_fields(
    direction: String,
    width: String,
    height: String,
) -> napi::Result<String> {
    run(move || {
        let out = port::auto_layout_sizing_fields(direction, width, height)?;
        crate::js::to_json(&out)
    })
}

/// `paddingFromShorthand`.
#[napi(js_name = "paddingFromShorthand")]
pub fn padding_from_shorthand(values: String) -> napi::Result<String> {
    run(move || {
        let values = crate::js::from_json(&values)?;
        let out = port::padding_from_shorthand(values)?;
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

static S_LOCKED_ASPECT_RATIO_TARGET_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `lockedAspectRatioTarget` over the binary wire.
#[napi(js_name = "lockedAspectRatioTargetWire")]
pub fn locked_aspect_ratio_target_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::locked_aspect_ratio_target(width, height)?;
        wire::write_value(w, out, &S_LOCKED_ASPECT_RATIO_TARGET_OUT)?;
        Ok(())
    })
}

static S_SIZE_KEEPING_ASPECT_RATIO_OUT: wire::Schema =
    wire::Schema::Obj(&[("width", wire::Schema::Num), ("height", wire::Schema::Num)]);

/// `sizeKeepingAspectRatio` over the binary wire.
#[napi(js_name = "sizeKeepingAspectRatioWire")]
pub fn size_keeping_aspect_ratio_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let ratio: f64 = r.f64()?;
        let axis: String = r.string16()?;
        let value: f64 = r.f64()?;
        let out = &port::size_keeping_aspect_ratio(ratio, axis, value)?;
        wire::write_value(w, out, &S_SIZE_KEEPING_ASPECT_RATIO_OUT)?;
        Ok(())
    })
}

static S_IS_AUTO_GRID_COUNT_0: wire::Schema = wire::Schema::Dyn;

/// `isAutoGridCount` over the binary wire.
#[napi(js_name = "isAutoGridCountWire")]
pub fn is_auto_grid_count_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let count: serde_json::Value = wire::read_value(r, &S_IS_AUTO_GRID_COUNT_0)?;
        let out = &port::is_auto_grid_count(count)?;
        w.bool(*out);
        Ok(())
    })
}

static S_LAYOUT_GRID_COUNT_0: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_GRID_COUNT_OUT: wire::Schema = wire::Schema::Num;

/// `layoutGridCount` over the binary wire.
#[napi(js_name = "layoutGridCountWire")]
pub fn layout_grid_count_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let grid: serde_json::Value = wire::read_value(r, &S_LAYOUT_GRID_COUNT_0)?;
        let out = &port::layout_grid_count(grid)?;
        wire::write_value(w, out, &S_LAYOUT_GRID_COUNT_OUT)?;
        Ok(())
    })
}

/// `parseAutoLayoutDirection` over the binary wire.
#[napi(js_name = "parseAutoLayoutDirectionWire")]
pub fn parse_auto_layout_direction_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_auto_layout_direction(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parsePrimaryAxisAlign` over the binary wire.
#[napi(js_name = "parsePrimaryAxisAlignWire")]
pub fn parse_primary_axis_align_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_primary_axis_align(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseCounterAxisAlign` over the binary wire.
#[napi(js_name = "parseCounterAxisAlignWire")]
pub fn parse_counter_axis_align_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_counter_axis_align(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseLayoutAlignSelf` over the binary wire.
#[napi(js_name = "parseLayoutAlignSelfWire")]
pub fn parse_layout_align_self_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_layout_align_self(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `textAutoResizeFor` over the binary wire.
#[napi(js_name = "textAutoResizeForWire")]
pub fn text_auto_resize_for_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let hugs_width: bool = r.bool()?;
        let hugs_height: bool = r.bool()?;
        let out = &port::text_auto_resize_for(hugs_width, hugs_height)?;
        w.string16(out);
        Ok(())
    })
}

static S_PADDING_FROM_SHORTHAND_0: wire::Schema = wire::Schema::Dyn;
static S_PADDING_FROM_SHORTHAND_OUT: wire::Schema = wire::Schema::Dyn;

/// `paddingFromShorthand` over the binary wire.
#[napi(js_name = "paddingFromShorthandWire")]
pub fn padding_from_shorthand_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let values: serde_json::Value = wire::read_value(r, &S_PADDING_FROM_SHORTHAND_0)?;
        let out = &port::padding_from_shorthand(values)?;
        wire::write_value(w, out, &S_PADDING_FROM_SHORTHAND_OUT)?;
        Ok(())
    })
}
