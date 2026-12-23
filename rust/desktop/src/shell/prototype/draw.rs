//! What the canvas draws while a prototype plays (`EditorCanvas.vue`'s stage): the shown frame
//! alone, cut to its edges, dimmed under an overlay, with the frame before it fading out.

use std::collections::HashMap;

use core_editor::e3::viewport::Viewport;
use core_prototype::play::{Vector, lifted_child_ids, scroll_shift_x, scroll_shift_y};
use pairdraw_renderer::scene::{PlayScroll, RenderOverlays, render_node};
use pairdraw_renderer::{SkiaState, Viewport as WorldViewport};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{AlphaType, Canvas, Color4f, ColorType, Image, ImageInfo, Paint, surfaces};

use super::islands::Islands;
use super::play::Play;

/// `prototype/scroll.ts` over the offsets play keeps.
struct Offsets<'a>(&'a HashMap<JsString, Vector>);

impl PlayScroll for Offsets<'_> {
    fn offset(&self, frame_id: &JsString) -> Option<(f64, f64)> {
        self.0.get(frame_id).map(|offset| (offset.x, offset.y))
    }

    fn lifted(&self, graph: &Graph, child_ids: &[JsString], (x, y): (f64, f64)) -> Vec<JsString> {
        lifted_child_ids(graph, child_ids, Some(Vector { x, y }))
    }

    fn shift(&self, child: &SceneNode, (x, y): (f64, f64)) -> (f64, f64) {
        let offset = Some(Vector { x, y });
        (scroll_shift_x(child, offset), scroll_shift_y(child, offset))
    }
}

/// What was drawn last: the frame, the version of its graph, and the layers that differed from the
/// document then.
type Drawn = (JsString, (u8, u64, u64), Option<Vec<JsString>>);

/// The Skia state play draws with. It is apart from the canvas's, whose kept drawings show the
/// document, as play's copies keep the document's ids.
pub struct PlayCanvas {
    state: SkiaState,
    /// The frame drawn last, where it came from, and the layers that differed from the document.
    drawn: Option<Drawn>,
    /// The state of the live controls drawn last.
    live: Option<u64>,
}

impl Default for PlayCanvas {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayCanvas {
    pub fn new() -> Self {
        PlayCanvas {
            state: SkiaState::new(),
            drawn: None,
            live: None,
        }
    }

    fn forget(&mut self, touched: Option<&[JsString]>) {
        match touched {
            None => self.state.forget_all_layers(),
            Some(ids) => self.state.forget_layers(
                &ids.iter().cloned().collect(),
                &ids.iter().map(JsString::spelled).collect(),
            ),
        }
    }

    fn frame(
        &mut self,
        canvas: &Canvas,
        graph: &Graph,
        root_id: &JsString,
        scroll: &HashMap<JsString, Vector>,
    ) {
        let offsets = Offsets(scroll);
        let state = &mut self.state;
        state.viewport_image_rendering = false;
        state.drawing_full_effects = true;
        state.world_viewport = WorldViewport {
            x: -1e9,
            y: -1e9,
            w: 2e9,
            h: 2e9,
        };
        let overlays = RenderOverlays {
            playing: true,
            play_scroll: Some(&offsets),
            ..RenderOverlays::default()
        };
        if let Err(message) = render_node(state, canvas, graph, root_id, &overlays, 0.0, 0.0, false)
        {
            state.report_draw_failure(root_id, &message);
        }
    }

    fn prepare(
        &mut self,
        graph: &Graph,
        root_id: &JsString,
        host: Option<std::rc::Rc<core_font_host::FontHost>>,
    ) {
        if let Some(host) = host {
            self.state.font_host = Some(host);
        }
        self.state
            .use_document_color_space(Some(&graph.document_color_space));
        // A face that cannot be loaded leaves its text in a fallback, as on the canvas.
        let _ = self
            .state
            .resolve_fonts(graph, std::slice::from_ref(root_id));
    }

