//! Shapes with text: `scene-graph/shape-with-text/{kinds,fit}.ts`, `generated/shape-with-text.ts`,
//! `core/layout/shape-with-text.ts` (the fit layout runs first) and `editor/shapes/with-text.ts`
//! (the commands on shapes already placed).

use std::f64::consts::SQRT_2;

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, get};
use scene_graph::types::{JsString, NodePatch, SceneNode, decode_node_patch};
use sg_script::encode::enc_num;

use super::align::{js_max, js_min};
use crate::{Editor, R, kind, node_id};

/// `SHAPE_WITH_TEXT_TYPES` (kinds.ts:6).
pub const SHAPE_WITH_TEXT_TYPES: [&str; 30] = [
    "SQUARE",
    "ELLIPSE",
    "DIAMOND",
    "TRIANGLE_UP",
    "TRIANGLE_DOWN",
    "ROUNDED_RECTANGLE",
    "PARALLELOGRAM_RIGHT",
    "PARALLELOGRAM_LEFT",
    "ENG_DATABASE",
    "ENG_QUEUE",
    "ENG_FILE",
    "ENG_FOLDER",
    "TRAPEZOID",
    "PREDEFINED_PROCESS",
    "SHIELD",
    "DOCUMENT_SINGLE",
    "DOCUMENT_MULTIPLE",
    "MANUAL_INPUT",
    "HEXAGON",
    "CHEVRON",
    "PENTAGON",
    "OCTAGON",
    "STAR",
    "PLUS",
    "ARROW_LEFT",
    "ARROW_RIGHT",
    "SUMMING_JUNCTION",
    "OR",
    "SPEECH_BUBBLE",
    "INTERNAL_STORAGE",
];

/// `SHAPE_WITH_TEXT_SIZE` (generated/shape-with-text.ts:10).
pub const SHAPE_WITH_TEXT_SIZE: f64 = 176.0;
/// `SHAPE_WITH_TEXT_CORNER_RADIUS`.
const CORNER_RADIUS: f64 = 6.0;
/// `ROUNDED_RECTANGLE_RADIUS`.
const ROUNDED_RECTANGLE_RADIUS: f64 = 0.4;
/// `LARGEST` (fit.ts:105).
const LARGEST: f64 = 100_000.0;

/// An object literal's fields in insertion order: setting a key again keeps its first place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fields(Vec<(String, String)>);

impl Fields {
    pub(crate) fn raw(&mut self, key: &str, json: String) -> &mut Self {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = json,
            None => self.0.push((key.to_owned(), json)),
        }
        self
    }

    pub(crate) fn num(&mut self, key: &str, value: f64) -> &mut Self {
        self.raw(key, enc_num(value))
    }

    pub(crate) fn str(&mut self, key: &str, value: &str) -> &mut Self {
        self.raw(key, format!("\"{value}\""))
    }

    pub(crate) fn extend(&mut self, other: &Fields) -> &mut Self {
        for (k, v) in &other.0 {
            self.raw(k, v.clone());
        }
        self
    }

    pub(crate) fn patch(&self) -> R<NodePatch> {
        let body: Vec<String> = self.0.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        decode_node_patch(&format!("{{{}}}", body.join(",")))
    }
}

/// `{...a, ...b}` of two patches.
fn spread(a: &NodePatch, b: &NodePatch) -> NodePatch {
    a.spread(b)
}

/// Where a label sits in its shape (`LabelBox`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

type Insets = (f64, f64, f64, f64);

/// `Math.round`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `databaseCap(w, h)` (fit.ts:4).
fn database_cap(w: f64, h: f64) -> f64 {
    js_min(js_min(24.0, h * 0.25), w * 0.25)
}

/// `labelPadding(width, height)`.
fn label_padding(width: f64, height: f64) -> f64 {
    if js_min(width, height) < 100.0 {
        8.0
    } else {
        16.0
    }
}

fn wide(width: f64) -> bool {
    width >= 300.0
}

