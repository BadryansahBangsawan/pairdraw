//! The Rust port of `packages/core/src/prototype/`: the plain-value helpers (easing, pointer
//! paths, reaction equality, sessions and timeline steps). Arguments arrive as the JavaScript
//! values the bindings pass, so malformed ones read and fail as the original's do.

#![forbid(unsafe_code)]

mod proto;
#[expect(
    dead_code,
    reason = "the JavaScript semantics helpers are shared with core-vector-rs; this unit uses a part"
)]
mod rt;

use serde_json::Value;

/// Runs a port over the decoded arguments and encodes its result.
fn call(args: &[&Value], f: fn(&[rt::V]) -> rt::R<rt::V>) -> Result<Value, String> {
    let values = args
        .iter()
        .map(|a| rt::from_wire(a))
        .collect::<Result<Vec<_>, _>>()?;
    rt::to_wire(&f(&values)?)
}

/// Port of `easingAt` (`packages/core/src/prototype/easing.ts:58`).
pub fn easing_at(
    easing: serde_json::Value,
    progress: serde_json::Value,
    playback: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&easing, &progress, &playback], proto::easing_at)
}

/// Port of `easingCSS` (`packages/core/src/prototype/easing.ts:92`).
pub fn easing_css(
    easing: serde_json::Value,
    curve: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&easing, &curve], proto::easing_css)
}

/// Port of `pathChanges` (`packages/core/src/prototype/pointer.ts:69`).
pub fn path_changes(
    before: serde_json::Value,
    after: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&before, &after], proto::path_changes)
}

/// Port of `pointerLeftTrigger` (`packages/core/src/prototype/pointer.ts:84`).
pub fn pointer_left_trigger(
    base_path: serde_json::Value,
    trigger_id: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&base_path, &trigger_id], proto::pointer_left_trigger)
}

/// Port of `sameReaction` (`packages/core/src/prototype/reactions.ts:16`).
pub fn same_reaction(
    a: serde_json::Value,
    b: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&a, &b], proto::same_reaction)
}

/// Port of `primaryAction` (`packages/core/src/prototype/session.ts:19`).
pub fn primary_action(reaction: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&reaction], proto::primary_action)
}

/// Port of `startSession` (`packages/core/src/prototype/session.ts:79`).
pub fn start_session(frame_id: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&frame_id], proto::start_session)
}

/// Port of `shownFrame` (`packages/core/src/prototype/session.ts:84`).
pub fn shown_frame(session: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&session], proto::shown_frame)
}

/// Port of `restartSession` (`packages/core/src/prototype/session.ts:89`).
pub fn restart_session(session: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&session], proto::restart_session)
}

/// Port of `transitionMs` (`packages/core/src/prototype/timeline.ts:123`).
pub fn transition_ms(action: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&action], proto::transition_ms)
}

/// Port of `animationFor` (`packages/core/src/prototype/timeline.ts:136`).
pub fn animation_for(
    session: serde_json::Value,
    action: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&session, &action], proto::animation_for)
}

/// Port of `dissolveEasing` (`packages/core/src/prototype/timeline.ts:154`).
pub fn dissolve_easing(progress: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&progress], proto::dissolve_easing)
}

/// Port of `sessionDrawKey` (`packages/core/src/prototype/timeline.ts:163`).
pub fn session_draw_key(session: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&session], proto::session_draw_key)
}
