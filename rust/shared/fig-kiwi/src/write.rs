//! The writing side of the archive, ported from `packages/fig/src/archive.ts`
//! (`writeFigArchive`) and `packages/kiwi/src/fig/container.ts` (`buildFigKiwi`): the fig-kiwi
//! container around a compressed Kiwi message, and the ZIP around the container and its
//! resources. `fflate`'s `zipSync` stores the time it ran at in every entry; this writer stores
//! none, so only the decoded archive is the same (ADR-031), not its bytes.

use std::borrow::Cow;

use crate::container::Kind;
use crate::zip::crc32;

use crate::fig_schema::FIG_SCHEMA_TEXT;

/// `getSchemaBytes()`: `encodeBinarySchema(parseSchema(fig.kiwi))`, derived on first use so the
/// crate embeds the schema source the TypeScript reads, not its encoded output.
pub fn default_schema_bytes() -> &'static [u8] {
    static BYTES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    BYTES.get_or_init(|| kiwi_text_schema::schema_bytes(FIG_SCHEMA_TEXT).unwrap_or_default())
}

/// The schema `getCompiledSchema()` compiles, read back from its binary form.
pub fn default_schema() -> Result<kiwi::Schema, String> {
    kiwi::decode_binary_schema(default_schema_bytes())
}

/// `FIG_KIWI_DEFAULT_VERSION`.
pub const FIG_KIWI_DEFAULT_VERSION: u32 = 101;

/// `buildFigKiwi(schemaDeflated, dataRaw, version, compress, kind)` with zstd at `level`.
pub fn build_fig_kiwi(
    schema_deflated: &[u8],
    data_raw: &[u8],
    version: Option<f64>,
    level: i32,
    kind: Kind,
) -> Result<Vec<u8>, String> {
    let compressed = zstd::bulk::compress(data_raw, level).map_err(|e| format!("Error: {e}"))?;
    let header: &[u8; 8] = match kind {
        Kind::Design => b"fig-kiwi",
        Kind::Board => b"fig-jam.",
    };
    let version = version.map_or(FIG_KIWI_DEFAULT_VERSION, |v| v as u32);
    let mut out = Vec::with_capacity(8 + 12 + schema_deflated.len() + compressed.len());
    out.extend_from_slice(header);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(schema_deflated.len() as u32).to_le_bytes());
    out.extend_from_slice(schema_deflated);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&compressed);
    Ok(out)
}

/// A file of an archive being written; `stored` entries are not deflated (`{ level: 0 }`).
pub struct ZipFile {
    pub name: String,
    pub data: Vec<u8>,
    pub stored: bool,
}

/// The DOS time and date the writer fell back to before it took a stamp: 1980-01-01 00:00:00.
pub const DEFAULT_DOS_TIME: u16 = 0;
pub const DEFAULT_DOS_DATE: u16 = 0x21;

/// `zipSync(entries)`: the files in order, deflated unless stored, with the fixed default stamp.
pub fn write_zip(files: &[ZipFile]) -> Vec<u8> {
    write_zip_at(files, DEFAULT_DOS_TIME, DEFAULT_DOS_DATE)
}

/// `zipSync(entries)` with the DOS time and date `fflate` would derive from its clock.
pub fn write_zip_at(files: &[ZipFile], dos_time: u16, dos_date: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for file in files {
        let (method, body) = if file.stored {
            (0u16, Cow::Borrowed(file.data.as_slice()))
        } else {
            (8u16, Cow::Owned(fflate::deflate_sync(&file.data)))
        };
        let crc = crc32(&file.data);
        let name = file.name.as_bytes();
        let flags: u16 = if file.name.is_ascii() { 0 } else { 0x800 };
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(file.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(&body);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&flags.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&dos_time.to_le_bytes());
        central.extend_from_slice(&dos_date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(body.len() as u32).to_le_bytes());
        central.extend_from_slice(&(file.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// What `writeFigArchive` writes besides the records.
pub struct ArchiveInput<'a> {
    pub schema_deflated: &'a [u8],
    pub kiwi_data: &'a [u8],
    pub thumbnail_png: &'a [u8],
    pub meta_json: &'a str,
    /// `images/<hash>` entries.
    pub images: Vec<(String, Vec<u8>)>,
    /// `fonts/<index>.<ext>` entries.
    pub fonts: Vec<(String, Vec<u8>)>,
    pub fonts_json: Option<&'a str>,
    pub fig_kiwi_version: Option<f64>,
    pub level: i32,
    pub kind: Kind,
}

/// `writeFigArchive(input)`.
pub fn write_fig_archive(input: &ArchiveInput<'_>) -> Result<Vec<u8>, String> {
    let canvas = build_fig_kiwi(
        input.schema_deflated,
        input.kiwi_data,
        input.fig_kiwi_version,
        input.level,
        input.kind,
    )?;
    let mut files: Vec<ZipFile> = vec![
        ZipFile {
            name: "canvas.fig".into(),
            data: canvas,
            stored: true,
        },
        ZipFile {
            name: "thumbnail.png".into(),
            data: input.thumbnail_png.to_vec(),
            stored: true,
        },
        ZipFile {
            name: "meta.json".into(),
            data: input.meta_json.as_bytes().to_vec(),
            stored: false,
        },
    ];
    // A JavaScript object keeps one entry per name, in the order the name first appeared.
    let put = |files: &mut Vec<ZipFile>, name: &str, data: &[u8], stored: bool| match files
        .iter_mut()
        .find(|f| f.name == name)
    {
        Some(file) => {
            file.data = data.to_vec();
            file.stored = stored;
        }
        None => files.push(ZipFile {
            name: name.into(),
            data: data.to_vec(),
            stored,
        }),
    };
    for (name, data) in &input.images {
        put(&mut files, name, data, true);
    }
    for (name, data) in &input.fonts {
        put(&mut files, name, data, true);
    }
    if let Some(json) = input.fonts_json {
        put(&mut files, "fonts.json", json.as_bytes(), false);
    }
    Ok(write_zip(&files))
}
