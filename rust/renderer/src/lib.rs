//! The Pairdraw renderer: the port of `packages/core/src/canvas` (row 3.2 of `rust/MAP.md`) on
//! skia-safe. Slice R1 covers the scene traversal, the layer transforms, culling, the opacity and
//! blend isolation layers, the clip, and solid fills on a layer's box, rounded box, oval and
//! smoothed box (`docs/specs/rust-renderer.md`).
//!
//! Every module mirrors its TypeScript file: `scene.rs` is `canvas/scene.ts`, `shapes.rs` is
//! `canvas/shapes.ts`, `fills.rs` is `canvas/fills.ts`, `colors.rs` is `canvas/renderer/colors.ts`,
//! `blend.rs` is `canvas/blend.ts`, and `visual_bounds.rs` is `canvas/renderer/visual-bounds.ts`.

pub mod adjusted_images;
pub mod blend;
pub mod boolean;
pub mod cache;
pub mod colors;
pub mod effects;
pub mod export;
pub mod fills;
pub mod gradients;
pub mod highlight_rect;
pub mod images;
pub mod labels;
pub mod layout_grids;
pub mod masks;
pub mod noise;
pub mod overlays;
pub mod paths;
pub mod patterns;
pub mod placeholder;
pub mod scene;
pub mod shaders;
pub mod shadows;
pub mod shapes;
pub mod strokes;
pub mod text;
pub mod text_path;
pub mod texture;
pub mod visual_bounds;

pub use scene::{
    RenderOverlays, RotationPreview, is_culled, render_child_ids, render_node,
    render_scene_to_canvas,
};

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use scene_graph::types::JsString;
use skia_safe::paint::Style;
use skia_safe::{Color4f, Image, ImageFilter, MaskFilter, Matrix, Paint, RuntimeEffect, Surface};

use crate::blend::BlenderCache;
use crate::cache::ResourceCache;
use crate::labels::status::PlacedStatusLabel;
use crate::shaders::compile::CompiledShader;
use crate::text::emoji::EmojiImageCache;

use crate::colors::ColorProfile;
use crate::paths::cache::PathCaches;

/// `SkColor4f::toSkColor()`: the 8-bit colour Skia rounds a paint's float colour to. skia-safe's
/// `Color4f::to_color` truncates each channel instead, which leaves a colour whose product with
/// 255 is fractional one level low (`0.23` alpha draws 58, CanvasKit draws 59). Paints take
/// `set_color4f` and keep the float, so this is only for APIs that demand an 8-bit colour, such as
/// a paragraph's `TextStyle::set_color`.
pub fn color4f_to_sk_color(color: skia_safe::Color4f) -> skia_safe::Color {
    fn channel(value: f32) -> u8 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    }
    skia_safe::Color::from_argb(
        channel(color.a),
        channel(color.r),
        channel(color.g),
        channel(color.b),
    )
}

#[cfg(test)]
mod color_tests {
    use super::color4f_to_sk_color;
    use skia_safe::Color4f;

    #[test]
    fn color4f_to_sk_color_rounds_like_skia() {
        // The frame title's 0.23 alpha: Skia rounds 58.65 to 59, `Color4f::to_color` truncates.
        let title = color4f_to_sk_color(Color4f::new(0.0, 0.0, 0.0, 0.23));
        assert_eq!(skia_safe::Color::a(title), 59);
        assert_eq!(
            skia_safe::Color::a(Color4f::new(0.0, 0.0, 0.0, 0.23).to_color()),
            58
        );
        // A half step rounds up, as `SkScalarRoundToInt` does.
        assert_eq!(
            skia_safe::Color::a(color4f_to_sk_color(Color4f::new(0.0, 0.0, 0.0, 0.5))),
            128
        );
        assert_eq!(
            skia_safe::Color::r(color4f_to_sk_color(Color4f::new(1.0, 0.5, 0.0, 1.0))),
            255
        );
    }
}

