//! The stdio program the app ships, kept at one path for the clients to start.
//!
//! The app's own folder is no place to name in a client's file: an AppImage is mounted somewhere
//! new at every start, a macOS app can be moved or run from a random read-only folder, and an
//! installer cannot replace a program a client holds open. So the app copies the program into its
//! data folder at every start and before the switch writes an entry.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The program in the package; absent when the app cannot tell where it is.
    source: Option<PathBuf>,
    folder: PathBuf,
}

/// The copy's name. Each build of the app has a data folder of its own.
const NAME: &str = "pairdraw-mcp";

impl Program {
    pub fn new(source: Option<PathBuf>, folder: PathBuf) -> Self {
        Self { source, folder }
    }

    /// Where clients start the program, whether or not it is there yet.
    pub fn path(&self) -> PathBuf {
        self.folder
            .join(format!("{NAME}{}", std::env::consts::EXE_SUFFIX))
    }

    /// Makes the copy, or renews it when the package's program differs. A package's program that
    /// is gone leaves the copy as it is; `Err` when there is no program at all.
    pub fn publish(&self) -> io::Result<PathBuf> {
        let target = self.path();
        let new = match &self.source {
            Some(source) => match fs::read(source) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            },
            None => None,
        };
        let Some(new) = new else {
            return if target.is_file() {
                Ok(target)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "this build of the app has no MCP program",
                ))
            };
        };
        if fs::read(&target).is_ok_and(|old| old == new) {
            return Ok(target);
        }
        fs::create_dir_all(&self.folder)?;
        remove_set_aside(&self.folder);
        replace(&target, &new)?;
        Ok(target)
    }
}

/// The names of copies Windows would not let go of while a client ran them.
const ASIDE: &str = ".old-";

fn remove_set_aside(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name
            .to_str()
            .is_some_and(|name| name.starts_with(NAME) && name.contains(ASIDE))
        {
            // One that still runs stays until a later start.
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Writes `bytes` beside `target` and renames them into its place. The bytes are written rather
/// than the file copied, so that no attribute of the download, such as a quarantine mark, goes
/// with them; a signature is part of the bytes.
fn replace(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = |suffix: &str| {
        let mut name = target.as_os_str().to_owned();
        name.push(format!("{suffix}{}", std::process::id()));
        PathBuf::from(name)
    };
    let temporary = name(".new-");
    let written = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o755);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))?;
        }
        drop(file);
        fs::rename(&temporary, target).or_else(|error| {
            // Windows replaces no program that runs, but renames it.
            if cfg!(windows) && target.exists() {
                fs::rename(target, name(ASIDE))?;
                fs::rename(&temporary, target)
            } else {
                Err(error)
            }
        })
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}
