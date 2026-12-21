//! The viewport actions (`editor/viewport.ts`), frame navigation (`editor/bridges/frames.ts`)
//! and wheel/pinch zoom (`packages/vue/src/shared/input/wheel.ts`, `gesture.ts`) over a canvas
//! of a given logical size.
//!
//! A headless editor has the bare 800 by 600 canvas with no floating chrome (`VIEWPORT`); the
//! native app passes its window's logical size to [`Viewport::new`]. Both use this one port.

use ferrigura_jsmath::node::{hypot as js_hypot, pow as js_pow};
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

/// `PAN_SCALE` and `MAX_PAN_PER_EVENT` (wheel.ts).
const PAN_SCALE: f64 = 2.0;
const MAX_PAN_PER_EVENT: f64 = 120.0;
/// `PINCH_ZOOM_PER_DELTA`, `WHEEL_ZOOM_PER_DELTA`, `MAX_ZOOM_STEP` (wheel.ts).
const PINCH_ZOOM_PER_DELTA: f64 = std::f64::consts::LN_2 / 50.0;
const WHEEL_ZOOM_PER_DELTA: f64 = 0.005;
const MAX_ZOOM_STEP: f64 = std::f64::consts::LN_10;
/// `PINCH_SCALE_EXPONENT = 100 * PINCH_ZOOM_PER_DELTA` (wheel.ts:42).
pub const PINCH_SCALE_EXPONENT: f64 = 100.0 * PINCH_ZOOM_PER_DELTA;
/// Windows wheel notch constants (wheel.ts).
const WHEEL_NOTCH: f64 = 120.0;
const MIN_WHEEL_NOTCH: f64 = 99.0;
const NOTCH_STEP: f64 = 8.0;
const NOTCH_ACCELERATION: f64 = 2.5;
const NOTCH_ACCELERATION_WINDOW_MS: f64 = 50.0;
const MAX_NOTCH_PAN: f64 = 120.0;
const MAX_NOTCH_ZOOM: f64 = 40.0;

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

/// `Math.sign(v)`.
fn js_sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        v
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

/// A canvas view: pan in logical screen pixels, zoom, and the canvas size in logical pixels.
/// `viewport.ts`'s `ViewportPlace` plus the canvas size the actions need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
}

