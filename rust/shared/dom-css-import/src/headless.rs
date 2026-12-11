//! The headless CSS runtime (`runtime/headless/runtime.ts` and `styles.ts`, `import/html.ts`):
//! parse5's fragment as a design document, the stylesheet rules matched by a deliberately small
//! selector reader, `var()` and shorthand resolution, and inheritance of the few properties the
//! importer reads.

use html_dom::{Element, Node};
use sg_css::{parse_css_number, split_css_value};

use crate::cssom::{self, StyleRule};
use crate::js::{is_space, trim};
use crate::types::{DesignDocument, DesignElement, DesignNode, StyleMap, set_property};

/// `INLINE_TAGS` (`import/flow.ts`): tags browsers lay out in a line by default.
pub const INLINE_TAGS: [&str; 17] = [
    "a", "abbr", "b", "code", "del", "em", "i", "ins", "kbd", "label", "mark", "s", "small",
    "span", "strong", "sub", "sup",
];

pub fn is_inline_tag(tag: &str) -> bool {
    INLINE_TAGS.contains(&tag) || tag == "u"
}

const NON_RENDERED_TAGS: [&str; 7] = [
    "head", "link", "meta", "script", "style", "template", "title",
];

fn is_inline_element(node: Option<&Node>) -> bool {
    matches!(node, Some(Node::Element(e)) if is_inline_tag(&e.tag.to_lowercase()))
}

/// Text, and the spaces in or beside inline elements, which CSS draws among their words.
fn keeps_text(value: &str, siblings: &[Node], index: usize, in_inline: bool) -> bool {
    if !trim(value).is_empty() {
        return true;
    }
    !value.is_empty()
        && (in_inline
            || (index > 0 && is_inline_element(siblings.get(index - 1)))
            || is_inline_element(siblings.get(index + 1)))
}

fn children_to_design_nodes(nodes: &[Node], in_inline: bool) -> Vec<DesignNode> {
    nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| child_to_design_node(node, index, nodes, in_inline))
        .collect()
}

fn child_to_design_node(
    node: &Node,
    index: usize,
    siblings: &[Node],
    in_inline: bool,
) -> Option<DesignNode> {
    match node {
        Node::Text(value) => {
            keeps_text(value, siblings, index, in_inline).then(|| DesignNode::Text(value.clone()))
        }
        Node::Element(element) => element_to_design_node(element),
        _ => None,
    }
}

fn element_to_design_node(element: &Element) -> Option<DesignNode> {
    let tag = element.tag.to_lowercase();
    if NON_RENDERED_TAGS.contains(&tag.as_str()) {
        return None;
    }
    let mut attrs = StyleMap::new();
    for attr in &element.attrs {
        set_property(&mut attrs, &attr.name, &attr.value);
    }
    let inline_style = attrs
        .get("style")
        .and_then(|value| parse_style_attribute(value));
    Some(DesignNode::Element(Box::new(DesignElement {
        children: children_to_design_nodes(&element.children, is_inline_tag(&tag)),
        tag_name: tag,
        attrs,
        inline_style,
        computed_style: None,
    })))
}

/// `parseStyleAttribute`.
fn parse_style_attribute(value: &str) -> Option<StyleMap> {
    if value.is_empty() {
        return None;
    }
    let block = cssom::style_attribute_declarations(value)?;
    let mut style = StyleMap::new();
    for declaration in &block.declarations {
        if !declaration.value.is_empty() {
            set_property(&mut style, &declaration.name, &declaration.value);
        }
    }
    (!style.is_empty()).then_some(style)
}

/// `createHeadlessCSSRuntime().parseHTML(html)`.
pub fn parse_html(html: &str) -> DesignDocument {
    DesignDocument {
        children: children_to_design_nodes(&html_dom::parse_fragment_nodes(html), false),
    }
}

fn text_content(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(value) => value.clone(),
            Node::Element(element) => text_content(&element.children),
            _ => String::new(),
        })
        .collect()
}

fn collect_style_text(nodes: &[Node], styles: &mut Vec<String>) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        if element.tag.to_lowercase() == "style" {
            let css = trim(&text_content(&element.children)).to_owned();
            if !css.is_empty() {
                styles.push(css);
            }
            continue;
        }
        collect_style_text(&element.children, styles);
    }
}

/// `extractEmbeddedCSSText`: every `<style>` of the parsed document, joined by newlines.
pub fn extract_embedded_css_text(html: &str) -> Option<String> {
    let mut styles = Vec::new();
    collect_style_text(&html_dom::parse_document_nodes(html), &mut styles);
    (!styles.is_empty()).then(|| styles.join("\n"))
}

