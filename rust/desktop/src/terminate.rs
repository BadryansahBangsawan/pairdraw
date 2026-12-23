//! macOS ending the app from outside: Quit in the Dock menu, logging out, shutting down. winit's
//! application delegate lets it end at once, so the one method is added to it here and the unsaved
//! documents are asked for first.

use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::sel;

/// `NSTerminateCancel` and `NSTerminateNow` (`NSApplicationTerminateReply`).
const CANCEL: usize = 0;
const NOW: usize = 1;

extern "C-unwind" fn should_terminate(
    _delegate: *mut AnyObject,
    _command: Sel,
    _app: *mut AnyObject,
) -> usize {
    if !crate::shell::windows::may_terminate() {
        return CANCEL;
    }
    // The event loop does not come back from here.
    crate::shell::stop_mcp_server();
    NOW
}

/// Answers `applicationShouldTerminate:`. Call once the event loop runs. Returns whether it is in
/// place.
pub fn install() -> bool {
    // SAFETY: the function has the signature the type string names (NSUInteger self _cmd id) for
    // this selector, as `NSApplicationDelegate` declares it.
    unsafe {
        crate::reopen::add_delegate_method(
            sel!(applicationShouldTerminate:),
            std::mem::transmute::<
                extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
                Imp,
            >(should_terminate),
            c"Q@:@",
        )
    }
}
