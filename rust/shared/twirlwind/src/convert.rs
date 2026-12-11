//! `convert/index.ts`: one declaration to its Tailwind utility classes.

use sg_css::vp;

use crate::{
    ARBITRARY_PREFIXES, Converted, DROP_SHADOW_VALUES, Declaration, EXACT_UTILITIES, HEX_TO_TOKEN,
    Kind2, PERCENTAGE_FILTERS, Resolved, SHADOW_VALUES, SPACING_PROPERTIES, THEME_UTILITIES,
    VALUE_ALIASES, VAR_PREFIXES, canonical, comma_list, dimension, function_arguments,
    function_call, function_list, integer, integer_units, is_integer, js_round, js_trim,
    lookup_flat, lookup_nested, number, space_list, stringify_nodes, text, value_nodes,
    variable_reference,
};

/// One class, or several, before the declaration's fields are attached.
enum Classes {
    One(String),
    Many(Vec<String>),
}

pub(crate) fn convert_declaration(
    declaration: &Declaration,
    options: &Resolved,
) -> Option<Vec<Converted>> {
    let property = declaration.property.as_str();
    if let Some(class) = lookup_nested(EXACT_UTILITIES, property, declaration.value.as_str()) {
        return Some(exact(&[class.to_owned()], declaration));
    }
    let lower = declaration.value.to_lowercase();
    if let Some(class) = lookup_nested(VALUE_ALIASES, property, &lower) {
        return Some(exact(&[class.to_owned()], declaration));
    }
    let lines = integer(&declaration.value);
    if (property == "-webkit-line-clamp" || property == "line-clamp")
        && lines.is_some_and(|lines| lines >= 0.0)
    {
        return Some(exact(
            &[format!("line-clamp-{}", lines.unwrap_or_default())],
            declaration,
        ));
    }
    if (property == "-webkit-line-clamp" || property == "line-clamp") && declaration.value == "none"
    {
        return Some(exact(&["line-clamp-none".to_owned()], declaration));
    }
    if let Some(class) = convert_content(declaration) {
        return Some(exact(&[class], declaration));
    }
    if property == "z-index"
        && let Some(z) = integer(&declaration.value)
    {
        return Some(exact(&[signed("z", z)], declaration));
    }
    if let Some(classes) = convert_numeric_utility(declaration) {
        return Some(exact_classes(&classes, declaration));
    }
    if let Some(class) = convert_border_width(declaration) {
        return Some(exact(&[class], declaration));
    }
    if let Some(class) = convert_opacity(declaration) {
        return Some(exact(&[class], declaration));
    }
    if let Some(class) = convert_spacing_like(declaration, options) {
        return Some(exact(&[class], declaration));
    }
    if let Some(class) = convert_color(declaration, options) {
        return Some(exact(&[class], declaration));
    }
    if let Some(classes) = convert_transform(declaration, options) {
        return Some(exact_classes(&classes, declaration));
    }
    if let Some(classes) = convert_snap_type(declaration) {
        return Some(exact_classes(&classes, declaration));
    }
    if let Some(classes) = convert_filter(declaration) {
        return Some(exact_classes(&classes, declaration));
    }
    if let Some(class) = convert_shadow(declaration) {
        return Some(exact(&[class], declaration));
    }
    if let Some(classes) = convert_gradient(declaration, options) {
        return Some(exact_classes(&classes, declaration));
    }
    if let Some(class) = convert_theme_variable(declaration, options) {
        return Some(exact(&[class], declaration));
    }
    if let Some(class) = convert_var_reference(declaration) {
        return Some(exact(&[class], declaration));
    }
    if let Some(prefix) = lookup_flat(ARBITRARY_PREFIXES, property)
        && options.allow_arbitrary_values
    {
        return Some(vec![converted(
            declaration,
            arbitrary_value(prefix, &declaration.value),
            Kind2::Arbitrary,
        )]);
    }
    if options.allow_arbitrary_properties {
        return Some(vec![converted(
            declaration,
            arbitrary_property(property, &declaration.value),
            Kind2::Arbitrary,
        )]);
    }
    None
}

