//! The Rust port of `rust/parity/app-documents/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-documents`.

use std::cmp::Ordering;
use std::collections::HashMap;

use app_documents::agents::{AgentSession, read_agent_session};
use app_documents::files::{
    basename, dirname, document_file_name, document_name_from_fig_path, document_path_for,
    download_name_from_path, fig_download_name, filename, is_fig_archive_name, join_path,
};
use app_documents::preferences::{
    PreferencesState, default_app_preferences, parse_app_preferences, read_stored_app_preferences,
    resolve_app_theme,
};
use app_documents::recent::{
    RecentDocument, compare_names, date_time_ms, forget_recent_documents, forget_recent_file,
    iso_from_ms, locale_lowercase, read_stored_recent_documents, recent_local_file_paths,
    remember_recent_file, resolve_recent_files_limit, validate_language_tag,
};
use app_documents::registry::{
    DocumentCommand, DocumentRegistry, PageRef, ResolveOptions, SessionDocumentState,
};
use app_documents::session::{SavedSession, SessionTab, session_of_tabs};
use serde_json::{Map, Value, json};

const INVALID_SCRIPT: &str = "{\"error\":\"invalid script\"}";

fn invalid_script() -> String {
    INVALID_SCRIPT.to_owned()
}

fn text(value: Option<&Value>, fallback: &str) -> String {
    value.and_then(Value::as_str).unwrap_or(fallback).to_owned()
}

fn text_value(value: &Value, key: &str) -> String {
    text(value.get(key), "")
}

fn bool_field(value: Option<&Value>, key: &str, fallback: bool) -> bool {
    value
        .and_then(|v| v.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(fallback)
}

fn as_object(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    }
}

/// `Number(value)` for the values a JSON script carries.
fn js_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(true)) => 1.0,
        Some(Value::Bool(false)) => 0.0,
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Some(Value::Array(items)) if items.is_empty() => 0.0,
        Some(Value::Array(items)) if items.len() == 1 => js_number(items.first()),
        Some(_) => f64::NAN,
    }
}

// --- session ops -----------------------------------------------------------------------------

fn session_json(session: &SavedSession) -> Value {
    let mut map = Map::new();
    let tabs: Vec<Value> = session
        .tabs
        .iter()
        .map(|tab| {
            let mut entry = Map::new();
            entry.insert("path".into(), Value::String(tab.path.clone()));
            if let Some(page_id) = &tab.page_id {
                entry.insert("pageId".into(), Value::String(page_id.clone()));
            }
            if let Some(notified) = tab.notified {
                entry.insert("notified".into(), Value::Bool(notified));
            }
            Value::Object(entry)
        })
        .collect();
    map.insert("tabs".into(), Value::Array(tabs));
    #[expect(clippy::cast_precision_loss, reason = "saved tab count is small")]
    let active_index = session.active_index as f64;
    map.insert("activeIndex".into(), json_number(active_index));
    Value::Object(map)
}

/// A JS number as JSON: whole numbers print without `.0`.
fn json_number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole finite number within the safe integer range"
        )]
        let integer = value as i64;
        json!(integer)
    } else {
        Value::Number(serde_json::Number::from_f64(value).unwrap_or_else(|| 0.into()))
    }
}

fn session_entries_from_input(
    tabs: &Value,
) -> Vec<(String, String, Option<String>, Option<String>)> {
    let Some(items) = tabs.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .map(|entry| {
            let id = text_value(entry, "id");
            let kind = text(entry.get("kind"), "document");
            let kind = if matches!(kind.as_str(), "home" | "new-file" | "document") {
                kind
            } else {
                "document".to_owned()
            };
            let path = entry.get("path").and_then(Value::as_str).map(str::to_owned);
            let page_id = Some(text_value(entry, "pageId"));
            (id, kind, path, page_id)
        })
        .collect()
}

fn session_of_tabs_op(script: &Map<String, Value>) -> Value {
    let entries = session_entries_from_input(script.get("tabs").unwrap_or(&Value::Null));
    let active = text(script.get("activeTabId"), "");
    let refs: Vec<(&str, &str, Option<&str>, Option<&str>)> = entries
        .iter()
        .map(|(id, kind, path, page)| {
            (id.as_str(), kind.as_str(), path.as_deref(), page.as_deref())
        })
        .collect();
    session_json(&session_of_tabs(&refs, &active))
}

