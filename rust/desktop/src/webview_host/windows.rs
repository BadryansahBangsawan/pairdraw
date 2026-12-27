//! WebView2 in a window of the system's own. Its events come through the thread's one queue, which winit empties too.

use std::cell::Cell;
use std::time::{Duration, Instant};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use serde_json::{Value, json};
use skia_safe::{Data, Image};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    IDC_ARROW, IsWindowVisible, LoadCursorW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE,
    SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, PCWSTR, w};
use wry::{WebView, WebViewBuilder, WebViewExtWindows as _};

use super::Shot;
use crate::browser::ShotArea;

const CLASS: PCWSTR = w!("PairdrawWebview");

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CLOSE {
        // The close button hides it; its owner sees that and lets the page go.
        // SAFETY: the system gives this window's own handle.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        return LRESULT(0);
    }
    // SAFETY: the message is passed on as it came.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Runs the waiting messages of the thread's windows and comes back.
pub fn pump() {
    // A page that never rests must not hold the app.
    let until = Instant::now() + Duration::from_millis(20);
    let mut message = MSG::default();
    // SAFETY: plain calls on the thread's own queue.
    unsafe {
        while Instant::now() < until && PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool()
        {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub struct Host {
    window: HWND,
    shown: bool,
}

impl HasWindowHandle for Host {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let window =
            std::num::NonZeroIsize::new(self.window.0 as isize).ok_or(HandleError::Unavailable)?;
        // SAFETY: the window lives as long as `self`.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(window)))
        })
    }
}

fn register() -> Result<(), String> {
    thread_local! {
        static DONE: Cell<bool> = const { Cell::new(false) };
    }
    if DONE.replace(true) {
        return Ok(());
    }
    // SAFETY: the class names a function of this program and lives as long as it.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: GetModuleHandleW(None)
                .map_err(|error| error.to_string())?
                .into(),
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(|error| error.to_string())?,
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        RegisterClassW(&class);
    }
    Ok(())
}

impl Host {
    /// A window with a title bar that the person sees.
    pub fn window(title: &str, width: f64, height: f64) -> Result<Self, String> {
        Self::new(title, width, height, true)
    }

    /// One that never shows, whose page is laid out all the same.
    pub fn hidden(width: f64, height: f64) -> Result<Self, String> {
        Self::new("", width, height, false)
    }