fn converted(declaration: &Declaration, class_name: String, kind: Kind2) -> Converted {
    let important = if declaration.important { "!" } else { "" };
    let variants = if declaration.variants.is_empty() {
        String::new()
    } else {
        format!("{}:", declaration.variants.join(":"))
    };
    Converted {
        property: declaration.property.clone(),
        value: declaration.value.clone(),
        important: declaration.important,
        variants: declaration.variants.clone(),
        class_name: format!("{important}{variants}{class_name}"),
        kind,
    }
}

fn exact(class_names: &[String], declaration: &Declaration) -> Vec<Converted> {
    class_names
        .iter()
        .map(|class| converted(declaration, class.clone(), Kind2::Exact))
        .collect()
}

fn exact_classes(classes: &Classes, declaration: &Declaration) -> Vec<Converted> {
    match classes {
        Classes::One(class) => exact(std::slice::from_ref(class), declaration),
        Classes::Many(classes) => exact(classes, declaration),
    }
}

fn classes_or_one(mut classes: Vec<String>) -> Option<Classes> {
    if classes.len() == 1 {
        classes.pop().map(Classes::One)
    } else {
        Some(Classes::Many(classes))
    }
}

// ---- primitives.ts --------------------------------------------------------------------------

/// A length as a multiple of Tailwind's `--spacing` (0.25rem): `16px` and `1rem` are `4`.
fn spacing_token(value: &str, options: &Resolved) -> Option<String> {
    let length = dimension(value)?;
    let negative = length.number < 0.0;
    let absolute = length.number.abs();
    if absolute == 0.0 && (length.unit.is_empty() || length.unit == "px" || length.unit == "rem") {
        return Some("0".to_owned());
    }
    if absolute == 1.0 && length.unit == "px" {
        return Some(if negative { "-px" } else { "px" }.to_owned());
    }
    let rem = match length.unit.as_str() {
        "rem" => absolute,
        "px" => absolute / 16.0,
        _ => return None,
    };
    let token = rem / 0.25;
    if !token.is_finite() {
        return None;
    }
    let integer_token = js_round(token);
    if (token - integer_token).abs() < 1e-6 {
        return Some(if negative {
            format!("-{}", number(integer_token))
        } else {
            number(integer_token)
        });
    }
    if options.numeric_multipliers != crate::Multipliers::All {
        return None;
    }
    let quarter = js_round(token * 4.0) / 4.0;
    if (token - quarter).abs() > 1e-6 {
        return None;
    }
    Some(if negative {
        format!("-{}", number(quarter))
    } else {
        number(quarter)
    })
}

/// `-z-10` for `-10`: Tailwind puts the sign before the utility.
fn signed(prefix: &str, value: f64) -> String {
    if value < 0.0 {
        format!("-{prefix}-{}", number(-value))
    } else {
        format!("{prefix}-{}", number(value))
    }
}

// ---- spacing, numeric utilities --------------------------------------------------------------

fn convert_spacing_like(declaration: &Declaration, options: &Resolved) -> Option<String> {
    if !SPACING_PROPERTIES.contains(&declaration.property.as_str()) {
        return None;
    }
    let prefix = lookup_flat(ARBITRARY_PREFIXES, &declaration.property)?;
    let token = spacing_token(&declaration.value, options)?;
    Some(match token.strip_prefix('-') {
        Some(rest) => format!("-{prefix}-{rest}"),
        None => format!("{prefix}-{token}"),
    })
}