impl Viewport {
    /// A canvas of the given logical size at pan 0 and zoom 1.
    pub fn new(width: f64, height: f64) -> Self {
        Viewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            width,
            height,
        }
    }

    /// The bare 800 by 600 canvas a headless editor has (`VIEWPORT`).
    pub fn headless() -> Self {
        let (width, height) = VIEWPORT;
        Viewport::new(width, height)
    }

    pub fn set_size(&mut self, width: f64, height: f64) {
        self.width = width;
        self.height = height;
    }

    pub(crate) fn center(&self) -> (f64, f64) {
        (self.width / 2.0, self.height / 2.0)
    }

    /// `screenToCanvas(sx, sy)` (viewport.ts:54).
    pub fn screen_to_canvas(&self, sx: f64, sy: f64) -> (f64, f64) {
        ((sx - self.pan_x) / self.zoom, (sy - self.pan_y) / self.zoom)
    }

    /// The scene-to-screen transform: `viewportMatrix` (`geometry/scene.ts:23`),
    /// `translate(pan) * scale(zoom)` applied to a scene point.
    pub fn canvas_to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        (x * self.zoom + self.pan_x, y * self.zoom + self.pan_y)
    }

    /// `setZoomAroundPoint(level, centerX, centerY)` (viewport.ts:61).
    pub fn set_zoom_around_point(&mut self, level: f64, center_x: f64, center_y: f64) {
        let zoom = clamp_zoom(level);
        let pan_x = center_x - (center_x - self.pan_x) * (zoom / self.zoom);
        let pan_y = center_y - (center_y - self.pan_y) * (zoom / self.zoom);
        self.pan_x = pan_x;
        self.pan_y = pan_y;
        self.zoom = zoom;
    }

    /// `applyZoom(delta, centerX, centerY)` (viewport.ts:71).
    pub fn apply_zoom(&mut self, delta: f64, center_x: f64, center_y: f64) {
        let factor = js_min(
            ZOOM_SCALE_MAX,
            js_max(ZOOM_SCALE_MIN, js_exp(-delta / ZOOM_DIVISOR)),
        );
        self.set_zoom_around_point(self.zoom * factor, center_x, center_y);
    }

    /// A WebKit-style pinch gesture changed (`gesture.ts:30`): its cumulative `scale` since
    /// `gesturestart`, raised to `PINCH_SCALE_EXPONENT * zoomSpeed`, zooms about `(cx, cy)`.
    pub fn gesture_zoom(
        &mut self,
        start_zoom: f64,
        scale: f64,
        zoom_speed: f64,
        center_x: f64,
        center_y: f64,
    ) {
        let level = start_zoom * js_pow(scale, PINCH_SCALE_EXPONENT * zoom_speed);
        self.set_zoom_around_point(level, center_x, center_y);
    }

    /// `pan(dx, dy)` (viewport.ts:79).
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.pan_x += dx;
        self.pan_y += dy;
    }

    /// `zoomToBounds(minX, minY, maxX, maxY)` (viewport.ts:87), with no floating chrome
    /// (`NO_VIEWPORT_INSETS`): the whole canvas is the visible area.
    pub fn zoom_to_bounds(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let padding = 80.0;
        let w = max_x - min_x + padding * 2.0;
        let h = max_y - min_y + padding * 2.0;
        let zoom = js_max(0.02, js_min(js_min(self.width / w, self.height / h), 1.0));
        self.pan_x = 0.0 + (self.width - w * zoom) / 2.0 - min_x * zoom + padding * zoom;
        self.pan_y = 0.0 + (self.height - h * zoom) / 2.0 - min_y * zoom + padding * zoom;
        self.zoom = zoom;
    }

    /// `zoomToArea(minX, minY, maxX, maxY)` (viewport.ts:108); `false` when the area has no
    /// positive size (the TS early return).
    pub fn zoom_to_area(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> bool {
        let width = max_x - min_x;
        let height = max_y - min_y;
        // `!(width > 0)` holds for NaN too.
        if width.is_nan() || height.is_nan() || width <= 0.0 || height <= 0.0 {
            return false;
        }
        let zoom = clamp_zoom(js_min(self.width / width, self.height / height));
        self.pan_x = 0.0 + self.width / 2.0 - (min_x + width / 2.0) * zoom;
        self.pan_y = 0.0 + self.height / 2.0 - (min_y + height / 2.0) * zoom;
        self.zoom = zoom;
        true
    }

    /// `zoomToFit()` (viewport.ts:139): the bounds of the page's children.
    pub fn zoom_to_fit(&mut self, g: &Graph, page_id: &JsString) {
        let children = g.get_children(page_id);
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
        let center_x = (-self.pan_x + 0.0 + self.width / 2.0) / self.zoom;
        let center_y = (-self.pan_y + 0.0 + self.height / 2.0) / self.zoom;
        let zoom = clamp_zoom(level);
        self.pan_x = 0.0 + self.width / 2.0 - center_x * zoom;
        self.pan_y = 0.0 + self.height / 2.0 - center_y * zoom;
        self.zoom = zoom;
    }

    /// `zoomTo100()` (viewport.ts:164).
    pub fn zoom_to_100(&mut self) {
        self.zoom_to_level(1.0);
    }
}

/// The wheel fields navigation reads (`WheelInput` in wheel.ts).
#[derive(Clone, Copy, Debug)]
pub struct WheelInput {
    pub delta_x: f64,
    pub delta_y: f64,
    /// 0 pixels, 1 lines, 2 pages (the DOM `deltaMode`).
    pub delta_mode: f64,
    pub ctrl_key: bool,
    pub meta_key: bool,
    pub shift_key: bool,
    pub wheel_delta_x: Option<f64>,
    pub wheel_delta_y: Option<f64>,
    pub time_stamp: f64,
}

/// A pan or zoom amount (`WheelPanDelta` / `WheelStep` in wheel.ts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelDelta {
    pub dx: f64,
    pub dy: f64,
}

/// One wheel step (`WheelStep` in wheel.ts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelStep {
    Pan { dx: f64, dy: f64 },
    Zoom { scale: f64 },
}

