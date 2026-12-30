//! The web-based app's data: what its webview kept for the page (`src/app/storage/idb`,
//! `src/app/document`, `packages/vue`), under the names and in the shapes this app uses.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use desktop_services::recovery::{StoredFileFingerprint, StoredSourceIdentity};
use desktop_services::time::iso_string_from_ms;
use js_value::{JsObject, JsValue, to_marker_json};
use webview_storage::{Bytes, Engine, ReadError, Record, Value};

use crate::{Document, Earlier, Kind, Problem, Settings, Take, What};

/// What the web app kept, readable without its webview.
pub trait Source: Send {
    fn local_storage(&self) -> Result<Vec<(String, String)>, ReadError>;
    fn records(&self, database: &str, store: &str) -> Result<Option<Vec<Record>>, ReadError>;
}

/// A webview's profile on the disk.
pub struct Profile {
    pub engine: Engine,
    pub root: PathBuf,
    pub origin: String,
}

impl Source for Profile {
    fn local_storage(&self) -> Result<Vec<(String, String)>, ReadError> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        webview_storage::local_storage(self.engine, &self.root, &self.origin)
    }

    fn records(&self, database: &str, store: &str) -> Result<Option<Vec<Record>>, ReadError> {
        if !self.root.exists() {
            return Ok(None);
        }
        webview_storage::records(self.engine, &self.root, &self.origin, database, store)
    }
}

const CANVASES: &str = "pairdraw-cloud-local";
const RECOVERY: &str = "pairdraw-recovery";
const LIBRARIES: &str = "pairdraw-libraries";
const TOKEN_SOURCES: &str = "pairdraw-token-sources";

/// How often a database is read when its documents change meanwhile.
const LOOKS: usize = 4;
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// What one look at a database came to.
#[derive(PartialEq, Eq)]
enum Pass {
    Whole,
    /// A document was not where its record said.
    Changed,
    /// The disk is full.
    Stopped,
}

const LIBRARY_PREFERENCES: &str = "pairdraw:library-preferences";

/// The settings that mean the same here, under the same key and in the same shape.
const SAME: [&str; 28] = [
    "pairdraw:code-icon-package",
    "pairdraw:diagnostics-enabled",
    "pairdraw:diagnostics-retention",
    "pairdraw:editor-layout",
    "pairdraw:font-providers",
    "pairdraw:home-files-sort",
    "pairdraw:home-files-view",
    "pairdraw:html-export",
    "pairdraw:icon-set",
    "pairdraw:image-ai:background-service",
    "pairdraw:image-ai:base-url",
    "pairdraw:image-ai:model",
    "pairdraw:image-ai:provider",
    "pairdraw:locale",
    "pairdraw:mcp:authentication-enabled",
    "pairdraw:mcp:disabled-tools",
    "pairdraw:mcp:root-directory",
    "pairdraw:mcp:selection-only",
    "pairdraw:online-fonts-enabled",
    "pairdraw:photo-service",
    "pairdraw:preferences:v1",
    "pairdraw:recent-documents",
    "pairdraw:recent-icons",
    // The files that were open, which the first start opens again.
    "pairdraw:session-tabs",
    "pairdraw:theme",
    "pairdraw:vectorize:provider",
    LIBRARY_PREFERENCES,
    "reka:layers-layout",
];

/// The settings that have another key here. The current name of one that had two comes first.
const RENAMED: [(&str, &str); 3] = [
    ("pairdraw-locale", "pairdraw:locale"),
    ("op-online-fonts-enabled", "pairdraw:online-fonts-enabled"),
    ("op-font-providers", "pairdraw:font-providers"),
];

pub struct Web<S>(pub S);

