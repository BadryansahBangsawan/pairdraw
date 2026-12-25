//! The component controls of the Design panel (slice U14): an instance's properties and slots, a
//! component's variants, properties, slots and behaviour, annotations, links to properties and
//! override marks, with the popover, the picker and the menu they open. `ui/components.slint`
//! draws the rows this module writes and answers with the ids it gave them: a verb and its
//! arguments, joined by a unit separator, since layer ids hold colons.

mod annotations;
mod behaviour;
mod instance;
mod links;
mod marks;
mod picker;
mod properties;
mod slots;
mod variants;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Duration;

use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::panels::{icon, sync_rows};
use super::{Shell, ToastTone};
use crate::{App, Comp, CompMenuItem, CompRow, MainWindow, Panels};

/// Joins a verb and its arguments.
const SEP: char = '\u{1f}';
/// How long typing in an instance's text rests before it is its own undo step
/// (`BATCH_IDLE_MS`, `controls/undo-batch`).
const TYPING_REST: Duration = Duration::from_millis(300);
/// The space between a control and what it opens beside itself, and below itself.
const BESIDE: f32 = 8.0;
const BELOW: f32 = 4.0;
/// How wide a form of rows usually is.
const FORM_WIDTH: f32 = 280.0;

fn beside(x: f32, width: f32, card: f32, window: f32) -> f32 {
    let after = x + width + BESIDE;
    if after + card + BESIDE <= window {
        after
    } else {
        (x - BESIDE - card).max(BESIDE)
    }
}

/// The popover of rows that is open.
#[derive(Clone, Debug, PartialEq)]
enum Form {
    Property(String),
    Nested,
    SlotSettings(String),
    /// A slot frame of an instance, and its property.
    SlotLimits(String, String),
}

#[derive(Default)]
pub(crate) struct CompState {
    shell: Weak<RefCell<Shell>>,
    /// The layers the rows were built for. An edit goes to these, also when the selection has
    /// already moved on.
    selection: Vec<JsString>,
    form: Option<Form>,
    picker: Option<picker::Open>,
    /// The ids of the open menu's items.
    menu: Vec<String>,
    /// Exposed instances folded away, and layer groups unfolded.
    folded: HashSet<String>,
    unfolded: HashSet<String>,
    more_open: bool,
    /// The variant value being removed, whose variants need another one, and whether the last
    /// choice would have made two variants alike.
    replacing: Option<String>,
    replace_conflict: bool,
    /// Variants the last value typed for the selected one collided with.
    variant_conflict: Vec<JsString>,
    /// What a field holds that has not been committed.
    pending: Option<(String, String)>,
    /// The instance text being typed: one undo step while it lasts.
    typing: Option<String>,
    typing_count: u64,
    thumbnails: HashMap<String, slint::Image>,
}

/// The verb and arguments of an id.
fn parts(id: &str) -> (&str, Vec<&str>) {
    let mut parts = id.split(SEP);
    let verb = parts.next().unwrap_or_default();
    (verb, parts.collect())
}

fn id_of(verb: &str, args: &[&str]) -> String {
    let mut id = verb.to_owned();
    for arg in args {
        id.push(SEP);
        id.push_str(arg);
    }
    id
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn name_of(node: &SceneNode) -> String {
    node.name.value().map(JsString::spelled).unwrap_or_default()
}

fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn parent_id(node: &SceneNode) -> Option<&JsString> {
    node.parent_id.value().and_then(Option::as_ref)
}

fn kind(node: &SceneNode) -> &'static str {
    super::panels::kind(node)
}

fn definitions(node: &SceneNode) -> &[ComponentPropertyDefinition] {
    node.component_property_definitions
        .value()
        .map_or(&[], Vec::as_slice)
}

fn children<'g>(graph: &'g Graph, node: &'g SceneNode) -> impl Iterator<Item = &'g SceneNode> {
    node.child_ids
        .value()
        .into_iter()
        .flatten()
        .filter_map(|id| graph.node(id))
}

/// `name`, or `name 2`, … when a property has it already.
fn unused_name(stem: &str, taken: &HashSet<String>) -> String {
    let mut name = stem.to_owned();
    let mut suffix = 2;
    while taken.contains(&name) {
        name = format!("{stem} {suffix}");
        suffix += 1;
    }
    name
}

