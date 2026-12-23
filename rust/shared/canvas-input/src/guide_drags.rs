//! Ruler guides and guide drags (`packages/vue/src/canvas/guides/input.ts`,
//! `drag-move.ts`'s guide branch, and `useCanvasInput.ts`'s guide hooks).

use core_editor::{Editor, R};
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::types::{CanvasGuideAxis, JsString};

use crate::drag_threshold::is_past_pointer_drag_threshold;
use crate::gesture::Gesture;
use crate::guides::{
    GuideRedline, GuideViewport, RULER_SIZE, compute_guide_redline, guide_axis_name,
    hit_test_guides, selected_top_level_guide_frame_id,
};
use crate::snap::js_round;
use crate::world::kind_of;

#[derive(Clone, Debug, PartialEq)]
pub struct GuideSelection {
    pub owner_id: JsString,
    pub guide_id: JsString,
}

#[derive(Clone, Debug)]
pub struct GuidePreview {
    pub owner_id: JsString,
    pub axis: &'static str,
    pub position: f64,
    pub source: Option<GuideSelection>,
}

#[derive(Clone, Debug)]
pub struct GuideDrag {
    pub axis: &'static str,
    pub owner_id: JsString,
    pub position: f64,
    pub start_screen_x: f64,
    pub start_screen_y: f64,
    pub current_screen_x: f64,
    pub current_screen_y: f64,
    pub drag_started: bool,
    pub guide_id: Option<JsString>,
    pub original_owner_id: Option<JsString>,
    pub original_position: Option<f64>,
    pub duplicate: bool,
}

fn js(s: &str) -> JsString {
    JsString::from(s)
}

fn js_text(s: &JsString) -> String {
    String::from_utf16_lossy(&s.0)
}

fn axis_for(axis: CanvasGuideAxis) -> &'static str {
    guide_axis_name(axis)
}

fn page_id(editor: &Editor) -> String {
    js_text(&editor.state.current_page_id)
}

fn viewport(editor: &Editor, canvas_size: (f64, f64)) -> GuideViewport {
    GuideViewport {
        pan_x: editor.view.place.pan_x,
        pan_y: editor.view.place.pan_y,
        zoom: editor.view.place.zoom,
        width: canvas_size.0,
        height: canvas_size.1,
    }
}

fn ruler_axis(sx: f64, sy: f64) -> Option<&'static str> {
    if sx < RULER_SIZE && sy < RULER_SIZE {
        return None;
    }
    if sy < RULER_SIZE {
        return Some("y");
    }
    if sx < RULER_SIZE {
        return Some("x");
    }
    None
}

fn cursor_for(axis: &str) -> String {
    if axis == "x" {
        "ew-resize".to_owned()
    } else {
        "ns-resize".to_owned()
    }
}

fn hit_test(
    editor: &Editor,
    g: &Graph,
    sx: f64,
    sy: f64,
    canvas_size: (f64, f64),
) -> Option<crate::guides::GuideHit> {
    hit_test_guides(
        g,
        &page_id(editor),
        &viewport(editor, canvas_size),
        sx,
        sy,
        5.0,
    )
}

/// `ownerAt(cx, cy)`: the nearest frame or component under the pointer, else the page.
fn owner_at(editor: &Editor, g: &mut Graph, cx: f64, cy: f64) -> JsString {
    let scope = editor.state.current_page_id.clone();
    let mut node = g
        .hit_test_deep(cx, cy, Some(&scope), 0.0)
        .ok()
        .flatten()
        .and_then(|id| g.node(&id).cloned());
    while let Some(current) = node {
        if matches!(kind_of(&current), "FRAME" | "COMPONENT") {
            return current.id.value().cloned().unwrap_or_else(|| scope.clone());
        }
        node = current
            .parent_id
            .value()
            .and_then(|p| p.clone())
            .and_then(|pid| g.node(&pid).cloned());
    }
    scope
}

