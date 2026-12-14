//! WebP encoder backed by vendored libwebp 1.6.0 (ADR-046).
//!
//! Calls libwebp 1.6.0 identically to Skia's `SkWebpEncoderImpl` and CanvasKit's
//! `canvaskit_bindings.cpp:1054-1062` so WebP bytes match CanvasKit 0.41.1 from the same pixels.

use std::ffi::c_int;
use std::ptr;
use std::slice;
use std::sync::OnceLock;

use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, ColorSpace, ColorType, Data, Image, ImageInfo, images, webp_encoder};

use crate::{DocumentColorSpace, RasterExportError};

/// Expected libwebp 1.6.0 encoder version (`(1 << 16) | (6 << 8) | 0`).
#[cfg(test)]
pub(crate) const EXPECTED_ENCODER_VERSION: i32 = 0x010600;

const VP8X_FLAG_ALPHA: u8 = 0x10;
const VP8X_FLAG_ICCP: u8 = 0x20;

#[expect(
    unsafe_code,
    reason = "FFI declarations for vendored libwebp 1.6.0 shim"
)]
unsafe extern "C" {
    #[cfg(test)]
    fn pd_webp160_encoder_version() -> c_int;
    fn pd_webp160_encode_rgba(
        rgba: *const u8,
        width: c_int,
        height: c_int,
        stride: c_int,
        quality: f32,
        lossless: c_int,
        method: c_int,
        out_data: *mut *mut u8,
        out_size: *mut usize,
    ) -> c_int;
    fn pd_webp160_free(ptr: *mut u8);
}

/// Returns the vendored libwebp encoder version (`0x010600` for 1.6.0).
#[cfg(test)]
#[expect(
    unsafe_code,
    reason = "FFI call to vendored libwebp 1.6.0 version query"
)]
pub(crate) fn encoder_version() -> i32 {
    // SAFETY: Pure C function returning a compile-time constant integer.
    unsafe { pd_webp160_encoder_version() }
}

/// Encodes unpremultiplied RGBA8888 pixels with libwebp 1.6.0 using `SkWebpEncoderImpl` and
/// CanvasKit's option mapping (`quality >= 100` -> lossless at quality 75, method 0;
/// `quality < 100` -> lossy at `quality`, method 3).
#[expect(
    unsafe_code,
    reason = "FFI call to vendored libwebp 1.6.0 encoder shim"
)]
pub(crate) fn encode_rgba_raw(
    rgba: &[u8],
    width: u32,
    height: u32,
    quality: u32,
) -> Result<Vec<u8>, RasterExportError> {
    let w_i32 =
        i32::try_from(width).map_err(|_| RasterExportError::InvalidDimensions { width, height })?;
    let h_i32 = i32::try_from(height)
        .map_err(|_| RasterExportError::InvalidDimensions { width, height })?;
    let stride = w_i32
        .checked_mul(4)
        .ok_or(RasterExportError::InvalidDimensions { width, height })?;
    let expected = usize::try_from(stride)
        .ok()
        .and_then(|s| s.checked_mul(height as usize))
        .ok_or(RasterExportError::InvalidDimensions { width, height })?;
    if rgba.len() < expected {
        return Err(RasterExportError::PixelBufferLength {
            expected,
            actual: rgba.len(),
        });
    }

    // CanvasKit option mapping (`modules/canvaskit/canvaskit_bindings.cpp:1054-1062`)
    // and `SkWebpEncoderImpl.cpp:79-89`.
    let (lossless, webp_quality, method) = if quality >= 100 {
        (1_i32, 75.0_f32, 0_i32)
    } else {
        (0_i32, quality as f32, 3_i32)
    };

    let mut out_ptr: *mut u8 = ptr::null_mut();
    let mut out_size: usize = 0;

    // SAFETY: `rgba` is valid for at least `stride * height` bytes, `out_ptr` and `out_size`
    // are valid stack pointers, and on success `out_ptr` is allocated by libwebp and freed via
    // `pd_webp160_free` immediately after copying into a `Vec<u8>`.
    let ok = unsafe {
        pd_webp160_encode_rgba(
            rgba.as_ptr(),
            w_i32,
            h_i32,
            stride,
            webp_quality,
            lossless,
            method,
            &raw mut out_ptr,
            &raw mut out_size,
        )
    };
    if ok == 0 || out_ptr.is_null() {
        if !out_ptr.is_null() {
            // SAFETY: Allocated by libwebp's `WebPMemoryWriter`.
            unsafe { pd_webp160_free(out_ptr) };
        }
        return Err(RasterExportError::EncodeFailed);
    }

    // SAFETY: `pd_webp160_encode_rgba` succeeded and returned a valid buffer of `out_size` bytes.
    let bytes = unsafe { slice::from_raw_parts(out_ptr, out_size) }.to_vec();
    // SAFETY: Buffer was allocated by libwebp's `WebPMemoryWriter` and is no longer referenced.
    unsafe { pd_webp160_free(out_ptr) };

    Ok(bytes)
}

