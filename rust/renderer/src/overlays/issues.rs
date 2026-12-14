//! `canvas/issues/draw.ts`: the tint, outline and minimum-size target a lint issue draws on its
//! layer.

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use skia_safe::{Canvas, Color4f, Rect};

use crate::SkiaState;
use crate::overlays::outline::{in_node_space, screen_matrix};
use crate::overlays::state::DesignIssueHighlight;

/// `ISSUE_ERROR_COLOR`, `ISSUE_WARNING_COLOR` and `ISSUE_INFO_COLOR` (`core/src/constants.ts:147`).
const ISSUE_ERROR_COLOR: Color4f = Color4f::new(0.949, 0.282, 0.133, 1.0);
const ISSUE_WARNING_COLOR: Color4f = Color4f::new(1.0, 0.702, 0.078, 1.0);
const ISSUE_INFO_COLOR: Color4f = Color4f::new(0.55, 0.55, 0.55, 1.0);
/// `ISSUE_HIGHLIGHT_STROKE_WIDTH` and `ISSUE_HIGHLIGHT_FILL_ALPHA` (`constants.ts:150`).
const ISSUE_HIGHLIGHT_STROKE_WIDTH: f64 = 1.5;
const ISSUE_HIGHLIGHT_FILL_ALPHA: f64 = 0.08;
/// `TARGET_DASH` (`issues/draw.ts:18`).
const TARGET_DASH: f64 = 3.0;

fn severity_color(severity: &str) -> Color4f {
    match severity {
        "error" => ISSUE_ERROR_COLOR,
        "warning" => ISSUE_WARNING_COLOR,
        _ => ISSUE_INFO_COLOR,
    }
}

fn with_alpha(color: Color4f, alpha: f64) -> Color4f {
    Color4f::new(color.r, color.g, color.b, alpha as f32)
}

/// `drawIssueHighlight` (`issues/draw.ts:31`).
pub fn draw_issue_highlight(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    highlight: Option<&DesignIssueHighlight>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(highlight) = highlight else {
        return;
    };
    let Some(node) = graph.node(&highlight.node_id) else {
        return;
    };
    let color = severity_color(&highlight.severity);
    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    let width = num(&node.width);
    let height = num(&node.height);
    in_node_space(canvas, &matrix, || {
        state
            .paints
            .aux_fill
            .set_color4f(with_alpha(color, ISSUE_HIGHLIGHT_FILL_ALPHA), None);
        canvas.draw_rect(
            Rect::new(0.0, 0.0, width as f32, height as f32),
            &state.paints.aux_fill,
        );
        state.paints.stroke.set_path_effect(None);
        state
            .paints
            .stroke
            .set_stroke_width((ISSUE_HIGHLIGHT_STROKE_WIDTH / state.zoom) as f32);
        state.paints.stroke.set_color4f(color, None);
        let _ = crate::strokes::stroke_node_shape(state, canvas, node);
        let Some((min_width, min_height)) = highlight.min_size else {
            return;
        };
        if width >= min_width && height >= min_height {
            return;
        }
        let target_width = width.max(min_width);
        let target_height = height.max(min_height);
        let left = (width - target_width) / 2.0;
        let top = (height - target_height) / 2.0;
        let effect = skia_safe::PathEffect::dash(
            &[
                (TARGET_DASH / state.zoom) as f32,
                (TARGET_DASH / state.zoom) as f32,
            ],
            0.0,
        );
        state.paints.aux_stroke.set_path_effect(effect);
        state
            .paints
            .aux_stroke
            .set_stroke_width((1.0 / state.zoom) as f32);
        state.paints.aux_stroke.set_color4f(color, None);
        canvas.draw_rect(
            Rect::new(
                left as f32,
                top as f32,
                (left + target_width) as f32,
                (top + target_height) as f32,
            ),
            &state.paints.aux_stroke,
        );
        state.paints.aux_stroke.set_path_effect(None);
    });
}
