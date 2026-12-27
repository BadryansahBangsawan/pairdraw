//! The toolbar's layout (`src/app/editor/toolbar/layout.ts`), its menu (`ToolbarContextMenu.vue`)
//! and the page of Settings that changes it (`ToolbarLayoutEditor.vue`). The reader of a stored
//! layout is `app_documents::preferences::normalize_toolbar_layout`.

use app_documents::preferences::{PINNED_TOOLBAR_ENTRY, TOOLBAR_ACTIONS, normalize_toolbar_layout};
use serde_json::{Value, json};
use slint::ComponentHandle as _;

use super::canvas::{RUNNABLE_TOOLS, tool_icon, tool_label, tool_shortcut};
use super::context_menu::{MenuAction, MenuEntry};
use super::home::fill;
use super::settings::SettingsPage;
use super::{Shell, text_or};
use crate::{MainWindow, ToolbarRowData, ToolbarUi};

type Entry = &'static str;

/// `ToolbarLayout`: groups of one are buttons, larger ones menus; hidden entries keep their place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Layout {
    pub groups: Vec<Vec<Entry>>,
    pub hidden: Vec<Entry>,
}

/// The dock as it is drawn, for whoever has not changed it: one button for each kind of thing.
const DOCK: [&[Entry]; 10] = [
    &["SELECT", "SCALE", "HAND", "ZOOM"],
    &["FRAME", "SECTION", "SLICE"],
    &["RECTANGLE", "LINE", "ELLIPSE", "POLYGON", "STAR"],
    &["PEN", "PENCIL"],
    &["TEXT", "STICKY"],
    &["place-image"],
    &["insert-icon"],
    &["COMMENT"],
    &["SHAPE_WITH_TEXT"],
    &["CONNECTOR"],
];

fn known(name: &str) -> Option<Entry> {
    RUNNABLE_TOOLS
        .iter()
        .chain(&TOOLBAR_ACTIONS)
        .find(|entry| **entry == name)
        .copied()
}

fn is_action(entry: Entry) -> bool {
    TOOLBAR_ACTIONS.contains(&entry)
}

/// The tools in the order of the toolbar nobody has changed: a hidden tool keeps its key.
pub(super) fn tools_in_order() -> impl Iterator<Item = &'static str> {
    Layout::read(None)
        .groups
        .into_iter()
        .flatten()
        .filter(|entry| !is_action(entry))
}

/// What a dragged entry does where it is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drop {
    /// Lands before the entry at this index of the list.
    Before(usize),
    Combine(Entry),
}

