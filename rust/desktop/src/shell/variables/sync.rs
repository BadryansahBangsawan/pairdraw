//! Tokens in code: the linked stylesheet (`TokenCSSSyncMenu.vue`), what differs from it
//! (`useTokenCSSDrift.ts`, `TokenSyncReviewDialog.vue`), and copying or exporting the tokens.

use std::collections::HashMap;
use std::path::Path;

use app_design_extras::report::Notices;
use app_design_extras::tokens::copy::{NoticeLevel, TokenCopyHost, copy_tokens, issue_subject};
use app_design_extras::tokens::css_expression::css_expression_preview;
use app_design_extras::tokens::css_sync::{
    TokenCSSPush, TokenCssHost, TokenCssLink, TokenCssState, apply_token_css_review, disk_changed,
    is_writable_link, link_from_file, push_token_css, read_token_css, record_token_css_link,
    restore_token_css_link, resync_token_css, set_token_css_link, token_css_drift, token_drift_key,
    unlink_token_css, watch_token_css,
};
use app_design_extras::tokens::design_tokens::{TokenArchiveHost, export_design_token_archive};
use app_design_extras::tokens::locations::TokenSourceLocation;
use core_editor::Editor;
use scene_graph::scene::Graph;
use serde_json::Value;
use slint::ComponentHandle as _;

use super::css_eval::{Viewport, computed};
use super::model::imported_message;
use super::{Shell, locale, t, t_with};
use crate::services::FileWatcher;
use crate::shell::ToastTone;
use crate::shell::dialogs::Ask;
use crate::storage::LocalStorage;
use crate::{App, Vars, VarsPair, VarsReviewRow};

/// A change this soon after the document's own write is that write (`RECENT_WRITE_MS`).
const RECENT_WRITE_MS: f64 = 1000.0;

/// The kind a row shows when a variable differs in several modes: the one most in need of a choice.
const PRIORITY: [&str; 6] = ["conflict", "canvas", "deleted", "missing", "code", "added"];

/// The stylesheet a document follows.
#[derive(Default)]
pub struct TokenCssSession {
    pub state: TokenCssState,
    watcher: Option<FileWatcher>,
    /// The link the document recorded was looked for once.
    restored: bool,
}

/// The sides picked in the review, by drift key.
#[derive(Default)]
pub(super) struct ReviewState {
    choices: HashMap<String, String>,
}

/// What the stylesheet link needs of this computer.
struct Host<'a> {
    storage: &'a mut LocalStorage,
    watcher: &'a mut Option<FileWatcher>,
    document_path: Option<String>,
    said: Said,
}

/// What an action on the link leaves for the shell, once nothing is borrowed.
#[derive(Default)]
struct Said {
    notices: Vec<(NoticeLevel, String)>,
    /// A stylesheet that cannot be written in place, and its name: the person says where a copy goes.
    copy: Option<(String, String)>,
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}

/// `randomHex(12)`.
fn new_link_id() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("{:012x}", hash >> 16)
}

fn location_name(key: &str) -> String {
    format!("pairdraw:token-source:{key}")
}

