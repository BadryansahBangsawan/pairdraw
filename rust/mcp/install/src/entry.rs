//! Where a client's config stands on the `pairdraw` entry, and the text with the entry added or
//! removed while the rest of the file stays untouched.

use js_json::Json;

use crate::catalog::{
    MCP_CLIENT_COMMAND, MCP_CLIENT_ENTRY, McpClient, McpClientId, McpFormat, mcp_client,
};
use crate::json_edit::{remove_nested_member, replace_entry_member, set_nested_member};
use crate::json_tree::{parse_json_tree, tree_value};
use crate::npm::starts_npm_package;
use crate::toml_edit::{
    append_server_table, remove_server_tables, scan_server, toml_entry, upgrade_server_table,
};
use crate::utf16;

/// Where a client's config stands on the `pairdraw` entry:
/// - `absent`: no entry; turning it on adds one.
/// - `added`: the entry starts `pairdraw-mcp`.
/// - `outdated`: the entry starts the npm package, or a copy of the program elsewhere; turning it
///   on moves it to the program the app ships.
/// - `custom`: the entry starts something else, such as a source checkout; turning it off removes it.
/// - `manual`: an entry written in a form Pairdraw does not rewrite, or Codex servers kept in an
///   inline table, which no entry table can join.
/// - `invalid`: the file is not valid in its format, so Pairdraw leaves it alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MCPClientEntryState {
    Absent,
    Added,
    Outdated,
    Custom,
    Manual,
    Invalid,
}