fn remember_session_tabs_op(script: &Map<String, Value>) -> Value {
    let entries = session_entries_from_input(script.get("tabs").unwrap_or(&Value::Null));
    let active = text(script.get("activeTabId"), "");
    let refs: Vec<(&str, &str, Option<&str>, Option<&str>)> = entries
        .iter()
        .map(|(id, kind, path, page)| {
            (id.as_str(), kind.as_str(), path.as_deref(), page.as_deref())
        })
        .collect();
    let current = session_of_tabs(&refs, &active);
    let mut tabs = current.tabs.clone();
    if let Some(preserved) = script.get("preserved").and_then(Value::as_array) {
        for entry in preserved {
            let Some(object) = entry.as_object() else {
                continue;
            };
            let path = text(object.get("path"), "");
            if tabs.iter().any(|open| open.path == path) {
                continue;
            }
            let page_id = object.get("pageId").map(|value| text(Some(value), ""));
            let notified = object
                .get("notified")
                .map(|value| value.as_bool().unwrap_or(false));
            tabs.push(SessionTab {
                path,
                page_id,
                notified,
            });
        }
    }
    session_json(&SavedSession {
        tabs,
        active_index: current.active_index,
    })
}

fn with_home_pinned_op(script: &Map<String, Value>) -> Value {
    let tabs: Vec<(Option<Value>, bool)> = script
        .get("tabs")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|entry| {
                    (
                        entry.get("id").cloned(),
                        entry
                            .get("isHome")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let home_id = text(
        script.get("home").and_then(|home| home.get("id")),
        "new-home",
    );
    let pinned = if tabs.first().is_some_and(|(_, is_home)| *is_home) {
        tabs
    } else if let Some(at) = tabs.iter().position(|(_, is_home)| *is_home) {
        let mut rest = tabs;
        let home = rest.remove(at);
        let mut out = Vec::with_capacity(rest.len() + 1);
        out.push(home);
        out.extend(rest);
        out
    } else {
        let mut out = Vec::with_capacity(tabs.len() + 1);
        out.push((Some(Value::String(home_id)), true));
        out.extend(tabs);
        out
    };
    Value::Array(
        pinned
            .into_iter()
            .map(|(id, is_home)| {
                let mut map = Map::new();
                if let Some(id) = id {
                    map.insert("id".into(), id);
                }
                map.insert("isHome".into(), Value::Bool(is_home));
                Value::Object(map)
            })
            .collect(),
    )
}

fn read_agent_session_op(script: &Map<String, Value>) -> Value {
    match script.get("value").and_then(read_agent_session) {
        Some(session) => session.to_json(),
        None => Value::Null,
    }
}

// --- recent ops ------------------------------------------------------------------------------

/// `String(value)` for the values a document JSON object carries; missing reads as `undefined`.
fn js_to_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Bool(true)) => "true".to_owned(),
        Some(Value::Bool(false)) => "false".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => {
            if let Some(float) = number.as_f64()
                && float.is_finite()
                && float.fract() == 0.0
                && float.abs() <= 9_007_199_254_740_992.0
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "whole finite number within the safe integer range"
                )]
                let integer = float as i64;
                return integer.to_string();
            }
            number.to_string()
        }
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| js_to_string(Some(item)))
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

fn original_doc_name(value: &Value) -> String {
    js_to_string(value.get("name"))
}

fn original_doc_field(value: &Value, key: &str) -> String {
    js_to_string(value.get(key))
}

fn sort_recent_op(script: &Map<String, Value>) -> Result<Value, String> {
    let sort = text(script.get("sort"), "last-used");
    let locale = text(script.get("locale"), "en");
    let mut documents: Vec<Value> = script
        .get("documents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if sort == "name" {
        validate_language_tag(&locale)?;
        documents.sort_by(|left, right| {
            compare_names(&original_doc_name(left), &original_doc_name(right), &locale)
        });
    } else {
        let field = if sort == "created" {
            "createdAt"
        } else {
            "updatedAt"
        };
        documents.sort_by(|left, right| {
            let left_time = date_time_ms(&original_doc_field(left, field));
            let right_time = date_time_ms(&original_doc_field(right, field));
            let delta = right_time - left_time;
            if delta > 0.0 {
                Ordering::Greater
            } else if delta < 0.0 {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        });
    }
    Ok(Value::Array(documents))
}

fn matching_recent_op(script: &Map<String, Value>) -> Result<Value, String> {
    let query = text(script.get("query"), "");
    let locale = text(script.get("locale"), "en");
    let documents: Vec<Value> = script
        .get("documents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if query.is_empty() {
        return Ok(Value::Array(documents));
    }
    if documents.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }
    validate_language_tag(&locale)?;
    let matched: Vec<Value> = documents
        .into_iter()
        .filter(|document| {
            let kind = document.get("kind").and_then(Value::as_str).unwrap_or("");
            let second = if kind == "local" {
                original_doc_field(document, "path")
            } else {
                original_doc_field(document, "documentId")
            };
            let haystack = format!("{}\n{}", original_doc_name(document), second);
            locale_lowercase(&haystack, &locale).contains(&query)
        })
        .collect();
    Ok(Value::Array(matched))
}

