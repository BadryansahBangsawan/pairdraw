//! The css-tree subset `readCustomProperties` reads: `packages/dom-css/src/tokens/custom-properties.ts`
//! and its four css-tree exports, ported from css-tree 3.2.1's behaviour.
//!
//! `readCustomProperties` reads the base set (`:root`, `html`, `:host`, `@theme`), a selector mode
//! and a `:root` block inside `@media`, `@supports` and `@container`, also inside `@layer`; anything
//! else that declares custom properties is listed in `skipped`. Comments, `!important`, escapes and
//! unterminated input behave as css-tree parses them.

#![forbid(unsafe_code)]

mod css;
pub mod expression;
mod feature;
mod parse;

use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

use core_token_stylesheet::token_slug;
use css::{Kind, is_css_whitespace, is_js_whitespace, text, units};
use parse::{AttributeValue, Child, Parser, Part, Prelude, Selector};

pub use expression::{ValueToken, ValueTokenKind, parse_css_name, token_property, value_tokens};
pub use feature::{FeatureCondition, FeatureValue, feature_condition_css, parse_feature_condition};

/// The attribute and value a lone `[name="value"]` selector switches on.
#[derive(Clone, Deserialize, Serialize)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

/// `Collection: Mode` from a comment just above a mode's block.
#[derive(Clone, Serialize)]
pub struct Label {
    pub collection: String,
    pub mode: String,
}

/// One custom property a stylesheet declares.
#[derive(Clone, Serialize)]
pub struct Declaration {
    /// The property without its leading `--`.
    pub name: String,
    /// The value as written, trimmed, without `!important`.
    pub value: String,
    /// Where the trimmed value sits in the source.
    pub start: usize,
    pub end: usize,
}

/// A block of custom properties and the scope it applies in.
#[derive(Serialize)]
pub struct Scope {
    /// Null for the base set.
    pub condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attribute: Option<Attribute>,
    #[serde(serialize_with = "serialize_label")]
    pub label: Option<Label>,
    pub declarations: Vec<Declaration>,
    #[serde(rename = "insertAt")]
    pub insert_at: usize,
    pub indent: String,
}

/// The custom properties a stylesheet declares, by scope.
#[derive(Serialize)]
pub struct Sheet {
    pub scopes: Vec<Scope>,
    pub skipped: Vec<String>,
}

/// The TS keeps `label` as an own property whose value is `undefined` when nothing labels the
/// block; the binding's marker spelling carries that across.
fn serialize_label<S: Serializer>(label: &Option<Label>, serializer: S) -> Result<S::Ok, S::Error> {
    match label {
        Some(label) => label.serialize(serializer),
        None => {
            let mut map = serializer.serialize_map(Some(1))?;
            map.serialize_entry("$undefined", &true)?;
            map.end()
        }
    }
}

const CONDITION_AT_RULES: [&str; 3] = ["media", "supports", "container"];
const ROOT_PSEUDO_CLASSES: [&str; 2] = ["root", "host"];

struct Comment {
    text: String,
    end: usize,
}

struct Reader<'a> {
    parser: &'a Parser<'a>,
    comments: Vec<Comment>,
    sheet: Sheet,
}

/// `readCustomProperties(css)`.
pub fn read_custom_properties(css: &str) -> Sheet {
    let units = units(css);
    let parser = Parser::new(&units);
    let comments = parser
        .tokens
        .iter()
        .filter(|token| token.kind == Kind::Comment)
        .map(|token| {
            let closes = token.end >= 2
                && parser.at[token.end - 2] == 0x002a
                && parser.at[token.end - 1] == 0x002f;
            let inner_end = if closes { token.end - 2 } else { token.end };
            let inner_start = (token.start + 2).min(inner_end);
            Comment {
                text: text(&parser.at[inner_start..inner_end]),
                end: token.end,
            }
        })
        .collect();
    let children = parser.style_sheet();
    let mut reader = Reader {
        parser: &parser,
        comments,
        sheet: Sheet {
            scopes: Vec::new(),
            skipped: Vec::new(),
        },
    };
    reader.read_nodes(&children);
    reader.sheet
}

/// `modeConditionName(condition, attribute)`.
pub fn mode_condition_name(condition: &str, attribute: Option<&Attribute>) -> Option<String> {
    if let Some(attribute) = attribute {
        return Some(attribute.value.clone());
    }
    if let Some(name) = class_name(condition) {
        return Some(name);
    }
    let feature = parse_feature_condition(condition)?;
    if feature.feature != "prefers-color-scheme" {
        return None;
    }
    match feature.value {
        FeatureValue::Keyword { name } => Some(name),
        FeatureValue::Dimension { .. } => None,
    }
}

