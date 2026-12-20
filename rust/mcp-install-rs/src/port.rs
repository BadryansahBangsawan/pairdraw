//! The Rust port of `rust/parity/mcp-install/driver.ts`: the same JSON script, executed on
//! `rust/mcp/install`.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use js_json::Json;
use pairdraw_mcp_install::catalog::{self, McpClientId, McpFormat};
use pairdraw_mcp_install::entry::{
    MCPClientEdit, MCPClientEntryState, edit_entry_id, inspect_entry_id,
};
use pairdraw_mcp_install::json_edit::{remove_nested_member_value, set_nested_member_value};
use pairdraw_mcp_install::json_tree::{parse_json_tree, tree_value};
use pairdraw_mcp_install::service::{
    MCPClientChange, MCPClientChangeFailure, MCPClientConfigStore, MCPClientStatus,
    inspect_client_id, set_client_entry_id,
};
use pairdraw_mcp_install::toml_edit::{
    append_server_table_value, remove_server_tables, scan_server_named,
};
use pairdraw_mcp_install::utf16;
use pairdraw_mcp_npm_install::{
    CommandRunner, InstallError, NpmCommand, RunnerError, RunningCommand, install_with_npm,
};

fn key_units(key: &str) -> Vec<u16> {
    key.encode_utf16().collect()
}

fn field<'a>(object: &'a [(Vec<u16>, Json)], key: &str) -> Option<&'a Json> {
    let key = key_units(key);
    object
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)
}

fn as_str(value: &Json) -> Option<&[u16]> {
    match value {
        Json::Str(units) => Some(units),
        _ => None,
    }
}

fn as_text(value: &Json) -> Option<String> {
    as_str(value).map(utf16::string)
}

fn jstr(text: &str) -> Json {
    Json::Str(key_units(text))
}

fn jbool(value: bool) -> Json {
    Json::Bool(value)
}

fn jobj(entries: Vec<(&str, Json)>) -> Json {
    let mut out = Vec::new();
    for (key, value) in entries {
        js_json::set_key(&mut out, key_units(key), value);
    }
    Json::Obj(out)
}

fn js_truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(value)) => *value,
        Some(Json::Num(value)) => *value != 0.0 && !value.is_nan(),
        Some(Json::Str(units)) => !units.is_empty(),
        Some(Json::Arr(_) | Json::Obj(_)) => true,
    }
}

/// JavaScript `String(value)`, with `undefined` for an absent field.
fn js_string(value: Option<&Json>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Json::Null) => "null".to_owned(),
        Some(Json::Bool(value)) => value.to_string(),
        Some(Json::Num(value)) => js_json::number_to_string(*value),
        Some(Json::Str(units)) => utf16::string(units),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Null => String::new(),
                Json::Arr(_) => js_string(Some(item)),
                _ => js_string(Some(item)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Json::Obj(_)) => "[object Object]".to_owned(),
    }
}

fn client_id(object: &[(Vec<u16>, Json)]) -> Result<McpClientId, String> {
    let value = field(object, "client");
    match value {
        Some(Json::Str(units)) => {
            let text = utf16::string(units);
            McpClientId::from_id(&text).ok_or_else(|| format!("no {text}"))
        }
        other => Err(format!("no {}", js_string(other))),
    }
}

fn js_text(value: Option<&Json>, method: &str, receiver: &str) -> Result<Vec<u16>, String> {
    match value {
        Some(Json::Str(units)) => Ok(units.clone()),
        None => Err(format!(
            "Cannot read properties of undefined (reading '{method}')"
        )),
        Some(Json::Null) => Err(format!(
            "Cannot read properties of null (reading '{method}')"
        )),
        Some(_) => Err(format!("{receiver}.{method} is not a function")),
    }
}

fn escape_regexp_error(value: Option<&Json>) -> String {
    match value {
        None => "Cannot read properties of undefined (reading 'replace')".to_owned(),
        Some(Json::Null) => "Cannot read properties of null (reading 'replace')".to_owned(),
        Some(_) => "str.replace is not a function".to_owned(),
    }
}

