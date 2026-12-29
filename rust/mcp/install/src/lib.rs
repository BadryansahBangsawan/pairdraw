//! Pairdraw's MCP installer: adds the `pairdraw` server to agent config files that Settings → MCP
//! lists, keeps the rest of each file untouched, and prints how to install the server globally.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod check;
pub mod config;
pub mod entry;
pub mod install_command;
pub mod json_edit;
pub mod json_tree;
pub mod jsonc;
pub mod npm;
pub mod path;
pub mod program;
pub mod service;
pub mod toml_edit;
pub mod utf16;

pub use catalog::{
    CLIENT_ORDER, MCP_CLIENT_COMMAND, MCP_CLIENT_ENTRY, McpClient, McpClientId, McpFormat,
    mcp_client, mcp_client_for, mcp_clients,
};
pub use config::{
    BACKUP_SUFFIX, ClientFile, FsClientConfigStore, Locations, MAX_CONFIG_BYTES, McpClientConfig,
    McpClientWrite, client_file, display_path, read_client_config, write_client_config,
};
pub use entry::{
    MCPClientEdit, MCPClientEditFailure, MCPClientEntryState, edit_entry, edit_entry_id,
    inspect_entry, inspect_entry_id,
};
pub use install_command::{install_command, install_command_in};
pub use path::{augment_path, candidate_dirs, search_dirs};
pub use program::Program;
pub use service::{
    MCPClientChange, MCPClientChangeFailure, MCPClientConfigStore, MCPClientFileError,
    MCPClientState, MCPClientStatus, inspect_client, inspect_client_id, set_client_entry,
    set_client_entry_id,
};
