//! JS bindings for `packages/core/src/geometry/`: generated from the signatures in `port.rs` by rust-anything.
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

/// `panelNumber`.
#[napi(js_name = "panelNumber")]
pub fn panel_number(value: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::panel_number(value)?;
        Ok(out)
    })
}

/// `figmaRotation`.
#[napi(js_name = "figmaRotation")]
pub fn figma_rotation(matrix: Vec<f64>) -> napi::Result<f64> {
    run(move || {
        let out = port::figma_rotation(matrix)?;
        Ok(out)
    })
}

/// `hitTestGradientHandles`.
#[napi(js_name = "hitTestGradientHandles")]
pub fn hit_test_gradient_handles(layout: String, screen: String) -> napi::Result<String> {
    run(move || {
        let layout = crate::js::from_json(&layout)?;
        let screen = crate::js::from_json(&screen)?;
        let out = port::hit_test_gradient_handles(layout, screen)?;
        crate::js::to_json(&out)
    })
}

/// `imageTransformFromLocalMatrix`.
#[napi(js_name = "imageTransformFromLocalMatrix")]
pub fn image_transform_from_local_matrix(
    local: Vec<f64>,
    width: f64,
    height: f64,
    image_width: f64,
    image_height: f64,
) -> napi::Result<String> {
    run(move || {
        let out = port::image_transform_from_local_matrix(
            local,
            width,
            height,
            image_width,
            image_height,
        )?;
        crate::js::to_json(&out)
    })
}

/// `imageCropQuad`.
#[napi(js_name = "imageCropQuad")]
pub fn image_crop_quad(t: String, width: f64, height: f64) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let out = port::image_crop_quad(t, width, height)?;
        crate::js::to_json(&out)
    })
}

/// `coveringImageBounds`.
#[napi(js_name = "coveringImageBounds")]
pub fn covering_image_bounds(t: String, width: f64, height: f64) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let out = port::covering_image_bounds(t, width, height)?;
        crate::js::to_json(&out)
    })
}

/// `croppedImageTransform`.
#[napi(js_name = "croppedImageTransform")]
pub fn cropped_image_transform(
    t: String,
    width: f64,
    height: f64,
    rect: String,
) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let rect = crate::js::from_json(&rect)?;
        let out = port::cropped_image_transform(t, width, height, rect)?;
        crate::js::to_json(&out)
    })
}

/// `pannedImageTransform`.
#[napi(js_name = "pannedImageTransform")]
pub fn panned_image_transform(
    t: String,
    width: f64,
    height: f64,
    delta: String,
) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let delta = crate::js::from_json(&delta)?;
        let out = port::panned_image_transform(t, width, height, delta)?;
        crate::js::to_json(&out)
    })
}

/// `scaledImageTransform`.
#[napi(js_name = "scaledImageTransform")]
pub fn scaled_image_transform(
    t: String,
    width: f64,
    height: f64,
    corner: String,
    pointer: String,
    options: String,
) -> napi::Result<String> {
    run(move || {
        let t = crate::js::from_json(&t)?;
        let corner = crate::js::from_json(&corner)?;
        let pointer = crate::js::from_json(&pointer)?;
        let options = crate::js::from_json(&options)?;
        let out = port::scaled_image_transform(t, width, height, corner, pointer, options)?;
        crate::js::to_json(&out)
    })
}

/// `resizedCropRect`.
#[napi(js_name = "resizedCropRect")]
pub fn resized_crop_rect(
    handle: String,
    width: f64,
    height: f64,
    pointer: String,
    options: String,
) -> napi::Result<String> {
    run(move || {
        let pointer = crate::js::from_json(&pointer)?;
        let options = crate::js::from_json(&options)?;
        let out = port::resized_crop_rect(handle, width, height, pointer, options)?;
        crate::js::to_json(&out)
    })
}

/// `imageCropHandles`.
#[napi(js_name = "imageCropHandles")]
pub fn image_crop_handles(frame: String) -> napi::Result<String> {
    run(move || {
        let frame = crate::js::from_json(&frame)?;
        let out = port::image_crop_handles(frame)?;
        crate::js::to_json(&out)
    })
}

