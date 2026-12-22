//! `src/app/editor/tokens/css-sync.ts`: the stylesheet a document's variables sync with. Link
//! state, reading the stylesheet into a bundle, drift tracking, sync, watching and unlinking.

use core_design_tokens_css::read::ReadOptions;
use core_design_tokens_css::read_css_token_value;
use core_design_tokens_css::values::CssTokenValue;
use core_editor::Editor;
use core_editor::e7::TokenFields;
use core_editor::e9::tokens::plan_js;
use core_editor::e9::tokens_sync::{plan_sync, synced_token_sources};
use dom_css_tokens::{read_custom_properties, token_property, value_tokens};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::token_sources::{read_token_sources, token_sources_plugin_data};
use scene_graph::scene::variables::model::{VarType, VarValue, read_value};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use serde_json::{Map, Value, json};

use super::copy::NoticeLevel;
use super::locations::{TokenSourceLocation, token_source_location_key};
use super::paths::{dirname, is_absolute, relative, resolve};
use crate::text::{js_string_of, ui_count, ui_message};
use crate::tokens::sheet_patch::sync_token_stylesheet;
use crate::{from_js, to_js};

/// Files a CSS variables import reads.
pub const TOKEN_CSS_FILE_ACCEPT: &str = ".css";

/// The stylesheet a document's variables sync with: a path on desktop, a file handle where the
/// browser grants one, or only the text that was picked, which a push saves as a download.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenCssLink {
    /// The id the document records the link under.
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    /// An opaque handle token; the browser's `FileSystemFileHandle` is the UI's adapter.
    pub handle: Option<String>,
    /// The text last read or written, which a push without a file to write patches.
    pub text: String,
    /// Whether a change to the file pulls it into the document.
    pub watching: bool,
}

/// Whether a link can be read again and written back, which pulling and watching need.
pub fn is_writable_link(link: &TokenCssLink) -> bool {
    match (&link.path, &link.handle) {
        (Some(path), _) => !path.is_empty(),
        (None, handle) => handle.is_some(),
    }
}

/// What one store's css-sync keeps (`LinkState` in the TS `WeakMap`).
#[derive(Clone, Debug, Default)]
pub struct TokenCssState {
    pub link: Option<TokenCssLink>,
    /// `linkedStores`, `markTokenCSSLinked`: a store that followed a stylesheet.
    pub linked: bool,
    /// Counts watch starts, so one that finishes after a newer start or a stop is undone.
    pub watch_generation: u64,
    /// `Date.now()` of the last write, so a watcher ignores the document's own pushes.
    pub last_write: f64,
    pub has_watcher: bool,
    tracking: Option<Tracking>,
}

#[derive(Clone, Debug)]
struct Tracking {
    key: String,
    bundles: Vec<JsValue>,
    recorded: Option<JsValue>,
}

/// The platform services and store fields the css-sync actions use.
pub trait TokenCssHost {
    /// `Date.now()`.
    fn now(&self) -> f64;
    /// `store.getDocumentFilePath()`.
    fn document_file_path(&self) -> Option<String>;
    /// The desktop `readFile(path)`.
    fn read_path(&mut self, path: &str) -> Result<String, String>;
    /// The desktop `writeFile(path, bytes)`.
    fn write_path(&mut self, path: &str, text: &str) -> Result<(), String>;
    /// `(await handle.getFile()).text()`.
    fn read_handle(&mut self, handle: &str) -> Result<String, String>;
    /// `handle.createWritable()` write + close; `Err` with name NotAllowedError/SecurityError
    /// when the browser refuses.
    fn write_handle(&mut self, handle: &str, text: &str) -> Result<(), String>;
    /// `(await handle.queryPermission?.({ mode: 'read' })) !== 'prompt'`.
    fn can_read_handle(&mut self, handle: &str) -> bool;
    /// `downloadBlob(bytes, name, 'text/css')` when there is no file to write.
    fn download(&mut self, text: &str, name: &str) -> Result<(), String>;
    fn read_location(&mut self, key: &str) -> Option<TokenSourceLocation>;
    fn write_location(&mut self, location: TokenSourceLocation);
    fn forget_location(&mut self, key: &str);
    /// `getTabForStore(store)`: a closed document keeps no link.
    fn has_tab(&self) -> bool;
    /// The browser's hidden probe computing a CSS expression with the tokens in scope.
    fn resolve_expression(
        &mut self,
        css: &str,
        unit: &str,
        tokens: &[(String, String)],
    ) -> Option<f64>;
    /// `createFileWatcher(...).startWatchingFile()`: the host reports a change by calling
    /// [`disk_changed`].
    fn start_watcher(&mut self, link: &TokenCssLink, generation: u64) -> Result<(), String>;
    fn stop_watcher(&mut self);
    fn notice(&mut self, level: NoticeLevel, message: &str);
}

