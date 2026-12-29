//! Port of Pairdraw's raster export finishing steps (`packages/core/src/io/formats/raster/*`).
//!
//! Takes premultiplied RGBA pixels drawn on the export surface (2× supersampled or 1×), performs
//! linear downsampling, optional transparent-margin trimming, and encoding (PNG, JPEG, WebP) on
//! `skia-safe` matching CanvasKit's `renderToSurface`, `renderThumbnail`, `findAlphaBounds`,
//! `exportRenderScale`, `assertExportSize`, and `encodeImage`.

use std::fmt;

pub mod adjusted_images;
pub mod precision;
mod webp160;

use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, Codec, Color, ColorSpace, ColorType, Data, FilterMode, IRect, Image, ImageInfo,
    MipmapMode, Paint, Rect, SamplingOptions, Surface, codec, images, jpeg_encoder, named_gamut,
    named_transfer_fn, png_encoder, surfaces,
};

/// Pixels an export may hold before it is refused (`render.ts:27`).
pub const MAX_EXPORT_PIXELS: u64 = 150_000_000;

/// Intermediate pixels above which 2× supersampling is dropped (`render.ts:29`).
pub const SUPERSAMPLE_PIXELS: u64 = 150_000_000;

/// Minimum transparent margin on any side required to trigger trimming (`render.ts:98`).
pub const MIN_TRANSPARENT_TRIM_INSET: i32 = 2;

/// Document colour profile (`colors.ts:19-21`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DocumentColorSpace {
    #[default]
    Srgb,
    DisplayP3,
}

impl DocumentColorSpace {
    /// Parses a Pairdraw `ColorProfile` string (`'display-p3'` -> `DisplayP3`, else `Srgb`).
    pub fn from_profile(profile: Option<&str>) -> Self {
        match profile {
            Some("display-p3") => Self::DisplayP3,
            _ => Self::Srgb,
        }
    }

    /// Maps to Skia's `ColorSpace`, matching `skColorSpace` (`colors.ts:19-21`).
    pub fn to_skia(self) -> ColorSpace {
        match self {
            Self::DisplayP3 => {
                ColorSpace::new_rgb(&named_transfer_fn::SRGB, &named_gamut::DISPLAY_P3)
                    .unwrap_or_else(ColorSpace::new_srgb)
            }
            Self::Srgb => ColorSpace::new_srgb(),
        }
    }
}

/// Output raster format (`render.ts:15,57-66`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RasterFormat {
    #[default]
    Png,
    Jpg,
    Webp,
}

/// Options for finishing a raster export (`render.ts:18-24,140-151`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterExportOptions {
    pub format: RasterFormat,
    /// Encoder quality (`0..=100`). Defaults to 100 for PNG, 90 for JPG/WEBP (`render.ts:387`).
    pub quality: u32,
    /// Trim transparent margins of at least 2 px on any side (`render.ts:98-113,229-243`).
    pub trim_transparent: bool,
}

impl Default for RasterExportOptions {
    fn default() -> Self {
        Self {
            format: RasterFormat::Png,
            quality: 100,
            trim_transparent: false,
        }
    }
}

impl RasterExportOptions {
    /// Default options for a given format (`render.ts:387,503`).
    pub fn for_format(format: RasterFormat) -> Self {
        Self {
            format,
            quality: match format {
                RasterFormat::Png => 100,
                RasterFormat::Jpg | RasterFormat::Webp => 90,
            },
            trim_transparent: false,
        }
    }
}

/// Options for finishing a thumbnail export (`renderThumbnail`, `render.ts:444-453`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailExportOptions {
    pub format: RasterFormat,
    /// Encoder quality (`0..=100`). Defaults to 100 (`render.ts:452`).
    pub quality: u32,
}

impl Default for ThumbnailExportOptions {
    fn default() -> Self {
        Self {
            format: RasterFormat::Png,
            quality: 100,
        }
    }
}

/// Tight bounding box of non-transparent pixels, inclusive start / exclusive end (`render.ts:95`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlphaBounds {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

/// Unpremultiplied sRGB RGBA pixels, row-major with no padding (`pixels.ts:4-8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Errors returned by raster export finishing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RasterExportError {
    ExportTooLarge { width: u32, height: u32, limit: u64 },
    InvalidDimensions { width: u32, height: u32 },
    PixelBufferLength { expected: usize, actual: usize },
    SurfaceAllocation { width: u32, height: u32 },
    ImageCreation,
    PixelReadFailed,
    EncodeFailed,
    DecodeFailed,
}

impl fmt::Display for RasterExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExportTooLarge {
                width,
                height,
                limit,
            } => write!(
                f,
                "Export is too large: {width}×{height} pixels (limit {limit}). Reduce the scale."
            ),
            Self::InvalidDimensions { width, height } => {
                write!(f, "Invalid raster export dimensions: {width}×{height}")
            }
            Self::PixelBufferLength { expected, actual } => write!(
                f,
                "Pixel buffer length mismatch: expected {expected} bytes, got {actual}"
            ),
            Self::SurfaceAllocation { width, height } => {
                write!(f, "Could not allocate a {width}×{height} export surface.")
            }
            Self::ImageCreation => write!(f, "Could not create Skia raster image from pixels."),
            Self::PixelReadFailed => write!(f, "Could not read pixels from raster surface."),
            Self::EncodeFailed => write!(f, "Could not encode raster image."),
            Self::DecodeFailed => write!(f, "Could not decode raster image."),
        }
    }
}

