//! `packages/dom-css/src/behaviours/states/names.ts`: a CSS identifier from a layer name, and a
//! readable class per layer of the merged markup.

use std::collections::HashSet;

use crate::layers::{StateElement, StateNode};
use crate::model::StateStyles;
/// A combining mark: a separator to the word pattern, which matches letters, digits and emoji.
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// es-toolkit's `words`: an optional capital before a lowercase run, a digit run, a capital run
/// (its last capital joins the following lowercase), another letter run, or one emoji/symbol.
fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        if c.is_uppercase() {
            let mut end = index;
            while end < chars.len() && chars[end].is_uppercase() {
                end += 1;
            }
            if end < chars.len() && chars[end].is_lowercase() {
                if end - index == 1 {
                    let start = end;
                    end += 1;
                    while end < chars.len() && chars[end].is_lowercase() {
                        end += 1;
                    }
                    out.push(chars[index..end].iter().collect());
                    let _ = start;
                    index = end;
                    continue;
                }
                let lower_start = end - 1;
                if lower_start > index {
                    out.push(chars[index..lower_start].iter().collect());
                }
                index = lower_start;
                continue;
            }
            out.push(chars[index..end].iter().collect());
            index = end;
        } else if c.is_lowercase() || c.is_alphabetic() {
            let start = index;
            let mut end = index + 1;
            while end < chars.len() && chars[end].is_alphabetic() && !chars[end].is_uppercase() {
                end += 1;
            }
            out.push(chars[start..end].iter().collect());
            index = end;
        } else if c.is_ascii_digit() || c.is_numeric() {
            let start = index;
            let mut end = index + 1;
            while end < chars.len() && (chars[end].is_ascii_digit() || chars[end].is_numeric()) {
                end += 1;
            }
            out.push(chars[start..end].iter().collect());
            index = end;
        } else if c.is_whitespace() || c.is_ascii_punctuation() || is_mark(c) {
            index += 1;
        } else {
            out.push(c.to_string());
            index += 1;
        }
    }
    out
}

/// es-toolkit's `kebabCase`: words lowercased and joined with `-`.
fn kebab_case(text: &str) -> String {
    words(text)
        .iter()
        .map(|word| word.to_lowercase())
        .collect::<Vec<_>>()
        .join("-")
}

/// `cssName`: a CSS identifier, prefixed with `fallback` when it cannot start one.
pub fn css_name(text: &str, fallback: &str) -> String {
    let name: String = kebab_case(text)
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if name.starts_with(|c: char| c.is_ascii_lowercase()) {
        name
    } else if name.is_empty() {
        fallback.to_owned()
    } else {
        format!("{fallback}-{name}")
    }
}

/// `claimName(base, taken, { separator: '-' })`.
fn claim_name(base: &str, taken: &mut HashSet<String>) -> String {
    let mut name = base.to_owned();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base}-{n}");
        n += 1;
    }
    taken.insert(name.clone());
    name
}

/// `layerClassNames`: the root's class from the set's name, then one per element below it.
pub fn layer_class_names(styles: &StateStyles) -> Vec<(String, String)> {
    let root = css_name(&styles.name, "component");
    let mut taken = HashSet::from([root.clone()]);
    let mut names = vec![(styles.root.key.clone(), root.clone())];
    fn visit(
        element: &StateElement,
        root: &str,
        taken: &mut HashSet<String>,
        names: &mut Vec<(String, String)>,
    ) {
        for child in &element.children {
            let StateNode::Element(child) = child else {
                continue;
            };
            let class = claim_name(
                &format!("{root}__{}", css_name(&child.name, "layer")),
                taken,
            );
            names.push((child.key.clone(), class));
            visit(child, root, taken, names);
        }
    }
    visit(&styles.root, &root, &mut taken, &mut names);
    names
}

/// `propAttribute`: the `data-` attribute a generated component sets for a variant property.
pub fn prop_attribute(name: &str) -> String {
    format!("data-{}", css_name(name, "prop"))
}
