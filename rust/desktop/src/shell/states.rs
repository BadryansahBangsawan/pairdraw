//! What the window says about itself: a large document still opening (`PreparationOverlay.vue`), a
//! canvas that could not start (`EditorCanvas.vue`), a file that is damaged or that macOS keeps shut, an empty
//! page, the first steps, no internet, a new version, the wide-gamut notice (`ColorSpaceBanner.vue`) and the
//! About window.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use slint::ComponentHandle as _;

use super::language::native;
use super::{Shell, ToastTone, text_or};
use crate::imported;
use crate::{MainWindow, StatesUi};

/// From this size on a file takes long enough to read that the window says what it is doing.
const LARGE_FILE_BYTES: u64 = 1024 * 1024;
/// Time for the window to draw the loading screen before the document is read.
const LOADING_FRAME: Duration = Duration::from_millis(50);
/// So often it waits that long again while the window has drawn nothing yet: a minimized one may never.
pub(super) const LOADING_FRAMES: u32 = 200;
/// `storage-key` of `ColorSpaceBanner.vue`.
const NOTICE_STORAGE_KEY: &str = "wide-gamut-banner-dismissed";

/// Under this name the first five steps are remembered as done.
const LEARN_STORAGE_KEY: &str = "pairdraw:first-steps";
/// How often the app looks whether it has a way out to the internet.
const NETWORK_LOOK: Duration = Duration::from_secs(5);

/// One of the first steps: its key, the tool of the dock it points at (none for the search), its words, and whether
/// the document has it.
struct LearnStep {
    shortcut: &'static str,
    tool: &'static str,
    words: &'static str,
    done: fn(&crate::App) -> bool,
}

/// So many layers of a page are looked at for what was drawn; a design with more is nobody's first one.
const LOOK_AT_MOST: usize = 5000;

/// Whether one of these types is on the page or anywhere inside its frames: who starts from Phone draws in one.
fn page_has_drawn(app: &crate::App, kinds: &[&str]) -> bool {
    let graph = app.document.graph();
    let mut waiting = std::collections::VecDeque::from(graph.get_children(&app.page_id));
    for _ in 0..LOOK_AT_MOST {
        let Some(id) = waiting.pop_front() else {
            return false;
        };
        let kind = graph.node(&id).and_then(|node| node.type_.value());
        if kind.is_some_and(|kind| kinds.contains(&kind.as_str())) {
            return true;
        }
        waiting.extend(graph.get_children(&id));
    }
    false
}

const LEARN: [LearnStep; 5] = [
    LearnStep {
        shortcut: "R",
        tool: "RECTANGLE",
        words: "learnBox",
        done: |app| page_has_drawn(app, &["RECTANGLE", "ELLIPSE", "LINE", "POLYGON", "STAR"]),
    },
    LearnStep {
        shortcut: "F",
        tool: "FRAME",
        words: "learnFrame",
        done: |app| page_has_drawn(app, &["FRAME"]),
    },
    LearnStep {
        shortcut: "T",
        tool: "TEXT",
        words: "learnText",
        done: |app| page_has_drawn(app, &["TEXT"]),
    },
    LearnStep {
        shortcut: "C",
        tool: "COMMENT",
        words: "learnNote",
        done: |app| super::comments::has_notes(app.document.graph()),
    },
    LearnStep {
        shortcut: "⌘K",
        tool: "",
        words: "learnSearch",
        done: |_| false,
    },
];

/// What keeps a file shut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// The system does not let the app read there.
    Blocked,
    /// It is there and can be read, but it is no document any more.
    Damaged,
    /// It is gone, or something else is in the way.
    Other,
}

/// Why `path` could not be opened, from the file itself: the reader's message is for people.
pub fn why_unopened(path: &str) -> Unopened {
    use std::io::Read as _;
    let mut first = [0u8; 1];
    match std::fs::File::open(path).and_then(|mut file| file.read(&mut first)) {
        Ok(_) if std::path::Path::new(path).is_file() => Unopened::Damaged,
        // Windows refuses to open a folder as if a right were missing.
        Err(_) if cfg!(windows) && std::path::Path::new(path).is_dir() => Unopened::Other,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Unopened::Blocked,
        _ => Unopened::Other,
    }
}