    fn new(title: &str, width: f64, height: f64, shown: bool) -> Result<Self, String> {
        register()?;
        // SAFETY: the class is registered above; a missing one is reported as an error.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                &HSTRING::from(title),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                GetModuleHandleW(None).ok().map(Into::into),
                None,
            )
        }
        .map_err(|error| error.to_string())?;
        let host = Self { window, shown };
        host.resize(width, height);
        Ok(host)
    }

    pub fn build(&self, builder: WebViewBuilder<'_>) -> Result<WebView, String> {
        let webview = builder.build(self).map_err(|error| error.to_string())?;
        if self.shown {
            self.show();
        }
        Ok(webview)
    }

    pub fn is_open(&self) -> bool {
        // SAFETY: the window lives as long as `self`.
        unsafe { IsWindowVisible(self.window) }.as_bool()
    }

    pub fn show(&self) {
        // SAFETY: as above.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOW);
            let _ = SetForegroundWindow(self.window);
        }
    }

    /// Pixels of the display to a point of the page.
    fn scale(&self) -> f64 {
        // SAFETY: as above.
        f64::from(unsafe { GetDpiForWindow(self.window) }.max(96)) / 96.0
    }

    pub fn size(&self) -> (f64, f64) {
        let mut inside = RECT::default();
        // SAFETY: as above.
        let _ = unsafe { GetClientRect(self.window, &mut inside) };
        let scale = self.scale();
        (
            f64::from(inside.right) / scale,
            f64::from(inside.bottom) / scale,
        )
    }

    /// The size is the page's; the frame comes around it.
    pub fn resize(&self, width: f64, height: f64) {
        let scale = self.scale();
        let mut outside = RECT {
            left: 0,
            top: 0,
            right: (width * scale).round() as i32,
            bottom: (height * scale).round() as i32,
        };
        // SAFETY: as above.
        unsafe {
            let _ = AdjustWindowRectExForDpi(
                &mut outside,
                WS_OVERLAPPEDWINDOW,
                false,
                WINDOW_EX_STYLE::default(),
                GetDpiForWindow(self.window),
            );
            let _ = SetWindowPos(
                self.window,
                None,
                0,
                0,
                outside.right - outside.left,
                outside.bottom - outside.top,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// wry keeps the page as large as its window.
    pub fn fit(&self, _webview: &WebView) {}
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: the page is gone, and nothing asks for the window afterwards.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Asks for a picture of the page.
pub fn snapshot(webview: &WebView, area: ShotArea) -> Result<Shot, String> {
    let (tx, shot) = Shot::new();
    let page = webview.webview();
    match area {
        ShotArea::Rect(part) => {
            let mut inside = RECT::default();
            // SAFETY: the controller and the stream are counted, and both live in the handler until it ran.
            unsafe {
                webview
                    .controller()
                    .Bounds(&mut inside)
                    .map_err(|error| error.to_string())?;
                let scale = f64::from(GetDpiForWindow(webview.hwnd()).max(96)) / 96.0;
                let stream = SHCreateMemStream(None).ok_or("no memory for the picture")?;
                let filled = stream.clone();
                page.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &CapturePreviewCompletedHandler::create(Box::new(move |done| {
                        let png = done
                            .and_then(|()| read(&filled))
                            .map_err(|error| error.to_string())
                            .and_then(|png| {
                                Image::from_encoded(Data::new_copy(&png))
                                    .ok_or_else(|| "The page returned no picture".to_owned())
                            })
                            .and_then(|image| {
                                // The picture has the page's pixels, whatever the display's are.
                                let points = f64::from(inside.right - inside.left) / scale;
                                let dense = f64::from(image.width()) / points.max(1.0);
                                super::part_as_png(&image, part, (dense, dense))
                            });
                        let _ = tx.send(png);
                        Ok(())
                    })),
                )
                .map_err(|error| error.to_string())?;
            }
        }
        ShotArea::Page(page_size) => {
            let request = json!({
                "format": "png",
                "captureBeyondViewport": true,
                "clip": {
                    "x": 0,
                    "y": 0,
                    "width": page_size.width,
                    "height": page_size.height,
                    "scale": 1
                }
            });
            // SAFETY: as above.
            unsafe {
                page.CallDevToolsProtocolMethod(
                    w!("Page.captureScreenshot"),
                    &HSTRING::from(request.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                        move |done, answer| {
                            let png = done
                                .map_err(|error| error.to_string())
                                .and_then(|()| picture_in(&answer));
                            let _ = tx.send(png);
                            Ok(())
                        },
                    )),
                )
                .map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(shot)
}

/// The picture in what `Page.captureScreenshot` answers.
fn picture_in(answer: &str) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let answer: Value = serde_json::from_str(answer).map_err(|error| error.to_string())?;
    let data = answer
        .get("data")
        .and_then(Value::as_str)
        .ok_or("The page returned no picture")?;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|error| error.to_string())
}

fn read(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    // SAFETY: the buffer is as long as it says, and the stream is this function's while it reads.
    unsafe {
        let mut about = STATSTG::default();
        stream.Stat(&mut about, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0_u8; about.cbSize as usize];
        let mut got = 0_u32;
        stream
            .Read(
                bytes.as_mut_ptr().cast(),
                bytes.len() as u32,
                Some(&mut got),
            )
            .ok()?;
        bytes.truncate(got as usize);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_read_from_the_answer() {
        assert_eq!(picture_in(r#"{"data":"UE5H"}"#), Ok(b"PNG".to_vec()));
        assert!(picture_in("{}").is_err());
        assert!(picture_in("").is_err());
    }
}
