//! JS bindings for `packages/core/src/text/path/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `pathTextIndexAt`.
#[napi(js_name = "pathTextIndexAt")]
pub fn path_text_index_at(
    glyphs: String,
    text_length: f64,
    point: String,
    metrics: String,
) -> napi::Result<String> {
    run(move || {
        let glyphs = crate::js::from_json(&glyphs)?;
        let point = crate::js::from_json(&point)?;
        let metrics = crate::js::from_json(&metrics)?;
        let out = port::path_text_index_at(glyphs, text_length, point, metrics)?;
        crate::js::to_json(&out)
    })
}

/// `pathTextSelectionQuads`.
#[napi(js_name = "pathTextSelectionQuads")]
pub fn path_text_selection_quads(
    glyphs: String,
    text_length: f64,
    from: f64,
    to: f64,
    metrics: String,
) -> napi::Result<String> {
    run(move || {
        let glyphs = crate::js::from_json(&glyphs)?;
        let metrics = crate::js::from_json(&metrics)?;
        let out = port::path_text_selection_quads(glyphs, text_length, from, to, metrics)?;
        crate::js::to_json(&out)
    })
}

/// `pointAtArc`.
#[napi(js_name = "pointAtArc")]
pub fn point_at_arc(path: String, s_in: f64) -> napi::Result<String> {
    run(move || {
        let path = crate::js::from_json(&path)?;
        let out = port::point_at_arc(path, s_in)?;
        crate::js::to_json(&out)
    })
}

/// `nearestArcPoint`.
#[napi(js_name = "nearestArcPoint")]
pub fn nearest_arc_point(path: String, px: f64, py: f64) -> napi::Result<String> {
    run(move || {
        let path = crate::js::from_json(&path)?;
        let out = port::nearest_arc_point(path, px, py)?;
        crate::js::to_json(&out)
    })
}

/// `textPathStartDistance`.
#[napi(js_name = "textPathStartDistance")]
pub fn text_path_start_distance(data: String, path: String) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let path = crate::js::from_json(&path)?;
        let out = port::text_path_start_distance(data, path)?;
        crate::js::to_json(&out)
    })
}

/// `textPathStartArc`.
#[napi(js_name = "textPathStartArc")]
pub fn text_path_start_arc(data: String, path: String) -> napi::Result<f64> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let path = crate::js::from_json(&path)?;
        let out = port::text_path_start_arc(data, path)?;
        Ok(out)
    })
}

/// `fitTextPathBoxToGlyphs`.
#[napi(js_name = "fitTextPathBoxToGlyphs")]
pub fn fit_text_path_box_to_glyphs(
    data: String,
    box0: String,
    glyphs: String,
) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let box0 = crate::js::from_json(&box0)?;
        let glyphs = crate::js::from_json(&glyphs)?;
        let out = port::fit_text_path_box_to_glyphs(data, box0, glyphs)?;
        crate::js::to_json(&out)
    })
}

/// `calibratePathTextLayout`.
#[napi(js_name = "calibratePathTextLayout")]
pub fn calibrate_path_text_layout(
    glyphs: String,
    data: String,
    r#box: String,
) -> napi::Result<String> {
    run(move || {
        let glyphs = crate::js::from_json(&glyphs)?;
        let data = crate::js::from_json(&data)?;
        let r#box = crate::js::from_json(&r#box)?;
        let out = port::calibrate_path_text_layout(glyphs, data, r#box)?;
        crate::js::to_json(&out)
    })
}

/// `layoutPathTextFromAdvances`.
#[napi(js_name = "layoutPathTextFromAdvances")]
pub fn layout_path_text_from_advances(
    data: String,
    r#box: String,
    anchor: f64,
    offset: f64,
    glyph_sources: String,
) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let r#box = crate::js::from_json(&r#box)?;
        let glyph_sources = crate::js::from_json(&glyph_sources)?;
        let out = port::layout_path_text_from_advances(data, r#box, anchor, offset, glyph_sources)?;
        crate::js::to_json(&out)
    })
}