fn scan_for_op(
    text: &str,
    name: Option<&Json>,
) -> Result<pairdraw_mcp_install::toml_edit::TomlServerScan, String> {
    match name {
        Some(Json::Str(units)) => {
            let name = utf16::string(units);
            Ok(scan_server_named(text, &name, &name))
        }
        _ => {
            let scan = scan_server_named(text, "\u{0}", "");
            if scan.inline_servers {
                return Err(escape_regexp_error(name));
            }
            Ok(scan)
        }
    }
}

fn status_json(status: &MCPClientStatus) -> Json {
    let mut entries = vec![
        ("id", jstr(status.id.as_str())),
        ("name", jstr(status.name)),
    ];
    if let Some(path) = &status.display_path {
        entries.push(("displayPath", jstr(path)));
    }
    entries.push(("installed", jbool(status.installed)));
    entries.push(("state", jstr(status.state.as_str())));
    jobj(entries)
}

fn change_json(change: &MCPClientChange) -> Json {
    match change {
        MCPClientChange::Saved {
            enabled,
            status,
            backup,
        } => jobj(vec![
            ("outcome", jstr("saved")),
            ("enabled", jbool(*enabled)),
            ("status", status_json(status)),
            (
                "backup",
                match backup {
                    Some(path) => jstr(path),
                    None => Json::Null,
                },
            ),
        ]),
        MCPClientChange::Failed { enabled, reason } => jobj(vec![
            ("outcome", jstr("failed")),
            ("enabled", jbool(*enabled)),
            (
                "reason",
                jstr(match reason {
                    MCPClientChangeFailure::File(error) => error.as_str(),
                    MCPClientChangeFailure::Edit(error) => error.as_str(),
                }),
            ),
        ]),
    }
}

fn entry_state_text(state: MCPClientEntryState) -> &'static str {
    state.as_str()
}

fn edit_json(edit: MCPClientEdit) -> Json {
    match edit {
        MCPClientEdit::Ok { text } => jobj(vec![("ok", jbool(true)), ("text", jstr(&text))]),
        MCPClientEdit::Failed { reason } => jobj(vec![
            ("ok", jbool(false)),
            ("reason", jstr(reason.as_str())),
        ]),
    }
}

#[derive(Clone)]
enum FakeContent {
    Undefined,
    Json(Json),
}

#[derive(Clone)]
struct FakeFile {
    id: String,
    installed: bool,
    content: FakeContent,
}

struct FakeStore {
    script: Vec<(Vec<u16>, Json)>,
    files: Vec<FakeFile>,
    writes: Vec<(String, String)>,
    interfere: Option<(String, FakeContent)>,
}

fn fake_file(id: String, file: &Json) -> Result<FakeFile, String> {
    match file {
        Json::Null => Err("Cannot read properties of null (reading 'installed')".to_owned()),
        Json::Obj(properties) => Ok(FakeFile {
            id,
            installed: js_truthy(field(properties, "installed")),
            content: FakeContent::Json(match field(properties, "content") {
                Some(Json::Str(units)) => Json::Str(units.clone()),
                _ => Json::Null,
            }),
        }),
        _ => Ok(FakeFile {
            id,
            installed: false,
            content: FakeContent::Json(Json::Null),
        }),
    }
}

impl FakeStore {
    fn new(object: &[(Vec<u16>, Json)]) -> Result<Self, String> {
        let mut files = Vec::new();
        match field(object, "files") {
            None | Some(Json::Null) => {}
            Some(Json::Obj(entries)) => {
                for (id, file) in entries {
                    files.push(fake_file(utf16::string(id), file)?);
                }
            }
            Some(Json::Arr(items)) => {
                for (index, file) in items.iter().enumerate() {
                    files.push(fake_file(index.to_string(), file)?);
                }
            }
            Some(Json::Str(units)) => {
                for index in 0..units.len() {
                    files.push(FakeFile {
                        id: index.to_string(),
                        installed: false,
                        content: FakeContent::Json(Json::Null),
                    });
                }
            }
            Some(_) => {}
        }
        let interfere = match field(object, "interfere") {
            Some(Json::Obj(entries)) => match field(entries, "client") {
                Some(Json::Str(units)) => {
                    let content = match field(entries, "content") {
                        Some(value) => FakeContent::Json(value.clone()),
                        None => FakeContent::Undefined,
                    };
                    Some((utf16::string(units), content))
                }
                _ => None,
            },
            _ => None,
        };
        Ok(Self {
            script: object.to_vec(),
            files,
            writes: Vec::new(),
            interfere,
        })
    }

