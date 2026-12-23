use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// `PAIRDRAW_DATA_ID` while compiling names a test bundle's own folder, as it does its app data
/// (`desktop_services::BUNDLE_IDENTIFIER`, which also checks the id).
const DATA_ID: Option<&str> = option_env!("PAIRDRAW_DATA_ID");
const DIR_NAME_UNIX: &str = dir_name(DATA_ID, "pairdraw");
const DIR_NAME_MACOS: &str = dir_name(DATA_ID, "Pairdraw");

const fn dir_name(data_id: Option<&'static str>, usual: &'static str) -> &'static str {
    match data_id {
        Some(id) if !id.is_empty() => id,
        _ => usual,
    }
}
const SOCKET_FILENAME: &str = "mcp.sock";
const DISCOVERY_FILENAME: &str = "mcp.json";

/// Unix domain sockets are available on macOS/Linux/POSIX, not native Windows.
pub const fn platform_has_unix_sockets() -> bool {
    cfg!(unix)
}

fn home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(p) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(p);
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn create_private_dir(dir: &Path, chmod_existing: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if chmod_existing {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
    }
    #[cfg(not(unix))]
    let _ = chmod_existing;
    Ok(())
}

/// Platform-specific default directory for MCP runtime files (`0700` on Unix).
pub fn get_platform_dir() -> io::Result<PathBuf> {
    let dir = if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join(DIR_NAME_MACOS)
    } else if cfg!(windows) {
        match std::env::var("LOCALAPPDATA") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v.trim()).join(DIR_NAME_MACOS),
            _ => home_dir()
                .join("AppData")
                .join("Local")
                .join(DIR_NAME_MACOS),
        }
    } else {
        match std::env::var("XDG_RUNTIME_DIR") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v.trim()).join(DIR_NAME_UNIX),
            _ => home_dir().join(format!(".{DIR_NAME_UNIX}")),
        }
    };
    create_private_dir(&dir, true)?;
    Ok(dir)
}

/// Directory containing the MCP Unix domain socket.
pub fn get_socket_dir() -> io::Result<PathBuf> {
    if let Ok(override_val) = std::env::var("PAIRDRAW_MCP_SOCKET") {
        let trimmed = override_val.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            let dir = path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            // Do NOT chmod existing user-controlled dirs (e.g. /tmp).
            create_private_dir(&dir, false)?;
            return Ok(dir);
        }
    }
    get_platform_dir()
}

/// Full path to the MCP Unix domain socket (`PAIRDRAW_MCP_SOCKET` or `<platformDir>/mcp.sock`).
pub fn get_socket_path() -> io::Result<PathBuf> {
    if let Ok(override_val) = std::env::var("PAIRDRAW_MCP_SOCKET") {
        let trimmed = override_val.trim();
        if !trimmed.is_empty() {
            let _ = get_socket_dir()?;
            return Ok(PathBuf::from(trimmed));
        }
    }
    Ok(get_socket_dir()?.join(SOCKET_FILENAME))
}

/// Full path to the MCP discovery JSON file (`PAIRDRAW_MCP_DISCOVERY_PATH` or `<platformDir>/mcp.json`).
pub fn get_discovery_path() -> io::Result<PathBuf> {
    if let Ok(override_val) = std::env::var("PAIRDRAW_MCP_DISCOVERY_PATH") {
        let trimmed = override_val.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                create_private_dir(parent, false)?;
            }
            return Ok(path);
        }
    }
    Ok(get_platform_dir()?.join(DISCOVERY_FILENAME))
}

/// Resolve `PAIRDRAW_MCP_ROOT` matching `packages/mcp/src/root.ts`.
pub fn resolve_mcp_root(value: Option<&str>) -> String {
    if let Some(v) = value {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if cfg!(windows) {
        home_dir().to_string_lossy().into_owned()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_data_id_names_the_folder_and_nothing_else_does() {
        assert_eq!(dir_name(None, "Pairdraw"), "Pairdraw");
        assert_eq!(dir_name(Some(""), "pairdraw"), "pairdraw");
        assert_eq!(dir_name(Some("a.test"), "Pairdraw"), "a.test");
        let id = option_env!("PAIRDRAW_DATA_ID").filter(|id| !id.is_empty());
        assert_eq!(DIR_NAME_MACOS, id.unwrap_or("Pairdraw"));
        assert_eq!(DIR_NAME_UNIX, id.unwrap_or("pairdraw"));
    }
}
