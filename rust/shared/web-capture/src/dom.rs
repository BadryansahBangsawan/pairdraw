//! A small DOM over `html-dom`'s parse5 tree: what the sanitizer and `hasWebContent` ask of
//! `document.body`, `querySelectorAll` and serialization.

use std::collections::HashSet;

use html_dom::{Element, Node};

/// Whether a node is an element whose tag is one of `tags`.
pub fn matches_tag(node: &Node, tags: &HashSet<&str>) -> bool {
    matches!(node, Node::Element(element) if tags.contains(element.tag.as_str()))
}

/// Whether an element matches a CSS selector of the forms the sanitizer uses: a comma list of
/// tag names (`a,b,c`), `*`, and a descendant list of those (`img, svg, picture, video, canvas`).
pub fn selector_tags(selector: &str) -> Vec<HashSet<String>> {
    selector
        .split(',')
        .map(|part| {
            part.split_whitespace()
                .map(|tag| tag.trim().to_ascii_lowercase())
                .collect::<HashSet<String>>()
        })
        .collect()
}

fn element_matches(element: &Element, alternatives: &[HashSet<String>]) -> bool {
    alternatives
        .iter()
        .any(|tags| tags.contains(element.tag.as_str()))
}

/// `querySelectorAll(selector)` for the tag-only selectors here: every matching element in
/// document order, as paths from the root list (ancestors' child indexes and whether a path
/// goes into a template's content).
pub fn query_selector_all(nodes: &[Node], selector: &str) -> Vec<Vec<usize>> {
    let alternatives = selector_tags(selector);
    let mut out = Vec::new();
    collect(nodes, &mut Vec::new(), &alternatives, &mut out);
    out
}

fn collect(
    nodes: &[Node],
    path: &mut Vec<usize>,
    alternatives: &[HashSet<String>],
    out: &mut Vec<Vec<usize>>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        if let Node::Element(element) = node {
            if element_matches(element, alternatives) {
                out.push(path.clone());
            }
            collect(&element.children, path, alternatives, out);
        }
        path.pop();
    }
}

/// The element at a path from `query_selector_all`.
pub fn element_at<'a>(nodes: &'a [Node], path: &[usize]) -> Option<&'a Element> {
    let (first, rest) = path.split_first()?;
    match nodes.get(*first)? {
        Node::Element(element) => {
            if rest.is_empty() {
                Some(element)
            } else {
                element_at(&element.children, rest)
            }
        }
        _ => None,
    }
}

fn remove_at(nodes: &mut Vec<Node>, path: &[usize]) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        nodes.remove(*first);
        return;
    }
    if let Some(Node::Element(element)) = nodes.get_mut(*first) {
        remove_at(&mut element.children, rest);
    }
}

/// Removes every element a selector matches, in one pass over the tree.
pub fn remove_matching(nodes: &mut Vec<Node>, selector: &str) -> usize {
    let alternatives = selector_tags(selector);
    let mut count = 0;
    remove_collect(nodes, &alternatives, &mut count);
    count
}

fn remove_collect(
    nodes: &mut Vec<Node>,
    alternatives: &[HashSet<String>],
    count: &mut usize,
) -> bool {
    let mut index = 0;
    while index < nodes.len() {
        let remove = match &nodes[index] {
            Node::Element(element) => element_matches(element, alternatives),
            _ => false,
        };
        if remove {
            nodes.remove(index);
            *count += 1;
            continue;
        }
        if let Node::Element(element) = &mut nodes[index] {
            remove_collect(&mut element.children, alternatives, count);
        }
        index += 1;
    }
    false
}

/// Removes an element by path from `query_selector_all`; paths are found again, since removing
/// one shifts the next ones.
pub fn remove_paths(nodes: &mut Vec<Node>, paths: &[Vec<usize>]) {
    let mut sorted = paths.to_vec();
    sorted.sort();
    for path in sorted.iter().rev() {
        remove_at(nodes, path);
    }
}

/// `element.attributes`: name and value pairs, in the parser's order.
pub fn attributes(element: &Element) -> Vec<(String, String)> {
    element
        .attrs
        .iter()
        .map(|attr| (attr.name.clone(), attr.value.clone()))
        .collect()
}

pub fn set_attribute(element: &mut Element, name: &str, value: &str) {
    if let Some(attr) = element.attrs.iter_mut().find(|attr| attr.name == name) {
        attr.value = value.to_owned();
    } else {
        element.attrs.push(html_dom::Attr {
            name: name.to_owned(),
            value: value.to_owned(),
            namespace: None,
            prefix: None,
        });
    }
}

pub fn remove_attribute(element: &mut Element, name: &str) {
    element.attrs.retain(|attr| attr.name != name);
}

pub fn get_attribute<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// The text content of a node, as `Node.textContent`.
pub fn text_content(node: &Node) -> String {
    let mut out = String::new();
    text_into(node, &mut out);
    out
}

fn text_into(node: &Node, out: &mut String) {
    match node {
        Node::Text(text) => out.push_str(text),
        Node::Element(element) => {
            for child in &element.children {
                text_into(child, out);
            }
        }
        Node::Comment(_) | Node::Doctype { .. } => {}
    }
}

/// `document.body`: the first `body` element in the tree.
pub fn body(nodes: &[Node]) -> Option<&Element> {
    for node in nodes {
        if let Node::Element(element) = node {
            if element.tag == "body" {
                return Some(element);
            }
            if let Some(found) = body(&element.children) {
                return Some(found);
            }
        }
    }
    None
}

/// `document.body.innerHTML`: the body's children serialized.
pub fn body_inner_html(nodes: &[Node]) -> String {
    match body(nodes) {
        Some(element) => html_dom::serialize::serialize_nodes(&element.children),
        None => String::new(),
    }
}
