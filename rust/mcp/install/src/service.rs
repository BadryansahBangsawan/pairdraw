//! Reads and writes clients' config files through a store the shell provides, with the same
//! edit, retry and report rules as Settings → MCP.

use js_json::Json;

use crate::catalog::{MCP_CLIENT_COMMAND, McpClient, McpClientId, mcp_client_for};
use crate::entry::{
    MCPClientEdit, MCPClientEditFailure, MCPClientEntryState, edit_entry, inspect_entry,
};

/// The reasons the desktop shell gives for not reading or writing a client's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientFileError {
    NotInstalled,
    /// This build has no program for the entry to start.
    NoProgram,
    Changed,
    Invalid,
    Refused,
    TooLarge,
    Unreadable,
    WriteFailed,
}

impl MCPClientFileError {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientFileError::NotInstalled => "not-installed",
            MCPClientFileError::NoProgram => "no-program",
            MCPClientFileError::Changed => "changed",
            MCPClientFileError::Invalid => "invalid",
            MCPClientFileError::Refused => "refused",
            MCPClientFileError::TooLarge => "too-large",
            MCPClientFileError::Unreadable => "unreadable",
            MCPClientFileError::WriteFailed => "write-failed",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "not-installed" => MCPClientFileError::NotInstalled,
            "no-program" => MCPClientFileError::NoProgram,
            "changed" => MCPClientFileError::Changed,
            "invalid" => MCPClientFileError::Invalid,
            "refused" => MCPClientFileError::Refused,
            "too-large" => MCPClientFileError::TooLarge,
            "unreadable" => MCPClientFileError::Unreadable,
            "write-failed" => MCPClientFileError::WriteFailed,
            _ => return None,
        })
    }
}

/// What the desktop shell reads from a client's config file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MCPClientConfig {
    pub display_path: String,
    pub installed: bool,
    pub content: Option<String>,
}

/// What a write reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MCPClientWrite {
    pub backup: Option<String>,
}

