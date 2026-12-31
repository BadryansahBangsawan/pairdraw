//! Drawing the open page with `rust/renderer` onto the app's canvas: the Skia GPU surface in
//! Slint's wgpu texture (Metal, ADR-017/ADR-041), or the CPU raster surface of the headless test
//! mode. Both clear the page colour and apply the viewport matrix the TS canvas uses
//! (`translate(pan) * scale(zoom)`, with the display scale `dpr` beneath it).

use std::collections::HashMap;

use core_export::RasterFormat;
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::export::{page_color, render_to_surface};
use pairdraw_renderer::labels::cache::LabelCache;
use pairdraw_renderer::overlays::render_overlays_layer;
use pairdraw_renderer::overlays::state::ScreenState;
use pairdraw_renderer::scene::{RenderOverlays, render_node, render_page_to_canvas};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::types::JsString;
use skia_safe::{AlphaType, Canvas, Color4f, ColorType, EncodedImageFormat, ImageInfo, surfaces};
use slint::wgpu_30::wgpu;

use core_editor::e3::viewport::Viewport;
use core_prototype::play::Vector;

use crate::kept::{self, Kept, Look};
use crate::shell::prototype::draw::PlayCanvas;
use crate::shell::prototype::islands::Islands;
use crate::shell::prototype::play::Play;
use crate::shell::text_or;

/// What an empty connector label shows while it is typed into, in English.
pub(crate) const CONNECTOR_LABEL_HINT: &str = "Add text";

/// What a canvas shows with the page: the editor's overlays, or in place of both the prototype that
/// plays.
#[derive(Clone, Copy)]
pub struct Over<'a> {
    /// The pane that shows it, whose scene is kept.
    pub pane: &'a str,
    pub overlays: Option<&'a ScreenState>,
    pub play: Option<&'a Play>,
}

/// The Skia state one document's canvas draws with.
pub struct CanvasRender {
    state: SkiaState,
    /// The overlay pass's own Skia state (`r` of the overlays layer) and frame label cache.
    overlay_state: SkiaState,
    labels: LabelCache,
    /// What draws a playing prototype, apart from the document's own drawings.
    play: PlayCanvas,
    /// The layers that changed since the last draw.
    stale: crate::stale::Stale,
    /// The scene each pane shows, by pane id.
    kept: HashMap<String, Kept>,
}

impl CanvasRender {
    pub fn new() -> Self {
        CanvasRender {
            state: SkiaState::new(),
            overlay_state: SkiaState::new(),
            labels: LabelCache::new(),
            play: PlayCanvas::new(),
            stale: crate::stale::Stale::watch(),
            kept: HashMap::new(),
        }
    }

    /// What an editing canvas shows in an empty note and in an empty connector label being typed
    /// into (`showPlaceholders`, `surface/lifecycle.ts`): nothing in an export or a preview.
    fn show_hints(&mut self, editing: bool) {
        let hint = |key: &str, text: &str| editing.then(|| text_or("editor", key, text));
        let note = hint("stickyPlaceholder", "Type anything, @mention anyone");
        if self.state.sticky_placeholder != note {
            self.state.sticky_placeholder = note;
            // A note is kept as a picture, its shadow with it.
            self.state.forget_all_layers();
        }
        self.overlay_state.connector_label_placeholder =
            hint("connectorLabelPlaceholder", CONNECTOR_LABEL_HINT);
    }

    /// Drops the kept pictures and paths of the layers that changed since the last draw, and tells
    /// the kept scenes about them.
    fn forget_changed(&mut self) {
        let changed = self
            .stale
            .apply(&mut [&mut self.state, &mut self.overlay_state]);
        match changed {
            Some(changed) => {
                for kept in self.kept.values_mut() {
                    kept.changed.extend(changed.iter().cloned());
                }
            }
            None => self.kept.clear(),
        }
    }

    /// Frees the scenes kept for other panes than `panes`.
    pub(crate) fn keep_only(&mut self, panes: &[&str]) {
        self.kept.retain(|pane, _| panes.contains(&pane.as_str()));
    }

    /// The document became another one under the same ids, as a step of a playback does.
    pub(crate) fn forget_document(&mut self) {
        self.kept.clear();
        self.labels.invalidate();
        self.state.forget_all_layers();
        self.overlay_state.forget_all_layers();
    }