/// `mergeCSSText`.
pub fn merge_css_text(parts: &[Option<&str>]) -> Option<String> {
    let text: Vec<&str> = parts
        .iter()
        .filter_map(|part| part.map(trim))
        .filter(|part| !part.is_empty())
        .collect();
    (!text.is_empty()).then(|| text.join("\n"))
}

/// `htmlToDesignDocument(html, { cssText, runtime })` with the headless runtime.
pub fn html_to_design_document(html: &str, css_text: Option<&str>) -> DesignDocument {
    let document = parse_html(html);
    let embedded = extract_embedded_css_text(html);
    let css = merge_css_text(&[embedded.as_deref(), css_text]);
    compute_headless_styles(&document, css.as_deref().unwrap_or(""))
}

// ---- computed styles -------------------------------------------------------------------------

struct HeadlessRule {
    selector: String,
    specificity: i32,
    order: usize,
    /// Declared values with `var()` unresolved.
    declarations: StyleMap,
}

const INHERITED_PROPERTIES: [&str; 5] = [
    "color",
    "font-family",
    "font-size",
    "font-weight",
    "line-height",
];

/// `declarationsOf(style)`.
fn declarations_of(rule: &StyleRule) -> StyleMap {
    let mut result = StyleMap::new();
    for declaration in &rule.style.declarations {
        let value = trim(&declaration.value);
        if !declaration.name.is_empty() && !value.is_empty() {
            set_property(&mut result, &declaration.name, value);
        }
    }
    result
}

fn resolve_declarations(declarations: &StyleMap, custom: &StyleMap) -> StyleMap {
    let mut resolved = StyleMap::new();
    for (property, value) in declarations {
        let value = resolve_css_value(value, custom);
        if !value.is_empty() {
            resolved.insert(property.clone(), value);
        }
    }
    expand_style_shorthands(&resolved)
}

/// `declareCustomProperties`: the custom properties a block sets, resolved against the scope.
fn declare_custom_properties(scope: &mut StyleMap, declarations: &StyleMap) {
    for (name, value) in declarations {
        if !name.starts_with("--") {
            continue;
        }
        let resolved = resolve_css_value(value, scope);
        if !resolved.is_empty() {
            scope.insert(name.clone(), resolved);
        }
    }
}

fn resolve_css_value(value: &str, custom: &StyleMap) -> String {
    resolve_simple_calc(&resolve_variables(value, custom))
}

