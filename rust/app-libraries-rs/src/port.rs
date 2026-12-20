//! The Rust port of `rust/parity/app-libraries/driver.ts`: the same JSON script on
//! `rust/shared/app-libraries` and `rust/shared/core-editor`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use app_libraries::LibraryError;
use app_libraries::active_storage::{
    active_storage_library_catalog, restore_library_catalog_source,
};
use app_libraries::catalog::{LibraryCatalog, MemoryCatalog, PublishInput, create_revision};
use app_libraries::catalog_local::LocalLibraryCatalog;
use app_libraries::catalog_routed::{RoutedLibraryCatalog, cache_until_rejection};
use app_libraries::catalog_storage::{
    LibraryObjectStore, ObjectSummary, ObjectValue, PutOptions, StorageLibraryCatalog,
};
use app_libraries::preferences::{
    CatalogSource, read_library_catalog_source, read_library_priority,
    write_library_catalog_source, write_library_priority,
};
use app_libraries::relink::{
    LibraryInstanceUpdate, LibraryRelinkPlan, Materializer, find_missing_libraries,
    plan_library_relink, plan_relinked_instances, relink_missing_library, unless_missing,
};
use app_libraries::revision::{Revision, Summary};
use app_libraries::service::{
    InsertComponentInput, LibraryService, ListComponentsInput, PublishParams, PublishSelectedInput,
};
use app_libraries::store::{Clock, MemoryStringStore, SharedStore};
use app_libraries::ui::{LibraryReviewRequest, LibraryReviewState, PublishDialogState};
use app_libraries::update_groups::{
    LibraryAssetUpdateGroup, page_id_for_node, scope_library_update_groups,
};
use app_libraries::util::{js_str, js_string, node_kind, own, string_value};
use core_editor::Editor;
use js_value::{JsObject, JsValue};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, Record, decode_node_patch};

const FIXED_NOW: &str = "2026-06-01T00:00:00.000Z";

enum PErr {
    Op(String),
    Lib(LibraryError),
}

impl From<LibraryError> for PErr {
    fn from(error: LibraryError) -> Self {
        Self::Lib(error)
    }
}

type R<T> = Result<T, PErr>;

fn invalid<T>(message: impl Into<String>) -> R<T> {
    Err(PErr::Op(message.into()))
}

fn lib<T>(result: Result<T, LibraryError>) -> R<T> {
    result.map_err(PErr::Lib)
}

fn from_js<T>(result: Result<T, String>) -> R<T> {
    result.map_err(|error| PErr::Lib(LibraryError::from_js_error(error)))
}

fn obj(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(key, value);
    }
    JsValue::Object(object)
}

fn str_val(text: &str) -> JsValue {
    string_value(text)
}

fn arr(items: Vec<JsValue>) -> JsValue {
    JsValue::Array(items)
}

fn opt_text(value: &JsValue, key: &str) -> R<Option<String>> {
    match own(value, key) {
        None => Ok(None),
        Some(JsValue::Undefined) | Some(JsValue::Null) => Ok(None),
        Some(JsValue::String(units)) => Ok(Some(String::from_utf16_lossy(&units))),
        Some(_) => invalid(format!("\"{key}\" must be a string")),
    }
}

fn required_text(value: &JsValue, key: &str) -> R<String> {
    match own(value, key) {
        Some(JsValue::String(units)) => Ok(String::from_utf16_lossy(&units)),
        _ => invalid(format!("\"{key}\" must be a string")),
    }
}

fn bool_field(value: &JsValue, key: &str, fallback: Option<bool>) -> R<bool> {
    match own(value, key) {
        None | Some(JsValue::Undefined) => match fallback {
            Some(default) => Ok(default),
            None => invalid(format!("\"{key}\" must be a boolean")),
        },
        Some(JsValue::Bool(flag)) => Ok(flag),
        Some(_) => invalid(format!("\"{key}\" must be a boolean")),
    }
}

fn text_list(value: &JsValue, key: &str) -> R<Vec<String>> {
    let Some(JsValue::Array(items)) = own(value, key) else {
        return invalid(format!("\"{key}\" must be a list of strings"));
    };
    items
        .into_iter()
        .map(|item| match item {
            JsValue::String(units) => Ok(String::from_utf16_lossy(&units)),
            _ => invalid(format!("\"{key}\" must be a list of strings")),
        })
        .collect()
}

fn opt_text_list(value: &JsValue, key: &str) -> R<Option<Vec<String>>> {
    if own(value, key).is_none() {
        Ok(None)
    } else {
        text_list(value, key).map(Some)
    }
}

fn number_value(value: &JsValue, key: &str) -> R<f64> {
    match value {
        JsValue::Number(number) => Ok(*number),
        JsValue::Object(object) => {
            let entries: Vec<(&[u16], &JsValue)> = object.iter().collect();
            let [(units, JsValue::String(text))] = entries.as_slice() else {
                return invalid(format!("\"{key}\" must be a number"));
            };
            if String::from_utf16_lossy(units) != "$num" {
                return invalid(format!("\"{key}\" must be a number"));
            }
            match String::from_utf16_lossy(text).as_str() {
                "NaN" => Ok(f64::NAN),
                "Infinity" => Ok(f64::INFINITY),
                "-Infinity" => Ok(f64::NEG_INFINITY),
                "-0" => Ok(-0.0),
                _ => invalid(format!("\"{key}\" must be a number")),
            }
        }
        _ => invalid(format!("\"{key}\" must be a number")),
    }
}

fn number_arg(value: &JsValue, key: &str) -> R<f64> {
    let Some(inner) = own(value, key) else {
        return invalid(format!("\"{key}\" must be a number"));
    };
    number_value(&inner, key)
}

fn opt_number_arg(value: &JsValue, key: &str) -> R<Option<f64>> {
    if own(value, key).is_none() {
        Ok(None)
    } else {
        number_arg(value, key).map(Some)
    }
}

fn object_field(value: &JsValue, key: &str) -> R<JsValue> {
    match own(value, key) {
        Some(JsValue::Object(inner)) => Ok(JsValue::Object(inner)),
        _ => invalid(format!("\"{key}\" must be an object")),
    }
}

fn status(message: &str, class: &str) -> String {
    js_value::to_marker_json(&obj(vec![
        ("error", str_val(message)),
        ("error_type", str_val(class)),
    ]))
}

fn error_output(error: &PErr) -> String {
    match error {
        PErr::Op(message) => status(message, "InvalidOp"),
        PErr::Lib(error) => status(&error.message(), error.class_name()),
    }
}

fn invalid_script() -> String {
    status("invalid script", "SyntaxError")
}

fn raw_json_value(json: &js_json::Json) -> JsValue {
    match json {
        js_json::Json::Null => JsValue::Null,
        js_json::Json::Bool(flag) => JsValue::Bool(*flag),
        js_json::Json::Num(number) => JsValue::Number(*number),
        js_json::Json::Str(units) => JsValue::String(units.clone()),
        js_json::Json::Arr(items) => JsValue::Array(items.iter().map(raw_json_value).collect()),
        js_json::Json::Obj(entries) => {
            let mut object = js_value::JsObject::new();
            for (key, item) in entries {
                object.insert(&String::from_utf16_lossy(key), raw_json_value(item));
            }
            JsValue::Object(object)
        }
    }
}

// --- the in-memory storage harness (`MemoryObjects`) ------------------------------------------

struct MemoryObjects {
    values: Vec<(String, Vec<u8>)>,
    etags: Vec<(String, String)>,
    version: u64,
    fail: Option<String>,
    stale_etags: bool,
    has_get_object_value: bool,
}

impl MemoryObjects {
    fn new() -> Self {
        Self {
            values: Vec::new(),
            etags: Vec::new(),
            version: 0,
            fail: None,
            stale_etags: false,
            has_get_object_value: true,
        }
    }

    fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, LibraryError> {
        if let Some(message) = &self.fail {
            return Err(LibraryError::plain(message.clone()));
        }
        Ok(self
            .values
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.clone()))
    }

    fn etag(&self, key: &str) -> Option<String> {
        self.etags
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, etag)| etag.clone())
    }

    fn set_value(&mut self, key: &str, bytes: Vec<u8>) {
        if let Some((_, value)) = self.values.iter_mut().find(|(k, _)| k == key) {
            *value = bytes;
        } else {
            self.values.push((key.to_owned(), bytes));
        }
    }

    fn set_etag(&mut self, key: &str, etag: String) {
        if let Some((_, value)) = self.etags.iter_mut().find(|(k, _)| k == key) {
            *value = etag;
        } else {
            self.etags.push((key.to_owned(), etag));
        }
    }

    fn put_bytes(
        &mut self,
        key: &str,
        bytes: &[u8],
        options: Option<&PutOptions>,
    ) -> Result<(), LibraryError> {
        if let Some(message) = &self.fail {
            return Err(LibraryError::plain(message.clone()));
        }
        let current = self.etag(key);
        if let Some(options) = options {
            if options.if_none_match.as_deref() == Some("*") && current.is_some() {
                return Err(LibraryError::plain("revision conflict"));
            }
            if let Some(if_match) = &options.if_match
                && current.as_ref() != Some(if_match)
            {
                return Err(LibraryError::plain("revision conflict"));
            }
        }
        self.set_value(key, bytes.to_vec());
        self.version += 1;
        let etag = format!("etag-{}", self.version);
        self.set_etag(key, etag);
        Ok(())
    }
}

struct SharedObjects(Rc<RefCell<MemoryObjects>>);

impl LibraryObjectStore for SharedObjects {
    fn get_object(&self, key: &str) -> Result<Option<Vec<u8>>, LibraryError> {
        self.0.borrow().get_bytes(key)
    }

    fn get_object_value(&self, key: &str) -> Option<Result<ObjectValue, LibraryError>> {
        let inner = self.0.borrow();
        if !inner.has_get_object_value {
            return None;
        }
        let result = (|| {
            let bytes = inner.get_bytes(key)?;
            let etag = if inner.stale_etags {
                None
            } else {
                inner.etag(key)
            };
            Ok(ObjectValue { bytes, etag })
        })();
        Some(result)
    }

    fn put_object(
        &mut self,
        key: &str,
        bytes: &[u8],
        _content_type: &str,
        options: Option<&PutOptions>,
    ) -> Result<(), LibraryError> {
        self.0.borrow_mut().put_bytes(key, bytes, options)
    }

    fn list_objects(&self, prefix: &str) -> Result<Vec<ObjectSummary>, LibraryError> {
        let inner = self.0.borrow();
        if let Some(message) = &inner.fail {
            return Err(LibraryError::plain(message.clone()));
        }
        Ok(inner
            .values
            .iter()
            .filter(|(key, _)| key.starts_with(prefix))
            .map(|(key, value)| ObjectSummary {
                key: key.clone(),
                size: value.len(),
                etag: None,
            })
            .collect())
    }
}

// --- named catalogs --------------------------------------------------------------------------

enum NamedCatalog {
    Local(LocalLibraryCatalog),
    Storage(StorageLibraryCatalog),
    Memory(MemoryCatalog),
    Routed(RoutedLibraryCatalog),
}

impl NamedCatalog {
    fn catalog_mut(&mut self) -> &mut dyn LibraryCatalog {
        match self {
            Self::Local(catalog) => catalog,
            Self::Storage(catalog) => catalog,
            Self::Memory(catalog) => catalog,
            Self::Routed(catalog) => catalog,
        }
    }
}

struct BorrowedCatalog(Rc<RefCell<NamedCatalog>>);

impl LibraryCatalog for BorrowedCatalog {
    fn list_libraries(&mut self) -> Result<Vec<Summary>, LibraryError> {
        self.0.borrow_mut().catalog_mut().list_libraries()
    }

    fn get_revision(
        &mut self,
        library_id: &str,
        revision_id: Option<&str>,
    ) -> Result<Revision, LibraryError> {
        self.0
            .borrow_mut()
            .catalog_mut()
            .get_revision(library_id, revision_id)
    }

    fn publish_revision(&mut self, input: &PublishInput<'_>) -> Result<Revision, LibraryError> {
        self.0.borrow_mut().catalog_mut().publish_revision(input)
    }
}

struct Ctx {
    graph: Graph,
    editor: Editor,
    store: SharedStore,
    local_stores: HashMap<String, SharedStore>,
    revisions: HashMap<String, Rc<Revision>>,
    catalogs: HashMap<String, Rc<RefCell<NamedCatalog>>>,
    stores: HashMap<String, Rc<RefCell<MemoryObjects>>>,
    services: HashMap<String, Rc<RefCell<LibraryService>>>,
    plans: HashMap<String, (LibraryRelinkPlan, String)>,
    groups: HashMap<String, Vec<LibraryAssetUpdateGroup>>,
    cache_slots: HashMap<String, Option<JsValue>>,
    review: LibraryReviewState,
    publish_dialog: PublishDialogState,
    source_counter: Rc<RefCell<u64>>,
    storage_complete: bool,
    storage_provider_available: bool,
    storage_objects: Option<String>,
}

fn fresh_graph(counter: &Rc<RefCell<u64>>) -> Result<Graph, String> {
    let c = Rc::clone(counter);
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        let mut n = c.borrow_mut();
        *n += 1;
        format!("0:{n}")
    }));
    Graph::new(ids)
}

/// `SceneGraph.createNode`/`updateNode` ignore unknown top-level override keys, while the typed
/// patch decoder rejects them; drop those keys before decoding.
fn lenient_node_patch(value: &JsValue) -> R<scene_graph::types::NodePatch> {
    let mut current = value.clone();
    loop {
        let json = js_value::to_marker_json(&current);
        match decode_node_patch(&json) {
            Ok(patch) => return Ok(patch),
            Err(error) => {
                let unknown = error
                    .strip_prefix("InvalidField: ")
                    .and_then(|rest| rest.strip_suffix(": unknown field"))
                    .filter(|key| !key.contains('.') && !key.contains('['));
                if let (Some(key), JsValue::Object(mut object)) = (unknown, current) {
                    if object.remove(key).is_some() {
                        current = JsValue::Object(object);
                        continue;
                    }
                    return Err(PErr::Lib(LibraryError::from_js_error(error)));
                }
                return Err(PErr::Lib(LibraryError::from_js_error(error)));
            }
        }
    }
}

fn create_node_with(
    graph: &mut Graph,
    kind: &str,
    parent: &JsString,
    overrides: &JsValue,
) -> R<JsString> {
    let patch = lenient_node_patch(overrides)?;
    from_js(graph.create_node(kind, parent, &patch))
}