/// `quadContains`.
#[napi(js_name = "quadContains")]
pub fn quad_contains(quad: String, point: String) -> napi::Result<bool> {
    run(move || {
        let quad = crate::js::from_json(&quad)?;
        let point = crate::js::from_json(&point)?;
        let out = port::quad_contains(quad, point)?;
        Ok(out)
    })
}

/// `hitTestImageCrop`.
#[napi(js_name = "hitTestImageCrop")]
pub fn hit_test_image_crop(layout: String, point: String) -> napi::Result<String> {
    run(move || {
        let layout = crate::js::from_json(&layout)?;
        let point = crate::js::from_json(&point)?;
        let out = port::hit_test_image_crop(layout, point)?;
        crate::js::to_json(&out)
    })
}

/// `imageCropHitDirection`.
#[napi(js_name = "imageCropHitDirection")]
pub fn image_crop_hit_direction(layout: String, hit: String) -> napi::Result<String> {
    run(move || {
        let layout = crate::js::from_json(&layout)?;
        let hit = crate::js::from_json(&hit)?;
        let out = port::image_crop_hit_direction(layout, hit)?;
        crate::js::to_json(&out)
    })
}

/// `draggedLineEnds`.
#[napi(js_name = "draggedLineEnds")]
pub fn dragged_line_ends(
    ends: String,
    end: String,
    delta: String,
    modifiers: String,
) -> napi::Result<String> {
    run(move || {
        let ends = crate::js::from_json(&ends)?;
        let delta = crate::js::from_json(&delta)?;
        let modifiers = crate::js::from_json(&modifiers)?;
        let out = port::dragged_line_ends(ends, end, delta, modifiers)?;
        crate::js::to_json(&out)
    })
}

/// `viewportMatrix`.
#[napi(js_name = "viewportMatrix")]
pub fn viewport_matrix(viewport: String) -> napi::Result<String> {
    run(move || {
        let viewport = crate::js::from_json(&viewport)?;
        let out = port::viewport_matrix(viewport)?;
        crate::js::to_json(&out)
    })
}

/// `hasTransformHandles`.
#[napi(js_name = "hasTransformHandles")]
pub fn has_transform_handles(width: f64, height: f64) -> napi::Result<bool> {
    run(move || {
        let out = port::has_transform_handles(width, height)?;
        Ok(out)
    })
}

/// `transformZoneAt`.
#[napi(js_name = "transformZoneAt")]
pub fn transform_zone_at(point: String, rect: String, zoom: f64) -> napi::Result<String> {
    run(move || {
        let point = crate::js::from_json(&point)?;
        let rect = crate::js::from_json(&rect)?;
        let out = port::transform_zone_at(point, rect, zoom)?;
        crate::js::to_json(&out)
    })
}

/// `pressesTinyLayer`.
#[napi(js_name = "pressesTinyLayer")]
pub fn presses_tiny_layer(point: String, rect: String, zoom: f64) -> napi::Result<bool> {
    run(move || {
        let point = crate::js::from_json(&point)?;
        let rect = crate::js::from_json(&rect)?;
        let out = port::presses_tiny_layer(point, rect, zoom)?;
        Ok(out)
    })
}

/// `gradientHandles`.
#[napi(js_name = "gradientHandles")]
pub fn gradient_handles(
    r#type: String,
    t: String,
    width: f64,
    height: f64,
) -> napi::Result<String> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let t = crate::js::from_json(&t)?;
        let out = port::gradient_handles(r#type, t, width, height)?;
        crate::js::to_json(&out)
    })
}

/// `gradientStopPoint`.
#[napi(js_name = "gradientStopPoint")]
pub fn gradient_stop_point(
    r#type: String,
    t: String,
    width: f64,
    height: f64,
    position: f64,
) -> napi::Result<String> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let t = crate::js::from_json(&t)?;
        let out = port::gradient_stop_point(r#type, t, width, height, position)?;
        crate::js::to_json(&out)
    })
}

/// `gradientStopPosition`.
#[napi(js_name = "gradientStopPosition")]
pub fn gradient_stop_position(
    r#type: String,
    t: String,
    width: f64,
    height: f64,
    local: String,
) -> napi::Result<f64> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let t = crate::js::from_json(&t)?;
        let local = crate::js::from_json(&local)?;
        let out = port::gradient_stop_position(r#type, t, width, height, local)?;
        Ok(out)
    })
}

