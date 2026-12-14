//! The DOM `dom.ts` builds for svg2pdf, built in Rust and exposed to the sandbox.
//!
//! TS parses each page's SVG with happy-dom in `dom.ts` and svg2pdf walks that DOM; here the page
//! markup is parsed with the shared `xmldom` mirror into an owned tree, and the sandbox sees it
//! through `__host_call` reads. The adapter in [`crate::harness::ADAPTER`] is plumbing only — each
//! property svg2pdf reads becomes one host call — so nothing first-party computes anything inside
//! the sandbox.
//!
//! svg2pdf's reads (`svg2pdf.es.js`): `nodeName`/`tagName`, `childNodes`, `children`, `parentNode`,
//! `firstChild`, `ownerDocument`, `style.getPropertyValue`, `getAttribute`, `hasAttribute`, `id`,
//! `textContent`, `querySelectorAll('style,link')`, `matches`, the document's
//! `implementation.createHTMLDocument`, `createElement`/`createElementNS`, `body`, `appendChild`/
//! `removeChild`, `getBBox` (happy-dom returns a zero `DOMRect`), `getContext('2d')` (happy-dom has
//! no canvas, so `null`), `sheet` (no `<style>` rule ever reaches it) and the `Image` global, whose
//! size comes from the base64 header exactly as `dom.ts`'s `HeadlessImage` reads it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use xmldom::{Document, NodeKind};

#[derive(Clone, Debug)]
enum DomKind {
    Document,
    Element {
        name: String,
        attributes: Vec<(String, String)>,
    },
    Text(String),
}

#[derive(Clone, Debug)]
struct DomNode {
    kind: DomKind,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// The documents svg2pdf draws through, and the nodes it creates.
pub struct Dom {
    nodes: Vec<DomNode>,
    /// The HTML document `document` names (happy-dom's `Window.document`).
    main_document: usize,
    /// Each document's `body`, created the first time svg2pdf asks for it.
    bodies: Vec<(usize, usize)>,
    /// The page markup, in page order, handed in before the sandbox runs.
    pages: Vec<String>,
}

impl Default for Dom {
    fn default() -> Self {
        Self::new()
    }
}

impl Dom {
    pub fn new() -> Self {
        let nodes = vec![DomNode {
            kind: DomKind::Document,
            parent: None,
            children: Vec::new(),
        }];
        Self {
            nodes,
            main_document: 0,
            bodies: Vec::new(),
            pages: Vec::new(),
        }
    }

    /// The page SVGs the sandbox may load, in page order.
    pub fn set_pages(&mut self, pages: Vec<String>) {
        self.pages = pages;
    }

    fn push(&mut self, kind: DomKind) -> usize {
        let id = self.nodes.len();
        self.nodes.push(DomNode {
            kind,
            parent: None,
            children: Vec::new(),
        });
        id
    }

    fn attach(&mut self, parent: usize, child: usize) {
        if let Some(previous) = self.nodes[child].parent {
            self.nodes[previous]
                .children
                .retain(|known| *known != child);
        }
        self.nodes[child].parent = Some(parent);
        if !self.nodes[parent].children.contains(&child) {
            self.nodes[parent].children.push(child);
        }
    }

    /// Parses one page's SVG and returns its document; svg2pdf is handed that document's element.
    pub fn load_page(&mut self, markup: &str) -> Result<usize, String> {
        let parsed = xmldom::parse_from_string(markup).map_err(|error| format!("{error:?}"))?;
        let document = self.push(DomKind::Document);
        let children: Vec<usize> = parsed
            .children(0)
            .iter()
            .filter_map(|id| self.convert(&parsed, *id))
            .collect();
        for child in children {
            self.attach(document, child);
        }
        Ok(document)
    }

    fn convert(&mut self, parsed: &Document, id: xmldom::NodeId) -> Option<usize> {
        let node = parsed.node(id)?;
        match &node.kind {
            NodeKind::Element(element) => {
                let attributes = element
                    .attributes
                    .iter()
                    .map(|attr| {
                        (
                            attr.name.clone(),
                            String::from_utf16_lossy(attr.value.as_slice()),
                        )
                    })
                    .collect();
                let created = self.push(DomKind::Element {
                    name: element.tag_name.clone(),
                    attributes,
                });
                let children: Vec<usize> = parsed
                    .children(id)
                    .iter()
                    .filter_map(|child| self.convert(parsed, *child))
                    .collect();
                for child in children {
                    self.attach(created, child);
                }
                Some(created)
            }
            NodeKind::Text(units) | NodeKind::CData(units) => {
                Some(self.push(DomKind::Text(String::from_utf16_lossy(units))))
            }
            NodeKind::Comment(_)
            | NodeKind::ProcessingInstruction(_)
            | NodeKind::DocumentType(_)
            | NodeKind::Document => None,
        }
    }

