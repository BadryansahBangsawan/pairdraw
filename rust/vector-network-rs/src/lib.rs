//! JS bindings for `packages/scene-graph/src/vector-network.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `mergeVectorNetworks`.
#[napi(js_name = "mergeVectorNetworks")]
pub fn merge_vector_networks(networks: String) -> napi::Result<String> {
    run(move || {
        let networks = crate::js::from_json(&networks)?;
        let out = port::merge_vector_networks(networks)?;
        crate::js::to_json(&out)
    })
}

/// `transformVectorNetwork`.
#[napi(js_name = "transformVectorNetwork")]
pub fn transform_vector_network(m: Vec<f64>, vn: String) -> napi::Result<String> {
    run(move || {
        let vn = crate::js::from_json(&vn)?;
        let out = port::transform_vector_network(m, vn)?;
        crate::js::to_json(&out)
    })
}

/// `vectorNetworksEqual`.
#[napi(js_name = "vectorNetworksEqual")]
pub fn vector_networks_equal(a: String, b: String) -> napi::Result<bool> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::vector_networks_equal(a, b)?;
        Ok(out)
    })
}

/// `cloneVectorNetwork`.
#[napi(js_name = "cloneVectorNetwork")]
pub fn clone_vector_network(vn: String) -> napi::Result<String> {
    run(move || {
        let vn = crate::js::from_json(&vn)?;
        let out = port::clone_vector_network(vn)?;
        crate::js::to_json(&out)
    })
}

/// `validateVectorNetwork`.
#[napi(js_name = "validateVectorNetwork")]
pub fn validate_vector_network(value: String) -> napi::Result<Vec<String>> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::validate_vector_network(value)?;
        Ok(out)
    })
}

/// `normalizeVectorNetwork`.
#[napi(js_name = "normalizeVectorNetwork")]
pub fn normalize_vector_network(vn: String) -> napi::Result<String> {
    run(move || {
        let vn = crate::js::from_json(&vn)?;
        let out = port::normalize_vector_network(vn)?;
        crate::js::to_json(&out)
    })
}

/// `vectorNetworkToSVGPaths`.
#[napi(js_name = "vectorNetworkToSVGPaths")]
pub fn vector_network_to_svg_paths(network: String, decimals: String) -> napi::Result<Vec<String>> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let decimals = crate::js::from_json(&decimals)?;
        let out = port::vector_network_to_svg_paths(network, decimals)?;
        Ok(out)
    })
}

/// `regionSVGPaths`.
#[napi(js_name = "regionSVGPaths")]
pub fn region_svg_paths(network: String, decimals: String) -> napi::Result<Vec<String>> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let decimals = crate::js::from_json(&decimals)?;
        let out = port::region_svg_paths(network, decimals)?;
        Ok(out)
    })
}

/// `looseSegments`.
#[napi(js_name = "looseSegments")]
pub fn loose_segments(arg0: String) -> napi::Result<String> {
    run(move || {
        let arg0 = crate::js::from_json(&arg0)?;
        let out = port::loose_segments(arg0)?;
        crate::js::to_json(&out)
    })
}

/// `vectorNetworkPaths`.
#[napi(js_name = "vectorNetworkPaths")]
pub fn vector_network_paths(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::vector_network_paths(network)?;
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

static S_MERGE_VECTOR_NETWORKS_0: wire::Schema = wire::Schema::Dyn;
static S_MERGE_VECTOR_NETWORKS_OUT: wire::Schema = wire::Schema::Obj(&[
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

/// `mergeVectorNetworks` over the binary wire.
#[napi(js_name = "mergeVectorNetworksWire")]
pub fn merge_vector_networks_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let networks: serde_json::Value = wire::read_value(r, &S_MERGE_VECTOR_NETWORKS_0)?;
        let out = &port::merge_vector_networks(networks)?;
        wire::write_value(w, out, &S_MERGE_VECTOR_NETWORKS_OUT)?;
        Ok(())
    })
}

static S_TRANSFORM_VECTOR_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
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

