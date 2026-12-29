//! Check for Updates… and the card that installs a newer version, with a server and an app that
//! only this test has. Slint keeps to the thread it started in, so one test runs every part.
//!
//! `UPDATE_SHOTS=<folder>` keeps pictures of the card, light and dark.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use app_update::{Progress, Release, UpdateError};
use pairdraw_desktop::shell::update::{self, Versions};
use pairdraw_desktop::shell::windows::{self, EditorWindow};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{StatesUi, allow_headless_windows, headless_exited, open_headless_session};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

/// A gate the test opens, so that nothing depends on how fast a thread is.
#[derive(Default)]
struct Gate(Mutex<bool>, Condvar);

impl Gate {
    fn open(&self) {
        *self.0.lock().expect("a gate") = true;
        self.1.notify_all();
    }
    fn pass(&self) {
        let mut open = self.0.lock().expect("a gate");
        while !*open {
            open = self.1.wait(open).expect("a gate");
        }
    }
}

struct Fake {
    answer: Mutex<Result<Option<Release>, UpdateError>>,
    installs: bool,
    /// Holds the check, when something happens during it.
    hold_check: AtomicBool,
    check: Gate,
    /// Holds the download half way.
    half: Gate,
    refuse_install: AtomicBool,
    /// Holds the installation, when a picture of it is wanted.
    hold_install: AtomicBool,
    install: Gate,
    checks: AtomicUsize,
    installed: AtomicUsize,
    stopped: AtomicUsize,
    opened_again: AtomicUsize,
    left: AtomicUsize,
}

impl Fake {
    fn new(answer: Result<Option<Release>, UpdateError>) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(answer),
            installs: true,
            hold_check: AtomicBool::new(false),
            check: Gate::default(),
            half: Gate::default(),
            refuse_install: AtomicBool::new(false),
            hold_install: AtomicBool::new(false),
            install: Gate::default(),
            checks: AtomicUsize::new(0),
            installed: AtomicUsize::new(0),
            stopped: AtomicUsize::new(0),
            opened_again: AtomicUsize::new(0),
            left: AtomicUsize::new(0),
        })
    }
}

