//! The frame of the window (`ui/frame.slint`): the canvas fills it, and the panels, islands and the dock float over
//! it. What they leave free is where "Fit", "Zoom to selection" and split views put things.

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle as _;

use super::Shell;
use super::commands::sync_canvas_size;
use crate::panes::PaneRect;
use crate::{App, Frame, MainWindow, SideLayout};

/// Under this width the panels do not stand beside the canvas.
const NARROW: f64 = 1100.0;
/// The rail or the round button of a folded panel.
const RAIL: f64 = 48.0;

/// How much each side of the canvas is taken by what floats there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What a window `width` wide keeps clear of: `left` and `right` are the cards that stand open.
pub fn frame_insets(width: f64, left: Option<f64>, right: Option<f64>) -> Insets {
    if width < NARROW {
        return Insets {
            left: 72.0,
            top: 72.0,
            right: 72.0,
            bottom: 76.0,
        };
    }
    let side = |card: Option<f64>| 32.0 + card.unwrap_or(RAIL);
    Insets {
        left: side(left),
        top: 78.0,
        right: side(right),
        bottom: 82.0,
    }
}

impl Insets {
    /// What of it reaches into a pane that covers `pane` of the canvas area `area`.
    fn within(self, pane: PaneRect, area: (f64, f64)) -> Insets {
        let reach = |taken: f64, gap: f64| (taken - gap).ceil().max(0.0);
        Insets {
            left: reach(self.left, pane.x),
            top: reach(self.top, pane.y),
            right: reach(self.right, area.0 - pane.x - pane.width),
            bottom: reach(self.bottom, area.1 - pane.y - pane.height),
        }
    }
}

impl Shell {
    /// The canvas stands where the web app has it (`MainWindow.web-frame`), for its recorded flows.
    pub fn use_web_frame(&mut self) {
        if let Some(window) = self.window() {
            window.set_web_frame(true);
        }
        self.commands.borrow_mut().web_frame = true;
        if let Some(app) = self.app() {
            app.borrow_mut().unframe_panes();
        }
        sync_canvas_size(self);
    }

    pub(super) fn web_frame(&self) -> bool {
        self.commands.borrow().web_frame
    }

    fn insets(&self) -> Insets {
        let Some(window) = self.window() else {
            return Insets::default();
        };
        let frame = window.global::<Frame>();
        let side = window.global::<SideLayout>();
        let card = |open: bool, width: f32| open.then_some(f64::from(width));
        let taken = frame_insets(
            f64::from(window.get_canvas_width()),
            card(frame.get_left_open(), side.get_sidebar_width() - 10.0),
            card(frame.get_right_open(), frame.get_right_card()),
        );
        // The rulers push away what stands at their edges.
        let ruler = f64::from(frame.get_ruler());
        Insets {
            left: taken.left + ruler,
            top: taken.top + ruler,
            ..taken
        }
    }

    /// What the active pane keeps clear of, nothing while the interface is hidden.
    pub(super) fn visible_insets(&self, app: &App) -> Insets {
        if !super::commands::chrome_shown(self) {
            return Insets::default();
        }
        let area = app.canvas_area();
        if self.web_frame() {
            // `DesktopToolbar` left-3 + 42px dock, `ZoomDropdown` right-3 + 59px pill, bottom-3 + 30px
            // (`chrome-insets.ts`, measured on the TS canvas).
            let web = Insets {
                left: 54.0,
                top: 0.0,
                right: 71.0,
                bottom: 42.0,
            };
            if app.visible_pane_count() == 1 {
                return web;
            }
            return web.within(app.active_canvas(), area);
        }
        self.insets().within(app.active_canvas(), area)
    }

    /// The document in front follows the frame: where split views share the window, and the fit of a view that nobody
    /// has moved since it opened.
    pub(super) fn follow_frame(&self) {
        self.frame_document(false);
    }

    /// [`Self::follow_frame`] for a window that was just built.
    pub fn refresh_frame(&self) {
        self.frame_document(false);
    }

    /// The same after the window got another size.
    pub(super) fn follow_window_size(&self) {
        self.frame_document(true);
    }

    fn frame_document(&self, resized: bool) {
        if self.web_frame() {
            return;
        }
        let Some(app) = self.app() else { return };
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        if !app.playing() && app.visible_pane_count() == 1 && app.wants_fit(resized) {
            super::commands::zoom_to_fit(self, &mut app);
            app.fitted();
        }
        let taken = if super::commands::chrome_shown(self) {
            let taken = self.insets();
            // Between panes and panels stands one gap, not the two of a free canvas.
            Insets {
                left: taken.left - if taken.left > 80.0 { 8.0 } else { 0.0 },
                right: taken.right - if taken.right > 80.0 { 8.0 } else { 0.0 },
                ..taken
            }
        } else {
            Insets {
                left: 16.0,
                top: 78.0,
                right: 16.0,
                bottom: 16.0,
            }
        };
        let (width, height) = app.canvas_area();
        app.frame_panes(PaneRect {
            x: taken.left,
            y: taken.top,
            width: (width - taken.left - taken.right).max(1.0),
            height: (height - taken.top - taken.bottom).max(1.0),
        });
    }

