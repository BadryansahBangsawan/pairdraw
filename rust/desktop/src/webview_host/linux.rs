//! WebKitGTK in a GTK window. GTK has an event loop of its own beside winit's: [`pump`] runs what waits in it.

use std::cell::Cell;
use std::sync::OnceLock;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use skia_safe::{AlphaType, ColorType, ImageInfo};
use webkit2gtk::{SettingsExt as _, SnapshotOptions, SnapshotRegion, WebViewExt};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix as _, WebViewExtUnix as _};

use super::Shot;
use crate::browser::{ShotArea, ShotRect};

/// Starts GTK once. It lives on the thread that started it and would panic on another.
pub fn start() -> Result<(), String> {
    static OWNER: OnceLock<ThreadId> = OnceLock::new();
    thread_local! {
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }
    if STARTED.get() {
        return Ok(());
    }
    let here = std::thread::current().id();
    if *OWNER.get_or_init(|| here) != here {
        return Err("GTK runs on another thread.".to_owned());
    }
    gtk::init().map_err(|_| "GTK could not start: there is no display.".to_owned())?;
    // Full hinting makes every letter whole pixels wide, and pages taken into a design would measure otherwise than in
    // other browsers. This one leaves the widths alone.
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_xft_hintstyle(Some("hintslight"));
    }
    // GTK takes over the person's language for the whole process; numbers in files keep their point.
    // SAFETY: the name is a C string, and this runs on the window's thread before a webview starts others.
    unsafe { libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr()) };
    STARTED.set(true);
    Ok(())
}

/// Runs GTK's waiting events and comes back.
pub fn pump() {
    if !gtk::is_initialized_main_thread() {
        return;
    }
    // A page that never rests must not hold the app.
    let until = Instant::now() + Duration::from_millis(20);
    while gtk::events_pending() && Instant::now() < until {
        gtk::main_iteration_do(false);
    }
}

pub struct Host {
    window: gtk::Window,
}

impl Host {
    /// A window with a title bar that the person sees.
    pub fn window(title: &str, width: f64, height: f64) -> Result<Self, String> {
        start()?;
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title(title);
        window.set_default_size(width as i32, height as i32);
        // The close button hides it; its owner sees that and lets the page go.
        window.connect_delete_event(|window, _| {
            window.hide();
            gtk::glib::Propagation::Stop
        });
        Ok(Self { window })
    }

    /// One that never shows, whose page is laid out all the same.
    pub fn hidden(width: f64, height: f64) -> Result<Self, String> {
        start()?;
        let window = gtk::OffscreenWindow::new();
        window.set_default_size(width as i32, height as i32);
        Ok(Self {
            window: window.upcast(),
        })
    }

    pub fn build(&self, builder: WebViewBuilder<'_>) -> Result<WebView, String> {
        let webview = builder
            .build_gtk(&self.window)
            .map_err(|error| error.to_string())?;
        // The font of a page that names none. WebKitGTK takes a sans-serif; Chrome and Firefox take this one here,
        // which measures as the Times of a Mac does.
        if let Some(settings) = WebViewExt::settings(&webview.webview()) {
            settings.set_default_font_family("Times New Roman");
        }
        self.window.show_all();
        Ok(webview)
    }

    pub fn is_open(&self) -> bool {
        self.window.is_visible()
    }

    pub fn show(&self) {
        self.window.present();
    }

    pub fn size(&self) -> (f64, f64) {
        let (width, height) = self.window.size();
        (f64::from(width), f64::from(height))
    }

    pub fn resize(&self, width: f64, height: f64) {
        self.window
            .resize((width as i32).max(1), (height as i32).max(1));
    }

    /// GTK keeps the page as large as its window.
    pub fn fit(&self, _webview: &WebView) {}
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: the page goes with the window, and nothing asks for either afterwards.
        unsafe { self.window.destroy() };
    }
}

/// Asks for a picture of the page.
pub fn snapshot(webview: &WebView, area: ShotArea) -> Result<Shot, String> {
    let (region, part) = match area {
        ShotArea::Rect(rect) => (SnapshotRegion::Visible, rect),
        ShotArea::Page(page) => (
            SnapshotRegion::FullDocument,
            ShotRect {
                x: 0.0,
                y: 0.0,
                width: page.width,
                height: page.height,
            },
        ),
    };
    let (tx, shot) = Shot::new();
    webview.webview().snapshot(
        region,
        SnapshotOptions::NONE,
        gtk::gio::Cancellable::NONE,
        move |taken| {
            let png = taken
                .map_err(|error| error.to_string())
                .and_then(|taken| png(taken, part));
            let _ = tx.send(png);
        },
    );
    Ok(shot)
}

/// The part of the picture as PNG, in the pixels of the display.
fn png(taken: gtk::cairo::Surface, part: ShotRect) -> Result<Vec<u8>, String> {
    let nothing = || "The page returned no picture".to_owned();
    let scale = taken.device_scale();
    let mut taken = gtk::cairo::ImageSurface::try_from(taken).map_err(|_| nothing())?;
    let size = (taken.width(), taken.height());
    let row_bytes = usize::try_from(taken.stride()).map_err(|_| nothing())?;
    let data = taken.data().map_err(|_| nothing())?;
    // Cairo's ARGB32: blue first in memory, colours multiplied by their alpha.
    let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, None);
    let image =
        skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(&data), row_bytes)
            .ok_or_else(nothing)?;
    super::part_as_png(&image, part, scale)
}
