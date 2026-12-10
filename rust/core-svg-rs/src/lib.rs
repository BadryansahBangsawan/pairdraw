//! JS bindings for `packages/core/src/io/formats/svg/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `solidFillOpacity`.
#[napi(js_name = "solidFillOpacity")]
pub fn solid_fill_opacity(
    fill: String,
    color_space: String,
    separate: Option<bool>,
) -> napi::Result<String> {
    run(move || {
        let fill = crate::js::from_json(&fill)?;
        let out = port::solid_fill_opacity(fill, color_space, separate)?;
        crate::js::to_json(&out)
    })
}

/// `noiseDensityTable`.
#[napi(js_name = "noiseDensityTable")]
pub fn noise_density_table(density: f64, mirrored: Option<bool>) -> napi::Result<String> {
    run(move || {
        let out = port::noise_density_table(density, mirrored)?;
        Ok(out)
    })
}

/// `parseSVGViewBox`.
#[napi(js_name = "parseSVGViewBox")]
pub fn parse_svg_view_box(svg: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_svg_view_box(svg)?;
        crate::js::to_json(&out)
    })
}

/// `parseSVGSize`.
#[napi(js_name = "parseSVGSize")]
pub fn parse_svg_size(svg: String, fallback: String) -> napi::Result<String> {
    run(move || {
        let fallback = crate::js::from_json(&fallback)?;
        let out = port::parse_svg_size(svg, fallback)?;
        crate::js::to_json(&out)
    })
}

/// `svgRootId`.
#[napi(js_name = "svgRootId")]
pub fn svg_root_id(svg: String) -> napi::Result<String> {
    run(move || {
        let out = port::svg_root_id(svg)?;
        crate::js::to_json(&out)
    })
}

/// `isSVGMarkup`.
#[napi(js_name = "isSVGMarkup")]
pub fn is_svg_markup(text: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_svg_markup(text)?;
        Ok(out)
    })
}

/// `renderSVGNode`.
#[napi(js_name = "renderSVGNode")]
pub fn render_svg_node(node: String, indent: Option<f64>) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::render_svg_node(node, indent)?;
        crate::js::to_json(&out)
    })
}

/// `round`.
#[napi(js_name = "round")]
pub fn round(n: f64, decimals: Option<f64>) -> napi::Result<f64> {
    run(move || {
        let out = port::round(n, decimals)?;
        Ok(out)
    })
}

/// `geometryBlobToSVGPath`.
#[napi(js_name = "geometryBlobToSVGPath")]
pub fn geometry_blob_to_svg_path(blob: String, decimals: Option<f64>) -> napi::Result<String> {
    run(move || {
        let blob = crate::js::from_json(&blob)?;
        let out = port::geometry_blob_to_svg_path(blob, decimals)?;
        Ok(out)
    })
}

/// `formatColor`.
#[napi(js_name = "formatColor")]
pub fn format_color(
    color: String,
    opacity: String,
    color_space: Option<String>,
    document_space: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let opacity = crate::js::from_json(&opacity)?;
        let out = port::format_color(color, opacity, color_space, document_space)?;
        Ok(out)
    })
}

/// `formatSolidColor`.
#[napi(js_name = "formatSolidColor")]
pub fn format_solid_color(
    color: String,
    opacity: f64,
    color_space: String,
    document_space: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let color = crate::js::from_json(&color)?;
        let out = port::format_solid_color(color, opacity, color_space, document_space)?;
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

static S_SOLID_FILL_OPACITY_0: wire::Schema = wire::Schema::Dyn;
static S_SOLID_FILL_OPACITY_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Num);

/// `solidFillOpacity` over the binary wire.
#[napi(js_name = "solidFillOpacityWire")]
pub fn solid_fill_opacity_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let fill: serde_json::Value = wire::read_value(r, &S_SOLID_FILL_OPACITY_0)?;
        let color_space: String = r.string16()?;
        let separate: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::solid_fill_opacity(fill, color_space, separate)?;
        wire::write_value(w, out, &S_SOLID_FILL_OPACITY_OUT)?;
        Ok(())
    })
}

/// `noiseDensityTable` over the binary wire.
#[napi(js_name = "noiseDensityTableWire")]
pub fn noise_density_table_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let density: f64 = r.f64()?;
        let mirrored: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::noise_density_table(density, mirrored)?;
        w.string16(out);
        Ok(())
    })
}