fn run_recent_store(script: &Map<String, Value>) -> Value {
    let raw_now = text(script.get("now"), "2026-01-01T00:00:00.000Z");
    let now = iso_from_ms(date_time_ms(&raw_now));
    let mut limit: i64 = 10;
    let mut documents: Vec<RecentDocument> = Vec::new();
    let mut results: Vec<Value> = Vec::new();
    if let Some(ops) = script.get("ops").and_then(Value::as_array) {
        for op in ops {
            let kind = text_value(op, "op");
            match kind.as_str() {
                "limit" => {
                    let number = js_number(op.get("value"));
                    let value = if number.is_finite() {
                        Value::from(number)
                    } else {
                        Value::Null
                    };
                    limit = resolve_recent_files_limit(Some(&value));
                    results.push(json!(limit));
                }
                "remember" => {
                    let path = text_value(op, "path");
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    documents = remember_recent_file(&documents, cap, &path, &now);
                    results.push(Value::Null);
                }
                "forgetId" => {
                    let id = text_value(op, "id");
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    documents = forget_recent_documents(&documents, cap, &[id]);
                    results.push(Value::Null);
                }
                "forgetIds" => {
                    let ids: Vec<String> = op
                        .get("ids")
                        .and_then(Value::as_array)
                        .map(|items| items.iter().map(|id| text(Some(id), "")).collect())
                        .unwrap_or_default();
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    documents = forget_recent_documents(&documents, cap, &ids);
                    results.push(Value::Null);
                }
                "forgetFile" => {
                    let path = text_value(op, "path");
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    documents = forget_recent_file(&documents, cap, &path);
                    results.push(Value::Null);
                }
                "clear" => {
                    documents.clear();
                    results.push(Value::Null);
                }
                "state" => {
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    let listed: Vec<Value> = documents
                        .iter()
                        .take(cap)
                        .map(RecentDocument::to_json)
                        .collect();
                    let local_paths: Vec<Value> = recent_local_file_paths(&documents, cap)
                        .into_iter()
                        .map(Value::String)
                        .collect();
                    results.push(json!({"documents": listed, "localPaths": local_paths}));
                }
                "localAt" => {
                    let index = js_number(op.get("index"));
                    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
                    let cap = limit as usize;
                    let paths = recent_local_file_paths(&documents, cap);
                    let found = if index.is_finite()
                        && index.fract() == 0.0
                        && index >= 0.0
                        && index < paths.len() as f64
                    {
                        #[expect(clippy::cast_sign_loss, reason = "checked non-negative index")]
                        paths.get(index as usize).cloned()
                    } else {
                        None
                    };
                    results.push(found.map_or(Value::Null, Value::String));
                }
                _ => results.push(json!({"error": format!("unknown op {kind}")})),
            }
        }
    }
    json!({"results": results})
}

// --- automation settings ---------------------------------------------------------------------

fn run_automation_settings(script: &Map<String, Value>) -> Value {
    let mut state = PreferencesState::default();
    let mut results: Vec<Value> = Vec::new();
    if let Some(ops) = script.get("ops").and_then(Value::as_array) {
        for op in ops {
            match text_value(op, "op").as_str() {
                "state" => {
                    results.push(json!({
                        "theme": state.theme,
                        "settings": state.read_automation_settings()
                    }));
                }
                "update" => {
                    let input = op.get("input").unwrap_or(&Value::Null);
                    match state.update_automation_settings(input) {
                        Ok(settings) => results.push(json!({"settings": settings})),
                        Err(error) => results.push(json!({"error": error})),
                    }
                }
                other => results.push(json!({"error": format!("unknown op {other}")})),
            }
        }
    }
    json!({"results": results})
}

// --- registry + automation targets -----------------------------------------------------------

struct SymbolEntry {
    real: String,
    sym: String,
    pages: Vec<String>,
}

struct Symbols {
    forward: HashMap<String, String>,
    reverse: HashMap<String, String>,
    entries: Vec<SymbolEntry>,
}

impl Symbols {
    fn new() -> Self {
        Self {
            forward: HashMap::new(),
            reverse: HashMap::new(),
            entries: Vec::new(),
        }
    }

