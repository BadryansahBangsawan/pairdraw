//! The variables dialog and the variable pickers of the properties panel
//! (`src/components/variables/**`, `src/components/ui/binding/**`), shown by `ui/variables.slint`.
//! Token logic lives in `app-design-extras`; this holds what the dialog shows and which edits its
//! controls make.

mod actions;
pub(super) mod binding;
pub(super) mod color;
mod complete;
mod css_eval;
mod formula;
mod import;
mod menus;
mod model;
mod sync;
mod uses;

pub(super) use binding::unbind_field;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::types::{Color, JsString};
use slint::platform::Key;
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel};

pub(super) use binding::{follows_path, variable_mode_choices, variable_with_color};
pub use sync::TokenCssSession;

use super::{Shell, ToastTone, locale};
use crate::{App, MainWindow, U4, Vars, VarsBound, VarsLine, VarsPiece};

fn js_str(text: &str) -> JsString {
    JsString::from(text)
}

fn s_of(units: &JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

fn slint_color(color: &Color) -> slint::Color {
    let byte = |channel: f64| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    slint::Color::from_argb_u8(byte(color.a), byte(color.r), byte(color.g), byte(color.b))
}

/// A string of the `variables` namespace, or of another as `namespace.key`.
fn t(key: &str) -> String {
    let (namespace, key) = key.split_once('.').unwrap_or(("variables", key));
    super::text(namespace, key).unwrap_or_else(|| key.to_owned())
}

fn t_with(namespace: &str, key: &str, params: &[(&str, String)]) -> String {
    app_design_extras::text::ui_message(namespace, key, &locale(), params)
        .unwrap_or_else(|| key.to_owned())
}

fn t_count(namespace: &str, key: &str, count: usize) -> String {
    app_design_extras::text::ui_count(namespace, key, &locale(), count as f64)
        .unwrap_or_else(|| key.to_owned())
}

/// `prefix:` with eight hex digits, as `randomHex(8)` ids are written.
pub(super) fn random_id(prefix: &str) -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("{prefix}:{:08x}", hash as u32)
}

/// Rows written into the model that is shown already, so the controls drawn from it stay as they
/// are: a pressed row keeps the pointer and a field keeps the keyboard.
fn sync<T: Clone + PartialEq + 'static>(shown: ModelRc<T>, rows: Vec<T>) -> ModelRc<T> {
    let Some(model) = shown.as_any().downcast_ref::<VecModel<T>>() else {
        return ModelRc::new(VecModel::from(rows));
    };
    while model.row_count() > rows.len() {
        model.remove(model.row_count() - 1);
    }
    for (index, row) in rows.into_iter().enumerate() {
        if index >= model.row_count() {
            model.push(row);
        } else if model.row_data(index).as_ref() != Some(&row) {
            model.set_row_data(index, row);
        }
    }
    shown
}

/// The runs of one line of a formula.
fn line_model(pieces: Vec<VarsPiece>) -> VarsLine {
    VarsLine {
        pieces: ModelRc::new(VecModel::from(pieces)),
        fold: 0,
    }
}

/// What a field holds that is not in the document yet.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    key: String,
    text: String,
    /// The token or collection the field edited when it was typed in.
    subject: String,
    /// Why it was refused; a field keeps such text until it is corrected.
    error: Option<String>,
}

/// Where the keyboard goes after an action.
#[derive(Clone, Debug, PartialEq)]
enum Focus {
    Field(String),
    List,
}

/// A list cell being edited in place: a token's name, or one mode's value.
#[derive(Clone, Debug, PartialEq)]
struct CellEdit {
    id: String,
    mode: String,
    text: String,
}

#[derive(Clone, Debug, PartialEq)]
struct ShownRow {
    id: String,
    y: f32,
    height: f32,
}

#[derive(Clone, Debug, Default)]
struct Picker {
    target: String,
    in_dialog: bool,
    search: String,
    x: f32,
    y: f32,
    highlighted: usize,
    creating: bool,
    create_name: String,
}

