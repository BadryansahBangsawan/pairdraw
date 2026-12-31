//! What an earlier Pairdraw kept comes along at the start, and the card that says so, over made-up
//! earlier data and a folder that only this test has. Slint keeps to the thread it started in, so
//! one test runs every part.
//!
//! `TAKEOVER_SHOTS=<folder>` keeps pictures of the card, light and dark, and in every language in
//! the narrowest window.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app_documents::session::SESSION_STORAGE_KEY;
use desktop_services::WriteRoots;
use desktop_services::drafts::DraftStore as _;
use pairdraw_desktop::services::RecoveryStoreHandle;
use pairdraw_desktop::shell::takeover::{self as card, Plan};
use pairdraw_desktop::shell::windows::{self, EditorWindow};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{Frame, Panels, StatesUi, allow_headless_windows, open_headless_session};
use serde_json::json;
use slint::{ComponentHandle as _, Model as _};
use takeover::{Beta, Bytes, Document, Earlier, From, Kind, Places, Problem, Settings, Take, What};
use ui_theme::theme::AppTheme;

/// Narrower than a window can be made (`min-width` in `ui/app.slint`).
const NARROWEST: f64 = 378.0;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("pairdraw-comes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    fn places(&self) -> Places {
        Places::new(WriteRoots {
            data: self.0.join("data"),
            ..WriteRoots::for_home(&self.0)
        })
    }

    fn plan(&self, web: Option<&Arc<Old>>) -> Plan {
        let places = self.places();
        let beta_folder = self.0.join("beta");
        let (roots, folder) = (places.roots.clone(), beta_folder.clone());
        Plan {
            places,
            web: web.map(|old| {
                let old = Arc::clone(old);
                Arc::new(move || Box::new(Shared(Arc::clone(&old))) as Box<dyn Earlier>) as _
            }),
            beta: Some(Arc::new(move || {
                Box::new(Beta {
                    roots: roots.clone(),
                    folder: folder.clone(),
                })
            })),
            beta_folder,
        }
    }

    fn beta(&self) {
        let mut place = self.places();
        place.folder = self.0.join("beta");
        for id in ["b1", "b2"] {
            let draft = desktop_services::drafts::DraftWriteInput {
                id: id.into(),
                name: id.into(),
                fig_bytes: design(),
            };
            place.drafts().write(draft).expect("a draft");
        }
        let menu = self.0.join("Menu.pen");
        std::fs::write(&menu, r#"{"version":"2.8","children":[]}"#).expect("a file");
        let session = json!({ "tabs": [{ "path": menu }], "activeIndex": 0 });
        let settings = json!({
            "pairdraw:theme": "light",
            "pairdraw:html-export": "{}",
            SESSION_STORAGE_KEY: session.to_string(),
        });
        std::fs::write(
            place.folder.join("local-storage.json"),
            settings.to_string(),
        )
        .expect("settings");
    }

    fn window(&self, theme: AppTheme) -> EditorWindow {
        self.window_of(theme, 1280.0, 800.0)
    }

    fn window_of(&self, theme: AppTheme, width: f64, height: f64) -> EditorWindow {
        let storage = LocalStorage::file(self.places().folder.join("local-storage.json"));
        open_headless_session(None, width, height, theme, storage).expect("open");
        allow_headless_windows(true);
        let main = windows::get("main").expect("main");
        let mut workspace = main.workspace.borrow_mut();
        workspace.recovery_store =
            RecoveryStoreHandle::with_dir(self.places().folder.join("recovery"));
        let drafts = Box::new(self.places().drafts());
        workspace.drafts = Some(std::rc::Rc::new(std::cell::RefCell::new(drafts)));
        drop(workspace);
        main
    }

    fn drafts(&self) -> usize {
        self.places().drafts().list().expect("drafts").len()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn design() -> Vec<u8> {
    b"fig-kiwi made up".to_vec()
}

/// What the web-based app kept.
#[derive(Default)]
struct Old {
    settings: Settings,
    documents: Vec<(Kind, &'static str)>,
    problems: Mutex<Vec<Problem>>,
    entries: Settings,
    /// The thread waits before the documents until the test lets it go.
    held: AtomicBool,
}

struct Shared(Arc<Old>);

impl Earlier for Shared {
    fn settings(&self) -> Result<Settings, Problem> {
        Ok(self.0.settings.clone())
    }

    fn documents(&self, take: Take<'_>, problems: &mut Vec<Problem>) {
        while self.0.held.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        for (kind, name) in &self.0.documents {
            let document = Document {
                kind: *kind,
                id: (*name).into(),
                name: (*name).into(),
                updated_at: "2026-03-04T05:06:07.008Z".into(),
                source: None,
                bytes: Bytes::Inline(design()),
                length: None,
            };
            take(document).expect("room");
        }
        problems.extend(self.0.problems.lock().expect("problems").iter().cloned());
    }

    fn entries(&self, _: &mut Vec<Problem>) -> Settings {
        self.0.entries.clone()
    }
}

fn old() -> Old {
    Old {
        settings: vec![
            ("pairdraw:theme".into(), "light".into()),
            ("pairdraw:html-export".into(), "{}".into()),
        ],
        documents: vec![
            (Kind::Draft, "Poster"),
            (Kind::Draft, "Flyer"),
            (Kind::CloudCopy, "Menu"),
            (Kind::Recovery, "Lost"),
        ],
        entries: vec![
            ("pairdraw:libraries/l/revisions/r".into(), "{}".into()),
            ("pairdraw:libraries/l/latest".into(), "{}".into()),
        ],
        ..Old::default()
    }
}

/// Takes in the thread's answers until `done`.
fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
        card::deliver();
        std::thread::yield_now();
    }
}

fn ui(window: &EditorWindow) -> StatesUi<'_> {
    window.window.global::<StatesUi>()
}

