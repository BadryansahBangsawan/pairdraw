//! The shell's half of split canvas views: the split commands, the pane headers and seams
//! (`ui/panes.slint`), and which pane a pointer over the canvas area belongs to.

use std::cell::Cell;

use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use super::{Shell, ToastTone, dom_key, text_or};
use crate::panes::{
    MAX_VISIBLE_CANVAS_PANES, MIN_PANE_SIZE, PaneRect, SplitDirection, SplitHandle, seam_key_step,
};
use crate::{MainWindow, Modifiers, PaneHeaderData, PaneSeamData, Panes, PointerKind};

/// A seam being dragged: its split, where the pointer started, and the split as it was.
struct SeamDrag {
    split: String,
    from: f64,
    before: f64,
    /// The split's length along the drag.
    length: f64,
}

/// What the window remembers between pane events.
#[derive(Default)]
pub(super) struct PanesUi {
    drag: Option<SeamDrag>,
}

/// Writes `rows` into the model behind `current`, keeping it (and the elements it made, one of
/// which may be under the pointer) while the number of rows stays.
fn update_rows<T: Clone + PartialEq + 'static>(
    current: &ModelRc<T>,
    rows: Vec<T>,
) -> Option<ModelRc<T>> {
    if current.row_count() != rows.len() {
        return Some(ModelRc::new(VecModel::from(rows)));
    }
    for (index, row) in rows.into_iter().enumerate() {
        if current.row_data(index).as_ref() != Some(&row) {
            current.set_row_data(index, row);
        }
    }
    None
}

impl Shell {
    /// The pane headers and seams of the document in front.
    pub fn refresh_panes(&self) {
        self.follow_comments();
        self.follow_selection_bar();
        self.show_check_preview();
        let Some(window) = self.window() else { return };
        self.follow_camera(&window);
        let ui = window.global::<Panes>();
        let app = self.app();
        let app = app.as_ref().map(|app| app.borrow());
        if let Some(app) = &app {
            super::ui5::follow_link_editor(&window, app);
        }
        let Some(app) = app.filter(|app| app.visible_pane_count() > 1) else {
            if ui.get_headers().row_count() > 0 {
                ui.set_headers(ModelRc::default());
                ui.set_seams(ModelRc::default());
                ui.set_menu_pane(slint::SharedString::new());
            }
            return;
        };
        let headers = app
            .pane_frames()
            .into_iter()
            .map(|pane| {
                let view = app.pane_view(&pane.id);
                let title = view
                    .and_then(|(page, _)| app.document.graph().node(page))
                    .map_or_else(
                        || text_or("menu", "view", "View"),
                        |page| {
                            page.name
                                .value()
                                .map(|name| name.spelled())
                                .unwrap_or_default()
                        },
                    );
                let zoom = view.map_or(1.0, |(_, viewport)| viewport.zoom);
                PaneHeaderData {
                    id: pane.id.into(),
                    initial: title.chars().take(1).collect::<String>().into(),
                    title: title.into(),
                    zoom: format!("{}%", (zoom * 100.0).round()).into(),
                    active: pane.active,
                    x: pane.frame.x as f32,
                    y: pane.frame.y as f32,
                    width: pane.frame.width as f32,
                    height: pane.frame.height as f32,
                    framed: !self.web_frame(),
                }
            })
            .collect();
        let seams = app
            .split_handles()
            .into_iter()
            .map(|seam| {
                let horizontal = seam.direction == SplitDirection::Horizontal;
                let along = |length: f64| length * seam.before / 100.0;
                PaneSeamData {
                    horizontal,
                    x: (seam.group.x
                        + if horizontal {
                            along(seam.group.width)
                        } else {
                            0.0
                        })
                    .round() as f32,
                    y: (seam.group.y
                        + if horizontal {
                            0.0
                        } else {
                            along(seam.group.height)
                        })
                    .round() as f32,
                    run: if horizontal {
                        seam.group.height
                    } else {
                        seam.group.width
                    } as f32,
                    before: seam.before as f32,
                }
            })
            .collect();
        ui.set_can_split(app.visible_pane_count() < MAX_VISIBLE_CANVAS_PANES);
        drop(app);
        if let Some(model) = update_rows(&ui.get_headers(), headers) {
            ui.set_headers(model);
        }
        if let Some(model) = update_rows(&ui.get_seams(), seams) {
            ui.set_seams(model);
        }
        let right = text_or("menu", "splitRight", "Split right");
        let down = text_or("menu", "splitDown", "Split down");
        ui.set_split_label(format!("{right} / {down}").into());
        ui.set_split_right_label(right.into());
        ui.set_split_down_label(down.into());
        ui.set_split_menu_label(text_or("menu", "splitMenu", "Split menu").into());
        ui.set_close_label(text_or("menu", "closeView", "Close view").into());
    }

    /// The active pane's canvas in the canvas area; at its origin with one pane.
    pub(super) fn active_canvas(&self) -> PaneRect {
        self.app()
            .and_then(|app| app.try_borrow().ok().map(|app| app.active_canvas()))
            .unwrap_or_default()
    }

