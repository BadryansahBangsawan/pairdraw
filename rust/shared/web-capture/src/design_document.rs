//! `design-document.ts`: a capture as the styled DOM layers are built from.

use serde_json::{Map, Value};

use crate::format::WebCapture;
use crate::record::{arr, get, map, own_str};

/// An element of the styled DOM `@pairdraw/dom-css` builds layers from. The shape matches its
/// `DesignElement`, so a capture imports through `sceneGraphFromStyledHTML` without a CSS
/// runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct WebCaptureDesignElement {
    pub tag_name: String,
    pub attrs: Map<String, Value>,
    pub computed_style: Map<String, Value>,
    pub children: Vec<WebCaptureDesignNode>,
}

/// A run of text as the page held it.
#[derive(Clone, Debug, PartialEq)]
pub struct WebCaptureText {
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WebCaptureDesignNode {
    Element(WebCaptureDesignElement),
    Text(WebCaptureText),
}

impl WebCaptureDesignNode {
    /// The node as the JSON object the importer reads (`{ type, tagName, attrs, computedStyle,
    /// children }` or `{ type: 'text', text }`), keeping field order.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Text(text) => {
                let mut object = Map::new();
                object.insert("type".into(), Value::String("text".into()));
                object.insert("text".into(), Value::String(text.text.clone()));
                Value::Object(object)
            }
            Self::Element(element) => {
                let mut object = Map::new();
                object.insert("type".into(), Value::String("element".into()));
                object.insert("tagName".into(), Value::String(element.tag_name.clone()));
                object.insert("attrs".into(), Value::Object(element.attrs.clone()));
                object.insert(
                    "computedStyle".into(),
                    Value::Object(element.computed_style.clone()),
                );
                object.insert(
                    "children".into(),
                    Value::Array(element.children.iter().map(Self::to_json).collect()),
                );
                Value::Object(object)
            }
        }
    }
}

/// The styled DOM of a capture, matching `@pairdraw/dom-css`'s `DesignDocument`.
#[derive(Clone, Debug, PartialEq)]
pub struct WebCaptureDesignDocument {
    pub children: Vec<WebCaptureDesignNode>,
}

impl WebCaptureDesignDocument {
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        object.insert("type".into(), Value::String("document".into()));
        object.insert(
            "children".into(),
            Value::Array(
                self.children
                    .iter()
                    .map(WebCaptureDesignNode::to_json)
                    .collect(),
            ),
        );
        Value::Object(object)
    }
}

/// A box as the capture records it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WebCaptureBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Displays the importer has no layout for, mapped to the closest one it has. A grid of
/// fixed-size cells wraps as a row of them does, and a table row is a row of its cells.
const DISPLAY_FALLBACKS: [(&str, &[(&str, &str)]); 12] = [
    (
        "grid",
        &[
            ("display", "flex"),
            ("flex-direction", "row"),
            ("flex-wrap", "wrap"),
        ],
    ),
    (
        "inline-grid",
        &[
            ("display", "inline-flex"),
            ("flex-direction", "row"),
            ("flex-wrap", "wrap"),
        ],
    ),
    (
        "table-row",
        &[
            ("display", "flex"),
            ("flex-direction", "row"),
            ("flex-wrap", "nowrap"),
        ],
    ),
    ("table", &[("display", "block")]),
    ("inline-table", &[("display", "inline-block")]),
    ("table-row-group", &[("display", "block")]),
    ("table-header-group", &[("display", "block")]),
    ("table-footer-group", &[("display", "block")]),
    ("table-cell", &[("display", "block")]),
    ("table-caption", &[("display", "block")]),
    ("list-item", &[("display", "block")]),
    ("flow-root", &[("display", "block")]),
];

/// Inline text tags the importer lays out inline when they say nothing of their display. Left
/// without one, a run such as a link or a bold word stays text instead of a box around text.
fn inline_text_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "b" | "code" | "em" | "i" | "small" | "span" | "strong" | "u"
    )
}

