//! Brings what an earlier Pairdraw kept into the native app (ADR-077): the settings, recent files,
//! drafts and recovery copies of the web-based 0.22.5 on the first start of 1.0.0, and the data of
//! the beta when the person asks for it.
//!
//! - The earlier data is only read.
//! - What the person has or changed in this app stays; an earlier value fills only what they left
//!   as it was. A document that is here already is not brought again.
//! - A document counts as brought once it is whole on the disk and reads back. One that cannot be
//!   read does not stop the others.
//! - `takeover.json` beside the stores names what is done. A takeover that was killed, ran out of
//!   space or failed goes on where it stopped, and a finished one does not run again.

#![forbid(unsafe_code)]

mod beta;
mod place;
mod settings;
mod state;
mod web;

use std::fs::{self, File, TryLockError};
use std::io::{self, Cursor, ErrorKind, Read};
use std::path::{Path, PathBuf};

use desktop_services::WriteRoots;
use desktop_services::drafts::{DraftMeta, FileDraftStore};
use desktop_services::recovery::{FileRecoveryStore, RecoverySnapshotMeta, StoredSourceIdentity};
use desktop_services::settings_file::SettingsFile;
use desktop_services::time::{iso_string_from_ms, ms_from_iso, now_ms};

pub use beta::Beta;
pub use place::{BETA_IDENTIFIER, beta_folder, web_profile};
pub use settings::{Own, merge};
pub use state::Progress;
pub use web::{Profile, Source, Web};
pub use webview_storage::{Bytes, Cause, Engine, ReadError, Record, Value};

/// Settings under the names this app stores them.
pub type Settings = Vec<(String, String)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Draft,
    /// Changes that were waiting to be uploaded to a cloud storage, which this app has no pages
    /// for. It becomes a draft.
    CloudCopy,
    Recovery,
}

/// A document of an earlier app.
#[derive(Clone, Debug)]
pub struct Document {
    pub kind: Kind,
    /// Its name in the earlier app.
    pub id: String,
    pub name: String,
    pub updated_at: String,
    /// The file these are unsaved changes to.
    pub source: Option<StoredSourceIdentity>,
    pub bytes: Bytes,
    /// How long the earlier app says it is.
    pub length: Option<u64>,
}

/// What something that was not brought is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Settings,
    /// All drafts, or all recovery copies: their list could not be read.
    Documents(Kind),
    /// One document, by its name.
    Document(String),
    /// One component library, or all of them without a name.
    Library(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub what: What,
    pub why: String,
    /// The disk is full: trying again later may help.
    pub space: bool,
    /// Another app was using it, which trying again later helps as well.
    pub busy: bool,
}

impl Problem {
    pub fn new(what: What, why: impl ToString) -> Self {
        Self {
            what,
            why: why.to_string(),
            space: false,
            busy: false,
        }
    }

    pub fn read(what: What, error: &ReadError) -> Self {
        Self {
            space: error.cause == Cause::Space,
            busy: error.cause == Cause::Busy,
            ..Self::new(what, error)
        }
    }

    pub fn io(what: What, error: &io::Error) -> Self {
        Self {
            space: matches!(
                error.kind(),
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded
            ),
            busy: error.kind() == ErrorKind::ResourceBusy,
            ..Self::new(what, error)
        }
    }
}

/// Why a document was not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub problem: Problem,
    /// What holds it was not as long as it should be, as when the earlier app runs and has just
    /// written it anew: its records are worth another look.
    pub changed: bool,
}

impl Refused {
    /// On a full disk the rest would only take the last bytes of it.
    pub fn stops(&self) -> bool {
        self.problem.space
    }
}

/// Keeps a document. A problem is for the caller to report.
pub type Take<'a> = &'a mut dyn FnMut(Document) -> Result<(), Refused>;

/// An earlier app's data. Nothing here writes to it.
pub trait Earlier: Send {
    /// Its settings under this app's names.
    fn settings(&self) -> Result<Settings, Problem>;
    /// Gives each document to `take`, up to a refusal that [`Refused::stops`].
    fn documents(&self, take: Take<'_>, problems: &mut Vec<Problem>);
    /// Larger entries of this app's settings: component libraries and where linked style sheets are.
    fn entries(&self, problems: &mut Vec<Problem>) -> Settings;
}

/// Where this app keeps its own.
#[derive(Clone, Debug)]
pub struct Places {
    pub roots: WriteRoots,
    pub folder: PathBuf,
}

impl Places {
    pub fn new(roots: WriteRoots) -> Self {
        let folder = desktop_services::app_data_dir(&roots);
        Self { roots, folder }
    }

