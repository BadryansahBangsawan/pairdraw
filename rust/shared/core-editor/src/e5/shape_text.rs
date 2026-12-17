//! Shapes with text: `scene-graph/shape-with-text/{kinds,fit}.ts`, `generated/shape-with-text.ts`,
//! `core/layout/shape-with-text.ts` (the fit layout runs first) and `editor/shapes/with-text.ts`
//! (the commands on shapes already placed).

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, get};
pub use scene_graph::scene::shape_with_text::SHAPE_WITH_TEXT_TYPES;
pub(crate) use scene_graph::scene::shape_with_text::kind_fields;
use scene_graph::scene::shape_with_text::{
    Fields, fit_height, frame_fields, label_box, shape_kind,
};
use scene_graph::types::{JsString, NodePatch, SceneNode};
use sg_script::encode::enc_num;

use crate::{Editor, R, kind, node_id};

fn num_of(node: &SceneNode, name: &str) -> f64 {
    let field = if name == "width" {
        &node.width
    } else {
        &node.height
    };
    crate::layout::num(field)
}

/// `shapeWithTextLabel(graph, shape)`: the shape's one text sublayer.
pub(crate) fn label_of(g: &Graph, shape: &SceneNode) -> Option<JsString> {
    if kind(shape) != "SHAPE_WITH_TEXT" {
        return None;
    }
    let children = g.get_children(&node_id(shape));
    let [only] = children.as_slice() else {
        return None;
    };
    (g.node(only).map(kind) == Some("TEXT")).then(|| only.clone())
}

/// The label's text as `label.text` (truthy when it holds anything).
fn has_text(label: &SceneNode) -> bool {
    label.text.value().is_some_and(|t| !t.0.is_empty())
}

/// `givenHeight(shape)` (layout/shape-with-text.ts:16).
fn given_height(shape: &SceneNode) -> f64 {
    let user = shape.shape_user_height.value().copied().unwrap_or(0.0);
    if user > 0.0 {
        user
    } else {
        num_of(shape, "height")
    }
}

/// The text's size when wrapped at `width`, as `measureTextForLayout` measures it.
fn wrapped_height(label: &SceneNode, width: f64, fonts: Option<&crate::e10::Fonts>) -> f64 {
    crate::e6::measure_text_for_layout(label, Some(width), fonts).1
}

/// `shapeWithTextFit(graph, shape)` (layout/shape-with-text.ts:24): the height and padding the
/// shape takes for its label.
fn fit_fields(g: &Graph, shape: &SceneNode, fonts: Option<&crate::e10::Fonts>) -> R<Fields> {
    let label = label_of(g, shape).and_then(|id| g.node(&id));
    let truncates = shape.shape_truncates.value().copied().unwrap_or(false);
    let kind = shape_kind(shape);
    let width = num_of(shape, "width");
    let mut height = if truncates {
        num_of(shape, "height")
    } else {
        given_height(shape)
    };
    if let Some(label) = label
        && has_text(label)
        && !truncates
    {
        height = fit_height(kind, width, height, |max| wrapped_height(label, max, fonts))?;
    }
    let mut f = Fields::default();
    f.num("height", height);
    f.extend(&frame_fields(kind, width, height)?);
    Ok(f)
}

/// `labelFit(shape, label)` (layout/shape-with-text.ts:84).
fn label_fit(shape: &SceneNode, label: &SceneNode, fonts: Option<&crate::e10::Fonts>) -> R<Fields> {
    let mut whole = Fields::default();
    whole
        .str("textAutoResize", "HEIGHT")
        .str("layoutAlignSelf", "STRETCH")
        .str("textTruncation", "DISABLED");
    let truncates = shape.shape_truncates.value().copied().unwrap_or(false);
    if !truncates || !has_text(label) {
        return Ok(whole);
    }
    let b = label_box(
        shape_kind(shape),
        num_of(shape, "width"),
        num_of(shape, "height"),
    )?;
    if wrapped_height(label, b.width, fonts) <= b.height {
        return Ok(whole);
    }
    let mut cut = Fields::default();
    cut.str("textAutoResize", "NONE")
        .num("height", b.height)
        .str("textTruncation", "ENDING");
    Ok(cut)
}

/// `updateChanged(graph, node, fields)`: writes only the fields that differ.
fn update_changed(g: &mut Graph, id: &JsString, fields: &Fields) -> R<()> {
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    let wanted = fields.patch()?;
    let mut changes = NodePatch::default();
    for field in wanted.0 {
        if get(node, field.name()).as_ref() != Some(&field) {
            changes.put(field);
        }
    }
    if changes.0.is_empty() {
        return Ok(());
    }
    g.update_node(id, changes)?;
    Ok(())
}

/// `fitShapeWithTextFrame(graph, shape)` (layout/shape-with-text.ts:96): fits a shape with text
/// and its label before its auto layout places the label.
pub fn fit_frame(g: &mut Graph, id: &JsString) -> R<()> {
    fit_frame_with(g, id, None)
}

/// `fitShapeWithTextFrame` measuring its label with the editor's loaded faces.
pub fn fit_frame_with(g: &mut Graph, id: &JsString, fonts: Option<&crate::e10::Fonts>) -> R<()> {
    let Some(shape) = g.node(id).cloned() else {
        return Ok(());
    };
    if kind(&shape) != "SHAPE_WITH_TEXT" {
        return Ok(());
    }
    let fit = fit_fields(g, &shape, fonts)?;
    update_changed(g, id, &fit)?;
    let Some(fitted) = g.node(id).cloned() else {
        return Ok(());
    };
    if let Some(label_id) = label_of(g, &fitted)
        && let Some(label) = g.node(&label_id).cloned()
    {
        let fit = label_fit(&fitted, &label, fonts)?;
        update_changed(g, &label_id, &fit)?;
    }
    Ok(())
}

/// `FIGJAM white`, the fill a new shape with text starts with; and its 4 px outline.
pub(crate) fn new_shape_fields() -> String {
    let grey = enc_num(117.0 / 255.0);
    format!(
        r#"{{"fills":[{{"type":"SOLID","color":{{"r":1,"g":1,"b":1,"a":1}},"opacity":1,"visible":true}}],"strokes":[{{"type":"SOLID","color":{{"r":{grey},"g":{grey},"b":{grey},"a":1}},"opacity":1,"visible":true,"weight":4,"align":"CENTER"}}],"width":176,"height":176,"shapeWithTextType":"SQUARE"}}"#
    )
}

impl Editor {
    /// `createShapeWithText(graph, parentId, props, label)` (generated/shape-with-text.ts:140);
    /// `props` is the node fields of the call, in order.
    pub(crate) fn create_shape_with_text(
        g: &mut Graph,
        parent: &JsString,
        props: &NodePatch,
    ) -> R<JsString> {
        g.create_shape_with_text(parent, props, &NodePatch::default())
    }
}
