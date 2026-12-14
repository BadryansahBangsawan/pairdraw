//! The font host of `packages/core` (ADR-013): the faces Pairdraw registers in a
//! `TypefaceFontProvider` read through FreeType, paragraph building with every style field the TS
//! sets, text measurement as `measureTextNode` gives it, and the shaped lines the renderer draws.
//!
//! A paragraph's collection falls back only through the registered faces, so a host never draws a
//! system font: the same faces the TS `loadFonts` registers in CanvasKit's WebAssembly heap.

#![deny(unsafe_code)]

mod blocks;
mod emoji;
mod fonts;
mod instance;
mod layout;
mod measure;
mod outline;
mod paragraph;
mod prepare;
mod variation;
mod web;
#[cfg(test)]
mod web_tests;

use std::rc::Rc;

use scene_graph::types::{NodeType, SceneNode};
use skia_safe::Rect;
use skia_safe::textlayout::Paragraph;

pub use core_text::measure::{Installed, TextMeasurer, TextSize};
pub use emoji::{may_hold_emoji, may_hold_emoji_char};
pub use fonts::{
    DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, EMOJI_METRICS_FAMILY, Faces, Family, FontData,
    LoadedFace, SECTION_TITLE_FONT_FAMILY, bundled_faces,
};
pub use instance::{font_instance_variations, static_font_instance};
pub use layout::{LayoutLine, TextLayout, TextLayoutMarker};
pub use outline::{
    OutlineCommand, ShapedAdvance, TextOutlineGlyph, TextOutlineLayout, font_has_glyph,
    glyph_outline, shape_segment, text_node_to_outline_layout, text_outline_supported,
};
pub use paragraph::{
    ELLIPSIS, ParagraphEdges, ParagraphOptions, ShapedLine, ShapedRun, Truncation, build,
    drawn_face, drawn_variations, js_round, laid_out_text, layout_width, shown_text,
    shown_text_slice, text_font_face, text_length_pixels,
};
pub use prepare::{
    FaceReadiness, FaceUse, FontReadiness, ReadinessStatus, can_draw_platform_emoji,
    read_font_readiness, resolve_font_readiness,
};
pub use variation::Axis;
pub use web::{
    DownloadedFontCache, FamilySource, FontFamilyOption, LoadedSource, LocalFontSource,
    NOTO_COLOR_EMOJI_FAMILY, RecordedFontFetch, WebFontManager,
};

/// The running font host: one provider, the loaded faces, their paragraph collections, and the
/// family catalog (`listFamilyOptions` / `listFamilies`).
pub struct FontHost {
    faces: fonts::Faces,
    catalog: std::cell::RefCell<web::FontCatalog>,
}

impl FontHost {
    /// `loadFonts`: the provider over an empty FreeType font manager, filled with the faces the
    /// recordings start from, with one paragraph collection per half-leading setting.
    pub fn new() -> Result<Self, String> {
        Ok(FontHost {
            faces: fonts::Faces::new()?,
            catalog: std::cell::RefCell::new(web::FontCatalog::new_offline()),
        })
    }

    /// An empty host with no faces pre-registered (the state before `loadFonts` or
    /// `resolveFontReadiness` loads faces on demand, as headless PDF export starts).
    pub fn new_empty() -> Result<Self, String> {
        Ok(FontHost {
            faces: fonts::Faces::new_empty()?,
            catalog: std::cell::RefCell::new(web::FontCatalog::new_offline()),
        })
    }

    /// `setOnlineFontProviders`: enables or disables online font providers on this host's catalog.
    pub fn set_online_font_providers(&self, settings: &[(core_web_font::ProviderId, bool)]) {
        self.catalog
            .borrow_mut()
            .set_online_font_providers(settings);
    }

    /// `setWebFontFetch`: installs the HTTP/stub fetcher used by online providers on this host.
    pub fn set_web_font_fetch(&self, fetcher: Option<Box<dyn core_web_font::WebFontFetch>>) {
        self.catalog.borrow_mut().set_web_font_fetch(fetcher);
    }

    /// `setHostFontCatalog` (family names): system font families supplied by the desktop host.
    pub fn set_host_font_families(&self, families: Vec<String>) {
        self.catalog.borrow_mut().set_host_font_families(families);
    }

    /// Installs the desktop local-font source seam (`localFonts.list()`).
    pub fn set_local_font_source(&self, source: Option<Box<dyn LocalFontSource>>) {
        self.catalog.borrow_mut().set_local_font_source(source);
    }

    /// Registers a document font file on this host and records its family as `document` source.
    pub fn register_font_file(
        &mut self,
        family: &str,
        style: &str,
        data: &[u8],
    ) -> Result<(), String> {
        let font_data = FontData::Owned(std::sync::Arc::from(data.to_vec()));
        self.faces.register_data(family, style, &font_data)?;
        self.catalog.borrow_mut().mark_registered_family(family);
        Ok(())
    }