/// `reflowPathTextGlyphs`.
#[napi(js_name = "reflowPathTextGlyphs")]
pub fn reflow_path_text_glyphs(
    glyphs: String,
    data: String,
    layout: String,
    r#box: String,
) -> napi::Result<String> {
    run(move || {
        let glyphs = crate::js::from_json(&glyphs)?;
        let data = crate::js::from_json(&data)?;
        let layout = crate::js::from_json(&layout)?;
        let r#box = crate::js::from_json(&r#box)?;
        let out = port::reflow_path_text_glyphs(glyphs, data, layout, r#box)?;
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

static S_PATH_TEXT_INDEX_AT_0: wire::Schema = wire::Schema::Dyn;
static S_PATH_TEXT_INDEX_AT_2: wire::Schema = wire::Schema::Dyn;
static S_PATH_TEXT_INDEX_AT_3: wire::Schema = wire::Schema::Dyn;
static S_PATH_TEXT_INDEX_AT_OUT: wire::Schema = wire::Schema::Num;

/// `pathTextIndexAt` over the binary wire.
#[napi(js_name = "pathTextIndexAtWire")]
pub fn path_text_index_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let glyphs: serde_json::Value = wire::read_value(r, &S_PATH_TEXT_INDEX_AT_0)?;
        let text_length: f64 = r.f64()?;
        let point: serde_json::Value = wire::read_value(r, &S_PATH_TEXT_INDEX_AT_2)?;
        let metrics: serde_json::Value = wire::read_value(r, &S_PATH_TEXT_INDEX_AT_3)?;
        let out = &port::path_text_index_at(glyphs, text_length, point, metrics)?;
        wire::write_value(w, out, &S_PATH_TEXT_INDEX_AT_OUT)?;
        Ok(())
    })
}

static S_PATH_TEXT_SELECTION_QUADS_0: wire::Schema = wire::Schema::Dyn;
static S_PATH_TEXT_SELECTION_QUADS_4: wire::Schema = wire::Schema::Dyn;
static S_PATH_TEXT_SELECTION_QUADS_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::List(&wire::Schema::Obj(&[
        ("x", wire::Schema::Num),
        ("y", wire::Schema::Num),
    ])));

/// `pathTextSelectionQuads` over the binary wire.
#[napi(js_name = "pathTextSelectionQuadsWire")]
pub fn path_text_selection_quads_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let glyphs: serde_json::Value = wire::read_value(r, &S_PATH_TEXT_SELECTION_QUADS_0)?;
        let text_length: f64 = r.f64()?;
        let from: f64 = r.f64()?;
        let to: f64 = r.f64()?;
        let metrics: serde_json::Value = wire::read_value(r, &S_PATH_TEXT_SELECTION_QUADS_4)?;
        let out = &port::path_text_selection_quads(glyphs, text_length, from, to, metrics)?;
        wire::write_value(w, out, &S_PATH_TEXT_SELECTION_QUADS_OUT)?;
        Ok(())
    })
}

static S_POINT_AT_ARC_0: wire::Schema = wire::Schema::Dyn;
static S_POINT_AT_ARC_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("tx", wire::Schema::Num),
    ("ty", wire::Schema::Num),
    ("s", wire::Schema::Num),
]);

/// `pointAtArc` over the binary wire.
#[napi(js_name = "pointAtArcWire")]
pub fn point_at_arc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: serde_json::Value = wire::read_value(r, &S_POINT_AT_ARC_0)?;
        let s_in: f64 = r.f64()?;
        let out = &port::point_at_arc(path, s_in)?;
        wire::write_value(w, out, &S_POINT_AT_ARC_OUT)?;
        Ok(())
    })
}

static S_NEAREST_ARC_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_NEAREST_ARC_POINT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("tx", wire::Schema::Num),
    ("ty", wire::Schema::Num),
    ("s", wire::Schema::Num),
]);

/// `nearestArcPoint` over the binary wire.
#[napi(js_name = "nearestArcPointWire")]
pub fn nearest_arc_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let path: serde_json::Value = wire::read_value(r, &S_NEAREST_ARC_POINT_0)?;
        let px: f64 = r.f64()?;
        let py: f64 = r.f64()?;
        let out = &port::nearest_arc_point(path, px, py)?;
        wire::write_value(w, out, &S_NEAREST_ARC_POINT_OUT)?;
        Ok(())
    })
}

