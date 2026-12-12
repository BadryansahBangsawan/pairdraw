//! `label.ts`: a label's text as plain text or Markdown, with its HTML tags and entities read.

use html_dom::{Node as HtmlNode, parse_fragment_nodes};

use crate::model::Label;

/// Mermaid's grammar text: its text, and how that text is to be read.
#[derive(Clone)]
pub struct GrammarText {
    pub text: String,
    pub kind: String,
}

/// `decodeEntities` in `upstream/preprocess.ts`: the encoded `#name;` form back to entities.
fn decode_entities(text: &str) -> String {
    text.replace("ﬂ°°", "&#")
        .replace("ﬂ°", "&")
        .replace("¶ß", ";")
}

/// `decodeHTML` of the `entities` package for the entities a label names.
fn decode_html(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if character != '&' {
            out.push(character);
            index += 1;
            continue;
        }
        let rest: String = chars[index..].iter().take(32).collect();
        let Some(end) = rest.find(';') else {
            out.push(character);
            index += 1;
            continue;
        };
        let entity = &rest[1..end];
        let decoded = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(number) = entity.strip_prefix('#') {
            number.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                "copy" => Some('©'),
                "reg" => Some('®'),
                "hellip" => Some('…'),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                _ => None,
            }
        };
        match decoded {
            Some(decoded) => {
                out.push(decoded);
                index += end + 1;
            }
            None => {
                out.push(character);
                index += 1;
            }
        }
    }
    out
}

/// The text HTML shows: its text nodes, and a line break for each `<br>`.
fn shown_text(nodes: &[HtmlNode]) -> String {
    let mut text = String::new();
    let mut stack: Vec<&HtmlNode> = nodes.iter().rev().collect();
    while let Some(node) = stack.pop() {
        match node {
            HtmlNode::Text(value) => text.push_str(value),
            HtmlNode::Element(element) => {
                if element.tag == "br" {
                    text.push('\n');
                } else {
                    stack.extend(element.children.iter().rev());
                }
            }
            _ => {}
        }
    }
    text
}

/// `readLabel`: Mermaid draws a label as HTML, so tags only style the text and `<br>` breaks the
/// line; Markdown, written in backticks, keeps its marks.
#[must_use]
pub fn read_label(label: &GrammarText) -> Label {
    let mut text = decode_entities(label.text.trim());
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        text = text[1..text.len() - 1].to_owned();
    }
    if label.kind == "markdown" {
        return Label {
            text: decode_html(&text),
            format: "markdown",
        };
    }
    Label {
        text: shown_text(&parse_fragment_nodes(&text)),
        format: "text",
    }
}
