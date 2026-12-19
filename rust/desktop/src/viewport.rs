//! The viewport transform and navigation (`packages/core/src/editor/viewport.ts`, the canvas
//! viewport matrix in `packages/core/src/geometry/scene.ts`, and the wheel rules in
//! `packages/vue/src/shared/input/wheel.ts`), over the real canvas size of the window.
//!
//! `shared/core-editor`'s `e3::viewport` holds the diff-gated port for the headless 800×600
//! canvas; this module is the same math with the window's logical width and height, which
//! `zoomToFit` needs when the app opens a document.

use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::types::JsString;

/// `ZOOM_DIVISOR`, `ZOOM_SCALE_MIN`, `ZOOM_SCALE_MAX` (`packages/core/src/constants.ts`).
const ZOOM_DIVISOR: f64 = 50.0;
const ZOOM_SCALE_MIN: f64 = 0.75;
const ZOOM_SCALE_MAX: f64 = 1.25;

/// `packages/vue/src/shared/input/wheel.ts`.
const PAN_SCALE: f64 = 2.0;
const MAX_PAN_PER_EVENT: f64 = 120.0;
const PINCH_ZOOM_PER_DELTA: f64 = std::f64::consts::LN_2 / 50.0;
const WHEEL_ZOOM_PER_DELTA: f64 = 0.005;
const MAX_ZOOM_STEP: f64 = std::f64::consts::LN_10;
const WHEEL_NOTCH: f64 = 120.0;
const MIN_WHEEL_NOTCH: f64 = 99.0;
const NOTCH_STEP: f64 = 8.0;
const NOTCH_ACCELERATION: f64 = 2.5;
const NOTCH_ACCELERATION_WINDOW_MS: f64 = 50.0;
const MAX_NOTCH_PAN: f64 = 120.0;
const MAX_NOTCH_ZOOM: f64 = 40.0;

/// A canvas view: pan in logical screen pixels, zoom, and the canvas size in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
}

impl Viewport {
    pub fn new(width: f64, height: f64) -> Self {
        Viewport {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            width,
            height,
        }
    }

    pub fn set_size(&mut self, width: f64, height: f64) {
        self.width = width;
        self.height = height;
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
        let new_zoom = clamp_zoom(level);
        self.pan_x = center_x - (center_x - self.pan_x) * (new_zoom / self.zoom);
        self.pan_y = center_y - (center_y - self.pan_y) * (new_zoom / self.zoom);
        self.zoom = new_zoom;
    }

    /// `applyZoom(delta, centerX, centerY)` (viewport.ts:71).
    pub fn apply_zoom(&mut self, delta: f64, center_x: f64, center_y: f64) {
        let factor = js_min(
            ZOOM_SCALE_MAX,
            js_max(ZOOM_SCALE_MIN, js_exp(-delta / ZOOM_DIVISOR)),
        );
        self.set_zoom_around_point(self.zoom * factor, center_x, center_y);
    }

    /// A pinch gesture's cumulative `scale` about canvas point `(cx, cy)`: the scene point that
    /// was under the point at the gesture's start stays there, as `setZoomAroundPoint` does.
    pub fn pinch_transform(&self, scale: f64, center_x: f64, center_y: f64) -> Viewport {
        if !scale.is_finite() || scale <= 0.0 {
            return *self;
        }
        let (world_x, world_y) = self.screen_to_canvas(center_x, center_y);
        let zoom = clamp_zoom(self.zoom * scale);
        Viewport {
            zoom,
            pan_x: center_x - world_x * zoom,
            pan_y: center_y - world_y * zoom,
            width: self.width,
            height: self.height,
        }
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
        self.zoom = zoom;
        self.pan_x = (self.width - w * zoom) / 2.0 - min_x * zoom + padding * zoom;
        self.pan_y = (self.height - h * zoom) / 2.0 - min_y * zoom + padding * zoom;
    }

    /// `zoomToArea(minX, minY, maxX, maxY)` (viewport.ts:108).
    pub fn zoom_to_area(&mut self, min_x: f64, min_y: f64, max_x: f64, max_y: f64) {
        let width = max_x - min_x;
        let height = max_y - min_y;
        if width.is_nan() || height.is_nan() || width <= 0.0 || height <= 0.0 {
            return;
        }
        let zoom = clamp_zoom(js_min(self.width / width, self.height / height));
        self.zoom = zoom;
        self.pan_x = self.width / 2.0 - (min_x + width / 2.0) * zoom;
        self.pan_y = self.height / 2.0 - (min_y + height / 2.0) * zoom;
    }

