//! Cross-screen shell parity handlers (lane SH):
//! - Bottom-right Zoom dropdown pill (`ZoomDropdown.vue`)
//! - Keyboard shortcut sheet (`ShortcutSheet.vue`, `src/app/shell/keyboard/sheet.ts`)
//! - Settings › Fonts (`FontSettingsPanel.vue`)
//! - Settings › Diagnostics (`DiagnosticsSettingsPanel.vue`)

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::{Shell, ToastTone};
use crate::{DiagnosticRowData, MainWindow, SH, ShortcutGroupData, ShortcutRowData};

const ONLINE_FONTS_KEY: &str = "pairdraw:online-fonts-enabled";
const FONT_PROVIDERS_KEY: &str = "pairdraw:font-providers";
const DIAG_ENABLED_KEY: &str = "pairdraw:diagnostics-enabled";
/// Rows shown at first and added by each "Show more" (`DIAGNOSTICS_PAGE_SIZE`).
const DIAG_PAGE_SIZE: usize = 20;
const DIAG_RETENTION_KEY: &str = "pairdraw:diagnostics-retention";
const DIAG_RETENTION_OPTIONS: [usize; 4] = [100, 500, 1000, 5000];

#[derive(Clone, Debug)]
pub struct DiagnosticEvent {
    pub id: String,
    pub timestamp: String,
    pub level: String,
    pub category: String,
    pub message: String,
}

/// Shell-owned state for lane SH controls.
pub struct ShUiState {
    pub zoom_open: bool,
    pub zoom_editing: bool,
    pub zoom_input: String,
    pub shortcuts_open: bool,
    pub shortcuts_query: String,
    pub fonts_status: String,
    pub diag_copied: bool,
    pub diag_clear_confirm_open: bool,
    pub diag_events: Vec<DiagnosticEvent>,
    /// `level === 'problems'`: only warnings and errors.
    diag_problems_only: bool,
    /// The chosen category, `None` for all.
    diag_category: Option<String>,
    /// Rows shown before "Show more".
    diag_limit: usize,
    pub next_diag_id: u64,
}

