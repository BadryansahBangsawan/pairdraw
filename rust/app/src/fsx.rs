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

/// `readFile(path)`; for a folder, Bun's EISDIR text names no path.
pub fn read(path: &str) -> Result<Vec<u8>, FsError> {
    if Path::new(path).is_dir() {
        return Err(FsError::Known(
            "EISDIR: illegal operation on a directory, read".to_owned(),
        ));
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

/// `realpath(path)` as an absolute path string, on Windows without the `\\?\` before it as in Node.
pub fn realpath(path: &str) -> Option<String> {
    dunce::canonicalize(path)
        .ok()
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
}

/// `writeFile(path, bytes)`.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), FsError> {
    std::fs::write(path, bytes).map_err(|error| known(&error, "open", &path.to_string_lossy()))
}

/// `MAX_LINK_HOPS`: how many links one path may cross.
const MAX_LINK_HOPS: usize = 40;

/// `resolveTarget`: the file a followed link points at in the end. A dangling link is followed by
/// its own text, so writing it creates its target.
fn resolve_target(path: &Path) -> Result<PathBuf, FsError> {
    let mut current = path.to_path_buf();
    for _ in 0..MAX_LINK_HOPS {
        match std::fs::canonicalize(&current) {
            Ok(real) => return Ok(real),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(known(&error, "realpath", &current.to_string_lossy())),
        }
        let Ok(link) = std::fs::read_link(&current) else {
            return Ok(current);
        };
        current = current.parent().unwrap_or(Path::new("")).join(link);
    }
    Err(FsError::Known(format!(
        "Too many symbolic links at {}",
        path.to_string_lossy()
    )))
}

/// `fileMode`: the mode of the regular file at `path`; a link or a missing file has none.
fn file_mode(path: &Path) -> Option<std::fs::Permissions> {
    std::fs::symlink_metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map(|metadata| metadata.permissions())
}

/// The new file beside `path` that replaces it. A failed write names it, as Node does
/// (`out/.c.fig.<hex>.tmp`); the recording reads the hex as `[..]`.
fn open_temporary(path: &Path) -> Result<(std::fs::File, PathBuf), (io::Error, PathBuf)> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let parent = path.parent().unwrap_or(Path::new(""));
    let random = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let temporary = parent.join(format!(".{name}.{random:016x}.tmp"));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary);
    match file {
        Ok(file) => Ok((file, temporary)),
        Err(error) => Err((error, temporary)),
    }
}

/// Whether `writeFileAtomic` writes the file in place: it is there, and its folder takes no new one.
fn writes_in_place(existing: Option<&std::fs::Permissions>, error: &io::Error) -> bool {
    existing.is_some() && matches!(error.raw_os_error(), Some(1 | 13))
}

/// Fails where [`write_file_atomic`] would: the target's folder must exist before a document is
/// encoded, so an unwritable target reports the file error rather than a later writer error.
pub fn ensure_write_target(path: &Path) -> Result<(), FsError> {
    let target = resolve_target(path)?;
    match open_temporary(&target) {
        Ok((file, temporary)) => {
            drop(file);
            let _ = std::fs::remove_file(&temporary);
            Ok(())
        }
        Err((error, _)) if writes_in_place(file_mode(&target).as_ref(), &error) => Ok(()),
        Err((error, temporary)) => Err(known(&error, "open", &temporary.to_string_lossy())),
    }
}

/// `writeFileAtomic(path, data, { symlink: 'follow' })`: a link stays and its target is written.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), FsError> {
    replace_file_atomic(&resolve_target(path)?, bytes)
}

/// `writeFileAtomic(path, data)`: the bytes go to a new file beside `path`, which then takes its
/// place and its mode; a link at `path` is replaced. A file in a folder that takes no new files is
/// written in place.
pub fn replace_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), FsError> {
    use std::io::Write;
    let existing = file_mode(path);
    let (mut file, temporary) = match open_temporary(path) {
        Ok(opened) => opened,
        Err((error, _)) if writes_in_place(existing.as_ref(), &error) => return write(path, bytes),
        Err((error, temporary)) => {
            return Err(known(&error, "open", &temporary.to_string_lossy()));
        }
    };
    let written = file
        .write_all(bytes)
        .and_then(|()| match existing {
            Some(mode) => std::fs::set_permissions(&temporary, mode),
            None => Ok(()),
        })
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(known(&error, "write", &temporary.to_string_lossy()));
    }
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        known(&error, "rename", &path.to_string_lossy())
    })
}
