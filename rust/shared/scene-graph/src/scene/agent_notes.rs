//! The notes a layer carries for agents: `agent-notes/` (`model.ts`, `schema.ts`).

use js_value::{JsObject, JsValue};

use super::plugin_data::schema::{self, Obj};
use super::plugin_data::{fields, read_plugin_data, with_plugin_data};
use crate::types::PluginDataEntry;

/// `AGENT_NOTE_MAX_LENGTH` (`schema.ts:5`).
pub const AGENT_NOTE_MAX_LENGTH: usize = 4000;

/// `noteTextSchema` (`schema.ts:7`): `v.pipe(v.string(), v.trim(), v.nonEmpty(), v.maxLength(4000))`.
fn note_text(value: &JsValue) -> Option<JsValue> {
    schema::trimmed_text(value, AGENT_NOTE_MAX_LENGTH)
}

/// `agentNotesSchema` (`schema.ts:17`): either note may be absent, and at least one is set.
pub fn agent_notes_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?;
    let mut out = JsObject::new();
    for key in ["context", "prompt"] {
        match schema::member(value, key) {
            None | Some(JsValue::Undefined) => {}
            Some(note) => {
                out.insert(key, note_text(note)?);
            }
        }
    }
    (!out.is_empty()).then_some(JsValue::Object(out))
}

/// `readAgentNotes(node)` (`model.ts:11`): the notes, or null when absent or unreadable.
pub fn read_agent_notes(entries: Option<&[PluginDataEntry]>) -> Option<JsValue> {
    read_plugin_data(entries, &fields::AGENT_NOTES)
}

/// `clampAgentNote(text)` (`model.ts:16`): trimmed, cut to the length an agent reads, trimmed.
pub fn clamp_agent_note(text: &[u16]) -> Vec<u16> {
    let trimmed = schema::trim(text);
    let cut = &trimmed[..trimmed.len().min(AGENT_NOTE_MAX_LENGTH)];
    schema::trim(cut).to_vec()
}

/// `agentNotesFromDraft(draft)` (`model.ts:25`): the trimmed notes, or null when every note is
/// blank.
pub fn agent_notes_from_draft(draft: &JsValue) -> Option<JsValue> {
    let mut out = JsObject::new();
    for key in ["context", "prompt"] {
        let text = match schema::member(draft, key) {
            Some(JsValue::String(text)) => text.clone(),
            _ => Vec::new(),
        };
        let clamped = clamp_agent_note(&text);
        if !clamped.is_empty() {
            out.insert(key, JsValue::String(clamped));
        }
    }
    let notes = JsValue::Object(out);
    agent_notes_schema(&notes)
}

/// `withAgentNotes(node, draft)` (`model.ts:41`): the node's plugin data with its notes
/// replaced by the draft's, or removed when the draft is blank.
pub fn with_agent_notes(
    entries: Option<&[PluginDataEntry]>,
    draft: Option<&JsValue>,
) -> Result<Vec<PluginDataEntry>, String> {
    let notes = draft.and_then(agent_notes_from_draft);
    with_plugin_data(entries, &fields::AGENT_NOTES, notes.as_ref())
}

#[cfg(test)]
mod tests {
    use js_value::JsObject;

    use super::*;

    fn text(value: &str) -> JsValue {
        JsValue::string(value)
    }

    #[test]
    fn trims_and_cuts_a_note() {
        assert_eq!(
            clamp_agent_note(&"  hello \n".encode_utf16().collect::<Vec<_>>()),
            "hello".encode_utf16().collect::<Vec<_>>()
        );
        let long = "a".repeat(AGENT_NOTE_MAX_LENGTH + 10);
        assert_eq!(
            clamp_agent_note(&long.encode_utf16().collect::<Vec<_>>()).len(),
            AGENT_NOTE_MAX_LENGTH
        );
    }

    #[test]
    fn a_draft_needs_a_non_blank_note() {
        let mut draft = JsObject::new();
        draft.insert("context", text("  "));
        draft.insert("prompt", text("  make it louder  "));
        let mut expected = JsObject::new();
        expected.insert("prompt", text("make it louder"));
        assert_eq!(
            agent_notes_from_draft(&JsValue::Object(draft)),
            Some(JsValue::Object(expected))
        );
        assert_eq!(
            agent_notes_from_draft(&JsValue::Object(JsObject::new())),
            None
        );
    }
}