impl std::error::Error for RasterExportError {}

/// Refuses exports larger than `MAX_EXPORT_PIXELS` (`render.ts:32-38`).
pub fn assert_export_size(width: u32, height: u32) -> Result<(), RasterExportError> {
    if u64::from(width) * u64::from(height) > MAX_EXPORT_PIXELS {
        return Err(RasterExportError::ExportTooLarge {
            width,
            height,
            limit: MAX_EXPORT_PIXELS,
        });
    }
    Ok(())
}

/// Returns 2 while the 2× intermediate surface stays within `SUPERSAMPLE_PIXELS`, else 1 (`render.ts:41-43`).
pub fn export_render_scale(width: u32, height: u32) -> u32 {
    if u64::from(width) * u64::from(height) * 4 <= SUPERSAMPLE_PIXELS {
        2
    } else {
        1
    }
}

/// Fitted pixel dimensions and scale for a thumbnail (`thumbnailFrame`, `render.ts:431-441`).
///
/// Returns `(pixel_width, pixel_height, scale)` or `None` when `content_width`/`content_height`
/// are non-positive or non-finite.
pub fn thumbnail_dimensions(
    content_width: f64,
    content_height: f64,
    max_width: u32,
    max_height: u32,
) -> Option<(u32, u32, f64)> {
    if !content_width.is_finite()
        || !content_height.is_finite()
        || content_width <= 0.0
        || content_height <= 0.0
    {
        return None;
    }
    let scale = (f64::from(max_width) / content_width).min(f64::from(max_height) / content_height);
    if !scale.is_finite() || scale < 0.0 {
        return None;
    }
    // JS `Math.round(x)` for non-negative `x` is `(x + 0.5).floor()`.
    let width = ((content_width * scale) + 0.5).floor().max(1.0) as u32;
    let height = ((content_height * scale) + 0.5).floor().max(1.0) as u32;
    Some((width, height, scale))
}

/// Finds the tight bounding box of pixels with `alpha != 0` in unpremultiplied RGBA8888 pixels
/// (`render.ts:78-95`).
pub fn find_alpha_bounds_in_pixels(pixels: &[u8], width: u32, height: u32) -> Option<AlphaBounds> {
    let w = usize::try_from(width).ok()?;
    let h = usize::try_from(height).ok()?;
    let expected = w.checked_mul(h)?.checked_mul(4)?;
    if pixels.len() < expected {
        return None;
    }
    let w_i32 = i32::try_from(width).ok()?;
    let h_i32 = i32::try_from(height).ok()?;

    let mut min_x = w_i32;
    let mut min_y = h_i32;
    let mut max_x: i32 = -1;
    let mut max_y: i32 = -1;

    for y in 0..h {
        let row = y * w * 4;
        let y_i32 = i32::try_from(y).ok()?;
        for x in 0..w {
            if pixels[row + x * 4 + 3] == 0 {
                continue;
            }
            let x_i32 = i32::try_from(x).ok()?;
            min_x = min_x.min(x_i32);
            min_y = min_y.min(y_i32);
            max_x = max_x.max(x_i32 + 1);
            max_y = max_y.max(y_i32 + 1);
        }
    }

    if max_x < min_x || max_y < min_y {
        return None;
    }
    Some(AlphaBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    })
}

/// Reads unpremultiplied sRGB RGBA pixels from `surface` and computes `AlphaBounds` (`render.ts:68-96`).
pub fn find_alpha_bounds(
    surface: &mut Surface,
    width: u32,
    height: u32,
) -> Result<Option<AlphaBounds>, RasterExportError> {
    let (w_i32, h_i32) = checked_i32_dims(width, height)?;
    let row_bytes = checked_row_bytes(width)?;
    let buf_len = checked_buf_len(row_bytes, height)?;
    let info = ImageInfo::new(
        (w_i32, h_i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let mut pixels = vec![0u8; buf_len];
    if !surface.read_pixels(&info, &mut pixels, row_bytes, (0, 0)) {
        return Err(RasterExportError::PixelReadFailed);
    }
    Ok(find_alpha_bounds_in_pixels(&pixels, width, height))
}

/// Returns `true` when at least one side has a transparent margin of `>= 2` px (`render.ts:100-113`).
pub fn should_trim_alpha_bounds(bounds: AlphaBounds, width: u32, height: u32) -> bool {
    let Ok(w) = i32::try_from(width) else {
        return false;
    };
    let Ok(h) = i32::try_from(height) else {
        return false;
    };
    bounds
        .min_x
        .max(bounds.min_y)
        .max(w - bounds.max_x)
        .max(h - bounds.max_y)
        >= MIN_TRANSPARENT_TRIM_INSET
}

/// Unpremultiplies premultiplied RGBA8888 pixels in place using the exact f32 sequence of
/// Skia's `SKRP_CPU_SCALAR` highp `load_8888` -> `unpremul` -> `store_8888`
/// (`SkRasterPipeline_opts.h:152,2026-2031,2269-2275,2710-2716,3184-3192`), which is the
/// path CanvasKit 0.41.1 (WASM without SIMD) executes in `SkConvertPixels`.
pub fn unpremultiply_rgba_canvaskit(pixels: &mut [u8]) {
    const INV_255: f32 = 1.0_f32 / 255.0_f32;
    for px in pixels.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 255 {
            continue;
        }
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            continue;
        }
        let af = f32::from(a) * INV_255;
        let scale = 1.0_f32 / af;
        for c in &mut px[0..3] {
            let cf = f32::from(*c) * INV_255;
            let clamped = (cf * scale * 255.0_f32).clamp(0.0_f32, 255.0_f32);
            *c = (clamped + 0.5_f32) as u8;
        }
    }
}

