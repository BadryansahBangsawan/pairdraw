//! The context menu of the canvas, the layers and the pages (`canvas/CanvasMenu.vue`,
//! `src/app/editor/canvas/menu/`, `menu-model/canvas.ts`, `PagesPanel.vue`): the entries as data,
//! the pointer and key rules of Reka's menu, and what each entry does. `ui/context-menu.slint`
//! draws and places it.

use std::time::Duration;

use app_clipboard::Vector;
use scene_graph::scene::Graph;
use scene_graph::scene::guides::GuideOwners;
use scene_graph::types::{CanvasGuideAxis, JsString, SceneNode};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, ModelRc, Timer, TimerMode, VecModel};
use ui_commands::{KeyEvent, MenuLabels as _};

use super::comments::CommentAction;
use super::home_lists::EntryAction;
use super::language::native;
use super::selection_bar::note_place;
use super::toolbar::ToolbarAction;
use super::{Labels, Shell, ToastTone, commands, keymap, shortcut_platform, text_or};
use crate::clipboard::ClipboardAction;
use crate::export::{
    ExportRequestOptions, ExportTarget, HtmlExportSettings, copy_svg, export_target,
};
use crate::{App, ContextMenuUi, ContextRowData, MainWindow, Modifiers, PointerKind};

/// With the space around them, as `context-menu.slint` draws them.
const ROW_HEIGHT: f32 = 36.0;
const SEPARATOR_HEIGHT: f32 = 11.0;
/// Reka's `MenuSubTrigger`: how long the pointer rests on a row before its submenu opens.
const SUB_OPEN_DELAY: Duration = Duration::from_millis(100);
/// How long the pointer may cross other rows on its way to an open submenu.
const GRACE: Duration = Duration::from_millis(300);
const TYPEAHEAD_RESET: Duration = Duration::from_secs(1);
/// Guides answer within 5 screen px (`hitTestGuides`).
const GUIDE_HIT: f64 = 5.0;
/// `selectAtPoint`'s padding around thin layers, in screen px.
const HIT_PAD: f64 = 3.5;
/// A press outside the menu that moves this far is a drag.
const DRAG_START: f64 = 3.0;
/// `min-w-44` of an entry's menu on Home.
const ENTRY_MENU_WIDTH: f64 = 176.0;

/// What an entry does.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    RemoveGuide,
    /// A command of the registry or the app menu.
    Command(&'static str),
    PasteHere,
    PasteAsCode,
    PasteAsText,
    MoveToPage(JsString),
    EditLink,
    OpenLink,
    RemoveLink,
    Vectorize,
    RemoveBackground,
    ReplaceBackground,
    GenerateImageFill,
    CopyAsText,
    /// `"svg"`, `"jsx"` or `"html"`, and what the notice calls it.
    CopyAsCode(&'static str, &'static str),
    CopyNodeId,
    CopyXPath,
    /// Starts a note at the point the menu opened at.
    Note,
    RenamePage,
    DeletePage,
    /// An entry on Home.
    Entry(super::home_lists::EntryAction),
    /// An item of the app menu, by its index, and a file of its recent ones.
    Native(usize),
    Recent(usize),
    /// The toolbar's own menu, and the options of a row of its page.
    Toolbar(super::toolbar::ToolbarAction),
    Comment(CommentAction),
    /// An entry of the "..." menu of the properties.
    Props(super::props::PropsAction),
}

/// One row of a menu: a separator, an action, or a submenu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuEntry {
    pub label: String,
    pub shortcut: String,
    pub disabled: bool,
    /// Drawn in the component colour.
    pub component: bool,
    /// Whether a choice of the menu is on; its rows keep room for the check.
    pub checked: Option<bool>,
    pub action: Option<MenuAction>,
    pub sub: Vec<MenuEntry>,
}

impl MenuEntry {
    pub(super) fn separator() -> Self {
        Self::default()
    }

    pub fn is_separator(&self) -> bool {
        self.action.is_none() && self.sub.is_empty()
    }

    pub(super) fn new(label: String, action: MenuAction) -> Self {
        Self {
            label,
            action: Some(action),
            ..Self::default()
        }
    }

    pub(super) fn submenu(label: String, sub: Vec<MenuEntry>) -> Self {
        Self {
            label,
            sub,
            ..Self::default()
        }
    }

    pub(super) fn shortcut(mut self, shortcut: Option<String>) -> Self {
        self.shortcut = shortcut.unwrap_or_default();
        self
    }

    pub(super) fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub(super) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn selectable(&self) -> bool {
        !self.is_separator() && !self.disabled
    }
}

#[derive(Clone, Debug, PartialEq)]
enum MenuKind {
    Canvas,
    Page(String),
    /// An entry of the list Home shows.
    Entry(String),
    Toolbar,
    /// A row of the toolbar page of Settings.
    ToolbarRow(String),
    /// Entries of another part of the window, such as a comment's.
    List,
    /// The list of a button of the Design panel.
    Dropdown,
}

impl MenuKind {
    /// Reka's modal menus: a press outside only closes them.
    fn modal(&self) -> bool {
        !matches!(self, Self::Canvas | Self::List)
    }
}

/// Where a list menu opens: at the pointer, or under the end of the button that opened it.
#[derive(Clone, Copy)]
pub(super) struct ListPlace {
    x: f32,
    y: f32,
    min_width: f32,
    /// The size of the square button above the menu.
    button: Option<f32>,
}

/// `side-offset` of a dropdown.
const DROPDOWN_GAP: f32 = 4.0;

impl ListPlace {
    pub(super) fn pointer(x: f32, y: f32, min_width: f32) -> Self {
        Self {
            x,
            y,
            min_width,
            button: None,
        }
    }

    /// Under a button at `(x, y)`, `size` wide and high, the ends level.
    pub(super) fn under((x, y, size): (f32, f32, f32), min_width: f32) -> Self {
        Self {
            x: x + size,
            y: y + size + DROPDOWN_GAP,
            min_width,
            button: Some(size),
        }
    }
}

/// A press outside the open menu, until its button is up.
struct OutsidePress {
    x: f64,
    y: f64,
    button: i32,
    dragging: bool,
}

/// Reka's grace area: where a pointer heading for the open submenu keeps it.
struct Grace {
    to_right: bool,
    area: [(f64, f64); 5],
}

#[derive(Default)]
pub struct ContextMenuState {
    kind: Option<MenuKind>,
    entries: Vec<MenuEntry>,
    highlighted: Option<usize>,
    sub_row: Option<usize>,
    sub_highlighted: Option<usize>,
    /// The keys go to the submenu.
    in_sub: bool,
    /// Where the menu opened on the canvas, for "Paste here".
    cursor: Option<Vector>,
    /// The button the menu hangs under: left, top, size. A press on it only closes the menu.
    button: Option<(f64, f64, f64)>,
    pointer_x: f64,
    to_right: bool,
    /// The pointer's last place on the open submenu's row.
    on_trigger: Option<(f64, f64)>,
    grace: Option<Grace>,
    typed: String,
    press: Option<OutsidePress>,
    open_timer: Timer,
    grace_timer: Timer,
    typed_timer: Timer,
}

// ---------------------------------------------------------------------------------------------
// Entries

fn label(key: &str) -> String {
    text_or("menu", key, key)
}

fn node_kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn metadata_shortcut(id: &str) -> Option<String> {
    let shortcut = ui_commands::editor_command_metadata(id).and_then(|metadata| metadata.shortcut);
    keymap::label(
        id,
        ui_commands::shown_shortcut(shortcut, shortcut_platform()),
    )
}

/// `appMenuShortcutLabel(id)`.
pub(super) fn app_shortcut(id: &str) -> Option<String> {
    let platform = shortcut_platform();
    let shortcut = ui_commands::app_menu_shortcut(id, platform).ok().flatten();
    keymap::label(
        id,
        ui_commands::shown_shortcut(shortcut.as_deref(), platform),
    )
}

/// The commands only this menu has, which can be given a key.
pub(super) fn context_command(id: &str) -> Option<MenuAction> {
    Some(match id {
        "copy-as-text" => MenuAction::CopyAsText,
        "copy-as-svg" => MenuAction::CopyAsCode("svg", "SVG"),
        "copy-as-jsx" => MenuAction::CopyAsCode("jsx", "JSX"),
        "copy-as-html" => MenuAction::CopyAsCode("html", "HTML"),
        "copy-node-id" => MenuAction::CopyNodeId,
        "copy-xpath" => MenuAction::CopyXPath,
        "paste-as-text" => MenuAction::PasteAsText,
        "paste-as-code" => MenuAction::PasteAsCode,
        _ => return None,
    })
}