impl Layout {
    fn read(stored: Option<&Value>) -> Layout {
        let list = |key: &str| {
            stored
                .and_then(|value| value.get(key))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let (groups, hidden) = normalize_toolbar_layout(&list("groups"), &list("hidden"));
        Layout {
            groups: groups
                .iter()
                .map(|group| group.iter().filter_map(|entry| known(entry)).collect())
                .filter(|group: &Vec<Entry>| !group.is_empty())
                .collect(),
            hidden: hidden.iter().filter_map(|entry| known(entry)).collect(),
        }
    }

    /// The dock's own order in place of the web app's, until the person changes the toolbar.
    fn or_dock(mut self) -> Layout {
        if self == Layout::read(None) {
            self.groups = DOCK.iter().map(|group| group.to_vec()).collect();
        }
        self
    }

    /// `toolbarItems`: the groups without their hidden entries.
    pub fn shown(&self) -> Vec<Vec<Entry>> {
        self.groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter(|entry| !self.hidden.contains(entry))
                    .copied()
                    .collect()
            })
            .filter(|group: &Vec<Entry>| !group.is_empty())
            .collect()
    }

    /// `toolbarLayoutFor`: the layout as it is when the profile names no tools, and otherwise
    /// every one of those tools, also a hidden one, and no commands.
    fn offering(mut self, tools: Option<&[Entry]>) -> Layout {
        if let Some(tools) = tools {
            for group in &mut self.groups {
                group.retain(|entry| tools.contains(entry));
            }
            self.hidden.clear();
        }
        self
    }

    fn flat(&self) -> Vec<Entry> {
        self.groups.concat()
    }

    /// The group of an entry and its place in it.
    fn locate(&self, entry: Entry) -> Option<(usize, usize)> {
        self.groups.iter().enumerate().find_map(|(at, group)| {
            let index = group.iter().position(|member| *member == entry)?;
            Some((at, index))
        })
    }

    /// `canJoinAbove`: both groups exist and neither is a command.
    fn can_join_above(&self, group: usize) -> bool {
        group > 0 && !is_action(self.groups[group][0]) && !is_action(self.groups[group - 1][0])
    }

    fn set_hidden(&mut self, entry: Entry, hidden: bool) {
        if entry == PINNED_TOOLBAR_ENTRY {
            return;
        }
        self.hidden.retain(|other| *other != entry);
        if hidden {
            self.hidden.push(entry);
        }
    }

    /// `moveToolbarEntry(layout, entry, step)`: inside a menu an entry moves among its members and
    /// past either end becomes a button; a button swaps with its neighbour.
    fn step(&mut self, entry: Entry, down: bool) {
        let Some((at, index)) = self.locate(entry) else {
            return;
        };
        let last = self.groups[at].len() - 1;
        if last == 0 {
            if down && at + 1 < self.groups.len() {
                self.groups.swap(at, at + 1);
            } else if !down && at > 0 {
                self.groups.swap(at, at - 1);
            }
            return;
        }
        if (down && index == last) || (!down && index == 0) {
            self.groups[at].remove(index);
            self.groups.insert(at + usize::from(down), vec![entry]);
            return;
        }
        let other = if down { index + 1 } else { index - 1 };
        self.groups[at].swap(index, other);
    }

    /// `joinToolbarEntry`: the entry's group goes into the one above it.
    fn join(&mut self, entry: Entry) {
        if let Some((at, 0)) = self.locate(entry)
            && self.can_join_above(at)
        {
            let group = self.groups.remove(at);
            self.groups[at - 1].extend(group);
        }
    }

    /// `detachToolbarEntry`: out of its menu, a button right after it.
    fn detach(&mut self, entry: Entry) {
        if let Some((at, index)) = self.locate(entry)
            && self.groups[at].len() > 1
        {
            self.groups[at].remove(index);
            self.groups.insert(at + 1, vec![entry]);
        }
    }

    fn take(&mut self, entry: Entry) {
        for group in &mut self.groups {
            group.retain(|member| *member != entry);
        }
        self.groups.retain(|group| !group.is_empty());
    }

    /// `placeToolbarEntry(layout, entry, index)`: `index` counts the list without the entry.
    /// Between two members of a menu it joins them, anywhere else it is a button of its own.
    fn place(&mut self, entry: Entry, index: usize) {
        self.take(entry);
        let flat = self.flat();
        let before = index.checked_sub(1).and_then(|at| flat.get(at)).copied();
        let after = flat.get(index).copied();
        let host = before.and_then(|before| self.locate(before));
        if let (Some((at, place)), Some(after)) = (host, after)
            && self.groups[at].contains(&after)
            && !is_action(entry)
        {
            self.groups[at].insert(place + 1, entry);
            return;
        }
        self.groups
            .insert(host.map_or(0, |(at, _)| at + 1), vec![entry]);
    }

    /// `combineToolbarEntry(layout, entry, target)`: both share the target's menu.
    fn combine(&mut self, entry: Entry, target: Entry) {
        self.take(entry);
        if let Some((at, place)) = self.locate(target) {
            self.groups[at].insert(place + 1, entry);
        }
    }

    /// `toolbarDropOperations` with the list-item hitbox: the ends of the row under the pointer
    /// put the entry before or after it, its middle puts both in one menu. `within` is how far
    /// down the row the pointer is, from 0 to 1.
    fn drop_at(&self, entry: Entry, target: usize, within: f64) -> Option<Drop> {
        let flat = self.flat();
        let over = *flat.get(target)?;
        let from = flat.iter().position(|other| *other == entry)?;
        let (own, _) = self.locate(entry)?;
        let (at, place) = self.locate(over)?;
        let same = own == at;
        let stays = |adjacent: bool| adjacent && (same || self.groups[own].len() == 1);
        let action = is_action(entry);
        let before = over != entry && (!action || place == 0) && !stays(target == from + 1);
        let after = over != entry
            && (!action || place + 1 == self.groups[at].len())
            && !stays(target + 1 == from);
        let combine = !action && !is_action(over) && !same;
        let edge = if combine { 0.25 } else { 0.5 };
        if within < edge {
            before.then_some(Drop::Before(target))
        } else if within >= 1.0 - edge {
            after.then_some(Drop::Before(target + 1))
        } else {
            Some(Drop::Combine(over))
        }
    }

    fn drop(&mut self, entry: Entry, drop: Drop) {
        match drop {
            Drop::Combine(target) => self.combine(entry, target),
            Drop::Before(index) => {
                let from = self.flat().iter().position(|other| *other == entry);
                let past = from.is_some_and(|from| from < index);
                self.place(entry, index - usize::from(past));
            }
        }
    }
}

