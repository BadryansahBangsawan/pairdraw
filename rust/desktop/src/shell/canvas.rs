//! Canvas interaction in the shell (slice U2): the toolbar (`DesktopToolbar.vue`), the canvas
//! pointer events into `core_editor::canvas_input`, the cursor per tool, the keys the canvas
//! takes itself (Escape, arrows, Delete, Space) and the text field that types into a text layer.

use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};
use ui_commands::{NudgeEvent, NudgePreferences, NudgeState, nudge_for_key};

use super::Shell;
use crate::{FlyoutRow, Modifiers, PointerKind, ToolButtonData};

/// The tools the canvas input runs.
pub const RUNNABLE_TOOLS: &[&str] = &[
    "SELECT",
    "SCALE",
    "FRAME",
    "SECTION",
    "SLICE",
    "RECTANGLE",
    "LINE",
    "ELLIPSE",
    "POLYGON",
    "STAR",
    "PEN",
    "PENCIL",
    "TEXT",
    "STICKY",
    "HAND",
    "ZOOM",
    "COMMENT",
];

/// `toolLabels` (`src/components/toolbar/labels.ts`, English).
pub(super) fn tool_label(tool: &str) -> &'static str {
    match tool {
        "SELECT" => "Move",
        "SCALE" => "Scale",
        "FRAME" => "Frame",
        "SECTION" => "Section",
        "SLICE" => "Slice",
        "RECTANGLE" => "Rectangle",
        "LINE" => "Line",
        "ELLIPSE" => "Ellipse",
        "POLYGON" => "Polygon",
        "STAR" => "Star",
        "PEN" => "Pen",
        "PENCIL" => "Pencil",
        "TEXT" => "Text",
        "STICKY" => "Sticky note",
        "HAND" => "Hand",
        "ZOOM" => "Zoom",
        "COMMENT" => "Comment",
        _ => "",
    }
}

/// `toolShortcuts` (`TOOL_SHORTCUTS` read back per tool).
pub(super) fn tool_shortcut(tool: &str) -> &'static str {
    match tool {
        "SELECT" => "V",
        "SCALE" => "K",
        "FRAME" => "F",
        "SECTION" => "⇧S",
        "SLICE" => "S",
        "RECTANGLE" => "R",
        "LINE" => "L",
        "ELLIPSE" => "O",
        "POLYGON" | "STAR" => "",
        "PEN" => "P",
        "PENCIL" => "⇧P",
        "TEXT" => "T",
        "STICKY" => "",
        "HAND" => "H",
        "ZOOM" => "Z",
        "COMMENT" => "C",
        _ => "",
    }
}

/// `toolIcons` (`src/components/icons/index.ts:44`), lucide.
pub(super) fn tool_icon(tool: &str) -> slint::Image {
    let svg: &[u8] = match tool {
        "SELECT" => include_bytes!("../../ui/icons/mouse-pointer.svg"),
        "SCALE" => include_bytes!("../../ui/icons/scaling.svg"),
        "FRAME" => include_bytes!("../../ui/icons/frame.svg"),
        "SECTION" => include_bytes!("../../ui/icons/layout-grid.svg"),
        "SLICE" => include_bytes!("../../ui/icons/scan.svg"),
        "RECTANGLE" => include_bytes!("../../ui/icons/square.svg"),
        "LINE" => include_bytes!("../../ui/icons/minus.svg"),
        "ELLIPSE" => include_bytes!("../../ui/icons/circle.svg"),
        "POLYGON" => include_bytes!("../../ui/icons/triangle.svg"),
        "STAR" => include_bytes!("../../ui/icons/star.svg"),
        "PEN" => include_bytes!("../../ui/icons/pen-tool.svg"),
        "PENCIL" => include_bytes!("../../ui/icons/pencil.svg"),
        "TEXT" => include_bytes!("../../ui/icons/type.svg"),
        "STICKY" => include_bytes!("../../ui/icons/sticky-note.svg"),
        "HAND" => include_bytes!("../../ui/icons/hand.svg"),
        "ZOOM" => include_bytes!("../../ui/icons/zoom-in.svg"),
        "COMMENT" => include_bytes!("../../ui/icons/message-circle.svg"),
        _ => include_bytes!("../../ui/icons/mouse-pointer.svg"),
    };
    slint::Image::load_from_svg_data(svg).unwrap_or_default()
}

