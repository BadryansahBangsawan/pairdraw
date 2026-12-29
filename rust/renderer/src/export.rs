//! Raster export: the port of `packages/core/src/io/formats/raster/render.ts`, finished by
//! `rust/shared/core-raster-export` (`finish_raster_export_from_image`, `assert_export_size`,
//! `export_render_scale`, `thumbnail_dimensions`).
//!
//! `render_to_surface` mirrors `renderToSurface` (`render.ts:139`): the 2× supersampled
//! `MakeRasterDirectSurface` in the document's colour space, the export's `supersampledOutput`
//! matrix, `renderSceneToCanvas`, the snapshot, the 2× downsample, the transparent trim and the
//! encode. `render_nodes_to_image` draws a layer or a page, `render_thumbnail` the page preview a
//! `.fig` write stores, and `draw_region_to_image` a slice.
//!
//! The graph an export draws is prepared by the caller, which owns `extractExportGraph`
//! (`core-editor`'s `e9::subgraph`): `prepare_selection_render_graph` does the
//! `prepareSelectionRenderGraph` half (`render.ts:296`).

use core_raster_export::precision::with_canvaskit_precision;
use core_raster_export::{
    DocumentColorSpace, RasterExportOptions, assert_export_size, export_render_scale,
    finish_raster_export_from_image, thumbnail_dimensions,
};
use scene_graph::matrix::Mat3;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::local_transform_from_world;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::types::{Color, JsString, NodeField, NodePatch, Slot};
use skia_safe::{AlphaType, Canvas, Color4f, ColorType, ImageInfo, Matrix, surfaces};

use crate::SkiaState;
use crate::colors::{self, ColorProfile};
use crate::scene::render_scene_to_canvas;

pub use core_raster_export::RasterFormat;

/// `CANVAS_BG_COLOR` (`constants.ts`): the page colour a page with no stored background draws.
pub const CANVAS_BG_COLOR: Color = Color {
    r: 0.96,
    g: 0.96,
    b: 0.96,
    a: 1.0,
};

/// The fit a thumbnail shows (`thumbnailFrame`, `render.ts:417`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThumbnailFrame {
    pub bounds: VisualBounds,
    pub scale: f64,
    pub width: u32,
    pub height: u32,
}

/// `RenderOptions` (`render.ts:14`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub scale: f64,
    pub format: RasterFormat,
    pub quality: Option<u32>,
    pub trim_transparent: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            scale: 1.0,
            format: RasterFormat::Png,
            quality: None,
            trim_transparent: false,
        }
    }
}

/// The encoder quality a format defaults to (`render.ts:387`).
fn quality_of(format: RasterFormat, quality: Option<u32>) -> u32 {
    quality.unwrap_or(if format == RasterFormat::Png { 100 } else { 90 })
}

/// A Skia matrix in CanvasKit's row-major nine-array order.
fn matrix_9(m: &Matrix) -> [f64; 9] {
    let mut out = [0.0; 9];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = f64::from(m[index]);
    }
    out
}

