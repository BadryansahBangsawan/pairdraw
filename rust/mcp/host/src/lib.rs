mod browser;
mod convert;
mod dump;
mod font_host;
mod host;
mod image_ai;
mod notes;
#[doc(hidden)]
pub mod parity_compare;
mod schemas;
mod selection_scope;

pub use browser::{BrowserApp, BrowserReply, run_window_command};
pub use host::{
    CachedEditorRunner, DocumentSource, EditorSessionHost, EditorToolHost, HostCallSession,
    LiveCallResult, LiveDocumentMeta, call_names_node, configure_product_fonts,
    host_app_command_name, name_as_asked, reply_call_failed, request_edits_document,
    source_format_for_path, write_call_label,
};
pub use image_ai::{
    HttpClientSource, IMAGE_ORDER, ImageAiApp, ImageAiRuntime, LiveHttpClients,
    SharedImageAiRuntime,
};
pub use selection_scope::shares_only_selection;

fn shape_text(data: &[u8], text: &str) -> Option<Vec<u16>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let glyphs = core_font_host::shape_segment_data(
        data,
        &[],
        &units,
        &core_font_host::ShapingOptions::default(),
    )?;
    Some(glyphs.iter().map(|glyph| glyph.id).collect())
}

fn glyph_outline(
    data: &[u8],
    variations: &[(String, f64)],
    glyph: u16,
) -> Option<core_editor::e10::GlyphOutline> {
    let commands = core_font_host::glyph_outline_data(data, variations, glyph)?;
    Some(core_editor::e10::GlyphOutline {
        upem: core_font_host::font_units_per_em_data(data),
        commands: commands
            .into_iter()
            .map(|command| core_editor::e10::GlyphCommand {
                kind: command.kind,
                coords: command.coords,
                count: command.count,
            })
            .collect(),
    })
}

/// Registers the process font host as the estimate fallback's face source, as TS's module
/// `fontManager` serves every estimate in the process. Idempotent per process.
pub fn install_process_font_source() {
    core_editor::e10::set_process_face_source(|family, style| {
        core_font_host::process_loaded_data(family, style).map(|data| match data {
            core_font_host::FontData::Static(bytes) => core_editor::e10::FontData::Static(bytes),
            core_font_host::FontData::Owned(bytes) => core_editor::e10::FontData::Owned(bytes),
        })
    });
    core_font_host::set_process_font_reset_hook(core_editor::e10::reset_parsed_font_cache);
}

/// Installs the HarfBuzz shaper the Material Symbols icon provider uses.
pub fn install_material_symbols_hooks() {
    core_editor::e10::set_material_symbols_hooks(shape_text, glyph_outline);
}

/// Parity harnesses serve web font requests and icons from a recorded responses directory
/// (product paths use the real client through `FontHost::configure_web_fonts_from_env`). The
/// providers stay on as the TS MCP server has them (Google and Fontsource), answered from the
/// recording.
pub fn configure_recorded_web_fonts(root: impl AsRef<std::path::Path>) -> Result<(), String> {
    core_font_host::FontHost::configure_recorded_web_fonts(root)?;
    install_material_symbols_hooks();
    Ok(())
}
