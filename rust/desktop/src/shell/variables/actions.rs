//! What the dialog's controls do: buttons, fields, list selection, dragging and the keyboard.

use app_design_extras::tokens::conditions::{
    ModeCondition, change_condition_kind, mode_condition_css, parse_mode_condition,
};
use app_design_extras::tokens::model::{
    mode_condition_placeholder, name_in_group, parse_token_value_text, reordered_variable_ids,
};
use core_design_tokens_css::names::{css_name_code_syntax, explicit_css_name};
use core_editor::Editor;
use core_editor::e7::TokenFields;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{Color, Field, JsString, Record};
use slint::platform::Key;

use super::super::reorder::destination_index;
use super::complete::Completion;
use super::{CellEdit, Detail, Draft, Focus, Shell, is_key, js_str, random_id, s_of, t, t_with};

/// The value a new variable starts with in every mode.
fn first_value(type_: VarType) -> VarValue {
    match type_ {
        VarType::Color => VarValue::Color(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }),
        VarType::Float => VarValue::Num(0.0),
        VarType::String => VarValue::Str(JsString::default()),
        VarType::Boolean => VarValue::Bool(false),
    }
}

/// A variable with one value in every mode of its collection.
pub(super) fn new_variable(
    collection: &Collection,
    type_: VarType,
    name: &str,
    value: &VarValue,
) -> Variable {
    Variable {
        id: js_str(&random_id("var")),
        name: js_str(name),
        type_,
        collection_id: collection.id.clone(),
        values_by_mode: Record(
            collection
                .modes
                .iter()
                .map(|mode| (mode.mode_id.clone(), value.clone()))
                .collect(),
        ),
        description: JsString::default(),
        hidden_from_publishing: false,
        deleted: Field::Absent,
        rest: Vec::new(),
    }
}

pub(super) fn new_collection(name: &str) -> Collection {
    Collection {
        id: js_str(&random_id("col")),
        name: js_str(name),
        modes: vec![Mode {
            mode_id: js_str("default"),
            name: js_str("Mode 1"),
            condition: Field::Absent,
            sort_position: Field::Absent,
        }],
        default_mode_id: js_str("default"),
        variable_ids: Vec::new(),
        deleted: Field::Absent,
        rest: Vec::new(),
    }
}

/// A member of a variable the graph keeps as it is.
pub(super) fn rest<'a>(variable: &'a Variable, key: &str) -> Option<&'a JsValue> {
    variable
        .rest
        .iter()
        .find(|(name, _)| s_of(name) == key)
        .map(|(_, value)| value)
}