fn title(window: &EditorWindow) -> String {
    ui(window).get_takeover_title().into()
}

fn detail(window: &EditorWindow) -> String {
    ui(window).get_takeover_detail().into()
}

fn finished(scratch: &Scratch, from: From) -> bool {
    takeover::progress(&scratch.places(), from).finished
}

fn everything_comes_on_the_first_start() {
    let scratch = Scratch::new("first");
    let old = Arc::new(old());
    old.held.store(true, Ordering::SeqCst);
    let plan = scratch.plan(Some(&old));
    // The settings are there before the first window reads them.
    card::settings_at_start(&plan);
    let main = scratch.window(AppTheme::Dark);
    let storage = main.workspace.borrow().storage.clone();
    assert_eq!(storage.get("pairdraw:theme").as_deref(), Some("light"));
    card::start(Some(plan.clone()));
    assert_eq!(title(&main), "", "nobody waits for it");
    old.held.store(false, Ordering::SeqCst);
    until("the card", || !title(&main).is_empty());
    assert_eq!(title(&main), "Your work is here");
    assert_eq!(
        detail(&main),
        "2 drafts\n1 design that waited for its upload, now a draft\n1 recovery copy\n1 library\nSettings and recent files"
    );
    assert!(!ui(&main).get_takeover_failed());
    assert!(finished(&scratch, From::Web));
    assert_eq!(scratch.drafts(), 3);
    assert!(storage.get("pairdraw:libraries/l/latest").is_some());
    // The copy is in the list of what can be restored, with the ones of this app.
    assert!(main.shell.borrow().recovery_dialog_open());
    let copies = main.window.get_recovery_snapshots();
    let copies: Vec<String> = copies.iter().map(|copy| copy.name.into()).collect();
    assert_eq!(copies, ["Lost"]);
    main.shell.borrow_mut().recovery_close();

    ui(&main).invoke_takeover_act();
    assert_eq!(title(&main), "");
    assert_eq!(main.shell.borrow().home_entry_ids().len(), 3);

    // The next start has nothing to do and says nothing.
    card::settings_at_start(&plan);
    card::start(Some(plan));
    assert_eq!(title(&main), "");
    assert!(!main.shell.borrow().can_run("import-earlier"));
}

