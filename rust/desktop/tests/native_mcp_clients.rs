//! Native acceptance: `tests/e2e/native/mcp/clients.spec.ts` — every MCP client id reads by name
//! and resolves its config under the home folder, and an unknown client is refused.

use pairdraw_mcp_install::{
    CLIENT_ORDER, Locations, McpClientId, client_file, display_path, mcp_clients,
    read_client_config,
};

#[test]
fn every_client_id_resolves_under_home_and_unknown_client_is_refused() {
    let home = std::env::temp_dir().join(format!(
        "pairdraw-native-mcp-clients-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("create home");
    let at = Locations {
        home: home.clone(),
        app_config: home.join("Library").join("Application Support"),
        xdg_config: home.join(".config"),
        codex_home: None,
        claude_config_dir: None,
        omp_agent_dir: None,
    };

    let clients = mcp_clients();
    assert_eq!(clients.len(), CLIENT_ORDER.len());
    assert_eq!(clients.len(), 10);
    for (client, expected_id) in clients.iter().zip(CLIENT_ORDER) {
        assert_eq!(client.id, expected_id);
        let id = McpClientId::from_id(client.id.as_str()).expect("a catalog id must parse back");
        assert_eq!(id, client.id);
        let file = client_file(client.id, &at);
        assert!(
            file.path.starts_with(&home),
            "{id:?} resolved outside the home folder: {}",
            file.path.display()
        );
        let shown = display_path(&file.path, &home);
        assert!(
            shown.starts_with('~'),
            "{id:?} display path must be home-relative: {shown}"
        );
        let config = read_client_config(client.id, &at).expect("read missing config");
        assert_eq!(config.content, None, "{id:?} has no file yet");
        assert_eq!(config.display_path, shown);
    }

    assert!(McpClientId::from_id("../../.ssh/config").is_none());
    assert!(McpClientId::from_id("not-a-client").is_none());
    let _ = std::fs::remove_dir_all(&home);
}