/// Reads and writes clients' config files; the desktop shell resolves each client's path.
/// Values are JSON-shaped like the shell's replies, so a malformed answer is `unreadable`.
pub trait MCPClientConfigStore {
    /// What the entries of this store start.
    fn command(&self) -> &str {
        MCP_CLIENT_COMMAND
    }
    fn read(&mut self, client: McpClientId) -> Result<Json, String>;
    fn write(
        &mut self,
        client: McpClientId,
        enabled: bool,
        content: &str,
        expected: Option<&str>,
    ) -> Result<Json, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientState {
    Entry(MCPClientEntryState),
    Unreadable,
}

impl MCPClientState {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientState::Entry(state) => state.as_str(),
            MCPClientState::Unreadable => "unreadable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MCPClientStatus {
    pub id: McpClientId,
    pub name: &'static str,
    /// The file, home folder shortened to `~`; absent when it could not be read.
    pub display_path: Option<String>,
    /// The client's folder exists on this computer.
    pub installed: bool,
    pub state: MCPClientState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientChangeFailure {
    File(MCPClientFileError),
    Edit(MCPClientEditFailure),
}

impl MCPClientChangeFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientChangeFailure::File(error) => error.as_str(),
            MCPClientChangeFailure::Edit(error) => error.as_str(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MCPClientChange {
    Saved {
        enabled: bool,
        status: MCPClientStatus,
        /// The copy of the original file this change made, if it made one.
        backup: Option<String>,
    },
    Failed {
        enabled: bool,
        reason: MCPClientChangeFailure,
    },
}

/// A file that changed under an edit is read and edited again once before giving up.
const CHANGED_RETRIES: usize = 1;

/// The shell rejects with its reason as a string; an `Error` carries it as its message.
fn file_error(error: &str, fallback: MCPClientFileError) -> MCPClientFileError {
    MCPClientFileError::parse(error).unwrap_or(fallback)
}

fn json_string(value: &Json) -> Option<String> {
    match value {
        Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

fn parse_config(value: &Json) -> Option<MCPClientConfig> {
    let Json::Obj(entries) = value else {
        return None;
    };
    let field = |name: &str| {
        entries
            .iter()
            .find(|(key, _)| key.as_slice() == name.encode_utf16().collect::<Vec<u16>>().as_slice())
            .map(|(_, value)| value)
    };
    let display_path = json_string(field("displayPath")?)?;
    let Json::Bool(installed) = field("installed")? else {
        return None;
    };
    let content = match field("content")? {
        Json::Null => None,
        Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => return None,
    };
    Some(MCPClientConfig {
        display_path,
        installed: *installed,
        content,
    })
}

fn parse_write(value: &Json) -> Option<MCPClientWrite> {
    let Json::Obj(entries) = value else {
        return None;
    };
    let key = "backup".encode_utf16().collect::<Vec<u16>>();
    let backup = entries
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)?;
    let backup = match backup {
        Json::Null => None,
        Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => return None,
    };
    Some(MCPClientWrite { backup })
}

fn read_config(
    store: &mut dyn MCPClientConfigStore,
    id: McpClientId,
) -> Result<MCPClientConfig, MCPClientFileError> {
    match store.read(id) {
        Ok(value) => parse_config(&value).ok_or(MCPClientFileError::Unreadable),
        Err(error) => Err(file_error(&error, MCPClientFileError::Unreadable)),
    }
}

fn status_of(
    client: &McpClient,
    config: &MCPClientConfig,
    content: Option<&str>,
) -> MCPClientStatus {
    let text = content.or(config.content.as_deref());
    MCPClientStatus {
        id: client.id,
        name: client.name,
        display_path: Some(config.display_path.clone()),
        installed: config.installed,
        state: MCPClientState::Entry(inspect_entry(client, text)),
    }
}

/// Reads where `client`'s file stands.
pub fn inspect_client(store: &mut dyn MCPClientConfigStore, client: &McpClient) -> MCPClientStatus {
    match read_config(store, client.id) {
        Ok(config) => status_of(client, &config, None),
        Err(_) => MCPClientStatus {
            id: client.id,
            name: client.name,
            display_path: None,
            installed: true,
            state: MCPClientState::Unreadable,
        },
    }
}

/// Adds or removes the entry in `client`'s file, changing nothing else in it.
pub fn set_client_entry(
    store: &mut dyn MCPClientConfigStore,
    client: &McpClient,
    enabled: bool,
) -> MCPClientChange {
    let mut attempt = 0;
    loop {
        let config = match read_config(store, client.id) {
            Ok(config) => config,
            Err(reason) => {
                return MCPClientChange::Failed {
                    enabled,
                    reason: MCPClientChangeFailure::File(reason),
                };
            }
        };
        if !config.installed {
            return MCPClientChange::Failed {
                enabled,
                reason: MCPClientChangeFailure::File(MCPClientFileError::NotInstalled),
            };
        }
        let edit = edit_entry(client, config.content.as_deref(), enabled);
        let edited = match edit {
            MCPClientEdit::Ok { text } => text,
            MCPClientEdit::Failed { reason } => {
                return MCPClientChange::Failed {
                    enabled,
                    reason: MCPClientChangeFailure::Edit(reason),
                };
            }
        };
        if edited == config.content.as_deref().unwrap_or("") {
            return MCPClientChange::Saved {
                enabled,
                status: status_of(client, &config, None),
                backup: None,
            };
        }
        match store.write(client.id, enabled, &edited, config.content.as_deref()) {
            Ok(written) => {
                let backup = parse_write(&written).and_then(|write| write.backup);
                return MCPClientChange::Saved {
                    enabled,
                    status: status_of(client, &config, Some(&edited)),
                    backup,
                };
            }
            Err(error) => {
                let reason = file_error(&error, MCPClientFileError::WriteFailed);
                if reason != MCPClientFileError::Changed || attempt >= CHANGED_RETRIES {
                    return MCPClientChange::Failed {
                        enabled,
                        reason: MCPClientChangeFailure::File(reason),
                    };
                }
            }
        }
        attempt += 1;
    }
}

/// `inspectClient` by client id.
pub fn inspect_client_id(store: &mut dyn MCPClientConfigStore, id: McpClientId) -> MCPClientStatus {
    let client = mcp_client_for(id, store.command());
    inspect_client(store, &client)
}

/// `setClientEntry` by client id.
pub fn set_client_entry_id(
    store: &mut dyn MCPClientConfigStore,
    id: McpClientId,
    enabled: bool,
) -> MCPClientChange {
    let client = mcp_client_for(id, store.command());
    set_client_entry(store, &client, enabled)
}
