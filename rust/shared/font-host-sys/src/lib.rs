//! Native shims for `core-font-host`: the `extern "C"` entry points of `src/shim.cpp` (the
//! HarfBuzz bundled with the Skia build, ADR-013) and `src/hb1500_shim.cc` (the vendored HarfBuzz
//! 15.0.0 subsetter, ADR-048), compiled by `build.rs`, and the safe wrappers `core-font-host`
//! calls. Every `unsafe` block in the font host lives in this crate.

#![deny(unsafe_code)]

use std::sync::Mutex;

/// The vendored HarfBuzz 15.0.0 is built with `HB_NO_MT` and `-fno-threadsafe-statics`
/// (`hb1500_shim.cc`, `build.rs`), so its static singletons, reference counts and lazy statics are
/// not synchronized: every call into that build is serialized through this one process-wide lock.
static HB1500_LOCK: Mutex<()> = Mutex::new(());

// SAFETY: `pd_hb1500_static_font_instance` and `pd_hb1500_free` are defined in
// `src/hb1500_shim.cc` with the `extern "C"` signatures below and linked into this crate by
// `build.rs`. Every call into them holds `HB1500_LOCK`, because the vendored build has no
// thread safety of its own. The shim copies its result into `malloc`'d memory reported through
// `out_data`/`out_len`, which the caller releases with `pd_hb1500_free`.
#[expect(
    unsafe_code,
    reason = "FFI to the vendored HarfBuzz 15.0.0 subsetter shim in src/hb1500_shim.cc"
)]
unsafe extern "C" {
    fn pd_hb1500_static_font_instance(
        data: *const u8,
        len: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        out_data: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;

    fn pd_hb1500_free(ptr: *mut u8);
}

// SAFETY: these four are defined in `src/shim.cpp` with the `extern "C"` signatures below and
// linked into this crate by `build.rs`. Each reads only the buffers and lengths its safe wrapper
// passes and writes at most the `out` capacity reported to it.
#[expect(
    unsafe_code,
    reason = "FFI to the HarfBuzz bundled with Skia through src/shim.cpp"
)]
unsafe extern "C" {
    /// Draws `glyph` of the font at `font_data` into `out` as `[kind, count, coords...]`
    /// doubles; returns the doubles written, or -1 when `capacity` cannot hold them.
    fn pd_hb_outline(
        font_data: *const u8,
        font_size: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        glyph: u32,
        out: *mut f64,
        capacity: usize,
    ) -> i64;

    /// The nominal glyph of `codepoint`, or 0 when the font has none.
    fn pd_hb_glyph_index(font_data: *const u8, font_size: usize, codepoint: u32) -> u32;

    /// The units per em of the font at `font_data`.
    fn pd_hb_upem(font_data: *const u8, font_size: usize) -> u32;

    /// Shapes UTF-16 `text` into `[glyph, cluster, advance, x_offset, y_offset]` tuples in font
    /// units; returns the glyph count, or -1 when `capacity` cannot hold them.
    fn pd_hb_shape(
        font_data: *const u8,
        font_size: usize,
        axis_tags: *const u32,
        axis_values: *const f32,
        axis_count: usize,
        has_direction: i32,
        rtl: i32,
        language: *const u8,
        feature_tags: *const u32,
        feature_values: *const u32,
        feature_starts: *const u32,
        feature_ends: *const u32,
        feature_count: usize,
        text: *const u16,
        text_length: usize,
        out: *mut f64,
        capacity: usize,
    ) -> i64;
}

