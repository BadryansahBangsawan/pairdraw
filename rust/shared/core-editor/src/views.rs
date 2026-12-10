//! Canvas views (`editor/views/actions.ts`, `present.ts`, `shader.ts`): the preview, a
//! presentation of the page's slides, and Shader Mode, with the one viewport action they move the
//! canvas with (`centerOn`, `viewport.ts`; the other viewport actions are slice E3's).

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, js_max, js_min};
use scene_graph::scene::icons::accepts_content;
use scene_graph::scene::plugin_data::{fields, read_all_plugin_data};
use scene_graph::types::{Fill, JsString, SceneNode};
use sg_script::encode::{enc_js, enc_num, enc_str};

use crate::view::{CanvasView, Place, VIEWPORT, enc_value};
use crate::{Editor, R, kind};

/// `FRAME_TYPES` (bridges/frames.ts:11).
const FRAME_TYPES: [&str; 4] = ["FRAME", "COMPONENT", "COMPONENT_SET", "INSTANCE"];

/// `{x, y, zoom}`: the world point at the screen's center and the zoom.
#[derive(Clone, Copy, Debug)]
struct Center {
    x: f64,
    y: f64,
    zoom: f64,
}

/// `PresentationState`.
pub struct Presentation {
    pub slide_id: JsString,
    pub index: f64,
    pub count: f64,
    pub scale: &'static str,
}

impl Presentation {
    pub fn encode(&self) -> String {
        format!(
            r#"{{"slideId":{},"index":{},"count":{},"scale":{}}}"#,
            enc_js(&self.slide_id),
            enc_num(self.index),
            enc_num(self.count),
            enc_str(self.scale)
        )
    }
}

/// `ShaderModeState`.
pub struct ShaderMode {
    pub node_id: JsString,
    pub image: JsString,
    list: &'static str,
    index: f64,
    preset: JsValue,
    name: String,
    width: String,
    height: String,
}

impl ShaderMode {
    pub fn encode(&self) -> String {
        format!(
            r#"{{"nodeId":{},"image":{},"list":{},"index":{},"preset":{},"name":{},"width":{},"height":{}}}"#,
            enc_js(&self.node_id),
            enc_js(&self.image),
            enc_str(self.list),
            enc_num(self.index),
            enc_value(&self.preset),
            self.name,
            self.width,
            self.height
        )
    }
}

/// `encode(field)` of a node field that may be absent.
fn enc_field<T>(field: &scene_graph::types::Field<T>, enc: impl Fn(&T) -> String) -> String {
    field
        .value()
        .map_or_else(|| sg_script::encode::UNDEFINED.to_owned(), enc)
}

/// `clampAxis(start, extent, screen, zoom, center)` (present.ts:30).
fn clamp_axis(start: f64, extent: f64, screen: f64, zoom: f64, center: f64) -> f64 {
    let visible = screen / zoom;
    if extent <= visible {
        return start + extent / 2.0;
    }
    js_min(
        js_max(center, start + visible / 2.0),
        start + extent - visible / 2.0,
    )
}

/// `presentationViewport(slide, screen, scale, scrolledTo)` (present.ts:44).
fn presentation_viewport(slide: Bounds, scale: &str, scrolled_to: Option<(f64, f64)>) -> Center {
    let (width, height) = VIEWPORT;
    if scale == "fit" {
        let fitted = js_min(width / slide.width, height / slide.height);
        return Center {
            x: slide.x + slide.width / 2.0,
            y: slide.y + slide.height / 2.0,
            zoom: if fitted.is_finite() && fitted > 0.0 {
                fitted
            } else {
                1.0
            },
        };
    }
    let zoom = 1.0;
    let (cx, cy) = scrolled_to.unwrap_or((f64::NEG_INFINITY, f64::NEG_INFINITY));
    Center {
        x: clamp_axis(slide.x, slide.width, width, zoom, cx),
        y: clamp_axis(slide.y, slide.height, height, zoom, cy),
        zoom,
    }
}

/// `pageSlides(graph, pageId)` (bridges/frames.ts:20).
fn page_slides(g: &Graph, page: &JsString) -> Vec<JsString> {
    let mut out = Vec::new();
    for id in g.get_children(page) {
        let Some(node) = g.node(&id) else { continue };
        if node.visible.value() != Some(&true) {
            continue;
        }
        if kind(node) == "SECTION" {
            out.extend(page_slides(g, &id));
        } else if FRAME_TYPES.contains(&kind(node)) && accepts_content(node) {
            out.push(id);
        }
    }
    out
}