/// What the options of a row do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarAction {
    /// Opens the page itself, from the toolbar's own menu.
    Customize,
    MoveUp,
    MoveDown,
    Group,
    Ungroup,
}

/// An entry on its way to another place.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dragged {
    entry: Entry,
    onto: Option<Drop>,
}

const ROW_HEIGHT: f32 = 44.0;
/// `between: h-2`, with the boxes' borders.
const BOX_GAP: f32 = 10.0;

fn s(key: &str, fallback: &str) -> String {
    text_or("settings", key, fallback)
}

pub(super) fn entry_label(entry: Entry) -> String {
    match entry {
        "place-image" => text_or("menu", "placeImage", "Place image…"),
        "insert-icon" => text_or("panels", "insertIcon", "Insert icon"),
        tool => tool_label(tool).to_owned(),
    }
}

pub(super) fn entry_icon(entry: Entry) -> slint::Image {
    match entry {
        "place-image" => super::settings::icon("image-plus"),
        "insert-icon" => super::settings::icon("smile-plus"),
        tool => tool_icon(tool),
    }
}

/// Where each entry of the list starts.
fn tops(layout: &Layout) -> Vec<f32> {
    let mut top = 1.0;
    let mut tops = Vec::new();
    for group in &layout.groups {
        for _ in group {
            tops.push(top);
            top += ROW_HEIGHT + 1.0;
        }
        top += BOX_GAP - 1.0;
    }
    tops
}

impl Shell {
    pub(super) fn toolbar_layout(&self) -> Layout {
        Layout::read(self.workspace.borrow().preference(&["toolbar"])).or_dock()
    }

    /// The groups as the dock shows them: the two commands that place something share a button while they stand
    /// side by side.
    pub(super) fn dock_groups(&self) -> Vec<Vec<Entry>> {
        let mut groups: Vec<Vec<Entry>> = Vec::new();
        for group in self.toolbar_groups() {
            match groups.last_mut() {
                Some(last) if is_action(last[0]) && is_action(group[0]) => last.extend(group),
                _ => groups.push(group),
            }
        }
        groups
    }

    /// The bar's groups for the document in front.
    pub(super) fn toolbar_groups(&self) -> Vec<Vec<Entry>> {
        let tools = self
            .app()
            .and_then(|app| app.borrow().editor.profile().tools);
        // A board has its own few tools, each with a button.
        let layout = if tools.is_some() {
            Layout::read(self.workspace.borrow().preference(&["toolbar"]))
        } else {
            self.toolbar_layout()
        };
        layout.offering(tools.as_deref()).shown()
    }

    fn change_toolbar(&mut self, change: impl FnOnce(&mut Layout)) {
        let mut layout = self.toolbar_layout();
        change(&mut layout);
        self.store_toolbar(json!({"groups": layout.groups, "hidden": layout.hidden}));
    }

