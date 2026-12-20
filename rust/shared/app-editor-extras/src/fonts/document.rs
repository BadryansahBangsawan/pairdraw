//! `src/app/editor/fonts/document.ts` and `replace-dialog.ts`: dropped font files registered for
//! the document, and the Replace fonts dialog's open flag. The registration itself is the font
//! host's (`register_font_file`); this crate owns the document's font table, the input rules and
//! the name reading that `packages/core/src/text/font/document.ts` does.

use core_font_host::FontHost;

/// The most bytes a document font may hold (`MAX_DOCUMENT_FONT_BYTES`).
pub const MAX_DOCUMENT_FONT_BYTES: usize = 64 * 1024 * 1024;

/// The signatures a font file starts with (`FONT_SIGNATURES`): TrueType, OpenType, `true`, WOFF,
/// WOFF2.
pub const FONT_SIGNATURES: [[u8; 4]; 5] = [
    [0x00, 0x01, 0x00, 0x00],
    [0x4f, 0x54, 0x54, 0x4f],
    [0x74, 0x72, 0x75, 0x65],
    [0x77, 0x4f, 0x46, 0x46],
    [0x77, 0x4f, 0x46, 0x32],
];

/// `hasFontSignature(data)`: whether the first four bytes are a font signature.
pub fn has_font_signature(data: &[u8]) -> bool {
    if data.len() < 4 {
        return false;
    }
    FONT_SIGNATURES.iter().any(|signature| {
        signature
            .iter()
            .zip(data)
            .all(|(byte, found)| byte == found)
    })
}

/// A font file dropped for a document, with the family and style it was registered under
/// (`DocumentFontEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentFontEntry {
    pub family: String,
    pub style: String,
    pub data: Vec<u8>,
}

/// What a caller supplies for a font file: its bytes, with optional names overriding the file's
/// (`DocumentFontInput`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentFontInput {
    pub data: Vec<u8>,
    pub family: Option<String>,
    pub style: Option<String>,
}

impl DocumentFontInput {
    /// Checks the input against `documentFontInputSchema`, naming the first failed rule as
    /// valibot does, or `None` when it passes.
    pub fn validate(&self) -> Option<String> {
        let name = |value: &Option<String>| -> Option<String> {
            let text = value.as_ref()?;
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Some("Invalid length: Expected >=1 but received 0".to_owned());
            }
            if trimmed.chars().count() > 200 {
                return Some("Invalid length: Expected <=200 but received more".to_owned());
            }
            None
        };
        if let Some(error) = name(&self.family) {
            return Some(format!("family: {error}"));
        }
        if let Some(error) = name(&self.style) {
            return Some(format!("style: {error}"));
        }
        if self.data.is_empty() {
            return Some("data: Expected a non-empty font file".to_owned());
        }
        if self.data.len() > MAX_DOCUMENT_FONT_BYTES {
            return Some("data: Expected a font file of at most 64 MB".to_owned());
        }
        if !has_font_signature(&self.data) {
            return Some("data: Expected a TrueType, OpenType, WOFF, or WOFF2 font".to_owned());
        }
        None
    }
}

/// The fonts a document carries, by `family|style`, in registration order (`documentFonts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentFonts {
    entries: Vec<(String, DocumentFontEntry)>,
}