/// `selectedMaskTarget`: the selected layer furthest back, or the first of layers with different
/// parents, is the one a mask toggle changes.
fn mask_target_is_mask(app: &App) -> bool {
    let graph = app.document.graph();
    let nodes = app.editor.selected_nodes(graph);
    let Some(first) = nodes.first() else {
        return false;
    };
    let siblings = nodes
        .iter()
        .all(|node| node.parent_id.value() == first.parent_id.value());
    let target = first
        .parent_id
        .value()
        .cloned()
        .flatten()
        .filter(|_| siblings)
        .and_then(|parent| graph.node(&parent)?.child_ids.value().cloned())
        .and_then(|children| {
            children
                .into_iter()
                .find_map(|child| nodes.iter().find(|node| node.id.value() == Some(&child)))
        })
        .unwrap_or(first);
    target.is_mask.value() == Some(&true)
}

/// The entries as the menu shows them: what is used most in the first row of sight, the rest one step away. The order
/// of the layers, the ways to copy and paste, and the less used changes each have a submenu; Delete stands last.
fn arranged(entries: Vec<MenuEntry>, note: MenuEntry) -> Vec<MenuEntry> {
    const ORDER: [&str; 4] = [
        "selection.bringForward",
        "selection.bringToFront",
        "selection.sendBackward",
        "selection.sendToBack",
    ];
    const MORE: [&str; 6] = [
        "selection.toggleMask",
        "selection.flatten",
        "selection.outlineText",
        "selection.outlineStroke",
        "selection.flipHorizontal",
        "selection.flipVertical",
    ];
    if entries
        .iter()
        .any(|entry| entry.action == Some(MenuAction::RemoveGuide))
    {
        return entries;
    }
    let is = |entry: &MenuEntry, ids: &[&str]| matches!(entry.action, Some(MenuAction::Command(id)) if ids.contains(&id));
    let copies = label("copyPasteAs");
    let (mut order, mut more, mut pastes, mut last) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut kept: Vec<MenuEntry> = Vec::new();
    let mut note = Some(note);
    for entry in entries {
        if is(&entry, &ORDER) {
            if order.is_empty() {
                // Its place in the menu; the submenu goes in below.
                kept.push(MenuEntry::submenu(
                    native("menuOrder").to_owned(),
                    Vec::new(),
                ));
            }
            order.push(entry);
        } else if is(&entry, &MORE) {
            more.push(entry);
        } else if matches!(
            entry.action,
            Some(MenuAction::PasteAsCode | MenuAction::PasteAsText)
        ) || is(&entry, &["paste-to-replace"])
        {
            pastes.push(entry);
        } else if is(&entry, &["selection.delete"]) {
            last.push(entry);
            kept.push(MenuEntry::submenu(copies.clone(), Vec::new()));
            kept.push(MenuEntry::separator());
            kept.extend(note.take());
        } else if entry.label == copies && !entry.sub.is_empty() {
            let mut sub = entry.sub;
            sub.push(MenuEntry::separator());
            sub.append(&mut pastes);
            pastes = sub;
        } else {
            kept.push(entry);
        }
    }
    for entry in &mut kept {
        if entry.sub.is_empty() && entry.action.is_none() && !entry.label.is_empty() {
            let copy = entry.label == copies;
            entry.sub = std::mem::take(if copy { &mut pastes } else { &mut order });
        }
    }
    if !more.is_empty() {
        kept.push(MenuEntry::separator());
        kept.push(MenuEntry::submenu(
            text_or("comments", "moreActions", "More actions"),
            more,
        ));
    }
    if !last.is_empty() {
        kept.push(MenuEntry::separator());
        kept.append(&mut last);
    }
    // What changes the layer is one group, from the note to the links.
    if let Some(from) = kept
        .iter()
        .position(|entry| entry.action == Some(MenuAction::Note))
    {
        let link = |entry: &MenuEntry| matches!(entry.action, Some(MenuAction::EditLink));
        let until = kept.iter().position(link).map_or(kept.len(), |at| at - 1);
        let last = kept
            .iter()
            .rposition(MenuEntry::is_separator)
            .unwrap_or(until);
        let mut at = 0;
        kept.retain(|entry| {
            at += 1;
            let inside = at - 1 > from + 1 && at - 1 < until.min(last);
            !(inside && entry.is_separator())
        });
    }
    // No line at the start, at the end or after another.
    let mut tidy: Vec<MenuEntry> = Vec::new();
    for entry in kept {
        if entry.is_separator() && tidy.last().is_none_or(MenuEntry::is_separator) {
            continue;
        }
        tidy.push(entry);
    }
    while tidy.last().is_some_and(MenuEntry::is_separator) {
        tidy.pop();
    }
    tidy
}

/// The icon of an entry of the canvas's menu.
fn glyph_of(entry: &MenuEntry) -> &'static str {
    if entry.is_separator() {
        return "";
    }
    if !entry.sub.is_empty() {
        let holds = |id: &str| {
            entry
                .sub
                .iter()
                .any(|sub| matches!(sub.action, Some(MenuAction::Command(own)) if own == id))
        };
        return if holds("copy-as-png") || holds("paste-to-replace") {
            "share"
        } else if holds("selection.bringForward") {
            "layers"
        } else if holds("selection.arrangeSpread") {
            "layout-grid"
        } else if entry
            .sub
            .iter()
            .all(|sub| matches!(sub.action, Some(MenuAction::MoveToPage(_))))
        {
            "file"
        } else if entry
            .sub
            .iter()
            .any(|sub| matches!(sub.action, Some(MenuAction::Native(_))))
        {
            // A menu of the bar: its word is all it has there, too.
            ""
        } else {
            "ellipsis"
        };
    }
    match &entry.action {
        Some(MenuAction::PasteHere | MenuAction::PasteAsText) => "clipboard",
        Some(MenuAction::PasteAsCode) => "code",
        Some(MenuAction::Note) => "message-circle",
        Some(MenuAction::MoveToPage(_)) => "file",
        Some(MenuAction::EditLink | MenuAction::CopyNodeId | MenuAction::CopyXPath) => "link",
        Some(MenuAction::OpenLink) => "external-link",
        Some(MenuAction::RemoveLink) => "unlink",
        Some(MenuAction::Vectorize) => "spline",
        Some(MenuAction::RemoveBackground) => "eraser",
        Some(MenuAction::ReplaceBackground) => "wand-sparkles",
        Some(MenuAction::GenerateImageFill) => "sparkles",
        Some(MenuAction::CopyAsText) => "type",
        Some(MenuAction::CopyAsCode(format, _)) => match *format {
            "svg" => "pen-tool",
            "jsx" => "braces",
            _ => "code",
        },
        Some(MenuAction::Entry(action)) => match action {
            EntryAction::Open => "folder-open",
            EntryAction::OpenWindow => "app-window",
            EntryAction::Duplicate => "copy",
            EntryAction::Pin => "pin",
            EntryAction::Unpin => "pin-off",
            EntryAction::Reveal => "folder-search",
            EntryAction::Trash => "trash-2",
            _ => "",
        },
        Some(MenuAction::Command(id)) => match *id {
            "copy" | "copy-properties" => "copy",
            "cut" => "square-dashed",
            "copy-as-png" => "image",
            "paste-to-replace" | "replace-in-instance" => "replace",
            "paste-properties" => "paintbrush",
            "selection.duplicate" => "copy-plus",
            "selection.delete" => "trash-2",
            "selection.group" => "group",
            "selection.ungroup" => "box-select",
            "selection.frameSelection" | "selection.convertToFrame" => "frame",
            "selection.wrapInAutoLayout" => "rows-3",
            "selection.toggleMask" => "blend",
            "selection.flatten" => "combine",
            "selection.outlineText" | "selection.outlineStroke" => "spline",
            "selection.createComponent" | "selection.createInstance" => "component",
            "selection.createComponentSet" => "diamond-plus",
            "selection.createSlot" => "square-dashed",
            "selection.pushInstanceOverrides" => "arrow-up-from-line",
            "selection.resetInstanceOverrides" => "rotate-ccw",
            "selection.goToMainComponent" => "locate-fixed",
            "selection.detachInstance" | "selection.detachIcon" => "unlink",
            "selection.toggleVisibility" => "eye",
            "selection.toggleLock" => "lock",
            "selection.flipHorizontal" => "flip-horizontal-2",
            "selection.flipVertical" => "flip-vertical-2",
            "selection.cropImage" => "crop",
            "selection.bringForward" | "selection.bringToFront" => "arrow-up",
            "selection.sendBackward" | "selection.sendToBack" => "arrow-down",
            _ => "",
        },
        _ => "",
    }
}

