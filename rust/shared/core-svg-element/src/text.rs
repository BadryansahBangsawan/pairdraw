//! `text.ts`: the pieces and style runs of an SVG `<text>` element.

use core_svg_paint::{normalize_svg_paint, opacity_value, parse_float};
use js_value::ops::is_js_space;

use crate::presentation::{Presentation, num, presentation_for};
use crate::{Kind, NodeId, Tree, trim};

/// Figma draws SVG text without a size at 12px.
const DEFAULT_FONT_SIZE: f64 = 12.0;
const GENERIC_FAMILIES: [&str; 9] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
];
/// Attributes that start a new piece.
const MOVES: [&str; 3] = ["x", "y", "dy"];

/// `SVGTextRun['textDecoration']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decoration {
    None,
    Underline,
    Strikethrough,
}

/// `SVGTextPiece['anchor']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// `SVGTextRun`: a stretch of text in one style.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// UTF-16 code units, lone surrogates included.
    pub text: Vec<u16>,
    pub fill: Option<String>,
    pub fill_opacity: f64,
    pub font_family: Option<String>,
    pub font_size: f64,
    pub font_weight: f64,
    pub italic: bool,
    pub letter_spacing: f64,
    pub text_decoration: Decoration,
}

/// `SVGTextPiece`: runs from one text position.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPiece {
    pub x: f64,
    pub y: f64,
    pub anchor: Anchor,
    pub runs: Vec<TextRun>,
}

/// `fontFamily(value)`: the first family that is not generic, without one pair of quotes.
fn font_family(value: &str) -> Option<String> {
    value.split(',').find_map(|entry| {
        let entry = trim(entry);
        let entry = entry.strip_prefix(['\'', '"']).unwrap_or(entry);
        let family = entry.strip_suffix(['\'', '"']).unwrap_or(entry);
        (!family.is_empty() && !GENERIC_FAMILIES.contains(&family.to_lowercase().as_str()))
            .then(|| family.to_owned())
    })
}

/// `fontWeight(value)`.
fn font_weight(value: &str) -> f64 {
    let keyword = trim(value).to_lowercase();
    match keyword.as_str() {
        "bold" | "bolder" => 700.0,
        "lighter" => 300.0,
        _ => {
            let parsed = parse_float(&keyword);
            if parsed.is_finite() { parsed } else { 400.0 }
        }
    }
}

/// `textDecoration(value)`.
fn text_decoration(value: &str) -> Decoration {
    let decoration = value.to_lowercase();
    if decoration.contains("underline") {
        Decoration::Underline
    } else if decoration.contains("line-through") {
        Decoration::Strikethrough
    } else {
        Decoration::None
    }
}

/// `textRun(text, presentation)`.
fn text_run(text: Vec<u16>, presentation: &Presentation) -> TextRun {
    let size = parse_float(&presentation.font_size);
    let spacing = parse_float(&presentation.letter_spacing);
    // `/italic|oblique/i` without the `u` flag folds ASCII letters only.
    let style = presentation.font_style.to_ascii_lowercase();
    TextRun {
        text,
        fill: normalize_svg_paint(Some(&presentation.fill), Some(&presentation.color)),
        fill_opacity: opacity_value(Some(&presentation.fill_opacity)),
        font_family: font_family(&presentation.font_family),
        font_size: if size.is_finite() && size > 0.0 {
            size
        } else {
            DEFAULT_FONT_SIZE
        },
        font_weight: font_weight(&presentation.font_weight),
        italic: style.contains("italic") || style.contains("oblique"),
        letter_spacing: if spacing.is_finite() { spacing } else { 0.0 },
        text_decoration: text_decoration(&presentation.text_decoration),
    }
}

/// `anchor(presentation)`.
fn anchor(presentation: &Presentation) -> Anchor {
    match trim(&presentation.text_anchor) {
        "middle" => Anchor::Middle,
        "end" => Anchor::End,
        _ => Anchor::Start,
    }
}

/// `text.replace(/\s+/g, ' ')`.
fn collapse_spaces(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut in_space = false;
    for c in char::decode_utf16(text.iter().copied()) {
        match c {
            Ok(c) if is_js_space(c) => {
                if !in_space {
                    out.push(u16::from(b' '));
                }
                in_space = true;
            }
            Ok(c) => {
                let mut buffer = [0; 2];
                out.extend_from_slice(c.encode_utf16(&mut buffer));
                in_space = false;
            }
            Err(e) => {
                out.push(e.unpaired_surrogate());
                in_space = false;
            }
        }
    }
    out
}

/// `collapseWhitespace(piece)`: runs of whitespace become one space, trimmed at the ends.
fn collapse_whitespace(mut piece: TextPiece) -> TextPiece {
    let mut after_space = true;
    for run in &mut piece.runs {
        let mut text = collapse_spaces(&run.text);
        if after_space && text.first() == Some(&u16::from(b' ')) {
            text.remove(0);
        }
        if !text.is_empty() {
            after_space = text.last() == Some(&u16::from(b' '));
        }
        run.text = text;
    }
    if let Some(last) = piece.runs.iter_mut().rev().find(|run| !run.text.is_empty())
        && last.text.last() == Some(&u16::from(b' '))
    {
        last.text.pop();
    }
    piece.runs.retain(|run| !run.text.is_empty());
    piece
}

struct Walk<'a> {
    tree: &'a Tree,
    pieces: Vec<TextPiece>,
    current: TextPiece,
}

impl Walk<'_> {
    fn walk(&mut self, node: NodeId, presentation: &Presentation) {
        for &child in self.tree.children(node) {
            let Some(child_node) = self.tree.node(child) else {
                continue;
            };
            let element = match &child_node.kind {
                Kind::Text(text) => {
                    self.current.runs.push(text_run(text.clone(), presentation));
                    continue;
                }
                Kind::Element(element) if element.is("tspan") => element,
                _ => continue,
            };
            let style = presentation_for(element, presentation);
            if MOVES.iter().any(|name| element.has_attribute(name)) {
                let next = TextPiece {
                    x: if element.has_attribute("x") {
                        num(element, "x", 0.0)
                    } else {
                        self.current.x + num(element, "dx", 0.0)
                    },
                    y: if element.has_attribute("y") {
                        num(element, "y", 0.0)
                    } else {
                        self.current.y + num(element, "dy", 0.0)
                    },
                    anchor: anchor(&style),
                    runs: Vec::new(),
                };
                self.pieces.push(std::mem::replace(&mut self.current, next));
            }
            self.walk(child, &style);
        }
    }
}

/// `collectTextPieces(element, scope)` (`text.ts:93`), with the scope's presentation.
pub fn collect_text_pieces(
    tree: &Tree,
    element: NodeId,
    presentation: &Presentation,
) -> Vec<TextPiece> {
    let Some(el) = tree.element(element) else {
        return Vec::new();
    };
    let mut walk = Walk {
        tree,
        pieces: Vec::new(),
        current: TextPiece {
            x: num(el, "x", 0.0),
            y: num(el, "y", 0.0),
            anchor: anchor(presentation),
            runs: Vec::new(),
        },
    };
    walk.walk(element, presentation);
    let Walk {
        mut pieces,
        current,
        ..
    } = walk;
    pieces.push(current);
    pieces
        .into_iter()
        .map(collapse_whitespace)
        .filter(|piece| !piece.runs.is_empty())
        .collect()
}