impl DocumentFonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Map.set(key, entry)`: a known key keeps its place, a new one is appended.
    pub fn set(&mut self, entry: DocumentFontEntry) {
        let key = format!("{}|{}", entry.family, entry.style);
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some((_, current)) => *current = entry,
            None => self.entries.push((key, entry)),
        }
    }

    /// `documentFontsOf(graph)`: each style once, in registration order.
    pub fn values(&self) -> Vec<DocumentFontEntry> {
        self.entries
            .iter()
            .map(|(_, entry)| entry.clone())
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `registerDocumentFonts(graph, inputs)`: what it registered and how many entries it skipped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegisterDocumentFonts {
    pub registered: Vec<DocumentFontEntry>,
    pub skipped: f64,
}

/// A named font entry (`{family, style, data}`, as `fonts.json` stores it).
#[derive(Clone, Debug, PartialEq)]
pub struct NamedFont {
    pub family: String,
    pub style: String,
    pub data: Vec<u8>,
}

/// Registers font files for the document, so its text draws in them wherever it opens. Names
/// default to the ones the file gives itself; entries that fail validation are skipped, so one
/// bad file does not drop the rest. `sfnt` is WOFF2 decompression (`core_web_font::sfnt_font`).
pub fn register_document_fonts(
    host: &mut FontHost,
    fonts: &mut DocumentFonts,
    inputs: &[DocumentFontInput],
) -> Result<RegisterDocumentFonts, String> {
    let mut out = RegisterDocumentFonts::default();
    for input in inputs {
        if input.validate().is_some() {
            out.skipped += 1.0;
            continue;
        }
        // TS's woff2 decoder throws `Error("Failed to decompress the font data.")`.
        let sfnt = core_web_font::sfnt_font(input.data.clone())
            .map_err(|_| "Failed to decompress the font data.".to_owned())?;
        let names = sfnt_family_names(&sfnt).or_else(|| sfnt_family_names(&input.data));
        let family = input
            .family
            .as_ref()
            .map(|name| name.trim().to_owned())
            .or(names.as_ref().map(|names| names.family.clone()));
        let style = input
            .style
            .as_ref()
            .map(|name| name.trim().to_owned())
            .or(names.as_ref().map(|names| names.style.clone()))
            .unwrap_or_else(|| "Regular".to_owned());
        let Some(family) = family else {
            out.skipped += 1.0;
            continue;
        };
        host.register_font_file(&family, &style, &input.data)?;
        let entry = DocumentFontEntry {
            family,
            style,
            data: input.data.clone(),
        };
        fonts.set(entry.clone());
        out.registered.push(entry);
    }
    Ok(out)
}

/// `isDocumentFontFileName(name)`: `/\.(ttf|otf|woff|woff2)$/i`.
pub fn is_document_font_file_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// `documentFontData(family, style)`: the bytes of a document font face, only for faces
/// registered from font files (never downloaded subsets or system fonts).
pub fn document_font_data(host: &FontHost, family: &str, style: &str) -> Option<Vec<u8>> {
    if host.loaded_font_source(family, style) != Some(core_font_host::LoadedSource::Registered) {
        return None;
    }
    host.loaded_data(family, style)
}

/// `prepareDocumentFonts(graph)`: registers the document's fonts again after a reload or a fresh
/// font manager; answers how many it re-registered.
pub fn prepare_document_fonts(host: &mut FontHost, fonts: &DocumentFonts) -> Result<f64, String> {
    let mut prepared = 0.0;
    for entry in fonts.values() {
        if !host.is_style_loaded(&entry.family, &entry.style) {
            host.register_font_file(&entry.family, &entry.style, &entry.data)?;
        }
        prepared += 1.0;
    }
    Ok(prepared)
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The `name` table's range in an sfnt file (`sfntTable(view, 'name')`).
fn name_table(data: &[u8]) -> Option<(usize, usize)> {
    if data.len() < 12 {
        return None;
    }
    let count = usize::from(read_u16(data, 4)?);
    for index in 0..count {
        let record = 12 + index * 16;
        if data.get(record..record + 4)? != b"name" {
            continue;
        }
        let offset = usize::try_from(read_u32(data, record + 8)?).ok()?;
        let length = usize::try_from(read_u32(data, record + 12)?).ok()?;
        return (offset.checked_add(length)? <= data.len()).then_some((offset, length));
    }
    None
}

const WINDOWS_PLATFORM: u16 = 3;
const MAC_PLATFORM: u16 = 1;
const ENGLISH_US: u16 = 0x409;
const NAME_HEADER_SIZE: usize = 6;
const NAME_RECORD_SIZE: usize = 12;

/// `fontName(view, name, nameId)`: an entry of the `name` table, Windows UTF-16 English first,
/// else the first Windows or Mac entry.
fn font_name(data: &[u8], name: (usize, usize), name_id: u16) -> Option<String> {
    let (offset, length) = name;
    let end = offset.checked_add(length)?;
    if length < NAME_HEADER_SIZE {
        return None;
    }
    let count = usize::from(read_u16(data, offset + 2)?);
    let strings = offset.checked_add(usize::from(read_u16(data, offset + 4)?))?;
    if offset + NAME_HEADER_SIZE + count * NAME_RECORD_SIZE > end {
        return None;
    }
    let mut fallback: Option<String> = None;
    for index in 0..count {
        let record = offset + NAME_HEADER_SIZE + index * NAME_RECORD_SIZE;
        if read_u16(data, record + 6)? != name_id {
            continue;
        }
        let platform = read_u16(data, record)?;
        let language = read_u16(data, record + 4)?;
        let length = usize::from(read_u16(data, record + 8)?);
        let start = strings.checked_add(usize::from(read_u16(data, record + 10)?))?;
        if start + length > end {
            continue;
        }
        let bytes = data.get(start..start + length)?;
        if platform == WINDOWS_PLATFORM {
            // `String.fromCharCode(...)` of each UTF-16 unit: a surrogate pair stays a pair.
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            let value = String::from_utf16_lossy(&units);
            if language == ENGLISH_US {
                return Some(value);
            }
            fallback.get_or_insert(value);
        } else if platform == MAC_PLATFORM {
            fallback.get_or_insert_with(|| bytes.iter().map(|byte| char::from(*byte)).collect());
        }
    }
    fallback
}

/// `sfntFontName(data, nameIds)`: the preferred name-table entry, trying the ids in order.
pub fn sfnt_font_name(data: &[u8], name_ids: &[u16]) -> Option<String> {
    let name = name_table(data)?;
    name_ids.iter().find_map(|id| font_name(data, name, *id))
}

/// The family and subfamily names a font file gives itself, preferring typographic names
/// (`sfntFamilyNames`; the family ids are 16 then 1, the subfamily ids 17 then 2).
pub fn sfnt_family_names(data: &[u8]) -> Option<NamedFont> {
    let family = sfnt_font_name(data, &[16, 1])?;
    Some(NamedFont {
        family,
        style: sfnt_font_name(data, &[17, 2]).unwrap_or_else(|| "Regular".to_owned()),
        data: data.to_vec(),
    })
}

/// `mergeArchiveFonts(graph, archive)`: the archive's fonts merged with the document's, the
/// document's winning each family and style; `None` when the document adds no font the archive
/// lacks. `archive_fonts` is the archive's fonts (read by `read_fig_archive_parts` and
/// `resolve_fig_fonts`), or `Err` when the archive cannot be read.
pub fn merge_archive_fonts(
    fonts: &DocumentFonts,
    archive_fonts: Result<Vec<NamedFont>, ()>,
) -> Option<Vec<NamedFont>> {
    let doc_fonts = fonts.values();
    if doc_fonts.is_empty() {
        return None;
    }
    let archived = match archive_fonts {
        Ok(archived) => archived,
        Err(()) => {
            return Some(
                doc_fonts
                    .into_iter()
                    .map(|entry| NamedFont {
                        family: entry.family,
                        style: entry.style,
                        data: entry.data,
                    })
                    .collect(),
            );
        }
    };
    let known: Vec<String> = archived
        .iter()
        .map(|font| format!("{}|{}", font.family, font.style))
        .collect();
    let fresh: Vec<NamedFont> = doc_fonts
        .into_iter()
        .filter(|entry| !known.contains(&format!("{}|{}", entry.family, entry.style)))
        .map(|entry| NamedFont {
            family: entry.family,
            style: entry.style,
            data: entry.data,
        })
        .collect();
    if fresh.is_empty() {
        return None;
    }
    let mut merged = archived;
    merged.extend(fresh);
    Some(merged)
}

/// The dropped file the app reads (`File`).
#[derive(Clone, Debug, PartialEq)]
pub struct DroppedFile {
    pub name: String,
    /// The file's bytes, or what reading it threw.
    pub bytes: Result<Vec<u8>, String>,
}

/// What reading a dropped file reports (`toast.error(openFileFailed({name, error}))`).
#[derive(Clone, Debug, PartialEq)]
pub struct OpenFileFailure {
    pub name: String,
    pub error: String,
}

/// `importDroppedFonts(store, files)`: registers dropped font files for the open document.
/// Files that cannot be read are reported with their error, files no font holds as
/// "not a font file"; the rest are registered and the failures are returned for the toasts.
pub fn import_dropped_fonts(
    host: &mut FontHost,
    fonts: &mut DocumentFonts,
    files: &[DroppedFile],
) -> Result<Vec<OpenFileFailure>, String> {
    let mut failures = Vec::new();
    for file in files {
        let data = match &file.bytes {
            Ok(data) => data.clone(),
            Err(error) => {
                failures.push(OpenFileFailure {
                    name: file.name.clone(),
                    error: error.clone(),
                });
                continue;
            }
        };
        let registered = register_document_fonts(
            host,
            fonts,
            &[DocumentFontInput {
                data,
                family: None,
                style: None,
            }],
        )?;
        if registered.skipped > 0.0 {
            failures.push(OpenFileFailure {
                name: file.name.clone(),
                error: "not a font file".to_owned(),
            });
        }
    }
    Ok(failures)
}

/// The Replace fonts dialog's open flag (`replaceFontsDialogOpen = ref(false)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplaceFontsDialogState {
    pub open: bool,
}