    fn sym(&mut self, registry: &DocumentRegistry, id: &str) -> String {
        if let Some(existing) = self.forward.get(id) {
            return existing.clone();
        }
        let next = format!("T{}", self.forward.len() + 1);
        self.forward.insert(id.to_owned(), next.clone());
        self.reverse.insert(next.clone(), id.to_owned());
        let pages = registry
            .get_tab(id)
            .map(|tab| tab.pages.iter().map(|page| page.id.clone()).collect())
            .unwrap_or_default();
        self.entries.push(SymbolEntry {
            real: id.to_owned(),
            sym: next.clone(),
            pages,
        });
        next
    }
}

fn resolve_ref(
    registry: &DocumentRegistry,
    symbols: &Symbols,
    reference: Option<&Value>,
) -> Option<String> {
    let reference = reference?;
    let text = reference.as_str()?;
    if let Some(real) = symbols.reverse.get(text) {
        return Some(real.clone());
    }
    if text == "active" {
        let active = registry.active_tab_id();
        if active.is_empty() {
            return None;
        }
        return Some(active.to_owned());
    }
    if text == "home" {
        return registry
            .tabs()
            .iter()
            .find(|tab| tab.is_home())
            .map(|tab| tab.id.clone());
    }
    None
}

fn tab_for_front(
    registry: &DocumentRegistry,
    symbols: &Symbols,
    front: Option<&Value>,
) -> Option<String> {
    if let Some(reference) = front
        && let Some(id) = resolve_ref(registry, symbols, Some(reference))
        && registry.get_tab(&id).is_some()
    {
        return Some(id);
    }
    let active = registry.active_tab_id();
    if !active.is_empty() && registry.get_tab(active).is_some() {
        return Some(active.to_owned());
    }
    registry.tabs().first().map(|tab| tab.id.clone())
}

fn page_symbol(
    registry: &DocumentRegistry,
    symbols: &mut Symbols,
    tab_id: &str,
    page_id: &str,
) -> String {
    let sym = symbols.sym(registry, tab_id);
    let Some(tab) = registry.get_tab(tab_id) else {
        return page_id.to_owned();
    };
    match tab.pages.iter().position(|page| page.id == page_id) {
        Some(index) => format!("P:{sym}:{}", index + 1),
        None => page_id.to_owned(),
    }
}

fn translate_document_id(symbols: &Symbols, raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("main:")
        && is_symbol(rest)
    {
        return match symbols.reverse.get(rest) {
            Some(real) => format!("main:{real}"),
            None => raw.to_owned(),
        };
    }
    if is_symbol(raw) {
        return symbols
            .reverse
            .get(raw)
            .cloned()
            .unwrap_or_else(|| raw.to_owned());
    }
    raw.to_owned()
}

fn is_symbol(text: &str) -> bool {
    text.strip_prefix('T')
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))
}

fn translate_page_id(registry: &DocumentRegistry, symbols: &Symbols, raw: &str) -> String {
    let Some(rest) = raw.strip_prefix("P:") else {
        return raw.to_owned();
    };
    let Some((symbol, index_text)) = rest.rsplit_once(':') else {
        return raw.to_owned();
    };
    let Ok(index) = index_text.parse::<usize>() else {
        return raw.to_owned();
    };
    let Some(real_tab) = symbols.reverse.get(symbol) else {
        return raw.to_owned();
    };
    let Some(tab) = registry.get_tab(real_tab) else {
        return raw.to_owned();
    };
    match index.checked_sub(1).and_then(|at| tab.pages.get(at)) {
        Some(page) => page.id.clone(),
        None => raw.to_owned(),
    }
}

fn normalize_string(symbols: &Symbols, value: &str) -> String {
    let mut replacements: Vec<(String, String)> = Vec::new();
    for entry in &symbols.entries {
        for (index, page_id) in entry.pages.iter().enumerate() {
            replacements.push((page_id.clone(), format!("P:{}:{}", entry.sym, index + 1)));
        }
        if !entry.real.is_empty() {
            replacements.push((entry.real.clone(), entry.sym.clone()));
        }
    }
    replacements.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    let mut out = value.to_owned();
    for (real, sym) in replacements {
        if !real.is_empty() && out.contains(&real) {
            out = out.replace(&real, &sym);
        }
    }
    out
}