/// The scratch paints a `SkiaRenderer` keeps (`canvas/renderer/paints.ts`). The fill and stroke
/// paints are anti-aliased fills and strokes; the layer paints start blank, as CanvasKit makes
/// them.
pub struct Paints {
    pub fill: Paint,
    pub stroke: Paint,
    pub opacity: Paint,
    pub effect_layer: Paint,
    /// `auxFill`: the paint a shadow, mask blur or shader effect draws with.
    pub aux_fill: Paint,
    /// `auxStroke`: the chrome stroke labels and outlines draw with.
    pub aux_stroke: Paint,
    /// The pen's committed path: black, the live object's own weight (`paints.ts:78`).
    pub pen_live_stroke: Paint,
    /// The grey technical outline over the pen's committed path (`paints.ts:72`).
    pub pen_path: Paint,
    /// The pencil stroke being drawn; its colour and width are set per frame (`paints.ts:84`).
    pub pencil_stroke: Paint,
    /// The pen's tangent handle lines (`paints.ts:90`).
    pub pen_handle: Paint,
    pub pen_vertex_fill: Paint,
    pub pen_vertex_stroke: Paint,
    /// `selectionPaint`: the selection outline and its handles (`paints.ts:24`).
    pub selection: Paint,
    /// `snapPaint`: the colour alignment guides draw in.
    pub snap: Paint,
    /// The rulers' background, ticks, text, highlight, edge badges and badge labels
    /// (`paints.ts:38`).
    pub ruler_bg: Paint,
    pub ruler_tick: Paint,
    pub ruler_text: Paint,
    pub ruler_highlight: Paint,
    pub ruler_badge: Paint,
    pub ruler_label: Paint,
}

