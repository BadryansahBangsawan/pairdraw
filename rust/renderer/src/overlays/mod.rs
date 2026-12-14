//! `canvas/renderer/overlay-pass.ts` and `pipeline.ts`'s `drawAboveScene`: the labels, editing
//! overlays and chrome a canvas draws over the scene (slice R10). The entry point is
//! [`render_overlays_layer`], which draws the `overlays` layer of `renderFromEditorState`.

pub mod component_sets;
pub mod feedback;
pub mod guides;
pub mod hover;
pub mod measurement;
pub mod outline;
pub mod pixel_grid;
pub mod rulers;
pub mod selection;
pub mod shape_handles;
pub mod spacing;
pub mod state;
pub mod text;

use skia_safe::{Canvas, Color};

use scene_graph::scene::Graph;

use crate::SkiaState;
use crate::labels::cache::LabelCache;
use crate::labels::draw::{LabelPassInputs, draw_label_pass};

/// `render`/`drawAboveScene` for `layer === 'overlays'`: a transparent surface, then the label
/// pass, the overlay pass and the chrome pass, each scaled by `dpr`.
pub fn render_overlays_layer(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    screen: &state::ScreenState,
    cache: &mut LabelCache,
) {
    state.dpr = screen.dpr;
    state.pan_x = screen.pan_x;
    state.pan_y = screen.pan_y;
    state.zoom = screen.zoom;
    state.viewport_width = screen.viewport_width;
    state.viewport_height = screen.viewport_height;
    state.show_rulers = screen.show_rulers;
    state.edit_handles = screen.edit_handles;
    state.page_color = screen.page_color.clone();
    state.selection_theme = screen.selection_theme.clone();
    state.ruler_theme = screen.ruler_theme.clone();
    state.use_document_color_space(Some(&graph.document_color_space));
    state.world_viewport = crate::Viewport {
        x: -screen.pan_x / screen.zoom,
        y: -screen.pan_y / screen.zoom,
        w: screen.viewport_width / screen.zoom,
        h: screen.viewport_height / screen.zoom,
    };

    canvas.clear(Color::TRANSPARENT);

    let dpr = screen.dpr as f32;
    let rotation_preview = screen.overlays.rotation_preview();

    canvas.save();
    canvas.scale((dpr, dpr));
    cache.update(graph, Some(&screen.page_id), screen.scene_version, 0);
    if !screen.playing {
        let inputs = LabelPassInputs {
            selected_ids: &screen.selected_ids,
            hovered_node_id: screen.overlays.hovered_node_id.as_ref(),
            renaming_label_id: screen.overlays.renaming_label_id.as_ref(),
            rotation_preview,
        };
        draw_label_pass(state, canvas, graph, cache, &inputs);
    }
    canvas.restore();

    canvas.save();
    canvas.scale((dpr, dpr));
    if !screen.playing {
        draw_overlay_pass(state, canvas, graph, screen, cache, rotation_preview);
    }
    draw_chrome_pass(state, canvas, graph, screen, rotation_preview);
    canvas.restore();
}

/// `drawOverlayPass` (`overlay-pass.ts:75`): every editing overlay, in the TS order.
fn draw_overlay_pass(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    screen: &state::ScreenState,
    cache: &LabelCache,
    rotation_preview: Option<crate::RotationPreview<'_>>,
) {
    let overlays = &screen.overlays;
    if overlays.show_pixel_grid == Some(true) {
        let _ = pixel_grid::draw_pixel_grid(state, canvas);
    }
    component_sets::draw_component_set_borders(state, canvas, graph, cache, rotation_preview);
    hover::draw_code_focus(
        state,
        canvas,
        graph,
        overlays.code_focus_node_id.as_ref(),
        rotation_preview,
    );
    hover::draw_hover_highlight(
        state,
        canvas,
        graph,
        overlays.hovered_node_id.as_ref(),
        rotation_preview,
    );
    feedback::draw_drop_target(
        state,
        canvas,
        graph,
        overlays.drop_target_id.as_ref(),
        rotation_preview,
    );
    selection::draw_selection(state, canvas, graph, &screen.selected_ids, overlays);
    if !overlays.transforming && state.edit_handles {
        shape_handles::draw_shape_handles(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            overlays.shape_handle_hover.as_ref(),
            rotation_preview,
        );
    }
    if let Some(redline) = overlays
        .guides
        .as_ref()
        .and_then(|guides| guides.redline.as_ref())
    {
        measurement::draw_measurement_segment(state, canvas, redline);
    }
    guides::draw_guides(
        state,
        canvas,
        graph,
        &screen.page_id,
        overlays.guides.as_ref(),
    );
    feedback::draw_snap_guides(state, canvas, &overlays.snap_guides);
    feedback::draw_marquee(state, canvas, overlays.marquee.as_ref());
    feedback::draw_layout_insert_indicator(
        state,
        canvas,
        overlays.layout_insert_indicator.as_ref(),
    );
    feedback::draw_snap_marks(state, canvas, &overlays.snap_guides);
}

/// `drawChromePass` (`overlay-pass.ts:135`): the rulers and the profiler HUD.
fn draw_chrome_pass(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    screen: &state::ScreenState,
    rotation_preview: Option<crate::RotationPreview<'_>>,
) {
    let _ = rotation_preview;
    if state.show_rulers {
        rulers::draw_rulers(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            screen.overlays.guides.as_ref(),
        );
    }
}
