//! `renameFigArchive` (`packages/fig/src/archive.ts:265`) and `encodeFigFilePayload`
//! (`packages/core/src/io/formats/fig/export/payload.ts:50`).

use fig_kiwi::container::parse_chunks;
use fig_kiwi::text::decode_utf8;
use fig_kiwi::write::{ZipFile, write_zip_at};
use fig_kiwi::zip::{DEFAULT_ARCHIVE_LIMITS, read_archive_entry, read_verified_archive};
use js_json::{Json, parse, stringify};

/// `FIG_FILE_PAYLOAD_VERSION` (`payload.ts:23`).
pub const FIG_FILE_PAYLOAD_VERSION: u32 = 1;

/// `FigFileEntry`.
pub struct FigFileEntry<'a> {
    pub name: &'a str,
    pub data: &'a [u8],
}

/// `FigFilePayloadParts`.
pub struct FigFilePayloadParts<'a> {
    pub schema_deflated: &'a [u8],
    pub kiwi_data: &'a [u8],
    pub thumbnail_png: &'a [u8],
    pub meta_json: &'a str,
    pub images: &'a [FigFileEntry<'a>],
    pub fonts: &'a [FigFileEntry<'a>],
    pub fonts_json: &'a str,
}

/// `encodeFigFilePayload(parts)` (`packages/core/src/io/formats/fig/export/payload.ts:50`).
pub fn encode_fig_file_payload(parts: &FigFilePayloadParts<'_>) -> Vec<u8> {
    let meta = parts.meta_json.as_bytes();
    let fonts_json = parts.fonts_json.as_bytes();
    let mut total = 4 + 4 + meta.len() + 4 + fonts_json.len();
    total += 4 + parts.schema_deflated.len();
    total += 4 + parts.kiwi_data.len();
    total += 4 + parts.thumbnail_png.len();
    total += 4;
    for entry in parts.images {
        total += 4 + entry.name.len() + 4 + entry.data.len();
    }
    total += 4;
    for entry in parts.fonts {
        total += 4 + entry.name.len() + 4 + entry.data.len();
    }

    let mut out = Vec::with_capacity(total);
    let push_u32 = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes());
    let push_raw = |out: &mut Vec<u8>, bytes: &[u8]| {
        push_u32(out, bytes.len() as u32);
        out.extend_from_slice(bytes);
    };

    push_u32(&mut out, FIG_FILE_PAYLOAD_VERSION);
    push_raw(&mut out, meta);
    push_raw(&mut out, fonts_json);
    push_raw(&mut out, parts.schema_deflated);
    push_raw(&mut out, parts.kiwi_data);
    push_raw(&mut out, parts.thumbnail_png);
    push_u32(&mut out, parts.images.len() as u32);
    for entry in parts.images {
        push_raw(&mut out, entry.name.as_bytes());
        push_raw(&mut out, entry.data);
    }
    push_u32(&mut out, parts.fonts.len() as u32);
    for entry in parts.fonts {
        push_raw(&mut out, entry.name.as_bytes());
        push_raw(&mut out, entry.data);
    }
    out
}

/// Whether [`rename_fig_archive`] can name the file: its `meta.json` holds a name. The rest of the
/// archive stays unread, so the answer costs nothing however large it is.
pub fn holds_file_name(bytes: &[u8]) -> Result<bool, String> {
    if parse_chunks(bytes)?.is_some() {
        return Ok(false);
    }
    let Some(meta) = read_archive_entry(bytes, &DEFAULT_ARCHIVE_LIMITS, "meta.json")? else {
        return Ok(false);
    };
    let meta: Vec<u16> = decode_utf8(&meta).encode_utf16().collect();
    let Some(Json::Obj(ref entries)) = parse(&meta) else {
        return Ok(false);
    };
    let name: Vec<u16> = "file_name".encode_utf16().collect();
    Ok(entries
        .iter()
        .find(|(key, _)| *key == name)
        .is_some_and(|(_, value)| matches!(value, Json::Str(_))))
}