impl Default for Paints {
    fn default() -> Self {
        let mut fill = Paint::default();
        fill.set_style(Style::Fill);
        fill.set_anti_alias(true);
        let mut stroke = Paint::default();
        stroke.set_style(Style::Stroke);
        stroke.set_anti_alias(true);
        let mut aux_fill = Paint::default();
        aux_fill.set_style(Style::Fill);
        aux_fill.set_anti_alias(true);
        let mut aux_stroke = Paint::default();
        aux_stroke.set_style(Style::Stroke);
        aux_stroke.set_anti_alias(true);
        let mut pen_live_stroke = Paint::default();
        pen_live_stroke.set_style(Style::Stroke);
        pen_live_stroke.set_stroke_width(2.0);
        pen_live_stroke.set_color4f(Color4f::new(0.0, 0.0, 0.0, 1.0), None);
        pen_live_stroke.set_anti_alias(true);
        let mut pen_path = Paint::default();
        pen_path.set_style(Style::Stroke);
        pen_path.set_stroke_width(1.0);
        pen_path.set_color4f(Color4f::new(0.698, 0.698, 0.698, 1.0), None);
        pen_path.set_anti_alias(true);
        let mut pencil_stroke = Paint::default();
        pencil_stroke.set_style(Style::Stroke);
        pencil_stroke.set_stroke_cap(skia_safe::PaintCap::Round);
        pencil_stroke.set_stroke_join(skia_safe::PaintJoin::Round);
        pencil_stroke.set_anti_alias(true);
        let mut pen_handle = Paint::default();
        pen_handle.set_style(Style::Stroke);
        pen_handle.set_stroke_width(1.0);
        pen_handle.set_anti_alias(true);
        let mut pen_vertex_fill = Paint::default();
        pen_vertex_fill.set_style(Style::Fill);
        pen_vertex_fill.set_color(skia_safe::Color::WHITE);
        pen_vertex_fill.set_anti_alias(true);
        let mut pen_vertex_stroke = Paint::default();
        pen_vertex_stroke.set_style(Style::Stroke);
        pen_vertex_stroke.set_stroke_width(1.0);
        pen_vertex_stroke.set_anti_alias(true);
        let mut selection = Paint::default();
        selection.set_style(Style::Stroke);
        selection.set_stroke_width(1.0);
        selection.set_anti_alias(true);
        let mut ruler_bg = Paint::default();
        ruler_bg.set_color4f(Color4f::new(0.14, 0.14, 0.14, 1.0), None);
        let mut ruler_tick = Paint::default();
        ruler_tick.set_color4f(Color4f::new(0.4, 0.4, 0.4, 1.0), None);
        ruler_tick.set_stroke_width(1.0);
        ruler_tick.set_anti_alias(true);
        let mut ruler_text = Paint::default();
        ruler_text.set_color4f(Color4f::new(0.55, 0.55, 0.55, 1.0), None);
        ruler_text.set_anti_alias(true);
        let mut ruler_highlight = Paint::default();
        ruler_highlight.set_anti_alias(true);
        let mut ruler_badge = Paint::default();
        ruler_badge.set_anti_alias(true);
        let mut ruler_label = Paint::default();
        ruler_label.set_color(skia_safe::Color::WHITE);
        ruler_label.set_anti_alias(true);
        Paints {
            fill,
            stroke,
            opacity: Paint::default(),
            effect_layer: Paint::default(),
            aux_fill,
            aux_stroke,
            pen_live_stroke,
            pen_path,
            pencil_stroke,
            pen_handle,
            pen_vertex_fill,
            pen_vertex_stroke,
            selection,
            ruler_bg,
            ruler_tick,
            ruler_text,
            ruler_highlight,
            ruler_badge,
            ruler_label,
            snap: Paint::default(),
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

/// Selection chrome on the canvas and the text drawn on it, such as size pills and ruler
/// badges (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionTheme {
    pub color: scene_graph::types::Color,
    pub foreground: scene_graph::types::Color,
    /// Pairdraw's own look of the selection (`overlays/node_look.rs`): `color` is its ink on a light page and
    /// `foreground` what is written on that. Without it the overlays are the ported ones.
    pub look: Option<SelectionLook>,
}

/// What the own look adds to a [`SelectionTheme`].
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionLook {
    /// The point a person holds, selected text and prototype links.
    pub accent: scene_graph::types::Color,
    /// `color` and `foreground` on a dark page: the page decides, not the theme of the window around it.
    pub on_dark: (scene_graph::types::Color, scene_graph::types::Color),
}

impl SelectionTheme {
    /// The theme as a page of the colour `page` needs it.
    pub(crate) fn on_page(mut self, page: &scene_graph::types::Color) -> Self {
        if let Some(look) = &self.look
            && relative_luminance(page) < DARK_PAGE
        {
            (self.color, self.foreground) = look.on_dark.clone();
        }
        self
    }
}

/// The luminance at which black and white have the same contrast.
const DARK_PAGE: f64 = 0.179;

fn relative_luminance(color: &scene_graph::types::Color) -> f64 {
    let line = |c: f64| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * line(color.r) + 0.7152 * line(color.g) + 0.0722 * line(color.b)
}

impl Default for SelectionTheme {
    fn default() -> Self {
        SelectionTheme {
            color: scene_graph::types::Color {
                r: 0.23,
                g: 0.51,
                b: 0.96,
                a: 1.0,
            },
            foreground: scene_graph::types::Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            look: None,
        }
    }
}

/// The rulers' colours (`renderer/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct RulerTheme {
    pub background: scene_graph::types::Color,
    pub tick: scene_graph::types::Color,
    pub text: scene_graph::types::Color,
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
    /// `stickyPlaceholder`: the text a canvas draws an empty sticky's note as, or `None` on an
    /// export or a canvas that shows no placeholders (`text/placeholder.ts`).
    pub sticky_placeholder: Option<String>,
    /// `connectorLabelPlaceholder`: the text an empty connector label being typed into shows.
    pub connector_label_placeholder: Option<String>,
    /// `_flashes`: the layer highlights that fade in, hold and fade out (`highlight-rect.ts`).
    pub flashes: Vec<Flash>,
    /// `_flashPaint`: the highlight's stroke paint, built once (`highlight-rect.ts:9`).
    pub flash_paint: Option<Paint>,
    /// The clock `drawFlashes` reads, in milliseconds. A replay sets it so a flash's phase is
    /// the one the capture drew; a screen canvas leaves it `None` and reads the wall clock.
    pub now_ms: Option<f64>,
    /// `statusLabels`: where the status labels drawn last put their layer, for hit testing.
    pub status_labels: Vec<PlacedStatusLabel>,
    /// `_nodeCount` and `_culledCount`, the profiler's counters.
    pub node_count: u64,
    pub culled_count: u64,
    /// The draw failures `reportNodeDrawFailure` collected, one per node and message.
    pub draw_failures: Vec<DrawFailure>,
    /// `nodePaths`: the paths built for each node, shared with the strokes and their outlines.
    pub node_paths: PathCaches,
    /// `imageCache`: decoded mipmapped images keyed by image hash (`canvas/fills.ts`).
    pub image_cache: ResourceCache<JsString, Image>,
    /// `noiseTileCache`: cached 1024x1024 noise level and colour tiles (`canvas/noise/tile.ts`).
    pub noise_tile_cache: ResourceCache<String, Image>,
    /// `textureNoiseCache`: cached 256x256 displacement tiles (`canvas/texture.ts`).
    pub texture_noise_cache: ResourceCache<String, Image>,
    /// `diamondGradientEffect`: compiled diamond gradient SkSL (`canvas/gradients/diamond.ts`).
    pub diamond_gradient_effect: Option<RuntimeEffect>,
    /// Compiled image adjustments SkSL (`canvas/images/adjustments.ts`).
    pub image_adjustments_effect: Option<RuntimeEffect>,
    /// Compiled noise grain SkSL; `Some(None)` caches a compile failure (`canvas/noise/render.ts`).
    pub noise_grain_effect: Option<Option<RuntimeEffect>>,
    /// The font host text draws on (`loadFonts`): the faces, paragraphs and shaped lines.
    pub font_host: Option<Rc<core_font_host::FontHost>>,
    /// `textPreparation`: the texts laid out for earlier draws.
    pub prepared_texts: text::prepared::PreparedTexts,
    /// `emojiImageCache`: the images colour emoji are drawn from (`canvas/text/emoji/index.ts`).
    pub emoji_image_cache: EmojiImageCache,
    /// `imageFilterCache`: the drop shadows, blurs and decal blurs built once per renderer
    /// (`canvas/renderer.ts`).
    pub image_filter_cache: ResourceCache<String, ImageFilter>,
    /// `maskFilterCache`: the mask blurs built once per renderer.
    pub mask_filter_cache: ResourceCache<u64, MaskFilter>,
    /// `linearBurnBlender` and `linearDodgeBlender`, the runtime blenders built once per renderer.
    pub blenders: BlenderCache,
    /// `shaderCache`: compiled user shaders keyed by source, with the order they were added.
    pub shader_cache: HashMap<String, Rc<CompiledShader>>,
    pub shader_cache_order: Vec<String>,
    /// `lastGood`: the source each paint last compiled from, so a broken edit keeps drawing.
    pub shader_last_good: HashMap<String, String>,
    pub shader_last_good_order: Vec<String>,
    /// The SDF images of the layers currently drawn, newest last (`canvas/shaders/sdf.ts`).
    pub sdf_cache: HashMap<String, Image>,
    pub sdf_cache_order: Vec<String>,
    /// `renderingSceneBacking`: whether the canvas keeps its scene drawing on GPU backing, where
    /// the effect raster cache may reuse a rasterized layer (`renderer.ts`).
    pub rendering_scene_backing: bool,
    /// `exportFontsSettled` (`renderer.ts:174`): an export settles every font before it draws, so
    /// a face that has not arrived keeps the text's own fonts rather than leaving the layer blank.
    pub export_fonts_settled: bool,
    /// `zoom` and `dpr`: how many device pixels one world unit spans, which the effect raster
    /// cache keys on.
    pub zoom: f64,
    pub dpr: f64,
    /// `panX` and `panY`: where the page's origin sits on screen, in device pixels.
    pub pan_x: f64,
    pub pan_y: f64,
    /// The canvas size the screen passes lay out in, in CSS pixels.
    pub viewport_width: f64,
    pub viewport_height: f64,
    pub show_rulers: bool,
    /// `editHandles`: the editor profile's handles, which a selected layer draws
    /// (`renderer.ts:226`, `pipeline.ts:115`).
    pub edit_handles: bool,
    /// `pageColor`: the colour behind the page, which a frame title's faded text reads against.
    pub page_color: scene_graph::types::Color,
    pub selection_theme: SelectionTheme,
    pub ruler_theme: Option<RulerTheme>,
    /// `pixelGridEffect`: the compiled pixel grid shader (`canvas/overlays/pixel-grid.ts`).
    pub pixel_grid_effect: Option<RuntimeEffect>,
    /// `fontGeneration`: bumped when fonts change, which invalidates cached pictures of text.
    pub font_generation: u64,
    /// `nodePictureCache`: each layer's recorded picture, and the paint key it was drawn under.
    pub node_picture_cache: HashMap<JsString, skia_safe::Picture>,
    pub node_picture_cache_generations: HashMap<JsString, u64>,
    pub node_picture_cache_paint_keys: HashMap<JsString, Option<String>>,
    /// `effectRasterCache`: the rasterized picture of a shadowed layer, keyed by node.
    pub effect_raster_cache: ResourceCache<JsString, EffectRaster>,
    /// `surface`: the canvas a screen renderer draws into; an export draws into the caller's.
    pub surface: Option<Surface>,
}

/// One entry of `_flashes` (`canvas/renderer.ts:324`): a layer highlighted for a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Flash {
    pub node_id: JsString,
    pub start_time: f64,
}