/// `toolTip(label, shortcut)` (`src/app/editor/toolbar/shortcuts.ts`): `Label (K)`.
fn tool_tip(tool: &str) -> String {
    let shortcut = tool_shortcut(tool);
    if shortcut.is_empty() {
        tool_label(tool).to_owned()
    } else {
        format!("{} ({shortcut})", tool_label(tool))
    }
}

/// Hold threshold for spring-loaded `Z` (`src/app/shell/keyboard/zoom-tool.ts`).
pub const ZOOM_TOOL_HOLD_MS: u128 = 250;

/// Spring-loaded `Z` zoom tool state (`createZoomKeySpring`).
#[derive(Default)]
pub(super) struct ZoomKeySpring {
    tool_before: Option<&'static str>,
    pressed_at: Option<std::time::Instant>,
    view_at_press: Option<(f64, f64, f64)>,
    pressed_while_held: bool,
    button_down: bool,
    pending: Option<&'static str>,
    /// The time a test gives instead of the clock's (`now`).
    pub(super) at: Option<std::time::Instant>,
}

impl ZoomKeySpring {
    fn now(&self) -> std::time::Instant {
        self.at.unwrap_or_else(std::time::Instant::now)
    }

    pub(super) fn press(&mut self, tool: &'static str, view: (f64, f64, f64)) {
        self.pending = None;
        self.tool_before = Some(tool);
        self.pressed_at = Some(self.now());
        self.view_at_press = Some(view);
        self.pressed_while_held = self.button_down;
    }

    pub(super) fn release(
        &mut self,
        active_tool: &'static str,
        view: (f64, f64, f64),
    ) -> Option<&'static str> {
        let before = self.tool_before.take()?;
        let held_ms = self
            .pressed_at
            .take()
            .map_or(0, |t| self.now().duration_since(t).as_millis());
        let zoomed = self.pressed_while_held || self.view_at_press.is_some_and(|v| v != view);
        self.view_at_press = None;
        if before == "ZOOM" || active_tool != "ZOOM" {
            return None;
        }
        if zoomed || held_ms >= ZOOM_TOOL_HOLD_MS {
            if self.button_down {
                self.pending = Some(before);
                None
            } else {
                Some(before)
            }
        } else {
            None
        }
    }

    pub(super) fn pointer_down(&mut self) {
        self.button_down = true;
        if self.tool_before.is_some() {
            self.pressed_while_held = true;
        }
    }

    pub(super) fn pointer_up(&mut self) -> Option<&'static str> {
        self.button_down = false;
        self.pending.take()
    }
}

/// The cursor a tool shows over the canvas, as `canvas-cursor` codes it (crosshair to draw, text beam,
/// open hand, closed hand, zoom-in, zoom-out).
pub fn tool_cursor(tool: &str, panning: bool, space: bool, alt: bool) -> i32 {
    if panning {
        return 4;
    }
    if space {
        return 3;
    }
    match tool {
        "HAND" => 3,
        "TEXT" => 2,
        "ZOOM" => {
            if alt {
                6
            } else {
                5
            }
        }
        "FRAME" | "SECTION" | "SLICE" | "RECTANGLE" | "LINE" | "ELLIPSE" | "POLYGON" | "STAR"
        | "PEN" | "PENCIL" | "STICKY" => 1,
        _ => 0,
    }
}