/// `moveGradientHandle`.
#[napi(js_name = "moveGradientHandle")]
pub fn move_gradient_handle(
    r#type: String,
    original: String,
    width: f64,
    height: f64,
    handle: String,
    position: String,
    snap: Option<bool>,
) -> napi::Result<String> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let original = crate::js::from_json(&original)?;
        let position = crate::js::from_json(&position)?;
        let out =
            port::move_gradient_handle(r#type, original, width, height, handle, position, snap)?;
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

/// `panelNumber` over the binary wire.
#[napi(js_name = "panelNumberWire")]
pub fn panel_number_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: f64 = r.f64()?;
        let out = &port::panel_number(value)?;
        w.f64(*out);
        Ok(())
    })
}

/// `figmaRotation` over the binary wire.
#[napi(js_name = "figmaRotationWire")]
pub fn figma_rotation_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let matrix: Vec<f64> = r.list(|r| r.f64())?;
        let out = &port::figma_rotation(matrix)?;
        w.f64(*out);
        Ok(())
    })
}

static S_HIT_TEST_GRADIENT_HANDLES_0: wire::Schema = wire::Schema::Dyn;
static S_HIT_TEST_GRADIENT_HANDLES_1: wire::Schema = wire::Schema::Dyn;

/// `hitTestGradientHandles` over the binary wire.
#[napi(js_name = "hitTestGradientHandlesWire")]
pub fn hit_test_gradient_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let layout: serde_json::Value = wire::read_value(r, &S_HIT_TEST_GRADIENT_HANDLES_0)?;
        let screen: serde_json::Value = wire::read_value(r, &S_HIT_TEST_GRADIENT_HANDLES_1)?;
        let out = &port::hit_test_gradient_handles(layout, screen)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_IMAGE_TRANSFORM_FROM_LOCAL_MATRIX_OUT: wire::Schema =
    wire::Schema::OptJs(&wire::Schema::Obj(&[
        ("m00", wire::Schema::Num),
        ("m01", wire::Schema::Num),
        ("m02", wire::Schema::Num),
        ("m10", wire::Schema::Num),
        ("m11", wire::Schema::Num),
        ("m12", wire::Schema::Num),
    ]));

/// `imageTransformFromLocalMatrix` over the binary wire.
#[napi(js_name = "imageTransformFromLocalMatrixWire")]
pub fn image_transform_from_local_matrix_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let local: Vec<f64> = r.list(|r| r.f64())?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let image_width: f64 = r.f64()?;
        let image_height: f64 = r.f64()?;
        let out = &port::image_transform_from_local_matrix(
            local,
            width,
            height,
            image_width,
            image_height,
        )?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_IMAGE_TRANSFORM_FROM_LOCAL_MATRIX_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_IMAGE_CROP_QUAD_0: wire::Schema = wire::Schema::Dyn;

/// `imageCropQuad` over the binary wire.
#[napi(js_name = "imageCropQuadWire")]
pub fn image_crop_quad_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_IMAGE_CROP_QUAD_0)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::image_crop_quad(t, width, height)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_COVERING_IMAGE_BOUNDS_0: wire::Schema = wire::Schema::Dyn;
static S_COVERING_IMAGE_BOUNDS_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]));