/// What a sync with the stylesheet did, and what it left for a person to decide.
#[derive(Clone, Debug)]
pub struct TokenCssResync {
    /// Tokens changed only in code, or new in code, that were brought in.
    pub applied: usize,
    /// Tokens changed on the canvas, on both sides, or gone from code.
    pub review: Vec<Value>,
}

#[derive(Clone, Debug)]
pub struct TokenCSSPush {
    pub updated: usize,
    pub added: usize,
    pub in_place: bool,
    pub issues: Vec<Value>,
}

pub fn link_from_file(id: &str, name: &str, text: &str) -> TokenCssLink {
    TokenCssLink {
        id: id.to_owned(),
        name: name.to_owned(),
        path: None,
        handle: None,
        text: text.to_owned(),
        watching: false,
    }
}

/// The stylesheet this document syncs with, for as long as it is open.
pub fn token_css_link(state: &TokenCssState) -> Option<&TokenCssLink> {
    state.link.as_ref()
}

fn stop_watching(state: &mut TokenCssState, host: &mut impl TokenCssHost) {
    state.watch_generation += 1;
    if state.has_watcher {
        host.stop_watcher();
        state.has_watcher = false;
    }
}

/// Follows a stylesheet while the document is open, replacing and unwatching any earlier one.
pub fn set_token_css_link(
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    link: Option<TokenCssLink>,
) {
    stop_watching(state, host);
    if link.is_some() {
        state.linked = true;
    }
    state.link = link;
}

/// `markTokenCSSLinked(store)`.
pub fn mark_token_css_linked(state: &mut TokenCssState) {
    state.linked = true;
}

fn location_key(graph: &Graph, link_id: &str) -> String {
    let root = String::from_utf16_lossy(&graph.root_id().0);
    token_source_location_key(&root, link_id)
}

fn remember_location(graph: &Graph, link: &TokenCssLink, host: &mut impl TokenCssHost) {
    let has_path = link.path.as_deref().is_some_and(|path| !path.is_empty());
    let has_handle = link
        .handle
        .as_deref()
        .is_some_and(|handle| !handle.is_empty());
    if !has_path && !has_handle {
        return;
    }
    host.write_location(TokenSourceLocation {
        key: location_key(graph, &link.id),
        path: link.path.clone(),
        handle: link.handle.clone(),
        watching: link.watching,
    });
}

/// The link as the document records it: its path from the document's folder, or none.
fn document_link(link: &TokenCssLink, host: &impl TokenCssHost) -> Value {
    let document_path = host.document_file_path();
    let path = match (&link.path, &document_path) {
        (Some(path), Some(document)) if !path.is_empty() && !document.is_empty() => {
            Some(relative(&dirname(document), path))
        }
        _ => None,
    };
    let mut out = Map::new();
    out.insert("id".into(), json!(link.id));
    out.insert("kind".into(), json!("css"));
    out.insert("name".into(), json!(link.name));
    if let Some(path) = path
        && !is_absolute(&path)
    {
        out.insert("path".into(), json!(path));
    }
    Value::Object(out)
}

/// The linked stylesheet as it is on disk now.
fn read_link(link: &TokenCssLink, host: &mut impl TokenCssHost) -> Result<String, String> {
    if let Some(path) = link.path.as_deref()
        && !path.is_empty()
    {
        return host.read_path(path);
    }
    if let Some(handle) = link.handle.as_deref()
        && !handle.is_empty()
    {
        return host.read_handle(handle);
    }
    Ok(link.text.clone())
}

/// Marker JSON (`{"$undefined": true}`, ...) decoded to the shared JavaScript value.
pub fn marker_to_js(value: &Value) -> JsValue {
    serde_json::to_string(value)
        .ok()
        .and_then(|text| js_value::from_marker_json(&text).ok())
        .unwrap_or(JsValue::Undefined)
}

