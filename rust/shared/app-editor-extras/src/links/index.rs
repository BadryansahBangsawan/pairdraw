//! `src/app/editor/links/index.ts`: the link editor over the editor's text hyperlinks.

use core_editor::Editor;
use core_text::{is_openable_link_url, normalize_link_url};
use scene_graph::scene::Graph;
use scene_graph::types::{HyperlinkTarget, HyperlinkTargetType, JsString, NodeType};

/// What the link editor shows for its texts: their shared link, none, or several.
#[derive(Clone, Debug, PartialEq)]
pub enum TextLinkValue {
    Link(HyperlinkTarget),
    None,
    Mixed,
}

impl TextLinkValue {
    /// The value as the editor spells it (`HyperlinkTarget | null | 'mixed'`).
    pub fn as_json(&self) -> serde_json::Value {
        match self {
            TextLinkValue::Link(target) => serde_json::json!({
                "type": target.type_.as_str(),
                "value": String::from_utf16_lossy(&target.value.0),
            }),
            TextLinkValue::None => serde_json::Value::Null,
            TextLinkValue::Mixed => serde_json::Value::String("mixed".to_owned()),
        }
    }
}

/// The link state of one text (`TextHyperlinkState`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextHyperlinkState {
    pub node_id: JsString,
    pub start: f64,
    pub end: f64,
    pub link: TextLinkValue,
}

/// The texts the link editor is open for (`TextLinkEdit`), without the DOM parts.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLinkEdit {
    pub node_ids: Vec<JsString>,
    /// The opener is the UI's (`HTMLElement`), keyed by the id the UI gives it.
    pub opener: Option<String>,
}

/// The link editor's state (`openEdit = shallowRef(...)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLinkEditorState {
    pub open: Option<TextLinkEdit>,
}

impl TextLinkEditorState {
    /// `textLinkEdit = computed(() => openEdit.value)`.
    pub fn edit(&self) -> Option<&TextLinkEdit> {
        self.open.as_ref()
    }

    /// `isTextLinkEditorOpen(editor)`: the editor that opened it.
    pub fn is_open_for(&self, editor_id: &str) -> bool {
        self.open
            .as_ref()
            .is_some_and(|edit| edit.opener.as_deref() == Some(editor_id))
    }

    pub fn close(&mut self) {
        self.open = None;
    }
}

/// The texts a link change acts on: the text being edited, or else the selected texts.
pub fn text_link_targets(editor: &Editor, graph: &Graph) -> Vec<JsString> {
    if let Some(editing) = &editor.e6.editing_text_id {
        return vec![editing.clone()];
    }
    editor
        .state
        .selected_ids
        .iter()
        .filter(|id| {
            graph
                .node(id)
                .is_some_and(|node| node.type_.value() == Some(&NodeType::Text))
        })
        .cloned()
        .collect()
}

/// `hyperlinkInRange(node, start, end)` for the whole text: its shared link, none, or several.
fn range_link(node: &scene_graph::types::SceneNode, start: f64, end: f64) -> TextLinkValue {
    if end <= start {
        return TextLinkValue::None;
    }
    let spans = style_runs_hyperlink_spans(node);
    let covering: Vec<(f64, f64, HyperlinkTarget)> = spans
        .into_iter()
        .filter(|(s, e, _)| *s < end && *e > start)
        .collect();
    let Some((_, _, first)) = covering.first() else {
        return TextLinkValue::None;
    };
    if covering
        .iter()
        .all(|(_, _, link)| link.type_ == first.type_ && link.value == first.value)
    {
        TextLinkValue::Link(first.clone())
    } else {
        TextLinkValue::Mixed
    }
}

/// The linked stretches of a text as `hyperlinkSpans(node)` reads them, from its style runs.
fn style_runs_hyperlink_spans(
    node: &scene_graph::types::SceneNode,
) -> Vec<(f64, f64, HyperlinkTarget)> {
    let mut spans = Vec::new();
    let Some(runs) = node.style_runs.value() else {
        return spans;
    };
    for run in runs.iter() {
        let start = run.start;
        let end = run.start + run.length;
        let Some(link) = run
            .style
            .hyperlink
            .value()
            .and_then(Option::as_ref)
            .cloned()
        else {
            continue;
        };
        match spans.last_mut() {
            Some((_, last_end, last_link))
                if *last_end == start
                    && last_link.type_ == link.type_
                    && last_link.value == link.value =>
            {
                *last_end = end;
            }
            _ => spans.push((start, end, link)),
        }
    }
    spans
}

fn same_link(a: &TextLinkValue, b: &TextLinkValue) -> bool {
    match (a, b) {
        (TextLinkValue::Link(a), TextLinkValue::Link(b)) => {
            a.type_ == b.type_ && a.value == b.value
        }
        (TextLinkValue::None, TextLinkValue::None) => true,
        (TextLinkValue::Mixed, TextLinkValue::Mixed) => true,
        _ => false,
    }
}

