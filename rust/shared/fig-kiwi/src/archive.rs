//! `packages/fig/src/archive.ts` and the container half of `packages/kiwi/src/fig/parse.ts`: a
//! `.fig` file's parts with its Kiwi message still encoded.

use crate::container::{FIG_DATA_LIMITS, Kind, decompress_data, fig_file_kind, parse_chunks};
use crate::text::decode_utf8;
use crate::zip::{DEFAULT_ARCHIVE_LIMITS, read_verified_archive};

/// A named archive entry's bytes.
pub type Entry = (String, Vec<u8>);

/// `FigKiwiPayload`: a canvas's chunks, the data chunk decompressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Payload {
    pub schema_deflated: Vec<u8>,
    pub data_raw: Vec<u8>,
    /// The data chunk as it stands in the canvas.
    pub data_packed: Vec<u8>,
    pub version: u32,
    pub kind: Kind,
}

/// `FigArchiveParts`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArchiveParts {
    pub schema_deflated: Vec<u8>,
    pub data_raw: Vec<u8>,
    pub fig_kiwi_version: u32,
    pub kind: Kind,
    pub images: Vec<Entry>,
    pub fonts: Vec<Entry>,
    pub fonts_json: Option<String>,
    pub thumbnail_png: Option<Vec<u8>>,
    pub meta_json: Option<String>,
}

/// `isPNG`.
pub fn is_png(bytes: &[u8]) -> bool {
    sg_images::image_header(bytes).is_some_and(|(kind, _, _)| kind == "image/png")
}

/// `parseFigKiwiContainer`: `None` for data that is no canvas or holds fewer than two chunks.
pub fn parse_container(data: &[u8]) -> Result<Option<Payload>, String> {
    let Some(kind) = fig_file_kind(data) else {
        return Ok(None);
    };
    if data.len() < 12 {
        return Err("RangeError: Offset is outside the bounds of the DataView".into());
    }
    let version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let mut offset = 12;
    let mut chunks: Vec<&[u8]> = Vec::new();
    while offset < data.len() {
        if offset + 4 > data.len() {
            break;
        }
        let len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;
        if offset + len > data.len() {
            return Err(format!(
                "Corrupted .fig file: chunk at offset {} declares length {len} but only {} bytes remain",
                offset - 4,
                data.len() - offset
            ));
        }
        chunks.push(&data[offset..offset + len]);
        offset += len;
    }
    if chunks.len() < 2 {
        return Ok(None);
    }
    Ok(Some(Payload {
        schema_deflated: chunks[0].to_vec(),
        data_raw: decompress_data(chunks[1], &FIG_DATA_LIMITS)?,
        data_packed: chunks[1].to_vec(),
        version,
        kind,
    }))
}

fn is_likely_asset(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".json")
}

/// `findCanvasData`: `canvas.fig`, else `canvas`, else the largest entry that is no asset.
pub fn find_canvas_data(entries: &[Entry]) -> Option<&[u8]> {
    let named = |name: &str| entries.iter().find(|(n, _)| n == name).map(|(_, d)| d);
    if let Some(data) = named("canvas.fig").or_else(|| named("canvas")) {
        return Some(data);
    }
    let mut largest: Option<&Vec<u8>> = None;
    for (name, data) in entries {
        if is_likely_asset(name) {
            continue;
        }
        if largest.is_none_or(|l| data.len() > l.len()) {
            largest = Some(data);
        }
    }
    largest.map(Vec::as_slice)
}

fn canvas_parts(canvas: &[u8]) -> Result<Payload, String> {
    parse_container(canvas)?.ok_or_else(|| "Invalid fig-kiwi container".to_owned())
}

/// What a file holds beside its canvas.
#[derive(Default)]
pub(crate) struct Assets {
    pub images: Vec<Entry>,
    pub fonts: Vec<Entry>,
    pub fonts_json: Option<String>,
    pub thumbnail_png: Option<Vec<u8>>,
    pub meta_json: Option<String>,
}