fn is_custom_property_name(name: &str) -> bool {
    name.strip_prefix("--").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

/// `var()` references as their values; a fallback can hold parentheses and other `var()`s.
fn resolve_variables(value: &str, custom: &StyleMap) -> String {
    let mut result = String::new();
    let mut index = 0;
    loop {
        let start = value[index..].find("var(").map(|at| at + index);
        let end = start.and_then(|start| closing_parenthesis(value, start + 3));
        let (Some(start), Some(end)) = (start, end) else {
            result.push_str(&value[index..]);
            return result;
        };
        let inner = &value[start + 4..end];
        let comma = inner.find(',');
        let name = trim(comma.map_or(inner, |comma| &inner[..comma]));
        let declared = custom.get(name);
        let fallback = comma.map_or("", |comma| trim(&inner[comma + 1..]));
        result.push_str(&value[index..start]);
        if is_custom_property_name(name) {
            match declared {
                Some(declared) => result.push_str(declared),
                None => result.push_str(&resolve_variables(fallback, custom)),
            }
        } else {
            result.push_str(&value[start..=end]);
        }
        index = end + 1;
    }
}

/// The index of the `)` closing the `(` at `open`, or `None` when it is never closed.
fn closing_parenthesis(value: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, c) in value[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// JS `parseFloat`: the longest decimal prefix, or NaN.
fn parse_float(text: &str) -> f64 {
    let text: &str = text.trim_start_matches(is_space);
    let bytes = text.as_bytes();
    let mut end = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    let digits_start = end;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if bytes.get(end) == Some(&b'.') {
        let fraction = end + 1;
        let mut after = fraction;
        while bytes.get(after).is_some_and(u8::is_ascii_digit) {
            after += 1;
        }
        if after > fraction || end > digits_start {
            end = after;
        }
    }
    if end == digits_start || (end == digits_start + 1 && bytes.get(digits_start) == Some(&b'.')) {
        return f64::NAN;
    }
    text[..end].parse().unwrap_or(f64::NAN)
}

/// `calc()` of a product, with the length on either side, as pixels.
fn resolve_simple_calc(value: &str) -> String {
    let Some(parts) = simple_calc(value) else {
        return value.to_owned();
    };
    let (left, left_unit, right, right_unit) = parts;
    if !left_unit.is_empty() && !right_unit.is_empty() {
        return value.to_owned();
    }
    let left = parse_float(left);
    let right = parse_float(right);
    let unit = if !left_unit.is_empty() {
        left_unit
    } else if !right_unit.is_empty() {
        right_unit
    } else {
        "px"
    };
    if !left.is_finite() || !right.is_finite() {
        return value.to_owned();
    }
    let size = if unit == "rem" {
        left * right * 16.0
    } else {
        left * right
    };
    format!("{}px", js_json::number_to_string(size))
}

/// `/^calc\(\s*([-\d.]+)(rem|px)?\s*\*\s*([-\d.]+)(rem|px)?\s*\)$/`.
fn simple_calc(value: &str) -> Option<(&str, &str, &str, &str)> {
    let inner = value.strip_prefix("calc(")?.strip_suffix(')')?;
    let inner = inner.trim_start_matches(is_space);
    let number_end = |text: &str| {
        text.char_indices()
            .find(|(_, c)| !(c.is_ascii_digit() || *c == '-' || *c == '.'))
            .map_or(text.len(), |(at, _)| at)
    };
    let take_unit = |text: &str| -> (&str, usize) {
        for unit in ["rem", "px"] {
            if text.starts_with(unit) {
                return (if unit == "rem" { "rem" } else { "px" }, unit.len());
            }
        }
        ("", 0)
    };
    let left_end = number_end(inner);
    if left_end == 0 {
        return None;
    }
    let left = &inner[..left_end];
    let (left_unit, left_unit_len) = take_unit(&inner[left_end..]);
    let rest = inner[left_end + left_unit_len..].trim_start_matches(is_space);
    let rest = rest.strip_prefix('*')?.trim_start_matches(is_space);
    let right_end = number_end(rest);
    if right_end == 0 {
        return None;
    }
    let right = &rest[..right_end];
    let (right_unit, right_unit_len) = take_unit(&rest[right_end..]);
    let tail = &rest[right_end + right_unit_len..];
    tail.chars()
        .all(is_space)
        .then_some((left, left_unit, right, right_unit))
}

const BORDER_STYLES: [&str; 10] = [
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];

/// Shorthands as the longhands they set, in declaration order.
fn expand_style_shorthands(style: &StyleMap) -> StyleMap {
    let mut result = StyleMap::new();
    for (property, value) in style {
        result.insert(property.clone(), value.clone());
        for (key, longhand) in longhands_of(property, value) {
            result.insert(key, longhand);
        }
    }
    result
}

fn split(value: &str) -> Vec<String> {
    split_css_value(value.to_owned()).unwrap_or_default()
}

fn longhands_of(property: &str, value: &str) -> Vec<(String, String)> {
    if property == "margin" || property == "padding" {
        return box_sides(property, value);
    }
    for box_name in ["margin", "padding"] {
        for (axis, inline) in [("inline", true), ("block", false)] {
            if property == format!("{box_name}-{axis}") {
                return logical_sides(box_name, value, inline);
            }
        }
    }
    if property == "border" {
        return border_longhands(value);
    }
    if property == "background" {
        return split(value)
            .into_iter()
            .find(|part| is_color(part))
            .map(|color| vec![("background-color".to_owned(), color)])
            .unwrap_or_default();
    }
    Vec::new()
}

fn box_sides(property: &str, value: &str) -> Vec<(String, String)> {
    let parts = split(value);
    let top = parts.first();
    let right = parts.get(1).or(top);
    let bottom = parts.get(2).or(top);
    let left = parts.get(3).or(right);
    let (Some(top), Some(right), Some(bottom), Some(left)) = (top, right, bottom, left) else {
        return Vec::new();
    };
    vec![
        (format!("{property}-top"), top.clone()),
        (format!("{property}-right"), right.clone()),
        (format!("{property}-bottom"), bottom.clone()),
        (format!("{property}-left"), left.clone()),
    ]
}

fn logical_sides(box_name: &str, value: &str, inline: bool) -> Vec<(String, String)> {
    let parts = split(value);
    let first = parts.first();
    let second = parts.get(1).or(first);
    let (Some(first), Some(second)) = (first, second) else {
        return Vec::new();
    };
    let (start, end) = if inline {
        ("left", "right")
    } else {
        ("top", "bottom")
    };
    vec![
        (format!("{box_name}-{start}"), first.clone()),
        (format!("{box_name}-{end}"), second.clone()),
    ]
}

fn border_longhands(value: &str) -> Vec<(String, String)> {
    let parts = split(value);
    let mut longhands = Vec::new();
    if let Some(color) = parts.iter().find(|part| is_color(part)) {
        longhands.push(("border-color".to_owned(), color.clone()));
    }
    if let Some(width) = parts
        .iter()
        .find(|part| matches!(parse_css_number(Some((*part).clone())), Ok(Some(_))))
    {
        longhands.push(("border-width".to_owned(), width.clone()));
    }
    if let Some(style) = parts
        .iter()
        .find(|part| BORDER_STYLES.contains(&part.to_lowercase().as_str()))
    {
        longhands.push(("border-style".to_owned(), style.to_lowercase()));
    }
    longhands
}

/// Any CSS color, including `transparent`, which a shorthand may set on purpose.
fn is_color(value: &str) -> bool {
    sg_color::try_parse_color(value.to_owned(), None).is_ok_and(|color| color.is_some())
}

// ---- selectors ---------------------------------------------------------------------------------

/// A compound selector read with its escapes, as Tailwind escapes arbitrary values.
#[derive(Default)]
struct Compound {
    tag: String,
    id: Option<String>,
    classes: Vec<String>,
    /// A selector this runtime cannot match, such as an attribute or pseudo-class one.
    unsupported: bool,
}

/// Reads a CSS identifier from `start`, where a backslash makes the next character a literal.
fn read_identifier(chars: &[char], start: usize) -> (String, usize) {
    let mut value = String::new();
    let mut index = start;
    while index < chars.len() {
        let c = chars[index];
        if c == '\\' {
            if let Some(next) = chars.get(index + 1) {
                value.push(*next);
            }
            index += 2;
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            value.push(c);
            index += 1;
            continue;
        }
        break;
    }
    (value, index)
}

fn read_compound(selector: &str) -> Compound {
    let chars: Vec<char> = selector.chars().collect();
    let mut compound = Compound::default();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        if c == '.' || c == '#' {
            let (value, end) = read_identifier(&chars, index + 1);
            if value.is_empty() {
                compound.unsupported = true;
                return compound;
            }
            if c == '.' {
                compound.classes.push(value);
            } else {
                compound.id = Some(value);
            }
            index = end;
            continue;
        }
        if c == '*' {
            index += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let (value, end) = read_identifier(&chars, index);
            compound.tag = value;
            index = end;
            continue;
        }
        compound.unsupported = true;
        return compound;
    }
    compound
}

fn selector_specificity(selector: &str) -> i32 {
    let compound = read_compound(selector);
    i32::from(compound.id.is_some()) * 100
        + i32::try_from(compound.classes.len()).unwrap_or(i32::MAX) * 10
        + i32::from(!compound.tag.is_empty())
}

fn matches_simple_selector(element: &DesignElement, selector: &str) -> bool {
    let compound = read_compound(selector);
    if compound.unsupported {
        return false;
    }
    if let Some(id) = &compound.id
        && element.attrs.get("id") != Some(id)
    {
        return false;
    }
    let class_list: Vec<&str> = element
        .attrs
        .get("class")
        .map(|value| {
            value
                .split(is_space)
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if !compound
        .classes
        .iter()
        .all(|name| class_list.contains(&name.as_str()))
    {
        return false;
    }
    compound.tag.is_empty() || element.tag_name.to_lowercase() == compound.tag.to_lowercase()
}

struct SelectorStep {
    compound: String,
    /// How this compound relates to the one after it: `>` for a parent, space for any ancestor.
    child: bool,
}

/// A complex selector as its compounds, rightmost last; `None` when a combinator lacks a side.
fn selector_steps(selector: &str) -> Option<Vec<SelectorStep>> {
    let spaced = selector.replace('>', " > ");
    let mut steps: Vec<SelectorStep> = Vec::new();
    let mut pending = false;
    for token in spaced.split(is_space).filter(|token| !token.is_empty()) {
        if token == ">" {
            if pending || steps.is_empty() {
                return None;
            }
            pending = true;
            continue;
        }
        if let Some(previous) = steps.last_mut() {
            previous.child = pending;
        }
        steps.push(SelectorStep {
            compound: token.to_owned(),
            child: false,
        });
        pending = false;
    }
    (!pending).then_some(steps)
}

struct Ancestor<'a> {
    element: &'a DesignElement,
    parent: Option<&'a Ancestor<'a>>,
}

fn matches_selector(element: &DesignElement, selector: &str, parent: Option<&Ancestor>) -> bool {
    selector_steps(selector).is_some_and(|steps| {
        !steps.is_empty() && matches_steps(element, &steps, steps.len() - 1, parent)
    })
}

/// Whether the element matches the compound at `index` and some ancestors match those before.
fn matches_steps(
    element: &DesignElement,
    steps: &[SelectorStep],
    index: usize,
    parent: Option<&Ancestor>,
) -> bool {
    if !matches_simple_selector(element, &steps[index].compound) {
        return false;
    }
    if index == 0 {
        return true;
    }
    if steps[index - 1].child {
        return parent.is_some_and(|p| matches_steps(p.element, steps, index - 1, p.parent));
    }
    let mut ancestor = parent;
    while let Some(a) = ancestor {
        if matches_steps(a.element, steps, index - 1, a.parent) {
            return true;
        }
        ancestor = a.parent;
    }
    false
}

fn pick_inherited_style(style: &StyleMap) -> StyleMap {
    let mut inherited = StyleMap::new();
    for property in INHERITED_PROPERTIES {
        if let Some(value) = style.get(property)
            && !value.is_empty()
        {
            inherited.insert(property.to_owned(), value.clone());
        }
    }
    inherited
}

fn apply_computed_styles(
    node: &DesignNode,
    rules: &[HeadlessRule],
    parent: Option<&Ancestor>,
    inherited_style: &StyleMap,
    inherited_custom: &StyleMap,
) -> DesignNode {
    let DesignNode::Element(element) = node else {
        return node.clone();
    };
    let mut computed = pick_inherited_style(inherited_style);
    let mut matching: Vec<&HeadlessRule> = rules
        .iter()
        .filter(|rule| matches_selector(element, &rule.selector, parent))
        .collect();
    matching.sort_by(|a, b| {
        a.specificity
            .cmp(&b.specificity)
            .then(a.order.cmp(&b.order))
    });

    // Custom properties cascade and inherit like any property, so `var()` resolves per element.
    let mut custom = inherited_custom.clone();
    for rule in &matching {
        declare_custom_properties(&mut custom, &rule.declarations);
    }
    let empty = StyleMap::new();
    let inline = element.inline_style.as_ref().unwrap_or(&empty);
    declare_custom_properties(&mut custom, inline);

    for rule in &matching {
        for (key, value) in resolve_declarations(&rule.declarations, &custom) {
            computed.insert(key, value);
        }
    }
    for (key, value) in resolve_declarations(inline, &custom) {
        computed.insert(key, value);
    }

    let context = Ancestor { element, parent };
    let children = element
        .children
        .iter()
        .map(|child| apply_computed_styles(child, rules, Some(&context), &computed, &custom))
        .collect();
    DesignNode::Element(Box::new(DesignElement {
        tag_name: element.tag_name.clone(),
        attrs: element.attrs.clone(),
        children,
        inline_style: element.inline_style.clone(),
        computed_style: (!computed.is_empty()).then_some(computed),
    }))
}

fn collect_rules(css: &str) -> (Vec<HeadlessRule>, StyleMap) {
    let sheet = cssom::parse(css);
    let style_rules = cssom::style_rules(&sheet);
    let mut custom = StyleMap::new();
    for rule in &style_rules {
        if rule
            .selector_text
            .split(',')
            .any(|selector| trim(selector) == ":root")
        {
            declare_custom_properties(&mut custom, &declarations_of(rule));
        }
    }
    let mut order = 0;
    let mut rules = Vec::new();
    for rule in &style_rules {
        let declarations = declarations_of(rule);
        for selector in rule
            .selector_text
            .split(',')
            .map(trim)
            .filter(|s| !s.is_empty())
        {
            rules.push(HeadlessRule {
                selector: selector.to_owned(),
                specificity: selector_specificity(selector),
                order,
                declarations: declarations.clone(),
            });
            order += 1;
        }
    }
    (rules, custom)
}

/// `computeHeadlessStyles(document, cssText)`.
pub fn compute_headless_styles(document: &DesignDocument, css_text: &str) -> DesignDocument {
    let (rules, custom) = collect_rules(css_text);
    // A fragment has no document element, so `:root` reaches its elements through inheritance only.
    let mut root_style = StyleMap::new();
    for rule in rules.iter().filter(|rule| rule.selector == ":root") {
        for (key, value) in resolve_declarations(&rule.declarations, &custom) {
            root_style.insert(key, value);
        }
    }
    DesignDocument {
        children: document
            .children
            .iter()
            .map(|child| apply_computed_styles(child, &rules, None, &root_style, &custom))
            .collect(),
    }
}
