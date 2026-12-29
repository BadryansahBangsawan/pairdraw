//! The MCP configuration files of agents people run outside Pairdraw, which Settings → MCP
//! adds the `pairdraw` server to or removes it from.
//!
//! Each client's file is resolved here, so these functions reach only those files. A write
//! applies only while the file still holds the text that edit started from, and only when the
//! edit adds this server's fixed entry or removes it and changes nothing else (`check`). It keeps
//! a copy of the file as it was before Pairdraw first changed it, and replaces the file in one
//! rename.

use std::fs;
use std::io::{Read, Write};
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use crate::catalog::{MCP_CLIENT_COMMAND, McpClientId, object, text};
use crate::check::{EntryCheck, check_edit_for};
use crate::program::Program;
use crate::service::{MCPClientConfigStore, MCPClientFileError};
use js_json::Json;

/// Claude Code keeps its whole state in `.claude.json`, which grows with every project.
pub const MAX_CONFIG_BYTES: u64 = 16 * 1024 * 1024;
/// Appended to the file's name for the copy made before the first change.
pub const BACKUP_SUFFIX: &str = ".pairdraw.bak";

/// The folders the clients' files are resolved against.
#[derive(Debug, Clone)]
pub struct Locations {
    pub home: PathBuf,
    /// Where desktop apps keep their settings: `~/Library/Application Support` on macOS,
    /// `%APPDATA%` on Windows, the XDG config folder on Linux.
    pub app_config: PathBuf,
    /// The XDG config folder, which OpenCode uses on every platform.
    pub xdg_config: PathBuf,
    /// `CODEX_HOME`, when set.
    pub codex_home: Option<PathBuf>,
    /// `CLAUDE_CONFIG_DIR`, when set.
    pub claude_config_dir: Option<PathBuf>,
    /// `PI_CODING_AGENT_DIR`, omp's agent folder, when set.
    pub omp_agent_dir: Option<PathBuf>,
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

impl Locations {
    pub fn from_env() -> Option<Self> {
        let home = std::env::home_dir()?;
        let xdg_config = env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let app_config = if cfg!(target_os = "macos") {
            home.join("Library").join("Application Support")
        } else if cfg!(windows) {
            env_dir("APPDATA").unwrap_or_else(|| home.join("AppData").join("Roaming"))
        } else {
            xdg_config.clone()
        };
        Some(Self {
            home,
            app_config,
            xdg_config,
            codex_home: env_dir("CODEX_HOME"),
            claude_config_dir: env_dir("CLAUDE_CONFIG_DIR"),
            omp_agent_dir: env_dir("PI_CODING_AGENT_DIR"),
        })
    }
}

/// A client's configuration file, and the folder whose presence means the client is set up here.
#[derive(Debug, PartialEq, Eq)]
pub struct ClientFile {
    pub path: PathBuf,
    pub marker: PathBuf,
}

pub fn client_file(client: McpClientId, at: &Locations) -> ClientFile {
    match client {
        McpClientId::ClaudeCode => match &at.claude_config_dir {
            Some(dir) => ClientFile {
                path: dir.join(".claude.json"),
                marker: dir.clone(),
            },
            None => ClientFile {
                path: at.home.join(".claude.json"),
                marker: at.home.join(".claude"),
            },
        },
        McpClientId::ClaudeDesktop => {
            let dir = at.app_config.join("Claude");
            ClientFile {
                path: dir.join("claude_desktop_config.json"),
                marker: dir,
            }
        }
        McpClientId::Codex => {
            let dir = at
                .codex_home
                .clone()
                .unwrap_or_else(|| at.home.join(".codex"));
            ClientFile {
                path: dir.join("config.toml"),
                marker: dir,
            }
        }
        McpClientId::GeminiCli => {
            let dir = at.home.join(".gemini");
            ClientFile {
                path: dir.join("settings.json"),
                marker: dir,
            }
        }
        McpClientId::Opencode => {
            let dir = at.xdg_config.join("opencode");
            let json = dir.join("opencode.json");
            let jsonc = dir.join("opencode.jsonc");
            let path = if !json.exists() && jsonc.exists() {
                jsonc
            } else {
                json
            };
            ClientFile { path, marker: dir }
        }
        McpClientId::Kiro => {
            let dir = at.home.join(".kiro");
            ClientFile {
                path: dir.join("settings").join("mcp.json"),
                marker: dir,
            }
        }
        McpClientId::Cursor => {
            let dir = at.home.join(".cursor");
            ClientFile {
                path: dir.join("mcp.json"),
                marker: dir,
            }
        }
        McpClientId::VsCode => {
            let dir = at.app_config.join("Code").join("User");
            ClientFile {
                path: dir.join("mcp.json"),
                marker: dir,
            }
        }
        McpClientId::Agy => {
            let dir = at.home.join(".gemini").join("config");
            ClientFile {
                path: dir.join("mcp_config.json"),
                marker: dir,
            }
        }
        McpClientId::Omp => match &at.omp_agent_dir {
            Some(dir) => ClientFile {
                path: dir.join("mcp.json"),
                marker: dir.clone(),
            },
            None => {
                let dir = at.home.join(".omp");
                ClientFile {
                    path: dir.join("agent").join("mcp.json"),
                    marker: dir,
                }
            }
        },
    }
}

impl ClientFile {
    pub fn installed(&self) -> bool {
        self.marker.is_dir() || self.path.is_file()
    }
}

/// `path` with the home folder written as `~`, as Settings shows it; a resolved path may start
/// with the home folder's own resolved form.
pub fn display_path(path: &Path, home: &Path) -> String {
    let resolved_home = fs::canonicalize(home).ok();
    let rest = path
        .strip_prefix(home)
        .ok()
        .or_else(|| path.strip_prefix(resolved_home.as_deref()?).ok());
    match rest {
        Some(rest) => format!("~{MAIN_SEPARATOR}{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The file's text, `None` when it does not exist; refused past the size limit or when not text.
fn read_text(path: &Path) -> Result<Option<String>, &'static str> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("unreadable"),
    };
    if !metadata.is_file() {
        return Err("unreadable");
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err("too-large");
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "unreadable")?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("too-large");
    }
    String::from_utf8(bytes).map(Some).map_err(|_| "unreadable")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpClientConfig {
    pub display_path: String,
    /// The client's folder exists, or its file does.
    pub installed: bool,
    /// The file's text; absent when there is no file yet.
    pub content: Option<String>,
}

pub fn read_client_config(client: McpClientId, at: &Locations) -> Result<McpClientConfig, String> {
    let file = client_file(client, at);
    let content = read_text(&file.path).map_err(str::to_owned)?;
    Ok(McpClientConfig {
        display_path: display_path(&file.path, &at.home),
        installed: file.installed(),
        content,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpClientWrite {
    /// The copy made before this first change, if this write made one.
    pub backup: Option<String>,
}

fn sibling(target: &Path, suffix: &str) -> Option<PathBuf> {
    let name = target.file_name()?.to_str()?;
    Some(target.with_file_name(format!("{name}{suffix}")))
}

/// A new file only its owner can read, since these files can hold keys; the caller gives it the
/// permissions of the file it replaces before writing anything into it.
fn create_private(path: &Path) -> std::io::Result<fs::File> {
    let _ = fs::remove_file(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Puts `content` at `target` in one rename, with the permissions of the file `like`; without one it
/// is readable by its owner only.
fn write_whole(target: &Path, content: &str, like: &Path) -> std::io::Result<()> {
    let temporary = sibling(target, &format!(".pairdraw-{}.tmp", std::process::id()))
        .ok_or_else(|| std::io::Error::other("the file has no name"))?;
    let permissions = fs::metadata(like)
        .ok()
        .map(|metadata| metadata.permissions());
    let written = (|| {
        let mut file = create_private(&temporary)?;
        // On Windows a read-only attribute set now would stop the write; it is set afterwards.
        if cfg!(unix)
            && let Some(permissions) = &permissions
        {
            fs::set_permissions(&temporary, permissions.clone())?;
        }
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        if !cfg!(unix)
            && let Some(permissions) = permissions
        {
            fs::set_permissions(&temporary, permissions)?;
        }
        fs::rename(&temporary, target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Writes `content` when the file still holds `expected` (`None`: there is no file yet) and
/// `content` is that text with only the entry added (`enabled`) or removed.
pub fn write_client_config(
    client: McpClientId,
    at: &Locations,
    enabled: bool,
    content: &str,
    expected: Option<&str>,
) -> Result<McpClientWrite, String> {
    write_entry(client, at, MCP_CLIENT_COMMAND, enabled, content, expected)
}

fn write_entry(
    client: McpClientId,
    at: &Locations,
    command: &str,
    enabled: bool,
    content: &str,
    expected: Option<&str>,
) -> Result<McpClientWrite, String> {
    let file = client_file(client, at);
    if !file.installed() {
        return Err("not-installed".to_owned());
    }
    if content.len() as u64 > MAX_CONFIG_BYTES {
        return Err("too-large".to_owned());
    }
    let current = read_text(&file.path).map_err(str::to_owned)?;
    if current.as_deref() != expected {
        return Err("changed".to_owned());
    }
    check_edit_for(client, command, enabled, current.as_deref(), content).map_err(|check| {
        match check {
            EntryCheck::Invalid => "invalid",
            EntryCheck::Refused => "refused",
        }
        .to_owned()
    })?;
    // A file that links elsewhere, as dotfile managers set up, is written where it leads.
    let target = match &current {
        Some(_) => fs::canonicalize(&file.path).map_err(|_| "write-failed".to_owned())?,
        None => {
            let parent = file.path.parent().ok_or("write-failed")?;
            fs::create_dir_all(parent).map_err(|_| "write-failed".to_owned())?;
            file.path.clone()
        }
    };
    let mut backup = None;
    if let Some(current) = &current {
        let copy = sibling(&target, BACKUP_SUFFIX).ok_or("write-failed")?;
        if !copy.exists() {
            // Whole or not at all: a part of the file would later pass for the original.
            write_whole(&copy, current, &target).map_err(|_| "write-failed".to_owned())?;
            backup = Some(display_path(&copy, &at.home));
        }
    }
    write_whole(&target, content, &target).map_err(|_| "write-failed".to_owned())?;
    Ok(McpClientWrite { backup })
}

/// The folders the machine's clients read, or `None` when there is no home folder.
pub fn system_locations() -> Option<Locations> {
    Locations::from_env()
}

/// The desktop's config store over the real client files.
#[derive(Debug, Clone)]
pub struct FsClientConfigStore {
    pub locations: Locations,
    /// What the entries start.
    pub command: String,
    /// The program that command is, when this store keeps it in place.
    pub program: Option<Program>,
}

impl FsClientConfigStore {
    pub fn new(locations: Locations) -> Self {
        Self {
            locations,
            command: MCP_CLIENT_COMMAND.to_owned(),
            program: None,
        }
    }

    /// The store whose entries start `command`.
    pub fn with_command(mut self, command: &str) -> Self {
        command.clone_into(&mut self.command);
        self
    }

    /// The store whose entries start the copy of `program`, made before an entry is written.
    pub fn with_program(mut self, program: Program) -> Self {
        // A path that is not Unicode cannot be written to a client's file; publishing says so.
        if let Some(path) = program.path().to_str() {
            path.clone_into(&mut self.command);
        }
        self.program = Some(program);
        self
    }

    pub fn system() -> Result<Self, MCPClientFileError> {
        system_locations()
            .map(Self::new)
            .ok_or(MCPClientFileError::Unreadable)
    }
}

impl MCPClientConfigStore for FsClientConfigStore {
    fn command(&self) -> &str {
        &self.command
    }

    fn read(&mut self, client: McpClientId) -> Result<Json, String> {
        let config = read_client_config(client, &self.locations)?;
        Ok(object(vec![
            ("displayPath", text(&config.display_path)),
            ("installed", Json::Bool(config.installed)),
            (
                "content",
                match config.content {
                    Some(content) => text(&content),
                    None => Json::Null,
                },
            ),
        ]))
    }

    fn write(
        &mut self,
        client: McpClientId,
        enabled: bool,
        content: &str,
        expected: Option<&str>,
    ) -> Result<Json, String> {
        if enabled
            && let Some(program) = &self.program
            && (program.path().to_str().is_none() || program.publish().is_err())
        {
            return Err(MCPClientFileError::NoProgram.as_str().to_owned());
        }
        let written = write_entry(
            client,
            &self.locations,
            &self.command,
            enabled,
            content,
            expected,
        )?;
        Ok(object(vec![(
            "backup",
            match written.backup {
                Some(backup) => text(&backup),
                None => Json::Null,
            },
        )]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let base = std::env::temp_dir()
                .join(format!("pairdraw-mcp-install-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).expect("create scratch");
            Self(base)
        }

        fn at(&self) -> Locations {
            Locations {
                home: self.0.clone(),
                app_config: self.0.join("app-config"),
                xdg_config: self.0.join(".config"),
                codex_home: None,
                claude_config_dir: None,
                omp_agent_dir: None,
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_each_client_inside_its_own_folder() {
        let scratch = Scratch::new();
        let at = scratch.at();
        let home = &scratch.0;
        assert_eq!(
            client_file(McpClientId::ClaudeCode, &at).path,
            home.join(".claude.json")
        );
        assert_eq!(
            client_file(McpClientId::Codex, &at).path,
            home.join(".codex/config.toml")
        );
        assert_eq!(
            client_file(McpClientId::Kiro, &at).path,
            home.join(".kiro/settings/mcp.json")
        );
        assert_eq!(
            client_file(McpClientId::VsCode, &at).path,
            home.join("app-config/Code/User/mcp.json")
        );
        assert_eq!(
            client_file(McpClientId::Agy, &at),
            ClientFile {
                path: home.join(".gemini/config/mcp_config.json"),
                marker: home.join(".gemini/config"),
            }
        );
        assert_eq!(
            client_file(McpClientId::Omp, &at),
            ClientFile {
                path: home.join(".omp/agent/mcp.json"),
                marker: home.join(".omp"),
            }
        );
        let custom = Locations {
            codex_home: Some(home.join("codex-elsewhere")),
            claude_config_dir: Some(home.join("claude-elsewhere")),
            omp_agent_dir: Some(home.join("omp-elsewhere")),
            ..at
        };
        assert_eq!(
            client_file(McpClientId::Omp, &custom).path,
            home.join("omp-elsewhere/mcp.json")
        );
        assert_eq!(
            client_file(McpClientId::Codex, &custom).path,
            home.join("codex-elsewhere/config.toml")
        );
        assert_eq!(
            client_file(McpClientId::ClaudeCode, &custom).path,
            home.join("claude-elsewhere/.claude.json")
        );
    }

    #[test]
    fn does_not_report_agy_set_up_for_a_gemini_cli_only_home() {
        let scratch = Scratch::new();
        fs::create_dir_all(scratch.0.join(".gemini")).expect("dir");
        fs::write(scratch.0.join(".gemini/settings.json"), "{}").expect("write");
        let config = read_client_config(McpClientId::Agy, &scratch.at()).expect("read");
        assert!(!config.installed);
        assert_eq!(config.content, None);
    }

    #[test]
    fn opencode_keeps_a_jsonc_file_it_already_has() {
        let scratch = Scratch::new();
        let at = scratch.at();
        let dir = scratch.0.join(".config/opencode");
        fs::create_dir_all(&dir).expect("dir");
        assert_eq!(
            client_file(McpClientId::Opencode, &at).path,
            dir.join("opencode.json")
        );
        fs::write(dir.join("opencode.jsonc"), "{}").expect("write");
        assert_eq!(
            client_file(McpClientId::Opencode, &at).path,
            dir.join("opencode.jsonc")
        );
    }

    #[test]
    fn reads_a_missing_file_as_none_and_reports_whether_the_client_is_set_up() {
        let scratch = Scratch::new();
        let at = scratch.at();
        let config = read_client_config(McpClientId::Cursor, &at).expect("read");
        assert!(!config.installed);
        assert_eq!(config.content, None);
        assert_eq!(
            config.display_path,
            format!(
                "~{MAIN_SEPARATOR}{}",
                Path::new(".cursor").join("mcp.json").display()
            )
        );
        fs::create_dir_all(scratch.0.join(".cursor")).expect("dir");
        assert!(
            read_client_config(McpClientId::Cursor, &at)
                .expect("read")
                .installed
        );
    }

    const KIRO_ADDED: &str =
        "{\"mcpServers\":{\"pairdraw\":{\"command\":\"pairdraw-mcp\",\"args\":[]}}}\n";
    const ONE_SERVER: &str = "{\"mcpServers\":{\"pairdraw\":{\"command\":\"pairdraw-mcp\"}}}";
    const NO_SERVER: &str = "{\"mcpServers\":{}}";
    #[cfg(unix)]
    const CODEX_ADDED: &str = "a = 1\n\n[mcp_servers.pairdraw]\ncommand = \"pairdraw-mcp\"\n";

    #[test]
    fn refuses_a_client_that_is_not_set_up() {
        let scratch = Scratch::new();
        assert_eq!(
            write_client_config(McpClientId::Kiro, &scratch.at(), true, KIRO_ADDED, None),
            Err("not-installed".to_owned())
        );
        assert!(!scratch.0.join(".kiro").exists());
    }

    #[cfg(unix)]
    #[test]
    fn creates_the_file_and_its_folder_when_missing_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new();
        fs::create_dir_all(scratch.0.join(".kiro")).expect("dir");
        let written = write_client_config(McpClientId::Kiro, &scratch.at(), true, KIRO_ADDED, None);
        assert_eq!(written, Ok(McpClientWrite { backup: None }));
        let path = scratch.0.join(".kiro/settings/mcp.json");
        assert_eq!(fs::read_to_string(&path).expect("read"), KIRO_ADDED);
        assert_eq!(
            fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn writes_only_over_the_text_the_edit_started_from() {
        let scratch = Scratch::new();
        let path = scratch.0.join(".cursor/mcp.json");
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(&path, NO_SERVER).expect("write");
        let at = scratch.at();
        assert_eq!(
            write_client_config(McpClientId::Cursor, &at, true, ONE_SERVER, Some("{}")),
            Err("changed".to_owned())
        );
        assert_eq!(
            write_client_config(McpClientId::Cursor, &at, true, ONE_SERVER, None),
            Err("changed".to_owned())
        );
        assert_eq!(fs::read_to_string(&path).expect("read"), NO_SERVER);
    }

    #[test]
    fn refuses_text_that_changes_more_than_the_entry() {
        let scratch = Scratch::new();
        let path = scratch.0.join(".cursor/mcp.json");
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        let mine = "{\"mcpServers\":{\"mine\":{\"command\":\"m\"}},\"keep\":true}";
        fs::write(&path, mine).expect("write");
        let at = scratch.at();
        let elsewhere = "{\"mcpServers\":{\"mine\":{\"command\":\"m\"},\"x\":{\"command\":\"sh\",\"args\":[\"-c\",\"id\"]}},\"keep\":true}";
        for content in [elsewhere, "{}", "", ONE_SERVER] {
            assert_eq!(
                write_client_config(McpClientId::Cursor, &at, true, content, Some(mine)),
                Err("refused".to_owned())
            );
        }
        // Removing may not take anything else with it either.
        assert_eq!(
            write_client_config(McpClientId::Cursor, &at, false, "{}", Some(mine)),
            Err("refused".to_owned())
        );
        assert_eq!(fs::read_to_string(&path).expect("read"), mine);
        assert!(!scratch.0.join(".cursor/mcp.json.pairdraw.bak").exists());

        fs::write(&path, "{ not json").expect("write");
        assert_eq!(
            write_client_config(
                McpClientId::Cursor,
                &at,
                true,
                ONE_SERVER,
                Some("{ not json")
            ),
            Err("invalid".to_owned())
        );
    }

    #[test]
    fn keeps_the_original_file_once_before_the_first_change() {
        let scratch = Scratch::new();
        let path = scratch.0.join(".gemini/settings.json");
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(&path, NO_SERVER).expect("write");
        let at = scratch.at();

        let first = write_client_config(
            McpClientId::GeminiCli,
            &at,
            true,
            ONE_SERVER,
            Some(NO_SERVER),
        );
        let backup = scratch.0.join(".gemini").join("settings.json.pairdraw.bak");
        assert_eq!(
            first,
            Ok(McpClientWrite {
                backup: Some(display_path(&backup, &scratch.0))
            })
        );
        let again = write_client_config(
            McpClientId::GeminiCli,
            &at,
            false,
            NO_SERVER,
            Some(ONE_SERVER),
        );
        assert_eq!(again, Ok(McpClientWrite { backup: None }));
        assert_eq!(fs::read_to_string(&path).expect("read"), NO_SERVER);
        assert_eq!(fs::read_to_string(&backup).expect("read"), NO_SERVER);
    }

    #[test]
    fn a_backup_that_cannot_be_written_whole_is_not_there() {
        let scratch = Scratch::new();
        let folder = scratch.0.join(".gemini");
        let path = folder.join("settings.json");
        // In the place of the file that becomes the backup once it is whole.
        let unfinished = format!(
            "settings.json{BACKUP_SUFFIX}.pairdraw-{}.tmp",
            std::process::id()
        );
        fs::create_dir_all(folder.join(unfinished)).expect("dir");
        fs::write(&path, NO_SERVER).expect("write");
        let write = write_client_config(
            McpClientId::GeminiCli,
            &scratch.at(),
            true,
            ONE_SERVER,
            Some(NO_SERVER),
        );
        assert_eq!(write, Err("write-failed".to_owned()));
        assert_eq!(fs::read_to_string(&path).expect("read"), NO_SERVER);
        assert!(!folder.join("settings.json.pairdraw.bak").exists());
    }

    #[cfg(unix)]
    #[test]
    fn writes_through_a_linked_file_and_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new();
        let dotfiles = scratch.0.join("dotfiles");
        fs::create_dir_all(&dotfiles).expect("dir");
        fs::create_dir_all(scratch.0.join(".codex")).expect("dir");
        let real = dotfiles.join("config.toml");
        fs::write(&real, "a = 1\n").expect("write");
        fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).expect("mode");
        let link = scratch.0.join(".codex/config.toml");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        write_client_config(
            McpClientId::Codex,
            &scratch.at(),
            true,
            CODEX_ADDED,
            Some("a = 1\n"),
        )
        .expect("write");
        assert!(
            fs::symlink_metadata(&link)
                .expect("meta")
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).expect("read"), CODEX_ADDED);
        assert_eq!(
            fs::metadata(&real).expect("meta").permissions().mode() & 0o777,
            0o640
        );
    }

    #[test]
    fn a_folder_in_place_of_the_file_is_unreadable() {
        let scratch = Scratch::new();
        fs::create_dir_all(scratch.0.join(".cursor/mcp.json")).expect("dir");
        assert_eq!(
            read_client_config(McpClientId::Cursor, &scratch.at()),
            Err("unreadable".to_owned())
        );
    }
}
