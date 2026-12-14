//! `canvas/highlight-rect.ts`: a layer's box on screen, framed by the flash a canvas draws when
//! something changes (`drawFlashes`).

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, JsString};
use skia_safe::paint::Style;
use skia_safe::{Canvas, Color4f, Paint, Point, RRect, Rect};

use crate::SkiaState;

/// `FLASH_PADDING` and `FLASH_STROKE_WIDTH` (`core/src/constants.ts:142`).
const FLASH_PADDING: f64 = 5.0;
const FLASH_STROKE_WIDTH: f64 = 2.0;
/// `FLASH_RADIUS` (`constants.ts:145`).
const FLASH_RADIUS: f64 = 4.0;

/// `ensureFlashPaint(r)` (`highlight-rect.ts:9`): the flash's stroke paint, built once.
pub fn ensure_flash_paint(state: &mut SkiaState) -> &mut Paint {
    state.flash_paint.get_or_insert_with(|| {
        let mut paint = Paint::default();
        paint.set_style(Style::Stroke);
        paint.set_anti_alias(true);
        paint
    })
}

/// A node's box on screen: its centre, half its size, and its rotation in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenBox {
    pub cx: f64,
    pub cy: f64,
    pub hw: f64,
    pub hh: f64,
    pub rotation: f64,
}

/// `nodeScreenBox(r, graph, nodeId)` (`highlight-rect.ts:27`).
pub fn node_screen_box(state: &SkiaState, graph: &Graph, node_id: &JsString) -> Option<ScreenBox> {
    let node = graph.node(node_id)?;
    let (x, y) = graph.absolute_position_of(node);
    Some(ScreenBox {
        cx: (x + num(&node.width) / 2.0) * state.zoom + state.pan_x,
        cy: (y + num(&node.height) / 2.0) * state.zoom + state.pan_y,
        hw: (num(&node.width) / 2.0) * state.zoom,
        hh: (num(&node.height) / 2.0) * state.zoom,
        rotation: num(&node.rotation),
    })
}

/// `drawNodeHighlightRect(r, canvas, graph, nodeId, color, opacity, extraPad)` (:44).
pub fn draw_node_highlight_rect(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node_id: &JsString,
    color: &Color,
    opacity: f64,
    extra_pad: f64,
) -> bool {
    let Some(box_) = node_screen_box(state, graph, node_id) else {
        return false;
    };
    let pad = FLASH_PADDING + extra_pad;
    let paint = ensure_flash_paint(state);
    paint.set_color4f(
        Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            opacity as f32,
        ),
        None,
    );
    paint.set_stroke_width(FLASH_STROKE_WIDTH as f32);
    canvas.save();
    if box_.rotation != 0.0 {
        canvas.rotate(
            box_.rotation as f32,
            Some(Point::new(box_.cx as f32, box_.cy as f32)),
        );
    }
    let rect = RRect::new_rect_xy(
        Rect::new(
            (box_.cx - box_.hw - pad) as f32,
            (box_.cy - box_.hh - pad) as f32,
            (box_.cx + box_.hw + pad) as f32,
            (box_.cy + box_.hh + pad) as f32,
        ),
        FLASH_RADIUS as f32,
        FLASH_RADIUS as f32,
    );
    canvas.draw_rrect(rect, paint);
    canvas.restore();
    true
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::node_screen_box;
    use crate::SkiaState;
    use scene_graph::scene::values::num;
    use scene_graph::scene::{Graph, IdGen};
    use scene_graph::types::{JsString, decode_node_patch};

    fn counter() -> IdGen {
        let mut n = 0;
        Rc::new(RefCell::new(move |_: &Graph| {
            n += 1;
            format!("0:{n}")
        }))
    }

    fn graph() -> Graph {
        let mut graph = Graph::new(counter()).unwrap_or_else(|error| panic!("{error}"));
        graph.drain();
        graph
    }

    #[test]
    fn a_box_scales_and_pans_around_its_centre() {
        let mut graph = graph();
        let page = graph.get_pages(false).remove(0);
        let fields = decode_node_patch(r#"{"x":100,"y":50,"width":200,"height":80,"rotation":30}"#)
            .unwrap_or_else(|error| panic!("{error}"));
        let id = graph
            .create_node("RECTANGLE", &page, &fields)
            .unwrap_or_else(|error| panic!("{error}"));
        let node = graph.node(&id).expect("the node");
        let (x, y) = graph.absolute_position_of(node);
        assert_eq!(num(&node.width), 200.0);
        assert_eq!(num(&node.height), 80.0);
        assert_eq!(num(&node.rotation), 30.0);
        let mut state = SkiaState::new();
        state.zoom = 2.0;
        state.pan_x = 10.0;
        state.pan_y = 20.0;
        let box_ = node_screen_box(&state, &graph, &id).expect("the node");
        assert_eq!(box_.cx, (x + 100.0) * 2.0 + 10.0);
        assert_eq!(box_.cy, (y + 40.0) * 2.0 + 20.0);
        assert_eq!(box_.hw, 200.0);
        assert_eq!(box_.hh, 80.0);
        assert_eq!(box_.rotation, 30.0);
    }

    #[test]
    fn a_missing_node_has_no_box() {
        let graph = graph();
        assert!(node_screen_box(&SkiaState::new(), &graph, &JsString::from("nope")).is_none());
    }
}
