//! `editor/image-edit.ts`: image edit mode, as Figma's crop. Entering it turns a Fit or Tile
//! image into the crop that covers its layer; the handles and drags that follow are the
//! interface's, built on the geometry module.

use ferrigura_jsmath::node::{cos, sin};
use scene_graph::matrix::{IDENTITY, Mat3, invert, multiply, rotated, scaled};
use scene_graph::scene::Graph;
use scene_graph::types::{
    Fill, ImageScaleMode, JsString, Matrix, NodeField, NodePatch, SceneNode, Slot,
};
use sg_script::RecordedEvent;

use super::align::{js_max, js_min};
use crate::layout::num;
use crate::{Editor, R, assert_node_editable, kind};

/// The fill and layer being edited (`ImageEdit`).
#[derive(Clone, Debug)]
pub struct ImageEdit {
    node: JsString,
    index: usize,
}

/// `IMAGE_EDIT_EXCLUDED`: layers whose image fills are not reframed on the canvas.
const EXCLUDED: [&str; 8] = [
    "CANVAS",
    "TEXT",
    "LINE",
    "GROUP",
    "SECTION",
    "COMPONENT_SET",
    "CONNECTOR",
    "STICKY",
];

/// `a / b` for sizes that may be zero or not finite: the same arithmetic as the original.
fn ratio(a: f64, b: f64) -> f64 {
    a / b
}

fn translated(dx: f64, dy: f64) -> Mat3 {
    [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0]
}

/// `Matrix.multiply(...ms)`.
fn chain(ms: &[Mat3]) -> Mat3 {
    ms.iter()
        .skip(1)
        .fold(ms.first().copied().unwrap_or(IDENTITY), |a, b| {
            multiply(&a, b)
        })
}

fn matrix_of(m: &Mat3) -> Matrix {
    Matrix {
        m00: m[0],
        m01: m[1],
        m02: m[2],
        m10: m[3],
        m11: m[4],
        m12: m[5],
    }
}

/// `makeImageFillLocalMatrix(fill, node, imgW, imgH)` (images.ts:23) for a fill that is not a
/// crop, with `mode` its scale mode.
fn fill_local_matrix(
    fill: &Fill,
    mode: ImageScaleMode,
    node: &SceneNode,
    img_w: f64,
    img_h: f64,
) -> Mat3 {
    let (width, height) = (num(&node.width), num(&node.height));
    let radians =
        fill.image_rotation.value().copied().unwrap_or(0.0) * std::f64::consts::PI / 180.0;
    let (c, s) = (cos(radians).abs(), sin(radians).abs());
    let turned_w = img_w * c + img_h * s;
    let turned_h = img_w * s + img_h * c;
    let turned = chain(&[
        translated(turned_w / 2.0, turned_h / 2.0),
        rotated(radians, 0.0, 0.0),
        translated(-img_w / 2.0, -img_h / 2.0),
        scaled(ratio(img_w, img_w), ratio(img_h, img_h), 0.0, 0.0),
    ]);
    if mode == ImageScaleMode::Tile {
        let scale = fill
            .scale
            .value()
            .copied()
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        return multiply(&scaled(scale, scale, 0.0, 0.0), &turned);
    }
    let (a, b) = (width / turned_w, height / turned_h);
    let scale = if mode == ImageScaleMode::Fit {
        js_min(a, b)
    } else {
        js_max(a, b)
    };
    chain(&[
        translated(
            (width - turned_w * scale) / 2.0,
            (height - turned_h * scale) / 2.0,
        ),
        scaled(scale, scale, 0.0, 0.0),
        turned,
    ])
}

/// `coverImageTransform(width, height, imageWidth, imageHeight)` (images.ts:167).
fn cover_image_transform(width: f64, height: f64, image_w: f64, image_h: f64) -> Matrix {
    let scale = js_max(width / image_w, height / image_h);
    let m00 = width / scale / image_w;
    let m11 = height / scale / image_h;
    Matrix {
        m00,
        m01: 0.0,
        m02: (1.0 - m00) / 2.0,
        m10: 0.0,
        m11,
        m12: (1.0 - m11) / 2.0,
    }
}

/// `imageTransformFromLocalMatrix(local, width, height, imageWidth, imageHeight)`
/// (geometry/image-crop.ts:67).
fn image_transform_from_local_matrix(
    local: &Mat3,
    width: f64,
    height: f64,
    image_w: f64,
    image_h: f64,
) -> Option<Matrix> {
    let unit = chain(&[
        scaled(1.0 / width, 1.0 / height, 0.0, 0.0),
        *local,
        scaled(image_w, image_h, 0.0, 0.0),
    ]);
    invert(&unit).map(|m| matrix_of(&m))
}

