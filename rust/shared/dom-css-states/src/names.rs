//! `packages/dom-css/src/behaviours/states/names.ts`: a CSS identifier from a layer name, and a
//! readable class per layer of the merged markup.

use std::collections::HashSet;

use crate::layers::{StateElement, StateNode};
use crate::model::StateStyles;

/// es-toolkit's `kebabCase`: its `words` lowercased and joined with `-`.
pub fn kebab_case(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    es_toolkit::words(&units)
        .iter()
        .map(|word| String::from_utf16_lossy(word).to_lowercase())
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
