//! Canvas interaction in the shell (slice U2): the toolbar (`DesktopToolbar.vue`), the canvas
//! pointer events into [`super::canvas_input`], the cursor per tool, the keys the canvas
//! takes itself (Escape, arrows, Delete, Space) and the text field that types into a text layer.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::shell::language::{fill as fill_slots, tr};
use slint::{ComponentHandle as _, SharedString};
use ui_commands::{NudgeEvent, NudgePreferences, NudgeState, nudge_for_key};

use super::Shell;
use super::canvas_input::cursor;
use super::canvas_input::keys::list_step;
use super::keys::Held;
use super::layer_icons::shape_kind_icon;
use super::panels::sync_rows;
use super::windows::when_free;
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
    "SHAPE_WITH_TEXT",
    "CONNECTOR",
    "HAND",
    "ZOOM",
    "COMMENT",
];

/// `toolLabels` (`src/components/toolbar/labels.ts`, English).
pub(super) fn tool_label(tool: &str) -> &'static str {
    match tool {
        "SELECT" => tr("tools", "move", "Move"),
        "SCALE" => tr("tools", "scale", "Scale"),
        "FRAME" => tr("tools", "frame", "Frame"),
        "SECTION" => tr("tools", "section", "Section"),
        "SLICE" => tr("tools", "slice", "Slice"),
        "RECTANGLE" => tr("tools", "rectangle", "Rectangle"),
        "LINE" => tr("tools", "line", "Line"),
        "ELLIPSE" => tr("tools", "ellipse", "Ellipse"),
        "POLYGON" => tr("tools", "polygon", "Polygon"),
        "STAR" => tr("tools", "star", "Star"),
        "PEN" => tr("tools", "pen", "Pen"),
        "PENCIL" => tr("tools", "pencil", "Pencil"),
        "TEXT" => tr("tools", "text", "Text"),
        "STICKY" => tr("tools", "sticky", "Sticky note"),
        "SHAPE_WITH_TEXT" => tr("tools", "shape", "Shape"),
        "CONNECTOR" => tr("tools", "connector", "Connector"),
        "HAND" => tr("tools", "hand", "Hand"),
        "ZOOM" => tr("tools", "zoom", "Zoom"),
        "COMMENT" => tr("tools", "comment", "Comment"),
        _ => "",
    }
}

/// The key the tool shows: the user's own, else the one of `toolShortcuts`.
pub(super) fn tool_shortcut(tool: &str, kind: &str) -> String {
    let id = format!("tool-{tool}");
    let default = default_tool_shortcut(tool, kind);
    if !default.is_empty() || super::keymap::current().has_tool(&id, kind) {
        super::keymap::label(&id, Some(default.to_owned())).unwrap_or_default()
    } else {
        String::new()
    }
}

/// `toolShortcuts` (`TOOL_SHORTCUTS`, on a board `BOARD_TOOL_SHORTCUTS`, read back per tool).
fn default_tool_shortcut(tool: &str, kind: &str) -> &'static str {
    if kind == "board" {
        return match tool {
            "SELECT" => "V",
            "HAND" => "H",
            "STICKY" => "S",
            "SECTION" => "⇧S",
            "SHAPE_WITH_TEXT" => "R",
            "CONNECTOR" => "X",
            "TEXT" => "T",
            "COMMENT" => "C",
            "ZOOM" => "Z",
            _ => "",
        };
    }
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

thread_local! {
    /// The parsed icons by tool: the toolbar is filled again after every edit.
    static TOOL_ICONS: RefCell<HashMap<String, slint::Image>> = RefCell::default();
}

/// `toolIcons` (`src/components/icons/index.ts:44`), lucide.
pub(super) fn tool_icon(tool: &str) -> slint::Image {
    TOOL_ICONS.with_borrow_mut(|icons| match icons.get(tool) {
        Some(icon) => icon.clone(),
        None => icons
            .entry(tool.to_owned())
            .or_insert(parsed_tool_icon(tool))
            .clone(),
    })
}

