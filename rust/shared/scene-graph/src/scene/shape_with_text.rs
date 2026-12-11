//! Shapes with text: the kinds and label fit of `scene-graph/src/shape-with-text/{kinds,fit}.ts`
//! and `generated/shape-with-text.ts`, with `createShapeWithText` (moved here from core-editor's
//! slice E5 so the Figma API and E5 share one creator).

use std::f64::consts::SQRT_2;

use super::coordinate::{js_max, js_min};
use super::fields::PatchExt;
use super::{Graph, GraphResult};
use crate::types::{JsString, NodeField, NodePatch, SceneNode, Slot, decode_node_patch};

/// A number as marker JSON (`sg_script::encode::enc_num`): NaN, the infinities and `-0` as
/// `{"$num": ...}`, the rest as JavaScript writes them.
fn enc_num(n: f64) -> String {
    if n.is_nan() {
        r#"{"$num":"NaN"}"#.into()
    } else if n == f64::INFINITY {
        r#"{"$num":"Infinity"}"#.into()
    } else if n == f64::NEG_INFINITY {
        r#"{"$num":"-Infinity"}"#.into()
    } else if n == 0.0 && n.is_sign_negative() {
        r#"{"$num":"-0"}"#.into()
    } else {
        js_json::number_to_string(n)
    }
}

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
pub const SHAPE_WITH_TEXT_CORNER_RADIUS: f64 = 6.0;
/// `ROUNDED_RECTANGLE_RADIUS`.
const ROUNDED_RECTANGLE_RADIUS: f64 = 0.4;
/// `LARGEST` (fit.ts:105).
const LARGEST: f64 = 100_000.0;

/// An object literal's fields in insertion order: setting a key again keeps its first place.
#[derive(Clone, Debug, Default)]
pub struct Fields(Vec<(String, String)>);

impl Fields {
    pub fn raw(&mut self, key: &str, json: String) -> &mut Self {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = json,
            None => self.0.push((key.to_owned(), json)),
        }
        self
    }

    pub fn num(&mut self, key: &str, value: f64) -> &mut Self {
        self.raw(key, enc_num(value))
    }

    pub fn str(&mut self, key: &str, value: &str) -> &mut Self {
        self.raw(key, format!("\"{value}\""))
    }

    pub fn extend(&mut self, other: &Fields) -> &mut Self {
        for (k, v) in &other.0 {
            self.raw(k, v.clone());
        }
        self
    }

    pub fn patch(&self) -> GraphResult<NodePatch> {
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
pub struct LabelBox {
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
pub fn label_box(kind: &str, width: f64, height: f64) -> GraphResult<LabelBox> {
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
pub fn grows(kind: &str) -> bool {
    kind != "SUMMING_JUNCTION" && kind != "OR"
}

/// `fitShapeWithTextHeight(type, width, height, measure)` (fit.ts:111); `measure` gives the
/// height a label takes wrapped at a width.
pub fn fit_height(
    kind: &str,
    width: f64,
    height: f64,
    mut measure: impl FnMut(f64) -> f64,
) -> GraphResult<f64> {
    let mut fits = |h: f64| -> GraphResult<bool> {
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
pub fn frame_fields(kind: &str, width: f64, height: f64) -> GraphResult<Fields> {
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
pub fn kind_fields(shape: &SceneNode, new_kind: &str) -> GraphResult<Fields> {
    let width = num_of(shape, "width");
    let height = num_of(shape, "height");
    let leaves_rounded = shape_kind(shape) == "ROUNDED_RECTANGLE" && new_kind != shape_kind(shape);
    let mut f = Fields::default();
    f.str("shapeWithTextType", new_kind);
    if leaves_rounded {
        f.num("cornerRadius", SHAPE_WITH_TEXT_CORNER_RADIUS);
    }
    f.extend(&frame_fields(new_kind, width, height)?);
    Ok(f)
}

pub fn shape_kind(shape: &SceneNode) -> &'static str {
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
    field.value().copied().unwrap_or(f64::NAN)
}

/// `shapeWithTextLabelFields()` (generated/shape-with-text.ts:70).
pub fn label_fields() -> GraphResult<NodePatch> {
    let head = decode_node_patch(r#"{"name":"Text","fontFamily":"Inter","fontWeight":500}"#)?;
    let size = super::figjam::fig_jam_text_size_fields("small", "simple")?;
    let tail = decode_node_patch(
        r#"{"textAlignHorizontal":"CENTER","textAlignVertical":"TOP","fills":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"opacity":0.8,"visible":true}],"textAutoResize":"HEIGHT","layoutAlignSelf":"STRETCH"}"#,
    )?;
    Ok(spread(&spread(&head, &size), &tail))
}

impl Graph {
    /// `createShapeWithText(graph, parentId, props, label)` (generated/shape-with-text.ts:140): a
    /// new shape with text and its empty label; `props` and `label` are the call's fields, in
    /// order. The caller lays it out to grow it to its text.
    pub fn create_shape_with_text(
        &mut self,
        parent: &JsString,
        props: &NodePatch,
        label: &NodePatch,
    ) -> GraphResult<JsString> {
        let shape_kind = match props.field("shapeWithTextType") {
            Some(NodeField::Shapewithtexttype(Slot::Value(k))) => k.as_str().to_owned(),
            _ => "SQUARE".to_owned(),
        };
        let size = |name: &str, fallback: f64| match props.field(name) {
            Some(NodeField::Width(Slot::Value(v)) | NodeField::Height(Slot::Value(v))) => *v,
            _ => fallback,
        };
        let width = size("width", SHAPE_WITH_TEXT_SIZE);
        let height = size("height", SHAPE_WITH_TEXT_SIZE);
        let mut base = Fields::default();
        base.str("name", "Shape with text")
            .num("cornerRadius", SHAPE_WITH_TEXT_CORNER_RADIUS);
        let mut fields = base.patch()?.spread(props);
        let mut tail = Fields::default();
        tail.str("shapeWithTextType", &shape_kind)
            .num("width", width)
            .num("height", height);
        let user_height = match props.field("shapeUserHeight") {
            Some(NodeField::Shapeuserheight(Slot::Value(v))) => *v,
            _ => height,
        };
        tail.num("shapeUserHeight", user_height);
        tail.extend(&frame_fields(&shape_kind, width, height)?);
        fields = fields.spread(&tail.patch()?);
        let shape = self.create_node("SHAPE_WITH_TEXT", parent, &fields)?;
        // `buildShapeWithTextLabel(graph, shape, label)`: the label's line height is 150% of 16 px.
        let b = label_box(&shape_kind, width, height)?;
        let mut geometry = Fields::default();
        geometry
            .num("x", b.x)
            .num("y", b.y)
            .num("width", b.width)
            .num("height", (150.0 / 100.0) * 16.0)
            .str("text", "");
        let fields = label_fields()?.spread(&geometry.patch()?).spread(label);
        self.create_node("TEXT", &shape, &fields)?;
        Ok(shape)
    }
}
