//! Identifies a file across a rename, so a document can follow its file.
//!
//! A filesystem watcher reports a rename for the path it watches but not the new name, and the
//! watched folder can hold several files. The device and inode on Unix, or the volume and file
//! index on Windows, name the same file after a rename within a folder, so the webview can ask
//! each entry whether it is the file the document follows.

use std::fs;
use std::io;
use std::path::Path;

/// The identity of the file at `path`, or `null` when no file is there.
#[tauri::command]
pub fn document_file_identity(path: String) -> Result<Option<String>, String> {
    identity(Path::new(&path)).map_err(|error| error.to_string())
}

/// Where the file that had `identity` at `path` sits now, when it was renamed within its folder.
/// Reports `null` for a deletion or a move out of the folder.
#[tauri::command]
pub fn document_moved_path(path: String, identity: String) -> Result<Option<String>, String> {
    moved_path(Path::new(&path), &identity).map_err(|error| error.to_string())
}

fn moved_path(path: &Path, identity: &str) -> io::Result<Option<String>> {
    let Some(parent) = path.parent() else {
        return Ok(None);
    };
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let candidate = entry.path();
        if candidate == path {
            continue;
        }
        if identity_value(&candidate)?.as_deref() == Some(identity) {
            return Ok(Some(candidate.to_string_lossy().into_owned()));
        }
    }
    Ok(None)
}

fn identity(path: &Path) -> io::Result<Option<String>> {
    identity_value(path)
}

fn identity_value(path: &Path) -> io::Result<Option<String>> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() {
        return Ok(None);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(Some(format!("{}:{}", metadata.dev(), metadata.ino())))
    }
    // `std`'s volume serial number and file index are unstable (`windows_by_handle`), so Windows
    // asks the system through `file-id`, which `notify` already uses for the same purpose.
    #[cfg(windows)]
    {
        let id = match file_id::get_file_id(path) {
            Ok(id) => id,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        Ok(Some(match id {
            file_id::FileId::HighRes {
                volume_serial_number,
                file_id,
            } => format!("{volume_serial_number}:{file_id}"),
            file_id::FileId::LowRes {
                volume_serial_number,
                file_index,
            } => format!("{volume_serial_number}:{file_index}"),
            file_id::FileId::Inode {
                device_id,
                inode_number,
            } => format!("{device_id}:{inode_number}"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("pairdraw-identity-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_renamed_file_keeps_its_identity() {
        let scratch = Scratch::new();
        let before = scratch.0.join("design.fig");
        let after = scratch.0.join("renamed.fig");
        fs::write(&before, b"DOCUMENT").unwrap();

        let original = identity(&before).unwrap();
        fs::rename(&before, &after).unwrap();

        assert!(original.is_some());
        assert_eq!(identity(&after).unwrap(), original);
    }

    #[test]
    fn another_file_and_a_missing_file_have_no_matching_identity() {
        let scratch = Scratch::new();
        let first = scratch.0.join("first.fig");
        let second = scratch.0.join("second.fig");
        fs::write(&first, b"FIRST").unwrap();
        fs::write(&second, b"SECOND").unwrap();

        assert_ne!(identity(&first).unwrap(), identity(&second).unwrap());
        fs::remove_file(&second).unwrap();
        assert_eq!(identity(&second).unwrap(), None);
    }

    #[test]
    fn a_folder_has_no_identity() {
        let scratch = Scratch::new();
        assert_eq!(identity(&scratch.0).unwrap(), None);
    }
}
