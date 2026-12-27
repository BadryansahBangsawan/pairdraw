//! The Scale tool's handles (`canvas/scale/input.ts`): a drag scales the selection with its text,
//! strokes, effects and spacing, from the opposite handle or, with Alt, from its center.

use core_editor::canvas_input::{Handle, Pointer, Rect, calculate_resize_rect};
use core_editor::e5::scale::Anchor;
use core_editor::{Editor, R};
use ferrigura_jsmath::node::atan2 as js_atan2;
use scene_graph::matrix::{IDENTITY, Mat3, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::gesture::{Gesture, is_line_like};
use crate::handle_drags::handle_from_name;
use crate::handles::{self, TransformZone, build_resize_cursor, transform_zone_at};
use crate::world::f64_field;

/// `ScaleFrame`: the box the handles sit on, in its own frame, as it was when it was taken.
#[derive(Clone, Copy, Debug)]
struct ScaleFrame {
    rect: Rect,
    world: Mat3,
    inverse: Option<Mat3>,
}

/// `DragScale`: the scale itself is the editor's session (`Editor::begin_scale`).
#[derive(Clone, Copy, Debug)]
pub struct ScaleDrag {
    frame: ScaleFrame,
    pub handle: Handle,
    start: (f64, f64),
}

/// `scaleFrame(editor)`: a single layer's own box, turned with it, or the joint box of several.
fn scale_frame(gesture: &Gesture, editor: &Editor, g: &Graph) -> Option<ScaleFrame> {
    let bounds = editor.scale_selection_bounds(g)?;
    let single = match editor.state.selected_ids.as_slice() {
        [id] => g.node(id),
        _ => None,
    };
    let Some(node) = single else {
        return Some(ScaleFrame {
            rect: Rect {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            },
            world: IDENTITY,
            inverse: Some(IDENTITY),
        });
    };
    let world = g.world_matrix_of(&gesture.projected_node(node));
    Some(ScaleFrame {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            width: f64_field(&node.width),
            height: f64_field(&node.height),
        },
        world,
        inverse: invert(&world),
    })
}

impl ScaleFrame {
    fn to_local(self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.inverse.map(|inverse| map_point(&inverse, x, y))
    }

    /// `scaleHandleAt(frame, cx, cy, zoom)`.
    fn handle_at(self, cx: f64, cy: f64, zoom: f64) -> Option<Handle> {
        let rect = handles::Rect {
            x: self.rect.x,
            y: self.rect.y,
            width: self.rect.width,
            height: self.rect.height,
        };
        match transform_zone_at(self.to_local(cx, cy)?, rect, zoom)? {
            TransformZone::Resize(name) => handle_from_name(name),
            TransformZone::Rotate(_) => None,
        }
    }

    /// `scaleHandleCursor(frame, handle)`: the resize cursor along the handle's direction.
    fn cursor(self, handle: Handle) -> String {
        let (x, y) = match handle {
            Handle::Nw => (1.0, 1.0),
            Handle::Ne => (-1.0, 1.0),
            Handle::Se => (-1.0, -1.0),
            Handle::Sw => (1.0, -1.0),
            Handle::N => (0.0, 1.0),
            Handle::E => (1.0, 0.0),
            Handle::S => (0.0, -1.0),
            Handle::W => (-1.0, 0.0),
        };
        let origin = map_point(&self.world, 0.0, 0.0);
        let tip = map_point(&self.world, x, y);
        build_resize_cursor(
            js_atan2(tip.1 - origin.1, tip.0 - origin.0) * 180.0 / std::f64::consts::PI,
        )
    }
}

/// `scaleOrigin(rect, handle, fromCenter)`: the point a handle scales from.
fn scale_origin(rect: Rect, handle: Handle, from_center: bool) -> (f64, f64) {
    let (x, y) = match handle {
        _ if from_center => (0.5, 0.5),
        Handle::Nw => (1.0, 1.0),
        Handle::N => (0.5, 1.0),
        Handle::Ne => (0.0, 1.0),
        Handle::E => (0.0, 0.5),
        Handle::Se => (0.0, 0.0),
        Handle::S => (0.5, 0.0),
        Handle::Sw => (1.0, 0.0),
        Handle::W => (1.0, 0.5),
    };
    (rect.x + rect.width * x, rect.y + rect.height * y)
}

