//! Arrow-key nudging: `src/app/shell/keyboard/nudging.ts`.

use super::registry::ShortcutsMode;

/// Settings → Editor nudge distances (1 and 10 by default).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NudgePreferences {
    pub small: f64,
    pub large: f64,
}

impl Default for NudgePreferences {
    fn default() -> Self {
        Self {
            small: 1.0,
            large: 10.0,
        }
    }
}

/// The arrow-key fields of the event `nudgeForKey` reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NudgeEvent {
    pub code: String,
    pub shift_key: bool,
    pub meta_key: bool,
    pub ctrl_key: bool,
    pub alt_key: bool,
}

/// What nudging reads of the editor state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NudgeState {
    pub shortcuts_mode: ShortcutsMode,
    pub selected_count: usize,
    pub editing_text: bool,
}

/// `nudgeDistance(large, nudge)`: the small nudge, or the large one with Shift.
pub fn nudge_distance(large: bool, nudge: &NudgePreferences) -> f64 {
    if large { nudge.large } else { nudge.small }
}

fn arrow_delta(code: &str) -> Option<(f64, f64)> {
    match code {
        "ArrowUp" => Some((0.0, -1.0)),
        "ArrowDown" => Some((0.0, 1.0)),
        "ArrowLeft" => Some((-1.0, 0.0)),
        "ArrowRight" => Some((1.0, 0.0)),
        _ => None,
    }
}

/// `nudgeForKey(state, event, nudge)`: how far an arrow key moves the selection, or `None`.
pub fn nudge_for_key(
    state: &NudgeState,
    event: &NudgeEvent,
    nudge: &NudgePreferences,
) -> Option<(f64, f64)> {
    if state.editing_text || event.meta_key || event.ctrl_key || event.alt_key {
        return None;
    }
    if state.shortcuts_mode == ShortcutsMode::View {
        return None;
    }
    let delta = arrow_delta(&event.code)?;
    if state.selected_count == 0 {
        return None;
    }
    let step = nudge_distance(event.shift_key, nudge);
    Some((delta.0 * step, delta.1 * step))
}