/// `transformVectorNetwork` over the binary wire.
#[napi(js_name = "transformVectorNetworkWire")]
pub fn transform_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let m: Vec<f64> = r.list(|r| r.f64())?;
        let vn: serde_json::Value = wire::read_value(r, &S_TRANSFORM_VECTOR_NETWORK_1)?;
        let out = &port::transform_vector_network(m, vn)?;
        wire::write_value(w, out, &S_TRANSFORM_VECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_VECTOR_NETWORKS_EQUAL_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_NETWORKS_EQUAL_1: wire::Schema = wire::Schema::Dyn;

/// `vectorNetworksEqual` over the binary wire.
#[napi(js_name = "vectorNetworksEqualWire")]
pub fn vector_networks_equal_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_VECTOR_NETWORKS_EQUAL_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_VECTOR_NETWORKS_EQUAL_1)?;
        let out = &port::vector_networks_equal(a, b)?;
        w.bool(*out);
        Ok(())
    })
}

static S_CLONE_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_CLONE_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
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

/// `cloneVectorNetwork` over the binary wire.
#[napi(js_name = "cloneVectorNetworkWire")]
pub fn clone_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let vn: serde_json::Value = wire::read_value(r, &S_CLONE_VECTOR_NETWORK_0)?;
        let out = &port::clone_vector_network(vn)?;
        wire::write_value(w, out, &S_CLONE_VECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_VALIDATE_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;

/// `validateVectorNetwork` over the binary wire.
#[napi(js_name = "validateVectorNetworkWire")]
pub fn validate_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_VALIDATE_VECTOR_NETWORK_0)?;
        let out = &port::validate_vector_network(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_NORMALIZE_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::Obj(&[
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

/// `normalizeVectorNetwork` over the binary wire.
#[napi(js_name = "normalizeVectorNetworkWire")]
pub fn normalize_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let vn: serde_json::Value = wire::read_value(r, &S_NORMALIZE_VECTOR_NETWORK_0)?;
        let out = &port::normalize_vector_network(vn)?;
        wire::write_value(w, out, &S_NORMALIZE_VECTOR_NETWORK_OUT)?;
        Ok(())
    })
}

static S_VECTOR_NETWORK_TO_SVG_PATHS_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_NETWORK_TO_SVG_PATHS_1: wire::Schema = wire::Schema::Dyn;

/// `vectorNetworkToSVGPaths` over the binary wire.
#[napi(js_name = "vectorNetworkToSVGPathsWire")]
pub fn vector_network_to_svg_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_VECTOR_NETWORK_TO_SVG_PATHS_0)?;
        let decimals: serde_json::Value = wire::read_value(r, &S_VECTOR_NETWORK_TO_SVG_PATHS_1)?;
        let out = &port::vector_network_to_svg_paths(network, decimals)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_REGION_SVG_PATHS_0: wire::Schema = wire::Schema::Dyn;
static S_REGION_SVG_PATHS_1: wire::Schema = wire::Schema::Dyn;

/// `regionSVGPaths` over the binary wire.
#[napi(js_name = "regionSVGPathsWire")]
pub fn region_svg_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_REGION_SVG_PATHS_0)?;
        let decimals: serde_json::Value = wire::read_value(r, &S_REGION_SVG_PATHS_1)?;
        let out = &port::region_svg_paths(network, decimals)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

static S_LOOSE_SEGMENTS_0: wire::Schema = wire::Schema::Dyn;
static S_LOOSE_SEGMENTS_OUT: wire::Schema = wire::Schema::Dyn;

/// `looseSegments` over the binary wire.
#[napi(js_name = "looseSegmentsWire")]
pub fn loose_segments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let arg0: serde_json::Value = wire::read_value(r, &S_LOOSE_SEGMENTS_0)?;
        let out = &port::loose_segments(arg0)?;
        wire::write_value(w, out, &S_LOOSE_SEGMENTS_OUT)?;
        Ok(())
    })
}

static S_VECTOR_NETWORK_PATHS_0: wire::Schema = wire::Schema::Dyn;
static S_VECTOR_NETWORK_PATHS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("windingRule", wire::Schema::Dyn),
    ("data", wire::Schema::Str16),
]));

/// `vectorNetworkPaths` over the binary wire.
#[napi(js_name = "vectorNetworkPathsWire")]
pub fn vector_network_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_VECTOR_NETWORK_PATHS_0)?;
        let out = &port::vector_network_paths(network)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_VECTOR_NETWORK_PATHS_OUT.inner())?;
        }
        Ok(())
    })
}