/// Cuts `data` at `axis_tags`/`axis_values` by the vendored HarfBuzz 15.0.0 instancer, as
/// `staticFontInstance` asks (`text/font/instance.ts:38`). `None` when HarfBuzz cannot cut the
/// file or the axis arrays have different lengths. Calls into the vendored build are serialized
/// through `HB1500_LOCK`, because that build has no thread safety of its own.
pub fn static_font_instance(
    data: &[u8],
    axis_tags: &[u32],
    axis_values: &[f32],
) -> Option<Vec<u8>> {
    if axis_tags.len() != axis_values.len() {
        return None;
    }
    let _lock = HB1500_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut out_ptr: *mut u8 = std::ptr::null_mut();
    let mut out_len: usize = 0;

    #[expect(
        unsafe_code,
        reason = "FFI call into pd_hb1500_static_font_instance and copy+free of the returned buffer"
    )]
    // SAFETY: `data` is a valid byte slice; `axis_tags` and `axis_values` have equal length
    // `axis_tags.len()`; `out_ptr` and `out_len` are valid stack pointers. When the shim returns
    // 1, `out_ptr` points to `out_len` malloc'd bytes owned by the caller and freed via
    // `pd_hb1500_free`.
    let ok = unsafe {
        pd_hb1500_static_font_instance(
            data.as_ptr(),
            data.len(),
            axis_tags.as_ptr(),
            axis_values.as_ptr(),
            axis_tags.len(),
            &mut out_ptr,
            &mut out_len,
        )
    };
    if ok == 0 || out_ptr.is_null() || out_len == 0 {
        if !out_ptr.is_null() {
            #[expect(
                unsafe_code,
                reason = "freeing buffer returned by pd_hb1500_static_font_instance"
            )]
            // SAFETY: `out_ptr` was allocated by `std::malloc` inside
            // `pd_hb1500_static_font_instance`.
            unsafe {
                pd_hb1500_free(out_ptr);
            }
        }
        return None;
    }
    #[expect(
        unsafe_code,
        reason = "copying and freeing buffer returned by pd_hb1500_static_font_instance"
    )]
    // SAFETY: `ok != 0`, `out_ptr` is non-null and valid for `out_len` bytes allocated by
    // `std::malloc`; we copy the bytes into a `Vec<u8>` and immediately free `out_ptr`.
    let bytes = unsafe {
        let slice = std::slice::from_raw_parts(out_ptr, out_len);
        let owned = slice.to_vec();
        pd_hb1500_free(out_ptr);
        owned
    };
    Some(bytes)
}

/// Draws `glyph` of `font_data` at the design axes into `out` as `[kind, count, coords...]`
/// doubles; returns the doubles written, -1 when `out` cannot hold them, or -2 when the shim
/// cannot allocate. Returns -2 when the axis arrays have different lengths.
pub fn outline(
    font_data: &[u8],
    axis_tags: &[u32],
    axis_values: &[f32],
    glyph: u32,
    out: &mut [f64],
) -> i64 {
    if axis_tags.len() != axis_values.len() {
        return -2;
    }
    #[expect(
        unsafe_code,
        reason = "the C shim draws the outline; every pointer passed lives for the call"
    )]
    // SAFETY: `font_data` outlives the call, `axis_tags` and `axis_values` hold
    // `axis_tags.len()` entries, and `out` holds `out.len()` doubles the shim may write.
    unsafe {
        pd_hb_outline(
            font_data.as_ptr(),
            font_data.len(),
            axis_tags.as_ptr(),
            axis_values.as_ptr(),
            axis_tags.len(),
            glyph,
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

/// The nominal glyph of `codepoint` in `font_data`, or 0 when the font has none.
pub fn glyph_index(font_data: &[u8], codepoint: u32) -> u32 {
    #[expect(
        unsafe_code,
        reason = "the C shim reads the cmap; `font_data` outlives the call"
    )]
    // SAFETY: `font_data` outlives the call and the shim only reads it.
    unsafe {
        pd_hb_glyph_index(font_data.as_ptr(), font_data.len(), codepoint)
    }
}

/// The units per em of `font_data`.
pub fn upem(font_data: &[u8]) -> u32 {
    #[expect(
        unsafe_code,
        reason = "the C shim reads the font header; `font_data` outlives the call"
    )]
    // SAFETY: `font_data` outlives the call and the shim only reads it.
    unsafe {
        pd_hb_upem(font_data.as_ptr(), font_data.len())
    }
}