impl<S: Source> Earlier for Web<S> {
    fn settings(&self) -> Result<Settings, Problem> {
        let stored = self
            .0
            .local_storage()
            .map_err(|error| Problem::read(What::Settings, &error))?;
        let mut settings = Settings::new();
        for (key, value) in &stored {
            if key == LIBRARY_PREFERENCES {
                settings.push((key.clone(), local_libraries(value)));
            } else if SAME.contains(&key.as_str()) {
                settings.push((key.clone(), value.clone()));
            }
        }
        for (from, to) in RENAMED {
            if let Some((_, value)) = stored.iter().find(|(key, _)| key == from)
                && settings.iter().all(|(key, _)| key != to)
            {
                settings.push((to.to_owned(), value.clone()));
            }
        }
        Ok(settings)
    }

    fn documents(&self, take: Take<'_>, problems: &mut Vec<Problem>) {
        if self.of(CANVASES, Kind::Draft, take, problems) {
            self.of(RECOVERY, Kind::Recovery, take, problems);
        }
    }

    fn entries(&self, problems: &mut Vec<Problem>) -> Settings {
        let mut entries = Settings::new();
        self.token_sources(&mut entries);
        self.libraries(&mut entries, problems);
        entries
    }
}

/// Libraries of a cloud storage cannot be shown here; the order the person gave them stays.
fn local_libraries(stored: &str) -> String {
    let Ok(serde_json::Value::Object(mut preferences)) = serde_json::from_str(stored) else {
        return stored.to_owned();
    };
    if let Some(source) = preferences.get_mut("catalogSource") {
        *source = "local".into();
    }
    serde_json::Value::Object(preferences).to_string()
}

/// What the row of a document says.
struct Row {
    kind: Kind,
    name: String,
    updated_at: String,
    source: Option<StoredSourceIdentity>,
    length: Option<u64>,
}

