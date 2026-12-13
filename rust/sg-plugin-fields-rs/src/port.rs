//! The Rust port of the plugin-fields driver: the agent-note model
//! (`packages/scene-graph/src/agent-notes/`) and the script schema
//! (`packages/scene-graph/src/script/schema.ts`), on `shared/scene-graph`.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::{agent_notes, script};
use scene_graph::types::{JsString, PluginDataEntry};

/// A driver `Entry[]` as the plugin-data entries `readPluginData` takes; `undefined`/`null` is
/// none (`entries?.find`).
fn entries(value: &JsValue) -> Result<Option<Vec<PluginDataEntry>>, String> {
    match value {
        JsValue::Undefined | JsValue::Null => Ok(None),
        JsValue::Array(items) => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    JsValue::Object(object) => {
                        let (
                            Some(JsValue::String(plugin_id)),
                            Some(JsValue::String(key)),
                            Some(JsValue::String(value)),
                        ) = (
                            object.get("pluginId"),
                            object.get("key"),
                            object.get("value"),
                        )
                        else {
                            continue;
                        };
                        out.push(PluginDataEntry {
                            plugin_id: JsString(plugin_id.clone()),
                            key: JsString(key.clone()),
                            value: JsString(value.clone()),
                        });
                    }
                    JsValue::Null => {
                        return Err(
                            "TypeError: Cannot read properties of null (reading 'pluginId')"
                                .to_owned(),
                        );
                    }
                    JsValue::Undefined => {
                        return Err(
                            "TypeError: Cannot read properties of undefined (reading 'pluginId')"
                                .to_owned(),
                        );
                    }
                    _ => {}
                }
            }
            Ok(Some(out))
        }
        _ => Err("TypeError: entries?.find is not a function".to_owned()),
    }
}

/// A driver `Entry[]` for `withPluginData`, which filters before reading.
fn with_entries(value: &JsValue) -> Result<Vec<PluginDataEntry>, String> {
    match value {
        JsValue::Array(_) => Ok(entries(value)?.unwrap_or_default()),
        JsValue::Null => {
            Err("TypeError: Cannot read properties of null (reading 'filter')".to_owned())
        }
        JsValue::Undefined => {
            Err("TypeError: Cannot read properties of undefined (reading 'filter')".to_owned())
        }
        _ => Err("TypeError: entries.filter is not a function".to_owned()),
    }
}

fn entries_value(entries: &[PluginDataEntry]) -> JsValue {
    JsValue::Array(
        entries
            .iter()
            .map(|entry| {
                let mut object = JsObject::new();
                object.insert("pluginId", JsValue::String(entry.plugin_id.0.clone()));
                object.insert("key", JsValue::String(entry.key.0.clone()));
                object.insert("value", JsValue::String(entry.value.0.clone()));
                JsValue::Object(object)
            })
            .collect(),
    )
}

/// `readAgentNotesOf`.
pub fn read_agent_notes_of(plugin_data: &JsValue) -> Result<JsValue, String> {
    let entries = entries(plugin_data)?;
    Ok(agent_notes::read_agent_notes(entries.as_deref()).unwrap_or(JsValue::Null))
}

/// `clampAgentNoteText`.
pub fn clamp_agent_note_text(text: &JsValue) -> Result<JsValue, String> {
    let JsValue::String(units) = text else {
        return Err("TypeError: text.trim is not a function".to_owned());
    };
    Ok(JsValue::String(agent_notes::clamp_agent_note(units)))
}

/// `agentNotesFromDraftOf`.
pub fn agent_notes_from_draft_of(draft: &JsValue) -> Result<JsValue, String> {
    match draft {
        JsValue::Null => {
            Err("TypeError: Cannot read properties of null (reading 'context')".to_owned())
        }
        JsValue::Undefined => {
            Err("TypeError: Cannot read properties of undefined (reading 'context')".to_owned())
        }
        _ => Ok(agent_notes::agent_notes_from_draft(draft).unwrap_or(JsValue::Null)),
    }
}