/// `positionFor(ownerId, axis, cx, cy)`: whole canvas pixels, in the owner's local axes.
fn position_for(g: &Graph, owner_id: &JsString, axis: &str, cx: f64, cy: f64) -> f64 {
    let owner = g.node(owner_id);
    let local = owner
        .filter(|node| kind_of(node) != "CANVAS")
        .and_then(|node| {
            let inverse = invert(&g.world_matrix_of(node))?;
            Some(map_point(&inverse, cx, cy))
        });
    let (lx, ly) = match local {
        Some(point) => point,
        None => (cx, cy),
    };
    js_round(if axis == "x" { lx } else { ly })
}

/// `setSelectedGuide(selection)`: a guide selection drops the node selection.
pub fn set_selected_guide(
    editor: &mut Editor,
    gesture: &mut Gesture,
    selection: Option<GuideSelection>,
) {
    let had = selection.is_some();
    gesture.guide_selected = selection;
    if had {
        editor.set_selected_ids(Vec::new());
    }
}

/// `guideInput.updateHover(sx, sy)`: updates the hovered guide and returns the guide cursor.
pub fn hover_cursor(
    gesture: &mut Gesture,
    editor: &Editor,
    g: &Graph,
    sx: f64,
    sy: f64,
) -> Option<String> {
    if editor.view.host.read_only {
        return None;
    }
    if let Some(axis) = ruler_axis(sx, sy) {
        gesture.guide_hovered = None;
        return Some(cursor_for(axis));
    }
    let hit = hit_test(editor, g, sx, sy, gesture.canvas_size);
    gesture.guide_hovered = hit.as_ref().map(|hit| GuideSelection {
        owner_id: js(&hit.owner_id),
        guide_id: js(&hit.guide_id),
    });
    hit.map(|hit| cursor_for(axis_for(hit.axis)))
}

/// `guideInput.tryStartExisting(sx, sy, duplicate)` on a left press.
pub fn try_start_existing(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &Graph,
    sx: f64,
    sy: f64,
    duplicate: bool,
) -> bool {
    if ruler_axis(sx, sy).is_some() {
        return false;
    }
    let Some(hit) = hit_test(editor, g, sx, sy, gesture.canvas_size) else {
        return false;
    };
    let axis = axis_for(hit.axis);
    set_selected_guide(
        editor,
        gesture,
        Some(GuideSelection {
            owner_id: js(&hit.owner_id),
            guide_id: js(&hit.guide_id),
        }),
    );
    gesture.guide_hovered = None;
    gesture.cursor = Some(cursor_for(axis));
    gesture.drag = Some(crate::gesture::GestureDrag::Guide(Box::new(GuideDrag {
        axis,
        owner_id: js(&hit.owner_id),
        position: hit.position,
        start_screen_x: sx,
        start_screen_y: sy,
        current_screen_x: sx,
        current_screen_y: sy,
        drag_started: false,
        guide_id: Some(js(&hit.guide_id)),
        original_owner_id: Some(js(&hit.owner_id)),
        original_position: Some(hit.position),
        duplicate,
    })));
    true
}

/// `guideInput.tryStartFromRuler(sx, sy, cx, cy)` on a left press.
pub fn try_start_from_ruler(
    gesture: &mut Gesture,
    editor: &Editor,
    g: &mut Graph,
    sx: f64,
    sy: f64,
    cx: f64,
    cy: f64,
) -> bool {
    if !gesture.show_rulers {
        return false;
    }
    let Some(axis) = ruler_axis(sx, sy) else {
        return false;
    };
    let owner_id = owner_at(editor, g, cx, cy);
    let position = position_for(g, &owner_id, axis, cx, cy);
    gesture.drag = Some(crate::gesture::GestureDrag::Guide(Box::new(GuideDrag {
        axis,
        owner_id,
        position,
        start_screen_x: sx,
        start_screen_y: sy,
        current_screen_x: sx,
        current_screen_y: sy,
        drag_started: false,
        guide_id: None,
        original_owner_id: None,
        original_position: None,
        duplicate: false,
    })));
    true
}

fn guide_source(g: &Graph, owner_id: &JsString, guide_id: &JsString) -> Option<()> {
    let node = g.node(owner_id)?;
    let guides = node.guides.value()?;
    guides
        .iter()
        .find(|guide| guide.id == *guide_id)
        .map(|_| ())
}

