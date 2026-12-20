//! `src/app/libraries/catalog/storage.ts`: `StorageLibraryCatalog` over the injected
//! `LibraryObjectStore` seam, with the stored revision/manifest validation.

use js_value::JsValue;

use crate::catalog::LibraryCatalog;
use crate::catalog::PublishInput;
use crate::revision::{Revision, Summary, revision_from_value, revision_value};
use crate::schema::{decode_latest_text, decode_revision_text};
use crate::store::Clock;
use crate::util::{js_json_stringify, locale_compare, object, own};
use crate::{LibraryError, Result};

const PREFIX: &str = "pairdraw/libraries";
const MAX_LIBRARY_REVISION_BYTES: usize = core_library::validate::MAX_LIBRARY_REVISION_BYTES;

fn latest_key(library_id: &str) -> String {
    format!("{PREFIX}/{library_id}/manifest.json")
}

fn revision_key(library_id: &str, revision_id: &str) -> String {
    format!("{PREFIX}/{library_id}/revisions/{revision_id}.json")
}

/// An object listing entry of `LibraryObjectStore`.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectSummary {
    pub key: String,
    pub size: usize,
    pub etag: Option<String>,
}

/// A stored object with its ETag (`getObjectValue`).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectValue {
    pub bytes: Option<Vec<u8>>,
    pub etag: Option<String>,
}

/// Conditional write options of `putObject`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PutOptions {
    pub if_match: Option<String>,
    pub if_none_match: Option<String>,
}

/// `LibraryObjectStore` (`src/app/integrations/storage/types.ts:119`): the storage seam.
pub trait LibraryObjectStore {
    fn get_object(&self, key: &str) -> Result<Option<Vec<u8>>>;
    /// The provider's `getObjectValue`, or `None` when it does not offer it.
    fn get_object_value(&self, key: &str) -> Option<Result<ObjectValue>> {
        let _ = key;
        None
    }
    fn put_object(
        &mut self,
        key: &str,
        bytes: &[u8],
        content_type: &str,
        options: Option<&PutOptions>,
    ) -> Result<()>;
    fn list_objects(&self, prefix: &str) -> Result<Vec<ObjectSummary>>;
}

/// `StorageLibraryCatalog` (`storage.ts:52`).
pub struct StorageLibraryCatalog {
    objects: Box<dyn LibraryObjectStore>,
    clock: Clock,
}

impl StorageLibraryCatalog {
    pub fn new(objects: Box<dyn LibraryObjectStore>, clock: Clock) -> Self {
        Self { objects, clock }
    }

    pub fn objects(&self) -> &dyn LibraryObjectStore {
        &*self.objects
    }

    pub fn objects_mut(&mut self) -> &mut dyn LibraryObjectStore {
        &mut *self.objects
    }

    fn latest(&self, library_id: &str) -> Result<Option<Summary>> {
        let bytes = self.objects.get_object(&latest_key(library_id))?;
        match bytes {
            Some(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let value = decode_latest_text(&text)?;
                Ok(own(&value, "summary").map(|summary| Summary::from_value(&summary)))
            }
            None => Ok(None),
        }
    }
}

