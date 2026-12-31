//! A `.fig` write in two halves. The first reads the document and stays on its thread; what it
//! hands over is a [`UnfinishedFig`], which holds none of the document. Merging the records into
//! the archive, compressing them and laying out the ZIP take most of the time of a large file, and
//! [`UnfinishedFig::finish`] does them on whatever thread it is called.

use std::collections::HashSet;
use std::sync::Arc;

use fig_graph::fonts::{FontInput, fig_font_entries, fig_fonts_manifest, resolve_fig_fonts};
use fig_kiwi::archive::{ArchiveParts, read_fig_archive_parts};
use fig_kiwi::container::Kind;
use fig_kiwi::write::{ArchiveInput, write_fig_archive};
use fig_patch::{
    FigPatchedArchiveInput, FigRecordPatch, append_fig_record_bytes, fig_record_bytes,
    patch_fig_archive_parts, rename_fig_archive,
};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::images::Images;

use super::fig_write::{THUMBNAIL_1X1, fig_image_entries};
use crate::R;

/// The bytes of an opened archive, which the document and its writes share.
pub type ArchiveBytes = Arc<Vec<u8>>;

/// A `.fig` whose records are read from the document and whose file is still to be made.
pub struct UnfinishedFig {
    work: Work,
    extension: &'static str,
}

enum Work {
    /// The archive as it was opened, under this name when there is one.
    Reuse {
        archive: ArchiveBytes,
        name: Option<String>,
    },
    Patch(Box<PatchedFig>),
    Fresh(Box<FreshFig>),
}

/// `writePatchedFigFile`: an archive and the records that change in it.
pub(super) struct PatchedFig {
    pub archive: ArchiveBytes,
    pub patch: FigRecordPatch,
    pub images: FigImages,
    /// The names of the images the archive holds.
    pub archived_images: HashSet<String>,
    /// The document's fonts, which join the archive's.
    pub fonts: Vec<FontInput>,
    pub extras: FigExtras,
}

/// `writeFigFile`: a whole message.
pub(super) struct FreshFig {
    /// The schema of the file the document was opened from.
    pub schema_deflated: Option<Vec<u8>>,
    pub message: JsValue,
    /// Records the message cannot hold, by GUID, and the archive they are copied from.
    pub unread: Option<(ArchiveBytes, Vec<String>)>,
    pub images: FigImages,
    pub fonts: Vec<FontInput>,
    pub version: Option<f64>,
    pub extras: FigExtras,
}

/// The document's images and the names the file gives those its records name.
pub(super) struct FigImages {
    pub images: Images,
    pub names: IndexMap<String, String>,
}

/// `figFileExtras`.
pub(super) struct FigExtras {
    pub thumbnail_png: Option<Vec<u8>>,
    pub meta_json: String,
    pub level: i32,
    pub board: bool,
}

impl FigExtras {
    fn thumbnail(&self) -> &[u8] {
        self.thumbnail_png
            .as_deref()
            .filter(|png| !png.is_empty())
            .unwrap_or(&THUMBNAIL_1X1)
    }

    fn kind(&self) -> Kind {
        if self.board {
            Kind::Board
        } else {
            Kind::Design
        }
    }

    fn extension(&self) -> &'static str {
        if self.board { "jam" } else { "fig" }
    }
}

impl UnfinishedFig {
    pub(super) fn reuse(archive: ArchiveBytes, name: Option<String>, board: bool) -> Self {
        Self {
            work: Work::Reuse { archive, name },
            extension: if board { "jam" } else { "fig" },
        }
    }

    pub(super) fn patch(patched: PatchedFig) -> Self {
        Self {
            extension: patched.extras.extension(),
            work: Work::Patch(Box::new(patched)),
        }
    }

    pub(super) fn fresh(fresh: FreshFig) -> Self {
        Self {
            extension: fresh.extras.extension(),
            work: Work::Fresh(Box::new(fresh)),
        }
    }

