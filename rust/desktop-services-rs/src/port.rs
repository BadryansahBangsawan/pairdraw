//! The Rust port of `rust/parity/desktop-services/driver.ts`: the same JSON script, executed on
//! `rust/shared/desktop-services`.

mod pinned;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;

use std::cell::Cell;

use desktop_services::atomic_write::WriteDocumentErrorCode;
use desktop_services::autosave::{AutosaveMachine, SaveOutcome};
use desktop_services::close::{
    CloseChoice, CloseResult, DocumentState, ReviewUnsavedChoice, confirm_all_documents,
    confirm_document_close,
};
use desktop_services::identity::{
    DocumentSourceIdentity, has_file_identity, stored_identity_matches_file,
};
use desktop_services::recovery::{
    FILE_BACKUP_UNCLAIMED_MS, RecoverySnapshot, RecoverySnapshotInput, RecoverySnapshotMeta,
    RecoveryStore, StoredSourceIdentity, find_file_backups, listed_at_startup,
    recovery_snapshot_meta_with_length, remove_file_backups, take_file_backup,
};
use desktop_services::save::{
    SaveFailure, direct_save_format_for_source, parse_document_write_error,
    save_failure_from_dom_exception, save_failure_from_message, save_failure_from_structured,
    save_format_for_extension,
};
use desktop_services::watch::{WatchAction, watch_event_action};
use serde_json::{Value, json};

const INVALID_SCRIPT: &str = "{\"error\":\"invalid script\"}";

fn invalid_script() -> String {
    INVALID_SCRIPT.to_owned()
}

fn identity_from_json(value: Option<&Value>) -> DocumentSourceIdentity {
    let Some(object) = value.and_then(Value::as_object) else {
        return DocumentSourceIdentity::default();
    };
    DocumentSourceIdentity {
        handle_name: object
            .get("handleName")
            .and_then(Value::as_str)
            .map(str::to_owned),
        path: object
            .get("path")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

/// `String(n)` for a JS number: fixed decimal for `[1e-6, 1e21)`, exponent form otherwise.
fn js_number_to_string(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN".to_owned()
        } else if value > 0.0 {
            "Infinity".to_owned()
        } else {
            "-Infinity".to_owned()
        };
    }
    let abs = value.abs();
    if abs >= 1e21 || abs < 1e-6 {
        let formatted = format!("{value:e}");
        if let Some((mantissa, exponent)) = formatted.split_once('e') {
            let (sign, digits) = match exponent.strip_prefix('-') {
                Some(rest) => ("-", rest),
                None => ("+", exponent.strip_prefix('+').unwrap_or(exponent)),
            };
            return format!("{mantissa}e{sign}{digits}");
        }
        return formatted;
    }
    format!("{value}")
}

fn js_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn write_js_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => {
            out.push_str(&js_number_to_string(number.as_f64().unwrap_or(0.0)));
        }
        Value::String(text) => out.push_str(&js_quote(text)),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_js_json(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&js_quote(key));
                out.push(':');
                write_js_json(item, out);
            }
            out.push('}');
        }
    }
}

/// `JSON.stringify` of a value, with JS number formatting.
fn js_json(value: &Value) -> String {
    let mut out = String::new();
    write_js_json(value, &mut out);
    out
}

