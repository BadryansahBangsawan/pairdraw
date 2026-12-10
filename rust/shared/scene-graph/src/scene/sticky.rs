//! Sticky layer helpers (`packages/scene-graph/src/generated/sticky.ts`) for the `.pen` reader's
//! note, prompt and context layers. Filled by the pen-graph lane.

use js_value::{JsObject, JsValue};

use super::{Graph, GraphResult};
use crate::types::{JsString, decode_node_patch};

pub const STICKY_SIZE: f64 = 240.0;
pub const STICKY_WIDE_WIDTH: f64 = 416.0;
const STICKY_PADDING: f64 = 20.0;
const STICKY_GAP: f64 = 16.0;
const STICKY_FONT_FAMILY: &str = "Inter";
const STICKY_FONT_WEIGHT: f64 = 500.0;
const STICKY_BODY_FONT_SIZE: f64 = 16.0;
pub const STICKY_AUTHOR_FONT_SIZE: f64 = 12.0;

/// A color as `{r, g, b, a}`.
pub type Rgba = [f64; 4];

/// `STICKY_COLORS[name]`, FigJam's palette.
pub fn sticky_color(name: &str) -> Option<Rgba> {
    let c = |v: f64| v / 255.0;
    Some(match name {
        "white" => [1.0, 1.0, 1.0, 1.0],
        "gray" => [c(230.0), c(230.0), c(230.0), 1.0],
        "red" => [1.0, c(175.0), c(163.0), 1.0],
        "orange" => [1.0, c(211.0), c(168.0), 1.0],
        "yellow" => [1.0, c(226.0), c(153.0), 1.0],
        "green" => [c(179.0), c(239.0), c(189.0), 1.0],
        "teal" => [c(179.0), c(244.0), c(239.0), 1.0],
        "blue" => [c(168.0), c(218.0), 1.0, 1.0],
        "violet" => [c(211.0), c(189.0), 1.0, 1.0],
        "pink" => [1.0, c(168.0), c(219.0), 1.0],
        _ => return None,
    })
}

/// `DEFAULT_STICKY_COLOR`.
pub fn default_sticky_color() -> Rgba {
    [168.0 / 255.0, 218.0 / 255.0, 1.0, 1.0]
}

/// What `createSticky` takes as `content` (no text or author: the reader gives neither).
#[derive(Clone, Copy, Debug, Default)]
pub struct StickyContent {
    pub author_visible: Option<bool>,
    pub color: Option<Rgba>,
    pub wide: bool,
    pub scale: Option<f64>,
}

fn n(x: f64) -> JsValue {
    JsValue::Number(x)
}

fn s(t: &str) -> JsValue {
    JsValue::string(t)
}

fn obj(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut o = JsObject::new();
    for (k, v) in entries {
        o.insert(k, v);
    }
    JsValue::Object(o)
}

fn color(c: Rgba) -> JsValue {
    obj(vec![
        ("r", n(c[0])),
        ("g", n(c[1])),
        ("b", n(c[2])),
        ("a", n(c[3])),
    ])
}

fn solid(c: Rgba, opacity: f64) -> JsValue {
    obj(vec![
        ("type", s("SOLID")),
        ("color", color(c)),
        ("opacity", n(opacity)),
        ("visible", JsValue::Bool(true)),
    ])
}

fn drop_shadow(y: f64, radius: f64, alpha: f64) -> JsValue {
    obj(vec![
        ("type", s("DROP_SHADOW")),
        ("color", color([0.0, 0.0, 0.0, alpha])),
        ("offset", obj(vec![("x", n(0.0)), ("y", n(y))])),
        ("radius", n(radius)),
        ("spread", n(0.0)),
        ("visible", JsValue::Bool(true)),
        ("blendMode", s("NORMAL")),
        ("showShadowBehindNode", JsValue::Bool(true)),
    ])
}

fn length(value: f64, unit: &str) -> JsValue {
    obj(vec![("value", n(value)), ("unit", s(unit))])
}

/// `{...a, ...b}` of two objects.
fn spread(target: &mut JsValue, source: &JsValue) {
    if let (JsValue::Object(t), JsValue::Object(src)) = (target, source) {
        for (k, v) in src.iter() {
            t.insert(k, v.clone());
        }
    }
}

/// `stickyScale(author)`.
pub fn sticky_scale(author_font_size: Option<f64>) -> f64 {
    author_font_size.map_or(1.0, |size| size / STICKY_AUTHOR_FONT_SIZE)
}

/// `stickyWidth(scale, wide)`.
pub fn sticky_width(scale: f64, wide: bool) -> f64 {
    (if wide { STICKY_WIDE_WIDTH } else { STICKY_SIZE }) * scale
}