impl TokenCssHost for Host<'_> {
    fn now(&self) -> f64 {
        now()
    }

    fn document_file_path(&self) -> Option<String> {
        self.document_path.clone()
    }

    fn read_path(&mut self, path: &str) -> Result<String, String> {
        std::fs::read(path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|error| format!("{path}: {error}"))
    }

    fn write_path(&mut self, path: &str, text: &str) -> Result<(), String> {
        std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))
    }

    fn read_handle(&mut self, handle: &str) -> Result<String, String> {
        self.read_path(handle)
    }

    fn write_handle(&mut self, handle: &str, text: &str) -> Result<(), String> {
        self.write_path(handle, text)
    }

    // A browser grants file handles; the desktop app keeps paths.
    fn can_read_handle(&mut self, _handle: &str) -> bool {
        false
    }

    fn download(&mut self, text: &str, name: &str) -> Result<(), String> {
        self.said.copy = Some((text.to_owned(), name.to_owned()));
        Ok(())
    }

    fn read_location(&mut self, key: &str) -> Option<TokenSourceLocation> {
        serde_json::from_str(&self.storage.get(&location_name(key))?).ok()
    }

    fn write_location(&mut self, location: TokenSourceLocation) {
        if let Ok(json) = serde_json::to_string(&location) {
            self.storage.set(&location_name(&location.key), &json);
        }
    }

    fn forget_location(&mut self, key: &str) {
        self.storage.remove(&location_name(key));
    }

    fn has_tab(&self) -> bool {
        true
    }

    fn resolve_expression(
        &mut self,
        css: &str,
        unit: &str,
        tokens: &[(String, String)],
    ) -> Option<f64> {
        let viewport = Viewport {
            width: 1280.0,
            height: 800.0,
        };
        let mut measure = |property: &str, css: &str, variables: &[(String, String)]| {
            computed(property, css, variables, viewport)
        };
        css_expression_preview(css, unit, tokens, &mut measure).map(|preview| preview.value)
    }

    fn start_watcher(&mut self, link: &TokenCssLink, _generation: u64) -> Result<(), String> {
        *self.watcher = match &link.path {
            Some(path) => Some(FileWatcher::start(Path::new(path))?),
            None => None,
        };
        Ok(())
    }

    fn stop_watcher(&mut self) {
        *self.watcher = None;
    }

    fn notice(&mut self, level: NoticeLevel, message: &str) {
        self.said.notices.push((level, message.to_owned()));
    }
}

/// Runs `run` on a document's stylesheet link; what it has to say comes back with its result.
fn with_host<'a, T>(
    app: &'a mut App,
    storage: &'a mut LocalStorage,
    run: impl FnOnce(&mut Editor, &mut Graph, &mut TokenCssState, &mut Host<'a>) -> T,
) -> (T, Said) {
    let document_path = app.path.clone();
    let App {
        document,
        editor,
        token_css,
        ..
    } = app;
    let mut host = Host {
        storage,
        watcher: &mut token_css.watcher,
        document_path,
        said: Said::default(),
    };
    let result = run(
        editor,
        document.graph_mut(),
        &mut token_css.state,
        &mut host,
    );
    (result, host.said)
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// What each kind of drift is called, in the table's marks and the review alike.
pub(super) fn drift_label(kind: &str) -> String {
    t(match kind {
        "code" => "syncChangedInCode",
        "canvas" => "syncChangedOnCanvas",
        "conflict" => "syncChangedInBoth",
        "added" => "syncNewInCode",
        "missing" => "syncNoLongerInCode",
        _ => "syncDeletedOnCanvas",
    })
}

/// How each variable differs from the linked stylesheet, by variable id.
pub(super) fn drift_by_variable(drift: &[Value]) -> HashMap<String, &'static str> {
    let mut kinds: HashMap<String, usize> = HashMap::new();
    for entry in drift {
        let id = str_of(entry, "variableId");
        let Some(rank) = PRIORITY
            .iter()
            .position(|kind| *kind == str_of(entry, "kind"))
            .filter(|_| !id.is_empty())
        else {
            continue;
        };
        kinds
            .entry(id.to_owned())
            .and_modify(|shown| *shown = rank.min(*shown))
            .or_insert(rank);
    }
    kinds
        .into_iter()
        .map(|(id, rank)| (id, PRIORITY[rank]))
        .collect()
}

/// Tokens a person picks a side for: changed or deleted on the canvas, or changed on both sides.
fn needs_choice(entry: &Value) -> bool {
    matches!(str_of(entry, "kind"), "conflict" | "canvas" | "deleted")
}

impl ReviewState {
    /// Code is the source of truth for a conflict; an edit or a deletion made on the canvas is kept.
    fn choice(&self, entry: &Value) -> String {
        self.choices
            .get(&token_drift_key(entry))
            .cloned()
            .unwrap_or_else(|| {
                if str_of(entry, "kind") == "conflict" {
                    "code"
                } else {
                    "canvas"
                }
                .to_owned()
            })
    }
}

/// The text from one line and column to another, columns counted in characters.
fn text_between(text: &str, from: (i32, i32), to: (i32, i32)) -> String {
    let index = |n: i32| usize::try_from(n).unwrap_or_default();
    let mut out = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if at < index(from.0) || at > index(to.0) {
            continue;
        }
        let start = if at == index(from.0) {
            index(from.1)
        } else {
            0
        };
        let end = if at == index(to.0) {
            index(to.1)
        } else {
            usize::MAX
        };
        out.push(
            line.chars()
                .enumerate()
                .filter(|(column, _)| (start..end).contains(column))
                .map(|(_, c)| c)
                .collect::<String>(),
        );
    }
    out.join("\n")
}

