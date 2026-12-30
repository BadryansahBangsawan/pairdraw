//! The import dialog (`TokenImportDialog.vue`): design token files and a CSS file, what each
//! collection and mode goes into, and what is left out.

use app_design_extras::tokens::css_sync::{apply_plan_with_editor, marker_to_js};
use app_design_extras::tokens::design_tokens::{TokenFile, read_design_token_files};
use app_design_extras::{from_js, to_js};
use core_design_tokens_css::names::is_library_collection;
use core_editor::e9::tokens::{Plan, default_options, plan_js, plan_token_import};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::Collection;
use serde_json::{Value, json};
use slint::ComponentHandle as _;

use super::model::{imported_message, live_collections};
use super::{Shell, js_str, s_of, t, t_with};
use crate::shell::ToastTone;
use crate::shell::dialogs::Ask;
use crate::{Vars, VarsImportRow, VarsPair};

/// The tokens read, and the choices made for them.
pub(super) struct ImportState {
    bundle: JsValue,
    /// The bundle as JSON, which the dialog lists.
    read: Value,
    options: Value,
    /// The tokens come from the linked stylesheet, which the document then records.
    from_css: bool,
    skipped_open: bool,
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn collection_of<'a>(graph: &'a Graph, id: &str) -> Option<&'a Collection> {
    graph.vars().collections().get(&js_str(id))
}

/// Whether a choice names a collection or mode the document no longer has, as after an undo.
fn is_stale(graph: &Graph, options: &Value) -> bool {
    list(options, "collections").iter().any(|choice| {
        let target = &choice["target"];
        if str_of(target, "kind") != "existing" {
            return false;
        }
        let Some(collection) = collection_of(graph, str_of(target, "collectionId")) else {
            return true;
        };
        list(choice, "modes").iter().any(|mode| {
            str_of(mode, "kind") == "existing"
                && !collection
                    .modes
                    .iter()
                    .any(|candidate| s_of(&candidate.mode_id) == str_of(mode, "modeId"))
        })
    })
}

/// Select values: `new`, `skip`, or `existing:<id>`.
fn target_value(target: &Value) -> String {
    match str_of(target, "kind") {
        "existing" => {
            let id = target["collectionId"]
                .as_str()
                .unwrap_or_else(|| str_of(target, "modeId"));
            format!("existing:{id}")
        }
        kind => kind.to_owned(),
    }
}

fn issue_text(issue: &Value) -> String {
    let of = |keys: &[&'static str]| -> Vec<(&'static str, String)> {
        keys.iter()
            .map(|key| {
                let value = &issue[*key];
                let text = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                (*key, text)
            })
            .collect()
    };
    let (key, params) = match str_of(issue, "kind") {
        "invalid-file" => ("importInvalidFile", of(&["file"])),
        "unsupported-css" => ("importUnsupportedCSS", of(&["file", "rule"])),
        "foreign-css-override" => (
            "importForeignCSSOverride",
            of(&["file", "rule", "property"]),
        ),
        _ => ("importMissingFile", of(&["file", "from"])),
    };
    t_with("variables", key, &params)
}

fn reason_text(reason: &str) -> String {
    t(match reason {
        "unsupported-type" => "importReasonUnsupportedType",
        "invalid-value" => "importReasonInvalidValue",
        "type-mismatch" => "importReasonTypeMismatch",
        "missing-alias" => "importReasonMissingAlias",
        "not-added" => "importReasonNotAdded",
        _ => "importReasonMixedTypes",
    })
}

fn plan(graph: &Graph, state: &ImportState) -> Result<Plan, String> {
    plan_token_import(graph, &state.bundle, &to_js(&state.options))
}

fn changes(planned: &Value) -> u64 {
    let count = |key: &str| planned["counts"][key].as_f64().unwrap_or(0.0) as u64;
    count("added") + count("updated")
}

impl Shell {
    /// Files dropped on the window, as the picker's.
    pub(in crate::shell) fn preview_token_paths(&mut self, paths: &[std::path::PathBuf]) {
        let files: Vec<TokenFile> = paths
            .iter()
            .filter_map(|path| token_file(&path.to_string_lossy(), None))
            .collect();
        if !files.is_empty() {
            self.preview_token_files(&files);
        }
    }