fn build_source_graph(ctx: &Ctx, assets: &JsValue) -> R<Graph> {
    let JsValue::Array(items) = assets else {
        return invalid("\"assets\" must be a list");
    };
    let mut graph = from_js(fresh_graph(&ctx.source_counter))?;
    let page = graph.get_pages(false).first().cloned().unwrap_or_default();
    for asset in items {
        let variants = own(asset, "variants");
        if let Some(JsValue::Array(variants)) = variants {
            let name = required_text(asset, "name")?;
            let key = required_text(asset, "key")?;
            let set = create_node_with(
                &mut graph,
                "COMPONENT_SET",
                &page,
                &obj(vec![
                    ("name", str_val(&name)),
                    ("componentKey", str_val(&key)),
                ]),
            )?;
            for (index, variant) in variants.iter().enumerate() {
                let variant_name = required_text(variant, "name")?;
                let values = match own(variant, "values") {
                    Some(value @ JsValue::Object(_)) => value,
                    _ => JsValue::Object(JsObject::new()),
                };
                let y = index as f64 * 50.0;
                create_node_with(
                    &mut graph,
                    "COMPONENT",
                    &set,
                    &obj(vec![
                        ("name", str_val(&variant_name)),
                        ("y", JsValue::Number(y)),
                        ("componentPropertyValues", values),
                    ]),
                )?;
            }
        } else {
            let name = required_text(asset, "name")?;
            let key = required_text(asset, "key")?;
            let mut entries: Vec<(&str, JsValue)> =
                vec![("name", str_val(&name)), ("componentKey", str_val(&key))];
            if let Some(width) = own(asset, "width") {
                entries.push(("width", JsValue::Number(number_value(&width, "width")?)));
            }
            if let Some(height) = own(asset, "height") {
                entries.push(("height", JsValue::Number(number_value(&height, "height")?)));
            }
            create_node_with(&mut graph, "COMPONENT", &page, &obj(entries))?;
        }
    }
    Ok(graph)
}

fn publish_fixture_input<'a>(op: &'a JsValue, graph: &'a Graph) -> R<PublishFixture<'a>> {
    let library_id = required_text(op, "libraryId")?;
    let name = opt_text(op, "name")?.unwrap_or_else(|| library_id.clone());
    let description = opt_text(op, "description")?;
    let previous_revision_id = opt_text(op, "previousRevisionId")?;
    let published_at = opt_text(op, "publishedAt")?.unwrap_or_else(|| FIXED_NOW.to_owned());
    let asset_node_ids = opt_text_list(op, "assetNodeIds")?;
    Ok(PublishFixture {
        library_id,
        name,
        description,
        previous_revision_id,
        published_at,
        asset_node_ids,
        graph,
    })
}

struct PublishFixture<'a> {
    library_id: String,
    name: String,
    description: Option<String>,
    previous_revision_id: Option<String>,
    published_at: String,
    asset_node_ids: Option<Vec<String>>,
    graph: &'a Graph,
}

impl PublishFixture<'_> {
    fn input(&self) -> PublishInput<'_> {
        PublishInput {
            library_id: &self.library_id,
            name: &self.name,
            graph: self.graph,
            description: self.description.as_deref(),
            previous_revision_id: self.previous_revision_id.as_deref(),
            asset_node_ids: self.asset_node_ids.as_deref(),
            published_at: Some(&self.published_at),
        }
    }
}

// --- output normalization --------------------------------------------------------------------

fn normalize_asset(asset: &JsValue) -> JsValue {
    let mut out = asset.clone();
    if let JsValue::Object(object) = &mut out
        && object.get("sourceNodeId").is_some()
    {
        let key = app_libraries::util::text_or_empty(asset, "key");
        object.insert("sourceNodeId", str_val(&format!("asset:{key}")));
    }
    out
}

fn normalize_change(change: &JsValue) -> JsValue {
    let mut entries: Vec<(&str, JsValue)> =
        vec![("kind", own(change, "kind").unwrap_or_else(|| str_val("")))];
    if let Some(previous) = own(change, "previous") {
        entries.push(("previous", normalize_asset(&previous)));
    }
    if let Some(asset) = own(change, "asset") {
        entries.push(("asset", normalize_asset(&asset)));
    }
    obj(entries)
}

fn normalize_manifest(manifest: &JsValue) -> JsValue {
    let mut out = manifest.clone();
    if let JsValue::Object(object) = &mut out
        && let Some(JsValue::Array(assets)) = object.get("assets").cloned()
    {
        object.insert(
            "assets",
            JsValue::Array(assets.iter().map(normalize_asset).collect()),
        );
    }
    out
}

fn normalize_update(update: &JsValue) -> JsValue {
    let mut out = update.clone();
    if let JsValue::Object(object) = &mut out
        && let Some(JsValue::Array(changes)) = object.get("changes").cloned()
    {
        object.insert(
            "changes",
            JsValue::Array(changes.iter().map(normalize_change).collect()),
        );
    }
    out
}

fn asset_values(asset: &JsValue) -> JsValue {
    normalize_asset(asset)
}

// --- context helpers -------------------------------------------------------------------------

fn catalog_by_name(ctx: &Ctx, name: &str) -> R<Rc<RefCell<NamedCatalog>>> {
    ctx.catalogs
        .get(name)
        .cloned()
        .ok_or_else(|| PErr::Op(format!("no catalog {name}")))
}

fn service_by_name(ctx: &Ctx, name: &str) -> R<Rc<RefCell<LibraryService>>> {
    ctx.services
        .get(name)
        .cloned()
        .ok_or_else(|| PErr::Op(format!("no service {name}")))
}

fn revision_by_name(ctx: &Ctx, name: &str) -> R<Rc<Revision>> {
    ctx.revisions
        .get(name)
        .cloned()
        .ok_or_else(|| PErr::Op(format!("no revision {name}")))
}

fn groups_from_value(ctx: &Ctx, value: &JsValue) -> R<Vec<LibraryAssetUpdateGroup>> {
    if let JsValue::String(units) = value {
        let name = String::from_utf16_lossy(units);
        return ctx
            .groups
            .get(&name)
            .cloned()
            .ok_or_else(|| PErr::Op(format!("no groups {name}")));
    }
    let JsValue::Array(items) = value else {
        return invalid("\"groups\" must be a list");
    };
    items
        .iter()
        .map(|group| {
            let instance_ids = match own(group, "instanceIds") {
                Some(JsValue::Array(ids)) => ids
                    .iter()
                    .map(|id| match id {
                        JsValue::String(units) => Ok(String::from_utf16_lossy(units)),
                        _ => invalid("\"groups\" must be a list"),
                    })
                    .collect::<R<Vec<_>>>()?,
                _ => return invalid("\"groups\" must be a list"),
            };
            let number = |key: &str| -> R<f64> {
                match own(group, key) {
                    Some(JsValue::Number(n)) => Ok(n),
                    _ => invalid("\"groups\" must be a list"),
                }
            };
            let count = |n: f64| -> usize {
                if n.is_finite() && n >= 0.0 {
                    n as usize
                } else {
                    0
                }
            };
            Ok(LibraryAssetUpdateGroup {
                library_id: app_libraries::util::text_or_empty(group, "libraryId"),
                asset_key: app_libraries::util::text_or_empty(group, "assetKey"),
                name: app_libraries::util::text_or_empty(group, "name"),
                instance_ids,
                current_page_count: count(number("currentPageCount")?),
                all_pages_count: count(number("allPagesCount")?),
            })
        })
        .collect()
}

fn groups_value(groups: &[LibraryAssetUpdateGroup]) -> JsValue {
    arr(groups
        .iter()
        .map(LibraryAssetUpdateGroup::to_value)
        .collect())
}

fn local_store(ctx: &mut Ctx, database_name: &str) -> SharedStore {
    if let Some(store) = ctx.local_stores.get(database_name) {
        return store.clone();
    }
    let store = MemoryStringStore::shared();
    ctx.local_stores
        .insert(database_name.to_owned(), store.clone());
    store
}

