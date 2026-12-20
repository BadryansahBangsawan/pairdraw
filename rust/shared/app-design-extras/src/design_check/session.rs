//! `src/app/editor/design-check/session.ts`: keeps the current page checked while a view shows
//! issues. Vue's `ref`/`computed`/`watch`/`effectScope`/`useTimeoutFn` are a plain state struct,
//! a short watcher queue (same ids and order as the TS watchers) and the editor seam
//! [`DesignCheckEditor`]. The UI calls the state-change methods (`set_panel_visible`,
//! `set_current_page`, `node_event`, ...) when its properties change, and `fire` when its timer
//! for [`timer_pending`](DesignCheckSession::timer_pending) runs.

use std::collections::BTreeSet;

use core_editor::e7::fixes::LintFix;
use core_editor::e7::lint::read_config;
use core_editor::e7::{LintOptions, lint};
use scene_graph::scene::{Graph, NodeEvent, ParentArg};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, Slot};
use serde_json::Value;

use super::issues::{highlight_for_issue, to_design_issues};
use super::pages::{PageChecks, PageChecksHost, page_of};

/// Quiet period after an edit before the page is checked again.
pub const CHECK_DELAY_MS: f64 = 180.0;

/// The linter preferences this session's `linterConfig` reads (`DesignCheckPreferences`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesignCheckPreferences {
    pub preset: String,
    pub disabled_rules: Vec<String>,
}

impl Default for DesignCheckPreferences {
    fn default() -> Self {
        DesignCheckPreferences {
            preset: "recommended".to_owned(),
            disabled_rules: Vec::new(),
        }
    }
}

