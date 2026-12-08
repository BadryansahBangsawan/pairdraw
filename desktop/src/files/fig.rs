use std::io::{Cursor, Write};

/// The zstd level Figma itself saves with.
const DEFAULT_COMPRESSION_LEVEL: i32 = 3;

/// The framing version `encodeFigFilePayload` writes.
const PAYLOAD_VERSION: u32 = 1;

/// One named byte part: an image under its `images/<hash>` name, or a font.
pub struct FigFileEntry<'a> {
    name: &'a str,
    data: &'a [u8],
}

/// The archive a save writes, read as slices of the framed body: the encoded document, its
/// thumbnail and `meta.json`, the images and fonts it holds. `build_fig_file` copies the body
/// once to hand it to the blocking thread; the parts themselves are read from that copy, so the
/// archive costs one payload, one copy and the output, not a JSON number per byte.
pub struct FigFilePayload<'a> {
    schema_deflated: &'a [u8],
    kiwi_data: &'a [u8],
    thumbnail_png: &'a [u8],
    meta_json: &'a str,
    images: Vec<FigFileEntry<'a>>,
    fonts: Vec<FigFileEntry<'a>>,
    fonts_json: Option<&'a str>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<u32, String> {
        let end = self.offset + 4;
        let raw = self
            .bytes
            .get(self.offset..end)
            .ok_or("The archive payload ends early.")?;
        self.offset = end;
        Ok(u32::from_le_bytes(
            raw.try_into().map_err(|_| "Bad length.")?,
        ))
    }

    fn part(&mut self) -> Result<&'a [u8], String> {
        let length = self.u32()? as usize;
        let end = self
            .offset
            .checked_add(length)
            .ok_or("The archive payload is too long.")?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or("The archive payload ends early.")?;
        self.offset = end;
        Ok(bytes)
    }

    fn text(&mut self) -> Result<&'a str, String> {
        std::str::from_utf8(self.part()?).map_err(|_| "The archive payload is not text.".to_owned())
    }

    fn entry(&mut self) -> Result<FigFileEntry<'a>, String> {
        let name = self.text()?;
        let data = self.part()?;
        Ok(FigFileEntry { name, data })
    }
}

impl<'a> FigFilePayload<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        let mut reader = Reader { bytes, offset: 0 };
        if reader.u32()? != PAYLOAD_VERSION {
            return Err("The archive payload version is not one this build writes.".to_owned());
        }
        let meta_json = reader.text()?;
        let fonts_json = match reader.text()? {
            "" => None,
            json => Some(json),
        };
        let schema_deflated = reader.part()?;
        let kiwi_data = reader.part()?;
        let thumbnail_png = reader.part()?;
        let mut images = Vec::new();
        for _ in 0..reader.u32()? {
            images.push(reader.entry()?);
        }
        let mut fonts = Vec::new();
        for _ in 0..reader.u32()? {
            fonts.push(reader.entry()?);
        }
        if reader.offset != bytes.len() {
            return Err("The archive payload has trailing bytes.".to_owned());
        }
        Ok(Self {
            schema_deflated,
            kiwi_data,
            thumbnail_png,
            meta_json,
            images,
            fonts,
            fonts_json,
        })
    }
}

fn header<'a>(request: &'a tauri::ipc::Request<'_>, name: &str) -> Option<&'a str> {
    request.headers().get(name)?.to_str().ok()
}

fn header_number<T: std::str::FromStr>(
    request: &tauri::ipc::Request<'_>,
    name: &str,
) -> Result<Option<T>, String> {
    match header(request, name) {
        None | Some("") => Ok(None),
        Some(value) => value
            .parse()
            .map(Some)
            .map_err(|_| format!("The {name} header is not a number.")),
    }
}

