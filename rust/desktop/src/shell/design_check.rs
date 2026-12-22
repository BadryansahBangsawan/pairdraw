//! The design check panel (`components/design-check`, `app/editor/design-check`): the linter's
//! issues of the page, the selection or the whole document by rule, their fixes, and the rules
//! that are on. A hovered issue marks its layer on the canvas.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use app_design_extras::design_check::format::{
    DesignCheckMessages, IssueSwatch, issue_action, issue_allowance, issue_detail, issue_swatch,
    rule_help, rule_title,
};
use app_design_extras::design_check::issues::{
    group_issues_by_rule, highlight_for_issue, issues_within, to_design_issues,
};
use app_design_extras::design_check::session::parse_lint_fix_requests;
use core_editor::e7::fixes::apply_lint_fixes;
use core_editor::e7::lint::{LintOptions, lint, read_config};
use pairdraw_renderer::overlays::state::DesignIssueHighlight;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, Val};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::layer_icons::row_icon;
use super::panels::{layer_icon, slint_color, sync_rows};
use super::u4::parse_hex_color;
use super::{Shell, ToastTone, text_or};
use crate::{
    App, CheckFilterData, CheckGroupData, CheckIssueData, CheckLabels, CheckMenuItemData,
    DesignCheck, MainWindow, Panels,
};

/// `DESIGN_CHECK_PRESETS`, each with its message.
const PRESETS: [(&str, &str, &str); 3] = [
    ("recommended", "presetRecommended", "Recommended"),
    ("strict", "presetStrict", "Strict"),
    ("accessibility", "presetAccessibility", "Accessibility"),
];
/// `DESIGN_ISSUE_SEVERITIES`, each with its message.
const SEVERITIES: [(&str, &str, &str); 3] = [
    ("error", "errors", "Errors"),
    ("warning", "warnings", "Warnings"),
    ("info", "suggestions", "Suggestions"),
];
/// `ROW_PAGE`: the rows an open group shows at first.
const ROW_PAGE: usize = 50;
/// `MORE_ROWS`: how many each "Show more" adds.
const MORE_ROWS: usize = ROW_PAGE * 4;

/// What the panel lists and how. The issues stay as they are while only the listing changes.
#[derive(Default)]
pub struct DesignCheckUiState {
    /// The scope that is not the page: "selection" or "document".
    scope: Option<String>,
    /// The severities that are left out.
    muted: HashSet<String>,
    open: BTreeMap<String, bool>,
    limits: BTreeMap<String, usize>,
    /// The page the limits are for.
    page: String,
    issues: Vec<Value>,
    /// The hovered issue.
    hovered: Option<String>,
    /// The document state last checked, or about to be, while the panel is hidden.
    checked: String,
}

fn message(key: &str, fallback: &str) -> String {
    text_or("designCheck", key, fallback)
}

fn text_at<'a>(issue: &'a Value, key: &str) -> &'a str {
    issue.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// `checkPage`: the page's issues under the preset, without the rules that are off.
fn check_page(graph: &Graph, preset: &str, disabled: &[String], page: &JsString) -> Vec<Value> {
    let rules: serde_json::Map<String, Value> = disabled
        .iter()
        .map(|rule| (rule.clone(), json!("off")))
        .collect();
    let config = json!({ "extends": preset, "rules": rules }).to_string();
    let units: Vec<u16> = config.encode_utf16().collect();
    let mut options = LintOptions {
        root_ids: vec![page.clone()],
        ..LintOptions::default()
    };
    let Some(config) = js_json::parse(&units) else {
        return Vec::new();
    };
    if read_config(Val::revive(config), &mut options).is_err() {
        return Vec::new();
    }
    let report: Value = lint(graph, &options)
        .ok()
        .and_then(|report| serde_json::from_str(&report).ok())
        .unwrap_or_default();
    let messages = report["messages"].as_array().cloned().unwrap_or_default();
    to_design_issues(&messages, &page.spelled())
}

/// `isHidden(graph, nodeId)`: the layer or one around it is switched off.
fn is_hidden(graph: &Graph, id: &JsString) -> bool {
    let mut at = Some(id.clone());
    while let Some(node) = at.as_ref().and_then(|id| graph.node(id)) {
        if node.visible.value() == Some(&false) {
            return true;
        }
        at = node.parent_id.value().cloned().flatten();
    }
    false
}