    /// After a pane opened, closed, moved or came to the front.
    fn after_pane_change(&mut self) {
        self.workspace.borrow_mut().carry_pane_origins();
        self.refresh_panes();
        self.refresh_canvas_ui();
        self.refresh_menu();
        self.refresh_panels(false);
        self.refresh_u4();
        (self.redraw)();
    }

    /// Runs a pane change of the document in front, telling the user when it failed.
    fn change_panes(
        &mut self,
        change: impl FnOnce(&mut crate::App) -> Result<bool, String>,
    ) -> bool {
        let Some(app) = self.app() else { return false };
        self.follow_frame();
        // The canvas's place before the change is where its drawing stays.
        self.workspace.borrow_mut().carry_pane_origins();
        let result = change(&mut app.borrow_mut());
        match result {
            Ok(changed) => {
                if changed {
                    self.after_pane_change();
                }
                changed
            }
            Err(error) => {
                self.toast(&error, ToastTone::Error);
                false
            }
        }
    }

    /// `setActivePane`.
    pub fn activate_pane(&mut self, pane: &str) {
        self.bring_pane(pane);
        self.follow_play();
    }

    /// [`Self::activate_pane`] before the window follows it: a pane that plays hides the panels,
    /// which moves the canvas under a pointer event still being handled.
    fn bring_pane(&mut self, pane: &str) {
        if self
            .app()
            .is_some_and(|app| app.borrow().active_pane_id() == pane)
        {
            return;
        }
        // A menu or an edited zoom belongs to the pane that had it open.
        self.close_flyout();
        self.change_panes(|app| app.activate_pane(pane));
    }

    /// `split(direction)` of a pane's header, or of the active pane (`view-split-right`,
    /// `view-split-down`).
    pub fn split_pane(&mut self, pane: Option<&str>, direction: SplitDirection) -> bool {
        self.change_panes(|app| {
            let pane = match pane {
                Some(pane) => {
                    app.activate_pane(pane)?;
                    pane.to_owned()
                }
                None => app.active_pane_id().to_owned(),
            };
            app.split_pane(&pane, direction)
        }) && {
            self.follow_play();
            true
        }
    }

    pub fn close_pane(&mut self, pane: &str) -> bool {
        self.change_panes(|app| app.close_pane(pane)) && {
            self.follow_play();
            true
        }
    }

    fn seam(&self, index: i32) -> Option<SplitHandle> {
        let index = usize::try_from(index).ok()?;
        self.app()?.borrow().split_handles().into_iter().nth(index)
    }

    /// Moves a seam `step` percent, as far as the panes beside it allow.
    fn step_seam(&mut self, index: i32, step: f64) {
        if let Some(seam) = self.seam(index) {
            self.resize_split(&seam.split, seam.before + step);
        }
    }

    fn seam_pressed(&mut self, index: i32, at: f64) {
        let seam = self.seam(index);
        self.panes_ui.drag = seam.map(|seam| SeamDrag {
            length: match seam.direction {
                SplitDirection::Horizontal => seam.group.width,
                SplitDirection::Vertical => seam.group.height,
            },
            split: seam.split,
            from: at,
            before: seam.before,
        });
    }

    fn seam_moved(&mut self, at: f64) {
        let Some(drag) = &self.panes_ui.drag else {
            return;
        };
        if drag.length <= 0.0 {
            return;
        }
        let before = drag.before + (at - drag.from) / drag.length * 100.0;
        let split = drag.split.clone();
        self.resize_split(&split, before);
    }

    /// Moves a seam to `before` percent, no pane smaller than the splitter lets it get.
    fn resize_split(&mut self, split: &str, before: f64) {
        let before = before.clamp(MIN_PANE_SIZE, 100.0 - MIN_PANE_SIZE);
        let Some(app) = self.app() else { return };
        app.borrow_mut()
            .set_split_sizes(split, &[before, 100.0 - before]);
        self.workspace.borrow_mut().carry_pane_origins();
        self.refresh_panes();
        self.refresh_u4();
        (self.redraw)();
    }

    /// A pointer event at a point of the canvas area. A press brings its pane to the front; until
    /// the release the drag stays with it, wherever the pointer goes.
    pub fn canvas_area_pointer(
        &mut self,
        kind: PointerKind,
        x: f64,
        y: f64,
        button: u8,
        mods: Modifiers,
    ) {
        let Some(app) = self.app() else { return };
        if app.borrow().visible_pane_count() == 1 {
            self.canvas_pointer(kind, x, y, button, mods);
            return;
        }
        let over = app.borrow().pane_at(x, y);
        match (kind, over) {
            (PointerKind::Down, Some(pane)) if !pane.active => self.bring_pane(&pane.id),
            // Another pane's canvas does not follow the pointer until it is in front.
            (PointerKind::Move, Some(pane)) if !pane.active && !app.borrow().input.dragging() => {
                self.play_pointer_left();
                self.loupe_follows(None);
                return;
            }
            _ => {}
        }
        let canvas = self.active_canvas();
        self.canvas_pointer(kind, x - canvas.x, y - canvas.y, button, mods);
        if kind == PointerKind::Down {
            self.follow_play();
        }
    }

