//! Paths a document write must not land in, ported from `desktop/src/files/scope.rs`.
//!
//! The fs plugin's scope denies directories where a written file would run, and `fs:deny-default`
//! denies the webview's data. This crate does not ask that scope, so the same places are refused
//! here. The webview entries are the paths in tauri-plugin-fs `deny-webview-data`; they are
//! refused on every platform, which is stricter than the plugin and keeps the check testable
//! where those platforms are not the host.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

/// The bundle id `desktop/tauri.conf.json` names, and the installed app's data folder.
pub const INSTALLED_IDENTIFIER: &str = "engineer.badry.pairdraw";

/// The id the app's data goes by. `$APPLOCALDATA` is the local data directory plus this id
/// (`tauri::path::PathResolver::app_local_data_dir`). It is the installed app's, unless
/// `PAIRDRAW_DATA_ID` was set while compiling, which gives a test bundle data of its own.
pub const BUNDLE_IDENTIFIER: &str = bundle_identifier(option_env!("PAIRDRAW_DATA_ID"));

const DATA_MARK_LENGTH: usize = DATA_MARK_START.len() + BUNDLE_IDENTIFIER.len() + 1;
const DATA_MARK_START: &str = "pairdraw-data-id=";

/// `pairdraw-data-id=<id>;`, for the scripts that pack a program: they read from the finished file
/// whose data it opens. The id alone does not tell, because the released app names the beta's too.
/// The app's `main` keeps it in the program.
pub static DATA_MARK: [u8; DATA_MARK_LENGTH] = {
    let (start, id) = (DATA_MARK_START.as_bytes(), BUNDLE_IDENTIFIER.as_bytes());
    let mut out = [b';'; DATA_MARK_LENGTH];
    let mut at = 0;
    while at < DATA_MARK_LENGTH - 1 {
        out[at] = if at < start.len() {
            start[at]
        } else {
            id[at - start.len()]
        };
        at += 1;
    }
    out
};

/// `data_id`, or the installed app's id when there is none. An id that is not one plain folder
/// name stops the build.
const fn bundle_identifier(data_id: Option<&'static str>) -> &'static str {
    let Some(id) = data_id else {
        return INSTALLED_IDENTIFIER;
    };
    let bytes = id.as_bytes();
    if bytes.is_empty() {
        return INSTALLED_IDENTIFIER;
    }
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        assert!(
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') || byte == b'.' && at > 0,
            "PAIRDRAW_DATA_ID takes letters, digits, '.', '-' and '_', and no leading '.'"
        );
        at += 1;
    }
    id
}

/// Names inside `$APPLOCALDATA` that `fs:deny-default` refuses. Directory entries cover the
/// directory and everything inside it; `cookies` and `hsts-storage.sqlite` are files there.
const WEBVIEW_DATA: &[&str] = &[
    "CacheStorage",
    "cookies",
    "hsts-storage.sqlite",
    "serviceworkers",
    "WebKitCache",
    "databases",
    "localstorage",
    "mediakeys",
    "storage",
    "EBWebView",
];

/// The folders a write scope is judged against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteRoots {
    pub home: PathBuf,
    pub data: PathBuf,
    pub local_data: PathBuf,
    pub document: PathBuf,
    pub runtime: Option<PathBuf>,
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

fn data_dir_for(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        env_path("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"))
    } else {
        env_path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
    }
}

fn local_data_dir_for(home: &Path, data: &Path) -> PathBuf {
    if cfg!(windows) {
        env_path("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local"))
    } else {
        data.to_path_buf()
    }
}

impl WriteRoots {
    /// The roots for a home folder, using the platform's data layout.
    pub fn for_home(home: &Path) -> Self {
        let data = data_dir_for(home);
        let local_data = local_data_dir_for(home, &data);
        Self {
            home: home.to_path_buf(),
            data,
            local_data,
            document: home.join("Documents"),
            runtime: env_path("XDG_RUNTIME_DIR"),
        }
    }
}

