//! JS bindings for `packages/fig/src/node-change/vector/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `toKiwiWindingRule`.
#[napi(js_name = "toKiwiWindingRule")]
pub fn to_kiwi_winding_rule(rule: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::to_kiwi_winding_rule(rule)?;
        Ok(out)
    })
}

/// `fromKiwiWindingRule`.
#[napi(js_name = "fromKiwiWindingRule")]
pub fn from_kiwi_winding_rule(rule: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::from_kiwi_winding_rule(rule)?;
        Ok(out)
    })
}

/// `alignGeometryWindingRules`.
#[napi(js_name = "alignGeometryWindingRules")]
pub fn align_geometry_winding_rules(
    geometry: String,
    vector_network: String,
) -> napi::Result<String> {
    run(move || {
        let geometry = crate::js::from_json(&geometry)?;
        let vector_network = crate::js::from_json(&vector_network)?;
        let out = port::align_geometry_winding_rules(geometry, vector_network)?;
        crate::js::to_json(&out)
    })
}

/// `decodeVectorNetworkBlob`.
#[napi(js_name = "decodeVectorNetworkBlob")]
pub fn decode_vector_network_blob(
    data: String,
    style_override_table: String,
) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let style_override_table = crate::js::from_json(&style_override_table)?;
        let out = port::decode_vector_network_blob(data, style_override_table)?;
        crate::js::to_json(&out)
    })
}

/// `resolveVectorNetwork`.
#[napi(js_name = "resolveVectorNetwork")]
pub fn resolve_vector_network(nc: String, blobs: String) -> napi::Result<String> {
    run(move || {
        let nc = crate::js::from_json(&nc)?;
        let blobs = crate::js::from_json(&blobs)?;
        let out = port::resolve_vector_network(nc, blobs)?;
        crate::js::to_json(&out)
    })
}

/// `buildStyleOverrideTable`.
#[napi(js_name = "buildStyleOverrideTable")]
pub fn build_style_override_table(network: String) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let out = port::build_style_override_table(network)?;
        crate::js::to_json(&out)
    })
}

/// `encodeVectorNetworkBlob`.
#[napi(js_name = "encodeVectorNetworkBlob")]
pub fn encode_vector_network_blob(
    network: String,
    style_to_id: String,
    region_style_ids: String,
) -> napi::Result<String> {
    run(move || {
        let network = crate::js::from_json(&network)?;
        let style_to_id = crate::js::from_json(&style_to_id)?;
        let region_style_ids = crate::js::from_json(&region_style_ids)?;
        let out = port::encode_vector_network_blob(network, style_to_id, region_style_ids)?;
        crate::js::to_json(&out)
    })
}

/// `textPathStartSegment`.
#[napi(js_name = "textPathStartSegment")]
pub fn text_path_start_segment(blob: String) -> napi::Result<f64> {
    run(move || {
        let blob = crate::js::from_json(&blob)?;
        let out = port::text_path_start_segment(blob)?;
        Ok(out)
    })
}

/// `resolveStyleOverrideFills`.
#[napi(js_name = "resolveStyleOverrideFills")]
pub fn resolve_style_override_fills(style_override_table: String) -> napi::Result<String> {
    run(move || {
        let style_override_table = crate::js::from_json(&style_override_table)?;
        let out = port::resolve_style_override_fills(style_override_table)?;
        crate::js::to_json(&out)
    })
}

/// `resolveVectorStyleOverrideFills`.
#[napi(js_name = "resolveVectorStyleOverrideFills")]
pub fn resolve_vector_style_override_fills(source: String) -> napi::Result<String> {
    run(move || {
        let source = crate::js::from_json(&source)?;
        let out = port::resolve_vector_style_override_fills(source)?;
        crate::js::to_json(&out)
    })
}