    fn script_field(&self, key: &str) -> Option<&Json> {
        field(&self.script, key)
    }

    fn files_json(&self) -> Json {
        let mut out = Vec::new();
        for file in &self.files {
            let mut entries = vec![("installed", jbool(file.installed))];
            if let FakeContent::Json(content) = &file.content {
                entries.push(("content", content.clone()));
            }
            let value = jobj(entries);
            js_json::set_key(&mut out, key_units(&file.id), value);
        }
        Json::Obj(out)
    }

    fn writes_json(&self) -> Json {
        Json::Arr(
            self.writes
                .iter()
                .map(|(client, content)| {
                    jobj(vec![("client", jstr(client)), ("content", jstr(content))])
                })
                .collect(),
        )
    }
}

impl MCPClientConfigStore for FakeStore {
    fn read(&mut self, client: McpClientId) -> Result<Json, String> {
        if matches!(self.script_field("readBad"), Some(Json::Bool(true))) {
            return Ok(self
                .script_field("readValue")
                .cloned()
                .unwrap_or(Json::Null));
        }
        let id = client.as_str();
        let Some(file) = self.files.iter().find(|file| file.id == id) else {
            return Err(match self.script_field("readError") {
                Some(Json::Str(units)) => utf16::string(units),
                _ => "unreadable".to_owned(),
            });
        };
        let content = match &file.content {
            FakeContent::Undefined => Json::Bool(false),
            FakeContent::Json(content) => content.clone(),
        };
        Ok(jobj(vec![
            ("displayPath", jstr(&format!("~/{id}"))),
            ("installed", jbool(file.installed)),
            ("content", content),
        ]))
    }

    fn write(
        &mut self,
        client: McpClientId,
        _enabled: bool,
        content: &str,
        expected: Option<&str>,
    ) -> Result<Json, String> {
        if let Some(Json::Str(units)) = self.script_field("writeError") {
            return Err(utf16::string(units));
        }
        let id = client.as_str();
        let Some(index) = self.files.iter().position(|file| file.id == id) else {
            return Err("write-failed".to_owned());
        };
        if self
            .interfere
            .as_ref()
            .is_some_and(|(target, _)| target == id)
            && let Some((_, value)) = self.interfere.take()
        {
            self.files[index].content = value;
        }
        let matches_expected = match (&self.files[index].content, expected) {
            (FakeContent::Json(Json::Null), None) => true,
            (FakeContent::Json(Json::Str(units)), Some(expected)) => {
                utf16::string(units) == expected
            }
            _ => false,
        };
        if !matches_expected {
            return Err("changed".to_owned());
        }
        let backup = match &self.files[index].content {
            FakeContent::Json(Json::Null) => Json::Null,
            _ => jstr(&format!("~/{id}.pairdraw.bak")),
        };
        self.files[index].content = FakeContent::Json(Json::Str(key_units(content)));
        self.writes.push((id.to_owned(), content.to_owned()));
        if matches!(self.script_field("writeBad"), Some(Json::Bool(true))) {
            return Ok(self
                .script_field("writeValue")
                .cloned()
                .unwrap_or(Json::Null));
        }
        Ok(jobj(vec![("backup", backup)]))
    }
}

