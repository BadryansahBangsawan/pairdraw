//! Where the earlier apps keep their data.

use std::path::PathBuf;

use desktop_services::{INSTALLED_IDENTIFIER, WriteRoots};
use webview_storage::Engine;

use crate::web::Profile;

/// The data id the beta is built with (`docs/specs/native-remaining.md`, part 5).
pub const BETA_IDENTIFIER: &str = "engineer.badry.pairdraw.native";

pub fn beta_folder(roots: &WriteRoots) -> PathBuf {
    roots.data.join(BETA_IDENTIFIER)
}

/// The webview's data of the installed 0.22.5. It served its page as `tauri://localhost`, which
/// WebView2 only allows as `http://tauri.localhost` (`useHttpsScheme` was left unset).
pub fn web_profile(roots: &WriteRoots) -> Profile {
    if cfg!(target_os = "macos") {
        Profile::webkit(roots.home.join("Library/WebKit").join(INSTALLED_IDENTIFIER))
    } else if cfg!(windows) {
        let folder = roots.local_data.join(INSTALLED_IDENTIFIER);
        Profile::chromium(folder.join("EBWebView").join("Default"))
    } else {
        Profile::webkit(roots.local_data.join(INSTALLED_IDENTIFIER))
    }
}

impl Profile {
    pub fn webkit(root: PathBuf) -> Self {
        Self {
            engine: Engine::WebKit,
            root,
            origin: "tauri://localhost".to_owned(),
        }
    }

    pub fn chromium(root: PathBuf) -> Self {
        Self {
            engine: Engine::Chromium,
            root,
            origin: "http://tauri.localhost".to_owned(),
        }
    }

    /// A profile at `root` as this system's webview writes it.
    pub fn at(root: PathBuf) -> Self {
        if cfg!(windows) {
            Self::chromium(root)
        } else {
            Self::webkit(root)
        }
    }
}
