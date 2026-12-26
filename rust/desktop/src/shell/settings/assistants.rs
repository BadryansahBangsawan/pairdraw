//! The AI assistants page: whether the app's local server runs, the assistants found on this
//! computer, what they may do, and the page with each single action.

use pairdraw_mcp_manifest::policy::ToolDescriptor;

use super::{Group, SettingsPage, button, count_of, device, kind, native, part, row, tr};
use crate::mcp::{McpRuntimeStatus, default_mcp_root};
use crate::shell::Shell;
use crate::shell::language::fill;
use crate::shell::services::{
    mcp_client_is_locked, mcp_client_is_on, mcp_client_note, mcp_configurable_tools,
};
use crate::{SettingsButtonData, SettingsRowData};

/// The actions by what they touch: the id of the group, its text and its tools.
const ACTION_GROUPS: [(&str, &str, &[&str]); 7] = [
    (
        "actions.read",
        "actionsRead",
        &[
            "analyze",
            "ask_person",
            "describe",
            "diff",
            "find_nodes",
            "fonts",
            "get_code",
            "get_codegen_prompt",
            "get_node",
            "get_page_tree",
            "get_style",
            "list_documents",
            "read_skill",
            "selection",
            "viewport",
        ],
    ),
    (
        "actions.change",
        "actionsChange",
        &[
            "batch_update",
            "combine",
            "delete_node",
            "history",
            "import",
            "lint",
            "notes",
            "page",
            "render",
            "reparent_node",
            "set_appearance",
            "set_image_fill",
            "set_layout",
            "set_reactions",
            "set_text",
            "update_node",
        ],
    ),
    (
        "actions.components",
        "actionsComponents",
        &["component", "design_memory", "tokens", "variables"],
    ),
    (
        "actions.export",
        "actionsExport",
        &["export", "export_image"],
    ),
    (
        "actions.files",
        "actionsFiles",
        &["document", "list_recent_files", "new_document", "open_file"],
    ),
    ("actions.web", "actionsWeb", &["browser"]),
    ("actions.paid", "actionsPaid", &["image_ai"]),
];

/// The group of an action. One this list does not know goes by whether it changes anything.
fn group_of(tool: &ToolDescriptor) -> &'static str {
    ACTION_GROUPS
        .iter()
        .find(|(_, _, tools)| tools.contains(&tool.name.as_str()))
        .map_or(
            if tool.effect == "read" {
                "actions.read"
            } else {
                "actions.change"
            },
            |(id, _, _)| id,
        )
}

/// `get_page_tree` as `Get page tree`.
fn action_label(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + letters.as_str()
    })
}

/// What the page calls an action and says of it. The notes are a part of the app with words of its
/// own; the other actions are told as the assistant is told.
fn action_words(tool: &ToolDescriptor) -> (String, String) {
    if tool.name == "notes" {
        return (native("notes").to_owned(), native("actionNotes").to_owned());
    }
    (
        action_label(&tool.name),
        action_detail(&tool.description).to_owned(),
    )
}

/// The first sentence of what the assistant is told about the action.
fn action_detail(description: &str) -> &str {
    let line = description.lines().next().unwrap_or_default().trim();
    let end = line.find(". ").map_or(line.len(), |at| at + 1);
    line[..end].trim_end_matches('.')
}

/// The brand of an assistant's app, as `Agents` in the markup knows it; its own id for one without a logo.
fn brand_of(client: &str) -> &str {
    ["claude", "codex", "gemini", "cursor", "omp"]
        .into_iter()
        .find(|brand| client.split('-').next() == Some(*brand))
        .unwrap_or(client)
}

impl Shell {
    /// Reads what the page shows: the stored switches and the assistants of this computer.
    pub(super) fn prepare_assistants(&mut self) {
        self.load_mcp_settings();
        if self.services_ui.mcp.statuses.is_empty() && !self.services_ui.mcp.loading {
            self.mcp_refresh();
        }
    }

    pub(super) fn assistants_page(&self) -> Vec<Group> {
        let mcp = &self.services_ui.mcp;
        let mut groups = Vec::new();
        let starting = mcp.restarting || mcp.status == McpRuntimeStatus::Starting;
        if let Some(failure) = &mcp.failure {
            let copied = mcp.failure_copied;
            groups.push(Group {
                title: failure.0.clone(),
                hint: failure.1.clone(),
                busy: starting,
                buttons: vec![
                    SettingsButtonData {
                        solid: true,
                        ..button(
                            "mcp.restart",
                            tr("notifications", "canvasTryAgain", "Try again"),
                            "",
                        )
                    },
                    button(
                        "mcp.copy-failure",
                        if copied {
                            tr("common", "copied", "Copied")
                        } else {
                            tr("automation", "mcpFailureCopy", "Copy details")
                        },
                        "copy",
                    ),
                ],
                ..Group::part("failure", part::ERROR)
            });
        } else {
            groups.push(self.server_group(starting));
            if self.mcp_needs_restart() && !starting {
                groups.push(Group {
                    hint: native("restartNotice").to_owned(),
                    buttons: vec![SettingsButtonData {
                        solid: true,
                        ..button("mcp.restart", native("restart"), "")
                    }],
                    ..Group::part("restart", part::NOTE)
                });
            }
            groups.push(self.clients_group());
            if let Some((error, heading, description)) = &mcp.alert {
                groups.push(Group {
                    title: heading.clone(),
                    hint: description.clone(),
                    ..Group::part("client", if *error { part::ERROR } else { part::NOTE })
                });
            }
        }
        groups.push(self.limits_group());
        groups
    }