    fn name(&self, id: usize) -> Option<String> {
        let node = self.nodes.get(id)?;
        Some(match &node.kind {
            DomKind::Document => "#document".to_owned(),
            DomKind::Text(_) => "#text".to_owned(),
            DomKind::Element { name, .. } => name.clone(),
        })
    }

    fn attribute(&self, id: usize, name: &str) -> Option<String> {
        let node = self.nodes.get(id)?;
        let DomKind::Element { attributes, .. } = &node.kind else {
            return None;
        };
        attributes
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.clone())
    }

    fn set_attribute(&mut self, id: usize, name: &str, value: &str) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        let DomKind::Element { attributes, .. } = &mut node.kind else {
            return;
        };
        match attributes.iter_mut().find(|(known, _)| known == name) {
            Some((_, known)) => *known = value.to_owned(),
            None => attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    fn remove_attribute(&mut self, id: usize, name: &str) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        let DomKind::Element { attributes, .. } = &mut node.kind else {
            return;
        };
        attributes.retain(|(known, _)| known != name);
    }

    fn text(&self, id: usize) -> String {
        let Some(node) = self.nodes.get(id) else {
            return String::new();
        };
        match &node.kind {
            DomKind::Text(text) => text.clone(),
            DomKind::Element { .. } | DomKind::Document => {
                let mut out = String::new();
                for child in &node.children {
                    out.push_str(&self.text(*child));
                }
                out
            }
        }
    }