impl Shell {
    /// The toolbar, cursor and text field for the editor in front.
    pub fn refresh_canvas_ui(&mut self) {
        let Some(window) = self.window() else { return };
        let app = self.app();
        let (tool, panning, space, text) = match &app {
            Some(app) => {
                let app = app.borrow();
                (
                    app.editor.view.active_tool,
                    matches!(
                        app.input.drag,
                        Some(core_editor::canvas_input::Drag::Pan(_))
                    ),
                    app.input.space_held,
                    app.input.text.clone(),
                )
            }
            None => ("SELECT", false, false, None),
        };
        let selection = |group: &[&'static str]| -> &'static str {
            if group.contains(&tool) {
                return tool;
            }
            self.flyout_selected
                .iter()
                .find(|(first, _)| *first == group[0])
                .map_or(group[0], |(_, chosen)| *chosen)
        };
        let groups = self.toolbar_layout().shown();
        let tools: Vec<ToolButtonData> = groups
            .iter()
            .map(|group| {
                if app_documents::preferences::TOOLBAR_ACTIONS.contains(&group[0]) {
                    return ToolButtonData {
                        id: group[0].into(),
                        ..ToolButtonData::default()
                    };
                }
                let shown = selection(group);
                ToolButtonData {
                    id: shown.into(),
                    label: tool_label(shown).into(),
                    tip: tool_tip(shown).into(),
                    icon: tool_icon(shown),
                    active: group.contains(&tool),
                    flyout: group.len() > 1,
                    options_label: format!("{} options", tool_label(group[0])).into(),
                }
            })
            .collect();
        // Each button is 30px with 2px between; a flyout adds its 12px chevron.
        let above = |entry: &str| -> f32 {
            groups
                .iter()
                .take_while(|group| !group.contains(&entry))
                .map(|group| if group.len() > 1 { 44.0 } else { 32.0 })
                .sum()
        };
        window
            .global::<crate::ToolbarUi>()
            .set_insert_icon_top(6.0 + above("insert-icon"));
        window.set_tools(ModelRc::new(VecModel::from(tools)));
        window.set_toolbar_label("Toolbar".into());
        window.set_canvas_cursor(tool_cursor(tool, panning, space, self.alt_held));
        match text {
            Some(session) => {
                let typed = session.string();
                if window.get_edit_text().as_str() != typed {
                    window.set_edit_text(typed.into());
                }
                window.set_text_editing(true);
            }
            None => {
                window.set_text_editing(false);
                if !window.get_edit_text().is_empty() {
                    window.set_edit_text(SharedString::new());
                }
            }
        }
        if let Some(group) = &self.flyout_group {
            let rows: Vec<FlyoutRow> = groups
                .iter()
                .find(|g| g[0] == group.as_str())
                .map(|g| {
                    g.iter()
                        .map(|member| FlyoutRow {
                            id: (*member).into(),
                            label: tool_label(member).into(),
                            shortcut: tool_shortcut(member).into(),
                            icon: tool_icon(member),
                            checked: selection(g) == *member,
                        })
                        .collect()
                })
                .unwrap_or_default();
            window.set_flyout_rows(ModelRc::new(VecModel::from(rows)));
        }
        window.set_flyout_open(self.flyout_group.is_some());
        self.refresh_sh_zoom();
    }

    /// A toolbar button or flyout row picked `tool`.
    pub fn choose_tool(&mut self, tool: &str) {
        let Some(name) = RUNNABLE_TOOLS.iter().find(|t| **t == tool) else {
            return;
        };
        self.eyedropper_dropped();
        let groups = self.toolbar_layout().shown();
        if let Some(group) = groups.iter().find(|g| g.contains(name)) {
            self.flyout_selected.retain(|(first, _)| *first != group[0]);
            self.flyout_selected.push((group[0], name));
        }
        self.set_tool(name);
    }

    /// `setTool(tool)` (`pen/create.ts`); a drag in progress is dropped (`tool:changed`). The path
    /// the pen is drawing is finished first, unless the tool only pans or zooms, as Space and Z do.
    pub fn set_tool(&mut self, tool: &'static str) {
        let mut finished = None;
        if let Some(app) = self.app() {
            let mut app = app.borrow_mut();
            let app = &mut *app;
            let _ = app.commit_text();
            let crate::App {
                document,
                editor,
                input,
                ..
            } = app;
            if input.dragging() {
                let _ = input.cancel(editor, document.graph_mut());
            }
            if editor.pen_active() && !matches!(tool, "PEN" | "HAND" | "ZOOM") {
                finished = Some(input.finish_pen(editor, document.graph_mut(), false));
            }
            editor.set_active_tool(tool);
            app.dirty = true;
        }
        if let Some(result) = finished {
            if let Err(error) = result {
                self.toast(&error, super::ToastTone::Error);
            }
            // The path is a new layer now.
            self.after_panel_edit();
        }
        self.comments_tool_changed();
        self.refresh_canvas_ui();
        self.refresh_u4();
        (self.redraw)();
    }

    /// A flyout's chevron: opens its menu, or closes it when it is open.
    pub fn toggle_flyout(&mut self, tool: &str) {
        let groups = self.toolbar_layout().shown();
        let group = groups
            .iter()
            .position(|g| g.contains(&tool))
            .map(|index| (index, groups[index][0]));
        let next = group.map(|(_, first)| first.to_owned());
        self.flyout_group = if self.flyout_group == next {
            None
        } else {
            next
        };
        if let (Some((index, _)), Some(window)) = (group, self.window()) {
            // Each button is 30px with 2px between; a flyout adds its 12px chevron.
            let y = 12.0
                + 30.0
                + 8.0
                + 8.0
                + 6.0
                + groups[..index]
                    .iter()
                    .map(|g| 32.0 + if g.len() > 1 { 12.0 } else { 0.0 })
                    .sum::<f32>();
            window.set_flyout_y(y);
        }
        self.refresh_canvas_ui();
    }

    pub fn close_flyout(&mut self) {
        self.flyout_group = None;
        self.refresh_canvas_ui();
    }

    /// A pointer event over the canvas region (logical pixels in the region).
    pub fn canvas_pointer(
        &mut self,
        kind: PointerKind,
        x: f64,
        y: f64,
        button: u8,
        mods: Modifiers,
    ) {
        let Some(app) = self.app() else { return };
        if kind == PointerKind::Down && self.picker_eyedropper_active() {
            if !self.eyedropper_press(x, y, mods.alt) {
                self.sample_eyedropper_at(x, y);
            }
            return;
        }
        if self.play_pointer(kind, x, y, button) {
            return;
        }
        self.alt_held = mods.alt;
        let cursor = app.borrow().viewport.screen_to_canvas(x, y);
        app.borrow_mut().canvas_cursor = Some(cursor);
        if self.comment_pointer(kind, x, y, button) {
            return;
        }
        if kind == PointerKind::Down && button == 0 {
            self.zoom_spring.pointer_down();
        }
        let is_sticky = app.borrow().editor.view.active_tool == "STICKY";
        if kind == PointerKind::Down && button == 2 && !is_sticky {
            self.select_at_context_point(x, y);
            self.refresh_canvas_ui();
            self.refresh_menu();
            (self.redraw)();
            self.open_canvas_context_menu(x, y);
            return;
        }
        if kind == PointerKind::Up && button == 2 && !is_sticky {
            return;
        }
        if kind == PointerKind::Down {
            let mut app = app.borrow_mut();
            app.input.snapping = self.snapping();
            app.selected_guide = None;
        }
        let was_text = app.borrow().input.text.is_some();
        let result = app.borrow_mut().pointer(kind, x, y, button, mods);
        let redraw = match result {
            Ok(redraw) => redraw,
            Err(error) => {
                self.toast(&error, super::ToastTone::Error);
                true
            }
        };
        let (now_text, cursor) = {
            let app = app.borrow();
            (
                app.input.text.clone(),
                app.input.text.as_ref().map(|s| (s.cursor, s.anchor)),
            )
        };
        self.refresh_canvas_ui();
        if let (Some(session), Some(window)) = (&now_text, self.window())
            && (!was_text || kind == PointerKind::Up)
        {
            self.place_text_field(&window);
            window.invoke_focus_text();
            if let Some((cursor, anchor)) = cursor {
                let bytes = |units: usize| {
                    String::from_utf16_lossy(&session.text[..units.min(session.text.len())]).len()
                };
                window.invoke_set_text_cursor(bytes(cursor) as i32, bytes(anchor) as i32);
            }
        }
        let now_tweening = app.borrow().editor.is_viewport_tweening();
        if now_tweening {
            self.schedule_viewport_tween();
        }
        if (kind == PointerKind::Up || kind == PointerKind::Cancel)
            && (button == 0 || kind == PointerKind::Cancel)
            && let Some(restore) = self.zoom_spring.pointer_up()
        {
            self.set_tool(restore);
        }
        if kind == PointerKind::Up {
            // An edit may have made the document unsaved: the tab shows its dot.
            self.workspace.borrow_mut().sync_tabs();
            self.refresh_tabs();
        }
        if redraw || kind != PointerKind::Move {
            self.refresh_menu();
            (self.redraw)();
        }
    }

    /// Moves the invisible text field under the caret, so an input method opens its candidates
    /// there.
    fn place_text_field(&self, window: &crate::MainWindow) {
        let Some(app) = self.app() else { return };
        let app = app.borrow();
        let Some(session) = &app.input.text else {
            return;
        };
        let Some(node) = app.document.graph().node(&session.node_id) else {
            return;
        };
        let world = app.document.graph().world_matrix_of(node);
        let (x, y) = scene_graph::matrix::map_point(&world, 0.0, 0.0);
        let (sx, sy) = app.viewport.canvas_to_screen(x, y);
        let canvas = app.active_canvas();
        window.set_caret_x((canvas.x + sx) as f32);
        window.set_caret_y((canvas.y + sy) as f32);
    }

    /// An input method event while typing (winit's `WindowEvent::Ime`): the composition shows
    /// inline in the layer's text, the input method's candidate window sits at the caret, and
    /// a commit or a cancel hands the text back to the field. Returns whether a text edit took
    /// it.
    pub fn ime_event(&mut self, event: &crate::ImeEvent) -> bool {
        let Some(app) = self.app() else { return false };
        let result = app.borrow_mut().ime(event);
        let changed = match result {
            Ok(changed) => changed,
            Err(error) => {
                self.toast(&error, super::ToastTone::Error);
                true
            }
        };
        if !changed {
            return false;
        }
        if let Some(window) = self.window() {
            let (composing, field, caret) = {
                let app = app.borrow();
                let session = app.input.text.as_ref();
                let field = session.map(|session| {
                    let bytes = |units: usize| {
                        String::from_utf16_lossy(&session.text[..units.min(session.text.len())])
                            .len()
                    };
                    (
                        session.string(),
                        bytes(session.cursor),
                        bytes(session.anchor),
                    )
                });
                (app.composing(), field, app.caret_screen_rect())
            };
            // The field holds no composition; once it ends the field takes the text the
            // composition left, so typing goes on from there.
            if !composing && let Some((text, cursor, anchor)) = field {
                window.set_edit_text(text.into());
                window.invoke_set_text_cursor(cursor as i32, anchor as i32);
            }
            if let Some((x, y, height)) = caret {
                let canvas = self.active_canvas();
                set_ime_cursor_area(&window, canvas.x + x, canvas.y + y, height);
            }
        }
        self.refresh_canvas_ui();
        (self.redraw)();
        true
    }

    /// The text field's text or caret changed.
    pub fn text_edited(&mut self, text: &str, cursor: usize, anchor: usize) {
        let Some(app) = self.app() else { return };
        match app.borrow_mut().text_edited(text, cursor, anchor) {
            Ok(false) => return,
            Ok(true) => {}
            Err(error) => self.toast(&error, super::ToastTone::Error),
        }
        (self.redraw)();
    }

    /// Keys the canvas takes before the shortcuts: Escape ends a text edit or a drag, arrows
    /// nudge (`bindNudgeKeys`), Space holds the hand. Returns whether the key was consumed.
    pub fn canvas_key(&mut self, event: &ui_commands::KeyEvent) -> bool {
        let Some(app) = self.app() else { return false };
        if event.code == "AltLeft" || event.code == "AltRight" || event.key == "Alt" {
            self.alt_held = true;
            self.refresh_canvas_ui();
        }
        if event.key == " " && !app.borrow().input.text.is_some() {
            let mut app = app.borrow_mut();
            if !app.input.space_held {
                app.input.space_held = true;
                drop(app);
                self.refresh_canvas_ui();
            }
            return true;
        }
        if (event.code == "Enter" || event.code == "Escape") && app.borrow().editor.pen_active() {
            let result = {
                let mut app = app.borrow_mut();
                let app = &mut *app;
                app.dirty = true;
                let crate::App {
                    document,
                    editor,
                    input,
                    ..
                } = app;
                input.finish_pen(editor, document.graph_mut(), event.code == "Escape")
            };
            if let Err(error) = result {
                self.toast(&error, super::ToastTone::Error);
            }
            self.refresh_canvas_ui();
            self.refresh_menu();
            (self.redraw)();
            return true;
        }
        // Home and End while typing (`canvas/text-edit/navigation.ts`): the platform field on
        // macOS leaves them to scrolling, so the canvas moves the caret to the line's edge.
        if (event.code == "Home" || event.code == "End")
            && !event.meta_key
            && !event.ctrl_key
            && !event.alt_key
            && app.borrow().input.text.is_some()
        {
            let cursor = {
                let mut app = app.borrow_mut();
                let app = &mut *app;
                app.dirty = true;
                app.input.text.as_mut().map(|session| {
                    session.to_line_edge(event.code == "End", event.shift_key);
                    let bytes = |units: usize| {
                        String::from_utf16_lossy(&session.text[..units.min(session.text.len())])
                            .len()
                    };
                    (bytes(session.cursor), bytes(session.anchor))
                })
            };
            if let (Some((cursor, anchor)), Some(window)) = (cursor, self.window()) {
                window.invoke_set_text_cursor(cursor as i32, anchor as i32);
            }
            self.refresh_canvas_ui();
            (self.redraw)();
            return true;
        }
        // ⌘B, ⌘I, ⌘U while typing (`canvas/text-edit/keyboard.ts` metaKeyActions).
        let platform_modifier = if cfg!(target_os = "macos") {
            event.meta_key && !event.ctrl_key
        } else {
            event.ctrl_key && !event.meta_key
        };
        let format = match event.code.as_str() {
            "KeyB" => Some(core_editor::e6::TextFormat::Bold),
            "KeyI" => Some(core_editor::e6::TextFormat::Italic),
            "KeyU" => Some(core_editor::e6::TextFormat::Underline),
            _ => None,
        };
        if let Some(format) = format
            && platform_modifier
            && !event.alt_key
            && !event.shift_key
            && app.borrow().input.text.is_some()
        {
            let result = app.borrow_mut().format_text(format);
            if let Err(error) = result {
                self.toast(&error, super::ToastTone::Error);
            }
            self.refresh_canvas_ui();
            self.refresh_menu();
            (self.redraw)();
            return true;
        }
        if event.code == "Escape" {
            if self.paint_escape() {
                return true;
            }
            let handled;
            {
                let mut app = app.borrow_mut();
                let app = &mut *app;
                if app.input.text.is_some() {
                    handled = app.commit_text().unwrap_or(true);
                } else {
                    let crate::App {
                        document,
                        editor,
                        input,
                        ..
                    } = app;
                    handled = input.escape(editor, document.graph_mut()).unwrap_or(false);
                }
                if handled {
                    app.dirty = true;
                }
            }
            if handled {
                if let Some(window) = self.window() {
                    window.invoke_focus_canvas();
                }
                self.refresh_canvas_ui();
                self.refresh_menu();
                (self.redraw)();
                return true;
            }
            return false;
        }
        let state = {
            let app = app.borrow();
            NudgeState {
                selected_count: app.editor.state.selected_ids.len(),
                editing_text: app.input.text.is_some(),
                ..NudgeState::default()
            }
        };
        let nudge = NudgeEvent {
            code: event.code.clone(),
            shift_key: event.shift_key,
            meta_key: event.meta_key,
            ctrl_key: event.ctrl_key,
            alt_key: event.alt_key,
        };
        if let Some((dx, dy)) = nudge_for_key(&state, &nudge, &self.nudge_preferences()) {
            let result = {
                let mut app = app.borrow_mut();
                let app = &mut *app;
                app.dirty = true;
                let crate::App {
                    document, editor, ..
                } = app;
                editor.nudge_selected(document.graph_mut(), dx, dy)
            };
            if let Err(error) = result {
                self.toast(&error, super::ToastTone::Error);
            }
            self.schedule_nudge_commit();
            self.refresh_menu();
            (self.redraw)();
            return true;
        }
        false
    }

    /// `escapeOrDeselect` (`src/app/shell/keyboard/actions.ts:82`): the rotation preview goes,
    /// else the entered containers are left, the selection cleared and the tool set to Move.
    pub fn escape_or_deselect(&mut self) -> bool {
        if self.escape_icon_overlay()
            || self.escape_fonts_overlay()
            || self.escape_boards_overlay()
            || self.escape_check_overlay()
            || self.escape_memory_overlay()
            || self.escape_ui5_overlay()
            || self.escape_u9p2_overlay()
            || self.escape_u9_overlay()
        {
            return true;
        }
        if self.escape_sh_overlay() {
            return true;
        }
        if self.escape_u8_overlay() {
            return true;
        }
        if self.escape_u7_overlay() {
            return true;
        }
        if self.escape_u4_overlay() || self.escape_covering() {
            return true;
        }
        if self.leave_play() {
            return true;
        }
        let Some(app) = self.app() else { return false };
        {
            let mut app = app.borrow_mut();
            if app.input.rotation_preview.take().is_none() {
                app.editor.exit_containers();
                app.editor.clear_selection();
                app.editor.set_active_tool("SELECT");
            }
            app.dirty = true;
        }
        self.refresh_canvas_ui();
        self.refresh_menu();
        (self.redraw)();
        true
    }

    /// `smartDelete` → `selection.delete`: the selected layers go in one undo step.
    pub fn delete_selection(&mut self) -> bool {
        let Some(app) = self.app() else { return false };
        let result = {
            let mut app = app.borrow_mut();
            let app = &mut *app;
            let ids = app.editor.state.selected_ids.clone();
            if ids.is_empty() {
                return false;
            }
            let crate::App {
                document, editor, ..
            } = app;
            let result = editor.delete_nodes(document.graph_mut(), &ids, Some(Vec::new()));
            app.dirty = true;
            result
        };
        if let Err(error) = result {
            self.toast(&error, super::ToastTone::Error);
        }
        self.refresh_menu();
        (self.redraw)();
        true
    }

    /// `nudgeCommitTimer` (`nudge.ts:178`): the run of nudges becomes one undo step 300 ms after
    /// the last one, the timer starting over at each nudge.
    fn schedule_nudge_commit(&mut self) {
        self.nudge_generation += 1;
        let generation = self.nudge_generation;
        let weak = self.self_ref.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(300), move || {
            let Some(shell) = weak.upgrade() else { return };
            let Ok(shell) = shell.try_borrow() else {
                return;
            };
            if shell.nudge_generation != generation {
                return;
            }
            if let Some(app) = shell.app()
                && let Ok(mut app) = app.try_borrow_mut()
            {
                let app = &mut *app;
                let crate::App {
                    document, editor, ..
                } = app;
                let _ = editor.flush_nudge(document.graph_mut());
            }
            shell.refresh_menu();
        });
    }