/// What the session reads and does on the editor and its store.
pub trait DesignCheckEditor {
    fn graph(&self) -> &Graph;
    fn is_interactive_editing(&self) -> bool;
    /// `isFigPagePending(graph, pageId)`; `false` for a document with no pending reader pages.
    fn is_page_pending(&self, _page_id: &str) -> bool {
        false
    }
    fn set_design_issue_highlight(&mut self, highlight: Option<Value>);
    fn switch_page(&mut self, page_id: &str) -> Result<(), String>;
    fn select(&mut self, ids: &[String]);
    fn reveal_nodes(&mut self, ids: &[String]);
    /// `editor.applyLintFixes(requests)`: how many requests changed the graph.
    fn apply_lint_fixes(&mut self, requests: &[(JsString, LintFix)]) -> Result<f64, String>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct DesignCheckSnapshot {
    pub page_id: String,
    pub issues: Vec<Value>,
}

/// The rules `allRules` registers, in the preset's order.
const LINT_RULES: [&str; 18] = [
    "no-hardcoded-colors",
    "no-unbound-token-values",
    "no-default-names",
    "prefer-auto-layout",
    "consistent-spacing",
    "consistent-radius",
    "color-contrast",
    "touch-target-size",
    "text-style-required",
    "min-text-size",
    "no-hidden-layers",
    "no-deeply-nested",
    "no-empty-frames",
    "pixel-perfect",
    "no-groups",
    "effect-style-required",
    "no-mixed-styles",
    "no-detached-instances",
];

/// `createLinter({ config: { extends: preset, rules: disabled.map(rule => [rule, 'off']) } }).lintGraph(graph, [pageId])`.
fn check_page(
    graph: &Graph,
    preferences: &DesignCheckPreferences,
    page_id: &str,
) -> Result<Vec<Value>, String> {
    if !["recommended", "strict", "accessibility"].contains(&preferences.preset.as_str()) {
        return Err(format!(
            "Unknown lint preset \"{}\". Known presets: accessibility, recommended, strict",
            preferences.preset
        ));
    }
    for rule in &preferences.disabled_rules {
        if !LINT_RULES.contains(&rule.as_str()) {
            return Err(format!("Unknown lint rule \"{rule}\""));
        }
    }
    let mut rules = serde_json::Map::new();
    for rule in &preferences.disabled_rules {
        rules.insert(rule.clone(), Value::String("off".to_owned()));
    }
    let config = serde_json::json!({
        "extends": preferences.preset,
        "rules": Value::Object(rules),
    });
    let units: Vec<u16> = config.to_string().encode_utf16().collect();
    let config = js_json::parse(&units).ok_or_else(|| "Invalid lint config".to_owned())?;
    let mut options = LintOptions {
        root_ids: vec![JsString::from(page_id)],
        ..LintOptions::default()
    };
    read_config(scene_graph::types::Val::revive(config), &mut options)?;
    let result = lint(graph, &options)?;
    let parsed: Value =
        serde_json::from_str(&result).map_err(|error| format!("Invalid lint result: {error}"))?;
    let messages: Vec<Value> = parsed
        .get("messages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(to_design_issues(&messages, page_id))
}

/// `highlightForIssue(issue)`, as the canvas highlight the session sets.
pub fn design_issue_highlight(issue: &Value) -> Value {
    highlight_for_issue(issue)
}

/// The fields a `set` lint fix may write (`SET_FIELDS` of `e7.ts`).
const SET_FIELDS: [&str; 12] = [
    "x",
    "y",
    "width",
    "height",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "cornerRadius",
    "fontSize",
];

const BIND_NUMBER_PATHS: [&str; 7] = [
    "cornerRadius",
    "itemSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "fontSize",
];

fn set_field(name: &str, value: f64) -> Option<NodeField> {
    let slot = Slot::Value(value);
    Some(match name {
        "x" => NodeField::X(slot),
        "y" => NodeField::Y(slot),
        "width" => NodeField::Width(slot),
        "height" => NodeField::Height(slot),
        "itemSpacing" => NodeField::Itemspacing(slot),
        "counterAxisSpacing" => NodeField::Counteraxisspacing(slot),
        "paddingTop" => NodeField::Paddingtop(slot),
        "paddingRight" => NodeField::Paddingright(slot),
        "paddingBottom" => NodeField::Paddingbottom(slot),
        "paddingLeft" => NodeField::Paddingleft(slot),
        "cornerRadius" => NodeField::Cornerradius(slot),
        "fontSize" => NodeField::Fontsize(slot),
        _ => return None,
    })
}

/// Reads the JSON `LintFixRequest` values a caller passes to `applyLintFixes`.
pub fn parse_lint_fix_requests(requests: &[Value]) -> Result<Vec<(JsString, LintFix)>, String> {
    let bad = || "\"requests\" must be a list of lint fixes".to_owned();
    let mut parsed = Vec::with_capacity(requests.len());
    for request in requests {
        let Some(object) = request.as_object() else {
            return Err(bad());
        };
        let Some(node_id) = object.get("nodeId").and_then(Value::as_str) else {
            return Err(bad());
        };
        let Some(fix) = object.get("fix").and_then(Value::as_object) else {
            return Err(bad());
        };
        let Some(kind) = fix.get("kind").and_then(Value::as_str) else {
            return Err(bad());
        };
        let fix = match kind {
            "set" => {
                let Some(changes) = fix.get("changes").and_then(Value::as_object) else {
                    return Err(bad());
                };
                let mut fields = Vec::new();
                for (name, value) in changes {
                    if !SET_FIELDS.contains(&name.as_str()) {
                        return Err(bad());
                    }
                    let Some(value) = value.as_f64() else {
                        return Err(bad());
                    };
                    let Some(field) = set_field(name, value) else {
                        return Err(bad());
                    };
                    fields.push(field);
                }
                LintFix::Set(NodePatch(fields))
            }
            "bind-variable" => {
                let (Some(path), Some(variable_id)) = (
                    fix.get("path").and_then(Value::as_str),
                    fix.get("variableId").and_then(Value::as_str),
                ) else {
                    return Err(bad());
                };
                let paint = path
                    .strip_suffix("/color")
                    .and_then(|rest| rest.split_once('/'))
                    .is_some_and(|(list, digits)| {
                        matches!(list, "fills" | "strokes")
                            && !digits.is_empty()
                            && digits.bytes().all(|byte| byte.is_ascii_digit())
                    });
                if !paint && !BIND_NUMBER_PATHS.contains(&path) {
                    return Err(bad());
                }
                LintFix::BindVariable {
                    path: path.to_owned(),
                    variable_id: JsString::from(variable_id),
                }
            }
            "convert-to-frame" => LintFix::ConvertToFrame,
            "delete" => LintFix::Delete,
            _ => return Err(bad()),
        };
        parsed.push((JsString::from(node_id), fix));
    }
    Ok(parsed)
}

/// The watcher ids, in the order the TS `effectScope` registers them.
const W_ENABLED: u8 = 0;
const W_LINTER: u8 = 1;
const W_PAGES_NEEDED: u8 = 2;
const W_SNAPSHOT: u8 = 3;
const W_CURRENT_PAGE: u8 = 4;
const W_SCENE_VERSION: u8 = 5;

struct SessionPages<'a, E: DesignCheckEditor> {
    editor: &'a mut E,
    current_page_id: &'a str,
    agent_editing: bool,
    preferences: &'a DesignCheckPreferences,
}

impl<E: DesignCheckEditor> PageChecksHost for SessionPages<'_, E> {
    fn pages(&self) -> Vec<String> {
        self.editor
            .graph()
            .get_pages(false)
            .iter()
            .map(|id| String::from_utf16_lossy(&id.0))
            .collect()
    }

