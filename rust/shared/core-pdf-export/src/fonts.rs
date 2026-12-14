//! `packages/core/src/io/formats/pdf/fonts.ts`: font embedding plan, variable font instance
//! naming and cutting (via HarfBuzz 15.0.0 in `core-font-host`), fallback face planning, and
//! registration report ordering.

use std::collections::{HashMap, HashSet};

use core_font_host::{FontHost, drawn_variations, font_instance_variations, static_font_instance};
use core_svg_export::SvgFontRequest;

use crate::export::RefusedFace;

/// Why jsPDF cannot embed a font file (`fonts.ts:94`).
pub const PDF_FACE_UNSUPPORTED: &str = "not a TrueType font file";

/// A face the text uses, with the file the canvas draws it from, or why there is none
/// (`fonts.ts:18`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfFontFace {
    pub family: String,
    pub style: String,
    /// Which of the style's files, 0 for its own then its shards.
    pub file: u32,
    pub data: Option<Vec<u8>>,
    pub missing: Option<String>,
}

/// `PDFFontReport` (`fonts.ts:34`).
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

/// A face planned for embedding, under a family name of its own (`fonts.ts:41`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedFace {
    pub alias: String,
    pub key: String,
    pub data: Vec<u8>,
    pub label: String,
}

/// A variable face whose static instances are cut on demand (`fonts.ts:75`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableFace {
    pub data: Vec<u8>,
    pub label: String,
}

/// An instance of a variable face the text draws, before its static file is cut (`fonts.ts:48`).
#[derive(Clone, Debug, PartialEq)]
pub struct PendingInstance {
    pub alias: String,
    pub data: Vec<u8>,
    pub variations: Vec<(String, f64)>,
    pub label: String,
}

/// The plan `planFontEmbedding` makes (`fonts.ts:70`).
#[derive(Clone, Debug, Default)]
pub struct PdfFontEmbedding {
    pub faces: Vec<EmbeddedFace>,
    pub planned: HashSet<String>,
    /// The variable faces planned, by key: their static instances are cut per axes.
    pub variable: HashMap<String, VariableFace>,
    /// Each instance's alias, or `None` once it could not be cut or was refused.
    pub instances: HashMap<String, Option<String>>,
    /// Variable instances waiting to be cut by [`cut_font_instances`].
    pub pending: Vec<PendingInstance>,
    pub aliases: u32,
    pub report: PdfFontReport,
}

/// `faceKey` (`fonts.ts:83`).
pub fn face_key(family: &str, style: &str, file: u32) -> String {
    format!("{family}\u{0}{style}\u{0}{file}")
}

/// `faceLabel` (`fonts.ts:87`): a shard by its place among the style's files.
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
        return (offset.checked_add(length)? <= data.len()).then_some((offset, length));
    }
    None
}

/// `isVariableFont` (`variation.ts:39`): the font has an `fvar` table.
pub fn is_variable_font(data: &[u8]) -> bool {
    sfnt_table(data, b"fvar").is_some()
}

fn format_axis_value(value: f64) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized}")
}

impl PdfFontEmbedding {
    fn next_alias(&mut self) -> String {
        let alias = format!("EmbeddedFont{}", self.aliases);
        self.aliases += 1;
        alias
    }

    fn set_face(&mut self, key: String, alias: String, data: Vec<u8>, label: String) {
        if let Some(existing) = self.faces.iter_mut().find(|face| face.key == key) {
            existing.alias = alias;
            existing.data = data;
            existing.label = label;
        } else {
            self.faces.push(EmbeddedFace {
                alias,
                key,
                data,
                label,
            });
        }
    }

    /// `planFace` (`fonts.ts:108`): plans one face — a static file to embed, a variable file to
    /// cut, or a reported fallback.
    pub fn plan_face(&mut self, face: &PdfFontFace) {
        let key = face_key(&face.family, &face.style, face.file);
        self.planned.insert(key.clone());
        let label = face_label(&face.family, &face.style, face.file);
        let Some(data) = face.data.as_ref() else {
            self.report.fallback.push(PdfFontFallback {
                face: label,
                reason: face
                    .missing
                    .clone()
                    .unwrap_or_else(|| "font file not available".to_owned()),
            });
            return;
        };
        if !has_true_type_outlines(data) {
            self.report.fallback.push(PdfFontFallback {
                face: label,
                reason: PDF_FACE_UNSUPPORTED.to_owned(),
            });
            return;
        }
        if is_variable_font(data) {
            self.variable.insert(
                key,
                VariableFace {
                    data: data.clone(),
                    label,
                },
            );
            return;
        }
        let alias = self.next_alias();
        self.set_face(key, alias, data.clone(), label);
    }

    /// The jsPDF family name of an embedded static face, by family, style and file.
    pub fn alias_of(&self, family: &str, style: &str, file: u32) -> Option<String> {
        let key = face_key(family, style, file);
        self.faces
            .iter()
            .find(|face| face.key == key)
            .map(|face| face.alias.clone())
    }

