//! `unsupportedPropWarnings` (`packages/design-jsx/src/render.ts:161`): the props and values a
//! Design JSX tree sets that its element does not take.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;

use crate::renderer::{TreeChild, TreeNode};

const SPAN_PROPERTY_NAMES: &[&str] = &[
    "style",
    "size",
    "fontSize",
    "font",
    "fontFamily",
    "weight",
    "fontWeight",
    "italic",
    "color",
    "fill",
    "fills",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationColor",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "lang",
    "textCase",
    "href",
];

const PARAGRAPH_PROPERTY_NAMES: &[&str] = &["list", "level", "spacing", "listSpacing", "indent"];

const SUPPORTED_PROPERTY_NAMES: &[&str] = &[
    "name",
    "key",
    "ref",
    "flex",
    "flow",
    "dir",
    "gap",
    "wrap",
    "rowGap",
    "columnGap",
    "justify",
    "justifyContent",
    "items",
    "align",
    "alignItems",
    "grow",
    "w",
    "h",
    "width",
    "height",
    "minW",
    "maxW",
    "minH",
    "maxH",
    "x",
    "y",
    "top",
    "left",
    "position",
    "constraints",
    "p",
    "padding",
    "px",
    "py",
    "pt",
    "pr",
    "pb",
    "pl",
    "bg",
    "fill",
    "fills",
    "background",
    "backgroundColor",
    "stroke",
    "border",
    "borderColor",
    "strokeWidth",
    "borderWidth",
    "strokeAlign",
    "strokeDash",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
    "strokes",
    "strokeWeights",
    "rounded",
    "borderRadius",
    "roundedTL",
    "roundedTR",
    "roundedBL",
    "roundedBR",
    "cornerRadius",
    "cornerSmoothing",
    "opacity",
    "blendMode",
    "rotate",
    "rotation",
    "flipX",
    "flipY",
    "overflow",
    "mask",
    "visible",
    "locked",
    "shadow",
    "blur",
    "effects",
    "size",
    "fontSize",
    "font",
    "fontFamily",
    "weight",
    "fontWeight",
    "italic",
    "color",
    "text",
    "characters",
    "content",
    "value",
    "title",
    "textAlign",
    "textAlignHorizontal",
    "textHorizontalAlignment",
    "textAlignVertical",
    "textVerticalAlignment",
    "textAutoResize",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationColor",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "lang",
    "fontOpticalSizing",
    "textCase",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "list",
    "level",
    "spacing",
    "listSpacing",
    "indent",
    "maxLines",
    "truncate",
    "grid",
    "columns",
    "rows",
    "colStart",
    "rowStart",
    "col",
    "row",
    "colSpan",
    "rowSpan",
    "points",
    "pointCount",
    "innerRadius",
    "startAngle",
    "endAngle",
    "d",
    "fillRule",
    "paths",
    "label",
    "style",
    "bind",
    "component",
    "componentId",
    "properties",
    "of",
    "exposed",
    "mode",
    "modelValue",
    "open",
    "disabled",
    "filled",
    "states",
    "min",
    "max",
    "step",
    "defaultValue",
];

fn supported(runtime: &str) -> Vec<&'static str> {
    // `LAYER_PROPS`: supported names without the paragraph-only props.
    let layer_props = || {
        SUPPORTED_PROPERTY_NAMES
            .iter()
            .copied()
            .filter(|name| !matches!(*name, "list" | "level" | "spacing" | "indent"))
            .collect::<Vec<_>>()
    };
    match runtime {
        "text-span" => {
            let mut props = vec!["key"];
            props.extend_from_slice(SPAN_PROPERTY_NAMES);
            props
        }
        "text-paragraph" => {
            let mut props = vec!["key"];
            props.extend_from_slice(PARAGRAPH_PROPERTY_NAMES);
            props
        }
        "sticky" | "shape" | "connector" => element_fields(runtime)
            .into_iter()
            .map(|(key, _)| key)
            .collect(),
        "svg" => {
            let mut props = layer_props();
            props.push("viewBox");
            props.push("body");
            props
        }
        _ => layer_props(),
    }
}

