//! Where a client's config stands on the `pairdraw` entry, and the text with the entry added or
//! removed while the rest of the file stays untouched.

use js_json::Json;

use crate::catalog::{
    MCP_CLIENT_COMMAND, MCP_CLIENT_ENTRY, McpClient, McpClientId, McpFormat, mcp_client,
};
use crate::json_edit::{remove_nested_member, set_nested_member};
use crate::json_tree::{parse_json_tree, tree_value};
use crate::toml_edit::{append_server_table, remove_server_tables, scan_server};
use crate::utf16;

/// Where a client's config stands on the `pairdraw` entry:
/// - `absent`: no entry; turning it on adds one.
/// - `added`: the entry starts `pairdraw-mcp`.
/// - `custom`: the entry starts something else, such as a source checkout; turning it off removes it.
/// - `manual`: an entry written in a form Pairdraw does not rewrite, or Codex servers kept in an
///   inline table, which no entry table can join.
/// - `invalid`: the file is not valid in its format, so Pairdraw leaves it alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientEntryState {
    Absent,
    Added,
    Custom,
    Manual,
    Invalid,
}

impl MCPClientEntryState {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientEntryState::Absent => "absent",
            MCPClientEntryState::Added => "added",
            MCPClientEntryState::Custom => "custom",
            MCPClientEntryState::Manual => "manual",
            MCPClientEntryState::Invalid => "invalid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientEditFailure {
    Invalid,
    Manual,
}

impl MCPClientEditFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientEditFailure::Invalid => "invalid",
            MCPClientEditFailure::Manual => "manual",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MCPClientEdit {
    Ok { text: String },
    Failed { reason: MCPClientEditFailure },
}

fn json_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn get_own<'a>(entries: &'a [(Vec<u16>, Json)], key: &[u16]) -> Option<&'a Json> {
    entries
        .iter()
        .find(|(name, _)| name.as_slice() == key)
        .map(|(_, value)| value)
}

pub(crate) fn json_equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Null, Json::Null) => true,
        (Json::Bool(a), Json::Bool(b)) => a == b,
        (Json::Num(a), Json::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
        (Json::Str(a), Json::Str(b)) => a == b,
        (Json::Arr(a), Json::Arr(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| json_equal(x, y))
        }
        (Json::Obj(a), Json::Obj(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.iter()
                        .find(|(other, _)| other == key)
                        .is_some_and(|(_, other)| json_equal(value, other))
                })
        }
        _ => false,
    }
}