/// `modeConditionKey(condition)`: the condition in the form `readCustomProperties` gives it.
pub fn mode_condition_key(condition: &str) -> String {
    let trimmed = js_trim(condition);
    let probe = if trimmed.starts_with('@') {
        format!("{trimmed} {{ :root {{ --probe: 0 }} }}")
    } else {
        format!("{trimmed} {{ --probe: 0 }}")
    };
    read_custom_properties(&probe)
        .scopes
        .first()
        .and_then(|scope| scope.condition.clone())
        .unwrap_or_else(|| trimmed.to_string())
}

/// `^\.(-?[_a-z][\w-]*)$` with JavaScript's `i` flag.
fn class_name(condition: &str) -> Option<String> {
    let rest = condition.strip_prefix('.')?;
    let mut chars = rest.chars();
    let first = chars.next()?;
    let mut allowed = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
    if first != '-' && !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    if first == '-' {
        let next = chars.next()?;
        if !(next.is_ascii_alphabetic() || next == '_') {
            return None;
        }
    }
    if !chars.all(&mut allowed) {
        return None;
    }
    Some(rest.to_string())
}

impl Reader<'_> {
    fn read_nodes(&mut self, nodes: &[Child]) {
        for node in nodes {
            match node {
                Child::Rule(rule) => self.read_rule(rule),
                Child::AtRule(rule) => self.read_at_rule(rule),
                _ => {}
            }
        }
    }

    /// A rule at the top of the sheet or of a `@layer`.
    fn read_rule(&mut self, rule: &parse::Rule) {
        if !declares_custom_properties(&rule.block.children) {
            return;
        }
        let selectors = match &rule.prelude {
            Prelude::Raw(span) => {
                self.sheet.skipped.push(self.parser.text(*span));
                return;
            }
            Prelude::Selectors(list) => &list.selectors,
        };
        if selectors.iter().any(is_root_selector) {
            self.add_scope(&rule.block, None, None, rule.start, &rule.block.children);
            return;
        }
        let conditions: Vec<Option<String>> =
            selectors.iter().map(|s| self.mode_selector(s)).collect();
        if conditions.is_empty() || conditions.iter().any(Option::is_none) {
            if let Some(span) = rule.prelude.span() {
                self.sheet.skipped.push(self.parser.text(span));
            }
            return;
        }
        let attribute = if selectors.len() == 1 {
            attribute_of(&selectors[0])
        } else {
            None
        };
        let condition = match &attribute {
            Some(attribute) => {
                format!(
                    "[{}=\"{}\"]",
                    attribute.name,
                    escape_attribute(&attribute.value)
                )
            }
            None => conditions
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", "),
        };
        self.add_scope(
            &rule.block,
            Some(condition),
            attribute,
            rule.start,
            &rule.block.children,
        );
    }

    fn read_at_rule(&mut self, rule: &parse::AtRule) {
        let name = rule.name.to_lowercase();
        if name == "layer" {
            if let Some(block) = &rule.block {
                self.read_nodes(&block.children);
            }
            return;
        }
        let Some(block) = &rule.block else {
            return;
        };
        if !CONDITION_AT_RULES.contains(&name.as_str()) {
            let declared = self.declared_children(block);
            if !declares_custom_properties(&declared) {
                return;
            }
            if name == "theme" {
                self.add_scope(block, None, None, rule.start, &declared);
            } else {
                self.sheet
                    .skipped
                    .push(header_trimmed(self.parser, rule.start, rule.end));
            }
            return;
        }
        if !declares_custom_properties(&block.children) {
            return;
        }
        let condition = self.at_rule_condition(rule);
        let label_at = rule.start;
        for child in &block.children {
            let root_rule = match child {
                Child::Rule(rule) => match &rule.prelude {
                    Prelude::Selectors(list)
                        if !list.selectors.is_empty()
                            && list.selectors.iter().all(is_root_selector) =>
                    {
                        Some(rule)
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(root) = root_rule {
                self.add_scope(
                    &root.block,
                    Some(condition.clone()),
                    None,
                    label_at,
                    &root.block.children,
                );
                continue;
            }
            if declares_custom_properties(std::slice::from_ref(child)) {
                let header = child_header(self.parser, child);
                self.sheet.skipped.push(format!("{condition} {header}"));
            }
        }
    }

    /// The block re-read as a declaration list, as `declarationList()` does.
    fn declared_children(&self, block: &parse::Block) -> Vec<Child> {
        let start = (block.start + 1).min(self.parser.at.len());
        let end = block.end.saturating_sub(1).max(start);
        let sub = Parser::new(&self.parser.at[start..end]);
        let mut children = sub.declaration_list(0, sub.len());
        shift_declarations(&mut children, start);
        children
    }

    fn at_rule_condition(&self, rule: &parse::AtRule) -> String {
        let prelude = rule
            .prelude
            .map(|span| self.parser.text(span))
            .unwrap_or_default();
        let collapsed = collapse_spaces(&prelude);
        let written = format!("@{} {collapsed}", rule.name.to_lowercase());
        match parse_feature_condition(&written) {
            Some(feature) => feature_condition_css(&feature),
            None => written,
        }
    }

    fn mode_selector(&self, selector: &Selector) -> Option<String> {
        if selector.parts.iter().any(Part::is_combinator) {
            return None;
        }
        let parts = match selector.parts.first() {
            Some(part) if is_root_simple(part) => &selector.parts[1..],
            _ => selector.parts.as_slice(),
        };
        let first = parts.first()?.span()?;
        let last = parts.last()?.span()?;
        Some(self.parser.slice(first.start, last.end))
    }

    fn add_scope(
        &mut self,
        block: &parse::Block,
        condition: Option<String>,
        attribute: Option<Attribute>,
        label_at: usize,
        children: &[Child],
    ) {
        let declarations = self.declarations_of(children);
        let Some(first) = declarations.first() else {
            return;
        };
        let indent = indent_at(self.parser, first.start);
        let label = self.label_before(label_at, condition.as_deref(), attribute.as_ref());
        self.sheet.scopes.push(Scope {
            condition,
            attribute,
            label,
            declarations,
            insert_at: block.end.saturating_sub(1),
            indent,
        });
    }

    fn declarations_of(&self, children: &[Child]) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for child in children {
            let Child::Declaration(node) = child else {
                continue;
            };
            let property = &node.property;
            if !property.starts_with("--") {
                continue;
            }
            let property_units = property.encode_utf16().count();
            if property_units <= 2 || property.contains('*') {
                continue;
            }
            let raw = &self.parser.at[node.value.start..node.value.end];
            let trimmed = trim_units(raw);
            if trimmed.is_empty() {
                continue;
            }
            let start = node.value.start + trim_start_len(raw);
            declarations.push(Declaration {
                name: property[2..].to_string(),
                value: text(trimmed),
                start,
                end: start + trimmed.len(),
            });
        }
        declarations
    }

    /// The comment just above a mode's block, read as its `Collection: Mode` label.
    fn label_before(
        &self,
        label_at: usize,
        condition: Option<&str>,
        attribute: Option<&Attribute>,
    ) -> Option<Label> {
        let condition = condition?;
        let comment = self
            .comments
            .iter()
            .rev()
            .find(|comment| comment.end <= label_at)?;
        if !js_trim(&self.parser.slice(comment.end, label_at)).is_empty() {
            return None;
        }
        let label = parse_label(&comment.text)?;
        let named = mode_condition_name(condition, attribute);
        let fits = match named {
            None => true,
            Some(named) => {
                let same = token_slug(&named)
                    .ok()
                    .zip(token_slug(&label.mode).ok())
                    .is_some_and(|(named, mode)| named == mode);
                let attribute_fits = attribute.is_some_and(|attribute| {
                    token_slug(&label.collection)
                        .is_ok_and(|collection| attribute.name == format!("data-{collection}"))
                });
                same || attribute_fits
            }
        };
        fits.then_some(label)
    }
}

fn shift_declarations(children: &mut [Child], delta: usize) {
    for child in children {
        if let Child::Declaration(declaration) = child {
            declaration.start += delta;
            declaration.end += delta;
            declaration.value.start += delta;
            declaration.value.end += delta;
        }
    }
}

/// `Collection: Mode` with the spaces the stylesheet writes around it.
fn parse_label(text: &str) -> Option<Label> {
    let inner = text.strip_prefix(' ')?.strip_suffix(' ')?;
    let (collection, rest) = inner.split_once(':')?;
    let mode = rest.strip_prefix(' ')?;
    if collection.is_empty() || mode.is_empty() || collection.contains('\n') || mode.contains('\n')
    {
        return None;
    }
    Some(Label {
        collection: collection.to_string(),
        mode: mode.to_string(),
    })
}

/// `[name="value"]`'s value, with css-tree's escaping of the string it decoded.
fn escape_attribute(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn is_root_selector(selector: &Selector) -> bool {
    selector.parts.len() == 1 && is_root_simple(&selector.parts[0])
}

fn is_root_simple(part: &Part) -> bool {
    match part {
        Part::Type { name, .. } => name.to_lowercase() == "html",
        Part::PseudoClass {
            name,
            functional: false,
            ..
        } => ROOT_PSEUDO_CLASSES.contains(&name.to_lowercase().as_str()),
        _ => false,
    }
}

fn attribute_of(selector: &Selector) -> Option<Attribute> {
    let parts = match selector.parts.first() {
        Some(part) if is_root_simple(part) => &selector.parts[1..],
        _ => selector.parts.as_slice(),
    };
    if parts.len() != 1 {
        return None;
    }
    let Part::Attribute {
        name,
        matcher,
        value,
        ..
    } = &parts[0]
    else {
        return None;
    };
    if matcher.as_deref() != Some("=") {
        return None;
    }
    let value = match value {
        AttributeValue::String(value) => value.clone(),
        AttributeValue::Identifier(value) => value.clone(),
        AttributeValue::None => return None,
    };
    Some(Attribute {
        name: name.clone(),
        value,
    })
}

/// `declaresCustomProperties`: a declaration of a custom property, however deep in rules and
/// at-rules of the block.
fn declares_custom_properties(nodes: &[Child]) -> bool {
    nodes.iter().any(|node| match node {
        Child::Declaration(declaration) => declaration.property.starts_with("--"),
        Child::Rule(rule) => declares_custom_properties(&rule.block.children),
        Child::AtRule(rule) => rule
            .block
            .as_ref()
            .is_some_and(|block| declares_custom_properties(&block.children)),
        Child::Raw => false,
    })
}

/// The span from a node's start to its first `{`, trimmed as JavaScript trims.
fn header_trimmed(parser: &Parser<'_>, start: usize, end: usize) -> String {
    let units = &parser.at[start.min(parser.at.len())..end.min(parser.at.len())];
    let head = match units.iter().position(|unit| *unit == 0x007b) {
        Some(brace) => &units[..brace],
        None => units,
    };
    js_trim(&text(head)).to_string()
}

fn child_header(parser: &Parser<'_>, child: &Child) -> String {
    match child {
        Child::Declaration(node) => header_trimmed(parser, node.start, node.end),
        Child::Rule(node) => header_trimmed(parser, node.start, node.end),
        Child::AtRule(node) => header_trimmed(parser, node.start, node.end),
        Child::Raw => String::new(),
    }
}

/// The whitespace a line starts with.
fn indent_at(parser: &Parser<'_>, offset: usize) -> String {
    let mut line_start = 0;
    let mut index = offset.min(parser.at.len());
    while index > 0 {
        index -= 1;
        if parser.at[index] == 0x000a {
            line_start = index + 1;
            break;
        }
    }
    let mut end = line_start;
    while end < parser.at.len() && matches!(parser.at[end], 0x0020 | 0x0009) {
        end += 1;
    }
    text(&parser.at[line_start..end])
}

fn is_js_space(ch: char) -> bool {
    u32::from(ch) <= 0xffff && is_js_whitespace(ch as u16)
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

fn trim_units(units: &[u16]) -> &[u16] {
    let start = units.iter().position(|unit| !is_js_whitespace(*unit));
    let Some(start) = start else {
        return &[];
    };
    let end = units
        .iter()
        .rposition(|unit| !is_js_whitespace(*unit))
        .map_or(0, |index| index + 1);
    &units[start..end]
}

fn trim_start_len(units: &[u16]) -> usize {
    units
        .iter()
        .position(|unit| !is_js_whitespace(*unit))
        .unwrap_or(units.len())
}

/// `text.replaceAll(/\s+/g, ' ')`: css whitespace runs become one space, then the result is
/// trimmed as JavaScript trims.
fn collapse_spaces(source: &str) -> String {
    let units: Vec<u16> = source.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut in_space = false;
    for unit in units {
        if is_css_whitespace(unit) || is_js_whitespace(unit) {
            if !in_space {
                out.push(0x0020);
                in_space = true;
            }
        } else {
            out.push(unit);
            in_space = false;
        }
    }
    js_trim(&text(&out)).to_string()
}