fn triangle_insets(width: f64, height: f64) -> (f64, f64) {
    let lean = (4.0 * height) / width;
    (height / 2.0 + lean, 8.0 + lean)
}

fn ellipse_insets(width: f64, height: f64) -> Insets {
    let label = js_round(width / SQRT_2);
    let x = (width - label) / 2.0;
    let ratio = label / width;
    let y = (height - height * (1.0 - ratio * ratio).sqrt()) / 2.0;
    (x, y, x, y)
}

/// `LABEL_INSETS[type](w, h, p)`; `None` for a kind that is not one.
fn label_insets(kind: &str, w: f64, h: f64, p: f64) -> Option<Insets> {
    Some(match kind {
        "SQUARE" => (p, p, p, p),
        "ROUNDED_RECTANGLE" => {
            let inset = if wide(w) { p * 2.0 } else { p };
            (inset, inset, inset, inset)
        }
        "ELLIPSE" | "SUMMING_JUNCTION" | "OR" => ellipse_insets(w, h),
        "DIAMOND" => (w / 4.0 + 4.0, h / 4.0 + 4.0, w / 4.0 + 4.0, h / 4.0 + 4.0),
        "TRIANGLE_UP" => {
            let (apex, base) = triangle_insets(w, h);
            (w / 4.0, apex, w / 4.0, base)
        }
        "TRIANGLE_DOWN" => {
            let (apex, base) = triangle_insets(w, h);
            (w / 4.0, base, w / 4.0, apex)
        }
        "PARALLELOGRAM_RIGHT" | "PARALLELOGRAM_LEFT" => {
            ((13.0 * w) / 62.0 + 6.0, p, (13.0 * w) / 62.0 + 6.0, p)
        }
        "ENG_DATABASE" => (p, database_cap(w, h) * 2.0 + p, p, database_cap(w, h)),
        "ENG_QUEUE" => (24.0, p, 64.0, p),
        "ENG_FILE" => (p, 64.0, p, 64.0),
        "ENG_FOLDER" => (p, 60.0, p, p),
        "TRAPEZOID" => ((16.0 * w) / 121.0, p, (16.0 * w) / 121.0, p),
        "HEXAGON" => ((8.0 * w) / 121.0, p, (8.0 * w) / 121.0, p),
        "PREDEFINED_PROCESS" => {
            if wide(w) {
                (48.0, 24.0, 48.0, 24.0)
            } else {
                (32.0, 16.0, 32.0, 16.0)
            }
        }
        "INTERNAL_STORAGE" => {
            if wide(w) {
                (40.0, 40.0, 24.0, 24.0)
            } else {
                (24.0, 24.0, 16.0, 16.0)
            }
        }
        "SHIELD" => (p, h * 0.075, p, h * 0.1977),
        "DOCUMENT_SINGLE" => (p, p, p, 28.0),
        "DOCUMENT_MULTIPLE" => (32.0, p, p, 28.0),
        "MANUAL_INPUT" => (p, 24.0, p, p),
        "CHEVRON" => (43.0, p, 43.0, p),
        "PENTAGON" => (w * 0.115, h * 0.27403, w * 0.115, h * 0.08454),
        "OCTAGON" => (w * 0.11466, h * 0.1193, w * 0.11466, h * 0.1193),
        "STAR" => (w * 0.19531, h * 0.3028, w * 0.19531, h * 0.109),
        "PLUS" => (p, (h * 5.0) / 18.0, p, (h * 5.0) / 18.0),
        "ARROW_LEFT" => (54.0, h * 0.25465, p, h * 0.25465),
        "ARROW_RIGHT" => (p, h * 0.25465, 54.0, h * 0.25465),
        "SPEECH_BUBBLE" => (p, p, p, p + js_min(32.0, js_min(w, h) / 8.0)),
        _ => return None,
    })
}

/// `insetWithin(before, after, size)`.
fn inset_within(before: f64, after: f64, size: f64) -> f64 {
    if before + after <= size {
        before
    } else {
        (size * before) / (before + after)
    }
}

