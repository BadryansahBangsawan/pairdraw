//! The design check panel (`components/design-check`, `app/editor/design-check`): the linter's
//! issues of the page, the selection or the whole document by rule, their fixes, and the rules
//! that are on. A hovered issue marks its layer on the canvas. The linter runs on a thread of its
//! own over a copy of the document, taken in short turns.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use app_design_extras::design_check::format::{
    DesignCheckMessages, IssueSwatch, issue_action, issue_allowance, issue_detail, issue_swatch,
    rule_help, rule_title,
};
use app_design_extras::design_check::issues::{highlight_for_issue, to_design_issues};
use app_design_extras::design_check::session::parse_lint_fix_requests;
use core_editor::e7::fixes::{LintFix, apply_lint_fixes};
use core_editor::e7::lint::{LintOptions, lint, read_config};
use pairdraw_renderer::overlays::state::DesignIssueHighlight;
use scene_graph::scene::Graph;
use scene_graph::scene::reading_copy::ReadingCopy;
use scene_graph::types::{JsString, Val};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

mod repair;

use super::language::{fill as fill_slots, native, tr_count};
use super::layer_icons::row_icon;
use super::panels::{layer_icon, slint_color, sync_rows};
use super::u4::parse_hex_color;
use super::{Shell, ToastTone, text_or};
use crate::{
    App, CheckFilterData, CheckGroupData, CheckIssueData, CheckLabels, CheckMenuItemData,
    CheckSideData, DesignCheck, MainWindow, Panels,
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
/// The last fixes the panel lists.
const FIXED_SHOWN: usize = 20;
/// `CHECK_DELAY_MS`: how long the edits must pause before the page is checked again.
const CHECK_DELAY: Duration = Duration::from_millis(180);
/// The same while only the severity on the panel's tab shows.
const HIDDEN_DELAY: Duration = Duration::from_millis(400);
/// How long one turn copies the document for the thread, and what is between two of them.
const COPY_TURN: Duration = Duration::from_millis(4);
const TURN: Duration = Duration::from_millis(8);

/// An issue, and what the list needs of it, worked out on the thread that found it.
struct Found {
    issue: Value,
    node: JsString,
    /// The request that fixes it, and whether that binds a variable.
    fix: Option<(Value, bool)>,
}

impl Found {
    fn text(&self, key: &str) -> &str {
        text_at(&self.issue, key)
    }
}

/// A check on its way.
struct Job {
    /// What it checks: the document as it was, under the rules that were on.
    key: String,
    pages: Vec<JsString>,
    step: Step,
}

enum Step {
    Copying(Box<ReadingCopy>),
    Running(Receiver<(String, Vec<Found>)>),
}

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
    /// The document the results are of, and the rules they were found with.
    subject: String,
    /// What each page was found to hold, last checked.
    results: HashMap<String, Rc<Vec<Found>>>,
    /// The document as it is; the pages in `fresh` were checked since it last changed.
    key: String,
    fresh: HashSet<String>,
    job: Option<Job>,
    /// Starts the next check, or takes what the thread has found.
    timer: slint::Timer,
    /// The hovered issue.
    hovered: Option<String>,
    /// The opened issue, until its row is shown.
    focused: Option<String>,
    /// The issue whose fix is drawn at its layer.
    previewed: Option<String>,
    /// What is remembered of each open document.
    opened: Vec<Opened>,
}

/// What the panel remembers of a document for as long as it is open.
struct Opened {
    app: Weak<RefCell<App>>,
    /// How many problems each page held when it was first checked.
    first: HashMap<String, usize>,
    /// What was fixed with a press since the document opened, last first.
    fixed: Vec<String>,
}

impl DesignCheckUiState {
    /// What is remembered of `app`; what was of documents that closed goes.
    fn opened(&mut self, app: &Rc<RefCell<App>>) -> &mut Opened {
        self.opened.retain(|opened| opened.app.strong_count() > 0);
        let of_app = |opened: &Opened| opened.app.as_ptr() == Rc::as_ptr(app);
        let at = self.opened.iter().position(of_app).unwrap_or_else(|| {
            self.opened.push(Opened {
                app: Rc::downgrade(app),
                first: HashMap::new(),
                fixed: Vec::new(),
            });
            self.opened.len() - 1
        });
        &mut self.opened[at]
    }

    /// Lets go of what was found on pages that are no longer there.
    fn keep_pages(&mut self, pages: &HashSet<String>) {
        self.results.retain(|page, _| pages.contains(page));
    }

