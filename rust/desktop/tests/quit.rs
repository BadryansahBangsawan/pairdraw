//! The app quits while a thread of its own is about to lay out text, as Home's reader does.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use skia_safe::FontMgr;
use skia_safe::textlayout::{FontCollection, ParagraphBuilder, ParagraphStyle};

const ROLE: &str = "PAIRDRAW_QUIT_TEST_ROLE";
const TEST: &str = "quitting_before_a_text_is_laid_out_does_not_crash";

static SKIA_IS_GONE: AtomicBool = AtomicBool::new(false);

/// Stands for the system's own destructors, which run after Skia's and take their time: the crash
/// came while `CoreDisplay` closed the screen.
extern "C" fn slow_destructor() {
    SKIA_IS_GONE.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(500));
}

fn quit() -> ! {
    // Handlers run in reverse, so one registered before Skia's first use runs after its end.
    // SAFETY: the handler is a plain function that stores a flag and sleeps.
    assert_eq!(unsafe { libc::atexit(slow_destructor) }, 0);
    let (built, ready) = mpsc::channel();
    std::thread::spawn(move || {
        let mut fonts = FontCollection::new();
        fonts.set_default_font_manager(FontMgr::default(), None);
        let mut builder = ParagraphBuilder::new(&ParagraphStyle::new(), fonts);
        builder.add_text("Home");
        let mut paragraph = builder.build();
        built.send(()).expect("the main thread waits");
        while !SKIA_IS_GONE.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        paragraph.layout(200.0);
    });
    ready.recv().expect("the text is built");
    pairdraw_desktop::end::end_process(0)
}

#[test]
fn quitting_before_a_text_is_laid_out_does_not_crash() {
    if std::env::var_os(ROLE).is_some() {
        quit();
    }
    let status = Command::new(std::env::current_exe().expect("current test executable"))
        .args(["--exact", TEST, "--nocapture"])
        .env(ROLE, "quit")
        .status()
        .expect("run the quitting process");
    assert!(status.success(), "the app ended with {status}");
}