    fn set_text(&mut self, id: usize, value: &str) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        match &node.kind {
            DomKind::Text(_) => {
                if let Some(node) = self.nodes.get_mut(id) {
                    node.kind = DomKind::Text(value.to_owned());
                }
            }
            DomKind::Element { .. } | DomKind::Document => {
                let children = node.children.clone();
                for child in children {
                    self.nodes[child].parent = None;
                }
                if let Some(node) = self.nodes.get_mut(id) {
                    node.children.clear();
                }
                if !value.is_empty() {
                    let text = self.push(DomKind::Text(value.to_owned()));
                    self.attach(id, text);
                }
            }
        }
    }

    fn is_element(&self, id: usize) -> bool {
        matches!(
            self.nodes.get(id).map(|node| &node.kind),
            Some(DomKind::Element { .. })
        )
    }

    fn descendants(&self, id: usize, out: &mut Vec<usize>) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        for child in &node.children {
            out.push(*child);
            self.descendants(*child, out);
        }
    }

    /// `element.style.getPropertyValue`: the `style` attribute's declarations, by property name.
    fn style_value(&self, id: usize, property: &str) -> Option<String> {
        let style = self.attribute(id, "style")?;
        let wanted = property.to_ascii_lowercase();
        for declaration in style.split(';') {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            if name.trim().to_ascii_lowercase() == wanted {
                return Some(value.trim().to_owned());
            }
        }
        None
    }

    fn write_style(&mut self, id: usize, property: &str, value: Option<&str>) {
        let current = self.attribute(id, "style").unwrap_or_default();
        let wanted = property.to_ascii_lowercase();
        let mut declarations: Vec<(String, String)> = Vec::new();
        for declaration in current.split(';') {
            let Some((name, known)) = declaration.split_once(':') else {
                continue;
            };
            if name.trim().is_empty() {
                continue;
            }
            if name.trim().to_ascii_lowercase() == wanted {
                continue;
            }
            declarations.push((name.trim().to_owned(), known.trim().to_owned()));
        }
        if let Some(value) = value {
            declarations.push((property.to_owned(), value.to_owned()));
        }
        if declarations.is_empty() {
            self.remove_attribute(id, "style");
            return;
        }
        let text = declarations
            .into_iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect::<Vec<_>>()
            .join("; ");
        self.set_attribute(id, "style", &text);
    }

    fn owner_document(&self, id: usize) -> usize {
        let mut current = Some(id);
        let mut guard = 0usize;
        while let Some(node_id) = current {
            guard += 1;
            if guard > 100_000 {
                break;
            }
            let Some(node) = self.nodes.get(node_id) else {
                break;
            };
            if matches!(node.kind, DomKind::Document) {
                return node_id;
            }
            current = node.parent;
        }
        self.main_document
    }

    fn body(&mut self, document: usize) -> usize {
        if let Some((_, body)) = self.bodies.iter().find(|(doc, _)| *doc == document) {
            return *body;
        }
        let body = self.push(DomKind::Element {
            name: "body".to_owned(),
            attributes: Vec::new(),
        });
        self.attach(document, body);
        self.bodies.push((document, body));
        body
    }

    fn matches_selector(&self, id: usize, selector: &str) -> bool {
        let Some(name) = self.name(id) else {
            return false;
        };
        let name = name.to_ascii_lowercase();
        selector
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .any(|part| part.to_ascii_lowercase() == name)
    }

    /// `dom.ts`'s `imageSize`: the pixel size a data URI's image header holds.
    fn image_size(source: &str) -> Result<(u32, u32), String> {
        let Some(comma) = source.find(',') else {
            return Err("Not a base64 data URI".to_owned());
        };
        if !source[..comma].contains(";base64") {
            return Err("Not a base64 data URI".to_owned());
        }
        let bytes = BASE64
            .decode(source[comma + 1..].trim())
            .map_err(|_| "Unsupported image data".to_owned())?;
        image_size_of(&bytes)
    }

    /// The host entry: `(name, args_json) -> reply_json`, the calls [`crate::harness::ADAPTER`]
    /// makes.
    pub fn handle(&mut self, name: &str, args_json: &str) -> Result<String, String> {
        let args: Vec<Value> =
            serde_json::from_str(args_json).map_err(|error| error.to_string())?;
        let id = |index: usize| -> Result<usize, String> {
            let value = args.get(index);
            match value {
                Some(Value::Number(number)) => number
                    .as_u64()
                    .map(|value| value as usize)
                    .ok_or_else(|| format!("dom.{name}: argument {index} is not a node id")),
                Some(Value::String(text)) => text
                    .parse::<usize>()
                    .map_err(|_| format!("dom.{name}: argument {index} is not a node id")),
                _ => Err(format!("dom.{name}: argument {index} is not a node id")),
            }
        };
        let text = |index: usize| -> Result<String, String> {
            args.get(index)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("dom.{name}: argument {index} is not a string"))
        };
        let reply = match name {
            "load_page" => {
                let index = id(0)?;
                let markup = self
                    .page_markup(index)
                    .ok_or_else(|| format!("dom.load_page: no page {index}"))?;
                let document = self.load_page(&markup)?;
                let root = self
                    .nodes
                    .get(document)
                    .and_then(|node| {
                        node.children
                            .iter()
                            .copied()
                            .find(|child| self.is_element(*child))
                    })
                    .ok_or_else(|| "dom.load_page: the page has no root element".to_owned())?;
                json!(root)
            }
            "document" => json!(self.main_document),
            "name" => json!(self.name(id(0)?).unwrap_or_default()),
            "children" => {
                let children = self
                    .nodes
                    .get(id(0)?)
                    .map(|node| node.children.clone())
                    .unwrap_or_default();
                json!(children)
            }
            "element_children" => {
                let children = self
                    .nodes
                    .get(id(0)?)
                    .map(|node| node.children.clone())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|child| self.is_element(*child))
                    .collect::<Vec<_>>();
                json!(children)
            }
            "parent" => {
                let parent = self.nodes.get(id(0)?).and_then(|node| node.parent);
                json!(parent)
            }
            "owner_document" => json!(self.owner_document(id(0)?)),
            "attr" => json!(self.attribute(id(0)?, &text(1)?)),
            "has_attr" => json!(self.attribute(id(0)?, &text(1)?).is_some()),
            "set_attr" => {
                self.set_attribute(id(0)?, &text(1)?, &text(2)?);
                json!(null)
            }
            "style_value" => json!(self.style_value(id(0)?, &text(1)?)),
            "set_style" => {
                self.write_style(id(0)?, &text(1)?, Some(&text(2)?));
                json!(null)
            }
            "remove_style" => {
                self.write_style(id(0)?, &text(1)?, None);
                json!(null)
            }
            "set_css_text" => {
                let value = text(1)?;
                if value.is_empty() {
                    self.remove_attribute(id(0)?, "style");
                } else {
                    self.set_attribute(id(0)?, "style", &value);
                }
                json!(null)
            }
            "text" => json!(self.text(id(0)?)),
            "set_text" => {
                self.set_text(id(0)?, &text(1)?);
                json!(null)
            }
            "append" => {
                self.attach(id(0)?, id(1)?);
                json!(null)
            }
            "remove" => {
                let (parent, child) = (id(0)?, id(1)?);
                if let Some(node) = self.nodes.get_mut(parent) {
                    node.children.retain(|known| *known != child);
                }
                if let Some(node) = self.nodes.get_mut(child) {
                    node.parent = None;
                }
                json!(null)
            }
            "create_element" => {
                json!(self.push(DomKind::Element {
                    name: text(0)?,
                    attributes: Vec::new(),
                }))
            }
            "create_text" => json!(self.push(DomKind::Text(text(0)?))),
            "create_document" => json!(self.push(DomKind::Document)),
            "body" => json!(self.body(id(0)?)),
            "doc_element" => {
                let element = self.nodes.get(id(0)?).and_then(|node| {
                    node.children
                        .iter()
                        .copied()
                        .find(|child| self.is_element(*child))
                });
                json!(element)
            }
            "query_all" => {
                let selector = text(1)?;
                let mut descendants = Vec::new();
                self.descendants(id(0)?, &mut descendants);
                let found: Vec<usize> = descendants
                    .into_iter()
                    .filter(|child| self.matches_selector(*child, &selector))
                    .collect();
                json!(found)
            }
            "matches" => json!(self.matches_selector(id(0)?, &text(1)?)),
            "bbox" => json!([0, 0, 0, 0]),
            "sheet" => json!(null),
            "canvas_context" => json!(null),
            "image_size" => {
                let source = text(0)?;
                match Self::image_size(&source) {
                    Ok((width, height)) => json!({ "ok": true, "width": width, "height": height }),
                    Err(error) => json!({ "ok": false, "error": error }),
                }
            }
            other => return Err(format!("dom.{other}: no such call")),
        };
        Ok(reply.to_string())
    }

    /// The page markup, handed in by [`crate::export`] before the sandbox runs.
    fn page_markup(&self, index: usize) -> Option<String> {
        self.pages.get(index).cloned()
    }
}