    pub fn drafts(&self) -> FileDraftStore {
        FileDraftStore::with_dir(self.roots.clone(), self.folder.join("drafts"))
    }

    pub fn recovery(&self) -> FileRecoveryStore {
        FileRecoveryStore::with_dir(self.roots.clone(), self.folder.join("recovery"))
    }

    fn state(&self) -> PathBuf {
        self.folder.join("takeover.json")
    }
}

/// How much was brought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub drafts: usize,
    pub cloud_copies: usize,
    pub recovery: usize,
    pub libraries: usize,
}

impl Brought {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a run of [`Takeover::documents`] came to. Its entries still have to be stored; then
/// [`Takeover::close`] ends the run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub brought: Brought,
    pub entries: Settings,
    pub problems: Vec<Problem>,
}

/// Which earlier app; each has progress of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Web,
    Beta,
}

/// After this many attempts what still cannot be read is left: every start would find the same.
const ATTEMPTS: u32 = 3;

/// One takeover. While it lives, no other process has one.
pub struct Takeover {
    places: Places,
    from: From,
    earlier: Box<dyn Earlier>,
    _lock: File,
}

impl Takeover {
    /// `None` while another process has the lock.
    pub fn open(places: Places, from: From, earlier: Box<dyn Earlier>) -> io::Result<Option<Self>> {
        fs::create_dir_all(&places.folder)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(places.folder.join("takeover.lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => return Err(error),
        }
        Ok(Some(Self {
            places,
            from,
            earlier,
            _lock: lock,
        }))
    }

    pub fn progress(&self) -> Progress {
        state::read(&self.places.state(), self.from)
    }

    fn note(&self, change: impl FnOnce(&mut Progress)) -> io::Result<()> {
        state::change(&self.places.state(), &self.places.roots, self.from, change)
    }

    /// The earlier settings, for an app that runs already: it stores what [`merge`] says and then
    /// calls [`Takeover::settings_stored`].
    pub fn earlier_settings(&self) -> Result<Settings, Problem> {
        self.earlier.settings()
    }

    /// Fills the file the settings are read from at a start, before it is read. Returns whether
    /// there was anything to fill in.
    pub fn settings_into(&self, file: &Path, unchosen_locale: &str) -> Result<bool, Problem> {
        let failed = |error: &io::Error| Problem::io(What::Settings, error);
        // The app starts afresh over a damaged file as well, and keeps it.
        let (mut file, mut stored) = SettingsFile::open(file.to_owned());
        if let Some(error) = file.unread() {
            return Err(failed(error));
        }
        let values = stored
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
            .collect();
        let earlier = self.earlier_settings()?;
        let own = Own {
            values: &values,
            unchosen_locale,
        };
        let changes = merge(&own, &earlier);
        let any = !changes.is_empty();
        if any {
            stored.extend(changes.into_iter().map(|(key, value)| (key, value.into())));
            file.store(&mut stored).map_err(|error| failed(&error))?;
        }
        self.settings_stored().map_err(|error| failed(&error))?;
        Ok(any)
    }

    pub fn settings_stored(&self) -> io::Result<()> {
        self.note(|progress| progress.settings = true)
    }

    /// Brings every document that was not brought before; `each` hears of each one as it lands,
    /// with the name it has here.
    pub fn documents(&self, each: &mut dyn FnMut(Kind, &str)) -> Outcome {
        let mut outcome = Outcome::default();
        let done = self.progress().documents;
        let mut problems = Vec::new();
        self.earlier.documents(
            &mut |document| {
                let kind = document.kind;
                let mark = mark(kind, &document.id);
                if done.contains(&mark) {
                    return Ok(());
                }
                let (id, name) = (file_id(&document.id), document.name.clone());
                let new = self.bring(document).map_err(|error| Refused {
                    changed: matches!(error.kind(), ErrorKind::NotFound | ErrorKind::UnexpectedEof),
                    problem: Problem::io(What::Document(name), &error),
                })?;
                // Without the mark the copy itself says that it is here.
                let _ = self.note(|progress| {
                    progress.documents.insert(mark);
                });
                if new {
                    match kind {
                        Kind::Draft => outcome.brought.drafts += 1,
                        Kind::CloudCopy => outcome.brought.cloud_copies += 1,
                        Kind::Recovery => outcome.brought.recovery += 1,
                    }
                    each(kind, &id);
                }
                Ok(())
            },
            &mut problems,
        );
        if !problems.iter().any(|problem| problem.space) {
            outcome.entries = self.earlier.entries(&mut problems);
        }
        outcome.problems = problems;
        outcome
    }

    /// Whether the document is new here.
    fn bring(&self, document: Document) -> io::Result<bool> {
        let id = file_id(&document.id);
        let here = match document.kind {
            Kind::Draft | Kind::CloudCopy => self.places.drafts().file_of(&id)?.is_some(),
            Kind::Recovery => self.places.recovery().file_of(&id)?.is_some(),
        };
        if here {
            return Ok(false);
        }
        let (mut from, byte_length): (Box<dyn Read>, u64) = match document.bytes {
            Bytes::Inline(bytes) => {
                let length = bytes.len() as u64;
                (Box::new(Cursor::new(bytes)), length)
            }
            Bytes::File { path, length } => (Box::new(File::open(path)?.take(length)), length),
        };
        if document.length.is_some_and(|length| length != byte_length) {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "The document is not whole.",
            ));
        }
        let mut start = [0; 8];
        from.read_exact(&mut start)?;
        if !is_document(&start) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "This is not a design.",
            ));
        }
        let mut from = Cursor::new(start).chain(from);
        let updated_at = match ms_from_iso(&document.updated_at) {
            Some(_) => document.updated_at,
            None => iso_string_from_ms(now_ms()),
        };
        let name = if document.name.is_empty() {
            "Untitled".to_owned()
        } else {
            document.name
        };
        match document.kind {
            Kind::Draft | Kind::CloudCopy => self.places.drafts().bring_in(
                DraftMeta {
                    id,
                    name,
                    updated_at,
                    byte_length,
                },
                &mut from,
            )?,
            Kind::Recovery => self.places.recovery().bring_in(
                RecoverySnapshotMeta {
                    id,
                    document_name: name,
                    updated_at,
                    byte_length,
                    format_version: 1,
                    source: document.source,
                },
                &mut from,
            )?,
        }
        Ok(true)
    }

    /// Ends a run whose entries are stored. Returns whether its problems are news to the person:
    /// a later start does not repeat them, unless the disk is full. That, and
    /// data another app was using, does not count as an attempt.
    pub fn close(&self, problems: &[Problem]) -> io::Result<bool> {
        let told: Vec<String> = problems
            .iter()
            .map(|problem| format!("{:?}: {}", problem.what, problem.why))
            .collect();
        let space = problems.iter().any(|problem| problem.space);
        let later = space || problems.iter().any(|problem| problem.busy);
        let news = !problems.is_empty() && (space || told != self.progress().problems);
        self.note(|progress| {
            if !later {
                progress.attempts += 1;
            }
            progress.finished = problems.is_empty() || progress.attempts >= ATTEMPTS && !later;
            progress.problems = told;
        })?;
        Ok(news)
    }

    /// Notes the person's answer to the offer, which is made once. What they want goes on at the
    /// next start when it does not come to its end now.
    pub fn answered(&self, wanted: bool) -> io::Result<()> {
        self.note(|progress| {
            progress.offered = true;
            progress.wanted = wanted;
        })
    }
}

