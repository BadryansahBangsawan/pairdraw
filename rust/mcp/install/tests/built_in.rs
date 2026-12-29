//! The entry that starts the server shipped with the app: an absolute path, and the move of an
//! entry that still starts the npm package.

use pairdraw_mcp_install::{
    BACKUP_SUFFIX, FsClientConfigStore, Locations, MCPClientChange, MCPClientChangeFailure,
    MCPClientEntryState, MCPClientFileError, MCPClientState, McpClientId, Program,
    inspect_client_id, set_client_entry_id,
};

/// A path with a space, as a Mac's data folder has, and backslashes, as Windows has.
const UNIX: &str = "/Users/a b/Library/Application Support/x/bin/pairdraw-mcp";
const WINDOWS: &str = r"C:\Users\a b\AppData\Local\x\bin\pairdraw-mcp.exe";

struct Home(std::path::PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("pairdraw-built-in-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".cursor")).expect("cursor");
        std::fs::create_dir_all(dir.join(".codex")).expect("codex");
        std::fs::create_dir_all(dir.join(".config/opencode")).expect("opencode");
        Self(dir)
    }

    fn store(&self, command: &str) -> FsClientConfigStore {
        FsClientConfigStore::new(Locations {
            home: self.0.clone(),
            app_config: self.0.join("app-config"),
            xdg_config: self.0.join(".config"),
            codex_home: None,
            claude_config_dir: None,
            omp_agent_dir: None,
        })
        .with_command(command)
    }

    fn put(&self, path: &str, text: &str) {
        std::fs::write(self.0.join(path), text).expect("write");
    }

    fn get(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).expect("read")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn state(store: &mut FsClientConfigStore, id: McpClientId) -> MCPClientState {
    inspect_client_id(store, id).state
}

fn on(store: &mut FsClientConfigStore, id: McpClientId) {
    let change = set_client_entry_id(store, id, true);
    assert!(
        matches!(&change, MCPClientChange::Saved { status, .. }
            if status.state == MCPClientState::Entry(MCPClientEntryState::Added)),
        "{change:?}"
    );
}

const OUTDATED: MCPClientState = MCPClientState::Entry(MCPClientEntryState::Outdated);
const CUSTOM: MCPClientState = MCPClientState::Entry(MCPClientEntryState::Custom);

#[test]
fn a_new_entry_names_the_program_by_its_absolute_path() {
    for command in [UNIX, WINDOWS] {
        let home = Home::new(if command == UNIX { "new-u" } else { "new-w" });
        let mut store = home.store(command);
        on(&mut store, McpClientId::Cursor);
        on(&mut store, McpClientId::Codex);
        let cursor: serde_json::Value =
            serde_json::from_str(&home.get(".cursor/mcp.json")).expect("json");
        assert_eq!(cursor["mcpServers"]["pairdraw"]["command"], command);
        let codex: toml::Table = home.get(".codex/config.toml").parse().expect("toml");
        assert_eq!(
            codex["mcp_servers"]["pairdraw"]["command"].as_str(),
            Some(command)
        );
    }
}

#[test]
fn an_npm_entry_is_recognised_however_it_was_written() {
    let home = Home::new("forms");
    let mut store = home.store(UNIX);
    for entry in [
        r#"{"command":"pairdraw-mcp"}"#,
        r#"{"command":"/home/a/.npm-global/bin/pairdraw-mcp"}"#,
        r#"{"command":"C:\\Users\\a\\AppData\\Roaming\\npm\\pairdraw-mcp.cmd"}"#,
        r#"{"command":"npx","args":["@pairdraw/mcp"]}"#,
        r#"{"command":"npx","args":["-y","@pairdraw/mcp@0.22.5"]}"#,
        r#"{"command":"bunx","args":["pairdraw-mcp"]}"#,
        r#"{"command":"cmd","args":["/c","npx","-y","@pairdraw/mcp"]}"#,
    ] {
        home.put(
            ".cursor/mcp.json",
            &format!(r#"{{"mcpServers":{{"pairdraw":{entry}}}}}"#),
        );
        assert_eq!(state(&mut store, McpClientId::Cursor), OUTDATED, "{entry}");
    }
    for entry in [
        r#"{"command":"bun","args":["/src/pairdraw/packages/mcp/src/stdio.ts"]}"#,
        r#"{"command":"npx","args":["-p","@pairdraw/mcp","pairdraw-connect"]}"#,
        r#"{"command":"pairdraw-mcp-http"}"#,
        r#"{"url":"http://127.0.0.1:7600/mcp"}"#,
    ] {
        home.put(
            ".cursor/mcp.json",
            &format!(r#"{{"mcpServers":{{"pairdraw":{entry}}}}}"#),
        );
        assert_eq!(state(&mut store, McpClientId::Cursor), CUSTOM, "{entry}");
    }
}

#[test]
fn turning_the_switch_on_moves_the_entry_and_keeps_the_rest_of_the_file() {
    let home = Home::new("move");
    let mut store = home.store(UNIX);
    let before = "{\n  // mine\n  \"mcpServers\": {\n    \"other\": { \"command\": \"npx\", \"args\": [\"@pairdraw/mcp\"] },\n    \"pairdraw\": {\n      // why\n      \"command\": \"npx\",\n      \"args\": [\"-y\", \"@pairdraw/mcp\"],\n      \"env\": { \"PAIRDRAW_MCP_ROOT\": \"/d\" }\n    }\n  }\n}\n";
    home.put(".cursor/mcp.json", before);
    on(&mut store, McpClientId::Cursor);
    let expected = before.replace(
        "\"command\": \"npx\",\n      \"args\": [\"-y\", \"@pairdraw/mcp\"]",
        &format!("\"command\": \"{UNIX}\",\n      \"args\": []"),
    );
    assert_eq!(home.get(".cursor/mcp.json"), expected);
    assert_eq!(
        home.get(&format!(".cursor/mcp.json{BACKUP_SUFFIX}")),
        before
    );
}

#[test]
fn opencode_keeps_its_command_as_a_list() {
    let home = Home::new("opencode");
    let mut store = home.store(UNIX);
    home.put(
        ".config/opencode/opencode.json",
        r#"{"mcp":{"pairdraw":{"type":"local","command":["bunx","@pairdraw/mcp"],"enabled":false}}}"#,
    );
    assert_eq!(state(&mut store, McpClientId::Opencode), OUTDATED);
    on(&mut store, McpClientId::Opencode);
    let file: serde_json::Value =
        serde_json::from_str(&home.get(".config/opencode/opencode.json")).expect("json");
    let entry = &file["mcp"]["pairdraw"];
    assert_eq!(entry["command"], serde_json::json!([UNIX]));
    assert_eq!(entry["enabled"], false);
}

#[test]
fn codex_is_moved_line_by_line() {
    let home = Home::new("codex");
    let mut store = home.store(WINDOWS);
    home.put(
        ".codex/config.toml",
        "model = \"x\" # keep\n\n[mcp_servers.pairdraw]\n# why\ncommand = \"npx\" # old\nargs = [\n  \"-y\",\n  \"@pairdraw/mcp\", # pinned\n] # end\nstartup_timeout_sec = 20\n\n[mcp_servers.pairdraw.env]\nA = \"1\"\n",
    );
    assert_eq!(state(&mut store, McpClientId::Codex), OUTDATED);
    on(&mut store, McpClientId::Codex);
    let escaped = WINDOWS.replace('\\', "\\\\");
    assert_eq!(
        home.get(".codex/config.toml"),
        format!(
            "model = \"x\" # keep\n\n[mcp_servers.pairdraw]\n# why\ncommand = \"{escaped}\" # old\nargs = [] # end\nstartup_timeout_sec = 20\n\n[mcp_servers.pairdraw.env]\nA = \"1\"\n"
        )
    );
}

#[test]
fn turning_an_old_entry_off_removes_it_and_nothing_else() {
    let home = Home::new("off");
    let mut store = home.store(UNIX);
    home.put(
        ".cursor/mcp.json",
        "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"o\" },\n    \"pairdraw\": { \"command\": \"pairdraw-mcp\" }\n  }\n}\n",
    );
    set_client_entry_id(&mut store, McpClientId::Cursor, false);
    assert_eq!(
        home.get(".cursor/mcp.json"),
        "{\n  \"mcpServers\": {\n    \"other\": { \"command\": \"o\" }\n  }\n}\n"
    );
}

#[test]
fn the_program_is_copied_beside_the_data_and_renewed() {
    let home = Home::new("program");
    let source = home.0.join("app").join("pairdraw-mcp");
    let folder = home.0.join("data dir").join("bin");
    std::fs::create_dir_all(home.0.join("app")).expect("app");
    std::fs::write(&source, b"one").expect("program");

    let program = Program::new(Some(source.clone()), folder.clone());
    let path = program.publish().expect("publish");
    assert_eq!(path, program.path());
    assert!(path.starts_with(&folder), "{path:?}");
    assert_eq!(std::fs::read(&path).expect("copy"), b"one");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    // An update of the app brings another program.
    std::fs::write(&source, b"two").expect("update");
    program.publish().expect("publish again");
    assert_eq!(std::fs::read(&path).expect("copy"), b"two");

    // The app is gone or moved: the copy stays, and clients keep a program to start.
    std::fs::remove_file(&source).expect("remove");
    assert_eq!(program.publish().expect("kept"), path);
    assert_eq!(std::fs::read(&path).expect("copy"), b"two");
    assert_eq!(
        std::fs::read_dir(&folder).expect("folder").count(),
        1,
        "no temporary files stay"
    );
}

#[test]
fn a_switch_without_a_program_writes_nothing() {
    let home = Home::new("no-program");
    let program = Program::new(Some(home.0.join("missing")), home.0.join("bin"));
    let mut store = home.store("unused").with_program(program.clone());
    let change = set_client_entry_id(&mut store, McpClientId::Cursor, true);
    assert!(
        matches!(
            change,
            MCPClientChange::Failed {
                reason: MCPClientChangeFailure::File(MCPClientFileError::NoProgram),
                ..
            }
        ),
        "{change:?}"
    );
    assert!(!home.0.join(".cursor/mcp.json").exists());

    std::fs::write(home.0.join("missing"), b"built").expect("program");
    on(&mut store, McpClientId::Cursor);
    let file: serde_json::Value =
        serde_json::from_str(&home.get(".cursor/mcp.json")).expect("json");
    assert_eq!(
        file["mcpServers"]["pairdraw"]["command"],
        program.path().to_str().expect("utf-8")
    );
}