/// `WheelZoomOptions` (wheel.ts): how a plain wheel and a wheel zoom behave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelZoomOptions {
    pub wheel_zooms: bool,
    pub invert: bool,
}

impl WheelZoomOptions {
    pub const DEFAULT: Self = Self {
        wheel_zooms: false,
        invert: false,
    };
}

impl Default for WheelZoomOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelPlatform {
    Mac,
    Windows,
    Other,
}

impl WheelPlatform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            WheelPlatform::Mac
        } else if cfg!(target_os = "windows") {
            WheelPlatform::Windows
        } else {
            WheelPlatform::Other
        }
    }
}

/// `isWheelZoom(event)` (wheel.ts:107).
pub fn is_wheel_zoom(event: &WheelInput) -> bool {
    event.ctrl_key || event.meta_key
}

fn normalized_wheel_delta(event: &WheelInput) -> WheelDelta {
    let mut dx = event.delta_x;
    let mut dy = event.delta_y;
    if event.delta_mode == 1.0 {
        dx *= 40.0;
        dy *= 40.0;
    } else if event.delta_mode == 2.0 {
        dx *= 800.0;
        dy *= 800.0;
    }
    WheelDelta { dx, dy }
}

fn shift_to_horizontal(delta: WheelDelta, shift_key: bool) -> WheelDelta {
    if !shift_key || delta.dx.abs() >= delta.dy.abs() {
        return delta;
    }
    WheelDelta {
        dx: delta.dy,
        dy: 0.0,
    }
}

/// `wheelPanDelta(event)` (wheel.ts:118).
pub fn wheel_pan_delta(event: &WheelInput) -> WheelDelta {
    shift_to_horizontal(normalized_wheel_delta(event), event.shift_key)
}

fn cap_length(delta: WheelDelta, max: f64) -> WheelDelta {
    let length = js_hypot(delta.dx, delta.dy);
    if length <= max {
        return delta;
    }
    WheelDelta {
        dx: (delta.dx * max) / length,
        dy: (delta.dy * max) / length,
    }
}

fn has_legacy_wheel_notch(event: &WheelInput) -> bool {
    event.delta_x == 0.0
        && event.wheel_delta_x == Some(0.0)
        && event
            .wheel_delta_y
            .is_some_and(|y| y != 0.0 && y % WHEEL_NOTCH == 0.0)
}

/// Whole wheel notches in deltaY's direction, when this event is a mouse wheel notch.
fn wheel_notches(event: &WheelInput) -> Option<WheelDelta> {
    let is_integer = |v: f64| v.is_finite() && v.fract() == 0.0;
    if !has_legacy_wheel_notch(event) && (!is_integer(event.delta_x) || !is_integer(event.delta_y))
    {
        return None;
    }
    let notches = match (event.wheel_delta_x, event.wheel_delta_y) {
        (Some(wx), Some(wy)) => WheelDelta { dx: -wx, dy: -wy },
        _ => normalized_wheel_delta(event),
    };
    if notches.dx.abs() < MIN_WHEEL_NOTCH && notches.dy.abs() < MIN_WHEEL_NOTCH {
        return None;
    }
    Some(WheelDelta {
        dx: notches.dx / WHEEL_NOTCH,
        dy: notches.dy / WHEEL_NOTCH,
    })
}

/// Whether a Ctrl+wheel event came from a mouse wheel rather than a trackpad pinch: a wheel
/// reports lines or pages, or whole notches such as Linux Chromium's 120 px, while a pinch
/// reports small fractional pixel deltas.
fn is_mouse_wheel_turn(event: &WheelInput) -> bool {
    event.delta_mode != 0.0 || wheel_notches(event).is_some()
}

fn zoom_step(delta: f64, per_delta: f64) -> WheelStep {
    let exponent = js_max(-MAX_ZOOM_STEP, js_min(MAX_ZOOM_STEP, -delta * per_delta));
    WheelStep::Zoom {
        scale: js_exp(exponent),
    }
}