    fn has_node(&self, page_id: &str) -> bool {
        self.editor.graph().node(&JsString::from(page_id)).is_some()
    }

    fn current_page_id(&self) -> String {
        self.current_page_id.to_owned()
    }

    fn is_pending(&self, page_id: &str) -> bool {
        self.editor.is_page_pending(page_id)
    }

    fn is_busy(&self) -> bool {
        self.editor.is_interactive_editing() || self.agent_editing
    }

    fn check(&mut self, page_id: &str) -> Result<Vec<Value>, String> {
        check_page(self.editor.graph(), self.preferences, page_id)
    }
}

/// The state of `createDesignCheck(editor, state)`.
pub struct DesignCheckSession {
    pub snapshot: Option<DesignCheckSnapshot>,
    pub panel_visible: bool,
    pub holders: u32,
    pub enabled: bool,
    pub focused_issue_id: Option<String>,
    pub document_scope: bool,
    pub pages: PageChecks,
    pub pages_needed: bool,
    pub agent_editing: bool,
    pub preferences: DesignCheckPreferences,
    pub delay: f64,
    pub timer_pending: bool,
    pub current_page_id: String,
    held: BTreeSet<u64>,
    next_hold: u64,
    linter_disabled: String,
    pending: BTreeSet<u8>,
    disposed: bool,
}

impl DesignCheckSession {
    /// `createDesignCheck(editor, state)`: the immediate watchers run (`setDesignIssueHighlight(null)`,
    /// the page checks stopped).
    pub fn new(
        host: &mut impl DesignCheckEditor,
        current_page_id: String,
        preferences: DesignCheckPreferences,
    ) -> Self {
        let linter_disabled = preferences.disabled_rules.join("\n");
        host.set_design_issue_highlight(None);
        DesignCheckSession {
            snapshot: None,
            panel_visible: false,
            holders: 0,
            enabled: false,
            focused_issue_id: None,
            document_scope: false,
            pages: PageChecks::new(None),
            pages_needed: false,
            agent_editing: false,
            preferences,
            delay: CHECK_DELAY_MS,
            timer_pending: false,
            current_page_id,
            held: BTreeSet::new(),
            next_hold: 0,
            linter_disabled,
            pending: BTreeSet::new(),
            disposed: false,
        }
    }

