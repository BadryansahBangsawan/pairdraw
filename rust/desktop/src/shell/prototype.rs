//! Prototyping in the native app: the design panel's section and play on the canvas
//! (`src/components/properties/prototype/`, `src/app/editor/prototype/`).

pub mod draw;
mod fields;
pub mod islands;
pub mod play;
mod preview;
mod section;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

pub(super) use preview::apply_labels;
pub(super) use section::{commit, menu, pick};

use super::Shell;
use crate::{App, MainWindow};

/// The shell's side of prototyping.
pub struct PrototypeUi {
    section: section::PrototypeSection,
    /// Play's clock starts with the shell.
    started: Instant,
    /// A test's own time, in milliseconds.
    clock: Cell<Option<f64>>,
    /// A test's own answer to whether the system asks for less motion.
    less_motion: Cell<Option<bool>>,
    /// The document whose stage the window shows.
    shown: RefCell<Weak<RefCell<App>>>,
    /// Counts the timers set for play, so that only the last one runs.
    wake: Cell<u64>,
    /// A press that pans the canvas under the stage (the middle button, or the Hand tool).
    panning: Cell<bool>,
    /// The last field that asked for the keyboard; `None` while the canvas has it.
    field: Cell<Option<u64>>,
}

impl Default for PrototypeUi {
    fn default() -> Self {
        PrototypeUi {
            section: section::PrototypeSection::default(),
            started: Instant::now(),
            clock: Cell::new(None),
            less_motion: Cell::new(None),
            shown: RefCell::default(),
            wake: Cell::new(0),
            panning: Cell::new(false),
            field: Cell::new(None),
        }
    }
}

impl PrototypeUi {
    pub(super) fn refresh(&self, window: &MainWindow, app: Option<&App>) {
        self.section.refresh(window, app);
    }

    fn less_motion(&self) -> bool {
        self.less_motion
            .get()
            .unwrap_or_else(system_wants_less_motion)
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    section::install(window, shell);
    preview::install(window, shell);
}

/// `prefers-reduced-motion: reduce`, read when play needs it, as the setting can change meanwhile.
#[cfg(target_os = "macos")]
fn system_wants_less_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
fn system_wants_less_motion() -> bool {
    crate::system::wants_less_motion()
}
