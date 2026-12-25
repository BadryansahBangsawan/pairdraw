//! `packages/core/src/io/formats/code/` and the styling half of
//! `packages/dom-css/src/import/jsx/runtime.ts`: the reader's tree as a `DesignDocument`, the
//! Tailwind stylesheet input, and the report's counters.

use dom_css_import::{DesignDocument, DesignElement, DesignNode, StyleMap};
use serde_json::Value;

pub mod tokens;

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

/// The most source a paste reads (`read.ts` `MAX_CODE_LENGTH`).
pub const MAX_CODE_LENGTH: usize = 200_000;

/// The most layers a paste draws (`report.ts` `MAX_CODE_ELEMENTS`).
pub const MAX_CODE_ELEMENTS: f64 = 2_000.0;

/// `ReadCodeOptions` (`read.ts:9`): the caller's CSS, the document's tokens as a stylesheet, and
/// how to read the source. `kind` is `None` for detection; `tailwind` compiles its class names.
pub struct ReadCodeOptions<'a> {
    pub css: Option<&'a str>,
    pub tokens_css: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub tailwind: bool,
    /// `pageName`: the page the layers are built on.
    pub page_name: Option<&'a str>,
}

/// `ReadCodeResult` (`read.ts:21`): the layers, the report, and how the source was read.
pub struct ReadCodeDocument {
    pub graph: scene_graph::scene::Graph,
    pub report: CodeReport,
    pub kind: String,
}

fn refuse_long_code(code: &str) -> Result<(), String> {
    if code.encode_utf16().count() > MAX_CODE_LENGTH {
        return Err(format!(
            "Error: The paste is longer than {MAX_CODE_LENGTH} characters; paste a smaller part of it."
        ));
    }
    Ok(())
}

/// The language `readCodeDocument` reads the code as, or its refusal of text that draws nothing.
pub fn code_kind(code: &str) -> Result<String, String> {
    refuse_long_code(code)?;
    core_code_format::detect_code_text(code.to_owned())?.ok_or_else(|| {
        "Error: This text does not draw a layout: paste JSX, TSX, or HTML markup.".to_owned()
    })
}

/// `readCodeDocument(code, options)`: the layers a pasted JSX, TSX or HTML source draws, styled
/// as a browser would style it with its own CSS and the Tailwind classes it names. Nothing in the
/// source runs. Token binding needs the target document and stays with the caller (its report
/// fields read 0).
pub fn read_code_document(
    code: &str,
    options: &ReadCodeOptions<'_>,
    ids: scene_graph::scene::IdGen,
) -> Result<ReadCodeDocument, String> {
    let kind = match options.kind {
        Some(kind) => {
            refuse_long_code(code)?;
            kind.to_owned()
        }
        None => code_kind(code)?,
    };
    if kind == "html" && core_html_layers::html_element_count(code.to_owned())? > MAX_CODE_ELEMENTS
    {
        return Err(format!(
            "Error: The paste draws more than {MAX_CODE_ELEMENTS} layers; paste a smaller part of it."
        ));
    }
    let (stylesheet, imports_dropped) = code_stylesheet(&[
        options.tokens_css.unwrap_or_default(),
        options.css.unwrap_or_default(),
    ]);
    let compiler_css = tailwind_compiler_css(&stylesheet);
    let mut tree: Option<dom_css_jsx_source::Tree> = None;
    let (candidates, variants_stripped) = if kind == "jsx" {
        let parsed = dom_css_jsx_source::jsx_source_to_tree(code)?;
        let candidates = if options.tailwind {
            dom_css_jsx_source::tailwind_candidates(&parsed.children)
        } else {
            (Vec::new(), 0)
        };
        tree = Some(parsed);
        candidates
    } else {
        let classes = core_html_layers::html_class_names(code.to_owned())?;
        if options.tailwind {
            dom_css_jsx_source::tailwind_utilities(classes.iter().map(String::as_str))
        } else {
            (Vec::new(), 0)
        }
    };
    let classes = serde_json::to_string(&candidates).map_err(|error| error.to_string())?;
    let sandbox = js_sandbox::Sandbox::new(js_sandbox::Limits::default())
        .map_err(|error| format!("Error: {error}"))?;
    let compiled = sandbox
        .compile_tailwind(
            &compiler_css,
            &classes,
            Some(std::time::Duration::from_secs(30)),
        )
        .map_err(|error| format!("Error: {error}"))?;
    let styled = match &tree {
        Some(tree) => {
            let document = design_document_from_tree(&tree.children)?;
            dom_css_import::compute_headless_styles(&document, &compiled)
        }
        None => dom_css_import::html_to_design_document(code, Some(&compiled)),
    };
    let graph = core_html_import::design_document_to_scene_graph(
        &styled,
        &core_html_import::Options {
            page_name: options.page_name.map(str::to_owned),
            available_families: None,
        },
        ids,
    )?;
    let pages = graph.get_pages(false);
    let root = graph.root_id().clone();
    let layers = graph
        .nodes()
        .filter(|node| {
            node.id
                .value()
                .is_some_and(|id| id != &root && !pages.contains(id))
        })
        .count();
    let report = match &tree {
        Some(tree) => CodeReport {
            placeholders: tree.report.placeholders,
            components_as_frames: tree.report.components_as_frames,
            dropped_props: tree.report.dropped_props,
            approximations: tree.report.approximations + imports_dropped,
            images_as_placeholders: tree.report.images_as_placeholders,
            layers,
            variants_stripped,
            tokens_bound: 0,
            tokens_ambiguous: 0,
        },
        None => CodeReport {
            placeholders: 0,
            components_as_frames: 0,
            dropped_props: 0,
            approximations: imports_dropped,
            images_as_placeholders: 0,
            layers,
            variants_stripped,
            tokens_bound: 0,
            tokens_ambiguous: 0,
        },
    };
    Ok(ReadCodeDocument {
        graph,
        report,
        kind,
    })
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
        _ => {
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
