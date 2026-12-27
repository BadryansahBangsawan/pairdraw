//! End-to-end checks of the headless app on Slint's testing backend: the Slint window, the
//! scroll-event and ScaleRotateGestureHandler wiring, the viewport directions and the CPU raster
//! helper `render_viewport_png()`.

use pairdraw_desktop::{
    headless_app, headless_window, open_headless, render_viewport_png, scroll_headless,
};
use slint::ComponentHandle as _;

fn pinch(
    window: &pairdraw_desktop::MainWindow,
    delta: f32,
    x: f32,
    y: f32,
    phase: i_slint_core::input::TouchPhase,
) {
    use i_slint_core::api::LogicalPosition;
    use i_slint_core::input::BackendMouseEvent;
    use i_slint_core::lengths::logical_point_from_api;
    use i_slint_core::platform::WindowEvent;
    window
        .window()
        .dispatch_event(WindowEvent::internal(BackendMouseEvent::PinchGesture {
            position: logical_point_from_api(LogicalPosition::new(x, y)),
            delta,
            phase,
        }));
}

fn fixture(name: &str) -> String {
    format!("{}/../parity/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn headless_app_scroll_pinch_resize_and_raster() {
    let name = fixture("figp2-decoration.pen");
    open_headless(&name, 800.0, 600.0).expect("open headless");
    let window = headless_window().expect("headless window");
    let app = headless_app().expect("headless app");

    // The same Slint window on the testing backend renders a snapshot with the software renderer.
    let shot = window.window().take_snapshot().expect("window snapshot");
    assert_eq!((shot.width(), shot.height()), (800, 600));
    let png = render_viewport_png().expect("render viewport png");
    let (_, image) = core_export::decode_raster(&png).expect("decode viewport png");
    // The canvas fills the window; the islands and panels float over it.
    assert_eq!((image.width, image.height), (800, 600));

    // Slint scroll convention: delta-y negative is wheel down. DOM delta-y = -Slint delta-y =
    // +10, so the TS wheel rule pans by -2 * 10 = -20 (content moves up).
    let before = app.borrow().viewport;
    scroll_headless(100.0, 100.0, 0.0, -10.0, false, false, false).expect("scroll");
    let after = app.borrow().viewport;
    assert_eq!(after.pan_y, before.pan_y - 20.0);
    assert_eq!(after.pan_x, before.pan_x);
    assert_eq!(after.zoom, before.zoom);

    // Slint delta-x negative is wheel right: DOM delta-x = +5, pan_x -= 2 * 5.
    scroll_headless(100.0, 100.0, -5.0, 0.0, false, false, false).expect("scroll x");
    let after_x = app.borrow().viewport;
    assert_eq!(after_x.pan_x, after.pan_x - 10.0);
    assert_eq!(after_x.pan_y, after.pan_y);

    // Ctrl/Cmd+wheel: Slint delta-y positive (+50) is DOM delta-y negative, which zooms in
    // (wheel.ts). Slint's `control` is ⌘ on macOS, where the wheel zooms by exp(-(-50) * 0.005);
    // elsewhere it is Ctrl, which the web app takes for a pinch: 2^(-(-50) / 50).
    let before_zoom = app.borrow().viewport;
    let (world_x, world_y) = before_zoom.screen_to_canvas(400.0, 300.0);
    scroll_headless(400.0, 300.0, 0.0, 50.0, true, false, false).expect("zoom scroll");
    let zoomed = app.borrow().viewport;
    assert!(zoomed.zoom > before_zoom.zoom, "ctrl/cmd+wheel zooms in");
    let step = if cfg!(target_os = "macos") {
        0.25f64.exp()
    } else {
        2.0
    };
    let expected = before_zoom.zoom * step;
    assert!(
        (zoomed.zoom - expected).abs() < 1e-9,
        "zoom {} != {expected}",
        zoomed.zoom
    );
    let (sx, sy) = zoomed.canvas_to_screen(world_x, world_y);
    assert!((sx - 400.0).abs() < 1e-9 && (sy - 300.0).abs() < 1e-9);

    // A Slint ScaleRotateGestureHandler pinch: started, then +25% scale about canvas point
    // (400, 300), which is the same point of the window.
    let base = app.borrow().viewport;
    let (wx, wy) = base.screen_to_canvas(400.0, 300.0);
    pinch(
        &window,
        0.0,
        400.0,
        300.0,
        i_slint_core::input::TouchPhase::Started,
    );
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    pinch(
        &window,
        0.25,
        400.0,
        300.0,
        i_slint_core::input::TouchPhase::Moved,
    );
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    let pinched = app.borrow().viewport;
    // The gesture's cumulative scale is raised to `PINCH_SCALE_EXPONENT`, as `gesture.ts`
    // does (`gestureStartZoom * scale ** (PINCH_SCALE_EXPONENT * zoomSpeed)`).
    let expected_zoom =
        base.zoom * (1.25f64).powf(pairdraw_desktop::viewport::PINCH_SCALE_EXPONENT);
    assert!(
        (pinched.zoom - expected_zoom).abs() < 1e-4,
        "pinch zoom {} != {}",
        pinched.zoom,
        expected_zoom
    );
    let (psx, psy) = pinched.canvas_to_screen(wx, wy);
    assert!((psx - 400.0).abs() < 1e-4 && (psy - 300.0).abs() < 1e-4);
    pinch(
        &window,
        0.0,
        400.0,
        300.0,
        i_slint_core::input::TouchPhase::Ended,
    );
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    // A late update after the gesture ended does not move the view.
    let settled = app.borrow().viewport;
    pinch(
        &window,
        0.5,
        400.0,
        300.0,
        i_slint_core::input::TouchPhase::Moved,
    );
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    assert_eq!(app.borrow().viewport, settled);

    // The window resize callback updates the logical canvas viewport and the raster size.
    window
        .window()
        .set_size(slint::LogicalSize::new(600.0, 400.0));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
    let resized = app.borrow().viewport;
    assert_eq!((resized.width, resized.height), (600.0, 400.0));
    let png = render_viewport_png().expect("render resized viewport png");
    let (_, image) = core_export::decode_raster(&png).expect("decode resized png");
    assert_eq!((image.width, image.height), (600, 400));
}