impl Shell {
    /// Runs an action on the active document's link; a failure says why.
    fn with_css<T>(
        &mut self,
        run: impl FnOnce(
            &mut Editor,
            &mut Graph,
            &mut TokenCssState,
            &mut Host<'_>,
        ) -> Result<T, String>,
    ) -> Option<T> {
        self.with_css_copy(run).map(|(value, _)| value)
    }

    /// [`Shell::with_css`], with the copy that has no place yet.
    fn with_css_copy<T>(
        &mut self,
        run: impl FnOnce(
            &mut Editor,
            &mut Graph,
            &mut TokenCssState,
            &mut Host<'_>,
        ) -> Result<T, String>,
    ) -> Option<(T, Option<(String, String)>)> {
        let app = self.app()?;
        let (result, said) = {
            let mut app = app.borrow_mut();
            let mut workspace = self.workspace.borrow_mut();
            with_host(&mut app, &mut workspace.storage, run)
        };
        self.show_notices(said.notices);
        match result {
            Ok(value) => Some((value, said.copy)),
            Err(error) => {
                self.variables_failed(&error);
                None
            }
        }
    }

    fn show_notices(&mut self, notices: Vec<(NoticeLevel, String)>) {
        for (level, message) in notices {
            self.toast(
                &message,
                match level {
                    NoticeLevel::Info => ToastTone::Default,
                    NoticeLevel::Warning => ToastTone::Warning,
                    NoticeLevel::Error => ToastTone::Error,
                },
            );
        }
    }

    /// Compares the document with the linked stylesheet again while the dialog is open. With
    /// `reread` the file is read again.
    pub(super) fn refresh_token_drift(&mut self, reread: bool) {
        if !self.vars.borrow().open {
            return;
        }
        let Some(app) = self.app() else { return };
        self.restore_css_link(&app);
        let drift = {
            let mut app = app.borrow_mut();
            let mut workspace = self.workspace.borrow_mut();
            with_host(&mut app, &mut workspace.storage, |_, graph, state, host| {
                token_css_drift(graph, state, host, reread)
            })
            .0
        };
        // A file that cannot be read shows no status, as the TypeScript logs and goes on.
        self.vars.borrow_mut().drift = drift.ok().flatten();
    }

    /// Follows the stylesheet the document recorded, once per opened document.
    fn restore_css_link(&self, app: &std::rc::Rc<std::cell::RefCell<App>>) {
        let mut app = app.borrow_mut();
        if std::mem::replace(&mut app.token_css.restored, true) {
            return;
        }
        let mut workspace = self.workspace.borrow_mut();
        // A stylesheet that moved leaves the document without a link, as if it had none.
        let _ = with_host(&mut app, &mut workspace.storage, |_, graph, state, host| {
            restore_token_css_link(graph, state, host)
        });
    }

    /// Pulls a watched stylesheet that changed on disk.
    pub(in crate::shell) fn poll_token_css(&mut self, app: &std::rc::Rc<std::cell::RefCell<App>>) {
        self.restore_css_link(app);
        let changed = {
            let app = app.borrow();
            let css = &app.token_css;
            css.watcher
                .as_ref()
                .is_some_and(|watcher| !watcher.drain().is_empty() && watcher.path().exists())
                && now() - css.state.last_write >= RECENT_WRITE_MS
        };
        if !changed {
            return;
        }
        let (result, said) = {
            let mut app = app.borrow_mut();
            let mut workspace = self.workspace.borrow_mut();
            with_host(
                &mut app,
                &mut workspace.storage,
                |editor, graph, state, host| disk_changed(editor, graph, state, host, &locale()),
            )
        };
        self.show_notices(said.notices);
        if let Err(error) = result {
            self.variables_failed(&error);
        }
        self.refresh_token_drift(true);
        self.after_panel_edit();
    }

    pub(super) fn record_css_link(&mut self) {
        self.with_css(|editor, graph, state, host| {
            record_token_css_link(editor, graph, state, host)
        });
        self.refresh_token_drift(true);
        self.after_panel_edit();
    }

