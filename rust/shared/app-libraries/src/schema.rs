//! The stored revision and latest-manifest schemas of `src/app/libraries/catalog/storage.ts`
//! (`v.safeParse(v.pipe(v.string(), v.parseJson(), storedLibraryRevisionSchema), text)`), with
//! Valibot's `summarize` text.

use js_value::JsValue;
use valibot::{Issue, Item, PathItem, Schema};

use crate::LibraryError;

fn decode_transform(value: JsValue) -> JsValue {
    core_library::stored::decode_stored_value(&value).unwrap_or(JsValue::Undefined)
}

/// `storedLibraryRevisionSchema`: decode the stored tags, then check the shape.
pub fn stored_revision_schema() -> Schema {
    let serialized = core_library::schemas::serialized_revision_schema();
    valibot::pipe(
        valibot::unknown(),
        [
            Item::Action(valibot::transform(decode_transform)),
            Item::Schema(serialized),
        ],
    )
}

/// The `revisionSchema` of `storage.ts`: JSON text, decoded tags, shape.
pub fn revision_text_schema() -> Schema {
    valibot::pipe(
        valibot::string(),
        [
            Item::Action(valibot::parse_json()),
            Item::Schema(stored_revision_schema()),
        ],
    )
}

/// The `latestManifestSchema` of `storage.ts`.
pub fn latest_manifest_text_schema() -> Schema {
    valibot::pipe(
        valibot::string(),
        [
            Item::Action(valibot::parse_json()),
            Item::Schema(core_library::schemas::latest_manifest_schema()),
        ],
    )
}

/// Valibot's `getDotPath(issue)`: the dot path when every step is a string or number key.
fn dot_path(path: &[PathItem]) -> Option<String> {
    let mut key = String::new();
    for item in path {
        let piece = match &item.key {
            JsValue::String(units) => String::from_utf16_lossy(units),
            JsValue::Number(number) => js_json::number_to_string(*number),
            _ => return None,
        };
        if key.is_empty() {
            key.push_str(&piece);
        } else {
            key.push('.');
            key.push_str(&piece);
        }
    }
    Some(key)
}

/// `v.summarize(issues)`: each issue's message, with its dot path on the next line.
pub fn summarize(issues: &[Issue]) -> String {
    let mut summary = String::new();
    for issue in issues {
        if !summary.is_empty() {
            summary.push('\n');
        }
        summary.push_str("× ");
        summary.push_str(&issue.message);
        if let Some(path) = issue.path.as_deref()
            && let Some(path) = dot_path(path)
        {
            summary.push_str("\n  → at ");
            summary.push_str(&path);
        }
    }
    summary
}

fn parse_text(schema: &Schema, text: &str) -> Result<JsValue, String> {
    let input = JsValue::String(text.encode_utf16().collect());
    let parsed = valibot::safe_parse(schema, input);
    if parsed.success {
        Ok(parsed.output)
    } else {
        let issues = parsed.issues.unwrap_or_default();
        Err(summarize(&issues))
    }
}

/// `decodeRevision(bytes)` of `storage.ts`: the text decoded, validated and decoded tags.
pub fn decode_revision_text(text: &str) -> Result<JsValue, LibraryError> {
    parse_text(&revision_text_schema(), text).map_err(|summary| {
        LibraryError::plain(format!("Invalid component library revision: {summary}"))
    })
}

/// `decodeLatest(bytes)` of `storage.ts`.
pub fn decode_latest_text(text: &str) -> Result<JsValue, LibraryError> {
    parse_text(&latest_manifest_text_schema(), text)
        .map_err(|_| LibraryError::plain("Invalid component library manifest"))
}