fn property_icon(kind: &ComponentPropertyType) -> slint::Image {
    icon(match kind {
        ComponentPropertyType::Text => "type",
        ComponentPropertyType::Boolean => "eye",
        ComponentPropertyType::Variant => "diamond",
        _ => "component",
    })
}

/// A row that can be used; its space above and its inset are set where it is placed.
fn row(kind: &str, id: impl Into<SharedString>, label: impl Into<SharedString>) -> CompRow {
    CompRow {
        kind: kind.into(),
        id: id.into(),
        label: label.into(),
        enabled: true,
        ..CompRow::default()
    }
}

fn gap(mut row: CompRow, above: f32) -> CompRow {
    row.gap = above;
    row
}

fn menu_item(id: impl Into<SharedString>, label: &str, glyph: &'static str) -> CompMenuItem {
    CompMenuItem {
        id: id.into(),
        label: label.into(),
        icon: icon(glyph),
        enabled: true,
        heading: false,
    }
}

/// The document as the rows read it, for the layers they are about.
struct View<'a> {
    editor: &'a Editor,
    graph: &'a Graph,
    selection: Vec<&'a SceneNode>,
}

impl<'a> View<'a> {
    fn new(app: &'a App, selection: &[JsString]) -> Self {
        let graph = app.document.graph();
        Self {
            editor: &app.editor,
            graph,
            selection: selection.iter().filter_map(|id| graph.node(id)).collect(),
        }
    }

    /// The selected layer, when there is one.
    fn single(&self) -> Option<&'a SceneNode> {
        match self.selection.as_slice() {
            [node] => Some(node),
            _ => None,
        }
    }
}

/// Each section's rows, `None` for a section that is not there.
#[derive(Default)]
struct Sections {
    instance: Option<(String, Vec<CompRow>)>,
    variant: Option<Vec<CompRow>>,
    properties: Option<(bool, Vec<CompRow>)>,
    slots: Option<Vec<CompRow>>,
    behaviour: Option<(bool, Vec<CompRow>)>,
    annotations: Option<Vec<CompRow>>,
}

/// What an open popover shows.
struct FormView {
    title: String,
    note: String,
    icon: Option<(slint::Image, i32)>,
    rows: Vec<CompRow>,
    width: f32,
    padding: f32,
    /// The footer that deletes the property, and whether it can be used.
    delete: Option<bool>,
}

impl FormView {
    fn new(title: impl Into<String>, rows: Vec<CompRow>) -> Self {
        Self {
            title: title.into(),
            note: String::new(),
            icon: None,
            rows,
            width: 280.0,
            padding: 12.0,
            delete: None,
        }
    }
}

impl Shell {
    /// Fills the component sections, the marks and the open popover from the document.
    pub(super) fn refresh_components(&self) {
        let Some(window) = self.window() else { return };
        let comp = window.global::<Comp>();
        let Some(app) = self.app() else {
            self.comp_forget(Vec::new());
            show_sections(&comp, Sections::default());
            comp.set_marks(crate::CompMarks::default());
            return;
        };
        let selection = {
            let Ok(app) = app.try_borrow() else { return };
            app.editor.state.selected_ids.clone()
        };
        if self.components.borrow().selection != selection {
            // A click elsewhere takes the layers away before their field loses the focus.
            self.comp_settle();
            self.comp_commit_pending();
            self.comp_forget(selection);
        }
        let Ok(app) = app.try_borrow() else { return };
        let mut state = self.components.borrow_mut();
        let view = View::new(&app, &state.selection);
        show_sections(
            &comp,
            Sections {
                instance: instance::section(&view, &state),
                variant: variants::section(&view, &state),
                properties: properties::section(&view, &state),
                slots: slots::section(&view, &state),
                behaviour: behaviour::section(&view, &state),
                // Behind the "..." menu until the layer has one.
                annotations: annotations::section(&view)
                    .filter(|_| self.annotations_asked() || view.has_annotations()),
            },
        );
        comp.set_marks(marks::marks(&view));
        links::show(&comp, &view);
        let form = state.form.clone().and_then(|form| match &form {
            Form::Property(id) => properties::form(&view, &state, id),
            Form::Nested => properties::nested_form(&view),
            Form::SlotSettings(id) => slots::settings_form(&view, id),
            Form::SlotLimits(frame, id) => slots::limits_form(&view, frame, id),
        });
        let Some(form) = form else {
            state.form = None;
            comp.set_form_open(false);
            comp.set_form_rows(ModelRc::default());
            return;
        };
        comp.set_form_title(form.title.into());
        comp.set_form_note(form.note.into());
        let (glyph, tone) = form.icon.unwrap_or((slint::Image::default(), -1));
        comp.set_form_icon(glyph);
        comp.set_form_tone(tone);
        comp.set_form_width(form.width);
        comp.set_form_padding(form.padding);
        comp.set_form_delete(form.delete.is_some());
        comp.set_form_editable(form.delete == Some(true));
        sync_rows(comp.get_form_rows(), form.rows, |rows| {
            comp.set_form_rows(rows);
        });
        comp.set_form_open(true);
    }