    fn found(&self, id: &str) -> Option<&Found> {
        self.results
            .values()
            .flat_map(|page| page.iter())
            .find(|found| found.text("id") == id)
    }
}

fn message(key: &str, fallback: &str) -> String {
    text_or("designCheck", key, fallback)
}

fn text_at<'a>(issue: &'a Value, key: &str) -> &'a str {
    issue.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// `checkPage`: the page's issues under the preset, without the rules that are off.
fn check_page(graph: &Graph, preset: &str, disabled: &[String], page: &JsString) -> Vec<Found> {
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
    let found = report["messages"].as_array().cloned().unwrap_or_default();
    // The request to fix an issue is the same in every language.
    let messages = DesignCheckMessages::new("en");
    to_design_issues(&found, &page.spelled())
        .into_iter()
        .map(|issue| Found {
            node: JsString::from(text_at(&issue, "nodeId")),
            fix: fix_of(&issue, &messages),
            issue,
        })
        .collect()
}

fn fix_of(issue: &Value, messages: &DesignCheckMessages) -> Option<(Value, bool)> {
    let action = issue_action(issue, messages).ok().flatten()?;
    let binds = action.kind.as_ref().and_then(Value::as_str) == Some("bind-variable");
    Some((serde_json::to_value(&action.request).ok()?, binds))
}

/// `groupIssuesByRule(issues)`: most severe and then most frequent first; rows keep layer order.
fn group_by_rule<'a>(issues: &[&'a Found]) -> Vec<(&'a str, Vec<&'a Found>)> {
    let mut groups: Vec<(&str, Vec<&Found>)> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    for found in issues {
        let rule = found.text("ruleId");
        let place = *places.entry(rule).or_insert_with(|| {
            groups.push((rule, Vec::new()));
            groups.len() - 1
        });
        groups[place].1.push(found);
    }
    let rank = |issues: &[&Found]| {
        SEVERITIES
            .iter()
            .position(|(severity, _, _)| *severity == issues[0].text("severity"))
    };
    groups.sort_by(|(a, left), (b, right)| {
        rank(left)
            .cmp(&rank(right))
            .then(right.len().cmp(&left.len()))
            .then(a.cmp(b))
    });
    groups
}

/// `issuesWithin`: whether the layer is one of `roots` or inside one.
fn is_within(graph: &Graph, id: &JsString, roots: &[JsString]) -> bool {
    let mut at = Some(id.clone());
    while let Some(id) = at {
        if roots.contains(&id) {
            return true;
        }
        at = graph
            .node(&id)
            .and_then(|node| node.parent_id.value().cloned().flatten());
    }
    false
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
        fix: action
            .map(|action| action.label)
            .or_else(|| {
                node.and_then(|_| repair::repair(graph, issue))
                    .map(|_| native("checkFix").to_owned())
            })
            .unwrap_or_default()
            .into(),
        allow: allow.unwrap_or_default().into(),
    }
}

/// The name of a kind of problem, in the words of the design where it has some.
fn title_of(rule: &str, messages: &DesignCheckMessages) -> String {
    match rule {
        "color-contrast" => native("hardToRead").to_owned(),
        "touch-target-size" => native("tooSmallToTap").to_owned(),
        "design-memory-colors" => native("notInYourRules").to_owned(),
        _ => rule_title(rule, messages),
    }
}

/// Whether a press fixes the issue: the linter's own fix, or one of `repair`'s.
fn has_fix(graph: &Graph, found: &Found) -> bool {
    graph.node(&found.node).is_some()
        && (found.fix.is_some() || repair::repair(graph, &found.issue).is_some())
}

/// The requests that fix these issues, without those of deleted layers.
fn fixes<'a>(graph: &Graph, issues: &[&'a Found]) -> Vec<&'a (Value, bool)> {
    issues
        .iter()
        .filter(|found| found.fix.is_some() && graph.node(&found.node).is_some())
        .filter_map(|found| found.fix.as_ref())
        .collect()
}