/// Whether the machine has a way out to the internet. Nothing is sent: a UDP socket only asks the system for the way
/// to an address that is kept for examples.
fn has_way_out() -> bool {
    let reaches = |from: &str, to: &str| {
        std::net::UdpSocket::bind(from).is_ok_and(|socket| socket.connect(to).is_ok())
    };
    reaches("0.0.0.0:0", "192.0.2.1:9") || reaches("[::]:0", "[2001:db8::1]:9")
}

/// A file that would not open, until the person chose a way on.
#[derive(Default)]
pub(super) struct Troubles {
    damaged: Option<(
        String,
        Option<desktop_services::recovery::RecoverySnapshotMeta>,
    )>,
    looked: Option<std::time::Instant>,
    /// The step of the first five that is due, from 0; none once they are done.
    learning: Option<usize>,
}

impl Troubles {
    /// The window explains a damaged file now.
    pub(super) fn explaining(&self) -> bool {
        self.damaged.is_some()
    }
}

fn notification(key: &str, fallback: &str) -> String {
    text_or("notifications", key, fallback)
}

/// Calls `next` a moment after the window has drawn, which shows the picture.
pub(super) fn after_a_picture(drawn: Rc<Cell<bool>>, times: u32, next: impl FnOnce() + 'static) {
    let had = drawn.get();
    slint::Timer::single_shot(LOADING_FRAME, move || {
        if had || times == 0 {
            next();
        } else {
            after_a_picture(drawn, times - 1, next);
        }
    });
}

/// Calls `next` once the file of `tab` is read.
fn when_read(
    shell: Weak<RefCell<Shell>>,
    tab: String,
    next: impl FnOnce(&mut Shell, &str) + 'static,
) {
    let Some(open) = shell.upgrade() else { return };
    let read = open.borrow().workspace.borrow_mut().is_read(&tab);
    if read {
        next(&mut open.borrow_mut(), &tab);
    } else {
        slint::Timer::single_shot(LOADING_FRAME, move || when_read(shell, tab, next));
    }
}

impl Shell {
    /// Whether large files open behind the loading screen. The app's windows turn it on; tools
    /// and tests that read the document at once leave it off.
    pub fn set_loading_screen(&mut self, on: bool) {
        self.loading_screen = on;
    }

    /// Large files wait until `drawn` says that the window has drawn its first picture.
    pub fn read_after_first_picture(&mut self, drawn: Rc<Cell<bool>>) {
        self.drawn = drawn;
    }

    pub(super) fn opens_slowly(&self, path: &str) -> bool {
        // A file of another format is read beside the window, whatever its size.
        if imported::is_imported(path) {
            return true;
        }
        self.loading_screen
            && std::fs::metadata(path).is_ok_and(|file| file.len() >= LARGE_FILE_BYTES)
    }

    /// Opens a large file in a tab of its own that says it is loading, and reads it once the
    /// window has drawn that. `recent` is the entry on Home it was opened from.
    pub(super) fn open_behind_loading(
        &mut self,
        path: &str,
        recent: Option<&str>,
    ) -> Result<(), String> {
        let tab = self.workspace.borrow_mut().begin_loading(path)?;
        self.after_tab_change();
        let shell = self.self_ref.clone();
        let (path, recent) = (path.to_owned(), recent.map(str::to_owned));
        after_a_picture(Rc::clone(&self.drawn), LOADING_FRAMES, move || {
            when_read(shell, tab, move |shell, tab| {
                shell.finish_loading(tab, &path, recent.as_deref());
            });
        });
        Ok(())
    }

    fn finish_loading(&mut self, tab: &str, path: &str, recent: Option<&str>) {
        let opened = self.workspace.borrow_mut().finish_loading(tab, path);
        match opened {
            // The tab was closed meanwhile.
            None => {}
            Some(Ok(())) => {
                self.workspace.borrow_mut().remember_recent(path);
                crate::diagnostics_events::document_open_completed(self);
                self.after_tab_change();
                self.offer_recovered(tab, path);
            }
            Some(Err(error)) => {
                crate::diagnostics_events::document_open_failed(self, &error);
                match recent {
                    Some(id) => {
                        self.workspace.borrow_mut().forget_recent(&[id.to_owned()]);
                        self.home_open_error = error;
                    }
                    None => self.say_unopened(path, &error),
                }
                self.after_tab_change();
            }
        }
    }