/// `renameFigArchive(bytes, fileName)` (`packages/fig/src/archive.ts:265`).
pub fn rename_fig_archive(bytes: &[u8], file_name: &str) -> Result<Option<Vec<u8>>, String> {
    rename_fig_archive_at(
        bytes,
        file_name,
        fig_kiwi::write::DEFAULT_DOS_TIME,
        fig_kiwi::write::DEFAULT_DOS_DATE,
    )
}

/// `renameFigArchive` with the DOS time and date `fflate` would derive from its clock.
pub fn rename_fig_archive_at(
    bytes: &[u8],
    file_name: &str,
    dos_time: u16,
    dos_date: u16,
) -> Result<Option<Vec<u8>>, String> {
    if parse_chunks(bytes)?.is_some() {
        return Ok(None);
    }
    let stored = read_verified_archive(bytes, &DEFAULT_ARCHIVE_LIMITS)?;
    let Some((_, meta_bytes)) = stored.iter().find(|(name, _)| name == "meta.json") else {
        return Ok(None);
    };
    let meta_text = decode_utf8(meta_bytes);
    let meta_units: Vec<u16> = meta_text.encode_utf16().collect();
    let Some(mut parsed) = parse(&meta_units) else {
        return Ok(None);
    };
    let Json::Obj(ref mut entries) = parsed else {
        return Ok(None);
    };
    let key_u16: Vec<u16> = "file_name".encode_utf16().collect();
    let Some((_, current)) = entries.iter().find(|(k, _)| *k == key_u16) else {
        return Ok(None);
    };
    let Json::Str(current_units) = current else {
        return Ok(None);
    };
    let new_units: Vec<u16> = file_name.encode_utf16().collect();
    if *current_units == new_units {
        return Ok(Some(bytes.to_vec()));
    }
    for (k, v) in entries.iter_mut() {
        if *k == key_u16 {
            *v = Json::Str(new_units.clone());
        }
    }
    let new_meta = String::from_utf16_lossy(&stringify(&parsed));
    let files: Vec<ZipFile> = stored
        .into_iter()
        .map(|(name, data)| {
            if name == "meta.json" {
                ZipFile {
                    name,
                    data: new_meta.as_bytes().to_vec(),
                    stored: false,
                }
            } else {
                ZipFile {
                    name,
                    data,
                    stored: true,
                }
            }
        })
        .collect();
    Ok(Some(write_zip_at(&files, dos_time, dos_date)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_is_found_as_the_renaming_finds_it() {
        let zip = |files: &[(&str, &str)]| {
            let files: Vec<ZipFile> = files
                .iter()
                .map(|(name, text)| ZipFile {
                    name: (*name).to_owned(),
                    data: text.as_bytes().to_vec(),
                    stored: false,
                })
                .collect();
            write_zip_at(&files, 0, 0x21)
        };
        for archive in [
            zip(&[("canvas.fig", "x"), ("meta.json", r#"{"file_name":"A"}"#)]),
            zip(&[("meta.json", r#"{"file_name":1}"#)]),
            zip(&[("meta.json", r#"["file_name"]"#)]),
            zip(&[("meta.json", "{")]),
            zip(&[("canvas.fig", "x")]),
            zip(&[
                ("meta.json", r#"{"file_name":"A"}"#),
                ("meta.json", r#"{"other":"A"}"#),
            ]),
        ] {
            assert_eq!(
                holds_file_name(&archive).unwrap(),
                rename_fig_archive(&archive, "B").unwrap().is_some()
            );
        }
    }

    #[test]
    fn encodes_fig_file_payload() {
        let bytes = encode_fig_file_payload(&FigFilePayloadParts {
            schema_deflated: &[1, 2],
            kiwi_data: &[3, 4, 5],
            thumbnail_png: &[6],
            meta_json: "{}",
            images: &[FigFileEntry {
                name: "images/a",
                data: &[7, 8],
            }],
            fonts: &[],
            fonts_json: "",
        });
        assert_eq!(
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            1
        );
        assert_eq!(
            bytes.len(),
            4 + (4 + 2) + 4 + (4 + 2) + (4 + 3) + (4 + 1) + 4 + (4 + 8 + 4 + 2) + 4
        );
    }
}
