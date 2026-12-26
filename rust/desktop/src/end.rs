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

/// A test has no end of its own to call [`end_process`] from: its program leaves through `exit`, with the same threads
/// still at work. This makes `exit` end the process there with the status it was given, before any C++ destructor.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn exit_as_the_app() {
    unsafe extern "C" {
        fn on_exit(
            run: extern "C" fn(libc::c_int, *mut libc::c_void),
            with: *mut libc::c_void,
        ) -> libc::c_int;
    }
    extern "C" fn end(status: libc::c_int, _: *mut libc::c_void) {
        end_process(status)
    }
    struct AtTheEnd;
    impl Drop for AtTheEnd {
        fn drop(&mut self) {
            // SAFETY: the function lives as long as the program. Asked for as the test's thread ends, it is the last one
            // asked for, and `exit` runs that one first.
            unsafe { on_exit(end, std::ptr::null_mut()) };
        }
    }
    thread_local! {
        static AT_THE_END: AtTheEnd = const { AtTheEnd };
    }
    AT_THE_END.with(|_| ());
}