    /// `fontManager.listFamilyOptions()`.
    pub fn list_family_options(&self) -> Vec<FontFamilyOption> {
        self.catalog.borrow_mut().list_family_options()
    }

    /// `fontManager.listFamilies()`.
    pub fn list_families(&self) -> Vec<String> {
        self.catalog.borrow_mut().list_families()
    }

    /// `fontManager.loadFont(family, style)` for a bundled face: registers it and refreshes the
    /// collections. `false` when the bundled files draw no such face.
    pub fn load_bundled(&mut self, family: &str, style: &str) -> Result<bool, String> {
        self.faces.register(family, style)
    }

    /// The faces this host has loaded.
    pub fn faces(&self) -> &fonts::Faces {
        &self.faces
    }

    /// The paragraph of `node`'s text, not yet laid out (`buildSkParagraph`).
    pub fn paragraph(
        &self,
        node: &SceneNode,
        options: &ParagraphOptions,
    ) -> Result<Paragraph, String> {
        paragraph::build(&self.faces, node, options)
    }

    /// `buildParagraph`: the text laid out as the renderer draws it, at its own width.
    pub fn layout(
        &self,
        node: &SceneNode,
        options: &ParagraphOptions,
    ) -> Result<TextLayout, String> {
        measure::build_paragraph(&self.faces, node, options)
    }

    /// `measureTextNode(node, maxWidth)`: the ceiling of the longest line and of the height, `None`
    /// for a layer that is not text, has none, or asks for a face that is not loaded.
    pub fn measure_text(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        measure::measure_text(&self.faces, node, max_width)
            .ok()
            .flatten()
    }

    /// `estimateTextSize` -> `measureTextWithFont` (`text/font/glyphs.ts:128-152`): unshaped
    /// default-instance `hmtx` glyph advances for headless measurement without a CanvasKit
    /// measurer, or `None` when the requested face is not loaded.
    pub fn measure_text_with_font(
        &self,
        node: &SceneNode,
        max_width: Option<f64>,
    ) -> Option<TextSize> {
        measure::measure_text_with_font(&self.faces, node, max_width)
    }

    /// The paragraph's shaped lines as `getShapedLines()` visits them, laid out at the node's own
    /// width.
    pub fn shaped_lines(&self, node: &SceneNode) -> Result<Vec<ShapedLine>, String> {
        let mut layout = self.layout(node, &ParagraphOptions::default())?;
        layout.layout(&self.faces, paragraph::layout_width(node, None))?;
        Ok(layout.shaped_lines())
    }

    /// The glyph boxes of `[start, end)` in the laid-out paragraph, `getRectsForRange`.
    pub fn range_rects(
        &self,
        node: &SceneNode,
        start: usize,
        end: usize,
    ) -> Result<Vec<Rect>, String> {
        let mut layout = self.layout(node, &ParagraphOptions::default())?;
        layout.layout(&self.faces, paragraph::layout_width(node, None))?;
        Ok(layout.rects_for_range(start, end))
    }

    /// Installs this host as the layout measurer (`installTextMeasurer`) until the guard drops.
    pub fn install(self: &Rc<Self>) -> Installed {
        core_text::measure::install(self.clone())
    }
}

impl core_text::measure::TextMeasurer for FontHost {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        self.measure_text(node, max_width)
    }

    fn list_families(&self) -> Option<Vec<String>> {
        Some(self.list_families())
    }
}

impl std::fmt::Debug for FontHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontHost").finish_non_exhaustive()
    }
}

/// The node type text measurement answers for, so callers can skip other layers alike.
pub fn is_text_node(node: &SceneNode) -> bool {
    matches!(node.type_.value(), Some(NodeType::Text))
}

thread_local! {
    /// The process's measuring host, installed once as `measureTextHeadlessly` installs its own.
    static SHARED: std::cell::RefCell<Option<Rc<FontHost>>> = const { std::cell::RefCell::new(None) };
}

/// Installs the bundled host as the layout measurer for the rest of the process, as
/// `measureTextHeadlessly` does on its first call, and returns the running host.
pub fn install_shared() -> Result<Rc<FontHost>, String> {
    if let Some(host) = SHARED.with(|shared| shared.borrow().as_ref().cloned()) {
        return Ok(host);
    }
    let host = Rc::new(FontHost::new()?);
    // The guard is never dropped: its `Drop` reads the measurer's own thread local, which a
    // process that exits while the host is installed would find already destroyed.
    std::mem::forget(host.install());
    SHARED.with(|shared| *shared.borrow_mut() = Some(host.clone()));
    Ok(host)
}

/// The host [`install_shared`] installed, if it did.
pub fn shared() -> Option<Rc<FontHost>> {
    SHARED.with(|shared| shared.borrow().as_ref().cloned())
}

#[cfg(test)]
mod tests;
