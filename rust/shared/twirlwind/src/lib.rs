//! twirlwind 0.4.1 (`packages/dom-css/node_modules/twirlwind`), the CSS style object to Tailwind
//! v4 utility class serializer, ported faithfully for the input `dom-css` passes it: a CSS
//! declaration text such as `width: 16px; background-color: #ff0000`.
//!
//! `twirl` and `convert` are the public surface; `parse_theme_variable` and `theme_namespaces`
//! are the library's other exports. Inputs the style object, iterable and `CSSStyleDeclaration`
//! forms reach are not ported: no dom-css call site passes them, and `convert` takes text only.
//!
//! Strings are handled as UTF-16 code units where JavaScript indexes them, and every number is
//! formatted as JavaScript's `String(number)`.

mod convert;
pub mod data;

use indexmap::IndexMap;
use js_json::number_to_string;
use sg_css::vp::{self, Kind, Node};

/// JS `Array.prototype.sort` is stable, and so is `sort_by` on a `Vec`.
pub(crate) use data::{
    ARBITRARY_PREFIXES, BOX_SHORTHANDS, DROP_SHADOW_VALUES, EXACT_UTILITIES, FONT_SIZE_KEYWORDS,
    FONT_STYLES, FONT_WEIGHTS, GROUPS, HEX_TO_TOKEN, LINE_STYLES, LINE_WIDTHS,
    LOGICAL_PAIR_SHORTHANDS, ORDER_INDEX, PERCENTAGE_FILTERS, SHADOW_VALUES, SPACING_PROPERTIES,
    TAILWIND_COLORS, THEME_NAMESPACES, THEME_UTILITIES, TIMING_FUNCTIONS, TIMING_KEYWORDS,
    VALUE_ALIASES, VAR_PREFIXES,
};

// ---- JavaScript string and number facts -------------------------------------------------------

/// `String.prototype.trim`: whitespace and line terminators, the BOM included.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| {
        matches!(
            c,
            '\u{9}'
                | '\u{a}'
                | '\u{b}'
                | '\u{c}'
                | '\u{d}'
                | '\u{20}'
                | '\u{a0}'
                | '\u{1680}'
                | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    })
}

/// `Math.round`: halves round towards positive infinity, unlike Rust's `round`.
pub(crate) fn js_round(value: f64) -> f64 {
    if value.is_finite() {
        (value + 0.5).floor()
    } else {
        value
    }
}

/// `Number.isInteger`.
pub(crate) fn is_integer(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}

