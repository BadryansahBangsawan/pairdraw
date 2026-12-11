//! `parseFeatureCondition` and `featureConditionCSS` (`packages/dom-css/src/tokens/conditions.ts`):
//! the one `@media`/`@container` feature a condition tests, read the way css-tree 3.2.1 reads it,
//! including the parse errors that make the TS return `undefined`.

#![forbid(unsafe_code)]

use serde::Serialize;

use crate::css::Kind;
use crate::parse::{Parser, dimension_parts};

/// What a feature is tested against.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum FeatureValue {
    Keyword { name: String },
    Dimension { value: f64, unit: String },
}

/// An at-rule that tests one feature.
#[derive(Clone, Serialize)]
pub struct FeatureCondition {
    pub rule: String,
    pub feature: String,
    pub value: FeatureValue,
}

/// The condition as the stylesheet writes it.
pub fn feature_condition_css(condition: &FeatureCondition) -> String {
    let written = match &condition.value {
        FeatureValue::Keyword { name } => name.clone(),
        FeatureValue::Dimension { value, unit } => {
            format!("{}{unit}", js_json::number_to_string(*value))
        }
    };
    format!("@{} ({}: {written})", condition.rule, condition.feature)
}

enum ValueInput {
    None,
    Keyword(String),
    Number,
    Dimension { value: f64, unit: String },
}

struct FeatureInput {
    name: String,
    value: ValueInput,
}

enum ConditionChild {
    Feature(FeatureInput),
    Other,
}

/// `parseFeatureCondition`: undefined for anything but one `@media` or unnamed `@container` rule
/// testing one feature, and for any input css-tree reports a parse error on.
pub fn parse_feature_condition(css: &str) -> Option<FeatureCondition> {
    let input = format!("{css}{{}}");
    let units = crate::css::units(&input);
    let parser = Parser::new(&units);
    let mut index = parser.skip_sc(0);
    if parser.kind(index) != Some(Kind::AtKeyword) {
        return None;
    }
    let rule = parser
        .slice(parser.start(index) + 1, parser.end(index))
        .to_lowercase();
    if rule != "media" && rule != "container" {
        return None;
    }
    index = parser.skip_sc(index + 1);
    let children = if rule == "media" {
        if parser.kind(index) == Some(Kind::Ident)
            && parser.lookup_non_sc(index, 1) != Some(Kind::LParen)
        {
            // A media type or modifier: `onlyFeature` never accepts one.
            return None;
        }
        let (children, next) = parse_condition(&parser, index)?;
        if parser.kind(parser.skip_sc(next)) == Some(Kind::Comma) {
            return None;
        }
        index = next;
        children
    } else {
        // A named container puts an identifier before the condition, which `onlyFeature`
        // refuses, so only an unnamed `@container` can test one feature.
        if parser.kind(index) == Some(Kind::Ident) {
            return None;
        }
        let (children, next) = parse_condition(&parser, index)?;
        index = next;
        children
    };
    index = parser.skip_sc(index);
    // The appended block must be the empty block and nothing may follow it.
    if parser.kind(index) != Some(Kind::LBrace) {
        return None;
    }
    index = parser.skip_sc(index + 1);
    if parser.kind(index) != Some(Kind::RBrace) {
        return None;
    }
    index = parser.skip_sc(index + 1);
    if index < parser.len() {
        return None;
    }
    let mut children = children.into_iter();
    let Some(ConditionChild::Feature(feature)) = children.next() else {
        return None;
    };
    if children.next().is_some() {
        return None;
    }
    let value = match feature.value {
        ValueInput::Keyword(name) => FeatureValue::Keyword {
            name: name.to_lowercase(),
        },
        ValueInput::Dimension { value, unit } => {
            if !value.is_finite() {
                return None;
            }
            FeatureValue::Dimension {
                value,
                unit: unit.to_lowercase(),
            }
        }
        ValueInput::Number | ValueInput::None => return None,
    };
    Some(FeatureCondition {
        rule,
        feature: feature.name.to_lowercase(),
        value,
    })
}

fn parse_condition(parser: &Parser<'_>, start: usize) -> Option<(Vec<ConditionChild>, usize)> {
    let mut children = Vec::new();
    let mut index = parser.skip_sc(start);
    loop {
        match parser.kind(index)? {
            Kind::Ident => {
                children.push(ConditionChild::Other);
                index = parser.skip_sc(index + 1);
            }
            Kind::LParen => {
                let (feature, next) = parse_feature(parser, index)?;
                children.push(ConditionChild::Feature(feature));
                index = parser.skip_sc(next);
            }
            Kind::Function => return None,
            _ => break,
        }
    }
    if children.is_empty() {
        return None;
    }
    Some((children, index))
}

/// One `( name : value )` feature. Anything css-tree would read as a range, a general-enclosed
/// function or a fallback is refused: none of them can become a `Feature`.
fn parse_feature(parser: &Parser<'_>, open: usize) -> Option<(FeatureInput, usize)> {
    let mut index = parser.skip_sc(open + 1);
    if parser.kind(index) != Some(Kind::Ident) {
        return None;
    }
    let name = parser.slice(parser.start(index), parser.end(index));
    index = parser.skip_sc(index + 1);
    let mut value = ValueInput::None;
    if parser.kind(index) != Some(Kind::RParen) {
        if parser.kind(index) != Some(Kind::Colon) {
            return None;
        }
        index = parser.skip_sc(index + 1);
        match parser.kind(index)? {
            Kind::Ident => {
                value = ValueInput::Keyword(parser.slice(parser.start(index), parser.end(index)));
                index += 1;
            }
            Kind::Dimension => {
                let token = &parser.at[parser.start(index)..parser.end(index)];
                let (number, unit) = dimension_parts(token);
                value = ValueInput::Dimension {
                    value: js_value::ops::string_to_number(number),
                    unit: crate::css::text(unit),
                };
                index += 1;
            }
            Kind::Number => {
                value = ValueInput::Number;
                index += 1;
            }
            Kind::Function => return None,
            _ => return None,
        }
        index = parser.skip_sc(index);
    }
    if parser.kind(index) != Some(Kind::RParen) {
        return None;
    }
    Some((FeatureInput { name, value }, index + 1))
}
