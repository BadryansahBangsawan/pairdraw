//! Files dragged onto a window from outside the app.
//!
//! winit reports the files, one event each, but not where the pointer is, and sends nothing while
//! the drag moves. The pointer is read from the system instead, a few times a second.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::Duration;

use pairdraw_desktop::MainWindow;
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::shell::windows::when_free;
use slint::winit_030::{WinitWindowAccessor as _, winit};
use slint::{ComponentHandle as _, Timer, TimerMode};

const LOOK_EVERY: Duration = Duration::from_millis(50);

#[derive(Default)]
struct Files {
    hovered: Vec<PathBuf>,
    dropped: Vec<PathBuf>,
}

pub struct FileDrag {
    window: slint::Weak<MainWindow>,
    shell: Weak<RefCell<Shell>>,
    files: Rc<RefCell<Files>>,
    looking: Rc<Timer>,
}

impl FileDrag {
    pub fn new(window: slint::Weak<MainWindow>, shell: Weak<RefCell<Shell>>) -> Self {
        Self {
            window,
            shell,
            files: Rc::default(),
            looking: Rc::default(),
        }
    }

    pub fn event(&self, event: &winit::event::WindowEvent) {
        match event {
            winit::event::WindowEvent::HoveredFile(path) => {
                self.files.borrow_mut().hovered.push(path.clone());
                if !self.looking.running() {
                    self.look();
                }
            }
            winit::event::WindowEvent::HoveredFileCancelled => {
                self.looking.stop();
                *self.files.borrow_mut() = Files::default();
                if let Some(shell) = self.shell.upgrade() {
                    let mut shell = shell.borrow_mut();
                    shell.files_drag_ended();
                    shell.canvas_files_drag_ended();
                }
            }
            winit::event::WindowEvent::DroppedFile(path) => {
                self.looking.stop();
                let mut files = self.files.borrow_mut();
                files.dropped.push(path.clone());
                if files.dropped.len() == 1 {
                    self.drop_all();
                }
            }
            _ => {}
        }
    }

    /// Follows the pointer while the files are over the window.
    fn look(&self) {
        let (window, shell) = (self.window.clone(), Weak::clone(&self.shell));
        let files = Rc::clone(&self.files);
        self.looking
            .start(TimerMode::Repeated, LOOK_EVERY, move || {
                if let (Some(window), Some(shell)) = (window.upgrade(), shell.upgrade()) {
                    let at = pointer(&window);
                    let Ok(mut shell) = shell.try_borrow_mut() else {
                        return;
                    };
                    shell.files_dragged(&files.borrow().hovered, at);
                    shell.canvas_files_dragged(at);
                }
            });
    }

    /// The files of one drop come as events of their own, one after the other: takes them once
    /// they are all here.
    fn drop_all(&self) {
        let (window, shell) = (self.window.clone(), Weak::clone(&self.shell));
        let files = Rc::clone(&self.files);
        Timer::single_shot(Duration::ZERO, move || {
            let dropped = std::mem::take(&mut *files.borrow_mut()).dropped;
            if let Some(window) = window.upgrade() {
                let at = pointer(&window);
                when_free(shell, move |shell| {
                    // What the image well leaves goes to the canvas.
                    let left = shell.files_dropped(&dropped, at);
                    shell.canvas_files_dropped(&left, at);
                });
            }
        });
    }
}

/// The pointer in the window, in logical pixels.
#[cfg(target_os = "macos")]
fn pointer(window: &MainWindow) -> Option<(f32, f32)> {
    window
        .window()
        .with_winit_window(|window| {
            let primary = window.primary_monitor()?;
            let height = primary
                .size()
                .to_logical::<f64>(primary.scale_factor())
                .height;
            let origin = window
                .inner_position()
                .ok()?
                .to_logical::<f64>(window.scale_factor());
            // AppKit counts up from the bottom of the primary display.
            let mouse = objc2_app_kit::NSEvent::mouseLocation();
            Some((
                (mouse.x - origin.x) as f32,
                (height - mouse.y - origin.y) as f32,
            ))
        })
        .flatten()
}

#[cfg(not(target_os = "macos"))]
fn pointer(window: &MainWindow) -> Option<(f32, f32)> {
    window
        .window()
        .with_winit_window(|window| {
            let (x, y) = pairdraw_desktop::system::pointer(window)?;
            let scale = window.scale_factor();
            Some(((x / scale) as f32, (y / scale) as f32))
        })
        .flatten()
}
