//! File system calls that fail with the messages Node and Bun print (`ENOENT: no such file or
//! directory, open 'x'`), so a missing file reads the same as in the original.

use std::io;
use std::path::{Path, PathBuf};

/// The libuv code and text of an OS error, for the errors the CLI reports.
fn code(error: &io::Error) -> Option<(&'static str, &'static str)> {
    Some(match error.raw_os_error()? {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        13 => ("EACCES", "permission denied"),
        17 => ("EEXIST", "file already exists"),
        20 => ("ENOTDIR", "not a directory"),
        30 => ("EROFS", "read-only file system"),
        _ => return None,
    })
}

/// `<CODE>: <text>, <syscall> '<path>'`, or `None` for an error whose text is not known.
pub fn message(error: &io::Error, syscall: &str, path: &str) -> Option<String> {
    let (code, text) = code(error)?;
    // Bun leaves the quoted path out when it is empty.
    if path.is_empty() {
        return Some(format!("{code}: {text}, {syscall}"));
    }
    Some(format!("{code}: {text}, {syscall} '{path}'"))
}

/// `process.stdin.isTTY`: the shell runs its terminal mode instead of reading a script.
pub fn stdin_is_terminal() -> bool {
    use std::io::IsTerminal as _;
    io::stdin().is_terminal()
}

pub enum FsError {
    /// The message the original prints.
    Known(String),
    /// An error whose message the port does not reproduce yet.
    Unknown(String),
}

fn known(error: &io::Error, syscall: &str, path: &str) -> FsError {
    match message(error, syscall, path) {
        Some(message) => FsError::Known(message),
        None => FsError::Unknown(format!("{syscall} {path}: {error}")),
    }
}

/// `readFile(path)`; a folder is not reproduced (Bun's EISDIR text names no path).
pub fn read(path: &str) -> Result<Vec<u8>, FsError> {
    if Path::new(path).is_dir() {
        return Err(FsError::Unknown(format!("{path} is a directory")));
    }
    std::fs::read(path).map_err(|error| known(&error, "open", path))
}

/// `mkdir(dir, { recursive: true })`: the error names the first folder that could not be made.
pub fn mkdir_recursive(dir: &Path) -> Result<(), FsError> {
    match std::fs::create_dir(dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
                mkdir_recursive(parent)?;
            }
            match std::fs::create_dir(dir) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
                Err(e) => Err(known(&e, "mkdir", &dir.to_string_lossy())),
            }
        }
        Err(error) => Err(known(&error, "mkdir", &dir.to_string_lossy())),
    }
}

/// All of standard input, as `readTextSource('-')` reads it.
pub fn read_stdin() -> Result<Vec<u8>, FsError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::io::stdin()
        .read_to_end(&mut bytes)
        .map_err(|error| FsError::Unknown(format!("stdin: {error}")))?;
    Ok(bytes)
}

/// `realpath(path)` as an absolute path string.
pub fn realpath(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
}

/// `writeFile(path, bytes)`.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), FsError> {
    std::fs::write(path, bytes).map_err(|error| known(&error, "open", &path.to_string_lossy()))
}

/// `writeFileAtomic(path, data, { symlink: 'follow' })` for a regular file: the bytes go to a
/// temporary file beside the target, which then replaces it. A failed write names the temporary,
/// as Node does (`out/.c.fig.<hex>.tmp`); the recording reads the hex as `[..]`.
/// Opens a sibling temporary file `write_file_atomic` writes through before renaming it.
pub fn open_temporary(path: &Path) -> Result<(std::fs::File, std::path::PathBuf), FsError> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let parent = path.parent().unwrap_or(Path::new(""));
    let random = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let temporary = parent.join(format!(".{name}.{random:016x}.tmp"));
    let temporary_text = temporary.to_string_lossy().into_owned();
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)
        .map_err(|error| known(&error, "open", &temporary_text))?;
    Ok((file, temporary))
}

/// Fails where `writeFileAtomic` would: the target's folder must exist before a document is
/// encoded, so an unwritable target reports the file error rather than a later writer error.
pub fn ensure_write_target(path: &Path) -> Result<(), FsError> {
    let (file, temporary) = open_temporary(path)?;
    drop(file);
    let _ = std::fs::remove_file(&temporary);
    Ok(())
}

pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), FsError> {
    use std::io::Write;
    let (mut file, temporary) = open_temporary(path)?;
    let temporary_text = temporary.to_string_lossy().into_owned();
    if let Err(error) = file.write_all(bytes) {
        let _ = std::fs::remove_file(&temporary);
        return Err(known(&error, "write", &temporary_text));
    }
    drop(file);
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        known(&error, "rename", &path.to_string_lossy())
    })
}