/// `coveringImageBounds` over the binary wire.
#[napi(js_name = "coveringImageBoundsWire")]
pub fn covering_image_bounds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_COVERING_IMAGE_BOUNDS_0)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::covering_image_bounds(t, width, height)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_COVERING_IMAGE_BOUNDS_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_CROPPED_IMAGE_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_CROPPED_IMAGE_TRANSFORM_3: wire::Schema = wire::Schema::Dyn;
static S_CROPPED_IMAGE_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `croppedImageTransform` over the binary wire.
#[napi(js_name = "croppedImageTransformWire")]
pub fn cropped_image_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_CROPPED_IMAGE_TRANSFORM_0)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let rect: serde_json::Value = wire::read_value(r, &S_CROPPED_IMAGE_TRANSFORM_3)?;
        let out = &port::cropped_image_transform(t, width, height, rect)?;
        wire::write_value(w, out, &S_CROPPED_IMAGE_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_PANNED_IMAGE_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_PANNED_IMAGE_TRANSFORM_3: wire::Schema = wire::Schema::Dyn;
static S_PANNED_IMAGE_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `pannedImageTransform` over the binary wire.
#[napi(js_name = "pannedImageTransformWire")]
pub fn panned_image_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_PANNED_IMAGE_TRANSFORM_0)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let delta: serde_json::Value = wire::read_value(r, &S_PANNED_IMAGE_TRANSFORM_3)?;
        let out = &port::panned_image_transform(t, width, height, delta)?;
        wire::write_value(w, out, &S_PANNED_IMAGE_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_SCALED_IMAGE_TRANSFORM_0: wire::Schema = wire::Schema::Dyn;
static S_SCALED_IMAGE_TRANSFORM_3: wire::Schema = wire::Schema::Dyn;
static S_SCALED_IMAGE_TRANSFORM_4: wire::Schema = wire::Schema::Dyn;
static S_SCALED_IMAGE_TRANSFORM_5: wire::Schema = wire::Schema::Dyn;
static S_SCALED_IMAGE_TRANSFORM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `scaledImageTransform` over the binary wire.
#[napi(js_name = "scaledImageTransformWire")]
pub fn scaled_image_transform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let t: serde_json::Value = wire::read_value(r, &S_SCALED_IMAGE_TRANSFORM_0)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let corner: serde_json::Value = wire::read_value(r, &S_SCALED_IMAGE_TRANSFORM_3)?;
        let pointer: serde_json::Value = wire::read_value(r, &S_SCALED_IMAGE_TRANSFORM_4)?;
        let options: serde_json::Value = wire::read_value(r, &S_SCALED_IMAGE_TRANSFORM_5)?;
        let out = &port::scaled_image_transform(t, width, height, corner, pointer, options)?;
        wire::write_value(w, out, &S_SCALED_IMAGE_TRANSFORM_OUT)?;
        Ok(())
    })
}

static S_RESIZED_CROP_RECT_3: wire::Schema = wire::Schema::Dyn;
static S_RESIZED_CROP_RECT_4: wire::Schema = wire::Schema::Dyn;
static S_RESIZED_CROP_RECT_OUT: wire::Schema = wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
    ("width", wire::Schema::Num),
    ("height", wire::Schema::Num),
]);

/// `resizedCropRect` over the binary wire.
#[napi(js_name = "resizedCropRectWire")]
pub fn resized_crop_rect_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let handle: String = r.string16()?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let pointer: serde_json::Value = wire::read_value(r, &S_RESIZED_CROP_RECT_3)?;
        let options: serde_json::Value = wire::read_value(r, &S_RESIZED_CROP_RECT_4)?;
        let out = &port::resized_crop_rect(handle, width, height, pointer, options)?;
        wire::write_value(w, out, &S_RESIZED_CROP_RECT_OUT)?;
        Ok(())
    })
}

static S_IMAGE_CROP_HANDLES_0: wire::Schema = wire::Schema::Dyn;
static S_IMAGE_CROP_HANDLES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("handle", wire::Schema::Str16),
    (
        "point",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
]));

/// `imageCropHandles` over the binary wire.
#[napi(js_name = "imageCropHandlesWire")]
pub fn image_crop_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let frame: serde_json::Value = wire::read_value(r, &S_IMAGE_CROP_HANDLES_0)?;
        let out = &port::image_crop_handles(frame)?;
        wire::write_value(w, out, &S_IMAGE_CROP_HANDLES_OUT)?;
        Ok(())
    })
}

static S_QUAD_CONTAINS_0: wire::Schema = wire::Schema::Dyn;
static S_QUAD_CONTAINS_1: wire::Schema = wire::Schema::Dyn;

/// `quadContains` over the binary wire.
#[napi(js_name = "quadContainsWire")]
pub fn quad_contains_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let quad: serde_json::Value = wire::read_value(r, &S_QUAD_CONTAINS_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_QUAD_CONTAINS_1)?;
        let out = &port::quad_contains(quad, point)?;
        w.bool(*out);
        Ok(())
    })
}

static S_HIT_TEST_IMAGE_CROP_0: wire::Schema = wire::Schema::Dyn;
static S_HIT_TEST_IMAGE_CROP_1: wire::Schema = wire::Schema::Dyn;

