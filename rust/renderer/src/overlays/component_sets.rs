//! `canvas/overlays/component-sets.ts`: the dashed editing border of each component set without a
//! stroke of its own, one screen pixel wide at the live zoom.

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use skia_safe::{Canvas, RRect, Rect};

use crate::SkiaState;
use crate::labels::cache::LabelCache;
use crate::labels::layout::label_viewport;
use crate::overlays::outline::{in_node_space, screen_matrix, with_screen_stroke};

/// `COMPONENT_SET_BORDER_WIDTH` (`core/src/constants.ts:128`).
const COMPONENT_SET_BORDER_WIDTH: f64 = 1.5;
/// `COMPONENT_SET_DASH` (:126).
const COMPONENT_SET_DASH: f64 = 6.0;
/// `COMPONENT_SET_DASH_GAP` (:127).
const COMPONENT_SET_DASH_GAP: f64 = 4.0;
/// `COMPONENT_SET_OUTLINE_RADIUS` (:130).
const COMPONENT_SET_OUTLINE_RADIUS: f64 = 5.0;

/// `drawComponentSetBorders(r, canvas, graph, preview)` (`component-sets.ts:24`).
pub fn draw_component_set_borders(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    cache: &LabelCache,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let sets: Vec<_> = cache
        .component_sets(
            graph,
            label_viewport(state.world_viewport, state.zoom),
            preview,
        )
        .into_iter()
        .filter(|label| {
            !label
                .node
                .strokes
                .value()
                .is_some_and(|strokes| strokes.iter().any(|stroke| stroke.visible))
        })
        .collect();
    if sets.is_empty() {
        return;
    }
    let color = state.comp_color(1.0);
    let (pan_x, pan_y, zoom) = (state.pan_x, state.pan_y, state.zoom);
    with_screen_stroke(
        state,
        color,
        COMPONENT_SET_BORDER_WIDTH,
        Some([COMPONENT_SET_DASH, COMPONENT_SET_DASH_GAP]),
        |paint| {
            for label in sets {
                let matrix = screen_matrix(graph, label.node, preview, pan_x, pan_y, zoom);
                in_node_space(canvas, &matrix, || {
                    let rect = Rect::new(
                        0.0,
                        0.0,
                        num(&label.node.width) as f32,
                        num(&label.node.height) as f32,
                    );
                    canvas.draw_rrect(
                        RRect::new_rect_xy(
                            rect,
                            COMPONENT_SET_OUTLINE_RADIUS as f32,
                            COMPONENT_SET_OUTLINE_RADIUS as f32,
                        ),
                        paint,
                    );
                });
            }
        },
    );
}