static S_TEXT_PATH_START_DISTANCE_0: wire::Schema = wire::Schema::Dyn;
static S_TEXT_PATH_START_DISTANCE_1: wire::Schema = wire::Schema::Dyn;
static S_TEXT_PATH_START_DISTANCE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `textPathStartDistance` over the binary wire.
#[napi(js_name = "textPathStartDistanceWire")]
pub fn text_path_start_distance_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_TEXT_PATH_START_DISTANCE_0)?;
        let path: serde_json::Value = wire::read_value(r, &S_TEXT_PATH_START_DISTANCE_1)?;
        let out = &port::text_path_start_distance(data, path)?;
        wire::write_value(w, out, &S_TEXT_PATH_START_DISTANCE_OUT)?;
        Ok(())
    })
}

static S_TEXT_PATH_START_ARC_0: wire::Schema = wire::Schema::Dyn;
static S_TEXT_PATH_START_ARC_1: wire::Schema = wire::Schema::Dyn;

/// `textPathStartArc` over the binary wire.
#[napi(js_name = "textPathStartArcWire")]
pub fn text_path_start_arc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_TEXT_PATH_START_ARC_0)?;
        let path: serde_json::Value = wire::read_value(r, &S_TEXT_PATH_START_ARC_1)?;
        let out = &port::text_path_start_arc(data, path)?;
        w.f64(*out);
        Ok(())
    })
}

static S_FIT_TEXT_PATH_BOX_TO_GLYPHS_0: wire::Schema = wire::Schema::Dyn;
static S_FIT_TEXT_PATH_BOX_TO_GLYPHS_1: wire::Schema = wire::Schema::Dyn;
static S_FIT_TEXT_PATH_BOX_TO_GLYPHS_2: wire::Schema = wire::Schema::Dyn;
static S_FIT_TEXT_PATH_BOX_TO_GLYPHS_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[
        ("x", wire::Schema::Num),
        ("y", wire::Schema::Num),
        ("width", wire::Schema::Num),
        ("height", wire::Schema::Num),
    ]));

/// `fitTextPathBoxToGlyphs` over the binary wire.
#[napi(js_name = "fitTextPathBoxToGlyphsWire")]
pub fn fit_text_path_box_to_glyphs_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_FIT_TEXT_PATH_BOX_TO_GLYPHS_0)?;
        let box0: serde_json::Value = wire::read_value(r, &S_FIT_TEXT_PATH_BOX_TO_GLYPHS_1)?;
        let glyphs: serde_json::Value = wire::read_value(r, &S_FIT_TEXT_PATH_BOX_TO_GLYPHS_2)?;
        let out = &port::fit_text_path_box_to_glyphs(data, box0, glyphs)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_FIT_TEXT_PATH_BOX_TO_GLYPHS_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_CALIBRATE_PATH_TEXT_LAYOUT_0: wire::Schema = wire::Schema::Dyn;
static S_CALIBRATE_PATH_TEXT_LAYOUT_1: wire::Schema = wire::Schema::Dyn;
static S_CALIBRATE_PATH_TEXT_LAYOUT_2: wire::Schema = wire::Schema::Dyn;
static S_CALIBRATE_PATH_TEXT_LAYOUT_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("anchor", wire::Schema::Num),
    ("deltas", wire::Schema::List(&wire::Schema::Num)),
    ("offsets", wire::Schema::List(&wire::Schema::Num)),
    ("phases", wire::Schema::List(&wire::Schema::Num)),
]));