    /// The pane under a wheel or a drop at a point of the canvas area comes to the front.
    /// Returns the point in its canvas.
    pub fn activate_pane_at(&mut self, x: f64, y: f64) -> (f64, f64) {
        let over = self.app().and_then(|app| app.borrow().pane_at(x, y));
        if let Some(pane) = over.filter(|pane| !pane.active) {
            self.activate_pane(&pane.id);
        }
        let canvas = self.active_canvas();
        (x - canvas.x, y - canvas.y)
    }
}

/// Wires the canvas area's wheel, resize and pinch, and the pane headers and seams.
pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let ui = window.global::<Panes>();
    let with = {
        let weak = std::rc::Rc::downgrade(shell);
        move |run: &dyn Fn(&mut Shell)| {
            if let Some(shell) = weak.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                run(&mut shell);
            }
        }
    };
    {
        let with = with.clone();
        ui.on_activate(move |id| with(&|shell| shell.activate_pane(&id)));
    }
    {
        let with = with.clone();
        ui.on_split(move |id, down| {
            let direction = if down {
                SplitDirection::Vertical
            } else {
                SplitDirection::Horizontal
            };
            with(&|shell| {
                shell.split_pane(Some(&id), direction);
            });
        });
    }
    {
        let with = with.clone();
        ui.on_close(move |id| {
            with(&|shell| {
                shell.close_pane(&id);
            });
        });
    }
    {
        let with = with.clone();
        ui.on_seam_pressed(move |index, at| {
            with(&|shell| shell.seam_pressed(index, f64::from(at)));
        });
    }
    {
        let with = with.clone();
        ui.on_seam_moved(move |at| with(&|shell| shell.seam_moved(f64::from(at))));
    }
    {
        let with = with.clone();
        ui.on_seam_released(move || with(&|shell| shell.panes_ui.drag = None));
    }
    {
        let with = with.clone();
        window.on_scroll(move |x, y, dx, dy, control, meta, shift| {
            with(&|shell| {
                let area = (f64::from(x), f64::from(y));
                let (x, y) = shell.activate_pane_at(area.0, area.1);
                let delta = (-f64::from(dx), -f64::from(dy));
                // A stage behind another pane scrolls its own frames once it is in front.
                if !control && !meta && shell.play_wheel(area.0, area.1, delta, shift) {
                    return;
                }
                shell.apply_wheel_preferences();
                if let Some(app) = shell.app() {
                    #[cfg(target_os = "windows")]
                    app.borrow_mut().wheel_turned(
                        (x, y),
                        f64::from(dx),
                        f64::from(dy),
                        (control, meta, shift),
                    );
                    #[cfg(not(target_os = "windows"))]
                    app.borrow_mut().scroll_event(
                        x,
                        y,
                        f64::from(dx),
                        f64::from(dy),
                        control,
                        meta,
                        shift,
                    );
                    shell.refresh_panes();
                    shell.refresh_canvas_editors();
                    shell.refresh_loupe();
                    (shell.redraw)();
                }
            });
        });
    }
    {
        let with = with.clone();
        window.on_gesture_started(move || {
            with(&|shell| {
                shell.apply_wheel_preferences();
                if let Some(app) = shell.app() {
                    app.borrow_mut().gesture_started();
                }
            });
        });
    }
    {
        let with = with.clone();
        window.on_gesture_updated(move |scale, x, y| {
            with(&|shell| {
                let canvas = shell.active_canvas();
                if let Some(app) = shell.app() {
                    app.borrow_mut().gesture_updated(
                        f64::from(scale),
                        f64::from(x) - canvas.x,
                        f64::from(y) - canvas.y,
                    );
                    shell.refresh_panes();
                    shell.refresh_canvas_editors();
                    shell.refresh_loupe();
                    (shell.redraw)();
                }
            });
        });
    }
    {
        let with = with.clone();
        window.on_gesture_ended(move || {
            with(&|shell| {
                if let Some(app) = shell.app() {
                    app.borrow_mut().gesture_ended();
                }
            });
        });
    }
    {
        let workspace = std::rc::Rc::downgrade(&shell.borrow().workspace);
        let with = with.clone();
        window.on_resized(move |width, height| {
            if let Some(workspace) = workspace.upgrade() {
                workspace
                    .borrow_mut()
                    .set_canvas_size(f64::from(width), f64::from(height));
            }
            with(&|shell| {
                shell.follow_window_size();
                shell.workspace.borrow_mut().carry_pane_origins();
                shell.refresh_panes();
            });
        });
    }
    {
        let with = with.clone();
        ui.on_seam_stepped(move |index, step| {
            with(&|shell| shell.step_seam(index, f64::from(step)));
        });
    }
    ui.on_seam_key(move |index, text, shift| {
        let step = Cell::new(None);
        with(&|shell| {
            let seam = shell.seam(index);
            step.set(seam.and_then(|seam| seam_key_step(&dom_key(&text), shift, seam.direction)));
            if let Some(step) = step.get().filter(|step| *step != 0.0) {
                shell.step_seam(index, step);
            }
        });
        step.get().is_some()
    });
}