    fn css_file_name(&self) -> String {
        self.read_variables(|app| {
            app.token_css
                .state
                .link
                .as_ref()
                .map(|link| link.name.clone())
        })
        .flatten()
        .unwrap_or_default()
    }

    pub(super) fn css_sync_action(&mut self, id: &str) {
        let file = self.css_file_name();
        let nothing = || nothing_new(&file);
        match id {
            "choose" => self.choose_css_file(),
            "pull" => {
                let Some(Some(result)) = self.with_css(|editor, graph, state, host| {
                    resync_token_css(editor, graph, state, host)
                }) else {
                    return;
                };
                self.refresh_token_drift(false);
                self.after_panel_edit();
                if result.applied > 0 {
                    self.toast(&imported_message(result.applied), ToastTone::Default);
                } else if result.review.is_empty() {
                    self.toast(&nothing(), ToastTone::Default);
                }
                // What only a person can decide opens for review.
                if !result.review.is_empty() {
                    self.open_token_review();
                }
            }
            "push" => self.push_css(file),
            "watch" => {
                let watching = self
                    .read_variables(|app| {
                        app.token_css
                            .state
                            .link
                            .as_ref()
                            .is_some_and(|link| link.watching && is_writable_link(link))
                    })
                    .unwrap_or(false);
                self.with_css(|_, graph, state, host| {
                    watch_token_css(graph, state, host, !watching)
                });
            }
            "unlink" => {
                self.with_css(|editor, graph, state, host| {
                    unlink_token_css(editor, graph, state, host)
                });
                self.refresh_token_drift(false);
                self.after_panel_edit();
            }
            _ => {}
        }
    }

    /// Writes the variables into the stylesheet, or into a copy where the person says.
    fn push_css(&mut self, file: String) {
        let Some(app) = self.app() else { return };
        let before = app.borrow().token_css.state.link.clone();
        let Some((Some(result), copy)) = self
            .with_css_copy(|editor, graph, state, host| push_token_css(editor, graph, state, host))
        else {
            return;
        };
        let Some((text, name)) = copy else {
            return self.css_pushed(&file, &result);
        };
        let ask = Ask::Export {
            name,
            label: "CSS".to_owned(),
            extension: "css".to_owned(),
        };
        self.ask_dialog(ask, move |shell, answer| {
            if let Some(path) = answer.first()
                && let Err(error) = std::fs::write(path, text)
            {
                app.borrow_mut().token_css.state.link = before;
                return shell.variables_failed(&format!("{path}: {error}"));
            }
            if shell.back_to(&app) {
                shell.css_pushed(&file, &result);
            }
        });
    }