/// `imageCropTransform(fill, node, image)` (image-edit.ts:94).
fn image_crop_transform(fill: &Fill, node: &SceneNode, image: (f64, f64)) -> Matrix {
    if fill.image_scale_mode.value() == Some(&ImageScaleMode::Crop)
        && let Some(t) = fill.image_transform.value()
    {
        return t.clone();
    }
    let local = fill_local_matrix(fill, ImageScaleMode::Fill, node, image.0, image.1);
    image_transform_from_local_matrix(
        &local,
        num(&node.width),
        num(&node.height),
        image.0,
        image.1,
    )
    .unwrap_or_else(|| cover_image_transform(num(&node.width), num(&node.height), image.0, image.1))
}

fn editable_image_fill(fill: Option<&Fill>) -> bool {
    fill.is_some_and(|f| {
        f.visible
            && f.type_.as_str() == "IMAGE"
            && f.image_hash.value().is_some_and(|h| !h.0.is_empty())
    })
}

/// `editableImageFillIndex(node, index)` (image-edit.ts:73).
fn editable_image_fill_index(node: &SceneNode, index: Option<f64>) -> Option<usize> {
    if EXCLUDED.contains(&kind(node)) {
        return None;
    }
    let fills = node.fills.value().map_or(&[][..], Vec::as_slice);
    match index {
        Some(i) => {
            let at = (i.fract() == 0.0 && i >= 0.0).then_some(i as usize)?;
            editable_image_fill(fills.get(at)).then_some(at)
        }
        None => fills.iter().rposition(|f| editable_image_fill(Some(f))),
    }
}

/// The image fill being edited, with what `editedImage` works out of it.
pub struct Edited {
    pub fills: Vec<Fill>,
    pub index: usize,
    pub transform: Matrix,
}

/// `editedImage(graph, edit)` (image-edit.ts:116).
pub fn edited_image(g: &Graph, node_id: &JsString, index: usize) -> Option<Edited> {
    let node = g.node(node_id)?;
    let fills = node.fills.value()?;
    let fill = fills.get(index)?;
    let hash = fill.image_hash.value().filter(|h| !h.0.is_empty());
    if fill.type_.as_str() != "IMAGE" || hash.is_none() {
        return None;
    }
    if num(&node.width) <= 0.0 || num(&node.height) <= 0.0 {
        return None;
    }
    let bytes = g.images.get(hash?)?;
    let (_, w, h) = sg_images::image_header(bytes)?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    Some(Edited {
        fills: fills.clone(),
        index,
        transform: image_crop_transform(fill, node, (w, h)),
    })
}

/// `fillsWith(edited, transform)`: the layer's fills with that one a crop.
pub fn fills_with(edited: &Edited) -> Vec<Fill> {
    let mut fills = edited.fills.clone();
    if let Some(fill) = fills.get_mut(edited.index) {
        fill.image_scale_mode = scene_graph::types::Field::Value(ImageScaleMode::Crop);
        fill.image_transform = scene_graph::types::Field::Value(edited.transform.clone());
    }
    fills
}

/// `imageEditCrops(graph, node)` (image-edit.ts:84).
pub fn image_edit_crops(g: &Graph, node: &SceneNode) -> bool {
    const CROPPABLE: [&str; 6] = [
        "RECTANGLE",
        "ROUNDED_RECTANGLE",
        "ELLIPSE",
        "STAR",
        "POLYGON",
        "FRAME",
    ];
    if !CROPPABLE.contains(&kind(node))
        || node.child_ids.value().is_some_and(|ids| !ids.is_empty())
        || node
            .layout_mode
            .value()
            .is_some_and(|m| m.as_str() != "NONE")
    {
        return false;
    }
    let laid_out = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|id| g.node(id))
        .is_some_and(|parent| {
            parent
                .layout_mode
                .value()
                .is_some_and(|m| m.as_str() != "NONE")
        });
    !laid_out
        || node
            .layout_positioning
            .value()
            .is_some_and(|p| p.as_str() == "ABSOLUTE")
}

impl Editor {
    /// `canEditImageOf(nodeId, index)`.
    pub fn can_edit_image(&self, g: &Graph, id: &JsString, index: Option<f64>) -> bool {
        self.profile().edits && has_editable_image(g, id, index)
    }

    /// The open image edit (`state.imageEdit`): its layer and fill index.
    pub fn image_edit_state(&self) -> Option<(JsString, usize)> {
        self.e5
            .image_edit
            .as_ref()
            .map(|edit| (edit.node.clone(), edit.index))
    }

    /// Sets the image edit directly (the interface's `state.imageEdit` seam).
    pub fn set_image_edit_state(&mut self, edit: Option<(JsString, usize)>) {
        self.e5.image_edit = edit.map(|(node, index)| ImageEdit { node, index });
    }

