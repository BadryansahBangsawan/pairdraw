//! The Problem log page: what the app recorded in this session, to copy or save as a report.

use std::rc::Rc;

use serde_json::{Value, json};

use super::{
    Choices, Group, SettingsPage, button, count_of, kind, native, on_device, part, row, tr,
};
use crate::SettingsRowData;
use crate::diagnostics_events::{DiagnosticEvent, SharedDiagnostics};
use crate::shell::alert::{Question, QuestionKind};
use crate::shell::dialogs::Ask;
use crate::shell::{Shell, ToastTone};

const ENABLED_KEY: &str = "pairdraw:diagnostics-enabled";
const KEEP_KEY: &str = "pairdraw:diagnostics-retention";
const KEEP_OPTIONS: [usize; 4] = [100, 500, 1000, 5000];
const KEEP_DEFAULT: usize = 500;
/// Rows shown at first and added by each "Show more".
const PAGE_SIZE: usize = 20;

/// The filters of the page.
#[derive(Default)]
pub(super) struct LogState {
    /// Every event, not only errors and warnings.
    all_levels: bool,
    /// The chosen part of the app, `None` for all.
    category: Option<String>,
    /// How often "Show more" was pressed.
    more: usize,
}

/// The parts of the app that recorded something, newest first.
fn categories(events: &[DiagnosticEvent]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for event in events.iter().rev() {
        if !out.contains(&event.category) {
            out.push(event.category.clone());
        }
    }
    out
}

fn category_label(category: &str) -> &str {
    match category {
        "ai" => tr("diagnostics", "categoryAI", "AI"),
        "document" => tr("panels", "document", "Document"),
        "renderer" => tr("diagnostics", "categoryRenderer", "Renderer"),
        "storage" => tr("diagnostics", "categoryStorage", "Storage"),
        "sync" => tr("diagnostics", "categorySync", "Sync"),
        "mcp" => native("pageAssistants"),
        "recovery" => tr("diagnostics", "categoryRecovery", "Recovery"),
        "performance" => tr("diagnostics", "categoryPerformance", "Performance"),
        "runtime" => tr("diagnostics", "categoryRuntime", "Runtime"),
        other => other,
    }
}

impl Shell {
    fn diagnostics_log(&self) -> SharedDiagnostics {
        Rc::clone(&self.workspace.borrow().diagnostics)
    }