fn convert_numeric_utility(declaration: &Declaration) -> Option<Classes> {
    let property = declaration.property.as_str();
    let count = integer(&declaration.value);
    if property == "tab-size" && count.is_some_and(|count| count >= 0.0) {
        return Some(Classes::One(format!("tab-{}", number(count?))));
    }
    if property == "zoom" {
        let zoom = dimension(&declaration.value);
        let percent = match zoom {
            Some(zoom) if zoom.unit == "%" => Some(zoom.number),
            Some(zoom) if zoom.unit.is_empty() => Some(zoom.number * 100.0),
            _ => None,
        };
        if let Some(percent) = percent
            && percent > 0.0
            && is_integer(percent)
        {
            return Some(Classes::One(format!("zoom-{}", number(percent))));
        }
    }
    if property == "order"
        && let Some(count) = count
    {
        return Some(Classes::One(signed("order", count)));
    }
    if (property == "column-count" || property == "columns")
        && count.is_some_and(|count| count > 0.0)
    {
        return Some(Classes::One(format!("columns-{}", number(count?))));
    }
    if let Some(class) = convert_aspect_ratio(declaration) {
        return Some(Classes::One(class));
    }
    if let Some(class) = convert_grid_line(declaration) {
        return Some(Classes::One(class));
    }
    if let Some(class) = convert_grid_placement(declaration) {
        return Some(Classes::One(class));
    }
    if let Some(class) = convert_grid_template(declaration) {
        return Some(Classes::One(class));
    }
    if property == "flex-grow" && (count == Some(0.0) || count == Some(1.0)) {
        return Some(Classes::One(
            if count == Some(1.0) { "grow" } else { "grow-0" }.to_owned(),
        ));
    }
    if property == "flex-shrink" && (count == Some(0.0) || count == Some(1.0)) {
        return Some(Classes::One(
            if count == Some(1.0) {
                "shrink"
            } else {
                "shrink-0"
            }
            .to_owned(),
        ));
    }
    if property == "stroke-width" && count.is_some_and(|count| count >= 0.0) {
        return Some(Classes::One(format!("stroke-{}", number(count?))));
    }
    if property == "transition-duration"
        && let Some(milliseconds) = milliseconds_value(&declaration.value)
    {
        return Some(Classes::One(format!("duration-{}", number(milliseconds))));
    }
    if property == "transition-delay"
        && let Some(milliseconds) = milliseconds_value(&declaration.value)
    {
        return Some(Classes::One(format!("delay-{}", number(milliseconds))));
    }
    None
}

fn convert_aspect_ratio(declaration: &Declaration) -> Option<String> {
    if declaration.property != "aspect-ratio" {
        return None;
    }
    let nodes = value_nodes(&declaration.value);
    if nodes.len() != 3 {
        return None;
    }
    let slash = &nodes[1];
    if slash.kind != vp::Kind::Div || text(&slash.value) != "/" {
        return None;
    }
    let w = integer(&stringify_nodes(std::slice::from_ref(&nodes[0])))?;
    let h = integer(&stringify_nodes(std::slice::from_ref(&nodes[2])))?;
    if w == 0.0 || h == 0.0 || w < 0.0 || h < 0.0 {
        return None;
    }
    if w == h {
        return Some("aspect-square".to_owned());
    }
    if w == 16.0 && h == 9.0 {
        return Some("aspect-video".to_owned());
    }
    Some(format!("aspect-{}/{}", number(w), number(h)))
}

fn convert_grid_line(declaration: &Declaration) -> Option<String> {
    let prefix = match declaration.property.as_str() {
        "grid-column-start" => "col-start",
        "grid-column-end" => "col-end",
        "grid-row-start" => "row-start",
        "grid-row-end" => "row-end",
        _ => return None,
    };
    integer(&declaration.value).map(|line| signed(prefix, line))
}

fn convert_grid_placement(declaration: &Declaration) -> Option<String> {
    let prefix = match declaration.property.as_str() {
        "grid-column" => "col-span",
        "grid-row" => "row-span",
        _ => return None,
    };
    let value = declaration.value.replace('/', ",");
    let parts = comma_list(&value);
    if parts.len() != 2 {
        return None;
    }
    let (start, end) = (parts[0].clone(), parts[1].clone());
    if start.is_empty() || end.is_empty() {
        return None;
    }
    if integer(&start) == Some(1.0) && integer(&end) == Some(-1.0) {
        return Some(format!("{prefix}-full"));
    }
    let span = |part: &str| -> Option<f64> {
        let parts = space_list(part)?;
        if parts.len() != 2 {
            return None;
        }
        (parts[0] == "span").then(|| integer(&parts[1])).flatten()
    };
    let count = span(&start)?;
    (count > 0.0 && span(&end) == Some(count)).then(|| format!("{prefix}-{}", number(count)))
}

