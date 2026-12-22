//! The macOS Dock icon while no window is open (`tauri::RunEvent::Reopen`): winit's application
//! delegate has no answer to it, so the one method is added to it here.

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{class, msg_send, sel};

extern "C-unwind" fn should_handle_reopen(
    _delegate: *mut AnyObject,
    _command: Sel,
    _app: *mut AnyObject,
    has_visible_windows: Bool,
) -> Bool {
    if !has_visible_windows.as_bool() {
        // Outside AppKit's own call: building a window runs its event handling again.
        slint::Timer::single_shot(std::time::Duration::ZERO, || {
            if let Err(error) = crate::shell::windows::show_main_window() {
                eprintln!("Could not open a window: {error}");
            }
        });
    }
    has_visible_windows
}

/// Answers `applicationShouldHandleReopen:hasVisibleWindows:`. Call once the event loop runs, on
/// the main thread: winit sets its delegate when the loop is made. Returns whether it is in place.
pub fn install() -> bool {
    // SAFETY: `sharedApplication` and `delegate` are plain getters called on the main thread;
    // the delegate winit set lives as long as the application.
    let delegate: *mut AnyObject = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        msg_send![app, delegate]
    };
    // SAFETY: a non-null delegate is a live object; only its class is read.
    let Some(delegate) = (unsafe { delegate.as_ref() }) else {
        return false;
    };
    // SAFETY: the function has the signature the type string names (BOOL self _cmd id BOOL) for
    // this selector, as `NSApplicationDelegate` declares it, and `class_addMethod` leaves a
    // class that already has the method unchanged.
    unsafe {
        class_addMethod(
            std::ptr::from_ref(delegate.class()).cast_mut(),
            sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            std::mem::transmute::<
                extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool,
                objc2::runtime::Imp,
            >(should_handle_reopen),
            if cfg!(target_arch = "aarch64") {
                c"B@:@B".as_ptr()
            } else {
                c"c@:@c".as_ptr()
            },
        )
    }
    .as_bool()
}