    fn log_keeps(&self) -> usize {
        self.workspace
            .borrow()
            .storage
            .get(KEEP_KEY)
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|value| (50..=20_000).contains(value))
            .unwrap_or(KEEP_DEFAULT)
    }

    pub(super) fn log_keeps_changed(&self) -> bool {
        self.log_keeps() != KEEP_DEFAULT
    }

    pub fn record_diagnostic(&mut self, level: &str, category: &str, message: &str) {
        if !self.stored_switch(ENABLED_KEY, true) {
            return;
        }
        let keep = self.log_keeps();
        self.diagnostics_log()
            .borrow_mut()
            .record(level, category, message, keep);
        if self.settings_open && self.settings.page == SettingsPage::Log {
            self.refresh_settings();
        }
    }

    pub(super) fn log_choices(&self, id: &str) -> Option<Choices> {
        let state = &self.settings.log;
        Some(match id {
            "log.keep" => {
                let current = self.log_keeps();
                let mut values = KEEP_OPTIONS.to_vec();
                if !values.contains(&current) {
                    values.push(current);
                    values.sort_unstable();
                }
                Choices {
                    label: native("keepLast").to_owned(),
                    options: values
                        .iter()
                        .map(|value| (value.to_string(), value.to_string()))
                        .collect(),
                    current: current.to_string(),
                }
            }
            "log.level" => Choices {
                label: tr("diagnostics", "filterLevel", "Event level").to_owned(),
                options: vec![
                    (
                        "problems".to_owned(),
                        tr("diagnostics", "filterProblems", "Errors and warnings").to_owned(),
                    ),
                    (
                        "all".to_owned(),
                        tr("diagnostics", "filterAll", "All").to_owned(),
                    ),
                ],
                current: if state.all_levels { "all" } else { "problems" }.to_owned(),
            },
            "log.part" => {
                let log = self.diagnostics_log();
                let mut options = vec![(String::new(), native("allParts").to_owned())];
                options.extend(
                    categories(&log.borrow().events)
                        .into_iter()
                        .map(|category| {
                            let label = category_label(&category).to_owned();
                            (category, label)
                        }),
                );
                Choices {
                    label: tr("diagnostics", "filterCategory", "Event category").to_owned(),
                    current: state
                        .category
                        .clone()
                        .filter(|chosen| options.iter().any(|(category, _)| category == chosen))
                        .unwrap_or_default(),
                    options,
                }
            }
            _ => return None,
        })
    }

    pub(super) fn log_choose(&mut self, id: &str, value: &str) {
        match id {
            "log.keep" => {
                if let Ok(keep) = value.parse::<usize>() {
                    self.workspace.borrow_mut().storage.set(KEEP_KEY, value);
                    self.diagnostics_log().borrow_mut().prune(keep);
                }
            }
            "log.level" => self.settings.log.all_levels = value == "all",
            "log.part" => {
                self.settings.log.category = (!value.is_empty()).then(|| value.to_owned());
            }
            _ => return,
        }
        self.settings.log.more = 0;
    }

    pub(super) fn log_reset_keep(&mut self) {
        self.workspace.borrow_mut().storage.remove(KEEP_KEY);
        self.diagnostics_log().borrow_mut().prune(KEEP_DEFAULT);
    }

    pub(super) fn log_settings_rows(&self) -> Vec<SettingsRowData> {
        vec![
            SettingsRowData {
                on: self.stored_switch(ENABLED_KEY, true),
                detail: on_device("recordDetail").into(),
                ..row(
                    "log.record",
                    kind::SWITCH,
                    "activity",
                    &on_device("recordProblems"),
                )
            },
            self.list_row("log.keep", "list"),
        ]
    }

    pub(super) fn log_page(&self) -> Vec<Group> {
        let mut groups = vec![Group::rows("log", "", self.log_settings_rows())];
        let log = self.diagnostics_log();
        let log = log.borrow();
        if log.events.is_empty() {
            let empty = row("log.empty", kind::LINE, "", native("noProblems"));
            groups.push(Group::rows("events", "", vec![empty]));
            return groups;
        }
        let part = self.list_row("log.part", "");
        groups.push(Group {
            rows: vec![
                SettingsRowData {
                    narrow: false,
                    ..self.list_row("log.level", "")
                },
                part,
            ],
            buttons: vec![
                button("log.copy", tr("common", "copy", "Copy"), "copy"),
                button("log.save", tr("common", "save", "Save"), "download"),
                button("log.clear", tr("diagnostics", "clear", "Clear"), "trash-2"),
            ],
            ..Group::part("filters", part::FILTERS)
        });
        let chosen = self.choices("log.part").map(|choices| choices.current);
        let chosen = chosen.filter(|chosen| !chosen.is_empty());
        let matching: Vec<&DiagnosticEvent> = log
            .events
            .iter()
            .rev()
            .filter(|event| {
                (self.settings.log.all_levels
                    || matches!(event.level.as_str(), "warning" | "error"))
                    && chosen.as_ref().is_none_or(|part| *part == event.category)
            })
            .collect();
        let limit = PAGE_SIZE * (self.settings.log.more + 1);
        let total = matching.len();
        let mut rows: Vec<SettingsRowData> = matching
            .into_iter()
            .take(limit)
            .map(|event| {
                let mark = match event.level.as_str() {
                    "error" => "circle-alert",
                    "warning" => "triangle-alert",
                    _ => "activity",
                };
                // Hours and minutes; a copied log has the seconds.
                let time = event.timestamp.get(..5).unwrap_or(&event.timestamp);
                let message = crate::diagnostics_events::shown_message(&event.message);
                SettingsRowData {
                    detail: category_label(&event.category).into(),
                    value: crate::shell::dates::clock(time, &crate::shell::locale()).into(),
                    ..row(&event.id, kind::PROBLEM, mark, &message)
                }
            })
            .collect();
        let shown = rows.len();
        if rows.is_empty() {
            let none = tr(
                "diagnostics",
                "noMatchingEvents",
                "No events match these filters.",
            );
            rows.push(row("log.empty", kind::LINE, "", none));
        }
        groups.push(Group::rows("events", "", rows));
        if total > shown {
            groups.push(Group {
                hint: count_of(shown, total),
                buttons: vec![button(
                    "log.more",
                    tr("diagnostics", "showMore", "Show more"),
                    "",
                )],
                ..Group::part("more", part::MORE)
            });
        }
        groups
    }

    pub(super) fn log_press(&mut self, id: &str) {
        match id {
            "log.record" => {
                let next = !self.stored_switch(ENABLED_KEY, true);
                self.store_switch(ENABLED_KEY, next);
            }
            "log.more" => self.settings.log.more += 1,
            "log.copy" => self.copy_log(),
            "log.save" => self.save_log(),
            "log.clear" => self.ask(Question {
                kind: QuestionKind::ClearLog,
                heading: native("clearLogHeading").to_owned(),
                description: tr(
                    "diagnostics",
                    "clearDescription",
                    "This removes locally stored diagnostic events from this device.",
                )
                .to_owned(),
                aside: String::new(),
                cancel: tr("common", "cancel", "Cancel").to_owned(),
                confirm: tr("diagnostics", "clear", "Clear").to_owned(),
                danger: true,
                close_like: false,
            }),
            _ => {}
        }
    }

    pub(in crate::shell) fn clear_log(&mut self) {
        self.diagnostics_log().borrow_mut().events.clear();
        self.settings.log = LogState::default();
        self.refresh_settings();
        self.toast(native("logCleared"), ToastTone::Default);
    }

    fn log_report(&self) -> String {
        let log = self.diagnostics_log();
        let events: Vec<Value> = log
            .borrow()
            .events
            .iter()
            .map(|event| {
                json!({
                    "id": event.id,
                    "timestamp": event.timestamp,
                    "level": event.level,
                    "category": event.category,
                    "message": event.message,
                })
            })
            .collect();
        serde_json::to_string_pretty(&json!({
            "environment": {
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "app": "pairdraw-desktop",
            },
            "events": events,
        }))
        .unwrap_or_else(|_| "{}".to_owned())
    }

    fn copy_log(&mut self) {
        let report = self.log_report();
        match self.u6.os_clipboard.write_text(&report) {
            Ok(()) => self.toast(native("logCopied"), ToastTone::Default),
            Err(_) => {
                let failed = tr(
                    "diagnostics",
                    "copyFailed",
                    "Could not copy diagnostics to the clipboard.",
                );
                self.toast(failed, ToastTone::Error);
            }
        }
    }

    fn save_log(&mut self) {
        let report = self.log_report();
        let name = "pairdraw-diagnostics.json".to_owned();
        self.ask_path(Ask::Save(name), move |shell, path| {
            match std::fs::write(&path, report.as_bytes()) {
                Ok(()) => shell.toast(native("logSaved"), ToastTone::Default),
                Err(_) => {
                    let failed = tr("diagnostics", "saveFailed", "Could not save diagnostics.");
                    shell.toast(failed, ToastTone::Error);
                }
            }
        });
    }
}