    /// Draws the stage over a canvas that already shows the page colour.
    pub fn draw(
        &mut self,
        canvas: &Canvas,
        document: &Graph,
        viewport: &Viewport,
        dpr: f64,
        play: &Play,
        host: Option<std::rc::Rc<core_font_host::FontHost>>,
    ) {
        let Some(shown) = play.shown(document) else {
            return;
        };
        let current = self
            .drawn
            .as_ref()
            .is_some_and(|(id, version, _)| *id == shown.root_id && *version == shown.version);
        if !current {
            self.live = None;
            if let Some((_, _, touched)) = self.drawn.take() {
                self.forget(touched.as_deref());
            }
            let touched: Option<Vec<JsString>> =
                shown.touched.map(|ids| ids.iter().cloned().collect());
            self.forget(touched.as_deref());
            self.prepare(shown.graph, &shown.root_id, host);
            self.drawn = Some((shown.root_id.clone(), shown.version, touched));
        }
        canvas.save();
        if dpr != 1.0 {
            canvas.scale((dpr as f32, dpr as f32));
        }
        if let Some(rect) = document
            .node(&shown.root_id)
            .map(|node| stage_rect(document.axis_aligned_world_bounds(node), viewport))
        {
            canvas.save();
            canvas.clip_rect(rect, None, false);
            canvas.translate((viewport.pan_x as f32, viewport.pan_y as f32));
            canvas.scale((viewport.zoom as f32, viewport.zoom as f32));
            self.state.zoom = viewport.zoom;
            self.state.dpr = dpr;
            self.frame(canvas, shown.graph, &shown.root_id, play.scroll());
            if let Some(mark) = play.islands().mark(&shown.root_id) {
                mark.draw(canvas, viewport.zoom);
            }
            canvas.restore();
        }
        if play.dims() {
            canvas.draw_color(
                Color4f::new(0.0, 0.0, 0.0, 0.4),
                skia_safe::BlendMode::SrcOver,
            );
        }
        if let Some((dissolve, opacity)) = play.dissolving() {
            let [left, top, width, height] = dissolve.rect.map(|value| value as f32);
            let mut paint = Paint::default();
            paint.set_alpha_f(opacity as f32);
            canvas.draw_image_rect_with_sampling_options(
                &dissolve.image,
                None,
                skia_safe::Rect::from_xywh(left, top, width, height),
                skia_safe::SamplingOptions::from(skia_safe::FilterMode::Linear),
                &paint,
            );
        }
        canvas.restore();
    }

    /// Draws the live controls of a page without frames over the page, on its own matrix.
    pub fn draw_islands(
        &mut self,
        canvas: &Canvas,
        islands: &Islands,
        (zoom, dpr): (f64, f64),
        host: Option<std::rc::Rc<core_font_host::FontHost>>,
    ) {
        self.state.zoom = zoom;
        self.state.dpr = dpr;
        let current = self.live == Some(islands.revision());
        let alone = islands.shown().count() == 1;
        for (root_id, graph) in islands.shown() {
            // A copy may give its new layers the ids another one has.
            if !current || !alone {
                self.forget(None);
                self.prepare(graph, root_id, host.clone());
            }
            self.frame(canvas, graph, root_id, &HashMap::new());
            if let Some(mark) = islands.mark(root_id) {
                mark.draw(canvas, zoom);
            }
        }
        self.drawn = None;
        self.live = Some(islands.revision());
    }

    /// `snapshotPlayFrame`: the frame as play shows it, on a transparent picture.
    pub fn snapshot(
        &mut self,
        graph: &Graph,
        root_id: &JsString,
        bounds: Bounds,
        scale: f64,
        scroll: &HashMap<JsString, Vector>,
        host: Option<std::rc::Rc<core_font_host::FontHost>>,
    ) -> Option<Image> {
        let width = (bounds.width * scale).ceil();
        let height = (bounds.height * scale).ceil();
        if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
            return None;
        }
        let info = ImageInfo::new(
            (width as i32, height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let mut surface = surfaces::raster(&info, None, None)?;
        self.forget(None);
        self.prepare(graph, root_id, host);
        {
            let canvas = surface.canvas();
            canvas.scale((scale as f32, scale as f32));
            canvas.translate((-bounds.x as f32, -bounds.y as f32));
            self.state.zoom = scale;
            self.state.dpr = 1.0;
            self.frame(canvas, graph, root_id, scroll);
        }
        self.forget(None);
        self.drawn = None;
        Some(surface.image_snapshot())
    }
}

/// The part of the stage `letterboxRects` leaves open: the frame, on whole pixels.
fn stage_rect(frame: Bounds, viewport: &Viewport) -> skia_safe::Rect {
    let place = |start: f64, length: f64, pan: f64, stage: f64| {
        let from = (start * viewport.zoom + pan).round().clamp(0.0, stage);
        let to = ((start + length) * viewport.zoom + pan)
            .round()
            .max(from)
            .min(stage);
        (from as f32, to as f32)
    };
    let (left, right) = place(frame.x, frame.width, viewport.pan_x, viewport.width);
    let (top, bottom) = place(frame.y, frame.height, viewport.pan_y, viewport.height);
    skia_safe::Rect::new(left, top, right, bottom)
}