/// `resolveGeometryPaths`.
#[napi(js_name = "resolveGeometryPaths")]
pub fn resolve_geometry_paths(
    paths: String,
    blobs: String,
    fills_by_style_id: String,
) -> napi::Result<String> {
    run(move || {
        let paths = crate::js::from_json(&paths)?;
        let blobs = crate::js::from_json(&blobs)?;
        let fills_by_style_id = crate::js::from_json(&fills_by_style_id)?;
        let out = port::resolve_geometry_paths(paths, blobs, fills_by_style_id)?;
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

/// `toKiwiWindingRule` over the binary wire.
#[napi(js_name = "toKiwiWindingRuleWire")]
pub fn to_kiwi_winding_rule_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let rule: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::to_kiwi_winding_rule(rule)?;
        w.string16(out);
        Ok(())
    })
}

/// `fromKiwiWindingRule` over the binary wire.
#[napi(js_name = "fromKiwiWindingRuleWire")]
pub fn from_kiwi_winding_rule_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let rule: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::from_kiwi_winding_rule(rule)?;
        w.string16(out);
        Ok(())
    })
}

static S_ALIGN_GEOMETRY_WINDING_RULES_0: wire::Schema = wire::Schema::Dyn;
static S_ALIGN_GEOMETRY_WINDING_RULES_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("windingRule", wire::Schema::Str16),
        ("commandsBlob", wire::Schema::Dyn),
        (
            "fills",
            wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
                ("type", wire::Schema::Dyn),
                ("color", wire::Schema::Dyn),
                ("opacity", wire::Schema::Num),
                ("visible", wire::Schema::Bool),
                ("blendMode", wire::Schema::Dyn),
                (
                    "gradientStops",
                    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
                ),
                ("gradientTransform", wire::Schema::Dyn),
                ("meshColumns", wire::Schema::OptJs(&wire::Schema::Num)),
                ("meshRows", wire::Schema::OptJs(&wire::Schema::Num)),
                (
                    "meshPoints",
                    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
                ),
                ("imageHash", wire::Schema::OptJs(&wire::Schema::Str16)),
                ("imageScaleMode", wire::Schema::Dyn),
                ("imageTransform", wire::Schema::Dyn),
                ("imageRotation", wire::Schema::OptJs(&wire::Schema::Num)),
                ("filters", wire::Schema::Dyn),
                ("sourceNodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
                ("scale", wire::Schema::OptJs(&wire::Schema::Num)),
                ("spacing", wire::Schema::OptJs(&wire::Schema::Num)),
                ("patternSpacing", wire::Schema::Dyn),
                ("patternTileType", wire::Schema::Dyn),
                ("verticalAlignment", wire::Schema::Dyn),
                ("horizontalAlignment", wire::Schema::Dyn),
                ("noiseType", wire::Schema::Dyn),
                ("density", wire::Schema::OptJs(&wire::Schema::Num)),
                ("noiseSize", wire::Schema::Dyn),
                ("customEffectId", wire::Schema::OptJs(&wire::Schema::Str16)),
            ]))),
        ),
        ("fillStyleId", wire::Schema::OptJs(&wire::Schema::Str16)),
    ]));

/// `alignGeometryWindingRules` over the binary wire.
#[napi(js_name = "alignGeometryWindingRulesWire")]
pub fn align_geometry_winding_rules_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let geometry: serde_json::Value = wire::read_value(r, &S_ALIGN_GEOMETRY_WINDING_RULES_0)?;
        let vector_network: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::align_geometry_winding_rules(geometry, vector_network)?;
        wire::write_value(w, out, &S_ALIGN_GEOMETRY_WINDING_RULES_OUT)?;
        Ok(())
    })
}

static S_DECODE_VECTOR_NETWORK_BLOB_0: wire::Schema = wire::Schema::Dyn;
static S_DECODE_VECTOR_NETWORK_BLOB_OUT: wire::Schema = wire::Schema::Obj(&[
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

/// `decodeVectorNetworkBlob` over the binary wire.
#[napi(js_name = "decodeVectorNetworkBlobWire")]
pub fn decode_vector_network_blob_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_DECODE_VECTOR_NETWORK_BLOB_0)?;
        let style_override_table: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::decode_vector_network_blob(data, style_override_table)?;
        wire::write_value(w, out, &S_DECODE_VECTOR_NETWORK_BLOB_OUT)?;
        Ok(())
    })
}