/// A left panel that was closed in the web app stays closed; one that was open stands open.
fn the_left_panel_stands_as_it_did() {
    for open in [false, true] {
        let scratch = Scratch::new("left-panel");
        let preferences = json!({ "workspace": { "layersOpen": open } }).to_string();
        let old = Arc::new(Old {
            settings: vec![("pairdraw:preferences:v1".into(), preferences)],
            ..Old::default()
        });
        let plan = scratch.plan(Some(&old));
        card::settings_at_start(&plan);
        let main = scratch.window(AppTheme::Dark);
        assert_eq!(main.window.global::<Panels>().get_open(), open);
        assert_eq!(main.window.global::<Frame>().get_left_open(), open);
    }
}

/// The same when the settings only come while the window is open, and at the start after that.
fn the_left_panel_stays_closed_when_the_settings_come_late() {
    let scratch = Scratch::new("left-panel-late");
    let preferences = json!({ "workspace": { "layersOpen": false } }).to_string();
    let old = Arc::new(Old {
        settings: vec![("pairdraw:preferences:v1".into(), preferences)],
        ..Old::default()
    });
    let main = scratch.window(AppTheme::Dark);
    card::start(Some(scratch.plan(Some(&old))));
    until("the end", || finished(&scratch, From::Web));
    assert!(!main.window.global::<Panels>().get_open());
    let next = scratch.window(AppTheme::Dark);
    assert!(!next.window.global::<Frame>().get_left_open());
}

fn nothing_earlier_says_nothing() {
    let scratch = Scratch::new("nothing");
    let plan = scratch.plan(Some(&Arc::new(Old::default())));
    card::settings_at_start(&plan);
    let main = scratch.window(AppTheme::Dark);
    card::start(Some(plan));
    until("the end", || finished(&scratch, From::Web));
    card::deliver();
    assert_eq!(title(&main), "");
    assert!(main.window.get_toasts().iter().next().is_none());
}

fn what_does_not_come_is_named_and_tried_again() {
    let scratch = Scratch::new("problem");
    let old = Arc::new(old());
    let lost = ["One", "Two", "Three", "Four", "Five"];
    let lost = lost.map(|name| Problem::new(What::Document(name.into()), "damaged"));
    *old.problems.lock().expect("problems") = lost.to_vec();
    let main = scratch.window(AppTheme::Dark);
    let plan = scratch.plan(Some(&old));
    card::start(Some(plan.clone()));
    until("the card", || !title(&main).is_empty());
    assert_eq!(title(&main), "Not everything came along");
    assert!(ui(&main).get_takeover_failed());
    assert_eq!(ui(&main).get_takeover_main(), "Try again");
    let text = detail(&main);
    let start = "Could not be read: One, Two, Three and 2 more\nThe earlier app still has them.\nAlready here: 2 drafts · ";
    assert!(text.starts_with(start), "{text}");
    // The settings came while the window was open: it follows them.
    assert_eq!(main.workspace.borrow().preferences.theme, "light");

    // The next start tries by itself and does not say it again.
    ui(&main).invoke_takeover_closed();
    card::start(Some(plan.clone()));
    until("the end", || {
        takeover::progress(&scratch.places(), From::Web).attempts == 2
    });
    card::deliver();
    assert_eq!(title(&main), "");

    // The person asks: it works now.
    old.problems.lock().expect("problems").clear();
    assert!(main.shell.borrow_mut().dispatch("import-earlier"));
    assert_eq!(title(&main), "Bringing your work over");
    until("the end", || finished(&scratch, From::Web));
    until("a word", || title(&main).is_empty());
    let toasts = main.window.get_toasts();
    let toasts: Vec<String> = toasts.iter().map(|toast| toast.message.into()).collect();
    assert_eq!(toasts, ["Everything is here already"]);
    assert_eq!(scratch.drafts(), 3);
}