/// `Math.round(value)` for a non-negative value.
fn round_pixels(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `renderToSurface` (`render.ts:139`): draws `graph`'s `page_id` onto a 2× supersampled surface
/// of `width`×`height` pixels, sets up the canvas with `setup`, and finishes the export.
#[expect(
    clippy::too_many_arguments,
    reason = "renderToSurface's own parameter list: the size, the format, the setup and the trim"
)]
pub fn render_to_surface(
    state: &mut SkiaState,
    graph: &Graph,
    page_id: &JsString,
    width: u32,
    height: u32,
    format: RasterFormat,
    quality: u32,
    setup: impl FnOnce(&Canvas),
    trim_transparent: bool,
) -> Result<Vec<u8>, String> {
    state.use_document_color_space(Some(&graph.document_color_space));
    let document_space =
        DocumentColorSpace::from_profile(Some(&graph.document_color_space.to_string()));
    let render_scale = export_render_scale(width, height);
    let render_width = width
        .checked_mul(render_scale)
        .ok_or_else(|| format!("Could not allocate a {width}×{height} export surface."))?;
    let render_height = height
        .checked_mul(render_scale)
        .ok_or_else(|| format!("Could not allocate a {width}×{height} export surface."))?;
    let allocate_error =
        || format!("Could not allocate a {render_width}×{render_height} export surface.");
    let columns = i32::try_from(render_width).map_err(|_| allocate_error())?;
    let rows = i32::try_from(render_height).map_err(|_| allocate_error())?;
    let row_bytes = usize::try_from(render_width)
        .map_err(|_| allocate_error())?
        .checked_mul(4)
        .ok_or_else(allocate_error)?;
    let info = ImageInfo::new(
        (columns, rows),
        // Skia's fast CPU path takes the system's own channel order only: RGBA on macOS and in
        // CanvasKit, BGRA on Linux and Windows. With RGBA there, edges come out up to 3 levels off.
        ColorType::N32,
        AlphaType::Premul,
        Some(document_space.to_skia()),
    );
    let mut surface = surfaces::raster(&info, Some(row_bytes), None).ok_or_else(allocate_error)?;

    let drawn_for = state.supersampled_output;
    {
        let canvas = surface.canvas();
        canvas.scale((render_scale as f32, render_scale as f32));
        setup(canvas);
        state.supersampled_output = if render_scale > 1 {
            let inverse = 1.0 / f64::from(render_scale);
            let mut output_from_world = Matrix::new_all(
                inverse as f32,
                0.0,
                0.0,
                0.0,
                inverse as f32,
                0.0,
                0.0,
                0.0,
                1.0,
            );
            // `Matrix.multiply(scaled(1 / renderScale), canvas.getTotalMatrix())`: the canvas
            // places a point first, then the supersampling is taken out.
            output_from_world.pre_concat(&canvas.local_to_device_as_3x3());
            Some(matrix_9(&output_from_world))
        } else {
            None
        };
        with_canvaskit_precision(|| render_scene_to_canvas(state, canvas, graph, page_id));
    }
    let image = surface.image_snapshot();
    let result = finish_raster_export_from_image(
        &image,
        width,
        height,
        document_space,
        RasterExportOptions {
            format,
            quality,
            trim_transparent,
        },
    )
    .map_err(|error| error.to_string());
    state.supersampled_output = drawn_for;
    result
}

/// The page-space bounds of a single slice (`sliceRegion`, `render.ts:474`), otherwise `None`.
pub fn slice_region(
    graph: &mut Graph,
    node_ids: &[JsString],
) -> Result<Option<VisualBounds>, String> {
    if node_ids.len() != 1 {
        return Ok(None);
    }
    let Some(id) = node_ids.first() else {
        return Ok(None);
    };
    let is_slice = graph
        .node(id)
        .and_then(|node| node.type_.value().copied())
        .is_some_and(|kind| kind == scene_graph::types::NodeType::Slice);
    if !is_slice {
        return Ok(None);
    }
    let ids = [id.clone()];
    graph
        .compute_descendant_visual_bounds(&ids)
        .map_err(|error| error.to_string())
}

/// `computeContentBounds` (`render.ts:93`): the visual bounds of `node_ids` and their children.
pub fn compute_content_bounds(
    graph: &mut Graph,
    node_ids: &[JsString],
) -> Result<Option<VisualBounds>, String> {
    graph
        .compute_descendant_visual_bounds(node_ids)
        .map_err(|error| error.to_string())
}

/// `renderNodesToImage` (`render.ts:349`) on a graph the caller has already extracted and
/// prepared: a slice's region, else the selection's content bounds scaled by `options.scale`.
pub fn render_nodes_to_image(
    state: &mut SkiaState,
    graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &RenderOptions,
) -> Result<Option<Vec<u8>>, String> {
    if !node_ids
        .iter()
        .all(|id| graph.page_of(id).as_ref() == Some(page_id))
    {
        return Err("Raster export selection must stay on a single page".to_owned());
    }

    let region = slice_region(graph, node_ids)?;
    if let Some(region) = region {
        // `renderNodesToImage` clears a slice's region transparent, or white for JPEG.
        let clear = if options.format == RasterFormat::Jpg {
            Color4f::new(1.0, 1.0, 1.0, 1.0)
        } else {
            Color4f::new(0.0, 0.0, 0.0, 0.0)
        };
        return draw_region_to_image(state, graph, page_id, region, options.scale, options, clear);
    }

    let Some(bounds) = compute_content_bounds(graph, node_ids)? else {
        return Ok(None);
    };
    let content_width = bounds.max_x - bounds.min_x;
    let content_height = bounds.max_y - bounds.min_y;
    if content_width <= 0.0 || content_height <= 0.0 {
        return Ok(None);
    }
    let pixel_width = (content_width * options.scale).ceil();
    let pixel_height = (content_height * options.scale).ceil();
    if pixel_width <= 0.0 || pixel_height <= 0.0 {
        return Ok(None);
    }
    let width = u32::try_from(pixel_width as u64).unwrap_or(u32::MAX);
    let height = u32::try_from(pixel_height as u64).unwrap_or(u32::MAX);
    assert_export_size(width, height).map_err(|error| error.to_string())?;

    let quality = quality_of(options.format, options.quality);
    let min_x = bounds.min_x;
    let min_y = bounds.min_y;
    let scale = options.scale;
    let clear = if options.format == RasterFormat::Jpg {
        Color4f::new(1.0, 1.0, 1.0, 1.0)
    } else {
        Color4f::new(0.0, 0.0, 0.0, 0.0)
    };
    render_to_surface(
        state,
        graph,
        page_id,
        width,
        height,
        options.format,
        quality,
        |canvas| {
            // JPEG has no transparency; Figma fills whatever the layer leaves clear with white.
            canvas.clear(clear);
            canvas.scale((scale as f32, scale as f32));
            canvas.translate((-min_x as f32, -min_y as f32));
        },
        options.trim_transparent,
    )
    .map(Some)
}