/// One entry of `effectRasterCache` (`canvas/renderer.ts`).
pub struct EffectRaster {
    pub image: Image,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub font_generation: u64,
    pub paint_key: Option<String>,
}

/// `constants.ts`: a blur, shadow, density or seed slider asks for a new one with every step.
const EFFECT_FILTER_CACHE_ENTRIES: usize = 64;
const NOISE_TILE_CACHE_ENTRIES: usize = 8;
const TEXTURE_NOISE_CACHE_ENTRIES: usize = 16;
/// `effect-raster-cache.ts`.
const MAX_EFFECT_RASTER_CACHE_PIXELS: usize = 24_000_000;
/// The decoded images kept. The web app keeps 128 MB, since they live in the memory of its
/// WebAssembly module, and draws a document with more from smaller previews; here the images drawn
/// lately all stay.
const IMAGE_CACHE_BYTES: usize = 512 * 1024 * 1024;
const IMAGE_CACHE_TIME: std::time::Duration = std::time::Duration::from_secs(10);

/// The bytes of a decoded image and its smaller copies.
fn image_weight(image: &Image) -> usize {
    image.width() as usize * image.height() as usize * 16 / 3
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
            sticky_placeholder: None,
            connector_label_placeholder: None,
            flashes: Vec::new(),
            flash_paint: None,
            now_ms: None,
            status_labels: Vec::new(),
            node_count: 0,
            culled_count: 0,
            draw_failures: Vec::new(),
            node_paths: PathCaches::new(),
            image_cache: ResourceCache::new(usize::MAX, IMAGE_CACHE_BYTES, image_weight)
                .keeping(IMAGE_CACHE_TIME),
            noise_tile_cache: ResourceCache::of_entries(NOISE_TILE_CACHE_ENTRIES),
            texture_noise_cache: ResourceCache::of_entries(TEXTURE_NOISE_CACHE_ENTRIES),
            diamond_gradient_effect: None,
            image_adjustments_effect: None,
            noise_grain_effect: None,
            font_host: render_font_host(),
            prepared_texts: text::prepared::PreparedTexts::default(),
            emoji_image_cache: EmojiImageCache::default(),
            image_filter_cache: ResourceCache::of_entries(EFFECT_FILTER_CACHE_ENTRIES),
            mask_filter_cache: ResourceCache::of_entries(EFFECT_FILTER_CACHE_ENTRIES),
            blenders: BlenderCache::default(),
            shader_cache: HashMap::new(),
            shader_cache_order: Vec::new(),
            shader_last_good: HashMap::new(),
            shader_last_good_order: Vec::new(),
            sdf_cache: HashMap::new(),
            sdf_cache_order: Vec::new(),
            rendering_scene_backing: false,
            export_fonts_settled: false,
            zoom: 1.0,
            dpr: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            viewport_width: 0.0,
            viewport_height: 0.0,
            show_rulers: true,
            edit_handles: true,
            page_color: scene_graph::types::Color {
                r: 0.96,
                g: 0.96,
                b: 0.96,
                a: 1.0,
            },
            selection_theme: SelectionTheme::default(),
            ruler_theme: None,
            pixel_grid_effect: None,
            font_generation: 0,
            node_picture_cache: HashMap::new(),
            node_picture_cache_generations: HashMap::new(),
            node_picture_cache_paint_keys: HashMap::new(),
            effect_raster_cache: ResourceCache::new(
                usize::MAX,
                MAX_EFFECT_RASTER_CACHE_PIXELS,
                |raster| raster.image.width() as usize * raster.image.height() as usize,
            ),
            surface: None,
        }
    }
}