fn graph_state(ctx: &Ctx) -> JsValue {
    let nodes: Vec<JsValue> = ctx
        .graph
        .nodes()
        .map(|node| {
            let id = node
                .id
                .value()
                .cloned()
                .map_or(JsValue::Null, |id| js_string(&id));
            let kind = str_val(node_kind(node));
            let name = node
                .name
                .value()
                .cloned()
                .map_or(JsValue::Null, |name| js_string(&name));
            let parent_id = node
                .parent_id
                .value()
                .cloned()
                .flatten()
                .map_or(JsValue::Null, |id| js_string(&id));
            let width = node
                .width
                .value()
                .copied()
                .map_or(JsValue::Null, JsValue::Number);
            let height = node
                .height
                .value()
                .copied()
                .map_or(JsValue::Null, JsValue::Number);
            let x = node
                .x
                .value()
                .copied()
                .map_or(JsValue::Null, JsValue::Number);
            let y = node
                .y
                .value()
                .copied()
                .map_or(JsValue::Null, JsValue::Number);
            let component_id = node
                .component_id
                .value()
                .cloned()
                .flatten()
                .map_or(JsValue::Null, |id| js_string(&id));
            let component_key = node
                .component_key
                .value()
                .cloned()
                .flatten()
                .map_or(JsValue::Null, |key| js_string(&key));
            let library_source = match core_library::util::library_source(node) {
                Some(source) => obj(vec![
                    ("libraryId", js_string(&source.identity.library_id)),
                    ("revisionId", js_string(&source.identity.revision_id)),
                    ("assetKey", js_string(&source.identity.asset_key)),
                    ("readOnly", JsValue::Bool(source.read_only)),
                ]),
                None => JsValue::Null,
            };
            let text = node
                .text
                .value()
                .cloned()
                .map_or(JsValue::Null, |text| js_string(&text));
            obj(vec![
                ("id", id),
                ("type", kind),
                ("name", name),
                ("parentId", parent_id),
                ("width", width),
                ("height", height),
                ("x", x),
                ("y", y),
                ("componentId", component_id),
                ("componentKey", component_key),
                ("librarySource", library_source),
                ("text", text),
            ])
        })
        .collect();
    let enabled_libraries = arr(ctx.graph.enabled_libraries.values().cloned().collect());
    obj(vec![
        ("nodes", arr(nodes)),
        ("enabledLibraries", enabled_libraries),
        (
            "currentPageId",
            js_string(&ctx.editor.state.current_page_id),
        ),
    ])
}

fn history_state(ctx: &Ctx) -> JsValue {
    let label = |label: Option<&JsString>| label.map_or(JsValue::Null, js_string);
    obj(vec![
        ("canUndo", JsValue::Bool(ctx.editor.undo.can_undo())),
        ("canRedo", JsValue::Bool(ctx.editor.undo.can_redo())),
        ("undoLabel", label(ctx.editor.undo.undo_label())),
        ("redoLabel", label(ctx.editor.undo.redo_label())),
    ])
}

fn service_state(service: &LibraryService) -> JsValue {
    let summaries: Vec<JsValue> = service.summaries().iter().map(Summary::to_value).collect();
    let enabled_assets: Vec<JsValue> = service
        .enabled_assets()
        .iter()
        .map(|entry| {
            let mut value = entry.to_value();
            if let JsValue::Object(object) = &mut value
                && let Some(asset) = object.get("asset").cloned()
            {
                object.insert("asset", asset_values(&asset));
            }
            value
        })
        .collect();
    let updates: Vec<JsValue> = service.updates().iter().map(normalize_update).collect();
    let impacts = JsValue::Map(
        service
            .update_impacts()
            .into_iter()
            .map(|(key, value)| (str_val(&key), value))
            .collect(),
    );
    let missing: Vec<JsValue> = service
        .missing()
        .iter()
        .map(|item| item.to_value())
        .collect();
    obj(vec![
        ("catalogSource", str_val(service.catalog_source().as_str())),
        ("summaries", arr(summaries)),
        ("enabledAssets", arr(enabled_assets)),
        ("updates", arr(updates)),
        ("updateImpacts", impacts),
        ("missing", arr(missing)),
    ])
}

struct FixtureMaterializer {
    revision: Rc<Revision>,
}

impl Materializer for FixtureMaterializer {
    fn materialize(
        &mut self,
        _editor: &mut Editor,
        graph: &mut Graph,
        keys: &[String],
    ) -> Result<Vec<String>, LibraryError> {
        let existing: HashSet<JsString> = graph
            .nodes()
            .map(|node| node.id.value().cloned().unwrap_or_default())
            .collect();
        for key in keys {
            core_library::materialize::materialize_library_asset(
                graph,
                &self.revision.manifest,
                &self.revision.graph,
                key,
            )
            .map_err(LibraryError::from_js_error)?;
        }
        let mut roots = Vec::new();
        for node in graph.nodes() {
            let id = node.id.value().cloned().unwrap_or_default();
            if existing.contains(&id) {
                continue;
            }
            let include = match &node.parent_id {
                scene_graph::types::Field::Value(Some(parent_id)) if !parent_id.0.is_empty() => {
                    match graph.node(parent_id) {
                        None => true,
                        Some(parent) => {
                            let parent_id = parent.id.value().cloned().unwrap_or_default();
                            existing.contains(&parent_id)
                        }
                    }
                }
                _ => true,
            };
            if include {
                roots.push(String::from_utf16_lossy(&id.0));
            }
        }
        Ok(roots)
    }
}

fn resolve_refs(value: &JsValue, results: &[JsValue]) -> R<JsValue> {
    match value {
        JsValue::String(units) => {
            let text = String::from_utf16_lossy(units);
            let Some(rest) = text.strip_prefix("$r") else {
                return Ok(value.clone());
            };
            let (digits, field) = match rest.find('.') {
                Some(at) => (&rest[..at], Some(&rest[at + 1..])),
                None => (rest, None),
            };
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return Ok(value.clone());
            }
            if let Some(field) = field
                && (field.is_empty()
                    || !field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            {
                return Ok(value.clone());
            }
            let Ok(index) = digits.parse::<usize>() else {
                return Ok(value.clone());
            };
            if index >= results.len() {
                return invalid(format!("no result {index}"));
            }
            let base = results[index].clone();
            match field {
                None => Ok(base),
                Some(field) => Ok(own(&base, field).unwrap_or(JsValue::Undefined)),
            }
        }
        JsValue::Array(items) => items
            .iter()
            .map(|item| resolve_refs(item, results))
            .collect::<R<Vec<_>>>()
            .map(JsValue::Array),
        JsValue::Object(object) => {
            let mut out = JsObject::new();
            for (key, item) in object.iter() {
                out.insert(key, resolve_refs(item, results)?);
            }
            Ok(JsValue::Object(out))
        }
        _ => Ok(value.clone()),
    }
}

fn service_insert(ctx: &mut Ctx, op: &JsValue) -> R<JsValue> {
    let service = service_by_name(ctx, &required_text(op, "service")?)?;
    let input = object_field(op, "input")?;
    let variant_values = match own(&input, "variantValues") {
        Some(value @ JsValue::Object(_)) => {
            let JsValue::Object(object) = value else {
                return invalid("\"variantValues\" must be an object");
            };
            let mut entries = Vec::new();
            for (key, item) in object.iter() {
                let JsValue::String(units) = item else {
                    return invalid("\"variantValues\" must hold strings");
                };
                entries.push((JsString(key.to_vec()), JsString(units.clone())));
            }
            Some(Record(entries))
        }
        Some(_) => return invalid("\"variantValues\" must be an object"),
        None => None,
    };
    let insert = InsertComponentInput {
        library_id: required_text(&input, "libraryId")?,
        revision_id: opt_text(&input, "revisionId")?,
        asset_key: required_text(&input, "assetKey")?,
        parent_id: opt_text(&input, "parentId")?,
        x: opt_number_arg(&input, "x")?,
        y: opt_number_arg(&input, "y")?,
        variant_values,
    };
    let mut svc = service.borrow_mut();
    let inserted = lib(svc.insert_component(&mut ctx.editor, &mut ctx.graph, &insert))?;
    Ok(inserted.to_value())
}