/// `hitTestImageCrop` over the binary wire.
#[napi(js_name = "hitTestImageCropWire")]
pub fn hit_test_image_crop_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let layout: serde_json::Value = wire::read_value(r, &S_HIT_TEST_IMAGE_CROP_0)?;
        let point: serde_json::Value = wire::read_value(r, &S_HIT_TEST_IMAGE_CROP_1)?;
        let out = &port::hit_test_image_crop(layout, point)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_IMAGE_CROP_HIT_DIRECTION_0: wire::Schema = wire::Schema::Dyn;
static S_IMAGE_CROP_HIT_DIRECTION_1: wire::Schema = wire::Schema::Dyn;
static S_IMAGE_CROP_HIT_DIRECTION_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("x", wire::Schema::Num),
    ("y", wire::Schema::Num),
]));

/// `imageCropHitDirection` over the binary wire.
#[napi(js_name = "imageCropHitDirectionWire")]
pub fn image_crop_hit_direction_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let layout: serde_json::Value = wire::read_value(r, &S_IMAGE_CROP_HIT_DIRECTION_0)?;
        let hit: serde_json::Value = wire::read_value(r, &S_IMAGE_CROP_HIT_DIRECTION_1)?;
        let out = &port::image_crop_hit_direction(layout, hit)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_IMAGE_CROP_HIT_DIRECTION_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_DRAGGED_LINE_ENDS_0: wire::Schema = wire::Schema::Dyn;
static S_DRAGGED_LINE_ENDS_2: wire::Schema = wire::Schema::Dyn;
static S_DRAGGED_LINE_ENDS_3: wire::Schema = wire::Schema::Dyn;
static S_DRAGGED_LINE_ENDS_OUT: wire::Schema = wire::Schema::Dyn;

/// `draggedLineEnds` over the binary wire.
#[napi(js_name = "draggedLineEndsWire")]
pub fn dragged_line_ends_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let ends: serde_json::Value = wire::read_value(r, &S_DRAGGED_LINE_ENDS_0)?;
        let end: String = r.string16()?;
        let delta: serde_json::Value = wire::read_value(r, &S_DRAGGED_LINE_ENDS_2)?;
        let modifiers: serde_json::Value = wire::read_value(r, &S_DRAGGED_LINE_ENDS_3)?;
        let out = &port::dragged_line_ends(ends, end, delta, modifiers)?;
        wire::write_value(w, out, &S_DRAGGED_LINE_ENDS_OUT)?;
        Ok(())
    })
}

static S_VIEWPORT_MATRIX_0: wire::Schema = wire::Schema::Dyn;
static S_VIEWPORT_MATRIX_OUT: wire::Schema = wire::Schema::Dyn;

/// `viewportMatrix` over the binary wire.
#[napi(js_name = "viewportMatrixWire")]
pub fn viewport_matrix_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let viewport: serde_json::Value = wire::read_value(r, &S_VIEWPORT_MATRIX_0)?;
        let out = &port::viewport_matrix(viewport)?;
        wire::write_value(w, out, &S_VIEWPORT_MATRIX_OUT)?;
        Ok(())
    })
}

/// `hasTransformHandles` over the binary wire.
#[napi(js_name = "hasTransformHandlesWire")]
pub fn has_transform_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::has_transform_handles(width, height)?;
        w.bool(*out);
        Ok(())
    })
}

static S_TRANSFORM_ZONE_AT_0: wire::Schema = wire::Schema::Dyn;
static S_TRANSFORM_ZONE_AT_1: wire::Schema = wire::Schema::Dyn;

/// `transformZoneAt` over the binary wire.
#[napi(js_name = "transformZoneAtWire")]
pub fn transform_zone_at_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let point: serde_json::Value = wire::read_value(r, &S_TRANSFORM_ZONE_AT_0)?;
        let rect: serde_json::Value = wire::read_value(r, &S_TRANSFORM_ZONE_AT_1)?;
        let zoom: f64 = r.f64()?;
        let out = &port::transform_zone_at(point, rect, zoom)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_PRESSES_TINY_LAYER_0: wire::Schema = wire::Schema::Dyn;
static S_PRESSES_TINY_LAYER_1: wire::Schema = wire::Schema::Dyn;

/// `pressesTinyLayer` over the binary wire.
#[napi(js_name = "pressesTinyLayerWire")]
pub fn presses_tiny_layer_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let point: serde_json::Value = wire::read_value(r, &S_PRESSES_TINY_LAYER_0)?;
        let rect: serde_json::Value = wire::read_value(r, &S_PRESSES_TINY_LAYER_1)?;
        let zoom: f64 = r.f64()?;
        let out = &port::presses_tiny_layer(point, rect, zoom)?;
        w.bool(*out);
        Ok(())
    })
}