fn what_was_given_up_comes_when_it_is_asked_for() {
    let scratch = Scratch::new("given-up");
    let old = Arc::new(old());
    *old.problems.lock().expect("problems") =
        vec![Problem::new(What::Document("One".into()), "damaged")];
    let main = scratch.window(AppTheme::Dark);
    let plan = scratch.plan(Some(&old));
    let state = || takeover::progress(&scratch.places(), From::Web);
    for attempt in 1..=3 {
        card::start(Some(plan.clone()));
        until("an attempt", || state().attempts == attempt);
        main.shell.borrow_mut().recovery_close();
    }
    assert!(state().finished);
    // The next start leaves it, the command does not.
    card::start(Some(plan));
    assert!(main.shell.borrow().can_run("import-earlier"));
    old.problems.lock().expect("problems").clear();
    assert!(main.shell.borrow_mut().dispatch("import-earlier"));
    until("the end", || state().problems.is_empty());
    until("a word", || title(&main).is_empty());
    assert!(!main.shell.borrow().can_run("import-earlier"));
}

fn the_beta_is_offered_once() {
    let scratch = Scratch::new("beta");
    scratch.beta();
    let main = scratch.window(AppTheme::Dark);
    main.shell.borrow_mut().restore_session();
    let plan = scratch.plan(Some(&Arc::new(Old::default())));
    card::start(Some(plan.clone()));
    until("the offer", || !title(&main).is_empty());
    assert_eq!(title(&main), "Bring your work from the beta?");
    assert_eq!(ui(&main).get_takeover_main(), "Import");
    assert_eq!(ui(&main).get_takeover_later(), "Not now");
    ui(&main).invoke_takeover_closed();
    assert_eq!((title(&main).as_str(), scratch.drafts()), ("", 0));
    card::start(Some(plan));
    assert_eq!(title(&main), "", "asked again");

    // Later, with ⌘K.
    main.shell.borrow_mut().open_palette();
    main.shell.borrow_mut().palette_query_edited("beta");
    let rows = main.shell.borrow().palette_row_labels();
    let command = "Import from an earlier Pairdraw";
    let at = rows.iter().position(|(_, label, _)| label == command);
    let at = at.unwrap_or_else(|| panic!("the command in {rows:?}")) as i32;
    main.shell.borrow_mut().palette_run(at);
    until("the drafts", || title(&main) == "Your work is here");
    assert_eq!(detail(&main), "2 drafts\nSettings and recent files");
    assert_eq!(scratch.drafts(), 2);
    assert_eq!(main.workspace.borrow().preferences.theme, "light");
    assert!(finished(&scratch, From::Beta));
    // The files that were open in the beta open here.
    for _ in 0..10 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    }
    let open = main.workspace.borrow().document_tabs();
    let names: Vec<&str> = open.iter().map(|(_, name, _)| name.as_str()).collect();
    assert_eq!(names, ["Menu"]);
}

fn an_import_that_was_cut_off_goes_on_by_itself() {
    let scratch = Scratch::new("beta-goes-on");
    scratch.beta();
    let main = scratch.window(AppTheme::Dark);
    let plan = scratch.plan(None);
    let beta = plan.beta.as_ref().expect("a beta")();
    let begun = takeover::Takeover::open(scratch.places(), From::Beta, beta);
    begun
        .expect("a lock")
        .expect("free")
        .answered(true)
        .expect("noted");
    card::start(Some(plan));
    until("the drafts", || title(&main) == "Your work is here");
    assert_eq!(scratch.drafts(), 2);
}

