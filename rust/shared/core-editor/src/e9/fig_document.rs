//! The `.fig` document reader operation of the E9 driver (`rust/parity/core-engine/e9/
//! fig-document.ts`): `createArchiveDocumentReader` over a file, its pages, binding diagnostics,
//! dependency closure, prepared records, page reads and component plan, on `rust/shared/
//! fig-document`. Records and occurrences cross as short hashes.

use fig_document::reader::{Occurrence, Reader};
use fig_graph::interpret::Tree;
use fig_kiwi::canvas::parse_fig_buffer;
use js_json::Json;
use js_value::{JsObject, JsValue};
use serde_json::Value;
use sg_script::Op;
use sg_script::read::{field, invalid};

use crate::R;

use super::fig_io::{file_of, object, script_error, short_hash};

/// A record as the marker value the reader works on.
fn record_value(value: &JsValue) -> R<Value> {
    let text = pen::encode(value);
    let mut reader = serde_json::Deserializer::from_str(&text);
    reader.disable_recursion_limit();
    let parsed =
        <Value as serde::Deserialize>::deserialize(&mut reader).map_err(|e| e.to_string())?;
    reader.end().map_err(|e| e.to_string())?;
    Ok(parsed)
}

/// An error as `String(error)` shows it: a `Name: message` text keeps its name.
fn error_text(error: fig_graph::interpret::E) -> String {
    let text = error.text();
    let named = text.split_once(": ").is_some_and(|(name, _)| {
        name.ends_with("Error") && name.chars().all(char::is_alphanumeric)
    });
    if named { text } else { script_error(text) }
}

/// A marker value as a `JsValue` again, to hash it as `fig-io.ts` hashes.
fn js_of(value: &Value) -> R<JsValue> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    js_value::from_marker_json(&text)
}

fn hash(value: &Value) -> R<JsValue> {
    Ok(JsValue::string(&short_hash(&js_of(value)?)))
}

fn strings(items: &[String]) -> JsValue {
    JsValue::Array(items.iter().map(|s| JsValue::string(s)).collect())
}

fn optional_page_ids(op: Op<'_>) -> R<Option<Vec<String>>> {
    match field(op, "pageIds") {
        None => Ok(None),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(String::from_utf16_lossy(units)),
                _ => Err(invalid("\"pageIds\" must be a list of strings")),
            })
            .collect::<R<Vec<_>>>()
            .map(Some),
        Some(_) => Err(invalid("\"pageIds\" must be a list of strings")),
    }
}

fn tree_hash(trees: &[Tree], at: usize) -> R<JsValue> {
    hash(&trees[at].arena.to_json(trees[at].root))
}