/// Drops `undefined` object members as `JSON.stringify` does (arrays keep `null`).
fn strip_undefined(value: &JsValue) -> JsValue {
    match value {
        JsValue::Object(object) => {
            let mut out = js_value::JsObject::new();
            for (key, item) in object.iter() {
                if matches!(item, JsValue::Undefined) {
                    continue;
                }
                out.insert(key, strip_undefined(item));
            }
            JsValue::Object(out)
        }
        JsValue::Array(items) => JsValue::Array(
            items
                .iter()
                .map(|item| match item {
                    JsValue::Undefined => JsValue::Null,
                    other => strip_undefined(other),
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

fn encode_revision(revision: &Revision) -> Result<Vec<u8>> {
    let portable = strip_undefined(&revision_value(revision)?);
    let encoded = core_library::stored::encode_stored_value(&portable)
        .map_err(LibraryError::from_js_error)?;
    Ok(js_value::to_marker_json(&encoded).into_bytes())
}

fn encode_latest(summary: &Summary) -> Vec<u8> {
    let value = object(vec![
        ("schemaVersion", JsValue::Number(1.0)),
        ("summary", summary.to_value()),
    ]);
    js_json_stringify(&value).into_bytes()
}

impl LibraryCatalog for StorageLibraryCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>> {
        let objects = self.objects.list_objects(&format!("{PREFIX}/"))?;
        let keys: Vec<String> = objects
            .into_iter()
            .map(|object| object.key)
            .filter(|key| key.ends_with("/manifest.json"))
            .collect();
        let mut summaries = Vec::new();
        for key in keys {
            if let Some(bytes) = self.objects.get_object(&key)? {
                let text = String::from_utf8_lossy(&bytes);
                let value = decode_latest_text(&text)?;
                if let Some(summary) = own(&value, "summary") {
                    summaries.push(Summary::from_value(&summary));
                }
            }
        }
        summaries.sort_by(|left, right| locale_compare(&left.name, &right.name));
        Ok(summaries)
    }

    fn get_revision(&mut self, library_id: &str, revision_id: Option<&str>) -> Result<Revision> {
        let resolved_revision_id = match revision_id {
            Some(id) => Some(id.to_owned()),
            None => self
                .latest(library_id)?
                .map(|summary| summary.latest_revision_id),
        };
        let Some(resolved_id) = resolved_revision_id else {
            return Err(LibraryError::not_found(library_id, None));
        };
        let bytes = self
            .objects
            .get_object(&revision_key(library_id, &resolved_id))?;
        let Some(bytes) = bytes else {
            return Err(LibraryError::not_found(library_id, Some(resolved_id)));
        };
        if bytes.len() > MAX_LIBRARY_REVISION_BYTES {
            return Err(LibraryError::plain(
                "Component library revision exceeds size limit",
            ));
        }
        let text = String::from_utf8_lossy(&bytes);
        let decoded = decode_revision_text(&text)?;
        let revision = revision_from_value(&decoded)?;
        if revision.library_id() != library_id || revision.revision_id() != resolved_id {
            return Err(LibraryError::plain("Library revision identity mismatch"));
        }
        core_library::validate::validate_library_revision(&decoded, &revision.graph)?;
        Ok(revision)
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision> {
        const CONFLICT: &str = "Library revision conflict: latest revision has changed";
        let manifest_key = latest_key(input.library_id);
        let latest_value = match self.objects.get_object_value(&manifest_key) {
            Some(result) => result?,
            None => ObjectValue {
                bytes: self.objects.get_object(&manifest_key)?,
                etag: None,
            },
        };
        let latest = match &latest_value.bytes {
            Some(bytes) => {
                let text = String::from_utf8_lossy(bytes);
                let value = decode_latest_text(&text)?;
                own(&value, "summary").map(|summary| Summary::from_value(&summary))
            }
            None => None,
        };
        let previous = input.previous_revision_id.map(str::to_owned);
        if previous
            != latest
                .as_ref()
                .map(|summary| summary.latest_revision_id.clone())
        {
            return Err(LibraryError::plain(CONFLICT));
        }
        if latest.is_some() && latest_value.etag.is_none() {
            return Err(LibraryError::plain(
                "Storage provider does not support conditional library publication",
            ));
        }
        let revision = crate::catalog::create_revision(input, &self.clock.now_iso())?;
        let library_id = revision.library_id();
        let revision_id = revision.revision_id();
        let bytes = encode_revision(&revision)?;
        self.objects.put_object(
            &revision_key(&library_id, &revision_id),
            &bytes,
            "application/json",
            None,
        )?;
        let summary = revision.summary();
        let manifest_bytes = encode_latest(&summary);
        let options = match &latest {
            Some(_) => PutOptions {
                if_match: latest_value.etag.clone(),
                if_none_match: None,
            },
            None => PutOptions {
                if_match: None,
                if_none_match: Some("*".into()),
            },
        };
        self.objects.put_object(
            &manifest_key,
            &manifest_bytes,
            "application/json",
            Some(&options),
        )?;
        Ok(revision)
    }
}
