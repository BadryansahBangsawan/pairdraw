//! `canvas/overlays/pixel-grid.ts`: a line at every document pixel once zoomed in far enough to
//! tell them apart, one shader draw over the viewport.

use skia_safe::{Canvas, Color4f, Data, Rect, RuntimeEffect};

use crate::SkiaState;

/// `PIXEL_GRID_MIN_DEVICE_PIXELS` (`pixel-grid.ts:8`).
pub const PIXEL_GRID_MIN_DEVICE_PIXELS: f64 = 8.0;

/// The grid's line colour over a dark page: white at 14.2%.
const DARK_PAGE_LINE: (f64, f64, f64, f64) = (1.0, 1.0, 1.0, 0.142);
/// Over a light page: black at 5.3%.
const LIGHT_PAGE_LINE: (f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.053);

const PIXEL_GRID_SHADER: &str = r"
uniform float2 gridOffset;
uniform float2 gridSpacing;
uniform float4 lineColor;
uniform float dpr;

bool onLine(float device, float origin, float spacing) {
  float pixel = floor(device);
  float nearest = floor((pixel - origin) / spacing + 0.5);
  return pixel == floor(origin + nearest * spacing + 0.5);
}

half4 main(float2 position) {
  float2 device = position * dpr;
  if (onLine(device.x, gridOffset.x, gridSpacing.x) || onLine(device.y, gridOffset.y, gridSpacing.y))
    return half4(lineColor.rgb * lineColor.a, lineColor.a);
  return half4(0);
}
";

/// `pixelGridVisible(zoom, dpr)` (`pixel-grid.ts:18`).
pub fn pixel_grid_visible(zoom: f64, dpr: f64) -> bool {
    zoom * dpr >= PIXEL_GRID_MIN_DEVICE_PIXELS
}

fn line_color(r: f64, g: f64, b: f64) -> (f64, f64, f64, f64) {
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if luminance < 0.5 {
        DARK_PAGE_LINE
    } else {
        LIGHT_PAGE_LINE
    }
}

/// `drawPixelGrid(r, canvas)` (`pixel-grid.ts:65`).
pub fn draw_pixel_grid(state: &mut SkiaState, canvas: &Canvas) -> Result<(), String> {
    if !pixel_grid_visible(state.zoom, state.dpr) {
        return Ok(());
    }
    let effect = match &state.pixel_grid_effect {
        Some(effect) => effect.clone(),
        None => {
            let effect = RuntimeEffect::make_for_shader(PIXEL_GRID_SHADER, None)
                .map_err(|error| format!("Cannot compile the pixel grid: {error:?}"))?;
            state.pixel_grid_effect = Some(effect.clone());
            effect
        }
    };
    let (r, g, b, a) = line_color(state.page_color.r, state.page_color.g, state.page_color.b);
    let step = state.zoom * state.dpr;
    let mut uniforms = Vec::with_capacity(9 * 4);
    for value in [
        state.pan_x * state.dpr,
        state.pan_y * state.dpr,
        step,
        step,
        r,
        g,
        b,
        a,
        state.dpr,
    ] {
        uniforms.extend_from_slice(&(value as f32).to_le_bytes());
    }
    let shader = effect
        .make_shader(Data::new_copy(&uniforms), &[], None)
        .ok_or("Cannot make the pixel grid shader")?;
    // Skia scales a shader by the paint's alpha, which earlier overlays may have left translucent.
    state.paints.aux_fill.set_alpha_f(1.0);
    state.paints.aux_fill.set_shader(shader);
    canvas.draw_rect(
        Rect::new(
            0.0,
            0.0,
            state.viewport_width as f32,
            state.viewport_height as f32,
        ),
        &state.paints.aux_fill,
    );
    state.paints.aux_fill.set_shader(None);
    Ok(())
}

/// The colour a caller may need for tests: the grid line as premultiplied floats.
pub fn grid_line_color(state: &SkiaState) -> Color4f {
    let (r, g, b, a) = line_color(state.page_color.r, state.page_color.g, state.page_color.b);
    Color4f::new(r as f32, g as f32, b as f32, a as f32)
}
