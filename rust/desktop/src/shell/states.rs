//! What the window says about itself: a large document still opening (`PreparationOverlay.vue`), a
//! canvas that could not start (`EditorCanvas.vue`), the wide-gamut notice
//! (`ColorSpaceBanner.vue`) and the About window.

use std::time::Duration;

use slint::ComponentHandle as _;

use super::language::native;
use super::{Shell, ToastTone, text_or};
use crate::{MainWindow, StatesUi};

/// From this size on a file takes long enough to read that the window says what it is doing.
const LARGE_FILE_BYTES: u64 = 1024 * 1024;
/// Time for the window to draw the loading screen before the document is read.
const LOADING_FRAME: Duration = Duration::from_millis(50);
/// `storage-key` of `ColorSpaceBanner.vue`.
const NOTICE_STORAGE_KEY: &str = "wide-gamut-banner-dismissed";

fn notification(key: &str, fallback: &str) -> String {
    text_or("notifications", key, fallback)
}

impl Shell {
    /// Whether large files open behind the loading screen. The app's windows turn it on; tools
    /// and tests that read the document at once leave it off.
    pub fn set_loading_screen(&mut self, on: bool) {
        self.loading_screen = on;
    }

    pub(super) fn opens_slowly(&self, path: &str) -> bool {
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
        slint::Timer::single_shot(LOADING_FRAME, move || {
            if let Some(shell) = shell.upgrade() {
                shell
                    .borrow_mut()
                    .finish_loading(&tab, &path, recent.as_deref());
            }
        });
        Ok(())
    }

    fn finish_loading(&mut self, tab: &str, path: &str, recent: Option<&str>) {
        let opened = self.workspace.borrow_mut().finish_loading(tab, path);
        match opened {
            // The tab was closed meanwhile.
            None => {}
            Some(Ok(())) => {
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
                    None => self.toast(&error, ToastTone::Error),
                }
                self.after_tab_change();
            }
        }
    }

    /// The loading screen and the notice of the document in front.
    pub(super) fn refresh_states(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<StatesUi>();
        let workspace = self.workspace.borrow();
        ui.set_loading(workspace.is_loading(workspace.registry.active_tab_id()));
        // The canvas is always drawn in sRGB here, whatever the display shows.
        let wide = workspace.active_app().is_some_and(|app| {
            app.try_borrow().is_ok_and(|app| {
                String::from_utf16_lossy(&app.document.graph().document_color_space.0)
                    == "display-p3"
            })
        });
        ui.set_notice(wide && workspace.stored(NOTICE_STORAGE_KEY).as_deref() != Some("true"));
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
    ui.on_about_closed(move || with(&|s| s.close_about()));
}