impl Assets {
    /// Images are most of many files, so an entry moves to where it is kept. Of two entries with
    /// one name, the first counts.
    pub fn of(entries: Vec<Entry>) -> Assets {
        let mut assets = Assets::default();
        for (name, data) in entries {
            if let Some(image) = name.strip_prefix("images/") {
                if !image.is_empty() {
                    assets.images.push((image.to_owned(), data));
                }
            } else if let Some(font) = name.strip_prefix("fonts/") {
                if !font.is_empty() {
                    assets.fonts.push((font.to_owned(), data));
                }
            } else if name == "fonts.json" {
                assets.fonts_json.get_or_insert_with(|| decode_utf8(&data));
            } else if name == "thumbnail.png" {
                assets.thumbnail_png.get_or_insert(data);
            } else if name == "meta.json" {
                assets.meta_json.get_or_insert_with(|| decode_utf8(&data));
            }
        }
        assets
    }
}

/// `readFigArchiveParts` of a `.fig` file's bytes.
pub fn read_fig_archive_parts(bytes: &[u8]) -> Result<ArchiveParts, String> {
    if let Some(chunks) = parse_chunks(bytes)? {
        let thumbnail_png = chunks[2..]
            .iter()
            .find(|chunk| is_png(chunk))
            .map(|chunk| chunk.to_vec());
        let payload = canvas_parts(bytes)?;
        return Ok(ArchiveParts {
            schema_deflated: payload.schema_deflated,
            data_raw: payload.data_raw,
            fig_kiwi_version: payload.version,
            kind: payload.kind,
            images: Vec::new(),
            fonts: Vec::new(),
            fonts_json: None,
            thumbnail_png,
            meta_json: None,
        });
    }
    let entries = read_verified_archive(bytes, &DEFAULT_ARCHIVE_LIMITS)?;
    let Some(canvas_data) = find_canvas_data(&entries) else {
        return Err(format!(
            "No canvas data found in .fig file. Entries: {}",
            entries
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    let payload = canvas_parts(canvas_data)?;
    let assets = Assets::of(entries);
    Ok(ArchiveParts {
        schema_deflated: payload.schema_deflated,
        data_raw: payload.data_raw,
        fig_kiwi_version: payload.version,
        kind: payload.kind,
        images: assets.images,
        fonts: assets.fonts,
        fonts_json: assets.fonts_json,
        thumbnail_png: assets.thumbnail_png,
        meta_json: assets.meta_json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(names: &[(&str, usize)]) -> Vec<Entry> {
        names
            .iter()
            .map(|(name, size)| ((*name).to_owned(), vec![0; *size]))
            .collect()
    }

    #[test]
    fn finds_the_canvas_by_name_then_by_size() {
        let named = entries(&[("a", 9), ("canvas.fig", 1)]);
        assert_eq!(find_canvas_data(&named).map(<[u8]>::len), Some(1));
        let by_size = entries(&[("a", 2), ("b.png", 50), ("c", 7), ("d", 7)]);
        assert_eq!(find_canvas_data(&by_size).map(<[u8]>::len), Some(7));
        assert!(find_canvas_data(&entries(&[("meta.json", 4)])).is_none());
    }

    #[test]
    fn the_first_of_two_entries_with_one_name_counts() {
        let entry = |name: &str, data: &str| (name.to_owned(), data.as_bytes().to_vec());
        let assets = Assets::of(vec![
            entry("canvas.fig", "canvas"),
            entry("images/", ""),
            entry("images/a", "one"),
            entry("meta.json", "first"),
            entry("images/a", "two"),
            entry("meta.json", "second"),
            entry("fonts/f.ttf", "font"),
            entry("thumbnail.png", "png"),
        ]);
        assert_eq!(assets.images, [entry("a", "one"), entry("a", "two")]);
        assert_eq!(assets.fonts, [entry("f.ttf", "font")]);
        assert_eq!(assets.meta_json.as_deref(), Some("first"));
        assert_eq!(assets.thumbnail_png.as_deref(), Some(&b"png"[..]));
        assert_eq!(assets.fonts_json, None);
    }
}