    /// Frees every kept scene: the next frame is a full draw.
    pub fn forget_scenes(&mut self) {
        self.kept.clear();
    }

    /// The bytes of the kept scenes: four for each pixel of a pane.
    pub fn kept_bytes(&self) -> usize {
        self.kept.values().map(Kept::bytes).sum()
    }

    /// The names over the layers are looked for again at the next frame.
    pub fn forget_labels(&mut self) {
        self.labels.invalidate();
    }

    /// How often the layers with a name on the canvas were looked for.
    pub fn label_walks(&self) -> u64 {
        self.labels.walks()
    }

    /// How many layers the scene has drawn so far.
    pub fn drawn_layers(&self) -> u64 {
        self.state.node_count
    }

    /// Draws the stage of a playing prototype in place of the page, and returns whether it did: a page
    /// without frames has no stage, and shows as it is.
    pub(crate) fn draw_stage(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        dpr: f64,
        play: Option<&Play>,
    ) -> bool {
        let Some(play) = play.filter(|play| play.session.is_some()) else {
            return false;
        };
        clear_page(canvas, graph, page_id);
        let host = self.state.font_host.clone();
        self.play.draw(canvas, graph, viewport, dpr, play, host);
        true
    }

    /// The frame `root_id` as play shows it, for a dissolve (`snapshotPlayFrame`).
    pub(crate) fn play_snapshot(
        &mut self,
        graph: &Graph,
        root_id: &JsString,
        bounds: Bounds,
        scale: f64,
        scroll: &std::collections::HashMap<JsString, Vector>,
    ) -> Option<skia_safe::Image> {
        let host = self.state.font_host.clone();
        self.play
            .snapshot(graph, root_id, bounds, scale, scroll, host)
    }

    /// The resolved font host the canvas draws and measures with.
    pub fn font_host(&self) -> Option<std::rc::Rc<core_font_host::FontHost>> {
        self.state.font_host.clone()
    }