/// The progress of one earlier app, without a takeover.
pub fn progress(places: &Places, from: From) -> Progress {
    state::read(&places.state(), from)
}

fn mark(kind: Kind, id: &str) -> String {
    match kind {
        Kind::Draft | Kind::CloudCopy => format!("draft/{id}"),
        Kind::Recovery => format!("recovery/{id}"),
    }
}

/// A `.fig` file: an archive, or the bare document of a design or a board.
fn is_document(start: &[u8]) -> bool {
    [&b"PK\x03\x04"[..], b"fig-kiwi", b"fig-jam."]
        .iter()
        .any(|kind| start.starts_with(kind))
}

/// `id` as part of a file name on every system. The app's own ids stay as they are.
fn file_id(id: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    if !id.is_empty() && id.len() <= 100 && id.bytes().all(plain) {
        return id.to_owned();
    }
    // FNV-1a: two ids that differ keep differing.
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let readable: String = id
        .chars()
        .filter(|character| u8::try_from(*character).is_ok_and(plain))
        .take(60)
        .collect();
    format!("{readable}-{hash:016x}")
}

/// Whether there is anything at `folder` that a beta left.
pub fn has_beta(folder: &Path) -> bool {
    let holds = |name: &str| {
        fs::read_dir(folder.join(name)).is_ok_and(|mut entries| {
            entries.any(|entry| {
                entry.is_ok_and(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|ending| ending == "json")
                })
            })
        })
    };
    folder.join("local-storage.json").is_file() || holds("drafts") || holds("recovery")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_becomes_a_file_name() {
        let own = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
        assert_eq!(file_id(own), own);
        let (one, two) = (file_id("a/b:c"), file_id("a\\b:c"));
        assert!(one.starts_with("abc-") && one != two);
        assert!(file_id("").len() > 1);
        assert!(file_id(&"x".repeat(5000)).len() < 100);
    }
}