static S_RESOLVE_VECTOR_NETWORK_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_VECTOR_NETWORK_1: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_VECTOR_NETWORK_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "vertices",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            ("handleMirroring", wire::Schema::Dyn),
        ])),
    ),
    (
        "segments",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("start", wire::Schema::Num),
            ("end", wire::Schema::Num),
            ("tangentStart", wire::Schema::Dyn),
            ("tangentEnd", wire::Schema::Dyn),
        ])),
    ),
    (
        "regions",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("windingRule", wire::Schema::Dyn),
            ("loops", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
]));

/// `resolveVectorNetwork` over the binary wire.
#[napi(js_name = "resolveVectorNetworkWire")]
pub fn resolve_vector_network_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let nc: serde_json::Value = wire::read_value(r, &S_RESOLVE_VECTOR_NETWORK_0)?;
        let blobs: serde_json::Value = wire::read_value(r, &S_RESOLVE_VECTOR_NETWORK_1)?;
        let out = &port::resolve_vector_network(nc, blobs)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_RESOLVE_VECTOR_NETWORK_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_BUILD_STYLE_OVERRIDE_TABLE_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_STYLE_OVERRIDE_TABLE_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "table",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("styleID", wire::Schema::Num),
            ("handleMirroring", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeCap", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeJoin", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("cornerRadius", wire::Schema::OptJs(&wire::Schema::Num)),
            (
                "fillPaints",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
                    ("type", wire::Schema::Dyn),
                    ("color", wire::Schema::Dyn),
                    ("opacity", wire::Schema::Dyn),
                    ("visible", wire::Schema::Dyn),
                    ("blendMode", wire::Schema::Dyn),
                    ("stops", wire::Schema::Dyn),
                    ("transform", wire::Schema::Dyn),
                    ("image", wire::Schema::Dyn),
                    ("imageThumbnail", wire::Schema::Dyn),
                    ("animatedImage", wire::Schema::Dyn),
                    ("imageScaleMode", wire::Schema::Dyn),
                    ("rotation", wire::Schema::Dyn),
                    ("paintFilter", wire::Schema::Dyn),
                    ("sourceNodeId", wire::Schema::Dyn),
                    ("scale", wire::Schema::Dyn),
                    ("spacing", wire::Schema::Dyn),
                    ("patternSpacing", wire::Schema::Dyn),
                    ("patternTileType", wire::Schema::Dyn),
                    ("verticalAlignment", wire::Schema::Dyn),
                    ("horizontalAlignment", wire::Schema::Dyn),
                    ("id", wire::Schema::Dyn),
                    ("altText", wire::Schema::Dyn),
                    ("noiseType", wire::Schema::Dyn),
                    ("density", wire::Schema::Dyn),
                    ("noiseSize", wire::Schema::Dyn),
                    ("customEffectId", wire::Schema::Dyn),
                    ("colorVar", wire::Schema::Dyn),
                ]))),
            ),
        ])),
    ),
    ("styleToId", wire::Schema::Dyn),
]);

/// `buildStyleOverrideTable` over the binary wire.
#[napi(js_name = "buildStyleOverrideTableWire")]
pub fn build_style_override_table_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_BUILD_STYLE_OVERRIDE_TABLE_0)?;
        let out = &port::build_style_override_table(network)?;
        wire::write_value(w, out, &S_BUILD_STYLE_OVERRIDE_TABLE_OUT)?;
        Ok(())
    })
}

static S_ENCODE_VECTOR_NETWORK_BLOB_0: wire::Schema = wire::Schema::Dyn;
static S_ENCODE_VECTOR_NETWORK_BLOB_OUT: wire::Schema = wire::Schema::Dyn;

/// `encodeVectorNetworkBlob` over the binary wire.
#[napi(js_name = "encodeVectorNetworkBlobWire")]
pub fn encode_vector_network_blob_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let network: serde_json::Value = wire::read_value(r, &S_ENCODE_VECTOR_NETWORK_BLOB_0)?;
        let style_to_id: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let region_style_ids: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::encode_vector_network_blob(network, style_to_id, region_style_ids)?;
        wire::write_value(w, out, &S_ENCODE_VECTOR_NETWORK_BLOB_OUT)?;
        Ok(())
    })
}

