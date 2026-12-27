//! How this copy of the app came onto the computer. That says which package of a release takes its
//! place and who puts it there: the kinds and their steps are those of `tauri-plugin-updater`
//! 2.14, which the web-based app uses.

use std::{
    io,
    path::{Path, PathBuf},
};

use crate::feed::{UpdateError, platform};

/// A copy that can be replaced. One that a person unpacked or built is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// `/Applications/Pairdraw.app`.
    #[cfg(target_os = "macos")]
    Bundle(PathBuf),
    /// The one file a person downloaded.
    #[cfg(target_os = "linux")]
    AppImage(PathBuf),
    /// A package of the system, with the program it installed.
    #[cfg(target_os = "linux")]
    Package(crate::linux::Manager, PathBuf),
    #[cfg(windows)]
    Installer(crate::windows::Installer),
}

/// What is left to do when the app ends.
#[derive(Debug, PartialEq, Eq)]
pub enum Rest {
    /// The new version is in place; it only has to be opened.
    Open(PathBuf),
    /// Windows does not replace a running program: the installer runs after the app.
    #[cfg(windows)]
    Run(crate::windows::Waiting),
}

#[cfg(not(target_os = "macos"))]
fn failed(what: &str, error: impl std::fmt::Display) -> UpdateError {
    UpdateError::Install(format!("{what}: {error}"))
}

impl Place {
    /// Where the running program is. This may ask the system's package manager, so not on a thread
    /// that draws.
    pub fn of_this_app() -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        #[cfg(target_os = "linux")]
        if let Some(file) = crate::linux::app_image_of(
            &program,
            std::env::var_os("APPIMAGE").map(PathBuf::from),
            std::env::var_os("APPDIR").map(PathBuf::from),
        ) {
            return Some(Self::AppImage(file));
        }
        Self::of(&program)
    }

    /// Where `program` was installed.
    pub fn of(program: &Path) -> Option<Self> {
        #[cfg(target_os = "macos")]
        return crate::app_of(program).map(Self::Bundle);
        #[cfg(target_os = "linux")]
        return crate::linux::Manager::of(program)
            .map(|manager| Self::Package(manager, program.to_owned()));
        #[cfg(windows)]
        return crate::windows::Installer::of(program).map(Self::Installer);
    }

    /// The feed's name for the package that replaces this copy. A package of another kind would
    /// put a second Pairdraw beside it.
    pub fn platform(&self) -> String {
        match self {
            #[cfg(target_os = "macos")]
            Self::Bundle(_) => platform(),
            #[cfg(target_os = "linux")]
            Self::AppImage(_) => format!("{}-appimage", platform()),
            #[cfg(target_os = "linux")]
            Self::Package(manager, _) => format!("{}-{}", platform(), manager.kind()),
            #[cfg(windows)]
            Self::Installer(installer) => format!("{}-{}", platform(), installer.kind()),
        }
    }

    /// Puts `package`, which [`crate::prove`] accepted, in the place of this copy, or gets it
    /// ready for the moment the app ends. On an error the old version stays.
    pub fn install(&self, package: &[u8]) -> Result<Rest, UpdateError> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Bundle(app) => {
                crate::install(package, app).map(|installed| Rest::Open(installed.app))
            }
            #[cfg(target_os = "linux")]
            Self::AppImage(file) => crate::linux::replace_app_image(package, file)
                .map(|()| Rest::Open(file.clone()))
                .map_err(|error| failed("the new version could not be put in place", error)),
            #[cfg(target_os = "linux")]
            Self::Package(manager, program) => manager
                .install(package)
                .map(|()| Rest::Open(program.clone())),
            #[cfg(windows)]
            Self::Installer(installer) => installer
                .keep(package)
                .map(Rest::Run)
                .map_err(|error| failed("the installer could not be stored", error)),
        }
    }
}

impl Rest {
    /// The app ends now. `again` opens it once this process is gone.
    pub fn finish(&self, again: bool) -> io::Result<()> {
        match self {
            Self::Open(app) if again => open(app),
            Self::Open(_) => Ok(()),
            #[cfg(windows)]
            Self::Run(waiting) => waiting.run(again),
        }
    }
}

#[cfg(target_os = "macos")]
fn open(app: &Path) -> io::Result<()> {
    crate::open_after(std::process::id(), app)
}

#[cfg(target_os = "linux")]
fn open(app: &Path) -> io::Result<()> {
    crate::linux::open_after(std::process::id(), app)
}

#[cfg(windows)]
fn open(app: &Path) -> io::Result<()> {
    std::process::Command::new(app).spawn().map(|_| ())
}