/// `shapeWithTextLabelBox(type, width, height)` (fit.ts:83).
pub(crate) fn label_box(kind: &str, width: f64, height: f64) -> R<LabelBox> {
    let Some((left, top, right, bottom)) =
        label_insets(kind, width, height, label_padding(width, height))
    else {
        return Err("TypeError: LABEL_INSETS[type] is not a function".to_owned());
    };
    let x = inset_within(left, right, width);
    let y = inset_within(top, bottom, height);
    Ok(LabelBox {
        x,
        y,
        width: js_max(0.0, width - x - right),
        height: js_max(0.0, height - y - bottom),
    })
}

/// `shapeWithTextGrows(type)`.
fn grows(kind: &str) -> bool {
    kind != "SUMMING_JUNCTION" && kind != "OR"
}

/// `fitShapeWithTextHeight(type, width, height, measure)` (fit.ts:111); `measure` gives the
/// height a label takes wrapped at a width.
pub(crate) fn fit_height(
    kind: &str,
    width: f64,
    height: f64,
    mut measure: impl FnMut(f64) -> f64,
) -> R<f64> {
    let mut fits = |h: f64| -> R<bool> {
        let b = label_box(kind, width, h)?;
        Ok(measure(b.width) <= b.height)
    };
    if width <= 0.0 || height <= 0.0 || !grows(kind) || fits(height)? {
        return Ok(height);
    }
    let mut low = height;
    let mut high = js_max(height * 2.0, height + 16.0);
    while !fits(high)? {
        low = high;
        high *= 2.0;
        if high > LARGEST {
            return Ok(LARGEST);
        }
    }
    low = low.floor();
    while high - low > 1.0 {
        let middle = ((low + high) / 2.0).floor();
        if fits(middle)? {
            high = middle;
        } else {
            low = middle;
        }
    }
    Ok(high.ceil())
}

/// `shapeWithTextFrameFields(kind, width, height)` (generated/shape-with-text.ts:35).
pub(crate) fn frame_fields(kind: &str, width: f64, height: f64) -> R<Fields> {
    let b = label_box(kind, width, height)?;
    let mut f = Fields::default();
    f.str("layoutMode", "VERTICAL")
        .str("primaryAxisAlign", "CENTER")
        .str("counterAxisAlign", "CENTER")
        .str("primaryAxisSizing", "FIXED")
        .str("counterAxisSizing", "FIXED")
        .num("itemSpacing", 0.0)
        .num("paddingTop", b.y)
        .num("paddingRight", js_max(0.0, width - b.x - b.width))
        .num("paddingBottom", js_max(0.0, height - b.y - b.height))
        .num("paddingLeft", b.x)
        .raw("clipsContent", "false".to_owned());
    if kind == "ROUNDED_RECTANGLE" {
        f.num(
            "cornerRadius",
            ROUNDED_RECTANGLE_RADIUS * js_min(width, height),
        );
    }
    Ok(f)
}

/// `shapeWithTextKindFields(shape, kind)` (generated/shape-with-text.ts:57).
pub(crate) fn kind_fields(shape: &SceneNode, new_kind: &str) -> R<Fields> {
    let width = num_of(shape, "width");
    let height = num_of(shape, "height");
    let leaves_rounded = shape_kind(shape) == "ROUNDED_RECTANGLE" && new_kind != shape_kind(shape);
    let mut f = Fields::default();
    f.str("shapeWithTextType", new_kind);
    if leaves_rounded {
        f.num("cornerRadius", CORNER_RADIUS);
    }
    f.extend(&frame_fields(new_kind, width, height)?);
    Ok(f)
}

fn shape_kind(shape: &SceneNode) -> &'static str {
    shape
        .shape_with_text_type
        .value()
        .map_or("", |k| k.as_str())
}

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

/// The text's size when wrapped at `width`: the estimate, as the headless editor measures.
fn wrapped_height(label: &SceneNode, width: f64) -> f64 {
    crate::e6::estimate_text_size(label, Some(width)).1
}