/// `issueRowView(issue, context)`: the issue with its layer as it is now.
fn issue_row(
    app: &App,
    issue: &Value,
    messages: &DesignCheckMessages,
    remembers: bool,
) -> CheckIssueData {
    let graph = app.document.graph();
    let id = JsString::from(text_at(issue, "nodeId"));
    let node = graph.node(&id);
    let color = |text: &str| {
        parse_hex_color(text)
            .map(|color| slint_color(&color, 1.0))
            .unwrap_or_default()
    };
    let (swatch, paint, ink) = match issue_swatch(issue) {
        Some(IssueSwatch::Color { color: paint }) => {
            ("color", color(&paint), slint::Color::default())
        }
        Some(IssueSwatch::Contrast {
            foreground,
            background,
        }) => ("contrast", color(&background), color(&foreground)),
        None => ("", slint::Color::default(), slint::Color::default()),
    };
    let action = node
        .and_then(|_| issue_action(issue, messages).ok())
        .flatten();
    let page = text_at(issue, "pageId");
    let page = (page != app.editor.state.current_page_id.spelled()).then(|| {
        let name = graph
            .node(&JsString::from(page))
            .and_then(|page| page.name.value())
            .map(JsString::spelled)
            .unwrap_or_default();
        message("onPage", "On {page}").replace("{page}", &name)
    });
    // Only a document with a memory can allow a value.
    let allow = node
        .filter(|_| remembers)
        .and_then(|_| issue_allowance(issue))
        .map(|allowance| {
            let value = match &allowance.value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            text_or("designMemory", "allow", "Allow {value}").replace("{value}", &value)
        });
    CheckIssueData {
        id: text_at(issue, "id").into(),
        icon: node.map_or_else(|| layer_icon("frame").unwrap_or_default(), row_icon),
        name: node
            .and_then(|node| node.name.value())
            .map_or_else(|| text_at(issue, "nodeName").to_owned(), JsString::spelled)
            .into(),
        missing: node.is_none(),
        selected: app.editor.state.selected_ids.contains(&id),
        hidden: node.is_some() && is_hidden(graph, &id),
        page: page.unwrap_or_default().into(),
        detail: issue_detail(issue, messages).unwrap_or_default().into(),
        swatch: swatch.into(),
        paint,
        ink,
        fix_kind: action
            .as_ref()
            .and_then(|action| action.kind.as_ref())
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        fix: action.map(|action| action.label).unwrap_or_default().into(),
        allow: allow.unwrap_or_default().into(),
    }
}

/// The requests that fix these issues, without those of deleted layers.
fn fixes(graph: &Graph, issues: &[Value], messages: &DesignCheckMessages) -> Vec<(Value, bool)> {
    issues
        .iter()
        .filter(|issue| {
            graph
                .node(&JsString::from(text_at(issue, "nodeId")))
                .is_some()
        })
        .filter_map(|issue| {
            let action = issue_action(issue, messages).ok().flatten()?;
            let binds = action.kind.as_ref().and_then(Value::as_str) == Some("bind-variable");
            Some((serde_json::to_value(&action.request).ok()?, binds))
        })
        .collect()
}