/// `calibratePathTextLayout` over the binary wire.
#[napi(js_name = "calibratePathTextLayoutWire")]
pub fn calibrate_path_text_layout_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let glyphs: serde_json::Value = wire::read_value(r, &S_CALIBRATE_PATH_TEXT_LAYOUT_0)?;
        let data: serde_json::Value = wire::read_value(r, &S_CALIBRATE_PATH_TEXT_LAYOUT_1)?;
        let r#box: serde_json::Value = wire::read_value(r, &S_CALIBRATE_PATH_TEXT_LAYOUT_2)?;
        let out = &port::calibrate_path_text_layout(glyphs, data, r#box)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_CALIBRATE_PATH_TEXT_LAYOUT_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_LAYOUT_PATH_TEXT_FROM_ADVANCES_0: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_PATH_TEXT_FROM_ADVANCES_1: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_PATH_TEXT_FROM_ADVANCES_4: wire::Schema = wire::Schema::Dyn;
static S_LAYOUT_PATH_TEXT_FROM_ADVANCES_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
        ("firstCharacter", wire::Schema::OptJs(&wire::Schema::Num)),
        ("commandsBlob", wire::Schema::Dyn),
        ("x", wire::Schema::Num),
        ("y", wire::Schema::Num),
        ("fontSize", wire::Schema::Num),
        ("rotation", wire::Schema::OptJs(&wire::Schema::Num)),
        ("advance", wire::Schema::OptJs(&wire::Schema::Num)),
        ("scaleX", wire::Schema::OptJs(&wire::Schema::Num)),
        ("scaleY", wire::Schema::OptJs(&wire::Schema::Num)),
        (
            "emojiCodePoints",
            wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Num)),
        ),
        ("emojiImageSet", wire::Schema::OptJs(&wire::Schema::Str16)),
    ])));

/// `layoutPathTextFromAdvances` over the binary wire.
#[napi(js_name = "layoutPathTextFromAdvancesWire")]
pub fn layout_path_text_from_advances_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_LAYOUT_PATH_TEXT_FROM_ADVANCES_0)?;
        let r#box: serde_json::Value = wire::read_value(r, &S_LAYOUT_PATH_TEXT_FROM_ADVANCES_1)?;
        let anchor: f64 = r.f64()?;
        let offset: f64 = r.f64()?;
        let glyph_sources: serde_json::Value =
            wire::read_value(r, &S_LAYOUT_PATH_TEXT_FROM_ADVANCES_4)?;
        let out =
            &port::layout_path_text_from_advances(data, r#box, anchor, offset, glyph_sources)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_LAYOUT_PATH_TEXT_FROM_ADVANCES_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_REFLOW_PATH_TEXT_GLYPHS_0: wire::Schema = wire::Schema::Dyn;
static S_REFLOW_PATH_TEXT_GLYPHS_1: wire::Schema = wire::Schema::Dyn;
static S_REFLOW_PATH_TEXT_GLYPHS_2: wire::Schema = wire::Schema::Dyn;
static S_REFLOW_PATH_TEXT_GLYPHS_3: wire::Schema = wire::Schema::Dyn;
static S_REFLOW_PATH_TEXT_GLYPHS_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
        ("firstCharacter", wire::Schema::OptJs(&wire::Schema::Num)),
        ("commandsBlob", wire::Schema::Dyn),
        ("x", wire::Schema::Num),
        ("y", wire::Schema::Num),
        ("fontSize", wire::Schema::Num),
        ("rotation", wire::Schema::OptJs(&wire::Schema::Num)),
        ("advance", wire::Schema::OptJs(&wire::Schema::Num)),
        ("scaleX", wire::Schema::OptJs(&wire::Schema::Num)),
        ("scaleY", wire::Schema::OptJs(&wire::Schema::Num)),
        (
            "emojiCodePoints",
            wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Num)),
        ),
        ("emojiImageSet", wire::Schema::OptJs(&wire::Schema::Str16)),
    ])));

/// `reflowPathTextGlyphs` over the binary wire.
#[napi(js_name = "reflowPathTextGlyphsWire")]
pub fn reflow_path_text_glyphs_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let glyphs: serde_json::Value = wire::read_value(r, &S_REFLOW_PATH_TEXT_GLYPHS_0)?;
        let data: serde_json::Value = wire::read_value(r, &S_REFLOW_PATH_TEXT_GLYPHS_1)?;
        let layout: serde_json::Value = wire::read_value(r, &S_REFLOW_PATH_TEXT_GLYPHS_2)?;
        let r#box: serde_json::Value = wire::read_value(r, &S_REFLOW_PATH_TEXT_GLYPHS_3)?;
        let out = &port::reflow_path_text_glyphs(glyphs, data, layout, r#box)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_REFLOW_PATH_TEXT_GLYPHS_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}