/// `shapeWithTextFit(graph, shape)` (layout/shape-with-text.ts:24): the height and padding the
/// shape takes for its label.
fn fit_fields(g: &Graph, shape: &SceneNode) -> R<Fields> {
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
        height = fit_height(kind, width, height, |max| wrapped_height(label, max))?;
    }
    let mut f = Fields::default();
    f.num("height", height);
    f.extend(&frame_fields(kind, width, height)?);
    Ok(f)
}

/// `labelFit(shape, label)` (layout/shape-with-text.ts:84).
fn label_fit(shape: &SceneNode, label: &SceneNode) -> R<Fields> {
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
    if wrapped_height(label, b.width) <= b.height {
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
    let Some(shape) = g.node(id).cloned() else {
        return Ok(());
    };
    if kind(&shape) != "SHAPE_WITH_TEXT" {
        return Ok(());
    }
    let fit = fit_fields(g, &shape)?;
    update_changed(g, id, &fit)?;
    let Some(fitted) = g.node(id).cloned() else {
        return Ok(());
    };
    if let Some(label_id) = label_of(g, &fitted)
        && let Some(label) = g.node(&label_id).cloned()
    {
        let fit = label_fit(&fitted, &label)?;
        update_changed(g, &label_id, &fit)?;
    }
    Ok(())
}

/// `shapeWithTextLabelFields()` (generated/shape-with-text.ts:70).
fn label_fields() -> R<NodePatch> {
    let head = decode_node_patch(r#"{"name":"Text","fontFamily":"Inter","fontWeight":500}"#)?;
    let size = scene_graph::scene::figjam::fig_jam_text_size_fields("small", "simple")?;
    let tail = decode_node_patch(
        r#"{"textAlignHorizontal":"CENTER","textAlignVertical":"TOP","fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":0.8,"visible":true}],"textAutoResize":"HEIGHT","layoutAlignSelf":"STRETCH"}"#,
    )?;
    Ok(spread(&spread(&head, &size), &tail))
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
        let kind_of = |p: &NodePatch| match p.field("shapeWithTextType") {
            Some(scene_graph::types::NodeField::Shapewithtexttype(
                scene_graph::types::Slot::Value(k),
            )) => k.as_str().to_owned(),
            _ => "SQUARE".to_owned(),
        };
        let shape_kind = kind_of(props);
        let size = |name: &str, fallback: f64| match props.field(name) {
            Some(scene_graph::types::NodeField::Width(scene_graph::types::Slot::Value(v)))
            | Some(scene_graph::types::NodeField::Height(scene_graph::types::Slot::Value(v))) => *v,
            _ => fallback,
        };
        let width = size("width", SHAPE_WITH_TEXT_SIZE);
        let height = size("height", SHAPE_WITH_TEXT_SIZE);
        let mut base = Fields::default();
        base.str("name", "Shape with text")
            .num("cornerRadius", CORNER_RADIUS);
        let mut fields = base.patch()?;
        fields = spread(&fields, props);
        let mut tail = Fields::default();
        tail.str("shapeWithTextType", &shape_kind)
            .num("width", width)
            .num("height", height);
        let user_height = match props.field("shapeUserHeight") {
            Some(scene_graph::types::NodeField::Shapeuserheight(
                scene_graph::types::Slot::Value(v),
            )) => *v,
            _ => height,
        };
        tail.num("shapeUserHeight", user_height);
        tail.extend(&frame_fields(&shape_kind, width, height)?);
        fields = spread(&fields, &tail.patch()?);
        let shape = g.create_node("SHAPE_WITH_TEXT", parent, &fields)?;
        // `buildShapeWithTextLabel(graph, shape)`
        let b = label_box(&shape_kind, width, height)?;
        let label_defaults = label_fields()?;
        let mut geometry = Fields::default();
        geometry
            .num("x", b.x)
            .num("y", b.y)
            .num("width", b.width)
            .num("height", (150.0 / 100.0) * 16.0)
            .str("text", "");
        let label = spread(&label_defaults, &geometry.patch()?);
        g.create_node("TEXT", &shape, &label)?;
        Ok(shape)
    }
}
