//! The CLI's raster pictures: `renderNodesToImage` for `export -f png|jpg|webp`, and the `.fig`
//! write's 512-wide thumbnail (`renderThumbnail`). The drawing and the finishing are
//! `pairdraw_renderer::export`'s; this module owns the graph the export extracts
//! (`extractExportGraph`) and the frills the CLI reads around it.

use pairdraw_renderer::SkiaState;
use pairdraw_renderer::export::{self, RasterFormat, RenderOptions};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

/// The `.fig` preview's size (`fig/export/setup.ts:63`).
pub const THUMBNAIL_WIDTH: u32 = 512;
pub const THUMBNAIL_HEIGHT: u32 = 512;

/// The raster format a CLI `-f` name asks for.
pub fn raster_format(id: &str) -> Option<RasterFormat> {
    match id.to_uppercase().as_str() {
        "PNG" => Some(RasterFormat::Png),
        "JPG" => Some(RasterFormat::Jpg),
        "WEBP" => Some(RasterFormat::Webp),
        _ => None,
    }
}

/// `renderNodesToImage` (`render.ts:349`) on the app's graph: a slice's own region, else the
/// selection as `extractExportGraph` copies it and `prepareSelectionRenderGraph` moves it onto the
/// page.
pub fn render_nodes(
    graph: &mut Graph,
    page_id: &JsString,
    node_id: Option<&JsString>,
    node_ids: &[JsString],
    options: &RenderOptions,
) -> Result<Option<Vec<u8>>, String> {
    let mut state = SkiaState::new();
    // `prepareForExport` (`raster/headless.ts:74`, `:94`): every font is settled before an
    // export draws, so a family the host lacks draws substituted instead of blank.
    state.export_fonts_settled = true;
    if export::slice_region(graph, node_ids)?.is_some() {
        return export::render_nodes_to_image(&mut state, graph, page_id, node_ids, options);
    }
    let (scope, targets) = match node_id {
        Some(id) => ("node", vec![id.clone()]),
        None => ("page", vec![page_id.clone()]),
    };
    let (mut extracted, extracted_page) =
        core_editor::extract_export_scope(graph, scope, &targets)?;
    let page = extracted_page.unwrap_or_else(|| page_id.clone());
    export::prepare_selection_render_graph(graph, &mut extracted, &page, node_ids)?;
    export::render_nodes_to_image(&mut state, &mut extracted, &page, node_ids, options)
}

/// What a `.fig` write stores as its preview (`FigThumbnail`, `fig/export/setup.ts:69`).
pub struct FigThumbnail {
    pub png: Vec<u8>,
    pub size: [f64; 2],
    pub region: [f64; 4],
}

/// `renderThumbnail` (`render.ts:444`) fitted into the 512-wide preview, or `None` for the 1×1
/// placeholder: the page has nothing to draw, or the renderer failed (the error, which a save
/// warns about rather than failing on).
pub fn fig_thumbnail(
    graph: &mut Graph,
    page_id: &JsString,
) -> (Option<FigThumbnail>, Option<String>) {
    let frame = match export::thumbnail_frame(graph, page_id, THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT) {
        Ok(Some(frame)) => frame,
        Ok(None) => return (None, None),
        Err(error) => return (None, Some(error)),
    };
    let mut state = SkiaState::new();
    // `prepareForExport` (`raster/headless.ts:74`, `:94`): every font is settled before an
    // export draws, so a family the host lacks draws substituted instead of blank.
    state.export_fonts_settled = true;
    let png = match export::render_thumbnail(
        &mut state,
        graph,
        page_id,
        THUMBNAIL_WIDTH,
        THUMBNAIL_HEIGHT,
        RasterFormat::Png,
        100,
    ) {
        Ok(Some(png)) => png,
        Ok(None) => return (None, None),
        Err(error) => return (None, Some(error)),
    };
    (
        Some(FigThumbnail {
            png,
            size: [f64::from(frame.width), f64::from(frame.height)],
            region: [
                frame.bounds.min_x,
                frame.bounds.min_y,
                frame.bounds.max_x - frame.bounds.min_x,
                frame.bounds.max_y - frame.bounds.min_y,
            ],
        }),
        None,
    )
}

/// `figThumbnailPageId(pages)` (`io/formats/fig/thumbnail-page.ts`): the Cover page, else the
/// first page.
pub fn fig_thumbnail_page(graph: &Graph, pages: &[JsString]) -> Option<JsString> {
    let named: Vec<(&JsString, String)> = pages
        .iter()
        .map(|id| {
            let name = graph
                .node(id)
                .and_then(|page| page.name.value().cloned())
                .map(|name| String::from_utf16_lossy(&name.0))
                .unwrap_or_default();
            (id, name.trim().to_lowercase())
        })
        .collect();
    named
        .iter()
        .find(|(_, name)| name == "cover")
        .or_else(|| named.iter().find(|(_, name)| name.contains("cover")))
        .map(|(id, _)| (*id).clone())
        .or_else(|| pages.first().cloned())
}
