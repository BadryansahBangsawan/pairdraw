//! `--shot` states of the Settings window: the drawn screens and the states between them.

use std::sync::Arc;

use desktop_media::http::{
    BodyError, HttpClient, HttpError, HttpRequest, RawResponse, ResponseBody,
};
use pairdraw_desktop::mcp::McpRuntimeStatus;
use pairdraw_desktop::services::{
    MemoryMcpClientStore, failing_credential_store, memory_mcp_client_store,
};
use pairdraw_desktop::shell::Shell;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::{SettingsUi, headless_window};
use pairdraw_mcp_host::HttpClientSource;
use slint::ComponentHandle as _;

/// A service that refuses every key, or never answers.
#[derive(Clone, Copy)]
enum Service {
    Refuses,
    Silent,
}

struct Empty;

impl ResponseBody for Empty {
    fn read_bounded(&mut self, _max_bytes: usize) -> Result<Vec<u8>, BodyError> {
        Ok(Vec::new())
    }
}

impl HttpClientSource for Service {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(*self)
    }
}

impl HttpClient for Service {
    fn fetch(&mut self, request: &HttpRequest) -> Result<RawResponse, HttpError> {
        if matches!(self, Self::Silent) {
            loop {
                std::thread::park();
            }
        }
        Ok(RawResponse {
            status: 401,
            status_text: String::new(),
            url: request.url.clone(),
            headers: Vec::new(),
            body: Box::new(Empty),
        })
    }
}

/// Keeps a key for a service, in the memory of the picture.
fn keep_key(shell: &Shell, name: &str) -> Result<(), String> {
    let store = Arc::clone(&shell.workspace.borrow().credential_store);
    match name {
        "pexels" => pairdraw_desktop::media::set_stock_credential(
            &store,
            desktop_media::stock_photo::StockPhotoService::Pexels,
            "made-up",
        ),
        name => pairdraw_desktop::media::set_image_ai_key(&store, name, "made-up"),
    }
}

fn assistants(shell: &mut Shell, status: McpRuntimeStatus) {
    shell.workspace.borrow_mut().mcp_client_store =
        memory_mcp_client_store(MemoryMcpClientStore::preview());
    shell.mcp_refresh_sync();
    shell.services_ui.mcp.status = status;
}

pub fn show(shell: &std::rc::Rc<std::cell::RefCell<Shell>>, name: &str) -> Result<(), String> {
    let window = headless_window().ok_or_else(|| "no window".to_owned())?;
    let ui = window.global::<SettingsUi>();
    let mut shell = shell.borrow_mut();
    let page = match name {
        "look" => SettingsPage::Look,
        "canvas" => SettingsPage::Canvas,
        "shortcuts" => SettingsPage::Shortcuts,
        "files" => SettingsPage::Files,
        "fonts" => SettingsPage::Fonts,
        "toolbar" => SettingsPage::Toolbar,
        "images" | "images-keys" | "images-wrong" | "images-testing" => {
            for key in ["pexels", "openai"] {
                keep_key(&shell, key)?;
            }
            SettingsPage::Images
        }
        "images-locked" => {
            let store =
                failing_credential_store(desktop_services::credentials::BackendError::Locked);
            shell.workspace.borrow_mut().credential_store = store;
            // Refused once, it is not asked again.
            let _ = keep_key(&shell, "openai");
            SettingsPage::Images
        }
        "assistants" | "assistants-off" | "assistants-error" => {
            let status = match name {
                "assistants" => McpRuntimeStatus::Running,
                "assistants-off" => McpRuntimeStatus::Stopped,
                _ => McpRuntimeStatus::Error,
            };
            assistants(&mut shell, status);
            if status == McpRuntimeStatus::Error {
                shell.show_mcp_failure(
                    "Failed to bind TCP 127.0.0.1:7600: Address already in use (os error 48)",
                    7600,
                );
            }
            SettingsPage::Assistants
        }
        "actions" => {
            assistants(&mut shell, McpRuntimeStatus::Running);
            SettingsPage::Actions
        }
        "log" => {
            for (level, category, message) in [
                ("warning", "performance", "A frame could not be drawn."),
                ("warning", "document", "The font cache is almost full."),
                ("error", "mcp", "MCP connection failed: port 7600 is in use"),
            ] {
                shell.record_diagnostic(level, category, message);
            }
            SettingsPage::Log
        }
        "log-empty" => SettingsPage::Log,
        "search" | "nothing" => SettingsPage::Look,
        other => return Err(format!("unknown settings shot {other:?}")),
    };
    shell.open_settings_at(page);
    drop(shell);
    match name {
        "images-wrong" | "images-testing" => {
            {
                let shell = the_shell()?;
                let mut shell = shell.borrow_mut();
                let wrong = name == "images-wrong";
                shell.set_media_sync(wrong);
                shell.set_media_http(Arc::new(if wrong {
                    Service::Refuses
                } else {
                    Service::Silent
                }));
            }
            ui.invoke_press("key.images".into());
            ui.set_form_key("sk-made-up-key-4f2a".into());
            ui.invoke_press("form:save".into());
        }
        "images" => ui.invoke_press("key.images".into()),
        "search" | "nothing" => {
            let locale = the_shell()?;
            let locale = locale
                .borrow()
                .workspace
                .borrow()
                .preferences
                .locale
                .clone();
            let query = match (name, locale.as_str()) {
                ("nothing", _) => "bluetooth",
                (_, "de") => "einrast",
                (_, "id") => "tempel",
                (_, "ja") => "スナップ",
                _ => "snap",
            };
            ui.set_search(query.into());
            ui.invoke_search_edited(query.into());
        }
        "actions" => ui.invoke_press("actions.export".into()),
        _ => {}
    }
    Ok(())
}

fn the_shell() -> Result<std::rc::Rc<std::cell::RefCell<Shell>>, String> {
    pairdraw_desktop::headless_shell().ok_or_else(|| "no shell".to_owned())
}
