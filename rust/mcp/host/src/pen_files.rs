//! The files a `.pen` document names, read under the rules of the web app
//! (`src/app/document/io/assets.ts` and `imports/`): only beside the document, and through no link.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use core_editor::e9::PenFiles;

/// How many folders above the opened document the libraries it imports may sit.
const MAX_IMPORT_ASCENT: usize = 2;

/// The disk as the documents of one read see it.
pub struct ConfinedFiles {
    /// The folder every library must lie in (`importBoundary`).
    boundary: PathBuf,
}

impl ConfinedFiles {
    /// For the document at `path`, an absolute path.
    pub fn new(path: &Path) -> Self {
        let folder = path.parent().unwrap_or(path);
        let home = std::env::home_dir().filter(|home| !home.as_os_str().is_empty());
        Self {
            boundary: import_boundary(folder, home.as_deref()),
        }
    }
}

/// Up to two folders above the document, as sibling projects in one workspace sit, but never the
/// home folder, a folder holding it, or a root. Without a known home, the document's own folder.
fn import_boundary(folder: &Path, home: Option<&Path>) -> PathBuf {
    let Some(home) = home else {
        return folder.to_owned();
    };
    let mut boundary = folder;
    for _ in 0..MAX_IMPORT_ASCENT {
        let parent = boundary.parent().filter(|parent| {
            // A root has no parent of its own, and holds every folder.
            parent.parent().is_some() && !home.starts_with(parent)
        });
        let Some(parent) = parent else {
            break;
        };
        boundary = parent;
    }
    boundary.to_owned()
}

/// `resolve(folder, path)`: the path with its `.` and `..` steps taken, without asking the disk.
fn resolve(folder: &Path, path: &str) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in folder.join(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            part => resolved.push(part),
        }
    }
    resolved
}

/// The bytes of `target` when it lies below `folder` and no step between the two is a link, which
/// could lead out of it.
fn read_below(folder: &Path, target: &Path) -> Option<Vec<u8>> {
    let steps: Vec<OsString> = target
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(ToOwned::to_owned)
        .collect();
    if steps.is_empty() {
        return None;
    }
    let mut step = folder.to_owned();
    for part in steps {
        step.push(part);
        if std::fs::symlink_metadata(&step).ok()?.is_symlink() {
            return None;
        }
    }
    std::fs::read(target).ok()
}

impl PenFiles for ConfinedFiles {
    fn asset(&mut self, document: &str, path: &str) -> Option<Vec<u8>> {
        let folder = Path::new(document).parent()?;
        read_below(folder, &resolve(folder, path))
    }

    fn import(&mut self, document: &str, path: &str) -> Option<(String, Vec<u8>)> {
        if Path::new(path).is_absolute() {
            return None;
        }
        let target = resolve(Path::new(document).parent()?, path);
        let name = target.to_str()?.to_owned();
        if !name.to_lowercase().ends_with(".pen") {
            return None;
        }
        Some((name, read_below(&self.boundary, &target)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libraries_sit_at_most_two_folders_up_and_never_at_home() {
        let bound = |folder: &str, home: Option<&str>| {
            let bound = import_boundary(Path::new(folder), home.map(Path::new));
            bound.to_string_lossy().into_owned()
        };
        // `tests/app/document/io/imports/boundary.test.ts` holds the web app to the same answers.
        let me = Some("/Users/me");
        assert_eq!(bound("/Users/me/Work/app/screens", me), "/Users/me/Work");
        assert_eq!(
            bound("/Volumes/SSD/design/app/screens", me),
            "/Volumes/SSD/design"
        );
        assert_eq!(bound("/Users/me/Downloads", me), "/Users/me/Downloads");
        assert_eq!(bound("/Users/me/Downloads/sent", me), "/Users/me/Downloads");
        assert_eq!(bound("/Users/me", me), "/Users/me");
        assert_eq!(bound("/design/app", Some("/home/me")), "/design");
        assert_eq!(bound("/design", Some("/home/me")), "/design");
        assert_eq!(
            bound("/Volumes/SSD/design/app", None),
            "/Volumes/SSD/design/app"
        );
    }
}
