//! `styles.ts`: the computed properties a capture keeps, and the values an import reads as
//! missing.

use std::collections::HashSet;
use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::record::own_value;

/// The computed properties a capture keeps for each element: those `@pairdraw/dom-css` builds
/// layers from, plus margins, which a capture turns into spacing when it is imported.
pub const CAPTURED_STYLE_PROPERTIES: [&str; 77] = [
    "align-items",
    "align-self",
    "aspect-ratio",
    "background-color",
    "background-clip",
    "background-image",
    "background-origin",
    "background-position",
    "background-repeat",
    "background-size",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-style",
    "border-bottom-width",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-style",
    "border-top-width",
    "bottom",
    "box-shadow",
    "box-sizing",
    "color",
    "column-gap",
    "display",
    "flex-direction",
    "flex-wrap",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "gap",
    "height",
    "isolation",
    "justify-content",
    "left",
    "letter-spacing",
    "line-height",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "object-fit",
    "opacity",
    "order",
    "overflow",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "position",
    "right",
    "row-gap",
    "text-align",
    "text-decoration-color",
    "text-decoration-line",
    "text-decoration-style",
    "text-decoration-thickness",
    "text-indent",
    "text-shadow",
    "text-transform",
    "text-underline-offset",
    "top",
    "white-space",
    "width",
    "z-index",
];

static CAPTURED: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| CAPTURED_STYLE_PROPERTIES.into_iter().collect());

/// Whether a capture keeps this property; others are dropped when a capture is read.
pub fn is_captured_style_property(property: &str) -> bool {
    CAPTURED.contains(property)
}

pub const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Values the importer reads exactly as it reads a missing property, so leaving them out only
/// makes the capture smaller. Inherited text properties are always kept: a nested run reads a
/// missing one from its parent, which differs from the value the page computed.
const IMPLIED_VALUES: [(&str, &[&str]); 32] = [
    ("align-items", &["normal"]),
    ("align-self", &["auto"]),
    ("aspect-ratio", &["auto"]),
    ("background-clip", &["border-box"]),
    ("background-color", &["rgba(0, 0, 0, 0)", "transparent"]),
    ("background-image", &["none"]),
    ("background-origin", &["padding-box"]),
    ("background-position", &["0% 0%"]),
    ("background-repeat", &["repeat"]),
    ("background-size", &["auto"]),
    ("box-shadow", &["none"]),
    ("column-gap", &["normal"]),
    ("flex-direction", &["row"]),
    ("flex-wrap", &["nowrap"]),
    ("gap", &["normal"]),
    ("isolation", &["auto"]),
    ("z-index", &["auto"]),
    ("height", &["auto"]),
    ("justify-content", &["normal"]),
    ("max-height", &["none"]),
    ("max-width", &["none"]),
    ("min-height", &["auto", "0px"]),
    ("min-width", &["auto", "0px"]),
    ("object-fit", &["fill"]),
    ("opacity", &["1"]),
    ("order", &["0"]),
    ("overflow", &["visible"]),
    ("row-gap", &["normal"]),
    ("text-indent", &["0px"]),
    ("width", &["auto"]),
    ("position", &[]),
    ("text-decoration-line", &[]),
];

fn zero_length_properties() -> Vec<String> {
    let mut out = vec![
        "border-bottom-left-radius".to_owned(),
        "border-bottom-right-radius".to_owned(),
        "border-top-left-radius".to_owned(),
        "border-top-right-radius".to_owned(),
    ];
    for side in SIDES {
        out.push(format!("padding-{side}"));
    }
    for side in SIDES {
        out.push(format!("margin-{side}"));
    }
    out
}

const TEXT_DECORATION_DETAILS: [&str; 4] = [
    "text-decoration-color",
    "text-decoration-style",
    "text-decoration-thickness",
    "text-underline-offset",
];

/// The style without values that change nothing on import: defaults, borders without a style,
/// offsets of boxes in normal flow, and decoration details of undecorated text.
pub fn without_implied_values(style: &Map<String, Value>) -> Map<String, Value> {
    let mut dropped: HashSet<String> = HashSet::new();
    for (property, values) in IMPLIED_VALUES {
        if values.is_empty() {
            continue;
        }
        let own = own_value(style, property)
            .and_then(Value::as_str)
            .unwrap_or("");
        if values.contains(&own) {
            dropped.insert(property.to_owned());
        }
    }
    for property in zero_length_properties() {
        if style.get(&property).and_then(Value::as_str) == Some("0px") {
            dropped.insert(property);
        }
    }
    for side in SIDES {
        let border_style =
            own_value(style, &format!("border-{side}-style")).and_then(Value::as_str);
        if let Some(border_style) = border_style
            && border_style != "none"
            && border_style != "hidden"
        {
            continue;
        }
        for part in ["style", "width", "color"] {
            dropped.insert(format!("border-{side}-{part}"));
        }
    }
    // Sticky boxes sit in normal flow until the page scrolls, which a still capture never does.
    let position = own_value(style, "position").and_then(Value::as_str);
    let in_flow = position.is_none() || position == Some("static") || position == Some("sticky");
    if in_flow {
        dropped.insert("position".to_owned());
    }
    for side in SIDES {
        let is_auto = style.get(side).and_then(Value::as_str) == Some("auto");
        if in_flow || is_auto {
            dropped.insert(side.to_owned());
        }
    }
    let decoration = own_value(style, "text-decoration-line").and_then(Value::as_str);
    if decoration.is_none() || decoration == Some("none") {
        for property in TEXT_DECORATION_DETAILS {
            dropped.insert(property.to_owned());
        }
    }
    style
        .iter()
        .filter(|(property, _)| !dropped.contains(property.as_str()))
        .map(|(property, value)| (property.clone(), value.clone()))
        .collect()
}