fn clients_json() -> Json {
    Json::Arr(
        catalog::mcp_clients()
            .into_iter()
            .map(|client| {
                let format = match client.format {
                    McpFormat::Toml => jobj(vec![("kind", jstr("toml"))]),
                    McpFormat::Json { container, entry } => jobj(vec![
                        ("kind", jstr("json")),
                        ("container", jstr(container)),
                        ("entry", entry),
                    ]),
                };
                jobj(vec![
                    ("id", jstr(client.id.as_str())),
                    ("name", jstr(client.name)),
                    ("format", format),
                ])
            })
            .collect(),
    )
}

fn resolve_inside(base: &Path, relative: &Path) -> PathBuf {
    let joined = if relative.is_absolute() {
        relative.to_path_buf()
    } else {
        base.join(relative)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(std::path::MAIN_SEPARATOR_STR),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
        }
    }
    out
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn make_temp_folder() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    for _ in 0..1000 {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let folder = base.join(format!("pairdraw-mcp-install-{}-{seq}", std::process::id()));
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("could not create temp folder".to_owned())
}

fn run_install_command(object: &[(Vec<u16>, Json)]) -> Result<Json, String> {
    let temp = make_temp_folder()?;
    let result = (|| -> Result<Json, String> {
        if let Some(Json::Arr(entries)) = field(object, "entries") {
            for entry in entries {
                let Json::Obj(properties) = entry else {
                    continue;
                };
                let Some(path) = field(properties, "path").and_then(as_text) else {
                    continue;
                };
                let target = resolve_inside(&temp, Path::new(&path));
                if target != temp && !target.starts_with(&temp) {
                    return Err("entry outside temp folder".to_owned());
                }
                if matches!(field(properties, "dir"), Some(Json::Bool(true))) {
                    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
                } else {
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                    }
                    let content = field(properties, "content")
                        .and_then(as_text)
                        .unwrap_or_default();
                    std::fs::write(&target, content).map_err(|error| error.to_string())?;
                }
            }
        }
        let cwd = match field(object, "cwd").and_then(as_text) {
            Some(cwd) => resolve_inside(&temp, Path::new(&cwd)),
            None => temp.clone(),
        };
        std::fs::create_dir_all(&cwd).map_err(|error| error.to_string())?;
        let user_agent = field(object, "userAgent")
            .and_then(as_str)
            .map(utf16::string);
        let version = match field(object, "version") {
            None | Some(Json::Null) => "0.0.0".to_owned(),
            other => js_string(other),
        };
        let command =
            pairdraw_mcp_install::install_command_in(&version, user_agent.as_deref(), &cwd);
        // The recorder prints the child's stdout (`console.log`) and keeps its last non-empty,
        // trimmed line, as the driver does for a command holding line breaks.
        let lines: Vec<String> = command
            .split('\n')
            .map(|line| utf16::string(utf16::trim(&key_units(line))))
            .filter(|line| !line.is_empty())
            .collect();
        Ok(jstr(lines.last().map(String::as_str).unwrap_or("")))
    })();
    let _ = std::fs::remove_dir_all(&temp);
    result
}

fn scan_json(scan: &pairdraw_mcp_install::toml_edit::TomlServerScan) -> Json {
    jobj(vec![
        (
            "blocks",
            Json::Arr(
                scan.blocks
                    .iter()
                    .map(|(start, end)| {
                        Json::Arr(vec![Json::Num(*start as f64), Json::Num(*end as f64)])
                    })
                    .collect(),
            ),
        ),
        (
            "command",
            match &scan.command {
                Some(command) => jstr(command),
                None => Json::Null,
            },
        ),
        ("table", jbool(scan.table)),
        ("otherForm", jbool(scan.other_form)),
        ("inlineServers", jbool(scan.inline_servers)),
        (
            "headers",
            Json::Arr(scan.headers.iter().map(|h| jstr(h)).collect()),
        ),
    ])
}

fn entry_text(id: McpClientId, raw: Option<&Json>) -> Result<Option<String>, String> {
    match raw {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(units)) => Ok(Some(utf16::string(units))),
        Some(_) => {
            let method = match catalog::mcp_client(id).format {
                McpFormat::Toml => "split",
                McpFormat::Json { .. } => "trim",
            };
            Err(format!("text.{method} is not a function"))
        }
    }
}