    fn store_toolbar(&mut self, layout: Value) {
        self.workspace
            .borrow_mut()
            .set_preference(&["toolbar"], layout);
        self.flyout_group = None;
        self.refresh_canvas_ui();
        self.refresh_settings();
    }

    pub(super) fn reset_toolbar(&mut self) {
        self.store_toolbar(Value::Null);
    }

    /// The tools that are shown, and all of them.
    pub(super) fn toolbar_counts(&self) -> (usize, usize) {
        let layout = self.toolbar_layout();
        let shown = layout.shown().iter().map(Vec::len).sum();
        (shown, layout.flat().len())
    }

    /// The bar as it is on the canvas: the first tool of each group.
    pub(super) fn toolbar_preview(&self) -> Vec<slint::Image> {
        let shown = self.toolbar_layout().shown();
        shown
            .iter()
            .filter_map(|group| group.first())
            .map(|entry| entry_icon(entry))
            .collect()
    }

    /// `openSettingsDialog('editor', 'toolbar')`.
    fn open_toolbar_settings(&mut self) {
        self.open_settings_at(SettingsPage::Toolbar);
    }

    /// The rows of the toolbar page.
    pub(super) fn refresh_toolbar_settings(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<ToolbarUi>();
        let layout = self.toolbar_layout();
        let tops = tops(&layout);
        let mut rows = Vec::new();
        for group in &layout.groups {
            for (index, entry) in group.iter().copied().enumerate() {
                let label = entry_label(entry);
                let named = |key: &str, fallback: &str| fill(&s(key, fallback), "tool", &label);
                rows.push(ToolbarRowData {
                    id: entry.into(),
                    label: label.as_str().into(),
                    icon: entry_icon(entry),
                    shortcut: if is_action(entry) {
                        Default::default()
                    } else {
                        tool_shortcut(entry, "design").into()
                    },
                    hidden: layout.hidden.contains(&entry),
                    pinned: entry == PINNED_TOOLBAR_ENTRY,
                    joined: index > 0,
                    top: tops[rows.len()],
                    box_height: group.len() as f32 * (ROW_HEIGHT + 1.0) + 1.0,
                    reorder_label: named("toolbarReorder", "Reorder {tool}").into(),
                    options_label: named("toolbarOptions", "{tool} options").into(),
                    show_label: named("toolbarShow", "Show {tool}").into(),
                });
            }
        }
        ui.set_list_height(tops.last().map_or(0.0, |top| top + ROW_HEIGHT + 1.0));
        super::panels::sync_rows(ui.get_rows(), rows, |rows| ui.set_rows(rows));
    }

    fn toolbar_moved(&mut self, entry: Entry, down: bool) {
        self.change_toolbar(|layout| layout.step(entry, down));
        // Editing can move a row to another box; the grip used keeps the keys where it lands.
        if let Some(window) = self.window() {
            let ui = window.global::<ToolbarUi>();
            ui.set_focus_grip(entry.into());
            ui.set_focus_request(ui.get_focus_request().wrapping_add(1));
        }
    }

    fn toolbar_drag(&mut self, entry: Entry, y: f64) {
        let layout = self.toolbar_layout();
        let tops = tops(&layout);
        let over = tops
            .iter()
            .position(|top| y >= f64::from(*top) && y <= f64::from(top + ROW_HEIGHT));
        let onto = over.and_then(|row| {
            let within = (y - f64::from(tops[row])) / f64::from(ROW_HEIGHT);
            layout.drop_at(entry, row, within)
        });
        self.toolbar_dragged = Some(Dragged { entry, onto });
        let Some(window) = self.window() else { return };
        let ui = window.global::<ToolbarUi>();
        ui.set_dragging(entry.into());
        ui.set_drop_onto(match onto {
            Some(Drop::Combine(target)) => target.into(),
            _ => Default::default(),
        });
        ui.set_drop_line(match onto {
            Some(Drop::Before(0)) => 0.0,
            Some(Drop::Before(index)) => {
                let above = tops[index - 1] + ROW_HEIGHT;
                // The line runs through the middle of the joint.
                tops.get(index).map_or(above, |top| (above + top) / 2.0)
            }
            _ => -1.0,
        });
    }