const SHAPE_KINDS: &[&str] = &[
    "square",
    "ellipse",
    "diamond",
    "triangle_up",
    "triangle_down",
    "rounded_rectangle",
    "parallelogram_right",
    "parallelogram_left",
    "eng_database",
    "eng_queue",
    "eng_file",
    "eng_folder",
    "trapezoid",
    "predefined_process",
    "shield",
    "document_single",
    "document_multiple",
    "manual_input",
    "hexagon",
    "chevron",
    "pentagon",
    "octagon",
    "star",
    "plus",
    "arrow_left",
    "arrow_right",
    "summing_junction",
    "or",
    "speech_bubble",
    "internal_storage",
];

const TEXT_SIZES: &[&str] = &["small", "medium", "large", "extraLarge", "huge"];
const TYPEFACES: &[&str] = &["simple", "bookish", "technical", "scribbled"];
const STROKE_CAPS: &[&str] = &[
    "none",
    "round",
    "square",
    "arrow_lines",
    "arrow_equilateral",
    "triangle_filled",
    "diamond_filled",
    "circle_filled",
];
const STROKE_JOINS: &[&str] = &["miter", "bevel", "round"];
const STROKE_ALIGNS: &[&str] = &["inside", "center", "outside"];
const CONNECTOR_SIDES: &[&str] = &["auto", "top", "right", "bottom", "left", "center"];
const CONNECTOR_LINES: &[&str] = &["elbowed", "straight", "curved"];

/// The `ENUM_PROPS` table (`packages/design-jsx/src/enums.ts:150`) with each enum's names.
fn enum_prop(key: &str) -> Option<&'static [&'static str]> {
    Some(match key {
        "strokeCap" => STROKE_CAPS,
        "strokeJoin" => STROKE_JOINS,
        "strokeAlign" => STROKE_ALIGNS,
        "mask" => &["alpha", "luminance", "vector"],
        "blendMode" => &[
            "normal",
            "darken",
            "multiply",
            "linear_burn",
            "color_burn",
            "lighten",
            "screen",
            "linear_dodge",
            "color_dodge",
            "overlay",
            "soft_light",
            "hard_light",
            "difference",
            "exclusion",
            "hue",
            "saturation",
            "color",
            "luminosity",
            "pass_through",
        ],
        "textAlign" => &[
            "left",
            "center",
            "right",
            "justified",
            "left_align",
            "center_align",
            "right_align",
        ],
        "textAlignVertical" => &["top", "center", "bottom"],
        "textAutoResize" => &["none", "width", "height", "truncate"],
        "dir" => &["auto", "ltr", "rtl"],
        "textDecoration" => &["none", "underline", "strikethrough"],
        "textDecorationStyle" => &["solid", "dotted", "wavy"],
        "textCase" => &["original", "upper", "lower", "title"],
        _ => return None,
    })
}

fn enum_parses(names: &[&str], value: &JsValue) -> bool {
    let JsValue::String(units) = value else {
        return false;
    };
    let lowered = String::from_utf16_lossy(units).to_lowercase();
    names.iter().any(|name| name.to_lowercase() == lowered)
}

#[derive(Clone, Copy)]
enum Check {
    String,
    Bool,
    Number,
    Finite,
    LayoutLength,
    Share,
    MaxLines,
    Min0,
    Gt0,
    ArrayNumbers,
    Enum(&'static [&'static str]),
    Color,
    StickyColor,
    FillOrPaint,
    FillArray,
    StrokeArray,
    ConnectorEnd,
    Position,
    Any,
}