/// The command an entry starts: `command`, or OpenCode's command array's first word.
fn entry_command(entry: &Json) -> Option<Vec<u16>> {
    let Json::Obj(entries) = entry else {
        return None;
    };
    let command = get_own(entries, &json_units("command"))?;
    match command {
        Json::Str(text) => Some(text.clone()),
        Json::Arr(items) => match items.first() {
            Some(Json::Str(text)) => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn command_state(command: Option<Vec<u16>>) -> MCPClientEntryState {
    match command {
        Some(command) if command == json_units(MCP_CLIENT_COMMAND) => MCPClientEntryState::Added,
        _ => MCPClientEntryState::Custom,
    }
}

fn read_json(text: &str) -> Option<Vec<(Vec<u16>, Json)>> {
    let units = json_units(text);
    if utf16::trim(&units).is_empty() {
        return Some(Vec::new());
    }
    let tree = parse_json_tree(&units)?;
    match &tree_value(&tree) {
        Json::Obj(entries) => Some(entries.clone()),
        _ => None,
    }
}

/// The servers object, `{}` when there is none, `None` when it is not an object.
fn json_servers(value: &[(Vec<u16>, Json)], container: &str) -> Option<Vec<(Vec<u16>, Json)>> {
    match get_own(value, &json_units(container)) {
        None => Some(Vec::new()),
        Some(Json::Obj(servers)) => Some(servers.clone()),
        Some(_) => None,
    }
}

fn inspect_json(text: &str, container: &str) -> MCPClientEntryState {
    let Some(document) = read_json(text) else {
        return MCPClientEntryState::Invalid;
    };
    let Some(servers) = json_servers(&document, container) else {
        return MCPClientEntryState::Invalid;
    };
    let entry_key = json_units(MCP_CLIENT_ENTRY);
    match get_own(&servers, &entry_key) {
        None => MCPClientEntryState::Absent,
        Some(entry) => command_state(entry_command(entry)),
    }
}

fn inspect_toml(text: &str) -> MCPClientEntryState {
    let scan = scan_server(text, MCP_CLIENT_ENTRY);
    // Servers kept in an inline table cannot gain a table of their own, so the entry is hand-edited.
    if scan.other_form || scan.inline_servers {
        return MCPClientEntryState::Manual;
    }
    if scan.blocks.is_empty() {
        return MCPClientEntryState::Absent;
    }
    command_state(scan.command.map(|command| json_units(&command)))
}

/// Where `client`'s config text stands on the entry; `None` text is a file not written yet.
pub fn inspect_entry(client: &McpClient, text: Option<&str>) -> MCPClientEntryState {
    let source = text.unwrap_or("");
    match &client.format {
        McpFormat::Toml => inspect_toml(source),
        McpFormat::Json { container, .. } => inspect_json(source, container),
    }
}

/// `inspectEntry` by client id.
pub fn inspect_entry_id(id: McpClientId, text: Option<&str>) -> MCPClientEntryState {
    inspect_entry(&mcp_client(id), text)
}

fn edit_json(text: &str, container: &str, entry: &Json, enabled: bool) -> MCPClientEdit {
    let Some(before) = read_json(text) else {
        return MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        };
    };
    let Some(servers) = json_servers(&before, container) else {
        return MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        };
    };
    let entry_key = json_units(MCP_CLIENT_ENTRY);
    let has_entry = get_own(&servers, &entry_key).is_some();
    if has_entry == enabled {
        return MCPClientEdit::Ok {
            text: text.to_owned(),
        };
    }
    let units = json_units(text);
    let container_units = json_units(container);
    let edited = if enabled {
        set_nested_member(&units, &container_units, &entry_key, entry)
    } else {
        remove_nested_member(&units, &container_units, &entry_key)
    };
    let Some(edited) = edited else {
        return MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        };
    };
    let edited_text = utf16::string(&edited);
    // The edit must change the entry and nothing else, or the file is left as it was.
    let Some(after) = read_json(&edited_text) else {
        return MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        };
    };
    let mut expected_servers = servers;
    if enabled {
        js_json::set_key(&mut expected_servers, entry_key, entry.clone());
    } else {
        expected_servers.retain(|(key, _)| *key != entry_key);
    }
    let mut expected = before;
    js_json::set_key(&mut expected, container_units, Json::Obj(expected_servers));
    if json_equal(&Json::Obj(after), &Json::Obj(expected)) {
        MCPClientEdit::Ok { text: edited_text }
    } else {
        MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        }
    }
}

fn own_toml_headers(headers: &[String]) -> Vec<&str> {
    let own = format!("mcp_servers\u{0000}{MCP_CLIENT_ENTRY}");
    headers
        .iter()
        .filter(|header| !header.starts_with(&own))
        .map(String::as_str)
        .collect()
}

fn edit_toml(text: &str, enabled: bool) -> MCPClientEdit {
    let scan = scan_server(text, MCP_CLIENT_ENTRY);
    if scan.other_form || (enabled && scan.inline_servers) {
        return MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Manual,
        };
    }
    if (!scan.blocks.is_empty()) == enabled {
        return MCPClientEdit::Ok {
            text: text.to_owned(),
        };
    }
    let edited = if enabled {
        append_server_table(text, MCP_CLIENT_ENTRY, MCP_CLIENT_COMMAND)
    } else {
        remove_server_tables(text, &scan)
    };
    let after = scan_server(&edited, MCP_CLIENT_ENTRY);
    let kept = own_toml_headers(&after.headers) == own_toml_headers(&scan.headers);
    let done = if enabled {
        after.table && after.command.as_deref() == Some(MCP_CLIENT_COMMAND)
    } else {
        after.blocks.is_empty()
    };
    if kept && done && !after.other_form {
        MCPClientEdit::Ok { text: edited }
    } else {
        MCPClientEdit::Failed {
            reason: MCPClientEditFailure::Invalid,
        }
    }
}

/// `client`'s config text with the entry added or removed, the rest of the file untouched; the
/// text itself when it already is that way.
pub fn edit_entry(client: &McpClient, text: Option<&str>, enabled: bool) -> MCPClientEdit {
    let source = text.unwrap_or("");
    match &client.format {
        McpFormat::Toml => edit_toml(source, enabled),
        McpFormat::Json { container, entry } => edit_json(source, container, entry, enabled),
    }
}

/// `editEntry` by client id.
pub fn edit_entry_id(id: McpClientId, text: Option<&str>, enabled: bool) -> MCPClientEdit {
    edit_entry(&mcp_client(id), text, enabled)
}