impl Shell {
    /// The preset and the rules that are off (`appPreferences.designCheck`).
    fn check_preferences(&self) -> (String, Vec<String>) {
        let settings = self
            .workspace
            .borrow()
            .preferences
            .read_automation_settings();
        let check = &settings["designCheck"];
        let disabled = check["disabledRules"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let preset = check["preset"].as_str().unwrap_or("recommended").to_owned();
        (preset, disabled)
    }

    fn save_check_preferences(&mut self, change: &Value) {
        let saved = self
            .workspace
            .borrow_mut()
            .preferences
            .update_automation_settings(&json!({ "designCheck": change }));
        match saved {
            Ok(_) => {
                self.workspace.borrow_mut().store_preferences();
                self.refresh_settings();
            }
            Err(error) => self.toast(&error, ToastTone::Error),
        }
        self.refresh_design_check();
        (self.redraw)();
    }

    /// Checks the scope again and lists what it found. While the panel is hidden only the
    /// severity on its tab shows, so the check waits until the edits pause.
    pub(super) fn refresh_design_check(&self) {
        let Some(window) = self.window() else { return };
        let shown = window.global::<Panels>().get_properties_tab() == "lint";
        let Some(app_rc) = self.app() else { return };
        if !shown {
            self.highlight_issue(None);
            window.global::<DesignCheck>().set_menu(SharedString::new());
            self.check_when_idle(&app_rc);
            return;
        }
        self.check_design(&app_rc);
    }

    fn check_when_idle(&self, app_rc: &Rc<RefCell<App>>) {
        let key = {
            let Ok(app) = app_rc.try_borrow() else { return };
            format!(
                "{:p} {} {} {}",
                Rc::as_ptr(app_rc),
                app.page_id.spelled(),
                app.editor.undo.changes(),
                app.mcp_edits
            )
        };
        if self.design_check.borrow().checked == key {
            return;
        }
        self.design_check.borrow_mut().checked.clone_from(&key);
        let weak = self.self_ref.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
            let Some(shell) = weak.upgrade() else { return };
            let Ok(shell) = shell.try_borrow() else {
                return;
            };
            if shell.design_check.borrow().checked != key {
                return;
            }
            if let Some(app) = shell.app() {
                shell.check_design(&app);
            }
        });
    }

    fn check_design(&self, app_rc: &Rc<RefCell<App>>) {
        let (preset, disabled) = self.check_preferences();
        {
            let Ok(app) = app_rc.try_borrow() else { return };
            let graph = app.document.graph();
            let current = app.editor.state.current_page_id.clone();
            let mut state = self.design_check.borrow_mut();
            if state.page != current.spelled() {
                state.page = current.spelled();
                state.limits.clear();
            }
            state.issues = match state.scope.as_deref() {
                Some("document") => graph
                    .get_pages(false)
                    .iter()
                    .flat_map(|page| check_page(graph, &preset, &disabled, page))
                    .collect(),
                Some("selection") => {
                    let roots: HashSet<String> = app
                        .editor
                        .state
                        .selected_ids
                        .iter()
                        .map(JsString::spelled)
                        .collect();
                    let issues = check_page(graph, &preset, &disabled, &current);
                    issues_within(&issues, graph, &roots)
                }
                _ => check_page(graph, &preset, &disabled, &current),
            };
        }
        self.show_design_check();
    }

    /// Lists the issues found, by the filters, the open groups and their limits.
    fn show_design_check(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<DesignCheck>();
        let Some(app_rc) = self.app() else { return };
        let Ok(app) = app_rc.try_borrow() else {
            return;
        };
        let state = self.design_check.borrow();
        let messages = DesignCheckMessages::new(&super::locale());
        let scope = state.scope.as_deref().unwrap_or("page");
        ui.set_scope(scope.into());

        let count = |severity: &str| {
            state
                .issues
                .iter()
                .filter(|issue| text_at(issue, "severity") == severity)
                .count() as i32
        };
        let show = message("filterBySeverity", "Show {severity}");
        let filters: Vec<CheckFilterData> = SEVERITIES
            .iter()
            .map(|(severity, key, fallback)| {
                let label = message(key, fallback);
                CheckFilterData {
                    severity: (*severity).into(),
                    count: count(severity),
                    label: format!("{label}: {}", count(severity)).into(),
                    tip: show.replace("{severity}", &label).into(),
                    on: !state.muted.contains(*severity),
                }
            })
            .collect();
        ui.set_worst(
            filters
                .iter()
                .take(2)
                .find(|filter| filter.count > 0)
                .map(|filter| filter.severity.clone())
                .unwrap_or_default(),
        );
        ui.set_problems(filters.iter().take(2).map(|filter| filter.count).sum());
        sync_rows(ui.get_filters(), filters, |rows| ui.set_filters(rows));

        let listed: Vec<Value> = state
            .issues
            .iter()
            .filter(|issue| !state.muted.contains(text_at(issue, "severity")))
            .cloned()
            .collect();
        let remembers = core_editor::Editor::design_memory(app.document.graph()).is_some();
        let groups: Vec<CheckGroupData> = group_issues_by_rule(&listed)
            .unwrap_or_default()
            .iter()
            .map(|group| {
                let rule = text_at(group, "ruleId");
                let severity = text_at(group, "severity");
                let issues = group["issues"].as_array().map_or(&[][..], Vec::as_slice);
                let open = state.open.get(rule).copied().unwrap_or(severity != "info");
                let limit = if open {
                    state.limits.get(rule).copied().unwrap_or(ROW_PAGE)
                } else {
                    0
                };
                let rows: Vec<CheckIssueData> = issues
                    .iter()
                    .take(limit)
                    .map(|issue| issue_row(&app, issue, &messages, remembers))
                    .collect();
                let fixes = fixes(app.document.graph(), issues, &messages);
                let fix_all = if fixes.len() > 1 {
                    let (key, fallback) = if fixes.iter().all(|(_, binds)| *binds) {
                        ("bindAll", "Bind all {count}")
                    } else {
                        ("fixAll", "Fix all {count}")
                    };
                    message(key, fallback).replace("{count}", &fixes.len().to_string())
                } else {
                    String::new()
                };
                let left = issues.len() - rows.len();
                let more = if left > 0 && open {
                    message("showMore", "Show {count} more").replace("{count}", &left.to_string())
                } else {
                    String::new()
                };
                CheckGroupData {
                    rule: rule.into(),
                    title: rule_title(rule, &messages).into(),
                    help: rule_help(rule, &messages).unwrap_or_default().into(),
                    severity: severity.into(),
                    count: issues.len() as i32,
                    open,
                    fix_all: fix_all.into(),
                    more: more.into(),
                    issues: ModelRc::new(VecModel::from(rows)),
                }
            })
            .collect();

        // `emptyState(state, messages)`.
        let selected = !app.editor.state.selected_ids.is_empty();
        let (empty, label, detail) = if scope == "selection" && !selected {
            (
                "no-selection",
                message("noSelection", "Select layers to check them"),
                message(
                    "noSelectionDescription",
                    "Issues inside the selected layers appear here.",
                ),
            )
        } else if !groups.is_empty() {
            ("", String::new(), String::new())
        } else if !state.muted.is_empty() && !state.issues.is_empty() {
            (
                "filtered",
                message("noFilteredIssues", "No issues match the filters"),
                String::new(),
            )
        } else {
            let (key, fallback) = match scope {
                "selection" => ("emptySelection", "No issues in the selection"),
                "document" => ("emptyDocument", "No issues in this document"),
                _ => ("emptyPage", "No issues on this page"),
            };
            let (current, _) = self.check_preferences();
            let preset = PRESETS
                .iter()
                .find(|(id, _, _)| *id == current)
                .map(|(_, key, fallback)| message(key, fallback))
                .unwrap_or_default();
            (
                "clean",
                message(key, fallback),
                message("emptyDescription", "Checked with {preset} rules.")
                    .replace("{preset}", &preset),
            )
        };
        ui.set_empty(empty.into());
        ui.set_empty_label(label.into());
        ui.set_empty_detail(detail.into());
        sync_groups(&ui, groups);
    }

    /// `highlightIssue(issue)`: marks the issue's layer on the canvas, or nothing.
    fn highlight_issue(&self, id: Option<&str>) {
        let Some(app_rc) = self.app() else { return };
        let Ok(mut app) = app_rc.try_borrow_mut() else {
            return;
        };
        let mut state = self.design_check.borrow_mut();
        state.hovered = id.map(str::to_owned);
        let page = app.editor.state.current_page_id.spelled();
        // A layer on another page, or one deleted since, is not on the canvas.
        let highlight = id
            .and_then(|id| state.issues.iter().find(|issue| text_at(issue, "id") == id))
            .filter(|issue| text_at(issue, "pageId") == page)
            .map(highlight_for_issue)
            .and_then(|marked| {
                let node_id = JsString::from(text_at(&marked, "nodeId"));
                app.document.graph().node(&node_id)?;
                let size = &marked["minSize"];
                Some(DesignIssueHighlight {
                    node_id,
                    severity: text_at(&marked, "severity").to_owned(),
                    min_size: size["width"].as_f64().zip(size["height"].as_f64()),
                })
            });
        if app.issue_highlight != highlight {
            app.issue_highlight = highlight;
            app.dirty = true;
            drop(app);
            drop(state);
            (self.redraw)();
        }
    }

    fn found_issue(&self, id: &str) -> Option<Value> {
        self.design_check
            .borrow()
            .issues
            .iter()
            .find(|issue| text_at(issue, "id") == id)
            .cloned()
    }

    /// `openIssue(issue)`: selects its layer, on its page, and brings it into view.
    fn open_issue(&mut self, id: &str) {
        let Some(issue) = self.found_issue(id) else {
            return;
        };
        let node = JsString::from(text_at(&issue, "nodeId"));
        let page = JsString::from(text_at(&issue, "pageId"));
        let result = self.with_app(|app| {
            if app.document.graph().node(&node).is_none() {
                return Ok(());
            }
            if app.editor.state.current_page_id != page {
                app.switch_page(&page)?;
            }
            let App {
                document, editor, ..
            } = app;
            let ids = std::slice::from_ref(&node);
            editor.select(document.graph(), ids, false)?;
            editor.reveal_nodes(document.graph(), ids, 48.0);
            app.pull_editor_view();
            Ok::<(), String>(())
        });
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    /// `applyFixes(requests)`: one undo step for all of them.
    fn fix_issues(&mut self, issues: &[Value]) {
        let messages = DesignCheckMessages::new(&super::locale());
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let requests: Vec<Value> = fixes(document.graph(), issues, &messages)
                .into_iter()
                .map(|(request, _)| request)
                .collect();
            let requests = parse_lint_fix_requests(&requests)?;
            apply_lint_fixes(editor, document.graph_mut(), &requests)?;
            Ok::<(), String>(())
        });
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn allow_issue(&mut self, id: &str) {
        let Some(allowance) = self.found_issue(id).as_ref().and_then(issue_allowance) else {
            return;
        };
        let result = self
            .with_app(|app| super::memory::allow_found(app, &allowance.group, &allowance.value));
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn open_check_menu(&mut self, menu: &str, right: f32, y: f32) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<DesignCheck>();
        if ui.get_menu() == menu {
            ui.set_menu(SharedString::new());
            return;
        }
        let item = |id: &str, text: String, checked: bool, separated: bool| CheckMenuItemData {
            id: id.into(),
            text: text.into(),
            checked,
            separated,
        };
        let (title, items) = if menu == "rules" {
            let (preset, disabled) = self.check_preferences();
            let mut items: Vec<CheckMenuItemData> = PRESETS
                .iter()
                .map(|(id, key, fallback)| item(id, message(key, fallback), *id == preset, false))
                .collect();
            if !disabled.is_empty() {
                let text = message("turnOnRules", "Turn on {count} turned-off rules")
                    .replace("{count}", &disabled.len().to_string());
                items.push(item("turn-on", text, false, true));
            }
            (message("rules", "Rules"), items)
        } else {
            let text = message("turnOffRule", "Turn off rule");
            (
                message("ruleActions", "Rule actions"),
                vec![item("turn-off", text, false, false)],
            )
        };
        ui.set_menu_title(title.into());
        ui.set_menu_items(ModelRc::new(VecModel::from(items)));
        ui.set_menu_right(right);
        ui.set_menu_y(y);
        ui.set_menu(menu.into());
    }

    fn pick_check_menu(&mut self, id: &str) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<DesignCheck>();
        let menu = ui.get_menu();
        ui.set_menu(SharedString::new());
        match id {
            "turn-on" => self.save_check_preferences(&json!({ "disabledRules": [] })),
            "turn-off" => {
                let (_, mut disabled) = self.check_preferences();
                if !disabled.iter().any(|rule| rule == menu.as_str()) {
                    disabled.push(menu.into());
                }
                self.save_check_preferences(&json!({ "disabledRules": disabled }));
            }
            preset => self.save_check_preferences(&json!({ "preset": preset })),
        }
    }

    pub(super) fn escape_check_overlay(&mut self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let ui = window.global::<DesignCheck>();
        let open = !ui.get_menu().is_empty();
        ui.set_menu(SharedString::new());
        open
    }
}