    /// Resolves the fonts the page's children draw in, as an export does before its first draw.
    pub fn prepare(&mut self, graph: &Graph, page_id: &JsString) -> Result<(), String> {
        self.state
            .use_document_color_space(Some(&graph.document_color_space));
        let roots = graph
            .node(page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        self.state.resolve_fonts(graph, &roots)?;
        // What did not load by now is not coming: its text draws in the substitute.
        self.state.export_fonts_settled = true;
        Ok(())
    }

    /// `renderFromEditorState`'s canvas half: clear the page colour, apply the viewport matrix
    /// times `dpr`, and draw the page with `renderSceneToCanvas`, its live controls over it while
    /// a page without frames plays.
    pub fn draw(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        dpr: f64,
        play: Option<&Play>,
    ) {
        self.show_hints(play.is_none());
        self.forget_changed();
        let Some(play) = play else {
            self.draw_page(canvas, graph, page_id, viewport, dpr);
            return;
        };
        clear_page(canvas, graph, page_id);
        canvas.save();
        apply_view(canvas, viewport, dpr);
        let islands = Some(play.islands()).filter(|islands| !islands.is_empty());
        let overlays = RenderOverlays {
            play_islands: islands.map(Islands::roots),
            ..RenderOverlays::default()
        };
        render_page_to_canvas(&mut self.state, canvas, graph, page_id, &overlays);
        if let Some(islands) = islands {
            let host = self.state.font_host.clone();
            self.play
                .draw_islands(canvas, islands, (viewport.zoom, dpr), host);
        }
        canvas.restore();
    }

    /// [`Self::draw`] into the `size` device pixels of `pane`, from the scene kept for it. A playing
    /// page changes from frame to frame and is not kept.
    /// Returns whether it drew the stage of a prototype instead, which has no overlays.
    #[expect(clippy::too_many_arguments, reason = "what `draw` takes, and the pane")]
    pub(crate) fn draw_pane(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        dpr: f64,
        play: Option<&Play>,
        pane: &str,
        size: (i32, i32),
    ) -> bool {
        if play.is_some() {
            self.kept.remove(pane);
            let staged = self.draw_stage(canvas, graph, page_id, viewport, dpr, play);
            if !staged {
                self.draw(canvas, graph, page_id, viewport, dpr, play);
            }
            return staged;
        }
        self.show_hints(true);
        self.forget_changed();
        let look = Look {
            page_id: page_id.clone(),
            size,
            viewport: *viewport,
            dpr,
            background: page_color(graph, page_id),
            ground: ground_of(graph, page_id),
            color_space: (
                graph.document_color_space.clone(),
                self.state.document_color_space,
            ),
            fonts: (self.state.font_generation, self.state.export_fonts_settled),
            images: graph.images.len(),
            hint: self.state.sticky_placeholder.clone(),
            gpu: canvas.direct_context().map(|gpu| gpu.id()),
        };
        let kept = self.kept.remove(pane);
        let kept = kept::draw(self, canvas, graph, look, kept);
        self.kept.insert(pane.to_owned(), kept);
        false
    }

    /// The whole page on its background.
    pub(crate) fn draw_page(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        dpr: f64,
    ) {
        draw_ground(canvas, graph, page_id, viewport, dpr);
        canvas.save();
        apply_view(canvas, viewport, dpr);
        let overlays = RenderOverlays::default();
        render_page_to_canvas(&mut self.state, canvas, graph, page_id, &overlays);
        canvas.restore();
    }

    /// The page's `layers` on its background, drawn as `render_page_to_canvas` draws them all but
    /// for what is outside `seen`.
    pub(crate) fn draw_layers(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        look: &Look,
        layers: &[&JsString],
        seen: pairdraw_renderer::Viewport,
    ) {
        draw_ground(canvas, graph, &look.page_id, &look.viewport, look.dpr);
        canvas.save();
        apply_view(canvas, &look.viewport, look.dpr);
        let state = &mut self.state;
        let before = (state.world_viewport, state.drawing_full_effects);
        state.drawing_full_effects = true;
        state.world_viewport = seen;
        let overlays = RenderOverlays::default();
        for id in layers {
            let drawn = render_node(state, canvas, graph, id, &overlays, 0.0, 0.0, false);
            if let Err(message) = drawn {
                state.report_draw_failure(id, &message);
            }
        }
        (state.world_viewport, state.drawing_full_effects) = before;
        canvas.restore();
    }

    /// `render(..., 'overlays')`: the selection, handles, size label, marquee, snap guides and
    /// text caret drawn on their own transparent layer, then laid over the scene the canvas
    /// holds (the TS canvas stacks the overlay canvas above the scene canvas).
    pub fn draw_overlays(&mut self, canvas: &Canvas, graph: &Graph, screen: &ScreenState) {
        let size = canvas.image_info().dimensions();
        self.draw_overlays_in(canvas, graph, screen, (0, 0), (size.width, size.height));
    }

    /// [`Self::draw_overlays`] over one pane: `size` device pixels from `origin` on.
    pub fn draw_overlays_in(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        screen: &ScreenState,
        origin: (i32, i32),
        size: (i32, i32),
    ) {
        self.forget_changed();
        let info = canvas.image_info();
        let info = ImageInfo::new(
            size,
            info.color_type(),
            AlphaType::Premul,
            info.color_space(),
        );
        let Some(mut layer) = canvas.new_surface(&info, None) else {
            return;
        };
        if let Some(host) = self.state.font_host.clone() {
            self.overlay_state.font_host = Some(host);
        }
        render_overlays_layer(
            &mut self.overlay_state,
            layer.canvas(),
            graph,
            screen,
            &mut self.labels,
        );
        let image = layer.image_snapshot();
        canvas.save();
        canvas.reset_matrix();
        canvas.draw_image(&image, origin, None);
        canvas.restore();
    }

    /// The CPU raster path of the headless mode: draws the viewport at `pixel_scale` (1 for the
    /// tests) into a raster surface and returns its pixels (RGBA8888 premultiplied, opaque where
    /// the page background is) and its size.
    pub fn raster_rgba(
        &mut self,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        pixel_scale: f64,
        overlays: Option<&ScreenState>,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        self.raster_stage(graph, page_id, viewport, pixel_scale, overlays, None)
    }

    /// [`Self::raster_rgba`], or the stage of the prototype that plays in its place.
    pub(crate) fn raster_stage(
        &mut self,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        pixel_scale: f64,
        overlays: Option<&ScreenState>,
        play: Option<&Play>,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let width = (viewport.width * pixel_scale).round().max(1.0);
        let height = (viewport.height * pixel_scale).round().max(1.0);
        let width =
            u32::try_from(width as u64).map_err(|_| "canvas width out of range".to_owned())?;
        let height =
            u32::try_from(height as u64).map_err(|_| "canvas height out of range".to_owned())?;
        raster(width, height, |canvas| {
            if self.draw_stage(canvas, graph, page_id, viewport, pixel_scale, play) {
                return;
            }
            self.draw(canvas, graph, page_id, viewport, pixel_scale, play);
            if let Some(screen) = overlays {
                self.draw_overlays(canvas, graph, screen);
            }
        })
    }

    /// The renderer's raster path for the viewport: `render_to_surface`'s 2× supersampled
    /// surface and downsample (`render.ts:139`), as `export -f png` draws the same page region.
    /// The setup is the canvas's own: the page colour clear and the viewport matrix
    /// (`clear_page` + `apply_viewport`), so the only difference from the on-screen canvas is
    /// the supersampled surface the renderer's raster path draws on and downsamples.
    pub fn raster_viewport_png(
        &mut self,
        graph: &mut Graph,
        page_id: &JsString,
        viewport: &Viewport,
    ) -> Result<Vec<u8>, String> {
        self.show_hints(false);
        self.forget_changed();
        let width = viewport.width.round().max(1.0);
        let height = viewport.height.round().max(1.0);
        let width =
            u32::try_from(width as u64).map_err(|_| "canvas width out of range".to_owned())?;
        let height =
            u32::try_from(height as u64).map_err(|_| "canvas height out of range".to_owned())?;
        let bg = page_color(graph, page_id);
        let clear = Color4f::new(bg.r as f32, bg.g as f32, bg.b as f32, 1.0);
        let pan_x = viewport.pan_x as f32;
        let pan_y = viewport.pan_y as f32;
        let zoom = viewport.zoom as f32;
        // `render_to_surface` scales by the supersample factor; its setup applies the same
        // clear and viewport matrix `CanvasRender::draw` applies to the canvas.
        render_to_surface(
            &mut self.state,
            graph,
            page_id,
            width,
            height,
            RasterFormat::Png,
            100,
            |canvas| {
                canvas.clear(clear);
                canvas.translate((pan_x, pan_y));
                canvas.scale((zoom, zoom));
            },
            false,
        )
    }
}

/// Draws into a CPU surface and returns its pixels (RGBA8888 premultiplied) and its size.
pub fn raster(
    width: u32,
    height: u32,
    draw: impl FnOnce(&Canvas),
) -> Result<(Vec<u8>, u32, u32), String> {
    let columns = i32::try_from(width).map_err(|_| "canvas width out of range".to_owned())?;
    let rows = i32::try_from(height).map_err(|_| "canvas height out of range".to_owned())?;
    let info = ImageInfo::new((columns, rows), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)
        .ok_or_else(|| format!("could not allocate a {width}×{height} raster surface"))?;
    draw(surface.canvas());
    let pixels = rgba_pixels(&mut surface)
        .ok_or_else(|| "the raster surface has no readable pixels".to_owned())?;
    Ok((pixels, width, height))
}

/// A surface's pixels as premultiplied RGBA8888 without gaps between the rows. A CPU surface holds
/// them in the system's own channel order (`ColorType::N32`): RGBA on macOS, BGRA on Linux and Windows.
pub fn rgba_pixels(surface: &mut skia_safe::Surface) -> Option<Vec<u8>> {
    let size = (surface.width(), surface.height());
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let row_bytes = info.min_row_bytes();
    let mut pixels = vec![0; row_bytes * usize::try_from(size.1).ok()?];
    surface
        .read_pixels(&info, &mut pixels, row_bytes, (0, 0))
        .then_some(pixels)
}

fn opaque(color: &scene_graph::types::Color) -> Color4f {
    Color4f::new(color.r as f32, color.g as f32, color.b as f32, 1.0)
}

/// The page background the canvas clears to (`state.pageColor` in `renderFromEditorState`).
fn clear_page(canvas: &Canvas, graph: &Graph, page_id: &JsString) {
    canvas.clear(opaque(&shown_page_color(graph, page_id)));
}

/// What a page that has no colour of its own stands on in the window: the canvas of the design with its dots. The
/// document, its exports and thumbnails and what an agent reads keep the page's colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// The colour a new page gets in the theme in effect, which this stands for.
    pub instead_of: scene_graph::types::Color,
    pub color: scene_graph::types::Color,
    pub dots: scene_graph::types::Color,
}

