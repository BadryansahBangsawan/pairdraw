//! JS bindings for `packages/core/src/icons/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `createPathStroke`.
#[napi(js_name = "createPathStroke")]
pub fn create_path_stroke(
    color: String,
    weight: f64,
    stroke_cap: String,
    stroke_join: String,
) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::create_path_stroke(color, weight, stroke_cap, stroke_join)?;
        crate::js::to_json(&out)
    })
}

/// `parseIconName`.
#[napi(js_name = "parseIconName")]
pub fn parse_icon_name(name: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_icon_name(name)?;
        crate::js::to_json(&out)
    })
}

/// `extractPathsFromElements`.
#[napi(js_name = "extractPathsFromElements")]
pub fn extract_paths_from_elements(elements: String, root_props: String) -> napi::Result<String> {
    run(move || {
        let elements = crate::js::from_json(&elements)?;
        let root_props = crate::js::from_json(&root_props)?;
        let out = port::extract_paths_from_elements(elements, root_props)?;
        crate::js::to_json(&out)
    })
}

/// `extractSVGContent`.
#[napi(js_name = "extractSVGContent")]
pub fn extract_svg_content(svg_body: String) -> napi::Result<String> {
    run(move || {
        let out = port::extract_svg_content(svg_body)?;
        crate::js::to_json(&out)
    })
}

/// `isSVGPathShown`.
#[napi(js_name = "isSVGPathShown")]
pub fn is_svg_path_shown(path: String) -> napi::Result<bool> {
    run(move || {
        let path = crate::js::from_json(&path)?;
        let out = port::is_svg_path_shown(path)?;
        Ok(out)
    })
}

/// `extractPaths`.
#[napi(js_name = "extractPaths")]
pub fn extract_paths(svg_body: String) -> napi::Result<String> {
    run(move || {
        let out = port::extract_paths(svg_body)?;
        crate::js::to_json(&out)
    })
}

/// `scalePathInfos`.
#[napi(js_name = "scalePathInfos")]
pub fn scale_path_infos(
    path_infos: String,
    scale_x: f64,
    scale_y: f64,
    offset_x: Option<f64>,
    offset_y: Option<f64>,
) -> napi::Result<String> {
    run(move || {
        let path_infos = crate::js::from_json(&path_infos)?;
        let out = port::scale_path_infos(path_infos, scale_x, scale_y, offset_x, offset_y)?;
        crate::js::to_json(&out)
    })
}

/// `buildIconData`.
#[napi(js_name = "buildIconData")]
pub fn build_icon_data(
    icon: String,
    prefix: String,
    icon_name: String,
    size: f64,
) -> napi::Result<String> {
    run(move || {
        let icon = crate::js::from_json(&icon)?;
        let out = port::build_icon_data(icon, prefix, icon_name, size)?;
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

static S_CREATE_PATH_STROKE_0: wire::Schema = wire::Schema::Dyn;
static S_CREATE_PATH_STROKE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("weight", wire::Schema::Num),
    ("align", wire::Schema::Str16),
    ("cap", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("join", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "dashPattern",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Num)),
    ),
]);

/// `createPathStroke` over the binary wire.
#[napi(js_name = "createPathStrokeWire")]
pub fn create_path_stroke_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_CREATE_PATH_STROKE_0)?;
        let weight: f64 = r.f64()?;
        let stroke_cap: String = r.string16()?;
        let stroke_join: String = r.string16()?;
        let out = &port::create_path_stroke(color, weight, stroke_cap, stroke_join)?;
        wire::write_value(w, out, &S_CREATE_PATH_STROKE_OUT)?;
        Ok(())
    })
}

static S_PARSE_ICON_NAME_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("prefix", wire::Schema::Str16),
    ("iconName", wire::Schema::Str16),
]));

/// `parseIconName` over the binary wire.
#[napi(js_name = "parseIconNameWire")]
pub fn parse_icon_name_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let out = &port::parse_icon_name(name)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_ICON_NAME_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_EXTRACT_PATHS_FROM_ELEMENTS_0: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_PATHS_FROM_ELEMENTS_1: wire::Schema = wire::Schema::Dyn;
static S_EXTRACT_PATHS_FROM_ELEMENTS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("d", wire::Schema::Str16),
    ("fill", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("stroke", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("strokeWidth", wire::Schema::Num),
    ("strokeCap", wire::Schema::Str16),
    ("strokeJoin", wire::Schema::Str16),
    ("fillRule", wire::Schema::Str16),
    ("fillOpacity", wire::Schema::Num),
    ("strokeOpacity", wire::Schema::Num),
    (
        "clipPaths",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("paths", wire::Schema::List(&wire::Schema::Dyn)),
            ("units", wire::Schema::Str16),
            ("visible", wire::Schema::Bool),
        ]))),
    ),
    ("transform", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "elements",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("key", wire::Schema::Num),
            ("kind", wire::Schema::Str16),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("opacity", wire::Schema::Num),
            ("visible", wire::Schema::Bool),
            ("clip", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
]));