/// Encodes a Skia `Image` to WebP using libwebp 1.6.0, matching `SkWebpEncoderImpl` (including
/// unpremultiplied RGBA conversion and `VP8X` + `ICCP` chunk muxing for the image's color space).
pub(crate) fn encode_skia_image(image: &Image, quality: u32) -> Result<Vec<u8>, RasterExportError> {
    let w_i32 = image.width();
    let h_i32 = image.height();
    let width = u32::try_from(w_i32).map_err(|_| RasterExportError::InvalidDimensions {
        width: 0,
        height: 0,
    })?;
    let height = u32::try_from(h_i32)
        .map_err(|_| RasterExportError::InvalidDimensions { width, height: 0 })?;
    if width == 0 || height == 0 {
        return Err(RasterExportError::InvalidDimensions { width, height });
    }

    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or(RasterExportError::InvalidDimensions { width, height })?;
    let buf_len = row_bytes
        .checked_mul(height as usize)
        .ok_or(RasterExportError::InvalidDimensions { width, height })?;

    let color_space = image.color_space();
    let info = ImageInfo::new(
        (w_i32, h_i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        color_space.clone(),
    );
    let mut rgba = vec![0u8; buf_len];
    if !image.read_pixels(&info, &mut rgba, row_bytes, (0, 0), CachingHint::Allow) {
        return Err(RasterExportError::PixelReadFailed);
    }

    let raw = encode_rgba_raw(&rgba, width, height, quality)?;

    let icc = color_space.as_ref().and_then(icc_profile_for_color_space);
    match icc {
        Some(icc_bytes) if !icc_bytes.is_empty() => mux_iccp(&raw, width, height, &icc_bytes),
        _ => Ok(raw),
    }
}

/// Returns Skia's `SkWriteICCProfile` bytes for `color_space`, caching sRGB and Display P3.
fn icc_profile_for_color_space(color_space: &ColorSpace) -> Option<Vec<u8>> {
    static SRGB_ICC: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    static DISPLAY_P3_ICC: OnceLock<Option<Vec<u8>>> = OnceLock::new();

    if color_space.is_srgb() {
        return SRGB_ICC
            .get_or_init(|| extract_skia_icc_chunk(&ColorSpace::new_srgb()))
            .clone();
    }
    let p3 = DocumentColorSpace::DisplayP3.to_skia();
    if *color_space == p3 {
        return DISPLAY_P3_ICC
            .get_or_init(|| extract_skia_icc_chunk(&p3))
            .clone();
    }
    extract_skia_icc_chunk(color_space)
}

/// Extracts the exact `ICCP` chunk that Skia's `SkWriteICCProfile` writes for `color_space`
/// by encoding a 1×1 raster image through `skia_safe::webp_encoder`.
fn extract_skia_icc_chunk(color_space: &ColorSpace) -> Option<Vec<u8>> {
    let info = ImageInfo::new(
        (1, 1),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        Some(color_space.clone()),
    );
    let img = images::raster_from_data(&info, Data::new_copy(&[0, 0, 0, 255]), 4)?;
    let encoded = webp_encoder::encode_image(None, &img, &webp_encoder::Options::default())?;
    let bytes = encoded.as_bytes();
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let fourcc = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(size)?;
        if payload_end > bytes.len() {
            return None;
        }
        if fourcc == b"ICCP" {
            return Some(bytes[payload_start..payload_end].to_vec());
        }
        pos = payload_end + (size & 1);
    }
    None
}