    /// Steps the `core-editor` viewport zoom glide one frame at a time only while active
    /// (zero polling when idle).
    pub(super) fn schedule_viewport_tween(&mut self) {
        if self.tween_scheduled {
            return;
        }
        self.tween_scheduled = true;
        let weak = self.self_ref.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(16), move || {
            let Some(shell) = weak.upgrade() else { return };
            let still_running = {
                let Ok(mut shell) = shell.try_borrow_mut() else {
                    return;
                };
                shell.tween_scheduled = false;
                let running = if let Some(app) = shell.app()
                    && let Ok(mut app) = app.try_borrow_mut()
                {
                    app.editor.advance_viewport_tween();
                    app.pull_editor_view();
                    app.editor.is_viewport_tweening()
                } else {
                    false
                };
                (shell.redraw)();
                shell.refresh_sh_zoom();
                running
            };
            if still_running && let Ok(mut shell) = shell.try_borrow_mut() {
                shell.schedule_viewport_tween();
            }
        });
    }

    /// The time the held `Z` is measured with, for a test; `None` is the clock.
    pub fn set_key_time(&mut self, at: Option<std::time::Instant>) {
        self.zoom_spring.at = at;
    }

    /// A key went up: Space lets the hand go, Alt restores ZOOM cursor, Z ends spring-loaded zoom.
    pub fn key_released(&mut self, event: &ui_commands::KeyEvent) -> bool {
        if event.key == " "
            && let Some(app) = self.app()
        {
            app.borrow_mut().input.space_held = false;
            self.refresh_canvas_ui();
        }
        if event.code == "AltLeft" || event.code == "AltRight" || event.key == "Alt" {
            self.alt_held = false;
            self.refresh_canvas_ui();
        }
        if event.code == "KeyZ"
            && let Some(app) = self.app()
        {
            let (tool, place) = {
                let a = app.borrow();
                let p = &a.editor.view.place;
                (a.editor.view.active_tool, (p.pan_x, p.pan_y, p.zoom))
            };
            if let Some(restore) = self.zoom_spring.release(tool, place) {
                self.set_tool(restore);
                return true;
            }
        }
        false
    }

    /// Settings › Editor › Nudge (`editing.nudge.small`, `editing.nudge.large`).
    pub fn nudge_preferences(&self) -> NudgePreferences {
        let workspace = self.workspace.borrow();
        let prefs = &workspace.preferences.preferences;
        let read = |key: &str, default: f64| {
            prefs
                .get("editing")
                .and_then(|e| e.get("nudge"))
                .and_then(|n| n.get(key))
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(default)
        };
        NudgePreferences {
            small: read("small", 1.0),
            large: read("large", 10.0),
        }
    }

    /// Settings › Editor › Snapping, for the canvas input of every open document.
    pub fn snapping(&self) -> core_editor::canvas_input::Snapping {
        let workspace = self.workspace.borrow();
        let prefs = &workspace.preferences.preferences;
        let read = |key: &str, default: bool| {
            prefs
                .get("editing")
                .and_then(|e| e.get("snapping"))
                .and_then(|n| n.get(key))
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        core_editor::canvas_input::Snapping {
            geometry: read("geometry", true),
            objects: read("objects", true),
            pixel_grid: read("pixelGrid", true),
            half_pixel: read("halfPixel", false),
        }
    }
}

/// Places the input method's candidate window at the caret (`x`, `y`, `height` in canvas
/// pixels): winit's `set_ime_cursor_area`, in window coordinates. A window without winit (the
/// testing backend) has none to place.
fn set_ime_cursor_area(window: &crate::MainWindow, x: f64, y: f64, height: f64) {
    use slint::ComponentHandle as _;
    use slint::winit_030::WinitWindowAccessor as _;
    use slint::winit_030::winit::dpi::{LogicalPosition, LogicalSize};
    let left = f64::from(window.get_canvas_x()) + x;
    let top = f64::from(window.get_canvas_y()) + y;
    window.window().with_winit_window(|winit| {
        winit.set_ime_cursor_area(
            LogicalPosition::new(left, top),
            LogicalSize::new(1.0, height.max(1.0)),
        );
    });
}