/// Writes the groups into the shown models, so a row under the pointer keeps its hover.
fn sync_groups(ui: &DesignCheck<'_>, mut groups: Vec<CheckGroupData>) {
    use slint::Model as _;
    let shown = ui.get_groups();
    for (index, group) in groups.iter_mut().enumerate() {
        if let Some(old) = shown.row_data(index).filter(|old| old.rule == group.rule) {
            let rows = group.issues.iter().collect();
            let mut replaced = None;
            sync_rows(old.issues.clone(), rows, |rows| replaced = Some(rows));
            group.issues = replaced.unwrap_or(old.issues);
        }
    }
    sync_rows(shown, groups, |rows| ui.set_groups(rows));
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<DesignCheck>();
    macro_rules! on {
        ($hook:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$hook(move |$($arg),*| with(&|$shell| $body));
        }};
    }
    on!(on_set_scope, |shell, scope| {
        {
            let mut state = shell.design_check.borrow_mut();
            state.scope = (scope != "page").then(|| scope.to_string());
            state.limits.clear();
        }
        shell.highlight_issue(None);
        shell.refresh_design_check();
    });
    on!(on_toggle_filter, |shell, severity| {
        {
            let mut state = shell.design_check.borrow_mut();
            if !state.muted.remove(severity.as_str()) {
                state.muted.insert(severity.to_string());
            }
        }
        shell.show_design_check();
    });
    on!(on_clear_filters, |shell| {
        shell.design_check.borrow_mut().muted.clear();
        shell.show_design_check();
    });
    on!(on_toggle_group, |shell, rule| {
        {
            let mut state = shell.design_check.borrow_mut();
            let severe = state
                .issues
                .iter()
                .find(|issue| text_at(issue, "ruleId") == rule.as_str())
                .is_some_and(|issue| text_at(issue, "severity") != "info");
            let open = state.open.get(rule.as_str()).copied().unwrap_or(severe);
            state.open.insert(rule.to_string(), !open);
        }
        shell.show_design_check();
    });
    on!(on_show_more, |shell, rule| {
        *shell
            .design_check
            .borrow_mut()
            .limits
            .entry(rule.to_string())
            .or_insert(ROW_PAGE) += MORE_ROWS;
        shell.show_design_check();
    });
    on!(on_hover, |shell, id| shell.highlight_issue(Some(&id)));
    on!(on_leave, |shell, id| {
        // The next row may have been entered first.
        let current = shell.design_check.borrow().hovered.clone();
        if current.as_deref() == Some(id.as_str()) {
            shell.highlight_issue(None);
        }
    });
    on!(on_open_issue, |shell, id| shell.open_issue(&id));
    on!(on_fix_issue, |shell, id| {
        if let Some(issue) = shell.found_issue(&id) {
            shell.fix_issues(&[issue]);
        }
    });
    on!(on_fix_all, |shell, rule| {
        let issues: Vec<Value> = {
            let state = shell.design_check.borrow();
            let of_rule = |issue: &&Value| text_at(issue, "ruleId") == rule.as_str();
            state.issues.iter().filter(of_rule).cloned().collect()
        };
        shell.fix_issues(&issues);
    });
    on!(on_allow_issue, |shell, id| shell.allow_issue(&id));
    on!(on_open_menu, |shell, menu, right, y| shell
        .open_check_menu(&menu, right, y));
    on!(on_pick, |shell, id| shell.pick_check_menu(&id));
    on!(on_close_menu, |shell| {
        shell.escape_check_overlay();
    });
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let m = |key: &str, fallback: &str| SharedString::from(message(key, fallback));
    window.global::<DesignCheck>().set_labels(CheckLabels {
        scope: m("scope", "Scope"),
        page: m("scopePage", "Page"),
        selection: m("scopeSelection", "Selection"),
        document: m("scopeDocument", "Document"),
        filters: m("filterSeverities", "Filter by severity"),
        rules: m("rules", "Rules"),
        rule_actions: m("ruleActions", "Rule actions"),
        hidden: m("hiddenLayer", "Hidden"),
        missing: m("missingLayer", "Deleted layer"),
        clear: m("clearFilters", "Show all issues"),
    });
}