impl MCPClientEntryState {
    pub fn as_str(self) -> &'static str {
        match self {
            MCPClientEntryState::Absent => "absent",
            MCPClientEntryState::Added => "added",
            MCPClientEntryState::Outdated => "outdated",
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
/// The program an entry starts and its arguments. OpenCode keeps both in one list.
fn entry_command(entry: &Json) -> Option<(String, Vec<String>)> {
    let Json::Obj(entries) = entry else {
        return None;
    };
    let strings = |items: &[Json]| {
        items
            .iter()
            .filter_map(|item| match item {
                Json::Str(units) => Some(utf16::string(units)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut args = match get_own(entries, &json_units("args")) {
        Some(Json::Arr(items)) => strings(items),
        _ => Vec::new(),
    };
    let program = match get_own(entries, &json_units("command"))? {
        Json::Str(units) => utf16::string(units),
        Json::Arr(items) => {
            let mut list = strings(items).into_iter();
            let first = list.next()?;
            args.splice(0..0, list);
            first
        }
        _ => return None,
    };
    Some((program, args))
}

fn command_state(
    client: &McpClient,
    command: Option<(String, Vec<String>)>,
) -> MCPClientEntryState {
    match command {
        Some((program, _)) if program == client.command => MCPClientEntryState::Added,
        Some((program, args))
            if client.command != MCP_CLIENT_COMMAND && starts_npm_package(&program, &args) =>
        {
            MCPClientEntryState::Outdated
        }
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

fn inspect_json(client: &McpClient, text: &str, container: &str) -> MCPClientEntryState {
    let Some(document) = read_json(text) else {
        return MCPClientEntryState::Invalid;
    };
    let Some(servers) = json_servers(&document, container) else {
        return MCPClientEntryState::Invalid;
    };
    let entry_key = json_units(MCP_CLIENT_ENTRY);
    match get_own(&servers, &entry_key) {
        None => MCPClientEntryState::Absent,
        Some(entry) => command_state(client, entry_command(entry)),
    }
}

fn inspect_toml(client: &McpClient, text: &str) -> MCPClientEntryState {
    let scan = scan_server(text, MCP_CLIENT_ENTRY);
    // Servers kept in an inline table cannot gain a table of their own, so the entry is hand-edited.
    if scan.other_form || scan.inline_servers {
        return MCPClientEntryState::Manual;
    }
    if scan.blocks.is_empty() {
        return MCPClientEntryState::Absent;
    }
    // The whole file read as TOML says the arguments too; a file that does not read still says
    // what its `command` line starts.
    command_state(
        client,
        toml_entry(text, MCP_CLIENT_ENTRY)
            .or_else(|| scan.command.map(|command| (command, Vec::new()))),
    )
}

/// Where `client`'s config text stands on the entry; `None` text is a file not written yet.
pub fn inspect_entry(client: &McpClient, text: Option<&str>) -> MCPClientEntryState {
    let source = text.unwrap_or("");
    match &client.format {
        McpFormat::Toml => inspect_toml(client, source),
        McpFormat::Json { container, .. } => inspect_json(client, source, container),
    }
}

/// `inspectEntry` by client id.
pub fn inspect_entry_id(id: McpClientId, text: Option<&str>) -> MCPClientEntryState {
    inspect_entry(&mcp_client(id), text)
}

/// `old`, moved to the program of `new`: `command` in the form `new` has it, and no arguments.
/// Everything else the person wrote in the entry stays.
fn moved(old: &Json, new: &Json) -> Vec<(&'static str, Json)> {
    let (Json::Obj(old), Json::Obj(new)) = (old, new) else {
        return Vec::new();
    };
    let mut members = Vec::new();
    if let Some(command) = get_own(new, &json_units("command")) {
        members.push(("command", command.clone()));
    }
    if get_own(old, &json_units("args")).is_some() {
        members.push(("args", Json::Arr(Vec::new())));
    }
    members
}

fn upgrade_json(text: &str, container: &str, entry: &Json) -> Option<String> {
    let before = read_json(text)?;
    let servers = json_servers(&before, container)?;
    let entry_key = json_units(MCP_CLIENT_ENTRY);
    let old = get_own(&servers, &entry_key)?;
    let Json::Obj(members) = old else {
        return None;
    };
    let mut expected_entry = members.clone();
    let mut units = json_units(text);
    for (name, value) in moved(old, entry) {
        units = replace_entry_member(
            &units,
            &json_units(container),
            &entry_key,
            &json_units(name),
            &value,
        )?;
        js_json::set_key(&mut expected_entry, json_units(name), value);
    }
    let edited = utf16::string(&units);
    let after = read_json(&edited)?;
    let mut expected_servers = servers;
    js_json::set_key(&mut expected_servers, entry_key, Json::Obj(expected_entry));
    let mut expected = before;
    js_json::set_key(
        &mut expected,
        json_units(container),
        Json::Obj(expected_servers),
    );
    json_equal(&Json::Obj(after), &Json::Obj(expected)).then_some(edited)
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

fn edit_toml(text: &str, command: &str, enabled: bool) -> MCPClientEdit {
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
        append_server_table(text, MCP_CLIENT_ENTRY, command)
    } else {
        remove_server_tables(text, &scan)
    };
    let after = scan_server(&edited, MCP_CLIENT_ENTRY);
    let kept = own_toml_headers(&after.headers) == own_toml_headers(&scan.headers);
    let done = if enabled {
        after.table && after.command.as_deref() == Some(command)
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
    if enabled && inspect_entry(client, text) == MCPClientEntryState::Outdated {
        let moved = match &client.format {
            McpFormat::Toml => upgrade_server_table(source, MCP_CLIENT_ENTRY, &client.command),
            McpFormat::Json { container, entry } => upgrade_json(source, container, entry),
        };
        return match moved {
            Some(text) => MCPClientEdit::Ok { text },
            None => MCPClientEdit::Failed {
                reason: MCPClientEditFailure::Manual,
            },
        };
    }
    match &client.format {
        McpFormat::Toml => edit_toml(source, &client.command, enabled),
        McpFormat::Json { container, entry } => edit_json(source, container, entry, enabled),
    }
}

/// `editEntry` by client id.
pub fn edit_entry_id(id: McpClientId, text: Option<&str>, enabled: bool) -> MCPClientEdit {
    edit_entry(&mcp_client(id), text, enabled)
}
