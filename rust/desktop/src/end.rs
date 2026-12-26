//! How the app's process ends.

use std::io::Write as _;

/// Ends the process at once, without the C++ destructors `exit` runs first. Home's reader and the
/// image tools work on threads of their own that still use Skia's globals, and one that meets
/// them destroyed crashes the app on its way out. Files are written whole before the event loop
/// ends, so nothing waits for those destructors.
pub fn end_process(status: i32) -> ! {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    // SAFETY: `_exit` takes any status, does not return and touches no memory of the process.
    unsafe { libc::_exit(status) }
}