    /// Starts over for other layers: what was open belonged to the old ones.
    fn comp_forget(&self, selection: Vec<JsString>) {
        let mut state = self.components.borrow_mut();
        state.selection = selection;
        state.form = None;
        state.picker = None;
        state.menu.clear();
        state.replacing = None;
        state.replace_conflict = false;
        state.variant_conflict.clear();
        state.pending = None;
        state.thumbnails.clear();
        if let Some(window) = self.window() {
            let comp = window.global::<Comp>();
            comp.set_form_open(false);
            comp.set_opened("".into());
            comp.set_picker_open(false);
            comp.set_menu_open(false);
        }
    }

    /// Runs an edit on the document and says why when it was refused.
    fn comp_edit<T>(
        &self,
        run: impl FnOnce(&mut Editor, &mut Graph) -> Result<T, String>,
    ) -> Option<T> {
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let result = run(editor, document.graph_mut());
            app.dirty = true;
            result
        })?;
        match result {
            Ok(value) => Some(value),
            Err(message) => {
                self.comp_say(message);
                None
            }
        }
    }

    /// Shows a message once the shell is free: an edit also runs while the panels refresh.
    fn comp_say(&self, message: String) {
        let shell = self.components.borrow().shell.clone();
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(shell) = shell.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                shell.toast(&message, ToastTone::Default);
            }
        });
    }

    /// Reads the document for the layers the rows are about.
    fn comp_read<T>(&self, read: impl FnOnce(&View<'_>, &CompState) -> Option<T>) -> Option<T> {
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        let state = self.components.borrow();
        read(&View::new(&app, &state.selection), &state)
    }

    /// The one selected layer.
    fn comp_node(&self) -> Option<JsString> {
        match self.components.borrow().selection.as_slice() {
            [id] => Some(id.clone()),
            _ => None,
        }
    }

    fn comp_select_nodes(&mut self, ids: &[JsString]) {
        self.comp_edit(|editor, graph| editor.select(graph, ids, false));
        self.after_panel_edit();
    }

    // -- fields -----------------------------------------------------------------------------

    /// A field changed: an instance's text follows it, any other field waits for its commit.
    fn comp_typed(&mut self, id: &str, text: &str) {
        if parts(id).0 != "prop" {
            self.components.borrow_mut().pending = Some((id.to_owned(), text.to_owned()));
            return;
        }
        self.comp_type_property(id, text);
        self.comp_rest_later();
        self.after_panel_edit();
    }

    /// Enter or a lost focus. What was typed is written once: a field that loses the focus because
    /// a button was pressed has been committed before that button acted.
    fn comp_commit(&mut self, id: &str, text: &str) {
        let waits = self
            .components
            .borrow_mut()
            .pending
            .take_if(|(field, _)| field == id)
            .is_some();
        if waits {
            self.comp_commit_field(id, text);
        }
        self.comp_settle();
        self.after_panel_edit();
    }

    /// Commits what a field still holds, before the document changes under it.
    fn comp_commit_pending(&self) -> bool {
        let pending = self.components.borrow_mut().pending.take();
        if let Some((id, text)) = &pending {
            self.comp_commit_field(id, text);
        }
        pending.is_some()
    }

    /// A press on the canvas ends the field in use first.
    pub(super) fn comp_flush(&mut self) {
        self.comp_settle();
        if self.comp_commit_pending() {
            self.after_panel_edit();
        }
    }

    fn comp_commit_field(&self, id: &str, text: &str) {
        let (verb, args) = parts(id);
        match (verb, args.as_slice()) {
            ("prop", _) => self.comp_type_property(id, text),
            ("variant", [property]) => self.comp_set_variant(property, text),
            ("property-name", [property]) => self.comp_rename_property(property, text),
            ("default", [property]) => self.comp_set_default(property, text),
            ("value", [property, value]) => self.comp_rename_value(property, value, text),
            ("value-add", [property]) => self.comp_add_value(property, text),
            ("slot-name", [property]) => self.comp_rename_slot(property, text),
            ("slot-minimum", [property]) => self.comp_limit_slot(property, Some(text), None),
            ("slot-maximum", [property]) => self.comp_limit_slot(property, None, Some(text)),
            ("slot-description", [property]) => self.comp_describe_slot(property, text),
            ("annotation", _) => self.comp_annotate(Some(text), None),
            ("description", _) => self.comp_describe(text),
            _ => {}
        }
    }

    // -- one undo step while typing -----------------------------------------------------------

    /// Opens the step the typed text belongs to, unless it is the one already open.
    fn comp_hold(&self, key: &str, label: &str) {
        if self.components.borrow().typing.as_deref() == Some(key) {
            return;
        }
        self.comp_settle();
        let opened = self.with_app(|app| {
            if app.editor.undo.is_batching() {
                return false;
            }
            app.editor.undo.begin_batch(js(label), None);
            true
        });
        if opened == Some(true) {
            self.components.borrow_mut().typing = Some(key.to_owned());
        }
    }

    /// Ends the typed text's undo step.
    pub(super) fn comp_settle(&self) {
        if self.components.borrow_mut().typing.take().is_some() {
            self.with_app(|app| app.editor.undo.commit_batch());
        }
    }

    fn comp_rest_later(&self) {
        let (shell, count) = {
            let mut state = self.components.borrow_mut();
            if state.typing.is_none() {
                return;
            }
            state.typing_count += 1;
            (state.shell.clone(), state.typing_count)
        };
        slint::Timer::single_shot(TYPING_REST, move || {
            if let Some(shell) = shell.upgrade()
                && let Ok(shell) = shell.try_borrow()
                && shell.components.borrow().typing_count == count
            {
                shell.comp_settle();
            }
        });
    }

    // -- buttons ------------------------------------------------------------------------------

    fn comp_act(&mut self, id: &str) {
        self.comp_flush();
        // A pressed button takes the focus from the field that held it, which may go away with its
        // row: without a focus no key would reach the window, not even Escape.
        self.focus_canvas();
        let (verb, args) = parts(id);
        match (verb, args.as_slice()) {
            ("group", [node]) => self.comp_fold(|state| toggle(&mut state.folded, node)),
            ("bindings", [key]) => self.comp_fold(|state| toggle(&mut state.unfolded, key)),
            ("more", _) => self.comp_fold(|state| state.more_open = !state.more_open),
            ("select", [node]) => self.comp_select_nodes(&[js(node)]),
            ("go-to-property", _) => self.comp_go_to_property(),
            _ => {
                match (verb, args.as_slice()) {
                    ("prop", _) => self.comp_switch_property(id),
                    ("reset", [group]) => self.comp_reset(group),
                    ("hide", [node]) => self.comp_expose(node, Some(false)),
                    ("expose", [node]) => self.comp_expose(node, None),
                    ("select-variants", [index]) => self.comp_select_conflict(index),
                    ("default", [property]) => self.comp_switch_default(property),
                    ("value-remove", [value]) => self.comp_remove_value(value, None),
                    ("unbind", [node, field]) => self.comp_bind(node, field, None),
                    ("property-delete", _) => self.comp_delete_property(),
                    ("detach", [field]) => self.comp_detach(field),
                    ("detach-variable", [field]) => self.comp_detach_variable(field),
                    ("slot-create", _) => {
                        self.comp_edit(|editor, graph| editor.create_slot(graph));
                    }
                    ("slot-remove", [property]) => self.comp_remove_slot(property),
                    ("slot-only", [property]) => self.comp_toggle_preferred_only(property),
                    ("slot-unprefer", [property, component]) => {
                        self.comp_prefer(property, component, false);
                    }
                    ("slot-layers", [frame, property]) => {
                        self.comp_select_offending(frame, property);
                    }
                    ("annotation-remove", _) => self.comp_remove_annotation(),
                    ("behaviour-remove", _) => self.comp_set_behaviour(None),
                    ("behaviour-create", [kind, id]) => self.comp_create_for(kind, id),
                    _ => return,
                }
                self.after_panel_edit();
            }
        }
    }

    fn comp_fold(&self, change: impl FnOnce(&mut CompState)) {
        change(&mut self.components.borrow_mut());
        self.refresh_components();
    }

    // -- popovers, pickers and menus ------------------------------------------------------------

    pub(super) fn comp_open(&mut self, id: &str, x: f32, y: f32, width: f32, height: f32) {
        self.comp_flush();
        let (verb, args) = parts(id);
        let form = match (verb, args.as_slice()) {
            ("property", [property]) => Some(Form::Property((*property).to_owned())),
            ("slot-settings", [property]) => Some(Form::SlotSettings((*property).to_owned())),
            ("slot-limits", [frame, property]) => Some(Form::SlotLimits(
                (*frame).to_owned(),
                (*property).to_owned(),
            )),
            _ => None,
        };
        if let Some(form) = form {
            let again = self.components.borrow().form.as_ref() == Some(&form);
            self.comp_show_form(
                (!again).then_some(form),
                self.beside(x, width, FORM_WIDTH),
                y,
            );
            return;
        }
        let menu = match (verb, args.as_slice()) {
            ("create-property", _) => self.comp_read(|view, _| properties::create_menu(view)),
            ("slot-menu", [frame, property]) => {
                self.comp_read(|view, _| slots::actions_menu(view, frame, property))
            }
            ("swap-link", _) => self.comp_read(|view, _| links::swap_menu(view)),
            ("swap-chip", _) => self.comp_read(|view, _| links::chip_menu(view)),
            _ => None,
        };
        let Some(window) = self.window() else { return };
        let comp = window.global::<Comp>();
        if let Some(items) = menu {
            self.components.borrow_mut().menu =
                items.iter().map(|item| item.id.to_string()).collect();
            comp.set_menu_width(match verb {
                "create-property" | "swap-link" => 176.0,
                _ => 160.0,
            });
            comp.set_menu_items(ModelRc::new(VecModel::from(items)));
            comp.set_menu_right(x + width);
            comp.set_menu_y(y + height + BELOW);
            comp.set_menu_open(true);
            return;
        }
        self.comp_open_picker(id, x, y, width, height);
    }

    /// Where a card `card` wide stands beside a control: after it, or before it where the window ends.
    pub(super) fn beside(&self, x: f32, width: f32, card: f32) -> f32 {
        let window = self.window().map_or(f32::MAX, |window| {
            let window = window.window();
            window.size().to_logical(window.scale_factor()).width
        });
        beside(x, width, card, window)
    }

    fn comp_show_form(&self, form: Option<Form>, x: f32, y: f32) {
        {
            let mut state = self.components.borrow_mut();
            state.form = form;
            state.replacing = None;
            state.replace_conflict = false;
        }
        if let Some(window) = self.window() {
            let comp = window.global::<Comp>();
            comp.set_form_x(x);
            comp.set_form_y(y);
        }
        self.refresh_components();
    }

    fn comp_menu_pick(&mut self, index: i32) {
        let id = usize::try_from(index)
            .ok()
            .and_then(|index| self.components.borrow().menu.get(index).cloned());
        let anchor = self.comp_close_menu();
        let Some(id) = id else { return };
        let (verb, args) = parts(&id);
        match (verb, args.as_slice()) {
            ("nested", _) => {
                // Beside the panel, at the height of the section's heading.
                if let Some((right, top)) = anchor {
                    self.comp_show_form(
                        Some(Form::Nested),
                        self.beside(right, 12.0, FORM_WIDTH),
                        top,
                    );
                }
                return;
            }
            ("create", [kind]) => self.comp_create_property(kind),
            ("slot-reset", [frame]) => {
                self.comp_edit(|editor, graph| editor.reset_slot(graph, &js(frame)));
            }
            ("slot-clear", [frame]) => {
                self.comp_edit(|editor, graph| editor.clear_slot(graph, &js(frame)));
            }
            ("swap-create", _) => self.comp_expose_field("INSTANCE_SWAP"),
            ("swap-bind", [property]) => {
                if let Some(node) = self.comp_node() {
                    self.comp_bind(&node.spelled(), "INSTANCE_SWAP", Some(property));
                }
            }
            ("detach", [field]) => self.comp_detach(field),
            ("go-to-property", _) => {
                self.comp_go_to_property();
                return;
            }
            _ => {}
        }
        self.after_panel_edit();
    }

    /// Closes the menu; the right edge and the top of the button that opened it.
    fn comp_close_menu(&self) -> Option<(f32, f32)> {
        self.components.borrow_mut().menu.clear();
        let window = self.window()?;
        let comp = window.global::<Comp>();
        if !comp.get_menu_open() {
            return None;
        }
        comp.set_menu_open(false);
        Some((
            comp.get_menu_right(),
            comp.get_menu_y() - BELOW - 24.0 - 8.0,
        ))
    }

    /// Closes what is on top; whether something was open.
    pub(super) fn comp_close(&mut self) -> bool {
        if self.comp_close_menu().is_some() || self.comp_close_picker() {
            return true;
        }
        let open = self.components.borrow().form.is_some();
        if open {
            self.comp_flush();
            self.comp_show_form(None, 0.0, 0.0);
        }
        open
    }

    // -- select lists --------------------------------------------------------------------------

    fn comp_open_select(&mut self, id: &str, x: f32, y: f32, width: f32) {
        self.comp_flush();
        let (verb, args) = parts(id);
        let list = self.comp_read(|view, _| match (verb, args.as_slice()) {
            ("prop", [scope, property]) => instance::variant_list(view, scope, property),
            ("default", [property]) => properties::default_list(view, property),
            ("value-move", [value]) => properties::move_list(view, &self.comp_form_id()?, value),
            ("behaviour-map", [value, side]) => behaviour::map_list(view, value, side),
            ("behaviour-state", [state]) => behaviour::state_list(view, state),
            ("annotation-category", _) => annotations::category_list(view),
            _ => None,
        });
        let (Some(list), Some(window)) = (list, self.window()) else {
            return;
        };
        let panels = window.global::<Panels>();
        let current = list
            .current
            .and_then(|value| list.options.iter().position(|option| option.value == value))
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1);
        let labels: Vec<SharedString> = list
            .options
            .iter()
            .map(|option| option.label.as_str().into())
            .collect();
        let off: Vec<bool> = list.options.iter().map(|option| !option.enabled).collect();
        let values = list
            .options
            .into_iter()
            .map(|option| option.value)
            .collect();
        self.panels_state().menu = Some((format!("comp:{id}"), values));
        panels.set_menu_label(list.label.into());
        panels.set_menu_items(ModelRc::new(VecModel::from(labels)));
        panels.set_menu_off(ModelRc::new(VecModel::from(off)));
        panels.set_menu_icons(ModelRc::default());
        panels.set_menu_current(current);
        panels.set_menu_x(x);
        panels.set_menu_y(y);
        panels.set_menu_width(width);
        panels.set_menu_open(true);
        window.global::<crate::Num>().set_list_open(true);
    }

    /// A choice in the list `comp_open_select` opened.
    pub(super) fn comp_select_pick(&mut self, id: &str, value: &str) {
        let (verb, args) = parts(id);
        match (verb, args.as_slice()) {
            ("prop", [scope, property]) => self.comp_set_property(scope, property, value),
            ("default", [property]) => self.comp_set_default(property, value),
            ("value-move", [from]) => self.comp_remove_value(from, Some(value)),
            ("behaviour-map", [of, side]) => self.comp_map_value(of, side, value),
            ("behaviour-state", [state]) => self.comp_map_state(state, value),
            ("annotation-category", _) => self.comp_annotate(None, Some(value)),
            _ => return,
        }
        self.after_panel_edit();
    }

    /// The property whose popover is open.
    fn comp_form_id(&self) -> Option<String> {
        match &self.components.borrow().form {
            Some(Form::Property(id) | Form::SlotSettings(id)) => Some(id.clone()),
            _ => None,
        }
    }
}