/// `thumbnailFrame` (`render.ts:417`): the page region a thumbnail fitted into `width` by `height`
/// pixels shows, skipping slices.
pub fn thumbnail_frame(
    graph: &mut Graph,
    page_id: &JsString,
    width: u32,
    height: u32,
) -> Result<Option<ThumbnailFrame>, String> {
    let Some(page) = graph.node(page_id) else {
        return Ok(None);
    };
    let content_ids: Vec<JsString> = page
        .child_ids
        .value()
        .map(|ids| {
            ids.iter()
                .filter(|id| {
                    graph
                        .node(id)
                        .and_then(|node| node.type_.value().copied())
                        .is_none_or(|kind| kind != scene_graph::types::NodeType::Slice)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if content_ids.is_empty() {
        return Ok(None);
    }
    let Some(bounds) = compute_content_bounds(graph, &content_ids)? else {
        return Ok(None);
    };
    let content_width = bounds.max_x - bounds.min_x;
    let content_height = bounds.max_y - bounds.min_y;
    if content_width <= 0.0 || content_height <= 0.0 {
        return Ok(None);
    }
    let Some((pixel_width, pixel_height, scale)) =
        thumbnail_dimensions(content_width, content_height, width, height)
    else {
        return Ok(None);
    };
    Ok(Some(ThumbnailFrame {
        bounds,
        scale,
        width: pixel_width,
        height: pixel_height,
    }))
}

/// `renderThumbnail` (`render.ts:444`): the page preview filled with its stored `background`
/// colour, fitted into `width` by `height` pixels.
pub fn render_thumbnail(
    state: &mut SkiaState,
    graph: &mut Graph,
    page_id: &JsString,
    width: u32,
    height: u32,
    format: RasterFormat,
    quality: u32,
) -> Result<Option<Vec<u8>>, String> {
    let Some(frame) = thumbnail_frame(graph, page_id, width, height)? else {
        return Ok(None);
    };
    // The page's own background; `useDocumentColorSpace` runs inside `renderToSurface`, so the
    // stored colour converts in the document's own profile here.
    let stored = page_color(graph, page_id);
    let profile = ColorProfile::of(&graph.document_color_space);
    let background = colors::to_extended_srgb(&stored, profile);
    let clear = Color4f::new(
        background.r as f32,
        background.g as f32,
        background.b as f32,
        1.0,
    );
    let min_x = frame.bounds.min_x * frame.scale;
    let min_y = frame.bounds.min_y * frame.scale;
    let scale = frame.scale;
    render_to_surface(
        state,
        graph,
        page_id,
        frame.width,
        frame.height,
        format,
        quality,
        |canvas| {
            canvas.clear(clear);
            canvas.translate((-min_x as f32, -min_y as f32));
            canvas.scale((scale as f32, scale as f32));
        },
        false,
    )
    .map(Some)
}

/// `drawRegionToImage` (`render.ts:486`): a page region of `bounds` at `scale`, cleared with
/// `clear` (the background `RegionImageOptions` names).
pub fn draw_region_to_image(
    state: &mut SkiaState,
    graph: &mut Graph,
    page_id: &JsString,
    bounds: VisualBounds,
    scale: f64,
    options: &RenderOptions,
    clear: Color4f,
) -> Result<Option<Vec<u8>>, String> {
    let content_width = bounds.max_x - bounds.min_x;
    let content_height = bounds.max_y - bounds.min_y;
    if content_width <= 0.0 || content_height <= 0.0 {
        return Ok(None);
    }
    let pixel_width = round_pixels(content_width * scale).max(1.0);
    let pixel_height = round_pixels(content_height * scale).max(1.0);
    if !(pixel_width * pixel_height).is_finite() || graph.node(page_id).is_none() {
        return Ok(None);
    }
    let width = u32::try_from(pixel_width as u64).unwrap_or(u32::MAX);
    let height = u32::try_from(pixel_height as u64).unwrap_or(u32::MAX);
    assert_export_size(width, height).map_err(|error| error.to_string())?;
    let quality = quality_of(options.format, options.quality);
    let min_x = bounds.min_x;
    let min_y = bounds.min_y;
    render_to_surface(
        state,
        graph,
        page_id,
        width,
        height,
        options.format,
        quality,
        |canvas| {
            canvas.clear(clear);
            canvas.scale((scale as f32, scale as f32));
            canvas.translate((-min_x as f32, -min_y as f32));
        },
        options.trim_transparent,
    )
    .map(Some)
}

/// The selected ids in the order the source page paints them, bottom to top, without those a
/// selected ancestor already paints (`inPaintOrder`, `render.ts:283`).
fn in_paint_order(source: &Graph, page_id: &JsString, node_ids: &[JsString]) -> Vec<JsString> {
    let mut ordered = Vec::new();
    fn visit(source: &Graph, id: &JsString, selected: &[JsString], ordered: &mut Vec<JsString>) {
        if selected.iter().any(|candidate| candidate == id) {
            ordered.push(id.clone());
            return;
        }
        let children = source
            .node(id)
            .and_then(|node| node.child_ids.value().cloned())
            .unwrap_or_default();
        for child in children {
            visit(source, &child, selected, ordered);
        }
    }
    visit(source, page_id, node_ids, &mut ordered);
    ordered
}

/// The identity matrix `localTransformFromWorld` is asked with.
const IDENTITY: Mat3 = [
    1.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, //
    0.0, 0.0, 1.0,
];

/// `applyWorldTransform` (`render.ts:334`): the node's own turn and flips take the world matrix's
/// placement, so it draws where it did under its ancestors.
fn apply_world_transform(graph: &mut Graph, id: &JsString, world: &Mat3) -> Result<(), String> {
    let Some(node) = graph.node(id) else {
        return Ok(());
    };
    let Some(placed) = local_transform_from_world(node, world, &IDENTITY) else {
        return Ok(());
    };
    graph
        .assign_in_place(
            id,
            &NodePatch(vec![
                NodeField::X(Slot::Value(placed.x)),
                NodeField::Y(Slot::Value(placed.y)),
                NodeField::Rotation(Slot::Value(placed.rotation)),
                NodeField::Flipx(Slot::Value(placed.flip_x)),
                NodeField::Flipy(Slot::Value(placed.flip_y)),
            ]),
        )
        .map_err(|error| error.to_string())
}

/// `prepareSelectionRenderGraph` (`render.ts:296`) on the graph `extractExportGraph` extracted:
/// the page paints only the selected layers, each moved onto it with its ancestors' turns and
/// flips taken into its own transform.
pub fn prepare_selection_render_graph(
    source: &Graph,
    render_graph: &mut Graph,
    page_id: &JsString,
    node_ids: &[JsString],
) -> Result<(), String> {
    if render_graph.node(page_id).is_none() {
        return Ok(());
    }
    let ordered: Vec<JsString> = in_paint_order(source, page_id, node_ids)
        .into_iter()
        .filter(|id| render_graph.node(id).is_some())
        .collect();
    render_graph
        .assign_in_place(
            page_id,
            &NodePatch(vec![NodeField::Childids(Slot::Value(ordered.clone()))]),
        )
        .map_err(|error| error.to_string())?;
    for id in &ordered {
        let Some(source_node) = source.node(id) else {
            continue;
        };
        let on_page = source_node
            .parent_id
            .value()
            .and_then(|parent| parent.clone())
            .as_ref()
            == Some(page_id);
        if on_page || render_graph.node(id).is_none() {
            continue;
        }
        let world = source.world_matrix_of(source_node);
        let modes = source.resolved_variable_modes(id);
        render_graph
            .assign_in_place(
                id,
                &NodePatch(vec![
                    NodeField::Parentid(Slot::Value(Some(page_id.clone()))),
                    NodeField::Variablemodes(Slot::Value(modes)),
                ]),
            )
            .map_err(|error| error.to_string())?;
        apply_world_transform(render_graph, id, &world)?;
    }
    render_graph.clear_abs_pos_cache();
    Ok(())
}

/// `getPageColor(page)` (`page-backgrounds.ts:32`): the first visible solid page background, its
/// alpha times its opacity, else the page's stored `backgroundColor`, else the canvas grey.
pub fn page_color(graph: &Graph, page_id: &JsString) -> Color {
    let Some(source) = graph
        .node(page_id)
        .and_then(|page| page.source.value())
        .map(|source| &source.fig)
    else {
        return CANVAS_BG_COLOR;
    };
    let raw = &source.raw_node_fields;
    if let Some(js_value::JsValue::Array(paints)) = raw.get("backgroundPaints") {
        let paint = paints.iter().find(|paint| {
            let js_value::JsValue::Object(fields) = paint else {
                return false;
            };
            matches!(fields.get("visible"), Some(js_value::JsValue::Bool(true)))
                && matches!(
                    fields.get("type"),
                    Some(js_value::JsValue::String(kind))
                        if String::from_utf16_lossy(kind) == "SOLID"
                )
        });
        if let Some(js_value::JsValue::Object(fields)) = paint
            && let Some(js_value::JsValue::Object(color)) = fields.get("color")
        {
            let channel = |key: &str| match color.get(key) {
                Some(js_value::JsValue::Number(value)) => Some(*value),
                _ => None,
            };
            let opacity = match fields.get("opacity") {
                Some(js_value::JsValue::Number(value)) => *value,
                _ => 1.0,
            };
            if let (Some(r), Some(g), Some(b), Some(a)) =
                (channel("r"), channel("g"), channel("b"), channel("a"))
            {
                return Color {
                    r,
                    g,
                    b,
                    a: a * opacity,
                };
            }
        }
        return CANVAS_BG_COLOR;
    }
    if let Some(js_value::JsValue::Object(color)) = raw.get("backgroundColor") {
        let channel = |key: &str| match color.get(key) {
            Some(js_value::JsValue::Number(value)) => Some(*value),
            _ => None,
        };
        if let (Some(r), Some(g), Some(b), Some(a)) =
            (channel("r"), channel("g"), channel("b"), channel("a"))
        {
            return Color { r, g, b, a };
        }
    }
    CANVAS_BG_COLOR
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::types::decode_node_patch;
    use skia_safe::{Bitmap, Data, EncodedImageFormat, Image, images};

    use super::*;

    const SIDE: i32 = 8;

    /// A red and blue checkerboard of one-pixel squares: any smoothing shows in every pixel.
    fn checkerboard_png() -> Vec<u8> {
        let mut bitmap = Bitmap::new();
        bitmap.alloc_n32_pixels((SIDE, SIDE), true);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let color = if (x + y) % 2 == 0 {
                    skia_safe::Color::RED
                } else {
                    skia_safe::Color::BLUE
                };
                bitmap.erase(color, skia_safe::IRect::from_xywh(x, y, 1, 1));
            }
        }
        images::raster_from_bitmap(&bitmap)
            .and_then(|image| image.encode(None, EncodedImageFormat::PNG, None))
            .expect("the board encodes")
            .as_bytes()
            .to_vec()
    }

    fn pixels(png: &[u8]) -> Vec<skia_safe::Color> {
        let image = Image::from_encoded(Data::new_copy(png)).expect("a PNG");
        let raster = image
            .make_raster_image(None, skia_safe::image::CachingHint::Disallow)
            .expect("decodes");
        let pixmap = raster.peek_pixels().expect("raster pixels");
        (0..image.height())
            .flat_map(|y| (0..image.width()).map(move |x| (x, y)))
            .map(|at| pixmap.get_color(at))
            .collect()
    }

    /// An image at its own size keeps its own pixels in the export wherever it stands on the
    /// page, since the export starts at its corner. TS exports the same bytes at 10 and at 10.5.
    #[test]
    fn an_image_at_its_own_size_exports_its_own_pixels() {
        let board = checkerboard_png();
        for at in [10.0, 10.5] {
            let mut counter = 0u64;
            let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
                counter += 1;
                format!("0:{counter}")
            })))
            .expect("graph");
            let page_id = graph.get_pages(false)[0].clone();
            graph.images.insert(JsString::from("board"), board.clone());
            let patch = decode_node_patch(&format!(
                r#"{{"x":{at},"y":{at},"width":{SIDE},"height":{SIDE},"fills":[{{"type":"IMAGE",
                "color":{{"r":0,"g":0,"b":0,"a":1}},"opacity":1,"visible":true,
                "imageHash":"board","imageScaleMode":"FILL"}}]}}"#
            ))
            .expect("the patch reads");
            let id = graph
                .create_node("RECTANGLE", &page_id, &patch)
                .expect("rectangle");
            let png = render_nodes_to_image(
                &mut SkiaState::new(),
                &mut graph,
                &page_id,
                &[id],
                &RenderOptions::default(),
            )
            .expect("exports")
            .expect("an image");
            assert!(pixels(&png) == pixels(&board), "the image at {at}");
        }
    }
}