/// The caret of the formula field last typed in, in UTF-16 units of its text.
#[derive(Clone, Debug)]
struct Caret {
    key: String,
    at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Detail {
    Token,
    Bulk,
    Collection,
    Stylesheet,
}

#[derive(Default)]
pub struct VarsState {
    /// The folded lines of the stylesheet, and where each shown line comes from.
    stylesheet_closed: Vec<usize>,
    stylesheet_places: Vec<formula::StylesheetPlace>,
    pub open: bool,
    expanded: bool,
    /// The inspector, the CSS names and the stylesheet stand beside the table.
    details: bool,
    search: String,
    types: Vec<&'static str>,
    group: Option<String>,
    collection: String,
    selected: Vec<String>,
    /// Where a Shift-click range starts: the last token clicked without Shift.
    anchor: Option<String>,
    /// The row the arrow keys moved to.
    current: Option<String>,
    /// Tokens being put in a new group.
    grouping: Option<Vec<String>>,
    bulk_group: String,
    detail: Option<Detail>,
    shown_mode: String,
    cell: Option<CellEdit>,
    draft: Option<Draft>,
    /// Refused text of other fields, kept until the token or collection changes.
    held: Vec<Draft>,
    /// Modes whose value is being written as a formula instead of with its own control.
    writing_formula: BTreeSet<String>,
    /// The mode whose expression field was asked for, until it is committed.
    adding_expression: Option<String>,
    /// The token those belong to.
    inspected: String,
    caret: Option<Caret>,
    completion: complete::Completion,
    focus: Option<Focus>,
    rows: Vec<ShownRow>,
    reveal: Option<String>,
    /// Whether a menu, picker or dialog was over the dialog at the last refresh.
    covered: bool,
    menu: String,
    picker: Option<Picker>,
    mode_menu: Option<(String, f32)>,
    import: Option<import::ImportState>,
    review: Option<sync::ReviewState>,
    /// How the variables differ from the linked stylesheet; `None` without one.
    drift: Option<Vec<serde_json::Value>>,
}

/// What each bound path of a window's selection follows. The panel's fields ask for it while they
/// are drawn, when the shell itself may be in use, so it is shared with their callback.
pub type BoundFields = Rc<RefCell<HashMap<String, VarsBound>>>;

impl VarsState {
    /// The one token the inspector edits.
    fn edited(&self) -> Option<&str> {
        match self.selected.as_slice() {
            [only] if self.grouping.is_none() => Some(only),
            _ => None,
        }
    }

    /// The tokens the bulk inspector acts on.
    fn bulk(&self) -> Option<&[String]> {
        match &self.grouping {
            Some(ids) => Some(ids),
            None if self.selected.len() > 1 => Some(&self.selected),
            None => None,
        }
    }

    fn clear_filters(&mut self) {
        self.search.clear();
        self.types.clear();
        self.group = None;
    }

    fn close_detail(&mut self) {
        self.detail = None;
        self.selected.clear();
        self.grouping = None;
        self.bulk_group.clear();
    }

    fn select(&mut self, ids: Vec<String>) {
        self.grouping = None;
        self.bulk_group.clear();
        self.detail = match ids.len() {
            0 => None,
            1 => Some(Detail::Token),
            _ => Some(Detail::Bulk),
        };
        self.selected = ids;
    }
}

/// Whether `text` is this key of the keyboard.
fn is_key(text: &str, key: Key) -> bool {
    SharedString::from(key).as_str() == text
}

impl Shell {
    pub(super) fn open_variables_dialog(&mut self) {
        if self.app().is_none() {
            return;
        }
        {
            // The panel is made anew each time the dialog opens; only its size is kept.
            let mut st = self.vars.borrow_mut();
            if !st.open {
                *st = VarsState {
                    open: true,
                    expanded: st.expanded,
                    details: st.details,
                    ..VarsState::default()
                };
            }
        }
        self.refresh_token_drift(true);
        self.refresh_u4();
    }

