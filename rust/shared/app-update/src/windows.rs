//! Installing on Windows: the release's installer takes the place of the version it finds. It
//! cannot replace a running program, so it waits in a folder until the app ends.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

/// The start of the name of the folder an installer waits in.
const FOLDER: &str = "pairdraw-update-";
/// An installer that ran is not needed after this time.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installer {
    Setup,
    Msi,
}

/// An installer on the disk.
#[derive(Debug, PartialEq, Eq)]
pub struct Waiting {
    installer: Installer,
    file: PathBuf,
}

impl Installer {
    /// Both leave a way to remove the app beside its program: the setup its uninstaller, the MSI
    /// a link to one. An unpacked zip has neither.
    pub(crate) fn of(program: &Path) -> Option<Self> {
        let folder = program.parent()?;
        if folder.join("uninstall.exe").is_file() {
            return Some(Self::Setup);
        }
        let link = format!("Uninstall {}.lnk", program.file_stem()?.to_str()?);
        folder.join(link).is_file().then_some(Self::Msi)
    }

    pub(crate) fn kind(self) -> &'static str {
        match self {
            Self::Setup => "nsis",
            Self::Msi => "msi",
        }
    }

    pub(crate) fn keep(self, package: &[u8]) -> io::Result<Waiting> {
        self.keep_in(&std::env::temp_dir(), package)
    }

    fn keep_in(self, place: &Path, package: &[u8]) -> io::Result<Waiting> {
        // A program and an MSI package, by their first bytes.
        let (name, start): (_, &[u8]) = match self {
            Self::Setup => ("Pairdraw-setup.exe", b"MZ"),
            Self::Msi => ("Pairdraw.msi", b"\xD0\xCF\x11\xE0"),
        };
        if !package.starts_with(start) {
            return Err(io::Error::other("the package is no installer"));
        }
        remove_old(place);
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let folder = place.join(format!(
            "{FOLDER}{}-{}",
            std::process::id(),
            time.as_nanos()
        ));
        // Refuses a name that exists.
        fs::create_dir(&folder)?;
        let file = folder.join(name);
        if let Err(error) = fs::write(&file, package) {
            _ = fs::remove_dir_all(&folder);
            return Err(error);
        }
        Ok(Waiting {
            installer: self,
            file,
        })
    }
}

/// Removes the installers of earlier updates. One of today may still be running.
fn remove_old(place: &Path) {
    for entry in fs::read_dir(place).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|data| data.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|age| age > OLD));
        if old && entry.file_name().to_string_lossy().starts_with(FOLDER) {
            _ = fs::remove_dir_all(entry.path());
        }
    }
}

impl Waiting {
    /// The program and its words: only a bar is shown, and `again` opens the app at the end.
    fn command(&self, again: bool) -> Command {
        match self.installer {
            Installer::Setup => {
                let mut command = Command::new(&self.file);
                command.args(["/P", "/UPDATE"]);
                if again {
                    command.arg("/R");
                }
                command
            }
            Installer::Msi => {
                let system = std::env::var_os("SystemRoot")
                    .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
                let mut command = Command::new(system.join(r"System32\msiexec.exe"));
                command
                    .arg("/i")
                    .arg(&self.file)
                    .args(["/passive", "/promptrestart"]);
                if again {
                    command.arg("AUTOLAUNCHAPP=True");
                }
                command
            }
        }
    }

    /// Starts the installer. It waits for this process to end, or ends it.
    pub(crate) fn run(&self, again: bool) -> io::Result<()> {
        // Windows keeps a folder that is some program's current one.
        self.command(again)
            .current_dir(std::env::temp_dir())
            .spawn()
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("pd-test-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    #[test]
    fn the_folder_tells_which_installer_was_used() {
        let folder = folder("kind");
        let program = folder.join("Pairdraw.exe");
        assert_eq!(Installer::of(&program), None);
        fs::write(folder.join("Uninstall Pairdraw.lnk"), "").expect("a file");
        assert_eq!(Installer::of(&program), Some(Installer::Msi));
        fs::write(folder.join("uninstall.exe"), "").expect("a file");
        assert_eq!(Installer::of(&program), Some(Installer::Setup));
        fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn the_installer_waits_and_starts_with_its_words() {
        let folder = folder("words");
        let waiting = Installer::Setup
            .keep_in(&folder, b"MZ the installer")
            .expect("kept");
        assert_eq!(
            fs::read(&waiting.file).expect("the file"),
            b"MZ the installer"
        );
        let words = |waiting: &Waiting, again| -> Vec<String> {
            let command = waiting.command(again);
            let words = command.get_args().map(|word| word.to_string_lossy());
            words.map(|word| word.into_owned()).collect()
        };
        assert_eq!(words(&waiting, true), ["/P", "/UPDATE", "/R"]);
        assert_eq!(words(&waiting, false), ["/P", "/UPDATE"]);

        let msi = Installer::Msi
            .keep_in(&folder, b"\xD0\xCF\x11\xE0\xA1\xB1")
            .expect("kept");
        let file = msi.file.to_string_lossy().into_owned();
        assert_eq!(
            words(&msi, true),
            [
                "/i",
                &file,
                "/passive",
                "/promptrestart",
                "AUTOLAUNCHAPP=True"
            ]
        );
        assert!(Path::new(msi.command(false).get_program()).is_file());

        assert!(Installer::Msi.keep_in(&folder, b"MZ").is_err());
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 2);
        fs::remove_dir_all(&folder).expect("cleaned");
    }
}