    /// Says why a file nobody chose on Home did not open. One of another format has no copy to go back to, and what is
    /// wrong with it is in the error.
    pub(super) fn say_unopened(&mut self, path: &str, error: &str) {
        if imported::is_imported(path) && why_unopened(path) == Unopened::Damaged {
            self.file_failed(std::path::Path::new(path), error);
        } else if !self.explain_unopened(path) {
            self.toast(error, ToastTone::Error);
        }
    }

    /// Says over the canvas why a file did not open: damaged, with the way to its last good copy, or in a folder macOS
    /// keeps shut. `false` for anything else, which the caller says itself.
    pub(super) fn explain_unopened(&mut self, path: &str) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let ui = window.global::<StatesUi>();
        match why_unopened(path) {
            Unopened::Other => return false,
            Unopened::Blocked => {
                let folder = std::path::Path::new(path)
                    .parent()
                    .and_then(|folder| folder.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_owned());
                ui.set_blocked_folder(folder.into());
            }
            Unopened::Damaged => {
                let identity = crate::services::source_identity_for_path(path);
                let copy = self
                    .workspace
                    .borrow_mut()
                    .recovery_store
                    .take_file_backup(&identity);
                let name = std::path::Path::new(path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.set_damaged_title(native("damagedTitle").replace("{name}", &name).into());
                ui.set_damaged_copy_label(
                    copy.as_ref()
                        .map(|copy| {
                            let time = super::home::format_date_time(&copy.updated_at);
                            native("damagedCopy").replace("{time}", &time)
                        })
                        .unwrap_or_default()
                        .into(),
                );
                ui.set_damaged_detail(
                    if copy.is_some() {
                        ""
                    } else {
                        native("damagedNoCopy")
                    }
                    .into(),
                );
                self.troubles.damaged = Some((path.to_owned(), copy));
            }
        }
        true
    }

    pub(super) fn close_damaged(&mut self) {
        self.troubles.damaged = None;
        if let Some(window) = self.window() {
            window.global::<StatesUi>().set_damaged_title("".into());
        }
    }

    /// The last good copy of the damaged file, as a document of its own: the file on disk stays as it is.
    fn open_damaged_copy(&mut self) {
        let Some((_, Some(copy))) = self.troubles.damaged.take() else {
            return;
        };
        self.close_damaged();
        let read = self
            .workspace
            .borrow_mut()
            .recovery_store
            .read(&copy.id)
            .map_err(|error| error.to_string());
        let opened = match read {
            Ok(Some(snapshot)) => self
                .workspace
                .borrow_mut()
                .restore_recovery(&copy.id, &copy.document_name, &snapshot.fig_bytes)
                .map(|_| ()),
            Ok(None) => Err(text_or(
                "recovery",
                "backupUnavailable",
                "The backup of these changes is no longer available.",
            )),
            Err(error) => Err(error),
        };
        if let Err(error) = opened {
            self.toast(&error, ToastTone::Error);
        }
        self.after_tab_change();
    }

    /// Hands something to the system's `open`; only the app's own windows do.
    fn open_with_system(&self, arguments: &[&str]) {
        if self.loading_screen && cfg!(target_os = "macos") {
            let _ = std::process::Command::new("/usr/bin/open")
                .args(arguments)
                .spawn();
        }
    }

    /// Shows a file in the system's file manager; only the app's own windows do.
    fn show_in_folder(&self, path: &str) {
        if self.loading_screen {
            let _ = super::home_files::reveal(path);
        }
    }

    /// Whether the page in front is empty and nothing is being made on it.
    pub(super) fn follow_empty_page(&self) {
        let Some(window) = self.window() else { return };
        let app = self.app();
        let Some(app) = app.as_ref().and_then(|app| app.try_borrow().ok()) else {
            return;
        };
        let graph = app.document.graph();
        let empty = graph.get_children(&app.page_id).is_empty()
            && !app.input.dragging()
            && app.input.text.is_none()
            && !app.playing()
            && app.visible_pane_count() == 1;
        let ui = window.global::<StatesUi>();
        if ui.get_empty() != empty {
            ui.set_empty(empty);
        }
    }