/// The roots of the signed-in user.
pub fn system_roots() -> io::Result<WriteRoots> {
    let home = env_path("HOME")
        .or_else(|| env_path("USERPROFILE"))
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "The home directory is not set."))?;
    Ok(WriteRoots::for_home(&home))
}

/// The app's own data folder: `$APPDATA/engineer.badry.pairdraw` (`~/Library/Application Support/
/// engineer.badry.pairdraw` on macOS), where recovery, drafts and settings live (persistence.md
/// §2).
pub fn app_data_dir(roots: &WriteRoots) -> PathBuf {
    roots.data.join(BUNDLE_IDENTIFIER)
}

fn has_hidden_component(path: &Path) -> bool {
    path.components().any(|component| match component {
        Component::Normal(part) => part.as_encoded_bytes().first() == Some(&b'.'),
        _ => false,
    })
}

/// Whether a normalized path has a hidden name in it. On Linux the app's own data lies under `~/.local/share`, which
/// the web app's shell allows by name: there only what follows the app's folder counts. Nothing else under `.local`
/// is let in, as launchers and services live there.
fn is_hidden(path: &Path, roots: &WriteRoots, own: &str) -> bool {
    if cfg!(target_os = "linux")
        && let Ok(inside) = path.strip_prefix(normalized(&roots.data.join(own)))
    {
        return has_hidden_component(inside);
    }
    has_hidden_component(path)
}

fn is_within(root: &Path, path: &Path) -> bool {
    path == root || path.starts_with(root)
}

fn denied_directories(roots: &WriteRoots) -> Vec<PathBuf> {
    vec![
        roots.home.join("Library/LaunchAgents"),
        roots.home.join("bin"),
        roots.home.join("n"),
        roots.home.join("scoop"),
        PathBuf::from("/usr/local"),
        PathBuf::from("/opt/homebrew"),
        roots
            .data
            .join("Microsoft/Windows/Start Menu/Programs/Startup"),
        roots.document.join("PowerShell"),
        roots.document.join("WindowsPowerShell"),
        roots.data.join("npm"),
        roots.data.join("nvm"),
        roots.data.join("fnm"),
        roots.local_data.join("Volta"),
        roots.local_data.join("Programs"),
        roots.local_data.join("Microsoft/WindowsApps"),
    ]
}

/// Of the installed app, and of this build when its data has an id of its own.
fn is_webview_data(path: &Path, roots: &WriteRoots, own: &str) -> bool {
    [INSTALLED_IDENTIFIER, own].iter().any(|id| {
        let root = normalized(&roots.local_data.join(id));
        WEBVIEW_DATA
            .iter()
            .any(|entry| is_within(&root.join(entry), path))
    })
}

fn is_discovery_file(path: &Path, roots: &WriteRoots, own: &str) -> bool {
    let path = normalized(path);
    let mut denied = vec![
        roots
            .home
            .join("Library/Application Support/Pairdraw/mcp.json"),
        roots.local_data.join("Pairdraw/mcp.json"),
        roots.home.join(".pairdraw/mcp.json"),
    ];
    if let Some(runtime) = &roots.runtime {
        denied.push(runtime.join("pairdraw/mcp.json"));
    }
    // The MCP folder of a build with data of its own goes by its id.
    if own != INSTALLED_IDENTIFIER {
        denied.extend([
            roots
                .home
                .join("Library/Application Support")
                .join(own)
                .join("mcp.json"),
            roots.local_data.join(own).join("mcp.json"),
            roots.home.join(format!(".{own}")).join("mcp.json"),
        ]);
        if let Some(runtime) = &roots.runtime {
            denied.push(runtime.join(own).join("mcp.json"));
        }
    }
    denied.iter().any(|candidate| normalized(candidate) == path)
}