fn clear_hover_and_preview(gesture: &mut Gesture) {
    gesture.guide_preview = None;
    gesture.guide_redline = None;
    gesture.guide_hovered = None;
}

/// `guideInput.clearHoverAndPreview()`.
pub fn clear_transient(gesture: &mut Gesture) {
    clear_hover_and_preview(gesture);
}

/// `drag-move.ts`'s guide branch: updates the preview and the frame redline.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the TS guide handleMove arguments and pointer modifiers"
)]
pub fn move_guide(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    drag: &mut GuideDrag,
    sx: f64,
    sy: f64,
    cx: f64,
    cy: f64,
    alt_key: bool,
    meta_key: bool,
    ctrl_key: bool,
) -> R<()> {
    drag.current_screen_x = sx;
    drag.current_screen_y = sy;
    if !drag.drag_started
        && !is_past_pointer_drag_threshold(drag.start_screen_x, drag.start_screen_y, sx, sy, 3.0)
    {
        return Ok(());
    }
    drag.drag_started = true;
    gesture.cursor = Some(cursor_for(drag.axis));
    let selected: Vec<String> = editor.state.selected_ids.iter().map(js_text).collect();
    let page = page_id(editor);
    let frame_id = if alt_key && drag.guide_id.is_none() {
        selected_top_level_guide_frame_id(g, &selected, &page)
    } else {
        None
    };
    drag.owner_id = match &frame_id {
        Some(frame) => js(frame),
        None => owner_at(editor, g, cx, cy),
    };
    drag.position = position_for(g, &drag.owner_id, drag.axis, cx, cy);
    let has_source = !drag.duplicate
        && drag.guide_id.as_ref().is_some_and(|id| !id.0.is_empty())
        && drag
            .original_owner_id
            .as_ref()
            .is_some_and(|id| !id.0.is_empty());
    let source = if has_source {
        match (&drag.guide_id, &drag.original_owner_id) {
            (Some(guide), Some(owner)) => Some(GuideSelection {
                owner_id: owner.clone(),
                guide_id: guide.clone(),
            }),
            _ => None,
        }
    } else {
        None
    };
    gesture.guide_preview = Some(GuidePreview {
        owner_id: drag.owner_id.clone(),
        axis: drag.axis,
        position: drag.position,
        source,
    });
    gesture.guide_redline = frame_id.as_ref().and_then(|frame| {
        compute_guide_redline(
            g,
            &page,
            frame,
            drag.axis,
            drag.position,
            meta_key || ctrl_key,
        )
    });
    Ok(())
}

fn guide_pair(drag: &GuideDrag) -> Option<(&JsString, &JsString)> {
    let guide = drag.guide_id.as_ref().filter(|id| !id.0.is_empty())?;
    let owner = drag
        .original_owner_id
        .as_ref()
        .filter(|id| !id.0.is_empty())?;
    Some((guide, owner))
}

/// `guideInput.finish(drag)` on release: writes the guide, moves or duplicates it, or drops it.
pub fn finish(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    drag: &GuideDrag,
) -> R<()> {
    if drag.drag_started {
        if drag.current_screen_x < RULER_SIZE || drag.current_screen_y < RULER_SIZE {
            if !drag.duplicate
                && let Some((guide, owner)) = guide_pair(drag)
            {
                editor.remove_guide(g, owner, guide)?;
                set_selected_guide(editor, gesture, None);
            }
        } else if drag.duplicate {
            if let Some((guide, owner)) = guide_pair(drag)
                && guide_source(g, owner, guide).is_some()
                && let Some(id) = editor.add_guide(g, &drag.owner_id, drag.axis, drag.position)?
            {
                set_selected_guide(
                    editor,
                    gesture,
                    Some(GuideSelection {
                        owner_id: drag.owner_id.clone(),
                        guide_id: id,
                    }),
                );
            }
        } else if let Some((guide, owner)) = guide_pair(drag) {
            if drag.owner_id == *owner {
                editor.move_guide(g, owner, guide, drag.position)?;
            } else {
                editor.transfer_guide(g, owner, &drag.owner_id, guide, drag.position)?;
            }
            set_selected_guide(
                editor,
                gesture,
                Some(GuideSelection {
                    owner_id: drag.owner_id.clone(),
                    guide_id: guide.clone(),
                }),
            );
        } else if let Some(id) = editor.add_guide(g, &drag.owner_id, drag.axis, drag.position)? {
            set_selected_guide(
                editor,
                gesture,
                Some(GuideSelection {
                    owner_id: drag.owner_id.clone(),
                    guide_id: id,
                }),
            );
        }
    }
    clear_hover_and_preview(gesture);
    Ok(())
}

