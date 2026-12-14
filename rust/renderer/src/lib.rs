//! The Pairdraw renderer: the port of `packages/core/src/canvas` (row 3.2 of `rust/MAP.md`) on
//! skia-safe. Slice R1 covers the scene traversal, the layer transforms, culling, the opacity and
//! blend isolation layers, the clip, and solid fills on a layer's box, rounded box, oval and
//! smoothed box (`docs/specs/rust-renderer.md`).
//!
//! Every module mirrors its TypeScript file: `scene.rs` is `canvas/scene.ts`, `shapes.rs` is
//! `canvas/shapes.ts`, `fills.rs` is `canvas/fills.ts`, `colors.rs` is `canvas/renderer/colors.ts`,
//! `blend.rs` is `canvas/blend.ts`, and `visual_bounds.rs` is `canvas/renderer/visual-bounds.ts`.

pub mod blend;
pub mod colors;
pub mod fills;
pub mod scene;
pub mod shapes;
pub mod visual_bounds;

pub use scene::{
    RenderOverlays, RotationPreview, is_culled, render_child_ids, render_node,
    render_scene_to_canvas,
};

use scene_graph::types::JsString;
use skia_safe::paint::Style;
use skia_safe::{Matrix, Paint};

use crate::colors::ColorProfile;

/// The scratch paints a `SkiaRenderer` keeps (`canvas/renderer/paints.ts`). The fill and stroke
/// paints are anti-aliased fills and strokes; the layer paints start blank, as CanvasKit makes
/// them.
pub struct Paints {
    pub fill: Paint,
    pub stroke: Paint,
    pub opacity: Paint,
    pub effect_layer: Paint,
}

impl Default for Paints {
    fn default() -> Self {
        let mut fill = Paint::default();
        fill.set_style(Style::Fill);
        fill.set_anti_alias(true);
        let mut stroke = Paint::default();
        stroke.set_style(Style::Stroke);
        stroke.set_anti_alias(true);
        Paints {
            fill,
            stroke,
            opacity: Paint::default(),
            effect_layer: Paint::default(),
        }
    }
}

/// A 3×3 matrix in CanvasKit's row-major order as Skia stores it: `[scaleX, skewX, transX,
/// skewY, scaleY, transY, persp0, persp1, persp2]`.
pub fn sk_matrix(m: &[f64; 9]) -> Matrix {
    Matrix::new_all(
        m[0] as f32,
        m[1] as f32,
        m[2] as f32,
        m[3] as f32,
        m[4] as f32,
        m[5] as f32,
        m[6] as f32,
        m[7] as f32,
        m[8] as f32,
    )
}

/// The viewport a renderer culls against, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        }
    }
}

/// A node whose draw threw, as `renderer.onNodeDrawFailure` reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawFailure {
    pub node_id: JsString,
    pub message: String,
}

/// What one draw reads and writes on a renderer: the `SkiaRenderer` fields R1 uses.
pub struct SkiaState {
    pub paints: Paints,
    pub world_viewport: Viewport,
    /// `viewportImageRendering`: set while a screen canvas draws image previews; an export clears
    /// it (`pipeline.ts:33`).
    pub viewport_image_rendering: bool,
    /// `drawingFullEffects`: set while an export draws the document, so every effect is drawn.
    pub drawing_full_effects: bool,
    /// `reducedEffects`: a canvas that draws effects cheaply (`renderer.ts`).
    pub reduced_effects: bool,
    /// `boundEffectLayersToViewport`: a screen canvas clips a layer's effects to the viewport.
    pub bound_effect_layers_to_viewport: bool,
    /// `documentColorSpace`, which a stored colour is converted through before Skia draws it.
    pub document_color_space: ColorProfile,
    /// `supersampledOutput`: the export's output-from-world matrix at 2×, read by image sampling
    /// (R4, `canvas/images/sampling.ts`).
    pub supersampled_output: Option<[f64; 9]>,
    /// `stickyPlaceholder`: a canvas may draw a sticky's note as its placeholder (R7).
    pub sticky_placeholder: bool,
    /// `_nodeCount` and `_culledCount`, the profiler's counters.
    pub node_count: u64,
    pub culled_count: u64,
    /// The draw failures `reportNodeDrawFailure` collected, one per node and message.
    pub draw_failures: Vec<DrawFailure>,
}

impl Default for SkiaState {
    fn default() -> Self {
        SkiaState {
            paints: Paints::default(),
            world_viewport: Viewport::default(),
            viewport_image_rendering: false,
            drawing_full_effects: false,
            reduced_effects: false,
            bound_effect_layers_to_viewport: false,
            document_color_space: ColorProfile::Srgb,
            supersampled_output: None,
            sticky_placeholder: false,
            node_count: 0,
            culled_count: 0,
            draw_failures: Vec::new(),
        }
    }
}

impl SkiaState {
    pub fn new() -> Self {
        Self::default()
    }

    /// `useDocumentColorSpace(space)` (`renderer.ts`): the space a paint's colour converts through.
    pub fn use_document_color_space(&mut self, space: Option<&JsString>) {
        self.document_color_space = match space {
            Some(space) => ColorProfile::of(space),
            None => ColorProfile::Srgb,
        };
    }

    /// `reportNodeDrawFailure` (`scene.ts:404`): each node and message is reported once.
    pub fn report_draw_failure(&mut self, node_id: &JsString, message: &str) {
        let failure = DrawFailure {
            node_id: node_id.clone(),
            message: message.to_owned(),
        };
        if !self.draw_failures.contains(&failure) {
            self.draw_failures.push(failure);
        }
    }
}
