//! `src/app/editor/tokens/css-expression.ts`: what a CSS expression comes to, computed by the
//! browser with the tokens it names (`measure`), and whether it depends on the window or text.

use std::sync::LazyLock;

use dom_css_tokens::{token_property, value_tokens};
use regex::Regex;

use crate::text::js_parse_float;

/// Units that resolve against the window, a container or the text, which a preview can only
/// approximate. `rem` is exact: tokens and the app both take the root as 16px.
static APPROXIMATE_UNITS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:[0-9](?:[sld]?v(?:w|h|i|b|min|max)|cq\w+|em|ex|ch|lh)\b)")
        .unwrap_or_else(|_| Regex::new(r"a^").unwrap_or_else(|_| unreachable!()))
});

fn approximate(text: &str) -> bool {
    APPROXIMATE_UNITS.is_match(text)
}

/// What a CSS expression comes to, computed by the browser with the tokens it names.
#[derive(Clone, Debug, PartialEq)]
pub struct CssExpressionPreview {
    /// The value in stored units, as a number token holds it: pixels, milliseconds, degrees.
    pub value: f64,
    /// Whether it depends on the window or the text, so it holds only where it was computed.
    pub approximate: bool,
}

/// The browser probe that computes an expression: `(property, css, variables) -> computed`.
pub type MeasureFn<'a> = dyn FnMut(&str, &str, &[(String, String)]) -> String + 'a;

/// `cssExpressionPreview(css, unit, tokens, measure)`.
///
/// `measure` applies the value to `property` with those custom properties and reads the computed
/// value; `tokens` maps custom property names to values. Percentages, which resolve against a
/// container, have no preview.
pub fn css_expression_preview(
    css: &str,
    unit: &str,
    tokens: &[(String, String)],
    measure: &mut MeasureFn<'_>,
) -> Option<CssExpressionPreview> {
    if unit == "%" || css.contains('%') {
        return None;
    }
    let property = property_for(unit)?;
    let names: Vec<String> = value_tokens(css)
        .iter()
        .filter_map(token_property)
        .collect();
    let mut variables: Vec<(String, String)> = Vec::new();
    let lookup = |name: &str| {
        tokens
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    for name in &names {
        let Some(value) = lookup(name) else { continue };
        if value.is_empty() {
            continue;
        }
        if !variables.iter().any(|(key, _)| key == name) {
            variables.push((name.clone(), value.to_owned()));
        }
    }
    let unique_names: std::collections::HashSet<&String> = names.iter().collect();
    if variables.len() != unique_names.len() {
        return None;
    }
    let computed = measure(property, css, &variables);
    let number = js_parse_float(&computed);
    if !number.is_finite() {
        return None;
    }
    // Durations compute in seconds; the token holds milliseconds unless its unit is seconds.
    let value = if property == "transition-duration" && unit == "ms" {
        number * 1000.0
    } else {
        number
    };
    let approximate = approximate(css) || variables.iter().any(|(_, text)| approximate(text));
    Some(CssExpressionPreview { value, approximate })
}

/// `TOKEN_UNIT_PROPERTY[unit]`: `none: 'scale'`, lengths `'width'`, times
/// `'transition-duration'`, angles `'rotate'`.
fn property_for(unit: &str) -> Option<&'static str> {
    match unit {
        "none" => Some("scale"),
        "px" | "rem" | "%" => Some("width"),
        "ms" | "s" => Some("transition-duration"),
        "deg" => Some("rotate"),
        _ => None,
    }
}
