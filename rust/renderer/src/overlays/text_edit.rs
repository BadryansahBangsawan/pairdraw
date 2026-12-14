//! `canvas/overlays/text-edit.ts` and `feedback.ts`'s `drawEditingText`: the outline, selection
//! and caret of the text being typed into.
//!
//! The captured editor state carries the flat caret and selection rectangles; path text lays its
//! glyphs out along a curve and its caret quads are not part of that state, so the path-text caret
//! branch of the TS draw is not represented here (no fixture reaches it).

use core_text::graphemes::previous_grapheme_boundary;
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{FillType, JsString, SceneNode};
use skia_safe::{Canvas, Color4f, PathBuilder, Rect};

use crate::SkiaState;
use crate::overlays::outline::{in_node_space, screen_matrix, with_screen_stroke};
use crate::overlays::state::TextEditorSnapshot;

/// `TEXT_SELECTION_ALPHA`, `TEXT_CARET_WIDTH` and `TEXT_CARET_COLOR` (`core/src/constants.ts:169`).
const TEXT_SELECTION_ALPHA: f64 = 0.3;
const TEXT_CARET_WIDTH: f64 = 1.0;
const TEXT_CARET_COLOR: Color4f = Color4f::new(0.0, 0.0, 0.0, 1.0);

/// `textCaretColor(node, index)` (`text-edit.ts:17`): the fill of the character before the caret
/// when that is one visible solid fill, black otherwise.
fn text_caret_color(node: &SceneNode, index: usize) -> Color4f {
    let text = node
        .text
        .value()
        .map_or_else(String::new, |text| String::from_utf16_lossy(&text.0));
    let character = if index > 0 {
        previous_grapheme_boundary(&text, index)
    } else {
        0
    };
    let style_fills = node.style_runs.value().and_then(|runs| {
        runs.iter()
            .find(|run| {
                let start = run.start as usize;
                character >= start && character < start + run.length as usize
            })
            .and_then(|run| run.style.fills.value())
    });
    let empty: &[scene_graph::types::Fill] = &[];
    let fills: &[scene_graph::types::Fill] = style_fills.map_or_else(
        || node.fills.value().map_or(empty, Vec::as_slice),
        Vec::as_slice,
    );
    let visible: Vec<&scene_graph::types::Fill> =
        fills.iter().filter(|fill| fill.visible).collect();
    let [fill] = visible.as_slice() else {
        return TEXT_CARET_COLOR;
    };
    if fill.type_ != FillType::Solid {
        return TEXT_CARET_COLOR;
    }
    Color4f::new(
        fill.color.r as f32,
        fill.color.g as f32,
        fill.color.b as f32,
        (fill.color.a * fill.opacity) as f32,
    )
}

/// `drawTextEditOverlay(r, canvas, node, editor, outset)` (`text-edit.ts:31`), in node space.
pub fn draw_text_edit_overlay(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    editor: &TextEditorSnapshot,
    outset: f64,
) {
    if node.text_path_data.value().is_some_and(Option::is_some) {
        draw_path_text_caret(state, canvas, node, editor);
        return;
    }
    let width = num(&node.width);
    let height = num(&node.height);
    let color = state.sel_color(1.0);
    with_screen_stroke(state, color, 1.0, None, |paint| {
        canvas.draw_rect(
            Rect::new(
                -outset as f32,
                -outset as f32,
                (width + outset) as f32,
                (height + outset) as f32,
            ),
            paint,
        );
    });

    if !editor.selection_rects.is_empty() {
        state
            .paints
            .aux_fill
            .set_color4f(state.sel_color(TEXT_SELECTION_ALPHA), None);
        for selection in &editor.selection_rects {
            canvas.draw_rect(
                Rect::new(
                    selection.x as f32,
                    selection.y as f32,
                    (selection.x + selection.width) as f32,
                    (selection.y + selection.height) as f32,
                ),
                &state.paints.aux_fill,
            );
        }
    }

    if editor.caret_visible
        && !editor.has_selection
        && let Some(caret) = editor.caret_rect
    {
        let color = text_caret_color(node, editor.caret_index.unwrap_or(0));
        state.paints.aux_fill.set_color4f(color, None);
        let half = TEXT_CARET_WIDTH / state.zoom / 2.0;
        canvas.draw_rect(
            Rect::new(
                (caret.x - half) as f32,
                caret.y0 as f32,
                (caret.x + half) as f32,
                caret.y1 as f32,
            ),
            &state.paints.aux_fill,
        );
    }
}