fn find_source(graph: &Graph, id: &str) -> Option<Value> {
    read_token_sources(graph)
        .iter()
        .map(from_js)
        .find(|source| source.get("id").and_then(Value::as_str) == Some(id))
}

/// The `resolve` table `readCSSDesignTokens` asks: every expression with its scope's tokens.
fn resolve_table(
    graph: &Graph,
    text: &str,
    host: &mut impl TokenCssHost,
) -> Result<std::collections::HashMap<String, f64>, String> {
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let sheet = read_custom_properties(text);
    let mut table = std::collections::HashMap::new();
    for scope in &sheet.scopes {
        let mut values: IndexMap<String, String> = IndexMap::new();
        for declaration in &scope.declarations {
            values.insert(declaration.name.clone(), declaration.value.clone());
        }
        let tokens: Vec<(String, String)> = values
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        for declaration in &scope.declarations {
            let read = read_css_token_value(&declaration.value, false, &profile)?;
            let CssTokenValue::Expression { css, unit } = read else {
                continue;
            };
            let mut candidates: Vec<String> = Vec::new();
            if let Some(unit) = unit {
                candidates.push(unit);
            } else {
                let referenced = {
                    let mut found = None;
                    for token in value_tokens(&css) {
                        let Some(property) = token_property(&token) else {
                            continue;
                        };
                        let Some(value) = values.get(&property) else {
                            continue;
                        };
                        match read_css_token_value(value, false, &profile)? {
                            CssTokenValue::Number { unit, .. } => {
                                found = Some(unit);
                                break;
                            }
                            CssTokenValue::Expression {
                                unit: Some(unit), ..
                            } => {
                                found = Some(unit);
                                break;
                            }
                            _ => {}
                        }
                    }
                    found
                };
                if let Some(unit) = referenced {
                    candidates.push(unit);
                } else {
                    candidates.extend(
                        ["none", "px", "rem", "%", "ms", "s", "deg"]
                            .iter()
                            .map(|unit| (*unit).to_owned()),
                    );
                }
            }
            for unit in candidates {
                if let Some(value) = host.resolve_expression(&css, &unit, &tokens) {
                    table.insert(format!("{css}|{unit}"), value);
                }
            }
        }
    }
    Ok(table)
}

/// The stylesheet's custom properties as a token import the document can preview.
pub fn read_token_css(
    graph: &Graph,
    link: &TokenCssLink,
    host: &mut impl TokenCssHost,
) -> Result<JsValue, String> {
    let table = resolve_table(graph, &link.text, host)?;
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let bundle = core_design_tokens_css::read_css_design_tokens(
        graph,
        &link.text,
        ReadOptions {
            file: link.name.clone(),
            profile,
            resolve: table,
        },
    )?;
    Ok(marker_to_js(&bundle))
}

/// Names a token's drift across syncs: by variable and mode, or by name where it is new.
pub fn token_drift_key(drift: &Value) -> String {
    let coerce = |key: &str| {
        drift
            .get(key)
            .filter(|value| !value.is_null())
            .map(|value| js_string_of(Some(value)))
    };
    let variable = coerce("variableId").unwrap_or_else(|| {
        format!(
            "{}/{}",
            js_string_of(drift.get("collection")),
            js_string_of(drift.get("variable"))
        )
    });
    let mode = coerce("modeId")
        .or_else(|| coerce("mode"))
        .unwrap_or_default();
    format!("{variable}:{mode}")
}

/// What the drift view depends on besides values: the link and its text, what the document
/// recorded at the last sync, and which variables, collections, and modes exist.
pub fn tracking_key(graph: &Graph, link: &TokenCssLink, recorded: Option<&Value>) -> String {
    let mut modes = 0usize;
    for id in graph.live_collections() {
        if let Some(collection) = graph.vars().collections().get(&id) {
            modes += collection.modes.len();
        }
    }
    let synced_at = recorded
        .and_then(|recorded| recorded.get("syncedAt"))
        .and_then(Value::as_str)
        .unwrap_or("");
    [
        String::from_utf16_lossy(&graph.root_id().0),
        link.id.clone(),
        link.text.clone(),
        synced_at.to_owned(),
        graph.vars().variables().len().to_string(),
        graph.vars().collections().len().to_string(),
        modes.to_string(),
    ]
    .join("\n")
}

/// Whether recording the link now would change what it says the code held.
fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
            _ => x == y,
        },
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| json_equal(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| json_equal(value, other)))
        }
        _ => false,
    }
}