    /// `dropInstance` (`fonts.ts:101`): stops naming an instance whose file could not be embedded,
    /// so its text falls back.
    pub fn drop_instance(&mut self, alias: &str) {
        for known in self.instances.values_mut() {
            if known.as_deref() == Some(alias) {
                *known = None;
            }
        }
    }

    /// `instanceAlias` (`fonts.ts:151`): the instance of a variable face `font` is drawn at, named
    /// the first time it is asked for.
    fn instance_alias(
        &mut self,
        host: &FontHost,
        variable: &VariableFace,
        font: &SvgFontRequest,
    ) -> Option<String> {
        let drawn = drawn_variations(
            host.faces(),
            &font.family,
            font.weight,
            font.italic,
            &font.style,
            font.font_size,
            &font.variations,
            font.optical_size_from_font_size,
        );
        let variations = font_instance_variations(&variable.data, &drawn);
        let axes = variations
            .iter()
            .map(|(axis, value)| format!("{axis} {}", format_axis_value(*value)))
            .collect::<Vec<_>>()
            .join(", ");
        let key = format!(
            "{}\u{0}{axes}",
            face_key(&font.family, &font.style, font.file as u32)
        );
        if let Some(known) = self.instances.get(&key) {
            return known.clone();
        }
        let alias = self.next_alias();
        self.instances.insert(key, Some(alias.clone()));
        let label = if axes.is_empty() {
            variable.label.clone()
        } else {
            format!("{} ({axes})", variable.label)
        };
        self.pending.push(PendingInstance {
            alias: alias.clone(),
            data: variable.data.clone(),
            variations,
            label,
        });
        Some(alias)
    }

    /// `embeddedFontAlias` (`fonts.ts:169`): returns the jsPDF alias for `font`, planning fallback
    /// faces and naming variable instances on first sight.
    pub fn resolve_alias(
        &mut self,
        host: &FontHost,
        font: &SvgFontRequest,
        use_fallback_file: bool,
    ) -> Option<String> {
        let file = font.file as u32;
        let key = face_key(&font.family, &font.style, file);
        if !self.planned.contains(&key) && use_fallback_file {
            let data = crate::prepare::fallback_file(host, &font.family, &font.style, file);
            self.plan_face(&PdfFontFace {
                family: font.family.clone(),
                style: font.style.clone(),
                file,
                data,
                missing: None,
            });
        }
        if let Some(variable) = self.variable.get(&key).cloned() {
            return self.instance_alias(host, &variable, font);
        }
        self.faces
            .iter()
            .find(|face| face.key == key)
            .map(|face| face.alias.clone())
    }

    /// `cutFontInstances` (`fonts.ts:189`): cuts a static file of each pending variable instance.
    /// Returns `false` when any instance could not be cut (so pages must be re-prepared without
    /// its alias).
    pub fn cut_font_instances(&mut self) -> bool {
        let pending = std::mem::take(&mut self.pending);
        let mut complete = true;
        for instance in pending {
            if let Some(data) = static_font_instance(&instance.data, &instance.variations) {
                self.set_face(
                    format!("\u{0}{}", instance.alias),
                    instance.alias,
                    data,
                    instance.label,
                );
            } else {
                self.drop_instance(&instance.alias);
                self.report.fallback.push(PdfFontFallback {
                    face: instance.label,
                    reason: "HarfBuzz could not cut the instance".to_owned(),
                });
                complete = false;
            }
        }
        complete
    }

    /// `registerEmbeddedFonts` (`fonts.ts:219`): records each face in `self.faces` order as either
    /// embedded or (if in `refused`) dropped and reported as fallback. Returns `false` when any
    /// face was refused.
    pub fn apply_registration_results(&mut self, refused: &[RefusedFace]) -> bool {
        let mut registered = true;
        let faces = std::mem::take(&mut self.faces);
        let mut kept = Vec::with_capacity(faces.len());
        for face in faces {
            if let Some(failed) = refused.iter().find(|r| r.alias == face.alias) {
                self.drop_instance(&face.alias);
                self.report.fallback.push(PdfFontFallback {
                    face: face.label,
                    reason: failed.reason.clone(),
                });
                registered = false;
            } else {
                self.report.embedded.push(face.label.clone());
                kept.push(face);
            }
        }
        self.faces = kept;
        registered
    }

    /// Drops one refused face by alias (kept for callers that only pass refused faces).
    pub fn drop_refused(&mut self, alias: &str, reason: &str) {
        if let Some(index) = self.faces.iter().position(|face| face.alias == alias) {
            let face = self.faces.remove(index);
            self.drop_instance(alias);
            self.report.embedded.retain(|label| *label != face.label);
            self.report.fallback.push(PdfFontFallback {
                face: face.label,
                reason: reason.to_owned(),
            });
        }
    }
}

/// `planFontEmbedding` (`fonts.ts:132`): the faces jsPDF can embed, each under a family name of its
/// own.
pub fn plan_font_embedding(faces: &[PdfFontFace]) -> PdfFontEmbedding {
    let mut embedding = PdfFontEmbedding::default();
    for face in faces {
        embedding.plan_face(face);
    }
    embedding
}

