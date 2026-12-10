//! `presentation.ts` and `scope.ts`: the presentation attributes an element inherits, and the
//! layer an element becomes.

use core_svg_paint::{opacity_value, parse_float};

use crate::{Element, trim};

/// `PresentationAttributes`: SVG presentation attributes as an element inherits them, still as
/// source strings.
#[derive(Clone, Debug, PartialEq)]
pub struct Presentation {
    pub color: String,
    pub fill: String,
    pub stroke: String,
    pub stroke_width: String,
    pub stroke_cap: String,
    pub stroke_join: String,
    pub fill_rule: String,
    pub fill_opacity: String,
    pub stroke_opacity: String,
    pub font_family: String,
    pub font_size: String,
    pub font_weight: String,
    pub font_style: String,
    pub text_anchor: String,
    pub letter_spacing: String,
    pub text_decoration: String,
    pub visibility: String,
    pub display: String,
}

/// `DEFAULT_PRESENTATION`.
pub static DEFAULT_PRESENTATION: std::sync::LazyLock<Presentation> =
    std::sync::LazyLock::new(|| Presentation {
        color: String::new(),
        fill: String::new(),
        stroke: "none".into(),
        stroke_width: "1".into(),
        stroke_cap: "butt".into(),
        stroke_join: "miter".into(),
        fill_rule: "nonzero".into(),
        fill_opacity: "1".into(),
        stroke_opacity: "1".into(),
        font_family: String::new(),
        font_size: String::new(),
        font_weight: "normal".into(),
        font_style: "normal".into(),
        text_anchor: "start".into(),
        letter_spacing: "normal".into(),
        text_decoration: "none".into(),
        visibility: "visible".into(),
        display: "inline".into(),
    });

/// `inlineStyles(element).get(name)`: the last `name: value` declaration of the `style`
/// attribute with a non-empty name and value.
pub fn inline_style<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element
        .get_attribute("style")
        .unwrap_or("")
        .split(';')
        .filter_map(|declaration| {
            let separator = declaration.find(':').filter(|&i| i > 0)?;
            let key = trim(&declaration[..separator]);
            let value = trim(&declaration[separator + 1..]);
            (!key.is_empty() && !value.is_empty()).then_some((key, value))
        })
        .rfind(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

/// `isCurrentColor`: CSS keywords match in any case.
fn is_current_color(value: &str) -> bool {
    trim(value).to_lowercase() == "currentcolor"
}

/// `presentationFor(element, inherited)`.
pub fn presentation_for(element: &Element, inherited: &Presentation) -> Presentation {
    // `inheritedAttribute`: the inline style, else the attribute, else the inherited value.
    let attribute = |name: &str, value: &str| -> String {
        inline_style(element, name)
            .or_else(|| element.get_attribute(name))
            .unwrap_or(value)
            .to_owned()
    };
    let color = trim(&attribute("color", &inherited.color)).to_owned();
    Presentation {
        color: if is_current_color(&color) || color.to_lowercase() == "inherit" {
            inherited.color.clone()
        } else {
            color
        },
        fill: attribute("fill", &inherited.fill),
        stroke: attribute("stroke", &inherited.stroke),
        stroke_width: attribute("stroke-width", &inherited.stroke_width),
        stroke_cap: attribute("stroke-linecap", &inherited.stroke_cap),
        stroke_join: attribute("stroke-linejoin", &inherited.stroke_join),
        fill_rule: attribute("fill-rule", &inherited.fill_rule),
        fill_opacity: attribute("fill-opacity", &inherited.fill_opacity),
        stroke_opacity: attribute("stroke-opacity", &inherited.stroke_opacity),
        font_family: attribute("font-family", &inherited.font_family),
        font_size: attribute("font-size", &inherited.font_size),
        font_weight: attribute("font-weight", &inherited.font_weight),
        font_style: attribute("font-style", &inherited.font_style),
        text_anchor: attribute("text-anchor", &inherited.text_anchor),
        letter_spacing: attribute("letter-spacing", &inherited.letter_spacing),
        text_decoration: attribute("text-decoration", &inherited.text_decoration),
        visibility: if trim(&attribute("visibility", &inherited.visibility)) == "visible" {
            "visible".into()
        } else {
            "hidden".into()
        },
        display: if trim(&attribute("display", &inherited.display)) == "none" {
            "none".into()
        } else {
            "inline".into()
        },
    }
}

/// `presentationVisible(presentation)`.
pub fn presentation_visible(presentation: &Presentation) -> bool {
    presentation.visibility == "visible" && presentation.display != "none"
}

/// `num(element, attr, fallback)`.
pub fn num(element: &Element, attr: &str, fallback: f64) -> f64 {
    let Some(value) = element.get_attribute(attr) else {
        return fallback;
    };
    let parsed = parse_float(value);
    if parsed.is_finite() { parsed } else { fallback }
}

/// `combinedTransform(parent, element)`.
pub fn combined_transform(parent: Option<&str>, element: &Element) -> Option<String> {
    let current = element.get_attribute("transform");
    match (parent, current) {
        (Some(parent), Some(current)) if !parent.is_empty() && !current.is_empty() => {
            Some(format!("{parent} {current}"))
        }
        (_, Some(current)) => Some(current.to_owned()),
        (parent, None) => parent.map(str::to_owned),
    }
}

/// `SVGElementLayer['kind']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    Group,
    Shape,
}

/// `SVGElementLayer`: an element an import turns into a layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub key: f64,
    pub kind: LayerKind,
    pub name: Option<String>,
    pub opacity: f64,
    pub visible: bool,
    pub clip: Option<usize>,
}

/// `elementLayer(traversal, element, kind, scope, clip)` (`scope.ts:31`); `next_key` is
/// `traversal.nextKey`.
pub fn element_layer(
    next_key: &mut f64,
    element: &Element,
    kind: LayerKind,
    presentation: &Presentation,
    referenced: bool,
    clip: Option<usize>,
) -> Layer {
    let key = *next_key;
    *next_key += 1.0;
    Layer {
        key,
        kind,
        name: if referenced {
            None
        } else {
            element
                .get_attribute("id")
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
        },
        opacity: opacity_value(
            inline_style(element, "opacity").or_else(|| element.get_attribute("opacity")),
        ),
        visible: presentation_visible(presentation),
        clip,
    }
}
