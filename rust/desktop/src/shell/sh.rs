//! Cross-screen shell parity handlers (lane SH):
//! - Bottom-right Zoom dropdown pill (`ZoomDropdown.vue`)
//! - Keyboard shortcut sheet (`ShortcutSheet.vue`, `src/app/shell/keyboard/sheet.ts`)

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::keymap::in_words;
use super::{Shell, text_or};
use crate::{MainWindow, SH, ShortcutGroupData, ShortcutRowData};

/// Shell-owned state for lane SH controls.
pub struct ShUiState {
    pub zoom_open: bool,
    pub zoom_editing: bool,
    pub zoom_input: String,
    pub shortcuts_open: bool,
    pub shortcuts_query: String,
}

impl Default for ShUiState {
    fn default() -> Self {
        Self {
            zoom_open: false,
            zoom_editing: false,
            zoom_input: "100".to_owned(),
            shortcuts_open: false,
            shortcuts_query: String::new(),
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let sh = window.global::<SH>();
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade() {
            f(&mut shell.borrow_mut());
        }
    };
    {
        let with = with.clone();
        sh.on_zoom_toggle(move || with(&|s| s.sh_zoom_toggle()));
    }
    {
        let with = with.clone();
        sh.on_zoom_close(move || with(&|s| s.sh_zoom_close()));
    }
    {
        let with = with.clone();
        sh.on_zoom_start_edit(move || with(&|s| s.sh_zoom_start_edit()));
    }
    {
        let with = with.clone();
        sh.on_zoom_commit_edit(move |text| with(&|s| s.sh_zoom_commit_edit(&text)));
    }
    {
        let with = with.clone();
        sh.on_zoom_cancel_edit(move || with(&|s| s.sh_zoom_cancel_edit()));
    }
    {
        let with = with.clone();
        sh.on_zoom_action(move |action| with(&|s| s.sh_zoom_action(&action)));
    }
    {
        let with = with.clone();
        sh.on_shortcuts_toggle(move || with(&|s| s.sh_shortcuts_toggle()));
    }
    {
        let with = with.clone();
        sh.on_shortcuts_close(move || with(&|s| s.sh_shortcuts_close()));
    }
    {
        let with = with.clone();
        sh.on_shortcuts_query_edited(move |q| with(&|s| s.sh_shortcuts_query_edited(&q)));
    }
}

fn sheet_group(section: &ui_commands::ShortcutSheetSection) -> ShortcutGroupData {
    let rows: Vec<ShortcutRowData> = section
        .entries
        .iter()
        .map(|entry| {
            let mut keys: Vec<SharedString> = Vec::new();
            for caps in ui_commands::shortcut_key_groups(&entry.shortcut) {
                if !keys.is_empty() {
                    keys.push(",".into());
                }
                keys.extend(caps.iter().map(|cap| SharedString::from(in_words(cap))));
            }
            ShortcutRowData {
                id: entry.id.as_str().into(),
                label: entry.label.as_str().into(),
                keys: ModelRc::new(VecModel::from(keys)),
                spoken: in_words(&entry.shortcut).into(),
            }
        })
        .collect();
    ShortcutGroupData {
        id: section.id.as_str().into(),
        label: section.label.as_str().into(),
        rows: ModelRc::new(VecModel::from(rows)),
    }
}

/// The zoom as the pill and its menu say it.
pub(super) fn show_zoom(sh: &SH, zoom: f64) {
    let preset = if (zoom - 0.5).abs() < 0.005 {
        1
    } else if (zoom - 1.0).abs() < 0.005 {
        2
    } else if (zoom - 2.0).abs() < 0.005 {
        3
    } else {
        0
    };
    sh.set_zoom_percent((zoom * 100.0).round() as i32);
    sh.set_zoom_preset(preset);
}

impl Shell {
    /// Closes open lane SH overlays on Escape without clearing canvas selection.
    pub(super) fn escape_sh_overlay(&mut self) -> bool {
        let mut st = self.sh.borrow_mut();
        if st.zoom_editing {
            st.zoom_editing = false;
            drop(st);
            self.refresh_sh_zoom();
            return true;
        }
        if st.zoom_open {
            st.zoom_open = false;
            drop(st);
            self.refresh_sh_zoom();
            return true;
        }
        if st.shortcuts_open {
            st.shortcuts_open = false;
            drop(st);
            self.refresh_sh_shortcuts();
            return true;
        }
        false
    }

    pub fn refresh_sh_zoom(&self) {
        self.refresh_panes();
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let st = self.sh.borrow();
        let (zoom, show_rulers, show_pixel_grid) = match self.app() {
            Some(app) => {
                let app = app.borrow();
                (app.viewport.zoom, app.show_rulers, app.show_pixel_grid)
            }
            None => (1.0, false, true),
        };
        show_zoom(&sh, zoom);
        sh.set_zoom_open(st.zoom_open);
        sh.set_zoom_editing(st.zoom_editing);
        sh.set_zoom_input(st.zoom_input.as_str().into());
        sh.set_show_rulers(show_rulers);
        sh.set_show_pixel_grid(show_pixel_grid);
        sh.set_show_comments(self.comments_on_canvas());
    }