impl ReplaceFontsDialogState {
    pub fn open_replace_fonts_dialog(&mut self) {
        self.open = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_font_signatures() {
        assert!(has_font_signature(&[0x00, 0x01, 0x00, 0x00, 9]));
        assert!(has_font_signature(&[0x77, 0x4f, 0x46, 0x32, 9]));
        assert!(!has_font_signature(&[0x00, 0x01]));
        assert!(!has_font_signature(b"hello"));
        assert!(is_document_font_file_name("a.TTF"));
        assert!(is_document_font_file_name("x.woff2"));
        assert!(!is_document_font_file_name("a.txt"));
    }

    #[test]
    fn input_rules_name_the_first_failure() {
        let ok = DocumentFontInput {
            data: vec![0x00, 0x01, 0x00, 0x00],
            family: Some("  A  ".to_owned()),
            style: None,
        };
        assert_eq!(ok.validate(), None);
        assert_eq!(
            DocumentFontInput {
                family: Some("   ".to_owned()),
                ..ok.clone()
            }
            .validate(),
            Some("family: Invalid length: Expected >=1 but received 0".to_owned())
        );
        assert_eq!(
            DocumentFontInput {
                data: Vec::new(),
                ..ok.clone()
            }
            .validate(),
            Some("data: Expected a non-empty font file".to_owned())
        );
        assert_eq!(
            DocumentFontInput {
                data: b"hello".to_vec(),
                ..ok.clone()
            }
            .validate(),
            Some("data: Expected a TrueType, OpenType, WOFF, or WOFF2 font".to_owned())
        );
    }

    #[test]
    fn document_fonts_keep_registration_order() {
        let mut fonts = DocumentFonts::new();
        let entry = |family: &str| DocumentFontEntry {
            family: family.to_owned(),
            style: "Regular".to_owned(),
            data: vec![1],
        };
        fonts.set(entry("A"));
        fonts.set(entry("B"));
        fonts.set(entry("A"));
        assert_eq!(
            fonts
                .values()
                .iter()
                .map(|entry| entry.family.as_str())
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
    }

    #[test]
    fn merge_keeps_the_archive_and_adds_the_documents_fonts() {
        let mut fonts = DocumentFonts::new();
        fonts.set(DocumentFontEntry {
            family: "New".to_owned(),
            style: "Regular".to_owned(),
            data: vec![2],
        });
        let archived = NamedFont {
            family: "Old".to_owned(),
            style: "Regular".to_owned(),
            data: vec![1],
        };
        let merged = merge_archive_fonts(&fonts, Ok(vec![archived.clone()]));
        assert_eq!(
            merged.as_ref().map(|list| list.len()),
            Some(2),
            "the archive's font first, the document's after"
        );
        assert_eq!(
            merge_archive_fonts(&fonts, Err(())).map(|list| list.len()),
            Some(1)
        );
        let mut same = DocumentFonts::new();
        same.set(DocumentFontEntry {
            family: archived.family.clone(),
            style: archived.style.clone(),
            data: archived.data.clone(),
        });
        assert_eq!(merge_archive_fonts(&same, Ok(vec![archived])), None);
        assert_eq!(
            merge_archive_fonts(&DocumentFonts::new(), Ok(Vec::new())),
            None
        );
    }
}
