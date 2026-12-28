//! Finds the databases of an origin below a profile's folder, in either layout.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use super::origin::{self, Origin};
use super::snapshot;
use crate::ReadError;

const INDEXED_DB: &str = "IndexedDB.sqlite3";
const LOCAL_STORAGE: &str = "localstorage.sqlite3";
/// The deepest file is `WebsiteData/Default/<hash>/<hash>/IndexedDB/<hash>/IndexedDB.sqlite3`.
const DEEPEST: usize = 9;
/// Folders that can hold thousands of files, none of them ours.
const NOT_OURS: [&str; 7] = [
    "WebKitCache",
    "NetworkCache",
    "CacheStorage",
    "ServiceWorkers",
    "MediaKeys",
    "mediakeys",
    "applications",
];

/// The file with the `localStorage` of `origin`.
pub fn local_storage(root: &Path, origin: &Origin) -> Result<Option<PathBuf>, ReadError> {
    let older = format!("{}.localstorage", origin.identifier());
    find(root, |path| {
        let name = path.file_name();
        if name == Some(OsStr::new(&older)) {
            Some(Owner::Origin)
        } else if name == Some(OsStr::new(LOCAL_STORAGE)) {
            path.parent()
                .and_then(Path::parent)
                .map(|folder| newer_owner(folder, origin))
        } else {
            None
        }
    })
}

/// The file with the IndexedDB database `database` of `origin`.
pub fn indexed_db(
    root: &Path,
    origin: &Origin,
    database: &str,
) -> Result<Option<PathBuf>, ReadError> {
    let hash: String = Sha256::digest(database)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();
    find(root, |path| {
        if path.file_name() != Some(OsStr::new(INDEXED_DB)) {
            return None;
        }
        let folder = path.parent()?;
        let name = folder.file_name()?;
        // Before 2019 the folder had the database's own name.
        if name != OsStr::new(&hash) && name != OsStr::new(database) {
            return None;
        }
        let above = folder.parent()?;
        match above.file_name()?.to_str() {
            Some("IndexedDB") => above.parent().map(|folder| newer_owner(folder, origin)),
            Some(name) if name == origin.identifier() => {
                // Below another origin it belongs to a frame in that origin's page.
                let framed = above
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(OsStr::to_str)
                    .is_some_and(|top| top != origin.identifier() && origin::is_identifier(top));
                Some(if framed {
                    Owner::Another
                } else {
                    Owner::Origin
                })
            }
            _ => Some(Owner::Another),
        }
    })
}

/// Whose a file is.
enum Owner {
    Origin,
    Another,
    /// Nothing says whose, so it must not pass for "there is none".
    Unknown(PathBuf),
}

/// Whose a folder of the newer layout is: what its file `origin` says or, when that is gone or cut
/// short, whether its name is the salted hash of ours.
fn newer_owner(folder: &Path, origin: &Origin) -> Owner {
    let owner = |ours| if ours { Owner::Origin } else { Owner::Another };
    let named = fs::read(folder.join("origin"))
        .ok()
        .and_then(|data| origin::read_file(&data).ok());
    if let Some((top, client)) = named {
        return owner(top == *origin && client == *origin);
    }
    let salt = folder
        .parent()
        .and_then(Path::parent)
        .and_then(|storage| fs::read(storage.join("salt")).ok())
        .filter(|salt| salt.len() == 8);
    match salt {
        Some(salt) => {
            let ours = origin.salted_name(&salt);
            let is_ours =
                |folder: Option<&Path>| folder.and_then(Path::file_name) == Some(OsStr::new(&ours));
            owner(is_ours(Some(folder)) && is_ours(folder.parent()))
        }
        None => Owner::Unknown(folder.to_owned()),
    }
}

/// The newest file `owner` calls the origin's. There is more than one only when WebKit could not move
/// the older layout, and then went on with the newer.
fn find(root: &Path, owner: impl Fn(&Path) -> Option<Owner>) -> Result<Option<PathBuf>, ReadError> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    let mut unclear: Option<ReadError> = None;
    let mut folders = vec![(root.to_owned(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        let entries = match fs::read_dir(&folder).and_then(Iterator::collect::<Result<Vec<_>, _>>) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                unclear = Some(failed(&folder, &error));
                continue;
            }
        };
        for entry in entries {
            let path = entry.path();
            // A link is not followed: WebKit makes none, and one could lead in a circle.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let ours = !NOT_OURS.iter().any(|name| entry.file_name() == *name);
                if ours && depth < DEEPEST {
                    folders.push((path, depth + 1));
                }
                continue;
            }
            match owner(&path) {
                Some(Owner::Origin) => {
                    let changed = snapshot::last_change(&path);
                    if newest.as_ref().is_none_or(|(other, _)| changed > *other) {
                        newest = Some((changed, path));
                    }
                }
                Some(Owner::Unknown(folder)) => {
                    unclear = Some(ReadError(format!(
                        "nothing says which site the data in {} belongs to",
                        folder.display()
                    )));
                }
                Some(Owner::Another) | None => {}
            }
        }
    }
    match (newest, unclear) {
        (Some((_, path)), _) => Ok(Some(path)),
        (None, Some(error)) => Err(error),
        (None, None) => Ok(None),
    }
}

/// What the system said about a file.
pub fn failed(path: &Path, error: &std::io::Error) -> ReadError {
    ReadError(format!("could not read {}: {error}", path.display()))
}
