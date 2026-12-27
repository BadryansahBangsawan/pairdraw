//! Linux with an X server, its own or XWayland's (ADR-018).

use std::cell::RefCell;

use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use slint::BackendSelector;
use slint::winit_030::{EventLoopBuilder, winit};
use winit::platform::x11::EventLoopBuilderExtX11 as _;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// Takes the X server when there is one: winit reports no files dragged onto a window of Wayland's own.
pub fn choose_display(selector: BackendSelector) -> BackendSelector {
    if std::env::var_os("DISPLAY").is_none_or(|display| display.is_empty()) {
        return selector;
    }
    let mut events: EventLoopBuilder = winit::event_loop::EventLoop::with_user_event();
    events.with_x11();
    selector.with_winit_event_loop_builder(events)
}

/// Where the pointer is over the window, in its pixels, also while another app drags files over it.
pub fn pointer(window: &winit::window::Window) -> Option<(f64, f64)> {
    thread_local! {
        static SERVER: RefCell<Option<RustConnection>> = const { RefCell::new(None) };
    }
    let id = match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok()?,
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        _ => return None,
    };
    SERVER.with_borrow_mut(|server| {
        if server.is_none() {
            *server = x11rb::connect(None).ok().map(|(server, _)| server);
        }
        let at = server.as_ref()?.query_pointer(id).ok()?.reply().ok()?;
        Some((f64::from(at.win_x), f64::from(at.win_y)))
    })
}

/// Whether the person turned the desktop's animations off, as WebKitGTK reads `prefers-reduced-motion`.
pub fn wants_less_motion() -> bool {
    use gtk::prelude::GtkSettingsExt as _;
    if crate::webview_host::start().is_err() {
        return false;
    }
    // The setting may have changed since GTK last ran.
    crate::webview_host::pump();
    gtk::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations())
}