    pub(super) fn close_variables_dialog(&mut self) {
        self.flush_variable_draft();
        if self.panels_picker_is_open() {
            self.picker_close();
        }
        {
            let mut st = self.vars.borrow_mut();
            st.open = false;
            st.menu.clear();
            st.picker = None;
            st.cell = None;
            st.draft = None;
            st.import = None;
            st.review = None;
            st.completion = complete::Completion::default();
            st.close_detail();
        }
        self.refresh_u4();
        if let Some(window) = self.window() {
            window.invoke_focus_canvas();
        }
    }

    /// Escape closes what is on top, the dialog last.
    pub(super) fn escape_variables(&mut self) -> bool {
        let (open, picker, menu, mode_menu, cell) = {
            let st = self.vars.borrow();
            (
                st.open,
                st.picker.is_some(),
                !st.menu.is_empty(),
                st.mode_menu.is_some(),
                st.cell.is_some(),
            )
        };
        if menu {
            self.close_variables_menu();
        } else if picker {
            self.close_variable_picker();
        } else if mode_menu {
            self.vars.borrow_mut().mode_menu = None;
            self.refresh_u4();
        } else if open && self.panels_picker_is_open() {
            self.paint_escape();
        } else if cell {
            let mut st = self.vars.borrow_mut();
            st.cell = None;
            st.draft = None;
            st.focus = Some(Focus::List);
            drop(st);
            self.refresh_u4();
        } else if open && self.vars.borrow().import.is_some() {
            self.variables_action("import-cancel", "");
        } else if open && self.vars.borrow().review.is_some() {
            self.variables_action("review-cancel", "");
        } else if open && self.vars.borrow().grouping.is_some() {
            let mut st = self.vars.borrow_mut();
            st.grouping = None;
            st.focus = Some(Focus::List);
            drop(st);
            self.refresh_u4();
        } else if open {
            self.close_variables_dialog();
        } else {
            return false;
        }
        true
    }

    fn panels_picker_is_open(&self) -> bool {
        self.window()
            .is_some_and(|w| w.global::<crate::Panels>().get_picker_open())
    }

    /// Undo and redo reach the document from inside the dialog, as they do on the canvas; no other
    /// shortcut does.
    fn variables_dialog_key(&mut self, text: &str, shift: bool, command: bool) {
        if is_key(text, Key::Escape) {
            self.escape_variables();
        } else if command && text.eq_ignore_ascii_case("z") {
            self.flush_variable_draft();
            self.dispatch(if shift { "edit.redo" } else { "edit.undo" });
            self.refresh_token_drift(false);
            self.refresh_u4();
        }
    }

    /// Runs one edit of the document's variables and shows what it changed. A refused edit says why.
    fn edit_variables<T>(
        &mut self,
        run: impl FnOnce(&mut Editor, &mut Graph) -> Result<T, String>,
    ) -> Option<T> {
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            run(editor, document.graph_mut())
        })?;
        match result {
            Ok(value) => {
                self.refresh_token_drift(false);
                self.after_panel_edit();
                Some(value)
            }
            Err(error) => {
                self.variables_failed(&error);
                self.refresh_u4();
                None
            }
        }
    }

    fn variables_failed(&mut self, error: &str) {
        let message = t_with(
            "notifications",
            "operationFailed",
            &[("error", error.to_owned())],
        );
        self.toast(&message, ToastTone::Error);
    }

    /// Reads the document in front.
    fn read_variables<T>(&self, read: impl FnOnce(&App) -> T) -> Option<T> {
        let app = self.app()?;
        let app = app.try_borrow().ok()?;
        Some(read(&app))
    }
}

pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let weak = Rc::downgrade(shell);
    let answer = move |f: &dyn Fn(&mut Shell) -> bool| {
        weak.upgrade()
            .is_some_and(|shell| shell.try_borrow_mut().is_ok_and(|mut shell| f(&mut shell)))
    };
    let vars = window.global::<Vars>();
    vars.on_string_for(|key, _| t(&key).into());
    let bound = Rc::clone(&shell.borrow().bound);
    vars.on_bound_of(move |target, _| binding::bound_of(&bound, &target));

    macro_rules! on {
        ($handler:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            vars.$handler(move |$($arg),*| with(&|$shell: &mut Shell| { $body; }));
        }};
    }
    macro_rules! on_answer {
        ($handler:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let answer = answer.clone();
            vars.$handler(move |$($arg),*| answer(&|$shell: &mut Shell| $body));
        }};
    }
    {
        let with = with.clone();
        window
            .global::<U4>()
            .on_variables_open_dialog(move || with(&|s| s.open_variables_dialog()));
    }
    on!(on_layout_changed, |s| s.refresh_u4());
    on!(on_dialog_key, |s, text, shift, command| s
        .variables_dialog_key(&text, shift, command));
    on!(on_action, |s, id, arg| s.variables_action(&id, &arg));
    on!(on_field_edited, |s, key, text| s
        .variables_field_edited(&key, &text));
    on!(on_field_accept, |s, key, text| s
        .variables_field_accept(&key, &text));
    on!(on_field_cancel, |s, key| s.variables_field_cancel(&key));
    on!(on_field_blur, |s, key| s.variables_field_blur(&key));

    on!(on_open_menu, |s, menu, arg, x, y, width, end| s
        .open_variables_menu(&menu, &arg, (x, y), width, end));
    on!(on_copy_stylesheet_part, |s, l1, c1, l2, c2| s
        .copy_stylesheet_part((l1, c1), (l2, c2)));
    on!(on_toggle_stylesheet_fold, |s, line| s
        .toggle_stylesheet_fold(line));
    on!(on_menu_pick, |s, id| s.pick_variables_menu(&id));
    on!(on_menu_close, |s| s.close_variables_menu());
    on!(on_menu_hover, |s, index| s.hover_variables_menu(index));
    on_answer!(on_menu_key, |s, text| s.variables_menu_key(&text));

    on!(on_row_press, |s, id, shift, command| s
        .press_variable_row(&id, shift, command));
    on!(on_row_context, |s, id, x, y| s.open_row_menu(&id, x, y));
    on!(on_row_edit, |s, id, mode| s.edit_variable_cell(&id, &mode));
    on_answer!(on_list_key, |s, text, shift, command| s
        .variables_list_key(&text, shift, command));

    on!(on_formula_edited, |s, key, text, caret, how| s
        .formula_edited(&key, &text, caret, &how));
    let weak = Rc::downgrade(shell);
    vars.on_formula_step(move |key, text, caret, forward| {
        weak.upgrade()
            .and_then(|shell| {
                let shell = shell.try_borrow().ok()?;
                Some(shell.formula_step(&key, &text, caret, forward))
            })
            .unwrap_or(-1)
    });
    on!(on_caret_moved, |s, key, text, caret| s
        .formula_caret(&key, &text, caret));
    on_answer!(on_complete_key_pressed, |s, key, what| s
        .completion_key(&key, &what));
    on!(on_complete_pick, |s, index| s.accept_completion(index));

    on!(on_pick_open_for, |s, target, y| s
        .open_variable_binding(&target, y));
    on!(on_pick_open_value, |s, target, x, y| s
        .open_value_picker(&target, x, y));
    on!(on_pick_close, |s| s.close_variable_picker());
    on!(on_pick_search_changed, |s, text| s
        .search_variable_picker(&text));
    on!(on_pick_select, |s, id| s.pick_variable(&id));
    on!(on_pick_detach, |s| s.detach_picked_variable());
    on!(on_pick_create_start, |s| s.start_variable_creation(true));
    on!(on_pick_create, |s| s.create_picked_variable());
    on_answer!(on_pick_key, |s, text| s.variable_picker_key(&text));

    on!(on_mode_menu_toggle, |s, y| s.toggle_mode_menu(y));
    on!(on_mode_menu_close, |s| s.close_mode_menu());
    on!(on_mode_menu_pick_col, |s, id| s.pick_mode_collection(&id));
    on!(on_mode_menu_pick_mode, |s, id| s.pick_layer_mode(&id));
}