    /// Reads design token files and shows what importing them would change.
    fn preview_token_files(&mut self, files: &[TokenFile]) {
        let bundle = read_design_token_files(files).and_then(|sources| {
            let files: Vec<Value> = sources
                .iter()
                .map(|source| json!({ "path": source.path, "text": source.text }))
                .collect();
            design_tokens::port::read_design_tokens(Value::Array(files))
        });
        match bundle {
            Ok(bundle) => self.preview_tokens(marker_to_js(&bundle), false),
            Err(error) => self.variables_failed(&error),
        }
    }

    pub(super) fn preview_tokens(&mut self, bundle: JsValue, from_css: bool) {
        let options = self
            .read_variables(|app| default_options(app.document.graph(), &bundle))
            .unwrap_or_else(|| Err(String::new()));
        match options {
            Ok(options) => {
                self.vars.borrow_mut().import = Some(ImportState {
                    read: from_js(&bundle),
                    options: from_js(&options),
                    bundle,
                    from_css,
                    skipped_open: false,
                });
                self.refresh_u4();
            }
            Err(error) => self.variables_failed(&error),
        }
    }

    pub(super) fn import_action(&mut self, id: &str, _arg: &str) {
        match id {
            "import" => {
                let Some(app) = self.app() else { return };
                self.ask_dialog(Ask::TokenFiles, move |shell, paths| {
                    let files: Vec<TokenFile> = paths
                        .iter()
                        .filter_map(|path| token_file(path, None))
                        .collect();
                    if !files.is_empty() && shell.back_to(&app) {
                        shell.preview_token_files(&files);
                    }
                });
            }
            "import-folder" => {
                let Some(app) = self.app() else { return };
                self.ask_path(Ask::Folder, move |shell, folder| {
                    let mut files = Vec::new();
                    folder_files(std::path::Path::new(&folder), &folder, &mut files);
                    if !files.is_empty() && shell.back_to(&app) {
                        shell.preview_token_files(&files);
                    }
                });
            }
            "import-cancel" => self.drop_token_import(),
            "import-add-missing" => {
                if let Some(import) = &mut self.vars.borrow_mut().import {
                    let on = import.options["addMissing"].as_bool().unwrap_or(true);
                    import.options["addMissing"] = json!(!on);
                }
                self.refresh_import();
            }
            "import-styles" => {
                if let Some(import) = &mut self.vars.borrow_mut().import {
                    let on = import.options["styles"].as_bool().unwrap_or(true);
                    import.options["styles"] = json!(!on);
                }
                self.refresh_import();
            }
            "import-skipped" => {
                if let Some(import) = &mut self.vars.borrow_mut().import {
                    import.skipped_open = !import.skipped_open;
                }
                self.refresh_import();
            }
            "import-apply" => self.import_tokens(),
            _ => {}
        }
    }

    pub(in crate::shell) fn drop_token_import(&mut self) {
        let open = self.vars.borrow_mut().import.take().is_some();
        if open {
            self.refresh_u4();
        }
    }

    /// Imports what the dialog shows, planned again against the document as it is now.
    fn import_tokens(&mut self) {
        let Some(state) = self.vars.borrow_mut().import.take() else {
            return;
        };
        let planned = self
            .read_variables(|app| plan(app.document.graph(), &state))
            .unwrap_or_else(|| Err(String::new()));
        let plan = match planned {
            Ok(plan) => plan,
            Err(error) => {
                self.vars.borrow_mut().import = Some(state);
                return self.variables_failed(&error);
            }
        };
        let count = changes(&from_js(&plan_js(&plan)));
        if count == 0 {
            self.vars.borrow_mut().import = Some(state);
            return;
        }
        let applied = self.edit_variables(|editor, graph| {
            editor.run_batch(graph, &js_str("Import design tokens"), |editor, graph| {
                apply_plan_with_editor(editor, graph, &plan, &mut Vec::new())
            })
        });
        if applied.is_none() {
            return;
        }
        self.toast(
            &imported_message(usize::try_from(count).unwrap_or(usize::MAX)),
            ToastTone::Default,
        );
        if state.from_css {
            self.record_css_link();
        }
        self.refresh_u4();
    }

