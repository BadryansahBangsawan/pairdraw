//! Files made and written beside the window. A document is read on the window's thread, which takes
//! what is made of it here to a thread of its own: merging and compressing a large file and writing
//! it to a slow disk hold nothing up.

use std::path::Path;
use std::sync::{Condvar, Mutex, PoisonError};

use core_editor::e9::UnfinishedFig;
use desktop_services::WriteDocumentError;
use desktop_services::watch::{AutosaveDiskCheck, FileFingerprint, OwnWrite};
use desktop_services::write_document_bytes;
use js_value::JsValue;

use crate::Mark;
use crate::services::{autosave_disk_check, disk_differs};

/// The contents of a file, which hold none of the document they are made of.
pub(crate) enum Contents {
    Ready(Vec<u8>),
    Fig(UnfinishedFig),
}

impl From<Vec<u8>> for Contents {
    fn from(bytes: Vec<u8>) -> Self {
        Contents::Ready(bytes)
    }
}

impl From<UnfinishedFig> for Contents {
    fn from(fig: UnfinishedFig) -> Self {
        Contents::Fig(fig)
    }
}

impl Contents {
    pub fn finish(self) -> Result<Vec<u8>, String> {
        match self {
            Contents::Ready(bytes) => Ok(bytes),
            Contents::Fig(fig) => fig.finish().map(|(bytes, _)| bytes),
        }
    }
}

/// A document as it was at `mark`, on its way to a file, and what the file's format cannot hold.
pub(crate) struct Begun {
    pub contents: Contents,
    pub warnings: Vec<JsValue>,
    pub mark: Mark,
}

pub(crate) struct Built {
    pub bytes: Vec<u8>,
    pub warnings: Vec<JsValue>,
    pub mark: Mark,
}

impl Begun {
    pub fn finish(self) -> Result<Built, String> {
        Ok(Built {
            bytes: self.contents.finish()?,
            warnings: self.warnings,
            mark: self.mark,
        })
    }
}

/// Writes `bytes` to `path` whole or not at all.
pub(crate) fn write(path: &str, bytes: &[u8]) -> Result<OwnWrite, WriteDocumentError> {
    let path = Path::new(path);
    write_document_bytes(path, bytes)?;
    Ok(OwnWrite::at(path))
}

/// Which file a save may write over.
pub(crate) enum Over {
    Any,
    /// The one last read or written.
    Same(Option<FileFingerprint>),
    /// As [`Over::Same`], for autosave, which gives up where a save fails.
    SameQuietly(Option<FileFingerprint>),
}

/// A file to make and write.
pub(crate) struct FileJob {
    pub path: String,
    pub contents: Contents,
    pub over: Over,
}

pub(crate) enum FileEnd {
    Written(OwnWrite),
    /// The file is another one than the save may write over; it stays as it is.
    Refused(AutosaveDiskCheck),
    /// The document could not be turned into a file.
    Unmade(String),
    Failed(WriteDocumentError),
}

impl FileJob {
    pub fn run(self) -> FileEnd {
        let bytes = match self.contents.finish() {
            Ok(bytes) => bytes,
            Err(error) => return FileEnd::Unmade(error),
        };
        // Making the file can take a while, so the disk is looked at right before the write.
        let found = match &self.over {
            Over::Any => None,
            Over::Same(last) => disk_differs(last.as_ref(), &self.path),
            Over::SameQuietly(last) => Some(autosave_disk_check(last.as_ref(), &self.path))
                .filter(|found| *found != AutosaveDiskCheck::Proceed),
        };
        if let Some(found) = found {
            return FileEnd::Refused(found);
        }
        match write(&self.path, &bytes) {
            Ok(write) => FileEnd::Written(write),
            Err(error) => FileEnd::Failed(error),
        }
    }
}

/// The threads that write a document's files, which the process waits for before it ends.
static WRITING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

fn writing() -> std::sync::MutexGuard<'static, usize> {
    WRITING.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `work` on a thread of its own, or here when the system has none left.
pub(crate) fn beside(work: impl FnOnce() + Send + 'static) {
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            *writing() -= 1;
            WRITING.1.notify_all();
        }
    }
    type Work = Box<dyn FnOnce() + Send>;
    *writing() += 1;
    let done = Done;
    let work: std::sync::Arc<Mutex<Option<Work>>> =
        std::sync::Arc::new(Mutex::new(Some(Box::new(work))));
    let take = |work: &Mutex<Option<Work>>| {
        let taken = work.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(work) = taken {
            work();
        }
    };
    let theirs = std::sync::Arc::clone(&work);
    let started = std::thread::Builder::new()
        .name("save".to_owned())
        .stack_size(crate::stack::BYTES)
        .spawn(move || {
            let _done = done;
            take(&theirs);
        });
    if started.is_err() {
        take(&work);
    }
}

/// Waits for every file that is being written.
pub(crate) fn wait_for_writes() {
    let mut left = writing();
    while *left > 0 {
        left = WRITING.1.wait(left).unwrap_or_else(PoisonError::into_inner);
    }
}