/// `shaderOfPaint(node, paint)` for a preset shader: the shader a paint of `kind` with image
/// `hash` draws, or `None`.
fn preset_shader_of(
    node: &SceneNode,
    kind: &str,
    hash: Option<&JsString>,
) -> Option<js_value::JsObject> {
    if kind != "IMAGE" {
        return None;
    }
    let hash = hash.filter(|h| !h.0.is_empty())?;
    let entries = node.plugin_data.value().map(Vec::as_slice);
    let shader = read_all_plugin_data(entries, &fields::SHADER)
        .into_iter()
        .find_map(|shader| match shader {
            JsValue::Object(object)
                if matches!(object.get("image"), Some(JsValue::String(s)) if *s == hash.0) =>
            {
                Some(object)
            }
            _ => None,
        })?;
    sg_shaders::is_shader_preset_paint(&shader).then_some(shader)
}

/// `findShaderModeTarget(graph, nodeId, image)` (shader.ts:53).
pub fn find_shader_mode_target(
    g: &Graph,
    node_id: &JsString,
    image: Option<&JsString>,
) -> Option<ShaderMode> {
    let node = g.node(node_id)?;
    let fills: Vec<(&str, Option<&JsString>)> = node
        .fills
        .value()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|p: &Fill| (p.type_.as_str(), p.image_hash.value()))
        .collect();
    let strokes: Vec<(&str, Option<&JsString>)> = node
        .strokes
        .value()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|p| (p.type_.as_str(), p.image_hash.value()))
        .collect();
    for (list, paints) in [("fills", fills), ("strokes", strokes)] {
        for (index, (kind, hash)) in paints.into_iter().enumerate().rev() {
            if let Some(image) = image
                && hash != Some(image)
            {
                continue;
            }
            let Some(shader) = preset_shader_of(node, kind, hash) else {
                continue;
            };
            let text = |key: &str| match shader.get(key) {
                Some(JsValue::String(s)) => JsString(s.clone()),
                _ => JsString::default(),
            };
            return Some(ShaderMode {
                node_id: node_id.clone(),
                image: text("image"),
                list,
                index: index as f64,
                preset: shader.get("preset").cloned().unwrap_or(JsValue::Undefined),
                name: enc_field(&node.name, enc_js),
                width: enc_field(&node.width, |n| enc_num(*n)),
                height: enc_field(&node.height, |n| enc_num(*n)),
            });
        }
    }
    None
}

impl Editor {
    fn current_place(&self) -> Place {
        self.view.place
    }

    /// `currentCenter(ctx)` (present.ts:67).
    fn current_center(&self) -> Center {
        let Place { pan_x, pan_y, zoom } = self.view.place;
        let (width, height) = VIEWPORT;
        Center {
            x: (width / 2.0 - pan_x) / zoom,
            y: (height / 2.0 - pan_y) / zoom,
            zoom,
        }
    }

    /// `centerOn(x, y, zoom)` (viewport.ts:121), on the bare canvas a headless editor has.
    pub fn center_on(&mut self, x: f64, y: f64, zoom: f64) {
        let previous = self.view.place;
        let (width, height) = VIEWPORT;
        let next_zoom = js_max(0.02, js_min(256.0, zoom));
        let pan_x = 0.0 + width / 2.0 - x * next_zoom;
        let pan_y = 0.0 + height / 2.0 - y * next_zoom;
        if !pan_x.is_finite() || !pan_y.is_finite() {
            return;
        }
        let next = Place {
            pan_x,
            pan_y,
            zoom: next_zoom,
        };
        self.view.place = next;
        self.request_repaint();
        let differs = |a: f64, b: f64| a.is_nan() || b.is_nan() || a != b;
        if differs(next.pan_x, previous.pan_x)
            || differs(next.pan_y, previous.pan_y)
            || differs(next.zoom, previous.zoom)
        {
            self.emit("viewport:changed", &[next.encode(), previous.encode()]);
        }
    }

    /// `returnToPlace(ctx, place, viewport)` (present.ts:87).
    fn return_to_place(&mut self, place: Place) {
        let (width, height) = VIEWPORT;
        let x = (0.0 + width / 2.0 - place.pan_x) / place.zoom;
        let y = (0.0 + height / 2.0 - place.pan_y) / place.zoom;
        self.center_on(x, y, place.zoom);
    }

