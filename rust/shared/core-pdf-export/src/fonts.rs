//! `fonts.ts`'s embedding decisions: which faces jsPDF can embed, which are variable and need a
//! static instance cut, and how the report names them.

use std::collections::HashSet;

/// Why jsPDF cannot embed a font file (`fonts.ts:99`).
pub const PDF_FACE_UNSUPPORTED: &str = "not a TrueType font file";

/// A face the text uses, with the file the canvas draws it from, or why there is none
/// (`fonts.ts:20`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfFontFace {
    pub family: String,
    pub style: String,
    /// Which of the style's files, 0 for its own then its shards.
    pub file: u32,
    pub data: Option<Vec<u8>>,
    pub missing: Option<String>,
}

/// `PDFFontReport` (`fonts.ts:36`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfFontReport {
    /// Faces embedded in the file, such as `Inter Bold Italic`.
    pub embedded: Vec<String>,
    /// Faces drawn in a standard PDF font instead, with the reason.
    pub fallback: Vec<PdfFontFallback>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfFontFallback {
    pub face: String,
    pub reason: String,
}

/// A face planned for embedding, under a family name of its own (`fonts.ts:46`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedFace {
    pub alias: String,
    pub key: String,
    pub data: Vec<u8>,
    pub label: String,
}

/// The plan `planFontEmbedding` makes (`fonts.ts:118`).
#[derive(Clone, Debug, Default)]
pub struct PdfFontEmbedding {
    pub faces: Vec<EmbeddedFace>,
    pub planned: HashSet<String>,
    /// The variable faces planned, by key: their static instances are cut per axes.
    pub variable: HashSet<String>,
    pub report: PdfFontReport,
    pub aliases: u32,
}

impl PdfFontEmbedding {
    /// The jsPDF family name of an embedded face, by family, style and file.
    pub fn alias_of(&self, family: &str, style: &str, file: u32) -> Option<String> {
        let key = face_key(family, style, file);
        self.faces
            .iter()
            .find(|face| face.key == key)
            .map(|face| face.alias.clone())
    }
}

/// `faceKey` (`fonts.ts:88`).
pub fn face_key(family: &str, style: &str, file: u32) -> String {
    format!("{family}\u{0}{style}\u{0}{file}")
}

/// `faceLabel` (`fonts.ts:91`): a shard by its place among the style's files.
pub fn face_label(family: &str, style: &str, file: u32) -> String {
    if file > 0 {
        format!("{family} {style} (file {})", file + 1)
    } else {
        format!("{family} {style}")
    }
}

/// `hasTrueTypeOutlines` (`variation.ts:47`): TrueType outlines only, not CFF, WOFF or a collection.
pub fn has_true_type_outlines(data: &[u8]) -> bool {
    data.len() >= 12
        && matches!(
            u32::from_be_bytes([data[0], data[1], data[2], data[3]]),
            0x0001_0000 | 0x7472_7565
        )
}

/// `sfntTable` (`variation.ts:14`): one of the font's tables, with the original's bounds checks.
fn sfnt_table(data: &[u8], tag: &[u8; 4]) -> Option<(usize, usize)> {
    if data.len() < 12 {
        return None;
    }
    let read16 = |at: usize| -> Option<usize> {
        Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]) as usize)
    };
    let read32 = |at: usize| -> Option<usize> {
        Some(u32::from_be_bytes([
            *data.get(at)?,
            *data.get(at + 1)?,
            *data.get(at + 2)?,
            *data.get(at + 3)?,
        ]) as usize)
    };
    let num_tables = read16(4)?;
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > data.len() {
            return None;
        }
        if &data[record..record + 4] != tag {
            continue;
        }
        let offset = read32(record + 8)?;
        let length = read32(record + 12)?;
        return (offset + length <= data.len()).then_some((offset, length));
    }
    None
}

/// `isVariableFont` (`variation.ts:39`): the font has an `fvar` table.
pub fn is_variable_font(data: &[u8]) -> bool {
    sfnt_table(data, b"fvar").is_some()
}

fn alias_of(embedding: &mut PdfFontEmbedding) -> String {
    let alias = format!("EmbeddedFont{}", embedding.aliases);
    embedding.aliases += 1;
    alias
}

/// `planFace` (`fonts.ts:110`).
fn plan_face(embedding: &mut PdfFontEmbedding, face: &PdfFontFace) {
    let key = face_key(&face.family, &face.style, face.file);
    embedding.planned.insert(key.clone());
    let label = face_label(&face.family, &face.style, face.file);
    let Some(data) = face.data.as_ref() else {
        embedding.report.fallback.push(PdfFontFallback {
            face: label,
            reason: face
                .missing
                .clone()
                .unwrap_or_else(|| "font file not available".to_owned()),
        });
        return;
    };
    if !has_true_type_outlines(data) {
        embedding.report.fallback.push(PdfFontFallback {
            face: label,
            reason: PDF_FACE_UNSUPPORTED.to_owned(),
        });
        return;
    }
    if is_variable_font(data) {
        embedding.variable.insert(key);
        return;
    }
    let alias = alias_of(embedding);
    embedding.faces.push(EmbeddedFace {
        alias,
        key,
        data: data.clone(),
        label,
    });
}

/// `planFontEmbedding` (`fonts.ts:137`): the faces jsPDF can embed, each under a family name of its
/// own.
pub fn plan_font_embedding(faces: &[PdfFontFace]) -> PdfFontEmbedding {
    let mut embedding = PdfFontEmbedding::default();
    for face in faces {
        plan_face(&mut embedding, face);
    }
    embedding
}

impl PdfFontEmbedding {
    /// `registerEmbeddedFonts`'s decision (`fonts.ts:219`), without jsPDF: a face the sandbox
    /// refuses is dropped from the embedding and reported as a fallback.
    pub fn drop_refused(&mut self, alias: &str, reason: &str) {
        if let Some(index) = self.faces.iter().position(|face| face.alias == alias) {
            let face = self.faces.remove(index);
            self.report.embedded.retain(|label| *label != face.label);
            self.report.fallback.push(PdfFontFallback {
                face: face.label,
                reason: reason.to_owned(),
            });
        }
    }
}