fn js_string_to_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    if trimmed == "Infinity" || trimmed == "+Infinity" {
        return f64::INFINITY;
    }
    if trimmed == "-Infinity" {
        return f64::NEG_INFINITY;
    }
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let mut chars = unsigned.chars();
    let mut digits = false;
    let mut dot = false;
    let mut exponent = false;
    let mut valid = true;
    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            digits = true;
        } else if ch == '.' && !dot && !exponent {
            dot = true;
        } else if (ch == 'e' || ch == 'E') && digits && !exponent {
            exponent = true;
            digits = false;
            if matches!(chars.clone().next(), Some('+') | Some('-')) {
                chars.next();
            }
            if !chars
                .clone()
                .next()
                .is_some_and(|next| next.is_ascii_digit())
            {
                valid = false;
                break;
            }
        } else {
            valid = false;
            break;
        }
    }
    if !valid || !digits {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS ToNumber for a JSON value.
fn js_to_number(value: Option<&Value>) -> f64 {
    match value {
        None | Some(Value::Null) => 0.0,
        Some(Value::Bool(value)) => {
            if *value {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => js_string_to_number(text),
        Some(Value::Array(items)) => {
            let joined = items
                .iter()
                .map(|item| match item {
                    Value::Null => String::new(),
                    other => js_string(other),
                })
                .collect::<Vec<_>>()
                .join(",");
            js_string_to_number(&joined)
        }
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// `value ?? default` for numeric config fields.
fn js_nullish_number(value: Option<&Value>, default: f64) -> f64 {
    match value {
        None | Some(Value::Null) => default,
        Some(value) => js_to_number(Some(value)),
    }
}

/// `new Uint8Array(length).length` for a JSON value, with V8's checks.
fn js_typed_array_length(value: Option<&Value>) -> Result<u64, String> {
    let number = js_to_number(value);
    if number.is_nan() {
        return Ok(0);
    }
    let truncated = number.trunc();
    if truncated < 0.0 || truncated > 9_007_199_254_740_991.0 {
        return Err(format!(
            "Invalid typed array length: {}",
            js_number_to_string(number)
        ));
    }
    if truncated >= 9_007_199_254_740_991.0 {
        return Err("Array buffer allocation failed".to_owned());
    }
    Ok(truncated as u64)
}

/// The store holds the raw entry objects (the TS fake store echoes them unchanged) and projects
/// each one onto the typed meta the shared recovery rules read.
enum DriverStore {
    Entries(Vec<Value>),
}

fn typed_meta_from_raw(raw: &Value) -> RecoverySnapshotMeta {
    let object = raw.as_object();
    let id = match object.and_then(|object| object.get("id")) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => js_string(other),
        None => String::new(),
    };
    let document_name = object
        .and_then(|object| object.get("documentName"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let updated_at = object
        .and_then(|object| object.get("updatedAt"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let byte_length = object
        .and_then(|object| object.get("byteLength"))
        .map(|value| {
            let number = js_to_number(Some(value));
            if number.is_finite() && number > 0.0 {
                number.trunc() as u64
            } else {
                0
            }
        })
        .unwrap_or(0);
    let format_version = object
        .and_then(|object| object.get("formatVersion"))
        .and_then(Value::as_u64)
        .and_then(|value| u8::try_from(value).ok())
        .unwrap_or(1);
    let source = match object.and_then(|object| object.get("source")) {
        Some(Value::Object(source)) => Some(StoredSourceIdentity {
            handle_name: source
                .get("handleName")
                .and_then(Value::as_str)
                .map(str::to_owned),
            path: match source.get("path") {
                Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
                Some(value) if js_truthy(Some(value)) => Some("\u{0}".to_owned()),
                _ => None,
            },
            file: None,
        }),
        Some(value) if js_truthy(Some(value)) => Some(StoredSourceIdentity::default()),
        _ => None,
    };
    RecoverySnapshotMeta {
        id,
        document_name,
        updated_at,
        byte_length,
        format_version,
        source,
    }
}

impl RecoveryStore for DriverStore {
    fn list(&mut self) -> io::Result<Vec<RecoverySnapshotMeta>> {
        let DriverStore::Entries(entries) = self;
        Ok(entries.iter().map(typed_meta_from_raw).collect())
    }

    fn read(&mut self, _id: &str) -> io::Result<Option<RecoverySnapshot>> {
        Ok(None)
    }

    fn write(&mut self, _input: RecoverySnapshotInput) -> io::Result<RecoverySnapshotMeta> {
        Err(io::Error::other("not used by the driver"))
    }

    fn remove(&mut self, id: &str) -> io::Result<()> {
        let DriverStore::Entries(entries) = self;
        entries.retain(|raw| typed_meta_from_raw(raw).id != id);
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        let DriverStore::Entries(entries) = self;
        entries.clear();
        Ok(())
    }
}

fn entries_from_json(script: &Value) -> Result<Vec<Value>, String> {
    Ok(script
        .get("entries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

fn raw_for_meta(entries: &[Value], meta: &RecoverySnapshotMeta) -> Value {
    entries
        .iter()
        .find(|raw| typed_meta_from_raw(raw).id == meta.id)
        .cloned()
        .unwrap_or_else(|| serde_json::to_value(meta).unwrap_or(Value::Null))
}

fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn op_confirm_document_close(script: &Value) -> Value {
    let dirty = Cell::new(js_truthy(script.get("hasUnsaved")));
    let has_unsaved_after_save = match script.get("hasUnsavedAfterSave") {
        None => false,
        Some(value) => js_truthy(Some(value)),
    };
    let saved = js_truthy(script.get("saved"));
    let choice = match script.get("choice") {
        Some(Value::String(text)) => match text.as_str() {
            "save" => Some(CloseChoice::Save),
            "discard" => Some(CloseChoice::Discard),
            "cancel" => Some(CloseChoice::Cancel),
            _ => None,
        },
        _ => None,
    };
    let Some(choice) = choice else {
        // Beyond the TS type: `if (choice !== 'save') return choice` returns any other value
        // unchanged (or `saved` when clean); an absent choice becomes JSON null in the driver.
        if !dirty.get() {
            return Value::String("saved".to_owned());
        }
        return match script.get("choice") {
            Some(value) => value.clone(),
            None => Value::Null,
        };
    };
    let result = confirm_document_close(
        || dirty.get(),
        || choice,
        || {
            dirty.set(has_unsaved_after_save);
            saved
        },
    );
    Value::String(
        match result {
            CloseResult::Saved => "saved",
            CloseResult::Discard => "discard",
            CloseResult::Cancel => "cancel",
        }
        .to_owned(),
    )
}

#[derive(Clone)]
struct DocJson {
    id: i64,
    name: String,
    dirty: bool,
}

fn js_same_value_zero(first: &Value, second: &Value) -> bool {
    match (first, second) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::String(a), Value::String(b)) => a == b,
        _ => false,
    }
}

fn raw_doc(value: &Value) -> (Value, String, bool) {
    (
        value.get("id").cloned().unwrap_or(Value::Null),
        value
            .get("documentName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        js_truthy(value.get("dirty")),
    )
}

fn map_raw_docs(raw_ids: &[Value], to: &[Value]) -> Vec<DocJson> {
    to.iter()
        .enumerate()
        .map(|(index, value)| {
            let (raw_id, name, dirty) = raw_doc(value);
            let known = raw_ids
                .iter()
                .position(|initial| js_same_value_zero(initial, &raw_id));
            DocJson {
                id: known
                    .map(|found| found as i64)
                    .unwrap_or((raw_ids.len() + index) as i64),
                name,
                dirty,
            }
        })
        .collect()
}

fn review_from_value(value: &Value) -> ReviewUnsavedChoice {
    match value.as_str() {
        Some("cancel") => ReviewUnsavedChoice::Cancel,
        Some("discard") => ReviewUnsavedChoice::Discard,
        // `review`, and any other runtime value, reviews each document (all.ts's else branch).
        _ => ReviewUnsavedChoice::Review,
    }
}

fn op_confirm_all_documents(script: &Value) -> Value {
    let initial_values = script
        .get("documents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let raw_ids: Vec<Value> = initial_values
        .iter()
        .map(|value| raw_doc(value).0)
        .collect();
    let initial: Vec<DocJson> = initial_values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let (_, name, dirty) = raw_doc(value);
            DocJson {
                id: index as i64,
                name,
                dirty,
            }
        })
        .collect();
    let confirm_choices: Vec<String> = script
        .get("confirm")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| match item {
                    Value::String(text) => text.clone(),
                    _ => "cancel".to_owned(),
                })
                .collect()
        })
        .unwrap_or_default();
    let review_choice = script
        .get("review")
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| json!("cancel"));
    let mutate = script.get("mutate").and_then(Value::as_object);
    let mutate_at = mutate
        .and_then(|object| object.get("at"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mutate_to = mutate
        .and_then(|object| object.get("to"))
        .and_then(Value::as_array)
        .map(|items| map_raw_docs(&raw_ids, items));

    struct Sim {
        initial: Vec<DocJson>,
        raw_ids: Vec<Value>,
        current: Vec<DocJson>,
        confirm_index: usize,
        confirm_choices: Vec<String>,
        review: Value,
        mutate_at: Option<String>,
        mutate_to: Option<Vec<DocJson>>,
    }

    let sim = RefCell::new(Sim {
        initial: initial.clone(),
        raw_ids: raw_ids.clone(),
        current: initial,
        confirm_index: 0,
        confirm_choices,
        review: review_choice,
        mutate_at,
        mutate_to,
    });

    let mut get_documents = || {
        sim.borrow()
            .current
            .iter()
            .map(|doc| DocumentState {
                id: doc.id,
                document_name: doc.name.clone(),
                has_unsaved_changes: doc.dirty,
            })
            .collect::<Vec<_>>()
    };
    let mut confirm = |document: &DocumentState| {
        let mut state = sim.borrow_mut();
        let index = state.confirm_index;
        state.confirm_index += 1;
        let choice = state
            .confirm_choices
            .get(index)
            .cloned()
            .unwrap_or_else(|| "cancel".to_owned());
        if state.mutate_at.as_deref() == Some("confirm")
            && let Some(next) = state.mutate_to.clone()
        {
            state.current = next;
        }
        let known = state.initial.iter().any(|doc| doc.id == document.id);
        if !known {
            return CloseResult::Cancel;
        }
        match choice.as_str() {
            "cancel" => CloseResult::Cancel,
            "discard" => CloseResult::Discard,
            "save-fail" => CloseResult::Cancel,
            _ => {
                if let Some(live) = state.current.iter_mut().find(|doc| doc.id == document.id) {
                    live.dirty = false;
                }
                CloseResult::Saved
            }
        }
    };
    let mut review_multiple = |_count: usize| {
        let mut state = sim.borrow_mut();
        if state.mutate_at.as_deref() == Some("review") {
            let raw_ids = state.raw_ids.clone();
            if let Some(to) = script
                .get("mutate")
                .and_then(Value::as_object)
                .and_then(|mutate| mutate.get("to"))
                .and_then(Value::as_array)
            {
                let _ = &raw_ids;
                state.current = map_raw_docs(&raw_ids, to);
            }
        }
        review_from_value(&state.review)
    };

    let decision = confirm_all_documents(
        &mut get_documents,
        &mut confirm,
        &mut review_multiple,
        &mut |_| {},
    );
    let actions: Vec<Value> = decision
        .actions
        .iter()
        .map(|action| {
            let (kind, id) = match action {
                desktop_services::close::QuitAction::DiscardRecovery(id) => ("discard", *id),
                desktop_services::close::QuitAction::PersistRecoveryNow(id) => ("persist", *id),
            };
            let raw = raw_ids
                .get(usize::try_from(id).unwrap_or(usize::MAX))
                .cloned()
                .unwrap_or(Value::Null);
            json!([kind, raw])
        })
        .collect();
    json!({
        "outcome": if decision.agreed { "close" } else { "cancel" },
        "actions": actions,
    })
}

fn parse_failure(value: &Value) -> Option<SaveFailure> {
    if value.is_null() {
        return None;
    }
    serde_json::from_value(value.clone()).ok()
}

fn run_autosave(script: &Value) -> Result<Value, String> {
    let config = script.get("config").and_then(Value::as_object);
    let saved_version = js_nullish_number(config.and_then(|c| c.get("savedVersion")), 0.0);
    let initial_version =
        js_nullish_number(config.and_then(|c| c.get("initialVersion")), saved_version);
    let enabled = config
        .and_then(|c| c.get("autosaveEnabled"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let writable = config
        .and_then(|c| c.get("writable"))
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let mut machine = AutosaveMachine::new(saved_version);
    machine.begin_at(initial_version);
    machine.set_autosave_enabled(enabled);
    machine.set_has_writable_source(writable);
    let mut now: u64 = 1_700_000_000_000;
    let mut saves: Vec<f64> = Vec::new();

    let steps = script
        .get("steps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for step in &steps {
        let kind = step.get("kind").and_then(Value::as_str).unwrap_or("");
        match kind {
            "change" => {
                let version = js_nullish_number(step.get("version"), 0.0);
                machine.content_changed(version, now);
            }
            "advance" => {
                let ms = step.get("ms").and_then(Value::as_u64).unwrap_or(0);
                now = now.saturating_add(ms);
                if let Some(request) = machine.tick(now) {
                    saves.push(request.version);
                }
            }
            "set" => {
                if let Some(value) = step.get("autosaveEnabled").and_then(Value::as_bool) {
                    machine.set_autosave_enabled(value);
                }
                if let Some(value) = step.get("writable").and_then(Value::as_bool) {
                    machine.set_has_writable_source(value);
                }
                if let Some(value) = step.get("saveFailure") {
                    machine.set_save_failure(parse_failure(value));
                }
                if let Some(value) = step.get("savedVersion") {
                    machine.set_saved_version(js_to_number(Some(value)));
                }
            }
            "requestSave" => {
                let version = js_nullish_number(step.get("version"), machine.current_version());
                if let Some(request) = machine.request_save(version) {
                    saves.push(request.version);
                }
            }
            "flush" => {
                if let Some(request) = machine.flush() {
                    saves.push(request.version);
                }
            }
            "save" => {
                if let Some(version) = machine.in_flight() {
                    let result = step.get("result").and_then(Value::as_str).unwrap_or("ok");
                    let outcome = match result {
                        "fail" => SaveOutcome::Failed(SaveFailure {
                            code: Some(WriteDocumentErrorCode::DiskFull),
                            error: "disk full".to_owned(),
                        }),
                        "skip" => SaveOutcome::Skipped,
                        _ => {
                            let latest = js_nullish_number(
                                step.get("latestVersion"),
                                if version > machine.current_version() {
                                    version
                                } else {
                                    machine.current_version()
                                },
                            );
                            SaveOutcome::Saved {
                                latest_version: latest,
                            }
                        }
                    };
                    if let Some(next) = machine.save_finished(outcome) {
                        saves.push(next.version);
                    }
                }
            }
            "dispose" => machine.dispose(),
            _ => {}
        }
    }

    let save_failure = match machine.save_failure() {
        Some(failure) => serde_json::to_value(failure).map_err(|error| error.to_string())?,
        None => Value::Null,
    };
    Ok(json!({
        "saves": saves,
        "savedVersion": machine.saved_version(),
        "saveFailure": save_failure,
        "autosaveEnabled": machine.autosave_enabled(),
        "pending": if machine.is_saving() { 1 } else { 0 },
    }))
}

type StatMap = HashMap<String, (Option<f64>, Option<f64>)>;

fn path_matches_with(first: &str, second: &str, stat: Option<&StatMap>) -> bool {
    if first == second {
        return true;
    }
    let Some(stat) = stat else {
        return false;
    };
    let (Some((Some(dev_a), Some(ino_a))), Some((Some(dev_b), Some(ino_b)))) =
        (stat.get(first), stat.get(second))
    else {
        return false;
    };
    dev_a == dev_b && ino_a == ino_b
}

fn identity_match_with(
    first: &DocumentSourceIdentity,
    second: &DocumentSourceIdentity,
    stat: Option<&StatMap>,
) -> bool {
    if let (Some(a), Some(b)) = (&first.path, &second.path) {
        return path_matches_with(a, b, stat);
    }
    false
}

fn error_shape(script: &Value) -> ErrorInput {
    let value = script.get("error").cloned().unwrap_or_else(|| json!({}));
    let Some(object) = value.as_object() else {
        return ErrorInput::Raw(value);
    };
    if let Some(structured) = object.get("structured") {
        return ErrorInput::Raw(structured.clone());
    }
    if let Some(dom) = object.get("domException").and_then(Value::as_object) {
        let name = match dom.get("name") {
            None | Some(Value::Null) => "Error".to_owned(),
            Some(Value::String(text)) => text.clone(),
            Some(other) => js_string(other),
        };
        let message = match dom.get("message") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(other) => js_string(other),
        };
        return ErrorInput::DomException { name, message };
    }
    if let Some(message) = object.get("message") {
        return ErrorInput::Message(match message {
            Value::String(text) => text.clone(),
            other => js_string(other),
        });
    }
    if let Some(raw) = object.get("value") {
        return ErrorInput::Raw(raw.clone());
    }
    ErrorInput::Raw(value)
}

enum ErrorInput {
    Raw(Value),
    DomException { name: String, message: String },
    Message(String),
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Number(number) => number
            .as_f64()
            .map_or_else(|| number.to_string(), js_number_to_string),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

fn failure_for(input: &ErrorInput) -> SaveFailure {
    match input {
        ErrorInput::Raw(raw) => {
            if let Some(parsed) = parse_document_write_error(raw) {
                save_failure_from_structured(parsed)
            } else {
                save_failure_from_message(js_string(raw))
            }
        }
        ErrorInput::DomException { name, message } => {
            save_failure_from_dom_exception(name, message.clone())
        }
        ErrorInput::Message(message) => save_failure_from_message(message.clone()),
    }
}

fn run_op(script: &Value) -> Result<Value, String> {
    let op = script.get("op").and_then(Value::as_str).unwrap_or("");
    match op {
        "watchEventAction" => {
            let action = watch_event_action(script.get("type").unwrap_or(&Value::Null));
            Ok(Value::String(
                match action {
                    WatchAction::Inspect => "inspect",
                    WatchAction::Ignore => "ignore",
                }
                .to_owned(),
            ))
        }
        "hasFileIdentity" => {
            let identity = identity_from_json(script.get("identity"));
            Ok(Value::Bool(has_file_identity(&identity)))
        }
        "storedIdentityMatchesFile" => {
            let stored = identity_from_json(script.get("stored"));
            let identity = identity_from_json(script.get("identity"));
            Ok(Value::Bool(stored_identity_matches_file(
                &stored, &identity,
            )))
        }
        "listedAtStartup" => {
            let snapshot = typed_meta_from_raw(script.get("snapshot").unwrap_or(&Value::Null));
            let now = match script.get("now") {
                None => pinned::now_ms() as f64,
                Some(value) => js_to_number(Some(value)),
            };
            Ok(Value::Bool(listed_at_startup(&snapshot, now)))
        }
        "unclaimedMs" => Ok(json!(FILE_BACKUP_UNCLAIMED_MS)),
        "recoverySnapshotMeta" => {
            let input = script
                .get("input")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let byte_length = if input.contains_key("byteLength") {
                js_typed_array_length(input.get("byteLength"))?
            } else {
                0
            };
            let source_value = input.get("source");
            let stored_source = source_value.and_then(Value::as_object).filter(|_| {
                source_value
                    .and_then(Value::as_object)
                    .is_some_and(|object| object.contains_key("handleName"))
            });
            let parsed_source = match source_value {
                None | Some(Value::Null) => None,
                Some(Value::Object(_)) => Some(StoredSourceIdentity {
                    handle_name: source_value
                        .and_then(Value::as_object)
                        .and_then(|object| object.get("handleName"))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    path: source_value
                        .and_then(Value::as_object)
                        .and_then(|object| object.get("path"))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    file: source_value
                        .and_then(Value::as_object)
                        .and_then(|object| object.get("file"))
                        .cloned()
                        .and_then(|value| serde_json::from_value(value).ok()),
                }),
                Some(_) => None,
            };
            let id_string = input
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let document_name_string = input
                .get("documentName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let meta = recovery_snapshot_meta_with_length(
                &id_string,
                &document_name_string,
                byte_length,
                parsed_source,
                pinned::now_ms(),
            );
            let mut value = serde_json::to_value(meta).map_err(|error| error.to_string())?;
            if let Some(object) = value.as_object_mut() {
                match input.get("id") {
                    Some(raw_id) => {
                        object.insert("id".to_owned(), raw_id.clone());
                    }
                    None => {
                        // `id: undefined` is dropped by JSON.stringify.
                        object.shift_remove("id");
                    }
                }
                let raw_name = match input.get("documentName") {
                    Some(value) if js_truthy(Some(value)) => value.clone(),
                    _ => json!("Untitled"),
                };
                object.insert("documentName".to_owned(), raw_name);
                match source_value {
                    Some(Value::Object(object_in)) if stored_source.is_some() => {
                        object.insert("source".to_owned(), Value::Object(object_in.clone()));
                    }
                    Some(Value::Object(object_in)) => {
                        let mut live = serde_json::Map::new();
                        live.insert("handleName".to_owned(), Value::Null);
                        live.insert(
                            "path".to_owned(),
                            object_in.get("path").cloned().unwrap_or(Value::Null),
                        );
                        object.insert("source".to_owned(), Value::Object(live));
                    }
                    _ => {
                        object.remove("source");
                    }
                }
            }
            Ok(value)
        }
        "parseDocumentWriteError" => {
            let error = error_shape(script);
            let raw = match &error {
                ErrorInput::Raw(raw) => Some(raw),
                _ => None,
            };
            match raw.and_then(parse_document_write_error) {
                Some(parsed) => Ok(json!({
                    "name": "DocumentWriteError",
                    "code": parsed.code.as_str(),
                    "message": parsed.message,
                })),
                None => Ok(Value::Null),
            }
        }
        "reportSaveFailure" => {
            let error = error_shape(script);
            let failure = failure_for(&error);
            let serialized = serde_json::to_value(&failure).map_err(|e| e.to_string())?;
            Ok(json!({
                "failure": serialized,
                "state": { "saveFailure": serialized },
            }))
        }
        "saveFormatForPath" => {
            let path = match script.get("path") {
                None => {
                    return Err(
                        "Cannot read properties of undefined (reading 'toLowerCase')".to_owned(),
                    );
                }
                Some(Value::Null) => {
                    return Err("Cannot read properties of null (reading 'toLowerCase')".to_owned());
                }
                Some(Value::String(path)) => path.clone(),
                Some(_) => return Err("path.toLowerCase is not a function".to_owned()),
            };
            if let Some(format) = save_format_for_extension(&path) {
                return Ok(Value::String(format.as_str().to_owned()));
            }
            if let Some(fallback) = script
                .get("fallback")
                .and_then(Value::as_str)
                .filter(|fallback| matches!(*fallback, "fig" | "pen"))
            {
                let typed = match fallback {
                    "pen" => desktop_services::save::SaveFormat::Pen,
                    _ => desktop_services::save::SaveFormat::Fig,
                };
                return Ok(Value::String(
                    desktop_services::save::save_format_for_path(&path, typed)
                        .as_str()
                        .to_owned(),
                ));
            }
            // Beyond the TS type: an unknown fallback value is returned unchanged.
            Ok(match script.get("fallback") {
                None | Some(Value::Null) => json!("fig"),
                Some(value) => value.clone(),
            })
        }
        "directSaveFormatForSource" => {
            let name = match script.get("name") {
                None => {
                    return Err(
                        "Cannot read properties of undefined (reading 'toLowerCase')".to_owned(),
                    );
                }
                Some(Value::Null) => {
                    return Err("Cannot read properties of null (reading 'toLowerCase')".to_owned());
                }
                Some(Value::String(name)) => name.clone(),
                Some(_) => return Err("fileNameOrPath.toLowerCase is not a function".to_owned()),
            };
            let Some(source_format) = script.get("sourceFormat").and_then(Value::as_str) else {
                return Ok(Value::Null);
            };
            Ok(match direct_save_format_for_source(&name, source_format) {
                Some(format) => json!(format.as_str()),
                None => Value::Null,
            })
        }
        "fileIdentitiesMatch" => {
            let first = identity_from_json(script.get("first"));
            let second = identity_from_json(script.get("second"));
            let stat = script.get("stat").and_then(Value::as_array).map(|rows| {
                let mut map: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
                for row in rows {
                    let Some(path) = row.get("path").and_then(Value::as_str) else {
                        continue;
                    };
                    let number_or_none = |key: &str| match row.get(key) {
                        Some(Value::Null) | None => None,
                        Some(value) => Some(js_to_number(Some(value))),
                    };
                    let dev = number_or_none("dev");
                    let ino = number_or_none("ino");
                    map.insert(path.to_owned(), (dev, ino));
                }
                map
            });
            Ok(Value::Bool(identity_match_with(
                &first,
                &second,
                stat.as_ref(),
            )))
        }
        "findFileBackups" => {
            let identity = identity_from_json(script.get("identity"));
            let raw_entries = entries_from_json(script)?;
            let mut store = DriverStore::Entries(raw_entries.clone());
            let found =
                find_file_backups(&identity, &mut store).map_err(|error| error.to_string())?;
            Ok(Value::Array(
                found
                    .iter()
                    .map(|meta| raw_for_meta(&raw_entries, meta))
                    .collect(),
            ))
        }
        "removeFileBackups" => {
            let identity = identity_from_json(script.get("identity"));
            let except = script.get("except").and_then(Value::as_str);
            let mut store = DriverStore::Entries(entries_from_json(script)?);
            remove_file_backups(&identity, except, &mut store)
                .map_err(|error| error.to_string())?;
            let DriverStore::Entries(entries) = &store;
            Ok(json!({ "remaining": entries }))
        }
        "takeFileBackup" => {
            let identity = identity_from_json(script.get("identity"));
            let modified_at = script.get("modifiedAt").and_then(Value::as_f64);
            let raw_entries = entries_from_json(script)?;
            let mut store = DriverStore::Entries(raw_entries.clone());
            let backup = take_file_backup(&identity, modified_at, &mut store)
                .map_err(|error| error.to_string())?;
            let backup_value = match backup {
                Some(meta) => raw_for_meta(&raw_entries, &meta),
                None => Value::Null,
            };
            let DriverStore::Entries(entries) = &store;
            Ok(json!({ "backup": backup_value, "remaining": entries }))
        }
        "confirmDocumentClose" => Ok(op_confirm_document_close(script)),
        "confirmAllDocuments" => Ok(op_confirm_all_documents(script)),
        "autosave" => run_autosave(script),
        _ => Ok(json!({ "error": "unknown op" })),
    }
}

/// Runs one desktop-services driver script.
pub async fn run_desktop_services_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(invalid_script()),
    };
    if !parsed.is_object() {
        return Ok(invalid_script());
    }
    match run_op(&parsed) {
        Ok(value) => Ok(js_json(&value)),
        Err(message) => Ok(js_json(&json!({ "error": message }))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(script: Value) -> String {
        futures::executor::block_on(run_desktop_services_script(script.to_string()))
            .unwrap_or_default()
    }

    #[test]
    fn refuses_an_unreadable_script() {
        assert_eq!(run(Value::Null), INVALID_SCRIPT);
        let out = futures::executor::block_on(run_desktop_services_script("not json".to_owned()))
            .unwrap_or_default();
        assert_eq!(out, INVALID_SCRIPT);
    }

    #[test]
    fn runs_watch_event_actions() {
        assert_eq!(
            run(json!({"op": "watchEventAction", "type": {"modify": {"kind": "data"}}})),
            "\"inspect\""
        );
        assert_eq!(
            run(json!({"op": "watchEventAction", "type": {"modify": {"kind": "metadata"}}})),
            "\"ignore\""
        );
    }

    #[test]
    fn runs_autosave_steps() {
        let out = run(json!({
            "op": "autosave",
            "config": {"savedVersion": 0, "initialVersion": 0},
            "steps": [
                {"kind": "change", "version": 1},
                {"kind": "advance", "ms": 2999},
                {"kind": "advance", "ms": 1},
                {"kind": "save", "result": "ok"}
            ]
        }));
        assert_eq!(
            out,
            "{\"saves\":[1],\"savedVersion\":1,\"saveFailure\":null,\"autosaveEnabled\":true,\"pending\":0}"
        );
    }
}