/// Waits for the check on its way, on the testing backend's clock, for a shot or a test.
pub fn finish_design_check(shell: &Rc<RefCell<Shell>>) {
    loop {
        i_slint_backend_testing::mock_elapsed_time(TURN);
        if !shell.borrow().design_check_waits() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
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

    /// Whether the page is kept checked: the panel lists it, or the Code tab underlines it.
    fn check_held(window: &MainWindow) -> bool {
        matches!(
            window.global::<Panels>().get_properties_tab().as_str(),
            "lint" | "code"
        )
    }

    /// Lists what was found, and checks what changed since. While neither the panel nor the code
    /// shows, only the severity on the panel's tab does, so the check waits longer.
    pub(super) fn refresh_design_check(&self) {
        let Some(window) = self.window() else { return };
        let Some(app_rc) = self.app() else { return };
        if window.global::<Panels>().get_properties_tab() != "lint" {
            self.highlight_issue(None);
            window.global::<DesignCheck>().set_menu(SharedString::new());
        }
        let held = Self::check_held(&window);
        let (preset, disabled) = self.check_preferences();
        let (changed, start_now) = {
            let Ok(app) = app_rc.try_borrow() else { return };
            let mut state = self.design_check.borrow_mut();
            let page = app.editor.state.current_page_id.spelled();
            if state.page != page {
                state.page.clone_from(&page);
                state.limits.clear();
            }
            let subject = format!("{:p} {preset} {}", Rc::as_ptr(&app_rc), disabled.join(" "));
            if state.subject != subject {
                state.subject.clone_from(&subject);
                state.results.clear();
                state.previewed = None;
            }
            let key = format!("{subject} {} {}", app.editor.undo.changes(), app.mcp_edits);
            let changed = state.key != key;
            if changed {
                state.key = key;
                state.fresh.clear();
                let pages = app.document.graph().get_pages(true);
                state.keep_pages(&pages.iter().map(JsString::spelled).collect());
            }
            (changed, held && !state.results.contains_key(&page))
        };
        let wait = match (start_now, held) {
            (true, _) => Duration::ZERO,
            (false, true) => CHECK_DELAY,
            (false, false) => HIDDEN_DELAY,
        };
        if start_now {
            self.start_check();
        } else if changed || self.design_check.borrow().job.is_none() {
            self.plan_check(wait);
        } else if !self.design_check.borrow().timer.running() {
            self.plan_turn();
        }
        self.show_design_check();
        self.show_check_preview();
    }

    /// Whether a check is planned or on its way.
    fn design_check_waits(&self) -> bool {
        let state = self.design_check.borrow();
        state.job.is_some() || state.timer.running()
    }

    /// The pages of the scope not checked since the document last changed, the shown one first.
    fn unchecked_pages(&self, app: &App) -> Vec<JsString> {
        let state = self.design_check.borrow();
        let current = &app.editor.state.current_page_id;
        let mut pages = vec![current.clone()];
        let listed = self
            .window()
            .is_some_and(|window| window.global::<Panels>().get_properties_tab() == "lint");
        if listed && state.scope.as_deref() == Some("document") {
            let others = app.document.graph().get_pages(false);
            pages.extend(others.into_iter().filter(|page| page != current));
        }
        pages.retain(|page| !state.fresh.contains(&page.spelled()));
        pages
    }

    /// Goes on with the check after `wait`; a call before then takes its place.
    fn plan_check(&self, wait: Duration) {
        let weak = self.self_ref.clone();
        self.design_check
            .borrow()
            .timer
            .start(slint::TimerMode::SingleShot, wait, move || {
                let Some(shell) = weak.upgrade() else { return };
                let Ok(shell) = shell.try_borrow() else {
                    // An edit is on its way; it is looked at again when it is done.
                    return;
                };
                shell.start_check();
            });
    }

    /// Begins the check of the pages that need one. One that is still running is of a document
    /// that changed since: what it finds is left out, and this one follows it.
    fn start_check(&self) {
        let Some(app_rc) = self.app() else { return };
        let Ok(app) = app_rc.try_borrow() else { return };
        let busy = {
            let state = self.design_check.borrow();
            let job = state.job.as_ref();
            job.is_some_and(|job| matches!(job.step, Step::Running(_)) || job.key == state.key)
        };
        if !busy {
            let pages = self.unchecked_pages(&app);
            let mut state = self.design_check.borrow_mut();
            state.job = (!pages.is_empty()).then(|| Job {
                key: state.key.clone(),
                pages,
                step: Step::Copying(Box::new(ReadingCopy::start(app.document.graph()))),
            });
        }
        drop(app);
        self.go_on_checking();
    }

    /// One turn of the check: copies some more of the document, or takes what the thread found.
    fn go_on_checking(&self) {
        let Some(app_rc) = self.app() else { return };
        let mut arrived = false;
        let mut done = false;
        let mut first = Vec::new();
        let current;
        {
            let Ok(app) = app_rc.try_borrow() else {
                self.plan_turn();
                return;
            };
            let mut guard = self.design_check.borrow_mut();
            let state = &mut *guard;
            let Some(job) = &mut state.job else { return };
            current = job.key == state.key;
            match &mut job.step {
                // The document changed under the copy: it starts again once the edits pause.
                Step::Copying(_) if !current => done = true,
                Step::Copying(copy) => {
                    if copy.take(app.document.graph(), COPY_TURN) {
                        let (sender, found) = channel();
                        let step = std::mem::replace(&mut job.step, Step::Running(found));
                        let pages = job.pages.clone();
                        let (preset, disabled) = self.check_preferences();
                        std::thread::spawn(move || {
                            let Step::Copying(copy) = step else { return };
                            let graph = copy.into_graph();
                            for page in pages {
                                let issues = check_page(&graph, &preset, &disabled, &page);
                                if sender.send((page.spelled(), issues)).is_err() {
                                    return;
                                }
                            }
                        });
                    }
                }
                Step::Running(found) => loop {
                    match found.try_recv() {
                        Ok((page, issues)) if current => {
                            state.fresh.insert(page.clone());
                            state.results.insert(page.clone(), Rc::new(issues));
                            let count = state.results[&page].len();
                            first.push((page, count));
                            arrived = true;
                        }
                        Ok(_) => {}
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            // A page the thread died on is not tried again until the next edit.
                            if current {
                                state.fresh.extend(job.pages.iter().map(JsString::spelled));
                            }
                            done = true;
                            break;
                        }
                    }
                },
            }
            if done {
                state.job = None;
            }
            let opened = state.opened(&app_rc);
            for (page, count) in first {
                opened.first.entry(page).or_insert(count);
            }
        }
        if arrived {
            self.show_design_check();
            self.show_code_issues();
        }
        if !done {
            self.plan_turn();
        } else {
            let more = app_rc
                .try_borrow()
                .is_ok_and(|app| !self.unchecked_pages(&app).is_empty());
            if more {
                self.plan_check(if current { Duration::ZERO } else { CHECK_DELAY });
            }
        }
    }

    fn plan_turn(&self) {
        let weak = self.self_ref.clone();
        self.design_check
            .borrow()
            .timer
            .start(slint::TimerMode::SingleShot, TURN, move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(shell) = shell.try_borrow()
                {
                    shell.go_on_checking();
                }
            });
    }

    /// The errors and warnings found on the shown page, for the code of its layers.
    pub(super) fn page_issues(&self, show: &mut dyn FnMut(&Value)) {
        let state = self.design_check.borrow();
        for found in state
            .results
            .get(&state.page)
            .iter()
            .flat_map(|page| page.iter())
        {
            if found.text("severity") != "info" {
                show(&found.issue);
            }
        }
    }

    /// Lists the issues found, by the filters, the open groups and their limits.
    fn show_design_check(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<DesignCheck>();
        let Some(app_rc) = self.app() else { return };
        let Ok(app) = app_rc.try_borrow() else {
            return;
        };
        self.reveal_focused();
        let state = self.design_check.borrow();
        let messages = DesignCheckMessages::new(&super::locale());
        let scope = state.scope.as_deref().unwrap_or("page");
        ui.set_scope(scope.into());

        // `scopedIssues`: the document's pages in their order, or the shown one.
        let graph = app.document.graph();
        let current = app.editor.state.current_page_id.spelled();
        let shown = state.results.get(&current);
        let (issues, waiting): (Vec<&Found>, usize) = if scope == "document" {
            let pages = graph.get_pages(false);
            let results = pages.iter().map(|page| state.results.get(&page.spelled()));
            let waiting = results.clone().filter(Option::is_none).count();
            (
                results.flatten().flat_map(|page| page.iter()).collect(),
                waiting,
            )
        } else {
            let roots = &app.editor.state.selected_ids;
            let issues = shown
                .iter()
                .flat_map(|page| page.iter())
                .filter(|found| scope != "selection" || is_within(graph, &found.node, roots))
                .collect();
            (issues, 0)
        };
        let count = |severity: &str| {
            issues
                .iter()
                .filter(|found| found.text("severity") == severity)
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
        // The tab tells the shown page's, whatever the panel lists.
        let on_page = |severity: &str| {
            shown.map_or(0, |page| {
                page.iter()
                    .filter(|found| found.text("severity") == severity)
                    .count() as i32
            })
        };
        let problems = [("error", on_page("error")), ("warning", on_page("warning"))];
        ui.set_worst(
            problems
                .iter()
                .find(|(_, count)| *count > 0)
                .map(|(severity, _)| SharedString::from(*severity))
                .unwrap_or_default(),
        );
        ui.set_problems(problems.iter().map(|(_, count)| count).sum());
        sync_rows(ui.get_filters(), filters, |rows| ui.set_filters(rows));

        // The rows of a closed panel would read every issue's layer, which nobody sees.
        if window.global::<Panels>().get_properties_tab() != "lint" {
            return;
        }
        let listed: Vec<&Found> = issues
            .iter()
            .copied()
            .filter(|found| !state.muted.contains(found.text("severity")))
            .collect();
        let remembers = core_editor::Editor::design_memory(graph).is_some();
        let groups: Vec<CheckGroupData> = group_by_rule(&listed)
            .iter()
            .enumerate()
            .map(|(place, (rule, issues))| {
                let rule = *rule;
                let severity = issues[0].text("severity");
                // The worst kind is open at first, the others one press away.
                let open = state
                    .open
                    .get(rule)
                    .copied()
                    .unwrap_or(place == 0 && severity != "info");
                let limit = if open {
                    state.limits.get(rule).copied().unwrap_or(ROW_PAGE)
                } else {
                    0
                };
                let rows: Vec<CheckIssueData> = issues
                    .iter()
                    .take(limit)
                    .map(|found| issue_row(&app, &found.issue, &messages, remembers))
                    .collect();
                let layers = tr_count(
                    "native",
                    "toolLayerCount",
                    issues.len(),
                    "{count} layer",
                    "{count} layers",
                );
                let raw: Vec<&Value> = issues.iter().map(|found| &found.issue).collect();
                let summary = repair::summary(graph, &raw, &layers);
                let fixable = issues.iter().any(|found| has_fix(graph, found));
                let fixes = fixes(graph, issues);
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
                    title: title_of(rule, &messages).into(),
                    help: rule_help(rule, &messages).unwrap_or_default().into(),
                    severity: severity.into(),
                    count: issues.len() as i32,
                    open,
                    summary: summary.into(),
                    fixable,
                    fix_all: fix_all.into(),
                    more: more.into(),
                    issues: ModelRc::new(VecModel::from(rows)),
                }
            })
            .collect();

        let fixable = listed.iter().filter(|found| has_fix(graph, found)).count();
        ui.set_total(i32::try_from(listed.len()).unwrap_or(i32::MAX));
        let opened = state
            .opened
            .iter()
            .find(|opened| opened.app.as_ptr() == Rc::as_ptr(&app_rc));
        let first = opened
            .and_then(|opened| opened.first.get(&current))
            .copied()
            .filter(|first| scope == "page" && *first > listed.len());
        ui.set_total_before(
            first
                .map(|count| {
                    fill_slots(native("checkWhenOpened"), &[("count", &count.to_string())])
                })
                .unwrap_or_default()
                .into(),
        );
        ui.set_fix_everything(if fixable > 1 {
            message("fixAll", "Fix all {count}")
                .replace("{count}", &fixable.to_string())
                .into()
        } else {
            SharedString::new()
        });
        let page_name = graph
            .node(&app.editor.state.current_page_id)
            .and_then(|page| page.name.value())
            .map(JsString::spelled)
            .unwrap_or_default();
        ui.set_subject(page_name.into());
        let fixed = opened.map_or(&[][..], |opened| &opened.fixed);
        ui.set_fixed_label(
            tr_count(
                "native",
                "checkFixed",
                fixed.len(),
                "{count} fixed",
                "{count} fixed",
            )
            .into(),
        );
        let fixed = fixed
            .iter()
            .take(FIXED_SHOWN)
            .map(SharedString::from)
            .collect();
        sync_rows(ui.get_fixed(), fixed, |rows| ui.set_fixed(rows));

        let checking = shown.is_none() || (waiting > 0 && groups.is_empty());
        ui.set_checking(checking);
        ui.set_note(if waiting > 0 && !checking {
            message("documentUnchecked", "Pages not checked yet: {count}")
                .replace("{count}", &waiting.to_string())
                .into()
        } else {
            SharedString::new()
        });

        // `emptyState(state, messages)`.
        let selected = !app.editor.state.selected_ids.is_empty();
        let (empty, label, detail) = if checking {
            ("", String::new(), String::new())
        } else if scope == "selection" && !selected {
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
        } else if !state.muted.is_empty() && !issues.is_empty() {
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
            .and_then(|id| state.found(id))
            .filter(|found| found.text("pageId") == page)
            .map(|found| highlight_for_issue(&found.issue))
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
        let state = self.design_check.borrow();
        state.found(id).map(|found| found.issue.clone())
    }

    /// `revealIssue(issueId)`: unfilters and opens the group of the opened issue once its page is
    /// checked, far enough to hold its row, which the panel then brings into view.
    fn reveal_focused(&self) {
        let Some(window) = self.window() else { return };
        let mut guard = self.design_check.borrow_mut();
        let state = &mut *guard;
        let Some(id) = &state.focused else { return };
        let found = state
            .found(id)
            .filter(|_| state.fresh.contains(&state.page));
        let Some(found) = found.filter(|found| found.text("pageId") == state.page) else {
            return;
        };
        let (rule, severity) = (
            found.text("ruleId").to_owned(),
            found.text("severity").to_owned(),
        );
        // In the document the pages before it hold rows of the rule too.
        let pages: Vec<String> = match (state.scope.as_deref(), self.app()) {
            (Some("document"), Some(app)) => app.try_borrow().map_or_else(
                |_| Vec::new(),
                |app| {
                    let pages = app.document.graph().get_pages(false);
                    pages.iter().map(JsString::spelled).collect()
                },
            ),
            _ => vec![state.page.clone()],
        };
        let index = pages
            .iter()
            .filter_map(|page| state.results.get(page))
            .flat_map(|page| page.iter())
            .filter(|found| found.text("ruleId") == rule)
            .position(|found| found.text("id") == id)
            .unwrap_or(0);
        window.global::<DesignCheck>().set_reveal(id.into());
        state.muted.remove(&severity);
        state.open.insert(rule.clone(), true);
        let limit = state.limits.entry(rule).or_insert(ROW_PAGE);
        if index >= *limit {
            *limit = (index + 1).div_ceil(ROW_PAGE) * ROW_PAGE;
        }
        state.focused = None;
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
        {
            let mut state = self.design_check.borrow_mut();
            state.focused = Some(id.to_owned());
            state.previewed = Some(id.to_owned());
        }
        self.after_panel_edit();
    }

    /// `applyFixes(requests)`: one undo step for all of them, and a check right away, so the rows
    /// of what is fixed leave at once.
    fn fix_issues(&mut self, wanted: impl Fn(&Found) -> bool) {
        let Some(app) = self.app() else { return };
        let messages = DesignCheckMessages::new(&super::locale());
        let (requests, titles) = {
            let state = self.design_check.borrow();
            let app = app.borrow();
            let graph = app.document.graph();
            let mut requests: Vec<(JsString, LintFix)> = Vec::new();
            let mut titles = Vec::new();
            for found in state
                .results
                .values()
                .flat_map(|page| page.iter())
                .filter(|found| wanted(found) && graph.node(&found.node).is_some())
            {
                let own = found
                    .fix
                    .as_ref()
                    .and_then(|(request, _)| {
                        parse_lint_fix_requests(std::slice::from_ref(request)).ok()
                    })
                    .and_then(|mut fixes| fixes.pop());
                let request = own.or_else(|| {
                    repair::repair(graph, &found.issue).map(|fix| (found.node.clone(), fix))
                });
                if let Some(request) = request {
                    requests.push(request);
                    let name = text_at(&found.issue, "nodeName");
                    titles.push(format!(
                        "{}: {name}",
                        title_of(found.text("ruleId"), &messages)
                    ));
                }
            }
            (requests, titles)
        };
        if requests.is_empty() {
            return;
        }
        let result = self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            apply_lint_fixes(editor, document.graph_mut(), &requests)?;
            Ok::<(), String>(())
        });
        if matches!(result, Some(Ok(()))) {
            let app = self.app();
            let mut state = self.design_check.borrow_mut();
            state.previewed = None;
            if let Some(app) = &app {
                state.opened(app).fixed.splice(0..0, titles);
            }
        }
        if let Some(Err(error)) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
        self.start_check();
    }

    /// Fixes the scope's issues whose rule `of_rule` takes, as one step.
    fn fix_scope(&mut self, of_rule: impl Fn(&Found) -> bool) {
        let Some(app) = self.app() else { return };
        let (scope, page) = {
            let state = self.design_check.borrow();
            (state.scope.clone(), state.page.clone())
        };
        let inside = {
            let app = app.borrow();
            let state = self.design_check.borrow();
            let roots = &app.editor.state.selected_ids;
            let of_scope = |found: &&Found| match scope.as_deref() {
                Some("document") => true,
                Some(_) => {
                    found.text("pageId") == page
                        && is_within(app.document.graph(), &found.node, roots)
                }
                None => found.text("pageId") == page,
            };
            state
                .results
                .values()
                .flat_map(|page| page.iter())
                .filter(|found| of_rule(found))
                .filter(of_scope)
                .map(|found| found.text("id").to_owned())
                .collect::<HashSet<String>>()
        };
        self.fix_issues(|found| inside.contains(found.text("id")));
    }

    /// Draws what the open issue's fix changes, beside its layer; nothing once another layer is selected.
    pub(super) fn show_check_preview(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<DesignCheck>();
        let shown = (|| {
            let id = self.design_check.borrow().previewed.clone()?;
            if window.global::<Panels>().get_properties_tab() != "lint" {
                return None;
            }
            let issue = self.found_issue(&id)?;
            let app = self.app()?;
            let app = app.try_borrow().ok()?;
            let node = JsString::from(text_at(&issue, "nodeId"));
            if app.editor.state.selected_ids != [node.clone()] {
                return None;
            }
            let graph = app.document.graph();
            let sides = repair::sides(graph, &issue)?;
            let bounds = graph.compute_absolute_bounds(&[graph.node(&node)?]);
            let canvas = app.active_canvas();
            let (x, y) = app.viewport.canvas_to_screen(bounds.x, bounds.y);
            let zoom = app.viewport.zoom;
            let left = canvas.x + x + f64::from(window.get_canvas_x());
            let top = canvas.y + y + crate::TOP_BAR_HEIGHT;
            Some((sides, left, top, bounds.width * zoom, bounds.height * zoom))
        })();
        let Some((sides, x, y, width, height)) = shown else {
            ui.set_preview(false);
            return;
        };
        let side = |side: &repair::Side| CheckSideData {
            text: side.text.as_str().into(),
            note: side.note.as_str().into(),
            coloured: side.colors.is_some(),
            ink: side
                .colors
                .as_ref()
                .map(|(ink, _)| slint_color(ink, 1.0))
                .unwrap_or_default(),
            paint: side
                .colors
                .as_ref()
                .map(|(_, back)| slint_color(back, 1.0))
                .unwrap_or_default(),
        };
        ui.set_before(side(&sides.before));
        ui.set_after(side(&sides.after));
        ui.set_needed(sides.needed.into());
        ui.set_preview_x(x as f32);
        ui.set_preview_y(y as f32);
        ui.set_preview_width(width as f32);
        ui.set_preview_height(height as f32);
        ui.set_preview(true);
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
        shell.start_check();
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
        use slint::Model as _;
        let shown = shell.window().and_then(|window| {
            let groups = window.global::<DesignCheck>().get_groups();
            groups.iter().find(|group| group.rule == rule)
        });
        let open = shown.is_some_and(|group| group.open);
        {
            let mut state = shell.design_check.borrow_mut();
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
        shell.fix_issues(|found| found.text("id") == id.as_str());
    });
    on!(on_fix_all, |shell, rule| shell
        .fix_scope(|found| found.text("ruleId") == rule.as_str()));
    on!(on_fix_listed, |shell| {
        let muted = shell.design_check.borrow().muted.clone();
        shell.fix_scope(|found| !muted.contains(found.text("severity")));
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
    let ui = window.global::<DesignCheck>();
    ui.set_fix_label(native("checkFix").into());
    ui.set_total_label(native("checkToLookAt").into());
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
        checking: m("checking", "Checking…"),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_found_on_a_page_goes_with_the_page() {
        let mut state = DesignCheckUiState::default();
        for page in ["0:1", "4:2"] {
            state.results.insert(page.to_owned(), Rc::default());
        }
        state.keep_pages(&HashSet::from(["0:1".to_owned()]));
        assert_eq!(state.results.keys().collect::<Vec<_>>(), ["0:1"]);
    }
}
