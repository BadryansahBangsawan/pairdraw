//! `library/validation.ts`: the integrity checks a catalog runs before it stores or returns a
//! revision. Errors carry the TS class's message; the driver names the class.

use std::collections::HashMap;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use serde_json::Value;

use crate::hash::{content_hash, text_bytes};
use crate::snapshot::describe_snapshot_assets;
use crate::stored::{encode_stored_value, own};

type R<T> = Result<T, String>;

pub const MAX_LIBRARY_REVISION_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_LIBRARY_IMAGE_BYTES: usize = MAX_LIBRARY_REVISION_BYTES;
pub const MAX_LIBRARY_NODES: usize = 50_000;
pub const MAX_LIBRARY_IMAGES: usize = 500;

/// The class names of the validation errors (`validation.ts:13,27`).
pub const INTEGRITY_ERROR_CLASS: &str = "LibraryRevisionIntegrityError";
pub const NOT_FOUND_ERROR_CLASS: &str = "LibraryRevisionNotFoundError";

/// The library errors the TS library throws, carrying the class and message so predicates
/// match the same variant rather than the message text. Convert to a string only at a boundary.
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryError {
    Integrity(String),
    NotFound {
        library_id: String,
        revision_id: Option<String>,
    },
    /// A plain `Error`, whose message is kept as given.
    Message(String),
    /// A JavaScript built-in error (`TypeError` and the like) carried with its class.
    Builtin {
        class: &'static str,
        message: String,
    },
}

impl LibraryError {
    /// A `LibraryRevisionIntegrityError`.
    pub fn integrity(message: impl Into<String>) -> Self {
        Self::Integrity(message.into())
    }

    /// A `LibraryRevisionNotFoundError`: `libraryId/revisionId`, `latest` when absent.
    pub fn not_found(library_id: impl Into<String>, revision_id: Option<String>) -> Self {
        Self::NotFound {
            library_id: library_id.into(),
            revision_id,
        }
    }

    /// A plain `Error`.
    pub fn plain(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    /// An error string produced by the port (`TypeError: ...` is a built-in class, else plain).
    pub fn from_js_error(error: String) -> Self {
        for class in ["TypeError", "RangeError", "SyntaxError"] {
            let prefix = format!("{class}: ");
            if let Some(rest) = error.strip_prefix(&prefix) {
                return Self::Builtin {
                    class,
                    message: rest.to_owned(),
                };
            }
        }
        Self::Message(error)
    }

    /// The JavaScript error class name (`Error` for a plain error).
    pub fn class_name(&self) -> &'static str {
        match self {
            Self::Integrity(_) => INTEGRITY_ERROR_CLASS,
            Self::NotFound { .. } => NOT_FOUND_ERROR_CLASS,
            Self::Message(_) => "Error",
            Self::Builtin { class, .. } => class,
        }
    }

    /// The JavaScript error message.
    pub fn message(&self) -> String {
        match self {
            Self::Integrity(message) => message.clone(),
            Self::NotFound {
                library_id,
                revision_id,
            } => format!(
                "Library revision not found: {library_id}/{}",
                revision_id.as_deref().unwrap_or("latest")
            ),
            Self::Message(message) => message.clone(),
            Self::Builtin { message, .. } => message.clone(),
        }
    }

    /// The `Class: message` string a NAPI boundary raises (`Error` carries no prefix).
    pub fn to_wire(&self) -> String {
        let class = self.class_name();
        if class == "Error" {
            self.message()
        } else {
            format!("{class}: {}", self.message())
        }
    }

    /// `isLibraryRevisionIntegrityError`.
    pub fn is_integrity(&self) -> bool {
        matches!(self, Self::Integrity(_))
    }

    /// `isLibraryRevisionNotFoundError`.
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. })
    }
}

/// `isLibraryRevisionIntegrityError(error)`.
pub fn is_library_revision_integrity_error(error: &LibraryError) -> bool {
    error.is_integrity()
}

/// `isLibraryRevisionNotFoundError(error)`.
pub fn is_library_revision_not_found_error(error: &LibraryError) -> bool {
    error.is_not_found()
}

/// `validateLibraryRevision(revision)` with typed errors.
pub fn validate_library_revision(revision: &JsValue, graph: &Graph) -> Result<(), LibraryError> {
    validate_revision(revision, graph).map_err(LibraryError::Integrity)
}