fn parsed_tool_icon(tool: &str) -> slint::Image {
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
        "SHAPE_WITH_TEXT" => include_bytes!("../../ui/icons/shapes.svg"),
        "CONNECTOR" => include_bytes!("../../ui/icons/spline.svg"),
        "HAND" => include_bytes!("../../ui/icons/hand.svg"),
        "ZOOM" => include_bytes!("../../ui/icons/zoom-in.svg"),
        "COMMENT" => include_bytes!("../../ui/icons/message-circle.svg"),
        _ => include_bytes!("../../ui/icons/mouse-pointer.svg"),
    };
    slint::Image::load_from_svg_data(svg).unwrap_or_default()
}

/// `toolTip(label, shortcut)` (`src/app/editor/toolbar/shortcuts.ts`): `Label (K)`.
fn tool_tip(tool: &str, kind: &str) -> String {
    let shortcut = tool_shortcut(tool, kind);
    if shortcut.is_empty() {
        tool_label(tool).to_owned()
    } else {
        format!("{} ({shortcut})", tool_label(tool))
    }
}

fn options_label(tool: &str) -> String {
    fill_slots(
        tr("editor", "toolOptions", "{tool} options"),
        &[("tool", tool)],
    )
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
pub fn tool_cursor(tool: &str, panning: bool, alt: bool) -> i32 {
    if panning {
        return 4;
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
        | "PEN" | "PENCIL" | "STICKY" | "SHAPE_WITH_TEXT" | "CONNECTOR" => 1,
        _ => 0,
    }
}

/// How far `event` nudges the selection of `app`.
fn nudge_of(
    app: &crate::App,
    event: &ui_commands::KeyEvent,
    distances: &NudgePreferences,
) -> Option<(f64, f64)> {
    let state = NudgeState {
        selected_count: app.editor.state.selected_ids.len(),
        editing_text: app.input.text.is_some(),
        ..NudgeState::default()
    };
    let nudge = NudgeEvent {
        code: event.code.clone(),
        shift_key: event.shift_key,
        meta_key: event.meta_key,
        ctrl_key: event.ctrl_key,
        alt_key: event.alt_key,
    };
    nudge_for_key(&state, &nudge, distances)
}

/// A press anywhere in the window, or files dragged into it, ends the run of nudges first: the
/// panels change the document without a command.
pub fn nudge_window_event(
    shell: &std::rc::Rc<std::cell::RefCell<Shell>>,
    event: &slint::winit_030::winit::event::WindowEvent,
) {
    use slint::winit_030::winit::event::{ElementState, TouchPhase, WindowEvent};
    let ends = match event {
        WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
        WindowEvent::Touch(touch) => touch.phase == TouchPhase::Started,
        WindowEvent::HoveredFile(_) | WindowEvent::DroppedFile(_) => true,
        _ => false,
    };
    if ends && let Ok(mut shell) = shell.try_borrow_mut() {
        shell.end_nudges();
    }
}

/// Hands the modifiers held on a window to its shell, and that the window lost the focus or went out of sight. On a
/// Mac AppKit tells these within the call that brings another window forward, such as the built-in browser's, and the
/// shell can be in the middle of that call.
pub struct WindowState {
    shell: Weak<RefCell<Shell>>,
    /// The last word on them, as a busy shell hears of it later.
    held: Rc<Cell<Held>>,
}

impl WindowState {
    pub fn new(shell: Weak<RefCell<Shell>>) -> Self {
        Self {
            shell,
            held: Rc::default(),
        }
    }

    pub fn event(&self, event: &slint::winit_030::winit::event::WindowEvent) {
        use slint::winit_030::winit::event::WindowEvent;
        let shell = Weak::clone(&self.shell);
        match event {
            WindowEvent::ModifiersChanged(modifiers) => {
                self.held.set(Held::from_winit(modifiers.state()));
                let held = Rc::clone(&self.held);
                when_free(shell, move |shell| shell.follow_modifiers(held.get()));
            }
            WindowEvent::Focused(false) => when_free(shell, Shell::window_blur),
            WindowEvent::Occluded(true) => when_free(shell, Shell::window_hide),
            _ => {}
        }
    }
}

impl Shell {
    /// The toolbar, cursor and text field for the editor in front.
    pub fn refresh_canvas_ui(&mut self) {
        let Some(window) = self.window() else { return };
        let app = self.app();
        if let Some(app) = &app
            && let Ok(mut app) = app.try_borrow_mut()
        {
            app.fit_empty_label();
        }
        let (tool, text, kind) = match &app {
            Some(app) => {
                let app = app.borrow();
                let view = &app.editor.view;
                (view.active_tool, app.input.text.clone(), view.document_kind)
            }
            None => ("SELECT", None, "design"),
        };
        let shape_kind = self.shape_tool_kind();
        let selection = |group: &[&'static str]| -> &'static str {
            if group.contains(&tool) {
                return tool;
            }
            self.flyout_selected
                .iter()
                .find(|(first, chosen)| *first == group[0] && group.contains(chosen))
                .map_or(group[0], |(_, chosen)| *chosen)
        };
        let groups = self.dock_groups();
        let tools: Vec<ToolButtonData> = groups
            .iter()
            .map(|group| {
                if app_documents::preferences::TOOLBAR_ACTIONS.contains(&group[0]) {
                    return ToolButtonData {
                        id: group[0].into(),
                        flyout: group.len() > 1,
                        options_label: options_label(&super::toolbar::entry_label(group[0])).into(),
                        ..ToolButtonData::default()
                    };
                }
                let shown = selection(group);
                ToolButtonData {
                    id: shown.into(),
                    label: tool_label(shown).into(),
                    tip: tool_tip(shown, kind).into(),
                    // `ShapeToolButton`: the kind picked last.
                    icon: if shown == "SHAPE_WITH_TEXT" {
                        shape_kind_icon(shape_kind)
                    } else {
                        tool_icon(shown)
                    },
                    active: group.contains(&tool),
                    flyout: group.len() > 1,
                    options_label: options_label(tool_label(group[0])).into(),
                }
            })
            .collect();
        // How far along the dock a button starts: 6px of padding, then 42px each with 2px between. The pickers open
        // over their button; without it over the middle of the tools.
        let along = |entry: &str| -> f32 {
            let at = groups.iter().position(|group| group.contains(&entry));
            6.0 + at.map_or(groups.len() as f32 / 2.0, |at| at as f32) * 44.0
        };
        let bar = window.global::<crate::ToolbarUi>();
        bar.set_insert_icon_top(along("insert-icon"));
        bar.set_shape_top(along("SHAPE_WITH_TEXT"));
        let keys = |id: &str, first: &str| {
            super::keymap::label(id, Some(first.to_owned())).unwrap_or_default()
        };
        bar.set_search_keys(keys("command-palette", "⌘K").into());
        bar.set_sheet_keys(keys("keyboard-shortcuts", "?").into());
        let frame = window.global::<crate::Frame>();
        frame.set_left_keys(keys("view-layers-panel", "⌥1").into());
        frame.set_right_keys(keys("view-properties-panel", "⌥2").into());
        sync_rows(window.get_tools(), tools, |m| window.set_tools(m));
        window.set_toolbar_label(tr("settings", "toolbar", "Toolbar").into());
        self.refresh_canvas_cursor(&window);
        self.refresh_loupe();
        self.refresh_canvas_editors();
        match text {
            Some(session) => {
                let typed = session.string();
                if window.get_edit_text().as_str() != typed {
                    window.set_edit_text(typed.into());
                }
                window.set_text_editing(true);
            }
            // A live field of the playing prototype types with it.
            None if self.types_in_play() => {}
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
                            label: super::toolbar::entry_label(member).into(),
                            shortcut: tool_shortcut(member, kind).into(),
                            icon: super::toolbar::entry_icon(member),
                            checked: selection(g) == *member
                                && !app_documents::preferences::TOOLBAR_ACTIONS.contains(member),
                        })
                        .collect()
                })
                .unwrap_or_default();
            sync_rows(window.get_flyout_rows(), rows, |m| {
                window.set_flyout_rows(m)
            });
        }
        window.set_flyout_open(self.flyout_group.is_some());
        self.follow_empty();
        self.refresh_sh_zoom();
    }

    /// The cursor of the tool, or of what is under the pointer (`cursor` in `EditorCanvas.vue`).
    pub(super) fn refresh_canvas_cursor(&self, window: &crate::MainWindow) {
        let shown = match self.app() {
            Some(app) if self.picker_eyedropper_active() => {
                cursor::of_tool("EYEDROPPER", app.borrow().canvas_tool_cursor(self.alt_held))
            }
            // `BUTTON_RESET`: a live control to press.
            Some(app) if (app.borrow().play()).is_some_and(|play| play.islands().over()) => {
                cursor::of_gesture("pointer")
            }
            Some(app) if (app.borrow().play()).is_some_and(|play| play.islands().over_text()) => {
                cursor::of_gesture("text")
            }
            Some(app) => {
                let app = app.borrow();
                let panning = matches!(
                    app.input.drag,
                    Some(core_editor::canvas_input::Drag::Pan(_))
                );
                if app.input.link.is_some() {
                    cursor::of_gesture("pointer")
                } else if let Some(over) = app.input.gesture.cursor.as_deref().filter(|_| !panning)
                {
                    cursor::of_gesture(over)
                } else {
                    cursor::of_tool(
                        app.editor.view.active_tool,
                        app.canvas_tool_cursor(self.alt_held),
                    )
                }
            }
            None => cursor::of_tool("SELECT", 0),
        };
        window.set_canvas_cursor(shown.named);
        if let Some(drawn) = &shown.drawn {
            window.set_canvas_cursor_image(drawn.image.clone());
            window.set_canvas_cursor_hot_x(drawn.hot_x);
            window.set_canvas_cursor_hot_y(drawn.hot_y);
        }
        window.set_canvas_cursor_drawn(shown.drawn.is_some());
    }

    /// A toolbar button or flyout row picked `tool`.
    pub fn choose_tool(&mut self, tool: &str) {
        let Some(name) = RUNNABLE_TOOLS.iter().find(|t| **t == tool) else {
            return;
        };
        self.eyedropper_dropped();
        let groups = self.dock_groups();
        if let Some(group) = groups.iter().find(|g| g.contains(name)) {
            self.flyout_selected.retain(|(first, _)| *first != group[0]);
            self.flyout_selected.push((group[0], name));
        }
        // Space held down gives the picked tool back, not the one before it.
        if let Some(app) = self.app() {
            app.borrow_mut().input.tool_before_space = None;
        }
        if *name == "COMMENT" {
            // The notes are listed in the panel at the right.
            self.show_properties();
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
            let _ = input.cancel(editor, document.graph_mut());
            if editor.pen_active() && !matches!(tool, "PEN" | "HAND" | "ZOOM") {
                finished = Some(input.finish_pen(editor, document.graph_mut(), false));
            }
            if editor.view.active_tool == "CONNECTOR" && tool != "CONNECTOR" {
                let _ = input.leave_connector(editor, document.graph_mut());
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
        let groups = self.dock_groups();
        let next = groups
            .iter()
            .find(|group| group.contains(&tool))
            .map(|group| group[0].to_owned());
        self.flyout_group = if self.flyout_group == next {
            None
        } else {
            next
        };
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
        if matches!(kind, PointerKind::Down | PointerKind::Move) {
            self.loupe_follows(Some((x, y)));
        }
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
        self.end_title_edit_on(kind);
        // `useCanvasLinks`: ⌘ and a click on a link follow it, whatever else is there.
        let held = mods.control || mods.meta;
        if kind == PointerKind::Down && button == 0 {
            let link = app.borrow_mut().followable_link(x, y, held);
            if let Some(link) = link {
                self.follow_hyperlink(&link);
                return;
            }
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
            let snapping = self.snapping();
            app.input.snapping = snapping;
            app.editor.set_user_name(self.comments.borrow().author());
            app.input.gesture.snapping = canvas_input::move_snap::SnapPrefs {
                objects: snapping.objects,
                pixel_grid: snapping.pixel_grid,
                half_pixel: snapping.half_pixel,
            };
            app.input.gesture.big_nudge = Some(self.nudge_preferences().large);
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
        self.follow_gradient_edit();
        if kind == PointerKind::Move {
            let mut app = app.borrow_mut();
            let link = app.followable_link(x, y, held);
            app.input.link = link;
            drop(app);
            if let Some(window) = self.window() {
                self.refresh_canvas_cursor(&window);
            }
            if redraw {
                self.refresh_menu();
                (self.redraw)();
            }
            if self.viewport_tweening() {
                self.schedule_viewport_tween();
            }
            return;
        }
        self.refresh_canvas_ui();
        let typing = app.borrow().input.text.is_some();
        if typing
            && (!was_text || kind == PointerKind::Up)
            && let Some(window) = self.window()
        {
            self.focus_text_field(&window);
        }
        if self.viewport_tweening() {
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
        self.refresh_menu();
        (self.redraw)();
    }

    fn viewport_tweening(&self) -> bool {
        self.app()
            .is_some_and(|app| app.borrow().editor.is_viewport_tweening())
    }

    pub(super) fn canvas_dragging(&self) -> bool {
        self.app().is_some_and(|app| app.borrow().input.dragging())
    }

    /// After each turn of the wheel the window tells the pointer's place again, as the page moved under it. Finding
    /// the layer there takes a walk over all of them, so it is done once for all the turns that are waiting.
    pub(super) fn look_under_pointer_later(
        &mut self,
        shell: &std::rc::Weak<std::cell::RefCell<super::Shell>>,
    ) {
        if std::mem::replace(&mut self.look_waits, true) {
            return;
        }
        let shell = shell.clone();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let Some(shell) = shell.upgrade() else { return };
            let Ok(mut shell) = shell.try_borrow_mut() else {
                return;
            };
            shell.look_waits = false;
            if let Some((x, y, mods)) = shell.pointer_at {
                shell.canvas_area_pointer(PointerKind::Move, f64::from(x), f64::from(y), 0, mods);
            }
        });
    }

    /// The pointer left the canvas: nothing is hovered or measured any more.
    pub fn canvas_left(&mut self) {
        self.loupe_follows(None);
        let Some(app) = self.app() else { return };
        {
            let mut app = app.borrow_mut();
            let app = &mut *app;
            app.input.leave(&mut app.editor);
            app.dirty = true;
        }
        self.refresh_canvas_ui();
        (self.redraw)();
    }

    /// The window lost the keyboard: the drag in progress, the held keys and Space's hand go.
    pub(super) fn canvas_blur(&mut self) {
        let Some(app) = self.app() else { return };
        self.alt_held = false;
        let result = {
            let mut app = app.borrow_mut();
            let crate::App {
                document,
                editor,
                input,
                dirty,
                ..
            } = &mut *app;
            *dirty = true;
            input.cancel(editor, document.graph_mut())
        };
        if let Err(error) = result {
            self.toast(&error, super::ToastTone::Error);
        }
        self.release_space();
        self.release_zoom_key();
        self.refresh_canvas_ui();
        (self.redraw)();
    }

    /// `spring.reset()`: Z and the button count as let go, so a held Z gives its tool back.
    fn release_zoom_key(&mut self) {
        let Some((tool, place)) = self.app().map(|app| {
            let a = app.borrow();
            let p = &a.editor.view.place;
            (a.editor.view.active_tool, (p.pan_x, p.pan_y, p.zoom))
        }) else {
            return;
        };
        let released = self.zoom_spring.release(tool, place);
        let after_drag = self.zoom_spring.pointer_up();
        if let Some(restore) = released.or(after_drag) {
            self.set_tool(restore);
        }
    }

    /// Ends what is still being done in a document that is about to close, so that it counts as a
    /// change and is kept with the rest.
    pub(crate) fn settle(&mut self, app: &std::rc::Rc<std::cell::RefCell<crate::App>>) {
        if self
            .app()
            .is_some_and(|front| std::rc::Rc::ptr_eq(&front, app))
        {
            self.flush_icon_color();
            self.comp_settle();
        }
        let settled = app.borrow_mut().settle();
        if let Err(error) = settled {
            self.toast(&error, super::ToastTone::Error);
        }
    }

    /// Gives back the tool Space put aside for the hand.
    fn release_space(&mut self) {
        let before = self
            .app()
            .and_then(|app| app.borrow_mut().input.tool_before_space.take());
        if let Some(tool) = before {
            self.set_tool(tool);
        }
    }

    /// A press on the canvas keeps the title being renamed.
    fn end_title_edit_on(&mut self, kind: PointerKind) {
        if kind == PointerKind::Down {
            self.end_title_edit(true);
        }
    }

    /// Enter, Tab and the opacity digits on the selection (`confirmOrEditSelection`,
    /// `opacityDigit`, the sibling keys).
    pub(super) fn selection_key(&mut self, event: &ui_commands::KeyEvent) -> bool {
        let Some(app) = self.app() else { return false };
        let result = app.borrow_mut().selection_key(event);
        let typing = app.borrow().input.text.is_some();
        self.refresh_canvas_ui();
        if typing && let Some(window) = self.window() {
            self.focus_text_field(&window);
        }
        self.after_panel_edit();
        match result {
            Ok(taken) => taken,
            Err(error) => {
                self.toast(&error, super::ToastTone::Error);
                true
            }
        }
    }

    /// Hands the keys to the invisible text field, its caret where the canvas shows it.
    fn focus_text_field(&self, window: &crate::MainWindow) {
        let Some(app) = self.app() else { return };
        let Some((cursor, anchor)) = app.borrow().input.text.as_ref().map(|session| {
            let bytes = |units: usize| {
                String::from_utf16_lossy(&session.text[..units.min(session.text.len())]).len()
            };
            (bytes(session.cursor), bytes(session.anchor))
        }) else {
            return;
        };
        self.place_text_field(window);
        window.invoke_focus_text();
        window.invoke_set_text_cursor(cursor as i32, anchor as i32);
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
        if self.play_typed(text, cursor, anchor) {
            return;
        }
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
        if self.replays() {
            // The copy that plays is not edited; its bar has the keys while it has the focus.
            if event.key == "Escape" {
                self.stop_replay();
            }
            return true;
        }
        if event.code == "AltLeft" || event.code == "AltRight" || event.key == "Alt" {
            self.alt_held = true;
            self.refresh_canvas_ui();
        }
        self.canvas_modifier(&event.code, true);
        if event.key == " " && app.borrow().input.text.is_none() {
            let held = app.borrow_mut().hold_parents(true);
            match held {
                Ok(false) => {}
                Ok(true) => {
                    (self.redraw)();
                    return true;
                }
                Err(error) => self.toast(&error, super::ToastTone::Error),
            }
            // `bindSpaceHandTool`: the hand while Space is held, then the tool before it.
            if event.meta_key || event.ctrl_key || event.alt_key {
                return false;
            }
            let (tool, before) = {
                let app = app.borrow();
                (app.editor.view.active_tool, app.input.tool_before_space)
            };
            if before.is_none() && tool != "HAND" {
                self.set_tool("HAND");
                app.borrow_mut().input.tool_before_space = Some(tool);
            }
            return true;
        }
        let distances = self.nudge_preferences();
        let path = app
            .borrow_mut()
            .path_key(&super::keymap::path_event(event), distances);
        if self.path_changed(path) {
            return true;
        }
        if matches!(event.code.as_str(), "Delete" | "Backspace")
            && self.delete_picked_guide(&event.code)
        {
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
        if app.borrow().input.text.is_some()
            && let Some(step) = list_step(event)
        {
            let result = app.borrow_mut().list_key(step);
            let taken = match result {
                Ok(taken) => taken,
                Err(error) => {
                    self.toast(&error, super::ToastTone::Error);
                    true
                }
            };
            if taken {
                self.refresh_canvas_ui();
                if let Some(window) = self.window() {
                    self.focus_text_field(&window);
                }
                self.after_panel_edit();
            }
            // Outside a list Tab still belongs to the typing, not to the layers.
            return true;
        }
        if event.code == "Escape" {
            // A drag on the canvas, such as of a gradient's handle, goes before the open picker.
            if !app.borrow().input.dragging() && self.paint_escape() {
                return true;
            }
            let handled;
            {
                let mut app = app.borrow_mut();
                let app = &mut *app;
                if app.input.text.is_some() {
                    handled = app.commit_text().unwrap_or(true);
                } else {
                    handled = app.escape_drag().unwrap_or(false);
                }
                if handled {
                    app.dirty = true;
                }
            }
            if handled {
                self.follow_gradient_edit();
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
        let nudge = nudge_of(&app.borrow(), event, &distances);
        if let Some((dx, dy)) = nudge {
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
            || self.close_export_card()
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
        if self.close_over_canvas() {
            return true;
        }
        // `FollowFrame.vue`: Escape is the Stop following button, once nothing is open over the canvas.
        if self.followed().is_some() {
            self.stop_following();
            return true;
        }
        if self.leave_play() {
            return true;
        }
        if self.escape_image_edit() {
            return true;
        }
        let Some(app) = self.app() else { return false };
        let mut failed = None;
        {
            let mut app = app.borrow_mut();
            let path = match app.finish_path() {
                Ok(open) => open,
                Err(error) => {
                    failed = Some(error);
                    true
                }
            };
            if !path && app.input.rotation_preview.take().is_none() {
                app.editor.exit_containers();
                app.editor.clear_selection();
                app.editor.set_active_tool("SELECT");
            }
            app.dirty = true;
        }
        if let Some(error) = failed {
            self.toast(&error, super::ToastTone::Error);
        }
        self.refresh_canvas_ui();
        self.refresh_menu();
        (self.redraw)();
        true
    }

    /// The selected ruler guide goes, unless a text is being typed. Returns whether one was.
    pub fn delete_picked_guide(&mut self, code: &str) -> bool {
        let Some(app) = self.app() else { return false };
        if app.borrow().input.text.is_some() {
            return false;
        }
        let taken = app.borrow_mut().delete_guide(code);
        match taken {
            Ok(false) => return false,
            Ok(true) => self.after_panel_edit(),
            Err(error) => self.toast(&error, super::ToastTone::Error),
        }
        true
    }

    /// Whether Delete has a ruler guide or a part of the open path to take, with or without a
    /// selected layer.
    pub(super) fn delete_has_a_part(&self) -> bool {
        let Some(app) = self.app() else { return false };
        let app = app.borrow();
        app.input.text.is_none()
            && (app.selected_guide.is_some()
                || app.input.gesture.node_edit.as_ref().is_some_and(|path| {
                    !path.selected_vertices.is_empty()
                        || !path.selected_segments.is_empty()
                        || !path.selected_handles.is_empty()
                }))
    }

    /// `smartDelete`: the selected parts of the path being edited. Returns whether there were any.
    pub fn delete_path_part(&mut self, break_open: bool) -> bool {
        let Some(app) = self.app() else { return false };
        let result = app.borrow_mut().delete_path_part(break_open);
        self.path_changed(result)
    }

    /// Shows what a key did to the path being edited, or why it failed.
    fn path_changed(&mut self, result: Result<bool, String>) -> bool {
        match result {
            Ok(false) => return false,
            Ok(true) => {}
            Err(error) => self.toast(&error, super::ToastTone::Error),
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

    /// Ends the run of nudges in front of anything else the user or an agent does, which would
    /// otherwise be recorded as the older step of the two and undone after them.
    pub(crate) fn end_nudges(&mut self) {
        let ended = self.app().map(|app| app.borrow_mut().end_nudges());
        if let Some(Err(error)) = ended {
            self.toast(&error, super::ToastTone::Error);
        }
    }

    /// Whether the key goes on with a run of nudges: an arrow that moves the selection, or a key
    /// held with it.
    pub(super) fn goes_on_nudging(&self, event: &ui_commands::KeyEvent) -> bool {
        if matches!(event.key.as_str(), "Shift" | "Control" | "Alt" | "Meta") {
            return true;
        }
        let Some(app) = self.app() else { return false };
        nudge_of(&app.borrow(), event, &self.nudge_preferences()).is_some()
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
                app.catch_up();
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
            let let_go = app.borrow_mut().hold_parents(false);
            if let Err(error) = let_go {
                self.toast(&error, super::ToastTone::Error);
            }
            self.release_space();
        }
        self.canvas_modifier(&event.code, false);
        if event.code == "AltLeft" || event.code == "AltRight" || event.key == "Alt" {
            self.alt_held = false;
            self.refresh_canvas_ui();
        }
        let lets_zoom_go = super::keymap::current()
            .keys("tool-ZOOM")
            .iter()
            .any(|key| key.code == event.code);
        if lets_zoom_go && let Some(app) = self.app() {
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

    /// A modifier key changed what the canvas measures, hovers or marks.
    fn canvas_modifier(&mut self, code: &str, held: bool) {
        let Some(app) = self.app() else { return };
        let changed = app.borrow_mut().modifier_key(code, held);
        match changed {
            Ok(false) => {}
            Ok(true) => (self.redraw)(),
            Err(error) => self.toast(&error, super::ToastTone::Error),
        }
    }

    /// Settings › Canvas › Arrow keys (`editing.nudge.small`, `editing.nudge.large`).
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

    /// Settings › Canvas › Snapping, for the canvas input of every open document.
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