fn convert_grid_template(declaration: &Declaration) -> Option<String> {
    let prefix = match declaration.property.as_str() {
        "grid-template-columns" => "grid-cols",
        "grid-template-rows" => "grid-rows",
        _ => return None,
    };
    let call = function_call(&declaration.value)?;
    if text(&call.value).to_lowercase() != "repeat" {
        return None;
    }
    let parts = comma_list(&function_arguments(&call));
    if parts.len() != 2 {
        return None;
    }
    let (count, track) = (parts[0].clone(), parts[1].clone());
    if track.is_empty() || canonical(&track) != "minmax(0,1fr)" {
        return None;
    }
    let columns = integer(&count)?;
    (columns > 0.0).then(|| format!("{prefix}-{}", number(columns)))
}

fn milliseconds_value(value: &str) -> Option<f64> {
    let time = dimension(value)?;
    let milliseconds = match time.unit.as_str() {
        "ms" => time.number,
        "s" => time.number * 1e3,
        _ => return None,
    };
    is_integer(milliseconds).then_some(milliseconds)
}

fn convert_border_width(declaration: &Declaration) -> Option<String> {
    let prefix = match declaration.property.as_str() {
        "border-width" => "border",
        "border-top-width" => "border-t",
        "border-right-width" => "border-r",
        "border-bottom-width" => "border-b",
        "border-left-width" => "border-l",
        "border-inline-start-width" => "border-s",
        "border-inline-end-width" => "border-e",
        "border-inline-width" => "border-x",
        "border-block-width" => "border-y",
        _ => return None,
    };
    let width = dimension(&declaration.value)?;
    if width.unit != "px" && !(width.unit.is_empty() && width.number == 0.0) {
        return None;
    }
    if width.number == 1.0 {
        return Some(prefix.to_owned());
    }
    if width.number == 0.0 {
        return Some(format!("{prefix}-0"));
    }
    [2.0, 4.0, 8.0]
        .contains(&width.number)
        .then(|| format!("{prefix}-{}", number(width.number)))
}

fn convert_opacity(declaration: &Declaration) -> Option<String> {
    if declaration.property != "opacity" {
        return None;
    }
    let opacity = dimension(&declaration.value)?;
    let percent = match opacity.unit.as_str() {
        "%" => opacity.number,
        "" => opacity.number * 100.0,
        _ => return None,
    };
    if !(0.0..=100.0).contains(&percent) {
        return None;
    }
    let rounded = js_round(percent * 1e6) / 1e6;
    is_integer(rounded).then(|| format!("opacity-{}", number(rounded)))
}

// ---- colors ---------------------------------------------------------------------------------

fn color_prefix(property: &str) -> Option<&'static str> {
    Some(match property {
        "color" => "text",
        "fill" => "fill",
        "stroke" => "stroke",
        "background-color" => "bg",
        "border-color" => "border",
        "border-top-color" => "border-t",
        "border-right-color" => "border-r",
        "border-bottom-color" => "border-b",
        "border-left-color" => "border-l",
        "border-inline-start-color" => "border-s",
        "border-inline-end-color" => "border-e",
        "border-inline-color" => "border-x",
        "border-block-color" => "border-y",
        "outline-color" => "outline",
        "text-decoration-color" => "decoration",
        "caret-color" => "caret",
        "accent-color" => "accent",
        _ => return None,
    })
}

const COLOR_KEYWORDS: [(&str, &str); 3] = [
    ("inherit", "inherit"),
    ("transparent", "transparent"),
    ("currentcolor", "current"),
];

fn color_keyword(normalized: &str) -> Option<&'static str> {
    COLOR_KEYWORDS
        .iter()
        .find(|(key, _)| *key == normalized)
        .map(|(_, value)| *value)
}

fn convert_color(declaration: &Declaration, options: &Resolved) -> Option<String> {
    let prefix = color_prefix(&declaration.property)?;
    if options.color_match == crate::ColorMatch::None {
        return None;
    }
    let normalized = normalize_color(&declaration.value);
    if let Some(keyword) = color_keyword(&normalized) {
        return Some(format!("{prefix}-{keyword}"));
    }
    if let Some(token) = lookup_flat(HEX_TO_TOKEN, &normalized) {
        return Some(format!("{prefix}-{token}"));
    }
    if let Some((token, _)) = options
        .colors
        .iter()
        .find(|(_, color)| normalize_color(color) == normalized)
    {
        return Some(format!("{prefix}-{token}"));
    }
    parse_color_with_opacity(&normalized, options).map(|token| format!("{prefix}-{token}"))
}