fn pixels(value: Option<&str>) -> f64 {
    let Some(value) = value else {
        return 0.0;
    };
    let Some(number) = value.strip_suffix("px") else {
        return 0.0;
    };
    js_parse_float(number).unwrap_or(0.0)
}

/// JS `parseFloat`: the longest numeric prefix, `NaN` when there is none.
fn js_parse_float(text: &str) -> Option<f64> {
    let trimmed = crate::urls::js_trim_start(text);
    let bytes = trimmed.as_bytes();
    let mut end = 0;
    if bytes.first().is_some_and(|b| matches!(b, b'+' | b'-')) {
        end = 1;
    }
    let mut digits = false;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
        digits = true;
    }
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
            digits = true;
        }
    }
    if digits && bytes.get(end).is_some_and(|b| matches!(b, b'e' | b'E')) {
        let mut exp = end + 1;
        if bytes.get(exp).is_some_and(|b| matches!(b, b'+' | b'-')) {
            exp += 1;
        }
        let start = exp;
        while bytes.get(exp).is_some_and(u8::is_ascii_digit) {
            exp += 1;
        }
        if exp > start {
            end = exp;
        }
    }
    trimmed
        .get(..end)
        .and_then(|number| number.parse::<f64>().ok())
}

/// `${Math.round(value * 100) / 100}px`, a whole number printed without `.0`.
fn px(value: f64) -> String {
    let rounded = js_math_round(value * 100.0) / 100.0;
    format!("{}px", crate::number::number_to_string(rounded))
}

/// `Math.round` of a finite number: half rounds toward positive infinity.
fn js_math_round(value: f64) -> f64 {
    if value.is_finite() && value.fract() == -0.5 {
        return value.floor() + 1.0;
    }
    (value + 0.5).floor()
}

fn margin_side(side: &str) -> String {
    format!("margin-{side}")
}

fn margin_keys() -> Vec<String> {
    SIDES.iter().map(|side| margin_side(side)).collect()
}