    fn toolbar_drop(&mut self) {
        if let Some(Dragged {
            entry,
            onto: Some(onto),
        }) = self.toolbar_dragged.take()
        {
            self.change_toolbar(|layout| layout.drop(entry, onto));
        }
        let Some(window) = self.window() else { return };
        let ui = window.global::<ToolbarUi>();
        ui.set_dragging(Default::default());
        ui.set_drop_onto(Default::default());
        ui.set_drop_line(-1.0);
    }

    // -- menus --------------------------------------------------------------------------------

    pub(super) fn toolbar_menu_entries(&self) -> Vec<MenuEntry> {
        vec![MenuEntry::new(
            s("customizeToolbar", "Customize toolbar"),
            MenuAction::Toolbar(ToolbarAction::Customize),
        )]
    }

    /// The options of a row: a step up or down, and in or out of a menu.
    pub(super) fn toolbar_row_entries(&self, entry: &str) -> Vec<MenuEntry> {
        let layout = self.toolbar_layout();
        let Some((at, index)) = known(entry).and_then(|entry| layout.locate(entry)) else {
            return Vec::new();
        };
        let alone = layout.groups[at].len() == 1;
        let mut entries = vec![
            MenuEntry::new(
                s("toolbarMoveUp", "Move up"),
                MenuAction::Toolbar(ToolbarAction::MoveUp),
            )
            .disabled(alone && at == 0),
            MenuEntry::new(
                s("toolbarMoveDown", "Move down"),
                MenuAction::Toolbar(ToolbarAction::MoveDown),
            )
            .disabled(alone && at + 1 == layout.groups.len()),
        ];
        let joins = index == 0 && layout.can_join_above(at);
        if joins || !alone {
            entries.push(MenuEntry::separator());
        }
        if joins {
            let above = entry_label(layout.groups[at - 1][0]);
            entries.push(MenuEntry::new(
                fill(&s("toolbarGroupWith", "Group with {tool}"), "tool", &above),
                MenuAction::Toolbar(ToolbarAction::Group),
            ));
        }
        if !alone {
            entries.push(MenuEntry::new(
                s("toolbarUngroup", "Ungroup"),
                MenuAction::Toolbar(ToolbarAction::Ungroup),
            ));
        }
        entries
    }

    pub(super) fn run_toolbar_action(&mut self, entry: &str, action: ToolbarAction) {
        if action == ToolbarAction::Customize {
            self.open_toolbar_settings();
            return;
        }
        let Some(entry) = known(entry) else { return };
        self.change_toolbar(|layout| match action {
            ToolbarAction::MoveUp => layout.step(entry, false),
            ToolbarAction::MoveDown => layout.step(entry, true),
            ToolbarAction::Group => layout.join(entry),
            ToolbarAction::Ungroup => layout.detach(entry),
            ToolbarAction::Customize => {}
        });
    }
}

pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let ui = window.global::<ToolbarUi>();
    {
        let with = with.clone();
        ui.on_context(move |x, y| {
            with(&|s| s.open_toolbar_context_menu(f64::from(x), f64::from(y)));
        });
    }
    {
        let with = with.clone();
        ui.on_shown(move |id, shown| {
            with(&|s| {
                if let Some(entry) = known(&id) {
                    s.change_toolbar(|layout| layout.set_hidden(entry, !shown));
                }
            });
        });
    }
    {
        let with = with.clone();
        ui.on_move(move |id, step| {
            with(&|s| {
                if let Some(entry) = known(&id) {
                    s.toolbar_moved(entry, step > 0);
                }
            });
        });
    }
    {
        let with = with.clone();
        ui.on_customize(move || with(&|s| s.open_toolbar_settings()));
    }
    {
        let with = with.clone();
        ui.on_options(move |id, right, bottom| {
            with(&|s| s.open_toolbar_row_menu(&id, f64::from(right), f64::from(bottom)));
        });
    }
    {
        let with = with.clone();
        ui.on_drag(move |id, y| {
            with(&|s| {
                if let Some(entry) = known(&id) {
                    s.toolbar_drag(entry, f64::from(y));
                }
            });
        });
    }
    ui.on_drop(move || with(&|s| s.toolbar_drop()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(groups: &[&[Entry]]) -> Layout {
        Layout {
            groups: groups.iter().map(|group| group.to_vec()).collect(),
            hidden: Vec::new(),
        }
    }

    #[test]
    fn an_entry_steps_through_its_menu_and_out_of_it() {
        let mut at = layout(&[&["SELECT", "SCALE"], &["TEXT"]]);
        at.step("SCALE", true);
        assert_eq!(at, layout(&[&["SELECT"], &["SCALE"], &["TEXT"]]));
        at.step("SCALE", true);
        assert_eq!(at, layout(&[&["SELECT"], &["TEXT"], &["SCALE"]]));
        at.step("SCALE", true);
        assert_eq!(at, layout(&[&["SELECT"], &["TEXT"], &["SCALE"]]));
        at.join("SCALE");
        at.step("SCALE", false);
        assert_eq!(at, layout(&[&["SELECT"], &["SCALE", "TEXT"]]));
        at.detach("SCALE");
        assert_eq!(at, layout(&[&["SELECT"], &["TEXT"], &["SCALE"]]));
    }

    #[test]
    fn commands_never_join_a_menu() {
        let mut at = layout(&[&["SELECT", "SCALE"], &["place-image"], &["TEXT"]]);
        at.join("place-image");
        at.join("TEXT");
        assert_eq!(
            at,
            layout(&[&["SELECT", "SCALE"], &["place-image"], &["TEXT"]])
        );
        at.place("place-image", 1);
        assert_eq!(
            at,
            layout(&[&["SELECT", "SCALE"], &["place-image"], &["TEXT"]])
        );
        assert_eq!(at.drop_at("place-image", 0, 0.5), None);
        assert_eq!(at.drop_at("TEXT", 0, 0.5), Some(Drop::Combine("SELECT")));
    }

    #[test]
    fn a_drop_lands_between_buttons_or_inside_a_menu() {
        let mut at = layout(&[&["SELECT", "SCALE"], &["TEXT"], &["SLICE"]]);
        at.drop("SLICE", Drop::Before(1));
        assert_eq!(at, layout(&[&["SELECT", "SLICE", "SCALE"], &["TEXT"]]));
        at.drop("SELECT", Drop::Before(4));
        assert_eq!(at, layout(&[&["SLICE", "SCALE"], &["TEXT"], &["SELECT"]]));
        assert_eq!(at.drop_at("SELECT", 2, 0.9), None);
    }

    #[test]
    fn a_board_keeps_its_own_tools_in_the_order_of_the_layout() {
        let stored = json!({
            "groups": [["TEXT"], ["CONNECTOR", "PEN", "STICKY"], ["place-image"], ["SELECT"]],
            "hidden": ["STICKY"],
        });
        let board = ["SELECT", "STICKY", "CONNECTOR", "TEXT"];
        let at = Layout::read(Some(&stored)).offering(Some(&board));
        assert_eq!(
            at.shown(),
            [vec!["TEXT"], vec!["CONNECTOR", "STICKY"], vec!["SELECT"]]
        );
        let design = Layout::read(Some(&stored));
        assert_eq!(design.clone().offering(None), design);
    }

    #[test]
    fn the_default_layout_leaves_out_what_the_app_cannot_run() {
        let at = Layout::read(None);
        assert_eq!(at.shown().len(), 11);
        assert_eq!(at.hidden, ["SHAPE_WITH_TEXT", "CONNECTOR"]);
        assert_eq!(at.groups[0], ["SELECT", "SCALE"]);
    }
}