    /// Checks the open image edit after a committed node update: a layer that lost its
    /// editable image, or turned back to Fit or Tile, leaves image edit mode.
    pub fn sync_image_edit(&mut self, g: &Graph) {
        let Some((node_id, index)) = self.image_edit_state() else {
            return;
        };
        let mode = g
            .node(&node_id)
            .and_then(|n| n.fills.value())
            .and_then(|fills| fills.get(index))
            .and_then(|f| f.image_scale_mode.value().copied());
        if !self.can_edit_image(g, &node_id, Some(index as f64))
            || matches!(mode, Some(ImageScaleMode::Fit | ImageScaleMode::Tile))
        {
            self.end_image_edit();
        }
    }

    /// `endImageEdit()`.
    pub fn end_image_edit(&mut self) {
        if self.e5.image_edit.take().is_some() {
            self.request_repaint();
        }
    }

    /// `startImageEdit(nodeId, fillIndex)`.
    pub fn start_image_edit(
        &mut self,
        g: &mut Graph,
        node: Option<&JsString>,
        fill_index: Option<f64>,
    ) -> R<bool> {
        let id = match node {
            Some(id) => Some(id.clone()),
            None => match self.state.selected_ids.as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            },
        };
        let Some(node) = id.as_ref().and_then(|id| g.node(id)).cloned() else {
            return Ok(false);
        };
        let node_id = crate::node_id(&node);
        if !self.can_edit_image(g, &node_id, fill_index) {
            return Ok(false);
        }
        let Some(index) = editable_image_fill_index(&node, fill_index) else {
            return Ok(false);
        };
        // An image whose bytes are not here yet has no size to frame by.
        let Some(edited) = edited_image(g, &node_id, index) else {
            return Ok(false);
        };
        if self.view.active_tool != "SELECT" {
            self.set_active_tool("SELECT");
        }
        if self.state.selected_ids.as_slice() != std::slice::from_ref(&node_id) {
            self.set_selected_ids(vec![node_id.clone()]);
        }
        self.e5.gradient_edit = None;
        let mode = edited
            .fills
            .get(index)
            .and_then(|f| f.image_scale_mode.value().copied())
            .unwrap_or(ImageScaleMode::Fill);
        if matches!(mode, ImageScaleMode::Fit | ImageScaleMode::Tile) {
            let patch = NodePatch(vec![NodeField::Fills(Slot::Value(fills_with(&edited)))]);
            self.update_node_with_undo(g, &node_id, &patch, JsString::from("Crop image"))?;
        }
        self.e5.image_edit = Some(ImageEdit {
            node: node_id,
            index,
        });
        self.request_repaint();
        Ok(true)
    }

    /// The `selection:changed` subscription.
    pub(crate) fn image_edit_selection_changed(&mut self) {
        if let Some(edit) = &self.e5.image_edit
            && self.state.selected_ids.as_slice() != std::slice::from_ref(&edit.node)
        {
            self.end_image_edit();
        }
    }

    /// The `tool:changed` subscription.
    pub(crate) fn image_edit_tool_changed(&mut self, tool: &str) {
        if tool != "SELECT" {
            self.end_image_edit();
        }
    }

    /// The `node:updated` and `node:deleted` subscriptions, as of the end of the operation that
    /// made the events.
    pub(crate) fn observe_image_edit(&mut self, g: &Graph, events: &[RecordedEvent]) {
        use scene_graph::scene::NodeEvent;
        for recorded in events {
            let Some(edit) = self.e5.image_edit.clone() else {
                return;
            };
            match &recorded.event {
                NodeEvent::Updated(id, _) if *id == edit.node => {
                    let mode = g
                        .node(id)
                        .and_then(|n| n.fills.value())
                        .and_then(|f| f.get(edit.index))
                        .and_then(|f| f.image_scale_mode.value().copied());
                    if !self.can_edit_image(g, id, Some(edit.index as f64))
                        || matches!(mode, Some(ImageScaleMode::Fit | ImageScaleMode::Tile))
                    {
                        self.end_image_edit();
                    }
                }
                NodeEvent::Deleted(id, _) if *id == edit.node => self.end_image_edit(),
                _ => {}
            }
        }
    }
}

/// `hasEditableImage(graph, node, index)` (image-edit.ts:215).
fn has_editable_image(g: &Graph, id: &JsString, index: Option<f64>) -> bool {
    let Some(node) = g.node(id) else {
        return false;
    };
    if node.locked.value().copied().unwrap_or(false) || assert_node_editable(g, id).is_err() {
        return false;
    }
    editable_image_fill_index(node, index).is_some()
}