static S_PARSE_SVG_VIEW_BOX_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]));

/// `parseSVGViewBox` over the binary wire.
#[napi(js_name = "parseSVGViewBoxWire")]
pub fn parse_svg_view_box_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let svg: String = r.string16()?;
        let out = &port::parse_svg_view_box(svg)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_SVG_VIEW_BOX_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_SVG_SIZE_1: wire::Schema = wire::Schema::Dyn;
static S_PARSE_SVG_SIZE_OUT: wire::Schema =
    wire::Schema::Obj(&[("width", wire::Schema::Num), ("height", wire::Schema::Num)]);

/// `parseSVGSize` over the binary wire.
#[napi(js_name = "parseSVGSizeWire")]
pub fn parse_svg_size_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let svg: String = r.string16()?;
        let fallback: serde_json::Value = wire::read_value(r, &S_PARSE_SVG_SIZE_1)?;
        let out = &port::parse_svg_size(svg, fallback)?;
        wire::write_value(w, out, &S_PARSE_SVG_SIZE_OUT)?;
        Ok(())
    })
}

static S_SVG_ROOT_ID_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Str16);

/// `svgRootId` over the binary wire.
#[napi(js_name = "svgRootIdWire")]
pub fn svg_root_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let svg: String = r.string16()?;
        let out = &port::svg_root_id(svg)?;
        wire::write_value(w, out, &S_SVG_ROOT_ID_OUT)?;
        Ok(())
    })
}

/// `isSVGMarkup` over the binary wire.
#[napi(js_name = "isSVGMarkupWire")]
pub fn is_svg_markup_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::is_svg_markup(text)?;
        w.bool(*out);
        Ok(())
    })
}

static S_RENDER_SVG_NODE_0: wire::Schema = wire::Schema::Dyn;
static S_RENDER_SVG_NODE_OUT: wire::Schema = wire::Schema::Str16;

/// `renderSVGNode` over the binary wire.
#[napi(js_name = "renderSVGNodeWire")]
pub fn render_svg_node_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: serde_json::Value = wire::read_value(r, &S_RENDER_SVG_NODE_0)?;
        let indent: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::render_svg_node(node, indent)?;
        wire::write_value(w, out, &S_RENDER_SVG_NODE_OUT)?;
        Ok(())
    })
}

/// `round` over the binary wire.
#[napi(js_name = "roundWire")]
pub fn round_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let n: f64 = r.f64()?;
        let decimals: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::round(n, decimals)?;
        w.f64(*out);
        Ok(())
    })
}

static S_GEOMETRY_BLOB_TO_SVG_PATH_0: wire::Schema = wire::Schema::Dyn;

/// `geometryBlobToSVGPath` over the binary wire.
#[napi(js_name = "geometryBlobToSVGPathWire")]
pub fn geometry_blob_to_svg_path_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let blob: serde_json::Value = wire::read_value(r, &S_GEOMETRY_BLOB_TO_SVG_PATH_0)?;
        let decimals: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::geometry_blob_to_svg_path(blob, decimals)?;
        w.string16(out);
        Ok(())
    })
}

static S_FORMAT_COLOR_0: wire::Schema = wire::Schema::Dyn;
static S_FORMAT_COLOR_1: wire::Schema = wire::Schema::Dyn;

/// `formatColor` over the binary wire.
#[napi(js_name = "formatColorWire")]
pub fn format_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_FORMAT_COLOR_0)?;
        let opacity: serde_json::Value = wire::read_value(r, &S_FORMAT_COLOR_1)?;
        let color_space: Option<String> = r.opt_js(|r| r.string16())?;
        let document_space: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::format_color(color, opacity, color_space, document_space)?;
        w.string16(out);
        Ok(())
    })
}

static S_FORMAT_SOLID_COLOR_0: wire::Schema = wire::Schema::Dyn;

/// `formatSolidColor` over the binary wire.
#[napi(js_name = "formatSolidColorWire")]
pub fn format_solid_color_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let color: serde_json::Value = wire::read_value(r, &S_FORMAT_SOLID_COLOR_0)?;
        let opacity: f64 = r.f64()?;
        let color_space: String = r.string16()?;
        let document_space: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::format_solid_color(color, opacity, color_space, document_space)?;
        w.string16(out);
        Ok(())
    })
}
