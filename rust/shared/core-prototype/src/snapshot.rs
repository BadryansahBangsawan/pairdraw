//! `snapshot.ts`: drawing a frame as play shows it, over a renderer seam. The crate has no live
//! renderer (no Skia, no canvas): `snapshot_play_frame` keeps the TS flow around the pixels and
//! the window supplies a `SnapshotRenderer` over its Skia surface.

use std::collections::HashMap;

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::play::Vector;

/// World-space area a frame is drawn into (`VisualBounds`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldArea {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// The canvas/Skia surface seam `snapshotPlayFrame` draws through.
pub trait SnapshotSurface {
    /// `canvas.clear(TRANSPARENT)`.
    fn clear_transparent(&mut self);
    /// `canvas.scale(sx, sy)`.
    fn scale(&mut self, sx: f64, sy: f64);
    /// `canvas.translate(tx, ty)`.
    fn translate(&mut self, tx: f64, ty: f64);
    /// `withWorldViewport(renderer, area, () => renderer.renderNode(canvas, graph, frameId,
    /// { playing: true, playScroll: scroll }))`.
    fn render_frame(
        &mut self,
        graph: &Graph,
        frame_id: &JsString,
        scroll: Option<&HashMap<JsString, Vector>>,
        area: &WorldArea,
    );
    /// `surface.flush()`.
    fn flush(&mut self);
    /// `surface.makeImageSnapshot()` then `image.encodeToBytes()`; `None` when encoding fails.
    fn encode_png(&mut self) -> Option<Vec<u8>>;
}

/// The renderer seam: picture cache invalidation and surface creation.
pub trait SnapshotRenderer {
    /// `renderer.invalidateNodePicture(id)`.
    fn invalidate_node_picture(&mut self, id: &JsString);
    /// `renderer.ck.MakeSurface(width, height)`; `None` when no surface can be made.
    fn make_surface(&mut self, width: f64, height: f64) -> Option<Box<dyn SnapshotSurface>>;
}

/// `snapshotPlayFrame` options.
pub struct SnapshotOptions<'a> {
    pub scale: f64,
    pub scroll: Option<&'a HashMap<JsString, Vector>>,
    pub touched: Option<&'a [JsString]>,
}

/// `snapshotPlayFrame(renderer, graph, frameId, options)`: draws a frame as play shows it to PNG
/// bytes. The canvas may be one another pane edits with, so the drawings kept by id for the
/// touched layers are dropped before and after. `None` when the frame cannot be drawn.
pub fn snapshot_play_frame(
    renderer: &mut dyn SnapshotRenderer,
    graph: &Graph,
    frame_id: &JsString,
    options: &SnapshotOptions<'_>,
) -> Option<Vec<u8>> {
    let frame = graph.node(frame_id)?;
    let bounds = graph.axis_aligned_world_bounds(frame);
    let width = (bounds.width * options.scale).ceil();
    let height = (bounds.height * options.scale).ceil();
    if width <= 0.0 || height <= 0.0 || !width.is_finite() || !height.is_finite() {
        return None;
    }
    let touched: Vec<JsString> = options
        .touched
        .map(<[JsString]>::to_vec)
        .unwrap_or_default();
    let bytes = {
        let mut surface = renderer.make_surface(width, height)?;
        for id in &touched {
            renderer.invalidate_node_picture(id);
        }
        surface.clear_transparent();
        surface.scale(options.scale, options.scale);
        surface.translate(-bounds.x, -bounds.y);
        let area = WorldArea {
            min_x: bounds.x,
            min_y: bounds.y,
            max_x: bounds.x + bounds.width,
            max_y: bounds.y + bounds.height,
        };
        surface.render_frame(graph, frame_id, options.scroll, &area);
        surface.flush();
        surface.encode_png()
    };
    for id in &touched {
        renderer.invalidate_node_picture(id);
    }
    bytes
}
