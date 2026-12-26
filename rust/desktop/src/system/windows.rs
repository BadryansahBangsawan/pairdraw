//! Windows.

use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use slint::winit_030::winit;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{BOOL, HSTRING, w};

/// Opens a web address in the person's browser. Not through `cmd /C start`, where an `&` in the address ends it and
/// starts what follows as a command.
pub fn open_address(address: &str) {
    // SAFETY: the texts outlive the call.
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(address),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
}

/// Where the pointer is over the window, in its pixels, also while another app drags files over it.
pub fn pointer(window: &winit::window::Window) -> Option<(f64, f64)> {
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let mut at = POINT::default();
    // SAFETY: the window lives while it is borrowed, and the point is this function's.
    unsafe {
        GetCursorPos(&mut at).ok()?;
        ScreenToClient(HWND(handle.hwnd.get() as _), &mut at)
            .as_bool()
            .then_some((f64::from(at.x), f64::from(at.y)))
    }
}

/// Whether the person turned "Animation effects" off in the system's settings.
pub fn wants_less_motion() -> bool {
    let mut animated = BOOL(1);
    // SAFETY: the setting is one BOOL, which it is given.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animated).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && !animated.as_bool()
}