fn text(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn is_true(value: &Value, name: &str) -> bool {
    value.get(name) == Some(&Value::Bool(true))
}

fn number(value: &Value, name: &str) -> Option<f64> {
    match value.get(name) {
        Some(Value::Number(number)) if number.is_finite() => Some(*number),
        _ => None,
    }
}

fn length(value: &Value, name: &str) -> Option<u64> {
    number(value, name)
        .filter(|length| *length >= 0.0)
        .map(|length| length as u64)
}

/// `None` for a document that is not the only copy: one that was uploaded, was deleted or is only
/// listed, as Home listed what lies in a cloud storage.
fn canvas(row: &Value) -> Option<Row> {
    if is_true(row, "tombstoned") || row.get("hasFig") == Some(&Value::Bool(false)) {
        return None;
    }
    let kind = if row.get("providerId").and_then(Value::as_str) == Some("draft") {
        Kind::Draft
    } else if row.get("syncStatus").and_then(Value::as_str) == Some("synced") {
        return None;
    } else {
        Kind::CloudCopy
    };
    Some(Row {
        kind,
        name: text(row, "name"),
        updated_at: text(row, "updatedAt"),
        source: None,
        // Rows from before 0.22 have none, or a zero.
        length: length(row, "figSize").filter(|length| *length > 0),
    })
}

fn recovery(row: &Value) -> Row {
    let own = |value: &Value, name: &str| value.get(name)?.as_str().map(str::to_owned);
    let source = row
        .get("source")
        .filter(|source| matches!(source, Value::Object(_)))
        .map(|source| StoredSourceIdentity {
            handle_name: own(source, "handleName"),
            path: own(source, "path"),
            file: source.get("file").and_then(|file| {
                Some(StoredFileFingerprint {
                    size: number(file, "size")? as u64,
                    last_modified: number(file, "lastModified")? as i64,
                })
            }),
        });
    Row {
        kind: Kind::Recovery,
        name: text(row, "documentName"),
        updated_at: text(row, "updatedAt"),
        source,
        length: length(row, "byteLength"),
    }
}

impl<S: Source> Web<S> {
    /// The documents of one database. Returns false when `take` stopped it.
    fn of(&self, database: &str, kind: Kind, take: Take<'_>, problems: &mut Vec<Problem>) -> bool {
        let mut settled = HashSet::new();
        for look in 1.. {
            let mut found = Vec::new();
            let pass = self.look(database, kind, &mut settled, take, &mut found);
            if pass == Pass::Changed && look < LOOKS {
                // The app that is still running is done with a document in a moment.
                std::thread::sleep(LOOK_AGAIN);
                continue;
            }
            problems.append(&mut found);
            return pass != Pass::Stopped;
        }
        true
    }

    /// One look at the records of a database; those in `settled` are done with.
    fn look(
        &self,
        database: &str,
        kind: Kind,
        settled: &mut HashSet<String>,
        take: Take<'_>,
        problems: &mut Vec<Problem>,
    ) -> Pass {
        let stores = self
            .0
            .records(database, "meta")
            .and_then(|rows| Ok((rows, self.0.records(database, "fig")?)));
        let (rows, documents) = match stores {
            Ok((rows, documents)) => (rows.unwrap_or_default(), documents.unwrap_or_default()),
            Err(error) => {
                let problem = Problem::read(What::Documents(kind), &error);
                let full = problem.space;
                problems.push(problem);
                return if full { Pass::Stopped } else { Pass::Whole };
            }
        };
        // What it is called is lost, the document is not.
        let nameless = || Row {
            kind,
            name: String::new(),
            updated_at: String::new(),
            source: None,
            length: None,
        };
        let mut wanted: HashMap<String, Row> = HashMap::new();
        let mut known = HashSet::new();
        // A damaged page of the database held records that nothing names any more.
        let mut lost = None;
        for Record { key, value } in rows {
            let Some(id) = key.as_str() else {
                lost = lost.or(value.err());
                continue;
            };
            known.insert(id.to_owned());
            if settled.contains(id) {
                continue;
            }
            let row = match &value {
                Ok(row) if kind == Kind::Recovery => Some(recovery(row)),
                Ok(row) => canvas(row),
                Err(_) => Some(nameless()),
            };
            if let Some(row) = row {
                wanted.insert(id.to_owned(), row);
            }
        }
        let mut pass = Pass::Whole;
        let rows_lost = lost.is_some();
        for Record { key, value } in documents {
            let Some(id) = key.as_str().map(str::to_owned) else {
                lost = lost.or(value.err());
                continue;
            };
            let row = match wanted.remove(&id) {
                Some(row) => row,
                None if rows_lost && !known.contains(&id) && !settled.contains(&id) => nameless(),
                None => continue,
            };
            let bytes = match value {
                Ok(Value::Bytes(bytes)) => bytes,
                Ok(_) => {
                    problems.push(Problem::new(
                        What::Document(row.name),
                        "This is not a design.",
                    ));
                    continue;
                }
                Err(error) => {
                    problems.push(Problem::read(What::Document(row.name), &error));
                    continue;
                }
            };
            let document = Document {
                kind: row.kind,
                id: id.clone(),
                name: row.name,
                updated_at: row.updated_at,
                source: row.source,
                bytes,
                length: row.length,
            };
            match take(document) {
                Ok(()) => {
                    settled.insert(id);
                }
                Err(refused) => {
                    let (stops, changed) = (refused.stops(), refused.changed);
                    problems.push(refused.problem);
                    if stops {
                        return Pass::Stopped;
                    }
                    if changed {
                        pass = Pass::Changed;
                    }
                }
            }
        }
        if let Some(error) = lost {
            problems.push(Problem::read(What::Documents(kind), &error));
        }
        let mut missing: Vec<String> = wanted.into_values().map(|row| row.name).collect();
        missing.sort();
        if !missing.is_empty() {
            // Its row was read before the app that is running deleted both.
            pass = Pass::Changed;
        }
        problems.extend(
            missing
                .into_iter()
                .map(|name| Problem::new(What::Document(name), "Its content is missing.")),
        );
        pass
    }

    /// Where the style sheet that a document's variables are linked to is. One that is lost is
    /// asked for again, so nothing is said about it.
    fn token_sources(&self, entries: &mut Settings) {
        let records = self.0.records(TOKEN_SOURCES, "locations");
        for record in records.ok().flatten().unwrap_or_default() {
            let Ok(location) = record.value else { continue };
            let (key, path) = (text(&location, "key"), text(&location, "path"));
            if key.is_empty() || path.is_empty() {
                continue;
            }
            let watching = is_true(&location, "watching");
            let value = serde_json::json!({ "key": key, "path": path, "watching": watching });
            entries.push((format!("pairdraw:token-source:{key}"), value.to_string()));
        }
    }

    fn libraries(&self, entries: &mut Settings, problems: &mut Vec<Problem>) {
        let stores = self
            .0
            .records(LIBRARIES, "latest")
            .and_then(|latest| Ok((latest, self.0.records(LIBRARIES, "revisions")?)));
        let (latest, revisions) = match stores {
            Ok((latest, revisions)) => (latest.unwrap_or_default(), revisions.unwrap_or_default()),
            Err(error) => {
                problems.push(Problem::read(What::Library(None), &error));
                return;
            }
        };
        let mut names = HashMap::new();
        let mut summaries = Vec::new();
        for Record { key, value } in latest {
            let Some(id) = key.as_str() else { continue };
            match value {
                Ok(summary) => {
                    names.insert(id.to_owned(), text(&summary, "name"));
                    let revision = text(&summary, "latestRevisionId");
                    summaries.push((id.to_owned(), revision, summary));
                }
                Err(error) => problems.push(Problem::read(What::Library(None), &error)),
            }
        }
        for Record { value, .. } in revisions {
            let stored = match value {
                Ok(stored) => stored,
                Err(error) => {
                    problems.push(Problem::read(What::Library(None), &error));
                    continue;
                }
            };
            let (library, revision) = (text(&stored, "libraryId"), text(&stored, "revisionId"));
            let Some(content) = stored.get("revision") else {
                continue;
            };
            match marked(content) {
                Ok(content) => entries.push((
                    format!("pairdraw:libraries/{library}/revisions/{revision}"),
                    content,
                )),
                Err(why) => {
                    problems.push(Problem::new(
                        What::Library(names.get(&library).cloned()),
                        why,
                    ));
                }
            }
        }
        // A library is only listed with a revision to show.
        for (id, revision, summary) in summaries {
            let revision = format!("pairdraw:libraries/{id}/revisions/{revision}");
            if entries.iter().any(|(key, _)| *key == revision)
                && let Ok(summary) = marked(&summary)
            {
                entries.push((format!("pairdraw:libraries/{id}/latest"), summary));
            }
        }
    }
}

/// The value as the catalog of this app stores it.
fn marked(value: &Value) -> Result<String, String> {
    to_js(value).map(|value| to_marker_json(&value))
}

fn to_js(value: &Value) -> Result<JsValue, String> {
    let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    Ok(match value {
        Value::Undefined => JsValue::Undefined,
        Value::Null => JsValue::Null,
        Value::Bool(value) => JsValue::Bool(*value),
        Value::Number(number) => JsValue::Number(*number),
        Value::String(text) => JsValue::String(units(text)),
        Value::Date(ms) => JsValue::Date(iso_string_from_ms(*ms as i64)),
        Value::Array(items) => JsValue::Array(items.iter().map(to_js).collect::<Result<_, _>>()?),
        Value::Object(members) => {
            let mut object = JsObject::new();
            for (key, value) in members {
                object.insert(key.as_str(), to_js(value)?);
            }
            JsValue::Object(object)
        }
        Value::Map(entries) => JsValue::Map(
            entries
                .iter()
                .map(|(key, value)| Ok((to_js(key)?, to_js(value)?)))
                .collect::<Result<_, String>>()?,
        ),
        Value::Bytes(Bytes::Inline(bytes)) => JsValue::Bytes(bytes.clone()),
        Value::Bytes(Bytes::File { path, .. }) => {
            JsValue::Bytes(std::fs::read(path).map_err(|error| error.to_string())?)
        }
    })
}