fn read_document(op: Op<'_>) -> R<String> {
    let bytes = file_of(op)?;
    let page_ids = optional_page_ids(op)?;
    let parsed = parse_fig_buffer(&bytes, None).map_err(script_error)?;
    let mut records = Vec::new();
    for record in &parsed.canvas.node_changes {
        records.push(record_value(&record.to_js())?);
    }
    let count = records.len();
    let mut reader = Reader::open(records).map_err(error_text)?;
    let scoped = reader.scope(page_ids.as_deref()).map_err(error_text)?;
    let mut result = JsObject::new();
    result.insert("recordCount", JsValue::Number(count as f64));
    result.insert(
        "pages",
        JsValue::Array(
            scoped
                .pages
                .iter()
                .map(|page| {
                    JsValue::Object(object([
                        ("id", JsValue::string(&page.id)),
                        ("name", JsValue::string(&page.name)),
                        (
                            "position",
                            page.position
                                .as_ref()
                                .map_or(JsValue::Null, |p| JsValue::string(p)),
                        ),
                        ("internalOnly", JsValue::Bool(page.internal_only)),
                    ]))
                })
                .collect(),
        ),
    );
    result.insert(
        "bindingDiagnostics",
        JsValue::Array(
            reader
                .binding_diagnostics
                .iter()
                .map(|d| js_of(&d.to_json()))
                .collect::<R<Vec<_>>>()?,
        ),
    );
    let closure = &scoped.closure;
    result.insert(
        "closure",
        JsValue::Object(object([
            ("contentIds", strings(&closure.content_ids.items)),
            ("ancestorIds", strings(&closure.ancestor_ids.items)),
            ("missingIds", strings(&closure.missing_ids.items)),
            (
                "missingComponentIds",
                strings(&closure.missing_component_ids.items),
            ),
            (
                "missingSlotContentIds",
                strings(&closure.missing_slot_content_ids.items),
            ),
            (
                "externalPreferredKeys",
                strings(&closure.external_preferred_keys.items),
            ),
        ])),
    );
    let live = reader.len();
    let mut document = JsValue::Null;
    for at in 0..live {
        if fig_graph::interpret::val::str_of(fig_graph::interpret::val::get(
            reader.original(at),
            "type",
        )) == Some("DOCUMENT")
        {
            document = reader.whole(at).map_or_else(
                |e| JsValue::string(&error_text(e)),
                |w| hash(&w).unwrap_or(JsValue::Null),
            );
            break;
        }
    }
    result.insert("documentRecord", document);
    let kinds: Vec<bool> = (0..live)
        .map(|at| {
            matches!(
                fig_graph::interpret::val::str_of(fig_graph::interpret::val::get(
                    reader.original(at),
                    "type"
                )),
                Some("VARIABLE" | "VARIABLE_SET")
            )
        })
        .collect();
    let mut hashes = |only_resources: bool| -> R<JsValue> {
        let mut out = Vec::new();
        for (at, is_resource) in kinds.iter().enumerate() {
            if only_resources && !is_resource {
                continue;
            }
            match reader.whole(at) {
                Ok(whole) => out.push(hash(&whole)?),
                Err(e) => return Ok(JsValue::string(&error_text(e))),
            }
        }
        Ok(JsValue::Array(out))
    };
    let resources = hashes(true)?;
    let source_records = hashes(false)?;
    result.insert("resources", resources);
    result.insert("sourceRecords", source_records);
    let mut trees: Vec<Tree> = Vec::new();
    let mut reads = Vec::new();
    let mut roots = Vec::new();
    for page in &scoped.pages {
        let entry = match reader.read_page(&scoped, &page.id) {
            Ok(tree) => {
                trees.push(tree);
                let at = trees.len() - 1;
                if !page.internal_only {
                    roots.push(Occurrence {
                        tree: at,
                        node: trees[at].root,
                    });
                }
                tree_hash(&trees, at)?
            }
            Err(e) => JsValue::string(&error_text(e)),
        };
        reads.push(JsValue::Object(object([
            ("id", JsValue::string(&page.id)),
            ("occurrence", entry),
        ])));
    }
    result.insert("pageReads", JsValue::Array(reads));
    let plan = match reader.plan_components(&scoped, &mut trees, &roots) {
        Ok(list) => {
            let mut out = Vec::new();
            for item in &list {
                out.push(JsValue::Object(object([
                    ("sourceId", JsValue::string(&item.source_id)),
                    ("parentSourceId", JsValue::string(&item.parent_source_id)),
                    ("pageSourceId", JsValue::string(&item.page_source_id)),
                    (
                        "occurrence",
                        hash(
                            &trees[item.occurrence.tree]
                                .arena
                                .to_json(item.occurrence.node),
                        )?,
                    ),
                ])));
            }
            JsValue::Array(out)
        }
        Err(e) => JsValue::string(&error_text(e)),
    };
    result.insert("components", plan);
    Ok(pen::encode(&JsValue::Object(result)))
}

/// The `.fig` document operations; `None` for any other op name.
pub fn ops(name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "figDocumentRead" => Some(read_document(op)),
        _ => None,
    }
}