pub(crate) fn number(value: f64) -> String {
    number_to_string(value)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub(crate) fn text(value: &[u16]) -> String {
    String::from_utf16_lossy(value)
}

/// `text.slice(start, end)` over UTF-16 code units.
fn slice_units(value: &[u16], start: usize, end: usize) -> String {
    text(&value[start.min(value.len())..end.min(value.len())])
}

// ---- postcss-value-parser helpers, as twirlwind's css.ts -------------------------------------------------

/// Top-level nodes without whitespace or comments.
pub(crate) fn value_nodes(value: &str) -> Vec<Node> {
    vp::parse(&units(value))
        .into_iter()
        .filter(|node| node.kind != Kind::Space && node.kind != Kind::Comment)
        .collect()
}

pub(crate) fn stringify_nodes(nodes: &[Node]) -> String {
    js_trim(&text(&vp::stringify(nodes))).to_owned()
}

/// Top-level parts separated by whitespace; `None` when the value also has a top-level `,` or `/`.
pub(crate) fn space_list(value: &str) -> Option<Vec<String>> {
    let nodes = value_nodes(value);
    if nodes.iter().any(|node| node.kind == Kind::Div) {
        return None;
    }
    Some(
        nodes
            .iter()
            .map(|node| stringify_nodes(std::slice::from_ref(node)))
            .collect(),
    )
}

/// Top-level parts separated by `,`, each as written.
pub(crate) fn comma_list(value: &str) -> Vec<String> {
    let mut groups: Vec<Vec<Node>> = vec![Vec::new()];
    for node in vp::parse(&units(value)) {
        if node.kind == Kind::Div && text(&node.value) == "," {
            groups.push(Vec::new());
        } else if let Some(group) = groups.last_mut() {
            group.push(node);
        }
    }
    groups.iter().map(|group| stringify_nodes(group)).collect()
}

/// The value as one function call: `blur(calc(4px * 2))` is `blur`.
pub(crate) fn function_call(value: &str) -> Option<Node> {
    let nodes = value_nodes(value);
    match nodes.as_slice() {
        [node] if node.kind == Kind::Function && !node.value.is_empty() => Some(node.clone()),
        _ => None,
    }
}

pub(crate) fn function_arguments(call: &Node) -> String {
    stringify_nodes(&call.nodes)
}

/// Every top-level node is a function call.
pub(crate) fn function_list(value: &str) -> Option<Vec<Node>> {
    let nodes = value_nodes(value);
    if nodes.is_empty() {
        return None;
    }
    if nodes
        .iter()
        .all(|node| node.kind == Kind::Function && !node.value.is_empty())
    {
        Some(nodes)
    } else {
        None
    }
}

/// `var(--brand)` is `--brand`; a fallback or anything around the call is not a bare reference.
pub(crate) fn variable_reference(value: &str) -> Option<String> {
    let call = function_call(value)?;
    if text(&call.value).to_lowercase() != "var" {
        return None;
    }
    let args: Vec<&Node> = call
        .nodes
        .iter()
        .filter(|node| node.kind != Kind::Space && node.kind != Kind::Comment)
        .collect();
    match args.as_slice() {
        [name] if name.kind == Kind::Word && text(&name.value).starts_with("--") => {
            Some(text(&name.value))
        }
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Length {
    pub number: f64,
    pub unit: String,
}

/// A number with its unit, lowercased: `-1.5rem` is `{ -1.5, "rem" }`.
pub(crate) fn dimension(value: &str) -> Option<Length> {
    let nodes = value_nodes(value);
    let [node] = nodes.as_slice() else {
        return None;
    };
    if node.kind != Kind::Word {
        return None;
    }
    let (number_text, unit_text) = vp::unit(&node.value)?;
    let parsed = vp::number(&number_text);
    if !parsed.is_finite() {
        return None;
    }
    let unit = text(&unit_text).to_lowercase();
    Some(Length {
        number: parsed,
        unit,
    })
}

pub(crate) fn is_dimension(value: &str) -> bool {
    dimension(value).is_some()
}

/// Split `a: b; c: d` into declarations; a `;` ends one only at the top level.
pub(crate) fn declaration_list(css_text: &str) -> Vec<(String, String)> {
    let value = units(css_text);
    let mut boundaries = Vec::new();
    for node in vp::parse(&value) {
        if node.kind != Kind::Word {
            continue;
        }
        for (at, unit) in node.value.iter().enumerate() {
            if *unit == b';' as u16 {
                boundaries.push(node.start + at);
            }
        }
    }
    let mut declarations = Vec::new();
    let mut start = 0usize;
    boundaries.push(value.len());
    for end in boundaries {
        let part = slice_units(&value, start, end);
        start = end + 1;
        let units_part = units(&part);
        let Some(separator) = units_part.iter().position(|unit| *unit == b':' as u16) else {
            continue;
        };
        let property = slice_units(&units_part, 0, separator);
        let property = js_trim(&property).to_owned();
        if !property.is_empty() {
            let raw = slice_units(&units_part, separator + 1, units_part.len());
            declarations.push((property, js_trim(&raw).to_owned()));
        }
    }
    declarations
}

/// A unitless integer: `-2`, `12`; not `1.5`, `2px` or `+`.
pub(crate) fn integer(value: &str) -> Option<f64> {
    let parsed = dimension(value)?;
    (parsed.unit.is_empty() && is_integer(parsed.number)).then_some(parsed.number)
}

pub(crate) fn integer_units(value: &[u16]) -> Option<f64> {
    integer(&text(value))
}

/// One spelling per value for table lookups: lowercase, single spaces, no space around `,` and
/// `/`.
pub(crate) fn canonical(value: &str) -> String {
    let mut parsed = vp::parse(&units(js_trim(value)));
    walk(&mut parsed);
    text(&vp::stringify(&parsed)).to_lowercase()
}

fn walk(nodes: &mut [Node]) {
    for node in nodes {
        if node.kind == Kind::Space {
            node.value = vec![b' ' as u16];
        }
        if node.kind == Kind::Div || node.kind == Kind::Function {
            node.before.clear();
            node.after.clear();
        }
        walk(&mut node.nodes);
    }
}

// ---- declarations and options ---------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    pub property: String,
    pub value: String,
    pub important: bool,
    /// Variants from nested style objects; always empty for CSS text input.
    pub variants: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind2 {
    Exact,
    Arbitrary,
}

impl Kind2 {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind2::Exact => "exact",
            Kind2::Arbitrary => "arbitrary",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Converted {
    pub property: String,
    pub value: String,
    pub important: bool,
    pub variants: Vec<String>,
    pub class_name: String,
    pub kind: Kind2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    Safe,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Grouped,
    Input,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMatch {
    Exact,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Multipliers {
    Integer,
    All,
}

/// `twirl` options. `theme.spacing` and `important` are not read by the library either.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// `theme.colors` overrides, merged over the default palette in this order.
    pub theme_colors: Vec<(String, String)>,
    /// `theme.variables`: custom properties declared in `@theme`.
    pub theme_variables: Vec<String>,
    pub allow_arbitrary_values: Option<bool>,
    pub allow_arbitrary_properties: Option<bool>,
    pub compression: Option<Compression>,
    pub sort: Option<Sort>,
    pub color_match: Option<ColorMatch>,
    pub numeric_multipliers: Option<Multipliers>,
}

pub(crate) struct Resolved {
    pub colors: IndexMap<String, String>,
    pub variables: Vec<String>,
    pub allow_arbitrary_values: bool,
    pub allow_arbitrary_properties: bool,
    pub compression: Compression,
    pub sort: Sort,
    pub color_match: ColorMatch,
    pub numeric_multipliers: Multipliers,
}

fn resolve(options: &Options) -> Resolved {
    let mut colors: IndexMap<String, String> = TAILWIND_COLORS
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    for (key, value) in &options.theme_colors {
        colors.insert(key.clone(), value.clone());
    }
    Resolved {
        colors,
        variables: options.theme_variables.clone(),
        allow_arbitrary_values: options.allow_arbitrary_values.unwrap_or(true),
        allow_arbitrary_properties: options.allow_arbitrary_properties.unwrap_or(true),
        compression: options.compression.unwrap_or(Compression::Safe),
        sort: options.sort.unwrap_or(Sort::Grouped),
        color_match: options.color_match.unwrap_or(ColorMatch::Exact),
        numeric_multipliers: options.numeric_multipliers.unwrap_or(Multipliers::Integer),
    }
}

// ---- normalize.ts ---------------------------------------------------------------------------

/// Tailwind theme variable namespaces sorted by length, stably as JS `sort` is.
fn namespaces_by_length() -> Vec<&'static str> {
    let mut namespaces: Vec<&'static str> = THEME_NAMESPACES.to_vec();
    namespaces.sort_by_key(|name| std::cmp::Reverse(name.len()));
    namespaces
}

fn is_utility_key(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric()) {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

/// The namespace and utility key of a theme variable, with or without its leading `--`.
pub fn parse_theme_variable(name: &str) -> Option<(String, String)> {
    let bare = name.strip_prefix("--").unwrap_or(name);
    for namespace in namespaces_by_length() {
        let Some(key) = bare.strip_prefix(&format!("{namespace}-")) else {
            continue;
        };
        if !is_utility_key(key) || key.contains("--") {
            return None;
        }
        return Some((namespace.to_owned(), key.to_owned()));
    }
    None
}

pub fn theme_namespaces() -> &'static [&'static str] {
    THEME_NAMESPACES
}

fn normalize_property_name(property_name: &str) -> String {
    if property_name.starts_with("--") {
        return property_name.to_owned();
    }
    let mut text = if let Some(rest) = property_name.strip_prefix("Webkit") {
        format!("-webkit{rest}")
    } else if let Some(rest) = property_name.strip_prefix("Moz") {
        format!("-moz{rest}")
    } else if let Some(rest) = property_name.strip_prefix("ms") {
        format!("-ms{rest}")
    } else if let Some(rest) = property_name.strip_prefix("O") {
        format!("-o{rest}")
    } else {
        property_name.to_owned()
    };
    let mut kebab = String::with_capacity(text.len() + 4);
    let mut previous: Option<char> = None;
    for c in text.chars() {
        if let Some(last) = previous
            && (last.is_ascii_lowercase() || last.is_ascii_digit())
            && c.is_ascii_uppercase()
        {
            kebab.push('-');
        }
        kebab.push(c);
        previous = Some(c);
    }
    text = kebab.to_lowercase();
    text
}

/// Where a trailing `!important` starts; inside a string or function it is part of the value.
fn important_index(value: &str) -> Option<usize> {
    let nodes = value_nodes(value);
    let last = nodes.last()?;
    if last.kind != Kind::Word {
        return None;
    }
    if text(&last.value).to_lowercase() == "!important" {
        return Some(last.start);
    }
    let bang = nodes.get(nodes.len().wrapping_sub(2))?;
    if text(&last.value).to_lowercase() == "important"
        && bang.kind == Kind::Word
        && text(&bang.value) == "!"
    {
        return Some(bang.start);
    }
    None
}

fn normalize_value(value: &str) -> (String, bool) {
    let raw_value = js_trim(value).to_owned();
    if let Some(priority) = important_index(&raw_value) {
        let raw = units(&raw_value);
        let cut = slice_units(&raw, 0, priority);
        return (js_trim(&cut).to_owned(), true);
    }
    (raw_value, false)
}

fn create_declaration(property: String, value: String, important: bool) -> Declaration {
    Declaration {
        property,
        value,
        important,
        variants: Vec::new(),
    }
}

fn normalize_entry(property_name: &str, primitive: &str) -> Option<Declaration> {
    if primitive.is_empty() {
        return None;
    }
    let property = normalize_property_name(property_name);
    let (value, important) = normalize_value(primitive);
    Some(create_declaration(property, value, important))
}

/// `normalizeInput` for its string form: a CSS declaration text.
fn normalize_input(css_text: &str) -> Vec<Declaration> {
    declaration_list(css_text)
        .into_iter()
        .filter_map(|(property, value)| normalize_entry(&property, &value))
        .collect()
}

// ---- shorthands.ts --------------------------------------------------------------------------

fn contains(list: &[&str], value: &str) -> bool {
    list.contains(&value)
}

fn split_pair(declaration: &Declaration, [first, second]: [&str; 2]) -> Option<Vec<Declaration>> {
    let parts = space_list(&declaration.value)?;
    if parts.len() != 2 {
        return None;
    }
    let [a, b] = [parts[0].clone(), parts[1].clone()];
    if a.is_empty() || b.is_empty() {
        return None;
    }
    Some(vec![
        Declaration {
            property: first.to_owned(),
            value: a,
            ..declaration.clone()
        },
        Declaration {
            property: second.to_owned(),
            value: b,
            ..declaration.clone()
        },
    ])
}

fn expand_gap(declaration: &Declaration) -> Option<Vec<Declaration>> {
    (declaration.property == "gap").then(|| split_pair(declaration, ["row-gap", "column-gap"]))?
}

fn expand_place(declaration: &Declaration) -> Option<Vec<Declaration>> {
    let longhands = match declaration.property.as_str() {
        "place-items" => ["align-items", "justify-items"],
        "place-content" => ["align-content", "justify-content"],
        "place-self" => ["align-self", "justify-self"],
        _ => return None,
    };
    split_pair(declaration, longhands)
}

fn expand_logical_pair(declaration: &Declaration) -> Option<Vec<Declaration>> {
    let longhands = LOGICAL_PAIR_SHORTHANDS
        .iter()
        .find(|(property, _)| *property == declaration.property)
        .map(|(_, longhands)| *longhands)?;
    split_pair(declaration, longhands)
}

fn expand_overflow(declaration: &Declaration) -> Option<Vec<Declaration>> {
    (declaration.property == "overflow")
        .then(|| split_pair(declaration, ["overflow-x", "overflow-y"]))?
}

fn split_box_value(value: &str) -> Option<[String; 4]> {
    let parts = space_list(value)?;
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let top = parts[0].clone();
    let right = parts.get(1).cloned().unwrap_or_else(|| top.clone());
    let bottom = parts.get(2).cloned().unwrap_or_else(|| top.clone());
    let left = parts.get(3).cloned().unwrap_or_else(|| right.clone());
    if top.is_empty() || right.is_empty() || bottom.is_empty() || left.is_empty() {
        return None;
    }
    Some([top, right, bottom, left])
}

fn is_image(part: &str) -> bool {
    if part == "none" {
        return true;
    }
    match function_call(part) {
        Some(call) => matches!(
            text(&call.value).to_lowercase().as_str(),
            "url"
                | "image"
                | "image-set"
                | "cross-fade"
                | "element"
                | "linear-gradient"
                | "radial-gradient"
                | "conic-gradient"
                | "repeating-linear-gradient"
                | "repeating-radial-gradient"
                | "repeating-conic-gradient"
        ),
        None => false,
    }
}

/// Assign each part to a longhand; a part no rule claims, or a longhand claimed twice, keeps the
/// shorthand.
type Matcher<'a> = (&'a str, &'a dyn Fn(&str) -> bool);

fn classify_parts(
    declaration: &Declaration,
    parts: Option<Vec<String>>,
    rules: &[Matcher<'_>],
    rest: Option<&str>,
    multiple: &[&str],
) -> Option<Vec<Declaration>> {
    let parts = parts?;
    if parts.is_empty() {
        return None;
    }
    let mut expanded: Vec<Declaration> = Vec::new();
    for part in parts {
        let repeated = rules
            .iter()
            .find(|(candidate, matches)| {
                multiple.contains(candidate)
                    && matches(&part)
                    && expanded.iter().any(|item| item.property == *candidate)
            })
            .map(|(candidate, _)| *candidate);
        if let Some(repeated) = repeated
            && let Some(previous) = expanded.iter_mut().find(|item| item.property == repeated)
        {
            previous.value = format!("{} {}", previous.value, part);
            continue;
        }
        let property = rules
            .iter()
            .find(|(candidate, matches)| {
                matches(&part) && !expanded.iter().any(|item| item.property == *candidate)
            })
            .map(|(candidate, _)| *candidate)
            .or_else(|| rest.filter(|rest| !expanded.iter().any(|item| item.property == *rest)));
        let property = property?;
        expanded.push(Declaration {
            property: property.to_owned(),
            value: part,
            ..declaration.clone()
        });
    }
    Some(expanded)
}

fn expand_background(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "background" {
        return None;
    }
    let repeats = [
        "repeat",
        "no-repeat",
        "repeat-x",
        "repeat-y",
        "space",
        "round",
    ];
    let attachments = ["fixed", "local", "scroll"];
    let positions = ["center", "top", "bottom", "left", "right"];
    classify_parts(
        declaration,
        space_list(&declaration.value),
        &[
            ("background-image", &is_image),
            ("background-repeat", &|part: &str| contains(&repeats, part)),
            ("background-attachment", &|part: &str| {
                contains(&attachments, part)
            }),
            ("background-position", &|part: &str| {
                contains(&positions, part)
            }),
        ],
        Some("background-color"),
        &["background-position"],
    )
}

fn is_font_size(part: &str) -> bool {
    if contains(FONT_SIZE_KEYWORDS, part) {
        return true;
    }
    dimension(part).is_some_and(|size| !size.unit.is_empty())
}

fn expand_font(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "font" {
        return None;
    }
    let nodes = value_nodes(&declaration.value);
    let size_index = nodes
        .iter()
        .position(|node| node.kind == Kind::Word && is_font_size(&text(&node.value)))?;
    let leading = classify_parts(
        declaration,
        Some(
            nodes[..size_index]
                .iter()
                .map(|node| stringify_nodes(std::slice::from_ref(node)))
                .collect(),
        ),
        &[
            ("font-style", &|part: &str| contains(FONT_STYLES, part)),
            ("font-weight", &|part: &str| contains(FONT_WEIGHTS, part)),
        ],
        None,
        &[],
    );
    if size_index > 0 && leading.is_none() {
        return None;
    }
    let size = nodes.get(size_index)?;
    let slash = nodes.get(size_index + 1);
    let has_line_height =
        slash.is_some_and(|node| node.kind == Kind::Div && text(&node.value) == "/");
    let line_height = has_line_height.then(|| nodes.get(size_index + 2)).flatten();
    let family_start = nodes
        .get(size_index + if has_line_height { 3 } else { 1 })
        .map(|node| node.start);
    if has_line_height && line_height.is_none() {
        return None;
    }
    let family_start = family_start?;
    let mut out = leading.unwrap_or_default();
    out.push(Declaration {
        property: "font-size".to_owned(),
        value: stringify_nodes(std::slice::from_ref(size)),
        ..declaration.clone()
    });
    if let Some(line_height) = line_height {
        out.push(Declaration {
            property: "line-height".to_owned(),
            value: stringify_nodes(std::slice::from_ref(line_height)),
            ..declaration.clone()
        });
    }
    let value = units(&declaration.value);
    out.push(Declaration {
        property: "font-family".to_owned(),
        value: js_trim(&slice_units(&value, family_start, value.len())).to_owned(),
        ..declaration.clone()
    });
    Some(out)
}

fn expand_size(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "size" {
        return None;
    }
    let parts = space_list(&declaration.value)?;
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let w = parts[0].clone();
    let h = parts.get(1).cloned().unwrap_or_else(|| w.clone());
    if w.is_empty() || h.is_empty() {
        return None;
    }
    Some(vec![
        Declaration {
            property: "width".to_owned(),
            value: w,
            ..declaration.clone()
        },
        Declaration {
            property: "height".to_owned(),
            value: h,
            ..declaration.clone()
        },
    ])
}

fn is_line_width(part: &str) -> bool {
    contains(LINE_WIDTHS, part) || is_dimension(part)
}

fn expand_line(
    declaration: &Declaration,
    [width, style, color]: [&str; 3],
) -> Option<Vec<Declaration>> {
    classify_parts(
        declaration,
        space_list(&declaration.value),
        &[
            (style, &|part: &str| contains(LINE_STYLES, part)),
            (width, &is_line_width),
        ],
        Some(color),
        &[],
    )
}

fn expand_column_rule(declaration: &Declaration) -> Option<Vec<Declaration>> {
    (declaration.property == "column-rule").then(|| {
        expand_line(
            declaration,
            [
                "column-rule-width",
                "column-rule-style",
                "column-rule-color",
            ],
        )
    })?
}

fn expand_border_combined(declaration: &Declaration) -> Option<Vec<Declaration>> {
    let longhands: [&str; 3] = match declaration.property.as_str() {
        "border" => ["border-width", "border-style", "border-color"],
        "border-top" => ["border-top-width", "border-top-style", "border-top-color"],
        "border-right" => [
            "border-right-width",
            "border-right-style",
            "border-right-color",
        ],
        "border-bottom" => [
            "border-bottom-width",
            "border-bottom-style",
            "border-bottom-color",
        ],
        "border-left" => [
            "border-left-width",
            "border-left-style",
            "border-left-color",
        ],
        "border-inline-start" => [
            "border-inline-start-width",
            "border-inline-start-style",
            "border-inline-start-color",
        ],
        "border-inline-end" => [
            "border-inline-end-width",
            "border-inline-end-style",
            "border-inline-end-color",
        ],
        "border-block" => [
            "border-block-width",
            "border-block-style",
            "border-block-color",
        ],
        "border-block-start" => [
            "border-block-start-width",
            "border-block-start-style",
            "border-block-start-color",
        ],
        "border-block-end" => [
            "border-block-end-width",
            "border-block-end-style",
            "border-block-end-color",
        ],
        "border-inline" => [
            "border-inline-width",
            "border-inline-style",
            "border-inline-color",
        ],
        _ => return None,
    };
    let expanded = expand_line(declaration, longhands)?;
    (expanded.len() >= 2).then_some(expanded)
}

fn is_time(part: &str) -> bool {
    dimension(part).is_some_and(|parsed| parsed.unit == "ms" || parsed.unit == "s")
}

fn is_timing(part: &str) -> bool {
    if contains(TIMING_KEYWORDS, part) {
        return true;
    }
    function_call(part).is_some_and(|call| contains(TIMING_FUNCTIONS, &text(&call.value)))
}

fn expand_transition(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "transition" || declaration.value == "none" {
        return None;
    }
    if comma_list(&declaration.value).len() != 1 {
        return None;
    }
    classify_parts(
        declaration,
        space_list(&declaration.value),
        &[
            ("transition-duration", &is_time),
            ("transition-delay", &is_time),
            ("transition-timing-function", &is_timing),
        ],
        Some("transition-property"),
        &[],
    )
}

fn expand_outline(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "outline" {
        return None;
    }
    let expanded = expand_line(
        declaration,
        ["outline-width", "outline-style", "outline-color"],
    )?;
    (expanded.len() >= 2).then_some(expanded)
}

fn expand_text_decoration(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "text-decoration" {
        return None;
    }
    let lines = ["underline", "overline", "line-through", "none"];
    let styles = ["solid", "double", "dotted", "dashed", "wavy"];
    classify_parts(
        declaration,
        space_list(&declaration.value),
        &[
            ("text-decoration-line", &|part: &str| contains(&lines, part)),
            ("text-decoration-style", &|part: &str| {
                contains(&styles, part)
            }),
            ("text-decoration-thickness", &|part: &str| {
                part == "auto" || part == "from-font" || is_dimension(part)
            }),
        ],
        Some("text-decoration-color"),
        &["text-decoration-line"],
    )
}

fn expand_list_style(declaration: &Declaration) -> Option<Vec<Declaration>> {
    if declaration.property != "list-style" {
        return None;
    }
    classify_parts(
        declaration,
        space_list(&declaration.value),
        &[
            ("list-style-position", &|part: &str| {
                part == "inside" || part == "outside"
            }),
            ("list-style-image", &|part: &str| {
                function_call(part).is_some()
            }),
        ],
        Some("list-style-type"),
        &[],
    )
}

fn expand_shorthands(declarations: Vec<Declaration>) -> Vec<Declaration> {
    let mut out = Vec::with_capacity(declarations.len());
    for declaration in declarations {
        if let Some(expanded) = expand_overflow(&declaration)
            .or_else(|| expand_gap(&declaration))
            .or_else(|| expand_place(&declaration))
            .or_else(|| expand_logical_pair(&declaration))
            .or_else(|| expand_list_style(&declaration))
            .or_else(|| expand_outline(&declaration))
            .or_else(|| expand_text_decoration(&declaration))
            .or_else(|| expand_transition(&declaration))
            .or_else(|| expand_border_combined(&declaration))
            .or_else(|| expand_column_rule(&declaration))
            .or_else(|| expand_size(&declaration))
            .or_else(|| expand_font(&declaration))
            .or_else(|| expand_background(&declaration))
        {
            out.extend(expanded);
            continue;
        }
        let Some(longhands) = BOX_SHORTHANDS
            .iter()
            .find(|(property, _)| *property == declaration.property)
            .map(|(_, longhands)| *longhands)
        else {
            out.push(declaration);
            continue;
        };
        let Some(values) = split_box_value(&declaration.value) else {
            out.push(declaration);
            continue;
        };
        for (index, longhand) in longhands.iter().enumerate() {
            out.push(Declaration {
                property: (*longhand).to_owned(),
                value: values[index].clone(),
                ..declaration.clone()
            });
        }
    }
    out
}

// ---- compress.ts ----------------------------------------------------------------------------

fn extract_token(class_name: &str, prefix: &str) -> Option<String> {
    class_name
        .strip_prefix(&format!("{prefix}-"))
        .map(str::to_owned)
}

fn with_class(declaration: &Converted, class_name: String) -> Converted {
    Converted {
        class_name,
        ..declaration.clone()
    }
}

fn find_box_group<'a>(
    converted: &'a [Converted],
    group: &data::Group,
) -> Option<[&'a Converted; 4]> {
    let mut found: [Option<&Converted>; 4] = [None; 4];
    for (index, property) in group.properties.iter().enumerate() {
        found[index] = converted.iter().find(|item| item.property == *property);
    }
    Some([found[0]?, found[1]?, found[2]?, found[3]?])
}

fn compress_box(boxes: [&Converted; 4], group: &data::Group) -> Vec<Converted> {
    let [top, right, bottom, left] = boxes;
    let fallback = || vec![top.clone(), right.clone(), bottom.clone(), left.clone()];
    let (Some(top_token), Some(right_token), Some(bottom_token), Some(left_token)) = (
        extract_token(&top.class_name, group.top),
        extract_token(&right.class_name, group.right),
        extract_token(&bottom.class_name, group.bottom),
        extract_token(&left.class_name, group.left),
    ) else {
        return fallback();
    };
    if top_token == right_token && right_token == bottom_token && bottom_token == left_token {
        return vec![with_class(top, format!("{}-{}", group.all, top_token))];
    }
    if top_token == bottom_token && right_token == left_token {
        return vec![
            with_class(top, format!("{}-{}", group.y, top_token)),
            with_class(right, format!("{}-{}", group.x, right_token)),
        ];
    }
    let mut result = Vec::new();
    if top_token == bottom_token {
        result.push(with_class(top, format!("{}-{}", group.y, top_token)));
    } else {
        result.push(with_class(top, format!("{}-{}", group.top, top_token)));
        result.push(with_class(
            bottom,
            format!("{}-{}", group.bottom, bottom_token),
        ));
    }
    if right_token == left_token {
        result.push(with_class(right, format!("{}-{}", group.x, right_token)));
    } else {
        result.push(with_class(
            right,
            format!("{}-{}", group.right, right_token),
        ));
        result.push(with_class(left, format!("{}-{}", group.left, left_token)));
    }
    result
}

fn compress_converted(converted: Vec<Converted>, options: &Resolved) -> Vec<Converted> {
    if options.compression == Compression::None {
        return converted;
    }
    let mut remaining = converted;
    let mut compressed = Vec::new();
    for group in &GROUPS {
        let Some(boxes) = find_box_group(&remaining, group) else {
            continue;
        };
        let replacement = compress_box(boxes, group);
        remaining.retain(|item| !group.properties.contains(&item.property.as_str()));
        compressed.extend(replacement);
    }
    let mut result = remaining;
    result.extend(compressed);
    let result = compress_radius(result);
    compress_axis_pairs(result)
}

fn compress_radius(converted: Vec<Converted>) -> Vec<Converted> {
    const PROPERTIES: [&str; 4] = [
        "border-top-left-radius",
        "border-top-right-radius",
        "border-bottom-right-radius",
        "border-bottom-left-radius",
    ];
    let mut found: [Option<&Converted>; 4] = [None; 4];
    for (index, property) in PROPERTIES.iter().enumerate() {
        found[index] = converted.iter().find(|item| item.property == *property);
    }
    let [Some(tl), Some(tr), Some(br), Some(bl)] = found else {
        return converted;
    };
    let (Some(tl_token), Some(tr_token), Some(br_token), Some(bl_token)) = (
        extract_token(&tl.class_name, "rounded-tl"),
        extract_token(&tr.class_name, "rounded-tr"),
        extract_token(&br.class_name, "rounded-br"),
        extract_token(&bl.class_name, "rounded-bl"),
    ) else {
        return converted;
    };
    let mut rest: Vec<Converted> = converted
        .iter()
        .filter(|item| !PROPERTIES.contains(&item.property.as_str()))
        .cloned()
        .collect();
    if tl_token == tr_token && tr_token == br_token && br_token == bl_token {
        let mut out = std::mem::take(&mut rest);
        out.push(with_class(tl, format!("rounded-{tl_token}")));
        return out;
    }
    if tl_token == bl_token && tr_token == br_token {
        rest.push(with_class(tl, format!("rounded-l-{tl_token}")));
        rest.push(with_class(tr, format!("rounded-r-{tr_token}")));
        return rest;
    }
    if tl_token == tr_token {
        rest.push(with_class(tl, format!("rounded-t-{tl_token}")));
    } else {
        rest.push(tl.clone());
        rest.push(tr.clone());
    }
    if br_token == bl_token {
        rest.push(with_class(br, format!("rounded-b-{br_token}")));
    } else {
        rest.push(br.clone());
        rest.push(bl.clone());
    }
    rest
}

fn compress_axis_pairs(converted: Vec<Converted>) -> Vec<Converted> {
    let row_gap = converted.iter().find(|item| item.property == "row-gap");
    let col_gap = converted.iter().find(|item| item.property == "column-gap");
    let (Some(row_gap), Some(col_gap)) = (row_gap, col_gap) else {
        return converted;
    };
    let (Some(row_token), Some(col_token)) = (
        extract_token(&row_gap.class_name, "gap-y"),
        extract_token(&col_gap.class_name, "gap-x"),
    ) else {
        return converted;
    };
    if row_token != col_token {
        return converted;
    }
    let mut result: Vec<Converted> = converted
        .iter()
        .filter(|item| item.property != "row-gap" && item.property != "column-gap")
        .cloned()
        .collect();
    result.push(with_class(row_gap, format!("gap-{row_token}")));
    let _ = col_gap;
    result
}

// ---- sort.ts --------------------------------------------------------------------------------

fn order_index(property: &str) -> u64 {
    ORDER_INDEX
        .iter()
        .position(|name| *name == property)
        .unwrap_or(usize::MAX) as u64
}

fn sort_converted(mut converted: Vec<Converted>, options: &Resolved) -> Vec<Converted> {
    if options.sort == Sort::Input {
        return converted;
    }
    converted.sort_by_key(|item| order_index(&item.property));
    converted
}

// ---- index.ts -------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ConvertResult {
    pub class_name: String,
    pub classes: Vec<Converted>,
    pub exact: Vec<Converted>,
    pub arbitrary: Vec<Converted>,
    pub unmatched: Vec<Declaration>,
}

pub fn convert(input: &str, options: &Options) -> ConvertResult {
    let resolved = resolve(options);
    let pairs: Vec<(Declaration, Option<Vec<Converted>>)> =
        expand_shorthands(normalize_input(input))
            .into_iter()
            .map(|declaration| {
                let converted = convert::convert_declaration(&declaration, &resolved);
                (declaration, converted)
            })
            .collect();
    let flattened: Vec<Converted> = pairs
        .iter()
        .flat_map(|(_, converted)| converted.iter().flatten().cloned())
        .collect();
    let classes = sort_converted(compress_converted(flattened, &resolved), &resolved);
    let exact = classes
        .iter()
        .filter(|item| item.kind == Kind2::Exact)
        .cloned()
        .collect();
    let arbitrary = classes
        .iter()
        .filter(|item| item.kind == Kind2::Arbitrary)
        .cloned()
        .collect();
    let unmatched = pairs
        .into_iter()
        .filter(|(_, converted)| converted.is_none())
        .map(|(declaration, _)| declaration)
        .collect();
    ConvertResult {
        class_name: classes
            .iter()
            .map(|item| item.class_name.clone())
            .collect::<Vec<_>>()
            .join(" "),
        classes,
        exact,
        arbitrary,
        unmatched,
    }
}

pub fn twirl(input: &str, options: &Options) -> String {
    convert(input, options).class_name
}

// ---- lookups shared with convert.rs ---------------------------------------------------------

pub(crate) fn lookup_nested(
    table: &'static [(&'static str, &'static [(&'static str, &'static str)])],
    property: &str,
    value: &str,
) -> Option<&'static str> {
    let (_, entries) = table.iter().find(|(key, _)| *key == property)?;
    entries
        .iter()
        .find(|(key, _)| *key == value)
        .map(|(_, class_name)| *class_name)
}

pub(crate) fn lookup_flat(
    table: &'static [(&'static str, &'static str)],
    key: &str,
) -> Option<&'static str> {
    table
        .iter()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, value)| *value)
}

#[cfg(test)]
mod tests;
