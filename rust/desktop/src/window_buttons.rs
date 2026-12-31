//! macOS draws the window's three buttons over the island of tabs, which leaves room for them: this puts them in its
//! middle, 34 px from the left and 38 px from the top. The system lays them out again whenever it likes: on a resize, with
//! a new title, when a recording of the screen starts, after the full screen. So the buttons are watched and put back
//! before the window is drawn.

use slint::winit_030::winit::event::WindowEvent;

use crate::MainWindow;

/// Whether the system may have moved the buttons, or made others, with this event.
pub fn moved_by(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::Resized(_)
            | WindowEvent::Focused(_)
            | WindowEvent::ThemeChanged(_)
            | WindowEvent::ScaleFactorChanged { .. }
    )
}

#[cfg(target_os = "macos")]
pub fn place(window: &MainWindow) {
    use objc2_app_kit::NSView;
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    use slint::ComponentHandle as _;
    use slint::winit_030::WinitWindowAccessor as _;

    window.window().with_winit_window(|winit| {
        if winit.fullscreen().is_some() {
            return;
        }
        let Ok(handle) = winit.window_handle() else {
            return;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return;
        };
        // SAFETY: winit's view lives as long as its window, and this runs on the main thread, where winit reports its
        // events.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        if let Some(native) = view.window() {
            keep(&native);
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn place(_window: &MainWindow) {}

#[cfg(target_os = "macos")]
pub use appkit::keep;

#[cfg(target_os = "macos")]
mod appkit;