    pub fn refresh_sh_shortcuts(&self) {
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let st = self.sh.borrow();
        sh.set_shortcuts_open(st.shortcuts_open);
        sh.set_shortcuts_query(st.shortcuts_query.as_str().into());
        if st.shortcuts_open {
            let label = |key: &str, english: &str| {
                SharedString::from(text_or("commands", key, english).as_str())
            };
            sh.set_shortcuts_title(label("shortcutSheet", "Keyboard shortcuts"));
            sh.set_shortcuts_description(label(
                "shortcutSheetDescription",
                "Keys that work while the canvas has focus.",
            ));
            sh.set_shortcuts_search(label("shortcutSheetSearch", "Search shortcuts"));
            sh.set_shortcuts_empty(label("shortcutSheetEmpty", "No shortcuts found."));
            sh.set_shortcuts_close_label(text_or("common", "close", "Close").as_str().into());
            let shown =
                ui_commands::filter_shortcut_sheet(&self.shortcut_sections(), &st.shortcuts_query);
            let groups: Vec<ShortcutGroupData> = shown.iter().map(sheet_group).collect();
            sh.set_shortcuts_groups(ModelRc::new(VecModel::from(groups)));
        }
    }

    /// The value still in the menu's field. Closing the menu keeps it, as leaving the field does in
    /// the web app (`ZoomDropdown.vue`, `commitInput` on blur).
    fn sh_zoom_typed(&self) -> Option<String> {
        if !self.sh.borrow().zoom_editing {
            return None;
        }
        Some(self.window()?.global::<SH>().get_zoom_input().into())
    }

    fn sh_zoom_toggle(&mut self) {
        if let Some(typed) = self.sh_zoom_typed() {
            self.sh_zoom_commit_edit(&typed);
            return;
        }
        let mut st = self.sh.borrow_mut();
        st.zoom_open = !st.zoom_open;
        if !st.zoom_open {
            st.zoom_editing = false;
        }
        drop(st);
        self.refresh_sh_zoom();
    }

    pub fn sh_zoom_close(&mut self) {
        if let Some(typed) = self.sh_zoom_typed() {
            self.sh_zoom_commit_edit(&typed);
            return;
        }
        let mut st = self.sh.borrow_mut();
        if !st.zoom_open && !st.zoom_editing {
            return;
        }
        st.zoom_open = false;
        st.zoom_editing = false;
        drop(st);
        self.refresh_sh_zoom();
    }

    fn sh_zoom_start_edit(&mut self) {
        let pct = self.app().map_or(100, |app| {
            (app.borrow().viewport.zoom * 100.0).round() as i32
        });
        let mut st = self.sh.borrow_mut();
        st.zoom_editing = true;
        st.zoom_input = pct.to_string();
        drop(st);
        self.refresh_sh_zoom();
    }

    fn sh_zoom_commit_edit(&mut self, text: &str) {
        let cleaned = text.trim().trim_end_matches('%').trim();
        if let Ok(parsed) = cleaned.parse::<f64>()
            && parsed.is_finite()
            && parsed > 0.0
        {
            let target = (parsed / 100.0).clamp(0.01, 256.0);
            self.sh_set_zoom_level(target);
        }
        let mut st = self.sh.borrow_mut();
        st.zoom_editing = false;
        st.zoom_open = false;
        drop(st);
        self.refresh_sh_zoom();
    }

    fn sh_zoom_cancel_edit(&mut self) {
        self.sh.borrow_mut().zoom_editing = false;
        self.refresh_sh_zoom();
    }

    fn sh_set_zoom_level(&mut self, level: f64) {
        if let Some(app) = self.app() {
            let mut app = app.borrow_mut();
            let old_zoom = app.viewport.zoom.max(1e-6);
            let (cx, cy) = super::commands::landing_place(self, &app);
            let world_x = (cx - app.viewport.pan_x) / old_zoom;
            let world_y = (cy - app.viewport.pan_y) / old_zoom;
            app.viewport.zoom = level;
            app.viewport.pan_x = cx - world_x * level;
            app.viewport.pan_y = cy - world_y * level;
            app.sync_editor_view();
            app.dirty = true;
        }
        self.refresh_sh_zoom();
        (self.redraw)();
    }

    fn sh_zoom_action(&mut self, action: &str) {
        let keep_open = matches!(
            action,
            "toggle-pixel-grid" | "toggle-rulers" | "toggle-comments"
        );
        match action {
            "zoom-in" => {
                self.dispatch("zoom-in");
            }
            "zoom-out" => {
                self.dispatch("zoom-out");
            }
            "zoom-fit" => {
                self.dispatch("view.zoomFit");
            }
            "zoom-50" => {
                self.sh_set_zoom_level(0.5);
            }
            "zoom-100" => {
                self.dispatch("view.zoom100");
            }
            "zoom-200" => {
                self.sh_set_zoom_level(2.0);
            }
            "toggle-pixel-grid" => {
                self.dispatch("view-pixel-grid");
            }
            "toggle-rulers" => {
                self.dispatch("view-rulers");
            }
            "toggle-comments" => {
                self.dispatch("view-comments");
            }
            _ => {}
        }
        if !keep_open {
            let mut st = self.sh.borrow_mut();
            st.zoom_open = false;
            st.zoom_editing = false;
        }
        self.refresh_sh_zoom();
    }

    pub fn sh_shortcuts_toggle(&mut self) {
        let mut st = self.sh.borrow_mut();
        st.shortcuts_open = !st.shortcuts_open;
        if st.shortcuts_open {
            st.shortcuts_query.clear();
            st.zoom_open = false;
            st.zoom_editing = false;
        }
        drop(st);
        self.refresh_sh_shortcuts();
        self.refresh_sh_zoom();
    }

    fn sh_shortcuts_close(&mut self) {
        self.sh.borrow_mut().shortcuts_open = false;
        self.refresh_sh_shortcuts();
    }

    fn sh_shortcuts_query_edited(&mut self, query: &str) {
        self.sh.borrow_mut().shortcuts_query = query.to_owned();
        self.refresh_sh_shortcuts();
    }
}