fn run_op(ctx: &mut Ctx, name: &str, op: &JsValue) -> R<JsValue> {
    match name {
        "createNode" => {
            let kind = required_text(op, "type")?;
            let parent = match opt_text(op, "parent")? {
                Some(parent) => js_str(&parent),
                None => ctx
                    .graph
                    .get_pages(false)
                    .first()
                    .cloned()
                    .unwrap_or_default(),
            };
            let overrides = match own(op, "overrides") {
                Some(value @ JsValue::Object(_)) => value,
                None => JsValue::Object(JsObject::new()),
                Some(_) => return invalid("\"overrides\" must be an object"),
            };
            let id = create_node_with(&mut ctx.graph, &kind, &parent, &overrides)?;
            Ok(js_string(&id))
        }
        "updateNode" => {
            let id = js_str(&required_text(op, "id")?);
            let changes = object_field(op, "changes")?;
            let patch = lenient_node_patch(&changes)?;
            from_js(ctx.graph.update_node(&id, patch))?;
            Ok(JsValue::Undefined)
        }
        "graphState" => Ok(graph_state(ctx)),
        "historyState" => Ok(history_state(ctx)),
        "undo" => {
            from_js(ctx.editor.undo_or_redo(&mut ctx.graph, false))?;
            Ok(JsValue::Undefined)
        }
        "redo" => {
            from_js(ctx.editor.undo_or_redo(&mut ctx.graph, true))?;
            Ok(JsValue::Undefined)
        }
        "createRevision" => {
            let as_name = required_text(op, "as")?;
            let Some(assets) = own(op, "assets") else {
                return invalid("\"assets\" must be a list");
            };
            let graph = build_source_graph(ctx, &assets)?;
            let fixture = publish_fixture_input(op, &graph)?;
            let revision = lib(create_revision(&fixture.input(), FIXED_NOW))?;
            let manifest = normalize_manifest(&revision.manifest);
            ctx.revisions.insert(as_name, Rc::new(revision));
            Ok(manifest)
        }
        "memoryCatalogCreate" => {
            let as_name = required_text(op, "as")?;
            let catalog = MemoryCatalog::new(Clock::fixed(FIXED_NOW));
            ctx.catalogs.insert(
                as_name,
                Rc::new(RefCell::new(NamedCatalog::Memory(catalog))),
            );
            Ok(JsValue::Undefined)
        }
        "localCatalogCreate" => {
            let as_name = required_text(op, "as")?;
            let db_name =
                opt_text(op, "databaseName")?.unwrap_or_else(|| "pairdraw-libraries".to_owned());
            let store = local_store(ctx, &db_name);
            let catalog = LocalLibraryCatalog::new(store, Clock::fixed(FIXED_NOW));
            ctx.catalogs
                .insert(as_name, Rc::new(RefCell::new(NamedCatalog::Local(catalog))));
            Ok(JsValue::Undefined)
        }
        "storageCatalogCreate" => {
            let as_name = required_text(op, "as")?;
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let catalog =
                StorageLibraryCatalog::new(Box::new(SharedObjects(store)), Clock::fixed(FIXED_NOW));
            ctx.catalogs.insert(
                as_name,
                Rc::new(RefCell::new(NamedCatalog::Storage(catalog))),
            );
            Ok(JsValue::Undefined)
        }
        "routedCreate" => {
            let as_name = required_text(op, "as")?;
            let db_name =
                opt_text(op, "databaseName")?.unwrap_or_else(|| "pairdraw-libraries".to_owned());
            let store = local_store(ctx, &db_name);
            let local = LocalLibraryCatalog::new(store, Clock::fixed(FIXED_NOW));
            let catalog = RoutedLibraryCatalog::new(local);
            ctx.catalogs.insert(
                as_name,
                Rc::new(RefCell::new(NamedCatalog::Routed(catalog))),
            );
            Ok(JsValue::Undefined)
        }
        "objectStoreCreate" => {
            let as_name = required_text(op, "as")?;
            ctx.stores
                .insert(as_name, Rc::new(RefCell::new(MemoryObjects::new())));
            Ok(JsValue::Undefined)
        }
        "storeConfig" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let mut inner = store.borrow_mut();
            if own(op, "fail").is_some() {
                inner.fail = match own(op, "fail") {
                    Some(JsValue::Null) => None,
                    _ => Some(required_text(op, "fail")?),
                };
            }
            if own(op, "staleEtags").is_some() {
                inner.stale_etags = bool_field(op, "staleEtags", None)?;
            }
            if own(op, "hasGetObjectValue").is_some() {
                inner.has_get_object_value = bool_field(op, "hasGetObjectValue", None)?;
            }
            Ok(JsValue::Undefined)
        }
        "storePutRaw" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let key = required_text(op, "key")?;
            let text = required_text(op, "text")?;
            store.borrow_mut().set_value(&key, text.into_bytes());
            Ok(JsValue::Undefined)
        }
        "storeCorrupt" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let key = required_text(op, "key")?;
            let find = required_text(op, "find")?;
            let replace = required_text(op, "replace")?;
            let mut inner = store.borrow_mut();
            let Some((_, bytes)) = inner.values.iter_mut().find(|(k, _)| *k == key) else {
                return Ok(JsValue::Bool(false));
            };
            let before = String::from_utf8_lossy(bytes).into_owned();
            let after = before.replacen(&find, &replace, 1);
            let changed = before != after;
            *bytes = after.into_bytes();
            Ok(JsValue::Bool(changed))
        }
        "storePutRevisionRaw" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let key = format!(
                "pairdraw/libraries/{}/revisions/{}.json",
                required_text(op, "libraryId")?,
                required_text(op, "revisionId")?
            );
            let text = required_text(op, "text")?;
            store.borrow_mut().set_value(&key, text.into_bytes());
            Ok(JsValue::Undefined)
        }
        "storeCorruptRevision" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let key = format!(
                "pairdraw/libraries/{}/revisions/{}.json",
                required_text(op, "libraryId")?,
                required_text(op, "revisionId")?
            );
            let find = required_text(op, "find")?;
            let replace = required_text(op, "replace")?;
            let mut inner = store.borrow_mut();
            let Some((_, bytes)) = inner.values.iter_mut().find(|(k, _)| *k == key) else {
                return Ok(JsValue::Bool(false));
            };
            let before = String::from_utf8_lossy(bytes).into_owned();
            let after = before.replacen(&find, &replace, 1);
            let changed = before != after;
            *bytes = after.into_bytes();
            Ok(JsValue::Bool(changed))
        }
        "storePutOversizeRevision" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let key = format!(
                "pairdraw/libraries/{}/revisions/{}.json",
                required_text(op, "libraryId")?,
                required_text(op, "revisionId")?
            );
            store
                .borrow_mut()
                .set_value(&key, vec![0u8; 50 * 1024 * 1024 + 1]);
            Ok(JsValue::Undefined)
        }
        "storeObjects" => {
            let store_name = required_text(op, "store")?;
            let store = ctx
                .stores
                .get(&store_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no store".to_owned()))?;
            let inner = store.borrow();
            Ok(arr(inner
                .values
                .iter()
                .map(|(key, _)| str_val(key))
                .collect()))
        }
        "catalogList" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            let libraries = lib(catalog.borrow_mut().catalog_mut().list_libraries())?;
            Ok(arr(libraries.iter().map(Summary::to_value).collect()))
        }
        "catalogGet" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            let library_id = required_text(op, "libraryId")?;
            let revision_id = opt_text(op, "revisionId")?;
            let revision = lib(catalog
                .borrow_mut()
                .catalog_mut()
                .get_revision(&library_id, revision_id.as_deref()))?;
            Ok(normalize_manifest(&revision.manifest))
        }
        "catalogPublish" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            let Some(assets) = own(op, "assets") else {
                return invalid("\"assets\" must be a list");
            };
            let graph = build_source_graph(ctx, &assets)?;
            let fixture = publish_fixture_input(op, &graph)?;
            let revision = lib(catalog
                .borrow_mut()
                .catalog_mut()
                .publish_revision(&fixture.input()))?;
            let manifest = normalize_manifest(&revision.manifest);
            if let Some(as_name) = opt_text(op, "as")? {
                ctx.revisions.insert(as_name, Rc::new(revision));
            } else {
                drop(revision);
            }
            Ok(manifest)
        }
        "localCacheRevision" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            let revision = revision_by_name(ctx, &required_text(op, "revision")?)?;
            let update_latest = bool_field(op, "updateLatest", Some(true))?;
            let mut borrowed = catalog.borrow_mut();
            let NamedCatalog::Local(local) = &mut *borrowed else {
                return invalid("catalog is not local");
            };
            lib(local.cache_revision(&revision, update_latest))?;
            Ok(JsValue::Undefined)
        }
        "routedSource" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "routed")?)?;
            let borrowed = catalog.borrow();
            let NamedCatalog::Routed(routed) = &*borrowed else {
                return invalid("catalog is not routed");
            };
            Ok(str_val(routed.source().as_str()))
        }
        "routedUseLocal" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "routed")?)?;
            let mut borrowed = catalog.borrow_mut();
            let NamedCatalog::Routed(routed) = &mut *borrowed else {
                return invalid("catalog is not routed");
            };
            routed.use_local();
            Ok(JsValue::Undefined)
        }
        "routedUseStorage" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "routed")?)?;
            let remote = catalog_by_name(ctx, &required_text(op, "remote")?)?;
            let mut borrowed = catalog.borrow_mut();
            let NamedCatalog::Routed(routed) = &mut *borrowed else {
                return invalid("catalog is not routed");
            };
            routed.use_storage(Box::new(BorrowedCatalog(remote)));
            Ok(JsValue::Undefined)
        }
        "cacheUntilRejection" => {
            let slot_name = required_text(op, "slot")?;
            let steps = match own(op, "steps") {
                Some(JsValue::Array(items)) => items,
                _ => return invalid("\"steps\" must be a list"),
            };
            let mut out = Vec::new();
            let slot = ctx.cache_slots.entry(slot_name).or_insert(None);
            for step in steps {
                let result = match own(&step, "error") {
                    Some(JsValue::String(units)) => {
                        let message = String::from_utf16_lossy(&units);
                        cache_until_rejection(slot, || Err(LibraryError::plain(message)))
                    }
                    Some(_) => return invalid("\"error\" must be a string"),
                    None => {
                        let value = own(&step, "value").unwrap_or(JsValue::Undefined);
                        cache_until_rejection(slot, || Ok(value.clone()))
                    }
                };
                match result {
                    Ok(value) => out.push(obj(vec![("ok", value)])),
                    Err(error) => out.push(obj(vec![
                        ("error", str_val(&error.message())),
                        ("error_type", str_val(error.class_name())),
                    ])),
                }
            }
            Ok(arr(out))
        }
        "readLibraryCatalogSource" => Ok(str_val(read_library_catalog_source(&ctx.store).as_str())),
        "writeLibraryCatalogSource" => {
            let source = required_text(op, "source")?;
            let source = CatalogSource::parse(&source).unwrap_or(CatalogSource::Local);
            write_library_catalog_source(&ctx.store, source);
            Ok(JsValue::Undefined)
        }
        "readLibraryPriority" => {
            let library_id = required_text(op, "libraryId")?;
            Ok(JsValue::Number(read_library_priority(
                &ctx.store,
                &library_id,
            )))
        }
        "writeLibraryPriority" => {
            let library_id = required_text(op, "libraryId")?;
            let priority = number_arg(op, "priority")?;
            lib(write_library_priority(&ctx.store, &library_id, priority))?;
            Ok(JsValue::Undefined)
        }
        "activeStorageLibraryCatalog" => {
            ctx.storage_complete = bool_field(op, "complete", Some(false))?;
            ctx.storage_provider_available = bool_field(op, "adapterAvailable", Some(true))?;
            ctx.storage_objects = opt_text(op, "objects")?;
            if ctx.storage_complete && !ctx.storage_provider_available {
                return Err(PErr::Lib(LibraryError::plain(
                    "Storage provider is not available",
                )));
            }
            let objects = match &ctx.storage_objects {
                Some(name) if !name.is_empty() => ctx
                    .stores
                    .get(name)
                    .cloned()
                    .map(|store| Box::new(SharedObjects(store)) as Box<dyn LibraryObjectStore>),
                _ => None,
            };
            let catalog = lib(active_storage_library_catalog(
                ctx.storage_complete,
                objects,
                Clock::fixed(FIXED_NOW),
            ))?;
            if let Some(as_name) = opt_text(op, "as")? {
                ctx.catalogs.insert(
                    as_name,
                    Rc::new(RefCell::new(NamedCatalog::Storage(catalog))),
                );
            }
            Ok(str_val("StorageLibraryCatalog"))
        }
        "restoreCatalogSource" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let source =
                CatalogSource::parse(&required_text(op, "source")?).unwrap_or(CatalogSource::Local);
            let factory = own(op, "factory");
            let mut service = service.borrow_mut();
            restore_library_catalog_source(&mut service, source, || {
                let Some(factory) = factory else {
                    return Err(LibraryError::plain("no storage catalog"));
                };
                if own(&factory, "error").is_some() {
                    let message = app_libraries::util::text_or_empty(&factory, "error");
                    return Err(LibraryError::plain(message));
                }
                let name = app_libraries::util::text_or_empty(&factory, "catalog");
                let remote = catalog_by_name(ctx, &name)
                    .map_err(|_| LibraryError::plain(format!("no catalog {name}")))?;
                Ok(Box::new(BorrowedCatalog(remote)) as Box<dyn LibraryCatalog>)
            });
            Ok(str_val(service.catalog_source().as_str()))
        }
        "serviceCreate" => {
            let as_name = required_text(op, "as")?;
            let service = match opt_text(op, "catalog")? {
                Some(catalog_name) => {
                    let catalog = catalog_by_name(ctx, &catalog_name)?;
                    LibraryService::with_catalog(
                        ctx.store.clone(),
                        Clock::fixed(FIXED_NOW),
                        Box::new(BorrowedCatalog(catalog)),
                    )
                }
                None => LibraryService::new(ctx.store.clone(), Clock::fixed(FIXED_NOW)),
            };
            ctx.services.insert(as_name, Rc::new(RefCell::new(service)));
            Ok(JsValue::Undefined)
        }
        "useLibraryService" => {
            let service = LibraryService::new(ctx.store.clone(), Clock::fixed(FIXED_NOW));
            Ok(obj(vec![(
                "catalogSource",
                str_val(service.catalog_source().as_str()),
            )]))
        }
        "serviceBindEditor" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            service.borrow_mut().bind_editor(&ctx.editor);
            Ok(JsValue::Undefined)
        }
        "serviceCatalogSource" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let source = service.borrow().catalog_source();
            Ok(str_val(source.as_str()))
        }
        "serviceUseLocal" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            service.borrow().use_local_catalog();
            Ok(JsValue::Undefined)
        }
        "serviceUseStorage" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            service
                .borrow()
                .use_storage_catalog(Box::new(BorrowedCatalog(catalog)));
            Ok(JsValue::Undefined)
        }
        "serviceListLibraries" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let libraries = lib(service.borrow_mut().list_libraries())?;
            Ok(arr(libraries.iter().map(Summary::to_value).collect()))
        }
        "serviceListComponents" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let input = ListComponentsInput {
                name: opt_text(op, "name")?,
                library_id: opt_text(op, "libraryId")?,
                enabled_only: match own(op, "enabledOnly") {
                    Some(_) => Some(bool_field(op, "enabledOnly", None)?),
                    None => None,
                },
            };
            let graph = if service.borrow().has_active_editor() {
                Some(&ctx.graph)
            } else {
                None
            };
            let assets = lib(service.borrow_mut().list_components(&input, graph))?;
            Ok(arr(assets
                .iter()
                .map(|entry| {
                    let mut value = entry.to_value();
                    if let JsValue::Object(object) = &mut value
                        && let Some(asset) = object.get("asset").cloned()
                    {
                        object.insert("asset", asset_values(&asset));
                    }
                    value
                })
                .collect()))
        }
        "serviceSetPriority" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let priority = number_arg(op, "priority")?;
            lib(service.borrow_mut().set_priority(&library_id, priority))?;
            Ok(JsValue::Undefined)
        }
        "serviceInsert" => service_insert(ctx, op),
        "serviceInsertOutcome" => match service_insert(ctx, op) {
            Ok(value) => Ok(obj(vec![("ok", value)])),
            Err(error) => match error {
                PErr::Op(message) => Ok(obj(vec![
                    ("error", str_val(&message)),
                    ("error_type", str_val("InvalidOp")),
                ])),
                PErr::Lib(error) => Ok(obj(vec![
                    ("error", str_val(&error.message())),
                    ("error_type", str_val(error.class_name())),
                ])),
            },
        },
        "serviceRefresh" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let mut svc = service.borrow_mut();
            lib(svc.refresh(&mut ctx.editor, &mut ctx.graph))?;
            Ok(JsValue::Undefined)
        }
        "serviceRefreshUpdates" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let mut svc = service.borrow_mut();
            lib(svc.refresh_updates(&mut ctx.editor, &mut ctx.graph))?;
            Ok(JsValue::Undefined)
        }
        "serviceEnable" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let revision_id = opt_text(op, "revisionId")?;
            let mut svc = service.borrow_mut();
            lib(svc.enable(
                &mut ctx.editor,
                &mut ctx.graph,
                &library_id,
                revision_id.as_deref(),
            ))?;
            Ok(JsValue::Undefined)
        }
        "serviceDisable" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let mut svc = service.borrow_mut();
            lib(svc.disable(&mut ctx.editor, &mut ctx.graph, &library_id))?;
            Ok(JsValue::Undefined)
        }
        "serviceMaterialize" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let revision_id = required_text(op, "revisionId")?;
            let asset_key = required_text(op, "assetKey")?;
            let mut svc = service.borrow_mut();
            let materialized = lib(svc.materialize(
                &mut ctx.editor,
                &mut ctx.graph,
                &library_id,
                &revision_id,
                &asset_key,
            ))?;
            Ok(materialized_value(&materialized))
        }
        "serviceGetRevision" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let revision_id = opt_text(op, "revisionId")?;
            let revision = lib(service
                .borrow_mut()
                .get_revision(&library_id, revision_id.as_deref()))?;
            Ok(normalize_manifest(&revision.manifest))
        }
        "serviceApplyUpdate" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_update(&mut ctx.editor, &mut ctx.graph, &library_id))?;
            Ok(JsValue::Undefined)
        }
        "serviceApplyInstanceUpdate" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let instance_id = required_text(op, "instanceId")?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_instance_update(&mut ctx.editor, &mut ctx.graph, &instance_id))?;
            Ok(JsValue::Undefined)
        }
        "serviceGetUpdateGroups" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let groups = lib(service
                .borrow_mut()
                .get_update_groups(&mut ctx.editor, &mut ctx.graph))?;
            if let Some(as_name) = opt_text(op, "as")? {
                ctx.groups.insert(as_name, groups.clone());
            }
            Ok(groups_value(&groups))
        }
        "serviceScopeGroups" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let groups = groups_from_value(ctx, &own(op, "groups").unwrap_or(JsValue::Undefined))?;
            let all_pages = bool_field(op, "allPages", Some(false))?;
            let scoped =
                service
                    .borrow()
                    .scope_update_groups(&ctx.editor, &ctx.graph, &groups, all_pages);
            if let Some(as_name) = opt_text(op, "as")? {
                ctx.groups.insert(as_name, scoped.clone());
            }
            Ok(groups_value(&scoped))
        }
        "serviceApplyAllUpdates" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_all_updates(&mut ctx.editor, &mut ctx.graph))?;
            Ok(JsValue::Undefined)
        }
        "serviceApplyUpdateGroups" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let groups = groups_from_value(ctx, &own(op, "groups").unwrap_or(JsValue::Undefined))?;
            let label = opt_text(op, "label")?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_update_groups(
                &mut ctx.editor,
                &mut ctx.graph,
                &groups,
                label.as_deref(),
            ))?;
            Ok(JsValue::Undefined)
        }
        "serviceApplyInstanceIdsUpdate" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let asset_key = required_text(op, "assetKey")?;
            let instance_ids = text_list(op, "instanceIds")?;
            let label = opt_text(op, "label")?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_instance_ids_update(
                &mut ctx.editor,
                &mut ctx.graph,
                &library_id,
                &asset_key,
                &instance_ids,
                label.as_deref(),
            ))?;
            Ok(JsValue::Undefined)
        }
        "serviceApplyAssetUpdate" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let library_id = required_text(op, "libraryId")?;
            let asset_key = required_text(op, "assetKey")?;
            let mut svc = service.borrow_mut();
            lib(svc.apply_asset_update(&mut ctx.editor, &mut ctx.graph, &library_id, &asset_key))?;
            Ok(JsValue::Undefined)
        }
        "serviceRelink" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let from_library_id = required_text(op, "fromLibraryId")?;
            let to_library_id = required_text(op, "toLibraryId")?;
            let mut svc = service.borrow_mut();
            let result = lib(svc.relink(
                &mut ctx.editor,
                &mut ctx.graph,
                &from_library_id,
                &to_library_id,
            ))?;
            Ok(result.to_value())
        }
        "serviceDiscoverPublication" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let mut svc = service.borrow_mut();
            let changes = lib(svc.discover_publication_changes(&mut ctx.editor, &mut ctx.graph))?;
            Ok(obj(vec![
                ("publication", changes.publication.unwrap_or(JsValue::Null)),
                (
                    "changes",
                    arr(changes.changes.iter().map(normalize_change).collect()),
                ),
            ]))
        }
        "servicePublishSelected" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let input = PublishSelectedInput {
                library_id: required_text(op, "libraryId")?,
                name: required_text(op, "name")?,
                description: opt_text(op, "description")?,
                selected_asset_keys: text_list(op, "selectedAssetKeys")?,
            };
            let mut svc = service.borrow_mut();
            let revision = lib(svc.publish_selected(&mut ctx.editor, &mut ctx.graph, &input))?;
            Ok(normalize_manifest(&revision.manifest))
        }
        "servicePublish" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            let mut asset_node_ids = opt_text_list(op, "assetNodeIds")?;
            if let Some(select_keys) = opt_text_list(op, "selectKeys")? {
                let selected: HashSet<String> = select_keys.into_iter().collect();
                asset_node_ids = Some(
                    ctx.graph
                        .nodes()
                        .filter(|node| {
                            let id = node.id.value().cloned().unwrap_or_default();
                            let id = String::from_utf16_lossy(&id.0);
                            let key = node
                                .component_key
                                .value()
                                .cloned()
                                .flatten()
                                .map(|key| String::from_utf16_lossy(&key.0))
                                .unwrap_or_default();
                            selected.contains(&id) || selected.contains(&key)
                        })
                        .map(|node| {
                            let id = node.id.value().cloned().unwrap_or_default();
                            String::from_utf16_lossy(&id.0)
                        })
                        .collect(),
                );
            }
            let params = PublishParams {
                library_id: required_text(op, "libraryId")?,
                name: required_text(op, "name")?,
                description: opt_text(op, "description")?,
                previous_revision_id: opt_text(op, "previousRevisionId")?,
                asset_node_ids,
                published_at: opt_text(op, "publishedAt")?,
            };
            let mut svc = service.borrow_mut();
            let revision = lib(svc.publish(&mut ctx.graph, &params))?;
            Ok(normalize_manifest(&revision.manifest))
        }
        "serviceState" => {
            let service = service_by_name(ctx, &required_text(op, "service")?)?;
            Ok(service_state(&service.borrow()))
        }
        "materializeFixture" => {
            let revision = revision_by_name(ctx, &required_text(op, "revision")?)?;
            let asset_key = required_text(op, "assetKey")?;
            let materialized = lib(core_library::materialize::materialize_library_asset(
                &mut ctx.graph,
                &revision.manifest,
                &revision.graph,
                &asset_key,
            )
            .map_err(LibraryError::from_js_error))?;
            Ok(materialized_value(&materialized))
        }
        "findMissingLibraries" => {
            let available: HashSet<String> = text_list(op, "available")?.into_iter().collect();
            let missing = find_missing_libraries(&ctx.graph, &available);
            Ok(arr(missing.iter().map(|item| item.to_value()).collect()))
        }
        "planLibraryRelink" => {
            let revision = revision_by_name(ctx, &required_text(op, "targetRevision")?)?;
            let from_library_id = required_text(op, "fromLibraryId")?;
            let plan = plan_library_relink(&ctx.graph, &from_library_id, &revision.manifest);
            let revision_id = revision.revision_id();
            let value = plan.to_value();
            if let Some(as_name) = opt_text(op, "as")? {
                ctx.plans.insert(as_name, (plan, revision_id));
            }
            Ok(value)
        }
        "planRelinkedInstances" => {
            let plan_name = required_text(op, "plan")?;
            let (plan, revision_id) = ctx
                .plans
                .get(&plan_name)
                .cloned()
                .ok_or_else(|| PErr::Op("no plan".to_owned()))?;
            let revision_id = opt_text(op, "revisionId")?.unwrap_or(revision_id);
            let updates = plan_relinked_instances(&ctx.graph, &plan, &revision_id);
            Ok(arr(updates
                .iter()
                .map(LibraryInstanceUpdate::to_value)
                .collect()))
        }
        "relinkMissingLibrary" => {
            let revision = revision_by_name(ctx, &required_text(op, "targetRevision")?)?;
            let from_library_id = required_text(op, "fromLibraryId")?;
            let materialize = Rc::new(RefCell::new(FixtureMaterializer {
                revision: Rc::clone(&revision),
            }));
            let result = lib(relink_missing_library(
                &mut ctx.editor,
                &mut ctx.graph,
                &from_library_id,
                &revision,
                materialize,
            ))?;
            Ok(result.to_value())
        }
        "unlessMissing" => {
            let catalog = catalog_by_name(ctx, &required_text(op, "catalog")?)?;
            let library_id = required_text(op, "libraryId")?;
            let revision_id = opt_text(op, "revisionId")?;
            let revision = lib(unless_missing(|| {
                catalog
                    .borrow_mut()
                    .catalog_mut()
                    .get_revision(&library_id, revision_id.as_deref())
            }))?;
            Ok(revision
                .map(|revision| normalize_manifest(&revision.manifest))
                .unwrap_or(JsValue::Null))
        }
        "pageIdForNode" => {
            let node_id = required_text(op, "nodeId")?;
            Ok(page_id_for_node(&ctx.graph, &node_id).map_or(JsValue::Null, |id| str_val(&id)))
        }
        "scopeLibraryUpdateGroups" => {
            let groups = groups_from_value(ctx, &own(op, "groups").unwrap_or(JsValue::Undefined))?;
            let all_pages = bool_field(op, "allPages", Some(false))?;
            let page = String::from_utf16_lossy(&ctx.editor.state.current_page_id.0);
            let scoped = scope_library_update_groups(&ctx.graph, &page, &groups, all_pages);
            Ok(groups_value(&scoped))
        }
        "openLibraryReview" => {
            ctx.review.open_library_review(LibraryReviewRequest {
                library_id: required_text(op, "libraryId")?,
                asset_key: required_text(op, "assetKey")?,
                instance_ids: text_list(op, "instanceIds")?,
                initial_instance_id: required_text(op, "initialInstanceId")?,
            });
            Ok(JsValue::Undefined)
        }
        "libraryReviewRequest" => Ok(ctx.review.to_value()),
        "closeLibraryReview" => {
            ctx.review.close_library_review();
            Ok(JsValue::Undefined)
        }
        "openPublishLibraryDialog" => {
            ctx.publish_dialog.open_publish_library_dialog();
            Ok(JsValue::Undefined)
        }
        "publishLibraryDialogOpen" => Ok(JsValue::Bool(ctx.publish_dialog.open)),
        other => invalid(format!("unknown op {other}")),
    }
}

