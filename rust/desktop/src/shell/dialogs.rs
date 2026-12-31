//! Asking for a file with a dialog of the system.
//!
//! On a Mac the dialog runs a loop of its own, in which Slint's display clock goes on: timers fire, change handlers
//! run and the window is drawn, all of which borrow the shell, the documents and the workspace. So nothing of the app
//! is borrowed while a dialog is open: [`Shell::ask_dialog`] only notes the question, the dialog opens in a turn of the event
//! loop of its own, and what follows the answer is handed over with the question.
//!
//! On Linux and Windows the call that shows a dialog holds its thread or keeps the app's events back, so there it is
//! made on a thread of its own ([`FilePicker::elsewhere`]) and the window goes on: it draws, and answers agents. The
//! person still answers the dialog first: it stays above the window that asked, and [`keeps_out`] holds back what they
//! do to the app. A Mac shows dialogs on the first thread only.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use slint::ComponentHandle as _;
use slint::winit_030::WinitWindowAccessor as _;
use slint::winit_030::winit::event::{TouchPhase, WindowEvent};

use super::windows::{self, when_free};
use super::{FilePicker, Shell};
use crate::App;

/// What a dialog asks for.
pub(super) enum Ask {
    /// A document to open.
    Document,
    Image,
    Images,
    Save(String),
    /// A name and the folder the dialog opens in.
    SaveDocument(String, Option<PathBuf>),
    Folder,
    TokenFiles,
    Css,
    Export {
        name: String,
        label: String,
        extension: String,
    },
}

impl Ask {
    fn put(&self, picker: &mut dyn FilePicker) -> Vec<String> {
        let one = match self {
            Ask::Document => picker.pick_open(),
            Ask::Image => picker.pick_image(),
            Ask::Images => return picker.pick_images(),
            Ask::Save(name) => picker.pick_save(name),
            Ask::SaveDocument(name, folder) => picker.pick_save_document(name, folder.as_deref()),
            Ask::Folder => picker.pick_folder(),
            Ask::TokenFiles => return picker.pick_token_files(),
            Ask::Css => picker.pick_css(),
            Ask::Export {
                name,
                label,
                extension,
            } => picker.pick_export(name, label, extension),
        };
        one.into_iter().collect()
    }
}

/// What follows the answer.
type Then = Box<dyn FnOnce(&mut Shell, Vec<String>)>;

struct Asked {
    shell: Weak<RefCell<Shell>>,
    picker: Box<dyn FilePicker>,
    ask: Ask,
    then: Then,
}

/// The dialog that is open on a thread of its own: who asked, what follows, and that it is open.
type Elsewhere = (Weak<RefCell<Shell>>, Then, Open);

/// The answer of a dialog on another thread, told also when that thread dies.
struct Answer(Vec<String>);

impl Drop for Answer {
    fn drop(&mut self) {
        let answer = std::mem::take(&mut self.0);
        let _ = slint::invoke_from_event_loop(move || {
            let Some((shell, then, open)) = ELSEWHERE.take() else {
                return;
            };
            drop(open);
            go_on(shell, then, answer);
        });
    }
}