/// `scaleFactorFromDrag(rect, handle, dx, dy, fromCenter)`: proportions are kept as a Shift resize
/// keeps them; a box with no height or width scales along the side it has.
fn scale_factor(rect: Rect, handle: Handle, dx: f64, dy: f64, from_center: bool) -> f64 {
    let k = if from_center { 2.0 } else { 1.0 };
    let Rect { width, height, .. } = rect;
    if width > 0.0 && height > 0.0 {
        let aspect = Some(width / height);
        calculate_resize_rect(handle, rect, dx * k, dy * k, aspect).width / width
    } else if width > 0.0 {
        calculate_resize_rect(handle, rect, dx * k, 0.0, None).width / width
    } else if height > 0.0 {
        calculate_resize_rect(handle, rect, 0.0, dy * k, None).height / height
    } else {
        1.0
    }
}

/// `tryStartScaleDrag(cx, cy, editor)`: the drag, and the cursor it keeps.
pub(crate) fn try_start(
    gesture: &Gesture,
    editor: &mut Editor,
    g: &mut Graph,
    p: &Pointer,
) -> R<Option<(ScaleDrag, String)>> {
    if !editor.profile().edits {
        return Ok(None);
    }
    let Some(frame) = scale_frame(gesture, editor, g) else {
        return Ok(None);
    };
    let zoom = editor.view.place.zoom;
    let (Some(handle), Some(start)) = (
        frame.handle_at(p.cx, p.cy, zoom),
        frame.to_local(p.cx, p.cy),
    ) else {
        return Ok(None);
    };
    let ids = editor.state.selected_ids.clone();
    editor.begin_scale(g, &ids, JsString::from("Scale"))?;
    let drag = ScaleDrag {
        frame,
        handle,
        start,
    };
    Ok(Some((drag, frame.cursor(handle))))
}

/// The drag's `update(x, y, altHeld)`, always from the box as it was at the press.
pub(crate) fn update(drag: &ScaleDrag, editor: &mut Editor, g: &mut Graph, p: &Pointer) -> R<()> {
    let ScaleDrag {
        frame,
        handle,
        start,
    } = *drag;
    let Some(local) = frame.to_local(p.cx, p.cy) else {
        return Ok(());
    };
    let (dx, dy) = (local.0 - start.0, local.1 - start.1);
    let factor = scale_factor(frame.rect, handle, dx, dy, p.alt);
    let origin = scale_origin(frame.rect, handle, p.alt);
    let (x, y) = map_point(&frame.world, origin.0, origin.1);
    editor.scale_update(g, factor, &Anchor::Point(x, y))
}

/// `scaleHoverCursor(cx, cy, editor)`.
pub(crate) fn hover_cursor(
    gesture: &Gesture,
    editor: &Editor,
    g: &Graph,
    p: &Pointer,
) -> Option<String> {
    if !editor.profile().edits {
        return None;
    }
    let frame = scale_frame(gesture, editor, g)?;
    let handle = frame.handle_at(p.cx, p.cy, editor.view.place.zoom)?;
    Some(frame.cursor(handle))
}

/// `onSelectionHandle(cx, cy, editor)`: with the Scale tool, a press on a handle that cannot scale,
/// such as a section's, does nothing instead of resizing the layer.
pub fn on_selection_handle(gesture: &Gesture, editor: &Editor, g: &Graph, p: &Pointer) -> bool {
    editor.state.selected_ids.iter().any(|id| {
        let Some(node) = g.node(id) else { return false };
        let rect = handles::Rect {
            x: 0.0,
            y: 0.0,
            width: f64_field(&node.width),
            height: f64_field(&node.height),
        };
        !is_line_like(node)
            && gesture
                .local_point(g, node, p.cx, p.cy)
                .and_then(|local| transform_zone_at(local, rect, editor.view.place.zoom))
                .is_some_and(|zone| matches!(zone, TransformZone::Resize(_)))
    })
}