/// The element's own props schema entries, in `packages/design-jsx/src/schema.ts` order.
fn element_fields(runtime: &str) -> Vec<(&'static str, Check)> {
    let placed = || {
        vec![
            ("name", Check::String),
            ("key", Check::Any),
            ("visible", Check::Bool),
            ("opacity", Check::Number),
            ("x", Check::Number),
            ("y", Check::Number),
            ("position", Check::Position),
        ]
    };
    let own = || {
        vec![
            ("name", Check::String),
            ("key", Check::Any),
            ("visible", Check::Bool),
            ("opacity", Check::Number),
        ]
    };
    match runtime {
        "sticky" => {
            let mut fields = vec![
                ("color", Check::StickyColor),
                ("author", Check::String),
                ("authorVisible", Check::Bool),
                ("wide", Check::Bool),
                ("textSize", Check::Enum(TEXT_SIZES)),
                ("typeface", Check::Enum(TYPEFACES)),
                ("scale", Check::Gt0),
            ];
            fields.extend(placed());
            fields
        }
        "shape" => {
            let mut fields = vec![
                ("kind", Check::Enum(SHAPE_KINDS)),
                ("truncate", Check::Bool),
                ("textSize", Check::Enum(TEXT_SIZES)),
                ("typeface", Check::Enum(TYPEFACES)),
            ];
            fields.extend(placed());
            fields.extend([
                ("w", Check::Gt0),
                ("h", Check::Gt0),
                ("rotate", Check::Number),
                ("rounded", Check::Min0),
                ("bg", Check::FillOrPaint),
                ("fills", Check::FillArray),
                ("stroke", Check::Color),
                ("strokeWidth", Check::Gt0),
                ("strokeAlign", Check::Enum(STROKE_ALIGNS)),
                ("strokeDash", Check::ArrayNumbers),
                ("strokes", Check::StrokeArray),
                ("strokeCap", Check::Enum(STROKE_CAPS)),
                ("strokeJoin", Check::Enum(STROKE_JOINS)),
                ("dashPattern", Check::ArrayNumbers),
            ]);
            fields
        }
        "connector" => {
            let mut fields = vec![
                ("from", Check::ConnectorEnd),
                ("to", Check::ConnectorEnd),
                ("fromSide", Check::Enum(CONNECTOR_SIDES)),
                ("toSide", Check::Enum(CONNECTOR_SIDES)),
                ("line", Check::Enum(CONNECTOR_LINES)),
                ("startCap", Check::Enum(STROKE_CAPS)),
                ("endCap", Check::Enum(STROKE_CAPS)),
            ];
            fields.extend(own());
            fields.extend([
                ("stroke", Check::Color),
                ("strokeWidth", Check::Gt0),
                ("dashPattern", Check::ArrayNumbers),
            ]);
            fields
        }
        _ => Vec::new(),
    }
}

const LAYER_FIELDS: [(&str, Check); 16] = [
    ("name", Check::String),
    ("label", Check::String),
    ("opacity", Check::Finite),
    ("rotate", Check::Finite),
    ("rotation", Check::Finite),
    ("rounded", Check::LayoutLength),
    ("cornerRadius", Check::LayoutLength),
    ("borderRadius", Check::LayoutLength),
    ("roundedTL", Check::LayoutLength),
    ("roundedTR", Check::LayoutLength),
    ("roundedBL", Check::LayoutLength),
    ("roundedBR", Check::LayoutLength),
    ("cornerSmoothing", Check::Share),
    ("strokeWidth", Check::LayoutLength),
    ("borderWidth", Check::LayoutLength),
    ("maxLines", Check::MaxLines),
];

fn is_variable(value: &JsValue) -> bool {
    crate::design_vars::variable_handle(value)
        .ok()
        .flatten()
        .is_some()
}

fn quoted(value: &JsValue) -> String {
    match value {
        JsValue::String(units) => format!("\"{}\"", String::from_utf16_lossy(units)),
        JsValue::Undefined => "undefined".to_owned(),
        JsValue::Null => "null".to_owned(),
        JsValue::Bool(flag) => flag.to_string(),
        JsValue::Number(number) => js_json::number_to_string(*number),
        JsValue::Array(_) | JsValue::Object(_) => {
            let json = js_value::to_json(value);
            String::from_utf16_lossy(&js_json::stringify(&json))
        }
        _ => "[…]".to_owned(),
    }
}

fn sticky_color_ok(value: &JsValue) -> bool {
    let JsValue::String(units) = value else {
        return false;
    };
    let text = String::from_utf16_lossy(units);
    const PALETTE: [&str; 10] = [
        "white", "gray", "red", "orange", "yellow", "green", "teal", "blue", "violet", "pink",
    ];
    if PALETTE.contains(&text.as_str()) {
        return true;
    }
    sg_color::try_parse_color(text, None)
        .ok()
        .flatten()
        .is_some()
}

fn color_ok(value: &JsValue) -> bool {
    match value {
        JsValue::String(units) => sg_color::try_parse_color(String::from_utf16_lossy(units), None)
            .ok()
            .flatten()
            .is_some(),
        other => crate::overrides_fills::is_color(other),
    }
}

fn connector_end_ok(value: &JsValue) -> bool {
    if matches!(value, JsValue::String(_)) || crate::refs::layer_ref_of(value).is_some() {
        return true;
    }
    let JsValue::Object(object) = value else {
        return false;
    };
    matches!(object.get("x"), Some(JsValue::Number(_)))
        && matches!(object.get("y"), Some(JsValue::Number(_)))
}