thread_local! {
    static ELSEWHERE: RefCell<Option<Elsewhere>> = const { RefCell::new(None) };
    /// The questions no dialog was opened for yet. One dialog is open at a time, whatever window asks.
    static WAITING: RefCell<VecDeque<Asked>> = const { RefCell::new(VecDeque::new()) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

/// A dialog is open.
struct Open;

impl Open {
    fn begin() -> Self {
        OPEN.set(true);
        // The loop of the dialog delivers no agent's call, but its timers fire.
        super::calls::keep_looking();
        Self
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        OPEN.set(false);
    }
}

/// Whether a dialog of the system is open or about to open: what ends the app or a window waits for its answer.
pub fn dialog_open() -> bool {
    OPEN.get() || WAITING.with_borrow(|waiting| !waiting.is_empty())
}

fn show_soon() {
    if let Err(error) = slint::invoke_from_event_loop(show_next) {
        // Only after the event loop ended.
        eprintln!("No dialog could open: {error}");
        WAITING.with_borrow_mut(VecDeque::clear);
    }
}

/// Opens the dialog asked for first, and goes on with its answer.
fn show_next() {
    if OPEN.get() {
        return;
    }
    let Some(mut asked) = WAITING.with_borrow_mut(VecDeque::pop_front) else {
        return;
    };
    let open = Open::begin();
    if let Some(mut picker) = asked.picker.elsewhere(dialog_of(&asked.shell)) {
        ELSEWHERE.set(Some((asked.shell, asked.then, open)));
        let (ask, locale) = (asked.ask, super::locale());
        let empty = Answer(Vec::new());
        // Without a thread the answer drops, as when the person cancels.
        let _ = std::thread::Builder::new()
            .name("pairdraw-dialog".to_owned())
            .spawn(move || {
                super::set_locale(&locale);
                let mut answer = empty;
                answer.0 = ask.put(&mut *picker);
            });
        return;
    }
    let answer = asked.ask.put(&mut *asked.picker);
    drop(open);
    go_on(asked.shell, asked.then, answer);
}

/// A dialog that belongs to the window of `shell`. Wayland's own windows have no name the system's dialog knows.
fn dialog_of(shell: &Weak<RefCell<Shell>>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    let window = shell.upgrade().and_then(|shell| {
        let mut windows = windows::all().into_iter();
        windows.find(|window| Rc::ptr_eq(&window.shell, &shell))
    });
    window
        .and_then(|window| {
            let window = window.window.window();
            window.with_winit_window(|winit| dialog.clone().set_parent(winit))
        })
        .unwrap_or(dialog)
}

/// Whether `event` is held back from the app: what a person starts while a dialog of the system is open, in any window.
/// Before dialogs had their own thread nothing reached the app; now the system disables the window that asked only on
/// Windows. The end of what was started before goes through, and so does what the system tells of the window.
pub fn keeps_out(event: &WindowEvent) -> bool {
    let starts = match event {
        WindowEvent::KeyboardInput { event, .. } => event.state.is_pressed(),
        WindowEvent::MouseInput { state, .. } => state.is_pressed(),
        WindowEvent::Touch(touch) => touch.phase == TouchPhase::Started,
        WindowEvent::MouseWheel { .. }
        | WindowEvent::PinchGesture { .. }
        | WindowEvent::Ime(_)
        | WindowEvent::HoveredFile(_)
        | WindowEvent::DroppedFile(_)
        | WindowEvent::CloseRequested => true,
        _ => false,
    };
    starts && dialog_open()
}

fn go_on(shell: Weak<RefCell<Shell>>, then: Then, answer: Vec<String>) {
    when_free(shell, |shell| then(shell, answer));
    if WAITING.with_borrow(|waiting| !waiting.is_empty()) {
        show_soon();
    }
}

impl Shell {
    /// Asks with a dialog and goes on with `then`, whose answer is empty when the person cancels. A picker without a
    /// dialog answers at once and `then` has run when this returns, with its result; with a dialog there is none yet.
    pub(super) fn ask_dialog<R>(
        &mut self,
        ask: Ask,
        then: impl FnOnce(&mut Shell, Vec<String>) -> R + 'static,
    ) -> Option<R> {
        let Some(picker) = self.file_picker.dialog() else {
            let answer = ask.put(&mut *self.file_picker);
            return Some(then(self, answer));
        };
        WAITING.with_borrow_mut(|waiting| {
            waiting.push_back(Asked {
                shell: Weak::clone(&self.self_ref),
                picker,
                ask,
                then: Box::new(move |shell, answer| _ = then(shell, answer)),
            });
        });
        show_soon();
        None
    }

    /// [`Shell::ask_dialog`] for one path, of which nothing follows when the person cancels.
    pub(super) fn ask_path(&mut self, ask: Ask, then: impl FnOnce(&mut Shell, String) + 'static) {
        self.ask_dialog(ask, |shell, answer| {
            if let Some(path) = answer.into_iter().next() {
                then(shell, path);
            }
        });
    }

    /// Before an answer is used for the document it was asked for: its tab comes to the front again if another took its
    /// place while the dialog was open. False when the document was closed.
    pub(super) fn back_to(&mut self, app: &Rc<RefCell<App>>) -> bool {
        if self.app().is_some_and(|front| Rc::ptr_eq(&front, app)) {
            return true;
        }
        let tabs = self.workspace.borrow().document_tabs();
        let Some((tab, ..)) = tabs.into_iter().find(|(_, _, open)| Rc::ptr_eq(open, app)) else {
            return false;
        };
        self.select_tab(&tab);
        true
    }
}
