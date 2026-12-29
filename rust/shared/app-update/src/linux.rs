//! Installing on Linux: an AppImage is one file that is exchanged; a package goes to the system's
//! package manager, which asks for the password.

use std::{
    fs, io,
    io::{Read as _, Write as _},
    os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::feed::UpdateError;

/// Who installed the package the app came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Debian,
    Rpm,
}

/// `AppImage` type 2, in the bytes ELF leaves free.
const APP_IMAGE: &[u8] = b"AI\x02";

/// The AppImage `program` runs from. `file` and `mount` are `$APPIMAGE` and `$APPDIR`, which an
/// AppImage sets for its program. A program started from another AppImage, such as a terminal,
/// inherits them, so it has to be inside the mounted one.
pub(crate) fn app_image_of(
    program: &Path,
    file: Option<PathBuf>,
    mount: Option<PathBuf>,
) -> Option<PathBuf> {
    let inside = mount.is_some_and(|mount| program.starts_with(mount));
    file.filter(|file| inside && is_app_image(file))
}

fn is_app_image(file: &Path) -> bool {
    let mut start = [0; 11];
    file.is_absolute()
        && fs::File::open(file).is_ok_and(|mut file| file.read_exact(&mut start).is_ok())
        && looks_like_app_image(&start)
}

fn looks_like_app_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF") && bytes.get(8..11) == Some(APP_IMAGE)
}

/// Puts `package` where `file` is, in one step. The running app keeps the old file open.
pub(crate) fn replace_app_image(package: &[u8], file: &Path) -> io::Result<()> {
    if !looks_like_app_image(package) {
        return Err(io::Error::other("the package is no AppImage"));
    }
    // A link keeps pointing at the file it names.
    let file = file.canonicalize()?;
    let mode = fs::metadata(&file)?.permissions().mode() | 0o111;
    let fresh = file.with_file_name(format!(".pairdraw-update-{}", std::process::id()));
    let done = (|| {
        _ = fs::remove_file(&fresh);
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&fresh)?;
        out.write_all(package)?;
        out.set_permissions(fs::Permissions::from_mode(mode & 0o777))?;
        out.sync_all()?;
        fs::rename(&fresh, &file)
    })();
    if done.is_err() {
        _ = fs::remove_file(&fresh);
    }
    done
}

/// A folder only this person can enter, which goes away with everything in it.
struct Private(PathBuf);

impl Private {
    fn new() -> io::Result<Self> {
        let folder = std::env::temp_dir().join(format!("pairdraw-update-{}", std::process::id()));
        // An own one of an earlier attempt goes; a stranger's stays, and `create` then fails.
        _ = fs::remove_dir_all(&folder);
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
        Ok(Self(folder))
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn there(program: &str) -> bool {
    Path::new(program).is_file()
}

impl Manager {
    pub(crate) fn kind(self) -> &'static str {
        match self {
            Self::Debian => "deb",
            Self::Rpm => "rpm",
        }
    }

    /// The package manager that put `program` there.
    pub(crate) fn of(program: &Path) -> Option<Self> {
        [Self::Debian, Self::Rpm]
            .into_iter()
            .find(|manager| manager.installed(program))
    }

    fn installed(self, program: &Path) -> bool {
        let mut ask = match self {
            Self::Debian => Command::new("/usr/bin/dpkg-query"),
            Self::Rpm => Command::new("/usr/bin/rpm"),
        };
        ask.arg(match self {
            Self::Debian => "-S",
            Self::Rpm => "-qf",
        })
        .arg(program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    }

    /// The command that installs a file. apt and dnf also fetch what a new version needs; without
    /// that a package whose needs have changed would be left half installed.
    fn command(self, there: impl Fn(&str) -> bool) -> &'static [&'static str] {
        match self {
            Self::Debian if there("/usr/bin/apt-get") => &["/usr/bin/apt-get", "install", "-y"],
            Self::Debian => &["/usr/bin/dpkg", "-i"],
            Self::Rpm if there("/usr/bin/dnf") => &["/usr/bin/dnf", "install", "-y"],
            Self::Rpm => &["/usr/bin/rpm", "-U"],
        }
    }

    pub(crate) fn install(self, package: &[u8]) -> Result<(), UpdateError> {
        self.install_with("/usr/bin/pkexec", package)
    }

    /// `ask` runs a command as the administrator, after the system asked for the password.
    fn install_with(self, ask: &str, package: &[u8]) -> Result<(), UpdateError> {
        let failed = |why: String| UpdateError::Install(why);
        let folder = Private::new()
            .map_err(|error| failed(format!("the package could not be stored: {error}")))?;
        let file = folder.0.join(format!("Pairdraw.{}", self.kind()));
        fs::write(&file, package)
            .map_err(|error| failed(format!("the package could not be stored: {error}")))?;
        let answer = Command::new(ask)
            .args(self.command(there))
            .arg(&file)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| failed(format!("the system did not ask for permission: {error}")))?;
        match answer.status.code() {
            Some(0) => Ok(()),
            // The person closed the question for the password.
            Some(126) => Err(UpdateError::Cancelled),
            _ => {
                let why = String::from_utf8_lossy(&answer.stderr);
                let last = why.lines().rfind(|line| !line.trim().is_empty());
                Err(failed(
                    last.unwrap_or("the package manager refused the package")
                        .trim()
                        .to_owned(),
                ))
            }
        }
    }
}