/// The link the texts share, for the panel and the link editor.
pub fn text_link_value(graph: &Graph, node_ids: &[JsString]) -> TextLinkValue {
    // `getTextHyperlink(nodeId)` per text: the link controls show the whole text's link (the
    // caret's range needs the live text editor, which is the UI's).
    let states: Vec<TextHyperlinkState> = node_ids
        .iter()
        .filter_map(|id| {
            let node = graph.node(id)?;
            if node.type_.value() != Some(&NodeType::Text) {
                return None;
            }
            let end = node.text.value().map_or(0.0, |t| t.0.len() as f64);
            Some(TextHyperlinkState {
                node_id: id.clone(),
                start: 0.0,
                end,
                link: range_link(node, 0.0, end),
            })
        })
        .collect();
    if states.is_empty() {
        return TextLinkValue::None;
    }
    let mut links = states.into_iter().map(|state| state.link);
    let Some(first) = links.next() else {
        return TextLinkValue::None;
    };
    if links.all(|link| same_link(&link, &first)) {
        first
    } else {
        TextLinkValue::Mixed
    }
}

/// Opens the link editor for the editor's texts; `opener` takes focus back when it closes.
pub fn open_text_link_editor(
    state: &mut TextLinkEditorState,
    editor: &Editor,
    graph: &Graph,
    opener: Option<String>,
) {
    let node_ids = text_link_targets(editor, graph);
    state.open = if node_ids.is_empty() {
        None
    } else {
        Some(TextLinkEdit { node_ids, opener })
    };
}

/// Where focus goes when the link editor closes, as far as it is not the DOM's: the opener when it
/// is still connected, else the text being edited, else the canvas. The UI resolves the elements;
/// this names which one wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextLinkFocus {
    Opener,
    EditingInput,
    Canvas,
}

pub fn text_link_focus_target(
    editor: &Editor,
    opener_connected: bool,
    canvas_present: bool,
) -> Option<TextLinkFocus> {
    if opener_connected {
        return Some(TextLinkFocus::Opener);
    }
    if editor.e6.editing_text_id.is_some() {
        return Some(TextLinkFocus::EditingInput);
    }
    canvas_present.then_some(TextLinkFocus::Canvas)
}

/// Links the texts to the address typed, as one undo step. Returns false, changing nothing, when
/// the address is not a web or mail address; texts with no characters to link are left as they
/// are.
pub fn apply_text_link(
    editor: &mut Editor,
    graph: &mut Graph,
    node_ids: &[JsString],
    url: &str,
) -> Result<bool, String> {
    let units: Vec<u16> = url.encode_utf16().collect();
    if normalize_link_url(&units).is_none() {
        return Ok(false);
    }
    let address: JsString = JsString(units);
    if node_ids.len() == 1 {
        editor.set_text_hyperlink(graph, &node_ids[0], Some(&address), None)?;
        return Ok(true);
    }
    let label: JsString = JsString("Set link".encode_utf16().collect());
    editor.run_batch(graph, &label, |editor, graph| {
        for id in node_ids {
            editor.set_text_hyperlink(graph, id, Some(&address), None)?;
        }
        Ok(())
    })?;
    Ok(true)
}

/// Removes the texts' links, as one undo step.
pub fn remove_text_link(
    editor: &mut Editor,
    graph: &mut Graph,
    node_ids: &[JsString],
) -> Result<(), String> {
    if node_ids.len() == 1 {
        editor.set_text_hyperlink(graph, &node_ids[0], None, None)?;
        return Ok(());
    }
    let label: JsString = JsString("Remove link".encode_utf16().collect());
    editor.run_batch(graph, &label, |editor, graph| {
        for id in node_ids {
            editor.set_text_hyperlink(graph, id, None, None)?;
        }
        Ok(())
    })
}

/// Follows the texts' shared link, as a ⌘-click on it does: the target to follow, or `None`.
/// The UI performs the follow (`editor.followHyperlink`).
pub fn follow_text_link(graph: &Graph, node_ids: &[JsString]) -> Option<HyperlinkTarget> {
    match text_link_value(graph, node_ids) {
        TextLinkValue::Link(target) => Some(target),
        _ => None,
    }
}

/// `openDocumentLink(url)`: the address to open, or `None` when it is not openable. The UI opens
/// it (`openExternalLink` on the desktop, a new tab in the browser).
pub fn openable_document_link(url: &str) -> Option<String> {
    let normalized = normalize_link_url(&url.encode_utf16().collect::<Vec<u16>>())?;
    is_openable_link_url(&normalized).then(|| String::from_utf16_lossy(&normalized))
}

/// A target's type and value, for the UI that renders a link.
pub fn target_kind(target: &HyperlinkTarget) -> HyperlinkTargetType {
    target.type_
}
