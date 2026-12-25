//! The menus and selects of the dialog, which share one list drawn over it.

use app_design_extras::tokens::css_sync::is_writable_link;
use app_design_extras::tokens::model::group_tree;
use slint::platform::Key;
use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use super::{Focus, Shell, is_key, s_of, t, t_with};
use crate::shell::language::native;
use crate::shell::panels::icon;
use crate::{Vars, VarsMenuItem};

/// `VARIABLE_TYPES` with their icons, as the filter and the create menu list them.
const TYPES: [(&str, &str, &str); 4] = [
    ("COLOR", "color", "palette"),
    ("FLOAT", "number", "hash"),
    ("STRING", "text", "type"),
    ("BOOLEAN", "boolean", "toggle-left"),
];

/// `TOKEN_UNITS`.
const UNITS: [&str; 7] = ["none", "px", "rem", "%", "ms", "s", "deg"];

fn item(id: &str, label: String) -> VarsMenuItem {
    VarsMenuItem {
        id: id.into(),
        label: label.into(),
        ..VarsMenuItem::default()
    }
}

fn with_icon(id: &str, label: String, name: &'static str) -> VarsMenuItem {
    VarsMenuItem {
        icon: icon(name),
        has_icon: true,
        ..item(id, label)
    }
}

fn danger(id: &str, label: String) -> VarsMenuItem {
    VarsMenuItem {
        danger: true,
        ..with_icon(id, label, "trash-2")
    }
}

fn separator() -> VarsMenuItem {
    VarsMenuItem {
        separator: true,
        ..VarsMenuItem::default()
    }
}

fn option(id: &str, label: String, chosen: bool) -> VarsMenuItem {
    VarsMenuItem {
        checkable: true,
        checked: chosen,
        ..item(id, label)
    }
}