/// Opens `app` once the process `running` has ended. Two apps at once would fight over the port
/// agents use and over the same drafts.
pub fn open_after(running: u32, app: &Path) -> io::Result<()> {
    Command::new("/bin/sh")
        .args([
            "-c",
            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec \"$2\"",
            "pairdraw-restart",
        ])
        .arg(running.to_string())
        .arg(app)
        // The folder may be the mounted AppImage, which goes away with this process.
        .current_dir("/")
        .stdin(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Private {
        let folder = std::env::temp_dir().join(format!("pairdraw-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        Private(folder)
    }

    fn app_image(says: &str) -> Vec<u8> {
        [b"\x7fELF\x02\x01\x01\x00AI\x02".as_slice(), says.as_bytes()].concat()
    }

    fn script(at: &Path, text: &str) -> String {
        // Another process writes it. A file this one has open for writing is open in the child of any test that starts
        // a program at that moment, and Linux does not run a program that is open for writing.
        let mut writer = Command::new("/bin/sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "script"])
            .arg(at)
            .stdin(Stdio::piped())
            .spawn()
            .expect("a shell");
        let mut input = writer.stdin.take().expect("its input");
        write!(input, "#!/bin/sh\n{text}\n").expect("a script");
        drop(input);
        assert!(writer.wait().expect("written").success());
        at.to_string_lossy().into_owned()
    }

    #[test]
    fn the_new_app_image_takes_the_place_of_the_old_one() {
        let folder = folder("appimage");
        let (file, link) = (folder.0.join("My Pairdraw.AppImage"), folder.0.join("link"));
        fs::write(&file, app_image("old")).expect("a file");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).expect("a mode");
        std::os::unix::fs::symlink(&file, &link).expect("a link");
        let open = fs::File::open(&file).expect("the running app");

        replace_app_image(&app_image("new"), &link).expect("replaced");

        assert_eq!(fs::read(&file).expect("the file"), app_image("new"));
        assert!(link.is_symlink());
        let mode = |file: &Path| fs::metadata(file).expect("a file").permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o711);
        let mut old = Vec::new();
        io::BufReader::new(open)
            .read_to_end(&mut old)
            .expect("the old app");
        assert_eq!(old, app_image("old"));

        assert!(replace_app_image(b"no app", &file).is_err());
        assert_eq!(fs::read(&file).expect("the file"), app_image("new"));
        assert_eq!(fs::read_dir(&folder.0).expect("a folder").count(), 2);
    }

    #[test]
    fn only_the_program_of_an_app_image_belongs_to_it() {
        let folder = folder("belongs");
        let (mount, file) = (folder.0.join("mount"), folder.0.join("a.AppImage"));
        fs::write(&file, app_image("the app")).expect("a file");
        let inside = mount.join("usr/bin/Pairdraw");
        let of = |program: &Path, mount: Option<&PathBuf>| {
            app_image_of(program, Some(file.clone()), mount.cloned())
        };
        assert_eq!(of(&inside, Some(&mount)), Some(file.clone()));
        // The AppImage of the terminal somebody started it from.
        assert_eq!(of(Path::new("/usr/bin/pairdraw"), Some(&mount)), None);
        assert_eq!(of(&inside, None), None);
        assert_eq!(app_image_of(&inside, None, Some(mount.clone())), None);
        fs::write(&file, "no AppImage").expect("a file");
        assert_eq!(of(&inside, Some(&mount)), None);
        // Nothing installed it either.
        assert_eq!(Manager::of(&file), None);
    }

    #[test]
    fn the_package_manager_gets_the_package_and_its_answer_counts() {
        let folder = folder("manager");
        let (log, ask) = (folder.0.join("log"), folder.0.join("ask"));
        let asks = |end: &str| {
            let text = format!(
                "for last; do :; done; echo \"$1 $2 $(cat \"$last\")\" > '{}'; {end}",
                log.display()
            );
            Manager::Debian.install_with(&script(&ask, &text), b"the package")
        };
        assert_eq!(asks("exit 0"), Ok(()));
        let told = fs::read_to_string(&log).expect("a log");
        assert!(told.contains(" the package"), "{told}");
        assert_eq!(asks("exit 126"), Err(UpdateError::Cancelled));
        assert_eq!(
            asks("echo first >&2; echo 'E: no space' >&2; exit 100"),
            Err(UpdateError::Install("E: no space".to_owned()))
        );
        assert!(
            Manager::Debian
                .install_with("/no/such/program", b"")
                .is_err()
        );
    }

    #[test]
    fn needs_are_fetched_where_the_system_can() {
        assert_eq!(Manager::Debian.command(|_| true)[0], "/usr/bin/apt-get");
        assert_eq!(Manager::Debian.command(|_| false)[0], "/usr/bin/dpkg");
        assert_eq!(Manager::Rpm.command(|_| true)[0], "/usr/bin/dnf");
        assert_eq!(Manager::Rpm.command(|_| false)[0], "/usr/bin/rpm");
    }

    #[test]
    fn the_app_opens_after_the_old_one_has_ended() {
        let folder = folder("again");
        let mark = folder.0.join("opened");
        let app = folder.0.join("the app");
        script(&app, &format!("echo yes > '{}'", mark.display()));
        let mut running = Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("a process");
        open_after(running.id(), &app).expect("waiting");
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!mark.exists(), "the old app still runs");
        running.kill().expect("ended");
        running.wait().expect("gone");
        for _ in 0..100 {
            if mark.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("the app did not open");
    }
}
