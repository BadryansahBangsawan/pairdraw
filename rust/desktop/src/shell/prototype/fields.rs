//! The text of a live field (`controls/fields.ts`): what it shows, what is typed into it, and
//! where its caret, its selection and the ring around a focused control go.

use std::rc::Rc;

use core_font_host::FontHost;
use scene_graph::matrix::{Mat3, invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::types::{
    Field, JsString, SceneNode, SceneNodeTextAlignHorizontal as Align, TextAutoResize,
    decode_node_patch,
};
use skia_safe::{Canvas, Color4f, Matrix, Paint, RRect, Rect, paint};

/// A field's text layer, which is its input.
pub(super) struct Text {
    pub path: JsString,
    pub value: String,
    /// The designed text of a field that also draws its empty state, shown while it is empty.
    pub placeholder: Option<String>,
}

/// The text being typed into a field.
pub struct Typing {
    pub(super) path: JsString,
    kind: Kind,
    pub text: String,
    /// The caret and the other end of the selection, as byte offsets.
    pub cursor: usize,
    pub anchor: usize,
    /// Where the part of a long line that shows starts, a byte offset.
    from: usize,
    pub(super) mark: Option<Mark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Line,
    Lines,
    Number,
}

/// A rectangle in a layer's own space: left, top, right, bottom.
type Edges = [f64; 4];

/// What the focus adds over a layer.
#[derive(Clone)]
pub struct Mark {
    matrix: Mat3,
    /// The size of the layer in the ring, and its corners.
    ring: Option<(f64, f64, f64)>,
    caret: Option<Edges>,
    selection: Vec<Edges>,
    ink: [f32; 3],
}

impl Typing {
    /// Tab selects what an input holds; a textarea gets the caret behind it.
    pub(super) fn new(kind: &str, path: &JsString, text: String) -> Self {
        let kind = match kind {
            "textarea" => Kind::Lines,
            "numberField" => Kind::Number,
            _ => Kind::Line,
        };
        Typing {
            path: path.clone(),
            kind,
            cursor: text.len(),
            anchor: if kind == Kind::Lines { text.len() } else { 0 },
            text,
            from: 0,
            mark: None,
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Another text than was typed, the caret behind it.
    pub(super) fn show(&mut self, text: String) {
        (self.cursor, self.anchor) = (text.len(), text.len());
        self.from = 0;
        self.text = text;
    }

    /// The window's field holds `text` now. Returns whether anything changed; a text the field
    /// does not take leaves everything as it was.
    pub(super) fn edit(
        &mut self,
        text: &str,
        cursor: usize,
        anchor: usize,
        range: (Option<f64>, Option<f64>),
    ) -> bool {
        // An input is one line: what is pasted loses its line breaks.
        let flat = |text: &str| -> String {
            let breaks = |letter: char| self.kind != Kind::Lines && matches!(letter, '\n' | '\r');
            text.chars().filter(|letter| !breaks(*letter)).collect()
        };
        let place = |at: usize| flat(text.get(..at).unwrap_or(text)).len();
        let (text, cursor, anchor) = (flat(text), place(cursor), place(anchor));
        // Only what is put in is checked, never what is deleted.
        if self.kind == Kind::Number
            && text != self.text
            && text.len() + self.cursor.abs_diff(self.anchor) > self.text.len()
            && !partial_number(&text, range)
        {
            return false;
        }
        if text == self.text && cursor == self.cursor && anchor == self.anchor {
            return false;
        }
        (self.text, self.cursor, self.anchor) = (text, cursor, anchor);
        true
    }

    /// Puts the caret where a press on the layer is.
    pub(super) fn press(
        &mut self,
        graph: &Graph,
        root: &JsString,
        (x, y): (f64, f64),
        host: Option<&Rc<FontHost>>,
    ) {
        let node = (graph.find_layer_by_path(root, &self.path).ok().flatten())
            .and_then(|id| graph.node(&id));
        let (Some(node), Some(host)) = (node, host) else {
            return;
        };
        let Some(inverse) = invert(&graph.world_matrix_of(node)) else {
            return;
        };
        let (x, y) = map_point(&inverse, x, y);
        let shown = &self.text[self.from.min(self.text.len())..];
        let places: Vec<usize> = shown.char_indices().map(|(at, _)| at).collect();
        // The letters before the point, which are the first ones of the text.
        let count = places.partition_point(|at| {
            let end = at + shown[*at..].chars().next().map_or(0, char::len_utf8);
            let boxes = boxes(host, node, shown, *at, end);
            boxes.last().is_some_and(|[left, top, right, bottom]| {
                *bottom <= y || (*top <= y && f64::midpoint(*left, *right) < x)
            })
        });
        let at = places.get(count).copied().unwrap_or(shown.len());
        self.cursor = self.from + at;
        self.anchor = self.cursor;
    }

    /// The part of the one line that fits in `width` and holds the caret.
    fn fit(&mut self, node: &SceneNode, width: f64, host: &Rc<FontHost>) -> std::ops::Range<usize> {
        if self.kind == Kind::Lines {
            return 0..self.text.len();
        }
        let mut line = node.clone();
        line.text = Field::Value(JsString::from(self.text.as_str()));
        line.width = Field::Value(1e6);
        line.text_align_horizontal = Field::Value(Align::Left);
        line.text_auto_resize = Field::Value(TextAutoResize::None);
        line.style_runs = Field::Value(Vec::new());
        let text = &self.text;
        let wide = |from: usize, to: usize| {
            let boxes = boxes(host, &line, text, from, to);
            let left = boxes.iter().map(|edges| edges[0]).fold(f64::MAX, f64::min);
            let right = boxes.iter().map(|edges| edges[2]).fold(f64::MIN, f64::max);
            (right - left).max(0.0)
        };
        let mut places: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        places.push(text.len());
        if wide(0, text.len()) <= width {
            self.from = 0;
            return 0..text.len();
        }
        let mut from = self.from.min(self.cursor);
        if wide(from, self.cursor) > width {
            let first =
                places.partition_point(|at| *at < self.cursor && wide(*at, self.cursor) > width);
            from = places[first.min(places.len() - 1)];
        }
        let last = places.partition_point(|at| *at <= from || wide(from, *at) <= width);
        self.from = from;
        from..places[last.max(1) - 1].max(self.cursor)
    }
}

/// The boxes of the letters between two byte offsets of `text`, which `node` shows.
fn boxes(host: &FontHost, node: &SceneNode, text: &str, from: usize, to: usize) -> Vec<Edges> {
    let units = |at: usize| text[..at].encode_utf16().count();
    let rects = host.range_rects(node, units(from), units(to));
    (rects.unwrap_or_default().iter())
        .map(|rect| [rect.left, rect.top, rect.right, rect.bottom].map(f64::from))
        .collect()
}

/// Draws a field's text layer with what the field holds. The layer keeps its box, as an input
/// does; one that hugs its text gets the room its parent has for it.
pub(super) fn place(
    graph: &mut Graph,
    root: &JsString,
    text: &Text,
    number: Option<f64>,
    typing: Option<&mut Typing>,
    host: Option<&Rc<FontHost>>,
) -> Result<(), String> {
    let Some(id) = graph.find_layer_by_path(root, &text.path)? else {
        return Ok(());
    };
    let Some(node) = graph.node(&id).cloned() else {
        return Ok(());
    };
    let value = match (&typing, number) {
        (Some(typing), _) => typing.text.clone(),
        (None, Some(number)) => written(number),
        (None, None) => text.value.clone(),
    };
    let empty = value.is_empty();
    let shown = if empty {
        text.placeholder.clone().unwrap_or_default()
    } else {
        value
    };
    let designed = node.text.value().cloned().unwrap_or_default();
    if typing.is_none() && designed == *shown.as_str() {
        return Ok(());
    }
    let size = |field: &Field<f64>| field.value().copied().unwrap_or(0.0);
    let (left, own) = (size(&node.x), size(&node.width));
    let hugs = node.text_auto_resize.value() == Some(&TextAutoResize::WidthAndHeight);
    let around = (node.parent_id.value().cloned().flatten())
        .and_then(|parent| graph.node(&parent).map(|parent| size(&parent.width)));
    let width = match around {
        Some(around) if hugs => own.max(around - left - left.clamp(0.0, 16.0)),
        _ => own,
    };
    let mut patch = serde_json::json!({
        "text": shown,
        "width": width,
        "textAutoResize": "NONE",
        "styleRuns": [],
        "derivedTextGlyphs": null,
        "textPicture": null,
    });
    let mut typing = typing;
    if !empty && let (Some(typing), Some(host)) = (&mut typing, host) {
        let part = typing.fit(&node, width, host);
        patch["text"] = typing.text[part].into();
    }
    graph.update_node(&id, decode_node_patch(&patch.to_string())?)?;
    if let Some(typing) = typing
        && let Some(node) = graph.node(&id)
    {
        typing.mark = Some(typing_mark(graph, node, typing, empty, host));
    }
    Ok(())
}

fn typing_mark(
    graph: &Graph,
    node: &SceneNode,
    typing: &Typing,
    empty: bool,
    host: Option<&Rc<FontHost>>,
) -> Mark {
    let shown = node
        .text
        .value()
        .map(ToString::to_string)
        .unwrap_or_default();
    let boxes = |from: usize, to: usize| {
        host.map_or_else(Vec::new, |host| boxes(host, node, &shown, from, to))
    };
    let at = |offset: usize| offset.saturating_sub(typing.from).min(shown.len());
    let (cursor, anchor) = if empty {
        (0, 0)
    } else {
        (at(typing.cursor), at(typing.anchor))
    };
    let height = node.height.value().copied().unwrap_or(0.0);
    let before = shown[..cursor]
        .chars()
        .next_back()
        .map_or(0, char::len_utf8);
    let after = shown[cursor..].chars().next().map_or(0, char::len_utf8);
    let caret = if before > 0 && !shown[..cursor].ends_with('\n') {
        (boxes(cursor - before, cursor).last())
            .map(|[_, top, right, bottom]| (*right, *top, *bottom))
    } else {
        (boxes(cursor, cursor + after).first()).map(|[left, top, _, bottom]| (*left, *top, *bottom))
    };
    let start = match (node.text_align_horizontal.value(), node.width.value()) {
        (Some(Align::Center), Some(width)) => width / 2.0,
        (Some(Align::Right), Some(width)) => *width,
        _ => 0.0,
    };
    let (x, top, bottom) = caret.unwrap_or((start, 0.0, height));
    let ink = (node.fills.value().and_then(|fills| fills.first())).map_or([0.0; 3], |fill| {
        [fill.color.r, fill.color.g, fill.color.b].map(|channel| channel as f32)
    });
    Mark {
        matrix: graph.world_matrix_of(node),
        ring: None,
        caret: Some([x, top, x, bottom]),
        selection: if cursor == anchor {
            Vec::new()
        } else {
            boxes(cursor.min(anchor), cursor.max(anchor))
        },
        ink,
    }
}

/// The ring a browser draws around a button that has the keys (`:focus-visible`).
pub(super) fn ring(graph: &Graph, id: &JsString) -> Option<Mark> {
    let node = graph.node(id)?;
    let size = |field: &Field<f64>| field.value().copied().unwrap_or(0.0);
    let (width, height) = (size(&node.width), size(&node.height));
    let round = size(&node.corner_radius).min(width.min(height) / 2.0);
    Some(Mark {
        matrix: graph.world_matrix_of(node),
        ring: Some((width, height, round)),
        caret: None,
        selection: Vec::new(),
        ink: [0.0; 3],
    })
}

impl Mark {
    /// Draws it over the page, whose matrix `canvas` is on.
    pub fn draw(&self, canvas: &Canvas, zoom: f64) {
        let pixel = (1.0 / zoom) as f32;
        let m = self.matrix.map(|value| value as f32);
        canvas.save();
        canvas.concat(&Matrix::new_all(
            m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8],
        ));
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        if let Some((width, height, round)) = self.ring {
            paint.set_color4f(Color4f::new(0.0, 0.4, 0.96, 0.8), None);
            paint.set_style(paint::Style::Stroke);
            paint.set_stroke_width(2.0 * pixel);
            let rect = Rect::from_wh(width as f32, height as f32).with_outset((pixel, pixel));
            let round = round as f32 + pixel;
            canvas.draw_rrect(RRect::new_rect_xy(rect, round, round), &paint);
        }
        let rect = |[left, top, right, bottom]: Edges| {
            Rect::new(left as f32, top as f32, right as f32, bottom as f32)
        };
        paint.set_style(paint::Style::Fill);
        paint.set_color4f(Color4f::new(0.0, 0.4, 0.96, 0.3), None);
        for edges in &self.selection {
            canvas.draw_rect(rect(*edges), &paint);
        }
        if let Some(caret) = self.caret.filter(|_| self.selection.is_empty()) {
            let [r, g, b] = self.ink;
            paint.set_color4f(Color4f::new(r, g, b, 1.0), None);
            let mut line = rect(caret);
            line.right = line.left + pixel;
            canvas.draw_rect(line, &paint);
        }
        canvas.restore();
    }
}

/// `NumberFormatter` of the number field, whose locale is English: groups of three, and three
/// decimals at most.
pub(super) fn written(number: f64) -> String {
    let rounded = format!("{:.3}", number.abs());
    let (whole, decimals) = rounded.split_once('.').unwrap_or((&rounded, ""));
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let decimals = decimals.trim_end_matches('0');
    let sign = if number < 0.0 { "-" } else { "" };
    let point = if decimals.is_empty() { "" } else { "." };
    format!("{sign}{grouped}{point}{decimals}")
}

/// `NumberParser.parse`; `None` for a text that is no number.
pub(super) fn parsed(text: &str) -> Option<f64> {
    let plain = text.trim().replace(',', "");
    let bare = plain.trim_start_matches(['-', '+']);
    let digits = bare
        .chars()
        .all(|letter| letter.is_ascii_digit() || letter == '.');
    (digits && bare.contains(|letter: char| letter.is_ascii_digit()))
        .then(|| plain.parse().ok())
        .flatten()
}

/// `NumberParser.isValidPartialNumber`: a number, or the start of one.
fn partial_number(text: &str, (least, most): (Option<f64>, Option<f64>)) -> bool {
    let text = text.trim();
    let bare = if least.is_none_or(|least| least < 0.0) {
        text.strip_prefix('-').unwrap_or(text)
    } else {
        text
    };
    let bare = if bare.len() == text.len() && most.is_none_or(|most| most > 0.0) {
        bare.strip_prefix('+').unwrap_or(bare)
    } else {
        bare
    };
    !bare.starts_with(',')
        && bare
            .replacen('.', "", 1)
            .chars()
            .all(|letter| letter.is_ascii_digit() || letter == ',')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_and_read_as_in_the_web_app() {
        for (number, text) in [
            (0.0, "0"),
            (1234.5, "1,234.5"),
            (-1_000_000.0, "-1,000,000"),
            (0.1234, "0.123"),
        ] {
            assert_eq!(written(number), text);
        }
        assert_eq!(parsed("1,234.5"), Some(1234.5));
        for none in ["", "-", ".", "1-2", "abc"] {
            assert_eq!(parsed(none), None, "{none:?}");
        }
        let range = (Some(0.0), Some(100.0));
        for (text, valid) in [
            ("", true),
            ("1.", true),
            ("1.2.3", false),
            ("-", false),
            ("a", false),
        ] {
            assert_eq!(partial_number(text, range), valid, "{text:?}");
        }
        assert!(partial_number("-4", (Some(-10.0), None)));
    }

    #[test]
    fn an_input_takes_one_line_and_a_number_field_only_numbers() {
        let path = JsString::from("Field");
        let mut line = Typing::new("textField", &path, "ab".into());
        assert_eq!((line.cursor, line.anchor), (2, 0));
        assert!(line.edit("a\nb\r\nc", 6, 6, (None, None)));
        assert_eq!((line.text.as_str(), line.cursor), ("abc", 3));
        let mut lines = Typing::new("textarea", &path, "a".into());
        assert!(lines.edit("a\n", 2, 2, (None, None)));
        assert_eq!(lines.text, "a\n");
        let mut number = Typing::new("numberField", &path, "5".into());
        assert!(!number.edit("5x", 2, 2, (None, None)));
        assert!(!number.edit("x", 1, 1, (None, None)), "over the selection");
        assert_eq!(number.text, "5");
        assert!(number.edit("", 0, 0, (None, None)));
    }
}