fn normalize_value(symbols: &Symbols, value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(normalize_string(symbols, text)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| normalize_value(symbols, item))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, item) in map {
                out.insert(key.clone(), normalize_value(symbols, item));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn snapshot_tabs(registry: &DocumentRegistry, symbols: &mut Symbols) -> Value {
    let ids: Vec<String> = registry.tabs().iter().map(|tab| tab.id.clone()).collect();
    for id in &ids {
        symbols.sym(registry, id);
    }
    let active = registry.active_tab_id();
    let active_value = if active.is_empty() {
        Value::Null
    } else {
        Value::String(symbols.sym(registry, active))
    };
    let tabs: Vec<Value> = registry
        .tabs()
        .iter()
        .map(|tab| {
            json!({
                "id": symbols.sym(registry, &tab.id),
                "kind": tab.kind.as_str(),
                "isActive": tab.id == active
            })
        })
        .collect();
    let all: Vec<Value> = registry
        .tabs()
        .iter()
        .map(|tab| {
            let mut map = Map::new();
            map.insert("id".into(), Value::String(symbols.sym(registry, &tab.id)));
            map.insert("name".into(), Value::String(tab.name.clone()));
            map.insert("isHome".into(), Value::Bool(tab.is_home()));
            map.insert("isNewFile".into(), Value::Bool(tab.is_new_file()));
            map.insert(
                "isDirty".into(),
                Value::Bool(tab.is_document() && tab.dirty),
            );
            map.insert(
                "isPreparing".into(),
                Value::Bool(tab.preparation_progress.is_some()),
            );
            map.insert("isActive".into(), Value::Bool(tab.id == active));
            Value::Object(map)
        })
        .collect();
    json!({
        "active": active_value,
        "showsDocument": registry.shows_document(),
        "count": registry.tab_count(),
        "tabs": tabs,
        "allTabs": all
    })
}

fn record_names_node(value: &Value) -> bool {
    const NODE_ID_FIELDS: [&str; 7] = [
        "id",
        "ids",
        "node_id",
        "node_ids",
        "parent_id",
        "root_id",
        "target_id",
    ];
    let Some(map) = value.as_object() else {
        return false;
    };
    for field in NODE_ID_FIELDS {
        match map.get(field) {
            Some(Value::String(text)) if !text.is_empty() => return true,
            Some(Value::Array(items))
                if items
                    .iter()
                    .any(|item| item.as_str().is_some_and(|text| !text.is_empty())) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn call_names_node(command: &str, args: &Map<String, Value>) -> bool {
    if command == "tool"
        && let Some(Value::Object(inner)) = args.get("args")
    {
        return record_names_node(&Value::Object(inner.clone()));
    }
    record_names_node(&Value::Object(args.clone()))
}

fn harness_page(tab_id: &str) -> PageRef {
    PageRef {
        id: format!("{tab_id}:page"),
        name: "Page 1".to_owned(),
    }
}

/// The parity harness's editor store gives every tab one page, "Page 1".
fn inject_harness_pages(registry: &mut DocumentRegistry) {
    let missing: Vec<(String, PageRef)> = registry
        .tabs()
        .iter()
        .filter(|tab| tab.pages.is_empty())
        .map(|tab| (tab.id.clone(), harness_page(&tab.id)))
        .collect();
    for (id, page) in missing {
        let page_id = page.id.clone();
        registry.set_tab_pages(&id, vec![page], &page_id);
    }
}

fn recent_files_for_handler(documents: &[RecentDocument], limit: i64) -> Vec<Value> {
    #[expect(clippy::cast_sign_loss, reason = "limit is 1..=1000")]
    let cap = limit as usize;
    documents
        .iter()
        .take(cap)
        .filter_map(|document| match document {
            RecentDocument::Local {
                path,
                name,
                updated_at,
                ..
            } => Some(json!({"path": path, "name": name, "updated_at": updated_at})),
            RecentDocument::Storage { .. } => None,
        })
        .collect()
}

fn attach_and_session(
    registry: &mut DocumentRegistry,
    args: &Map<String, Value>,
) -> (Value, Option<AgentSession>) {
    registry.attach_caller_value(&Value::Object(args.clone()))
}

async fn run_registry_script(script: &Map<String, Value>) -> Result<Value, String> {
    let mut registry = DocumentRegistry::new();
    registry.blank_document_page = Some(harness_page);
    let mut symbols = Symbols::new();
    let mut prefs = PreferencesState::default();
    let documents: Vec<RecentDocument> = Vec::new();
    let mut results: Vec<Value> = Vec::new();
    let ops = script
        .get("ops")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for step in &ops {
        inject_harness_pages(&mut registry);
        let op = step.as_object().cloned().unwrap_or_default();
        let kind = text_value(step, "op");
        let outcome: Result<Value, String> = (|| match kind.as_str() {
            "home" => {
                let id = registry.create_home_tab();
                inject_harness_pages(&mut registry);
                Ok(Value::String(symbols.sym(&registry, &id)))
            }
            "newFile" => {
                let id = registry.open_new_file_tab();
                inject_harness_pages(&mut registry);
                Ok(Value::String(symbols.sym(&registry, &id)))
            }
            "newDoc" => {
                let active = bool_field(Some(step), "active", true);
                let id = registry.create_tab(active);
                inject_harness_pages(&mut registry);
                Ok(Value::String(symbols.sym(&registry, &id)))
            }
            "createDocument" => {
                let kind = text(op.get("documentKind"), "design");
                let kind = if kind == "board" { "board" } else { "design" };
                let id = registry.create_document_tab(kind);
                inject_harness_pages(&mut registry);
                Ok(Value::String(symbols.sym(&registry, &id)))
            }
            "showNewTab" => {
                registry.show_new_tab();
                inject_harness_pages(&mut registry);
                let active = registry.active_tab_id().to_owned();
                Ok(if active.is_empty() {
                    Value::Null
                } else {
                    Value::String(symbols.sym(&registry, &active))
                })
            }
            "ensureHome" => {
                registry.ensure_home_tab();
                inject_harness_pages(&mut registry);
                let active = registry.active_tab_id().to_owned();
                Ok(if active.is_empty() {
                    Value::Null
                } else {
                    Value::String(symbols.sym(&registry, &active))
                })
            }
            "untargetedEdit" => {
                let id = app_documents::registry::new_tab_for_untargeted_edit(&mut registry);
                inject_harness_pages(&mut registry);
                Ok(Value::String(symbols.sym(&registry, &id)))
            }
            "switch" => match resolve_ref(&registry, &symbols, op.get("tab")) {
                Some(id) => Ok(Value::Bool(registry.switch_tab(&id))),
                None => Ok(Value::Bool(false)),
            },
            "switchAdjacent" => {
                let step_number = js_number(op.get("step"));
                let step = if step_number == -1.0 { -1 } else { 1 };
                registry.switch_adjacent_tab(step);
                let active = registry.active_tab_id().to_owned();
                Ok(if active.is_empty() {
                    Value::Null
                } else {
                    Value::String(symbols.sym(&registry, &active))
                })
            }
            "close" => {
                let Some(id) = resolve_ref(&registry, &symbols, op.get("tab")) else {
                    return Ok(json!({"error": "unknown tab"}));
                };
                registry.close_tab(&id);
                Ok(Value::Null)
            }
            "tabs" => Ok(snapshot_tabs(&registry, &mut symbols)),
            "expireQuiet" => {
                let session = text_value(step, "session");
                registry.expire_session_document_when_quiet(&session);
                Ok(Value::Null)
            }
            "rememberSession" => {
                let session = text_value(step, "session");
                let Some(id) = resolve_ref(&registry, &symbols, op.get("tab")) else {
                    return Ok(json!({"error": "unknown tab"}));
                };
                let owns = bool_field(Some(step), "owns", false);
                registry.remember_session_document(&session, &id, owns);
                Ok(Value::Null)
            }
            "markClosed" => {
                let session = text_value(step, "session");
                registry.mark_session_document_closed(&session);
                Ok(Value::Null)
            }
            "forgetSession" => {
                let session = text_value(step, "session");
                registry.forget_session_document(&session);
                Ok(Value::Null)
            }
            "advance" => {
                let ms = js_number(op.get("ms"));
                registry.advance_time(if ms.is_finite() { ms } else { 0.0 });
                Ok(Value::Null)
            }
            "sessionState" => {
                let session = text_value(step, "session");
                Ok(match registry.session_document(&session) {
                    SessionDocumentState::None => Value::String("none".into()),
                    SessionDocumentState::Closed => Value::String("closed".into()),
                    SessionDocumentState::Open { tab_id, owns } => {
                        json!({"tabId": symbols.sym(&registry, &tab_id), "owns": owns})
                    }
                })
            }
            "callNamesNode" => {
                let command = text(op.get("command"), "tool");
                let args = as_object(op.get("args"));
                Ok(Value::Bool(call_names_node(&command, &args)))
            }
            "stripTargetArgs" => {
                let args = as_object(op.get("args"));
                let out = DocumentRegistry::strip_automation_target_args(&args);
                Ok(Value::Object(out))
            }
            "list" => {
                let Some(front_id) = tab_for_front(&registry, &symbols, op.get("front")) else {
                    return Ok(Value::Array(Vec::new()));
                };
                let _ = front_id;
                let ids: Vec<String> = registry.tabs().iter().map(|tab| tab.id.clone()).collect();
                for id in &ids {
                    symbols.sym(&registry, id);
                }
                let listed = Value::Array(registry.list_automation_documents());
                Ok(normalize_value(&symbols, &listed))
            }
            "resolve" => {
                let Some(front_id) = tab_for_front(&registry, &symbols, op.get("front")) else {
                    return Ok(json!({"error": "no tabs"}));
                };
                let options_object = as_object(op.get("options"));
                let args = as_object(op.get("args"));
                let command =
                    match text_value(&Value::Object(options_object.clone()), "documentCommand")
                        .as_str()
                    {
                        "close" => Some(DocumentCommand::Close),
                        "save" => Some(DocumentCommand::Save),
                        _ => None,
                    };
                let resolve_options = ResolveOptions {
                    edit: bool_field(Some(&Value::Object(options_object.clone())), "edit", false),
                    front_tab_id: Some(front_id),
                    session_id: options_object
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    document_command: command,
                    names_node: bool_field(
                        Some(&Value::Object(options_object.clone())),
                        "namesNode",
                        false,
                    ),
                    cli_facing: bool_field(
                        Some(&Value::Object(options_object.clone())),
                        "cliFacing",
                        false,
                    ),
                    selection_only: bool_field(
                        Some(&Value::Object(options_object.clone())),
                        "selectionOnly",
                        false,
                    ),
                };
                let document_id = args
                    .get("document_id")
                    .and_then(Value::as_str)
                    .map(|raw| translate_document_id(&symbols, raw));
                let page_id = args
                    .get("page_id")
                    .and_then(Value::as_str)
                    .map(|raw| translate_page_id(&registry, &symbols, raw));
                let document_id = document_id.as_deref();
                let page_id = page_id.as_deref();
                match registry.resolve_automation_target(document_id, page_id, &resolve_options) {
                    Ok(target) => {
                        let sym = symbols.sym(&registry, &target.tab_id);
                        let page =
                            page_symbol(&registry, &mut symbols, &target.tab_id, &target.page_id);
                        let mut out = Map::new();
                        out.insert("documentId".into(), Value::String(sym));
                        out.insert(
                            "documentName".into(),
                            Value::String(target.document_name.clone()),
                        );
                        if let Some(path) = &target.path
                            && !path.is_empty()
                        {
                            out.insert("path".into(), Value::String(path.clone()));
                        }
                        out.insert("pageId".into(), Value::String(page));
                        out.insert("pageName".into(), Value::String(target.page_name.clone()));
                        out.insert("openedForCall".into(), Value::Bool(target.opened_for_call));
                        Ok(Value::Object(out))
                    }
                    Err(message) => {
                        for id in registry
                            .tabs()
                            .iter()
                            .map(|tab| tab.id.clone())
                            .collect::<Vec<_>>()
                        {
                            symbols.sym(&registry, &id);
                        }
                        let normalized = normalize_string(&symbols, &message);
                        Ok(json!({"error": normalized}))
                    }
                }
            }
            "agentSessionClosed" => {
                if tab_for_front(&registry, &symbols, op.get("front")).is_none() {
                    return Ok(json!({"error": "no tabs"}));
                }
                let args = as_object(op.get("args"));
                let _ = attach_and_session(&mut registry, &args);
                if let Some(session) = args.get("session").and_then(Value::as_str) {
                    registry.end_agent_session(session);
                }
                Ok(json!({"reply": {"ok": true, "result": null}}))
            }
            "handleCommand" => {
                if tab_for_front(&registry, &symbols, op.get("front")).is_none() {
                    return Ok(json!({"error": "no tabs"}));
                }
                let args = as_object(op.get("args"));
                let _ = attach_and_session(&mut registry, &args);
                let command = text(op.get("command"), "");
                match command.as_str() {
                    "agent_session_closed" => {
                        if let Some(session) = args.get("session").and_then(Value::as_str) {
                            registry.end_agent_session(session);
                        }
                        Ok(json!({"reply": {"ok": true, "result": null}}))
                    }
                    "list_recent_files" => Ok(json!({
                        "reply": {"ok": true, "result": {"files": recent_files_for_handler(&documents, 10)}}
                    })),
                    "get_settings" => Ok(json!({
                        "reply": {"ok": true, "result": {"settings": prefs.read_automation_settings()}}
                    })),
                    "update_settings" => {
                        let settings = match args.get("settings") {
                            None | Some(Value::Null) => Value::Object(Map::new()),
                            Some(value) => value.clone(),
                        };
                        match prefs.update_automation_settings(&settings) {
                            Ok(settings) => Ok(json!({
                                "reply": {"ok": true, "result": {"settings": settings}}
                            })),
                            Err(error) => Ok(json!({"error": error})),
                        }
                    }
                    other => Ok(json!({"error": format!("Unknown command: {other}")})),
                }
            }
            other => Ok(json!({"error": format!("unknown op {other}")})),
        })();
        match outcome {
            Ok(value) => results.push(value),
            Err(message) => results.push(json!({"error": message})),
        }
    }
    Ok(json!({"results": results}))
}

// --- dispatcher ------------------------------------------------------------------------------

async fn run_script(script: &Map<String, Value>) -> Result<Value, String> {
    let op = text(script.get("op"), "");
    let value = match op.as_str() {
        "sessionOfTabs" => session_of_tabs_op(script),
        "rememberSessionTabs" => remember_session_tabs_op(script),
        "withHomePinned" => with_home_pinned_op(script),
        "readAgentSession" => read_agent_session_op(script),
        "resolveRecentFilesLimit" => {
            json!(resolve_recent_files_limit(script.get("value")))
        }
        "isRecentFilesSort" => Value::Bool(
            script
                .get("value")
                .and_then(Value::as_str)
                .is_some_and(|sort| matches!(sort, "last-used" | "name" | "created")),
        ),
        "sortRecentDocuments" => sort_recent_op(script)?,
        "readStoredRecentDocuments" => Value::Array(
            read_stored_recent_documents(&text(script.get("raw"), ""))
                .iter()
                .map(RecentDocument::to_json)
                .collect(),
        ),
        "matchingRecentFiles" => matching_recent_op(script)?,
        "recentStore" => run_recent_store(script),
        "parseAppPreferences" => parse_app_preferences(script.get("value").unwrap_or(&Value::Null)),
        "readStoredAppPreferences" => read_stored_app_preferences(&text(script.get("raw"), "")),
        "appPreferencesDefaults" => default_app_preferences(),
        "resolveAppTheme" => {
            let prefers_dark = script
                .get("prefersDark")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Value::String(resolve_app_theme(script.get("setting"), prefers_dark).to_owned())
        }
        "automationSettings" => run_automation_settings(script),
        "isFigArchiveName" => Value::Bool(is_fig_archive_name(&text(script.get("name"), ""))),
        "documentFileName" => Value::String(document_file_name(
            &text(script.get("name"), ""),
            &text(script.get("kind"), "design"),
        )),
        "documentPathFor" => Value::String(document_path_for(
            &text(script.get("path"), ""),
            &text(script.get("kind"), "design"),
        )),
        "documentNameFromFigPath" => {
            Value::String(document_name_from_fig_path(&text(script.get("path"), "")))
        }
        "downloadNameFromPath" => {
            Value::String(download_name_from_path(&text(script.get("path"), "")))
        }
        "figDownloadName" => Value::String(fig_download_name(
            &text(script.get("fileName"), ""),
            &text(script.get("sourceFormat"), ""),
        )),
        "filename" => match filename(&text(script.get("path"), "")) {
            Some(name) => Value::String(name),
            None => Value::Null,
        },
        "basename" => Value::String(basename(&text(script.get("path"), ""))),
        "dirname" => Value::String(dirname(&text(script.get("path"), ""))),
        "join" => Value::String(join_path(
            &text(script.get("dir"), ""),
            &text(script.get("file"), ""),
        )),
        "registry" => run_registry_script(script).await?,
        _ => json!({"error": "unknown op"}),
    };
    Ok(value)
}

/// `JSON.stringify` prints a whole number without `.0`: keep preserved script values in JS form.
fn js_json_value(value: Value) -> Value {
    match value {
        Value::Number(number) => {
            if let Some(float) = number.as_f64()
                && number.is_f64()
                && float.is_finite()
                && float.fract() == 0.0
                && float.abs() <= 9_007_199_254_740_992.0
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "whole finite number within the safe integer range"
                )]
                let integer = float as i64;
                return json!(integer);
            }
            Value::Number(number)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(js_json_value).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, js_json_value(item)))
                .collect(),
        ),
        other => other,
    }
}

pub async fn run_app_documents_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(invalid_script()),
    };
    let Value::Object(map) = parsed else {
        return Ok(invalid_script());
    };
    match run_script(&map).await {
        Ok(Value::Null) => Ok("null".to_owned()),
        Ok(value) => {
            serde_json::to_string(&js_json_value(value)).map_err(|error| error.to_string())
        }
        Err(error) => Ok(serde_json::to_string(&json!({"error": error}))
            .unwrap_or_else(|_| "{\"error\":\"serialize\"}".to_owned())),
    }
}
