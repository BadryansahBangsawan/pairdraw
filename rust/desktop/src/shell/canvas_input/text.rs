//! The mouse in the text being typed (`TextEditor.setCursorAt`, `selectWordAt`, `indexAt` in
//! `text/editor.ts`) and the links on the canvas (`editor/text/hyperlink.ts`). The gesture decides
//! what a click does; where it lands is read from the glyphs the canvas draws.

use canvas_input::gesture::GestureDrag;
use core_editor::canvas_input::{LAYER_HIT_PAD, Pointer};
use core_font_host::{FontHost, ParagraphOptions, TextLayout, layout_width};
use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::{Field, HyperlinkTarget, JsString, NodeField, NodePatch, SceneNode, Slot};

use super::Input;
use crate::App;
use crate::render::CONNECTOR_LABEL_HINT;
use crate::shell::text_or;
use crate::shell::ui5::link_spans;

/// The text being typed before an event: its layer, caret and anchor.
pub(super) struct Typing {
    node_id: JsString,
    cursor: usize,
    anchor: Option<usize>,
}

impl Typing {
    pub(super) fn of(input: &Input) -> Option<Typing> {
        input.gesture.text_edit.as_ref().map(|edit| Typing {
            node_id: edit.node_id.clone(),
            cursor: edit.cursor,
            anchor: edit.anchor,
        })
    }
}

fn laid_out(host: &FontHost, node: &SceneNode) -> Option<(TextLayout, f64)> {
    let mut layout = host.layout(node, &ParagraphOptions::default()).ok()?;
    layout.layout(host.faces(), layout_width(node, None)).ok()?;
    let offset = text_vertical_offset(node, layout.height());
    Some((layout, offset))
}

/// `indexAt(x, y)`: the character boundary closest to a point of the layer.
pub fn index_at(host: &FontHost, node: &SceneNode, x: f64, y: f64) -> Option<usize> {
    let (layout, offset) = laid_out(host, node)?;
    let y = y - offset;
    let lines = layout.lines();
    let mut first_line = 0;
    let mut found = None;
    let visible: Vec<_> = layout.blocks.iter().filter(|block| block.visible).collect();
    for (index, block) in visible.iter().enumerate() {
        let own = block.paragraph.get_line_metrics();
        let placed = lines.get(first_line..(first_line + own.len()).min(lines.len()));
        first_line += own.len();
        let bottom = placed
            .and_then(<[_]>::last)
            .map_or(block.y, |line| line.baseline + line.descent);
        let last = visible.get(index + 1).is_none();
        let gap = visible.get(index + 1).map_or(0.0, |next| next.space_before);
        if !last && y >= bottom + gap / 2.0 {
            continue;
        }
        // The line of the paragraph the point is on: where it was placed can differ from where
        // the paragraph alone puts it.
        let line = placed
            .unwrap_or_default()
            .iter()
            .position(|line| y < line.baseline + line.descent)
            .unwrap_or_else(|| own.len().saturating_sub(1));
        let inside = own.get(line).map_or(0.0, |line| line.baseline);
        found = Some((*block, inside));
        break;
    }
    let (block, inside) = found?;
    if block.empty {
        return Some(block.start);
    }
    let local = block
        .paragraph
        .get_glyph_position_at_coordinate(((x - block.x) as f32, inside as f32))
        .position;
    let local = usize::try_from(local).unwrap_or(0);
    Some(block.start + local.saturating_sub(block.lead).min(block.length))
}

/// `isWordBoundary(char)`: whitespace or punctuation.
fn is_word_boundary(unit: u16) -> bool {
    const MARKS: &str = ",.;:!?()[]{}\"'`<>/\\|@#$%^&*~+=-_";
    match char::from_u32(u32::from(unit)) {
        Some('\u{feff}') => true,
        // The one character Rust counts as whitespace and `\s` does not.
        Some('\u{85}') | None => false,
        Some(c) => c.is_whitespace() || MARKS.contains(c),
    }
}