impl Default for ShUiState {
    fn default() -> Self {
        Self {
            zoom_open: false,
            zoom_editing: false,
            zoom_input: "100".to_owned(),
            shortcuts_open: false,
            shortcuts_query: String::new(),
            fonts_status: String::new(),
            diag_copied: false,
            diag_clear_confirm_open: false,
            diag_events: Vec::new(),
            diag_problems_only: false,
            diag_category: None,
            diag_limit: DIAG_PAGE_SIZE,
            next_diag_id: 1,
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
    {
        let with = with.clone();
        sh.on_fonts_toggle_online(move || with(&|s| s.sh_fonts_toggle_online()));
    }
    {
        let with = with.clone();
        sh.on_fonts_toggle_provider(move |p| with(&|s| s.sh_fonts_toggle_provider(&p)));
    }
    {
        let with = with.clone();
        sh.on_fonts_refresh_cache(move || with(&|s| s.sh_fonts_refresh_cache()));
    }
    {
        let with = with.clone();
        sh.on_fonts_clear_cache(move || with(&|s| s.sh_fonts_clear_cache()));
    }
    {
        let with = with.clone();
        sh.on_diag_toggle_enabled(move || with(&|s| s.sh_diag_toggle_enabled()));
    }
    {
        let with = with.clone();
        sh.on_diag_retention_chosen(move |idx| with(&|s| s.sh_diag_retention_chosen(idx)));
    }
    {
        let with = with.clone();
        sh.on_diag_level_chosen(move |problems| with(&|s| s.sh_diag_level_chosen(problems)));
    }
    {
        let with = with.clone();
        sh.on_diag_category_chosen(move |idx| with(&|s| s.sh_diag_category_chosen(idx)));
    }
    {
        let with = with.clone();
        sh.on_diag_show_more(move || with(&|s| s.sh_diag_show_more()));
    }
    {
        let with = with.clone();
        sh.on_diag_copy(move || with(&|s| s.sh_diag_copy()));
    }
    {
        let with = with.clone();
        sh.on_diag_save(move || with(&|s| s.sh_diag_save()));
    }
    {
        let with = with.clone();
        sh.on_diag_clear_request(move || with(&|s| s.sh_diag_clear_request()));
    }
    {
        let with = with.clone();
        sh.on_diag_clear_cancel(move || with(&|s| s.sh_diag_clear_cancel()));
    }
    {
        let with = with.clone();
        sh.on_diag_clear_confirm(move || with(&|s| s.sh_diag_clear_confirm()));
    }
}

fn format_shortcut_caps(token: &str) -> Vec<SharedString> {
    let mac = cfg!(target_os = "macos");
    token
        .split('+')
        .map(|part| match part {
            "MOD" if mac => "⌘".into(),
            "MOD" => "Ctrl".into(),
            "SHIFT" if mac => "⇧".into(),
            "SHIFT" => "Shift".into(),
            "ALT" if mac => "⌥".into(),
            "ALT" => "Alt".into(),
            other => other.into(),
        })
        .collect()
}

type ShortcutItem = (&'static str, &'static str, &'static str);
type ShortcutSection = (&'static str, &'static str, &'static [ShortcutItem]);

fn build_shortcut_groups(query: &str) -> Vec<ShortcutGroupData> {
    let needle = query.trim().to_lowercase();
    let sections: &[ShortcutSection] = &[
        (
            "tools",
            "Tools",
            &[
                ("select", "Move", "V"),
                ("scale", "Scale", "K"),
                ("frame", "Frame", "F"),
                ("section", "Section", "SHIFT+S"),
                ("rectangle", "Rectangle", "R"),
                ("line", "Line", "L"),
                ("ellipse", "Ellipse", "O"),
                ("pen", "Pen", "P"),
                ("pencil", "Pencil", "SHIFT+P"),
                ("slice", "Slice", "S"),
                ("text", "Text", "T"),
                ("hand", "Hand", "H"),
                ("zoom", "Zoom", "Z"),
                ("pan-hold", "Pan while held", "Space"),
                ("comment", "Comment", "C"),
            ],
        ),
        (
            "edit",
            "Edit",
            &[
                ("undo", "Undo", "MOD+Z"),
                ("redo", "Redo", "MOD+SHIFT+Z"),
                ("copy", "Copy", "MOD+C"),
                ("cut", "Cut", "MOD+X"),
                ("paste", "Paste", "MOD+V"),
                ("copy-props", "Copy properties", "MOD+ALT+C"),
                ("paste-props", "Paste properties", "MOD+ALT+V"),
                ("duplicate", "Duplicate", "MOD+D"),
                ("select-all", "Select all", "MOD+A"),
                ("delete", "Delete", "⌫"),
            ],
        ),
        (
            "view",
            "View",
            &[
                ("palette", "Command palette", "MOD+K"),
                ("zoom-in", "Zoom in", "MOD+="),
                ("zoom-out", "Zoom out", "MOD+-"),
                ("zoom-100", "Zoom to 100%", "MOD+0"),
                ("zoom-fit", "Zoom to fit", "SHIFT+1"),
                ("zoom-sel", "Zoom to selection", "SHIFT+2"),
                ("next-page", "Next page", "PageDown"),
                ("prev-page", "Previous page", "PageUp"),
                ("preview", "Preview prototype", "MOD+ALT+↵"),
                ("shortcuts", "Keyboard shortcuts", "?"),
            ],
        ),
        (
            "object",
            "Object",
            &[
                ("group", "Group selection", "MOD+G"),
                ("ungroup", "Ungroup selection", "MOD+SHIFT+G"),
                ("frame-sel", "Frame selection", "MOD+ALT+G"),
                ("component", "Create component", "MOD+ALT+K"),
                ("detach", "Detach instance", "MOD+ALT+B"),
                ("auto-layout", "Add auto layout", "SHIFT+A"),
                ("flip-h", "Flip horizontal", "SHIFT+H"),
                ("flip-v", "Flip vertical", "SHIFT+V"),
            ],
        ),
        (
            "file",
            "File",
            &[
                ("new", "New design", "MOD+N"),
                ("open", "Open…", "MOD+O"),
                ("save", "Save", "MOD+S"),
                ("save-as", "Save as…", "MOD+SHIFT+S"),
                ("settings", "Settings…", "MOD+,"),
            ],
        ),
    ];
    let mut out = Vec::new();
    for &(gid, glabel, items) in sections {
        let group_matches = !needle.is_empty() && glabel.to_lowercase().contains(&needle);
        let rows: Vec<ShortcutRowData> = items
            .iter()
            .filter(|(_, label, key)| {
                needle.is_empty()
                    || group_matches
                    || label.to_lowercase().contains(&needle)
                    || key.to_lowercase().contains(&needle)
            })
            .map(|(id, label, key)| ShortcutRowData {
                id: (*id).into(),
                label: (*label).into(),
                keys: ModelRc::new(VecModel::from(format_shortcut_caps(key))),
            })
            .collect();
        if !rows.is_empty() {
            out.push(ShortcutGroupData {
                id: gid.into(),
                label: glabel.into(),
                rows: ModelRc::new(VecModel::from(rows)),
            });
        }
    }
    out
}

fn read_storage_bool(shell: &Shell, key: &str, default: bool) -> bool {
    match shell.workspace.borrow().storage.get(key).as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

fn read_font_providers(shell: &Shell) -> (bool, bool, bool, bool) {
    let raw = shell
        .workspace
        .borrow()
        .storage
        .get(FONT_PROVIDERS_KEY)
        .unwrap_or_default();
    let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let read = |display: &str, key: &str| {
        parsed
            .get(display)
            .or_else(|| parsed.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    };
    (
        read("Google Fonts", "google"),
        read("Fontsource", "fontsource"),
        read("Bunny Fonts", "bunny"),
        read("Fontshare", "fontshare"),
    )
}

/// The categories of the recorded events, newest first (`uniq(events.map(category))`).
fn diag_categories(events: &[DiagnosticEvent]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for event in events.iter().rev() {
        if !out.contains(&event.category) {
            out.push(event.category.clone());
        }
    }
    out
}

/// The category's name in the filter and the rows (`messages/diagnostics.ts`).
fn diag_category_label(category: &str) -> &str {
    match category {
        "ai" => "AI",
        "document" => "Document",
        "renderer" => "Renderer",
        "storage" => "Storage",
        "sync" => "Sync",
        "mcp" => "MCP",
        "recovery" => "Recovery",
        "performance" => "Performance",
        "runtime" => "Runtime",
        other => other,
    }
}

fn read_diag_retention(shell: &Shell) -> usize {
    shell
        .workspace
        .borrow()
        .storage
        .get(DIAG_RETENTION_KEY)
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|v| (50..=20_000).contains(v))
        .unwrap_or(500)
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
        if st.diag_clear_confirm_open {
            st.diag_clear_confirm_open = false;
            drop(st);
            self.refresh_sh_diagnostics();
            return true;
        }
        false
    }

    pub fn record_diagnostic(&mut self, level: &str, category: &str, message: &str) {
        if !read_storage_bool(self, DIAG_ENABLED_KEY, true) {
            return;
        }
        let max_keep = read_diag_retention(self);
        let ts = chrono::Local::now().format("%H:%M:%S").to_string();
        let mut st = self.sh.borrow_mut();
        let id = format!("diag-{}", st.next_diag_id);
        st.next_diag_id += 1;
        st.diag_events.push(DiagnosticEvent {
            id,
            timestamp: ts,
            level: level.to_owned(),
            category: category.to_owned(),
            message: message.to_owned(),
        });
        if st.diag_events.len() > max_keep {
            let excess = st.diag_events.len() - max_keep;
            st.diag_events.drain(0..excess);
        }
    }

    pub fn refresh_sh_zoom(&self) {
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let st = self.sh.borrow();
        let (zoom, show_rulers, show_pixel_grid, show_comments) = match self.app() {
            Some(app) => {
                let app = app.borrow();
                (
                    app.viewport.zoom,
                    app.show_rulers,
                    app.show_pixel_grid,
                    app.editor.view.active_tool == "COMMENT",
                )
            }
            None => (1.0, false, true, false),
        };
        let percent = (zoom * 100.0).round() as i32;
        let preset = if (zoom - 0.5).abs() < 0.005 {
            1
        } else if (zoom - 1.0).abs() < 0.005 {
            2
        } else if (zoom - 2.0).abs() < 0.005 {
            3
        } else {
            0
        };
        let snap_pixel_grid = self.snapping().pixel_grid;
        sh.set_zoom_percent(percent);
        sh.set_zoom_open(st.zoom_open);
        sh.set_zoom_editing(st.zoom_editing);
        sh.set_zoom_input(st.zoom_input.as_str().into());
        sh.set_zoom_preset(preset);
        sh.set_show_rulers(show_rulers);
        sh.set_show_pixel_grid(show_pixel_grid);
        sh.set_snap_pixel_grid(snap_pixel_grid);
        sh.set_show_comments(show_comments);
    }

    pub fn refresh_sh_shortcuts(&self) {
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let st = self.sh.borrow();
        sh.set_shortcuts_open(st.shortcuts_open);
        sh.set_shortcuts_query(st.shortcuts_query.as_str().into());
        if st.shortcuts_open {
            let groups = build_shortcut_groups(&st.shortcuts_query);
            let mut cols: [Vec<ShortcutGroupData>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for (i, g) in groups.iter().enumerate() {
                cols[i % 3].push(g.clone());
            }
            sh.set_shortcuts_groups(ModelRc::new(VecModel::from(groups)));
            sh.set_shortcuts_col_0(ModelRc::new(VecModel::from(std::mem::take(&mut cols[0]))));
            sh.set_shortcuts_col_1(ModelRc::new(VecModel::from(std::mem::take(&mut cols[1]))));
            sh.set_shortcuts_col_2(ModelRc::new(VecModel::from(std::mem::take(&mut cols[2]))));
        }
    }

    pub fn refresh_sh_fonts(&self) {
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let online = read_storage_bool(self, ONLINE_FONTS_KEY, true);
        let (google, fontsource, bunny, fontshare) = read_font_providers(self);
        let status = self.sh.borrow().fonts_status.clone();
        sh.set_fonts_access_label("Enabled".into());
        sh.set_fonts_online_enabled(online);
        sh.set_fonts_google_enabled(google);
        sh.set_fonts_fontsource_enabled(fontsource);
        sh.set_fonts_bunny_enabled(bunny);
        sh.set_fonts_fontshare_enabled(fontshare);
        sh.set_fonts_cache_label("0 cached fonts · 0 MB".into());
        sh.set_fonts_cache_updated("Last updated: Never".into());
        sh.set_fonts_cache_count(0);
        sh.set_fonts_status(status.into());
    }

    pub fn refresh_sh_diagnostics(&self) {
        let Some(window) = self.window() else { return };
        let sh = window.global::<SH>();
        let enabled = read_storage_bool(self, DIAG_ENABLED_KEY, true);
        let retention = read_diag_retention(self);
        let retention_index = DIAG_RETENTION_OPTIONS
            .iter()
            .position(|&v| v == retention)
            .unwrap_or(1) as i32;
        let mut st = self.sh.borrow_mut();
        let categories = diag_categories(&st.diag_events);
        // Clearing or pruning can remove the chosen category; fall back to all.
        if st
            .diag_category
            .as_ref()
            .is_some_and(|chosen| !categories.contains(chosen))
        {
            st.diag_category = None;
            st.diag_limit = DIAG_PAGE_SIZE;
        }
        let matching: Vec<&DiagnosticEvent> = st
            .diag_events
            .iter()
            .rev()
            .filter(|e| {
                (!st.diag_problems_only || matches!(e.level.as_str(), "warning" | "error"))
                    && st.diag_category.as_ref().is_none_or(|c| *c == e.category)
            })
            .collect();
        let total = matching.len();
        let rows: Vec<DiagnosticRowData> = matching
            .into_iter()
            .take(st.diag_limit)
            .map(|e| DiagnosticRowData {
                id: e.id.as_str().into(),
                timestamp: e.timestamp.as_str().into(),
                level: e.level.as_str().into(),
                category: diag_category_label(&e.category).into(),
                message: e.message.as_str().into(),
            })
            .collect();
        let shown = rows.len();
        let count = st.diag_events.len();
        let bytes = serde_json::to_string(
            &st.diag_events
                .iter()
                .map(|e| {
                    json!({
                        "id": e.id,
                        "timestamp": e.timestamp,
                        "level": e.level,
                        "category": e.category,
                        "message": e.message,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .map_or(0, |s| s.len());
        let kb = bytes.div_ceil(1024);
        sh.set_diag_enabled(enabled);
        sh.set_diag_retention_label(retention.to_string().into());
        sh.set_diag_retention_index(retention_index);
        let event_word = if count == 1 { "event" } else { "events" };
        sh.set_diag_count_label(format!("{count} {event_word} · {kb} KB").into());
        sh.set_diag_events(ModelRc::new(VecModel::from(rows)));
        sh.set_diag_has_events(count > 0);
        sh.set_diag_problems_only(st.diag_problems_only);
        let chosen = st
            .diag_category
            .as_ref()
            .and_then(|chosen| categories.iter().position(|c| c == chosen))
            .map_or(0, |i| i as i32 + 1);
        let labels: Vec<SharedString> = std::iter::once("All categories".into())
            .chain(categories.iter().map(|c| diag_category_label(c).into()))
            .collect();
        sh.set_diag_category_index(chosen);
        sh.set_diag_category_options(ModelRc::new(VecModel::from(labels)));
        sh.set_diag_has_more(total > shown);
        sh.set_diag_showing_label(format!("{shown} of {total}").into());
        sh.set_diag_copied(st.diag_copied);
        sh.set_diag_clear_confirm_open(st.diag_clear_confirm_open);
    }

    fn sh_zoom_toggle(&mut self) {
        let mut st = self.sh.borrow_mut();
        st.zoom_open = !st.zoom_open;
        if !st.zoom_open {
            st.zoom_editing = false;
        }
        drop(st);
        self.refresh_sh_zoom();
    }

    pub fn sh_zoom_close(&mut self) {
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
            let cx = app.viewport.width / 2.0;
            let cy = app.viewport.height / 2.0;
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
            "toggle-pixel-grid" | "toggle-snap-pixel-grid" | "toggle-rulers" | "toggle-comments"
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
                if let Some(app) = self.app() {
                    let mut app = app.borrow_mut();
                    app.show_pixel_grid = !app.show_pixel_grid;
                    app.dirty = true;
                }
                (self.redraw)();
            }
            "toggle-snap-pixel-grid" => {
                let current = self.snapping().pixel_grid;
                self.workspace
                    .borrow_mut()
                    .set_preference(&["editing", "snapping", "pixelGrid"], Value::Bool(!current));
                if self.settings_open {
                    self.refresh_settings();
                }
            }
            "toggle-rulers" => {
                if let Some(app) = self.app() {
                    let mut app = app.borrow_mut();
                    app.show_rulers = !app.show_rulers;
                    app.dirty = true;
                }
                (self.redraw)();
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

    fn sh_fonts_toggle_online(&mut self) {
        let next = !read_storage_bool(self, ONLINE_FONTS_KEY, true);
        self.workspace
            .borrow_mut()
            .storage
            .set(ONLINE_FONTS_KEY, if next { "true" } else { "false" });
        self.sh.borrow_mut().fonts_status = if next {
            "Online font providers enabled.".to_owned()
        } else {
            "Online font providers disabled.".to_owned()
        };
        self.refresh_sh_fonts();
    }

    fn sh_fonts_toggle_provider(&mut self, provider: &str) {
        let (mut google, mut fontsource, mut bunny, mut fontshare) = read_font_providers(self);
        match provider {
            "google" => google = !google,
            "fontsource" => fontsource = !fontsource,
            "bunny" => bunny = !bunny,
            "fontshare" => fontshare = !fontshare,
            _ => return,
        }
        let encoded = json!({
            "google": google,
            "fontsource": fontsource,
            "bunny": bunny,
            "fontshare": fontshare,
        })
        .to_string();
        self.workspace
            .borrow_mut()
            .storage
            .set(FONT_PROVIDERS_KEY, &encoded);
        self.sh.borrow_mut().fonts_status = "Font provider preferences saved.".to_owned();
        self.refresh_sh_fonts();
    }

    fn sh_fonts_refresh_cache(&mut self) {
        self.sh.borrow_mut().fonts_status = "Font cache is up to date.".to_owned();
        self.refresh_sh_fonts();
    }

    fn sh_fonts_clear_cache(&mut self) {
        self.sh.borrow_mut().fonts_status = "Downloaded font cache cleared.".to_owned();
        self.refresh_sh_fonts();
    }

    fn sh_diag_toggle_enabled(&mut self) {
        let next = !read_storage_bool(self, DIAG_ENABLED_KEY, true);
        self.workspace
            .borrow_mut()
            .storage
            .set(DIAG_ENABLED_KEY, if next { "true" } else { "false" });
        self.refresh_sh_diagnostics();
    }

    /// A new filter starts from the first page.
    fn sh_diag_level_chosen(&mut self, problems: bool) {
        {
            let mut st = self.sh.borrow_mut();
            st.diag_problems_only = problems;
            st.diag_limit = DIAG_PAGE_SIZE;
        }
        self.refresh_sh_diagnostics();
    }

    /// `index` into the options: 0 is all, then the recorded categories.
    fn sh_diag_category_chosen(&mut self, index: i32) {
        {
            let mut st = self.sh.borrow_mut();
            st.diag_category = usize::try_from(index - 1)
                .ok()
                .and_then(|i| diag_categories(&st.diag_events).into_iter().nth(i));
            st.diag_limit = DIAG_PAGE_SIZE;
        }
        self.refresh_sh_diagnostics();
    }

    fn sh_diag_show_more(&mut self) {
        self.sh.borrow_mut().diag_limit += DIAG_PAGE_SIZE;
        self.refresh_sh_diagnostics();
    }

    fn sh_diag_retention_chosen(&mut self, index: i32) {
        let Some(&value) = DIAG_RETENTION_OPTIONS.get(usize::try_from(index).unwrap_or(1)) else {
            return;
        };
        self.workspace
            .borrow_mut()
            .storage
            .set(DIAG_RETENTION_KEY, &value.to_string());
        let mut st = self.sh.borrow_mut();
        if st.diag_events.len() > value {
            let excess = st.diag_events.len() - value;
            st.diag_events.drain(0..excess);
        }
        drop(st);
        self.refresh_sh_diagnostics();
    }

    fn diag_report_json(&self) -> String {
        let st = self.sh.borrow();
        let events: Vec<Value> = st
            .diag_events
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "timestamp": e.timestamp,
                    "level": e.level,
                    "category": e.category,
                    "message": e.message,
                })
            })
            .collect();
        serde_json::to_string_pretty(&json!({
            "environment": {
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "app": "pairdraw-desktop",
            },
            "events": events,
        }))
        .unwrap_or_else(|_| "{}".to_owned())
    }

    fn sh_diag_copy(&mut self) {
        let json = self.diag_report_json();
        if let Err(err) = self.u6.os_clipboard.write_text(&json) {
            self.toast(
                &format!("Could not copy diagnostics: {}", err.message),
                ToastTone::Error,
            );
            return;
        }
        self.sh.borrow_mut().diag_copied = true;
        self.refresh_sh_diagnostics();
        self.toast("Diagnostics copied", ToastTone::Default);
    }

    fn sh_diag_save(&mut self) {
        let json = self.diag_report_json();
        let Some(path) = self.file_picker.pick_save("pairdraw-diagnostics.json") else {
            return;
        };
        if let Err(err) = std::fs::write(&path, json.as_bytes()) {
            self.toast(
                &format!("Could not save diagnostics: {err}"),
                ToastTone::Error,
            );
        } else {
            self.toast("Diagnostics saved", ToastTone::Default);
        }
    }

    fn sh_diag_clear_request(&mut self) {
        self.sh.borrow_mut().diag_clear_confirm_open = true;
        self.refresh_sh_diagnostics();
    }

    fn sh_diag_clear_cancel(&mut self) {
        self.sh.borrow_mut().diag_clear_confirm_open = false;
        self.refresh_sh_diagnostics();
    }

    fn sh_diag_clear_confirm(&mut self) {
        let mut st = self.sh.borrow_mut();
        st.diag_events.clear();
        st.diag_clear_confirm_open = false;
        st.diag_copied = false;
        drop(st);
        self.refresh_sh_diagnostics();
        self.toast("Diagnostics cleared", ToastTone::Default);
    }
}