    /// `setCanvasView(view)` (views/actions.ts:19).
    fn set_canvas_view(&mut self, view: CanvasView) {
        let left = std::mem::replace(&mut self.view.canvas_view, view);
        let back = if left.id() == self.view.canvas_view.id() {
            None
        } else {
            match left {
                CanvasView::Play { return_to, .. } | CanvasView::Present { return_to, .. } => {
                    Some(return_to)
                }
                _ => None,
            }
        };
        if let Some(place) = back {
            self.return_to_place(place);
        }
        self.request_repaint();
    }

    pub fn leave_canvas_view(&mut self) -> bool {
        match self.profile().leave_to {
            Some(target) => {
                self.set_canvas_view(target);
                true
            }
            None => false,
        }
    }

    pub fn start_play(&mut self) {
        if self.view.canvas_view.id() == "play" {
            return;
        }
        self.view.hovered_node_id = None;
        let return_to = self.current_place();
        self.set_canvas_view(CanvasView::Play {
            revision: 0.0,
            return_to,
        });
    }

    pub fn stop_play(&mut self) {
        if self.view.canvas_view.id() == "play" {
            self.set_canvas_view(CanvasView::Edit);
        }
    }

    pub fn toggle_play(&mut self) {
        if self.view.canvas_view.id() == "play" {
            self.stop_play();
        } else {
            self.start_play();
        }
    }

    pub fn reset_play(&mut self) {
        if let CanvasView::Play { revision, .. } = &mut self.view.canvas_view {
            *revision += 1.0;
        }
    }

    // --- presentation (present.ts) ------------------------------------------------------------

    pub fn get_slides(&self, g: &Graph) -> Vec<JsString> {
        page_slides(g, &self.state.current_page_id)
    }

    fn presented(&self) -> Option<CanvasView> {
        matches!(self.view.canvas_view, CanvasView::Present { .. })
            .then(|| self.view.canvas_view.clone())
    }

    fn show_slide(&mut self, g: &Graph, scrolled_to: Option<(f64, f64)>) {
        let CanvasView::Present {
            slide_id, scale, ..
        } = &self.view.canvas_view
        else {
            return;
        };
        let Some(node) = g.node(slide_id) else {
            return;
        };
        let bounds = g.axis_aligned_world_bounds(node);
        let target = presentation_viewport(bounds, scale, scrolled_to);
        self.center_on(target.x, target.y, target.zoom);
    }

    pub fn get_presentation(&self, g: &Graph) -> Option<Presentation> {
        let CanvasView::Present {
            slide_id, scale, ..
        } = self.presented()?
        else {
            return None;
        };
        let order = self.get_slides(g);
        let index = order.iter().position(|id| *id == slide_id)?;
        Some(Presentation {
            slide_id,
            index: index as f64,
            count: order.len() as f64,
            scale,
        })
    }

    pub fn start_presentation(&mut self, g: &Graph, slide_id: Option<&JsString>) -> R<bool> {
        let order = self.get_slides(g);
        let Some(first) = order.first() else {
            return Ok(false);
        };
        let holding = match self.state.selected_ids.first() {
            Some(selected) if !selected.0.is_empty() => {
                g.closest(selected, &mut |_, n| Ok(order.contains(&crate::node_id(n))))?
            }
            _ => None,
        };
        let asked = slide_id.filter(|id| !id.0.is_empty() && order.contains(id));
        let start = asked.cloned().or(holding).unwrap_or_else(|| first.clone());
        let (revision, scale, return_to) = match self.presented() {
            Some(CanvasView::Present {
                revision,
                scale,
                return_to,
                ..
            }) => (revision, scale, return_to),
            _ => (0.0, "fit", self.current_place()),
        };
        self.view.hovered_node_id = None;
        self.set_canvas_view(CanvasView::Present {
            revision,
            slide_id: start,
            scale,
            return_to,
        });
        self.show_slide(g, None);
        Ok(true)
    }

    pub fn stop_presentation(&mut self) {
        if self.presented().is_some() {
            self.set_canvas_view(CanvasView::Edit);
        }
    }

    pub fn toggle_presentation(&mut self, g: &Graph) -> R<()> {
        if self.presented().is_some() {
            self.stop_presentation();
        } else {
            self.start_presentation(g, None)?;
        }
        Ok(())
    }