static S_GRADIENT_HANDLES_0: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_HANDLES_1: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_HANDLES_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "start",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "end",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "center",
        wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]),
    ),
    (
        "radiusY",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("x", wire::Schema::Num),
            ("y", wire::Schema::Num),
        ])),
    ),
]);

/// `gradientHandles` over the binary wire.
#[napi(js_name = "gradientHandlesWire")]
pub fn gradient_handles_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: serde_json::Value = wire::read_value(r, &S_GRADIENT_HANDLES_0)?;
        let t: serde_json::Value = wire::read_value(r, &S_GRADIENT_HANDLES_1)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let out = &port::gradient_handles(r#type, t, width, height)?;
        wire::write_value(w, out, &S_GRADIENT_HANDLES_OUT)?;
        Ok(())
    })
}

static S_GRADIENT_STOP_POINT_0: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_STOP_POINT_1: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_STOP_POINT_OUT: wire::Schema =
    wire::Schema::Obj(&[("x", wire::Schema::Num), ("y", wire::Schema::Num)]);

/// `gradientStopPoint` over the binary wire.
#[napi(js_name = "gradientStopPointWire")]
pub fn gradient_stop_point_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: serde_json::Value = wire::read_value(r, &S_GRADIENT_STOP_POINT_0)?;
        let t: serde_json::Value = wire::read_value(r, &S_GRADIENT_STOP_POINT_1)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let position: f64 = r.f64()?;
        let out = &port::gradient_stop_point(r#type, t, width, height, position)?;
        wire::write_value(w, out, &S_GRADIENT_STOP_POINT_OUT)?;
        Ok(())
    })
}

static S_GRADIENT_STOP_POSITION_0: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_STOP_POSITION_1: wire::Schema = wire::Schema::Dyn;
static S_GRADIENT_STOP_POSITION_4: wire::Schema = wire::Schema::Dyn;

/// `gradientStopPosition` over the binary wire.
#[napi(js_name = "gradientStopPositionWire")]
pub fn gradient_stop_position_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: serde_json::Value = wire::read_value(r, &S_GRADIENT_STOP_POSITION_0)?;
        let t: serde_json::Value = wire::read_value(r, &S_GRADIENT_STOP_POSITION_1)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let local: serde_json::Value = wire::read_value(r, &S_GRADIENT_STOP_POSITION_4)?;
        let out = &port::gradient_stop_position(r#type, t, width, height, local)?;
        w.f64(*out);
        Ok(())
    })
}

static S_MOVE_GRADIENT_HANDLE_0: wire::Schema = wire::Schema::Dyn;
static S_MOVE_GRADIENT_HANDLE_1: wire::Schema = wire::Schema::Dyn;
static S_MOVE_GRADIENT_HANDLE_5: wire::Schema = wire::Schema::Dyn;
static S_MOVE_GRADIENT_HANDLE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("m00", wire::Schema::Num),
    ("m01", wire::Schema::Num),
    ("m02", wire::Schema::Num),
    ("m10", wire::Schema::Num),
    ("m11", wire::Schema::Num),
    ("m12", wire::Schema::Num),
]);

/// `moveGradientHandle` over the binary wire.
#[napi(js_name = "moveGradientHandleWire")]
pub fn move_gradient_handle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let r#type: serde_json::Value = wire::read_value(r, &S_MOVE_GRADIENT_HANDLE_0)?;
        let original: serde_json::Value = wire::read_value(r, &S_MOVE_GRADIENT_HANDLE_1)?;
        let width: f64 = r.f64()?;
        let height: f64 = r.f64()?;
        let handle: String = r.string16()?;
        let position: serde_json::Value = wire::read_value(r, &S_MOVE_GRADIENT_HANDLE_5)?;
        let snap: Option<bool> = r.opt_js(|r| r.bool())?;
        let out =
            &port::move_gradient_handle(r#type, original, width, height, handle, position, snap)?;
        wire::write_value(w, out, &S_MOVE_GRADIENT_HANDLE_OUT)?;
        Ok(())
    })
}