/// Muxes an `ICCP` chunk into a single-frame WebP RIFF container from `WebPEncode`,
/// producing the exact `VP8X` + `ICCP` + image chunks layout that `WebPMuxAssemble` writes.
pub(crate) fn mux_iccp(
    raw_webp: &[u8],
    width: u32,
    height: u32,
    icc: &[u8],
) -> Result<Vec<u8>, RasterExportError> {
    if raw_webp.len() < 12 || &raw_webp[0..4] != b"RIFF" || &raw_webp[8..12] != b"WEBP" {
        return Err(RasterExportError::EncodeFailed);
    }
    if width == 0 || height == 0 || width > (1 << 24) || height > (1 << 24) {
        return Err(RasterExportError::InvalidDimensions { width, height });
    }

    let mut has_alpha = false;
    let mut image_chunks: Vec<([u8; 4], &[u8])> = Vec::with_capacity(2);
    let mut pos = 12;
    while pos + 8 <= raw_webp.len() {
        let fourcc: [u8; 4] = [
            raw_webp[pos],
            raw_webp[pos + 1],
            raw_webp[pos + 2],
            raw_webp[pos + 3],
        ];
        let size = u32::from_le_bytes([
            raw_webp[pos + 4],
            raw_webp[pos + 5],
            raw_webp[pos + 6],
            raw_webp[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start
            .checked_add(size)
            .ok_or(RasterExportError::EncodeFailed)?;
        if payload_end > raw_webp.len() {
            return Err(RasterExportError::EncodeFailed);
        }
        let payload = &raw_webp[payload_start..payload_end];
        match &fourcc {
            b"VP8X" => {
                if !payload.is_empty() && (payload[0] & VP8X_FLAG_ALPHA) != 0 {
                    has_alpha = true;
                }
            }
            b"ALPH" => {
                has_alpha = true;
                image_chunks.push((fourcc, payload));
            }
            b"VP8L" => {
                // VP8L bitstream header: byte 0 = 0x2f signature; bit 28 of the 32-bit LE word
                // at bytes 1..5 (i.e. bit 4 of byte 4) is `alpha_is_used`.
                if payload.len() >= 5 && (payload[4] & 0x10) != 0 {
                    has_alpha = true;
                }
                image_chunks.push((fourcc, payload));
            }
            _ => {
                image_chunks.push((fourcc, payload));
            }
        }
        pos = payload_end + (size & 1);
    }

    let mut out = Vec::with_capacity(raw_webp.len() + icc.len() + 32);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(b"WEBP");

    // VP8X chunk (10 bytes): flags (4B LE), width-1 (3B LE), height-1 (3B LE).
    let flags = VP8X_FLAG_ICCP | if has_alpha { VP8X_FLAG_ALPHA } else { 0 };
    let w_minus_1 = width - 1;
    let h_minus_1 = height - 1;
    let vp8x_payload = [
        flags,
        0,
        0,
        0,
        (w_minus_1 & 0xff) as u8,
        ((w_minus_1 >> 8) & 0xff) as u8,
        ((w_minus_1 >> 16) & 0xff) as u8,
        (h_minus_1 & 0xff) as u8,
        ((h_minus_1 >> 8) & 0xff) as u8,
        ((h_minus_1 >> 16) & 0xff) as u8,
    ];
    write_riff_chunk(&mut out, *b"VP8X", &vp8x_payload)?;
    write_riff_chunk(&mut out, *b"ICCP", icc)?;
    for (fourcc, payload) in image_chunks {
        write_riff_chunk(&mut out, fourcc, payload)?;
    }

    let riff_size =
        u32::try_from(out.len().saturating_sub(8)).map_err(|_| RasterExportError::EncodeFailed)?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());

    Ok(out)
}

fn write_riff_chunk(
    out: &mut Vec<u8>,
    fourcc: [u8; 4],
    payload: &[u8],
) -> Result<(), RasterExportError> {
    let size = u32::try_from(payload.len()).map_err(|_| RasterExportError::EncodeFailed)?;
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() & 1 == 1 {
        out.push(0);
    }
    Ok(())
}