struct SplitAlpha {
    name: String,
    base: String,
    alpha: Option<f64>,
}

/// A color function's channels and its alpha after `/` or a fourth comma argument.
fn split_alpha(value: &str) -> Option<SplitAlpha> {
    let call = function_call(value)?;
    let is_divider = |node: &crate::vp::Node, divider: &str| {
        node.kind == vp::Kind::Div && text(&node.value) == divider
    };
    let slash = call.nodes.iter().position(|node| is_divider(node, "/"));
    let commas: Vec<usize> = call
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| is_divider(node, ","))
        .map(|(index, _)| index)
        .collect();
    let split = slash.or_else(|| (commas.len() == 3).then(|| commas[2]));
    let (channels, alpha_nodes) = match split {
        Some(split) => (&call.nodes[..split], &call.nodes[split + 1..]),
        None => (&call.nodes[..], &[][..]),
    };
    let alpha = if alpha_nodes.is_empty() {
        None
    } else {
        dimension(&stringify_nodes(alpha_nodes))
    };
    if !alpha_nodes.is_empty()
        && (alpha.is_none()
            || !alpha
                .as_ref()
                .is_some_and(|alpha| alpha.unit.is_empty() || alpha.unit == "%"))
    {
        return None;
    }
    Some(SplitAlpha {
        name: text(&call.value).to_lowercase(),
        base: stringify_nodes(channels),
        alpha: alpha.map(|alpha| {
            if alpha.unit == "%" {
                alpha.number / 100.0
            } else {
                alpha.number
            }
        }),
    })
}

struct Rgb {
    r: f64,
    g: f64,
    b: f64,
    alpha: Option<f64>,
}

fn parse_rgb(value: &str) -> Option<Rgb> {
    let split = split_alpha(value)?;
    if split.name != "rgb" && split.name != "rgba" {
        return None;
    }
    let channels: Vec<Option<f64>> = value_nodes(&split.base)
        .into_iter()
        .filter(|node| node.kind == vp::Kind::Word)
        .map(|node| integer_units(&node.value))
        .collect();
    if channels.len() != 3 {
        return None;
    }
    let (Some(r), Some(g), Some(b)) = (channels[0], channels[1], channels[2]) else {
        return None;
    };
    Some(Rgb {
        r,
        g,
        b,
        alpha: split.alpha,
    })
}

/// `rgb(…/0.5)` or `oklch(…/50%)` of a theme color is that color with an opacity modifier.
fn parse_color_with_opacity(value: &str, options: &Resolved) -> Option<String> {
    let split = split_alpha(value)?;
    let alpha = split.alpha?;
    let rgb = parse_rgb(value);
    let base = match &rgb {
        Some(rgb) => hex(rgb),
        None => canonical(&format!("{}({})", split.name, split.base)),
    };
    let token = options
        .colors
        .iter()
        .find(|(_, color)| normalize_color(color) == base)
        .map(|(token, _)| token)?;
    let opacity = alpha * 100.0;
    let rounded = js_round(opacity * 1e6) / 1e6;
    if !is_integer(rounded) {
        return None;
    }
    Some(format!("{token}/{}", number(js_round(opacity))))
}

fn normalize_color(value: &str) -> String {
    let normalized = canonical(value);
    if normalized == "white" {
        return "#ffffff".to_owned();
    }
    if normalized == "black" {
        return "#000000".to_owned();
    }
    if normalized == "transparent" {
        return "transparent".to_owned();
    }
    if normalized == "currentcolor" {
        return "currentcolor".to_owned();
    }
    if let Some(rgb) = parse_rgb(&normalized)
        && rgb.alpha.is_none()
    {
        return hex(&rgb);
    }
    normalized
}

fn hex(rgb: &Rgb) -> String {
    format!("#{}{}{}", to_hex(rgb.r), to_hex(rgb.g), to_hex(rgb.b))
}

fn to_hex(value: f64) -> String {
    let clamped = js_round(value).clamp(0.0, 255.0);
    format!("{:02x}", clamped as u32)
}

// ---- transform, filter, shadow ---------------------------------------------------------------