    /// The canvas changed: the hint of an empty page, the Undo of a message, and which of the first steps is due.
    pub(super) fn follow_empty(&mut self) {
        self.drop_stale_undo();
        self.follow_empty_page();
        let Some(step) = self.troubles.learning else {
            return;
        };
        let app = self.app();
        let Some(app) = app.as_ref().and_then(|app| app.try_borrow().ok()) else {
            return;
        };
        let next = (step..LEARN.len()).find(|at| !(LEARN[*at].done)(&app));
        drop(app);
        self.show_learn_step(next);
    }

    /// Shows a step, or puts them away for good.
    fn show_learn_step(&mut self, step: Option<usize>) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<StatesUi>();
        if self.troubles.learning.is_some() && step.is_none() {
            self.workspace.borrow_mut().store(LEARN_STORAGE_KEY, "true");
        }
        self.troubles.learning = step;
        let Some(step) = step else {
            ui.set_learn_step(0);
            return;
        };
        let due = &LEARN[step];
        let place = self
            .dock_groups()
            .iter()
            .position(|group| group.contains(&due.tool))
            .map_or(-1, |at| at as i32);
        ui.set_learn_now(crate::LearnStepData {
            key: super::keymap::in_system_words(due.shortcut, super::shortcut_platform()).into(),
            text: native(due.words).into(),
        });
        ui.set_learn_at(place);
        ui.set_learn_step(step as i32 + 1);
    }

    /// The first five steps, for whoever has not done them.
    pub fn start_learning(&mut self) {
        let known = self.workspace.borrow().stored(LEARN_STORAGE_KEY).is_some();
        if !known {
            self.show_learn_step(Some(0));
            self.follow_empty();
        }
    }

    /// The last step is done by opening the search.
    pub(super) fn learned_search(&mut self) {
        if self.troubles.learning == Some(LEARN.len() - 1) {
            self.show_learn_step(None);
        }
    }

    /// Looks now and then whether there is internet; drawing goes on without it.
    pub(super) fn follow_network(&mut self) {
        let now = std::time::Instant::now();
        let recent = |then: std::time::Instant| now.duration_since(then) < NETWORK_LOOK;
        if !self.loading_screen || self.troubles.looked.is_some_and(recent) {
            return;
        }
        self.troubles.looked = Some(now);
        self.set_offline(!has_way_out());
    }

    pub fn set_offline(&self, offline: bool) {
        if let Some(window) = self.window() {
            let ui = window.global::<StatesUi>();
            if ui.get_offline() != offline {
                ui.set_offline(offline);
            }
        }
    }

    /// The loading screen and the notice of the document in front.
    pub(super) fn refresh_states(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<StatesUi>();
        let workspace = self.workspace.borrow();
        ui.set_loading(workspace.is_loading(workspace.registry.active_tab_id()));
        ui.set_loading_detail(
            workspace
                .registry
                .active_tab()
                .map(|tab| tab.name.as_str())
                .unwrap_or_default()
                .into(),
        );
        // The canvas is always drawn in sRGB here, whatever the display shows.
        let wide = workspace.active_app().is_some_and(|app| {
            app.try_borrow().is_ok_and(|app| {
                String::from_utf16_lossy(&app.document.graph().document_color_space.0)
                    == "display-p3"
            })
        });
        ui.set_notice(wide && workspace.stored(NOTICE_STORAGE_KEY).as_deref() != Some("true"));
    }

    fn close_blocked(&self) {
        if let Some(window) = self.window() {
            window.global::<StatesUi>().set_blocked_folder("".into());
        }
    }

    /// `AppBanner`'s dismiss button: the notice stays away for good.
    fn dismiss_notice(&mut self) {
        self.workspace
            .borrow_mut()
            .store(NOTICE_STORAGE_KEY, "true");
        self.refresh_states();
    }

    /// About Pairdraw: the name and version, as the system's About box shows them.
    pub fn open_about(&mut self) {
        if let Some(window) = self.window() {
            window.global::<StatesUi>().set_about(true);
        }
    }

    pub(super) fn close_about(&mut self) {
        if let Some(window) = self.window() {
            window.global::<StatesUi>().set_about(false);
        }
        self.focus_canvas();
    }
}

/// The canvas could not start, or drew again after it had stopped.
pub fn show_canvas_failure(window: &MainWindow, failed: bool) {
    let ui = window.global::<StatesUi>();
    if ui.get_failed() != failed {
        ui.set_failed(failed);
        if !failed {
            window.invoke_focus_canvas();
        }
    }
}

pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<StatesUi>();
    ui.set_loading_label(text_or("files", "preparationMaterializing", "Preparing layers").into());
    ui.set_failed_title(
        notification("canvasUnavailableTitle", "The canvas could not start.").into(),
    );
    ui.set_failed_detail(
        notification(
            "canvasUnavailableUnknown",
            "Something in the drawing surface stopped working.",
        )
        .into(),
    );
    ui.set_retry_label(notification("canvasTryAgain", "Try again").into());
    ui.set_notice_text(text_or("rendering", "wideGamutUnavailable", "").into());
    ui.set_dismiss_label(text_or("common", "dismiss", "Dismiss").into());
    ui.set_about_label(native("aboutPairdraw").into());
    ui.set_about_version(
        format!(
            "{} {}",
            text_or("automation", "version", "Version"),
            env!("CARGO_PKG_VERSION")
        )
        .into(),
    );
    ui.set_about_close_label(text_or("common", "close", "Close").into());
    super::update::show_card(window);
    super::takeover::show_card(window);
}

/// The keyboard inside a dialog (`DialogKeys`).
fn install_dialog_focus(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let focus = window.global::<crate::DialogFocus>();
    {
        let window = window.as_weak();
        focus.on_step(move |back| {
            let Some(window) = window.upgrade() else {
                return;
            };
            let inner = i_slint_core::window::WindowInner::from_pub(window.window());
            if back {
                inner.focus_previous_item();
            } else {
                inner.focus_next_item();
            }
        });
    }
    {
        let window = window.as_weak();
        focus.on_key(move |text, control, alt, shift, meta, repeat| {
            window.upgrade().is_some_and(|window| {
                window.invoke_key_pressed(text, control, alt, shift, meta, repeat)
            })
        });
    }
    let shell = std::rc::Rc::downgrade(shell);
    focus.on_home(move || {
        if let Some(shell) = shell.upgrade()
            && let Ok(shell) = shell.try_borrow()
        {
            shell.focus_canvas();
        }
    });
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    install_dialog_focus(window, shell);
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let ui = window.global::<StatesUi>();
    {
        let with = with.clone();
        ui.on_notice_dismissed(move || with(&|s| s.dismiss_notice()));
    }
    {
        let with = with.clone();
        ui.on_damaged_copy(move || with(&|s| s.open_damaged_copy()));
    }
    {
        let with = with.clone();
        ui.on_damaged_show(move || {
            with(&|s| {
                if let Some((path, _)) = &s.troubles.damaged {
                    s.show_in_folder(path);
                }
            });
        });
    }
    {
        let with = with.clone();
        ui.on_damaged_closed(move || with(&|s| s.close_damaged()));
    }
    {
        let with = with.clone();
        ui.on_blocked_settings(move || {
            with(&|s| {
                s.open_with_system(&[
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
                ]);
                s.close_blocked();
            });
        });
    }
    {
        let with = with.clone();
        ui.on_blocked_pick(move || {
            with(&|s| {
                s.close_blocked();
                s.open_file_dialog();
            });
        });
    }
    {
        let with = with.clone();
        ui.on_learn_dismissed(move || with(&|s| s.show_learn_step(None)));
    }
    super::update::install_card(window);
    super::takeover::install_card(window);
    ui.on_about_closed(move || with(&|s| s.close_about()));
}

#[cfg(test)]
mod tests {
    use super::{Unopened, why_unopened};

    #[test]
    fn a_file_says_itself_why_it_does_not_open() {
        let folder = std::env::temp_dir().join(format!("pairdraw-unopened-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let damaged = folder.join("damaged.fig");
        std::fs::write(&damaged, b"no design").expect("a file");
        let why = |path: &std::path::Path| why_unopened(&path.to_string_lossy());
        assert_eq!(why(&damaged), Unopened::Damaged);
        assert_eq!(why(&folder.join("gone.fig")), Unopened::Other);
        assert_eq!(why(&folder), Unopened::Other);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let shut = std::fs::Permissions::from_mode(0o000);
            std::fs::set_permissions(&damaged, shut).expect("no rights");
            assert_eq!(why(&damaged), Unopened::Blocked);
        }
        std::fs::remove_dir_all(&folder).expect("cleaned up");
    }
}