/// Whether a wheel event without Ctrl or Cmd zooms, when the plain wheel is set to zoom.
fn plain_wheel_zooms(event: &WheelInput, options: WheelZoomOptions) -> bool {
    if !options.wheel_zooms || event.shift_key {
        return false;
    }
    let delta = normalized_wheel_delta(event);
    delta.dy.abs() >= delta.dx.abs()
}

/// `createWheelSteps` (wheel.ts:217) with the given platform, zoom speed and zoom options.
/// It keeps the last Windows notch so a fast spin accelerates, so each canvas uses its own.
#[derive(Debug)]
pub struct WheelStepper {
    platform: WheelPlatform,
    zoom_speed: f64,
    options: WheelZoomOptions,
    last_notch: (f64, f64, f64, f64),
}

impl WheelStepper {
    /// The default settings: `zoomSpeed` 1 and `DEFAULT_WHEEL_ZOOM_OPTIONS`.
    pub fn new(platform: WheelPlatform) -> Self {
        Self::with_options(platform, 1.0, WheelZoomOptions::DEFAULT)
    }

    pub fn with_options(
        platform: WheelPlatform,
        zoom_speed: f64,
        options: WheelZoomOptions,
    ) -> Self {
        WheelStepper {
            platform,
            zoom_speed,
            options,
            last_notch: (f64::NEG_INFINITY, 0.0, 0.0, 0.0),
        }
    }

    pub fn set_zoom_speed(&mut self, zoom_speed: f64) {
        self.zoom_speed = zoom_speed;
    }

    pub fn set_options(&mut self, options: WheelZoomOptions) {
        self.options = options;
    }

    /// The mutable options object `zoomOptions()` returns (`wheelZooms`, `invert`).
    pub fn options_mut(&mut self) -> &mut WheelZoomOptions {
        &mut self.options
    }

    pub fn step(&mut self, event: &WheelInput) -> WheelStep {
        self.step_with(event, self.zoom_speed, self.options)
    }

    /// One step with the callbacks' current `zoomSpeed` and `zoomOptions`.
    pub fn step_with(
        &mut self,
        event: &WheelInput,
        zoom_speed: f64,
        options: WheelZoomOptions,
    ) -> WheelStep {
        let zoom = is_wheel_zoom(event) || plain_wheel_zooms(event, options);
        let notches = if self.platform == WheelPlatform::Windows {
            wheel_notches(event)
        } else {
            None
        };
        let delta = match notches {
            Some(notches) => self.notch_step(event, notches, zoom),
            None => normalized_wheel_delta(event),
        };
        if zoom {
            // Chromium reports a trackpad pinch as Ctrl+wheel; its direction follows the fingers.
            let pinch = event.ctrl_key && notches.is_none();
            let per_delta = if pinch {
                PINCH_ZOOM_PER_DELTA
            } else {
                WHEEL_ZOOM_PER_DELTA
            };
            // Off Windows, Ctrl+wheel keeps the pinch rate, but a mouse wheel turned with Ctrl,
            // the usual zoom on Linux, still follows the invert preference.
            let fingers = pinch && !is_mouse_wheel_turn(event);
            let direction = if options.invert && !fingers {
                -1.0
            } else {
                1.0
            };
            return zoom_step(delta.dy * direction, per_delta * zoom_speed);
        }
        let pan = shift_to_horizontal(delta, event.shift_key);
        let capped = cap_length(
            WheelDelta {
                dx: pan.dx * PAN_SCALE,
                dy: pan.dy * PAN_SCALE,
            },
            MAX_PAN_PER_EVENT,
        );
        WheelStep::Pan {
            dx: capped.dx,
            dy: capped.dy,
        }
    }

    fn notch_step(&mut self, event: &WheelInput, notches: WheelDelta, zoom: bool) -> WheelDelta {
        let time = event.time_stamp;
        let sign_x = js_sign(notches.dx);
        let sign_y = js_sign(notches.dy);
        let (last_time, last_x, last_y, last_step) = self.last_notch;
        let accelerates =
            time - last_time < NOTCH_ACCELERATION_WINDOW_MS && sign_x == last_x && sign_y == last_y;
        // The step stops growing at the largest movement, so a long fast spin cannot overflow it.
        let step = if accelerates {
            js_min(last_step * NOTCH_ACCELERATION, MAX_NOTCH_PAN)
        } else {
            NOTCH_STEP
        };
        self.last_notch = (time, sign_x, sign_y, step);
        cap_length(
            WheelDelta {
                dx: notches.dx * step,
                dy: notches.dy * step,
            },
            if zoom { MAX_NOTCH_ZOOM } else { MAX_NOTCH_PAN },
        )
    }
}