/// The cards in every language, as narrow as the window gets.
fn languages(folder: &Path) {
    for locale in app_documents::preferences::AVAILABLE_LOCALES {
        let shot = |face: &str| {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
            let png = pairdraw_desktop::snapshot_headless(2.0).expect("a picture");
            std::fs::write(folder.join(format!("{locale}-{face}.png")), png).expect("write");
        };
        let scratch = Scratch::new("languages");
        scratch.beta();
        let main = scratch.window_of(AppTheme::Light, NARROWEST, 560.0);
        main.shell.borrow_mut().set_language(locale);
        card::start(Some(scratch.plan(None)));
        shot("1-offer");
        let old = Arc::new(old());
        let long = [
            "Landing page of the spring campaign",
            "Poster",
            "Menu",
            "Flyer",
        ];
        *old.problems.lock().expect("problems") = long
            .map(|name| Problem::new(What::Document(name.into()), "damaged"))
            .to_vec();
        std::fs::remove_dir_all(scratch.0.join("beta")).expect("no beta");
        card::start(Some(scratch.plan(Some(&old))));
        until("a failure", || ui(&main).get_takeover_failed());
        main.shell.borrow_mut().recovery_close();
        shot("2-failed");
        old.held.store(true, Ordering::SeqCst);
        ui(&main).invoke_takeover_act();
        shot("3-works");
        old.held.store(false, Ordering::SeqCst);
        old.problems.lock().expect("problems").clear();
        until("the end", || !ui(&main).get_takeover_works());
        let fresh = Scratch::new("languages-done");
        let main = fresh.window_of(AppTheme::Light, NARROWEST, 560.0);
        main.shell.borrow_mut().set_language(locale);
        card::start(Some(fresh.plan(Some(&old))));
        until("the card", || !title(&main).is_empty());
        main.shell.borrow_mut().recovery_close();
        shot("4-done");
        main.shell.borrow_mut().set_language("en");
    }
}

/// Every face of the card, for a person to look at.
fn pictures(folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    for (theme, name) in [(AppTheme::Dark, "dark"), (AppTheme::Light, "light")] {
        let shot = |face: &str| {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
            let png = pairdraw_desktop::snapshot_headless(2.0).expect("a picture");
            std::fs::write(folder.join(format!("{face}-{name}.png")), png).expect("write");
        };
        let scratch = Scratch::new("pictures");
        scratch.beta();
        let old = Arc::new(Old {
            settings: Vec::new(),
            ..old()
        });
        let main = scratch.window(theme);
        card::start(Some(scratch.plan(None)));
        shot("1-offer");
        let long = [
            "Landing page of the spring campaign",
            "Poster",
            "Menu",
            "Flyer",
        ];
        *old.problems.lock().expect("problems") = long
            .map(|name| Problem::new(What::Document(name.into()), "damaged"))
            .to_vec();
        std::fs::remove_dir_all(scratch.0.join("beta")).expect("no beta");
        card::start(Some(scratch.plan(Some(&old))));
        until("a failure", || ui(&main).get_takeover_failed());
        main.shell.borrow_mut().recovery_close();
        shot("2-failed");
        old.held.store(true, Ordering::SeqCst);
        ui(&main).invoke_takeover_act();
        shot("3-works");
        old.held.store(false, Ordering::SeqCst);
        old.problems.lock().expect("problems").clear();
        until("the end", || !ui(&main).get_takeover_works());
        let fresh = Scratch::new("pictures-done");
        let main = fresh.window(theme);
        card::start(Some(fresh.plan(Some(&old))));
        until("the card", || title(&main) == "Your work is here");
        main.shell.borrow_mut().recovery_close();
        shot("4-done");
        ui(&main).invoke_takeover_act();
        shot("5-drafts");
    }
}

#[test]
fn takeovers() {
    let parts: &[fn()] = &[
        everything_comes_on_the_first_start,
        the_left_panel_stands_as_it_did,
        the_left_panel_stays_closed_when_the_settings_come_late,
        nothing_earlier_says_nothing,
        what_does_not_come_is_named_and_tried_again,
        what_was_given_up_comes_when_it_is_asked_for,
        the_beta_is_offered_once,
        an_import_that_was_cut_off_goes_on_by_itself,
    ];
    for part in parts {
        part();
    }
    if let Some(folder) = std::env::var_os("TAKEOVER_SHOTS") {
        pictures(Path::new(&folder));
        languages(Path::new(&folder));
    }
}