struct FakeNpmChild {
    success: bool,
}

impl RunningCommand for FakeNpmChild {
    fn try_wait(&mut self) -> Result<Option<bool>, RunnerError> {
        Ok(Some(self.success))
    }

    fn kill(&mut self) {}

    fn wait(&mut self) {}
}

enum FakeNpmOutcome {
    Success,
    Fail,
    CouldNotStart,
}

struct FakeNpmRunner {
    outcome: FakeNpmOutcome,
    captured: Option<NpmCommand>,
}

impl CommandRunner for FakeNpmRunner {
    fn spawn(&mut self, command: &NpmCommand) -> Result<Box<dyn RunningCommand>, RunnerError> {
        match self.outcome {
            FakeNpmOutcome::CouldNotStart => Err(RunnerError::CouldNotStart),
            FakeNpmOutcome::Success => {
                self.captured = Some(command.clone());
                Ok(Box::new(FakeNpmChild { success: true }))
            }
            FakeNpmOutcome::Fail => {
                self.captured = Some(command.clone());
                Ok(Box::new(FakeNpmChild { success: false }))
            }
        }
    }
}

fn run_install_with_npm(object: &[(Vec<u16>, Json)]) -> Result<Json, String> {
    let temp = make_temp_folder()?;
    let result = (|| -> Result<Json, String> {
        let bin = temp.join("bin");
        let work = temp.join("work");
        std::fs::create_dir_all(&bin).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(&work).map_err(|error| error.to_string())?;
        let mode = match field(object, "mode") {
            Some(Json::Str(units)) => utf16::string(units),
            _ => "success".to_owned(),
        };
        if mode != "missing" {
            let script_path = bin.join("npm");
            let body = if mode == "spawn-fail" {
                "#!/pairdraw/no-such-interpreter\n"
            } else {
                "#!/bin/sh\nexit 0\n"
            };
            std::fs::write(&script_path, body).map_err(|error| error.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|error| error.to_string())?;
            }
        }
        let package = match field(object, "packageName") {
            Some(Json::Str(units)) => utf16::string(units),
            _ => "@pairdraw/mcp".to_owned(),
        };
        let search = bin.to_string_lossy().into_owned();
        let outcome = if mode == "fail" {
            FakeNpmOutcome::Fail
        } else if mode == "spawn-fail" {
            FakeNpmOutcome::CouldNotStart
        } else {
            FakeNpmOutcome::Success
        };
        let mut runner = FakeNpmRunner {
            outcome,
            captured: None,
        };
        let (ok, name, message) = match install_with_npm(&package, &search, &work, &mut runner) {
            Ok(()) => (true, Json::Null, Json::Null),
            Err(error) => {
                let name = if matches!(error, InstallError::ProgramNotFound(_)) {
                    "ProgramNotFoundError"
                } else {
                    "Error"
                };
                (false, jstr(name), jstr(&error.to_string()))
            }
        };
        let mut command = Json::Null;
        let mut cwd_matched = Json::Null;
        let mut path_matched = Json::Null;
        let mut args = Json::Null;
        if let Some(captured) = &runner.captured {
            command = jstr(
                captured
                    .program
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(""),
            );
            cwd_matched = jbool(
                match (
                    std::fs::canonicalize(&captured.cwd),
                    std::fs::canonicalize(&work),
                ) {
                    (Ok(left), Ok(right)) => left == right,
                    _ => false,
                },
            );
            path_matched = jbool(captured.path_env == search);
            args = Json::Arr(captured.args.iter().map(|arg| jstr(arg)).collect());
        }
        Ok(jobj(vec![
            ("ok", jbool(ok)),
            ("name", name),
            ("message", message),
            ("command", command),
            ("cwdMatched", cwd_matched),
            ("pathMatched", path_matched),
            ("args", args),
        ]))
    })();
    let _ = std::fs::remove_dir_all(&temp);
    result
}

