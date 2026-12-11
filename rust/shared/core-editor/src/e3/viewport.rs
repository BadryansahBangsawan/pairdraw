//! The viewport actions (`editor/viewport.ts`) and frame navigation (`editor/bridges/frames.ts`)
//! on the bare canvas a headless editor has: 800 by 600 with no floating chrome.

use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::icons::accepts_content;
use scene_graph::types::JsString;

use crate::view::{Place, VIEWPORT};
use crate::{Editor, R, kind, node_id};

/// `REVEAL_MARGIN` (viewport.ts:11).
pub(super) const REVEAL_MARGIN: f64 = 48.0;
/// `ZOOM_DIVISOR`, `ZOOM_SCALE_MIN`, `ZOOM_SCALE_MAX` (constants.ts).
const ZOOM_DIVISOR: f64 = 50.0;
const ZOOM_SCALE_MIN: f64 = 0.75;
const ZOOM_SCALE_MAX: f64 = 1.25;

const FRAME_TYPES: [&str; 4] = ["FRAME", "COMPONENT", "COMPONENT_SET", "INSTANCE"];

/// `Math.max(a, b)`.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}

/// `Math.min(a, b)`.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// `Math.max(0.02, Math.min(256, level))`.
/// `Math.exp(x)` as the recording's V8 computes it: fdlibm's `e_exp.c` (`base/ieee754.cc`, with
/// its exact `exp(1)`), its multiply-adds fused as clang compiles them for arm64. Checked equal
/// bit for bit to Node's `Math.exp` on 200,010 arguments in [-100.3, 100.3] and the edges.
fn js_exp(x: f64) -> f64 {
    const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
    const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
    const INVLN2: f64 = f64::from_bits(0x3ff7_1547_652b_82fe);
    const P1: f64 = f64::from_bits(0x3fc5_5555_5555_553e);
    const P2: f64 = f64::from_bits(0xbf66_c16c_16be_bd93);
    const P3: f64 = f64::from_bits(0x3f11_566a_af25_de2c);
    const P4: f64 = f64::from_bits(0xbebb_bd41_c5d2_6bf1);
    const P5: f64 = f64::from_bits(0x3e66_3769_72be_a4d0);
    const O_THRESHOLD: f64 = f64::from_bits(0x4086_2e42_fefa_39ef);
    const U_THRESHOLD: f64 = f64::from_bits(0xc087_4910_d52d_3051);
    let negative = x.is_sign_negative();
    let hx = ((x.to_bits() >> 32) as u32) & 0x7fff_ffff;
    if hx >= 0x4086_2E42 {
        if x.is_nan() {
            return x + x;
        }
        if x.is_infinite() {
            return if negative { 0.0 } else { x };
        }
        if x > O_THRESHOLD {
            return f64::INFINITY;
        }
        if x < U_THRESHOLD {
            return 0.0;
        }
    }
    let sign = if negative { -1.0 } else { 1.0 };
    let (hi, lo, k): (f64, f64, i32);
    let mut x = x;
    if hx > 0x3fd6_2e42 {
        if hx < 0x3FF0_A2B2 {
            if x == 1.0 {
                return std::f64::consts::E;
            }
            hi = x - sign * LN2_HI;
            lo = sign * LN2_LO;
            k = if negative { -1 } else { 1 };
        } else {
            k = INVLN2.mul_add(x, sign * 0.5) as i32;
            let t = f64::from(k);
            hi = (-t).mul_add(LN2_HI, x);
            lo = t * LN2_LO;
        }
        x = hi - lo;
    } else if hx < 0x3e30_0000 {
        return 1.0 + x;
    } else {
        (hi, lo, k) = (0.0, 0.0, 0);
    }
    let t = x * x;
    let c = (-t).mul_add(
        t.mul_add(t.mul_add(t.mul_add(t.mul_add(P5, P4), P3), P2), P1),
        x,
    );
    if k == 0 {
        return 1.0 - ((x * c) / (c - 2.0) - x);
    }
    let y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);
    let scale = |k: i32| f64::from_bits(((0x3ff + i64::from(k)) as u64) << 52);
    if k >= -1021 {
        if k == 1024 {
            return y * 2.0 * f64::from_bits(0x7fe0_0000_0000_0000);
        }
        y * scale(k)
    } else {
        y * scale(k + 1000) * f64::from_bits(0x0170_0000_0000_0000)
    }
}

fn clamp_zoom(level: f64) -> f64 {
    js_max(0.02, js_min(256.0, level))
}