/// `movesSnapshot(sources, recorded)`.
pub fn moves_snapshot(sources: &[Value], recorded: &Value) -> bool {
    let id = recorded.get("id").and_then(Value::as_str).unwrap_or("");
    let next = sources
        .iter()
        .find(|source| source.get("id").and_then(Value::as_str) == Some(id));
    let Some(next) = next else {
        return true;
    };
    let snapshot_changed = !json_equal(
        next.get("snapshot").unwrap_or(&Value::Null),
        recorded.get("snapshot").unwrap_or(&Value::Null),
    );
    let empty = Value::Object(Map::new());
    let names_changed = !json_equal(
        next.get("names").unwrap_or(&empty),
        recorded.get("names").unwrap_or(&empty),
    );
    snapshot_changed || names_changed
}

/// How the linked stylesheet differs from the variables now, or `None` without a link.
pub fn token_css_drift(
    graph: &Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    reread: bool,
) -> Result<Option<Vec<Value>>, String> {
    let Some(link) = state.link.clone() else {
        return Ok(None);
    };
    let recorded = find_source(graph, &link.id);
    let key = tracking_key(graph, &link, recorded.as_ref());
    let needs_read = reread
        || state
            .tracking
            .as_ref()
            .is_none_or(|tracking| tracking.key != key);
    if needs_read {
        let bundle = read_token_css(graph, &link, host)?;
        state.tracking = Some(Tracking {
            key,
            bundles: vec![bundle],
            recorded: recorded.as_ref().map(to_js),
        });
    }
    let Some(tracking) = state.tracking.as_ref() else {
        return Ok(Some(Vec::new()));
    };
    let drift = core_editor::e9::plan_drift(graph, &tracking.bundles, tracking.recorded.as_ref())?;
    Ok(Some(drift.iter().map(from_js).collect()))
}