/// Dots stand this far apart on the screen, up to twice as far while the view is zoomed between two steps.
const DOT_STEP: f64 = 24.0;
const DOT_SIZE: f64 = 2.0;

fn ground_of(graph: &Graph, page_id: &JsString) -> Option<Ground> {
    let own = page_color(graph, page_id);
    // As a file stores it, in 8 bits.
    let same = |a: f64, b: f64| (a - b).abs() < 1.0 / 512.0;
    GROUND.with(|slot| slot.borrow().clone()).filter(|ground| {
        let default = &ground.instead_of;
        same(own.r, default.r) && same(own.g, default.g) && same(own.b, default.b)
    })
}

/// The colour the window shows behind the page's layers.
pub fn shown_page_color(graph: &Graph, page_id: &JsString) -> scene_graph::types::Color {
    ground_of(graph, page_id).map_or_else(|| page_color(graph, page_id), |ground| ground.color)
}

/// How far apart the dots stand at a zoom: the step grows with the zoom and starts over at twice its size.
fn dot_step(zoom: f64) -> f64 {
    let grown = zoom.max(1e-6).log2().rem_euclid(1.0);
    DOT_STEP * grown.exp2()
}

/// The page's colour, or the design's canvas with its dots, which move with the view.
fn draw_ground(canvas: &Canvas, graph: &Graph, page_id: &JsString, viewport: &Viewport, dpr: f64) {
    let Some(ground) = ground_of(graph, page_id) else {
        clear_page(canvas, graph, page_id);
        return;
    };
    canvas.clear(opaque(&ground.color));
    let size = canvas.image_info().dimensions();
    let step = dot_step(viewport.zoom);
    let mut dots = skia_safe::PathBuilder::new();
    let along = |pan: f64, length: i32| {
        let first = pan.rem_euclid(step);
        let count = ((f64::from(length) / dpr - first) / step).ceil().max(0.0) as usize;
        // On whole device pixels, so that all of them look alike.
        (0..count).map(move |at| ((first + at as f64 * step) * dpr).round() as f32)
    };
    let side = (DOT_SIZE * dpr).round().max(1.0) as f32;
    for y in along(viewport.pan_y, size.height) {
        for x in along(viewport.pan_x, size.width) {
            dots.add_rect(skia_safe::Rect::from_xywh(x, y, side, side), None, None);
        }
    }
    let mut paint = skia_safe::Paint::new(opaque(&ground.dots), None);
    paint.set_anti_alias(false);
    canvas.draw_path(&dots.detach(), &paint);
}