/// `drawPathTextCaret(r, canvas, node, editor)` (`text-edit.ts:83`): text on a path while it is
/// edited: its lettering outlined, each selected glyph covered, and the caret between characters
/// square to the path.
fn draw_path_text_caret(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    editor: &TextEditorSnapshot,
) {
    let corners: Vec<(f64, f64)> = editor
        .path_text_quads
        .iter()
        .flatten()
        .map(|point| (point.x, point.y))
        .collect();
    if !corners.is_empty() {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for (x, y) in corners {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let color = state.sel_color(1.0);
        with_screen_stroke(state, color, 1.0, None, |paint| {
            canvas.draw_rect(
                Rect::new(min_x as f32, min_y as f32, max_x as f32, max_y as f32),
                paint,
            );
        });
    }

    if !editor.path_selection_quads.is_empty() {
        // One path, so boxes overlapping where the path bends are not tinted twice.
        let mut builder = PathBuilder::new();
        for quad in &editor.path_selection_quads {
            let Some((first, rest)) = quad.split_first() else {
                continue;
            };
            builder.move_to((first.x as f32, first.y as f32));
            for point in rest {
                builder.line_to((point.x as f32, point.y as f32));
            }
            builder.close();
        }
        let path = builder.detach();
        state
            .paints
            .aux_fill
            .set_color4f(state.sel_color(TEXT_SELECTION_ALPHA), None);
        canvas.draw_path(&path, &state.paints.aux_fill);
    }

    if !editor.caret_visible || editor.has_selection {
        return;
    }
    let Some(caret) = editor.path_caret else {
        return;
    };
    state
        .paints
        .aux_stroke
        .set_stroke_width((TEXT_CARET_WIDTH / state.zoom) as f32);
    let color = text_caret_color(node, editor.caret_index.unwrap_or(0));
    state.paints.aux_stroke.set_color4f(color, None);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.draw_line(
        (caret.from.x as f32, caret.from.y as f32),
        (caret.to.x as f32, caret.to.y as f32),
        &state.paints.aux_stroke,
    );
}

/// `drawEditingText` (`feedback.ts:169`): the text being typed into, in its own frame.
pub fn draw_editing_text(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    editing_text_id: Option<&JsString>,
    editor: Option<&TextEditorSnapshot>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(node) = editing_text_id.and_then(|id| graph.node(id)) else {
        return;
    };
    let Some(editor) = editor else {
        return;
    };
    let outset = if graph.labelled_connector(node).is_some() {
        scene_graph::scene::connectors::CONNECTOR_LABEL_PADDING
    } else {
        0.0
    };
    // A connector label is outlined by its plate, as FigJam outlines it, and shows its
    // placeholder while it is empty.
    let placeholder = crate::placeholder::connector_label_placeholder_node(
        graph,
        node,
        state.connector_label_placeholder.as_deref(),
        node.id.value(),
    );
    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    in_node_space(canvas, &matrix, || {
        if let Some(placeholder) = &placeholder {
            let fills = placeholder.fills.value().map_or(&[][..], Vec::as_slice);
            let mut draw = |state: &mut SkiaState, fill: &scene_graph::types::Fill| {
                crate::text::render_text(state, canvas, placeholder, Some(fill));
            };
            crate::fills::paint_fills(state, fills, placeholder, graph, &mut draw);
        }
        draw_text_edit_overlay(state, canvas, node, editor, outset);
    });
}

#[cfg(test)]
mod tests {
    use super::previous_grapheme_boundary;

    #[test]
    fn grapheme_boundaries_match_utf16_indices() {
        assert_eq!(previous_grapheme_boundary("Hello", 5), 4);
        assert_eq!(previous_grapheme_boundary("Hello", 1), 0);
        assert_eq!(previous_grapheme_boundary("Hello", 0), 0);
        // A combining mark stays with its base: `e` plus U+0301 is one grapheme of two units.
        assert_eq!(previous_grapheme_boundary("e\u{301}", 2), 0);
        // An emoji outside the BMP is one grapheme of two UTF-16 units.
        assert_eq!(previous_grapheme_boundary("a\u{1f600}b", 3), 1);
    }
}