    fn css_pushed(&mut self, file: &str, result: &TokenCSSPush) {
        self.refresh_token_drift(false);
        self.after_panel_edit();
        let counts = [
            ("file", file.to_owned()),
            ("updated", result.updated.to_string()),
            ("added", result.added.to_string()),
        ];
        let message = if result.updated == 0 && result.added == 0 {
            nothing_new(file)
        } else if result.in_place {
            t_with("variables", "cssPushed", &counts)
        } else {
            t_with("variables", "cssPushedCopy", &counts)
        };
        self.toast(&message, ToastTone::Default);
        let mut names: Vec<String> = Vec::new();
        self.read_variables(|app| {
            for issue in &result.issues {
                let name = issue_subject(app.document.graph(), issue);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        });
        if !names.is_empty() {
            self.toast(
                &t_with(
                    "notifications",
                    "tokensLeftOut",
                    &[("names", names.join(", "))],
                ),
                ToastTone::Warning,
            );
        }
    }

    fn choose_css_file(&mut self) {
        let Some(app) = self.app() else { return };
        self.ask_path(Ask::Css, move |shell, path| {
            if shell.back_to(&app) {
                shell.link_css_file(path);
            }
        });
    }

    fn link_css_file(&mut self, path: String) {
        let name = Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bundle = self.with_css(|_, graph, state, host| {
            let text = host.read_path(&path)?;
            let mut link = link_from_file(&new_link_id(), &name, &text);
            link.path = Some(path.clone());
            set_token_css_link(state, host, Some(link.clone()));
            read_token_css(graph, &link, host)
        });
        self.refresh_token_drift(false);
        if let Some(bundle) = bundle {
            self.preview_tokens(bundle, true);
        }
        self.refresh_u4();
    }

    pub(super) fn open_token_review(&mut self) {
        self.vars.borrow_mut().review = Some(ReviewState::default());
        self.refresh_u4();
    }

    pub(super) fn review_action(&mut self, id: &str, arg: &str) {
        match id {
            "review-cancel" => self.vars.borrow_mut().review = None,
            "review-code" | "review-canvas" | "review-skip" => {
                if let Some(review) = &mut self.vars.borrow_mut().review {
                    review
                        .choices
                        .insert(arg.to_owned(), id.trim_start_matches("review-").to_owned());
                }
            }
            "review-all" => {
                let mut st = self.vars.borrow_mut();
                let keys: Vec<String> = st
                    .drift
                    .iter()
                    .flatten()
                    .filter(|entry| needs_choice(entry))
                    .map(token_drift_key)
                    .collect();
                if let Some(review) = &mut st.review {
                    review.choices = keys.into_iter().map(|key| (key, arg.to_owned())).collect();
                }
            }
            "review-apply" => {
                let picked: Vec<(String, String)> = {
                    let st = self.vars.borrow();
                    let Some(review) = &st.review else { return };
                    st.drift
                        .iter()
                        .flatten()
                        .filter(|entry| needs_choice(entry))
                        .map(|entry| (token_drift_key(entry), review.choice(entry)))
                        // A skipped token is left for the next sync to report.
                        .filter(|(_, choice)| choice != "skip")
                        .collect()
                };
                let result = self.with_css(|editor, graph, state, host| {
                    apply_token_css_review(editor, graph, state, host, &picked)
                });
                let Some(result) = result else { return };
                if let Some(result) = result
                    && result.applied > 0
                {
                    self.toast(&imported_message(result.applied), ToastTone::Default);
                }
                self.vars.borrow_mut().review = None;
                self.refresh_token_drift(false);
                self.after_panel_edit();
                return;
            }
            _ => {}
        }
        self.refresh_u4();
    }

    pub(super) fn refresh_review(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<Vars>();
        let st = self.vars.borrow();
        let Some(review) = &st.review else {
            vars.set_review_open(false);
            vars.set_review_incoming_open(false);
            vars.set_review_missing_open(false);
            return;
        };
        let drift = st.drift.as_deref().unwrap_or_default();
        vars.set_review_title(
            t_with(
                "variables",
                "syncReviewTitle",
                &[("file", self.css_file_name())],
            )
            .into(),
        );
        let rows = drift
            .iter()
            .filter(|entry| needs_choice(entry))
            .map(|entry| {
                let color = |side: &str| {
                    let text = str_of(entry, side);
                    text.starts_with('#')
                        .then(|| crate::shell::u4::parse_hex_color(text))
                        .flatten()
                };
                let (code, canvas) = (color("code"), color("canvas"));
                VarsReviewRow {
                    kind_label: drift_label(str_of(entry, "kind")).into(),
                    code_is_color: code.is_some(),
                    code_color: code
                        .map(|color| super::slint_color(&color))
                        .unwrap_or_default(),
                    canvas_is_color: canvas.is_some(),
                    canvas_color: canvas
                        .map(|color| super::slint_color(&color))
                        .unwrap_or_default(),
                    key: token_drift_key(entry).into(),
                    name: str_of(entry, "variable").into(),
                    mode: str_of(entry, "mode").into(),
                    kind: str_of(entry, "kind").into(),
                    code: str_of(entry, "code").into(),
                    canvas: str_of(entry, "canvas").into(),
                    choice: review.choice(entry).into(),
                }
            })
            .collect();
        vars.set_review_rows(super::sync(vars.get_review_rows(), rows));
        let pairs = |kinds: &[&str]| {
            drift
                .iter()
                .filter(|entry| kinds.contains(&str_of(entry, "kind")))
                .map(|entry| VarsPair {
                    name: str_of(entry, "variable").into(),
                    text: drift_label(str_of(entry, "kind")).into(),
                })
                .collect::<Vec<_>>()
        };
        vars.set_review_incoming(super::sync(
            vars.get_review_incoming(),
            pairs(&["code", "added"]),
        ));
        vars.set_review_missing(super::sync(vars.get_review_missing(), pairs(&["missing"])));
        vars.set_review_open(true);
    }

    pub(super) fn copy_stylesheet(&mut self, format: &str) {
        let Some(app) = self.app() else { return };
        let mut host = CopyHost {
            clipboard: &mut *self.u6.os_clipboard,
            notices: Vec::new(),
        };
        let result = copy_tokens(app.borrow().document.graph(), format, &locale(), &mut host);
        let notices = host.notices;
        self.show_notices(notices);
        if let Err(error) = result {
            self.variables_failed(&error);
        }
    }

    /// Copies the part of the stylesheet that is selected.
    pub(super) fn copy_stylesheet_part(&mut self, from: (i32, i32), to: (i32, i32)) {
        let Some(window) = self.window() else { return };
        let text = window.global::<Vars>().get_stylesheet().to_string();
        let place = |(line, column): (i32, i32)| {
            let st = self.vars.borrow();
            let place = usize::try_from(line)
                .ok()
                .and_then(|line| st.stylesheet_places.get(line));
            place.map_or((i32::MAX, 0), |place| place.source(column))
        };
        let part = text_between(&text, place(from), place(to));
        if !part.is_empty()
            && let Err(error) = self.u6.os_clipboard.write_text(&part)
        {
            self.variables_failed(&error.message);
        }
    }

    pub(super) fn export_design_tokens(&mut self) {
        let Some(app) = self.app() else { return };
        let mut host = ExportHost::default();
        let result = {
            let app = app.borrow();
            export_design_token_archive(
                app.document.graph(),
                &locale(),
                &app.document_name(),
                &mut host,
            )
        };
        if let Err(error) = result {
            self.show_notices(host.notices);
            return self.variables_failed(&error);
        }
        let Some((ask, data)) = host.file else { return };
        self.ask_dialog(ask, move |shell, answer| {
            if let Some(path) = answer.first()
                && let Err(error) = std::fs::write(path, data)
            {
                return shell.variables_failed(&format!("{path}: {error}"));
            }
            shell.show_notices(host.notices);
        });
    }
}

/// Nothing differs between the variables and the stylesheet `file`.
fn nothing_new(file: &str) -> String {
    t_with("variables", "cssPushNothing", &[("file", file.to_owned())])
}

struct CopyHost<'a> {
    clipboard: &'a mut dyn app_clipboard::OsClipboard,
    notices: Vec<(NoticeLevel, String)>,
}

