//! `packages/core/src/io/formats/svg/node.ts`: SVG tree construction and XML serialization.

use std::fmt::Write as _;

#[derive(Clone, Debug)]
pub enum AttrVal {
    Str(String),
    Num(f64),
}

impl AttrVal {
    pub fn as_str(&self) -> String {
        match self {
            AttrVal::Str(s) => s.clone(),
            AttrVal::Num(n) => js_json::number_to_string(*n),
        }
    }
}

impl From<String> for AttrVal {
    fn from(s: String) -> Self {
        AttrVal::Str(s)
    }
}

impl From<&str> for AttrVal {
    fn from(s: &str) -> Self {
        AttrVal::Str(s.to_owned())
    }
}

impl From<f64> for AttrVal {
    fn from(n: f64) -> Self {
        AttrVal::Num(n)
    }
}

impl From<usize> for AttrVal {
    fn from(n: usize) -> Self {
        AttrVal::Num(n as f64)
    }
}

impl From<i32> for AttrVal {
    fn from(n: i32) -> Self {
        AttrVal::Num(f64::from(n))
    }
}

#[derive(Clone, Debug)]
pub enum SvgChild {
    Node(SvgNode),
    Text(String),
}

#[derive(Clone, Debug)]
pub struct SvgNode {
    pub tag: String,
    pub attrs: Vec<(String, AttrVal)>,
    pub children: Vec<SvgChild>,
}

impl SvgNode {
    pub fn set_attr(&mut self, key: &str, val: AttrVal) {
        if let Some((_, existing)) = self.attrs.iter_mut().find(|(k, _)| k == key) {
            *existing = val;
        } else {
            self.attrs.push((key.to_owned(), val));
        }
    }

    pub fn remove_attr(&mut self, key: &str) {
        self.attrs.retain(|(k, _)| k != key);
    }

    pub fn get_attr(&self, key: &str) -> Option<&AttrVal> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

pub fn svg(
    tag: &str,
    attrs: Vec<(&str, Option<AttrVal>)>,
    children: Vec<Option<SvgChild>>,
) -> SvgNode {
    let mut cleaned = Vec::new();
    for (k, v) in attrs {
        if let Some(val) = v {
            if let Some((_, existing)) = cleaned.iter_mut().find(|(ek, _)| ek == k) {
                *existing = val;
            } else {
                cleaned.push((k.to_owned(), val));
            }
        }
    }
    SvgNode {
        tag: tag.to_owned(),
        attrs: cleaned,
        children: children.into_iter().flatten().collect(),
    }
}

/// Characters XML 1.0 forbids (`\t`, `\n`, `\r`, `\u{0020}..=\u{D7FF}`, `\u{E000}..=\u{FFFD}`,
/// `\u{10000}..=\u{10FFFF}`). `\v` and `\f` become `\n`; others are dropped.
/// Then `entities::escapeUTF8` escapes `&`, `<`, `>`, `"`, `'`.
pub fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        let code = c as u32;
        let allowed = matches!(c, '\t' | '\n' | '\r')
            || (0x0020..=0xD7FF).contains(&code)
            || (0xE000..=0xFFFD).contains(&code)
            || (0x10000..=0x10FFFF).contains(&code);
        if !allowed {
            if c == '\u{000B}' || c == '\u{000C}' {
                out.push('\n');
            }
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn render_attrs(attrs: &[(String, AttrVal)]) -> String {
    if attrs.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (k, v) in attrs {
        let _ = write!(out, " {k}=\"{}\"", escape_xml(&v.as_str()));
    }
    out
}

fn is_text_content_tag(tag: &str) -> bool {
    matches!(tag, "text" | "tspan" | "textPath")
}

pub fn render_svg_node(node: &SvgNode, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let attrs_str = render_attrs(&node.attrs);

    if node.children.is_empty() {
        return format!("{pad}<{}{attrs_str}/>", node.tag);
    }

    if is_text_content_tag(&node.tag) {
        let mut content = String::new();
        for child in &node.children {
            match child {
                SvgChild::Text(t) => content.push_str(&escape_xml(t)),
                SvgChild::Node(n) => content.push_str(&render_svg_node(n, 0)),
            }
        }
        return format!("{pad}<{}{attrs_str}>{content}</{}>", node.tag, node.tag);
    }

    if node.children.len() == 1
        && let SvgChild::Text(t) = &node.children[0]
    {
        return format!(
            "{pad}<{}{attrs_str}>{}</{}>",
            node.tag,
            escape_xml(t),
            node.tag
        );
    }

    let mut lines = vec![format!("{pad}<{}{attrs_str}>", node.tag)];
    for child in &node.children {
        match child {
            SvgChild::Text(t) => {
                lines.push(format!("{}{}", "  ".repeat(indent + 1), escape_xml(t)))
            }
            SvgChild::Node(n) => lines.push(render_svg_node(n, indent + 1)),
        }
    }
    lines.push(format!("{pad}</{}>", node.tag));
    lines.join("\n")
}