#[cfg(test)]
mod tests {
    use core_font_host::{FontHost, bundled_faces};
    use core_svg_export::SvgFontRequest;

    use super::{
        PDF_FACE_UNSUPPORTED, PdfFontFace, PdfFontFallback, face_key, face_label,
        has_true_type_outlines, is_variable_font, plan_font_embedding,
    };
    use crate::export::RefusedFace;

    fn bundled_bytes(family: &str, style: &str) -> Vec<u8> {
        bundled_faces()
            .iter()
            .find(|face| face.family == family && face.style == style)
            .map(|face| face.data.to_vec())
            .expect("bundled face exists")
    }

    fn font_req(family: &str, style: &str, weight: f64, font_size: f64) -> SvgFontRequest {
        SvgFontRequest {
            family: family.to_owned(),
            style: style.to_owned(),
            weight,
            italic: style.contains("Italic"),
            file: 0,
            font_size,
            variations: Vec::new(),
            optical_size_from_font_size: true,
        }
    }

    #[test]
    fn face_key_and_label_format_shards() {
        assert_eq!(face_key("Inter", "Regular", 0), "Inter\u{0}Regular\u{0}0");
        assert_eq!(face_label("Inter", "Bold", 0), "Inter Bold");
        assert_eq!(face_label("Inter", "Bold", 1), "Inter Bold (file 2)");
    }

    #[test]
    fn plan_static_missing_and_unsupported_faces() {
        let static_ttf = bundled_bytes("Pairdraw Section Title", "SemiBold");
        assert!(has_true_type_outlines(&static_ttf));
        assert!(!is_variable_font(&static_ttf));

        let cff_header = b"OTTO\0\x01\0\0\0\0\0\0".to_vec();
        assert!(!has_true_type_outlines(&cff_header));

        let mut emb = plan_font_embedding(&[
            PdfFontFace {
                family: "Inter".to_owned(),
                style: "SemiBold".to_owned(),
                file: 0,
                data: Some(static_ttf),
                missing: None,
            },
            PdfFontFace {
                family: "Missing".to_owned(),
                style: "Regular".to_owned(),
                file: 0,
                data: None,
                missing: None,
            },
            PdfFontFace {
                family: "Cff".to_owned(),
                style: "Italic".to_owned(),
                file: 0,
                data: Some(cff_header),
                missing: None,
            },
        ]);

        assert_eq!(
            emb.alias_of("Inter", "SemiBold", 0).as_deref(),
            Some("EmbeddedFont0")
        );
        assert!(emb.apply_registration_results(&[]));
        assert_eq!(emb.report.embedded, vec!["Inter SemiBold"]);
        assert_eq!(
            emb.report.fallback,
            vec![
                PdfFontFallback {
                    face: "Missing Regular".to_owned(),
                    reason: "font file not available".to_owned(),
                },
                PdfFontFallback {
                    face: "Cff Italic".to_owned(),
                    reason: PDF_FACE_UNSUPPORTED.to_owned(),
                },
            ]
        );
    }

    #[test]
    fn variable_instance_naming_cutting_and_refusal() {
        let inter_var = bundled_bytes("Inter", "Regular");
        assert!(is_variable_font(&inter_var));

        let mut host = FontHost::new_empty().expect("empty host");
        host.load_bundled("Inter", "SemiBold")
            .expect("load Inter SemiBold");

        let mut emb = plan_font_embedding(&[PdfFontFace {
            family: "Inter".to_owned(),
            style: "SemiBold".to_owned(),
            file: 0,
            data: Some(inter_var),
            missing: None,
        }]);

        let req = font_req("Inter", "SemiBold", 600.0, 18.0);
        let alias = emb
            .resolve_alias(&host, &req, false)
            .expect("variable alias");
        assert_eq!(alias, "EmbeddedFont0");
        // Same request reuses the same alias.
        assert_eq!(
            emb.resolve_alias(&host, &req, false).as_deref(),
            Some("EmbeddedFont0")
        );
        assert_eq!(emb.pending.len(), 1);
        assert!(emb.cut_font_instances());
        assert_eq!(emb.faces.len(), 1);
        assert!(!is_variable_font(&emb.faces[0].data));

        // Simulating jsPDF refusal drops both the face and the cached instance alias.
        assert!(!emb.apply_registration_results(&[RefusedFace {
            alias: "EmbeddedFont0".to_owned(),
            reason: "Unsupported font".to_owned(),
        }]));
        assert!(emb.faces.is_empty());
        assert!(emb.resolve_alias(&host, &req, false).is_none());
        assert_eq!(emb.report.embedded, Vec::<String>::new());
        assert_eq!(
            emb.report.fallback,
            vec![PdfFontFallback {
                face: "Inter SemiBold (opsz 18, wght 600)".to_owned(),
                reason: "Unsupported font".to_owned(),
            }]
        );
    }
}