/// The path canonicalized from the nearest existing ancestor.
///
/// `/var` on macOS is a symlink to `/private/var`. A prefix check has to use one spelling, or a
/// link into a refused directory compares unequal and the write is allowed.
pub fn normalized(path: &Path) -> PathBuf {
    let mut pending = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(real) = fs::canonicalize(&current) {
            let mut full = real;
            for name in pending.iter().rev() {
                full.push(name);
            }
            return full;
        }
        let Some(name) = current.file_name().map(|part| part.to_os_string()) else {
            return path.to_path_buf();
        };
        pending.push(name);
        if !current.pop() {
            return path.to_path_buf();
        }
    }
}

/// Refuses a path the write scope denies (hidden names, startup folders, discovery files and
/// webview data).
pub fn ensure_allowed(path: &Path, roots: &WriteRoots) -> io::Result<()> {
    ensure_allowed_for(path, roots, BUNDLE_IDENTIFIER)
}

fn ensure_allowed_for(path: &Path, roots: &WriteRoots, own: &str) -> io::Result<()> {
    let path = normalized(path);
    let hidden = is_hidden(&path, roots, own);
    let discovery = is_discovery_file(&path, roots, own);
    let denied = denied_directories(roots)
        .iter()
        .any(|directory| is_within(&normalized(directory), &path));
    if hidden || discovery || denied || is_webview_data(&path, roots, own) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "Saving there is not allowed.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No folder of the machine: the checks only compare names.
    fn roots() -> WriteRoots {
        WriteRoots {
            home: "/nowhere/home".into(),
            data: "/nowhere/data".into(),
            local_data: "/nowhere/local".into(),
            document: "/nowhere/home/Documents".into(),
            runtime: Some("/nowhere/run".into()),
        }
    }

    #[test]
    fn without_a_data_id_the_names_are_the_installed_apps() {
        for unset in [None, Some("")] {
            assert_eq!(bundle_identifier(unset), "engineer.badry.pairdraw");
        }
        assert_eq!(
            app_data_dir(&roots()),
            roots()
                .data
                .join(bundle_identifier(option_env!("PAIRDRAW_DATA_ID")))
        );
    }

    #[test]
    fn a_data_id_names_the_data_and_keeps_the_installed_apps_files_refused() {
        let own = bundle_identifier(Some("engineer.badry.pairdraw.test"));
        assert_eq!(own, "engineer.badry.pairdraw.test");
        let roots = roots();
        let home = &roots.home;
        for refused in [
            roots.local_data.join("engineer.badry.pairdraw/cookies"),
            roots.local_data.join(own).join("cookies"),
            home.join("Library/Application Support/Pairdraw/mcp.json"),
            home.join("Library/Application Support")
                .join(own)
                .join("mcp.json"),
            roots.local_data.join(own).join("mcp.json"),
        ] {
            assert!(
                ensure_allowed_for(&refused, &roots, own).is_err(),
                "{refused:?}"
            );
        }
        let notes = roots.local_data.join("notes.fig");
        assert!(ensure_allowed_for(&notes, &roots, own).is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn of_the_hidden_data_folder_only_the_apps_own_is_open() {
        let own = bundle_identifier(None);
        let mut roots = roots();
        roots.data = roots.home.join(".local/share");
        roots.local_data = roots.data.clone();
        let data = roots.data.join(own);
        for allowed in [data.join("drafts/a.json"), data.join("recovery/b/copy.fig")] {
            assert!(
                ensure_allowed_for(&allowed, &roots, own).is_ok(),
                "{allowed:?}"
            );
        }
        for refused in [
            data.join(".hidden/a.json"),
            data.join("cookies"),
            roots.data.join("applications/pairdraw.desktop"),
            roots.data.join("systemd/user/a.service"),
            roots.data.join(format!("{own}.other/a.json")),
            roots.home.join(".config/autostart/a.desktop"),
            roots.home.join(".bashrc"),
        ] {
            assert!(
                ensure_allowed_for(&refused, &roots, own).is_err(),
                "{refused:?}"
            );
        }
    }
}