fn materialized_value(value: &core_library::materialize::MaterializedLibraryAsset) -> JsValue {
    obj(vec![
        ("componentId", js_string(&value.component_id)),
        (
            "componentSetId",
            value
                .component_set_id
                .as_ref()
                .map_or(JsValue::Null, js_string),
        ),
        ("pageId", js_string(&value.page_id)),
        ("created", JsValue::Bool(value.created)),
    ])
}

/// Port of `runAppLibrariesScript` (`driver.ts:1`).
pub fn run_app_libraries_script(script: String) -> String {
    let parsed = match js_json::parse(&script.encode_utf16().collect::<Vec<u16>>()) {
        Some(json) => raw_json_value(&json),
        None => return invalid_script(),
    };
    if !matches!(parsed, JsValue::Object(_)) {
        return invalid_script();
    }
    let Some(JsValue::Array(ops)) = own(&parsed, "ops") else {
        return error_output(&PErr::Op("\"ops\" must be a list".to_owned()));
    };
    let graph_counter = Rc::new(RefCell::new(0u64));
    let graph = match fresh_graph(&graph_counter) {
        Ok(graph) => graph,
        Err(error) => return error_output(&PErr::Lib(LibraryError::from_js_error(error))),
    };
    let editor = match Editor::new(&graph) {
        Ok(editor) => editor,
        Err(error) => return error_output(&PErr::Lib(LibraryError::from_js_error(error))),
    };
    let store = MemoryStringStore::shared();
    let mut ctx = Ctx {
        graph,
        editor,
        store,
        local_stores: HashMap::new(),
        revisions: HashMap::new(),
        catalogs: HashMap::new(),
        stores: HashMap::new(),
        services: HashMap::new(),
        plans: HashMap::new(),
        groups: HashMap::new(),
        cache_slots: HashMap::new(),
        review: LibraryReviewState::default(),
        publish_dialog: PublishDialogState::default(),
        source_counter: Rc::new(RefCell::new(0u64)),
        storage_complete: false,
        storage_provider_available: true,
        storage_objects: None,
    };
    let mut results = Vec::new();
    for op in ops {
        if !matches!(op, JsValue::Object(_)) {
            return error_output(&PErr::Op("an operation must be an object".to_owned()));
        }
        let resolved = match resolve_refs(&op, &results) {
            Ok(value) => value,
            Err(error) => return error_output(&error),
        };
        let name = match required_text(&resolved, "op") {
            Ok(name) => name,
            Err(error) => return error_output(&error),
        };
        match run_op(&mut ctx, &name, &resolved) {
            Ok(value) => results.push(value),
            Err(error) => return error_output(&error),
        }
    }
    js_value::to_marker_json(&JsValue::Array(results))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_builtin_library() {
        let script = r#"{"ops":[{"op":"readLibraryCatalogSource"}]}"#;
        let out = run_app_libraries_script(script.into());
        assert_eq!(out, r#"["local"]"#);
    }
}
