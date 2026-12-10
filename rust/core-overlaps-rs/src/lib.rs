//! JS bindings for `packages/core/src/tools/analyze/overlaps/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseNodeTypes`.
#[napi(js_name = "parseNodeTypes")]
pub fn parse_node_types(raw: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_node_types(raw)?;
        crate::js::to_json(&out)
    })
}

/// `matchesParentOverflowScope`.
#[napi(js_name = "matchesParentOverflowScope")]
pub fn matches_parent_overflow_scope(scope: String) -> napi::Result<bool> {
    run(move || {
        let out = port::matches_parent_overflow_scope(scope)?;
        Ok(out)
    })
}

/// `scoredSeverity`.
#[napi(js_name = "scoredSeverity")]
pub fn scored_severity(severity: String) -> napi::Result<napi::bindgen_prelude::Either<f64, ()>> {
    run(move || {
        let out = port::scored_severity(severity)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `passesThresholds`.
#[napi(js_name = "passesThresholds")]
pub fn passes_thresholds(
    item: String,
    min_area: f64,
    min_ratio: f64,
    category_filter: String,
    severity_filter: Option<String>,
) -> napi::Result<bool> {
    run(move || {
        let item = crate::js::from_json(&item)?;
        let category_filter = crate::js::from_json(&category_filter)?;
        let out =
            port::passes_thresholds(item, min_area, min_ratio, category_filter, severity_filter)?;
        Ok(out)
    })
}

/// `parseOverlapScope`.
#[napi(js_name = "parseOverlapScope")]
pub fn parse_overlap_scope(
    raw: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_overlap_scope(raw)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `parseOverlapCategories`.
#[napi(js_name = "parseOverlapCategories")]
pub fn parse_overlap_categories(raw: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::parse_overlap_categories(raw)?;
        crate::js::to_json(&out)
    })
}

/// `parseOverlapSeverity`.
#[napi(js_name = "parseOverlapSeverity")]
pub fn parse_overlap_severity(
    raw: Option<String>,
) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let out = port::parse_overlap_severity(raw)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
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

static S_PARSE_NODE_TYPES_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16));

/// `parseNodeTypes` over the binary wire.
#[napi(js_name = "parseNodeTypesWire")]
pub fn parse_node_types_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_node_types(raw)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_NODE_TYPES_OUT.inner())?;
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `matchesParentOverflowScope` over the binary wire.
#[napi(js_name = "matchesParentOverflowScopeWire")]
pub fn matches_parent_overflow_scope_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let scope: String = r.string16()?;
        let out = &port::matches_parent_overflow_scope(scope)?;
        w.bool(*out);
        Ok(())
    })
}

static S_PASSES_THRESHOLDS_0: wire::Schema = wire::Schema::Dyn;

/// `passesThresholds` over the binary wire.
#[napi(js_name = "passesThresholdsWire")]
pub fn passes_thresholds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let item: serde_json::Value = wire::read_value(r, &S_PASSES_THRESHOLDS_0)?;
        let min_area: f64 = r.f64()?;
        let min_ratio: f64 = r.f64()?;
        let category_filter: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let severity_filter: Option<String> = r.opt_js(|r| r.string16())?;
        let out =
            &port::passes_thresholds(item, min_area, min_ratio, category_filter, severity_filter)?;
        w.bool(*out);
        Ok(())
    })
}

/// `parseOverlapScope` over the binary wire.
#[napi(js_name = "parseOverlapScopeWire")]
pub fn parse_overlap_scope_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_overlap_scope(raw)?;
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

/// `parseOverlapCategories` over the binary wire.
#[napi(js_name = "parseOverlapCategoriesWire")]
pub fn parse_overlap_categories_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_overlap_categories(raw)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.tag(1);
                w.count(x0.len());
                for x1 in x0.iter() {
                    w.string16(x1);
                }
            }
            None => w.tag(0),
        }
        Ok(())
    })
}

/// `parseOverlapSeverity` over the binary wire.
#[napi(js_name = "parseOverlapSeverityWire")]
pub fn parse_overlap_severity_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_overlap_severity(raw)?;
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