/// Writes the `.fig` or `.jam` archive on a blocking thread: high zstd levels take seconds on
/// large documents, which would otherwise stall the window. The body is the frame
/// `packages/core/src/io/formats/fig/export/payload.ts` writes, so no byte is sent as a JSON number.
#[tauri::command]
pub async fn build_fig_file(
    request: tauri::ipc::Request<'_>,
) -> Result<tauri::ipc::Response, String> {
    let body = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        tauri::ipc::InvokeBody::Json(_) => {
            return Err("The archive was not sent as bytes.".to_owned())
        }
    };
    let version = header_number::<u32>(&request, "figKiwiVersion")?;
    let compression_level = header_number::<i32>(&request, "compressionLevel")?;
    let board = header(&request, "board") == Some("1");
    tauri::async_runtime::spawn_blocking(move || {
        let payload = FigFilePayload::parse(&body)?;
        write_fig_file(payload, version, compression_level, board).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn write_fig_file(
    payload: FigFilePayload<'_>,
    fig_kiwi_version: Option<u32>,
    compression_level: Option<i32>,
    board: bool,
) -> Result<Vec<u8>, String> {
    let levels = zstd::compression_level_range();
    let level = compression_level
        .unwrap_or(DEFAULT_COMPRESSION_LEVEL)
        .clamp(*levels.start(), *levels.end());
    // Figma rejects zstd frames that do not declare their decompressed size.
    let mut encoder = zstd::Encoder::new(Vec::new(), level).map_err(|e| e.to_string())?;
    encoder
        .include_contentsize(true)
        .map_err(|e| e.to_string())?;
    encoder
        .set_pledged_src_size(Some(payload.kiwi_data.len() as u64))
        .map_err(|e| e.to_string())?;
    encoder
        .write_all(payload.kiwi_data)
        .map_err(|e| e.to_string())?;
    let zstd_data = encoder.finish().map_err(|e| e.to_string())?;

    let version: u32 = fig_kiwi_version.unwrap_or(101);
    let fig_kiwi_len = 8 + 4 + 4 + payload.schema_deflated.len() + 4 + zstd_data.len();
    let mut fig_kiwi = Vec::with_capacity(fig_kiwi_len);
    // A FigJam board's `.jam` differs from a design's `.fig` only in this header.
    fig_kiwi.extend_from_slice(if board { b"fig-jam." } else { b"fig-kiwi" });
    fig_kiwi.extend_from_slice(&version.to_le_bytes());
    fig_kiwi.extend_from_slice(&(payload.schema_deflated.len() as u32).to_le_bytes());
    fig_kiwi.extend_from_slice(payload.schema_deflated);
    fig_kiwi.extend_from_slice(&(zstd_data.len() as u32).to_le_bytes());
    fig_kiwi.extend_from_slice(&zstd_data);

    let buf = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(buf);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    zip.start_file("canvas.fig", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(&fig_kiwi).map_err(|e| e.to_string())?;

    zip.start_file("thumbnail.png", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(payload.thumbnail_png)
        .map_err(|e| e.to_string())?;

    zip.start_file("meta.json", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(payload.meta_json.as_bytes())
        .map_err(|e| e.to_string())?;

    for entry in payload.images {
        zip.start_file(entry.name, options)
            .map_err(|e| e.to_string())?;
        zip.write_all(entry.data).map_err(|e| e.to_string())?;
    }

    for entry in payload.fonts {
        zip.start_file(entry.name, options)
            .map_err(|e| e.to_string())?;
        zip.write_all(entry.data).map_err(|e| e.to_string())?;
    }

    if let Some(manifest) = payload.fonts_json {
        zip.start_file("fonts.json", options)
            .map_err(|e| e.to_string())?;
        zip.write_all(manifest.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let result = zip.finish().map_err(|e| e.to_string())?;
    Ok(result.into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    /// The framing `packages/core/src/io/formats/fig/export/payload.ts` writes. The two encoders
    /// must agree: a field added on one side only must fail here, not in a save.
    fn frame(parts: &[&[u8]], images: &[(&str, &[u8])], fonts: &[(&str, &[u8])]) -> Vec<u8> {
        fn put(out: &mut Vec<u8>, bytes: &[u8]) {
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&PAYLOAD_VERSION.to_le_bytes());
        for part in parts {
            put(&mut out, part);
        }
        out.extend_from_slice(&(images.len() as u32).to_le_bytes());
        for (name, data) in images {
            put(&mut out, name.as_bytes());
            put(&mut out, data);
        }
        out.extend_from_slice(&(fonts.len() as u32).to_le_bytes());
        for (name, data) in fonts {
            put(&mut out, name.as_bytes());
            put(&mut out, data);
        }
        out
    }

    fn small_payload(fonts: bool) -> Vec<u8> {
        let mut parts: Vec<&[u8]> = vec![b"{}", b""];
        parts.push(&[1, 2, 3]);
        parts.push(&[4, 5, 6]);
        parts.push(&[7, 8, 9]);
        if fonts {
            frame(
                &parts,
                &[("images/a.png", &[10])],
                &[("fonts/0.ttf", &[11])],
            )
        } else {
            frame(&parts, &[], &[])
        }
    }

    #[test]
    fn reads_the_framed_payload_with_fonts() {
        let bytes = small_payload(true);
        let payload = FigFilePayload::parse(&bytes).unwrap();
        assert_eq!(payload.schema_deflated, &[1, 2, 3]);
        assert_eq!(payload.kiwi_data, &[4, 5, 6]);
        assert_eq!(payload.thumbnail_png, &[7, 8, 9]);
        assert_eq!(payload.meta_json, "{}");
        assert_eq!(payload.images.len(), 1);
        assert_eq!(payload.images[0].name, "images/a.png");
        assert_eq!(payload.images[0].data, &[10]);
        assert_eq!(payload.fonts.len(), 1);
        assert_eq!(payload.fonts[0].name, "fonts/0.ttf");
        assert_eq!(payload.fonts_json, None);
    }

    #[test]
    fn keeps_a_fonts_manifest() {
        let mut parts: Vec<&[u8]> = vec![b"{}", b"{\"font\":1}"];
        parts.push(&[1]);
        parts.push(&[2]);
        parts.push(&[3]);
        let bytes = frame(&parts, &[], &[]);
        let payload = FigFilePayload::parse(&bytes).unwrap();
        assert_eq!(payload.fonts_json, Some("{\"font\":1}"));
    }

    #[test]
    fn parses_the_golden_payload_the_typescript_encoder_writes() {
        let bytes = include_bytes!("../../../tests/fixtures/fig-export-payload.bin");
        let payload = FigFilePayload::parse(bytes).unwrap();
        assert_eq!(payload.meta_json, "{\"fileName\":\"x.fig\"}");
        assert_eq!(payload.schema_deflated, &[1, 2]);
        assert_eq!(payload.kiwi_data, &[3, 4, 5]);
        assert_eq!(payload.thumbnail_png, &[6, 7]);
        assert_eq!(payload.images.len(), 1);
        assert_eq!(payload.images[0].name, "images/abc");
        assert_eq!(payload.images[0].data, &[9, 8, 7]);
        assert_eq!(payload.fonts.len(), 1);
        assert_eq!(payload.fonts[0].name, "fonts/0.ttf");
        assert_eq!(payload.fonts[0].data, &[11]);
        assert_eq!(payload.fonts_json, None);
    }

    #[test]
    fn rejects_a_truncated_payload() {
        let bytes = small_payload(false);
        assert!(FigFilePayload::parse(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn rejects_trailing_bytes_and_another_version() {
        let mut bytes = small_payload(false);
        bytes.push(0);
        assert!(FigFilePayload::parse(&bytes).is_err());

        let mut wrong = small_payload(false);
        wrong[..4].copy_from_slice(&(PAYLOAD_VERSION + 1).to_le_bytes());
        assert!(FigFilePayload::parse(&wrong).is_err());
    }

    #[test]
    fn writes_the_archive_from_the_framed_payload() {
        let mut parts: Vec<&[u8]> = vec![b"{}", b"{\"font\":1}"];
        parts.push(&[1, 2, 3]);
        parts.push(&[4, 5, 6]);
        parts.push(&[7, 8, 9]);
        let bytes = frame(&parts, &[("images/a.png", &[10])], &[("fonts/0.ttf", &[11])]);
        let payload = FigFilePayload::parse(&bytes).unwrap();
        let archive = write_fig_file(payload, Some(101), Some(3), false).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
        let mut names: Vec<String> = zip.file_names().map(str::to_owned).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "canvas.fig",
                "fonts.json",
                "fonts/0.ttf",
                "images/a.png",
                "meta.json",
                "thumbnail.png"
            ]
        );
        let mut meta = String::new();
        zip.by_name("meta.json")
            .unwrap()
            .read_to_string(&mut meta)
            .unwrap();
        assert_eq!(meta, "{}");
        let mut canvas = Vec::new();
        zip.by_name("canvas.fig")
            .unwrap()
            .read_to_end(&mut canvas)
            .unwrap();
        assert!(canvas.starts_with(b"fig-kiwi"));
    }
}
