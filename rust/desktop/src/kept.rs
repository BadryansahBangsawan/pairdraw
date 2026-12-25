//! The scene a pane drew last, kept to be shown again (the idea of `renderer/retained-backing.ts`):
//! hovering and selecting draw only the overlays, and an edit draws the areas it touches. What is
//! kept always equals a full draw, so a pan draws in full: the edges of the shapes round to other
//! pixels when the page moves.

use std::collections::HashSet;

use pairdraw_renderer::Viewport as Seen;
use pairdraw_renderer::colors::ColorProfile;
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::types::{Color, JsString};
use skia_safe::gpu::DirectContextId;
use skia_safe::{AlphaType, BlendMode, Canvas, IRect, ImageInfo, Paint, SamplingOptions, Surface};

use core_editor::e3::viewport::Viewport;

use crate::reach::Reach;
use crate::render::CanvasRender;

/// More areas than this are drawn as the one around them all.
const MOST_PARTS: usize = 8;

/// What every pixel of the scene depends on besides its layers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub page_id: JsString,
    pub size: (i32, i32),
    pub viewport: Viewport,
    /// Device pixels per screen pixel.
    pub dpr: f64,
    pub background: Color,
    /// The canvas shown in place of it.
    pub ground: Option<crate::render::Ground>,
    /// The document's, and the one the renderer last took over: fills read the first, texts the other.
    pub color_space: (JsString, ColorProfile),
    pub fonts: (u64, bool),
    pub images: usize,
    /// The hint of an empty note.
    pub hint: Option<String>,
    /// The GPU the picture lives on; `None` on the CPU.
    pub gpu: Option<DirectContextId>,
}

impl Look {
    fn view(&self) -> IRect {
        IRect::from_wh(self.size.0, self.size.1)
    }

    /// An area of the page in the device pixels its edges touch, as far as it is in view.
    fn device(&self, area: &VisualBounds) -> Option<IRect> {
        let along = |value: f64, pan: f64| (value * self.viewport.zoom + pan) * self.dpr;
        let (x, y) = (self.viewport.pan_x, self.viewport.pan_y);
        let around = IRect::new(
            (along(area.min_x, x).floor() as i32).saturating_sub(2),
            (along(area.min_y, y).floor() as i32).saturating_sub(2),
            (along(area.max_x, x).ceil() as i32).saturating_add(2),
            (along(area.max_y, y).ceil() as i32).saturating_add(2),
        );
        IRect::intersect(&around, &self.view())
    }

    /// The area of the page in `part`, with `past` more around it.
    fn seen(&self, part: &IRect, past: f64) -> Seen {
        let along =
            |device: i32, pan: f64| (f64::from(device) / self.dpr - pan) / self.viewport.zoom;
        let (x, y) = (self.viewport.pan_x, self.viewport.pan_y);
        let (left, top) = (along(part.left, x) - past, along(part.top, y) - past);
        Seen {
            x: left,
            y: top,
            w: along(part.right, x) + past - left,
            h: along(part.bottom, y) + past - top,
        }
    }
}

/// The kept scene of one pane.
pub(crate) struct Kept {
    /// Gone while the page draws differently each time.
    surface: Option<Surface>,
    look: Look,
    reach: Reach,
    /// The layers that changed since.
    pub changed: HashSet<JsString>,
}

impl Kept {
    pub(crate) fn bytes(&self) -> usize {
        let (width, height) = self.look.size;
        self.surface
            .as_ref()
            .map_or(0, |_| width as usize * height as usize * 4)
    }
}

