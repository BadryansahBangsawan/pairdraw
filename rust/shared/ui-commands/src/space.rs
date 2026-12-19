//! The space-bar hand tool: `src/app/shell/keyboard/space-tool.ts`, pure over the key event and
//! the focus facts it reads.

use super::registry::KeyEvent;

/// What a Space keydown does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceKeyResult {
    pub prevent_default: bool,
    pub set_tool: Option<String>,
}

/// The state `bindSpaceHandTool` keeps: the tool to go back to while Space is held.
#[derive(Clone, Debug, Default)]
pub struct SpaceHandTool {
    tool_before: Option<String>,
}

impl SpaceHandTool {
    pub fn new() -> Self {
        Self::default()
    }

    /// `resetToolBeforeSpace`, run when a key picks a tool.
    pub fn reset_tool_before_space(&mut self) {
        self.tool_before = None;
    }

    /// A keydown event. Returns what the listener does, or `None` when it ignores the key.
    ///
    /// `focused_button` is `document.activeElement instanceof HTMLButtonElement`,
    /// `pointer_focused` is `focused_button && activeElement === pointerPressedButton`, and
    /// `is_button_activation` is `isButtonActivation(event)`.
    #[allow(clippy::too_many_arguments)]
    pub fn key_down(
        &mut self,
        event: &KeyEvent,
        input_focused: bool,
        editing_text: bool,
        active_tool: &str,
        focused_button: bool,
        pointer_focused: bool,
        is_button_activation: bool,
    ) -> Option<SpaceKeyResult> {
        let _ = focused_button;
        if event.code != "Space" || (is_button_activation && !pointer_focused) {
            return None;
        }
        if input_focused || editing_text {
            return None;
        }
        if event.meta_key || event.ctrl_key || event.alt_key {
            return None;
        }
        let mut set_tool = None;
        if !(self.tool_before.is_some() || active_tool == "HAND") {
            self.tool_before = Some(active_tool.to_owned());
            set_tool = Some("HAND".to_owned());
        }
        Some(SpaceKeyResult {
            prevent_default: true,
            set_tool,
        })
    }

    /// A keyup event: returns the tool to restore (`store.setTool`) on Space, if any.
    pub fn key_up(&mut self, event: &KeyEvent) -> Option<String> {
        if event.code == "Space" {
            self.tool_before.take()
        } else {
            None
        }
    }

    /// The window lost focus (`blur`).
    pub fn blur(&mut self) -> Option<String> {
        self.tool_before.take()
    }
}
