//! macOS draws the window's three buttons over the island of tabs, which leaves room for them: this puts them in its
//! middle, 34 px from the left and 38 px from the top. The system lays them out again on a resize and when the window
//! gets the focus, so it is done after each.

use slint::winit_030::winit::event::WindowEvent;

use crate::MainWindow;

/// The left edge of the first button, the distance from one to the next, and the middle of all three from the top.
#[cfg(target_os = "macos")]
const PLACE: (f64, f64, f64) = (34.0, 20.0, 38.0);

/// Whether the system may have moved the buttons with this event.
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
    use objc2::msg_send;
    use objc2::rc::Retained;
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
        let Some(native) = view.window() else { return };
        let (left, step, middle) = PLACE;
        for index in 0..3_usize {
            // SAFETY: `standardWindowButton:` takes an NSWindowButton (0 close, 1 miniaturize, 2 zoom) and answers
            // with a view or nil.
            let button: Option<Retained<NSView>> =
                unsafe { msg_send![&*native, standardWindowButton: index] };
            let Some(button) = button else { return };
            // SAFETY: a view's superview may be asked for on the main thread.
            let Some(bar) = (unsafe { button.superview() }) else {
                return;
            };
            if index == 0
                && let Some(container) = unsafe { bar.superview() }
            {
                // As high as it must be to have the buttons in its middle, at the window's top.
                let mut frame = container.frame();
                frame.size.height = middle * 2.0;
                frame.origin.y = native.frame().size.height - frame.size.height;
                container.setFrame(frame);
            }
            let mut frame = button.frame();
            frame.origin.x = left + step * index as f64;
            frame.origin.y = middle - frame.size.height / 2.0;
            button.setFrameOrigin(frame.origin);
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn place(_window: &MainWindow) {}