fn text_of(units: &JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn plan_var_type(name: &str) -> Result<VarType, String> {
    match name {
        "COLOR" => Ok(VarType::Color),
        "FLOAT" => Ok(VarType::Float),
        "STRING" => Ok(VarType::String),
        "BOOLEAN" => Ok(VarType::Boolean),
        _ => Err(format!("InvalidOp: variable type \"{name}\"")),
    }
}

fn planned_value(value: &Value, created: &[Vec<JsString>]) -> Result<Option<VarValue>, String> {
    match value.get("kind").and_then(Value::as_str) {
        Some("literal") => {
            let literal = value.get("value").unwrap_or(&Value::Null);
            read_value(crate::values::json_to_val(literal), "(value)")
                .map(Some)
                .map_err(|error| error.to_string())
        }
        Some("alias") => {
            let target = value.get("target");
            let kind = target
                .and_then(|target| target.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let id = if kind == "variable" {
                target
                    .and_then(|target| target.get("variableId"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            } else {
                let collection = target
                    .and_then(|target| target.get("collection"))
                    .and_then(Value::as_f64)
                    .map(|number| number as usize);
                let variable = target
                    .and_then(|target| target.get("variable"))
                    .and_then(Value::as_f64)
                    .map(|number| number as usize);
                collection
                    .zip(variable)
                    .and_then(|(collection, variable)| created.get(collection)?.get(variable))
                    .map(|id| String::from_utf16_lossy(&id.0))
            };
            Ok(id.map(|id| VarValue::Alias(JsString::from(id.as_str()))))
        }
        _ => Ok(None),
    }
}

/// Applies one import plan through the editor's variable/collection actions so undo is one
/// targeted step, as TS's `createDesignTokenActions` target does.
pub fn apply_plan_with_editor(
    editor: &mut Editor,
    graph: &mut Graph,
    plan: &core_editor::e9::tokens::Plan,
    created: &mut Vec<Vec<JsString>>,
) -> Result<(), String> {
    let planned = from_js(&plan_js(plan));
    let collections = planned
        .get("collections")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut collection_ids: Vec<JsString> = Vec::new();
    for collection in &collections {
        let target = collection.get("target");
        let kind = target
            .and_then(|target| target.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if kind == "existing" {
            let id = target
                .and_then(|target| target.get("collectionId"))
                .and_then(Value::as_str)
                .unwrap_or("");
            collection_ids.push(JsString::from(id));
        } else {
            let name = JsString::from(collection.get("name").and_then(Value::as_str).unwrap_or(""));
            let id = graph
                .create_collection(name)
                .map_err(|error| error.to_string())?;
            let collection_object = graph
                .vars()
                .collections()
                .get(&id)
                .cloned()
                .ok_or_else(|| "Missing created collection".to_owned())?;
            editor.add_collection(graph, collection_object)?;
            collection_ids.push(id);
        }
    }
    let mut mode_ids: Vec<Vec<JsString>> = Vec::new();
    for (index, collection) in collections.iter().enumerate() {
        let collection_id = collection_ids[index].clone();
        let kind = collection
            .get("target")
            .and_then(|target| target.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_new = kind != "existing";
        let mut unclaimed = if is_new {
            graph
                .vars()
                .collections()
                .get(&collection_id)
                .map(|collection| collection.default_mode_id.clone())
        } else {
            None
        };
        let modes = collection
            .get("modes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut ids = Vec::new();
        for mode in &modes {
            let target = mode.get("target");
            let mode_kind = target
                .and_then(|target| target.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if mode_kind == "existing" {
                let id = target
                    .and_then(|target| target.get("modeId"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                ids.push(JsString::from(id));
                continue;
            }
            let name = JsString::from(mode.get("name").and_then(Value::as_str).unwrap_or(""));
            if let Some(default) = unclaimed.take() {
                editor.rename_mode(graph, &collection_id, &default, &name)?;
                ids.push(default);
                continue;
            }
            ids.push(
                editor
                    .add_mode(graph, &collection_id, Some(&name))?
                    .unwrap_or_default(),
            );
        }
        for (mode, mode_id) in modes.iter().zip(ids.iter()) {
            if mode.get("condition").is_some_and(js_truthy) {
                let condition = js_string_of(mode.get("condition"));
                let condition = condition.trim();
                if !condition.is_empty() {
                    editor.set_mode_condition(
                        graph,
                        &collection_id,
                        mode_id,
                        Some(&JsString::from(condition)),
                    )?;
                }
            }
        }
        if is_new {
            if let Some(default_index) = modes
                .iter()
                .position(|mode| mode.get("isDefault").is_some_and(js_truthy))
                && default_index > 0
                && let Some(default_id) = ids.get(default_index)
            {
                editor.set_default_mode(graph, &collection_id, default_id)?;
            }
            if collection.get("modeAttribute").is_some_and(js_truthy) {
                let attribute = js_string_of(collection.get("modeAttribute"));
                let attribute = attribute.trim();
                if !attribute.is_empty() {
                    editor.set_mode_attribute(
                        graph,
                        &collection_id,
                        Some(&JsString::from(attribute)),
                    )?;
                }
            }
        }
        mode_ids.push(ids);
    }
    for (collection_index, collection) in collections.iter().enumerate() {
        let collection_id = &collection_ids[collection_index];
        let variables = collection
            .get("variables")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut ids = Vec::new();
        for variable in &variables {
            if let Some(existing) = variable.get("existingId").and_then(Value::as_str) {
                let existing = JsString::from(existing);
                if graph.vars().variables().contains_key(&existing) {
                    ids.push(existing);
                    continue;
                }
            }
            let name = JsString::from(variable.get("name").and_then(Value::as_str).unwrap_or(""));
            let type_ = plan_var_type(variable.get("type").and_then(Value::as_str).unwrap_or(""))?;
            let id = graph
                .create_variable(name, type_, collection_id.clone(), None)
                .map_err(|error| error.to_string())?;
            let created_variable = graph
                .vars()
                .variables()
                .get(&id)
                .cloned()
                .ok_or_else(|| "Missing created variable".to_owned())?;
            editor.add_variable(graph, created_variable)?;
            ids.push(id);
        }
        created.push(ids);
    }
    for (collection_index, collection) in collections.iter().enumerate() {
        let variables = collection
            .get("variables")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let modes = &mode_ids[collection_index];
        for (variable_index, variable) in variables.iter().enumerate() {
            let made = created[collection_index][variable_index].clone();
            let values = variable
                .get("values")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (mode_index, value) in values.iter().enumerate() {
                if value.is_null() {
                    continue;
                }
                let Some(mode_id) = modes.get(mode_index).filter(|mode| !mode.0.is_empty()) else {
                    continue;
                };
                let Some(next) = planned_value(value, created)? else {
                    continue;
                };
                let current = graph.vars().variables().get(&made).and_then(|variable| {
                    variable
                        .values_by_mode
                        .0
                        .iter()
                        .find(|(mode, _)| mode == mode_id)
                        .map(|(_, value)| value.clone())
                });
                if current.as_ref() != Some(&next) {
                    editor.update_variable_value(graph, &made, mode_id, next, None)?;
                }
            }
            let mut expressions = Map::new();
            let expression_values = variable
                .get("expressions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (mode_index, css) in expression_values.iter().enumerate() {
                let Some(css) = css.as_str().filter(|css| !css.is_empty()) else {
                    continue;
                };
                let Some(mode_id) = modes.get(mode_index) else {
                    continue;
                };
                let resolved = graph.vars().variables().get(&made).and_then(|variable| {
                    variable
                        .values_by_mode
                        .0
                        .iter()
                        .find(|(mode, _)| mode == mode_id)
                        .map(|(_, value)| value.clone())
                });
                if let Some(VarValue::Num(number)) = resolved {
                    let mut entry = Map::new();
                    entry.insert("css".into(), json!(css));
                    entry.insert("resolved".into(), json!(number));
                    expressions.insert(text_of(mode_id), Value::Object(entry));
                }
            }
            let mut fields: Vec<(&'static str, Option<JsValue>)> = Vec::new();
            for key in ["unit", "scopes", "codeSyntax"] {
                let token = variable
                    .get(key)
                    .map(|value| Some(to_js(value)))
                    .unwrap_or(None);
                fields.push((key, token));
            }
            if !expressions.is_empty() {
                fields.push(("expressions", Some(to_js(&Value::Object(expressions)))));
            }
            let current_description = graph
                .vars()
                .variables()
                .get(&made)
                .map(|variable| text_of(&variable.description))
                .unwrap_or_default();
            let description = variable
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or(current_description);
            let hidden = variable
                .get("hiddenFromPublishing")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            editor.update_variable_token(
                graph,
                &made,
                TokenFields {
                    fields,
                    description: Some(Some(JsString::from(description.as_str()))),
                    hidden: Some(hidden),
                },
            )?;
        }
    }
    core_editor::e9::tokens::apply_styles_with_undo(editor, graph, plan, created)?;
    Ok(())
}

/// Applies a sync through editor actions and records the link on the root in the same undo batch.
fn apply_sync_with_undo(
    editor: &mut Editor,
    graph: &mut Graph,
    linked: &JsValue,
    bundles: &[JsValue],
    resolution: &core_editor::e9::tokens_sync::Resolution,
) -> Result<(), String> {
    let label = JsString::from("Sync design tokens");
    editor.run_batch(graph, &label, |editor, graph| {
        for plan in &resolution.plans {
            apply_plan_with_editor(editor, graph, plan, &mut Vec::new())?;
        }
        let sources = synced_token_sources(graph, linked, bundles, resolution)?;
        let data = token_sources_plugin_data(graph, &sources)?;
        let root = graph.root_id().clone();
        editor.update_node_with_undo(
            graph,
            &root,
            &NodePatch(vec![NodeField::Plugindata(Slot::Value(data))]),
            label.clone(),
        )
    })
}

/// Brings in what changed only in the stylesheet since the last sync, and tokens new in it, as
/// one undo step, and records the link with what the code holds now.
fn sync_link(
    editor: &mut Editor,
    graph: &mut Graph,
    link: &TokenCssLink,
    host: &mut impl TokenCssHost,
    choices: Option<&std::collections::HashMap<String, String>>,
) -> Result<TokenCssResync, String> {
    let bundles = vec![read_token_css(graph, link, host)?];
    let recorded = find_source(graph, &link.id);
    let recorded_js = recorded.as_ref().map(to_js);
    let sync = plan_sync(graph, &bundles, recorded_js.as_ref())?;
    let resolution = sync.resolve_with(graph, |drift| {
        let choices = choices?;
        let drift = from_js(drift);
        choices.get(&token_drift_key(&drift)).cloned()
    })?;
    let linked = document_link(link, host);
    let linked_js = to_js(&linked);
    let should_sync = resolution.applied > 0 || recorded.is_none() || {
        let preview = synced_token_sources(graph, &linked_js, &bundles, &resolution)?;
        let preview: Vec<Value> = preview.iter().map(from_js).collect();
        recorded
            .as_ref()
            .is_some_and(|recorded| moves_snapshot(&preview, recorded))
    };
    if should_sync {
        apply_sync_with_undo(editor, graph, &linked_js, &bundles, &resolution)?;
    }
    Ok(TokenCssResync {
        applied: resolution.applied,
        review: resolution.undecided.iter().map(from_js).collect(),
    })
}

/// Syncs with the linked stylesheet as last read, taking the side a person picked for each token
/// by `tokenDriftKey`.
pub fn apply_token_css_review(
    editor: &mut Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    choices: &[(String, String)],
) -> Result<Option<TokenCssResync>, String> {
    let Some(link) = state.link.clone() else {
        return Ok(None);
    };
    let choices: std::collections::HashMap<String, String> = choices.iter().cloned().collect();
    sync_link(editor, graph, &link, host, Some(&choices)).map(Some)
}

/// Records the linked stylesheet on the document, as synced now, and remembers where it is.
pub fn record_token_css_link(
    editor: &mut Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<(), String> {
    let Some(link) = state.link.clone() else {
        return Ok(());
    };
    remember_location(graph, &link, host);
    sync_link(editor, graph, &link, host, None).map(|_| ())
}

fn refresh_token_css_link(
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<Option<TokenCssLink>, String> {
    let Some(link) = state.link.clone() else {
        return Ok(None);
    };
    let text = read_link(&link, host)?;
    let next = TokenCssLink { text, ..link };
    state.link = Some(next.clone());
    Ok(Some(next))
}

/// Reads the linked stylesheet again and syncs with it; `None` without a link.
pub fn resync_token_css(
    editor: &mut Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<Option<TokenCssResync>, String> {
    let Some(link) = refresh_token_css_link(state, host)? else {
        return Ok(None);
    };
    sync_link(editor, graph, &link, host, None).map(Some)
}

/// Forgets the linked stylesheet, on the document and on this computer; variables stay.
pub fn unlink_token_css(
    editor: &mut crate::Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<(), String> {
    let link = state.link.clone();
    set_token_css_link(state, host, None);
    let Some(link) = link else {
        return Ok(());
    };
    editor.unlink_token_source(graph, &JsString::from(link.id.as_str()))?;
    host.forget_location(&location_key(graph, &link.id));
    Ok(())
}

/// The recorded stylesheet read from where this computer keeps it, or found next to the document.
fn locate(
    graph: &Graph,
    id: &str,
    name: &str,
    host: &mut impl TokenCssHost,
) -> Result<Option<TokenCssLink>, String> {
    let recorded = find_source(graph, id);
    let location = host.read_location(&location_key(graph, id));
    let document_path = host.document_file_path();
    let near = recorded
        .as_ref()
        .and_then(|recorded| recorded.get("path"))
        .and_then(Value::as_str)
        .and_then(|path| {
            document_path
                .as_deref()
                .map(|document| resolve(&dirname(document), path))
        });
    let path = match location.as_ref().and_then(|location| location.path.clone()) {
        Some(path) => Some(path),
        None => near,
    };
    let watching = location.as_ref().is_some_and(|location| location.watching);
    if let Some(path) = path
        && !path.is_empty()
    {
        let text = host.read_path(&path)?;
        return Ok(Some(TokenCssLink {
            id: id.to_owned(),
            name: name.to_owned(),
            path: Some(path),
            handle: None,
            text,
            watching,
        }));
    }
    if let Some(handle) = location
        .as_ref()
        .and_then(|location| location.handle.clone())
        && host.can_read_handle(&handle)
    {
        let text = host.read_handle(&handle)?;
        return Ok(Some(TokenCssLink {
            id: id.to_owned(),
            name: name.to_owned(),
            path: None,
            handle: Some(handle),
            text,
            watching,
        }));
    }
    Ok(None)
}

/// Follows the stylesheet the document recorded again, once it is opened.
pub fn restore_token_css_link(
    graph: &Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<(), String> {
    let recorded = read_token_sources(graph)
        .iter()
        .map(from_js)
        .find(|source| source.get("kind").and_then(Value::as_str) == Some("css"));
    let Some(recorded) = recorded else {
        return Ok(());
    };
    if state.link.is_some() {
        return Ok(());
    }
    let id = recorded
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let name = recorded
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let link = locate(graph, &id, &name, host).unwrap_or(None);
    // Something was linked while the file was being read; that link stays.
    let Some(link) = link else {
        return Ok(());
    };
    if state.link.is_some() {
        return Ok(());
    }
    let watching = link.watching;
    set_token_css_link(state, host, Some(link));
    if watching {
        watch_token_css(graph, state, host, true)?;
    }
    Ok(())
}

fn is_write_refused(error: &str) -> bool {
    error == "NotAllowedError" || error == "SecurityError"
}

fn write_link(
    state: &mut TokenCssState,
    link: &TokenCssLink,
    css: &str,
    host: &mut impl TokenCssHost,
) -> Result<bool, String> {
    state.last_write = host.now();
    if let Some(path) = link.path.as_deref()
        && !path.is_empty()
    {
        host.write_path(path, css)?;
        return Ok(true);
    }
    if let Some(handle) = link.handle.as_deref()
        && !handle.is_empty()
    {
        match host.write_handle(handle, css) {
            Ok(()) => return Ok(true),
            Err(error) if is_write_refused(&error) => {}
            Err(error) => return Err(error),
        }
    }
    host.download(css, &link.name)?;
    Ok(false)
}

/// Writes the document's variables into the linked stylesheet in place, keeping everything else
/// in it, from the file as it is on disk now.
pub fn push_token_css(
    editor: &mut Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
) -> Result<Option<TokenCSSPush>, String> {
    let Some(mut link) = state.link.clone() else {
        return Ok(None);
    };
    let source = read_link(&link, host)?;
    let result = sync_token_stylesheet(graph, &source)?;
    let issues = result.issues;
    if result.updated == 0 && result.added == 0 {
        sync_link(editor, graph, &link, host, None)?;
        return Ok(Some(TokenCSSPush {
            updated: 0,
            added: 0,
            in_place: true,
            issues,
        }));
    }
    let in_place = write_link(state, &link, &result.css, host)?;
    link.text = result.css;
    state.link = Some(link.clone());
    if in_place {
        sync_link(editor, graph, &link, host, None)?;
    }
    Ok(Some(TokenCSSPush {
        updated: result.updated,
        added: result.added,
        in_place,
        issues,
    }))
}

/// Pulls the linked stylesheet whenever it changes on disk, apart from the document's own
/// pushes, until the link changes or the document closes.
pub fn watch_token_css(
    graph: &Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    watching: bool,
) -> Result<(), String> {
    stop_watching(state, host);
    let Some(mut link) = state.link.clone() else {
        return Ok(());
    };
    link.watching = watching && is_writable_link(&link);
    state.link = Some(link.clone());
    remember_location(graph, &link, host);
    if !link.watching {
        return Ok(());
    }
    let generation = state.watch_generation;
    host.start_watcher(&link, generation)?;
    state.has_watcher = true;
    if state.watch_generation != generation {
        host.stop_watcher();
        state.has_watcher = false;
    }
    Ok(())
}

/// The file watcher saw a change on disk (`pullChanged`).
pub fn disk_changed(
    editor: &mut Editor,
    graph: &mut Graph,
    state: &mut TokenCssState,
    host: &mut impl TokenCssHost,
    locale: &str,
) -> Result<(), String> {
    let Some(mut link) = state.link.clone() else {
        return Ok(());
    };
    if !link.watching {
        return Ok(());
    }
    if !host.has_tab() {
        set_token_css_link(state, host, None);
        return Ok(());
    }
    match (|| -> Result<(), String> {
        link.text = read_link(&link, host)?;
        state.link = Some(link.clone());
        let result = sync_link(editor, graph, &link, host, None)?;
        if result.applied > 0
            && let Some(message) = ui_count(
                "notifications",
                "designTokensImported",
                locale,
                result.applied as f64,
            )
        {
            host.notice(NoticeLevel::Info, &message);
        }
        if !result.review.is_empty()
            && let Some(message) = ui_count(
                "notifications",
                "designTokensNeedReview",
                locale,
                result.review.len() as f64,
            )
        {
            host.notice(NoticeLevel::Warning, &message);
        }
        Ok(())
    })() {
        Ok(()) => Ok(()),
        Err(error) => {
            if let Some(message) = ui_message(
                "notifications",
                "operationFailed",
                locale,
                &[("error", error)],
            ) {
                host.notice(NoticeLevel::Error, &message);
            }
            Ok(())
        }
    }
}