    /// The camera of the pane in front, for what is drawn over the canvas (`Frame.zoom`).
    pub(super) fn follow_camera(&self, window: &MainWindow) {
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let canvas = app.active_canvas();
        let frame = window.global::<Frame>();
        frame.set_zoom(app.viewport.zoom as f32);
        super::sh::show_zoom(&window.global::<crate::SH>(), app.viewport.zoom);
        frame.set_pan_x(window.get_canvas_x() + (canvas.x + app.viewport.pan_x) as f32);
        frame.set_pan_y(window.get_canvas_y() + (canvas.y + app.viewport.pan_y) as f32);
        drop(app);
        self.agents_follow_camera(window);
    }

    /// The mode of the dock: "design", "prototype" or "code".
    pub fn choose_mode(&mut self, mode: &str) {
        let mode = match mode {
            "prototype" | "code" => mode,
            _ => "design",
        };
        self.set_properties_tab(if mode == "code" { "code" } else { "design" });
        if let Some(window) = self.window() {
            window.global::<Frame>().set_mode(mode.into());
        }
        self.show_properties();
        self.follow_frame();
        self.refresh_panes();
        (self.redraw)();
    }

    /// The dock shows Code while the properties show it, however they came to.
    pub(super) fn mode_follows_tab(&self, window: &MainWindow) {
        let frame = window.global::<Frame>();
        if self.u6.properties_tab == "code" {
            frame.set_mode("code".into());
        } else if frame.get_mode() == "code" {
            frame.set_mode("design".into());
        }
    }

    pub fn mode(&self) -> String {
        self.window().map_or_else(
            || "design".to_owned(),
            |window| window.global::<Frame>().get_mode().to_string(),
        )
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let frame = window.global::<Frame>();
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    {
        let with = with.clone();
        frame.on_app_menu(move |x, y, size| with(&|shell| shell.open_app_menu(x, y, size)));
    }
    {
        let with = with.clone();
        frame.on_choose_mode(move |mode| with(&|shell| shell.choose_mode(&mode)));
    }
    {
        let with = with.clone();
        frame.on_toggle_left(move || with(&|shell| shell.toggle_left()));
    }
    {
        let with = with.clone();
        frame.on_toggle_right(move || with(&|shell| shell.toggle_right()));
    }
    {
        let with = with.clone();
        frame.on_right_came(move || with(&|shell| shell.properties_came()));
    }
    {
        let with = with.clone();
        frame.on_right_drag(move |width| with(&|shell| shell.resize_properties(f64::from(width))));
    }
    {
        let with = with.clone();
        frame
            .on_right_step(move |percent| with(&|shell| shell.step_properties(f64::from(percent))));
    }
    window.on_search(move || with(&Shell::open_palette));
}

#[cfg(test)]
mod tests {
    use super::{Insets, frame_insets};
    use crate::panes::PaneRect;

    #[test]
    fn open_panels_take_their_width_and_folded_ones_a_rail() {
        let both = frame_insets(1440.0, Some(256.0), Some(264.0));
        assert_eq!((both.left, both.right), (288.0, 296.0));
        assert_eq!((both.top, both.bottom), (78.0, 82.0));
        let folded = frame_insets(1440.0, None, Some(420.0));
        assert_eq!((folded.left, folded.right), (80.0, 452.0));
    }

    #[test]
    fn a_narrow_window_keeps_clear_of_its_buttons_alone() {
        let open = frame_insets(900.0, Some(256.0), Some(264.0));
        assert_eq!(open, frame_insets(900.0, None, None));
        assert_eq!(
            (open.left, open.right, open.top, open.bottom),
            (72.0, 72.0, 72.0, 76.0)
        );
    }

    #[test]
    fn a_pane_away_from_an_edge_keeps_clear_of_what_reaches_it() {
        let all = Insets {
            left: 288.0,
            top: 78.0,
            right: 296.0,
            bottom: 82.0,
        };
        let pane = PaneRect {
            x: 280.0,
            y: 78.0,
            width: 400.0,
            height: 740.0,
        };
        let within = all.within(pane, (1440.0, 900.0));
        assert_eq!(
            within,
            Insets {
                left: 8.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0
            }
        );
        let whole = PaneRect {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
        assert_eq!(all.within(whole, (1440.0, 900.0)), all);
    }
}
