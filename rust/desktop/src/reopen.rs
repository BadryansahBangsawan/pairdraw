//! The macOS Dock icon while no window is open (`tauri::RunEvent::Reopen`): winit's application
//! delegate has no answer to it, so the one method is added to it here. And the windows macOS itself would open again,
//! which it leaves to the app.

use std::ffi::CStr;

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyObject, Bool, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

/// Leaves the windows of the last run to the app, which opens its documents again itself (`shell/session.rs`). macOS
/// asks otherwise, after a few crashes, whether to open them again, and neither the app nor its MCP server answers until
/// the person did. The setting is the app's own (`defaults read <identifier>`); call it before `NSApplication` starts.
pub fn leave_windows_to_the_app() {
    let key = NSString::from_str("ApplePersistenceIgnoreState");
    // SAFETY: plain calls of `NSUserDefaults`, which is safe to use from any thread, with a live string.
    unsafe {
        let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let set: Bool = msg_send![defaults, boolForKey: &*key];
        if !set.as_bool() {
            let _: () = msg_send![defaults, setBool: Bool::YES, forKey: &*key];
        }
    }
}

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

/// Adds a method to winit's application delegate. Call on the main thread once a window exists:
/// winit sets its delegate when the loop is made. Returns whether it is in place.
///
/// # Safety
///
/// `method` has the signature `types` spells out, which is the one `NSApplicationDelegate`
/// declares for `selector`.
pub(crate) unsafe fn add_delegate_method(selector: Sel, method: Imp, types: &CStr) -> bool {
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
    // SAFETY: the caller vouches for the signature, and `class_addMethod` leaves a class that
    // already has the method unchanged.
    unsafe {
        class_addMethod(
            std::ptr::from_ref(delegate.class()).cast_mut(),
            selector,
            method,
            types.as_ptr(),
        )
    }
    .as_bool()
}

/// Answers `applicationShouldHandleReopen:hasVisibleWindows:`. Call once the event loop runs.
/// Returns whether it is in place.
pub fn install() -> bool {
    // SAFETY: the function has the signature the type string names (BOOL self _cmd id BOOL) for
    // this selector, as `NSApplicationDelegate` declares it.
    unsafe {
        add_delegate_method(
            sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            std::mem::transmute::<
                extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool,
                Imp,
            >(should_handle_reopen),
            if cfg!(target_arch = "aarch64") {
                c"B@:@B"
            } else {
                c"c@:@c"
            },
        )
    }
}