/// `viewportCanvasCenter()` (viewport.ts:214).
pub(super) fn canvas_center() -> (f64, f64) {
    let (width, height) = VIEWPORT;
    (width / 2.0, height / 2.0)
}

fn node_bounds(node: &scene_graph::types::SceneNode) -> Bounds {
    let num = |f: &scene_graph::types::Field<f64>| f.value().copied().unwrap_or(f64::NAN);
    Bounds {
        x: num(&node.x),
        y: num(&node.y),
        width: num(&node.width),
        height: num(&node.height),
    }
}

/// `pageSlides(graph, pageId)` (frames.ts:20).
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

impl Editor {
    /// `emitViewportChanged(previous)` (viewport.ts:38).
    fn viewport_changed(&mut self, previous: Place) {
        let next = self.view.place;
        let differs = |a: f64, b: f64| a.is_nan() || b.is_nan() || a != b;
        if differs(next.pan_x, previous.pan_x)
            || differs(next.pan_y, previous.pan_y)
            || differs(next.zoom, previous.zoom)
        {
            self.emit("viewport:changed", &[next.encode(), previous.encode()]);
        }
    }

    /// `screenToCanvas(sx, sy)` (viewport.ts:54).
    pub fn screen_to_canvas(&self, sx: f64, sy: f64) -> (f64, f64) {
        let p = self.view.place;
        ((sx - p.pan_x) / p.zoom, (sy - p.pan_y) / p.zoom)
    }

    /// `setZoomAroundPoint(level, centerX, centerY)` (viewport.ts:61).
    pub fn set_zoom_around_point(&mut self, level: f64, cx: f64, cy: f64) {
        let previous = self.view.place;
        let zoom = clamp_zoom(level);
        let p = &mut self.view.place;
        p.pan_x = cx - (cx - p.pan_x) * (zoom / p.zoom);
        p.pan_y = cy - (cy - p.pan_y) * (zoom / p.zoom);
        p.zoom = zoom;
        self.request_repaint();
        self.viewport_changed(previous);
    }

    /// `applyZoom(delta, centerX, centerY)` (viewport.ts:71).
    pub fn apply_zoom(&mut self, delta: f64, cx: f64, cy: f64) {
        let factor = js_min(
            ZOOM_SCALE_MAX,
            js_max(ZOOM_SCALE_MIN, js_exp(-delta / ZOOM_DIVISOR)),
        );
        self.set_zoom_around_point(self.view.place.zoom * factor, cx, cy);
    }

