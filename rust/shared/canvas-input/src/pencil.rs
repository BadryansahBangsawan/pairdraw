//! The live pencil stroke (`state.pencilState`) the native overlay draws while the stroke is
//! still being drawn, before `pencilCommit` turns it into a vector layer.
//!
//! The stroke's points come from the editor's pencil state. The preview style is the contrast
//! stroke on the default page colour (weight 2, as `PENCIL_STROKE_WEIGHT`); remembering a
//! restyled pencil layer lives inside `core-editor`'s private `e5` state, so the overlay seam
//! needs a public getter there for that case.

use core_editor::Editor;

/// The in-progress pencil stroke: its page points and the preview paint.
#[derive(Clone, Debug, PartialEq)]
pub struct PencilLiveStroke {
    pub points: Vec<(f64, f64)>,
    pub color: serde_json::Value,
    pub weight: f64,
}

/// `state.pencilState` while a stroke is in progress; `None` once cancelled or committed.
pub fn live_stroke(editor: &Editor) -> Option<PencilLiveStroke> {
    let points = editor.pencil_points();
    if points.is_empty() {
        return None;
    }
    let preview = editor.pencil_preview()?;
    Some(PencilLiveStroke {
        points,
        color: serde_json::json!({
            "r": preview.color.r,
            "g": preview.color.g,
            "b": preview.color.b,
            "a": preview.color.a,
        }),
        weight: preview.weight,
    })
}
