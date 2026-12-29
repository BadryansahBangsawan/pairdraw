//! File identity rules, ported from `desktop/src/files/identity.rs`, `desktop/src/launch/
//! documents.rs` and `src/app/tabs/open/identity.ts` (persistence.md R37-R40, T2).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::watch::{FileFingerprint, read_file_fingerprint};

/// The identity of the file at `path`, or `None` when no file is there: `dev:ino` on Unix, the
/// volume serial and file index on Windows.
pub fn file_identity(path: &Path) -> io::Result<Option<String>> {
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

/// Where the file that had `identity` at `path` sits now, when it was renamed within its folder.
/// Reports `None` for a deletion or a move out of the folder.
///
/// Linux gives the number of a deleted file to the next new one, so the identity alone may name a
/// file that has nothing to do with this one. A rename changes neither the time nor the size that
/// were `last` seen; a file that was renamed and changed as well counts as gone.
pub fn moved_path(
    path: &Path,
    identity: &str,
    last: Option<&FileFingerprint>,
) -> io::Result<Option<String>> {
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
        // One that cannot be looked at says nothing about the others.
        if file_identity(&candidate).is_ok_and(|found| found.as_deref() == Some(identity))
            && last.is_none_or(|last| read_file_fingerprint(&candidate).as_ref() == Some(last))
        {
            return Ok(Some(candidate.to_string_lossy().into_owned()));
        }
    }
    Ok(None)
}

/// The route key of an open document: its canonical path, or the literal path when the file
/// cannot be resolved (`desktop/src/launch/documents.rs`, R37).
pub fn canonical_route_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A document's source identity as the recovery backups and tab de-duplication see it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentSourceIdentity {
    /// The browser file handle's name, when the source is a browser file.
    pub handle_name: Option<String>,
    pub path: Option<String>,
}

/// R38: tab de-duplication compares path strings, then `dev`+`ino`; Windows compares the spelling
/// only.
pub fn paths_match(first: &str, second: &str) -> bool {
    if first == second {
        return true;
    }
    #[cfg(unix)]
    {
        let a = fs::metadata(first).ok();
        let b = fs::metadata(second).ok();
        match (a, b) {
            (Some(a), Some(b)) => {
                use std::os::unix::fs::MetadataExt;
                a.ino() == b.ino() && a.dev() == b.dev()
            }
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Whether two source identities name the same file: paths compared by [`paths_match`], browser
/// handles by their name (`isSameEntry` on a live handle has no native counterpart).
pub fn file_identities_match(
    first: &DocumentSourceIdentity,
    second: &DocumentSourceIdentity,
) -> bool {
    if let (Some(a), Some(b)) = (&first.path, &second.path)
        && paths_match(a, b)
    {
        return true;
    }
    // Browser handles compare by `isSameEntry` against the live handle, which the native app
    // does not have; a matching handle name alone never means the same file.
    false
}

/// R38 / T2: a stored backup identity against an opened file: desktop paths match by the exact
/// stored string, browser files by handle name.
pub fn stored_identity_matches_file(
    stored: &DocumentSourceIdentity,
    identity: &DocumentSourceIdentity,
) -> bool {
    if let (Some(stored_path), Some(path)) = (&stored.path, &identity.path) {
        return stored_path == path;
    }
    match (&stored.handle_name, &identity.handle_name) {
        (Some(stored_name), Some(name)) => name == stored_name,
        _ => false,
    }
}

/// R38: `hasFileIdentity`.
pub fn has_file_identity(identity: &DocumentSourceIdentity) -> bool {
    identity.handle_name.is_some()
        || identity
            .path
            .as_deref()
            .is_some_and(|path| !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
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

        let original = file_identity(&before).unwrap();
        fs::rename(&before, &after).unwrap();

        assert!(original.is_some());
        assert_eq!(file_identity(&after).unwrap(), original);
    }

    #[test]
    fn another_file_and_a_missing_file_have_no_matching_identity() {
        let scratch = Scratch::new();
        let first = scratch.0.join("first.fig");
        let second = scratch.0.join("second.fig");
        fs::write(&first, b"FIRST").unwrap();
        fs::write(&second, b"SECOND").unwrap();

        assert_ne!(
            file_identity(&first).unwrap(),
            file_identity(&second).unwrap()
        );
        fs::remove_file(&second).unwrap();
        assert_eq!(file_identity(&second).unwrap(), None);
    }

    #[test]
    fn a_folder_has_no_identity() {
        let scratch = Scratch::new();
        assert_eq!(file_identity(&scratch.0).unwrap(), None);
    }

    #[test]
    fn a_rename_within_the_folder_is_found_by_identity() {
        let scratch = Scratch::new();
        let before = scratch.0.join("design.fig");
        let after = scratch.0.join("renamed.fig");
        fs::write(&before, b"DOCUMENT").unwrap();
        let identity = file_identity(&before).unwrap().unwrap();
        let last = read_file_fingerprint(&before);
        fs::rename(&before, &after).unwrap();

        assert_eq!(
            moved_path(&before, &identity, last.as_ref()).unwrap(),
            Some(after.to_string_lossy().into_owned())
        );
        assert_eq!(moved_path(&before, "0:0", last.as_ref()).unwrap(), None);
        // Another file with the number of the deleted one.
        fs::write(&after, b"SOMETHING ELSE").unwrap();
        assert_eq!(moved_path(&before, &identity, last.as_ref()).unwrap(), None);
    }

    #[test]
    fn tab_identity_follows_symlinked_spellings_but_backups_match_exact_paths() {
        let scratch = Scratch::new();
        let real = scratch.0.join("real.fig");
        fs::write(&real, b"DOCUMENT").unwrap();

        let real_str = real.to_string_lossy().into_owned();
        let first = DocumentSourceIdentity {
            path: Some(real_str.clone()),
            handle_name: None,
        };
        #[cfg(unix)]
        {
            let link = scratch.0.join("link.fig");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let second = DocumentSourceIdentity {
                path: Some(link.to_string_lossy().into_owned()),
                handle_name: None,
            };
            assert!(file_identities_match(&first, &second));
            assert!(!stored_identity_matches_file(&first, &second));
        }
        assert!(stored_identity_matches_file(&first, &first));
        assert!(has_file_identity(&first));
        assert!(!has_file_identity(&DocumentSourceIdentity::default()));
    }
}