    /// `pan(dx, dy)` (viewport.ts:79).
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let previous = self.view.place;
        self.view.place.pan_x += dx;
        self.view.place.pan_y += dy;
        self.request_repaint();
        self.viewport_changed(previous);
    }

    /// `zoomToBounds(minX, minY, maxX, maxY)` (viewport.ts:87).
    pub fn zoom_to_bounds(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let previous = self.view.place;
        let padding = 80.0;
        let w = max_x - min_x + padding * 2.0;
        let h = max_y - min_y + padding * 2.0;
        let (width, height) = VIEWPORT;
        let zoom = js_max(0.02, js_min(js_min(width / w, height / h), 1.0));
        self.view.place = Place {
            zoom,
            pan_x: 0.0 + (width - w * zoom) / 2.0 - min_x * zoom + padding * zoom,
            pan_y: 0.0 + (height - h * zoom) / 2.0 - min_y * zoom + padding * zoom,
        };
        self.request_repaint();
        self.viewport_changed(previous);
    }

    /// `zoomToArea(minX, minY, maxX, maxY)` (viewport.ts:108).
    pub fn zoom_to_area(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let width = max_x - min_x;
        let height = max_y - min_y;
        // `!(width > 0)` holds for NaN too.
        if width.is_nan() || height.is_nan() || width <= 0.0 || height <= 0.0 {
            return;
        }
        let previous = self.view.place;
        let (vw, vh) = VIEWPORT;
        let zoom = clamp_zoom(js_min(vw / width, vh / height));
        self.view.place = Place {
            zoom,
            pan_x: 0.0 + vw / 2.0 - (min_x + width / 2.0) * zoom,
            pan_y: 0.0 + vh / 2.0 - (min_y + height / 2.0) * zoom,
        };
        self.request_repaint();
        self.viewport_changed(previous);
    }

    /// `zoomToFit()` (viewport.ts:139).
    pub fn zoom_to_fit(&mut self, g: &Graph) {
        let children = g.get_children(&self.state.current_page_id);
        if children.is_empty() {
            return;
        }
        let rects: Vec<Bounds> = children
            .iter()
            .filter_map(|id| g.node(id))
            .map(node_bounds)
            .collect();
        let b = compute_bounds(&rects);
        self.zoom_to_bounds(b.x, b.y, b.x + b.width, b.y + b.height);
    }

    /// `zoomToLevel(level)` (viewport.ts:147).
    pub fn zoom_to_level(&mut self, level: f64) {
        let (width, height) = VIEWPORT;
        let p = self.view.place;
        let center_x = (-p.pan_x + 0.0 + width / 2.0) / p.zoom;
        let center_y = (-p.pan_y + 0.0 + height / 2.0) / p.zoom;
        let zoom = clamp_zoom(level);
        self.view.place = Place {
            zoom,
            pan_x: 0.0 + width / 2.0 - center_x * zoom,
            pan_y: 0.0 + height / 2.0 - center_y * zoom,
        };
        self.request_repaint();
        self.viewport_changed(p);
    }

    /// `zoomToSelection()` (viewport.ts:166).
    pub fn zoom_to_selection(&mut self, g: &Graph) {
        if self.state.selected_ids.is_empty() {
            return;
        }
        let nodes: Vec<&scene_graph::types::SceneNode> = self
            .state
            .selected_ids
            .iter()
            .filter_map(|id| g.node(id))
            .collect();
        if nodes.is_empty() {
            return;
        }
        let b = g.compute_absolute_bounds(&nodes);
        self.zoom_to_bounds(b.x, b.y, b.x + b.width, b.y + b.height);
    }

    /// `revealNodes(nodeIds, margin)` (viewport.ts:183).
    pub fn reveal_nodes(&mut self, g: &Graph, ids: &[JsString], margin: f64) {
        let rects: Vec<Bounds> = ids
            .iter()
            .filter_map(|id| g.node(id))
            .map(|node| g.axis_aligned_world_bounds(node))
            .collect();
        if rects.is_empty() {
            return;
        }
        let bounds = compute_bounds(&rects);
        let (width, height) = VIEWPORT;
        let Place { zoom, pan_x, pan_y } = self.view.place;
        let fits = bounds.width * zoom <= width - margin * 2.0
            && bounds.height * zoom <= height - margin * 2.0;
        if !fits {
            self.zoom_to_bounds(
                bounds.x,
                bounds.y,
                bounds.x + bounds.width,
                bounds.y + bounds.height,
            );
            return;
        }
        let left = bounds.x * zoom + pan_x;
        let top = bounds.y * zoom + pan_y;
        let right = left + bounds.width * zoom;
        let bottom = top + bounds.height * zoom;
        let visible = left >= 0.0 + margin
            && top >= 0.0 + margin
            && right <= 0.0 + width - margin
            && bottom <= 0.0 + height - margin;
        if visible {
            return;
        }
        self.pan(
            0.0 + width / 2.0 - (left + right) / 2.0,
            0.0 + height / 2.0 - (top + bottom) / 2.0,
        );
    }

    /// `zoomToAdjacentFrame(step)` (frames.ts:73): `next` is N, else Shift+N.
    pub fn zoom_to_adjacent_frame(&mut self, g: &mut Graph, next: bool) -> R<()> {
        let mut frames: Vec<(JsString, (f64, f64))> = page_slides(g, &self.state.current_page_id)
            .into_iter()
            .map(|id| {
                let position = g.get_absolute_position(&id);
                (id, position)
            })
            .collect();
        frames.sort_by(|a, b| {
            let dx = (a.1).0 - (b.1).0;
            let by = if dx.is_nan() || dx == 0.0 {
                (a.1).1 - (b.1).1
            } else {
                dx
            };
            by.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        if frames.is_empty() {
            return Ok(());
        }
        let ids: Vec<JsString> = frames.iter().map(|(id, _)| id.clone()).collect();
        let current = match self.state.selected_ids.first() {
            Some(selected) if !selected.0.is_empty() => {
                g.closest(selected, &mut |_, n| Ok(ids.contains(&node_id(n))))?
            }
            _ => None,
        };
        let count = ids.len() as f64;
        let start = if next { -1.0 } else { count };
        let index = match &current {
            Some(found) => ids
                .iter()
                .position(|id| id == found)
                .map_or(-1.0, |i| i as f64),
            None => start,
        };
        let step = if next { 1.0 } else { -1.0 };
        let at = (index + step + count) % count;
        let target = ids[at as usize].clone();
        self.select(g, &[target], false)?;
        self.zoom_to_selection(g);
        Ok(())
    }
}