/// Applies one wheel event to the viewport at canvas point `(cx, cy)`:
/// `useCanvasInput` / `setupWheelPanZoom` (wheel.ts:291): zoom around the pointer, or pan.
pub fn apply_wheel(
    viewport: &mut Viewport,
    stepper: &mut WheelStepper,
    event: &WheelInput,
    cx: f64,
    cy: f64,
) {
    match stepper.step(event) {
        WheelStep::Zoom { scale } => {
            viewport.set_zoom_around_point(viewport.zoom * scale, cx, cy);
        }
        WheelStep::Pan { dx, dy } => viewport.pan(-dx, -dy),
    }
}

/// `viewportCanvasCenter()` (viewport.ts:214).
pub(super) fn canvas_center() -> (f64, f64) {
    Viewport::headless().center()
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
    /// The editor's viewport on the headless canvas it runs on (`VIEWPORT`).
    fn viewport(&self) -> Viewport {
        let p = self.view.place;
        let (width, height) = VIEWPORT;
        Viewport {
            pan_x: p.pan_x,
            pan_y: p.pan_y,
            zoom: p.zoom,
            width,
            height,
        }
    }

    /// Writes a viewport back into the editor and reports the change as the TS actions do.
    fn put_viewport(&mut self, vp: Viewport, previous: Place) {
        // A viewport change from elsewhere stops a glide where it is (`viewport:changed`).
        self.stop_viewport_tween(false);
        self.view.place = Place {
            pan_x: vp.pan_x,
            pan_y: vp.pan_y,
            zoom: vp.zoom,
        };
        self.request_repaint();
        self.viewport_changed(previous);
    }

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
        self.viewport().screen_to_canvas(sx, sy)
    }

    /// `setZoomAroundPoint(level, centerX, centerY)` (viewport.ts:61).
    pub fn set_zoom_around_point(&mut self, level: f64, cx: f64, cy: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.set_zoom_around_point(level, cx, cy);
        self.put_viewport(vp, previous);
    }

    /// `applyZoom(delta, centerX, centerY)` (viewport.ts:71).
    pub fn apply_zoom(&mut self, delta: f64, cx: f64, cy: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.apply_zoom(delta, cx, cy);
        self.put_viewport(vp, previous);
    }

    /// `gesture.ts:30`: a WebKit pinch gesture changed (`scale` is cumulative since
    /// `gestureStartZoom`, the zoom when `gesturestart` fired).
    pub fn gesture_zoom(
        &mut self,
        gesture_start_zoom: f64,
        scale: f64,
        zoom_speed: f64,
        cx: f64,
        cy: f64,
    ) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.gesture_zoom(gesture_start_zoom, scale, zoom_speed, cx, cy);
        self.put_viewport(vp, previous);
    }

    /// Applies one wheel event as `setupWheelPanZoom`'s flush does (`wheel.ts:291`): zoom about
    /// the pointer, or pan by the step.
    pub fn apply_wheel_event(
        &mut self,
        stepper: &mut WheelStepper,
        event: &WheelInput,
        cx: f64,
        cy: f64,
    ) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        apply_wheel(&mut vp, stepper, event, cx, cy);
        self.put_viewport(vp, previous);
    }

    /// `pan(dx, dy)` (viewport.ts:79).
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.pan(dx, dy);
        self.put_viewport(vp, previous);
    }

    /// `zoomToBounds(minX, minY, maxX, maxY)` (viewport.ts:87).
    pub fn zoom_to_bounds(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.zoom_to_bounds(min_x, min_y, max_x, max_y);
        self.put_viewport(vp, previous);
    }

    /// `zoomToArea(minX, minY, maxX, maxY)` (viewport.ts:108).
    pub fn zoom_to_area(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        if !vp.zoom_to_area(min_x, min_y, max_x, max_y) {
            return;
        }
        self.put_viewport(vp, previous);
    }

    /// `zoomToFit()` (viewport.ts:139).
    pub fn zoom_to_fit(&mut self, g: &Graph) {
        let page = self.state.current_page_id.clone();
        if g.get_children(&page).is_empty() {
            return;
        }
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.zoom_to_fit(g, &page);
        self.put_viewport(vp, previous);
    }

    /// `zoomToLevel(level)` (viewport.ts:147).
    pub fn zoom_to_level(&mut self, level: f64) {
        let previous = self.view.place;
        let mut vp = self.viewport();
        vp.zoom_to_level(level);
        self.put_viewport(vp, previous);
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
        let vp = self.viewport();
        let (width, height) = (vp.width, vp.height);
        let Viewport {
            zoom, pan_x, pan_y, ..
        } = vp;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn wheel_event(delta_y: f64) -> WheelInput {
        WheelInput {
            delta_x: 0.0,
            delta_y,
            delta_mode: 0.0,
            ctrl_key: false,
            meta_key: false,
            shift_key: false,
            wheel_delta_x: None,
            wheel_delta_y: None,
            time_stamp: 0.0,
        }
    }

    #[test]
    fn screen_and_scene_transform() {
        let mut v = Viewport::new(1200.0, 800.0);
        v.pan_x = 37.5;
        v.pan_y = -12.25;
        v.zoom = 1.75;
        let (sx, sy) = v.canvas_to_screen(100.0, 40.0);
        close(sx, 212.5);
        close(sy, 57.75);
        let (cx, cy) = v.screen_to_canvas(sx, sy);
        close(cx, 100.0);
        close(cy, 40.0);
    }

    #[test]
    fn zoom_around_point_keeps_the_point_fixed() {
        let mut v = Viewport::new(1000.0, 700.0);
        v.pan_x = 20.0;
        v.pan_y = 30.0;
        v.zoom = 1.5;
        let (wx, wy) = v.screen_to_canvas(400.0, 260.0);
        v.set_zoom_around_point(2.25, 400.0, 260.0);
        let (sx, sy) = v.canvas_to_screen(wx, wy);
        close(sx, 400.0);
        close(sy, 260.0);
        assert_eq!(v.zoom, 2.25);
    }

    #[test]
    fn zoom_to_bounds_matches_the_ts_viewport_actions_at_a_window_size() {
        // Values produced by Bun from packages/core/src/editor/viewport.ts at 1100x700
        // (`rust/target/lanes/u0-scratch/viewport-ref.ts`).
        let mut v = Viewport::new(1100.0, 700.0);
        v.zoom_to_bounds(100.0, 50.0, 500.0, 250.0);
        assert_eq!(v.zoom, 1.0);
        assert_eq!(v.pan_x, 250.0);
        assert_eq!(v.pan_y, 200.0);

        let mut small = Viewport::new(1100.0, 700.0);
        small.zoom_to_bounds(0.0, 0.0, 2000.0, 1000.0);
        assert_eq!(small.zoom, 0.509_259_259_259_259_3);
        assert_eq!(small.pan_x, 40.740_740_740_740_75);
        assert_eq!(small.pan_y, 95.370_370_370_370_37);

        let mut area = Viewport::new(1100.0, 700.0);
        area.zoom_to_area(10.0, 20.0, 310.0, 220.0);
        assert_eq!(area.zoom, 3.5);
        assert_eq!(area.pan_x, -10.0);
        assert_eq!(area.pan_y, -70.0);

        let mut level = Viewport::new(1100.0, 700.0);
        level.pan_x = 20.0;
        level.pan_y = 30.0;
        level.zoom = 1.5;
        level.zoom_to_level(1.0);
        assert_eq!(level.zoom, 1.0);
        assert_eq!(level.pan_x, 196.666_666_666_666_69);
        assert_eq!(level.pan_y, 136.666_666_666_666_66);
    }

    #[test]
    fn gesture_zoom_matches_the_ts_web_pinch_formula() {
        // Node: level = 1.5 * 1.25 ** (100 * Math.LN2 / 50), then setZoomAroundPoint(level,
        // 400, 260) on pan (20, 30) at zoom 1.5.
        let mut v = Viewport::new(1000.0, 700.0);
        v.pan_x = 20.0;
        v.pan_y = 30.0;
        v.zoom = 1.5;
        v.gesture_zoom(1.5, 1.25, 1.0, 400.0, 260.0);
        assert_eq!(v.zoom, 1.362_529_156_928_924 * 1.5);
        assert_eq!(v.pan_x, -117.761_079_632_991_14);
        assert_eq!(v.pan_y, -53.381_706_093_652_554);
        // zoomSpeed 0.5 uses the same exponent times 0.5.
        let mut w = Viewport::new(1000.0, 700.0);
        w.pan_x = 20.0;
        w.pan_y = 30.0;
        w.zoom = 1.5;
        w.gesture_zoom(1.5, 1.25, 0.5, 400.0, 260.0);
        assert_eq!(w.zoom, 1.750_911_363_573_290_5);
        assert_eq!(w.pan_x, -43.564_212_105_233_54);
        assert_eq!(w.pan_y, -8.473_075_747_904_545);
    }

    #[test]
    fn wheel_pinches_zoom_about_the_pointer() {
        let mut v = Viewport::new(1000.0, 700.0);
        let mut stepper = WheelStepper::new(WheelPlatform::Mac);
        let event = WheelInput {
            delta_x: 0.0,
            delta_y: -100.0,
            delta_mode: 0.0,
            ctrl_key: true,
            meta_key: false,
            shift_key: false,
            wheel_delta_x: None,
            wheel_delta_y: None,
            time_stamp: 0.0,
        };
        let (wx, wy) = v.screen_to_canvas(300.0, 200.0);
        apply_wheel(&mut v, &mut stepper, &event, 300.0, 200.0);
        // scale = exp(-(-100) * ln2/50) = 2^2 = 4.
        close(v.zoom, 4.0);
        let (sx, sy) = v.canvas_to_screen(wx, wy);
        close(sx, 300.0);
        close(sy, 200.0);
    }

    #[test]
    fn plain_wheel_pans_twice_its_delta_capped_at_120() {
        let mut v = Viewport::new(1000.0, 700.0);
        let mut stepper = WheelStepper::new(WheelPlatform::Mac);
        let event = wheel_event(10.0);
        apply_wheel(&mut v, &mut stepper, &event, 0.0, 0.0);
        close(v.pan_y, -20.0);
        let big = WheelInput {
            delta_y: 200.0,
            ..event
        };
        apply_wheel(&mut v, &mut stepper, &big, 0.0, 0.0);
        close(v.pan_y, -140.0);
    }

    #[test]
    fn windows_wheel_notch_accelerates_within_50ms() {
        let mut stepper = WheelStepper::new(WheelPlatform::Windows);
        let mut event = wheel_event(120.0);
        event.wheel_delta_x = Some(0.0);
        event.wheel_delta_y = Some(120.0);
        event.time_stamp = 0.0;
        let first = stepper.step(&event);
        assert_eq!(first, WheelStep::Pan { dx: 0.0, dy: -16.0 });
        event.time_stamp = 16.0;
        let second = stepper.step(&event);
        assert_eq!(second, WheelStep::Pan { dx: 0.0, dy: -40.0 });
    }

    #[test]
    fn a_missing_legacy_wheel_x_is_not_a_legacy_notch() {
        // TS `hasLegacyWheelNotch` requires `wheelDeltaX === 0`; with it undefined a fractional
        // deltaY is not a notch.
        let event = WheelInput {
            delta_x: 0.0,
            delta_y: 120.5,
            delta_mode: 0.0,
            ctrl_key: false,
            meta_key: false,
            shift_key: false,
            wheel_delta_x: None,
            wheel_delta_y: Some(120.0),
            time_stamp: 0.0,
        };
        assert!(wheel_notches(&event).is_none());
        let legacy = WheelInput {
            wheel_delta_x: Some(0.0),
            ..event
        };
        // `{ dx: -wheelDeltaX, dy: -wheelDeltaY } / WHEEL_NOTCH` (wheel.ts:136-141).
        assert_eq!(
            wheel_notches(&legacy),
            Some(WheelDelta { dx: -0.0, dy: -1.0 })
        );
    }
}