static S_TEXT_PATH_START_SEGMENT_0: wire::Schema = wire::Schema::Dyn;

/// `textPathStartSegment` over the binary wire.
#[napi(js_name = "textPathStartSegmentWire")]
pub fn text_path_start_segment_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let blob: serde_json::Value = wire::read_value(r, &S_TEXT_PATH_START_SEGMENT_0)?;
        let out = &port::text_path_start_segment(blob)?;
        w.f64(*out);
        Ok(())
    })
}

static S_RESOLVE_STYLE_OVERRIDE_FILLS_OUT: wire::Schema = wire::Schema::Dyn;

/// `resolveStyleOverrideFills` over the binary wire.
#[napi(js_name = "resolveStyleOverrideFillsWire")]
pub fn resolve_style_override_fills_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let style_override_table: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::resolve_style_override_fills(style_override_table)?;
        wire::write_value(w, out, &S_RESOLVE_STYLE_OVERRIDE_FILLS_OUT)?;
        Ok(())
    })
}

static S_RESOLVE_VECTOR_STYLE_OVERRIDE_FILLS_0: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_VECTOR_STYLE_OVERRIDE_FILLS_OUT: wire::Schema = wire::Schema::Dyn;

/// `resolveVectorStyleOverrideFills` over the binary wire.
#[napi(js_name = "resolveVectorStyleOverrideFillsWire")]
pub fn resolve_vector_style_override_fills_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let source: serde_json::Value =
            wire::read_value(r, &S_RESOLVE_VECTOR_STYLE_OVERRIDE_FILLS_0)?;
        let out = &port::resolve_vector_style_override_fills(source)?;
        wire::write_value(w, out, &S_RESOLVE_VECTOR_STYLE_OVERRIDE_FILLS_OUT)?;
        Ok(())
    })
}

static S_RESOLVE_GEOMETRY_PATHS_1: wire::Schema = wire::Schema::Dyn;
static S_RESOLVE_GEOMETRY_PATHS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("windingRule", wire::Schema::Str16),
    ("commandsBlob", wire::Schema::Dyn),
    (
        "fills",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("type", wire::Schema::Dyn),
            ("color", wire::Schema::Dyn),
            ("opacity", wire::Schema::Num),
            ("visible", wire::Schema::Bool),
            ("blendMode", wire::Schema::Dyn),
            (
                "gradientStops",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("gradientTransform", wire::Schema::Dyn),
            ("meshColumns", wire::Schema::OptJs(&wire::Schema::Num)),
            ("meshRows", wire::Schema::OptJs(&wire::Schema::Num)),
            (
                "meshPoints",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("imageHash", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("imageScaleMode", wire::Schema::Dyn),
            ("imageTransform", wire::Schema::Dyn),
            ("imageRotation", wire::Schema::OptJs(&wire::Schema::Num)),
            ("filters", wire::Schema::Dyn),
            ("sourceNodeId", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("scale", wire::Schema::OptJs(&wire::Schema::Num)),
            ("spacing", wire::Schema::OptJs(&wire::Schema::Num)),
            ("patternSpacing", wire::Schema::Dyn),
            ("patternTileType", wire::Schema::Dyn),
            ("verticalAlignment", wire::Schema::Dyn),
            ("horizontalAlignment", wire::Schema::Dyn),
            ("noiseType", wire::Schema::Dyn),
            ("density", wire::Schema::OptJs(&wire::Schema::Num)),
            ("noiseSize", wire::Schema::Dyn),
            ("customEffectId", wire::Schema::OptJs(&wire::Schema::Str16)),
        ]))),
    ),
    ("fillStyleId", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `resolveGeometryPaths` over the binary wire.
#[napi(js_name = "resolveGeometryPathsWire")]
pub fn resolve_geometry_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let paths: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let blobs: serde_json::Value = wire::read_value(r, &S_RESOLVE_GEOMETRY_PATHS_1)?;
        let fills_by_style_id: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::resolve_geometry_paths(paths, blobs, fills_by_style_id)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_RESOLVE_GEOMETRY_PATHS_OUT.inner())?;
        }
        Ok(())
    })
}