/// The scene-to-screen viewport matrix: `translate(panX, panY) * scale(zoom)` (`viewportMatrix`,
/// `geometry/scene.ts:23`), with the display scale beneath it.
fn apply_view(canvas: &Canvas, viewport: &Viewport, dpr: f64) {
    if dpr != 1.0 {
        canvas.scale((dpr as f32, dpr as f32));
    }
    canvas.translate((viewport.pan_x as f32, viewport.pan_y as f32));
    canvas.scale((viewport.zoom as f32, viewport.zoom as f32));
}

impl Default for CanvasRender {
    fn default() -> Self {
        Self::new()
    }
}

/// Encodes RGBA8888 premultiplied pixels as a PNG through Skia.
pub fn encode_rgba_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let columns = i32::try_from(width).map_err(|_| "image width out of range".to_owned())?;
    let rows = i32::try_from(height).map_err(|_| "image height out of range".to_owned())?;
    let info = ImageInfo::new(
        (columns, rows),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let row_bytes = usize::try_from(width).unwrap_or(0) * 4;
    let data = skia_safe::Data::new_copy(rgba);
    let image = skia_safe::images::raster_from_data(&info, data, row_bytes)
        .ok_or_else(|| "could not make a Skia image from the pixels".to_owned())?;
    let png = image
        .encode(None, EncodedImageFormat::PNG, None)
        .ok_or_else(|| "PNG encoding failed".to_owned())?;
    Ok(png.as_bytes().to_vec())
}

/// The Skia canvas drawn into Slint's wgpu texture on Metal. Skia and Slint submit on the same
/// wgpu queue, so their work is ordered without fences and no pixel leaves the GPU.
/// Outside macOS `canvas_backing` holds what differs.
///
/// Fields drop in order: Skia's surface and context before the wgpu objects they draw into.
pub struct GpuCanvas {
    surface: skia_safe::Surface,
    #[cfg(target_os = "macos")]
    skia: skia_safe::gpu::DirectContext,
    #[cfg(not(target_os = "macos"))]
    backing: crate::canvas_backing::Backing,
    texture: wgpu::Texture,
    queue: wgpu::Queue,
    device: wgpu::Device,
    width: u32,
    height: u32,
    /// The last frame's CPU time in ms: page draw, overlay draw, Skia flush and submit.
    pub spans: [f64; 3],
}

