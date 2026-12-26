use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use pairdraw_mcp_manifest::policy::ToolScope;
use serde::{Deserialize, Serialize};

use crate::paths::{get_discovery_path, get_socket_path, platform_has_unix_sockets};

/// Metadata written to `mcp.json` matching `packages/mcp/src/transport/discovery.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryInfo {
    pub pid: u32,
    pub socket_path: Option<String>,
    pub http_port: u16,
    pub auth_required: bool,
    pub auth_token: Option<String>,
    pub version: String,
    pub started_at: String,
    #[serde(default)]
    pub disabled_tools: Vec<String>,
    #[serde(default)]
    pub scope: ToolScope,
}

/// Parse discovery file contents, returning `None` if invalid.
pub fn parse_discovery_info(raw: &str) -> Option<DiscoveryInfo> {
    let info: DiscoveryInfo = serde_json::from_str(raw).ok()?;
    if info.pid == 0 {
        return None;
    }
    if let Some(ref s) = info.socket_path
        && s.is_empty()
    {
        return None;
    }
    Some(info)
}

/// Write a file atomically (temp file in same dir, `0o600` on Unix, then rename).
pub fn write_file_atomic(path: &Path, bytes: &[u8], mode_0600: bool) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp_name = format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("mcp"),
        uuid::Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if mode_0600 {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = mode_0600;

    let write_res = (|| -> io::Result<()> {
        let mut f = opts.open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    #[cfg(unix)]
    if mode_0600 {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Write `mcp.json` atomically with `0o600` permissions at an explicit path.
pub fn write_discovery_file_to(path: &Path, info: &DiscoveryInfo) -> io::Result<()> {
    let json = serde_json::to_string_pretty(info)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_file_atomic(path, json.as_bytes(), true)
}

/// Write `mcp.json` atomically with `0o600` permissions.
pub fn write_discovery_file(info: &DiscoveryInfo) -> io::Result<()> {
    let path = get_discovery_path()?;
    write_discovery_file_to(&path, info)
}

/// Check if a process with `pid` is still running (`kill(pid, 0)` on Unix).
pub fn is_process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(raw) = i32::try_from(pid) else {
            return false;
        };
        let Some(p) = rustix::process::Pid::from_raw(raw) else {
            return false;
        };
        match rustix::process::test_kill_process(p) {
            Ok(()) => true,
            Err(rustix::io::Errno::SRCH) => false,
            Err(_) => true,
        }
    }
    #[cfg(not(unix))]
    {
        pid > 0
    }
}

/// Read `mcp.json`, returning `None` if missing, invalid, or stale (dead PID).
pub fn read_discovery_file() -> Option<DiscoveryInfo> {
    let path = get_discovery_path().ok()?;
    let raw = fs::read_to_string(&path).ok()?;
    let info = parse_discovery_info(&raw)?;
    if !is_process_alive(info.pid) {
        return None;
    }
    Some(info)
}

/// Remove the discovery file if it exists.
pub fn remove_discovery_file() -> io::Result<()> {
    let path = get_discovery_path()?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Remove the discovery file at `path` only if all 4 identifying fields match this instance.
pub fn cleanup_discovery_at(
    path: &Path,
    own_auth_token: Option<&str>,
    own_socket_path: Option<&str>,
    own_http_port: u16,
    own_started_at: &str,
) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let Some(info) = parse_discovery_info(&raw) else {
        return;
    };
    if info.auth_token.as_deref() != own_auth_token {
        return;
    }
    if info.socket_path.as_deref() != own_socket_path {
        return;
    }
    if info.http_port != own_http_port {
        return;
    }
    if info.started_at != own_started_at {
        return;
    }
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => {}
    }
}

/// Remove the discovery file only if all 4 identifying fields match this instance.
pub fn cleanup_discovery(
    own_auth_token: Option<&str>,
    own_socket_path: Option<&str>,
    own_http_port: u16,
    own_started_at: &str,
) {
    let Ok(path) = get_discovery_path() else {
        return;
    };
    cleanup_discovery_at(
        &path,
        own_auth_token,
        own_socket_path,
        own_http_port,
        own_started_at,
    );
}

/// Direct Unix-socket connection probe: returns `true` if a live listener is accepting
/// or the probe timed out; returns `false` only on `ConnectionRefused` / `NotFound`.
pub async fn probe_socket_live(socket_path: &Path) -> bool {
    #[cfg(unix)]
    {
        match tokio::time::timeout(
            std::time::Duration::from_millis(500),
            tokio::net::UnixStream::connect(socket_path),
        )
        .await
        {
            Ok(Ok(_stream)) => true,
            Ok(Err(e)) => !matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            ),
            // Conservative on timeout: treat as alive so we never unlink a live server's socket.
            Err(_) => true,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = socket_path;
        false
    }
}

/// Remove a stale Unix domain socket if it exists and no server is listening on it.
/// Refuses to remove non-socket paths.
pub async fn remove_stale_socket(socket_path_override: Option<&Path>) -> io::Result<()> {
    if !platform_has_unix_sockets() {
        return Ok(());
    }
    let owned_default;
    let socket_path = match socket_path_override {
        Some(p) => p,
        None => {
            owned_default = get_socket_path()?;
            &owned_default
        }
    };

    #[cfg_attr(not(unix), expect(unused_variables))]
    let meta = match fs::symlink_metadata(socket_path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if !meta.file_type().is_socket() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Refusing to remove non-socket path: {}",
                    socket_path.display()
                ),
            ));
        }
    }

    if probe_socket_live(socket_path).await {
        return Ok(());
    }

    match fs::remove_file(socket_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_roundtrip_and_pid_check() {
        let info = DiscoveryInfo {
            pid: std::process::id(),
            socket_path: Some("/tmp/test.sock".to_owned()),
            http_port: 7600,
            auth_required: true,
            auth_token: Some("0123456789abcdef0123456789abcdef".to_owned()),
            version: "0.22.5".to_owned(),
            started_at: "2026-12-11T00:00:00.000Z".to_owned(),
            disabled_tools: vec![],
            scope: ToolScope::Document,
        };
        let raw = serde_json::to_string(&info).expect("serialize");
        let parsed = parse_discovery_info(&raw).expect("parse");
        assert_eq!(parsed, info);
        assert!(is_process_alive(std::process::id()));
    }
}