impl TokenCopyHost for CopyHost<'_> {
    fn copy_pending_text(&mut self, text: &str, format_label: Option<&str>) -> Result<(), String> {
        if text.is_empty() {
            return Err("No variables could be written as CSS".to_owned());
        }
        self.clipboard
            .write_text(text)
            .map_err(|error| error.message)?;
        self.notices.push((
            NoticeLevel::Info,
            t_with(
                "notifications",
                "copiedAs",
                &[("format", format_label.unwrap_or_default().to_owned())],
            ),
        ));
        Ok(())
    }

    fn notice(&mut self, level: NoticeLevel, message: &str) {
        self.notices.push((level, message.to_owned()));
    }
}

#[derive(Default)]
struct ExportHost {
    /// What goes into the file, and what the person is asked for it.
    file: Option<(Ask, Vec<u8>)>,
    notices: Vec<(NoticeLevel, String)>,
}

impl TokenArchiveHost for ExportHost {
    fn save_exported_file(
        &mut self,
        data: &[u8],
        name: &str,
        label: &str,
        extension: &str,
        _mime: &str,
    ) -> Result<(), String> {
        let ask = Ask::Export {
            name: name.to_owned(),
            label: label.to_owned(),
            extension: extension.to_owned(),
        };
        self.file = Some((ask, data.to_vec()));
        Ok(())
    }
}

impl Notices for ExportHost {
    fn info(&mut self, message: &str) {
        self.notices.push((NoticeLevel::Info, message.to_owned()));
    }

    fn warning(&mut self, message: &str) {
        self.notices
            .push((NoticeLevel::Warning, message.to_owned()));
    }

    fn error(&mut self, message: &str) {
        self.notices.push((NoticeLevel::Error, message.to_owned()));
    }
}
