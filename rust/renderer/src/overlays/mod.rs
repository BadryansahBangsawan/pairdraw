//! `canvas/renderer/overlay-pass.ts` and `pipeline.ts`'s `drawAboveScene`: the labels, editing
//! overlays and chrome a canvas draws over the scene (slice R10). The entry point is
//! [`render_overlays_layer`], which draws the `overlays` layer of `renderFromEditorState`.

pub mod annotations;
pub mod auto_layout_hover;
pub mod component_sets;
pub mod connectors;
pub mod feedback;
pub mod gradient_handles;
pub mod guides;
pub mod hover;
pub mod image_crop;
pub mod issues;
pub mod layout_outlines;
pub mod measurement;
pub mod node_edit;
pub mod node_look;
pub mod outline;
pub mod pen;
pub mod pixel_grid;
pub mod presence;
pub mod prototype;
pub mod rulers;
pub mod selection;
pub mod shape_handles;
pub mod slots;
pub mod spacing;
pub mod state;
pub mod text;
pub mod text_edit;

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
    state.selection_theme = screen.selection_theme.clone().on_page(&screen.page_color);
    let handle_fill = state.handle_fill();
    state.paints.pen_vertex_fill.set_color4f(handle_fill, None);
    state.ruler_theme = screen.ruler_theme.clone();
    state.use_document_color_space(Some(&graph.document_color_space));
    state.world_viewport = crate::Viewport {
        x: -screen.pan_x / screen.zoom,
        y: -screen.pan_y / screen.zoom,
        w: screen.viewport_width / screen.zoom,
        h: screen.viewport_height / screen.zoom,
    };

    canvas.clear(Color::TRANSPARENT);
    // `pipeline.ts:265`: every render starts a fresh status-label list for hit testing.
    state.status_labels.clear();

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

/// `measurementVisible(overlays)` (`overlay-pass.ts:24`).
fn measurement_visible(overlays: &state::ScreenOverlays) -> bool {
    overlays.measurement_mode != state::MeasurementMode::Off
        && overlays.editing_text_id.is_none()
        && overlays.node_edit_state.is_none()
        && overlays.pen_state.is_none()
}

/// `drawPaintEditHandles` (`overlay-pass.ts:57`): gradient handles or image crop in place of
/// the layer's selection while a paint is edited.
fn draw_paint_edit_handles(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    overlays: &state::ScreenOverlays,
    rotation_preview: Option<crate::RotationPreview<'_>>,
) -> bool {
    if overlays.playing {
        return false;
    }
    if gradient_handles::has_edited_gradient(graph, overlays.gradient_edit.as_ref()) {
        gradient_handles::draw_gradient_handles(
            state,
            canvas,
            graph,
            overlays.gradient_edit.as_ref(),
            rotation_preview,
        );
        return true;
    }
    if image_crop::has_edited_image(state, graph, overlays.image_edit.as_ref()) {
        image_crop::draw_image_crop(
            state,
            canvas,
            graph,
            overlays.image_edit.as_ref(),
            rotation_preview,
        );
        return true;
    }
    false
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
    let measuring = measurement_visible(overlays);
    let hovered_node_id = if measuring
        || overlays
            .hovered_node_id
            .as_ref()
            .zip(overlays.node_edit_state.as_ref())
            .is_some_and(|(h, ne)| h == &ne.node_id)
    {
        None
    } else {
        overlays.hovered_node_id.as_ref()
    };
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
    if !measuring {
        slots::draw_slot_outlines(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            hovered_node_id,
            rotation_preview,
        );
        layout_outlines::draw_layout_outlines(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            hovered_node_id,
            overlays,
        );
        prototype::draw_prototype_connections(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            rotation_preview,
        );
    }
    hover::draw_hover_highlight(state, canvas, graph, hovered_node_id, rotation_preview);
    issues::draw_issue_highlight(
        state,
        canvas,
        graph,
        overlays.design_issue_highlight.as_ref(),
        rotation_preview,
    );
    annotations::draw_annotation_overlays(state, canvas, graph, overlays.show_annotations);
    feedback::draw_drop_target(
        state,
        canvas,
        graph,
        overlays.drop_target_id.as_ref(),
        rotation_preview,
    );
    connectors::draw_connector_target(
        state,
        canvas,
        graph,
        overlays.connector_target.as_ref(),
        rotation_preview,
    );
    text_edit::draw_editing_text(
        state,
        canvas,
        graph,
        overlays.editing_text_id.as_ref(),
        overlays.text_editor.as_ref(),
        rotation_preview,
    );
    if !draw_paint_edit_handles(state, canvas, graph, overlays, rotation_preview) {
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
    }
    if measuring {
        measurement::draw_measurements(
            state,
            canvas,
            graph,
            &screen.selected_ids,
            overlays.hovered_node_id.as_ref(),
        );
    }
    feedback::draw_flashes(state, canvas, graph);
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
    if !measuring && !overlays.transforming && state.edit_handles {
        auto_layout_hover::draw_auto_layout_hover(
            state,
            canvas,
            graph,
            overlays.auto_layout_hover.as_ref(),
        );
        if let Some(ref spacing) = overlays.layout_spacing {
            auto_layout_hover::draw_auto_layout_spacing(state, canvas, graph, &spacing.node_id);
        }
    }
    node_edit::draw_node_edit_overlay(state, canvas, graph, overlays.node_edit_state.as_ref());
    pen::draw_pen_overlay(state, canvas, overlays.pen_state.as_ref());
    pen::draw_pencil_overlay(state, canvas, overlays.pencil_state.as_ref());
    feedback::draw_snap_marks(state, canvas, &overlays.snap_guides);
    presence::draw_presence_cursors(state, canvas, graph, &overlays.presence_cursors);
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
