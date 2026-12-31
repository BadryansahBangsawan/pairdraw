//! How the app's process ends.

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The threads of [`spawn_drawing`] that still run.
static DRAWING: AtomicUsize = AtomicUsize::new(0);
static ENDING: AtomicBool = AtomicBool::new(false);

/// Ends the process at once, without the C++ destructors `exit` runs first. Home's reader and the
/// image tools work on threads of their own that still use Skia's globals, and one that meets
/// them destroyed crashes the app on its way out. A document's file that is still being written is
/// waited for, and nothing else needs those destructors.
pub fn end_process(status: i32) -> ! {
    crate::saving::wait_for_writes();
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    // SAFETY: `_exit` takes any status, does not return and touches no memory of the process.
    unsafe { libc::_exit(status) }
}

/// Starts a thread that draws beside the window, so that a test program can wait for it before it leaves. It has as much
/// stack as the window: what a tab can open, it can read.
pub(crate) fn spawn_drawing(run: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    spawn_with_stack(crate::stack::BYTES, run)
}

/// [`spawn_drawing`] with `stack` bytes to go deep in.
pub(crate) fn spawn_with_stack(
    stack: usize,
    run: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            DRAWING.fetch_sub(1, Ordering::SeqCst);
        }
    }
    thread_local! {
        static DONE: Done = const { Done };
    }
    DRAWING.fetch_add(1, Ordering::SeqCst);
    let started = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(move || {
            // Asked for first, so it goes last: after the fonts this thread keeps for itself.
            DONE.with(|_| ());
            run();
        });
    if started.is_err() {
        DRAWING.fetch_sub(1, Ordering::SeqCst);
    }
    started.map(|_| ())
}

/// Whether the program is leaving, so a drawing thread takes no further file.
pub(crate) fn ending() -> bool {
    ENDING.load(Ordering::SeqCst)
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

/// The same on macOS, where nothing that runs at the end learns the status `exit` was given, so ending the process there
/// could turn a failed test into a passed one. The program waits for the threads that draw instead.
#[cfg(target_os = "macos")]
pub(crate) fn exit_as_the_app() {
    extern "C" fn wait() {
        ENDING.store(true, Ordering::SeqCst);
        while DRAWING.load(Ordering::SeqCst) > 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    struct AtTheEnd;
    impl Drop for AtTheEnd {
        fn drop(&mut self) {
            // SAFETY: the function lives as long as the program. Asked for as the test's thread ends, it is the last one
            // asked for, and `exit` runs that one first.
            unsafe { libc::atexit(wait) };
        }
    }
    thread_local! {
        static AT_THE_END: AtTheEnd = const { AtTheEnd };
    }
    AT_THE_END.with(|_| ());
}

#[cfg(all(
    test,
    any(
        windows,
        target_os = "macos",
        all(target_os = "linux", target_env = "gnu")
    )
))]
mod tests {
    const CHILD: &str = "PAIRDRAW_TEST_END";

    /// The child of the test below: a test that passes or fails after it asked for the early end.
    #[test]
    fn child() {
        let Ok(way) = std::env::var(CHILD) else {
            return;
        };
        super::exit_as_the_app();
        #[cfg(target_os = "macos")]
        super::spawn_drawing(|| {
            use std::io::Write as _;
            std::thread::sleep(std::time::Duration::from_millis(300));
            // Not `eprintln`, which the test keeps for itself.
            let _ = std::io::stderr().write_all(b"drawn");
        })
        .expect("thread");
        assert_eq!(way, "pass");
    }

    #[test]
    fn a_failed_test_still_fails_its_program() {
        let status = |way: &str| {
            let run = std::process::Command::new(std::env::current_exe().expect("program"))
                .args(["--exact", "end::tests::child"])
                .env(CHILD, way)
                .output()
                .expect("run");
            #[cfg(target_os = "macos")]
            assert!(
                String::from_utf8_lossy(&run.stderr).contains("drawn"),
                "it waits for the thread that draws"
            );
            run.status.code()
        };
        assert_eq!(status("pass"), Some(0));
        assert_eq!(status("fail"), Some(101));
    }
}
