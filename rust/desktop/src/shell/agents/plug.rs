//! Plugging an agent in: choose it, open it, it is here.

use app_presence::brand::Brand;
use pairdraw_mcp_install::{MCPClientEntryState, MCPClientState, McpClientId};
use slint::ComponentHandle as _;

use super::{With, crew, update, words};
use crate::shell::Shell;
use crate::shell::language::native;
use crate::shell::settings::SettingsPage;
use crate::{AgentClientData, AgentsUi, MainWindow};

/// The agents with a brand of their own, in the order of the drawing; the others are behind
/// "Another app".
const CLIENTS: [(McpClientId, &str, &str); 5] = [
    (McpClientId::ClaudeCode, "claude", "Claude Code"),
    (McpClientId::Codex, "codex", "Codex"),
    (McpClientId::GeminiCli, "gemini", "Gemini"),
    (McpClientId::Cursor, "cursor", "Cursor"),
    (McpClientId::Omp, "omp", "omp"),
];

#[derive(Default)]
pub(super) struct PlugState {
    /// 0 closed, 1 choose, 2 waiting for it, 3 it is here.
    stage: i32,
    /// The brand that is waited for, and what it is called.
    agent: String,
    name: String,
    /// The switch that was just turned on, until its file is written.
    asked: Option<McpClientId>,
    /// The session that arrived.
    session: String,
    copied: String,
    timer: slint::Timer,
}

impl Shell {
    pub fn open_plug(&mut self) {
        self.agents.borrow_mut().plug = PlugState {
            stage: 1,
            ..PlugState::default()
        };
        self.mcp_refresh();
        self.show_plug();
    }

    fn close_plug(&mut self) {
        self.agents.borrow_mut().plug = PlugState::default();
        self.show_plug();
    }

    /// The clients of this Mac changed, or the one that was switched on is written.
    pub(in crate::shell) fn show_plug(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<AgentsUi>();
        let mcp = &self.services_ui.mcp;
        {
            let mut state = self.agents.borrow_mut();
            let plug = &mut state.plug;
            // Written: now it only has to be opened.
            if let Some(asked) = plug.asked
                && mcp.pending.is_none()
            {
                plug.asked = None;
                let on = mcp.statuses.iter().any(|status| {
                    status.id == asked
                        && status.state == MCPClientState::Entry(MCPClientEntryState::Added)
                });
                if on
                    && plug.stage == 1
                    && let Some((_, agent, name)) = CLIENTS.iter().find(|one| one.0 == asked)
                {
                    plug.stage = 2;
                    (*agent).clone_into(&mut plug.agent);
                    (*name).clone_into(&mut plug.name);
                }
            }
        }
        let state = self.agents.borrow();
        let plug = &state.plug;
        let rows = CLIENTS
            .iter()
            .map(|(id, agent, name)| {
                let status = mcp.statuses.iter().find(|status| status.id == *id);
                let installed = status.is_none_or(|status| status.installed);
                let entry = status.map(|status| &status.state);
                let own = matches!(
                    entry,
                    Some(
                        MCPClientState::Entry(
                            MCPClientEntryState::Custom | MCPClientEntryState::Manual
                        ) | MCPClientState::Unreadable
                    )
                );
                AgentClientData {
                    id: id.as_str().into(),
                    agent: (*agent).into(),
                    name: (*name).into(),
                    detail: match status {
                        None => native("plugLooking").to_owned(),
                        Some(_) if !installed => native("plugNotFound").to_owned(),
                        Some(status)
                            if own
                                || status.state
                                    == MCPClientState::Entry(MCPClientEntryState::Outdated) =>
                        {
                            crate::shell::services::mcp_client_note(status)
                        }
                        Some(_) => native(if cfg!(target_os = "macos") {
                            "plugOnThisMac"
                        } else {
                            "plugOnThisPc"
                        })
                        .to_owned(),
                    }
                    .into(),
                    on: entry == Some(&MCPClientState::Entry(MCPClientEntryState::Added)),
                    busy: status.is_none() || mcp.pending == Some(*id),
                    manual: status.is_some() && (!installed || own),
                    copied: plug.copied == id.as_str(),
                }
            })
            .collect();
        update(&ui.get_clients(), rows, |rows| ui.set_clients(rows));
        ui.set_plug_agent(plug.agent.as_str().into());
        ui.set_plug_name(plug.name.as_str().into());
        ui.set_plug_prompt(native("plugPrompt").into());
        ui.set_prompt_copied(plug.copied == "prompt");
        ui.set_may_draw(!self.drawing_is_off());
        ui.set_only_selection(mcp.selection_only);
        ui.set_plug(plug.stage);
    }