/// `selectWord(pos)`: the word around a character boundary.
fn word_at(text: &[u16], at: usize) -> (usize, usize) {
    let at = at.min(text.len());
    let start = text[..at]
        .iter()
        .rposition(|unit| is_word_boundary(*unit))
        .map_or(0, |index| index + 1);
    let end = text[at..]
        .iter()
        .position(|unit| is_word_boundary(*unit))
        .map_or(text.len(), |index| at + index);
    (start, end)
}

/// The boundary under the pointer in the text being typed.
fn index_under(
    input: &Input,
    graph: &Graph,
    host: Option<&FontHost>,
    pointer: &Pointer,
) -> Option<usize> {
    let edit = input.gesture.text_edit.as_ref()?;
    let node = graph.node(&edit.node_id)?;
    let (x, y) = graph.absolute_position_of(node);
    index_at(host?, node, pointer.cx - x, pointer.cy - y).map(|at| at.min(edit.text.len()))
}

fn select_word(input: &mut Input, at: usize) {
    if let Some(edit) = input.gesture.text_edit.as_mut() {
        let (start, end) = word_at(&edit.text, at);
        edit.anchor = Some(start);
        edit.cursor = end;
    }
}

/// Puts the caret, or the word, where a press on the text being typed landed.
pub(super) fn place_after_press(
    input: &mut Input,
    graph: &Graph,
    host: Option<&FontHost>,
    pointer: &Pointer,
    before: Option<&Typing>,
) {
    let Some(before) = before else { return };
    let Some(at) = index_under(input, graph, host, pointer) else {
        return;
    };
    let same = input
        .gesture
        .text_edit
        .as_ref()
        .is_some_and(|edit| edit.node_id == before.node_id);
    // A press on another text goes on typing there, with the word under it selected.
    if !same || input.gesture.click_count == 2 {
        select_word(input, at);
        return;
    }
    if !matches!(input.gesture.drag, Some(GestureDrag::TextSelect(_))) {
        return;
    }
    if let Some(edit) = input.gesture.text_edit.as_mut() {
        edit.cursor = at;
        edit.anchor = pointer
            .shift
            .then(|| before.anchor.unwrap_or(before.cursor));
    }
}

/// Selects the word under a double-click that opened a text; a note's or a connector's text opens
/// with all of it selected, as the gesture left it.
pub(super) fn place_after_double_click(
    input: &mut Input,
    graph: &Graph,
    host: Option<&FontHost>,
    pointer: &Pointer,
    before: Option<&Typing>,
) {
    if before.is_some() {
        return;
    }
    let Some(id) = input
        .gesture
        .text_edit
        .as_ref()
        .map(|edit| edit.node_id.clone())
    else {
        return;
    };
    let generated = graph
        .node(&id)
        .and_then(|node| node.parent_id.value().cloned().flatten())
        .and_then(|parent| graph.node(&parent))
        .and_then(|parent| graph.generated_frame_text(parent))
        == Some(id);
    if generated {
        return;
    }
    if let Some(at) = index_under(input, graph, host, pointer) {
        select_word(input, at);
    }
}

/// Moves the end of a selection drag to the pointer.
pub(super) fn extend_to(
    input: &mut Input,
    graph: &Graph,
    host: Option<&FontHost>,
    pointer: &Pointer,
) {
    if !matches!(input.gesture.drag, Some(GestureDrag::TextSelect(_))) {
        return;
    }
    let Some(at) = index_under(input, graph, host, pointer) else {
        return;
    };
    if let Some(edit) = input.gesture.text_edit.as_mut() {
        edit.cursor = at;
    }
}

