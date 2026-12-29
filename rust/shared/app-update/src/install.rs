//! Puts a proven package in the place of the running app on macOS.
//!
//! The steps are those of `tauri-plugin-updater` 2.14, which the web-based app uses: unpack on
//! the app's own volume, then exchange the two bundles in one step, so there is no moment without
//! an app. The running program keeps its open file and ends undisturbed.

use std::{
    ffi::CString,
    fs, io,
    os::unix::{
        ffi::OsStrExt as _,
        fs::{MetadataExt as _, PermissionsExt as _},
    },
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::feed::UpdateError;

/// What stands in the app's place after [`install`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub app: PathBuf,
}

fn failed(what: &str, error: impl std::fmt::Display) -> UpdateError {
    UpdateError::Install(format!("{what}: {error}"))
}

/// The bundle that holds `program`, as `/Applications/Pairdraw.app`. None for a program that
/// runs outside of one, which an update cannot replace.
pub fn app_of(program: &Path) -> Option<PathBuf> {
    let macos = program.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app")
        .then(|| app.to_path_buf())
}

/// A folder of ours that goes away with everything in it.
struct Workplace(PathBuf);

impl Workplace {
    /// On the volume of `app`, because a bundle is moved by renaming it.
    fn beside(app: &Path) -> io::Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let volume = fs::symlink_metadata(app)?.dev();
        let name = format!(
            ".pairdraw-update-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let places = [Some(std::env::temp_dir()), app.parent().map(Path::to_owned)];
        let mut why = io::Error::from(io::ErrorKind::CrossesDevices);
        for place in places.into_iter().flatten() {
            if !place.metadata().is_ok_and(|data| data.dev() == volume) {
                continue;
            }
            let folder = place.join(&name);
            // `create_dir` refuses a name that exists, so nobody can have put a link there.
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(Self(folder)),
                Err(error) => why = error,
            }
        }
        Err(why)
    }
}

impl Drop for Workplace {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// Unpacks `package`, a `.app.tar.gz` that [`crate::prove`] accepted, and puts it where `app` is.
/// On an error the old app is still in its place.
pub fn install(package: &[u8], app: &Path) -> Result<Installed, UpdateError> {
    // macOS runs an app opened straight from Downloads out of a read-only copy.
    if app
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err(UpdateError::Install(
            "move Pairdraw to the Applications folder first".to_owned(),
        ));
    }
    let work = Workplace::beside(app).map_err(|error| failed("no room beside the app", error))?;
    let fresh = unpack(package, &work.0)?;
    match exchange(&fresh, app) {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            exchange_as_administrator(&fresh, app)?;
        }
        other => other.map_err(|error| failed("the new app could not be put in place", error))?,
    }
    // Finder and the Dock notice the new icon and version.
    _ = Command::new("/usr/bin/touch").arg(app).status();
    Ok(Installed {
        app: app.to_path_buf(),
    })
}

/// The one app in `package`, unpacked in `folder` and looked over.
fn unpack(package: &[u8], folder: &Path) -> Result<PathBuf, UpdateError> {
    let bad = |error: io::Error| failed("the package cannot be unpacked", error);
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(package));
    archive.set_preserve_permissions(true);
    for entry in archive.entries().map_err(bad)? {
        let mut entry = entry.map_err(bad)?;
        // The `tar` of macOS packs a file's attributes as a second one beside it. Unpacked, those
        // would be strangers in the bundle and break its signature.
        let companion = entry
            .path()
            .map_err(bad)?
            .file_name()
            .is_some_and(|name| name.as_bytes().starts_with(b"._"));
        // `unpack_in` leaves out every entry that would land outside of the folder.
        if !companion {
            entry.unpack_in(folder).map_err(bad)?;
        }
    }
    // The archive ends before the file does: only the rest holds the checksum of the whole.
    io::copy(&mut archive.into_inner(), &mut io::sink()).map_err(bad)?;
    let mut apps = Vec::new();
    for entry in fs::read_dir(folder).map_err(bad)? {
        let path = entry.map_err(bad)?.path();
        if path.extension().is_some_and(|extension| extension == "app") {
            apps.push(path);
        }
    }
    let [app] = apps.as_slice() else {
        return Err(UpdateError::Install(format!(
            "the package holds {} apps",
            apps.len()
        )));
    };
    let programs = fs::read_dir(app.join("Contents/MacOS"))
        .map(|programs| programs.flatten().count())
        .unwrap_or_default();
    if programs == 0 || !app.join("Contents/Info.plist").is_file() {
        return Err(UpdateError::Install("the package holds no app".to_owned()));
    }
    fs::set_permissions(app, fs::Permissions::from_mode(0o755)).map_err(bad)?;
    Ok(app.clone())
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(io::Error::from)
}

/// Exchanges the two bundles; the old one is then at `fresh`. APFS does it in one step, another
/// file system takes [`move_apart`].
fn exchange(fresh: &Path, app: &Path) -> io::Result<()> {
    let (from, to) = (c_path(fresh)?, c_path(app)?);
    // SAFETY: both are NUL-terminated paths that outlive the call, which only reads them.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::PermissionDenied {
        return Err(error);
    }
    move_apart(fresh, app)
}

