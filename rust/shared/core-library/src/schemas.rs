//! `library/schema.ts`: the stored revision and summary shapes a catalog validates before
//! reading. Parse results carry `success` and the output value; issue text stays Valibot's.

use js_value::{JsObject, JsValue};
use valibot::{
    Item, Schema, array, check, is, literal, loose_object, min_value, nullable, object, optional,
    picklist_str, pipe, record, safe_parse, string, tuple, unknown,
};

use crate::stored::decode_stored_value;

fn bytes_schema() -> Schema {
    pipe(
        unknown(),
        [Item::Action(check(|value: &JsValue| {
            matches!(value, JsValue::Bytes(_) | JsValue::Buffer(_))
        }))],
    )
}

fn node_schema() -> Schema {
    let shape = loose_object(vec![
        ("id", string()),
        ("type", string()),
        ("parentId", nullable(string())),
        ("childIds", array(string())),
        ("source", loose_object(vec![("id", nullable(string()))])),
    ]);
    pipe(
        unknown(),
        [Item::Action(check(move |value: &JsValue| {
            is(&shape, value)
        }))],
    )
}

fn variable_schema() -> Schema {
    loose_object(vec![
        ("id", string()),
        ("collectionId", string()),
        ("valuesByMode", record(string(), unknown())),
    ])
}

fn collection_schema() -> Schema {
    loose_object(vec![
        ("id", string()),
        ("modes", array(unknown())),
        ("variableIds", array(string())),
    ])
}

fn asset_descriptor_schema() -> Schema {
    object(vec![
        ("key", string()),
        ("type", picklist_str(["COMPONENT", "COMPONENT_SET"])),
        ("name", string()),
        ("description", string()),
        ("sourceNodeId", string()),
        ("contentHash", string()),
        ("thumbnail", optional(bytes_schema())),
    ])
}

/// `serializedLibraryRevisionSchema`.
pub fn serialized_revision_schema() -> Schema {
    object(vec![
        (
            "manifest",
            object(vec![
                ("schemaVersion", literal(JsValue::Number(1.0))),
                ("libraryId", string()),
                ("name", string()),
                ("revisionId", string()),
                ("previousRevisionId", nullable(string())),
                ("publishedAt", string()),
                ("description", string()),
                ("assets", array(asset_descriptor_schema())),
            ]),
        ),
        (
            "graph",
            object(vec![
                ("rootId", string()),
                ("nodes", array(tuple(vec![string(), node_schema()]))),
                ("images", array(tuple(vec![string(), bytes_schema()]))),
                ("variables", array(tuple(vec![string(), variable_schema()]))),
                (
                    "variableCollections",
                    array(tuple(vec![string(), collection_schema()])),
                ),
                ("activeMode", array(tuple(vec![string(), string()]))),
                ("documentColorSpace", picklist_str(["srgb", "display-p3"])),
            ]),
        ),
    ])
}

/// `librarySummarySchema`.
pub fn summary_schema() -> Schema {
    object(vec![
        ("libraryId", string()),
        ("name", string()),
        ("latestRevisionId", string()),
        ("publishedAt", string()),
        (
            "assetCount",
            pipe(
                valibot::number(),
                [
                    Item::Action(check(|value: &JsValue| {
                        matches!(value, JsValue::Number(n)
                            if n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
                    })),
                    Item::Action(min_value(0.0)),
                ],
            ),
        ),
    ])
}

/// `storedLibraryLatestManifestSchema`.
pub fn latest_manifest_schema() -> Schema {
    object(vec![
        ("schemaVersion", literal(JsValue::Number(1.0))),
        ("summary", summary_schema()),
    ])
}

fn result(value: &JsValue) -> JsValue {
    let parsed = safe_parse(&serialized_revision_schema(), value.clone());
    let mut out = JsObject::new();
    out.insert("success", JsValue::Bool(parsed.success));
    if parsed.success {
        out.insert("output", parsed.output);
    }
    JsValue::Object(out)
}

/// `v.safeParse(storedLibraryRevisionSchema, value)`: decode the stored tags, then the shape.
pub fn parse_stored_revision(value: &JsValue) -> Result<JsValue, String> {
    let decoded = decode_stored_value(value)?;
    Ok(result(&decoded))
}

pub fn parse_summary(value: &JsValue) -> JsValue {
    let parsed = safe_parse(&summary_schema(), value.clone());
    let mut out = JsObject::new();
    out.insert("success", JsValue::Bool(parsed.success));
    if parsed.success {
        out.insert("output", parsed.output);
    }
    JsValue::Object(out)
}

pub fn parse_latest_manifest(value: &JsValue) -> JsValue {
    let parsed = safe_parse(&latest_manifest_schema(), value.clone());
    let mut out = JsObject::new();
    out.insert("success", JsValue::Bool(parsed.success));
    if parsed.success {
        out.insert("output", parsed.output);
    }
    JsValue::Object(out)
}