/// Clears the texture through wgpu, so that wgpu knows it holds something: one it never saw written it would clear
/// itself, over what Skia has drawn.
pub(crate) fn clear(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pairdraw canvas"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    }));
    queue.submit([encoder.finish()]);
}

impl GpuCanvas {
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        {
            use skia_safe::gpu::{self, mtl};
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("pairdraw canvas"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            clear(&device, &queue, &texture);
            // SAFETY: wgpu keeps owning the device, queue and texture; `GpuCanvas` holds them
            // for as long as Skia's context and surface use them, and Ganesh takes its own
            // references.
            let (device_ptr, queue_ptr, texture_ptr) = unsafe {
                let hal_device = device
                    .as_hal::<wgpu::hal::api::Metal>()
                    .ok_or("wgpu is not running on Metal")?;
                let hal_queue = queue
                    .as_hal::<wgpu::hal::api::Metal>()
                    .ok_or("no Metal queue")?;
                let hal_texture = texture
                    .as_hal::<wgpu::hal::api::Metal>()
                    .ok_or("no Metal texture")?;
                (
                    std::ptr::from_ref(&**hal_device.raw_device())
                        .cast_mut()
                        .cast(),
                    std::ptr::from_ref(hal_queue.as_raw()).cast_mut().cast(),
                    std::ptr::from_ref(hal_texture.raw_handle())
                        .cast_mut()
                        .cast(),
                )
            };
            // Ganesh takes its own references on the device and queue.
            let backend = unsafe { mtl::BackendContext::new(device_ptr, queue_ptr) };
            let mut skia = gpu::direct_contexts::make_metal(&backend, None)
                .ok_or("Skia could not make a Metal context")?;
            let info = unsafe { mtl::TextureInfo::new(texture_ptr) };
            let backend_texture = unsafe {
                gpu::backend_textures::make_mtl(
                    (width as i32, height as i32),
                    gpu::Mipmapped::No,
                    &info,
                    "canvas",
                )
            };
            let surface = gpu::surfaces::wrap_backend_texture(
                &mut skia,
                &backend_texture,
                gpu::SurfaceOrigin::TopLeft,
                None,
                skia_safe::ColorType::RGBA8888,
                None,
                None,
            )
            .ok_or("Skia could not wrap the wgpu texture")?;
            Ok(Self {
                surface,
                skia,
                texture,
                queue,
                device,
                width,
                height,
                spans: [0.0; 3],
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let crate::canvas_backing::Made {
                surface,
                texture,
                backing,
            } = crate::canvas_backing::make(&device, &queue, width, height)?;
            Ok(Self {
                surface,
                backing,
                texture,
                queue,
                device,
                width,
                height,
                spans: [0.0; 3],
            })
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// What draws the canvas, for the window check.
    #[cfg(not(target_os = "macos"))]
    pub fn drawn_with(&self) -> &'static str {
        self.backing.name()
    }

    pub fn device(&self) -> wgpu::Device {
        self.device.clone()
    }

    pub fn queue(&self) -> wgpu::Queue {
        self.queue.clone()
    }

    /// Draws the viewport into the texture and submits Skia's work on the wgpu queue.
    pub fn render(
        &mut self,
        render: &mut CanvasRender,
        graph: &Graph,
        page_id: &JsString,
        viewport: &Viewport,
        dpr: f64,
        Over {
            pane,
            overlays,
            play,
        }: Over<'_>,
    ) -> Result<(), String> {
        let start = std::time::Instant::now();
        #[cfg(not(target_os = "macos"))]
        self.backing.begin(&self.device, &self.queue, &self.texture);
        let canvas = self.surface.canvas();
        let size = (self.width as i32, self.height as i32);
        render.keep_only(&[pane]);
        let staged = render.draw_pane(canvas, graph, page_id, viewport, dpr, play, pane, size);
        let drawn = start.elapsed();
        if let Some(screen) = overlays.filter(|_| !staged) {
            render.draw_overlays(canvas, graph, screen);
        }
        self.spans[0] = drawn.as_secs_f64() * 1000.0;
        self.spans[1] = (start.elapsed() - drawn).as_secs_f64() * 1000.0;
        self.submit()
    }

    /// Draws a document's split views into the texture, one after another.
    pub fn render_panes(&mut self, app: &mut crate::App, dpr: f64) -> Result<(), String> {
        let start = std::time::Instant::now();
        #[cfg(not(target_os = "macos"))]
        self.backing.begin(&self.device, &self.queue, &self.texture);
        app.draw_panes(self.surface.canvas(), dpr, true);
        self.spans[0] = start.elapsed().as_secs_f64() * 1000.0;
        self.spans[1] = 0.0;
        self.submit()
    }

    fn submit(&mut self) -> Result<(), String> {
        let start = std::time::Instant::now();
        #[cfg(not(target_os = "macos"))]
        let result = self
            .backing
            .submit(&mut self.surface, &self.queue, &self.texture);
        #[cfg(target_os = "macos")]
        let result = self
            .skia
            .flush_and_submit()
            .map(|_| ())
            .map_err(|error| format!("Skia flush failed: {error:?}"));
        self.spans[2] = start.elapsed().as_secs_f64() * 1000.0;
        result
    }

    /// Slint's image for the texture, so the `Image` element shows the canvas.
    pub fn image(&self) -> Result<slint::Image, String> {
        slint::Image::try_from(self.texture.clone())
            .map_err(|error| format!("texture import: {error}"))
    }

    /// Copies the whole texture back to the CPU as RGBA rows (the window check's evidence).
    pub fn read_pixels(&self) -> Result<Vec<u8>, String> {
        let row_bytes = (self.width * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row_bytes) * u64::from(self.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice
            .get_mapped_range()
            .map_err(|_| "mapped readback buffer unavailable".to_owned())?;
        let row_len = usize::try_from(self.width).unwrap_or(0) * 4;
        let mut out = Vec::with_capacity(row_len * usize::try_from(self.height).unwrap_or(0));
        for row in 0..usize::try_from(self.height).unwrap_or(0) {
            let start = row * usize::try_from(row_bytes).unwrap_or(0);
            out.extend_from_slice(&data[start..start + row_len]);
        }
        Ok(out)
    }

    /// Copies one pixel of the texture back to the CPU (the window check only).
    pub fn read_pixel(&self, x: u32, y: u32) -> Result<[u8; 4], String> {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().ok();
        match data {
            Some(data) => Ok([data[0], data[1], data[2], data[3]]),
            None => Err("mapped readback buffer unavailable".to_owned()),
        }
    }
}

thread_local! {
    /// The canvas selection colours of the app's accent (`store.state.selectionTheme`), set when
    /// the theme or accent changes.
    static SELECTION_THEME: std::cell::RefCell<pairdraw_renderer::SelectionTheme> =
        std::cell::RefCell::new(pairdraw_renderer::SelectionTheme::default());
    /// The canvas ruler colours of the current interface theme (`store.state.rulerTheme`).
    static RULER_THEME: std::cell::RefCell<Option<pairdraw_renderer::RulerTheme>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// The canvas a page without a colour of its own is shown on, set when the theme changes.
    static GROUND: std::cell::RefCell<Option<Ground>> = const { std::cell::RefCell::new(None) };
}

/// Sets what a page without a colour of its own is shown on; `None` shows every page in its own colour.
pub fn set_ground(ground: Option<Ground>) {
    GROUND.with(|slot| *slot.borrow_mut() = ground);
}

/// Sets the selection colours the overlays draw with.
pub fn set_selection_theme(theme: pairdraw_renderer::SelectionTheme) {
    SELECTION_THEME.with(|slot| *slot.borrow_mut() = theme);
}

/// The selection colours the overlays draw with.
pub fn selection_theme() -> pairdraw_renderer::SelectionTheme {
    SELECTION_THEME.with(|slot| slot.borrow().clone())
}

/// Sets the ruler colours the overlays draw with.
pub fn set_ruler_theme(theme: Option<pairdraw_renderer::RulerTheme>) {
    RULER_THEME.with(|slot| *slot.borrow_mut() = theme);
}

/// The ruler colours the overlays draw with.
pub fn ruler_theme() -> Option<pairdraw_renderer::RulerTheme> {
    RULER_THEME.with(|slot| slot.borrow().clone())
}