/// Reads unpremultiplied RGBA8888 pixels from `image` in its own color space, using
/// CanvasKit 0.41.1's scalar unpremultiply rule when `image` is premultiplied.
pub(crate) fn read_unpremul_rgba_canvaskit(
    image: &Image,
) -> Result<(u32, u32, Vec<u8>), RasterExportError> {
    let w_i32 = image.width();
    let h_i32 = image.height();
    let width = u32::try_from(w_i32).map_err(|_| RasterExportError::InvalidDimensions {
        width: 0,
        height: 0,
    })?;
    let height = u32::try_from(h_i32)
        .map_err(|_| RasterExportError::InvalidDimensions { width, height: 0 })?;
    let _ = checked_i32_dims(width, height)?;
    let row_bytes = checked_row_bytes(width)?;
    let buf_len = checked_buf_len(row_bytes, height)?;

    let is_premul = image.alpha_type() == AlphaType::Premul;
    let read_alpha = if is_premul {
        AlphaType::Premul
    } else {
        AlphaType::Unpremul
    };
    let info = ImageInfo::new(
        (w_i32, h_i32),
        ColorType::RGBA8888,
        read_alpha,
        image.color_space(),
    );
    let mut pixels = vec![0u8; buf_len];
    if !image.read_pixels(
        &info,
        &mut pixels,
        row_bytes,
        (0, 0),
        skia_safe::image::CachingHint::Allow,
    ) {
        return Err(RasterExportError::PixelReadFailed);
    }
    if is_premul {
        unpremultiply_rgba_canvaskit(&mut pixels);
    }
    Ok((width, height, pixels))
}

/// Encodes a Skia `Image` into PNG, JPEG, or WebP bytes (`render.ts:116-127,244-245`).
pub fn encode_image(
    image: &Image,
    format: RasterFormat,
    quality: u32,
) -> Result<Vec<u8>, RasterExportError> {
    match format {
        RasterFormat::Png => {
            if image.alpha_type() == AlphaType::Premul {
                let (width, height, pixels) = read_unpremul_rgba_canvaskit(image)?;
                let (w_i32, h_i32) = checked_i32_dims(width, height)?;
                let row_bytes = checked_row_bytes(width)?;
                let info = ImageInfo::new(
                    (w_i32, h_i32),
                    ColorType::RGBA8888,
                    AlphaType::Unpremul,
                    image.color_space(),
                );
                let unpremul_img =
                    images::raster_from_data(&info, Data::new_copy(&pixels), row_bytes)
                        .ok_or(RasterExportError::ImageCreation)?;
                png_encoder::encode_image(None, &unpremul_img, &png_encoder::Options::default())
                    .map(|d| d.as_bytes().to_vec())
                    .ok_or(RasterExportError::EncodeFailed)
            } else {
                png_encoder::encode_image(None, image, &png_encoder::Options::default())
                    .map(|d| d.as_bytes().to_vec())
                    .ok_or(RasterExportError::EncodeFailed)
            }
        }
        RasterFormat::Jpg => {
            let opts = jpeg_encoder::Options {
                quality: quality.min(100),
                ..Default::default()
            };
            jpeg_encoder::encode_image(None, image, &opts)
                .map(|d| d.as_bytes().to_vec())
                .ok_or(RasterExportError::EncodeFailed)
        }
        RasterFormat::Webp => webp160::encode_skia_image(image, quality),
    }
}