/// Two renames. Between them no app is in the place, so the old one waits beside it, where a person
/// finds it if this process ends there.
fn move_apart(fresh: &Path, app: &Path) -> io::Result<()> {
    let old = beside(app);
    fs::rename(app, &old)?;
    if let Err(error) = fs::rename(fresh, app) {
        return Err(match fs::rename(&old, app) {
            Ok(()) => error,
            Err(_) => io::Error::other(format!("{error}; the app is now at {}", old.display())),
        });
    }
    // One that stays is a second app, not a failed update.
    _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Where the old app waits: `Pairdraw.previous.app`, or the first such name that is free.
fn beside(app: &Path) -> PathBuf {
    let mut place = app.with_extension("previous.app");
    let mut count = 2;
    while fs::symlink_metadata(&place).is_ok() {
        place = app.with_extension(format!("previous-{count}.app"));
        count += 1;
    }
    place
}

/// `exchange` for an app that belongs to an administrator: macOS asks for the password.
fn exchange_as_administrator(fresh: &Path, app: &Path) -> Result<(), UpdateError> {
    let script = format!(
        "do shell script {} with administrator privileges",
        script_text(&administrator_command(fresh, app))
    );
    let answer = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|error| failed("macOS did not ask for permission", error))?;
    if answer.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&answer.stderr);
    // -128 is the person's Cancel.
    if why.contains("-128") {
        return Err(UpdateError::Cancelled);
    }
    Err(failed("the new app could not be put in place", why.trim()))
}

/// [`move_apart`] as a command.
fn administrator_command(fresh: &Path, app: &Path) -> String {
    let old = shell_word(&beside(app));
    let (fresh, app) = (shell_word(fresh), shell_word(app));
    format!(
        "/bin/mv -f {app} {old} && {{ /bin/mv -f {fresh} {app} || {{ /bin/mv -f {old} {app}; exit 1; }}; }} && {{ /bin/rm -rf {old} || true; }}"
    )
}

fn shell_word(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

fn script_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', "\\\""))
}

/// Opens `app` once the process `running` has ended. Two apps at once would fight over the port
/// agents use and over the same drafts.
pub fn open_after(running: u32, app: &Path) -> io::Result<()> {
    Command::new("/bin/sh")
        .args([
            "-c",
            "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.1; done; exec /usr/bin/open \"$2\"",
            "pairdraw-restart",
        ])
        .arg(running.to_string())
        .arg(app)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_of_a_program() {
        let app = |path: &str| app_of(Path::new(path));
        assert_eq!(
            app("/Applications/Pairdraw.app/Contents/MacOS/Pairdraw"),
            Some(PathBuf::from("/Applications/Pairdraw.app"))
        );
        assert_eq!(app("/code/target/release/pairdraw-desktop"), None);
        assert_eq!(app("/code/Contents/MacOS/pairdraw"), None);
    }

    #[test]
    fn a_path_with_quotes_stays_one_word() {
        let folder =
            std::env::temp_dir().join(format!("pairdraw it's \"odd\" {}", std::process::id()));
        let (fresh, app) = (folder.join("work/New.app"), folder.join("Pairdraw.app"));
        fs::create_dir_all(&fresh).expect("a folder");
        fs::create_dir_all(&app).expect("a folder");
        fs::write(fresh.join("which"), "new").expect("a file");
        fs::write(app.join("which"), "old").expect("a file");
        let done = Command::new("/bin/sh")
            .args(["-c", &administrator_command(&fresh, &app)])
            .status()
            .expect("a shell");
        assert!(done.success());
        assert_eq!(
            fs::read_to_string(app.join("which")).expect("a file"),
            "new"
        );
        assert_eq!(
            fs::read_dir(folder.join("work")).expect("a folder").count(),
            0
        );
        fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn an_exchange_that_was_killed_leaves_the_old_app_beside_its_place() {
        let folder = std::env::temp_dir().join(format!("pairdraw-killed-{}", std::process::id()));
        let (fresh, app) = (folder.join("work/New.app"), folder.join("Pairdraw.app"));
        fs::create_dir_all(&fresh).expect("a folder");
        fs::create_dir_all(&app).expect("a folder");
        fs::write(app.join("which"), "old").expect("a file");
        let command = administrator_command(&fresh, &app);
        let (killed, _) = command.split_once(" && ").expect("two moves");
        let done = Command::new("/bin/sh").args(["-c", killed]).status();
        assert!(done.expect("a shell").success());
        let kept = folder.join("Pairdraw.previous.app");
        assert_eq!(
            fs::read_to_string(kept.join("which")).expect("a file"),
            "old"
        );
        // The next one does not move an app into that one.
        assert_eq!(beside(&app), folder.join("Pairdraw.previous-2.app"));
        fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn two_moves_leave_only_the_new_app() {
        let folder = std::env::temp_dir().join(format!("pairdraw-moves-{}", std::process::id()));
        let (fresh, app) = (folder.join("New.app"), folder.join("Pairdraw.app"));
        for (place, text) in [(&fresh, "new"), (&app, "old")] {
            fs::create_dir_all(place).expect("a folder");
            fs::write(place.join("which"), text).expect("a file");
        }
        move_apart(&fresh, &app).expect("moved");
        assert_eq!(
            fs::read_to_string(app.join("which")).expect("a file"),
            "new"
        );
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 1);
        fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn a_failed_move_brings_the_old_app_back() {
        let folder = std::env::temp_dir().join(format!("pairdraw-apart-{}", std::process::id()));
        let app = folder.join("Pairdraw.app");
        fs::create_dir_all(&app).expect("a folder");
        fs::write(app.join("which"), "old").expect("a file");
        assert!(move_apart(&folder.join("missing/New.app"), &app).is_err());
        fs::create_dir_all(folder.join("work")).expect("a folder");
        assert!(move_apart(&folder.join("work/New.app"), &app).is_err());
        assert_eq!(
            fs::read_to_string(app.join("which")).expect("a file"),
            "old"
        );
        fs::remove_dir_all(&folder).expect("cleaned");
    }
}