fn run_script(object: &[(Vec<u16>, Json)]) -> Result<Json, String> {
    let op = field(object, "op").and_then(as_text).unwrap_or_default();
    match op.as_str() {
        "clients" => Ok(clients_json()),
        "inspectEntry" => {
            let id = client_id(object)?;
            let text = entry_text(id, field(object, "text"))?;
            Ok(jstr(entry_state_text(inspect_entry_id(
                id,
                text.as_deref(),
            ))))
        }
        "editEntry" => {
            let id = client_id(object)?;
            let text = entry_text(id, field(object, "text"))?;
            let enabled = js_truthy(field(object, "enabled"));
            Ok(edit_json(edit_entry_id(id, text.as_deref(), enabled)))
        }
        "jsonValue" => {
            let units = js_text(field(object, "text"), "startsWith", "text")?;
            let tree = parse_json_tree(&units);
            Ok(jobj(vec![
                ("parsed", jbool(tree.is_some())),
                (
                    "value",
                    match tree {
                        Some(node) => tree_value(&node),
                        None => Json::Null,
                    },
                ),
            ]))
        }
        "setNestedMember" => {
            let text = js_text(field(object, "text"), "trim", "text")?;
            let edited = set_nested_member_value(
                &text,
                field(object, "container"),
                field(object, "key"),
                field(object, "value"),
            )?;
            Ok(match edited {
                Some(edited) => jstr(&utf16::string(&edited)),
                None => Json::Null,
            })
        }
        "removeNestedMember" => {
            let text = js_text(field(object, "text"), "startsWith", "text")?;
            let edited =
                remove_nested_member_value(&text, field(object, "container"), field(object, "key"));
            Ok(match edited {
                Some(edited) => jstr(&utf16::string(&edited)),
                None => Json::Null,
            })
        }
        "scanServer" => {
            let units = js_text(field(object, "text"), "split", "text")?;
            let text = utf16::string(&units);
            let scan = scan_for_op(&text, field(object, "name"))?;
            Ok(scan_json(&scan))
        }
        "removeServerTables" => {
            let units = js_text(field(object, "text"), "split", "text")?;
            let text = utf16::string(&units);
            let scan = scan_for_op(&text, field(object, "name"))?;
            Ok(jstr(&remove_server_tables(&text, &scan)))
        }
        "appendServerTable" => {
            let units = js_text(field(object, "text"), "includes", "text")?;
            let text = utf16::string(&units);
            Ok(jstr(&append_server_table_value(
                &text,
                field(object, "name"),
                field(object, "command"),
            )))
        }
        "inspectClient" => {
            let mut store = FakeStore::new(object)?;
            let id = client_id(object)?;
            Ok(status_json(&inspect_client_id(&mut store, id)))
        }
        "setClientEntry" => {
            let mut store = FakeStore::new(object)?;
            let id = client_id(object)?;
            let enabled = js_truthy(field(object, "enabled"));
            let change = set_client_entry_id(&mut store, id, enabled);
            Ok(jobj(vec![
                ("change", change_json(&change)),
                ("writes", store.writes_json()),
                ("files", store.files_json()),
            ]))
        }
        "installCommand" => run_install_command(object),
        "installWithNpm" => run_install_with_npm(object),
        _ => Ok(jobj(vec![("error", jstr("unknown op"))])),
    }
}

/// Port of `runMcpInstallScript` (`driver.ts`).
pub async fn run_mcp_install_script(script: String) -> Result<String, String> {
    let parsed = js_json::parse(&key_units(&script));
    let Some(Json::Obj(object)) = &parsed else {
        let invalid = jobj(vec![("error", jstr("invalid script"))]);
        return Ok(utf16::string(&js_json::stringify(&invalid)));
    };
    let out = match run_script(object) {
        Ok(value) => value,
        Err(message) => jobj(vec![("error", jstr(&message))]),
    };
    Ok(utf16::string(&js_json::stringify(&out)))
}