/// One choice of a select's list.
struct Choice {
    value: String,
    label: String,
    enabled: bool,
}

impl Choice {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            enabled: true,
        }
    }
}

/// A select's list: its name, its choices and the value chosen now.
struct Choices {
    label: String,
    options: Vec<Choice>,
    current: Option<String>,
}

fn toggle(set: &mut HashSet<String>, key: &str) {
    if !set.remove(key) {
        set.insert(key.to_owned());
    }
}

fn show_sections(comp: &Comp<'_>, sections: Sections) {
    comp.set_show_instance(sections.instance.is_some());
    let (title, rows) = sections.instance.unwrap_or_default();
    comp.set_instance_title(title.into());
    sync_rows(comp.get_instance_rows(), rows, |rows| {
        comp.set_instance_rows(rows);
    });
    comp.set_show_variant(sections.variant.is_some());
    sync_rows(
        comp.get_variant_rows(),
        sections.variant.unwrap_or_default(),
        |rows| comp.set_variant_rows(rows),
    );
    comp.set_show_properties(sections.properties.is_some());
    let (editable, rows) = sections.properties.unwrap_or_default();
    comp.set_properties_editable(editable);
    sync_rows(comp.get_property_rows(), rows, |rows| {
        comp.set_property_rows(rows);
    });
    comp.set_show_slots(sections.slots.is_some());
    sync_rows(
        comp.get_slot_rows(),
        sections.slots.unwrap_or_default(),
        |rows| comp.set_slot_rows(rows),
    );
    comp.set_show_behaviour(sections.behaviour.is_some());
    let (has, rows) = sections.behaviour.unwrap_or_default();
    comp.set_has_behaviour(has);
    sync_rows(comp.get_behaviour_rows(), rows, |rows| {
        comp.set_behaviour_rows(rows);
    });
    comp.set_show_annotations(sections.annotations.is_some());
    sync_rows(
        comp.get_annotation_rows(),
        sections.annotations.unwrap_or_default(),
        |rows| comp.set_annotation_rows(rows),
    );
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    if let Ok(held) = shell.try_borrow() {
        held.components.borrow_mut().shell = Rc::downgrade(shell);
    }
    let comp = window.global::<Comp>();
    let weak = Rc::downgrade(shell);
    // As in `panels.rs`: a call while the shell is busy is dropped.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    macro_rules! on {
        ($setter:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            comp.$setter(move |$($arg),*| with(&|$shell: &mut Shell| { $body; }));
        }};
    }
    on!(on_act, |s, id| s.comp_act(&id));
    on!(on_open, |s, id, x, y, w, h| s.comp_open(&id, x, y, w, h));
    on!(on_select, |s, id, x, y, w| s.comp_open_select(&id, x, y, w));
    on!(on_typed, |s, id, text| s.comp_typed(&id, &text));
    on!(on_commit, |s, id, text| s.comp_commit(&id, &text));
    on!(on_menu_pick, |s, index| s.comp_menu_pick(index));
    on!(on_picker_pick, |s, index| s.comp_picker_pick(index));
    on!(on_picker_action, |s, id| s.comp_picker_action(&id));
    on!(on_picker_typed, |s, text| s.comp_picker_search(&text));
    on!(on_picker_step, |s, down| s.comp_picker_step(down));
    on!(on_picker_accept, |s| s.comp_picker_accept());
    on!(on_close, |s| {
        s.comp_close();
        // The field that had the keys may be gone with its popover.
        s.focus_canvas();
    });
    on!(on_close_form, |s| {
        s.comp_flush();
        s.comp_show_form(None, 0.0, 0.0);
    });
    on!(on_focus_canvas, |s| s.focus_canvas());
}

#[cfg(test)]
mod tests {
    use super::beside;

    #[test]
    fn a_card_stands_after_its_control_or_before_it_at_the_windows_end() {
        assert_eq!(beside(40.0, 200.0, 280.0, 1440.0), 248.0);
        assert_eq!(beside(1174.0, 236.0, 280.0, 1440.0), 886.0);
        assert_eq!(
            beside(100.0, 236.0, 280.0, 380.0),
            8.0,
            "a small window keeps it inside"
        );
    }
}