/// The pixel size of an image's header, ported from `dom.ts`'s `imageSize`.
fn image_size_of(bytes: &[u8]) -> Result<(u32, u32), String> {
    let starts = |pattern: &[u8], at: usize| -> bool {
        at + pattern.len() <= bytes.len() && &bytes[at..at + pattern.len()] == pattern
    };
    let be = |at: usize| -> u32 {
        u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    };
    let le16 = |at: usize| -> u32 { u32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])) };
    let le32 = |at: usize| -> u32 {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    };
    if bytes.len() >= 8 && starts(b"\x89PNG", 0) && bytes.len() >= 24 {
        return Ok((be(16), be(20)));
    }
    if bytes.len() >= 4 && starts(b"GIF8", 0) && bytes.len() >= 10 {
        return Ok((le16(6), le16(8)));
    }
    if bytes.len() >= 12 && starts(b"RIFF", 0) && starts(b"WEBP", 8) {
        return webp_image_size(bytes, &le16, &le32);
    }
    if bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut at = 2usize;
        while at + 9 < bytes.len() {
            if bytes[at] != 0xff {
                at += 1;
                continue;
            }
            let marker = bytes[at + 1];
            if at + 4 > bytes.len() {
                break;
            }
            let length = u32::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]])) as usize;
            let start_of_frame = (0xc0..=0xcf).contains(&marker)
                && marker != 0xc4
                && marker != 0xc8
                && marker != 0xcc;
            if start_of_frame && at + 9 < bytes.len() {
                let height = u32::from(u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]));
                let width = u32::from(u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]));
                return Ok((width, height));
            }
            at += 2 + length;
        }
    }
    Err("Unsupported image data".to_owned())
}

fn webp_image_size(
    bytes: &[u8],
    le16: &dyn Fn(usize) -> u32,
    le32: &dyn Fn(usize) -> u32,
) -> Result<(u32, u32), String> {
    if bytes.len() >= 30 {
        let kind = &bytes[12..16];
        if kind == b"VP8X" {
            let width = 1
                + (u32::from(bytes[24])
                    | (u32::from(bytes[25]) << 8)
                    | (u32::from(bytes[26]) << 16));
            let height = 1
                + (u32::from(bytes[27])
                    | (u32::from(bytes[28]) << 8)
                    | (u32::from(bytes[29]) << 16));
            return Ok((width, height));
        }
        if kind == b"VP8 " && bytes[23] == 0x9d && bytes[24] == 0x01 && bytes[25] == 0x2a {
            let width = le16(26) & 0x3fff;
            let height = le16(28) & 0x3fff;
            if width > 0 && height > 0 {
                return Ok((width, height));
            }
        }
        if kind == b"VP8L" && bytes.len() >= 25 && bytes[20] == 0x2f {
            let bits = le32(21);
            return Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1));
        }
    }
    Err("Unsupported image data".to_owned())
}