fn text(value: Option<JsValue>) -> String {
    match value {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

/// `String(value)` for the key TS interpolates into a message.
fn display(value: Option<JsValue>) -> String {
    match value {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        Some(JsValue::Null) => "null".to_owned(),
        Some(JsValue::Undefined) | None => "undefined".to_owned(),
        Some(JsValue::Bool(flag)) => flag.to_string(),
        Some(JsValue::Number(number)) => js_json::number_to_string(number),
        Some(JsValue::Array(items)) => items
            .iter()
            .map(|item| match item {
                JsValue::Undefined | JsValue::Null => String::new(),
                other => display(Some(other.clone())),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(JsValue::Bytes(bytes)) | Some(JsValue::Buffer(bytes)) => bytes
            .iter()
            .map(|byte| byte.to_string())
            .collect::<Vec<_>>()
            .join(","),
        Some(JsValue::Object(_)) => "[object Object]".to_owned(),
        Some(JsValue::Map(_)) => "[object Map]".to_owned(),
        Some(JsValue::Set(_)) => "[object Set]".to_owned(),
        Some(JsValue::BigInt(text)) => text,
        _ => "undefined".to_owned(),
    }
}

fn json_of(value: &JsValue) -> Value {
    serde_json::from_str(&js_value::to_marker_json(value)).unwrap_or(Value::Null)
}

fn integrity(message: &str) -> String {
    message.to_owned()
}

/// `validateLibraryRevision(revision)`: every integrity rule, in the TS order.
pub fn validate_revision(revision: &JsValue, graph: &Graph) -> R<()> {
    let manifest = own(revision, "manifest").unwrap_or(JsValue::Undefined);
    let assets = match own(&manifest, "assets") {
        Some(JsValue::Array(items)) => items,
        _ => Vec::new(),
    };
    if graph.nodes().count() > MAX_LIBRARY_NODES {
        return Err(integrity("Component library exceeds node limit"));
    }
    if graph.images.len() > MAX_LIBRARY_IMAGES {
        return Err(integrity("Component library exceeds image limit"));
    }
    let image_bytes: usize = graph.images.values().map(Vec::len).sum();
    if image_bytes > MAX_LIBRARY_REVISION_BYTES {
        return Err(integrity("Component library exceeds image byte limit"));
    }
    let stored = encode_stored_value(revision)?;
    let serialized = js_value::to_marker_json(&stored);
    if text_bytes(&serialized) > MAX_LIBRARY_REVISION_BYTES {
        return Err(integrity(
            "Component library exceeds serialized revision byte limit",
        ));
    }
    let mut nodes: HashMap<String, Value> = HashMap::new();
    if let Some(JsValue::Array(pairs)) = own(
        &own(revision, "graph").unwrap_or(JsValue::Undefined),
        "nodes",
    ) {
        for pair in pairs {
            if let JsValue::Array(pair) = pair
                && let [JsValue::String(id), node] = pair.as_slice()
            {
                nodes.insert(String::from_utf16_lossy(id), json_of(node));
            }
        }
    }
    let mut keys: Vec<String> = Vec::new();
    let mut roots: Vec<String> = Vec::new();
    for asset in &assets {
        let key = text(own(asset, "key"));
        let shown = display(own(asset, "key"));
        if keys.contains(&key) {
            return Err(format!("Duplicate component library asset key: {shown}"));
        }
        keys.push(key.clone());
        let source_id = text(own(asset, "sourceNodeId"));
        let source = nodes.get(&source_id);
        if let Some(source) = source
            && source.get("type").and_then(Value::as_str) != Some(text(own(asset, "type")).as_str())
        {
            return Err(format!("Component library asset type mismatch: {shown}"));
        }
        if source.is_some() {
            roots.push(source_id);
        }
    }
    if roots.len() != assets.len() {
        return Err(integrity("Component library asset source is missing"));
    }
    let described = describe_snapshot_assets(&nodes, &roots)?;
    for asset in &assets {
        let key = text(own(asset, "key"));
        let expected = text(own(asset, "contentHash"));
        let found = described
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.content_hash.as_str());
        if found != Some(expected.as_str()) {
            return Err(format!(
                "Component library content hash mismatch: {}",
                display(own(asset, "key"))
            ));
        }
    }
    let hashed_assets: Vec<Value> = assets
        .iter()
        .map(|asset| {
            let mut value = json_of(asset);
            if let Value::Object(entries) = &mut value {
                entries.remove("thumbnail");
                entries.remove("sourceNodeId");
            }
            value
        })
        .collect();
    // A manifest member TS reads as `undefined` is left out of the canonical hash, not null.
    let mut hash_input = serde_json::Map::new();
    for key in ["schemaVersion", "libraryId", "previousRevisionId"] {
        if let Some(value) = own(&manifest, key)
            && !matches!(value, JsValue::Undefined)
        {
            hash_input.insert(key.to_owned(), json_of(&value));
        }
    }
    hash_input.insert("assets".to_owned(), Value::Array(hashed_assets));
    let hash_input = Value::Object(hash_input);
    let hash_value = js_value::from_marker_json(&hash_input.to_string())?;
    let revision_id = content_hash(&hash_value);
    if revision_id != text(own(&manifest, "revisionId")) {
        return Err(integrity("Component library revision hash mismatch"));
    }
    Ok(())
}

#[allow(dead_code)]
fn empty_object() -> JsObject {
    JsObject::new()
}