    /// `centerOn(x, y, zoom)` (viewport.ts:121).
    pub fn center_on(&mut self, x: f64, y: f64, requested_zoom: Option<f64>) {
        let next_zoom = clamp_zoom(requested_zoom.unwrap_or(self.zoom));
        let pan_x = self.width / 2.0 - x * next_zoom;
        let pan_y = self.height / 2.0 - y * next_zoom;
        if !pan_x.is_finite() || !pan_y.is_finite() {
            return;
        }
        self.zoom = next_zoom;
        self.pan_x = pan_x;
        self.pan_y = pan_y;
    }

    /// `zoomToFit()` (viewport.ts:139): the bounds of the page's children.
    pub fn zoom_to_fit(&mut self, graph: &Graph, page_id: &JsString) {
        let children = graph.get_children(page_id);
        if children.is_empty() {
            return;
        }
        let rects: Vec<Bounds> = children
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|node| Bounds {
                x: node.x.value().copied().unwrap_or(f64::NAN),
                y: node.y.value().copied().unwrap_or(f64::NAN),
                width: node.width.value().copied().unwrap_or(f64::NAN),
                height: node.height.value().copied().unwrap_or(f64::NAN),
            })
            .collect();
        let b = compute_bounds(&rects);
        self.zoom_to_bounds(b.x, b.y, b.x + b.width, b.y + b.height);
    }

    /// `zoomToLevel(level)` (viewport.ts:147).
    pub fn zoom_to_level(&mut self, level: f64) {
        let center_x = (-self.pan_x + self.width / 2.0) / self.zoom;
        let center_y = (-self.pan_y + self.height / 2.0) / self.zoom;
        let zoom = clamp_zoom(level);
        self.zoom = zoom;
        self.pan_x = self.width / 2.0 - center_x * zoom;
        self.pan_y = self.height / 2.0 - center_y * zoom;
    }

    /// `zoomTo100()` (viewport.ts:164).
    pub fn zoom_to_100(&mut self) {
        self.zoom_to_level(1.0);
    }
}

fn clamp_zoom(level: f64) -> f64 {
    js_max(0.02, js_min(256.0, level))
}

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

/// `Math.exp(x)` as V8 computes it (fdlibm's `e_exp.c`, arm64 fused multiply-adds), matching
/// `shared/core-editor`'s `e3::viewport::js_exp`.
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

/// The wheel fields navigation reads (`WheelInput` in `wheel.ts`).
#[derive(Clone, Copy, Debug)]
pub struct WheelInput {
    pub delta_x: f64,
    pub delta_y: f64,
    /// 0 pixels, 1 lines, 2 pages (the DOM `deltaMode`).
    pub delta_mode: u8,
    pub ctrl_key: bool,
    pub meta_key: bool,
    pub shift_key: bool,
    pub wheel_delta_x: Option<f64>,
    pub wheel_delta_y: Option<f64>,
    pub time_stamp: f64,
}

/// One wheel step (`WheelStep` in `wheel.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelStep {
    Pan { dx: f64, dy: f64 },
    Zoom { scale: f64 },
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

/// `createWheelSteps` (wheel.ts:217) with the default zoom options (`wheelZooms: false`,
/// `invert: false`) and `zoomSpeed: 1`.
pub struct WheelStepper {
    platform: WheelPlatform,
    last_notch: (f64, f64, f64, f64),
}

impl WheelStepper {
    pub fn new(platform: WheelPlatform) -> Self {
        WheelStepper {
            platform,
            last_notch: (f64::NEG_INFINITY, 0.0, 0.0, 0.0),
        }
    }