/// `omit(object, keys)`, keeping order.
pub fn omit(object: &Map<String, Value>, keys: &[&str]) -> Map<String, Value> {
    object
        .iter()
        .filter(|(key, _)| !keys.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// The element's margins in pixels, and its style without them.
fn split_margins(style: &Map<String, Value>) -> ([f64; 4], Map<String, Value>) {
    let mut margins = [0.0; 4];
    for (index, side) in SIDES.iter().enumerate() {
        margins[index] = pixels(style.get(&margin_side(side)).and_then(Value::as_str));
    }
    let keys = margin_keys();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    (margins, omit(style, &keys))
}

fn is_absolute(style: &Map<String, Value>) -> bool {
    matches!(
        style.get("position").and_then(Value::as_str),
        Some("absolute" | "fixed")
    )
}

fn is_inline(style: &Map<String, Value>) -> bool {
    own_str(style, "display")
        .unwrap_or("")
        .starts_with("inline")
}

/// Places an absolute box in its parent layer. CSS measures `left` and `top` from the containing
/// block, which may be a further ancestor or the viewport, so the recorded boxes place it where
/// the page drew it. Without them, it sits at its offset plus its margin, as CSS places it.
fn place_absolute(
    style: &mut Map<String, Value>,
    margins: [f64; 4],
    box_value: Option<WebCaptureBox>,
    parent_box: Option<WebCaptureBox>,
) {
    if let (Some(box_value), Some(parent_box)) = (box_value, parent_box) {
        style.insert("left".into(), Value::String(px(box_value.x - parent_box.x)));
        style.insert("top".into(), Value::String(px(box_value.y - parent_box.y)));
        return;
    }
    if let Some(left) = own_str(style, "left") {
        let left = pixels(Some(left)) + margins[3];
        style.insert("left".into(), Value::String(px(left)));
    }
    if let Some(top) = own_str(style, "top") {
        let top = pixels(Some(top)) + margins[0];
        style.insert("top".into(), Value::String(px(top)));
    }
}

/// A box in normal flow keeps the room its margins took inside a transparent box padded by them.
/// Negative margins, which pull neighbours over each other, are dropped.
fn margin_box(element: WebCaptureDesignElement, margins: [f64; 4]) -> WebCaptureDesignElement {
    let mut style: Map<String, Value> = Map::new();
    style.insert("display".into(), Value::String("block".into()));
    for (index, side) in SIDES.iter().enumerate() {
        if margins[index] > 0.0 {
            style.insert(format!("padding-{side}"), Value::String(px(margins[index])));
        }
    }
    let align_self = own_str(&element.computed_style, "align-self").map(str::to_owned);
    let Some(align_self) = align_self else {
        return WebCaptureDesignElement {
            tag_name: "div".into(),
            attrs: Map::new(),
            computed_style: style,
            children: vec![WebCaptureDesignNode::Element(element)],
        };
    };
    // The box is the flex item now, so it aligns itself as the element did.
    style.insert("align-self".into(), Value::String(align_self));
    let child = WebCaptureDesignElement {
        computed_style: omit(&element.computed_style, &["align-self"]),
        ..element
    };
    WebCaptureDesignElement {
        tag_name: "div".into(),
        attrs: Map::new(),
        computed_style: style,
        children: vec![WebCaptureDesignNode::Element(child)],
    }
}

fn convert_children(
    children: &[Value],
    parent_box: Option<WebCaptureBox>,
) -> Vec<WebCaptureDesignNode> {
    children
        .iter()
        .map(|child| {
            if get(child, "type").and_then(Value::as_str) == Some("text") {
                WebCaptureDesignNode::Text(WebCaptureText {
                    text: get(child, "text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                })
            } else {
                WebCaptureDesignNode::Element(convert_element(child, parent_box))
            }
        })
        .collect()
}

/// A captured node with a box.
#[derive(Clone, Debug)]
struct Boxed {
    node: Value,
    box_value: WebCaptureBox,
}

fn box_of(node: &Value) -> Option<WebCaptureBox> {
    let object = get(node, "box")?.as_object()?;
    Some(WebCaptureBox {
        x: object.get("x")?.as_f64()?,
        y: object.get("y")?.as_f64()?,
        width: object.get("width")?.as_f64()?,
        height: object.get("height")?.as_f64()?,
    })
}

fn has_box(node: &Value) -> Option<Boxed> {
    let box_value = box_of(node)?;
    Some(Boxed {
        node: node.clone(),
        box_value,
    })
}

fn grid_display(style: &Map<String, Value>) -> bool {
    matches!(
        own_str(style, "display").unwrap_or(""),
        "grid" | "inline-grid"
    )
}

/// A grid whose items can stay where the page drew them: the capture recorded the grid's box and
/// every item's, and the grid holds no loose text. `None` otherwise, and for anything but a grid.
fn placeable_grid(element: &Value) -> Option<(WebCaptureBox, Vec<Boxed>)> {
    let style = map(get(element, "computedStyle").unwrap_or(&Value::Null))?;
    let grid_box = box_of(element)?;
    if !grid_display(style) {
        return None;
    }
    let mut items = Vec::new();
    for child in arr(get(element, "children").unwrap_or(&Value::Null))? {
        if get(child, "type").and_then(Value::as_str) == Some("text") {
            let text = get(child, "text").and_then(Value::as_str).unwrap_or("");
            if !crate::urls::js_trim(text).is_empty() {
                return None;
            }
        } else {
            items.push(has_box(child)?);
        }
    }
    Some((grid_box, items))
}

/// Auto layout has no grid tracks, so a grid keeps its drawn size and its items become absolute
/// boxes where the page drew them. Their margins already moved their boxes.
fn grid_style(style: &Map<String, Value>, box_value: WebCaptureBox) -> Map<String, Value> {
    let mut out = omit(style, &["gap", "row-gap", "column-gap"]);
    let display = if own_str(style, "display") == Some("inline-grid") {
        "inline-block"
    } else {
        "block"
    };
    out.insert("display".into(), Value::String(display.into()));
    out.insert("width".into(), Value::String(px(box_value.width)));
    out.insert("height".into(), Value::String(px(box_value.height)));
    out.insert("box-sizing".into(), Value::String("border-box".into()));
    out
}

fn place_grid_item(item: &Boxed, grid: WebCaptureBox) -> WebCaptureDesignElement {
    let margin_keys = margin_keys();
    let placement: Vec<&str> = margin_keys
        .iter()
        .map(String::as_str)
        .chain(["position"])
        .chain(SIDES)
        .collect();
    let style = map(get(&item.node, "computedStyle").unwrap_or(&Value::Null))
        .cloned()
        .unwrap_or_default();
    let mut stripped = item.node.clone();
    if let Some(object) = stripped.as_object_mut() {
        object.insert(
            "computedStyle".into(),
            Value::Object(omit(&style, &placement)),
        );
    }
    // Without margins or a position of its own, the item converts to itself, not a margin box.
    let mut converted = convert_element(&stripped, None);
    let mut style = converted.computed_style.clone();
    style.insert("position".into(), Value::String("absolute".into()));
    style.insert("left".into(), Value::String(px(item.box_value.x - grid.x)));
    style.insert("top".into(), Value::String(px(item.box_value.y - grid.y)));
    style.insert("width".into(), Value::String(px(item.box_value.width)));
    style.insert("height".into(), Value::String(px(item.box_value.height)));
    style.insert("box-sizing".into(), Value::String("border-box".into()));
    converted.computed_style = style;
    converted
}

/// The style an element is laid out with, the closest display the importer has standing in for
/// one it lacks, and its converted children.
fn layout_of(element: &Value) -> (Map<String, Value>, Vec<WebCaptureDesignNode>) {
    if let Some((grid_box, items)) = placeable_grid(element) {
        let style = map(get(element, "computedStyle").unwrap_or(&Value::Null))
            .cloned()
            .unwrap_or_default();
        return (
            grid_style(&style, grid_box),
            items
                .iter()
                .map(|item| WebCaptureDesignNode::Element(place_grid_item(item, grid_box)))
                .collect(),
        );
    }
    let style = map(get(element, "computedStyle").unwrap_or(&Value::Null))
        .cloned()
        .unwrap_or_default();
    let display = own_str(&style, "display").unwrap_or("").to_owned();
    let mut displayed = style;
    if let Some((_, fallback)) = DISPLAY_FALLBACKS.iter().find(|(name, _)| *name == display) {
        for (property, value) in *fallback {
            displayed.insert((*property).into(), Value::String((*value).into()));
        }
    }
    let children = convert_children(
        arr(get(element, "children").unwrap_or(&Value::Null))
            .map(Vec::as_slice)
            .unwrap_or_default(),
        box_of(element),
    );
    (displayed, children)
}

/// Input types Chrome paints as a small intrinsic glyph, whatever box `width` gives them.
fn glyph_input_type(kind: &str) -> bool {
    matches!(kind, "checkbox" | "radio")
}

/// A checkbox or radio wider than its glyph: Chrome honors the width for layout but paints only
/// a small square centered in the box (`input { width: 100% }` in a flex label). Import the
/// square at the glyph's size, centered in a box that keeps the room the wide element took, so
/// following content stays where the page put it. `None` when the box already fits the glyph.
fn glyph_box(
    element: &Value,
    converted: &mut WebCaptureDesignElement,
    margins: [f64; 4],
    parent_box: Option<WebCaptureBox>,
) -> Option<WebCaptureDesignElement> {
    let tag = get(element, "tagName")
        .and_then(Value::as_str)
        .unwrap_or("");
    let attrs = map(get(element, "attrs").unwrap_or(&Value::Null));
    let input_type = attrs
        .and_then(|attrs| attrs.get("type"))
        .and_then(Value::as_str);
    let box_value = box_of(element)?;
    if tag != "input" || !input_type.is_some_and(glyph_input_type) {
        return None;
    }
    if !(box_value.width > 0.0 && box_value.height > 0.0) {
        return None;
    }
    let side = box_value.width.min(box_value.height);
    if box_value.width - side < 1.0 {
        return None;
    }
    // The wrapper takes the placement, so the square must not be positioned or margined itself.
    let absolute = is_absolute(&converted.computed_style);
    let mut style = converted.computed_style.clone();
    style.insert("width".into(), Value::String(px(side)));
    style.insert("height".into(), Value::String(px(side)));
    style.insert("box-sizing".into(), Value::String("border-box".into()));
    for key in ["position", "left", "top", "right", "bottom"] {
        style.shift_remove(key);
    }
    let mut wrapper: Map<String, Value> = Map::new();
    wrapper.insert("display".into(), Value::String("flex".into()));
    wrapper.insert("justify-content".into(), Value::String("center".into()));
    wrapper.insert("align-items".into(), Value::String("center".into()));
    wrapper.insert("width".into(), Value::String(px(box_value.width)));
    wrapper.insert("height".into(), Value::String(px(box_value.height)));
    wrapper.insert("box-sizing".into(), Value::String("border-box".into()));
    if let Some(align_self) = own_str(&style, "align-self") {
        wrapper.insert("align-self".into(), Value::String(align_self.to_owned()));
        style.shift_remove("align-self");
    }
    converted.computed_style = style;
    let wrapped = WebCaptureDesignElement {
        tag_name: "div".into(),
        attrs: Map::new(),
        computed_style: wrapper,
        children: vec![WebCaptureDesignNode::Element(converted.clone())],
    };
    if absolute {
        let computed = map(get(element, "computedStyle").unwrap_or(&Value::Null))
            .cloned()
            .unwrap_or_default();
        let position = if own_str(&computed, "position") == Some("fixed") {
            "fixed"
        } else {
            "absolute"
        };
        let mut wrapper = wrapped;
        wrapper
            .computed_style
            .insert("position".into(), Value::String(position.into()));
        for key in ["left", "top"] {
            if let Some(value) = computed.get(key) {
                wrapper.computed_style.insert(key.into(), value.clone());
            }
        }
        let margins_copy = margins;
        place_absolute(
            &mut wrapper.computed_style,
            margins_copy,
            Some(box_value),
            parent_box,
        );
        return Some(wrapper);
    }
    if margins.iter().any(|margin| *margin > 0.0) {
        return Some(margin_box(wrapped, margins));
    }
    Some(wrapped)
}

/// What a box records of its size and border, which a word box drawn as a run of text drops.
fn word_box_properties() -> Vec<String> {
    let mut out: Vec<String> = [
        "display",
        "width",
        "height",
        "min-width",
        "max-width",
        "min-height",
        "max-height",
        "box-sizing",
    ]
    .map(str::to_owned)
    .to_vec();
    for side in SIDES {
        for part in ["style", "width", "color"] {
            out.push(format!("border-{side}-{part}"));
        }
    }
    out
}

/// Properties that make a box draw something besides its text, or change where its text sits.
fn drawn_box_properties() -> Vec<String> {
    let mut out: Vec<String> = [
        "background-color",
        "background-image",
        "box-shadow",
        "opacity",
        "overflow",
    ]
    .map(str::to_owned)
    .to_vec();
    for side in SIDES {
        out.push(format!("padding-{side}"));
    }
    out
}

/// An inline-block that holds one line of text and draws nothing else, as pages that fade words
/// in box each word. It reads as a run of the text around it, not a box: kept as a box, every
/// word becomes a layer of its own and wraps at its own width.
fn is_word_box(element: &Value, style: &Map<String, Value>) -> bool {
    let tag = get(element, "tagName")
        .and_then(Value::as_str)
        .unwrap_or("");
    if own_str(style, "display") != Some("inline-block") || !inline_text_tag(tag) {
        return false;
    }
    let children = arr(get(element, "children").unwrap_or(&Value::Null));
    let every_text = children.is_some_and(|children| {
        children
            .iter()
            .all(|child| get(child, "type").and_then(Value::as_str) == Some("text"))
    });
    if !every_text {
        return false;
    }
    if drawn_box_properties()
        .iter()
        .any(|property| own_str(style, property).is_some())
    {
        return false;
    }
    if SIDES
        .iter()
        .any(|side| pixels(own_str(style, &format!("margin-{side}"))) != 0.0)
    {
        return false;
    }
    if SIDES
        .iter()
        .any(|side| pixels(own_str(style, &format!("border-{side}-width"))) > 0.0)
    {
        return false;
    }
    let line_height = {
        let recorded = pixels(own_str(style, "line-height"));
        if recorded != 0.0 {
            recorded
        } else {
            pixels(own_str(style, "font-size")) * 1.5
        }
    };
    box_of(element).is_some_and(|box_value| box_value.height < line_height * 1.5)
}

fn convert_element(element: &Value, parent_box: Option<WebCaptureBox>) -> WebCaptureDesignElement {
    let (displayed, children) = layout_of(element);
    if is_word_box(element, &displayed) {
        let mut dropped: Vec<String> = word_box_properties();
        dropped.extend(margin_keys());
        let dropped: Vec<&str> = dropped.iter().map(String::as_str).collect();
        let tag = get(element, "tagName")
            .and_then(Value::as_str)
            .unwrap_or("");
        return WebCaptureDesignElement {
            tag_name: tag.to_owned(),
            attrs: map(get(element, "attrs").unwrap_or(&Value::Null))
                .cloned()
                .unwrap_or_default(),
            computed_style: omit(&displayed, &dropped),
            children,
        };
    }
    let inline = is_inline(&displayed);
    let (margins, split) = split_margins(&displayed);
    let tag = get(element, "tagName")
        .and_then(Value::as_str)
        .unwrap_or("");
    let style = if displayed.get("display").and_then(Value::as_str) == Some("inline")
        && inline_text_tag(tag)
    {
        omit(&split, &["display"])
    } else {
        split
    };
    let mut converted = WebCaptureDesignElement {
        tag_name: tag.to_owned(),
        attrs: map(get(element, "attrs").unwrap_or(&Value::Null))
            .cloned()
            .unwrap_or_default(),
        computed_style: style,
        children,
    };
    if let Some(glyph) = glyph_box(element, &mut converted, margins, parent_box) {
        return glyph;
    }
    if is_absolute(&converted.computed_style) {
        let box_value = box_of(element);
        place_absolute(
            &mut converted.computed_style,
            margins,
            box_value,
            parent_box,
        );
        return converted;
    }
    let spaced = margins.iter().any(|margin| *margin > 0.0);
    if spaced && !inline {
        margin_box(converted, margins)
    } else {
        converted
    }
}

/// The capture as the styled DOM layers are built from. The root keeps the size it had on the
/// page and drops its own position and margins, so it lands where a paste puts it.
pub fn web_capture_design_document(capture: &WebCapture) -> WebCaptureDesignDocument {
    let root = get(capture, "root").unwrap_or(&Value::Null);
    let (displayed, children) = layout_of(root);
    let (_, split) = split_margins(&displayed);
    let mut keys: Vec<&str> = vec!["position"];
    keys.extend(SIDES);
    let mut style = omit(&split, &keys);
    // The box a capture records is the border box, padding and borders included.
    if let Some(box_value) = box_of(root) {
        style.insert("width".into(), Value::String(px(box_value.width)));
        style.insert("height".into(), Value::String(px(box_value.height)));
        style.insert("box-sizing".into(), Value::String("border-box".into()));
    }
    WebCaptureDesignDocument {
        children: vec![WebCaptureDesignNode::Element(WebCaptureDesignElement {
            tag_name: get(root, "tagName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            attrs: map(get(root, "attrs").unwrap_or(&Value::Null))
                .cloned()
                .unwrap_or_default(),
            computed_style: style,
            children,
        })],
    }
}