    pub fn present_slide(&mut self, g: &Graph, slide: &JsString) -> bool {
        let Some(CanvasView::Present {
            revision,
            scale,
            return_to,
            ..
        }) = self.presented()
        else {
            return false;
        };
        if !self.get_slides(g).contains(slide) {
            return false;
        }
        self.set_canvas_view(CanvasView::Present {
            revision,
            slide_id: slide.clone(),
            scale,
            return_to,
        });
        self.show_slide(g, None);
        true
    }

    /// `presentAdjacentSlide(step)` (present.ts:196).
    pub fn present_adjacent_slide(&mut self, g: &Graph, step: isize) -> bool {
        let Some(CanvasView::Present { slide_id, .. }) = self.presented() else {
            return false;
        };
        let order = self.get_slides(g);
        let Some(index) = order.iter().position(|id| *id == slide_id) else {
            self.stop_presentation();
            return false;
        };
        let at = index as isize + step;
        match usize::try_from(at).ok().and_then(|i| order.get(i)) {
            Some(target) => {
                let target = target.clone();
                self.present_slide(g, &target)
            }
            None => false,
        }
    }

    pub fn set_presentation_scale(&mut self, g: &Graph, scale: &'static str) {
        let Some(CanvasView::Present {
            revision,
            slide_id,
            scale: current,
            return_to,
        }) = self.presented()
        else {
            return;
        };
        if current == scale {
            return;
        }
        self.set_canvas_view(CanvasView::Present {
            revision,
            slide_id,
            scale,
            return_to,
        });
        self.show_slide(g, None);
    }

    pub fn fit_presentation(&mut self, g: &Graph) {
        let Some(CanvasView::Present { scale, .. }) = self.presented() else {
            return;
        };
        let scrolled = (scale == "actual").then(|| {
            let center = self.current_center();
            (center.x, center.y)
        });
        self.show_slide(g, scrolled);
    }

    pub fn scroll_presentation(&mut self, g: &Graph, dx: f64, dy: f64) -> bool {
        let Some(CanvasView::Present {
            slide_id, scale, ..
        }) = self.presented()
        else {
            return false;
        };
        if scale != "actual" {
            return false;
        }
        let Some(node) = g.node(&slide_id) else {
            return false;
        };
        let bounds = g.axis_aligned_world_bounds(node);
        let from = self.current_center();
        let target = presentation_viewport(
            bounds,
            "actual",
            Some((from.x + dx / from.zoom, from.y + dy / from.zoom)),
        );
        if (target.x - from.x).abs() < 0.5 && (target.y - from.y).abs() < 0.5 {
            return false;
        }
        self.center_on(target.x, target.y, target.zoom);
        true
    }

    // --- Shader Mode (shader.ts) ----------------------------------------------------------------

    fn selected_shader_target(&self, g: &Graph, image: Option<&JsString>) -> Option<ShaderMode> {
        self.state
            .selected_ids
            .iter()
            .find_map(|id| find_shader_mode_target(g, id, image))
    }

    pub fn get_shader_mode(&self, g: &Graph) -> Option<ShaderMode> {
        match &self.view.canvas_view {
            CanvasView::Shader { node_id, image } => {
                find_shader_mode_target(g, node_id, Some(image))
            }
            _ => None,
        }
    }

    pub fn can_start_shader_mode(&self, g: &Graph) -> bool {
        self.selected_shader_target(g, None).is_some()
    }

    pub fn start_shader_mode(
        &mut self,
        g: &Graph,
        node_id: Option<&JsString>,
        image: Option<&JsString>,
    ) -> bool {
        let found = match node_id.filter(|id| !id.0.is_empty()) {
            Some(id) => find_shader_mode_target(g, id, image),
            None => self.selected_shader_target(g, image),
        };
        let Some(found) = found else {
            return false;
        };
        self.view.hovered_node_id = None;
        self.set_canvas_view(CanvasView::Shader {
            node_id: found.node_id,
            image: found.image,
        });
        true
    }

    pub fn stop_shader_mode(&mut self) {
        if matches!(self.view.canvas_view, CanvasView::Shader { .. }) {
            self.set_canvas_view(CanvasView::Edit);
        }
    }

    pub fn toggle_shader_mode(&mut self, g: &Graph) {
        if matches!(self.view.canvas_view, CanvasView::Shader { .. }) {
            self.stop_shader_mode();
        } else {
            self.start_shader_mode(g, None, None);
        }
    }
}