    pub fn step(&mut self, event: &WheelInput) -> WheelStep {
        let zoom = is_wheel_zoom(event);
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
            return zoom_step(delta.dy, per_delta);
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
        let sign_x = f64::signum(notches.dx);
        let sign_y = f64::signum(notches.dy);
        let (last_time, last_x, last_y, last_step) = self.last_notch;
        let accelerates =
            time - last_time < NOTCH_ACCELERATION_WINDOW_MS && sign_x == last_x && sign_y == last_y;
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

#[derive(Clone, Copy, Debug)]
struct WheelDelta {
    dx: f64,
    dy: f64,
}

fn is_wheel_zoom(event: &WheelInput) -> bool {
    event.ctrl_key || event.meta_key
}

fn normalized_wheel_delta(event: &WheelInput) -> WheelDelta {
    let mut dx = event.delta_x;
    let mut dy = event.delta_y;
    if event.delta_mode == 1 {
        dx *= 40.0;
        dy *= 40.0;
    } else if event.delta_mode == 2 {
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

fn cap_length(delta: WheelDelta, max: f64) -> WheelDelta {
    let length = delta.dx.hypot(delta.dy);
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
        && event.wheel_delta_x.is_none_or(|x| x == 0.0)
        && event
            .wheel_delta_y
            .is_some_and(|y| y != 0.0 && y % WHEEL_NOTCH == 0.0)
}

/// Whole wheel notches in deltaY's direction, when this event is a mouse wheel notch.
fn wheel_notches(event: &WheelInput) -> Option<WheelDelta> {
    let integer = |v: f64| v.is_finite() && v.fract() == 0.0;
    if !has_legacy_wheel_notch(event) && (!integer(event.delta_x) || !integer(event.delta_y)) {
        return None;
    }
    let notches = match (event.wheel_delta_x, event.wheel_delta_y) {
        (Some(wx), Some(wy)) => WheelDelta { dx: -wx, dy: -wy },
        _ => normalized_wheel_delta(event),
    };
    if notches.dx.abs() < MIN_WHEEL_NOTCH && notches.dy.abs() < MIN_WHEEL_NOTCH {
        return None;
    }
    // `Math.sign` and `WHEEL_NOTCH`.
    let signum = |v: f64| {
        if v > 0.0 {
            1.0
        } else if v < 0.0 {
            -1.0
        } else {
            0.0
        }
    };
    let _ = signum;
    Some(WheelDelta {
        dx: notches.dx / WHEEL_NOTCH,
        dy: notches.dy / WHEEL_NOTCH,
    })
}

fn zoom_step(delta: f64, per_delta: f64) -> WheelStep {
    let exponent = (-delta * per_delta).clamp(-MAX_ZOOM_STEP, MAX_ZOOM_STEP);
    WheelStep::Zoom {
        scale: exponent.exp(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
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
    fn zoom_to_bounds_matches_the_ts_viewport_actions() {
        // Recorded from packages/core/src/editor/viewport.ts (u0-scratch/viewport-ref.ts).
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
    fn set_zoom_around_point_matches_the_ts_viewport_actions() {
        let mut v = Viewport::new(1000.0, 700.0);
        v.pan_x = 20.0;
        v.pan_y = 30.0;
        v.zoom = 1.5;
        v.set_zoom_around_point(2.25, 400.0, 260.0);
        assert_eq!(v.pan_x, -170.0);
        assert_eq!(v.pan_y, -85.0);
        assert_eq!(v.zoom, 2.25);
    }

    #[test]
    fn pinch_transform_matches_zoom_around_a_point() {
        let mut base = Viewport::new(1000.0, 700.0);
        base.pan_x = 20.0;
        base.pan_y = 30.0;
        base.zoom = 1.5;
        let pinched = base.pinch_transform(1.5, 400.0, 260.0);
        assert_eq!(pinched.pan_x, -170.0);
        assert_eq!(pinched.pan_y, -85.0);
        assert_eq!(pinched.zoom, 2.25);
        // A non-positive scale leaves the view alone.
        assert_eq!(base.pinch_transform(0.0, 400.0, 260.0), base);
    }

    #[test]
    fn wheel_pinches_zoom_about_the_pointer() {
        let mut v = Viewport::new(1000.0, 700.0);
        let mut stepper = WheelStepper::new(WheelPlatform::Mac);
        let event = WheelInput {
            delta_x: 0.0,
            delta_y: -100.0,
            delta_mode: 0,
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
        let event = WheelInput {
            delta_x: 0.0,
            delta_y: 10.0,
            delta_mode: 0,
            ctrl_key: false,
            meta_key: false,
            shift_key: false,
            wheel_delta_x: None,
            wheel_delta_y: None,
            time_stamp: 0.0,
        };
        apply_wheel(&mut v, &mut stepper, &event, 0.0, 0.0);
        close(v.pan_y, -20.0);
        let big = WheelInput {
            delta_y: 200.0,
            ..event
        };
        apply_wheel(&mut v, &mut stepper, &big, 0.0, 0.0);
        close(v.pan_y, -140.0);
    }
}