    /// The choices of one row of the dialog, and which is on.
    pub(super) fn import_choices(&self, row: &str) -> Vec<(String, String, bool)> {
        let st = self.vars.borrow();
        let Some(state) = &st.import else {
            return Vec::new();
        };
        let mut path = row
            .split(':')
            .skip(1)
            .filter_map(|n| n.parse::<usize>().ok());
        let Some(index) = path.next() else {
            return Vec::new();
        };
        let choice = &state.options["collections"][index];
        let mode = path.next();
        let current = target_value(match mode {
            Some(mode) => &choice["modes"][mode],
            None => &choice["target"],
        });
        self.read_variables(|app| {
            let graph = app.document.graph();
            let (new, existing) = match mode {
                None => (
                    t("importNewCollection"),
                    live_collections(graph)
                        .iter()
                        .filter(|collection| !is_library_collection(collection))
                        .map(|c| (s_of(&c.id), s_of(&c.name)))
                        .collect::<Vec<_>>(),
                ),
                Some(_) => (
                    t("importNewMode"),
                    collection_of(graph, str_of(&choice["target"], "collectionId"))
                        .map(|c| {
                            c.modes
                                .iter()
                                .map(|mode| (s_of(&mode.mode_id), s_of(&mode.name)))
                                .collect()
                        })
                        .unwrap_or_default(),
                ),
            };
            std::iter::once(("new".to_owned(), new))
                .chain(
                    existing
                        .into_iter()
                        .map(|(id, name)| (format!("existing:{id}"), name)),
                )
                .chain(std::iter::once(("skip".to_owned(), t("importSkipTarget"))))
                .map(|(id, label)| {
                    let on = id == current;
                    (id, label, on)
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// A row's choice. Picking a collection matches its modes by name again, as the default
    /// choices do.
    pub(super) fn choose_import(&mut self, row: &str, value: &str) {
        let mut path = row
            .split(':')
            .skip(1)
            .filter_map(|n| n.parse::<usize>().ok());
        let Some(index) = path.next() else { return };
        let mode = path.next();
        let existing = value.strip_prefix("existing:");
        let modes: Vec<(String, String)> = existing
            .and_then(|id| {
                self.read_variables(|app| {
                    collection_of(app.document.graph(), id).map(|c| {
                        c.modes
                            .iter()
                            .map(|mode| (s_of(&mode.mode_id), s_of(&mode.name)))
                            .collect()
                    })
                })
                .flatten()
            })
            .unwrap_or_default();
        if let Some(state) = &mut self.vars.borrow_mut().import {
            let source = &state.read["collections"][index];
            let choice = &mut state.options["collections"][index];
            if let Some(mode) = mode {
                choice["modes"][mode] = match (value, existing) {
                    (_, Some(id)) => json!({ "kind": "existing", "modeId": id }),
                    ("skip", _) => json!({ "kind": "skip" }),
                    _ => json!({ "kind": "new", "name": source["modes"][mode]["name"] }),
                };
            } else {
                choice["target"] = match (value, existing) {
                    (_, Some(id)) => json!({ "kind": "existing", "collectionId": id }),
                    ("skip", _) => json!({ "kind": "skip" }),
                    _ => json!({ "kind": "new", "name": source["name"] }),
                };
                choice["modes"] = list(source, "modes")
                    .iter()
                    .map(
                        |mode| match modes.iter().find(|(_, name)| name == str_of(mode, "name")) {
                            Some((id, _)) => json!({ "kind": "existing", "modeId": id }),
                            None => json!({ "kind": "new", "name": mode["name"] }),
                        },
                    )
                    .collect();
            }
        }
    }

    pub(super) fn refresh_import(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let mut st = self.vars.borrow_mut();
        let Some(state) = &mut st.import else {
            vars.set_import_open(false);
            return;
        };
        let planned = self.read_variables(|app| {
            let graph = app.document.graph();
            if is_stale(graph, &state.options)
                && let Ok(options) = default_options(graph, &state.bundle)
            {
                state.options = from_js(&options);
            }
            plan(graph, state).map(|plan| from_js(&plan_js(&plan)))
        });
        let planned = planned.and_then(Result::ok).unwrap_or(Value::Null);
        let collections = list(&state.read, "collections");
        let issues = list(&state.read, "issues");
        let empty = collections.is_empty() && list(&state.read, "composites").is_empty();
        vars.set_import_empty(empty);
        vars.set_import_issues(super::sync(
            vars.get_import_issues(),
            issues
                .iter()
                .map(|issue| issue_text(issue).into())
                .collect(),
        ));
        vars.set_import_missing_files(
            issues
                .iter()
                .any(|issue| str_of(issue, "kind") == "missing-file"),
        );
        let mut rows = Vec::new();
        for (index, collection) in collections.iter().enumerate() {
            let choice = &state.options["collections"][index];
            let name = str_of(collection, "name");
            let mut push = |id: String, target: &Value, name: &str, label: String, is_mode| {
                let value = target_value(target);
                rows.push((id, value, name.to_owned(), label, is_mode));
            };
            push(
                format!("collection:{index}"),
                &choice["target"],
                name,
                name.to_owned(),
                false,
            );
            if str_of(&choice["target"], "kind") == "skip" {
                continue;
            }
            for (at, mode) in list(collection, "modes").iter().enumerate() {
                let mode = str_of(mode, "name");
                push(
                    format!("mode:{index}:{at}"),
                    &choice["modes"][at],
                    mode,
                    format!("{name}: {mode}"),
                    true,
                );
            }
        }
        let skipped = list(&planned, "skipped")
            .iter()
            .map(|entry| VarsPair {
                name: str_of(entry, "name").into(),
                text: reason_text(str_of(entry, "reason")).into(),
            })
            .collect();
        vars.set_import_skipped(super::sync(vars.get_import_skipped(), skipped));
        vars.set_import_skipped_open(state.skipped_open);
        vars.set_import_add_missing(state.options["addMissing"].as_bool().unwrap_or(true));
        // TS makes styles of typography and shadow tokens; the checkbox carries their count.
        let style_count = list(&state.read, "composites")
            .iter()
            .filter(|token| matches!(str_of(token, "type"), "typography" | "shadow"))
            .count();
        vars.set_import_style_count(i32::try_from(style_count).unwrap_or(i32::MAX));
        vars.set_import_styles(state.options["styles"].as_bool().unwrap_or(true));
        vars.set_import_styles_label(
            if style_count == 0 {
                String::new()
            } else {
                t_with(
                    "variables",
                    "importStyles",
                    &[("count", style_count.to_string())],
                )
            }
            .into(),
        );
        let count = |key: &str| planned["counts"][key].as_f64().unwrap_or(0.0).to_string();
        vars.set_import_summary(
            if empty || planned.is_null() {
                String::new()
            } else {
                t_with(
                    "variables",
                    "importSummary",
                    &[
                        ("added", count("added")),
                        ("updated", count("updated")),
                        (
                            "skipped",
                            planned["counts"]["skipped"]
                                .as_f64()
                                .unwrap_or(0.0)
                                .to_string(),
                        ),
                    ],
                )
            }
            .into(),
        );
        vars.set_import_ready(changes(&planned) > 0);
        drop(st);
        let rows = rows
            .into_iter()
            .map(|(id, value, name, label, is_mode)| VarsImportRow {
                choice: self
                    .import_choices(&id)
                    .into_iter()
                    .find(|(choice, ..)| *choice == value)
                    .map(|(_, label, _)| label)
                    .unwrap_or_default()
                    .into(),
                id: id.into(),
                name: name.into(),
                label: label.into(),
                is_mode,
            })
            .collect();
        vars.set_import_rows(super::sync(vars.get_import_rows(), rows));
        vars.set_import_open(true);
    }
}

/// A picked file; one that cannot be read is left out, as the picker offers nothing for it.
fn token_file(path: &str, root: Option<&str>) -> Option<TokenFile> {
    let bytes = std::fs::read(path).ok()?;
    let name = std::path::Path::new(path)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    let relative_path = root
        .and_then(|root| {
            let parent = std::path::Path::new(root).parent()?;
            let relative = std::path::Path::new(path).strip_prefix(parent).ok()?;
            Some(relative.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    Some(TokenFile {
        name,
        relative_path,
        bytes,
    })
}

/// Every token file of a folder, by path, with its path from the folder.
fn folder_files(folder: &std::path::Path, root: &str, files: &mut Vec<TokenFile>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            folder_files(&path, root, files);
        } else if path.extension().is_some_and(|ext| {
            ["json", "tokens", "zip"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        }) && let Some(file) = token_file(&path.to_string_lossy(), Some(root))
        {
            files.push(file);
        }
    }
}