fn angle_class(prefix: &str, value: &str) -> Option<String> {
    let angle = dimension(value)?;
    if angle.unit != "deg" {
        return None;
    }
    let absolute = angle.number.abs();
    let token = if is_integer(absolute) {
        number(absolute)
    } else {
        format!("[{}deg]", number(absolute))
    };
    Some(if angle.number < 0.0 {
        format!("-{prefix}-{token}")
    } else {
        format!("{prefix}-{token}")
    })
}

fn scale_class(value: &str, prefix: &str) -> Option<String> {
    let scale = dimension(value)?;
    if !scale.unit.is_empty() && scale.unit != "%" {
        return None;
    }
    let percent = if scale.unit == "%" {
        scale.number
    } else {
        scale.number * 100.0
    };
    let rounded = js_round(percent * 1e6) / 1e6;
    if !is_integer(rounded) {
        return Some(arbitrary_value(prefix, value));
    }
    Some(if rounded < 0.0 {
        format!("-{prefix}-{}", number(rounded.abs()))
    } else {
        format!("{prefix}-{}", number(rounded))
    })
}

fn translate_axis_class(prefix: &str, value: &str, options: &Resolved) -> Option<String> {
    let token = spacing_token(value, options)?;
    Some(match token.strip_prefix('-') {
        Some(rest) => format!("-{prefix}-{rest}"),
        None => format!("{prefix}-{token}"),
    })
}

fn translate_class(value: &str, options: &Resolved) -> Option<String> {
    let parts = space_list(value)?;
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let x = parts[0].clone();
    if x.is_empty() {
        return None;
    }
    let y = parts.get(1).cloned().unwrap_or_else(|| x.clone());
    if y != x {
        return None;
    }
    translate_axis_class("translate", &x, options)
}

fn percentage_filter_class(prefix: &str, raw: &str) -> Option<String> {
    let amount = dimension(raw)?;
    if !amount.unit.is_empty() && amount.unit != "%" {
        return None;
    }
    let value = if amount.unit == "%" {
        amount.number
    } else {
        amount.number * 100.0
    };
    if !is_integer(js_round(value * 1e6) / 1e6) {
        return Some(arbitrary_value(prefix, raw));
    }
    let percent = js_round(value);
    if percent == 100.0
        && (prefix.ends_with("grayscale")
            || prefix.ends_with("invert")
            || prefix.ends_with("sepia"))
    {
        return Some(prefix.to_owned());
    }
    Some(format!("{prefix}-{}", number(percent)))
}

fn filter_class(call: &crate::vp::Node, prefix: &str) -> Option<String> {
    let name = text(&call.value).to_lowercase();
    let argument = function_arguments(call);
    if name == "blur" {
        return Some(if argument == "8px" {
            format!("{prefix}blur")
        } else {
            arbitrary_value(&format!("{prefix}blur"), &argument)
        });
    }
    if PERCENTAGE_FILTERS.iter().any(|filter| *filter == name) {
        return percentage_filter_class(&format!("{prefix}{name}"), &argument);
    }
    if name == "hue-rotate" {
        return angle_class(&format!("{prefix}hue-rotate"), &argument);
    }
    if name == "opacity" && prefix == "backdrop-" {
        return percentage_filter_class("backdrop-opacity", &argument);
    }
    if name == "drop-shadow" && prefix.is_empty() {
        return lookup_flat(DROP_SHADOW_VALUES, &canonical(&argument)).map(str::to_owned);
    }
    None
}

fn convert_filter(declaration: &Declaration) -> Option<Classes> {
    let prefix = match declaration.property.as_str() {
        "filter" => "",
        "backdrop-filter" => "backdrop-",
        _ => return None,
    };
    let calls = function_list(&declaration.value)?;
    let classes: Option<Vec<String>> = calls
        .iter()
        .map(|call| filter_class(call, prefix))
        .collect();
    classes_or_one(classes?)
}

fn convert_shadow(declaration: &Declaration) -> Option<String> {
    (declaration.property == "box-shadow")
        .then(|| lookup_flat(SHADOW_VALUES, &canonical(&declaration.value)))
        .flatten()
        .map(str::to_owned)
}