/// The renderer's font host: the bundled faces every Inter weight draws from, as the TS
/// `fontManager.loadFont` loads them on demand, plus the faces `loadFonts` starts with.
fn render_font_host() -> Option<std::rc::Rc<core_font_host::FontHost>> {
    let mut host = core_font_host::FontHost::new().ok()?;
    for face in core_font_host::bundled_faces() {
        if let Err(message) = host.load_bundled(face.family, face.style) {
            eprintln!("font {} {}: {message}", face.family, face.style);
        }
    }
    Some(std::rc::Rc::new(host))
}

/// Configures the process to answer web font requests from a recorded responses directory (parity
/// harnesses); product binaries call `configure_web_fonts_from_env` instead.
pub fn configure_recorded_web_fonts(root: impl AsRef<std::path::Path>) -> Result<(), String> {
    core_font_host::FontHost::configure_recorded_web_fonts(root)
}

/// Configures the process web font fetch from the environment (`PAIRDRAW_RUST_FONT_RESPONSES`
/// names a recorded responses directory, else the real network client).
pub fn configure_web_fonts_from_env() -> Result<(), String> {
    core_font_host::FontHost::configure_web_fonts_from_env()
}

impl SkiaState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves the fonts `node_ids` draws in the way TS headless `prepareForExport` does
    /// (`resolveFontReadiness`), using the configured web font fetch, and makes this renderer
    /// draw and measure with those faces (including Noto Color Emoji for emoji, or the platform's
    /// own emoji font when the native app enables it).
    pub fn resolve_fonts(
        &mut self,
        graph: &scene_graph::scene::Graph,
        node_ids: &[JsString],
    ) -> Result<(), String> {
        // One web-capable manager per process (`fontManager` in TS): its loaded faces and
        // resolver caches persist across renders; the renderer draws a snapshot of its faces.
        let shared = core_font_host::process_host()?;
        shared.borrow_mut().load_fonts()?;
        // TS `headlessRenderThumbnail` awaits the renderer's bundled `loadFonts` before
        // `prepareForExport`'s `resolveFontReadiness`: the `.pen` read's pending per-node demands
        // settle before the union load (or over the policy pass's union).
        shared.borrow_mut().settle_pen_font_demands();
        shared
            .borrow_mut()
            .resolve_graph_fonts(graph, node_ids, "", true)?;
        let snapshot = shared.borrow_mut().snapshot_faces()?;
        self.font_host = Some(Rc::new(core_font_host::FontHost::from_faces(snapshot)));
        self.font_generation = shared.borrow().generation();
        Ok(())
    }

    /// `syncFontGeneration` (`renderer/fonts.ts:53`): copies the font manager's registration
    /// generation, invalidating cached text pictures and missing Noto emoji images.
    pub fn sync_font_generation(&mut self) {
        if let Ok(host) = core_font_host::process_host() {
            self.font_generation = host.borrow().generation();
        }
    }

    /// `invalidateNodePicture(id)` of each of `pictures` and `invalidateVectorPath(id)` of each of
    /// `paths` (`renderer.ts:601`): the next draw makes them again from the changed layers.
    pub fn forget_layers(&mut self, pictures: &HashSet<JsString>, paths: &HashSet<String>) {
        for id in pictures {
            self.effect_raster_cache.remove(id);
            self.node_picture_cache.remove(id);
            self.node_picture_cache_generations.remove(id);
            self.node_picture_cache_paint_keys.remove(id);
        }
        self.node_paths.invalidate_all_of(paths);
    }

    /// [`Self::forget_layers`] of every layer: another graph is drawn.
    pub fn forget_all_layers(&mut self) {
        self.effect_raster_cache.clear();
        self.node_picture_cache.clear();
        self.node_picture_cache_generations.clear();
        self.node_picture_cache_paint_keys.clear();
        self.node_paths.clear();
    }

    /// `useDocumentColorSpace(space)` (`renderer.ts`): the space a paint's colour converts through.
    pub fn use_document_color_space(&mut self, space: Option<&JsString>) {
        self.document_color_space = match space {
            Some(space) => ColorProfile::of(space),
            None => ColorProfile::Srgb,
        };
    }

    /// `selColor(alpha)` (`renderer.ts:410`).
    pub fn sel_color(&self, alpha: f64) -> skia_safe::Color4f {
        skia_safe::Color4f::new(
            self.selection_theme.color.r as f32,
            self.selection_theme.color.g as f32,
            self.selection_theme.color.b as f32,
            alpha as f32,
        )
    }

    /// The accent of the own look; the selection's colour without one.
    pub fn accent_color(&self, alpha: f64) -> skia_safe::Color4f {
        self.selection_theme.look.as_ref().map_or_else(
            || self.sel_color(alpha),
            |look| {
                skia_safe::Color4f::new(
                    look.accent.r as f32,
                    look.accent.g as f32,
                    look.accent.b as f32,
                    alpha as f32,
                )
            },
        )
    }

    /// What fills a handle inside its edge: white, and in the own look what is written on the selection, so that a
    /// light edge on a dark page still shows on a light layer.
    pub fn handle_fill(&self) -> skia_safe::Color4f {
        if self.selection_theme.look.is_some() {
            self.selection_foreground()
        } else {
            skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0)
        }
    }

    /// `selForegroundColor()` (`renderer.ts:415`).
    pub fn selection_foreground(&self) -> skia_safe::Color4f {
        skia_safe::Color4f::new(
            self.selection_theme.foreground.r as f32,
            self.selection_theme.foreground.g as f32,
            self.selection_theme.foreground.b as f32,
            1.0,
        )
    }

    /// `compColor(alpha)` (`renderer.ts:427`); `COMPONENT_COLOR` (`constants.ts:21`).
    pub fn comp_color(&self, alpha: f64) -> skia_safe::Color4f {
        skia_safe::Color4f::new(0.592, 0.278, 1.0, alpha as f32)
    }

    /// `slotColor(alpha)` (`renderer.ts:431`); `SLOT_COLOR` (`constants.ts:23`).
    pub fn slot_color(&self, alpha: f64) -> skia_safe::Color4f {
        skia_safe::Color4f::new(0.949, 0.294, 0.737, alpha as f32)
    }

    /// `isInComponent(node, graph)` (`renderer.ts:449`): a component, set or instance around the
    /// layer, unless the layer sits in a slot's content.
    pub fn is_in_component(
        &self,
        node: &scene_graph::types::SceneNode,
        graph: &scene_graph::scene::Graph,
    ) -> bool {
        let id = node.id.value().cloned().unwrap_or_default();
        let owner = graph
            .closest(&id, &mut |_, layer| {
                let kind = layer.type_.value().map(|kind| kind.as_str());
                Ok(
                    matches!(kind, Some("COMPONENT" | "COMPONENT_SET" | "INSTANCE"))
                        || scene_graph::scene::slots::slot_property_id(layer).is_some(),
                )
            })
            .ok()
            .flatten();
        owner.is_some_and(|owner_id| {
            graph
                .node(&owner_id)
                .is_some_and(|owner| scene_graph::scene::slots::slot_property_id(owner).is_none())
        })
    }

    /// `outlineColor(node, graph)` (`renderer.ts:439`).
    pub fn outline_color(
        &self,
        node: &scene_graph::types::SceneNode,
        graph: &scene_graph::scene::Graph,
    ) -> skia_safe::Color4f {
        // The own look has one colour for every layer.
        if self.selection_theme.look.is_some() {
            return self.sel_color(1.0);
        }
        if scene_graph::scene::slots::slot_property_id(node).is_some() {
            return self.slot_color(1.0);
        }
        if self.is_in_component(node, graph) {
            self.comp_color(1.0)
        } else {
            self.sel_color(1.0)
        }
    }

    /// `outlineForegroundColor(node, graph)` (`renderer.ts:444`).
    pub fn outline_foreground_color(
        &self,
        node: &scene_graph::types::SceneNode,
        graph: &scene_graph::scene::Graph,
    ) -> skia_safe::Color4f {
        if self.selection_theme.look.is_none()
            && (scene_graph::scene::slots::slot_property_id(node).is_some()
                || self.is_in_component(node, graph))
        {
            return skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0);
        }
        self.selection_foreground()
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

#[cfg(test)]
mod font_generation_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::Graph;
    use scene_graph::types::{JsString, NodeField, NodePatch, Slot, TextAutoResize};

    use super::SkiaState;

    #[test]
    fn resolve_fonts_syncs_the_generation_from_the_font_host() {
        let next_id = RefCell::new(0u32);
        let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
            let mut n = next_id.borrow_mut();
            let id = format!("0:{}", *n);
            *n += 1;
            id
        }));
        let mut graph = Graph::new(id_gen).expect("graph");
        let page = graph.get_pages(false)[0].clone();
        graph
            .create_node(
                "TEXT",
                &page,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Hello 🚀"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(16.0)),
                    NodeField::Fontweight(Slot::Value(400.0)),
                    NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
                ]),
            )
            .expect("text");
        let mut state = SkiaState::new();
        state.resolve_fonts(&graph, &[page]).expect("fonts resolve");
        assert!(
            state.font_generation > 0,
            "resolve_fonts syncs the generation with the font host"
        );
    }
}
