//! Raster export on the Rust renderer: the CLI's `render -f png|jpg|webp` and `.fig` thumbnail
//! (`rust/app/src/render.rs`, moved here so the MCP host draws the same pictures), the MCP
//! `export_image` tool (`tools/vector/export.ts` `exportImage`) and the MCP visual diff
//! (`tools/analyze/diff/visual.ts`, on the pixelmatch 7.2.0 algorithm).
//!
//! `renderNodesToImage` and `renderThumbnail` are `pairdraw_renderer::export`'s; this crate owns
//! the graph it extracts (`extractExportGraph`), the tool-level bounds and scale, and the diff.

#![forbid(unsafe_code)]

mod fig_write;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use core_font_host::{
    DEFAULT_FONT_FAMILY, FontHost, ParagraphOptions, layout_width, text_font_face,
};
use core_raster_export::decode_png;
use core_text::measure::{self, TextMeasurer, TextSize};
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::export::{self, RenderOptions};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType, SceneNode};

pub use fig_write::fig_write_runtime;

pub use core_raster_export::{RasterFormat, RgbaImage, encode_rgba_png};

/// Detects PNG, JPEG or WebP from the encoded file header.
pub fn detect_raster_format(bytes: &[u8]) -> Option<RasterFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(RasterFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(RasterFormat::Jpg)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(RasterFormat::Webp)
    } else {
        None
    }
}

/// Decodes a PNG, JPEG or WebP buffer into its detected format and unpremultiplied RGBA8888 pixels.
pub fn decode_raster(bytes: &[u8]) -> Result<(RasterFormat, RgbaImage), String> {
    let format =
        detect_raster_format(bytes).ok_or_else(|| "unrecognized raster image format".to_owned())?;
    let image = decode_png(bytes).map_err(|err| format!("failed to decode {format:?}: {err}"))?;
    Ok((format, image))
}

/// ADR-040 / ADR-044 image comparison: same format, width and height, and every channel of every
/// pixel within `max_channel_diff`.
pub fn compare_raster_bytes(
    expected: &[u8],
    actual: &[u8],
    max_channel_diff: u8,
) -> Result<(), String> {
    let (exp_fmt, exp_img) = decode_raster(expected)?;
    let (act_fmt, act_img) = decode_raster(actual)?;
    if exp_fmt != act_fmt {
        return Err(format!(
            "image format differs: expected {exp_fmt:?}, got {act_fmt:?}"
        ));
    }
    if exp_img.width != act_img.width || exp_img.height != act_img.height {
        return Err(format!(
            "image size differs: expected {}x{}, got {}x{}",
            exp_img.width, exp_img.height, act_img.width, act_img.height
        ));
    }
    let width = exp_img.width as usize;
    for (idx, (&exp, &act)) in exp_img.data.iter().zip(act_img.data.iter()).enumerate() {
        let diff = exp.abs_diff(act);
        if diff > max_channel_diff {
            let pixel = idx / 4;
            let channel = idx % 4;
            let x = pixel % width;
            let y = pixel / width;
            return Err(format!(
                "image pixel ({x}, {y}) channel {channel} differs by {diff} (expected {exp}, got {act}, max {max_channel_diff})"
            ));
        }
    }
    Ok(())
}

/// The `.fig` preview's size (`fig/export/setup.ts:63`).
pub const THUMBNAIL_WIDTH: u32 = 512;
pub const THUMBNAIL_HEIGHT: u32 = 512;

/// `Math.max(a, b)` (`max` in `core-tools-vector-rs`): NaN wins, and `+0` is larger than `-0`.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)` (`min` in `core-tools-vector-rs`): NaN wins, and `-0` is smaller than `+0`.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.ceil` for a possibly negative value.
fn js_ceil(value: f64) -> f64 {
    value.ceil()
}

/// `Math.round(value)` (half toward positive infinity).
fn js_round(value: f64) -> f64 {
    if value.is_nan() || value.is_infinite() {
        return value;
    }
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// `boundedRasterScale` (`packages/core/src/tools/vector/export.ts:58`): the requested scale,
/// reduced so the longest edge fits `maxEdge`; 0 for empty content.
pub fn bounded_raster_scale(width: f64, height: f64, scale: f64, max_edge: f64) -> f64 {
    let longest_edge = js_max(width, height);
    if longest_edge > 0.0 {
        js_min(scale, max_edge / longest_edge)
    } else {
        0.0
    }
}

fn text(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn visible(node: &SceneNode) -> bool {
    node.visible.value().copied().unwrap_or(true)
}

/// The raster format a CLI `-f` name asks for.
pub fn raster_format(id: &str) -> Option<RasterFormat> {
    match id.to_uppercase().as_str() {
        "PNG" => Some(RasterFormat::Png),
        "JPG" => Some(RasterFormat::Jpg),
        "WEBP" => Some(RasterFormat::Webp),
        _ => None,
    }
}

fn page_child_ids(graph: &Graph, page_id: &JsString) -> Vec<JsString> {
    graph
        .node(page_id)
        .and_then(|node| node.child_ids.value().cloned())
        .unwrap_or_default()
}

/// `sliceRegion(graph, nodeIds) ? page.childIds : nodeIds` (`svg/text/layout.ts:27`,
/// `render.ts`): the ids `resolveFontReadiness` prepares for an export.
pub fn font_prepare_ids(
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
) -> Result<Vec<JsString>, String> {
    let is_slice = export::slice_region(graph, node_ids)?.is_some();
    Ok(if is_slice {
        page_child_ids(graph, page_id)
    } else {
        node_ids.to_vec()
    })
}

/// `renderNodesToLaidOutSVG`'s font preparation: the SVG format awaits its dynamic imports
/// before `resolveFontReadiness`, so the `.pen` read's pending per-node subsets settle first and
/// the union load then replaces them (TS `svgFormat.exportContent`).
pub fn resolve_svg_fonts(
    host: &mut FontHost,
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
) -> Result<Vec<JsString>, String> {
    host.settle_pen_font_demands();
    let prepare_ids = font_prepare_ids(graph, page_id, node_ids)?;
    host.resolve_graph_fonts(graph, &prepare_ids, "", false)?;
    Ok(prepare_ids)
}

/// `fontFaceDemand(family, style).key` (`text/resolver/index.ts:21-27`).
fn face_demand_key(family: &str, style: &str) -> String {
    format!(
        "face:{}:{}",
        family.trim().to_lowercase(),
        style.to_lowercase()
    )
}

/// `requiredNodeFaces` / `collectNodeFontFaces` (`canvas/text/index.ts:40-48`,
/// `text/requirements/collect.ts:31-38`): the base face plus every style-run face, deduplicated.
fn required_node_faces(node: &SceneNode) -> Vec<(String, String)> {
    let mut faces = Vec::new();
    let mut push = |face: (String, String)| {
        if !faces.contains(&face) {
            faces.push(face);
        }
    };
    push(text_font_face(node, None));
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            push(text_font_face(node, Some(&run.style)));
        }
    }
    faces
}