fn convert_transform(declaration: &Declaration, options: &Resolved) -> Option<Classes> {
    let property = declaration.property.as_str();
    let value = declaration.value.as_str();
    if let Some(class) = match property {
        "rotate" => angle_class("rotate", value),
        "scale" => scale_class(value, "scale"),
        "scale-x" => scale_class(value, "scale-x"),
        "scale-y" => scale_class(value, "scale-y"),
        "scale-z" => scale_class(value, "scale-z"),
        "skew" => angle_class("skew", value),
        "skew-x" => angle_class("skew-x", value),
        "skew-y" => angle_class("skew-y", value),
        "translate" => translate_class(value, options),
        "translate-x" => translate_axis_class("translate-x", value, options),
        "translate-y" => translate_axis_class("translate-y", value, options),
        "translate-z" => translate_axis_class("translate-z", value, options),
        _ => None,
    } {
        return Some(Classes::One(class));
    }
    if property == "transform" {
        return transform_class_multi(value, options);
    }
    None
}

/// Tailwind applies `translate`, `rotate` and `scale` as their own properties, in that order,
/// then `transform` with rotations about each axis and skews. A transform list converts only when
/// its functions already appear in that order, each step once.
fn transform_class_multi(value: &str, options: &Resolved) -> Option<Classes> {
    let calls = function_list(value)?;
    let mut classes = Vec::new();
    let mut previous: i64 = -1;
    for call in calls {
        let name = text(&call.value).to_lowercase();
        let step = match name.as_str() {
            "translatex" => 0,
            "translatey" => 1,
            "translatez" => 2,
            "rotate" => 3,
            "scale" => 4,
            "scalex" => 5,
            "scaley" => 6,
            "scalez" => 7,
            "rotatex" => 8,
            "rotatey" => 9,
            "rotatez" => 10,
            "skewx" => 11,
            "skewy" => 12,
            _ => return None,
        };
        if step <= previous {
            return None;
        }
        let arguments = function_arguments(&call);
        let class = match name.as_str() {
            "translatex" => translate_axis_class("translate-x", &arguments, options),
            "translatey" => translate_axis_class("translate-y", &arguments, options),
            "translatez" => translate_axis_class("translate-z", &arguments, options),
            "rotate" => angle_class("rotate", &arguments),
            "scale" => scale_class(&arguments, "scale"),
            "scalex" => scale_class(&arguments, "scale-x"),
            "scaley" => scale_class(&arguments, "scale-y"),
            "scalez" => scale_class(&arguments, "scale-z"),
            "rotatex" => angle_class("rotate-x", &arguments),
            "rotatey" => angle_class("rotate-y", &arguments),
            "rotatez" => angle_class("rotate-z", &arguments),
            "skewx" => angle_class("skew-x", &arguments),
            "skewy" => angle_class("skew-y", &arguments),
            _ => return None,
        }?;
        classes.push(class);
        previous = step;
    }
    classes_or_one(classes)
}

fn convert_snap_type(declaration: &Declaration) -> Option<Classes> {
    if declaration.property != "scroll-snap-type" {
        return None;
    }
    if declaration.value == "none" {
        return Some(Classes::One("snap-none".to_owned()));
    }
    let parts = space_list(&declaration.value.to_lowercase())?;
    if parts.len() != 2 {
        return None;
    }
    let axis = match parts[0].as_str() {
        "x" => "snap-x",
        "y" => "snap-y",
        "both" => "snap-both",
        "block" => "snap-y",
        "inline" => "snap-x",
        _ => return None,
    };
    let strict = match parts[1].as_str() {
        "mandatory" => "snap-mandatory",
        "proximity" => "snap-proximity",
        _ => return None,
    };
    Some(Classes::Many(vec![axis.to_owned(), strict.to_owned()]))
}

fn convert_content(declaration: &Declaration) -> Option<String> {
    if declaration.property != "content" {
        return None;
    }
    if declaration.value == "none" {
        return Some("content-none".to_owned());
    }
    let nodes = value_nodes(&declaration.value);
    let [node] = nodes.as_slice() else {
        return None;
    };
    if node.kind != vp::Kind::Str || node.value.is_empty() {
        return None;
    }
    let value = text(&node.value);
    if value
        .chars()
        .any(|c| c.is_whitespace() || c == '_' || c == ']' || c == '\\')
    {
        return None;
    }
    Some(format!("content-['{}']", value.replace('\'', "\\'")))
}