    /// The file's bytes and its extension.
    pub fn finish(self) -> R<(Vec<u8>, &'static str)> {
        let bytes = match self.work {
            Work::Reuse {
                archive,
                name: Some(name),
            } => rename_fig_archive(&archive, &name)?
                .ok_or_else(|| "The archive holds no file name.".to_owned())?,
            Work::Reuse {
                archive,
                name: None,
            } => archive.to_vec(),
            Work::Patch(patched) => patched.finish()?,
            Work::Fresh(fresh) => fresh.finish()?,
        };
        Ok((bytes, self.extension))
    }
}

impl PatchedFig {
    fn finish(self) -> R<Vec<u8>> {
        let images: Vec<(String, Vec<u8>)> =
            fig_image_entries(&self.images.images, &self.images.names, |name| {
                !self.archived_images.contains(name)
            });
        let parts = read_fig_archive_parts(&self.archive)?;
        let fonts = patched_fonts(&parts, &self.fonts);
        patch_fig_archive_parts(
            parts,
            &self.patch,
            &FigPatchedArchiveInput {
                thumbnail_png: self.extras.thumbnail(),
                meta_json: &self.extras.meta_json,
                images,
                fonts_json: fonts.as_deref().map(fig_fonts_manifest).as_deref(),
                fonts: fonts.map(|fonts| {
                    fonts
                        .into_iter()
                        .map(|entry| (entry.name, entry.data))
                        .collect()
                }),
                compression_level: self.extras.level,
                kind: Some(self.extras.kind()),
            },
        )
    }
}

/// `patchedFonts(graph, original)`: the archive's fonts with the ones the document adds
/// (`mergeArchiveFonts`), or `None` when it adds none and the archive's entries stay.
fn patched_fonts(
    parts: &ArchiveParts,
    fonts: &[FontInput],
) -> Option<Vec<fig_graph::fonts::FigFontEntry>> {
    if fonts.is_empty() {
        return None;
    }
    let mut merged = parts
        .fonts_json
        .as_deref()
        .map(|manifest| resolve_fig_fonts(manifest, &parts.fonts))
        .unwrap_or_default();
    let archived = merged.len();
    for font in fonts {
        let known = merged[..archived]
            .iter()
            .any(|kept| kept.family == font.family && kept.style == font.style);
        if !known {
            merged.push(font.clone());
        }
    }
    (merged.len() > archived).then(|| fig_font_entries(&merged))
}

impl FreshFig {
    fn finish(self) -> R<Vec<u8>> {
        // exportSchema(graph): a document opened from a file keeps that file's schema.
        let (schema, schema_deflated) = match self.schema_deflated {
            Some(deflated) => {
                let inflated = fig_kiwi::container::inflate_chunk(
                    &deflated,
                    &fig_kiwi::container::FIG_DATA_LIMITS,
                )?;
                (kiwi::decode_binary_schema(&inflated)?, deflated)
            }
            None => (
                fig_kiwi::write::default_schema()?,
                fflate::deflate_sync(fig_kiwi::write::default_schema_bytes()),
            ),
        };
        let mut kiwi_data = kiwi::Encoder::new(&schema)?.encode("Message", &self.message)?;
        if let Some((archive, ids)) = &self.unread {
            let parts = read_fig_archive_parts(archive)?;
            let chunks = fig_record_bytes(&parts.schema_deflated, &parts.data_raw, ids)?;
            kiwi_data = append_fig_record_bytes(&parts.schema_deflated, &kiwi_data, &chunks)?;
        }
        let fonts = fig_font_entries(&self.fonts);
        let fonts_json = fig_fonts_manifest(&fonts);
        write_fig_archive(&ArchiveInput {
            schema_deflated: &schema_deflated,
            kiwi_data: &kiwi_data,
            thumbnail_png: self.extras.thumbnail(),
            meta_json: &self.extras.meta_json,
            images: fig_image_entries(&self.images.images, &self.images.names, |_| true),
            fonts: fonts
                .into_iter()
                .map(|entry| (entry.name, entry.data))
                .collect(),
            fonts_json: Some(&fonts_json),
            fig_kiwi_version: self.version,
            level: self.extras.level,
            kind: self.extras.kind(),
        })
    }
}