/// The warning `elementPropWarnings` gives when `value` does not fit `check`, or none.
fn check_warning(key: &str, value: &JsValue, check: Check, element: &str) -> Option<String> {
    let source = format!("{key} {} on <{element}> is ignored", quoted(value));
    let invalid = |expected: &str| Some(format!("Invalid {source}; expected {expected}."));
    let unknown = |message: &str| Some(format!("Unknown {source}; {message}."));
    match check {
        Check::String => match value {
            JsValue::String(_) => None,
            _ => invalid("string"),
        },
        Check::Bool => match value {
            JsValue::Bool(_) => None,
            _ => invalid("boolean"),
        },
        Check::Number => match value {
            JsValue::Number(_) => None,
            _ => invalid("number"),
        },
        Check::Finite | Check::LayoutLength | Check::Share => match value {
            JsValue::Number(number) if number.is_finite() => None,
            JsValue::Number(_) => invalid("null"),
            _ => invalid("number"),
        },
        Check::MaxLines => match value {
            JsValue::Number(number) => {
                if !number.is_finite() || number.fract() != 0.0 {
                    invalid("null")
                } else if *number < 1.0 {
                    invalid(">=1")
                } else {
                    None
                }
            }
            _ => invalid("number"),
        },
        Check::Min0 => match value {
            JsValue::Number(number) if *number >= 0.0 => None,
            JsValue::Number(_) => invalid(">=0"),
            _ => invalid("number"),
        },
        Check::Gt0 => match value {
            JsValue::Number(number) if *number > 0.0 => None,
            JsValue::Number(_) => invalid(">0"),
            _ => invalid("number"),
        },
        Check::ArrayNumbers => match value {
            JsValue::Array(items) => {
                if items.iter().all(|item| matches!(item, JsValue::Number(_))) {
                    None
                } else {
                    invalid("number")
                }
            }
            _ => invalid("Array"),
        },
        Check::Enum(names) => match value {
            JsValue::String(_) => {
                if enum_parses(names, value) {
                    None
                } else {
                    unknown(&format!("expected {}", names.join(", ")))
                }
            }
            _ => invalid("string"),
        },
        Check::Color => {
            if color_ok(value) {
                None
            } else {
                invalid("a colour")
            }
        }
        Check::StickyColor => match value {
            JsValue::String(_) => {
                if sticky_color_ok(value) {
                    None
                } else {
                    unknown(
                        "expected white, gray, red, orange, yellow, green, teal, blue, violet, pink, or a colour",
                    )
                }
            }
            _ => invalid("string"),
        },
        Check::FillOrPaint => {
            if crate::overrides_fills::is_fill_value(value) {
                None
            } else {
                invalid("a colour or a paint")
            }
        }
        Check::FillArray => match value {
            JsValue::Array(items) => {
                if items.iter().all(crate::overrides_fills::is_fill_value) {
                    None
                } else {
                    invalid("a colour or a paint")
                }
            }
            _ => invalid("Array"),
        },
        Check::StrokeArray => match value {
            JsValue::Array(items) => {
                if items.iter().all(crate::overrides::is_stroke_value) {
                    None
                } else {
                    invalid("a stroke")
                }
            }
            _ => invalid("Array"),
        },
        Check::ConnectorEnd => {
            if connector_end_ok(value) {
                None
            } else {
                invalid("a layer name, a ref(), or { x, y }")
            }
        }
        Check::Position => match value {
            JsValue::String(units) if units.iter().copied().eq("absolute".encode_utf16()) => None,
            _ => invalid("\"absolute\""),
        },
        Check::Any => None,
    }
}

fn element_prop_warnings(fields: &[(&str, Check)], props: &JsObject, element: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    for (key, check) in fields {
        let Some(value) = props.get(*key) else {
            continue;
        };
        if matches!(value, JsValue::Undefined) || is_variable(value) {
            continue;
        }
        if let Some(warning) = check_warning(key, value, *check, element) {
            warnings.push(warning);
        }
    }
    warnings
}

fn value_text(value: &JsValue) -> String {
    match value {
        JsValue::String(units) => format!("\"{}\"", String::from_utf16_lossy(units)),
        other => js_value::ops::to_js_string(other)
            .map(|units| String::from_utf16_lossy(&units))
            .unwrap_or_default(),
    }
}