// ---- theme variables ------------------------------------------------------------------------

fn convert_theme_variable(declaration: &Declaration, options: &Resolved) -> Option<String> {
    let name = variable_reference(&declaration.value)?;
    if !options.variables.contains(&name) {
        return None;
    }
    let utility = THEME_UTILITIES
        .iter()
        .find(|(property, _)| *property == declaration.property)
        .map(|(_, utility)| utility)?;
    let (namespace, key) = crate::parse_theme_variable(&name)?;
    if namespace != utility.namespace {
        return None;
    }
    Some(format!("{}-{key}", utility.prefix))
}

fn convert_var_reference(declaration: &Declaration) -> Option<String> {
    let name = variable_reference(&declaration.value)?;
    let prefix = lookup_flat(VAR_PREFIXES, &declaration.property)?;
    Some(format!("{prefix}-({name})"))
}

// ---- gradients ------------------------------------------------------------------------------

fn gradient_direction(direction: &str) -> Option<String> {
    let class = match canonical(direction).as_str() {
        "to right" => "bg-linear-to-r",
        "to left" => "bg-linear-to-l",
        "to top" => "bg-linear-to-t",
        "to bottom" => "bg-linear-to-b",
        "to top right" => "bg-linear-to-tr",
        "to top left" => "bg-linear-to-tl",
        "to bottom right" => "bg-linear-to-br",
        "to bottom left" => "bg-linear-to-bl",
        _ => {
            let angle = dimension(direction)?;
            if angle.unit == "deg" && is_integer(angle.number) && angle.number >= 0.0 {
                return Some(format!("bg-linear-{}", number(angle.number)));
            }
            return None;
        }
    };
    Some(class.to_owned())
}

fn match_gradient_color(stop: &str, prefix: &str, options: &Resolved) -> Option<String> {
    let color = js_trim(stop);
    let normalized = normalize_color(color);
    if let Some(keyword) = color_keyword(&normalized) {
        return Some(format!("{prefix}-{keyword}"));
    }
    if let Some(token) = lookup_flat(HEX_TO_TOKEN, &normalized) {
        return Some(format!("{prefix}-{token}"));
    }
    if let Some((token, _)) = options
        .colors
        .iter()
        .find(|(_, value)| normalize_color(value) == normalized)
    {
        return Some(format!("{prefix}-{token}"));
    }
    Some(arbitrary_value(prefix, color))
}

fn convert_gradient(declaration: &Declaration, options: &Resolved) -> Option<Classes> {
    if declaration.property != "background-image" && declaration.property != "background" {
        return None;
    }
    let call = function_call(&declaration.value)?;
    if text(&call.value).to_lowercase() != "linear-gradient" {
        return None;
    }
    let parts = comma_list(&function_arguments(&call));
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let direction = gradient_direction(&parts[0])?;
    let stops = &parts[1..];
    let prefixes: Vec<&str> = if stops.len() == 3 {
        vec!["from", "via", "to"]
    } else {
        vec!["from", "to"]
    };
    let mut classes = vec![direction];
    for (index, stop) in stops.iter().enumerate() {
        let places = space_list(stop)?;
        if places.len() != 1 || places[0].is_empty() {
            return None;
        }
        let prefix = prefixes[index];
        classes.push(match_gradient_color(&places[0], prefix, options)?);
    }
    Some(Classes::Many(classes))
}

// ---- escape.ts ------------------------------------------------------------------------------

fn escape_arbitrary_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_space = false;
    for c in js_trim(value).chars() {
        if c == '\\' {
            out.push_str("\\\\");
            in_space = false;
        } else if c == '_' {
            out.push_str("\\_");
            in_space = false;
        } else if c.is_whitespace() {
            if !in_space {
                out.push('_');
            }
            in_space = true;
        } else {
            if c == ']' {
                out.push('\\');
            }
            out.push(c);
            in_space = false;
        }
    }
    out
}

fn arbitrary_value(prefix: &str, value: &str) -> String {
    format!("{prefix}-[{}]", escape_arbitrary_value(value))
}

fn arbitrary_property(property: &str, value: &str) -> String {
    format!("[{}:{}]", property, escape_arbitrary_value(value))
}