/// Finishes a raster export from an already-drawn Skia `Image` snapshot (`render.ts:191-277`).
///
/// Mirrors `renderToSurface` from `surface.makeImageSnapshot()` onward:
/// - When the image already has `(output_width, output_height)` and `trim_transparent` is `false`,
///   encodes directly without allocating a second surface (`render.ts:194-198`).
/// - Otherwise allocates a premultiplied `RGBA8888` surface in `color_space`, clears it to
///   transparent, draws the source image with `FilterMode::Linear` + `MipmapMode::None`,
///   optionally trims transparent margins >= 2 px, and encodes the snapshot (`render.ts:199-277`).
pub fn finish_raster_export_from_image(
    high_res_image: &Image,
    output_width: u32,
    output_height: u32,
    color_space: DocumentColorSpace,
    options: RasterExportOptions,
) -> Result<Vec<u8>, RasterExportError> {
    let (out_w_i32, out_h_i32) = checked_i32_dims(output_width, output_height)?;
    let render_w = high_res_image.width();
    let render_h = high_res_image.height();
    if render_w <= 0 || render_h <= 0 {
        return Err(RasterExportError::InvalidDimensions {
            width: u32::try_from(render_w).unwrap_or(0),
            height: u32::try_from(render_h).unwrap_or(0),
        });
    }

    // Fast path at 1× without trimming (`render.ts:194-198`).
    if render_w == out_w_i32 && render_h == out_h_i32 && !options.trim_transparent {
        return encode_image(high_res_image, options.format, options.quality);
    }

    let row_bytes = checked_row_bytes(output_width)?;
    let dst_info = ImageInfo::new(
        (out_w_i32, out_h_i32),
        ColorType::N32,
        AlphaType::Premul,
        Some(color_space.to_skia()),
    );
    let mut downsample_surface = surfaces::raster(&dst_info, Some(row_bytes), None).ok_or(
        RasterExportError::SurfaceAllocation {
            width: output_width,
            height: output_height,
        },
    )?;

    let src_rect = Rect::from_ltrb(0.0, 0.0, render_w as f32, render_h as f32);
    let dst_rect = Rect::from_ltrb(0.0, 0.0, out_w_i32 as f32, out_h_i32 as f32);
    let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
    let paint = Paint::default();
    {
        let canvas = downsample_surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.draw_image_rect_with_sampling_options(
            high_res_image,
            Some((&src_rect, SrcRectConstraint::Fast)),
            dst_rect,
            sampling,
            &paint,
        );
    }

    let alpha_bounds = if options.trim_transparent {
        find_alpha_bounds(&mut downsample_surface, output_width, output_height)?
            .filter(|b| should_trim_alpha_bounds(*b, output_width, output_height))
    } else {
        None
    };

    let final_image = match alpha_bounds {
        Some(bounds) => downsample_surface
            .image_snapshot_with_bounds(IRect::from_ltrb(
                bounds.min_x,
                bounds.min_y,
                bounds.max_x,
                bounds.max_y,
            ))
            .ok_or(RasterExportError::ImageCreation)?,
        None => downsample_surface.image_snapshot(),
    };

    encode_image(&final_image, options.format, options.quality)
}

