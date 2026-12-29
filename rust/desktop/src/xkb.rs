//! The keyboard library of X11 on a system that has none. An update of the web-based app installs the package with
//! `dpkg -i` or `rpm -U`, which fetch nothing, and its dependencies do not bring `libxkbcommon-x11`. The package
//! therefore carries it, in `../lib/<program>/fallback` beside the program, with the `libxkbcommon` it was built
//! against: the two share the layout of a keymap, so they are used together or not at all.

#[cfg(target_os = "linux")]
use std::ffi::{OsStr, OsString};
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
const LIBRARY: &std::ffi::CStr = c"libxkbcommon-x11.so.0";
/// Says that this process was started again, and holds the `LD_LIBRARY_PATH` it had before.
#[cfg(target_os = "linux")]
const MARK: &str = "PAIRDRAW_XKB_FALLBACK";
#[cfg(target_os = "linux")]
const PATHS: &str = "LD_LIBRARY_PATH";

/// Starts the program again with the package's libraries when the system has no `libxkbcommon-x11`. Call it first in
/// `main`, while there is one thread: the loader reads its folders only when a process starts.
pub fn ensure() {
    #[cfg(target_os = "linux")]
    {
        if let Some(before) = std::env::var_os(MARK) {
            // What the programs this one starts get is what it was given itself.
            // SAFETY: there is one thread yet.
            unsafe {
                if before.is_empty() {
                    std::env::remove_var(PATHS);
                } else {
                    std::env::set_var(PATHS, before);
                }
                std::env::remove_var(MARK);
            }
            return;
        }
        let Ok(program) = std::env::current_exe() else {
            return;
        };
        let Some(folder) = folder(&program).filter(|folder| folder.is_dir()) else {
            return;
        };
        if system_has_it() {
            return;
        }
        let before = std::env::var_os(PATHS).unwrap_or_default();
        use std::os::unix::process::CommandExt as _;
        let error = std::process::Command::new(&program)
            .args(std::env::args_os().skip(1))
            .env(PATHS, paths(&folder, &before))
            .env(MARK, &before)
            .exec();
        eprintln!("Could not start again with the keyboard library of the package: {error}");
    }
}

#[cfg(target_os = "linux")]
fn folder(program: &Path) -> Option<PathBuf> {
    let above = program.parent()?.parent()?;
    Some(
        above
            .join("lib")
            .join(program.file_name()?)
            .join("fallback"),
    )
}

#[cfg(target_os = "linux")]
fn paths(folder: &Path, before: &OsStr) -> OsString {
    let mut paths = folder.as_os_str().to_owned();
    if !before.is_empty() {
        paths.push(":");
        paths.push(before);
    }
    paths
}

#[cfg(target_os = "linux")]
fn system_has_it() -> bool {
    // SAFETY: the name ends with a zero, and the handle is closed as it was opened.
    unsafe {
        let library = libc::dlopen(LIBRARY.as_ptr(), libc::RTLD_LAZY);
        if library.is_null() {
            return false;
        }
        libc::dlclose(library);
        true
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::{folder, paths};

    #[test]
    fn the_libraries_lie_beside_the_installed_program() {
        let found = folder(Path::new("/usr/bin/Pairdraw"));
        assert_eq!(
            found.as_deref(),
            Some(Path::new("/usr/lib/Pairdraw/fallback"))
        );
        assert_eq!(folder(Path::new("/")), None);
    }

    #[test]
    fn they_come_before_what_the_person_set() {
        let folder = Path::new("/usr/lib/Pairdraw/fallback");
        assert_eq!(paths(folder, OsStr::new("")), "/usr/lib/Pairdraw/fallback");
        assert_eq!(
            paths(folder, OsStr::new("/opt/x")),
            "/usr/lib/Pairdraw/fallback:/opt/x"
        );
    }
}
