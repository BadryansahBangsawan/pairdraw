//! Native acceptance: `tests/e2e/native/mcp/server.spec.ts` — the Settings › MCP server lifecycle:
//! a running server writes its discovery file (port and auth token), and a server that cannot
//! start reports Error with its failure detail instead of hanging.

use std::net::TcpListener;
use std::path::PathBuf;

use pairdraw_desktop::mcp::McpRuntimeStatus;
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{SettingsUi, headless_shell, headless_window, open_headless_session};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local addr").port();
    drop(listener);
    port
}

#[test]
fn mcp_server_starts_with_discovery_and_reports_error_when_it_cannot() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("pairdraw-native-mcp-server-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    let window = headless_window().expect("window");
    let port = free_port();
    {
        let mut s = shell.borrow_mut();
        s.services_ui.mcp.port_override = Some(port);
        s.services_ui.mcp.socket_override = Some(dir.join("mcp.sock"));
        s.services_ui.mcp.discovery_override = Some(dir.join("mcp.json"));
        s.services_ui.mcp.with_tcp = true;
    }

    let started = shell.borrow_mut().start_local_mcp_server();
    assert!(started.is_ok(), "MCP server should start: {started:?}");
    assert_eq!(
        shell.borrow().services_ui.mcp.status,
        McpRuntimeStatus::Running
    );
    let discovery_path = dir.join("mcp.json");
    assert!(
        discovery_path.exists(),
        "the running server must write its discovery file"
    );
    let discovery: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&discovery_path).expect("read discovery"))
            .expect("discovery json");
    assert_eq!(discovery["httpPort"], port);
    assert!(
        discovery["authToken"]
            .as_str()
            .is_some_and(|token| !token.is_empty()),
        "discovery must carry the auth token"
    );
    shell.borrow_mut().stop_local_mcp_server();
    assert_eq!(
        shell.borrow().services_ui.mcp.status,
        McpRuntimeStatus::Stopped
    );

    // A port another socket already holds makes the server fail with an Error state, not hang.
    let occupied = TcpListener::bind("127.0.0.1:0").expect("bind occupied port");
    let busy_port = occupied.local_addr().expect("addr").port();
    shell.borrow_mut().services_ui.mcp.port_override = Some(busy_port);
    shell
        .borrow_mut()
        .open_settings_at(SettingsPage::Assistants);
    let failed = shell.borrow_mut().start_local_mcp_server();
    assert!(failed.is_err(), "a busy port must fail to start the server");
    assert_eq!(
        shell.borrow().services_ui.mcp.status,
        McpRuntimeStatus::Error
    );
    let shown = window.global::<SettingsUi>().get_groups();
    let card = shown.row_data(0).expect("the page has parts");
    assert_eq!(card.title, "AI assistants cannot connect");
    assert_eq!(
        card.hint,
        format!("Another app already uses port {busy_port}. Quit it, then try again.")
    );
    drop(occupied);
    let _ = std::fs::remove_dir_all(&dir);
}
