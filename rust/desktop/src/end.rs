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

/// The same on Windows. There a program that says itself how it ends (`std::process::exit`, as after a failed test) goes
/// straight to `ExitProcess`, which stops the threads and runs no destructor. Only a `main` that returns meets them, and
/// a test program's returns when every test has passed.
#[cfg(windows)]
pub(crate) fn exit_as_the_app() {
    extern "C" fn end() {
        end_process(0)
    }
    struct AtTheEnd;
    impl Drop for AtTheEnd {
        fn drop(&mut self) {
            // SAFETY: the function lives as long as the program. Asked for as the test's thread ends, it is the last one
            // asked for, and `exit` runs that one first.
            unsafe { libc::atexit(end) };
        }
    }
    thread_local! {
        static AT_THE_END: AtTheEnd = const { AtTheEnd };
    }
    AT_THE_END.with(|_| ());
}

#[cfg(all(test, any(windows, all(target_os = "linux", target_env = "gnu"))))]
mod tests {
    const CHILD: &str = "PAIRDRAW_TEST_END";

    /// The child of the test below: a test that passes or fails after it asked for the early end.
    #[test]
    fn child() {
        let Ok(way) = std::env::var(CHILD) else {
            return;
        };
        super::exit_as_the_app();
        assert_eq!(way, "pass");
    }

    #[test]
    fn a_failed_test_still_fails_its_program() {
        let status = |way: &str| {
            std::process::Command::new(std::env::current_exe().expect("program"))
                .args(["--exact", "end::tests::child"])
                .env(CHILD, way)
                .output()
                .expect("run")
                .status
                .code()
        };
        assert_eq!(status("pass"), Some(0));
        assert_eq!(status("fail"), Some(101));
    }
}
