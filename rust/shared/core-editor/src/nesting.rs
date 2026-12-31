//! How deep an agent may nest layers. The layout, the canvas, the files and undo call themselves once per level, on
//! the thread of the window. It has room for thousands (`rust/desktop/src/stack.rs`); on the 8 MB another program
//! gives its first thread, or the app itself where a Linux allows no more, a design of about 1,200 levels ends it. The
//! limit is the same on every system, so that a file opens on all of them.

use std::collections::HashMap;

use scene_graph::types::{JsString, SceneNode};

/// The most layers in one another, the outermost included.
pub const MOST_NESTED: usize = 400;

pub fn too_deep(levels: usize) -> Option<String> {
    (levels > MOST_NESTED).then(|| {
        format!(
            "Layers would be nested {levels} deep; {MOST_NESTED} is the most. Nothing was changed. Nest fewer layers in one another."
        )
    })
}

/// How many layers a layer is in, itself included; a page is none.
pub fn level_of<'a>(id: &JsString, node: impl Fn(&JsString) -> Option<&'a SceneNode>) -> usize {
    let mut level = 0_usize;
    let mut current = node(id);
    while let Some(layer) = current {
        let parent = layer.parent_id.value().and_then(Option::as_ref);
        let Some(parent) = parent.and_then(&node) else {
            break;
        };
        level += 1;
        current = Some(parent);
    }
    // The page and the document are no layers.
    level.saturating_sub(1)
}

/// The deepest level of `nodes`.
pub fn deepest<'a>(nodes: impl Iterator<Item = &'a SceneNode>) -> usize {
    let parents: HashMap<&JsString, &JsString> = nodes
        .filter_map(|node| Some((node.id.value()?, node.parent_id.value()?.as_ref()?)))
        .collect();
    let mut levels: HashMap<&JsString, usize> = HashMap::with_capacity(parents.len());
    let mut deepest = 0_usize;
    let mut path = Vec::new();
    for id in parents.keys() {
        let mut current = *id;
        let mut level = loop {
            if let Some(level) = levels.get(current) {
                break *level;
            }
            let Some(parent) = parents.get(current) else {
                break 0;
            };
            path.push(current);
            // A file with a layer in itself is not this one's to judge.
            if path.len() > parents.len() {
                break 0;
            }
            current = parent;
        };
        while let Some(id) = path.pop() {
            level += 1;
            levels.insert(id, level);
        }
        deepest = deepest.max(level);
    }
    deepest.saturating_sub(1)
}

/// How deep the elements of `source` nest, which is XML.
pub fn levels_of_markup(source: &str) -> usize {
    let mut deepest = 0_usize;
    let mut level = 0_usize;
    let mut rest = source;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->")
        } else if rest.starts_with("<![CDATA[") {
            rest.find("]]>")
        } else {
            let mut quote = None;
            rest.find(|letter: char| {
                match quote {
                    Some(open) if open == letter => quote = None,
                    None if matches!(letter, '"' | '\'') => quote = Some(letter),
                    _ => {}
                }
                quote.is_none() && letter == '>'
            })
        };
        let Some(end) = end else { break };
        let tag = &rest[..end];
        if tag.starts_with("</") {
            level = level.saturating_sub(1);
        } else if !tag.starts_with("<!") && !tag.starts_with("<?") {
            deepest = deepest.max(level + 1);
            level += usize::from(!tag.ends_with('/'));
        }
        rest = &rest[end..];
    }
    deepest
}

#[cfg(test)]
mod tests {
    use super::levels_of_markup;

    #[test]
    fn markup_nests_by_its_elements() {
        assert_eq!(levels_of_markup("none"), 0);
        assert_eq!(levels_of_markup("<svg><g><path/></g><g/></svg>"), 3);
        let marks = "<?xml?><!DOCTYPE svg><svg a='<g>'><!-- <g><g> --><![CDATA[<g><g>]]></svg>";
        assert_eq!(levels_of_markup(marks), 1);
    }
}