/// Shapes UTF-16 `text` of `font_data` at the design axes into
/// `[glyph, cluster, advance, x_offset, y_offset]` tuples in font units inside `out`; returns the
/// glyph count, -1 when `out` cannot hold them, or -2 when the shim cannot allocate. Returns -2
/// when the axis arrays differ in length or the four feature arrays are not the same length.
/// `language` is passed as a NUL-terminated UTF-8 string (bytes after an interior NUL are
/// dropped); an empty language is passed as null.
#[expect(
    clippy::too_many_arguments,
    reason = "one safe wrapper over the C shim call"
)]
pub fn shape(
    font_data: &[u8],
    axis_tags: &[u32],
    axis_values: &[f32],
    has_direction: bool,
    rtl: bool,
    language: Option<&str>,
    feature_tags: &[u32],
    feature_values: &[u32],
    feature_starts: &[u32],
    feature_ends: &[u32],
    text: &[u16],
    out: &mut [f64],
) -> i64 {
    let feature_count = feature_tags.len();
    if axis_tags.len() != axis_values.len()
        || feature_values.len() != feature_count
        || feature_starts.len() != feature_count
        || feature_ends.len() != feature_count
    {
        return -2;
    }
    let language = language
        .filter(|language| !language.is_empty())
        .map(|language| {
            let bytes = language.as_bytes();
            let end = bytes
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len());
            let mut owned = bytes[..end].to_vec();
            owned.push(0);
            owned
        });
    let language_ptr = language
        .as_ref()
        .map_or(std::ptr::null(), |bytes| bytes.as_ptr());
    #[expect(
        unsafe_code,
        reason = "the C shim shapes the segment; every pointer passed lives for the call"
    )]
    // SAFETY: `font_data`, `text`, `axis_tags`, `axis_values`, the feature arrays and the
    // language bytes outlive the call, they hold the lengths passed, and `out` holds `out.len()`
    // doubles the shim may write.
    unsafe {
        pd_hb_shape(
            font_data.as_ptr(),
            font_data.len(),
            axis_tags.as_ptr(),
            axis_values.as_ptr(),
            axis_tags.len(),
            i32::from(has_direction),
            i32::from(rtl),
            language_ptr,
            feature_tags.as_ptr(),
            feature_values.as_ptr(),
            feature_starts.as_ptr(),
            feature_ends.as_ptr(),
            feature_count,
            text.as_ptr(),
            text.len(),
            out.as_mut_ptr(),
            out.len(),
        )
    }
}

#[cfg(test)]
mod tests {
    // Links Skia's HarfBuzz into the test binary for `src/shim.cpp`'s undefined `hb_*` symbols.
    use skia_safe as _;

    use super::{pd_hb_outline, pd_hb_shape};

    #[test]
    #[expect(
        unsafe_code,
        reason = "calls the C shim directly with counts that force hb_malloc to fail"
    )]
    fn an_allocation_failure_returns_without_indexing_null() {
        let data: [u8; 0] = [];
        let tags = [0u32; 1];
        let values = [0.0f32; 1];
        let features = [0u32; 1];
        let mut out = [0.0f64; 8];
        // SAFETY: pointers are valid for their declared lengths; the huge counts are chosen so
        // the shim's hb_malloc fails before it reads past them.
        unsafe {
            assert_eq!(
                pd_hb_outline(
                    data.as_ptr(),
                    0,
                    tags.as_ptr(),
                    values.as_ptr(),
                    1usize << 50,
                    0,
                    out.as_mut_ptr(),
                    out.len(),
                ),
                -2
            );
            assert_eq!(
                pd_hb_shape(
                    data.as_ptr(),
                    0,
                    tags.as_ptr(),
                    values.as_ptr(),
                    0,
                    0,
                    0,
                    std::ptr::null(),
                    features.as_ptr(),
                    features.as_ptr(),
                    features.as_ptr(),
                    features.as_ptr(),
                    1usize << 50,
                    std::ptr::null(),
                    0,
                    out.as_mut_ptr(),
                    out.len(),
                ),
                -2
            );
        }
    }
}