/// `withAgentNotesOf`.
pub fn with_agent_notes_of(plugin_data: &JsValue, draft: &JsValue) -> Result<JsValue, String> {
    let entries = with_entries(plugin_data)?;
    let draft = match draft {
        JsValue::Undefined | JsValue::Null => None,
        other => Some(other),
    };
    let out = agent_notes::with_agent_notes(Some(&entries), draft)?;
    Ok(entries_value(&out))
}

/// `parseScriptNode`.
pub fn parse_script_node(value: &JsValue) -> Result<JsValue, String> {
    let mut out = JsObject::new();
    match script::script_node_schema(value) {
        Some(parsed) => {
            out.insert("success", JsValue::Bool(true));
            out.insert("output", parsed);
        }
        None => {
            out.insert("success", JsValue::Bool(false));
        }
    }
    Ok(JsValue::Object(out))
}

/// `resolveScriptInputsWith`.
pub fn resolve_script_inputs_with(data: &JsValue, table: &JsValue) -> Result<JsValue, String> {
    match data {
        JsValue::Null => {
            return Err("TypeError: Cannot read properties of null (reading 'inputs')".to_owned());
        }
        JsValue::Undefined => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'inputs')".to_owned(),
            );
        }
        _ => {}
    }
    let mut map: Vec<(JsValue, JsValue)> = Vec::new();
    match table {
        JsValue::Undefined | JsValue::Null => {}
        JsValue::Array(items) => {
            for item in items {
                let JsValue::Array(pair) = item else {
                    return Err(format!(
                        "TypeError: Iterator value {} is not an entry object",
                        describe(item)
                    ));
                };
                let key = pair.first().cloned().unwrap_or(JsValue::Undefined);
                let value = pair.get(1).cloned().unwrap_or(JsValue::Undefined);
                match map.iter_mut().find(|(k, _)| ops::strict_equals(k, &key)) {
                    Some(entry) => entry.1 = value,
                    None => map.push((key, value)),
                }
            }
        }
        JsValue::String(units) => {
            let first: String = units
                .first()
                .map(|unit| String::from_utf16_lossy(&[*unit]))
                .unwrap_or_default();
            return Err(format!(
                "TypeError: Iterator value {first} is not an entry object"
            ));
        }
        other => {
            return Err(format!(
                "TypeError: {} is not iterable (cannot read property Symbol(Symbol.iterator))",
                not_iterable(other)
            ));
        }
    }
    let mut resolve = |id: &[u16]| {
        let wanted = JsValue::String(id.to_vec());
        map.iter()
            .find(|(key, _)| ops::strict_equals(key, &wanted))
            .map(|(_, value)| value.clone())
    };
    Ok(script::resolve_script_inputs(data, &mut resolve))
}

/// The `x` of V8's "x is not iterable" message.
fn not_iterable(value: &JsValue) -> String {
    match value {
        JsValue::Object(_) => "object".to_owned(),
        JsValue::Number(_) => format!("number {}", describe(value)),
        JsValue::Bool(b) => format!("boolean {b}"),
        JsValue::BigInt(b) => format!("{b}n"),
        other => describe(other),
    }
}

/// `String(value)` for the Map constructor's error text.
fn describe(value: &JsValue) -> String {
    match value {
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::Number(n) if n.fract() == 0.0 && n.is_finite() => format!("{}", *n as i64),
        JsValue::Number(n) => n.to_string(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Null => "null".to_owned(),
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Array(items) => items.iter().map(describe).collect::<Vec<_>>().join(","),
        _ => "[object Object]".to_owned(),
    }
}

/// `scriptInputAcceptsKind`.
pub fn script_input_accepts_kind(kind: &JsValue, value: &JsValue) -> Result<JsValue, String> {
    Ok(JsValue::Bool(script::script_input_accepts(kind, value)?))
}