pub(super) fn scopes_of(variable: &Variable) -> Vec<String> {
    match rest(variable, "scopes") {
        Some(JsValue::Array(list)) => list
            .iter()
            .filter_map(|item| match item {
                JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `isModeAttributeName`: an attribute a selector can name as it is.
pub(super) fn is_attribute_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 100
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The CSS name typed, without the `--` the field shows, also when `--name` or `var(--name)` is
/// pasted.
pub(super) fn typed_css_name(text: &str) -> String {
    let text = text.trim();
    dom_css_tokens::parse_css_name(text).unwrap_or_else(|| text.to_owned())
}

pub(super) fn css_name_is_valid(name: &str) -> bool {
    name.is_empty() || core_token_stylesheet::validator_name(name)
}

fn var_type(name: &str) -> Option<VarType> {
    match name {
        "COLOR" => Some(VarType::Color),
        "FLOAT" => Some(VarType::Float),
        "STRING" => Some(VarType::String),
        "BOOLEAN" => Some(VarType::Boolean),
        _ => None,
    }
}

fn token_fields(key: &'static str, value: Option<JsValue>) -> TokenFields {
    TokenFields {
        fields: vec![(key, value)],
        description: None,
        hidden: None,
    }
}

impl Shell {
    /// The collection the panel shows.
    fn shown_collection(&self) -> Option<Collection> {
        let id = js_str(&self.vars.borrow().collection);
        self.read_variables(|app| app.document.graph().vars().collections().get(&id).cloned())
            .flatten()
            .filter(|collection| !collection.is_deleted())
    }

    pub(super) fn variable(&self, id: &str) -> Option<Variable> {
        self.read_variables(|app| {
            app.document
                .graph()
                .vars()
                .variables()
                .get(&js_str(id))
                .cloned()
        })
        .flatten()
    }

    fn acted_on(&self) -> Vec<String> {
        let st = self.vars.borrow();
        st.bulk().map_or_else(|| st.selected.clone(), <[_]>::to_vec)
    }

    pub(in crate::shell) fn variables_action(&mut self, id: &str, arg: &str) {
        // What is still typed in a field is part of the document before anything else happens.
        if id != "import-skipped" {
            self.flush_variable_draft();
        }
        if !matches!(id, "pick-color") && self.vars.borrow().open && self.color_target_is_variable()
        {
            self.picker_close();
        }
        match id {
            "close" => return self.close_variables_dialog(),
            "expand" => {
                let mut st = self.vars.borrow_mut();
                st.expanded = !st.expanded;
            }
            "details" => {
                let mut st = self.vars.borrow_mut();
                st.details = !st.details;
            }
            "show-used" => return self.show_variable_layers(),
            "collection" => self.show_collection(arg),
            "add-collection" => {
                let collection = new_collection("New collection");
                let id = s_of(&collection.id);
                self.edit_variables(|editor, g| editor.add_collection(g, collection));
                self.show_collection(&id);
            }
            "delete-collection" => {
                let id = js_str(&self.vars.borrow().collection);
                self.edit_variables(|editor, g| editor.remove_collection(g, &id));
            }
            "group-all" => self.vars.borrow_mut().group = None,
            "group" => self.vars.borrow_mut().group = Some(arg.to_owned()),
            "detail" => {
                let mut st = self.vars.borrow_mut();
                st.detail = Some(if arg == "stylesheet" {
                    Detail::Stylesheet
                } else {
                    Detail::Collection
                });
            }
            "back" => {
                let mut st = self.vars.borrow_mut();
                st.close_detail();
                st.focus = Some(Focus::List);
            }
            "create" => self.create_variable_of(arg),
            "delete-selected" => {
                let ids = self.acted_on();
                self.delete_variables(&ids);
            }
            "duplicate-selected" => {
                let ids = self.acted_on();
                self.duplicate_variables(&ids);
            }
            "move-group" => {
                let (ids, group) = {
                    let st = self.vars.borrow();
                    (
                        st.bulk().map(<[_]>::to_vec).unwrap_or_default(),
                        st.bulk_group.clone(),
                    )
                };
                let group: Vec<&str> = group
                    .split('/')
                    .map(str::trim)
                    .filter(|segment| !segment.is_empty())
                    .collect();
                if group.is_empty() {
                    return;
                }
                self.move_variables(&ids, &group.join("/"));
            }
            "add-mode" => {
                let id = js_str(&self.vars.borrow().collection);
                self.edit_variables(|editor, g| editor.add_mode(g, &id, None));
            }
            "duplicate-mode" => self.edit_mode(arg, |editor, g, collection, mode| {
                editor.duplicate_mode(g, collection, mode).map(|_| ())
            }),
            "default-mode" => self.edit_mode(arg, |editor, g, collection, mode| {
                editor.set_default_mode(g, collection, mode)
            }),
            "delete-mode" => self.edit_mode(arg, |editor, g, collection, mode| {
                editor.remove_mode(g, collection, mode)
            }),
            "use-formula" => {
                let mut st = self.vars.borrow_mut();
                st.writing_formula.insert(arg.to_owned());
                st.focus = Some(Focus::Field(format!("formula:{arg}")));
            }
            "toggle-expression" => self.toggle_expression(arg),
            "toggle-value" => self.toggle_boolean(arg),
            "pick-color" => return self.pick_variable_color(arg),
            "scope" => self.toggle_scope(arg),
            "hidden" => {
                let id = self.edited_id();
                if let Some(variable) = self.variable(&id) {
                    let hidden = !variable.hidden_from_publishing;
                    self.edit_variables(|editor, g| {
                        editor.update_variable_token(
                            g,
                            &variable.id,
                            TokenFields {
                                fields: Vec::new(),
                                description: None,
                                hidden: Some(hidden),
                            },
                        )
                    });
                }
            }
            "rename-selected" => {
                let id = self.edited_id();
                return self.edit_variable_cell(&id, "");
            }
            "review" => return self.open_token_review(),
            _ if id.starts_with("import") => return self.import_action(id, arg),
            _ if id.starts_with("review-") => return self.review_action(id, arg),
            _ => return,
        }
        self.refresh_u4();
    }

    /// Selects the layers that follow the variable, on the shown page or on the first that has some, and leaves
    /// the table so they can be seen.
    fn show_variable_layers(&mut self) {
        let id = js_str(&self.edited_id());
        let shown = self.with_app(|app| {
            let graph = app.document.graph();
            let current = app.editor.state.current_page_id.clone();
            let Some((page, layers)) = super::uses::on_one_page(graph, &id, &current) else {
                return Ok(());
            };
            if page != current {
                app.switch_page(&page)?;
            }
            app.editor.select(app.document.graph(), &layers, false)
        });
        if let Some(Err(error)) = shown {
            self.variables_failed(&error);
            return;
        }
        self.close_variables_dialog();
        self.dispatch("view.zoomSelection");
        self.after_panel_edit();
    }

    pub(super) fn edited_id(&self) -> String {
        self.vars.borrow().edited().unwrap_or_default().to_owned()
    }

    pub(super) fn show_collection(&mut self, id: &str) {
        let mut st = self.vars.borrow_mut();
        if st.collection == id {
            return;
        }
        id.clone_into(&mut st.collection);
        st.group = None;
        st.anchor = None;
        st.current = None;
        st.scroll_reset();
        st.close_detail();
    }

    fn edit_mode(
        &mut self,
        mode: &str,
        run: impl FnOnce(&mut Editor, &mut Graph, &JsString, &JsString) -> Result<(), String>,
    ) {
        let collection = js_str(&self.vars.borrow().collection);
        let mode = js_str(mode);
        self.edit_variables(|editor, g| run(editor, g, &collection, &mode));
    }

    /// A new token is selected, with nothing hiding it, and its name opens for editing.
    fn create_variable_of(&mut self, type_: &str) {
        let (Some(type_), Some(collection)) = (var_type(type_), self.shown_collection()) else {
            return;
        };
        let name = match type_ {
            VarType::Color => "New color",
            VarType::Float => "New number",
            VarType::String => "New text",
            VarType::Boolean => "New boolean",
        };
        let variable = new_variable(&collection, type_, name, &first_value(type_));
        let id = s_of(&variable.id);
        {
            let mut st = self.vars.borrow_mut();
            st.clear_filters();
            // Open before the edit shows the list, or the closing menu gives the dialog the
            // keyboard and the name field loses it.
            st.cell = Some(CellEdit {
                id: id.clone(),
                mode: String::new(),
                text: name.to_owned(),
            });
        }
        if self
            .edit_variables(|editor, g| editor.add_variable(g, variable))
            .is_none()
        {
            self.vars.borrow_mut().cell = None;
            return;
        }
        {
            let mut st = self.vars.borrow_mut();
            st.select(vec![id.clone()]);
            st.anchor = Some(id.clone());
            st.current = Some(id.clone());
            st.reveal = Some(id.clone());
        }
        self.edit_variable_cell(&id, "");
    }

    pub(super) fn delete_variables(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let ids: Vec<JsString> = ids.iter().map(|id| js_str(id)).collect();
        self.edit_variables(|editor, g| {
            editor.run_batch(g, &js_str("Delete variables"), |editor, g| {
                for id in &ids {
                    editor.remove_variable(g, id)?;
                }
                Ok(())
            })
        });
        let mut st = self.vars.borrow_mut();
        st.close_detail();
        st.focus = Some(Focus::List);
        drop(st);
        self.refresh_u4();
    }

    /// Copies each token after its original and selects the copies.
    pub(super) fn duplicate_variables(&mut self, ids: &[String]) {
        let named: Vec<(JsString, JsString)> = ids
            .iter()
            .filter_map(|id| self.variable(id))
            .map(|variable| {
                let name = t_with(
                    "variables",
                    "duplicateName",
                    &[("name", s_of(&variable.name))],
                );
                (variable.id, js_str(&name))
            })
            .collect();
        let copies = self.edit_variables(|editor, g| {
            editor.run_batch(g, &js_str("Duplicate variables"), |editor, g| {
                let mut copies = Vec::new();
                for (id, name) in &named {
                    copies.extend(editor.duplicate_variable(g, id, name)?);
                }
                Ok(copies)
            })
        });
        if let Some(copies) = copies {
            let ids: Vec<String> = copies.iter().map(s_of).collect();
            let mut st = self.vars.borrow_mut();
            st.anchor = ids.last().cloned();
            st.current = ids.last().cloned();
            st.select(ids);
        }
        self.refresh_u4();
    }

    /// The list follows tokens into their new group when it is narrowed to one.
    pub(super) fn move_variables(&mut self, ids: &[String], group: &str) {
        let renamed: Vec<(JsString, JsString)> = ids
            .iter()
            .filter_map(|id| self.variable(id))
            .filter_map(|variable| {
                let name = s_of(&variable.name);
                let moved = name_in_group(&name, group);
                (moved != name).then(|| (variable.id, js_str(&moved)))
            })
            .collect();
        {
            let mut st = self.vars.borrow_mut();
            if st.group.is_some() {
                st.group = (!group.is_empty()).then(|| group.to_owned());
            }
            st.grouping = None;
            st.bulk_group.clear();
            st.focus = Some(Focus::List);
        }
        self.edit_variables(|editor, g| {
            editor.run_batch(g, &js_str("Move variables to group"), |editor, g| {
                for (id, name) in &renamed {
                    editor.rename_variable(g, id, name)?;
                }
                Ok(())
            })
        });
    }

    fn toggle_scope(&mut self, scope: &str) {
        let Some(variable) = self.variable(&self.edited_id()) else {
            return;
        };
        let mut scopes = scopes_of(&variable);
        let on = !scopes.iter().any(|current| current == scope);
        scopes.retain(|current| current != "ALL_SCOPES" && current != scope);
        if on {
            scopes.push(scope.to_owned());
        }
        let value = (!scopes.is_empty())
            .then(|| JsValue::Array(scopes.iter().map(|s| JsValue::string(s)).collect()));
        self.edit_variables(|editor, g| {
            editor.update_variable_token(g, &variable.id, token_fields("scopes", value))
        });
    }

    fn toggle_boolean(&mut self, mode: &str) {
        let id = self.edited_id();
        let Some(variable) = self.variable(&id) else {
            return;
        };
        let on = matches!(
            variable.values_by_mode.get(mode),
            Some(VarValue::Bool(true))
        );
        self.set_variable_value(&id, mode, VarValue::Bool(!on));
    }

    pub(super) fn set_variable_value(&mut self, id: &str, mode: &str, value: VarValue) {
        let (id, mode) = (js_str(id), js_str(mode));
        self.edit_variables(|editor, g| editor.update_variable_value(g, &id, &mode, value, None));
    }

    pub(super) fn set_variable_unit(&mut self, unit: &str) {
        let id = js_str(&self.edited_id());
        let value = (unit != "auto").then(|| JsValue::string(unit));
        self.edit_variables(|editor, g| {
            editor.update_variable_token(g, &id, token_fields("unit", value))
        });
    }

    pub(super) fn set_condition_kind(&mut self, mode: &str, kind: &str) {
        let Some(collection) = self.shown_collection() else {
            return;
        };
        let current = condition_of(&collection, mode);
        let Ok(next) = change_condition_kind(&current, kind) else {
            return;
        };
        let blank = next
            .css
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty);
        // Custom CSS starts from what the mode writes now, the attribute selector when manual.
        let next = if kind == "custom" && blank {
            ModeCondition::custom(
                &mode_condition_placeholder(&collection, mode).unwrap_or_default(),
            )
        } else {
            next
        };
        self.save_condition(&collection, mode, &next);
    }

    fn save_condition(&mut self, collection: &Collection, mode: &str, next: &ModeCondition) {
        let css = mode_condition_css(next).ok().flatten().unwrap_or_default();
        let saved = saved_condition(collection, mode);
        if css == saved {
            return;
        }
        let (id, mode, css) = (collection.id.clone(), js_str(mode), js_str(&css));
        self.edit_variables(|editor, g| editor.set_mode_condition(g, &id, &mode, Some(&css)));
    }

    // --- Fields --------------------------------------------------------------------------------

    /// What a field edits: the token inspected, or the collection shown.
    fn field_subject(&self, key: &str) -> String {
        let st = self.vars.borrow();
        let of_collection =
            matches!(key, "collection-name" | "attribute") || key.starts_with("mode-");
        if of_collection {
            st.collection.clone()
        } else if key == "cell" {
            st.cell
                .as_ref()
                .map(|cell| format!("{}\n{}", cell.id, cell.mode))
                .unwrap_or_default()
        } else {
            st.edited().unwrap_or_default().to_owned()
        }
    }

    /// What a field holds that is not saved.
    pub(super) fn field_draft(&self, key: &str) -> Option<Draft> {
        let subject = self.field_subject(key);
        let st = self.vars.borrow();
        st.draft
            .iter()
            .chain(&st.held)
            .find(|draft| draft.key == key && draft.subject == subject)
            .cloned()
    }

    pub(super) fn draft_text(&self, key: &str) -> Option<String> {
        self.field_draft(key).map(|draft| draft.text)
    }

    pub(super) fn variables_field_edited(&mut self, key: &str, text: &str) {
        match key {
            "search" => {
                text.clone_into(&mut self.vars.borrow_mut().search);
                self.refresh_u4();
                return;
            }
            "group" => {
                text.trim()
                    .clone_into(&mut self.vars.borrow_mut().bulk_group);
                self.show_bulk_group();
                return;
            }
            _ => {}
        }
        let subject = self.field_subject(key);
        {
            let mut st = self.vars.borrow_mut();
            let next = Draft {
                key: key.to_owned(),
                text: text.to_owned(),
                subject,
                error: None,
            };
            st.held.retain(|held| held.key != key);
            if let Some(refused) = st.draft.replace(next)
                && refused.key != key
                && refused.error.is_some()
            {
                st.held.push(refused);
            }
        }
        // A name CSS cannot take says so while it is typed.
        self.show_name_problems();
    }

    /// Enter: commits the field and hands the keyboard back to the list, so undo reaches the
    /// document. A value the field refuses keeps the focus, so it can be corrected.
    pub(super) fn variables_field_accept(&mut self, key: &str, text: &str) {
        if key == "group" {
            self.variables_action("move-group", "");
            return;
        }
        if self.vars.borrow().draft.is_none() && key == "cell" {
            self.end_cell_edit();
        }
        // Enter on a formula that was only opened leaves it, as committing it would.
        if let Some(mode) = key.strip_prefix("formula:")
            && self.vars.borrow().draft.is_none()
        {
            self.leave_formula(mode);
        }
        if let Some(mode) = key.strip_prefix("expression:")
            && text.trim().is_empty()
        {
            self.commit_expression(mode, "");
        }
        if self.flush_variable_draft() {
            self.vars.borrow_mut().focus = Some(Focus::List);
        }
        self.refresh_u4();
    }

    /// Escape puts the saved value back.
    pub(super) fn variables_field_cancel(&mut self, key: &str) {
        {
            let mut st = self.vars.borrow_mut();
            st.draft = None;
            st.held.retain(|held| held.key != key);
            st.completion = Completion::default();
            if key == "cell" {
                st.cell = None;
            }
            if let Some(mode) = key.strip_prefix("formula:") {
                st.writing_formula.remove(mode);
            }
            if key.starts_with("expression:") {
                st.adding_expression = None;
            }
            if key == "group" {
                st.grouping = None;
                st.bulk_group.clear();
            }
            st.focus = Some(Focus::List);
        }
        self.reset_variable_fields();
        self.refresh_u4();
    }

    pub(super) fn variables_field_blur(&mut self, key: &str) {
        let (same, picking, cell) = {
            let st = self.vars.borrow();
            (
                st.draft.as_ref().is_some_and(|draft| draft.key == key),
                st.picker.as_ref().is_some_and(|picker| {
                    picker.in_dialog
                        && (key.starts_with("formula:") || key.starts_with("expression:"))
                }),
                key == "cell" && st.cell.is_some(),
            )
        };
        if self.vars.borrow().completion.key == key {
            self.vars.borrow_mut().completion = Completion::default();
        }
        if picking {
            // The variable goes in at the caret; the text is committed when it is done.
            return;
        }
        if same {
            self.flush_variable_draft();
        } else if cell {
            self.end_cell_edit();
        } else if let Some(mode) = key.strip_prefix("formula:") {
            self.leave_formula(mode);
        } else if let Some(mode) = key.strip_prefix("expression:") {
            let mut st = self.vars.borrow_mut();
            if st.adding_expression.as_deref() == Some(mode) {
                st.adding_expression = None;
            }
        } else {
            return;
        }
        self.refresh_u4();
    }

    fn leave_formula(&mut self, mode: &str) {
        let literal = self
            .variable(&self.edited_id())
            .is_some_and(|variable| super::formula::is_literal(variable.values_by_mode.get(mode)));
        if literal {
            self.vars.borrow_mut().writing_formula.remove(mode);
        }
    }

    fn end_cell_edit(&mut self) {
        let mut st = self.vars.borrow_mut();
        st.cell = None;
        st.focus = Some(Focus::List);
    }

    /// Commits what is typed in a field; whether it was taken. Text a field refuses stays in it
    /// with the reason.
    pub(super) fn flush_variable_draft(&mut self) -> bool {
        let Some(draft) = self.vars.borrow_mut().draft.take() else {
            return true;
        };
        let refused = draft.error.is_some();
        match if refused {
            draft.error.clone()
        } else {
            self.commit_draft(&draft)
        } {
            None => {
                {
                    let mut st = self.vars.borrow_mut();
                    st.held.clear();
                    if st.completion.key == draft.key {
                        st.completion = Completion::default();
                    }
                }
                self.reset_variable_fields();
                true
            }
            Some(error) => {
                self.vars.borrow_mut().draft = Some(Draft {
                    error: Some(error),
                    ..draft
                });
                self.refresh_u4();
                false
            }
        }
    }

    /// Commits one field; the reason when its text is refused.
    fn commit_draft(&mut self, draft: &Draft) -> Option<String> {
        let (key, text, subject) = (draft.key.as_str(), draft.text.as_str(), &draft.subject);
        let id = js_str(subject);
        let trimmed = text.trim();
        match key {
            "collection-name" => {
                let current = self.collection(subject).map(|c| s_of(&c.name));
                if !trimmed.is_empty() && current.is_some_and(|name| name != trimmed) {
                    self.edit_variables(|e, g| e.rename_collection(g, &id, &js_str(trimmed)));
                }
            }
            "attribute" => {
                if !trimmed.is_empty() && !is_attribute_name(trimmed) {
                    return Some(t("modeAttributeInvalid"));
                }
                let current = self
                    .collection(subject)
                    .map(|c| super::model::collection_text(&c, "modeAttribute"));
                if current.is_some_and(|name| name != trimmed) {
                    self.edit_variables(|e, g| {
                        e.set_mode_attribute(g, &id, Some(&js_str(trimmed)))
                    });
                }
            }
            "token-name" => {
                let current = self.variable(subject).map(|v| s_of(&v.name));
                if !trimmed.is_empty() && current.is_some_and(|name| name != trimmed) {
                    self.edit_variables(|e, g| e.rename_variable(g, &id, &js_str(trimmed)));
                }
            }
            "css-name" => {
                let name = typed_css_name(text);
                if !css_name_is_valid(&name) {
                    return Some(t("cssNameInvalid"));
                }
                self.commit_css_name(subject, &name);
            }
            "description" => {
                let current = self.variable(subject).map(|v| s_of(&v.description));
                if current.is_some_and(|description| description != text) {
                    let fields = TokenFields {
                        fields: Vec::new(),
                        description: Some(Some(js_str(text))),
                        hidden: None,
                    };
                    self.edit_variables(|e, g| e.update_variable_token(g, &id, fields));
                }
            }
            "cell" => self.commit_cell(subject, text),
            _ => {
                let (kind, mode) = key.split_once(':').unwrap_or((key, ""));
                match kind {
                    "mode-name" => {
                        let current = self.collection(subject).and_then(|c| {
                            c.modes
                                .iter()
                                .find(|m| s_of(&m.mode_id) == mode)
                                .map(|m| s_of(&m.name))
                        });
                        if !trimmed.is_empty() && current.is_some_and(|name| name != trimmed) {
                            self.edit_variables(|e, g| {
                                e.rename_mode(g, &id, &js_str(mode), &js_str(trimmed))
                            });
                        }
                    }
                    "mode-width" => {
                        let width = js_value::ops::string_to_number(
                            &text.encode_utf16().collect::<Vec<_>>(),
                        );
                        if let Some(collection) = self.collection(subject)
                            && width.is_finite()
                            && width > 0.0
                        {
                            let current = condition_of(&collection, mode);
                            if let (Some(kind), true) = (&current.kind, current.width.is_some()) {
                                let next = ModeCondition::from_width(kind, width);
                                self.save_condition(&collection, mode, &next);
                            }
                        }
                    }
                    "mode-css" => {
                        if let Some(collection) = self.collection(subject) {
                            self.save_condition(&collection, mode, &ModeCondition::custom(text));
                        }
                    }
                    "value" => self.commit_control(subject, mode, text),
                    "formula" => return self.commit_formula(subject, mode, text),
                    "expression" => {
                        if let Some(error) = self.expression_problem(subject, trimmed) {
                            return Some(error);
                        }
                        self.commit_expression_of(subject, mode, trimmed);
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn collection(&self, id: &str) -> Option<Collection> {
        self.read_variables(|app| {
            app.document
                .graph()
                .vars()
                .collections()
                .get(&js_str(id))
                .cloned()
        })
        .flatten()
    }

    fn commit_css_name(&mut self, id: &str, name: &str) {
        let Some(variable) = self.variable(id) else {
            return;
        };
        if name == explicit_css_name(&variable).unwrap_or_default() {
            return;
        }
        let mut syntax = match rest(&variable, "codeSyntax") {
            Some(JsValue::Object(current)) => current.clone(),
            _ => JsObject::new(),
        };
        syntax.insert(
            "WEB",
            if name.is_empty() {
                JsValue::Undefined
            } else {
                JsValue::string(&css_name_code_syntax(name))
            },
        );
        self.edit_variables(|editor, g| {
            editor.update_variable_token(
                g,
                &variable.id,
                token_fields("codeSyntax", Some(JsValue::Object(syntax))),
            )
        });
    }

    /// A text or color control's own field.
    fn commit_control(&mut self, id: &str, mode: &str, text: &str) {
        let Some(variable) = self.variable(id) else {
            return;
        };
        let current = variable.values_by_mode.get(mode);
        let next = match variable.type_ {
            VarType::String => VarValue::Str(js_str(text)),
            VarType::Color => {
                let Some(mut color) = crate::shell::u4::parse_hex_color(text) else {
                    return;
                };
                if let Some(VarValue::Color(current)) = current
                    && text.trim().trim_start_matches('#').len() < 8
                {
                    color.a = current.a;
                }
                VarValue::Color(color)
            }
            _ => return,
        };
        if current != Some(&next) {
            self.set_variable_value(id, mode, next);
        }
    }

    pub(super) fn commit_expression(&mut self, mode: &str, css: &str) {
        let id = self.edited_id();
        self.commit_expression_of(&id, mode, css);
    }

    /// An expression replaces a mode's value in CSS alone; the canvas keeps drawing the value. It
    /// records a plain number, so a number edited elsewhere later shows it no longer applies.
    fn commit_expression_of(&mut self, id: &str, mode: &str, css: &str) {
        self.vars.borrow_mut().adding_expression = None;
        let Some(variable) = self.variable(id) else {
            return;
        };
        if css == super::model::expression_of(&variable, mode).unwrap_or_default() {
            return;
        }
        let mut expressions = JsObject::new();
        if let Some(JsValue::Object(current)) = rest(&variable, "expressions") {
            for (key, value) in current.iter() {
                if String::from_utf16_lossy(key) != mode {
                    expressions.insert(&String::from_utf16_lossy(key), value.clone());
                }
            }
        }
        let mut count = expressions.iter().count();
        if !css.is_empty() {
            let mut expression = JsObject::new();
            expression.insert("css", JsValue::string(css));
            if let Some(VarValue::Num(number)) = variable.values_by_mode.get(mode) {
                expression.insert("resolved", JsValue::Number(*number));
            }
            expressions.insert(mode, JsValue::Object(expression));
            count += 1;
        }
        let value = (count > 0).then_some(JsValue::Object(expressions));
        self.edit_variables(|editor, g| {
            editor.update_variable_token(g, &variable.id, token_fields("expressions", value))
        });
    }

    /// One button adds a CSS expression, focusing its field, and removes the one there is.
    fn toggle_expression(&mut self, mode: &str) {
        let shown = self.vars.borrow().adding_expression.as_deref() == Some(mode)
            || self
                .variable(&self.edited_id())
                .is_some_and(|v| super::model::expression_of(&v, mode).is_some());
        if shown {
            self.vars.borrow_mut().draft = None;
            self.commit_expression(mode, "");
        } else {
            let mut st = self.vars.borrow_mut();
            st.adding_expression = Some(mode.to_owned());
            st.focus = Some(Focus::Field(format!("expression:{mode}")));
        }
    }

    // --- List ----------------------------------------------------------------------------------

    /// Numbers and text edit in place; colors, booleans and aliases use the inspector instead.
    pub(super) fn edit_variable_cell(&mut self, id: &str, mode: &str) {
        self.flush_variable_draft();
        let Some(variable) = self.variable(id) else {
            return;
        };
        let text = if mode.is_empty() {
            let name = s_of(&variable.name);
            name.rsplit('/').next().unwrap_or_default().to_owned()
        } else {
            let value = variable.values_by_mode.get(mode);
            let editable = matches!(variable.type_, VarType::Float | VarType::String)
                && (value.is_none() || super::formula::is_literal(value));
            if !editable {
                return;
            }
            app_design_extras::tokens::model::token_value_text(&variable, value)
        };
        self.vars.borrow_mut().cell = Some(CellEdit {
            id: id.to_owned(),
            mode: mode.to_owned(),
            text,
        });
        self.refresh_u4();
    }

    fn commit_cell(&mut self, subject: &str, text: &str) {
        self.vars.borrow_mut().cell = None;
        let Some((id, mode)) = subject.split_once('\n') else {
            return;
        };
        let Some(variable) = self.variable(id) else {
            return;
        };
        if mode.is_empty() {
            let label = text.trim();
            let name = s_of(&variable.name);
            let path = name.rfind('/').map_or("", |at| &name[..=at]);
            let next = format!("{path}{label}");
            if !label.is_empty() && next != name {
                self.edit_variables(|e, g| e.rename_variable(g, &variable.id, &js_str(&next)));
            }
        } else if let Some(value) = parse_token_value_text(&variable, text)
            && Some(&value) != variable.values_by_mode.get(mode)
        {
            self.set_variable_value(id, mode, value);
        }
    }

    /// Cmd or Ctrl adds or removes a token, Shift selects the range from the last click, and a
    /// plain click selects just one.
    pub(super) fn press_variable_row(&mut self, id: &str, shift: bool, command: bool) {
        self.flush_variable_draft();
        {
            let mut st = self.vars.borrow_mut();
            if st.cell.is_some() {
                st.cell = None;
            }
            st.current = Some(id.to_owned());
            if command {
                let mut ids = st.selected.clone();
                if let Some(at) = ids.iter().position(|selected| selected == id) {
                    ids.remove(at);
                } else {
                    ids.push(id.to_owned());
                }
                st.anchor = Some(id.to_owned());
                st.select(ids);
            } else if shift && st.anchor.is_some() {
                st.select_to(id);
            } else {
                st.anchor = Some(id.to_owned());
                st.select(vec![id.to_owned()]);
            }
        }
        if self.color_target_is_variable() {
            self.picker_close();
        }
        self.refresh_u4();
    }

    pub(super) fn variables_list_key(&mut self, text: &str, shift: bool, command: bool) -> bool {
        if self.vars.borrow().cell.is_some() {
            return false;
        }
        if is_key(text, Key::Delete) || is_key(text, Key::Backspace) {
            let ids = self.vars.borrow().selected.clone();
            if ids.is_empty() {
                return false;
            }
            self.delete_variables(&ids);
            return true;
        }
        let mut st = self.vars.borrow_mut();
        let ids: Vec<String> = st.rows.iter().map(|row| row.id.clone()).collect();
        if ids.is_empty() {
            return false;
        }
        if command && text.eq_ignore_ascii_case("a") {
            st.current = ids.last().cloned();
            st.select(ids);
            drop(st);
            self.refresh_u4();
            return true;
        }
        let at = st
            .current
            .as_ref()
            .and_then(|current| ids.iter().position(|id| id == current));
        let last = ids.len() - 1;
        let next = if is_key(text, Key::DownArrow) {
            at.map_or(0, |at| (at + 1).min(last))
        } else if is_key(text, Key::UpArrow) {
            at.map_or(last, |at| at.saturating_sub(1))
        } else if is_key(text, Key::Home) || is_key(text, Key::PageUp) {
            0
        } else if is_key(text, Key::End) || is_key(text, Key::PageDown) {
            last
        } else if is_key(text, Key::Return) || text == " " {
            let Some(at) = at else { return false };
            if command {
                return false;
            }
            let id = ids[at].clone();
            st.anchor = Some(id.clone());
            st.select(vec![id]);
            drop(st);
            self.refresh_u4();
            return true;
        } else {
            return false;
        };
        let id = ids[next].clone();
        st.current = Some(id.clone());
        st.reveal = Some(id.clone());
        if shift && st.anchor.is_some() {
            st.select_to(&id);
        }
        drop(st);
        self.refresh_u4();
        true
    }

    // --- Dragging ------------------------------------------------------------------------------

    /// A row dropped before or after another (`src/shell/reorder.rs`).
    pub(in crate::shell) fn reorder_variable(&mut self, id: &str, target: &str, before: bool) {
        let visible: Vec<String> = self
            .vars
            .borrow()
            .rows
            .iter()
            .map(|row| row.id.clone())
            .collect();
        let at = |id: &str| visible.iter().position(|row| row == id);
        let (Some(from), Some(over), Some(collection)) =
            (at(id), at(target), self.shown_collection())
        else {
            return;
        };
        let to = destination_index(from, over, before);
        if to == from {
            return;
        }
        let order: Vec<String> = collection.variable_ids.iter().map(s_of).collect();
        let next: Vec<JsString> = reordered_variable_ids(&order, &visible, id, to)
            .iter()
            .map(|id| js_str(id))
            .collect();
        self.edit_variables(|editor, g| editor.set_variable_order(g, &collection.id, &next));
    }
}

impl super::VarsState {
    /// Selects from the last plain click to `id`, over the rows on screen.
    fn select_to(&mut self, id: &str) {
        let at = |wanted: &str| self.rows.iter().position(|row| row.id == wanted);
        let Some((from, to)) = self.anchor.as_deref().and_then(at).zip(at(id)) else {
            return;
        };
        let ids = self.rows[from.min(to)..=from.max(to)]
            .iter()
            .map(|row| row.id.clone())
            .collect();
        self.select(ids);
    }

    fn scroll_reset(&mut self) {
        self.reveal = Some(String::new());
    }
}

pub(super) fn saved_condition(collection: &Collection, mode: &str) -> String {
    collection
        .modes
        .iter()
        .find(|candidate| s_of(&candidate.mode_id) == mode)
        .and_then(|mode| mode.condition.value().map(s_of))
        .unwrap_or_default()
}

pub(super) fn condition_of(collection: &Collection, mode: &str) -> ModeCondition {
    let saved = saved_condition(collection, mode);
    parse_mode_condition((!saved.is_empty()).then_some(saved.as_str()))
}