fn value_kind_warning(key: &str, value: &JsValue, element: &str, kind: &str) -> Option<String> {
    if kind == "svg" {
        return None;
    }
    if matches!(key, "w" | "h") {
        let readable = is_variable(value)
            || matches!(value, JsValue::Number(_))
            || matches!(value, JsValue::String(units) if {
                let text = String::from_utf16_lossy(units);
                text == "hug" || text == "fill"
            });
        if !readable {
            return Some(format!(
                "Invalid {key} {} on <{element}> is ignored; expected a number, \"hug\", or \"fill\".",
                value_text(value)
            ));
        }
    }
    if matches!(key, "bg" | "fill" | "stroke") {
        let unreadable = match value {
            JsValue::String(units) => {
                sg_color::try_parse_color(String::from_utf16_lossy(units), None)
                    .ok()
                    .flatten()
                    .is_none()
            }
            _ => false,
        };
        if unreadable {
            return Some(format!(
                "Invalid {key} {} on <{element}> is ignored; expected a colour or a paint.",
                value_text(value)
            ));
        }
    }
    None
}

fn display_element(runtime: &str) -> &str {
    match runtime {
        "text-span" => "Span",
        "text-paragraph" => "Paragraph",
        other => other,
    }
}

fn collect(graph: &Graph, tree: &TreeNode, warnings: &mut Vec<String>) -> Result<(), String> {
    let runtime = tree.kind.as_str();
    let element = display_element(runtime);
    let props = match &tree.props {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    let supported_names = supported(runtime);
    let has_supported = |key: &str| supported_names.contains(&key);

    if runtime == "instance"
        && let Ok(found) = crate::components::component_reference_warnings(graph, &tree.props)
    {
        for warning in found {
            if let JsValue::String(units) = warning {
                warnings.push(String::from_utf16_lossy(&units));
            }
        }
    }
    let properties: Vec<String> = if runtime == "instance" {
        crate::renderer::component_prop_names_for_props(graph, &tree.props)
            .into_iter()
            .map(|name| String::from_utf16_lossy(&name.0))
            .collect()
    } else {
        Vec::new()
    };
    let fields = element_fields(runtime);
    if !fields.is_empty() {
        warnings.extend(element_prop_warnings(&fields, &props, element));
    }
    let normalized = crate::props_overrides::normalize_style_props(&tree.props)?;
    let normalized_object = match &normalized {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    let mut layer_props = JsObject::new();
    for (key, value) in normalized_object.iter() {
        let key_text = String::from_utf16_lossy(key);
        if !has_supported(&key_text) {
            continue;
        }
        if runtime != "svg" && fields.iter().any(|(field, _)| *field == key_text) {
            continue;
        }
        layer_props.insert(&key_text, value.clone());
    }
    let layer_fields: Vec<(&str, Check)> = if runtime == "svg" {
        vec![("label", Check::String)]
    } else {
        LAYER_FIELDS.to_vec()
    };
    warnings.extend(element_prop_warnings(&layer_fields, &layer_props, element));

    for (key, value) in props.iter() {
        let key_text = String::from_utf16_lossy(key);
        if !has_supported(&key_text) && !properties.contains(&key_text) {
            warnings.push(format!(
                "Unsupported prop \"{key_text}\" on <{element}> is ignored."
            ));
            continue;
        }
        if fields.iter().any(|(field, _)| *field == key_text) {
            continue;
        }
        if let Some(warning) = value_kind_warning(&key_text, value, element, runtime) {
            warnings.push(warning);
            continue;
        }
        if let Some(names) = enum_prop(&key_text)
            && let JsValue::String(units) = value
            && !enum_parses(names, value)
        {
            warnings.push(format!(
                "Unknown {key_text} \"{}\" on <{element}> is ignored; expected {}.",
                String::from_utf16_lossy(units),
                names.join(", ")
            ));
        }
    }

    if runtime == "svg" {
        return Ok(());
    }
    for child in &tree.children {
        if let TreeChild::Node(child) = child {
            collect(graph, child, warnings)?;
        }
    }
    Ok(())
}

/// `unsupportedPropWarnings(graph, tree)`: prop warnings in tree order.
///
/// # Errors
/// A read of a prop fails.
pub fn unsupported_prop_warnings(graph: &Graph, tree: &TreeNode) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    collect(graph, tree, &mut warnings)?;
    Ok(warnings)
}