impl App {
    /// `fitEmptyLabelToPlaceholder` (`connectors/label-edit.ts`): an empty connector label being
    /// typed into has the size of its hint, and gets its own back when it is left empty.
    pub(in crate::shell) fn fit_empty_label(&mut self) {
        let App {
            document,
            input,
            render,
            page_id,
            dirty,
            ..
        } = self;
        let editing = input.text.as_ref().map(|text| text.node_id.clone());
        if input.fitted_label.as_ref().map(|(id, ..)| id) == editing.as_ref() {
            return;
        }
        let graph = document.graph_mut();
        let resize = |graph: &mut Graph, id: &JsString, (width, height): (f64, f64)| {
            let size = NodePatch(vec![
                NodeField::Width(Slot::Value(width)),
                NodeField::Height(Slot::Value(height)),
            ]);
            graph.update_node_preview(id, size)
        };
        let empty = |node: &SceneNode| node.text.value().is_none_or(|text| text.0.is_empty());
        if let Some((id, width, height)) = input.fitted_label.take()
            && graph.node(&id).is_some_and(empty)
            && resize(graph, &id, (width, height)).is_ok()
        {
            *dirty = true;
        }
        let Some(id) = editing else { return };
        let Some(label) = graph.node(&id).filter(|node| empty(node)).cloned() else {
            return;
        };
        if graph.labelled_connector(&label).is_none() {
            return;
        }
        let own = (
            label.width.value().copied().unwrap_or(0.0),
            label.height.value().copied().unwrap_or(0.0),
        );
        let hint = text_or("editor", "connectorLabelPlaceholder", CONNECTOR_LABEL_HINT);
        let filled = SceneNode {
            text: Field::Value(JsString::from(hint.as_str())),
            ..label
        };
        // A label drawn after the page opened: its face may not be loaded yet.
        let _ = render.prepare(graph, page_id);
        let host = render.font_host();
        let measurer = host.as_ref().map(|host| host.install());
        let size = core_editor::e6::measured_text_size(&filled, None);
        drop(measurer);
        if resize(graph, &id, size).is_ok() {
            input.fitted_label = Some((id, own.0, own.1));
            *dirty = true;
        }
    }

    /// `hyperlinkAtPoint(cx, cy)`: the link of the glyphs under a canvas point.
    fn hyperlink_at(&mut self, cx: f64, cy: f64) -> Option<HyperlinkTarget> {
        let host = self.render.font_host()?;
        let pad = LAYER_HIT_PAD / self.viewport.zoom;
        let page = self.editor.state.current_page_id.clone();
        let graph = self.document.graph_mut();
        let hit = graph.hit_test_deep(cx, cy, Some(&page), pad).ok()??;
        if self
            .input
            .text
            .as_ref()
            .is_some_and(|text| text.node_id == hit)
        {
            return None;
        }
        let node = graph.node(&hit)?;
        let on_path = node.text_path_data.value().is_some_and(Option::is_some);
        if node.type_.value().map(|kind| kind.as_str()) != Some("TEXT") || on_path {
            return None;
        }
        let spans = link_spans(node);
        if spans.is_empty() {
            return None;
        }
        let (x, y) = map_point(&invert(&graph.world_matrix_of(node))?, cx, cy);
        let (layout, offset) = laid_out(&host, node)?;
        let y = y - offset;
        spans
            .into_iter()
            .find(|(start, end, _)| {
                layout
                    .rects_for_range(*start as usize, *end as usize)
                    .iter()
                    .any(|rect| {
                        (f64::from(rect.left)..=f64::from(rect.right)).contains(&x)
                            && (f64::from(rect.top)..=f64::from(rect.bottom)).contains(&y)
                    })
            })
            .map(|(_, _, link)| link)
    }

    /// The link a click at a point of the canvas follows: with ⌘ or Ctrl held, and the Move tool
    /// (`useCanvasLinks`).
    pub fn followable_link(&mut self, x: f64, y: f64, held: bool) -> Option<HyperlinkTarget> {
        if !held || self.editor.view.active_tool != "SELECT" || self.input.dragging() {
            return None;
        }
        let (cx, cy) = self.viewport.screen_to_canvas(x, y);
        self.hyperlink_at(cx, cy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, at: usize) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let (start, end) = word_at(&units, at);
        String::from_utf16_lossy(&units[start..end])
    }

    #[test]
    fn a_word_ends_at_space_and_punctuation() {
        assert_eq!(word("Read the docs", 6), "the");
        assert_eq!(word("Read the docs", 13), "docs");
        assert_eq!(word("a.b", 0), "a");
        assert_eq!(word("", 0), "");
    }
}