/// `collectGraphFontRequirements` + `collectNodeFontFaces` (`text/requirements/collect.ts:67-86`):
/// every face needed by `TEXT` nodes inside the subtrees rooted at `node_ids`.
fn collect_export_faces(graph: &Graph, node_ids: &[JsString]) -> Vec<(String, String)> {
    fn visit(graph: &Graph, id: &JsString, faces: &mut Vec<(String, String)>) {
        let Some(node) = graph.node(id) else {
            return;
        };
        if matches!(node.type_.value(), Some(NodeType::Text)) {
            for face in required_node_faces(node) {
                if !faces.contains(&face) {
                    faces.push(face);
                }
            }
        }
        if let Some(children) = node.child_ids.value() {
            for child_id in children {
                visit(graph, child_id, faces);
            }
        }
    }
    let mut faces = Vec::new();
    for id in node_ids {
        visit(graph, id, &mut faces);
    }
    faces
}

fn is_style_loaded(host: &FontHost, family: &str, style: &str) -> bool {
    host.faces()
        .family(family)
        .is_some_and(|loaded| loaded.is_style_loaded(style))
}

/// `isNodeFontLoaded` during `prepareForExport` (`canvas/text/index.ts:66-85, 171-188`):
/// a face that is neither loaded nor settled (`exhausted` by `resolveFontReadiness`) stays
/// `pending`, so `measureTextNode` returns `None` and layout keeps the glyph-width estimate.
/// With `exportFontsSettled = true`, `observedGlyphReadiness` always resolves to `ready` or
/// `substituted` once required faces are ready or substituted.
fn is_node_font_loaded(
    host: &FontHost,
    settled: &HashSet<String>,
    demanded: &RefCell<HashSet<String>>,
    node: &SceneNode,
) -> bool {
    let mut pending = false;
    let mut exhausted = false;
    for (family, style) in required_node_faces(node) {
        if is_style_loaded(host, &family, &style) {
            continue;
        }
        let key = face_demand_key(&family, &style);
        if settled.contains(&key) {
            if host.faces().family(&family).is_some() {
                continue;
            }
            exhausted = true;
        } else {
            // `demandFace` (`canvas/text/index.ts:74`): kicks off async `fontResolver.demandForNode`
            // while returning `'pending'` for the current synchronous layout pass; offline, the
            // demand settles to `'exhausted'` before the next `await` (e.g. the second render in
            // `diff_visual`).
            demanded.borrow_mut().insert(key);
            pending = true;
        }
    }
    if pending {
        return false;
    }
    if exhausted {
        return is_style_loaded(host, DEFAULT_FONT_FAMILY, "Regular");
    }
    true
}

/// `measureTextNode` during `prepareForExport` (`canvas/renderer/fonts.ts:185-199`,
/// `canvas/text/index.ts:190-213`): measures with Skia only when every required face of the node
/// is loaded or was settled for `prepareIds`; unsettled faces return `None` so layout keeps the
/// glyph-width estimate, while recording the async face demand for subsequent exports in the same
/// session.
struct ExportMeasurer {
    host: Rc<FontHost>,
    settled: HashSet<String>,
    demanded: Rc<RefCell<HashSet<String>>>,
}

impl TextMeasurer for ExportMeasurer {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        if !matches!(node.type_.value(), Some(NodeType::Text)) {
            return None;
        }
        if node.text.value().is_none_or(|text| text.0.is_empty()) {
            return None;
        }
        if !is_node_font_loaded(self.host.as_ref(), &self.settled, &self.demanded, node) {
            return None;
        }
        let width = layout_width(node, max_width);
        let mut layout = self.host.layout(node, &ParagraphOptions::default()).ok()?;
        layout.layout(self.host.faces(), width).ok()?;
        Some(TextSize {
            width: layout.longest_line().ceil(),
            height: layout.height().ceil(),
        })
    }
}