impl Shell {
    fn command_entry(&self, app: &App, id: &'static str) -> MenuEntry {
        let label = if id == "selection.toggleMask" && mask_target_is_mask(app) {
            text_or("commands", "removeMask", "Remove mask")
        } else {
            Labels.command(id)
        };
        MenuEntry::new(label, MenuAction::Command(id))
            .shortcut(metadata_shortcut(id))
            .disabled(!super::command_enabled(Some(app), id))
    }

    /// `buildCanvasContextMenu` without the entries the menu lists above it. Duplicate as
    /// variation is not in this app (ADR-007).
    fn canvas_groups(&self, app: &App) -> Vec<Vec<MenuEntry>> {
        let graph = app.document.graph();
        let selected = &app.editor.state.selected_ids;
        let single = match selected.as_slice() {
            [id] => graph.node(id).map_or("", node_kind),
            _ => "",
        };
        let commands = |ids: &[&'static str]| self.command_entries(app, ids);
        let when_enabled = |id: &'static str| -> Option<MenuEntry> {
            Some(self.command_entry(app, id)).filter(|entry| !entry.disabled)
        };

        let mut order = Vec::new();
        let pages = commands::other_pages(app);
        if !selected.is_empty() && !pages.is_empty() {
            let sub = pages
                .into_iter()
                .filter_map(|id| {
                    let name = graph.node(&id)?.name.value()?.spelled();
                    Some(MenuEntry::new(name, MenuAction::MoveToPage(id)))
                })
                .collect();
            order.push(MenuEntry::submenu(label("moveToPage"), sub));
        }
        order.extend(commands(&[
            "selection.bringForward",
            "selection.bringToFront",
            "selection.sendBackward",
            "selection.sendToBack",
        ]));

        let mut structure = commands(&["selection.group", "selection.frameSelection"]);
        if single == "GROUP" {
            structure.push(self.command_entry(app, "selection.ungroup"));
        }
        structure.extend(commands(&[
            "selection.wrapInAutoLayout",
            "selection.toggleMask",
            "selection.flatten",
            "selection.outlineText",
            "selection.outlineStroke",
        ]));

        let mut component = commands(&[if single == "COMPONENT" {
            "selection.createInstance"
        } else {
            "selection.createComponent"
        }]);
        component.extend(when_enabled("selection.convertToFrame"));
        component.extend(when_enabled("selection.createSlot"));
        component.extend(when_enabled("selection.createComponentSet"));
        if single == "INSTANCE" {
            component.extend(commands(&[
                "selection.pushInstanceOverrides",
                "selection.resetInstanceOverrides",
                "selection.goToMainComponent",
                "selection.detachInstance",
            ]));
        }
        component.extend(when_enabled("selection.detachIcon"));

        let mut flips = commands(&["selection.flipHorizontal", "selection.flipVertical"]);
        flips.extend(when_enabled("selection.cropImage"));

        let mut groups = vec![
            order,
            structure,
            component,
            commands(&["selection.toggleVisibility", "selection.toggleLock"]),
            flips,
        ];
        if commands::can_auto_arrange(app) {
            groups.push(vec![self.auto_arrange_entry(app)]);
        }
        groups
    }

    fn command_entries(&self, app: &App, ids: &[&'static str]) -> Vec<MenuEntry> {
        ids.iter().map(|id| self.command_entry(app, id)).collect()
    }

    /// `AUTO_ARRANGE_GROUPS` under their label.
    fn auto_arrange_entry(&self, app: &App) -> MenuEntry {
        let mut sub = self.command_entries(
            app,
            &[
                "selection.arrangeSpread",
                "selection.arrangeCompact",
                "selection.arrangePack",
            ],
        );
        sub.push(MenuEntry::separator());
        sub.extend(self.command_entries(
            app,
            &[
                "selection.arrangeFlowDown",
                "selection.arrangeFlowRight",
                "selection.arrangeTreeDown",
                "selection.arrangeTreeRight",
                "selection.arrangeRadial",
                "selection.arrangeNetwork",
            ],
        ));
        MenuEntry::submenu(label("autoArrange"), sub)
    }

    /// `AlignmentActionsMenu.vue`, under its button at `(x, y)`.
    pub(super) fn open_alignment_menu(&mut self, x: f32, y: f32, size: f32) {
        let Some(app) = self.app() else { return };
        let entries = {
            let app = app.borrow();
            let mut entries = self.command_entries(
                &app,
                &[
                    "selection.tidyUp",
                    "selection.distributeVertical",
                    "selection.distributeHorizontal",
                ],
            );
            entries.push(MenuEntry::separator());
            entries.extend(self.command_entries(
                &app,
                &["selection.packHorizontal", "selection.packVertical"],
            ));
            entries.push(MenuEntry::separator());
            let arranges = commands::can_auto_arrange(&app);
            entries.push(self.auto_arrange_entry(&app).disabled(!arranges));
            entries
        };
        let place = ListPlace::under((x, y, size), 224.0);
        self.open_menu_under(MenuKind::Dropdown, entries, place);
    }

    /// The canvas menu's entries for the selection, in the order `CanvasMenu.vue` shows them.
    pub fn canvas_menu_entries(&self) -> Vec<MenuEntry> {
        let Some(app) = self.app() else {
            return Vec::new();
        };
        let app = app.borrow();
        let app = &*app;
        if app.selected_guide.is_some() {
            return vec![MenuEntry::new(
                label("removeGuide"),
                MenuAction::RemoveGuide,
            )];
        }
        let selected = &app.editor.state.selected_ids;
        let none = selected.is_empty();
        let app_command = |key: &str, id: &'static str| {
            MenuEntry::new(label(key), MenuAction::Command(id)).shortcut(app_shortcut(id))
        };
        let mut entries = vec![
            app_command("copy", "copy").disabled(none),
            app_command("cut", "cut").disabled(none),
            MenuEntry::new(label("pasteHere"), MenuAction::PasteHere)
                .shortcut(app_shortcut("paste")),
            MenuEntry::new(
                label("pasteToReplace"),
                MenuAction::Command("paste-to-replace"),
            )
            .disabled(none),
            MenuEntry::new(label("pasteAsCode"), MenuAction::PasteAsCode)
                .shortcut(keymap::label("paste-as-code", None)),
            MenuEntry::new(label("pasteAsText"), MenuAction::PasteAsText)
                .shortcut(keymap::label("paste-as-text", None)),
        ];
        if commands::replaceable_instance_layers(app) > 0 {
            entries.push(app_command("replaceInInstance", "replace-in-instance"));
        }
        for id in ["selection.duplicate", "selection.delete"] {
            entries.push(
                MenuEntry::new(Labels.command(id), MenuAction::Command(id))
                    .shortcut(metadata_shortcut(id))
                    .disabled(none),
            );
        }
        for mut group in self.canvas_groups(app) {
            for entry in &mut group {
                let lower = entry.label.to_lowercase();
                entry.component = entry.sub.is_empty()
                    && (lower.contains("component") || lower.contains("instance"));
            }
            entries.push(MenuEntry::separator());
            entries.extend(group);
        }
        if none {
            return entries;
        }

        if let Some(link) = super::ui5::link_state(app) {
            let editor = |key: &str| text_or("editor", key, key);
            entries.push(MenuEntry::separator());
            let edit = if link.linked {
                "editTextLink"
            } else {
                "addTextLink"
            };
            entries.push(MenuEntry::new(editor(edit), MenuAction::EditLink));
            if link.linked {
                entries.push(
                    MenuEntry::new(editor("openTextLink"), MenuAction::OpenLink)
                        .disabled(!link.followable),
                );
                entries.push(MenuEntry::new(
                    editor("removeTextLink"),
                    MenuAction::RemoveLink,
                ));
            }
        }

        let image = self.image_actions(app);
        if image.vectorize {
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::new(
                label("convertToVector"),
                MenuAction::Vectorize,
            ));
        }
        let media = |key: &str| text_or("media", key, key);
        let mut ai = Vec::new();
        if image.edit_background {
            ai.push(MenuEntry::new(
                media("removeBackground"),
                MenuAction::RemoveBackground,
            ));
            ai.push(MenuEntry::new(
                media("replaceBackground"),
                MenuAction::ReplaceBackground,
            ));
        }
        if image.generate_fill {
            ai.push(MenuEntry::new(
                media("generateImageFill"),
                MenuAction::GenerateImageFill,
            ));
        }
        if !ai.is_empty() {
            entries.push(MenuEntry::separator());
            entries.push(MenuEntry::submenu(media("aiImage"), ai));
        }

