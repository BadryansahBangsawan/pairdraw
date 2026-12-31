//! What agents did to a document, step by step (milestone R3).
//!
//! [`StepLog`] watches one document around every tool call: each call that changed something is a
//! [`Step`] with what it did, and what the person did between two calls is kept apart from it.
//! From that, [`undo_steps`] takes steps back while the person's own later edits stay, and
//! [`History`] steps one session through its own changes, and
//! [`Playback`] shows the document as it was after any step, on a copy of its own.
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no clock; the caller passes the time.

mod history;
mod log;
mod playback;
mod undo;

pub use history::{History, Stepped};
pub use log::{Call, MAX_ENTRIES, Step, StepLog, Subject, Verb};
pub use playback::{Moment, Playback, back_to};
pub use undo::{By, Kept, Undone, What, redo_step, undo_steps};

use scene_graph::types::{JsString, SceneNode};

pub(crate) fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

pub(crate) fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

pub(crate) fn parent_id(node: &SceneNode) -> Option<&JsString> {
    match node.parent_id.value() {
        Some(Some(parent)) if !parent.0.is_empty() => Some(parent),
        _ => None,
    }
}

pub(crate) fn name(node: &SceneNode) -> String {
    node.name
        .value()
        .map(JsString::to_string)
        .unwrap_or_default()
}