/// `prepareForExport(graph, pageId, prepareIds)` (`canvas/renderer/fonts.ts:185-199`,
/// `text/prepare.ts:52-112`): resolves every face for `prepare_ids` the way TS headless does
/// (providers on, configured fetch, default substitutes, fallbacks and Noto emoji), marks
/// unavailable faces of `prepare_ids` as settled (`exhausted`), then lays `page_id` out as
/// derived layout with `ExportMeasurer` over the resolved faces. Returns the font host the
/// renderer must draw with.
fn prepare_for_export(
    graph: &mut Graph,
    page_id: &JsString,
    prepare_ids: &[JsString],
    settled: &mut HashSet<String>,
) -> Result<Rc<FontHost>, String> {
    // One web-capable manager per process, as TS's `fontManager` singleton: catalogs, stylesheets
    // and loaded faces persist across exports and renders.
    let shared = core_font_host::process_host()?;
    {
        let mut host = shared.borrow_mut();
        // TS `headlessRenderNodes` / `headlessRenderThumbnail` await the renderer's bundled
        // `loadFonts` before `prepareForExport`'s `resolveFontReadiness`: the `.pen` read's
        // pending per-node demands settle before the union load (or over the policy's union).
        host.settle_pen_font_demands();
        host.resolve_graph_fonts(graph, prepare_ids, "", true)?;
        let faces = collect_export_faces(graph, prepare_ids);
        for (family, style) in &faces {
            if !host.is_style_loaded(family, style) {
                settled.insert(face_demand_key(family, style));
            }
        }
    }
    let snapshot = shared.borrow_mut().snapshot_faces()?;
    let host = Rc::new(FontHost::from_faces(snapshot));
    let demanded = Rc::new(RefCell::new(HashSet::new()));
    let result = {
        let _guard = measure::install(Rc::new(ExportMeasurer {
            host: Rc::clone(&host),
            settled: settled.clone(),
            demanded: Rc::clone(&demanded),
        }));
        let mut layout_state = core_editor::layout::State::default();
        graph.apply_derived_layout_during(|g| {
            core_editor::layout::compute_all_layouts(&mut layout_state, g, Some(page_id))
        })
    };
    settled.extend(demanded.borrow().iter().cloned());
    result?;
    Ok(host)
}