impl Shell {
    pub(super) fn open_variables_menu(
        &mut self,
        menu: &str,
        arg: &str,
        at: (f32, f32),
        width: f32,
        end: bool,
    ) {
        self.flush_variable_draft();
        // A select compares its own menu and argument to know that it is open.
        let name = match menu {
            "unit" | "condition" | "import" | "collections" | "shown-mode" => {
                format!("{menu}:{arg}")
            }
            _ if arg.is_empty() => menu.to_owned(),
            _ => format!("{menu}:{arg}"),
        };
        self.vars.borrow_mut().menu = name;
        self.refresh_u4();
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        vars.set_menu_x(at.0);
        vars.set_menu_y(at.1);
        vars.set_menu_width(width);
        vars.set_menu_end(end);
        let items = vars.get_menu_items();
        let current = items
            .iter()
            .position(|item| item.checkable && item.checked)
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1);
        vars.set_menu_current(current);
        vars.set_submenu_current(-1);
    }

    /// The row's menu acts on the selection, which a right click outside of it moves to the row.
    pub(super) fn open_row_menu(&mut self, id: &str, x: f32, y: f32) {
        if !self
            .vars
            .borrow()
            .selected
            .iter()
            .any(|selected| selected == id)
        {
            self.press_variable_row(id, false, false);
        }
        self.open_variables_menu("row", "", (x, y), 232.0, false);
    }

    pub(super) fn close_variables_menu(&mut self) {
        self.vars.borrow_mut().menu.clear();
        self.show_variables_menu();
        if let Some(window) = self.window() {
            self.focus_dialog_again(&window.global::<Vars>());
        }
    }

    pub(super) fn show_variables_menu(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let menu = self.vars.borrow().menu.clone();
        if menu.is_empty() {
            vars.set_menu("".into());
            vars.set_submenu("".into());
            return;
        }
        let items = self.variables_menu_items(&menu);
        vars.set_menu_items(ModelRc::new(VecModel::from(items)));
        vars.set_menu(menu.into());
    }

    fn variables_menu_items(&self, menu: &str) -> Vec<VarsMenuItem> {
        let (name, arg) = menu.split_once(':').unwrap_or((menu, ""));
        let st = self.vars.borrow();
        match name {
            "collection" => vec![danger("delete-collection", t("deleteCollection"))],
            "mode" => {
                let (is_default, modes) = self
                    .read_variables(|app| {
                        app.document
                            .graph()
                            .vars()
                            .collections()
                            .get(&super::js_str(&st.collection))
                            .map(|c| (s_of(&c.default_mode_id) == arg, c.modes.len()))
                    })
                    .flatten()
                    .unwrap_or((true, 1));
                let mut items = vec![with_icon("duplicate-mode", t("duplicateMode"), "copy")];
                if !is_default {
                    items.push(with_icon("default-mode", t("setDefaultMode"), "pin"));
                }
                items.push(separator());
                items.push(VarsMenuItem {
                    disabled: modes <= 1,
                    ..danger("delete-mode", t("deleteMode"))
                });
                items
            }
            "condition" => {
                let current = self
                    .read_variables(|app| {
                        app.document
                            .graph()
                            .vars()
                            .collections()
                            .get(&super::js_str(&st.collection))
                            .and_then(|c| super::actions::condition_of(c, arg).kind)
                    })
                    .flatten()
                    .unwrap_or_else(|| "manual".to_owned());
                super::model::condition_kinds()
                    .map(|kind| option(kind, super::model::condition_label(kind), kind == current))
                    .collect()
            }
            "unit" => {
                let current = window_unit(self);
                std::iter::once(option("auto", t("unitAuto"), current == t("unitAuto")))
                    .chain(UNITS.map(|unit| option(unit, unit.to_owned(), unit == current)))
                    .collect()
            }
            "types" => TYPES
                .iter()
                .map(|(id, label, name)| VarsMenuItem {
                    icon: icon(name),
                    has_icon: true,
                    ..option(
                        id,
                        t(&format!("variableTypes.{label}")),
                        st.types.contains(id),
                    )
                })
                .collect(),
            "create" => TYPES
                .iter()
                .map(|(id, label, name)| VarsMenuItem {
                    hint: t(&format!("variableTypes.{label}Hint")).into(),
                    ..with_icon(id, t(&format!("variableTypes.{label}")), name)
                })
                .collect(),
            "copy" => vec![
                with_icon("css", t("copyAsCSS"), "braces"),
                with_icon("tailwind", t("copyAsTailwindTheme"), "wind"),
                separator(),
                with_icon("export", t("exportDesignTokens"), "file-archive"),
            ],
            "collections" => self
                .read_variables(|app| super::model::live_collections(app.document.graph()))
                .unwrap_or_default()
                .iter()
                .map(|c| {
                    let id = s_of(&c.id);
                    option(&id, s_of(&c.name), id == st.collection)
                })
                .collect(),
            "shown-mode" => self
                .read_variables(|app| {
                    app.document
                        .graph()
                        .vars()
                        .collections()
                        .get(&super::js_str(&st.collection))
                        .map(|c| c.modes.clone())
                })
                .flatten()
                .unwrap_or_default()
                .iter()
                .map(|mode| {
                    let id = s_of(&mode.mode_id);
                    option(&id, s_of(&mode.name), id == st.shown_mode)
                })
                .collect(),
            "row" => {
                let mut items = Vec::new();
                if st.selected.len() == 1 {
                    items.push(with_icon("rename", t("pages.rename"), "pencil"));
                }
                items.push(with_icon("duplicate", t("duplicate"), "copy"));
                items.push(VarsMenuItem {
                    submenu: true,
                    ..with_icon("move", t("moveToGroup"), "folder-input")
                });
                items.push(separator());
                items.push(danger("delete", t("deleteVariables")));
                items
            }
            "more" => {
                let types = with_icon("types", t("filterByType"), "list-filter");
                let sync = with_icon("css-sync", t("cssSync"), "file-code");
                let details = VarsMenuItem {
                    icon: icon("settings-2"),
                    has_icon: true,
                    ..option("details", native("variablesDetails").to_owned(), st.details)
                };
                let size = if st.expanded {
                    with_icon("expand", t("collapse"), "minimize-2")
                } else {
                    with_icon("expand", t("expand"), "maximize-2")
                };
                vec![types, sync, separator(), details, size]
            }
            "css-sync" => {
                drop(st);
                self.css_sync_items()
            }
            "import" => {
                drop(st);
                self.import_choices(arg)
                    .into_iter()
                    .map(|(id, label, chosen)| option(&id, label, chosen))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn css_sync_items(&self) -> Vec<VarsMenuItem> {
        let link = self
            .read_variables(|app| app.token_css.state.link.clone())
            .flatten();
        let mut items = Vec::new();
        if let Some(link) = &link {
            let file = || [("file", link.name.clone())];
            let writable = is_writable_link(link);
            items.push(VarsMenuItem {
                disabled: true,
                heading: true,
                ..item("linked", t_with("variables", "cssLinked", &file()))
            });
            if writable {
                items.push(with_icon(
                    "pull",
                    t_with("variables", "cssPull", &file()),
                    "arrow-down-to-line",
                ));
            }
            items.push(with_icon(
                "push",
                t_with("variables", "cssPush", &file()),
                "arrow-up-from-line",
            ));
            if writable {
                items.push(option("watch", t("cssWatch"), link.watching));
            }
            items.push(separator());
        }
        items.push(with_icon("choose", t("cssImport"), "file-input"));
        if link.is_some() {
            items.push(with_icon("unlink", t("cssUnlink"), "unlink"));
        }
        items
    }

    /// The groups a token can move to, in the row menu's submenu.
    fn show_group_submenu(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let collection = super::js_str(&self.vars.borrow().collection);
        let groups = self
            .read_variables(|app| {
                let graph = app.document.graph();
                let names: Vec<serde_json::Value> = graph
                    .get_variables_for_collection(&collection)
                    .iter()
                    .filter_map(|id| graph.vars().variables().get(id))
                    .filter_map(|variable| {
                        let name = s_of(&variable.name);
                        name.rsplit_once('/')
                            .map(|(path, _)| serde_json::json!({ "path": path, "rows": [] }))
                    })
                    .collect();
                group_tree(&names)
            })
            .unwrap_or_default();
        let mut items = vec![item("group:", t("noGroup"))];
        items.extend(groups.iter().map(|group| {
            let path = group["path"].as_str().unwrap_or_default();
            item(&format!("group:{path}"), path.to_owned())
        }));
        items.push(separator());
        items.push(with_icon("new-group", t("newGroup"), "folder-plus"));
        vars.set_submenu_items(ModelRc::new(VecModel::from(items)));
        vars.set_submenu("move".into());
        vars.set_submenu_current(-1);
    }

    pub(super) fn hover_variables_menu(&mut self, index: i32) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        vars.set_menu_current(index);
        let submenu = usize::try_from(index)
            .ok()
            .and_then(|index| vars.get_menu_items().row_data(index))
            .is_some_and(|item| item.submenu);
        if submenu {
            // Beside its row: the rows above are 36px with their space, a separator 11px.
            let above: f32 = vars
                .get_menu_items()
                .iter()
                .take(usize::try_from(index).unwrap_or(0))
                .map(|item| if item.separator { 11.0 } else { 36.0 })
                .sum();
            vars.set_submenu_y(vars.get_menu_y() + above);
            self.show_group_submenu();
        } else {
            vars.set_submenu("".into());
        }
    }

    pub(super) fn variables_menu_key(&mut self, text: &str) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let vars = window.global::<Vars>();
        if is_key(text, Key::Escape) {
            self.close_variables_menu();
            return true;
        }
        let in_submenu = !vars.get_submenu().is_empty() && vars.get_submenu_current() >= 0;
        let items = if in_submenu {
            vars.get_submenu_items()
        } else {
            vars.get_menu_items()
        };
        let current = if in_submenu {
            vars.get_submenu_current()
        } else {
            vars.get_menu_current()
        };
        let usable: Vec<i32> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.separator && !item.disabled)
            .filter_map(|(index, _)| i32::try_from(index).ok())
            .collect();
        let show = |index: i32| {
            if in_submenu {
                vars.set_submenu_current(index);
            } else {
                vars.set_menu_current(index);
                vars.set_submenu("".into());
            }
        };
        if is_key(text, Key::DownArrow) {
            if let Some(next) = usable
                .iter()
                .find(|index| **index > current)
                .or(usable.last())
            {
                show(*next);
            }
        } else if is_key(text, Key::UpArrow) {
            if let Some(next) = usable
                .iter()
                .rev()
                .find(|index| current < 0 || **index < current)
                .or(usable.first())
            {
                show(*next);
            }
        } else if is_key(text, Key::Home) {
            if let Some(first) = usable.first() {
                show(*first);
            }
        } else if is_key(text, Key::End) {
            if let Some(last) = usable.last() {
                show(*last);
            }
        } else if is_key(text, Key::RightArrow) && !in_submenu {
            self.hover_variables_menu(current);
            if !vars.get_submenu().is_empty() {
                vars.set_submenu_current(0);
            }
        } else if is_key(text, Key::LeftArrow) && in_submenu {
            vars.set_submenu("".into());
            vars.set_submenu_current(-1);
        } else if is_key(text, Key::Return) || text == " " {
            let chosen = usize::try_from(current)
                .ok()
                .and_then(|index| items.row_data(index));
            if let Some(item) = chosen {
                if item.submenu {
                    self.hover_variables_menu(current);
                    vars.set_submenu_current(0);
                } else {
                    self.pick_variables_menu(&item.id);
                }
            }
        }
        true
    }

    pub(super) fn pick_variables_menu(&mut self, id: &str) {
        let menu = self.vars.borrow().menu.clone();
        let (name, arg) = menu.split_once(':').unwrap_or((menu.as_str(), ""));
        if name == "types" {
            // The filter's menu stays open, so several types go in at once.
            {
                let mut st = self.vars.borrow_mut();
                let Some((kind, ..)) = TYPES.iter().find(|(kind, ..)| *kind == id) else {
                    return;
                };
                if let Some(at) = st.types.iter().position(|on| on == kind) {
                    st.types.remove(at);
                } else {
                    st.types.push(kind);
                }
            }
            self.refresh_u4();
            return;
        }
        if name == "row" && id == "move" {
            self.show_group_submenu();
            return;
        }
        if name == "more" && (id == "types" || id == "css-sync") {
            let Some(window) = self.window() else { return };
            let vars = window.global::<Vars>();
            let at = (vars.get_menu_x(), vars.get_menu_y());
            let width = if id == "types" { 220.0 } else { 280.0 };
            self.open_variables_menu(id, "", at, width, true);
            return;
        }
        self.vars.borrow_mut().menu.clear();
        self.show_variables_menu();
        let selected = self.vars.borrow().selected.clone();
        match name {
            "collection" => self.variables_action(id, ""),
            "mode" => self.variables_action(id, arg),
            "create" => self.variables_action("create", id),
            "more" => self.variables_action(id, ""),
            "condition" => self.set_condition_kind(arg, id),
            "unit" => self.set_variable_unit(id),
            "collections" => self.variables_action("collection", id),
            "shown-mode" => id.clone_into(&mut self.vars.borrow_mut().shown_mode),
            "copy" if id == "export" => self.export_design_tokens(),
            "copy" => self.copy_stylesheet(id),
            "css-sync" => self.css_sync_action(id),
            "import" => self.choose_import(arg, id),
            "row" => match id {
                "rename" => self.variables_action("rename-selected", ""),
                "duplicate" => self.duplicate_variables(&selected),
                "delete" => self.delete_variables(&selected),
                "new-group" => {
                    {
                        let mut st = self.vars.borrow_mut();
                        st.grouping = Some(selected);
                        st.detail = Some(super::Detail::Bulk);
                        st.focus = Some(Focus::Field("group".to_owned()));
                    }
                    self.refresh_u4();
                }
                _ => {
                    if let Some(group) = id.strip_prefix("group:") {
                        self.move_variables(&selected, group);
                    }
                }
            },
            _ => {}
        }
        self.refresh_u4();
    }
}

/// The unit the inspector shows for the selected token.
fn window_unit(shell: &Shell) -> String {
    shell
        .window()
        .map(|window| window.global::<Vars>().get_token_unit().to_string())
        .unwrap_or_default()
}