/// `stickyTextFields(role, scale)` with the line height in pixels for the sublayer's height.
fn text_fields(body: bool, scale: f64) -> (JsValue, f64) {
    let font_size = if body {
        STICKY_BODY_FONT_SIZE * scale
    } else {
        STICKY_AUTHOR_FONT_SIZE * scale
    };
    let (line_height, pixels) = if body {
        (length(150.0, "PERCENT"), (150.0 / 100.0) * font_size)
    } else {
        (length(16.0 * scale, "PIXELS"), 16.0 * scale)
    };
    let fields = obj(vec![
        ("name", s(if body { "Text" } else { "Author" })),
        ("fontFamily", s(STICKY_FONT_FAMILY)),
        ("fontWeight", n(STICKY_FONT_WEIGHT)),
        ("fontSize", n(font_size)),
        ("lineHeight", line_height),
        ("letterSpacing", length(-1.1, "PERCENT")),
        ("textAlignHorizontal", s("LEFT")),
        ("textAlignVertical", s("TOP")),
        ("textAutoResize", s("HEIGHT")),
        ("layoutAlignSelf", s("STRETCH")),
        (
            "fills",
            JsValue::Array(vec![solid(
                [0.0, 0.0, 0.0, 1.0],
                if body { 0.8 } else { 128.0 / 255.0 },
            )]),
        ),
    ]);
    (fields, pixels)
}

fn patch(value: &JsValue) -> GraphResult<crate::types::NodePatch> {
    decode_node_patch(&js_value::to_marker_json(value))
}

impl Graph {
    /// `stickySublayers(graph, sticky)`: the note's body and author, or `None`.
    pub fn sticky_sublayers(&self, sticky: &JsString) -> Option<(JsString, JsString)> {
        let children = self.get_children(sticky);
        let [body, author] = children.as_slice() else {
            return None;
        };
        let is_text = |id: &JsString| {
            self.nodes
                .get(id)
                .is_some_and(|node| super::kind_of(node) == "TEXT")
        };
        (is_text(body) && is_text(author)).then(|| (body.clone(), author.clone()))
    }

    /// `createSticky(graph, parentId, content, props)`: a note with its sublayers. `props` is a
    /// plain object of node fields spread last, as the TS `props` is.
    pub fn create_sticky(
        &mut self,
        parent_id: &JsString,
        content: StickyContent,
        props: &JsValue,
    ) -> GraphResult<JsString> {
        let scale = content.scale.unwrap_or(1.0);
        let size = STICKY_SIZE * scale;
        let padding = STICKY_PADDING * scale;
        let mut fields = obj(vec![
            ("name", s("Sticky")),
            ("width", n(sticky_width(scale, content.wide))),
            ("height", n(size)),
            (
                "fills",
                JsValue::Array(vec![solid(
                    content.color.unwrap_or_else(default_sticky_color),
                    1.0,
                )]),
            ),
            (
                "effects",
                JsValue::Array(vec![
                    drop_shadow(2.5, 2.0, 0.02),
                    drop_shadow(3.0, 5.0, 0.04),
                    drop_shadow(8.0, 10.0, 0.08),
                ]),
            ),
            ("layoutMode", s("VERTICAL")),
            ("primaryAxisAlign", s("SPACE_BETWEEN")),
            ("counterAxisAlign", s("MIN")),
            ("primaryAxisSizing", s("HUG")),
            ("counterAxisSizing", s("FIXED")),
            ("itemSpacing", n(STICKY_GAP * scale)),
            ("paddingTop", n(padding)),
            ("paddingRight", n(padding)),
            ("paddingBottom", n(padding)),
            ("paddingLeft", n(padding)),
            ("minHeight", n(STICKY_SIZE * scale)),
            ("cornerRadius", n(0.0)),
            ("clipsContent", JsValue::Bool(false)),
        ]);
        spread(&mut fields, props);
        let sticky = self.create_node("STICKY", parent_id, &patch(&fields)?)?;

        // buildStickySublayers
        let width = self
            .nodes
            .get(&sticky)
            .and_then(|node| node.width.value().copied())
            .unwrap_or(f64::NAN);
        let inner = width - 2.0 * STICKY_PADDING * scale;
        let (mut body, body_height) = text_fields(true, scale);
        spread(
            &mut body,
            &obj(vec![
                ("width", n(inner)),
                ("height", n(body_height)),
                ("text", s("")),
            ]),
        );
        self.create_node("TEXT", &sticky, &patch(&body)?)?;
        let (mut author, author_height) = text_fields(false, scale);
        spread(
            &mut author,
            &obj(vec![
                ("width", n(inner)),
                ("height", n(author_height)),
                ("text", s("")),
                (
                    "visible",
                    JsValue::Bool(content.author_visible.unwrap_or(true)),
                ),
            ]),
        );
        self.create_node("TEXT", &sticky, &patch(&author)?)?;
        Ok(sticky)
    }
}
