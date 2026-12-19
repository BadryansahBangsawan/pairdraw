//! Editor command metadata: `EDITOR_COMMAND_METADATA` of
//! `packages/vue/src/editor/commands/registry.ts`.

use serde::Serialize;

use super::commands_data::EDITOR_COMMAND_METADATA;

/// A command's tinykeys keybinding(s), in the TS spelling (`$mod+KeyZ`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Keybinding {
    One(&'static str),
    Many(&'static [&'static str]),
}

/// One entry of the editor command metadata table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_test_id: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keybinding: Option<Keybinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<&'static str>,
}

/// The metadata of an editor command, or `None` for an unknown id (`editorCommandMetadata`).
pub fn editor_command_metadata(id: &str) -> Option<CommandMetadata> {
    EDITOR_COMMAND_METADATA
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .map(|(_, metadata)| *metadata)
}

/// Every command metadata entry, sorted by command id.
pub fn all_command_metadata() -> &'static [(&'static str, CommandMetadata)] {
    EDITOR_COMMAND_METADATA
}

/// The command metadata of `id`, failing like TS does when the id is unknown: the original reads
/// `.shortcut` of `undefined`, a `TypeError`.
pub(crate) fn command_metadata_checked(id: &str) -> Result<CommandMetadata, String> {
    editor_command_metadata(id).ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'shortcut')".to_owned()
    })
}

/// The tinykeys spellings of a command's keybinding, empty when it has none.
pub(crate) fn keybinding_spellings(metadata: CommandMetadata) -> Vec<&'static str> {
    match metadata.keybinding {
        None => Vec::new(),
        Some(Keybinding::One(key)) => vec![key],
        Some(Keybinding::Many(keys)) => keys.to_vec(),
    }
}
