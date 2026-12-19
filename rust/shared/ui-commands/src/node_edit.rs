//! Vector edit mode keys: `src/app/shell/keyboard/node-edit.ts` (`runNodeEditKey`).

use super::nudge::{NudgePreferences, nudge_distance};
use super::registry::shortcut_code;

/// The event fields `runNodeEditKey` reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeEditEvent {
    pub key: String,
    pub code: String,
    pub meta_key: bool,
    pub ctrl_key: bool,
    pub alt_key: bool,
    pub shift_key: bool,
    pub repeat: bool,
}

/// What the keys read of the edit state and the resolved profile.
pub struct NodeEditInput<'a> {
    pub has_node_edit: bool,
    pub editing_text: bool,
    pub number_field_focused: bool,
    pub cut_tool: bool,
    /// `resolveEditorProfile(state).toolKeys`.
    pub tool_keys: &'a [(&'a str, &'a str)],
    pub nudge: &'a NudgePreferences,
}

/// A call the key made on the editor store.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeEditCall {
    JoinEndpoints,
    NudgeSelected { dx: f64, dy: f64, first: bool },
    SetCutTool(bool),
}

/// Whether the key was handled (and should stop propagating) and what it called.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeEditResult {
    pub handled: bool,
    pub calls: Vec<NodeEditCall>,
}

fn arrow_direction(code: &str) -> Option<(f64, f64)> {
    match code {
        "ArrowUp" => Some((0.0, -1.0)),
        "ArrowDown" => Some((0.0, 1.0)),
        "ArrowLeft" => Some((-1.0, 0.0)),
        "ArrowRight" => Some((1.0, 0.0)),
        _ => None,
    }
}

/// `runNodeEditKey(store, event, onCanvas)`: X picks up or puts down the cut tool, Escape puts it
/// down, ⌘/Ctrl+J joins the two selected end points, and arrows nudge selected points.
pub fn run_node_edit_key(
    input: &NodeEditInput<'_>,
    event: &NodeEditEvent,
    on_canvas: bool,
) -> NodeEditResult {
    if !input.has_node_edit || input.editing_text || input.number_field_focused {
        return NodeEditResult::default();
    }
    let code = shortcut_code(&event.key, &event.code);
    let modifier = event.meta_key || event.ctrl_key;

    if modifier && !event.alt_key && !event.shift_key && code == "KeyJ" {
        return NodeEditResult {
            handled: true,
            calls: vec![NodeEditCall::JoinEndpoints],
        };
    }
    if modifier || event.alt_key || !on_canvas {
        return NodeEditResult::default();
    }
    if let Some((dx, dy)) = arrow_direction(&event.code) {
        let step = nudge_distance(event.shift_key, input.nudge);
        return NodeEditResult {
            handled: true,
            calls: vec![NodeEditCall::NudgeSelected {
                dx: dx * step,
                dy: dy * step,
                first: !event.repeat,
            }],
        };
    }
    if event.shift_key {
        return NodeEditResult::default();
    }
    if code == "KeyX" {
        return NodeEditResult {
            handled: true,
            calls: vec![NodeEditCall::SetCutTool(!input.cut_tool)],
        };
    }
    if input.cut_tool && event.code == "Escape" {
        return NodeEditResult {
            handled: true,
            calls: vec![NodeEditCall::SetCutTool(false)],
        };
    }
    if input.cut_tool && input.tool_keys.iter().any(|(key, _)| *key == code) {
        return NodeEditResult {
            handled: false,
            calls: vec![NodeEditCall::SetCutTool(false)],
        };
    }
    NodeEditResult::default()
}