    /// A session began: when its brand is the one waited for, the last stage opens.
    pub(super) fn plugged_in(&mut self, session: &str) {
        let agent = crew(|crew| crew.agents.get(session).cloned());
        let Some(agent) = agent else { return };
        let brand = words::brand_id(agent.brand);
        {
            let mut state = self.agents.borrow_mut();
            let plug = &mut state.plug;
            if plug.stage != 2 || plug.agent != brand || agent.brand == Brand::Other {
                return;
            }
            plug.stage = 3;
            plug.name.clone_from(&agent.name);
            session.clone_into(&mut plug.session);
        }
        self.show_plug();
    }

    fn plug_toggled(&mut self, id: &str, on: bool) {
        if on {
            let asked = CLIENTS.iter().find(|one| one.0.as_str() == id);
            self.agents.borrow_mut().plug.asked = asked.map(|one| one.0);
        }
        self.mcp_toggle(id, on);
        self.show_plug();
    }

    fn plug_copies(&mut self, what: &str, text: &str) {
        if !crate::shell::copy_to_clipboard(text) {
            return;
        }
        what.clone_into(&mut self.agents.borrow_mut().plug.copied);
        self.show_plug();
        let weak = self.self_ref.clone();
        self.agents.borrow().plug.timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(1500),
            move || {
                if let Some(shell) = weak.upgrade()
                    && let Ok(shell) = shell.try_borrow()
                {
                    shell.agents.borrow_mut().plug.copied.clear();
                    shell.show_plug();
                }
            },
        );
    }

    /// The tools that change a document, by what the manifest says of them.
    fn drawing_tools(&self) -> Vec<String> {
        pairdraw_mcp_manifest::list_tools_for_policy(
            &pairdraw_mcp_manifest::policy::ToolPolicy::default(),
            true,
        )
        .iter()
        .filter(|tool| tool["annotations"]["readOnlyHint"] == false)
        .filter_map(|tool| tool["name"].as_str())
        // Opening and closing files is not drawing.
        .filter(|name| *name != "document")
        .map(ToOwned::to_owned)
        .collect()
    }

    fn drawing_is_off(&self) -> bool {
        let off = &self.services_ui.mcp.disabled_tools;
        !off.is_empty() && self.drawing_tools().iter().all(|tool| off.contains(tool))
    }

    fn set_drawing(&mut self, on: bool) {
        let tools = self.drawing_tools();
        self.mcp_set_tools_enabled(&tools, on);
        self.mcp_restart_server();
        self.show_plug();
    }

    fn set_only_selection(&mut self, on: bool) {
        if self.services_ui.mcp.selection_only != on {
            self.mcp_toggle_local_pref("selection-only");
            self.mcp_restart_server();
        }
        self.show_plug();
    }

    /// "Watch it draw": the agents' tab opens and the view follows the one that came.
    fn watch_agent(&mut self) {
        let session = self.agents.borrow().plug.session.clone();
        self.close_plug();
        self.choose_panel_view("agents");
        if !session.is_empty() {
            self.follow_session(&session);
        }
    }

    /// An agent that left is waited for again, by its brand.
    pub fn reconnect_agent(&mut self, session: &str) {
        let agent = crew(|crew| crew.agents.get(session).cloned());
        let Some(agent) = agent else { return };
        self.agents.borrow_mut().plug = PlugState {
            stage: 2,
            agent: words::brand_id(agent.brand).to_owned(),
            name: agent.name,
            ..PlugState::default()
        };
        self.show_plug();
    }

    fn plug_other(&mut self) {
        self.close_plug();
        self.open_settings_at(SettingsPage::Assistants);
    }
}

pub(super) fn install(window: &MainWindow, with: &With) {
    let ui = window.global::<AgentsUi>();
    let run = with.clone();
    ui.on_open_plug(move || run(&|shell| shell.open_plug()));
    let run = with.clone();
    ui.on_close_plug(move || run(&|shell| shell.close_plug()));
    let run = with.clone();
    ui.on_plug_toggled(move |id, on| run(&|shell| shell.plug_toggled(&id, on)));
    let run = with.clone();
    ui.on_plug_copy(move |id| {
        run(&|shell| {
            // What a client is told to start, for one whose file is written by hand.
            let store = shell.workspace.borrow().mcp_client_store.clone();
            let Ok(command) = store.lock().map(|store| store.command().to_owned()) else {
                return;
            };
            shell.plug_copies(&id, &command);
        });
    });
    let run = with.clone();
    ui.on_plug_other(move || run(&|shell| shell.plug_other()));
    let run = with.clone();
    ui.on_copy_prompt(move || run(&|shell| shell.plug_copies("prompt", native("plugPrompt"))));
    let run = with.clone();
    ui.on_plug_back(move || run(&|shell| shell.open_plug()));
    let run = with.clone();
    ui.on_set_may_draw(move |on| run(&|shell| shell.set_drawing(on)));
    let run = with.clone();
    ui.on_set_only_selection(move |on| run(&|shell| shell.set_only_selection(on)));
    let run = with.clone();
    ui.on_watch(move || run(&|shell| shell.watch_agent()));
    let run = with.clone();
    ui.on_reconnect(move |session| run(&|shell| shell.reconnect_agent(&session)));
}
