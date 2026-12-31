//! The app's editor windows: `desktop/src/system/window.rs` (labels, the window in front),
//! `desktop/src/system/quit.rs` (one quit across every window) and
//! `desktop/src/launch/documents.rs` (which window shows a file).
//!
//! One registry per process, on the UI thread. Each window keeps its own `Workspace`, `Shell`
//! and `MainWindow`; the registry knows their labels, which one is in front and who still owes an
//! answer to a quit. How a window is built and destroyed is the [`WindowHost`]'s: winit in the
//! app, the testing backend in headless runs.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use super::Shell;
use crate::MainWindow;
use crate::workspace::Workspace;

/// The label of the window the app starts with. Every other editor window is `editor-<n>`.
pub const MAIN_WINDOW_LABEL: &str = "main";
const EDITOR_LABEL_PREFIX: &str = "editor-";
/// How soon a busy window is asked about a quit, or told about changed settings, again.
pub(super) const ASK_AGAIN: std::time::Duration = std::time::Duration::from_millis(50);

// -- the rules (`window.rs`, `quit.rs`) ---------------------------------------------------------

/// The first free `editor-<n>`, so a window closed and opened again keeps a small label.
fn next_editor_label(taken: &[String]) -> String {
    let mut index = 2;
    loop {
        let candidate = format!("{EDITOR_LABEL_PREFIX}{index}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

/// Menu commands that open an editor window when the app has none: macOS keeps running after
/// its last window closes.
pub fn menu_command_opens_window(id: &str) -> bool {
    matches!(id, "new" | "new-tab" | "new-window" | "open")
}

/// Whether the app keeps running after its last window closed: macOS document apps do.
pub fn keeps_running_after_last_window(macos: bool, code: Option<i32>) -> bool {
    macos && code.is_none()
}

/// Drops a window that closed before it answered. True when it was the last one still asked.
fn drop_closed_window(waiting: &mut Option<HashSet<String>>, window: &str) -> bool {
    let Some(labels) = waiting.as_mut() else {
        return false;
    };
    if !labels.remove(window) {
        return false;
    }
    if labels.is_empty() {
        *waiting = None;
        return true;
    }
    false
}

/// One window's answer to the pending quit. True when every window has now agreed; a refusal
/// cancels the quit for all, and answers that arrive afterwards are ignored.
fn record_answer(waiting: &mut Option<HashSet<String>>, window: &str, approved: bool) -> bool {
    let Some(labels) = waiting.as_mut() else {
        return false;
    };
    if !approved {
        *waiting = None;
        return false;
    }
    labels.remove(window);
    if labels.is_empty() {
        *waiting = None;
        return true;
    }
    false
}

/// `focused_window`: the focused editor window, else `main`, else any.
fn front_label(focused: Option<&str>, open: &[String]) -> Option<String> {
    let has = |label: &str| open.iter().any(|candidate| candidate == label);
    focused
        .filter(|label| has(label))
        .or_else(|| has(MAIN_WINDOW_LABEL).then_some(MAIN_WINDOW_LABEL))
        .map(str::to_owned)
        .or_else(|| open.first().cloned())
}

/// Two spellings of one file name the same document (`document_key`).
fn document_key(path: &str) -> PathBuf {
    let literal = PathBuf::from(path);
    literal.canonicalize().unwrap_or(literal)
}

// -- the registry -------------------------------------------------------------------------------

/// One open editor window.
#[derive(Clone)]
pub struct EditorWindow {
    pub label: String,
    pub window: Rc<MainWindow>,
    pub workspace: Rc<RefCell<Workspace>>,
    pub shell: Rc<RefCell<Shell>>,
}

/// How the process builds, shows and destroys its windows.
pub trait WindowHost {
    /// Builds and shows an editor window that holds Home alone.
    fn build(&self, label: &str) -> Result<EditorWindow, String>;
    /// Brings `window` forward.
    fn focus(&self, window: &EditorWindow);
    /// Closes `window` for good. Its own event handler may still be running.
    fn destroy(&self, window: EditorWindow);
    /// Takes the last window off the screen and keeps it for its menu bar.
    fn park(&self, window: &EditorWindow);
    /// Whether the app stays when its last window closes.
    fn keeps_running(&self) -> bool;
    /// Ends the app.
    fn exit(&self);
}

#[derive(Default)]
struct Windows {
    host: Option<Rc<dyn WindowHost>>,
    /// In the order they were opened.
    open: Vec<EditorWindow>,
    focused: Option<String>,
    /// The windows that have not answered the current quit, while one is pending.
    pending_quit: Option<HashSet<String>>,
    /// The windows that were busy when the shared settings changed, and hear it once they are free.
    behind: HashSet<String>,
    /// Set while macOS asks whether the app may end; true once every window agreed.
    system_quit: Option<bool>,
    /// The last window after it closed on macOS: off screen and empty, its menu bar still in use.
    parked: Option<EditorWindow>,
}

thread_local! {
    static WINDOWS: RefCell<Windows> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Windows) -> R) -> R {
    WINDOWS.with(|windows| f(&mut windows.borrow_mut()))
}

/// Starts over with `host` and no windows: at launch, and for each headless session.
pub fn reset(host: Option<Rc<dyn WindowHost>>) {
    // Dropped outside the borrow: a window's teardown may ask the registry something.
    let _previous = with(|windows| {
        std::mem::replace(
            windows,
            Windows {
                host,
                ..Windows::default()
            },
        )
    });
}

/// Lets the windows that are open have others beside them, through `host`.
pub fn set_host(host: Rc<dyn WindowHost>) {
    with(|windows| windows.host = Some(host));
}

/// Adds a window that was just built; it comes to the front.
pub fn register(window: EditorWindow) {
    window
        .shell
        .borrow_mut()
        .set_window_label(window.label.as_str());
    let storage = window.workspace.borrow().storage.clone();
    let several = with(|windows| {
        windows.focused = Some(window.label.clone());
        windows.open.push(window);
        windows.open.len() > 1
    });
    if several {
        storage.on_change(Rc::new(|| {
            // Runs inside the write, while a shell is busy: the windows hear it afterwards.
            slint::Timer::single_shot(std::time::Duration::ZERO, deliver_storage_change);
        }));
    }
}

/// `storage` event: every window reads the shared settings again. The window that wrote them
/// finds nothing new.
pub fn deliver_storage_change() {
    for window in all() {
        tell_storage_change(&window);
    }
}

/// Lets `window` read the shared settings again. One in the middle of something (its shell is
/// busy) reads them as soon as it is free: once, however much changed meanwhile.
fn tell_storage_change(window: &EditorWindow) {
    if let Ok(mut shell) = window.shell.try_borrow_mut() {
        shell.reload_shared_settings();
        return;
    }
    let label = window.label.clone();
    if !with(|windows| windows.behind.insert(label.clone())) {
        return;
    }
    slint::Timer::single_shot(ASK_AGAIN, move || {
        with(|windows| windows.behind.remove(&label));
        if let Some(window) = get(&label) {
            tell_storage_change(&window);
        }
    });
}

/// Runs `work` on `shell` as soon as nothing else does. A timer can fire while the shell is busy: a script of a web view
/// is waited for in the system's own loop, and on a Mac the display clock goes on in it.
pub fn when_free(shell: Weak<RefCell<Shell>>, work: impl FnOnce(&mut Shell) + 'static) {
    let Some(free) = shell.upgrade() else { return };
    if let Ok(mut shell) = free.try_borrow_mut() {
        return work(&mut shell);
    }
    slint::Timer::single_shot(ASK_AGAIN, move || when_free(shell, work));
}

/// A document's file was written beside the window: the window it belongs to hears of it.
pub(super) fn take_in_saves() {
    for window in all() {
        when_free(Rc::downgrade(&window.shell), Shell::take_in_saves);
    }
}

/// One turn of the app's services in every window: saving, drafts, recovery copies, files that changed on disk and the
/// page of the built-in browser. A busy window has its turn the next time.
pub fn tick_services(now: std::time::Instant) {
    for window in all() {
        let hub = {
            let Ok(mut shell) = window.shell.try_borrow_mut() else {
                continue;
            };
            shell.tick_services(Some(now));
            shell.browser_hub()
        };
        if hub.state.borrow().open {
            // The page's events run in the system's loop, and an agent's call can come in it.
            let before = hub.state.borrow().clone();
            hub.pump();
            when_free(Rc::downgrade(&window.shell), move |shell| {
                shell.browser_pumped(&before)
            });
        }
    }
}

/// Whether windows can be opened and closed here (`IS_TAURI`): not in a plain headless session.
pub fn available() -> bool {
    with(|windows| windows.host.is_some())
}

/// Every open window, in the order they were opened.
pub fn all() -> Vec<EditorWindow> {
    with(|windows| windows.open.clone())
}

pub fn labels() -> Vec<String> {
    with(|windows| windows.open.iter().map(|w| w.label.clone()).collect())
}

pub fn get(label: &str) -> Option<EditorWindow> {
    with(|windows| windows.open.iter().find(|w| w.label == label).cloned())
}

/// The window a command belongs to.
pub fn front() -> Option<EditorWindow> {
    let label = with(|windows| {
        let open: Vec<String> = windows.open.iter().map(|w| w.label.clone()).collect();
        front_label(windows.focused.as_deref(), &open)
    })?;
    get(&label)
}

/// The window an automation call goes to: the last focused one, else the last opened
/// (`targetBrowser`, `packages/mcp/src/browser-rpc.ts`).
pub fn automation_target() -> Option<EditorWindow> {
    with(|windows| {
        windows
            .open
            .iter()
            .find(|w| Some(&w.label) == windows.focused.as_ref())
            .or_else(|| windows.open.last())
            .cloned()
    })
}

/// `label` took the keyboard focus.
pub fn focused(label: &str) {
    with(|windows| {
        if windows.open.iter().any(|w| w.label == label) {
            windows.focused = Some(label.to_owned());
        }
    });
}

fn host() -> Option<Rc<dyn WindowHost>> {
    with(|windows| windows.host.clone())
}

/// `open_window`: an editor window beside the others; returns its label.
pub fn open_window() -> Result<String, String> {
    let label = next_editor_label(&labels());
    build(&label)?;
    Ok(label)
}

fn build(label: &str) -> Result<(), String> {
    let host = host().ok_or_else(|| "This build has one window.".to_owned())?;
    register(host.build(label)?);
    Ok(())
}

/// The Dock icon, and the menu commands that make work while no window is open: `main` comes
/// forward, or is built again.
pub fn show_main_window() -> Result<(), String> {
    if let Some(window) = get(MAIN_WINDOW_LABEL) {
        bring_forward(&window);
        return Ok(());
    }
    build(MAIN_WINDOW_LABEL)?;
    let parked = with(|windows| windows.parked.take());
    if let (Some(parked), Some(host)) = (parked, host()) {
        if let Some(main) = get(MAIN_WINDOW_LABEL)
            && let (Ok(mut from), Ok(mut to)) =
                (parked.shell.try_borrow_mut(), main.shell.try_borrow_mut())
        {
            to.adopt_mcp_server(from.release_mcp_server());
        }
        host.destroy(parked);
    }
    if let Some(main) = get(MAIN_WINDOW_LABEL) {
        main.shell.borrow_mut().restore_session();
    }
    Ok(())
}

/// Whether `label` is the last window, closed but kept for its menu bar.
pub fn is_parked(label: &str) -> bool {
    with(|windows| windows.parked.as_ref().is_some_and(|w| w.label == label))
}

/// The last window, closed but kept for its menu bar.
pub fn parked() -> Option<EditorWindow> {
    with(|windows| windows.parked.clone())
}

/// Closes the window `label` for good, after its documents agreed. Its shell is busy: it called.
pub(super) fn close(shell: &mut Shell) {
    let label = shell.window_label().to_owned();
    let Some((window, last)) = with(|windows| {
        let at = windows.open.iter().position(|w| w.label == label)?;
        let window = windows.open.remove(at);
        if windows.focused.as_deref() == Some(label.as_str()) {
            windows.focused = None;
        }
        Some((window, windows.open.is_empty()))
    }) else {
        return;
    };
    let quit = with(|windows| drop_closed_window(&mut windows.pending_quit, &label));
    let Some(host) = host() else { return };
    if quit || (last && !host.keeps_running()) {
        host.destroy(window);
        exit();
        return;
    }
    if last {
        shell.forget_documents();
        host.park(&window);
        with(|windows| windows.parked = Some(window));
        return;
    }
    // The system gives the focus to the window behind; it reports that itself.
    if let Some(next) = front() {
        let server = shell.release_mcp_server();
        if let Ok(mut next) = next.shell.try_borrow_mut() {
            next.adopt_mcp_server(server);
        }
    }
    host.destroy(window);
}

/// The tab of `workspace` that shows the file at `path` (`findTabByFileIdentity`).
pub(super) fn document_tab(workspace: &Workspace, path: &str) -> Option<String> {
    let key = document_key(path);
    workspace
        .document_tabs()
        .into_iter()
        .find(|(_, _, app)| {
            app.try_borrow().is_ok_and(|app| {
                app.path
                    .as_deref()
                    .is_some_and(|open| document_key(open) == key)
            })
        })
        .map(|(id, _, _)| id)
        .or_else(|| workspace.loading_tab(|open| document_key(open) == key))
}

/// Files the system hands over ("Open With", a double-click in the file manager): the window in
/// front opens each, or shows the tab that already has it.
pub fn open_files(files: &[PathBuf]) {
    if front().is_none()
        && let Err(error) = show_main_window()
    {
        eprintln!("Could not open a window: {error}");
    }
    let Some(window) = front() else { return };
    bring_forward(&window);
    let files = files.to_vec();
    when_free(Rc::downgrade(&window.shell), move |shell| {
        for file in &files {
            shell.open_file(file);
        }
    });
}

/// The window other than `label` that shows the file at `path`, and its tab.
pub(super) fn other_document_window(label: &str, path: &str) -> Option<(EditorWindow, String)> {
    all()
        .into_iter()
        .filter(|window| window.label != label)
        .find_map(|window| {
            let tab = document_tab(&window.workspace.borrow(), path)?;
            Some((window, tab))
        })
}

/// Brings `window` forward (`focus`).
pub(super) fn bring_forward(window: &EditorWindow) {
    focused(&window.label);
    if let Some(host) = host() {
        host.focus(window);
    }
}

// -- quit ---------------------------------------------------------------------------------------

/// `request_quit`: every window owes an answer now. Returns the ones besides `label`.
pub(super) fn begin_quit(label: &str) -> Vec<EditorWindow> {
    with(|windows| {
        let mut waiting: HashSet<String> = windows.open.iter().map(|w| w.label.clone()).collect();
        waiting.insert(label.to_owned());
        windows.pending_quit = Some(waiting);
        windows
            .open
            .iter()
            .filter(|w| w.label != label)
            .cloned()
            .collect()
    })
}

/// Whether the pending quit still waits for `label`.
fn owes_answer(label: &str) -> bool {
    with(|windows| {
        windows
            .pending_quit
            .as_ref()
            .is_some_and(|waiting| waiting.contains(label))
    })
}

/// Asks `window` for its documents. A window in the middle of something (its shell is busy, or a
/// dialog of the system is open) is asked again until it is free or the quit no longer waits for it.
fn ask_to_quit(window: &EditorWindow) {
    if !owes_answer(&window.label) {
        return;
    }
    if !super::dialogs::dialog_open()
        && let Ok(mut shell) = window.shell.try_borrow_mut()
    {
        shell.confirm_quit_documents();
        return;
    }
    let window = window.clone();
    slint::Timer::single_shot(ASK_AGAIN, move || ask_to_quit(&window));
}

/// `answer_quit`: the app exits once the last window agrees; one refusal cancels it for all.
pub(super) fn answer_quit(label: &str, approved: bool) {
    if !approved {
        super::update::stays();
    }
    if with(|windows| record_answer(&mut windows.pending_quit, label, approved)) {
        exit();
    }
}

/// Ends the app: nothing is left to ask.
pub(super) fn exit() {
    // The window that asks is busy with it, and has seen to its own.
    for window in all() {
        if let Ok(mut shell) = window.shell.try_borrow_mut() {
            shell.finish_saves();
        }
    }
    crate::styler::shutdown_styler();
    super::update::ends();
    let system_ends_it = with(|windows| {
        windows
            .system_quit
            .as_mut()
            .map(|agreed| *agreed = true)
            .is_some()
    });
    if system_ends_it {
        return;
    }
    match host() {
        Some(host) => host.exit(),
        None => _ = slint::quit_event_loop(),
    }
}

/// The system asks whether the app may end: Quit in the Dock menu, logging out, shutting down.
/// True when nothing is left to ask. Otherwise every window asks for its documents as it does for
/// Quit in the menu, and the app ends itself once they agree.
pub fn may_terminate() -> bool {
    let Some(window) = front() else {
        crate::styler::shutdown_styler();
        return true;
    };
    let free = !super::dialogs::dialog_open();
    let Some(mut shell) = free.then(|| window.shell.try_borrow_mut().ok()).flatten() else {
        // In the middle of something: asked as soon as it is free.
        slint::Timer::single_shot(ASK_AGAIN, || {
            if may_terminate() {
                exit();
            }
        });
        return false;
    };
    with(|windows| windows.system_quit = Some(false));
    shell.quit_app();
    let agreed = with(|windows| windows.system_quit.take()) == Some(true);
    drop(shell);
    if !agreed {
        // Outside the system's own call, which a change of focus would come back into.
        slint::Timer::single_shot(std::time::Duration::ZERO, move || bring_forward(&window));
    }
    agreed
}

// -- one window's half --------------------------------------------------------------------------

impl Shell {
    /// This window's label: `main`, `editor-2`, …
    pub fn window_label(&self) -> &str {
        &self.window_label
    }

    fn set_window_label(&mut self, label: &str) {
        self.window_label = label.to_owned();
        self.workspace.borrow_mut().registry.set_window_label(label);
        self.services_ui.mcp.bridge.set_window_label(label);
    }

    /// `closeActiveTabOrWindow` (`src/app/window/close.ts`): the tab in front, or the window once
    /// it holds Home alone. Home in front of other tabs leaves everything alone.
    pub(super) fn close_active_tab_or_window(&mut self) {
        let (front, home, others) = {
            let workspace = self.workspace.borrow();
            let registry = &workspace.registry;
            (
                registry.active_tab_id().to_owned(),
                registry.active_tab().is_none_or(|tab| tab.is_home()),
                registry.tabs().iter().any(|tab| !tab.is_home()),
            )
        };
        if !home {
            self.close_tab(&front);
        } else if !others && available() {
            self.request_close_window();
        }
    }

    /// The window's close button and ⌘W on a window holding only Home: its own documents are
    /// asked for, then it goes.
    pub fn request_close_window(&mut self) {
        self.services_ui.closing_window = true;
        if !self.services_ui.quit_pending && self.request_quit() {
            self.finish_leaving(true);
        }
    }

    /// Quit: every window confirms its own documents at once.
    pub(super) fn quit_app(&mut self) {
        let others = begin_quit(&self.window_label);
        self.confirm_quit_documents();
        for window in others {
            ask_to_quit(&window);
        }
    }

    /// This window's documents, asked once while a quit is pending. A yes to the quit is not a
    /// yes to closing the window: another window may still decline.
    fn confirm_quit_documents(&mut self) {
        self.services_ui.quitting = true;
        if !self.services_ui.quit_pending && self.request_quit() {
            self.finish_leaving(true);
        }
    }

    /// This window's documents are decided: the window closes, or the quit gets its answer.
    pub(super) fn finish_leaving(&mut self, agreed: bool) {
        if agreed {
            self.finish_saves();
        }
        let services = &mut self.services_ui;
        services.quit_pending = false;
        services.unsaved_multiple = false;
        services.quit_review_queue.clear();
        let closing = std::mem::take(&mut services.closing_window);
        let quitting = std::mem::take(&mut services.quitting);
        if closing && agreed {
            self.leave_session();
            // Leaving counts as this window's yes to a quit that is waiting for it.
            close(self);
        } else if quitting {
            let label = self.window_label.clone();
            answer_quit(&label, agreed);
        } else if !closing && agreed {
            exit();
        }
    }

    /// Lets go of every tab but Home, after its window closed.
    fn forget_documents(&mut self) {
        let mut workspace = self.workspace.borrow_mut();
        let ids: Vec<String> = workspace
            .registry
            .tabs()
            .iter()
            .filter(|tab| !tab.is_home())
            .map(|tab| tab.id.clone())
            .collect();
        for id in ids {
            workspace.remove_tab(&id);
        }
        workspace.show_home();
        drop(workspace);
        self.settings_open = false;
        self.refresh_workspace();
    }

    /// A menu command while no window is open: the ones that make work bring a window back, Quit
    /// quits, and the rest have no window to act on.
    pub(super) fn run_without_window(&mut self, id: &str) -> bool {
        if id == "quit" {
            exit();
            return true;
        }
        if !menu_command_opens_window(id) {
            return false;
        }
        // This shell is the closed window's and is busy; it goes once the new one stands.
        slint::Timer::single_shot(std::time::Duration::ZERO, || {
            if let Err(error) = show_main_window() {
                eprintln!("Could not open a window: {error}");
            }
        });
        true
    }

    /// Another window changed the shared settings: preferences, theme, language, recent files.
    pub fn reload_shared_settings(&mut self) {
        let (next, changed) = {
            let workspace = self.workspace.borrow();
            let next = crate::workspace::read_preferences(&workspace.storage);
            let now = &workspace.preferences;
            let changed = (
                next.preferences != now.preferences,
                next.theme != now.theme,
                next.locale != now.locale,
            );
            (next, changed)
        };
        let (preferences, theme, locale) = changed;
        if preferences {
            let open = next
                .preferences
                .get("workspace")
                .and_then(|workspace| workspace.get("layersOpen"))
                .and_then(serde_json::Value::as_bool);
            {
                let mut workspace = self.workspace.borrow_mut();
                workspace.preferences.preferences = next.preferences;
                workspace.sync_recovery_preference();
                workspace.sync_autosave_preference();
            }
            self.apply_accent();
            super::commands::follow_layers_open(self, open);
        }
        if theme {
            self.follow_theme(&next.theme);
        }
        if locale {
            self.workspace.borrow_mut().preferences.locale = next.locale;
            super::set_locale(&self.workspace.borrow().preferences.locale);
            self.follow_language();
        }
        super::keymap::read(&self.workspace.borrow().storage);
        self.follow_keymap();
        if preferences || theme || locale {
            self.refresh_workspace();
        } else {
            self.refresh_home();
            self.refresh_menu();
        }
        if self.settings_open {
            self.refresh_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn waiting(values: &[&str]) -> Option<HashSet<String>> {
        Some(values.iter().map(|value| (*value).to_owned()).collect())
    }

    #[test]
    fn commands_that_make_work_open_a_window_when_none_is_left() {
        for id in ["new", "new-tab", "new-window", "open"] {
            assert!(menu_command_opens_window(id), "{id}");
        }
        for id in ["save", "close", "theme-dark", "open-recent:0"] {
            assert!(!menu_command_opens_window(id), "{id}");
        }
    }

    #[test]
    fn numbers_new_windows_from_two() {
        assert_eq!(next_editor_label(&labels(&["main"])), "editor-2");
    }

    #[test]
    fn reuses_a_closed_window_label() {
        assert_eq!(
            next_editor_label(&labels(&["main", "editor-2", "editor-4"])),
            "editor-3"
        );
    }

    #[test]
    fn a_command_goes_to_the_focused_window_then_main_then_any() {
        let open = labels(&["editor-2", "main", "editor-3"]);
        assert_eq!(
            front_label(Some("editor-3"), &open).as_deref(),
            Some("editor-3")
        );
        assert_eq!(front_label(Some("gone"), &open).as_deref(), Some("main"));
        assert_eq!(
            front_label(None, &labels(&["editor-3"])).as_deref(),
            Some("editor-3")
        );
        assert_eq!(front_label(Some("main"), &[]), None);
    }

    #[test]
    fn macos_keeps_running_after_its_last_window_but_an_explicit_quit_exits() {
        assert!(keeps_running_after_last_window(true, None));
        assert!(!keeps_running_after_last_window(false, None));
        assert!(!keeps_running_after_last_window(true, Some(0)));
        assert!(!keeps_running_after_last_window(false, Some(0)));
    }

    #[test]
    fn the_app_exits_only_after_every_window_agrees() {
        let mut pending = waiting(&["main", "editor-2"]);
        assert!(!record_answer(&mut pending, "main", true));
        assert_eq!(pending.as_ref().map(HashSet::len), Some(1));
        assert!(record_answer(&mut pending, "editor-2", true));
        assert_eq!(pending, None);
    }

    #[test]
    fn one_refusal_cancels_the_quit_for_every_window() {
        let mut pending = waiting(&["main", "editor-2"]);
        assert!(!record_answer(&mut pending, "main", true));
        assert!(!record_answer(&mut pending, "editor-2", false));
        assert_eq!(pending, None);
        assert!(!record_answer(&mut pending, "main", true));
    }

    #[test]
    fn an_answer_without_a_pending_quit_does_nothing() {
        let mut pending = None;
        assert!(!record_answer(&mut pending, "main", true));
    }

    #[test]
    fn a_window_that_closes_while_asked_counts_as_answered() {
        let mut pending = waiting(&["main", "editor-2"]);
        assert!(!drop_closed_window(&mut pending, "editor-3"));
        assert!(!drop_closed_window(&mut pending, "main"));
        assert!(drop_closed_window(&mut pending, "editor-2"));
        assert_eq!(pending, None);
        assert!(!drop_closed_window(&mut pending, "editor-2"));
    }
}
