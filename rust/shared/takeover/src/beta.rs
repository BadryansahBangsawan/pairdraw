//! The beta's data: the native app's own files in a folder of the beta's.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use desktop_services::WriteRoots;
use desktop_services::drafts::{DraftStore, FileDraftStore};
use desktop_services::recovery::{FileRecoveryStore, RecoveryStore};
use serde_json::{Map, Value};

use crate::{Bytes, Document, Earlier, Kind, Problem, Settings, Take, What};

pub struct Beta {
    pub roots: WriteRoots,
    pub folder: PathBuf,
}

impl Earlier for Beta {
    fn settings(&self) -> Result<Settings, Problem> {
        let bytes = match fs::read(self.folder.join("local-storage.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::new()),
            Err(error) => return Err(Problem::io(What::Settings, &error)),
        };
        let values: Map<String, Value> =
            serde_json::from_slice(&bytes).map_err(|error| Problem::new(What::Settings, error))?;
        Ok(values
            .into_iter()
            .filter_map(|(key, value)| match value {
                Value::String(value) => Some((key, value)),
                _ => None,
            })
            .collect())
    }

    fn documents(&self, take: Take<'_>, problems: &mut Vec<Problem>) {
        let mut drafts = FileDraftStore::with_dir(self.roots.clone(), self.folder.join("drafts"));
        for meta in drafts.list().unwrap_or_else(|error| {
            problems.push(Problem::io(What::Documents(Kind::Draft), &error));
            Vec::new()
        }) {
            let found = drafts.file_of(&meta.id);
            let Some((meta, path)) = named(found, &meta.name, problems) else {
                continue;
            };
            let document = Document {
                kind: Kind::Draft,
                id: meta.id,
                name: meta.name,
                updated_at: meta.updated_at,
                source: None,
                bytes: Bytes::File {
                    path,
                    length: meta.byte_length,
                },
                length: None,
            };
            if let Err(refused) = take(document) {
                let stops = refused.stops();
                problems.push(refused.problem);
                if stops {
                    return;
                }
            }
        }
        let mut copies =
            FileRecoveryStore::with_dir(self.roots.clone(), self.folder.join("recovery"));
        for meta in copies.list().unwrap_or_else(|error| {
            problems.push(Problem::io(What::Documents(Kind::Recovery), &error));
            Vec::new()
        }) {
            let found = copies.file_of(&meta.id);
            let Some((meta, path)) = named(found, &meta.document_name, problems) else {
                continue;
            };
            let document = Document {
                kind: Kind::Recovery,
                id: meta.id,
                name: meta.document_name,
                updated_at: meta.updated_at,
                source: meta.source,
                bytes: Bytes::File {
                    path,
                    length: meta.byte_length,
                },
                length: None,
            };
            if let Err(refused) = take(document) {
                let stops = refused.stops();
                problems.push(refused.problem);
                if stops {
                    return;
                }
            }
        }
    }

    fn entries(&self, _problems: &mut Vec<Problem>) -> Settings {
        // Its libraries are among its settings.
        Settings::new()
    }
}

/// What was found, or a problem with the document's name. One that went since it was listed was
/// deleted in the beta.
fn named<T>(
    found: std::io::Result<Option<T>>,
    name: &str,
    problems: &mut Vec<Problem>,
) -> Option<T> {
    found.unwrap_or_else(|error| {
        problems.push(Problem::io(What::Document(name.to_owned()), &error));
        None
    })
}