    pub(super) fn assistants_starting(&self) -> bool {
        let mcp = &self.services_ui.mcp;
        mcp.restarting || mcp.status == McpRuntimeStatus::Starting
    }

    /// The button in the head of the page. A failure and a pending change have a button of their own beside the reason.
    pub(super) fn assistants_action(&self) -> &'static str {
        let mcp = &self.services_ui.mcp;
        if mcp.failure.is_some() || (self.mcp_needs_restart() && !self.assistants_starting()) {
            ""
        } else if mcp.status == McpRuntimeStatus::Running || self.assistants_starting() {
            native("restart")
        } else {
            native("start")
        }
    }

    /// Whether the assistants' server runs, with the logo of each one connected now.
    fn server_group(&self, starting: bool) -> Group {
        let mcp = &self.services_ui.mcp;
        let running = mcp.status == McpRuntimeStatus::Running;
        let connected = self.connected_agents();
        let title = if starting {
            native("assistantsStarting").to_owned()
        } else if !running {
            native("assistantsOff").to_owned()
        } else if connected.is_empty() {
            native("assistantsReady").to_owned()
        } else {
            fill(
                native("assistantsConnected"),
                &[("count", &connected.len().to_string())],
            )
        };
        Group {
            title,
            hint_key: if running && !starting { "on" } else { "" },
            busy: starting,
            rows: connected
                .iter()
                .map(|(brand, name)| SettingsRowData {
                    agent: brand.as_str().into(),
                    ..row("", kind::LINE, "", name)
                })
                .collect(),
            ..Group::part("server", part::SERVER)
        }
    }

    /// The assistants found on this computer, and the address for any other.
    fn clients_group(&self) -> Group {
        let mcp = &self.services_ui.mcp;
        let mut rows: Vec<SettingsRowData> = mcp
            .statuses
            .iter()
            .filter(|status| status.installed)
            .map(|status| SettingsRowData {
                detail: mcp_client_note(status).into(),
                on: mcp_client_is_on(status),
                off: mcp_client_is_locked(status, mcp.pending),
                agent: brand_of(status.id.as_str()).into(),
                ..row(
                    &format!("client.{}", status.id.as_str()),
                    kind::SWITCH,
                    "",
                    status.name,
                )
            })
            .collect();
        if rows.is_empty() && !mcp.loading {
            let none = fill(native("noAssistants"), &[("device", device())]);
            rows.push(row("mcp.none", kind::LINE, "", &none));
        }
        rows.push(SettingsRowData {
            detail: mcp.endpoint.as_str().into(),
            value: if mcp.endpoint_copied {
                tr("common", "copied", "Copied")
            } else {
                native("copyAddress")
            }
            .into(),
            button_icon: super::icon("copy"),
            ..row("mcp.copy", kind::BUTTON, "plug", native("anotherApp"))
        });
        Group {
            refresh: tr("automation", "mcpClientsRefresh", "Check again").to_owned(),
            busy: mcp.loading,
            ..Group::rows("clients", native("usePairdrawFrom"), rows)
        }
    }

    fn limits_group(&self) -> Group {
        let mcp = &self.services_ui.mcp;
        let tools = mcp_configurable_tools();
        let allowed = tools
            .iter()
            .filter(|tool| !mcp.disabled_tools.contains(&tool.name))
            .count();
        let chosen = mcp.root_directory.trim();
        let folder = if chosen.is_empty() {
            default_mcp_root()
        } else {
            chosen.to_owned()
        };
        let name = std::path::Path::new(&folder).file_name().map_or_else(
            || folder.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        Group::rows(
            "limits",
            native("mayDo"),
            vec![
                SettingsRowData {
                    value: count_of(allowed, tools.len()).into(),
                    ..row(
                        "actions",
                        kind::LINK,
                        "list-checks",
                        SettingsPage::Actions.label(),
                    )
                },
                SettingsRowData {
                    on: mcp.selection_only,
                    ..row(
                        "mcp.selection",
                        kind::SWITCH,
                        "square-dashed",
                        native("onlySelected"),
                    )
                },
                SettingsRowData {
                    on: self.stored_switch(super::ASK_ON_CANVAS_KEY, true),
                    ..row(
                        super::ASK_ON_CANVAS_KEY,
                        kind::SWITCH,
                        "message-circle-question",
                        native("askOnCanvas"),
                    )
                },
                SettingsRowData {
                    value: name.into(),
                    changed: !chosen.is_empty(),
                    ..row(
                        "mcp.folder",
                        kind::LINK,
                        "folder",
                        native("assistantsFolder"),
                    )
                },
                SettingsRowData {
                    on: mcp.auth_enabled,
                    ..row(
                        "mcp.token",
                        kind::SWITCH,
                        "key-round",
                        native("requireToken"),
                    )
                },
            ],
        )
    }

    pub(super) fn actions_page(&self) -> Vec<Group> {
        let query = self.settings.action_search.trim().to_lowercase();
        let disabled = &self.services_ui.mcp.disabled_tools;
        let tools = mcp_configurable_tools();
        let mut rows = Vec::new();
        for (id, text, _) in ACTION_GROUPS {
            let members: Vec<&ToolDescriptor> =
                tools.iter().filter(|tool| group_of(tool) == id).collect();
            let label = native(text);
            let whole = label.to_lowercase().contains(&query);
            let found: Vec<&&ToolDescriptor> = members
                .iter()
                .filter(|tool| whole || action_words(tool).0.to_lowercase().contains(&query))
                .collect();
            if found.is_empty() {
                continue;
            }
            let allowed = members
                .iter()
                .filter(|tool| !disabled.contains(&tool.name))
                .count();
            let open = !query.is_empty() || self.settings.unfolded.contains(id);
            rows.push(SettingsRowData {
                value: count_of(allowed, members.len()).into(),
                name: label.into(),
                on: allowed == members.len(),
                mixed: allowed > 0 && allowed < members.len(),
                open,
                ..row(id, kind::ACTIONS, "", label)
            });
            if open {
                rows.extend(found.into_iter().map(|tool| {
                    let (label, detail) = action_words(tool);
                    SettingsRowData {
                        detail: detail.into(),
                        on: !disabled.contains(&tool.name),
                        ..row(&format!("tool.{}", tool.name), kind::ACTION, "", &label)
                    }
                }));
            }
        }
        if rows.is_empty() {
            let query = self.settings.action_search.trim();
            let none = fill(native("noAction"), &[("query", query)]);
            rows.push(row("actions.none", kind::LINE, "", &none));
        }
        vec![
            Group::part("search", part::ACTION_SEARCH),
            Group::rows("list", "", rows),
        ]
    }

    pub(super) fn assistants_press(&mut self, id: &str) {
        match id {
            "mcp.restart" => self.mcp_restart_server(),
            "mcp.copy" => self.mcp_copy_endpoint(),
            "mcp.copy-failure" => self.mcp_copy_failure(),
            "mcp.folder" => self.mcp_choose_root_directory(),
            "mcp.selection" => self.mcp_toggle_local_pref("selection-only"),
            "mcp.token" => self.mcp_toggle_local_pref("auth"),
            "refresh:clients" => self.mcp_refresh(),
            _ => {
                if let Some(client) = id.strip_prefix("client.") {
                    let on = self
                        .services_ui
                        .mcp
                        .statuses
                        .iter()
                        .find(|status| status.id.as_str() == client)
                        .is_some_and(mcp_client_is_on);
                    self.mcp_toggle(client, !on);
                } else if let Some(tool) = id.strip_prefix("tool.") {
                    let allowed = self
                        .services_ui
                        .mcp
                        .disabled_tools
                        .iter()
                        .all(|name| name != tool);
                    self.mcp_set_tools_enabled(&[tool.to_owned()], !allowed);
                } else if let Some(group) = id.strip_prefix("all:") {
                    let names: Vec<String> = mcp_configurable_tools()
                        .into_iter()
                        .filter(|tool| group_of(tool) == group)
                        .map(|tool| tool.name)
                        .collect();
                    let disabled = &self.services_ui.mcp.disabled_tools;
                    let all = names.iter().all(|name| !disabled.contains(name));
                    self.mcp_set_tools_enabled(&names, !all);
                } else if let Some((group, _, _)) =
                    ACTION_GROUPS.iter().find(|(group, _, _)| *group == id)
                    && !self.settings.unfolded.remove(group)
                {
                    self.settings.unfolded.insert(group);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_its_group() {
        for tool in mcp_configurable_tools() {
            let groups = ACTION_GROUPS
                .iter()
                .filter(|(_, _, tools)| tools.contains(&tool.name.as_str()))
                .count();
            assert_eq!(groups, 1, "{} ({})", tool.name, tool.effect);
        }
    }

    #[test]
    fn an_app_shows_the_logo_of_its_brand() {
        assert_eq!(brand_of("claude-code"), "claude");
        assert_eq!(brand_of("gemini-cli"), "gemini");
        assert_eq!(brand_of("vscode"), "vscode");
    }

    #[test]
    fn an_action_reads_as_words() {
        assert_eq!(action_label("get_page_tree"), "Get page tree");
        assert_eq!(
            action_detail("Reads the page. Use it first."),
            "Reads the page"
        );
        assert_eq!(action_detail("Reads the page"), "Reads the page");
    }
}