/// Finishes a raster export from raw premultiplied RGBA8888 pixels drawn on the export surface.
///
/// `render_pixels` has size `render_width × render_height × 4` in `color_space` (either 2×
/// supersampled or 1×). `output_width` and `output_height` are the target export dimensions.
pub fn finish_raster_export(
    render_pixels: &[u8],
    render_width: u32,
    render_height: u32,
    output_width: u32,
    output_height: u32,
    color_space: DocumentColorSpace,
    options: RasterExportOptions,
) -> Result<Vec<u8>, RasterExportError> {
    let (src_w_i32, src_h_i32) = checked_i32_dims(render_width, render_height)?;
    let _ = checked_i32_dims(output_width, output_height)?;
    let src_row_bytes = checked_row_bytes(render_width)?;
    let expected_len = checked_buf_len(src_row_bytes, render_height)?;
    if render_pixels.len() != expected_len {
        return Err(RasterExportError::PixelBufferLength {
            expected: expected_len,
            actual: render_pixels.len(),
        });
    }

    let src_info = ImageInfo::new(
        (src_w_i32, src_h_i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        Some(color_space.to_skia()),
    );
    let high_res_image =
        images::raster_from_data(&src_info, Data::new_copy(render_pixels), src_row_bytes)
            .ok_or(RasterExportError::ImageCreation)?;

    finish_raster_export_from_image(
        &high_res_image,
        output_width,
        output_height,
        color_space,
        options,
    )
}

/// Thumbnail finishing variant (`renderThumbnail`, `render.ts:444-468`): always untrimmed,
/// defaulting to PNG quality 100 in TS.
pub fn finish_thumbnail_export(
    render_pixels: &[u8],
    render_width: u32,
    render_height: u32,
    output_width: u32,
    output_height: u32,
    color_space: DocumentColorSpace,
    options: ThumbnailExportOptions,
) -> Result<Vec<u8>, RasterExportError> {
    finish_raster_export(
        render_pixels,
        render_width,
        render_height,
        output_width,
        output_height,
        color_space,
        RasterExportOptions {
            format: options.format,
            quality: options.quality,
            trim_transparent: false,
        },
    )
}

/// Decodes encoded image bytes into unpremultiplied sRGB RGBA8888 pixels (`pixels.ts:33-46`).
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, RasterExportError> {
    // Decode through `Codec::get_pixels` directly into `Unpremul` (or `Opaque` for opaque
    // sources) so PNG/WebP pixels are never premultiplied and unpremultiplied back through
    // `SkImage_Lazy`'s default `Premul` cache.
    let mut codec =
        Codec::from_data(Data::new_copy(bytes)).ok_or(RasterExportError::DecodeFailed)?;
    let src_info = codec.info();
    let width = u32::try_from(src_info.width()).map_err(|_| RasterExportError::DecodeFailed)?;
    let height = u32::try_from(src_info.height()).map_err(|_| RasterExportError::DecodeFailed)?;
    let (w_i32, h_i32) = checked_i32_dims(width, height)?;
    let row_bytes = checked_row_bytes(width)?;
    let buf_len = checked_buf_len(row_bytes, height)?;
    let dst_alpha = if src_info.alpha_type() == AlphaType::Opaque {
        AlphaType::Opaque
    } else {
        AlphaType::Unpremul
    };
    let info = ImageInfo::new(
        (w_i32, h_i32),
        ColorType::RGBA8888,
        dst_alpha,
        Some(ColorSpace::new_srgb()),
    );
    let mut data = vec![0u8; buf_len];
    match codec.get_pixels_with_options(&info, &mut data, row_bytes, None) {
        codec::Result::Success | codec::Result::IncompleteInput | codec::Result::ErrorInInput => {}
        _ => return Err(RasterExportError::PixelReadFailed),
    }
    Ok(RgbaImage {
        width,
        height,
        data,
    })
}

/// Encodes unpremultiplied sRGB RGBA8888 pixels as a PNG (`pixels.ts:47-56`).
pub fn encode_rgba_png(image: &RgbaImage) -> Result<Vec<u8>, RasterExportError> {
    let (w_i32, h_i32) = checked_i32_dims(image.width, image.height)?;
    let row_bytes = checked_row_bytes(image.width)?;
    let expected_len = checked_buf_len(row_bytes, image.height)?;
    if image.data.len() != expected_len {
        return Err(RasterExportError::PixelBufferLength {
            expected: expected_len,
            actual: image.data.len(),
        });
    }
    let info = ImageInfo::new(
        (w_i32, h_i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(ColorSpace::new_srgb()),
    );
    let sk_image = images::raster_from_data(&info, Data::new_copy(&image.data), row_bytes)
        .ok_or(RasterExportError::ImageCreation)?;
    encode_image(&sk_image, RasterFormat::Png, 100)
}

fn checked_i32_dims(width: u32, height: u32) -> Result<(i32, i32), RasterExportError> {
    if width == 0 || height == 0 {
        return Err(RasterExportError::InvalidDimensions { width, height });
    }
    let w =
        i32::try_from(width).map_err(|_| RasterExportError::InvalidDimensions { width, height })?;
    let h = i32::try_from(height)
        .map_err(|_| RasterExportError::InvalidDimensions { width, height })?;
    Ok((w, h))
}

fn checked_row_bytes(width: u32) -> Result<usize, RasterExportError> {
    usize::try_from(width)
        .ok()
        .and_then(|w| w.checked_mul(4))
        .ok_or(RasterExportError::InvalidDimensions { width, height: 0 })
}

fn checked_buf_len(row_bytes: usize, height: u32) -> Result<usize, RasterExportError> {
    usize::try_from(height)
        .ok()
        .and_then(|h| row_bytes.checked_mul(h))
        .ok_or(RasterExportError::InvalidDimensions { width: 0, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_premul(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut buf = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            buf.extend_from_slice(&rgba);
        }
        buf
    }

    #[test]
    fn export_size_and_scale_match_ts_limits() {
        assert!(assert_export_size(10_000, 15_000).is_ok());
        let err = assert_export_size(10_000, 15_001).err();
        assert_eq!(
            err.map(|e| e.to_string()),
            Some(
                "Export is too large: 10000×15001 pixels (limit 150000000). Reduce the scale."
                    .to_string()
            )
        );
        // 37_500_000 * 4 == 150_000_000 -> 2x
        assert_eq!(export_render_scale(7_500, 5_000), 2);
        // 37_500_001 * 4 > 150_000_000 -> 1x
        assert_eq!(export_render_scale(37_500_001, 1), 1);
    }

    #[test]
    fn thumbnail_dimensions_fit_and_clamp() {
        assert_eq!(
            thumbnail_dimensions(200.0, 100.0, 512, 512),
            Some((512, 256, 2.56))
        );
        assert_eq!(
            thumbnail_dimensions(100.0, 400.0, 200, 200),
            Some((50, 200, 0.5))
        );
        // Very thin shape clamps to at least 1 px.
        let tiny = thumbnail_dimensions(1000.0, 1.0, 100, 100);
        assert_eq!(tiny, Some((100, 1, 0.1)));
        assert_eq!(thumbnail_dimensions(0.0, 10.0, 100, 100), None);
        assert_eq!(thumbnail_dimensions(-5.0, 10.0, 100, 100), None);
        assert_eq!(thumbnail_dimensions(f64::NAN, 10.0, 100, 100), None);
    }

    #[test]
    fn alpha_bounds_and_trim_threshold() {
        // 10x10 transparent with a 2x3 opaque block at (3, 2)..(5, 5).
        let mut px = vec![0u8; 10 * 10 * 4];
        for y in 2..5 {
            for x in 3..5 {
                let idx = (y * 10 + x) * 4;
                px[idx..idx + 4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        let bounds = find_alpha_bounds_in_pixels(&px, 10, 10);
        assert_eq!(
            bounds,
            Some(AlphaBounds {
                min_x: 3,
                min_y: 2,
                max_x: 5,
                max_y: 5,
            })
        );
        assert!(should_trim_alpha_bounds(
            AlphaBounds {
                min_x: 3,
                min_y: 2,
                max_x: 5,
                max_y: 5,
            },
            10,
            10
        ));
        // Margin of 1 on all sides -> do NOT trim (threshold is 2).
        assert!(!should_trim_alpha_bounds(
            AlphaBounds {
                min_x: 1,
                min_y: 1,
                max_x: 9,
                max_y: 9,
            },
            10,
            10
        ));
        // Margin of 2 on right edge only -> trim.
        assert!(should_trim_alpha_bounds(
            AlphaBounds {
                min_x: 0,
                min_y: 0,
                max_x: 8,
                max_y: 10,
            },
            10,
            10
        ));
        // Fully transparent -> None.
        assert_eq!(find_alpha_bounds_in_pixels(&[0u8; 4 * 4 * 4], 4, 4), None);
    }

    #[test]
    fn downsample_2x_and_decode_roundtrip() -> Result<(), RasterExportError> {
        let pixels = solid_premul(8, 6, [120, 60, 30, 255]);
        let png = finish_raster_export(
            &pixels,
            8,
            6,
            4,
            3,
            DocumentColorSpace::Srgb,
            RasterExportOptions::default(),
        )?;
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (4, 3));
        assert_eq!(&decoded.data[0..4], &[120, 60, 30, 255]);
        Ok(())
    }

    #[test]
    fn direct_1x_fast_path_preserves_pixels() -> Result<(), RasterExportError> {
        let pixels = solid_premul(5, 4, [10, 200, 150, 255]);
        let png = finish_raster_export(
            &pixels,
            5,
            4,
            5,
            4,
            DocumentColorSpace::Srgb,
            RasterExportOptions::default(),
        )?;
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (5, 4));
        assert_eq!(&decoded.data[0..4], &[10, 200, 150, 255]);
        Ok(())
    }

    #[test]
    fn trim_transparent_crops_when_inset_at_least_two() -> Result<(), RasterExportError> {
        // 16x16 at 2x -> 8x8 output, with opaque 4x4 square in the middle (2..6, 2..6 at 1x).
        let mut pixels = vec![0u8; 16 * 16 * 4];
        for y in 4..12 {
            for x in 4..12 {
                let idx = (y * 16 + x) * 4;
                pixels[idx..idx + 4].copy_from_slice(&[20, 40, 220, 255]);
            }
        }
        let png = finish_raster_export(
            &pixels,
            16,
            16,
            8,
            8,
            DocumentColorSpace::Srgb,
            RasterExportOptions {
                format: RasterFormat::Png,
                quality: 100,
                trim_transparent: true,
            },
        )?;
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (4, 4));
        assert_eq!(&decoded.data[0..4], &[20, 40, 220, 255]);
        Ok(())
    }

    #[test]
    fn trim_transparent_1x_does_not_crop_when_inset_one() -> Result<(), RasterExportError> {
        // 6x6 at 1x with 4x4 opaque center (1..5, 1..5): margin is 1 on every side.
        let mut pixels = vec![0u8; 6 * 6 * 4];
        for y in 1..5 {
            for x in 1..5 {
                let idx = (y * 6 + x) * 4;
                pixels[idx..idx + 4].copy_from_slice(&[200, 100, 50, 255]);
            }
        }
        let png = finish_raster_export(
            &pixels,
            6,
            6,
            6,
            6,
            DocumentColorSpace::Srgb,
            RasterExportOptions {
                format: RasterFormat::Png,
                quality: 100,
                trim_transparent: true,
            },
        )?;
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (6, 6));
        Ok(())
    }

    #[test]
    fn thumbnail_and_display_p3_encode_valid_png() -> Result<(), RasterExportError> {
        let pixels = solid_premul(8, 8, [255, 0, 0, 255]);
        let png = finish_thumbnail_export(
            &pixels,
            8,
            8,
            4,
            4,
            DocumentColorSpace::DisplayP3,
            ThumbnailExportOptions::default(),
        )?;
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (4, 4));
        Ok(())
    }

    #[test]
    fn encode_rgba_png_roundtrips() -> Result<(), RasterExportError> {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 128, 64, 32, 128,
            ],
        };
        let png = encode_rgba_png(&img)?;
        let decoded = decode_png(&png)?;
        assert_eq!(decoded, img);
        Ok(())
    }

    #[test]
    fn rejects_invalid_dimensions_and_buffer_size() {
        assert!(matches!(
            finish_raster_export(
                &[],
                0,
                4,
                0,
                2,
                DocumentColorSpace::Srgb,
                RasterExportOptions::default()
            ),
            Err(RasterExportError::InvalidDimensions { .. })
        ));
        assert!(matches!(
            finish_raster_export(
                &[0u8; 8],
                2,
                2,
                1,
                1,
                DocumentColorSpace::Srgb,
                RasterExportOptions::default()
            ),
            Err(RasterExportError::PixelBufferLength {
                expected: 16,
                actual: 8
            })
        ));
    }

    fn parse_webp_chunks(bytes: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        assert!(bytes.len() >= 12);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");
        let mut chunks = Vec::new();
        let mut pos = 12;
        while pos + 8 <= bytes.len() {
            let fourcc = [bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]];
            let size = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            let payload = bytes[pos + 8..pos + 8 + size].to_vec();
            chunks.push((fourcc, payload));
            pos += 8 + size + (size & 1);
        }
        chunks
    }

    #[test]
    fn webp160_reports_exact_version_0x010600() {
        assert_eq!(
            webp160::encoder_version(),
            webp160::EXPECTED_ENCODER_VERSION
        );
        assert_eq!(webp160::encoder_version(), 0x010600);
    }

    #[test]
    fn webp160_matches_recorded_ts_bytes_exactly() -> Result<(), RasterExportError> {
        let fixtures_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures");
        let cases = [
            ("export_image/rand_1", "rand_1.ts.png", "rand_1.ts.webp"),
            ("export_image/rand_5", "rand_2.ts.png", "rand_5.ts.webp"),
            ("export_image/rand_8", "rand_8.ts.png", "rand_8.ts.webp"),
        ];

        for (label, png_file, webp_file) in cases {
            let ts_png = std::fs::read(fixtures_dir.join(png_file))
                .unwrap_or_else(|e| panic!("failed to read {png_file}: {e}"));
            let ts_webp = std::fs::read(fixtures_dir.join(webp_file))
                .unwrap_or_else(|e| panic!("failed to read {webp_file}: {e}"));

            let decoded = decode_png(&ts_png)?;
            let info = ImageInfo::new(
                (decoded.width as i32, decoded.height as i32),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                Some(ColorSpace::new_srgb()),
            );
            let sk_img = images::raster_from_data(
                &info,
                Data::new_copy(&decoded.data),
                (decoded.width * 4) as usize,
            )
            .ok_or(RasterExportError::ImageCreation)?;

            let actual = encode_image(&sk_img, RasterFormat::Webp, 90)?;

            let act_chunks = parse_webp_chunks(&actual);
            let exp_chunks = parse_webp_chunks(&ts_webp);
            let act_tags: Vec<[u8; 4]> = act_chunks.iter().map(|(t, _)| *t).collect();
            let exp_tags: Vec<[u8; 4]> = exp_chunks.iter().map(|(t, _)| *t).collect();
            assert_eq!(act_tags, exp_tags, "{label}: RIFF chunk sequence mismatch");
            for ((tag, act_p), (_, exp_p)) in act_chunks.iter().zip(exp_chunks.iter()) {
                assert_eq!(
                    act_p,
                    exp_p,
                    "{label}: chunk {:?} payload mismatch (act={}B, exp={}B)",
                    std::str::from_utf8(tag),
                    act_p.len(),
                    exp_p.len()
                );
            }
            assert_eq!(actual, ts_webp, "{label}: full WebP bytes mismatch");
        }
        Ok(())
    }

    #[test]
    fn webp160_quality_100_uses_lossless_at_75() -> Result<(), RasterExportError> {
        // Non-uniform RGBA image with partial alpha and subtle gradients where lossy would differ.
        let mut pixels = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16u8 {
            for x in 0..16u8 {
                let a = if (x + y) % 5 == 0 { 128 } else { 255 };
                pixels.extend_from_slice(&[x.wrapping_mul(17), y.wrapping_mul(15), x ^ y, a]);
            }
        }
        let info = ImageInfo::new(
            (16, 16),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            Some(ColorSpace::new_srgb()),
        );
        let sk_img = images::raster_from_data(&info, Data::new_copy(&pixels), 16 * 4)
            .ok_or(RasterExportError::ImageCreation)?;

        let q100 = encode_image(&sk_img, RasterFormat::Webp, 100)?;
        let chunks = parse_webp_chunks(&q100);
        let tags: Vec<[u8; 4]> = chunks.iter().map(|(t, _)| *t).collect();
        assert_eq!(tags, vec![*b"VP8X", *b"ICCP", *b"VP8L"]);
        // VP8X flags: ICCP (0x20) | ALPHA (0x10) = 0x30.
        assert_eq!(chunks[0].1[0], 0x30);

        // Lossless must round-trip every opaque pixel bit-identically (Skia's decoder
        // premultiplies/unpremultiplies translucent pixels on read_pixels).
        let decoded = decode_png(&q100)?;
        assert_eq!((decoded.width, decoded.height), (16, 16));
        for (act, exp) in decoded
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pixels.as_chunks::<4>().0.iter())
        {
            assert_eq!(act[3], exp[3]);
            if exp[3] == 255 {
                assert_eq!(act, exp);
            }
        }

        // Lossy (quality 90) uses ALPH + VP8 , not VP8L.
        let q90 = encode_image(&sk_img, RasterFormat::Webp, 90)?;
        let q90_tags: Vec<[u8; 4]> = parse_webp_chunks(&q90)
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert_eq!(q90_tags, vec![*b"VP8X", *b"ICCP", *b"ALPH", *b"VP8 "]);

        // Quality > 100 follows CanvasKit's `quality >= 100` rule and matches quality 100.
        let q120 = encode_image(&sk_img, RasterFormat::Webp, 120)?;
        assert_eq!(q120, q100);

        // Opaque image with sRGB should set ICCP (0x20) without ALPHA (0x10).
        let opaque_pixels = solid_premul(8, 8, [42, 99, 200, 255]);
        let opaque_img = images::raster_from_data(
            &ImageInfo::new(
                (8, 8),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                Some(ColorSpace::new_srgb()),
            ),
            Data::new_copy(&opaque_pixels),
            8 * 4,
        )
        .ok_or(RasterExportError::ImageCreation)?;
        let opaque_webp = encode_image(&opaque_img, RasterFormat::Webp, 100)?;
        let opaque_chunks = parse_webp_chunks(&opaque_webp);
        assert_eq!(opaque_chunks[0].0, *b"VP8X");
        assert_eq!(opaque_chunks[0].1[0], 0x20);
        Ok(())
    }

    #[test]
    fn png_unpremul_matches_canvaskit_scalar_tie_breaks_and_f32_rounding()
    -> Result<(), RasterExportError> {
        // Premultiplied (c, a) cases verified against CanvasKit 0.41.1 WASM (`SKRP_CPU_SCALAR`):
        // - Exact .5 even-integer ties (where arm64 NEON `vcvtnq_u32_f32` rounds down to even):
        //   (65, 102) -> 163 (NEON: 162), (73, 102) -> 183 (NEON: 182),
        //   (23, 34) -> 173 (NEON: 172), (5, 6) -> 213 (NEON: 212), (28, 136) -> 53 (NEON: 52).
        // - f32 boundary cases where naive integer `(c * 255 + a / 2) / a` differs from CanvasKit:
        //   (1, 6) -> 42 (int: 43), (2, 12) -> 42 (int: 43),
        //   (1, 30) -> 8 (int: 9), (5, 30) -> 42 (int: 43), (15, 30) -> 127 (int: 128).
        // - Edge cases: alpha=0 -> 0, alpha=255 -> identity, c > a -> clamped to 255.
        let cases: &[([u8; 4], [u8; 4])] = &[
            ([65, 67, 73, 102], [163, 168, 183, 102]),
            ([23, 0, 34, 34], [173, 0, 255, 34]),
            ([5, 1, 6, 6], [213, 42, 255, 6]),
            ([28, 0, 136, 136], [53, 0, 255, 136]),
            ([2, 0, 12, 12], [42, 0, 255, 12]),
            ([1, 5, 15, 30], [8, 42, 127, 30]),
            ([123, 45, 67, 0], [0, 0, 0, 0]),
            ([12, 128, 254, 255], [12, 128, 254, 255]),
            ([200, 100, 50, 100], [255, 255, 128, 100]),
        ];
        let width = cases.len() as u32;
        let mut premul = Vec::with_capacity(cases.len() * 4);
        for (src, _) in cases {
            premul.extend_from_slice(src);
        }
        let png = finish_raster_export(
            &premul,
            width,
            1,
            width,
            1,
            DocumentColorSpace::Srgb,
            RasterExportOptions::default(),
        )?;
        let decoded = decode_png(&png)?;
        assert_eq!((decoded.width, decoded.height), (width, 1));
        for (idx, ((src, expected), actual)) in cases
            .iter()
            .zip(decoded.data.as_chunks::<4>().0.iter())
            .enumerate()
        {
            assert_eq!(
                actual, expected,
                "PNG pixel {idx} premul={src:?}: expected {expected:?}, got {actual:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn webp_premul_unpremul_matches_canvaskit_scalar() -> Result<(), RasterExportError> {
        let cases: &[([u8; 4], [u8; 4])] = &[
            ([65, 67, 73, 102], [163, 168, 183, 102]),
            ([23, 0, 34, 34], [173, 0, 255, 34]),
            ([5, 1, 6, 6], [213, 42, 255, 6]),
            ([28, 0, 136, 136], [53, 0, 255, 136]),
            ([1, 5, 15, 30], [8, 42, 127, 30]),
            ([123, 45, 67, 0], [0, 0, 0, 0]),
            ([12, 128, 254, 255], [12, 128, 254, 255]),
        ];
        let width = cases.len() as u32;
        let mut premul = Vec::with_capacity(cases.len() * 4);
        let mut expected_unpremul = Vec::with_capacity(cases.len() * 4);
        for (src, exp) in cases {
            premul.extend_from_slice(src);
            expected_unpremul.extend_from_slice(exp);
        }
        let unpremul_img = images::raster_from_data(
            &ImageInfo::new(
                (width as i32, 1),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                Some(ColorSpace::new_srgb()),
            ),
            Data::new_copy(&expected_unpremul),
            (width * 4) as usize,
        )
        .ok_or(RasterExportError::ImageCreation)?;

        for quality in [100_u32, 90_u32] {
            let webp_from_premul = finish_raster_export(
                &premul,
                width,
                1,
                width,
                1,
                DocumentColorSpace::Srgb,
                RasterExportOptions {
                    format: RasterFormat::Webp,
                    quality,
                    trim_transparent: false,
                },
            )?;
            let webp_from_unpremul = encode_image(&unpremul_img, RasterFormat::Webp, quality)?;
            assert_eq!(
                webp_from_premul, webp_from_unpremul,
                "WebP quality={quality} from Premul must match pre-unpremultiplied CanvasKit bytes"
            );
        }
        Ok(())
    }

    #[test]
    fn jpeg_keeps_premul_blend_on_black() -> Result<(), RasterExportError> {
        let premul = solid_premul(8, 8, [65, 65, 65, 102]);
        let jpg = finish_raster_export(
            &premul,
            8,
            8,
            8,
            8,
            DocumentColorSpace::Srgb,
            RasterExportOptions {
                format: RasterFormat::Jpg,
                quality: 100,
                trim_transparent: false,
            },
        )?;
        let decoded = decode_png(&jpg)?;
        assert_eq!(&decoded.data[0..4], &[65, 65, 65, 255]);
        Ok(())
    }
}