/// The guide delete key (`guideInput.deleteSelected`) over the gesture's selected guide.
pub fn delete_selected_key(
    gesture: &mut Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    code: &str,
) -> R<bool> {
    if code != "Delete" && code != "Backspace" {
        return Ok(false);
    }
    let Some(selected) = gesture.guide_selected.clone() else {
        return Ok(false);
    };
    if editor.e6.editing_text_id.is_some() {
        return Ok(false);
    }
    if !editor.remove_guide(g, &selected.owner_id, &selected.guide_id)? {
        return Ok(false);
    }
    set_selected_guide(editor, gesture, None);
    Ok(true)
}

/// Serializes the guide overlay state for the parity snapshot.
pub fn guide_state_json(gesture: &Gesture) -> serde_json::Value {
    let selection = |selection: &Option<GuideSelection>| match selection {
        Some(selected) => serde_json::json!({
            "ownerId": js_text(&selected.owner_id),
            "guideId": js_text(&selected.guide_id),
        }),
        None => serde_json::Value::Null,
    };
    let preview = match &gesture.guide_preview {
        Some(preview) => {
            let mut out = serde_json::Map::new();
            out.insert("ownerId".into(), js_text(&preview.owner_id).into());
            out.insert("axis".into(), preview.axis.into());
            out.insert("position".into(), preview.position.into());
            if let Some(source) = &preview.source {
                out.insert(
                    "source".into(),
                    serde_json::json!({
                        "ownerId": js_text(&source.owner_id),
                        "guideId": js_text(&source.guide_id),
                    }),
                );
            }
            serde_json::Value::Object(out)
        }
        None => serde_json::Value::Null,
    };
    let redline = match &gesture.guide_redline {
        Some(redline) => redline_json(redline),
        None => serde_json::Value::Null,
    };
    serde_json::json!({
        "preview": preview,
        "hovered": selection(&gesture.guide_hovered),
        "selected": selection(&gesture.guide_selected),
        "redline": redline,
    })
}

fn redline_json(redline: &GuideRedline) -> serde_json::Value {
    serde_json::json!({
        "segment": {
            "axis": redline.segment.axis,
            "from": redline.segment.from,
            "to": redline.segment.to,
            "value": redline.segment.value,
            "cross": redline.segment.cross,
        },
        "targetId": redline.target_id,
    })
}

/// `guideInput.clearHoverAndPreview()` for `cancelPointerInteraction` and `mouseleave`.
pub fn clear_overlays(gesture: &mut Gesture) {
    clear_hover_and_preview(gesture);
}

/// `mouseleave`'s `editor.setHoveredGuide(null)`.
pub fn clear_hovered(gesture: &mut Gesture) {
    gesture.guide_hovered = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::build_world;
    use core_editor::Editor;

    #[test]
    fn canvas_size_bounds_guide_hit_testing() {
        let mut world = build_world(None).unwrap();
        let page = world.page();
        let patch = scene_graph::types::decode_node_patch(
            r#"{"guides":[{"axis":"x","position":700,"id":"g"}]}"#,
        )
        .unwrap();
        world.graph.update_node(&page, patch).unwrap();
        let graph = world.graph;
        let editor = Editor::new(&graph).unwrap();
        let mut gesture = Gesture::default();
        assert!(hover_cursor(&mut gesture, &editor, &graph, 700.0, 700.0).is_none());
        gesture.canvas_size = (1200.0, 900.0);
        let cursor = hover_cursor(&mut gesture, &editor, &graph, 700.0, 700.0);
        assert!(cursor.is_some());
        assert!(gesture.guide_hovered.is_some());
    }
}