        let keys = |id: &str, keys: &str| {
            let default = ui_commands::shown_shortcut(Some(keys), shortcut_platform());
            keymap::label(id, default)
        };
        entries.push(MenuEntry::separator());
        entries.push(MenuEntry::submenu(
            label("copyPasteAs"),
            vec![
                MenuEntry::new(label("copyAsText"), MenuAction::CopyAsText)
                    .shortcut(keymap::label("copy-as-text", None)),
                MenuEntry::new(label("copyAsSVG"), MenuAction::CopyAsCode("svg", "SVG"))
                    .shortcut(keymap::label("copy-as-svg", None)),
                MenuEntry::new(label("copyAsPNG"), MenuAction::Command("copy-as-png"))
                    .shortcut(keys("copy-as-png", "MOD+SHIFT+C")),
                MenuEntry::new(label("copyAsJSX"), MenuAction::CopyAsCode("jsx", "JSX"))
                    .shortcut(keymap::label("copy-as-jsx", None)),
                MenuEntry::new(label("copyAsHTML"), MenuAction::CopyAsCode("html", "HTML"))
                    .shortcut(keymap::label("copy-as-html", None)),
                MenuEntry::new(label("copyNodeId"), MenuAction::CopyNodeId)
                    .shortcut(keymap::label("copy-node-id", None)),
                MenuEntry::new(label("copyXPath"), MenuAction::CopyXPath)
                    .shortcut(keymap::label("copy-xpath", None)),
                MenuEntry::separator(),
                MenuEntry::new(
                    label("copyProperties"),
                    MenuAction::Command("copy-properties"),
                )
                .shortcut(keys("copy-properties", "MOD+ALT+C")),
                MenuEntry::new(
                    label("pasteProperties"),
                    MenuAction::Command("paste-properties"),
                )
                .shortcut(keys("paste-properties", "MOD+ALT+V")),
            ],
        ));
        entries
    }

    fn page_menu_entries(&self) -> Vec<MenuEntry> {
        let pages = self.app().map_or(0, |app| {
            app.borrow().document.graph().get_pages(false).len()
        });
        let pages_text = |key: &str, fallback: &str| text_or("pages", key, fallback);
        vec![
            MenuEntry::new(pages_text("rename", "Rename"), MenuAction::RenamePage),
            MenuEntry::new(pages_text("delete", "Delete"), MenuAction::DeletePage)
                .disabled(pages <= 1),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// The menu

fn rows(entries: &[MenuEntry]) -> ModelRc<ContextRowData> {
    let mut top = 0.0;
    // One entry with an icon gives all of them the room of one, so the words line up.
    let room = entries.iter().any(|entry| !glyph_of(entry).is_empty());
    let rows: Vec<ContextRowData> = entries
        .iter()
        .map(|entry| {
            let separator = entry.is_separator();
            let row = ContextRowData {
                separator,
                label: entry.label.as_str().into(),
                shortcut: super::keymap::in_words(&entry.shortcut).into(),
                icon: match &entry.action {
                    Some(MenuAction::RenamePage) => 1,
                    Some(MenuAction::DeletePage) => 2,
                    Some(MenuAction::Entry(action)) => match action {
                        EntryAction::Select => 3,
                        EntryAction::Deselect => 4,
                        EntryAction::SaveAs => 5,
                        EntryAction::RemoveRecent => 6,
                        EntryAction::DeleteDraft => 7,
                        _ => 0,
                    },
                    Some(MenuAction::Toolbar(action)) => match action {
                        ToolbarAction::Customize => 8,
                        ToolbarAction::MoveUp => 9,
                        ToolbarAction::MoveDown => 10,
                        ToolbarAction::Group => 11,
                        ToolbarAction::Ungroup => 12,
                    },
                    Some(MenuAction::Comment(action)) => match action {
                        CommentAction::GoTo(_) => 13,
                        CommentAction::Resolve(_, true) => 14,
                        CommentAction::Resolve(_, false) => 15,
                        CommentAction::CopyText(_) => 5,
                        CommentAction::Delete(_) => 7,
                        CommentAction::Hide => 16,
                        CommentAction::Sort(_) | CommentAction::Toggle(_) => 0,
                    },
                    _ => 0,
                },
                check: match entry.checked {
                    None => 0,
                    Some(false) => 1,
                    Some(true) => 2,
                },
                sub: !entry.sub.is_empty(),
                enabled: entry.selectable(),
                component: entry.component,
                danger: matches!(
                    entry.action,
                    Some(
                        MenuAction::Entry(EntryAction::DeleteDraft | EntryAction::Trash)
                            | MenuAction::DeletePage
                            | MenuAction::Comment(CommentAction::Delete(_))
                            | MenuAction::Command("selection.delete")
                    )
                ),
                glyph: match glyph_of(entry) {
                    "" => slint::Image::default(),
                    name => super::panels::icon(name),
                },
                room,
                top,
            };
            top += if separator {
                SEPARATOR_HEIGHT
            } else {
                ROW_HEIGHT
            };
            row
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn index(row: Option<usize>) -> i32 {
    row.and_then(|row| i32::try_from(row).ok()).unwrap_or(-1)
}

fn in_polygon((x, y): (f64, f64), area: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let mut previous = area.len() - 1;
    for current in 0..area.len() {
        let ((xi, yi), (xj, yj)) = (area[current], area[previous]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

/// The row the arrow keys, Home and End reach from `from`; disabled rows are passed over.
fn next_row(entries: &[MenuEntry], from: Option<usize>, key: &str) -> Option<usize> {
    let choices: Vec<usize> = (0..entries.len())
        .filter(|row| entries[*row].selectable())
        .collect();
    let at = from.and_then(|row| choices.iter().position(|choice| *choice == row));
    let to = match (key, at) {
        ("ArrowDown", Some(at)) => (at + 1).min(choices.len() - 1),
        ("ArrowUp", Some(at)) => at.saturating_sub(1),
        ("Home" | "PageUp", _) | ("ArrowDown", None) => 0,
        ("End" | "PageDown", _) | ("ArrowUp", None) => choices.len().checked_sub(1)?,
        _ => return from,
    };
    choices.get(to).copied()
}

/// Reka's typeahead: the next row whose label starts with what was typed; the same letter again
/// goes to the next row with it.
fn typed_row(entries: &[MenuEntry], from: Option<usize>, typed: &str) -> Option<usize> {
    let mut letters = typed.chars();
    let first = letters.next()?;
    let repeated = letters.clone().next().is_some() && letters.all(|letter| letter == first);
    let wanted = if repeated {
        first.to_string()
    } else {
        typed.to_owned()
    };
    let start = from.unwrap_or(0);
    let skip = usize::from(wanted.chars().count() == 1 && from.is_some());
    (skip..entries.len())
        .map(|step| (start + step) % entries.len())
        .find(|row| {
            entries[*row].selectable() && entries[*row].label.to_lowercase().starts_with(&wanted)
        })
}

impl Shell {
    /// The entries of the open menu, with those of its submenus.
    pub fn context_menu_entries(&self) -> Vec<MenuEntry> {
        self.context_menu.borrow().entries.clone()
    }

    pub fn context_menu_open(&self) -> bool {
        self.context_menu.borrow().kind.is_some()
    }

    /// Opens the canvas menu at a point of the front pane's canvas, for what is selected now.
    pub(super) fn open_canvas_context_menu(&mut self, x: f64, y: f64) {
        let Some(window) = self.window() else { return };
        let cursor = self.app().map(|app| {
            let (x, y) = app.borrow().viewport.screen_to_canvas(x, y);
            Vector { x, y }
        });
        let pane = self.active_canvas();
        let at_x = pane.x + x + f64::from(window.get_canvas_x());
        let at_y = pane.y + y + f64::from(window.get_canvas_y());
        self.open_context_menu(MenuKind::Canvas, at_x, at_y, cursor);
    }

    /// `onLayerRightClick`: the row is selected unless it already is, then the canvas menu opens.
    /// Beside the rows (no `id`) the menu opens for what is selected.
    pub(super) fn open_layer_context_menu(&mut self, id: &str, x: f64, y: f64) {
        let Some(app) = self.app() else { return };
        app.borrow_mut().selected_guide = None;
        let target = JsString::from(id);
        if !id.is_empty() && !app.borrow().editor.state.selected_ids.contains(&target) {
            self.layer_click(id, false, false);
        }
        let cursor = app.borrow().canvas_cursor.map(|(x, y)| Vector { x, y });
        self.open_context_menu(MenuKind::Canvas, x, y, cursor);
    }

    pub(super) fn open_page_context_menu(&mut self, id: &str, x: f64, y: f64) {
        self.open_context_menu(MenuKind::Page(id.to_owned()), x, y, None);
    }

    /// The menu of an entry on Home, at the pointer.
    pub(super) fn open_home_entry_menu(&mut self, id: &str, x: f64, y: f64) {
        self.open_context_menu(MenuKind::Entry(id.to_owned()), x, y, None);
    }

    /// The menu of an entry's button, under it and flush with its right edge
    /// (`align="end" :side-offset="4"`).
    pub(super) fn open_home_entry_menu_below(&mut self, id: &str, right: f64, bottom: f64) {
        self.open_home_entry_menu(id, right - ENTRY_MENU_WIDTH - 2.0, bottom + 4.0);
    }

    pub(super) fn open_toolbar_context_menu(&mut self, x: f64, y: f64) {
        self.open_context_menu(MenuKind::Toolbar, x, y, None);
    }

    pub(super) fn open_toolbar_row_menu(&mut self, id: &str, right: f64, bottom: f64) {
        self.open_context_menu(
            MenuKind::ToolbarRow(id.to_owned()),
            right - ENTRY_MENU_WIDTH - 2.0,
            bottom + 4.0,
            None,
        );
    }

    fn open_context_menu(&mut self, kind: MenuKind, x: f64, y: f64, cursor: Option<Vector>) {
        let (entries, min_width) = match &kind {
            MenuKind::Page(_) => (self.page_menu_entries(), 144.0),
            MenuKind::Entry(id) => (self.home_menu_entries(id), ENTRY_MENU_WIDTH as f32),
            MenuKind::Toolbar => (self.toolbar_menu_entries(), 192.0),
            MenuKind::ToolbarRow(id) => (self.toolbar_row_entries(id), ENTRY_MENU_WIDTH as f32),
            MenuKind::Canvas => {
                let note = MenuEntry::new(native("noteForAgent").to_owned(), MenuAction::Note)
                    .shortcut(keymap::label("tool-COMMENT", Some("C".to_owned())));
                (arranged(self.canvas_menu_entries(), note), 236.0)
            }
            // `open_list_menu` brings its own entries.
            MenuKind::List | MenuKind::Dropdown => return,
        };
        let label = if kind == MenuKind::Canvas {
            label("viewContextMenu")
        } else {
            String::new()
        };
        let place = ListPlace::pointer(x as f32, y as f32, min_width);
        let state = ContextMenuState {
            kind: Some(kind),
            entries,
            cursor,
            ..ContextMenuState::default()
        };
        self.open_context_rows(state, &label, place);
    }

    /// Opens the entries of a panel's button under it.
    pub(super) fn open_dropdown(&mut self, entries: Vec<MenuEntry>, place: ListPlace) {
        self.open_menu_under(MenuKind::Dropdown, entries, place);
    }

    /// Opens a menu of entries another part of the window built.
    pub(super) fn open_list_menu(&mut self, entries: Vec<MenuEntry>, place: ListPlace) {
        self.open_menu_under(MenuKind::List, entries, place);
    }

    fn open_menu_under(&mut self, kind: MenuKind, entries: Vec<MenuEntry>, place: ListPlace) {
        let state = ContextMenuState {
            kind: Some(kind),
            entries,
            button: place.button.map(|size| {
                (
                    f64::from(place.x - size),
                    f64::from(place.y - DROPDOWN_GAP - size),
                    f64::from(size),
                )
            }),
            ..ContextMenuState::default()
        };
        self.open_context_rows(state, "", place);
    }

    fn open_context_rows(&mut self, state: ContextMenuState, label: &str, place: ListPlace) {
        let Some(window) = self.window() else { return };
        if state.entries.is_empty() {
            return;
        }
        let ui = window.global::<ContextMenuUi>();
        ui.set_rows(rows(&state.entries));
        ui.set_label(label.into());
        ui.set_min_width(place.min_width);
        ui.set_at_x(place.x);
        ui.set_at_y(place.y);
        ui.set_align_end(place.button.is_some());
        ui.set_held(false);
        *self.context_menu.borrow_mut() = ContextMenuState {
            pointer_x: f64::from(place.x),
            ..state
        };
        self.show_context_menu(false);
        ui.set_open(true);
        window.invoke_focus_canvas();
    }

    pub(super) fn close_context_menu(&mut self) {
        if !self.context_menu_open() {
            return;
        }
        *self.context_menu.borrow_mut() = ContextMenuState::default();
        if let Some(window) = self.window() {
            window.global::<ContextMenuUi>().set_open(false);
        }
        self.focus_canvas();
    }

    /// Writes the highlight and the open submenu to the window.
    fn show_context_menu(&self, by_key: bool) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<ContextMenuUi>();
        let state = self.context_menu.borrow();
        ui.set_by_key(by_key);
        if let Some(entry) = state.sub_row.and_then(|row| state.entries.get(row))
            && ui.get_sub_row() != index(state.sub_row)
        {
            ui.set_sub_rows(rows(&entry.sub));
            ui.set_sub_label(entry.label.as_str().into());
        }
        ui.set_sub_row(index(state.sub_row));
        ui.set_highlighted(index(state.highlighted));
        ui.set_sub_highlighted(index(state.sub_highlighted));
    }

    /// Opens the submenu of `row`, with its first entry highlighted for the keys.
    fn open_context_submenu(&self, row: usize, by_key: bool) {
        {
            let mut state = self.context_menu.borrow_mut();
            let Some(entry) = state.entries.get(row).filter(|entry| !entry.sub.is_empty()) else {
                return;
            };
            let first = next_row(&entry.sub, None, "Home");
            state.open_timer.stop();
            state.highlighted = Some(row);
            state.sub_row = Some(row);
            state.in_sub = by_key;
            state.sub_highlighted = first.filter(|_| by_key);
        }
        self.show_context_menu(by_key);
    }

    /// The pointer moved over a row.
    fn context_menu_moved(&self, level: i32, row: usize, at: (f64, f64)) {
        {
            let mut state = self.context_menu.borrow_mut();
            let state = &mut *state;
            if (at.0 - state.pointer_x).abs() > f64::EPSILON {
                state.to_right = at.0 > state.pointer_x;
                state.pointer_x = at.0;
            }
            if level == 1 {
                let Some(entry) = state
                    .sub_row
                    .and_then(|open| state.entries.get(open)?.sub.get(row))
                else {
                    return;
                };
                let next = entry.selectable().then_some(row);
                state.grace = None;
                state.on_trigger = None;
                if state.in_sub
                    && state.sub_highlighted == next
                    && state.highlighted == state.sub_row
                {
                    return;
                }
                state.in_sub = true;
                state.highlighted = state.sub_row;
                state.sub_highlighted = next;
            } else {
                if state.sub_row == Some(row) {
                    state.on_trigger = Some(at);
                    state.grace = None;
                    if state.highlighted == Some(row) && !state.in_sub {
                        return;
                    }
                    state.highlighted = Some(row);
                    state.in_sub = false;
                    state.sub_highlighted = None;
                } else {
                    if state.sub_row.is_some()
                        && let Some((x, y)) = state.on_trigger.take()
                    {
                        let Some(window) = self.window() else { return };
                        let ui = window.global::<ContextMenuUi>();
                        let [left, top, width, height] = [
                            ui.get_sub_x(),
                            ui.get_sub_y(),
                            ui.get_sub_width(),
                            ui.get_sub_height(),
                        ]
                        .map(f64::from);
                        let to_right = left >= x;
                        let (near, far) = if to_right {
                            (left, left + width)
                        } else {
                            (left + width, left)
                        };
                        let bleed = if to_right { -5.0 } else { 5.0 };
                        state.grace = Some(Grace {
                            to_right,
                            area: [
                                (x + bleed, y),
                                (near, top),
                                (far, top),
                                (far, top + height),
                                (near, top + height),
                            ],
                        });
                        let shell = self.self_ref.clone();
                        state
                            .grace_timer
                            .start(TimerMode::SingleShot, GRACE, move || {
                                if let Some(shell) = shell.upgrade()
                                    && let Ok(shell) = shell.try_borrow()
                                {
                                    shell.context_menu.borrow_mut().grace = None;
                                }
                            });
                    }
                    if state
                        .grace
                        .as_ref()
                        .is_some_and(|g| g.to_right == state.to_right && in_polygon(at, &g.area))
                    {
                        return;
                    }
                    let Some(entry) = state.entries.get(row) else {
                        return;
                    };
                    if !entry.selectable() {
                        state.open_timer.stop();
                        if state.highlighted.is_none() {
                            return;
                        }
                        state.highlighted = None;
                    } else {
                        if state.highlighted == Some(row) && state.sub_row.is_none() {
                            return;
                        }
                        let opens = !entry.sub.is_empty();
                        state.highlighted = Some(row);
                        state.sub_row = None;
                        state.sub_highlighted = None;
                        state.in_sub = false;
                        state.open_timer.stop();
                        if opens {
                            let shell = self.self_ref.clone();
                            state.open_timer.start(
                                TimerMode::SingleShot,
                                SUB_OPEN_DELAY,
                                move || {
                                    if let Some(shell) = shell.upgrade()
                                        && let Ok(shell) = shell.try_borrow()
                                    {
                                        shell.open_context_submenu(row, false);
                                    }
                                },
                            );
                        }
                    }
                }
            }
        }
        self.show_context_menu(false);
    }

    /// The pointer left a row: its highlight goes, unless its submenu is open or another row has
    /// taken it.
    fn context_menu_left(&self, level: i32, row: usize) {
        {
            let mut state = self.context_menu.borrow_mut();
            if level == 1 {
                if state.sub_highlighted != Some(row) {
                    return;
                }
                state.sub_highlighted = None;
            } else {
                if state.highlighted != Some(row) || state.sub_row == Some(row) {
                    return;
                }
                state.open_timer.stop();
                state.highlighted = None;
            }
        }
        self.show_context_menu(false);
    }

    /// Runs the entry of a row, or opens its submenu.
    fn context_menu_pick(&mut self, level: i32, row: usize, by_key: bool) {
        let entry = {
            let state = self.context_menu.borrow();
            if level == 1 {
                state
                    .sub_row
                    .and_then(|open| state.entries.get(open)?.sub.get(row))
                    .cloned()
            } else {
                state.entries.get(row).cloned()
            }
        };
        let Some(entry) = entry.filter(MenuEntry::selectable) else {
            return;
        };
        let Some(action) = entry.action else {
            self.open_context_submenu(row, by_key);
            return;
        };
        let (kind, cursor) = {
            let state = self.context_menu.borrow();
            (state.kind.clone(), state.cursor)
        };
        self.close_context_menu();
        self.run_context_action(&action, kind.as_ref(), cursor);
    }

    /// A key while the menu is open. The menu takes every key, as Reka's focus trap does.
    pub(super) fn context_menu_key(&mut self, event: &KeyEvent) -> bool {
        let (in_sub, sub_row, highlighted, sub_highlighted) = {
            let state = self.context_menu.borrow();
            (
                state.in_sub,
                state.sub_row,
                state.highlighted,
                state.sub_highlighted,
            )
        };
        let (level, at) = if in_sub {
            (1, sub_highlighted)
        } else {
            (0, highlighted)
        };
        match event.key.as_str() {
            "Escape" => self.close_context_menu(),
            "Enter" | " " => {
                if let Some(row) = at {
                    self.context_menu_pick(level, row, true);
                }
            }
            "ArrowRight" if !in_sub => {
                if let Some(row) = highlighted {
                    self.open_context_submenu(row, true);
                }
            }
            "ArrowLeft" if in_sub => {
                {
                    let mut state = self.context_menu.borrow_mut();
                    state.highlighted = sub_row;
                    state.sub_row = None;
                    state.sub_highlighted = None;
                    state.in_sub = false;
                }
                self.show_context_menu(true);
            }
            key @ ("ArrowDown" | "ArrowUp" | "Home" | "End" | "PageUp" | "PageDown") => {
                self.context_menu_step(|entries, from, _| next_row(entries, from, key));
            }
            key if key.chars().count() == 1
                && !event.ctrl_key
                && !event.meta_key
                && !event.alt_key =>
            {
                {
                    let mut state = self.context_menu.borrow_mut();
                    state.typed.push_str(&key.to_lowercase());
                    let shell = self.self_ref.clone();
                    state
                        .typed_timer
                        .start(TimerMode::SingleShot, TYPEAHEAD_RESET, move || {
                            if let Some(shell) = shell.upgrade()
                                && let Ok(shell) = shell.try_borrow()
                            {
                                shell.context_menu.borrow_mut().typed.clear();
                            }
                        });
                }
                self.context_menu_step(typed_row);
            }
            _ => {}
        }
        true
    }

    /// Moves the highlight of the menu that has the keys; leaving a submenu's row closes it.
    fn context_menu_step(&self, to: impl Fn(&[MenuEntry], Option<usize>, &str) -> Option<usize>) {
        {
            let mut state = self.context_menu.borrow_mut();
            let state = &mut *state;
            if state.in_sub {
                let Some(entry) = state.sub_row.and_then(|row| state.entries.get(row)) else {
                    return;
                };
                if let Some(row) = to(&entry.sub, state.sub_highlighted, &state.typed) {
                    state.sub_highlighted = Some(row);
                }
            } else if let Some(row) = to(&state.entries, state.highlighted, &state.typed) {
                state.open_timer.stop();
                state.highlighted = Some(row);
                if state.sub_row != Some(row) {
                    state.sub_row = None;
                }
            }
        }
        self.show_context_menu(true);
    }

    /// The pointer outside the menu: a press closes it and, but for the page menu, still acts on
    /// what is under it, as Reka's non-modal menu lets it.
    fn context_menu_outside(&mut self, kind: i32, x: f64, y: f64, button: i32) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<ContextMenuUi>();
        if kind == 0 {
            let modal = {
                let state = self.context_menu.borrow();
                state.kind.as_ref().is_some_and(MenuKind::modal)
                    || state.button.is_some_and(|(left, top, size)| {
                        (left..left + size).contains(&x) && (top..top + size).contains(&y)
                    })
            };
            self.close_context_menu();
            if !modal {
                ui.set_held(true);
                self.context_menu.borrow_mut().press = Some(OutsidePress {
                    x,
                    y,
                    button,
                    dragging: false,
                });
            }
            return;
        }
        let Some((from, held, dragging)) = self
            .context_menu
            .borrow()
            .press
            .as_ref()
            .map(|press| ((press.x, press.y), press.button, press.dragging))
        else {
            return;
        };
        let canvas_x = f64::from(window.get_canvas_x());
        let canvas_y = f64::from(window.get_canvas_y());
        let on_canvas = |x: f64, y: f64| (x - canvas_x, y - canvas_y);
        if kind == 1 {
            let (left, top) = on_canvas(from.0, from.1);
            let over_canvas = (0.0..f64::from(window.get_canvas_width())).contains(&left)
                && (0.0..f64::from(window.get_canvas_height())).contains(&top);
            if !dragging && held != 2 && over_canvas && (x - from.0).hypot(y - from.1) > DRAG_START
            {
                if let Some(press) = &mut self.context_menu.borrow_mut().press {
                    press.dragging = true;
                }
                self.canvas_area_pointer(
                    PointerKind::Down,
                    left,
                    top,
                    held as u8,
                    Modifiers::default(),
                );
            }
            if self
                .context_menu
                .borrow()
                .press
                .as_ref()
                .is_some_and(|press| press.dragging)
            {
                let (x, y) = on_canvas(x, y);
                self.canvas_area_pointer(PointerKind::Move, x, y, 0, Modifiers::default());
            }
            return;
        }
        ui.set_held(false);
        self.context_menu.borrow_mut().press = None;
        if dragging {
            let (x, y) = on_canvas(x, y);
            self.canvas_area_pointer(PointerKind::Up, x, y, held as u8, Modifiers::default());
            return;
        }
        // Once this event is done, the press goes to what the menu covered.
        let window = window.as_weak();
        Timer::single_shot(Duration::ZERO, move || {
            let Some(window) = window.upgrade() else {
                return;
            };
            let position = slint::LogicalPosition::new(from.0 as f32, from.1 as f32);
            let button = match held {
                2 => PointerEventButton::Right,
                1 => PointerEventButton::Middle,
                _ => PointerEventButton::Left,
            };
            let window = window.window();
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
        });
    }
}

// ---------------------------------------------------------------------------------------------
// Actions

/// `escapeXPathName`.
fn xpath_string(name: &str) -> String {
    if !name.contains('\'') {
        return format!("'{name}'");
    }
    if !name.contains('"') {
        return format!("\"{name}\"");
    }
    let parts: Vec<String> = name.split('\'').map(|part| format!("'{part}'")).collect();
    format!("concat({})", parts.join(", \"'\", "))
}

/// `buildSegment` (`packages/core/src/xpath.ts:311`).
fn xpath_segment(graph: &Graph, node: &SceneNode, parent: Option<&SceneNode>) -> String {
    let tag = node_kind(node);
    let name = node.name.value();
    let by_name = format!(
        "{tag}[@name={}]",
        xpath_string(&name.map(JsString::spelled).unwrap_or_default())
    );
    let Some(children) = parent.and_then(|parent| parent.child_ids.value()) else {
        return by_name;
    };
    let siblings: Vec<&SceneNode> = children
        .iter()
        .filter_map(|id| graph.node(id))
        .filter(|sibling| node_kind(sibling) == tag)
        .collect();
    if siblings.iter().filter(|s| s.name.value() == name).count() <= 1 {
        return by_name;
    }
    let position = siblings
        .iter()
        .position(|sibling| sibling.id.value() == node.id.value())
        .map_or(0, |index| index + 1);
    format!("{tag}[{position}]")
}

/// `nodeToXPath(graph, nodeId)` (`packages/core/src/xpath.ts:291`).
fn node_to_xpath(graph: &Graph, id: &JsString) -> Option<String> {
    let mut current = graph.node(id)?;
    let mut segments = Vec::new();
    while node_kind(current) != "CANVAS" {
        let parent = current
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|parent| graph.node(parent));
        segments.push(xpath_segment(graph, current, parent));
        match parent {
            Some(parent) if node_kind(parent) != "CANVAS" => current = parent,
            _ => break,
        }
    }
    segments.reverse();
    (!segments.is_empty()).then(|| format!("//{}", segments.join("/")))
}

impl Shell {
    /// Runs a command only this menu has, from its key.
    pub(super) fn run_context_command(&mut self, id: &str) -> Option<bool> {
        let action = context_command(id)?;
        let copies = !matches!(action, MenuAction::PasteAsText | MenuAction::PasteAsCode);
        let able = self
            .app()
            .is_some_and(|app| !copies || !app.borrow().editor.state.selected_ids.is_empty());
        if able {
            self.run_context_action(&action, None, None);
        }
        Some(able)
    }

    fn run_context_action(
        &mut self,
        action: &MenuAction,
        kind: Option<&MenuKind>,
        cursor: Option<Vector>,
    ) {
        match action {
            MenuAction::RemoveGuide => self.remove_selected_guide(),
            MenuAction::Comment(action) => self.run_comment_action(action),
            MenuAction::Props(action) => self.run_props_action(action),
            MenuAction::Command(id) => {
                self.dispatch(id);
            }
            MenuAction::Native(index) => self.menu_activated(*index),
            MenuAction::Recent(index) => commands::open_recent_index(self, *index),
            MenuAction::PasteHere => {
                self.run_clipboard(app_clipboard::ClipboardCommand::Paste, cursor);
            }
            MenuAction::PasteAsCode => {
                self.run_clipboard_action(ClipboardAction::PasteAsCode(cursor));
            }
            MenuAction::PasteAsText => {
                self.run_clipboard_action(ClipboardAction::PasteAsText(cursor));
            }
            MenuAction::MoveToPage(page) => {
                if let Err(error) = commands::move_selection_to_page(self, page) {
                    self.toast(&error, ToastTone::Error);
                }
            }
            MenuAction::EditLink => {
                self.open_link_editor();
            }
            MenuAction::OpenLink => self.follow_selected_link(),
            MenuAction::RemoveLink => self.remove_selected_links(),
            MenuAction::Vectorize | MenuAction::RemoveBackground => {
                let Some(id) = self.single_selected_id() else {
                    return;
                };
                if *action == MenuAction::Vectorize {
                    self.run_vectorize_node(&id);
                } else {
                    self.run_remove_background(&id);
                }
            }
            MenuAction::ReplaceBackground => self.open_image_ai_prompt("replace-background", None),
            MenuAction::GenerateImageFill => self.open_image_ai_prompt("generate-fill", None),
            MenuAction::CopyAsText => {
                let text = self.selected_texts(|graph, id| {
                    let name = graph.node(id)?.name.value()?.spelled();
                    Some(if name.is_empty() { id.spelled() } else { name })
                });
                self.copy_menu_text(Some(text.join("\n")), "text".to_owned());
            }
            MenuAction::Note => {
                let cursor = cursor.map(|at| (at.x, at.y));
                let at = self.with_app(|app| {
                    let canvas = app.active_canvas();
                    note_place(app, cursor).or(cursor).unwrap_or_else(|| {
                        app.viewport
                            .screen_to_canvas(canvas.width / 2.0, canvas.height / 2.0)
                    })
                });
                if let Some(at) = at {
                    self.start_note(at);
                }
            }
            MenuAction::CopyAsCode(format, label) => self.copy_as_code(format, label),
            MenuAction::CopyNodeId => {
                let ids = self.selected_texts(|_, id| Some(id.spelled()));
                self.copy_menu_list(&ids, ", ", "nodeID", "nodeIDs");
            }
            MenuAction::CopyXPath => {
                let paths = self.selected_texts(node_to_xpath);
                self.copy_menu_list(&paths, "\n", "xPath", "xPaths");
            }
            MenuAction::Toolbar(action) => {
                let entry = match &kind {
                    Some(MenuKind::ToolbarRow(id)) => id.as_str(),
                    _ => "",
                };
                self.run_toolbar_action(entry, *action);
            }
            MenuAction::Entry(action) => {
                if let Some(MenuKind::Entry(id)) = kind {
                    self.run_entry_action(id, *action);
                }
            }
            MenuAction::RenamePage | MenuAction::DeletePage => {
                let Some(MenuKind::Page(page)) = kind else {
                    return;
                };
                if *action == MenuAction::RenamePage {
                    self.page_rename_start(page);
                } else {
                    self.delete_page(page);
                }
            }
        }
    }

    fn selected_texts(&self, read: impl Fn(&Graph, &JsString) -> Option<String>) -> Vec<String> {
        let Some(app) = self.app() else {
            return Vec::new();
        };
        let app = app.borrow();
        let graph = app.document.graph();
        app.editor
            .state
            .selected_ids
            .iter()
            .filter_map(|id| read(graph, id))
            .collect()
    }

    fn copy_menu_list(&mut self, items: &[String], between: &str, one: &str, many: &str) {
        if items.is_empty() {
            return;
        }
        let key = if items.len() > 1 { many } else { one };
        self.copy_menu_text(
            Some(items.join(between)),
            text_or("notifications", key, key),
        );
    }

    fn copy_menu_text(&mut self, text: Option<String>, label: String) {
        self.run_clipboard_action(ClipboardAction::CopyText(text, label));
    }

    /// Copy as SVG, JSX or HTML: the markup the export writes for the selection.
    fn copy_as_code(&mut self, format: &'static str, label: &str) {
        let Some(app) = self.app() else { return };
        let made = {
            let mut app = app.borrow_mut();
            let App {
                document,
                render,
                editor,
                ..
            } = &mut *app;
            let page = editor.state.current_page_id.clone();
            let target = ExportTarget::Selection {
                ids: editor.state.selected_ids.clone(),
            };
            let options = ExportRequestOptions {
                html: HtmlExportSettings {
                    html: "fragment".to_owned(),
                    style: "inline".to_owned(),
                    assets: "inline".to_owned(),
                    layer_names: true,
                    layer_ids: false,
                },
                ..ExportRequestOptions::default()
            };
            render
                .prepare(document.graph(), &page)
                .and_then(|()| {
                    let _measurer = render.font_host().map(|host| host.install());
                    let graph = document.graph_mut();
                    if format == "svg" {
                        copy_svg(graph, &page, &target)
                    } else {
                        export_target(graph, &page, &target, format, &options, None)
                    }
                })
                .and_then(|output| {
                    String::from_utf8(output.main_bytes).map_err(|error| error.to_string())
                })
        };
        match made {
            Ok(markup) => self.copy_menu_text(Some(markup), label.to_owned()),
            Err(error) if error == "Nothing to export." => {
                self.copy_menu_text(None, label.to_owned());
            }
            Err(error) => {
                let message = text_or("code", "copyFailed", "Could not copy: {error}");
                self.toast(&message.replace("{error}", &error), ToastTone::Error);
            }
        }
    }

    fn remove_selected_guide(&mut self) {
        let Some(app) = self.app() else { return };
        let removed = {
            let mut app = app.borrow_mut();
            let App {
                document,
                editor,
                selected_guide,
                dirty,
                ..
            } = &mut *app;
            let Some(guide) = selected_guide.take() else {
                return;
            };
            *dirty = true;
            editor.remove_guide(document.graph_mut(), &guide.owner_id, &guide.guide_id)
        };
        if let Err(error) = removed {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    /// `selectAtContextPoint(event)`: a right click selects the guide or the layer under it, and
    /// leaves the selection alone when that layer is in it or its text is being edited.
    pub(super) fn select_at_context_point(&self, x: f64, y: f64) {
        let Some(app) = self.app() else { return };
        let mut app = app.borrow_mut();
        let app = &mut *app;
        app.dirty = true;
        app.selected_guide = guide_at(app, x, y);
        if app.selected_guide.is_some() {
            return;
        }
        let (at_x, at_y) = app.viewport.screen_to_canvas(x, y);
        // The title of a layer stands for it, of a locked one too.
        if let Some(title) = app.title_under(at_x, at_y) {
            if !app.editor.state.selected_ids.contains(&title) {
                app.editor.set_selected_ids(vec![title]);
            }
            return;
        }
        let in_edited_text = app
            .input
            .text
            .as_ref()
            .and_then(|text| app.document.graph().node(&text.node_id))
            .is_some_and(|node| {
                let bounds = app.document.graph().axis_aligned_world_bounds(node);
                (bounds.x..=bounds.x + bounds.width).contains(&at_x)
                    && (bounds.y..=bounds.y + bounds.height).contains(&at_y)
            });
        if in_edited_text {
            return;
        }
        let scope = app
            .editor
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| app.editor.state.current_page_id.clone());
        let selected = app.editor.state.selected_ids.clone();
        let pad = HIT_PAD / app.viewport.zoom;
        let graph = app.document.graph_mut();
        let hit = graph
            .hit_test_selectable(at_x, at_y, &scope, &selected, pad, true)
            .ok()
            .flatten()
            .or_else(|| {
                graph
                    .hit_test_open_container(at_x, at_y, &scope)
                    .ok()
                    .flatten()
            });
        match hit {
            Some(hit) if selected.contains(&hit) => {}
            Some(hit) => app.editor.set_selected_ids(vec![hit]),
            None => app.editor.clear_selection(),
        }
    }
}

/// `hitTestGuides(graph, pageId, viewport, sx, sy)`: the guide closest to a point of the canvas
/// region, within reach.
fn guide_at(
    app: &App,
    x: f64,
    y: f64,
) -> Option<pairdraw_renderer::overlays::state::GuideSelection> {
    let graph = app.document.graph();
    let page = &app.editor.state.current_page_id;
    let view = &app.viewport;
    let mut closest: Option<(f64, pairdraw_renderer::overlays::state::GuideSelection)> = None;
    for owner_id in GuideOwners::scan(graph).ok()?.on_page(graph, page) {
        let Some(owner) = graph.node(&owner_id) else {
            continue;
        };
        for guide in owner.guides.value().into_iter().flatten() {
            let position = guide.position;
            let across = guide.axis == CanvasGuideAxis::X;
            let (from, to) = if node_kind(owner) == "CANVAS" {
                if across {
                    let x = position * view.zoom + view.pan_x;
                    ((x, 0.0), (x, view.height))
                } else {
                    let y = position * view.zoom + view.pan_y;
                    ((0.0, y), (view.width, y))
                }
            } else {
                let world = graph.world_matrix_of(owner);
                let size = |value: Option<&f64>| value.copied().unwrap_or(0.0);
                let ends = if across {
                    [(position, 0.0), (position, size(owner.height.value()))]
                } else {
                    [(0.0, position), (size(owner.width.value()), position)]
                };
                let [from, to] = ends.map(|(x, y)| {
                    let (x, y) = scene_graph::matrix::map_point(&world, x, y);
                    view.canvas_to_screen(x, y)
                });
                (from, to)
            };
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let length = dx * dx + dy * dy;
            let along = if length == 0.0 {
                0.0
            } else {
                (((x - from.0) * dx + (y - from.1) * dy) / length).clamp(0.0, 1.0)
            };
            let distance = (x - from.0 - along * dx).hypot(y - from.1 - along * dy);
            if distance <= GUIDE_HIT && closest.as_ref().is_none_or(|(best, _)| distance < *best) {
                closest = Some((
                    distance,
                    pairdraw_renderer::overlays::state::GuideSelection {
                        owner_id: owner_id.clone(),
                        guide_id: guide.id.clone(),
                    },
                ));
            }
        }
    }
    closest.map(|(_, guide)| guide)
}

// ---------------------------------------------------------------------------------------------
// Wiring

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let ui = window.global::<ContextMenuUi>();
    let row = |row: i32| usize::try_from(row).unwrap_or(usize::MAX);
    {
        let with = with.clone();
        ui.on_moved(move |level, index, x, y| {
            with(&|s| s.context_menu_moved(level, row(index), (f64::from(x), f64::from(y))));
        });
    }
    {
        let with = with.clone();
        ui.on_left(move |level, index| with(&|s| s.context_menu_left(level, row(index))));
    }
    {
        let with = with.clone();
        ui.on_pick(move |level, index| with(&|s| s.context_menu_pick(level, row(index), false)));
    }
    ui.on_outside(move |kind, x, y, button| {
        with(&|s| s.context_menu_outside(kind, f64::from(x), f64::from(y), button));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str) -> MenuEntry {
        MenuEntry::new(label.to_owned(), MenuAction::PasteHere)
    }

    #[test]
    fn keys_pass_over_separators_and_disabled_rows() {
        let entries = [
            entry("Copy").disabled(true),
            entry("Paste here"),
            MenuEntry::separator(),
            entry("Group"),
        ];
        assert_eq!(next_row(&entries, None, "ArrowDown"), Some(1));
        assert_eq!(next_row(&entries, Some(1), "ArrowDown"), Some(3));
        assert_eq!(next_row(&entries, Some(3), "ArrowDown"), Some(3));
        assert_eq!(next_row(&entries, None, "ArrowUp"), Some(3));
        assert_eq!(next_row(&entries, Some(3), "Home"), Some(1));
        assert_eq!(next_row(&[], None, "End"), None);
    }

    #[test]
    fn typing_finds_the_next_row() {
        let entries = [entry("Copy"), entry("Cut"), entry("Paste here")];
        assert_eq!(typed_row(&entries, None, "c"), Some(0));
        assert_eq!(typed_row(&entries, Some(0), "c"), Some(1));
        assert_eq!(typed_row(&entries, Some(1), "cc"), Some(0));
        assert_eq!(typed_row(&entries, Some(0), "cu"), Some(1));
        assert_eq!(typed_row(&entries, None, "x"), None);
    }

    #[test]
    fn xpath_names_are_quoted() {
        assert_eq!(xpath_string("Card"), "'Card'");
        assert_eq!(xpath_string("Bob's"), "\"Bob's\"");
        assert_eq!(xpath_string("a'b\"c"), "concat('a', \"'\", 'b\"c')");
    }
}