/// The parts of the view to draw again after the layers in `areas` changed, or `None` when that is
/// all of it.
fn parts(reach: &Reach, areas: &[VisualBounds], look: &Look) -> Option<Vec<IRect>> {
    let mut parts: Vec<IRect> = areas.iter().filter_map(|area| look.device(area)).collect();
    // A blur changes with the pixels it reads.
    let mut whole: Vec<IRect> = reach.whole().filter_map(|area| look.device(area)).collect();
    while let Some(at) = whole
        .iter()
        .position(|area| parts.iter().any(|part| IRect::intersects(area, part)))
    {
        parts.push(whole.swap_remove(at));
    }
    if parts.len() > MOST_PARTS {
        parts = joined(&parts).into_iter().collect();
    }
    let pixels = |part: &IRect| i64::from(part.width()) * i64::from(part.height());
    (parts.iter().map(pixels).sum::<i64>() < pixels(&look.view())).then_some(parts)
}

fn joined(parts: &[IRect]) -> Option<IRect> {
    parts.iter().copied().reduce(|a, b| IRect::join(&a, &b))
}

fn copy(from: &mut Surface, to: &Canvas) {
    let mut paint = Paint::default();
    paint.set_blend_mode(BlendMode::Src);
    from.draw(to, (0, 0), SamplingOptions::default(), Some(&paint));
}

fn new_picture(canvas: &Canvas, size: (i32, i32)) -> Option<Surface> {
    let info = canvas.image_info();
    canvas.new_surface(
        &ImageInfo::new(
            size,
            info.color_type(),
            AlphaType::Premul,
            info.color_space(),
        ),
        None,
    )
}

/// Draws `parts` of the page again on `picture`. The layers draw on a surface of their own, with
/// nothing clipped, and the parts are copied from it: an edge clipped to a part rounds differently.
fn redraw(
    render: &mut CanvasRender,
    picture: &Canvas,
    graph: &Graph,
    look: &Look,
    reach: &Reach,
    parts: &[IRect],
) -> Option<()> {
    let Some(around) = joined(parts) else {
        return Some(());
    };
    let page = graph.node(&look.page_id)?;
    let layers: Vec<&JsString> = page
        .child_ids
        .value()?
        .iter()
        .filter(|id| {
            let area = look.device(&reach.area(id));
            area.is_some_and(|area| parts.iter().any(|part| IRect::intersects(&area, part)))
        })
        .collect();
    let mut drawn = new_picture(picture, look.size)?;
    let seen = look.seen(&around, reach.furthest().min(1e9));
    render.draw_layers(drawn.canvas(), graph, look, &layers, seen);
    for part in parts {
        picture.save();
        picture.clip_irect(part, None);
        copy(&mut drawn, picture);
        picture.restore();
    }
    Some(())
}

/// Draws the page of `look` onto `canvas`, from `kept` as far as it goes, and returns what to keep.
pub(crate) fn draw(
    render: &mut CanvasRender,
    canvas: &Canvas,
    graph: &Graph,
    look: Look,
    kept: Option<Kept>,
) -> Kept {
    let mut areas = Some(Vec::new());
    let (reach, old) = match kept {
        Some(mut kept) if kept.look.page_id == look.page_id => {
            if !kept.changed.is_empty() {
                areas = kept.reach.update(graph, &look.page_id, &kept.changed);
            }
            (kept.reach, kept.surface.filter(|_| kept.look == look))
        }
        _ => (Reach::measure(graph, &look.page_id), None),
    };
    let mut surface = None;
    if !reach.follows_time() {
        surface = old.and_then(|mut picture| {
            let parts = parts(&reach, &areas?, &look)?;
            redraw(render, picture.canvas(), graph, &look, &reach, &parts)?;
            Some(picture)
        });
        surface = surface.or_else(|| {
            let mut picture = new_picture(canvas, look.size)?;
            render.draw_page(
                picture.canvas(),
                graph,
                &look.page_id,
                &look.viewport,
                look.dpr,
            );
            Some(picture)
        });
    }
    match surface.as_mut() {
        Some(picture) => copy(picture, canvas),
        None => render.draw_page(canvas, graph, &look.page_id, &look.viewport, look.dpr),
    }
    Kept {
        surface,
        look,
        reach,
        changed: HashSet::new(),
    }
}