impl Versions for Fake {
    fn newer(&self) -> Result<Option<Release>, UpdateError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        if self.hold_check.load(Ordering::SeqCst) {
            self.check.pass();
        }
        self.answer.lock().expect("an answer").clone()
    }
    fn installs(&self) -> bool {
        self.installs
    }
    fn download(
        &self,
        _release: &Release,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Vec<u8>, UpdateError> {
        let at = |downloaded| Progress {
            downloaded,
            total: Some(20 * 1024 * 1024),
        };
        progress(at(10 * 1024 * 1024));
        self.half.pass();
        if progress(at(20 * 1024 * 1024)) {
            return Ok(vec![1]);
        }
        self.stopped.fetch_add(1, Ordering::SeqCst);
        Err(UpdateError::Cancelled)
    }
    fn install(&self, _package: &[u8]) -> Result<(), UpdateError> {
        if self.hold_install.load(Ordering::SeqCst) {
            self.install.pass();
        }
        if self.refuse_install.load(Ordering::SeqCst) {
            return Err(UpdateError::Install("the disk is full".to_owned()));
        }
        self.installed.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn open_again(&self) -> std::io::Result<()> {
        self.opened_again.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn leave(&self) -> std::io::Result<()> {
        self.left.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn newer() -> Result<Option<Release>, UpdateError> {
    Ok(Some(Release {
        version: "9.8.7".to_owned(),
        notes: String::new(),
        url: String::new(),
        signature: String::new(),
    }))
}

fn start(versions: &Arc<Fake>) -> EditorWindow {
    start_in(AppTheme::Dark, versions)
}

fn start_in(theme: AppTheme, versions: &Arc<Fake>) -> EditorWindow {
    open_headless_session(None, 1280.0, 800.0, theme, LocalStorage::memory()).expect("open");
    allow_headless_windows(true);
    update::reset(Some(Arc::clone(versions) as Arc<dyn Versions>));
    windows::get("main").expect("main")
}

/// Takes in the threads' answers until `done`.
fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
        update::deliver();
        std::thread::yield_now();
    }
}

fn title(window: &EditorWindow) -> String {
    window.window.global::<StatesUi>().get_update_title().into()
}

fn detail(window: &EditorWindow) -> String {
    window
        .window
        .global::<StatesUi>()
        .get_update_detail()
        .into()
}

fn main_button(window: &EditorWindow) -> String {
    window.window.global::<StatesUi>().get_update_main().into()
}

fn progress(window: &EditorWindow) -> f32 {
    window.window.global::<StatesUi>().get_update_progress()
}

fn press_main(window: &EditorWindow) {
    window.window.global::<StatesUi>().invoke_update_act();
}

fn toasts(window: &EditorWindow) -> Vec<String> {
    let toasts = window.window.get_toasts();
    toasts.iter().map(|toast| toast.message.into()).collect()
}

fn ask(window: &EditorWindow) {
    let mut shell = window.shell.borrow_mut();
    assert!(shell.can_run("check-updates"));
    assert!(shell.dispatch("check-updates"));
}

fn the_menu_says_what_the_check_found() {
    let versions = Fake::new(Ok(None));
    let main = start(&versions);
    ask(&main);
    assert_eq!(toasts(&main), ["Checking for updates…"]);
    until("an answer", || toasts(&main) == ["Pairdraw is up to date"]);
    assert_eq!(title(&main), "");

    *versions.answer.lock().expect("an answer") = Err(UpdateError::Network("no way out".into()));
    ask(&main);
    let failed = "Could not check for updates: no way out";
    until("a failure", || {
        toasts(&main).iter().any(|toast| toast == failed)
    });

    // A build without a feed makes no request.
    update::reset(None);
    ask(&main);
    let last = toasts(&main).pop().expect("a toast");
    assert_eq!(last, "Updates aren’t set up for this build of Pairdraw.");
    assert_eq!(versions.checks.load(Ordering::SeqCst), 2);
}

fn an_update_downloads_installs_and_restarts_once_the_documents_agree() {
    let versions = Fake::new(newer());
    let main = start(&versions);
    ask(&main);
    until("the offer", || !title(&main).is_empty());
    assert_eq!(title(&main), "Pairdraw 9.8.7 is available");
    assert_eq!(main_button(&main), "Install Update");
    assert!(toasts(&main).is_empty(), "{:?}", toasts(&main));

    // Another window has the same card.
    let label = windows::open_window().expect("a window");
    let second = windows::get(&label).expect("the second window");
    assert_eq!(title(&second), title(&main));

    press_main(&main);
    until("half of it", || progress(&main) == 0.5);
    assert_eq!(detail(&second), "50% · 10.0 MB of 20.0 MB");
    assert_eq!(main_button(&second), "Cancel");
    assert!(!main.window.global::<StatesUi>().get_update_closable());
    versions.half.open();
    until("installed", || title(&main) == "Pairdraw 9.8.7 is ready");
    assert_eq!(versions.installed.load(Ordering::SeqCst), 1);
    assert_eq!(progress(&main), -2.0);

    // Put away, it is still installed: asking again shows it without another request.
    main.window.global::<StatesUi>().invoke_update_later();
    assert_eq!(title(&main), "");
    ask(&main);
    assert_eq!(title(&main), "Pairdraw 9.8.7 is ready");
    assert_eq!(versions.checks.load(Ordering::SeqCst), 1);

    // An unsaved design is asked for, and Cancel keeps the app and drops the restart.
    assert!(main.shell.borrow_mut().dispatch("new"));
    let app = main.workspace.borrow().active_app().expect("a document");
    app.borrow_mut()
        .add_rectangle(0.0, 0.0, 10.0, 10.0)
        .expect("a rectangle");
    windows::focused("main");
    press_main(&main);
    assert!(main.window.get_unsaved_open());
    assert!(update::restarts());
    main.shell.borrow_mut().unsaved_answer(2);
    assert!(!headless_exited() && !update::restarts());
    assert_eq!(versions.opened_again.load(Ordering::SeqCst), 0);

    press_main(&main);
    main.shell.borrow_mut().unsaved_answer(1);
    assert!(headless_exited());
    assert_eq!(versions.opened_again.load(Ordering::SeqCst), 1);
}

fn a_plain_quit_does_not_open_the_app_again() {
    let versions = Fake::new(newer());
    let main = start(&versions);
    main.shell.borrow_mut().dispatch("quit");
    assert!(headless_exited());
    assert_eq!(versions.opened_again.load(Ordering::SeqCst), 0);
    assert_eq!(versions.left.load(Ordering::SeqCst), 0);
}

fn a_plain_quit_finishes_an_update_that_is_ready() {
    let versions = Fake::new(newer());
    versions.half.open();
    let main = start(&versions);
    ask(&main);
    until("the offer", || !title(&main).is_empty());
    press_main(&main);
    until("installed", || title(&main) == "Pairdraw 9.8.7 is ready");
    main.shell.borrow_mut().dispatch("quit");
    assert!(headless_exited());
    assert_eq!(versions.left.load(Ordering::SeqCst), 1);
    assert_eq!(versions.opened_again.load(Ordering::SeqCst), 0);
}

fn a_cancelled_download_is_offered_again_and_a_failed_one_can_be_repeated() {
    let versions = Fake::new(newer());
    let main = start(&versions);
    ask(&main);
    until("the offer", || !title(&main).is_empty());
    press_main(&main);
    until("half of it", || progress(&main) == 0.5);
    press_main(&main);
    assert_eq!(main_button(&main), "Install Update");
    versions.half.open();
    until("the end of the thread", || {
        versions.stopped.load(Ordering::SeqCst) == 1
    });
    update::deliver();
    assert_eq!(main_button(&main), "Install Update");
    assert_eq!(versions.installed.load(Ordering::SeqCst), 0);

    versions.refuse_install.store(true, Ordering::SeqCst);
    press_main(&main);
    until("a failure", || main_button(&main) == "Try Again");
    assert!(main.window.global::<StatesUi>().get_update_failed());
    assert_eq!(
        detail(&main),
        "Could not install the update: the disk is full"
    );
    versions.refuse_install.store(false, Ordering::SeqCst);
    press_main(&main);
    until("installed", || title(&main) == "Pairdraw 9.8.7 is ready");
    assert!(!main.window.global::<StatesUi>().get_update_failed());
}

fn installing_during_a_check_ends_the_check() {
    let versions = Fake::new(newer());
    let main = start(&versions);
    ask(&main);
    until("the offer", || !title(&main).is_empty());
    versions.hold_check.store(true, Ordering::SeqCst);
    ask(&main);
    assert_eq!(toasts(&main), ["Checking for updates…"]);
    press_main(&main);
    until("half of it", || progress(&main) == 0.5);
    assert!(toasts(&main).is_empty(), "{:?}", toasts(&main));
    versions.hold_check.store(false, Ordering::SeqCst);
    versions.check.open();
    versions.refuse_install.store(true, Ordering::SeqCst);
    versions.half.open();
    until("a failure", || main_button(&main) == "Try Again");
    let checks = versions.checks.load(Ordering::SeqCst);
    ask(&main);
    until("another check", || {
        versions.checks.load(Ordering::SeqCst) == checks + 1
    });
    until("the offer", || main_button(&main) == "Install Update");
    assert!(toasts(&main).is_empty(), "{:?}", toasts(&main));
}

#[cfg(target_os = "macos")]
fn the_application_menu_gets_the_entry_once() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    let titles = |menu: &AnyObject| -> Vec<String> {
        // SAFETY: plain getters of NSMenu and NSMenuItem on an object that lives here.
        unsafe {
            let count: isize = msg_send![menu, numberOfItems];
            (0..count)
                .map(|at| {
                    let item: *mut AnyObject = msg_send![menu, itemAtIndex: at];
                    let title: *mut NSString = msg_send![item, title];
                    title.as_ref().map(ToString::to_string).unwrap_or_default()
                })
                .collect()
        }
    };
    // SAFETY: `new` gives an owned NSMenu; it is never released, which a test may do.
    let menu = unsafe {
        let menu: *mut AnyObject = msg_send![class!(NSMenu), new];
        for title in ["About Pairdraw", "Settings…"] {
            let title = NSString::from_str(title);
            let item: *mut AnyObject = msg_send![class!(NSMenuItem), new];
            let _: () = msg_send![item, setTitle: &*title];
            let _: () = msg_send![menu, addItem: item];
        }
        menu.as_ref().expect("a menu")
    };
    pairdraw_desktop::update_menu::put_entry(menu, "Check for Updates…");
    pairdraw_desktop::update_menu::put_entry(menu, "Nach Updates suchen …");
    assert_eq!(
        titles(menu),
        ["About Pairdraw", "Nach Updates suchen …", "Settings…"]
    );
}

/// The five faces of the card, for a person to look at.
fn pictures(folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    for (theme, name) in [(AppTheme::Dark, "dark"), (AppTheme::Light, "light")] {
        let shot = |face: &str| {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
            let png = pairdraw_desktop::snapshot_headless_with_overlays(2.0).expect("a picture");
            std::fs::write(folder.join(format!("update-{face}-{name}.png")), png).expect("write");
        };
        let versions = Fake::new(newer());
        let main = start_in(theme, &versions);
        assert!(main.shell.borrow_mut().dispatch("new"));
        ask(&main);
        until("the offer", || !title(&main).is_empty());
        shot("1-offered");
        press_main(&main);
        until("half of it", || progress(&main) == 0.5);
        shot("2-downloading");
        versions.refuse_install.store(true, Ordering::SeqCst);
        versions.hold_install.store(true, Ordering::SeqCst);
        versions.half.open();
        until("installing", || progress(&main) == -1.0);
        shot("3-installing");
        versions.install.open();
        until("a failure", || main_button(&main) == "Try Again");
        shot("4-failed");
        versions.refuse_install.store(false, Ordering::SeqCst);
        press_main(&main);
        until("installed", || title(&main) == "Pairdraw 9.8.7 is ready");
        shot("5-ready");
    }
}

#[test]
fn updates() {
    let parts: &[fn()] = &[
        the_menu_says_what_the_check_found,
        an_update_downloads_installs_and_restarts_once_the_documents_agree,
        a_plain_quit_does_not_open_the_app_again,
        a_plain_quit_finishes_an_update_that_is_ready,
        a_cancelled_download_is_offered_again_and_a_failed_one_can_be_repeated,
        installing_during_a_check_ends_the_check,
    ];
    for part in parts {
        part();
    }
    #[cfg(target_os = "macos")]
    the_application_menu_gets_the_entry_once();
    if let Some(folder) = std::env::var_os("UPDATE_SHOTS") {
        pictures(Path::new(&folder));
    }
}