/// `renderNodesToImage` (`render.ts:349`, `headless.ts:73-74`) on the app's graph: a slice's own
/// region, else the selection as `extractExportGraph` copies it and `prepareSelectionRenderGraph`
/// moves it onto the page.
pub fn render_nodes(
    graph: &mut Graph,
    page_id: &JsString,
    node_id: Option<&JsString>,
    node_ids: &[JsString],
    options: &RenderOptions,
) -> Result<Option<Vec<u8>>, String> {
    let is_slice = export::slice_region(graph, node_ids)?.is_some();
    let prepare_ids = if is_slice {
        page_child_ids(graph, page_id)
    } else {
        node_ids.to_vec()
    };
    let mut settled = HashSet::new();
    let host = prepare_for_export(graph, page_id, &prepare_ids, &mut settled)?;
    let mut state = SkiaState::new();
    state.font_host = Some(host);
    // `prepareForExport` (`raster/headless.ts:74`, `:94`): every font is settled before an
    // export draws, so a family the host lacks draws substituted instead of blank.
    state.export_fonts_settled = true;
    if is_slice {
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

/// `renderNodesToImage` for a selection that may name several sibling (or nested) layers on one
/// page: `selectionRenderGraph` copies each selection root onto the page, then the renderer draws
/// the ids on the content's bounds.
pub fn render_selection(
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &RenderOptions,
) -> Result<Option<Vec<u8>>, String> {
    let mut settled = HashSet::new();
    render_selection_with_settled(graph, page_id, node_ids, options, &mut settled)
}

fn render_selection_with_settled(
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &RenderOptions,
    settled: &mut HashSet<String>,
) -> Result<Option<Vec<u8>>, String> {
    let is_slice = export::slice_region(graph, node_ids)?.is_some();
    let prepare_ids = if is_slice {
        page_child_ids(graph, page_id)
    } else {
        node_ids.to_vec()
    };
    let host = prepare_for_export(graph, page_id, &prepare_ids, settled)?;
    let mut state = SkiaState::new();
    state.font_host = Some(host);
    state.export_fonts_settled = true;
    if is_slice {
        return export::render_nodes_to_image(&mut state, graph, page_id, node_ids, options);
    }
    let (mut extracted, extracted_page) =
        core_editor::extract_export_scope(graph, "page", std::slice::from_ref(page_id))?;
    let page = extracted_page.unwrap_or_else(|| page_id.clone());
    export::prepare_selection_render_graph(graph, &mut extracted, &page, node_ids)?;
    export::render_nodes_to_image(&mut state, &mut extracted, &page, node_ids, options)
}

/// The result `export_image` returns to the MCP server, before base64.
pub struct ImageExport {
    pub bytes: Vec<u8>,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

/// `exportImage` (`tools/vector/export.ts:150`): the layers at a bounded scale, as PNG, JPG or
/// WEBP. Bounds are the selection's `absoluteBoundingBox` union, which the reply reports; the
/// picture itself is the content's visual bounds, as `renderNodesToImage` draws it.
pub fn export_image(
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    format: RasterFormat,
    scale: f64,
    max_edge: f64,
    quality: Option<u32>,
) -> Result<ImageExport, String> {
    for id in node_ids {
        if graph.node(id).is_none() {
            return Err(format!("Node \"{}\" not found", text(id)));
        }
    }
    if !node_ids.iter().filter_map(|id| graph.node(id)).any(visible) {
        return Err("No visible nodes to export".to_owned());
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for id in node_ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        // `node.absoluteBoundingBox` (`getAxisAlignedWorldBounds`): the rotated layer's
        // axis-aligned world box, not its layout x/y and size.
        let bounds = graph.axis_aligned_world_bounds(node);
        let x = bounds.x;
        let y = bounds.y;
        let width = bounds.width;
        let height = bounds.height;
        min_x = js_min(min_x, x);
        min_y = js_min(min_y, y);
        max_x = js_max(max_x, x + width);
        max_y = js_max(max_y, y + height);
    }
    let width = max_x - min_x;
    let height = max_y - min_y;
    let bounded_scale = bounded_raster_scale(width, height, scale, max_edge);
    if bounded_scale <= 0.0 {
        return Err("No visible nodes to export".to_owned());
    }
    let options = RenderOptions {
        scale: bounded_scale,
        format,
        // PNG is lossless, so a quality would only be ignored by the encoder.
        quality: if format == RasterFormat::Png {
            None
        } else {
            quality
        },
        trim_transparent: false,
    };
    let Some(bytes) = render_selection(graph, page_id, node_ids, &options)? else {
        return Err("The renderer returned no image for these nodes".to_owned());
    };
    if bytes.is_empty() {
        return Err("The renderer returned no image for these nodes".to_owned());
    }
    Ok(ImageExport {
        bytes,
        width: js_ceil(width * bounded_scale),
        height: js_ceil(height * bounded_scale),
        scale: bounded_scale,
    })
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
    let prepare_ids = page_child_ids(graph, page_id);
    let mut settled = HashSet::new();
    let host = match prepare_for_export(graph, page_id, &prepare_ids, &mut settled) {
        Ok(host) => host,
        Err(error) => return (None, Some(error)),
    };
    let frame = match export::thumbnail_frame(graph, page_id, THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT) {
        Ok(Some(frame)) => frame,
        Ok(None) => return (None, None),
        Err(error) => return (None, Some(error)),
    };
    let mut state = SkiaState::new();
    state.font_host = Some(host);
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

/// The frame a `.fig` preview reports (`thumbnailFrame`), read before the preview draws: the
/// 512-wide page rectangle the archive's `thumbnail_size` and `render_coordinates` name. It holds
/// no picture yet.
pub fn fig_thumbnail_frame(graph: &mut Graph, page_id: &JsString) -> Option<FigThumbnail> {
    let frame =
        export::thumbnail_frame(graph, page_id, THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT).ok()??;
    Some(FigThumbnail {
        png: Vec::new(),
        size: [f64::from(frame.width), f64::from(frame.height)],
        region: [
            frame.bounds.min_x,
            frame.bounds.min_y,
            frame.bounds.max_x - frame.bounds.min_x,
            frame.bounds.max_y - frame.bounds.min_y,
        ],
    })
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

// --- visual diff (`tools/analyze/diff/visual.ts`) ---

/// The changed region in source-node coordinates, `changedBounds` in `diff_visual`'s result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChangedBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `diff_visual`'s rendered comparison, before base64.
pub struct VisualDiff {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub changed_pixels: u32,
    pub total_pixels: u32,
    pub changed_ratio: f64,
    pub changed_bounds: Option<ChangedBounds>,
    pub size_changed: bool,
}

/// One side of the comparison: the decoded render and where its pixel (0,0) sits in the world.
struct Rendered {
    image: RgbaImage,
    origin_x: f64,
    origin_y: f64,
}

fn render_node(
    graph: &mut Graph,
    id: &JsString,
    scale: f64,
    settled: &mut HashSet<String>,
) -> Result<Rendered, String> {
    let Some(page_id) = graph.page_of(id) else {
        return Err(format!("Node \"{}\" has no visible content", text(id)));
    };
    let Some(bounds) = export::compute_content_bounds(graph, std::slice::from_ref(id))? else {
        return Err(format!("Node \"{}\" has no visible content", text(id)));
    };
    let options = RenderOptions {
        scale,
        format: RasterFormat::Png,
        quality: None,
        trim_transparent: false,
    };
    let bytes =
        render_selection_with_settled(graph, &page_id, std::slice::from_ref(id), &options, settled)
            .map_err(|_| format!("Node \"{}\" could not be rendered", text(id)))?;
    let image = bytes
        .as_deref()
        .and_then(|bytes| decode_png(bytes).ok())
        .ok_or_else(|| format!("Node \"{}\" could not be rendered", text(id)))?;
    Ok(Rendered {
        image,
        origin_x: bounds.min_x,
        origin_y: bounds.min_y,
    })
}

/// `padImage`: copy into a transparent canvas of the given size, so differently sized renders
/// compare.
fn pad_image(image: &RgbaImage, width: u32, height: u32) -> Vec<u8> {
    if image.width == width && image.height == height {
        return image.data.clone();
    }
    let mut data = vec![0u8; width as usize * height as usize * 4];
    let row = image.width as usize * 4;
    for y in 0..image.height as usize {
        let start = y * row;
        let at = y * width as usize * 4;
        data[at..at + row].copy_from_slice(&image.data[start..start + row]);
    }
    data
}

fn changed_pixel_bounds(output: &[u8], width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let (mut min_x, mut min_y) = (width, height);
    let (mut max_x, mut max_y) = (0u32, 0u32);
    let mut found = false;
    for y in 0..height {
        for x in 0..width {
            let at = ((y * width + x) * 4) as usize;
            if output[at] != 255 || output[at + 1] != 0 || output[at + 2] != 0 {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + 1);
            max_y = max_y.max(y + 1);
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}

/// `round(value)` in `visual.ts`: `Math.round(value * 100) / 100`.
fn round2(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}

/// `diff_visual` (`visual.ts:74`): render both layers at one scale, pad to the larger size, and
/// paint pixelmatch's mismatches in red over a faded grayscale copy of `from`.
pub fn visual_diff(
    graph: &mut Graph,
    from: &JsString,
    to: &JsString,
    scale: f64,
    max_edge: f64,
    threshold: f64,
) -> Result<VisualDiff, String> {
    if graph.node(from).is_none() {
        return Err(format!("Node \"{}\" not found", text(from)));
    }
    if graph.node(to).is_none() {
        return Err(format!("Node \"{}\" not found", text(to)));
    }
    let Some(from_bounds) = export::compute_content_bounds(graph, std::slice::from_ref(from))?
    else {
        return Err("Both nodes need visible content to compare".to_owned());
    };
    let Some(to_bounds) = export::compute_content_bounds(graph, std::slice::from_ref(to))? else {
        return Err("Both nodes need visible content to compare".to_owned());
    };
    let scale = bounded_raster_scale(
        js_max(
            from_bounds.max_x - from_bounds.min_x,
            to_bounds.max_x - to_bounds.min_x,
        ),
        js_max(
            from_bounds.max_y - from_bounds.min_y,
            to_bounds.max_y - to_bounds.min_y,
        ),
        scale,
        max_edge,
    );
    if scale <= 0.0 {
        return Err("Both nodes need visible content to compare".to_owned());
    }

    let mut settled = HashSet::new();
    let before = render_node(graph, from, scale, &mut settled)?;
    let after = render_node(graph, to, scale, &mut settled)?;

    let width = before.image.width.max(after.image.width);
    let height = before.image.height.max(after.image.height);
    let before_padded = pad_image(&before.image, width, height);
    let after_padded = pad_image(&after.image, width, height);
    let mut output = vec![0u8; width as usize * height as usize * 4];
    let changed_pixels = pixelmatch(
        &before_padded,
        &after_padded,
        &mut output,
        width,
        height,
        threshold,
    )?;
    let png = encode_rgba_png(&RgbaImage {
        width,
        height,
        data: output.clone(),
    })
    .map_err(|_| "Visual diff image could not be encoded".to_owned())?;

    let pixels = changed_pixel_bounds(&output, width, height);
    let (origin_x, origin_y) = graph.get_absolute_position(from);
    let total_pixels = width as u64 * height as u64;
    let changed_ratio = if total_pixels > 0 {
        js_round(changed_pixels as f64 / total_pixels as f64 * 10_000.0) / 10_000.0
    } else {
        0.0
    };
    Ok(VisualDiff {
        png,
        width,
        height,
        scale,
        changed_pixels,
        total_pixels: u32::try_from(total_pixels).unwrap_or(u32::MAX),
        changed_ratio,
        changed_bounds: pixels.map(|(min_x, min_y, max_x, max_y)| ChangedBounds {
            x: round2(before.origin_x - origin_x + f64::from(min_x) / scale),
            y: round2(before.origin_y - origin_y + f64::from(min_y) / scale),
            width: round2(f64::from(max_x - min_x) / scale),
            height: round2(f64::from(max_y - min_y) / scale),
        }),
        size_changed: before.image.width != after.image.width
            || before.image.height != after.image.height,
    })
}

/// `Uint8Array` assignment (`ToUint8`): truncate toward zero, then wrap modulo 256.
fn to_byte(value: f64) -> u8 {
    if value.is_nan() {
        return 0;
    }
    let truncated = value.trunc();
    (truncated as i64).rem_euclid(256) as u8
}

fn draw_pixel(output: &mut [u8], pos: usize, r: u8, g: u8, b: u8) {
    output[pos] = r;
    output[pos + 1] = g;
    output[pos + 2] = b;
    output[pos + 3] = 255;
}

fn draw_gray_pixel(img: &[u8], pos: usize, alpha: f64, output: &mut [u8]) {
    let luminance = f64::from(img[pos]) * 0.29889531
        + f64::from(img[pos + 1]) * 0.58662247
        + f64::from(img[pos + 2]) * 0.11448223;
    let value = 255.0 + (luminance - 255.0) * alpha * f64::from(img[pos + 3]) / 255.0;
    let value = to_byte(value);
    draw_pixel(output, pos, value, value, value);
}

fn checker_background(pos: usize) -> (f64, f64, f64) {
    let k = pos as f64;
    let rb = 48.0 + 159.0 * (pos % 2) as f64;
    let gb = 48.0 + 159.0 * (((k / std::f64::consts::GOLDEN_RATIO) as i64 % 2) as f64);
    let bb = 48.0 + 159.0 * (((k / 2.618_033_988_749_895) as i64 % 2) as f64);
    (rb, gb, bb)
}

fn color_delta(img1: &[u8], img2: &[u8], k: usize, m: usize) -> f64 {
    let r1 = f64::from(img1[k]);
    let g1 = f64::from(img1[k + 1]);
    let b1 = f64::from(img1[k + 2]);
    let a1 = f64::from(img1[k + 3]);
    let r2 = f64::from(img2[m]);
    let g2 = f64::from(img2[m + 1]);
    let b2 = f64::from(img2[m + 2]);
    let a2 = f64::from(img2[m + 3]);

    let mut dr = r1 - r2;
    let mut dg = g1 - g2;
    let mut db = b1 - b2;
    let da = a1 - a2;

    if a1 < 255.0 || a2 < 255.0 {
        let (rb, gb, bb) = checker_background(k);
        dr = (r1 * a1 - r2 * a2 - rb * da) / 255.0;
        dg = (g1 * a1 - g2 * a2 - gb * da) / 255.0;
        db = (b1 * a1 - b2 * a2 - bb * da) / 255.0;
    }

    let y = dr * 0.29889531 + dg * 0.58662247 + db * 0.11448223;
    let i = dr * 0.59597799 - dg * 0.27417610 - db * 0.32180189;
    let q = dr * 0.21147017 - dg * 0.52261711 + db * 0.31114694;
    let delta = 0.5053 * y * y + 0.299 * i * i + 0.1957 * q * q;
    if y > 0.0 { -delta } else { delta }
}

fn brightness_delta(img: &[u8], k: usize, m: usize, center: (u8, u8, u8, u8)) -> f64 {
    let (r1, g1, b1, a1) = center;
    let r2 = img[m];
    let g2 = img[m + 1];
    let b2 = img[m + 2];
    let a2 = img[m + 3];

    let mut dr = f64::from(r1) - f64::from(r2);
    let mut dg = f64::from(g1) - f64::from(g2);
    let mut db = f64::from(b1) - f64::from(b2);
    let da = f64::from(a1) - f64::from(a2);
    if dr == 0.0 && dg == 0.0 && db == 0.0 && da == 0.0 {
        return 0.0;
    }
    if a1 < 255 || a2 < 255 {
        let (rb, gb, bb) = checker_background(k);
        dr = (f64::from(r1) * f64::from(a1) - f64::from(r2) * f64::from(a2) - rb * da) / 255.0;
        dg = (f64::from(g1) * f64::from(a1) - f64::from(g2) * f64::from(a2) - gb * da) / 255.0;
        db = (f64::from(b1) * f64::from(a1) - f64::from(b2) * f64::from(a2) - bb * da) / 255.0;
    }
    dr * 0.29889531 + dg * 0.58662247 + db * 0.11448223
}

fn has_many_siblings(img: &[u8], x1: u32, y1: u32, width: u32, height: u32) -> bool {
    let x0 = x1.saturating_sub(1);
    let y0 = y1.saturating_sub(1);
    let x2 = (x1 + 1).min(width - 1);
    let y2 = (y1 + 1).min(height - 1);
    let pixel = |x: u32, y: u32| {
        let at = ((y * width + x) * 4) as usize;
        &img[at..at + 4]
    };
    let value = pixel(x1, y1);
    let mut zeroes = u32::from(x1 == x0 || x1 == x2 || y1 == y0 || y1 == y2);
    for x in x0..=x2 {
        for y in y0..=y2 {
            if x == x1 && y == y1 {
                continue;
            }
            zeroes += u32::from(value == pixel(x, y));
            if zeroes > 2 {
                return true;
            }
        }
    }
    false
}

fn antialiased(img: &[u8], other: &[u8], x1: u32, y1: u32, width: u32, height: u32) -> bool {
    let x0 = x1.saturating_sub(1);
    let y0 = y1.saturating_sub(1);
    let x2 = (x1 + 1).min(width - 1);
    let y2 = (y1 + 1).min(height - 1);
    let pos4 = ((y1 * width + x1) * 4) as usize;
    let center = (img[pos4], img[pos4 + 1], img[pos4 + 2], img[pos4 + 3]);
    let mut zeroes = u32::from(x1 == x0 || x1 == x2 || y1 == y0 || y1 == y2);
    let mut min = 0.0f64;
    let mut max = 0.0f64;
    let (mut min_x, mut min_y) = (0u32, 0u32);
    let (mut max_x, mut max_y) = (0u32, 0u32);

    for x in x0..=x2 {
        for y in y0..=y2 {
            if x == x1 && y == y1 {
                continue;
            }
            let delta = brightness_delta(img, pos4, ((y * width + x) * 4) as usize, center);
            if delta == 0.0 {
                zeroes += 1;
                if zeroes > 2 {
                    return false;
                }
            } else if delta < min {
                min = delta;
                min_x = x;
                min_y = y;
            } else if delta > max {
                max = delta;
                max_x = x;
                max_y = y;
            }
        }
    }
    if min == 0.0 || max == 0.0 {
        return false;
    }
    (has_many_siblings(img, min_x, min_y, width, height)
        && has_many_siblings(other, min_x, min_y, width, height))
        || (has_many_siblings(img, max_x, max_y, width, height)
            && has_many_siblings(other, max_x, max_y, width, height))
}

/// pixelmatch 7.2.0 (`node_modules/pixelmatch/index.js`) with `diffColor [255,0,0]`,
/// `includeAA` off, `alpha 0.1`, `checkerboard` on and `diffColorAlt` the diff color: the
/// options `visual.ts` passes.
fn pixelmatch(
    img1: &[u8],
    img2: &[u8],
    output: &mut [u8],
    width: u32,
    height: u32,
    threshold: f64,
) -> Result<u32, String> {
    let expected = width as usize * height as usize * 4;
    if img1.len() != img2.len() || img1.len() != expected || output.len() != expected {
        return Err("Image sizes do not match.".to_owned());
    }
    let len = width as usize * height as usize;
    let mut identical = true;
    for i in 0..len {
        let at = i * 4;
        if img1[at..at + 4] != img2[at..at + 4] {
            identical = false;
            break;
        }
    }
    if identical {
        for i in 0..len {
            draw_gray_pixel(img1, i * 4, 0.1, output);
        }
        return Ok(0);
    }

    let max_delta = 35215.0 * threshold * threshold;
    let mut diff = 0u32;
    for i in 0..len {
        let pos = i * 4;
        let delta = if img1[pos..pos + 4] == img2[pos..pos + 4] {
            0.0
        } else {
            color_delta(img1, img2, pos, pos)
        };
        let x = (i % width as usize) as u32;
        let y = (i / width as usize) as u32;
        if delta.abs() > max_delta {
            let excluded = antialiased(img1, img2, x, y, width, height)
                || antialiased(img2, img1, x, y, width, height);
            if excluded {
                draw_pixel(output, pos, 255, 255, 0);
            } else {
                draw_pixel(output, pos, 255, 0, 0);
                diff += 1;
            }
        } else {
            draw_gray_pixel(img1, pos, 0.1, output);
        }
    }
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::pixelmatch;
    use sha2::{Digest, Sha256};

    /// The process font host and its configuration are one global per test binary.
    static FONT_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// pixelmatch 7.2.0's output on a seeded 37x23 pair, as the JS package computes it
    /// (`bun` run of the package with the same generator): 758 red pixels, this output hash.
    #[test]
    fn pixelmatch_matches_the_package() {
        let mut state: u32 = 123_456_789;
        let mut rnd = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 24
        };
        let width = 37u32;
        let height = 23u32;
        let mut make = |noise: bool| {
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let mut value = rnd();
                if i % 4 == 3 {
                    value = if value < 60 { 0 } else { 255 };
                } else if i % 4 != 0 {
                    value = if value < 20 { 255 } else { value };
                }
                let value = if noise && i % 7 == 0 {
                    value.wrapping_add(40) & 255
                } else {
                    value
                };
                *pixel = value as u8;
            }
            pixels
        };
        let img1 = make(false);
        let img2 = make(true);
        let mut output = vec![0u8; (width * height * 4) as usize];
        let changed = pixelmatch(&img1, &img2, &mut output, width, height, 0.1).expect("diff");
        assert_eq!(changed, 758);
        let digest = Sha256::digest(&output);
        assert_eq!(
            format!("{digest:x}"),
            "af14240dacfebfb7f6d2e6008317163a4a7a2822b8d22e3c28ac5d3ed6e4ee00"
        );
    }

    #[test]
    fn prepare_for_export_resolves_recorded_web_fonts_and_rejects_unresolvable_noto() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use scene_graph::types::{JsString, NodeField, NodePatch, Slot, TextAutoResize};

        let _fonts = FONT_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        core_font_host::reset_process_fonts();
        core_font_host::FontHost::configure_recorded_web_fonts(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses"),
        )
        .expect("the font recording configures");
        let prepare_one = |family: &str, text: &str| {
            let next_id = RefCell::new(0u32);
            let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
                let mut n = next_id.borrow_mut();
                let id = format!("0:{}", *n);
                *n += 1;
                id
            }));
            let mut graph = scene_graph::scene::Graph::new(id_gen).expect("graph");
            let page_id = graph.get_pages(false)[0].clone();
            graph
                .create_node(
                    "TEXT",
                    &page_id,
                    &NodePatch(vec![
                        NodeField::Text(Slot::Value(JsString::from(text))),
                        NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                        NodeField::Fontsize(Slot::Value(24.0)),
                        NodeField::Fontweight(Slot::Value(400.0)),
                        NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
                    ]),
                )
                .expect("text");
            let mut settled = std::collections::HashSet::new();
            (
                super::prepare_for_export(
                    &mut graph,
                    &page_id,
                    std::slice::from_ref(&page_id),
                    &mut settled,
                )
                .expect("prepare"),
                settled,
            )
        };
        let (web_host, _) = prepare_one("Geist", "Hello");
        assert!(
            web_host.faces().loaded_bytes("Geist", "Regular").is_some(),
            "the recorded Google family is downloaded into the renderer host"
        );
        let (emoji_host, _) = prepare_one("Inter", "🎨");
        assert!(
            emoji_host
                .faces()
                .loaded_bytes(core_font_host::NOTO_COLOR_EMOJI_FAMILY, "Regular")
                .is_none(),
            "the real provider catalogs resolve no Noto Color Emoji, as TS resolves none"
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[test]
    fn prepare_for_export_shares_one_process_font_manager_and_its_caches() {
        use std::cell::{Cell, RefCell};
        use std::path::PathBuf;
        use std::rc::Rc;

        use core_font_host::{
            FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch, reset_process_fonts,
        };
        use scene_graph::types::{JsString, NodeField, NodePatch, Slot, TextAutoResize};

        let _fonts = FONT_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        struct CountingFetch {
            count: Rc<Cell<usize>>,
            body: Vec<u8>,
            css: String,
            meta: Vec<u8>,
        }

        impl WebFontFetch for CountingFetch {
            fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
                self.count.set(self.count.get() + 1);
                if url.starts_with("https://fonts.googleapis.com/css2") {
                    return Ok(FetchResponse::new(200, self.css.clone().into_bytes()));
                }
                if url == "https://shards.test/regular.ttf" {
                    return Ok(FetchResponse::new(200, self.body.clone()));
                }
                if url.starts_with("https://fonts.google.com/metadata") {
                    return Ok(FetchResponse::new(200, self.meta.clone()));
                }
                Ok(FetchResponse::new(404, Vec::new()))
            }
        }

        reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
        let body = std::fs::read(root.join("fonts/InterVariable-Named.ttf")).expect("font");
        let meta = std::fs::read(root.join("catalog/google.json")).expect("metadata");
        let count = Rc::new(Cell::new(0usize));
        let host = core_font_host::process_host().expect("process host");
        host.borrow_mut().set_online_font_providers(&[
            (ProviderId::Google, true),
            (ProviderId::Fontsource, false),
            (ProviderId::Bunny, false),
            (ProviderId::Fontshare, false),
        ]);
        host.borrow_mut()
            .set_web_font_fetch(Some(Box::new(CountingFetch {
                count: count.clone(),
                body,
                meta,
                css: "@font-face { font-family: 'Geist'; font-style: normal; \
                  font-weight: 400; src: url(https://shards.test/regular.ttf) \
                  format('woff2'); unicode-range: U+0000-00FF; }\n"
                    .to_owned(),
            })));

        let next_id = RefCell::new(0u32);
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
            let mut n = next_id.borrow_mut();
            let id = format!("0:{}", *n);
            *n += 1;
            id
        }));
        let mut graph = scene_graph::scene::Graph::new(id_gen).expect("graph");
        let page_id = graph.get_pages(false)[0].clone();
        graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Hello"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Geist"))),
                    NodeField::Fontsize(Slot::Value(16.0)),
                    NodeField::Fontweight(Slot::Value(400.0)),
                    NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
                ]),
            )
            .expect("text");

        let mut settled = std::collections::HashSet::new();
        let first = super::prepare_for_export(
            &mut graph,
            &page_id,
            std::slice::from_ref(&page_id),
            &mut settled,
        )
        .expect("first prepare");
        assert!(first.faces().loaded_bytes("Geist", "Regular").is_some());
        let after_first = count.get();
        assert!(after_first > 0, "the first export downloaded the face");
        let second = super::prepare_for_export(
            &mut graph,
            &page_id,
            std::slice::from_ref(&page_id),
            &mut settled,
        )
        .expect("second prepare");
        assert!(second.faces().loaded_bytes("Geist", "Regular").is_some());
        assert_eq!(
            count.get(),
            after_first,
            "a second export in the same process reuses the manager's loaded face and caches"
        );
        reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[test]
    fn prepare_for_export_settles_only_prepare_ids_faces() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use scene_graph::types::{
            AxisSizingMode, JsString, LayoutMode, NodeField, NodePatch, Slot, TextAutoResize,
        };

        let _fonts = FONT_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();

        let next_id = RefCell::new(0u32);
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
            let mut n = next_id.borrow_mut();
            let id = format!("0:{}", *n);
            *n += 1;
            id
        }));
        let mut graph = scene_graph::scene::Graph::new(id_gen).expect("graph");
        let page_id = graph.get_pages(false)[0].clone();

        let make_frame_with_text =
            |g: &mut scene_graph::scene::Graph, family: &str, text: &str| -> (JsString, JsString) {
                let fp = NodePatch(vec![
                    NodeField::Layoutmode(Slot::Value(LayoutMode::Horizontal)),
                    NodeField::Primaryaxissizing(Slot::Value(AxisSizingMode::Hug)),
                    NodeField::Counteraxissizing(Slot::Value(AxisSizingMode::Hug)),
                ]);
                let frame = g.create_node("FRAME", &page_id, &fp).expect("frame");

                let tp = NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from(text))),
                    NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                    NodeField::Fontsize(Slot::Value(14.0)),
                    NodeField::Fontweight(Slot::Value(400.0)),
                    NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
                ]);
                let text_node = g.create_node("TEXT", &frame, &tp).expect("text");
                (frame, text_node)
            };

        let (frame_a, text_a) = make_frame_with_text(&mut graph, "Geist", "Status");
        let (frame_b, text_b) = make_frame_with_text(&mut graph, "JetBrains Mono", "Status");
        let (frame_c, text_c) = make_frame_with_text(&mut graph, "Inter", "Status");

        // Initial headless sizing (before any export) sizes every auto-resizing text with the
        // glyph-width estimate.
        for id in [&text_a, &text_b, &text_c] {
            core_editor::e6::size_auto_resizing_text(&mut graph, id, false).expect("initial size");
        }

        let estimate = core_editor::e6::text_size(graph.node(&text_b).expect("b"), None);
        let skia_host = super::FontHost::new().expect("host");
        let skia_size = {
            let mut layout = skia_host
                .layout(
                    graph.node(&text_c).expect("c"),
                    &super::ParagraphOptions::default(),
                )
                .expect("layout");
            layout
                .layout(
                    skia_host.faces(),
                    super::layout_width(graph.node(&text_c).expect("c"), None),
                )
                .expect("shape");
            (layout.longest_line().ceil(), layout.height().ceil())
        };
        assert_ne!(
            estimate.0, skia_size.0,
            "test text must distinguish glyph-width estimate from Skia measurement"
        );

        // Export only frame_a ("Geist"): frame_a settles to Skia (Inter substitute),
        // frame_b ("JetBrains Mono") stays unsettled and keeps the glyph-width estimate,
        // frame_c ("Inter") is already loaded and measures with Skia.
        let mut settled = std::collections::HashSet::new();
        let _host = super::prepare_for_export(
            &mut graph,
            &page_id,
            std::slice::from_ref(&frame_a),
            &mut settled,
        )
        .expect("prepare");

        assert_eq!(
            graph.node(&text_a).expect("a").width.value().copied(),
            Some(skia_size.0),
            "exported Geist should use Skia"
        );
        assert_eq!(
            graph.node(&frame_a).expect("fa").width.value().copied(),
            Some(skia_size.0),
            "exported Geist hug frame should use Skia"
        );
        assert_eq!(
            graph.node(&text_b).expect("b").width.value().copied(),
            Some(estimate.0),
            "non-exported JetBrains Mono should keep estimate on first export"
        );
        assert_eq!(
            graph.node(&frame_b).expect("fb").width.value().copied(),
            Some(estimate.0),
            "non-exported JetBrains Mono hug frame should keep estimate on first export"
        );
        assert_eq!(
            graph.node(&text_c).expect("c").width.value().copied(),
            Some(skia_size.0),
            "loaded Inter should use Skia"
        );
        assert_eq!(
            graph.node(&frame_c).expect("fc").width.value().copied(),
            Some(skia_size.0),
            "loaded Inter hug frame should use Skia"
        );

        // A second prepare_for_export in the same session (like diff_visual's second render)
        // sees the JetBrains Mono face that the first pass's demandFace settled asynchronously.
        let _host = super::prepare_for_export(
            &mut graph,
            &page_id,
            std::slice::from_ref(&frame_a),
            &mut settled,
        )
        .expect("second prepare");
        assert_eq!(
            graph.node(&text_b).expect("b").width.value().copied(),
            Some(skia_size.0),
            "second export sees demanded JetBrains Mono as settled"
        );
        assert_eq!(
            graph.node(&frame_b).expect("fb").width.value().copied(),
            Some(skia_size.0),
            "second export updates hug frame for demanded JetBrains Mono"
        );
        core_font_host::reset_process_fonts();
        core_font_host::configure_process_fetch_offline();
    }

    #[test]
    fn export_font_prepare_ids_expands_a_slice_to_the_page_children() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

        let _fonts = FONT_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let next_id = RefCell::new(0u32);
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
            let mut n = next_id.borrow_mut();
            let id = format!("0:{}", *n);
            *n += 1;
            id
        }));
        let mut graph = scene_graph::scene::Graph::new(id_gen).expect("graph");
        let page_id = graph.get_pages(false)[0].clone();
        let text_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Hello"))),
                    NodeField::Width(Slot::Value(80.0)),
                    NodeField::Height(Slot::Value(20.0)),
                ]),
            )
            .expect("text");
        let slice_id = graph
            .create_node(
                "SLICE",
                &page_id,
                &NodePatch(vec![
                    NodeField::X(Slot::Value(10.0)),
                    NodeField::Y(Slot::Value(20.0)),
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(50.0)),
                ]),
            )
            .expect("slice");
        let children = graph
            .node(&page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .expect("page children");
        let prepared = super::font_prepare_ids(&mut graph, &page_id, &[slice_id])
            .expect("a slice prepares the page");
        assert_eq!(prepared, children, "a slice expands to every page child");
        let direct = super::font_prepare_ids(&mut graph, &page_id, std::slice::from_ref(&text_id))
            .expect("a node keeps its id");
        assert_eq!(direct, vec![text_id], "a non-slice prepares its ids");
    }
}