/// `extractPathsFromElements` over the binary wire.
#[napi(js_name = "extractPathsFromElementsWire")]
pub fn extract_paths_from_elements_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let elements: serde_json::Value = wire::read_value(r, &S_EXTRACT_PATHS_FROM_ELEMENTS_0)?;
        let root_props: serde_json::Value = wire::read_value(r, &S_EXTRACT_PATHS_FROM_ELEMENTS_1)?;
        let out = &port::extract_paths_from_elements(elements, root_props)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTRACT_PATHS_FROM_ELEMENTS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_EXTRACT_SVG_CONTENT_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "paths",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("d", wire::Schema::Str16),
            ("fill", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("stroke", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("strokeWidth", wire::Schema::Num),
            ("strokeCap", wire::Schema::Str16),
            ("strokeJoin", wire::Schema::Str16),
            ("fillRule", wire::Schema::Str16),
            ("fillOpacity", wire::Schema::Num),
            ("strokeOpacity", wire::Schema::Num),
            (
                "clipPaths",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("transform", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("elements", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    (
        "texts",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("pieces", wire::Schema::List(&wire::Schema::Dyn)),
            ("transform", wire::Schema::OptJs(&wire::Schema::Str16)),
            (
                "clipPaths",
                wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn)),
            ),
            ("elements", wire::Schema::List(&wire::Schema::Dyn)),
            ("pathIndex", wire::Schema::Num),
        ])),
    ),
]);

/// `extractSVGContent` over the binary wire.
#[napi(js_name = "extractSVGContentWire")]
pub fn extract_svg_content_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let svg_body: String = r.string16()?;
        let out = &port::extract_svg_content(svg_body)?;
        wire::write_value(w, out, &S_EXTRACT_SVG_CONTENT_OUT)?;
        Ok(())
    })
}

static S_IS_SVG_PATH_SHOWN_0: wire::Schema = wire::Schema::Dyn;

/// `isSVGPathShown` over the binary wire.
#[napi(js_name = "isSVGPathShownWire")]
pub fn is_svg_path_shown_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: serde_json::Value = wire::read_value(r, &S_IS_SVG_PATH_SHOWN_0)?;
        let out = &port::is_svg_path_shown(path)?;
        w.bool(*out);
        Ok(())
    })
}

static S_EXTRACT_PATHS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("d", wire::Schema::Str16),
    ("fill", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("stroke", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("strokeWidth", wire::Schema::Num),
    ("strokeCap", wire::Schema::Str16),
    ("strokeJoin", wire::Schema::Str16),
    ("fillRule", wire::Schema::Str16),
    ("fillOpacity", wire::Schema::Num),
    ("strokeOpacity", wire::Schema::Num),
    (
        "clipPaths",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("paths", wire::Schema::List(&wire::Schema::Dyn)),
            ("units", wire::Schema::Str16),
            ("visible", wire::Schema::Bool),
        ]))),
    ),
    ("transform", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "elements",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("key", wire::Schema::Num),
            ("kind", wire::Schema::Str16),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("opacity", wire::Schema::Num),
            ("visible", wire::Schema::Bool),
            ("clip", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
]));

/// `extractPaths` over the binary wire.
#[napi(js_name = "extractPathsWire")]
pub fn extract_paths_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let svg_body: String = r.string16()?;
        let out = &port::extract_paths(svg_body)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTRACT_PATHS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_SCALE_PATH_INFOS_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("d", wire::Schema::Str16),
    ("fill", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("stroke", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("strokeWidth", wire::Schema::Num),
    ("strokeCap", wire::Schema::Str16),
    ("strokeJoin", wire::Schema::Str16),
    ("fillRule", wire::Schema::Str16),
    ("fillOpacity", wire::Schema::Num),
    ("strokeOpacity", wire::Schema::Num),
    (
        "clipPaths",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("paths", wire::Schema::List(&wire::Schema::Dyn)),
            ("units", wire::Schema::Str16),
            ("visible", wire::Schema::Bool),
        ]))),
    ),
    ("transform", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "elements",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("key", wire::Schema::Num),
            ("kind", wire::Schema::Str16),
            ("name", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("opacity", wire::Schema::Num),
            ("visible", wire::Schema::Bool),
            ("clip", wire::Schema::OptJs(&wire::Schema::Num)),
        ])),
    ),
]));
static S_SCALE_PATH_INFOS_OUT: wire::Schema = wire::Schema::Dyn;

/// `scalePathInfos` over the binary wire.
#[napi(js_name = "scalePathInfosWire")]
pub fn scale_path_infos_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path_infos: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_SCALE_PATH_INFOS_0.inner()))?;
        let scale_x: f64 = r.f64()?;
        let scale_y: f64 = r.f64()?;
        let offset_x: Option<f64> = r.opt_js(|r| r.f64())?;
        let offset_y: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::scale_path_infos(
            serde_json::Value::Array(path_infos),
            scale_x,
            scale_y,
            offset_x,
            offset_y,
        )?;
        wire::write_value(w, out, &S_SCALE_PATH_INFOS_OUT)?;
        Ok(())
    })
}
