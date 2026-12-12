//! `packages/core/src/io/formats/code/` and the styling half of
//! `packages/dom-css/src/import/jsx/runtime.ts`: the reader's tree as a `DesignDocument`, the
//! Tailwind stylesheet input, and the report's counters.

use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use serde_json::Value;

/// `emptyReport` plus the paste's own counters, serialized in the TypeScript order.
pub struct CodeReport {
    pub placeholders: usize,
    pub components_as_frames: usize,
    pub dropped_props: usize,
    pub approximations: usize,
    pub images_as_placeholders: usize,
    pub layers: usize,
    pub variants_stripped: usize,
    pub tokens_bound: usize,
    pub tokens_ambiguous: usize,
}

impl CodeReport {
    #[must_use]
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "placeholders": self.placeholders,
            "componentsAsFrames": self.components_as_frames,
            "droppedProps": self.dropped_props,
            "approximations": self.approximations,
            "imagesAsPlaceholders": self.images_as_placeholders,
            "layers": self.layers,
            "variantsStripped": self.variants_stripped,
            "tokensBound": self.tokens_bound,
            "tokensAmbiguous": self.tokens_ambiguous
        })
    }
}

/// `codeStylesheet([css])`: `@import` lines name files a paste does not carry, so they are left
/// out; the kept text joins with one newline.
#[must_use]
pub fn code_stylesheet(parts: &[&str]) -> (String, usize) {
    let mut imports_dropped = 0;
    let kept: Vec<String> = parts
        .iter()
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let mut out = String::new();
            for segment in part.split_inclusive('\n') {
                let line = segment.strip_suffix('\n').unwrap_or(segment);
                if line.trim_start().starts_with("@import") {
                    imports_dropped += 1;
                    if segment.ends_with('\n') {
                        out.push('\n');
                    }
                } else {
                    out.push_str(segment);
                }
            }
            out
        })
        .collect();
    (kept.join("\n"), imports_dropped)
}

/// `tailwindCompilerCSS`: the document CSS behind Tailwind's import unless it already has one.
#[must_use]
pub fn tailwind_compiler_css(document_css: &str) -> String {
    const DEFAULT: &str = "@import \"tailwindcss\";";
    let trimmed = document_css.trim();
    if trimmed.is_empty() {
        return DEFAULT.to_owned();
    }
    let without_comments = strip_css_comments(trimmed);
    let has_import = without_comments.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("@import \"tailwindcss") || line.starts_with("@import 'tailwindcss")
    });
    if has_import {
        trimmed.to_owned()
    } else {
        format!("{DEFAULT}\n{trimmed}")
    }
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// `jsxToDesignDocumentCore(tree)`: the reader's elements and text as the CSS runtime's document.
///
/// # Errors
/// A node the reader did not write as an element or text.
pub fn design_document_from_tree(children: &[Value]) -> Result<DesignDocument, String> {
    Ok(DesignDocument {
        children: children
            .iter()
            .map(design_node_from_json)
            .collect::<Result<Vec<_>, _>>()?,
    })
}

fn design_node_from_json(value: &Value) -> Result<DesignNode, String> {
    match value.get("type").and_then(Value::as_str) {
        Some("text") => Ok(DesignNode::Text(
            value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        )),
        Some("element") => {
            let tag_name = value
                .get("tagName")
                .and_then(Value::as_str)
                .unwrap_or("div")
                .to_owned();
            let attrs = style_map(value.get("attrs"));
            let inline_style = value
                .get("inlineStyle")
                .filter(|style| style.is_object())
                .map(|style| style_map(Some(style)));
            let children = value
                .get("children")
                .and_then(Value::as_array)
                .map(|children| {
                    children
                        .iter()
                        .map(design_node_from_json)
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?
                .unwrap_or_default();
            Ok(DesignNode::Element(Box::new(DesignElement {
                tag_name,
                attrs,
                children,
                inline_style,
                computed_style: None,
            })))
        }
        other => Err(format!("Unported: a source node of type {other:?}")),
    }
}

fn style_map(value: Option<&Value>) -> StyleMap {
    let mut map = StyleMap::new();
    if let Some(Value::Object(entries)) = value {
        for (key, entry) in entries {
            if let Some(text) = entry.as_str() {
                map.insert(key.clone(), text.to_owned());
            }
        }
    }
    map
}