    fn recompute(&mut self) {
        let enabled = self.panel_visible || self.holders > 0;
        if enabled != self.enabled {
            self.enabled = enabled;
            self.pending.insert(W_ENABLED);
        }
        let pages_needed = self.enabled && self.document_scope;
        if pages_needed != self.pages_needed {
            self.pages_needed = pages_needed;
            self.pending.insert(W_PAGES_NEEDED);
        }
    }

    fn schedule(&mut self, wait: f64) {
        self.delay = wait;
        self.timer_pending = true;
    }

    fn cancel(&mut self) {
        self.timer_pending = false;
    }

    fn set_snapshot(&mut self, next: Option<DesignCheckSnapshot>) {
        let changed = !matches!((&self.snapshot, &next), (None, None));
        if changed {
            self.snapshot = next;
            self.pending.insert(W_SNAPSHOT);
        }
    }

    fn view<'a, E: DesignCheckEditor>(
        host: &'a mut E,
        current_page_id: &'a str,
        agent_editing: bool,
        preferences: &'a DesignCheckPreferences,
    ) -> SessionPages<'a, E> {
        SessionPages {
            editor: host,
            current_page_id,
            agent_editing,
            preferences,
        }
    }

    fn run<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        self.cancel();
        if !self.enabled {
            return Ok(());
        }
        if host.is_interactive_editing() {
            self.schedule(CHECK_DELAY_MS);
            return Ok(());
        }
        let page_id = self.current_page_id.clone();
        let issues = check_page(host.graph(), &self.preferences, &page_id)?;
        self.set_snapshot(Some(DesignCheckSnapshot { page_id, issues }));
        Ok(())
    }

    fn flush<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        if self.disposed {
            self.pending.clear();
            return Ok(());
        }
        while let Some(id) = self.pending.pop_first() {
            match id {
                W_ENABLED => {
                    if self.enabled {
                        self.run(host)?;
                    } else {
                        self.cancel();
                        self.set_snapshot(None);
                        host.set_design_issue_highlight(None);
                    }
                }
                W_LINTER => {
                    if self.enabled {
                        self.run(host)?;
                    }
                    if self.pages_needed {
                        let preferences = self.preferences.clone();
                        let current = self.current_page_id.clone();
                        let agent = self.agent_editing;
                        let view = Self::view(host, &current, agent, &preferences);
                        self.pages.invalidate_all(&view);
                    }
                }
                W_PAGES_NEEDED => {
                    if self.pages_needed {
                        let preferences = self.preferences.clone();
                        let current = self.current_page_id.clone();
                        let agent = self.agent_editing;
                        let view = Self::view(host, &current, agent, &preferences);
                        self.pages.start(&view);
                    } else {
                        self.pages.stop();
                    }
                }
                W_SNAPSHOT => {
                    let Some(current) = self.snapshot.clone() else {
                        continue;
                    };
                    self.pages.report(&current.page_id, current.issues.clone());
                    if let Some(focused) = &self.focused_issue_id
                        && !current.issues.iter().any(|issue| {
                            issue.get("id").and_then(Value::as_str) == Some(focused.as_str())
                        })
                    {
                        self.focused_issue_id = None;
                    }
                }
                W_CURRENT_PAGE => {
                    self.focused_issue_id = None;
                    host.set_design_issue_highlight(None);
                    let cached = if self.enabled {
                        self.pages.fresh(&self.current_page_id).cloned()
                    } else {
                        None
                    };
                    if let Some(cached) = cached {
                        let page_id = self.current_page_id.clone();
                        self.set_snapshot(Some(DesignCheckSnapshot {
                            page_id,
                            issues: cached,
                        }));
                    }
                    if self.enabled {
                        self.schedule(CHECK_DELAY_MS);
                    }
                }
                W_SCENE_VERSION if self.enabled && !self.agent_editing => {
                    self.schedule(CHECK_DELAY_MS);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// `panelVisible.value = visible`.
    pub fn set_panel_visible<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        visible: bool,
    ) -> Result<(), String> {
        if self.panel_visible == visible {
            return Ok(());
        }
        self.panel_visible = visible;
        self.recompute();
        self.flush(host)
    }

    /// `const release = holdChecks()`: returns the release token.
    pub fn hold_checks<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<u64, String> {
        let id = self.next_hold;
        self.next_hold += 1;
        self.held.insert(id);
        self.holders += 1;
        self.recompute();
        self.flush(host)?;
        Ok(id)
    }

    /// Calls the release closure `holdChecks` returned; a second call does nothing.
    pub fn release_checks<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        id: u64,
    ) -> Result<bool, String> {
        if !self.held.remove(&id) {
            return Ok(false);
        }
        self.holders = self.holders.saturating_sub(1);
        self.recompute();
        self.flush(host)?;
        Ok(true)
    }

    /// `documentScope.value = on`.
    pub fn set_document_scope<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        on: bool,
    ) -> Result<(), String> {
        if self.document_scope == on {
            return Ok(());
        }
        self.document_scope = on;
        self.recompute();
        self.flush(host)
    }

    /// The linter preferences changed (`watch(linter, ...)`).
    pub fn set_preferences<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        preferences: DesignCheckPreferences,
    ) -> Result<(), String> {
        let disabled = preferences.disabled_rules.join("\n");
        if preferences.preset == self.preferences.preset && disabled == self.linter_disabled {
            return Ok(());
        }
        self.preferences = preferences;
        self.linter_disabled = disabled;
        self.pending.insert(W_LINTER);
        self.flush(host)
    }

    /// `state.currentPageId` changed (`watch(() => state.currentPageId, ...)`).
    pub fn set_current_page<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        page_id: &str,
    ) -> Result<(), String> {
        if self.current_page_id == page_id {
            return Ok(());
        }
        self.current_page_id = page_id.to_owned();
        self.pending.insert(W_CURRENT_PAGE);
        self.flush(host)
    }

    /// `state.sceneVersion` changed (`watch(() => state.sceneVersion, ...)`).
    pub fn scene_changed<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        self.pending.insert(W_SCENE_VERSION);
        self.flush(host)
    }

    /// `checkNow` / `run()`: checks the current page at once.
    pub fn check_now<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        self.run(host)?;
        self.flush(host)
    }

    /// The host timer scheduled for [`timer_pending`](Self::timer_pending) fired.
    pub fn fire<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        if !self.timer_pending {
            return Ok(());
        }
        self.timer_pending = false;
        self.run(host)?;
        self.flush(host)
    }

    /// `highlightIssue(issue)`: sets (or with `None` clears) the canvas highlight.
    pub fn highlight_issue<E: DesignCheckEditor>(&mut self, host: &mut E, issue: Option<&Value>) {
        host.set_design_issue_highlight(issue.map(highlight_for_issue));
    }

    /// `openIssue(issue)`: selects the issue's layer, on its page, keeps it in view and marks
    /// the row as focused.
    pub fn open_issue<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        issue: &Value,
    ) -> Result<(), String> {
        let page_id = issue
            .get("pageId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let node_id = issue
            .get("nodeId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let issue_id = issue
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if page_id != self.current_page_id
            && host
                .graph()
                .node(&JsString::from(page_id.as_str()))
                .is_some()
        {
            host.switch_page(&page_id)?;
            // The await lets the current-page watcher run before the re-check.
            self.set_current_page(host, &page_id)?;
            self.run(host)?;
        }
        self.focused_issue_id = Some(issue_id);
        if host
            .graph()
            .node(&JsString::from(node_id.as_str()))
            .is_none()
        {
            self.flush(host)?;
            return Ok(());
        }
        host.select(std::slice::from_ref(&node_id));
        host.reveal_nodes(std::slice::from_ref(&node_id));
        self.flush(host)
    }

    /// `applyFixes(requests)`: applies fixes, and re-checks right away when any changed the graph.
    pub fn apply_fixes<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        requests: &[Value],
    ) -> Result<(), String> {
        let parsed = parse_lint_fix_requests(requests)?;
        if host.apply_lint_fixes(&parsed)? > 0.0 {
            self.run(host)?;
        }
        self.flush(host)
    }

    /// `holdForAgent(editing)`: holds checks while an agent's reply runs.
    pub fn hold_for_agent<E: DesignCheckEditor>(
        &mut self,
        host: &mut E,
        editing: bool,
    ) -> Result<(), String> {
        let _ = host;
        if self.agent_editing == editing {
            return Ok(());
        }
        self.agent_editing = editing;
        if !editing && self.enabled {
            self.schedule(0.0);
        }
        Ok(())
    }

    /// `editor.onEditorEvent('graph:replaced', ...)`.
    pub fn graph_replaced<E: DesignCheckEditor>(&mut self, host: &mut E) -> Result<(), String> {
        self.set_snapshot(None);
        if self.pages_needed {
            let preferences = self.preferences.clone();
            let current = self.current_page_id.clone();
            let agent = self.agent_editing;
            let view = Self::view(host, &current, agent, &preferences);
            self.pages.invalidate_all(&view);
        }
        if self.enabled {
            self.schedule(0.0);
        }
        self.flush(host)
    }

    fn touch<E: DesignCheckEditor>(&mut self, host: &mut E, node_id: Option<&str>) {
        let page = page_of(host.graph(), node_id);
        let preferences = self.preferences.clone();
        let current = self.current_page_id.clone();
        let agent = self.agent_editing;
        let view = Self::view(host, &current, agent, &preferences);
        self.pages.invalidate(&view, page.as_deref());
    }

    fn focused_node_id(&self) -> Option<String> {
        let id = self.focused_issue_id.as_ref()?;
        let snapshot = self.snapshot.as_ref()?;
        snapshot
            .issues
            .iter()
            .find(|issue| issue.get("id").and_then(Value::as_str) == Some(id.as_str()))
            .and_then(|issue| issue.get("nodeId").and_then(Value::as_str))
            .map(str::to_owned)
    }

    fn parent_text(parent: &ParentArg) -> Option<String> {
        match parent {
            Field::Value(Some(id)) if !id.0.is_empty() => Some(String::from_utf16_lossy(&id.0)),
            _ => None,
        }
    }

    /// One node event of the graph journal, as `graph.onNodeEvents` delivers it.
    pub fn node_event<E: DesignCheckEditor>(&mut self, host: &mut E, event: &NodeEvent) {
        match event {
            NodeEvent::Created(node) => {
                let id = node.id.value().map(|id| String::from_utf16_lossy(&id.0));
                self.touch(host, id.as_deref());
            }
            NodeEvent::Updated(id, _) => {
                let id = String::from_utf16_lossy(&id.0);
                self.touch(host, Some(&id));
            }
            NodeEvent::Deleted(id, parent) => {
                let parent_id = Self::parent_text(parent);
                self.touch(host, parent_id.as_deref());
                let id = String::from_utf16_lossy(&id.0);
                if self.focused_node_id().as_deref() == Some(id.as_str()) {
                    self.focused_issue_id = None;
                }
            }
            NodeEvent::Reparented(_, old_parent, new_parent) => {
                let old = Self::parent_text(old_parent);
                let new = Some(String::from_utf16_lossy(&new_parent.0));
                self.touch(host, old.as_deref());
                self.touch(host, new.as_deref());
            }
            NodeEvent::Reordered(_, parent, _, previous_parent) => {
                let parent_id = Some(String::from_utf16_lossy(&parent.0));
                let previous = Self::parent_text(previous_parent);
                self.touch(host, parent_id.as_deref());
                self.touch(host, previous.as_deref());
            }
            NodeEvent::PreviewUpdated(_, _) => {}
        }
    }

    /// `dispose()`: cancels the timer, stops the page checks and the watchers.
    pub fn dispose(&mut self) {
        self.cancel();
        self.pages.stop();
        self.pending.clear();
        self.disposed = true;
    }
}
