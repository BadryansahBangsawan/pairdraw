//! `text/font/harfbuzz.ts`'s `glyphCommands`: a glyph's outline as HarfBuzz draws it, in font
//! units, through the shim beside this module. The decoration ink reads the same outline the TS
//! reads, so its underlines break where the TS breaks them.

use core_font_host::Faces;

/// One command of a glyph's outline, in font units: `kind` 0 close, 1 move, 2 line, 3
/// quadratic, 4 cubic; `count` coordinates used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineCommand {
    pub kind: u8,
    pub count: u8,
    pub coords: [f64; 6],
}

#[expect(
    unsafe_code,
    reason = "HarfBuzz's outlines are what the TS ink reads, and the C shim is the only way to them"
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
}

/// A four-character axis tag as HarfBuzz reads it.
fn tag_of(axis: &str) -> u32 {
    let bytes = axis.as_bytes();
    let at = |index: usize| u32::from(*bytes.get(index).unwrap_or(&b' '));
    (at(0) << 24) | (at(1) << 16) | (at(2) << 8) | at(3)
}

/// `glyphCommands`' outline: `glyph_id` of the face drawn from `family`'s `style` file, at the
/// design axes `variations` set, in font units.
#[expect(
    unsafe_code,
    reason = "the C shim draws the outline; every pointer passed lives for the call"
)]
pub fn glyph_outline(
    faces: &Faces,
    family: &str,
    style: &str,
    variations: &[(String, f64)],
    glyph_id: u16,
) -> Option<Vec<OutlineCommand>> {
    let data = faces.loaded_data(family, style)?;
    let tags: Vec<u32> = variations.iter().map(|(axis, _)| tag_of(axis)).collect();
    let values: Vec<f32> = variations.iter().map(|(_, value)| *value as f32).collect();
    let mut capacity = 2048usize;
    loop {
        let mut out = vec![0.0_f64; capacity];
        // SAFETY: `data` outlives the call, `tags` and `values` hold `tags.len()` entries, and
        // `out` holds `capacity` doubles the shim may write.
        let written = unsafe {
            pd_hb_outline(
                data.as_ptr(),
                data.len(),
                tags.as_ptr(),
                values.as_ptr(),
                tags.len(),
                u32::from(glyph_id),
                out.as_mut_ptr(),
                capacity,
            )
        };
        if written < 0 {
            if capacity >= 1 << 20 {
                return None;
            }
            capacity <<= 1;
            continue;
        }
        let mut commands = Vec::new();
        let mut at = 0usize;
        while at + 2 <= written as usize {
            let kind = out[at] as u8;
            let count = out[at + 1] as usize;
            at += 2;
            let mut coords = [0.0_f64; 6];
            for (index, coord) in coords.iter_mut().take(count.min(6)).enumerate() {
                *coord = *out.get(at + index)?;
            }
            at += count;
            commands.push(OutlineCommand {
                kind,
                count: count.min(6) as u8,
                coords,
            });
        }
        return Some(commands);
    }
}
