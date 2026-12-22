//! Milestone 4 slice UI5: Find layers in the command palette's list (`FindLayersDialog.vue`), the
//! rename dialog for several layers (`RenameSelectionDialog.vue`), the text link editor on the
//! canvas (`TextLinkEditor.vue`, `src/app/editor/links/`) and the way back from Toggle UI
//! (`WorkspacePill.vue`).

use std::cell::RefCell;
use std::rc::Rc;

use core_editor::Editor;
use core_text::{is_openable_link_url, normalize_link_url};
use scene_graph::scene::Graph;
use scene_graph::types::{
    CharacterStyleOverride, Field, HyperlinkTarget, HyperlinkTargetType, JsString, NodeField,
    NodePatch, SceneNode, Slot, TextDecoration,
};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use super::panels::layer_icon_name;
use super::{PaletteGroup, PaletteItem, Shell, ToastTone, text_or};
use crate::{App, MainWindow, Modifiers, PointerKind, UI5};

/// `FIND_LAYERS_LIMIT` (`src/app/editor/layers/find.ts`).
const FIND_LAYERS_LIMIT: usize = 2000;
/// `REVEAL_MARGIN` (viewport.ts).
const REVEAL_MARGIN: f64 = 48.0;

#[derive(Default)]
pub struct Ui5State {
    /// The type and name of each layer the open rename dialog names, in selection order.
    rename: Option<Vec<(&'static str, JsString)>>,
    link: Option<LinkEdit>,
}

/// The texts the link editor is open for, and what closes it when it changes: the page, the text
/// being edited and the selection.
struct LinkEdit {
    node_ids: Vec<JsString>,
    page: JsString,
    editing: Option<JsString>,
    selected: Vec<JsString>,
    /// The address the form was last filled from.
    url: String,
}

/// What the texts link to (`TextLinkValue`).
#[derive(Clone, Debug, PartialEq)]
enum LinkValue {
    None,
    Mixed,
    Link(HyperlinkTarget),
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn name_of(node: &SceneNode) -> String {
    node.name.value().map(JsString::spelled).unwrap_or_default()
}

// -- Find layers ----------------------------------------------------------------------------------

/// `findableLayers(store)`: the page's layers as the layers panel lists them, front first and
/// parents before their children, with the names of the layers each one sits in.
fn findable_layers<'g>(graph: &'g Graph, page: &JsString) -> Vec<(&'g SceneNode, Vec<String>)> {
    let children = |node: &SceneNode| node.child_ids.value().cloned().unwrap_or_default();
    let mut found = Vec::new();
    let mut pending: Vec<(JsString, Vec<String>)> = graph
        .node(page)
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .map(|id| (id, Vec::new()))
        .collect();
    while found.len() < FIND_LAYERS_LIMIT
        && let Some((id, ancestors)) = pending.pop()
    {
        let Some(node) = graph.node(&id) else {
            continue;
        };
        let mut inside = ancestors.clone();
        inside.push(name_of(node));
        pending.extend(children(node).into_iter().map(|id| (id, inside.clone())));
        found.push((node, ancestors));
    }
    found
}

/// The dialog's one group: nested layers show once the search matches them.
pub(super) fn find_layers_group(app: &App) -> PaletteGroup {
    PaletteGroup {
        label: String::new(),
        items: findable_layers(app.document.graph(), &app.page_id)
            .into_iter()
            .filter_map(|(node, ancestors)| {
                Some(PaletteItem {
                    id: format!("layer:{}", node.id.value()?.spelled()),
                    label: name_of(node),
                    icon: Some(layer_icon_name(node).to_owned()),
                    keys: Vec::new(),
                    description: (!ancestors.is_empty()).then(|| ancestors.join(" / ")),
                    keywords: Vec::new(),
                    disabled: false,
                    children: Vec::new(),
                    search_only: !ancestors.is_empty(),
                })
            })
            .collect(),
    }
}

/// The strings of the palette's list: the command palette's, or Find layers'.
pub(super) fn apply_palette_labels(window: &MainWindow, layers: bool) {
    let set =
        |key: &str, fallback: &str| -> SharedString { text_or("commands", key, fallback).into() };
    if layers {
        let title = set("findLayersTitle", "Find layers");
        window.set_palette_placeholder(set("findLayersPlaceholder", "Find a layer on this page…"));
        window.set_palette_search_label(title.clone());
        window.set_palette_label(title);
        window.set_palette_empty(set("findLayersEmpty", "No layers found."));
    } else {
        window
            .set_palette_placeholder(set("paletteSearchPlaceholder", "Type a command or search…"));
        window.set_palette_search_label(set("paletteSearchAriaLabel", "Search commands"));
        window.set_palette_label(set("paletteAriaLabel", "Command palette"));
        window.set_palette_empty(set("paletteNoCommands", "No commands found"));
    }
}

// -- Rename ---------------------------------------------------------------------------------------

/// Whether the pattern is a regular expression, as the edit compiles it.
fn pattern_is_valid(pattern: &str) -> bool {
    pattern.is_empty() || regress::Regex::new(pattern).is_ok()
}

/// `previewRenameSelected(options)`: the names the pattern gives. The engine keeps its preview to
/// itself, so the layers' types and names are renamed in a graph of their own, by the edit itself.
fn preview_names(
    layers: &[(&'static str, JsString)],
    pattern: &str,
    replacement: &str,
    start: f64,
) -> Result<Vec<String>, String> {
    let next = Rc::new(std::cell::Cell::new(0u32));
    let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next.set(next.get() + 1);
        format!("rename:{}", next.get())
    }));
    let mut graph = Graph::new(ids)?;
    let page = graph
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "The preview has no page.".to_owned())?;
    let mut copies = Vec::with_capacity(layers.len());
    for (kind, name) in layers {
        let named = NodePatch(vec![NodeField::Name(Slot::Value(name.clone()))]);
        copies.push(graph.create_node(kind, &page, &named)?);
    }
    let mut editor = Editor::new(&graph)?;
    editor.set_selected_ids(copies.clone());
    editor.rename_selected(
        &mut graph,
        &JsString::from(pattern),
        &JsString::from(replacement),
        start,
    )?;
    Ok(copies
        .iter()
        .filter_map(|id| graph.node(id))
        .map(name_of)
        .collect())
}

/// What a `type="number"` field with `v-model.number` gives: a cleared field counts from 0.
fn start_number(typed: &str) -> f64 {
    typed.trim().parse().unwrap_or(0.0)
}

// -- Text links -----------------------------------------------------------------------------------

/// `hyperlinkSpans(node)`: the linked stretches of a text.
fn link_spans(node: &SceneNode) -> Vec<(f64, f64, HyperlinkTarget)> {
    let length = text_length(node);
    let mut spans: Vec<(f64, f64, HyperlinkTarget)> = Vec::new();
    for run in node.style_runs.value().into_iter().flatten() {
        let Field::Value(Some(link)) = &run.style.hyperlink else {
            continue;
        };
        let (start, end) = (run.start.min(length), (run.start + run.length).min(length));
        match spans.last_mut() {
            _ if end <= start => {}
            Some(last) if last.1 == start && last.2 == *link => last.1 = end,
            _ => spans.push((start, end, link.clone())),
        }
    }
    spans
}

fn text_length(node: &SceneNode) -> f64 {
    node.text.value().map_or(0.0, |text| text.0.len() as f64)
}

/// `hyperlinkInRange(node, start, end)`.
fn link_in_range(node: &SceneNode, start: f64, end: f64) -> LinkValue {
    let mut covering = link_spans(node)
        .into_iter()
        .filter(|(from, to, _)| end > start && *from < end && *to > start);
    match (covering.next(), covering.next()) {
        (None, _) => LinkValue::None,
        (Some((from, to, link)), None) if from <= start && to >= end => LinkValue::Link(link),
        _ => LinkValue::Mixed,
    }
}

/// `linkRange(node)` (hyperlink.ts:59): the selected characters while the text is edited, or the
/// link the caret stands in, and otherwise the whole text.
fn link_range(app: &App, node: &SceneNode) -> (f64, f64) {
    let whole = (0.0, text_length(node));
    let Some(session) = app
        .input
        .text
        .as_ref()
        .filter(|session| Some(&session.node_id) == node.id.value())
    else {
        return whole;
    };
    if session.has_selection() {
        let (from, to) = session.range();
        return (from as f64, to as f64);
    }
    let caret = session.cursor as f64;
    let spans = link_spans(node);
    spans
        .iter()
        .find(|(from, to, _)| *from <= caret && caret < *to)
        .or_else(|| spans.iter().find(|(_, to, _)| *to == caret))
        .map_or(whole, |(from, to, _)| (*from, *to))
}

/// `textLinkTargets(editor)`: the text being edited, or else the selected texts.
pub(super) fn link_targets(app: &App) -> Vec<JsString> {
    if let Some(session) = &app.input.text {
        return vec![session.node_id.clone()];
    }
    app.editor
        .state
        .selected_ids
        .iter()
        .filter(|id| {
            app.document
                .graph()
                .node(id)
                .is_some_and(|node| kind(node) == "TEXT")
        })
        .cloned()
        .collect()
}

/// `textLinkValue(editor, nodeIds)`: the link the texts share.
fn link_value(app: &App, ids: &[JsString]) -> LinkValue {
    let mut links = ids
        .iter()
        .filter_map(|id| app.document.graph().node(id))
        .map(|node| {
            let (start, end) = link_range(app, node);
            link_in_range(node, start, end)
        });
    let first = links.next().unwrap_or(LinkValue::None);
    if links.all(|link| link == first) {
        first
    } else {
        LinkValue::Mixed
    }
}

/// `setTextHyperlink(nodeId, url)` for each text, as one undo step.
fn set_links(app: &mut App, ids: &[JsString], address: Option<&JsString>) -> Result<(), String> {
    let _measurer = app.render.font_host().map(|host| host.install());
    let editing = match (&app.input.text, ids) {
        (Some(session), [id]) if session.node_id == *id => app.document.graph().node(id).cloned(),
        _ => None,
    };
    if let Some(node) = editing {
        let (start, end) = link_range(app, &node);
        return set_edited_link(app, &node, start, end, address);
    }
    let label = JsString::from(if address.is_some() {
        "Set link"
    } else {
        "Remove link"
    });
    let App {
        document, editor, ..
    } = app;
    editor.run_batch(document.graph_mut(), &label, |editor, graph| {
        for id in ids {
            editor.set_text_hyperlink(graph, id, address, None)?;
        }
        Ok(())
    })
}

/// The link change of the text being edited: what was typed becomes its own step first, then
/// `text[start, end)` links to `address`, and characters that linked nowhere are underlined.
fn set_edited_link(
    app: &mut App,
    node: &SceneNode,
    start: f64,
    end: f64,
    address: Option<&JsString>,
) -> Result<(), String> {
    if end <= start {
        return Ok(());
    }
    let link = address.map(|address| HyperlinkTarget {
        type_: HyperlinkTargetType::Url,
        value: address.clone(),
    });
    let mut unlinked = Vec::new();
    let mut from = start;
    for (span_start, span_end, _) in link_spans(node) {
        if span_end <= from || span_start >= end {
            continue;
        }
        if span_start > from {
            unlinked.push((from, span_start));
        }
        from = from.max(span_end);
    }
    if from < end {
        unlinked.push((from, end));
    }
    let App {
        document,
        editor,
        input,
        ..
    } = app;
    let Some((cursor, anchor)) = input.text.as_ref().map(|text| (text.cursor, text.anchor)) else {
        return Ok(());
    };
    let mut style = |editor: &mut Editor,
                     graph: &mut Graph,
                     range: (f64, f64),
                     patch: &CharacterStyleOverride,
                     label: &str|
     -> Result<(), String> {
        if let Some(text) = input.text.as_mut() {
            (text.anchor, text.cursor) = (range.0 as usize, range.1 as usize);
        }
        input
            .style_selected_text(editor, graph, patch, JsString::from(label))
            .map(|_| ())
    };
    let linked = |underline: bool| CharacterStyleOverride {
        hyperlink: Field::Value(link.clone()),
        text_decoration: if underline {
            Field::Value(TextDecoration::Underline)
        } else {
            Field::default()
        },
        ..CharacterStyleOverride::default()
    };
    let graph = document.graph_mut();
    let result = if link.is_none() {
        style(editor, graph, (start, end), &linked(false), "Remove link")
    } else if unlinked == [(start, end)] {
        style(editor, graph, (start, end), &linked(true), "Set link")
    } else {
        editor.run_batch(graph, &JsString::from("Set link"), |editor, graph| {
            style(editor, graph, (start, end), &linked(false), "Set link")?;
            for range in &unlinked {
                style(editor, graph, *range, &linked(true), "Set link")?;
            }
            Ok(())
        })
    };
    if let Some(text) = app.input.text.as_mut() {
        (text.cursor, text.anchor) = (cursor, anchor);
    }
    result
}

/// `openExternalLink(url)` for a document's link: the address is checked again, since it may come
/// from anyone.
fn open_document_link(url: &JsString) {
    if !is_openable_link_url(&url.0) {
        return;
    }
    let url = url.spelled();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &url])
        .spawn();
}

/// Puts the open link editor under its first text again, as a pan or a zoom moved the text.
pub(crate) fn follow_link_editor(window: &slint::Weak<MainWindow>, app: &App) {
    let Some(window) = window.upgrade() else {
        return;
    };
    let ui = window.global::<UI5>();
    if ui.get_link_open()
        && let Some(id) = link_targets(app).first()
    {
        place_link_editor(&window, app, id);
    }
}

fn place_link_editor(window: &MainWindow, app: &App, id: &JsString) {
    let Some(node) = app.document.graph().node(id) else {
        return;
    };
    let bounds = app.document.graph().axis_aligned_world_bounds(node);
    let (left, top) = app.viewport.canvas_to_screen(bounds.x, bounds.y);
    let (_, bottom) = app
        .viewport
        .canvas_to_screen(bounds.x, bounds.y + bounds.height);
    let canvas_x = f64::from(window.get_canvas_left());
    let ui = window.global::<UI5>();
    ui.set_link_x((canvas_x + left) as f32);
    ui.set_link_top((crate::TOP_BAR_HEIGHT + top) as f32);
    ui.set_link_bottom((crate::TOP_BAR_HEIGHT + bottom) as f32);
}

impl Shell {
    // -- Find layers --------------------------------------------------------------------------

    /// `openFindLayers(store)`.
    pub(super) fn open_find_layers(&mut self) -> bool {
        let Some(app) = self.app() else { return false };
        let group = find_layers_group(&app.borrow());
        self.open_palette_with(vec![group], true);
        true
    }

    /// `goToLayer(store, nodeId)`: selects the layer and brings it into view.
    pub(super) fn go_to_layer(&mut self, id: &str) {
        let Some(app) = self.app() else { return };
        let id = JsString::from(id);
        let gliding = {
            let mut app = app.borrow_mut();
            if app.document.graph().node(&id).is_none() {
                return;
            }
            app.sync_view();
            let App {
                document, editor, ..
            } = &mut *app;
            if let Err(error) = editor.select(document.graph(), std::slice::from_ref(&id), false) {
                drop(app);
                self.toast(&error, ToastTone::Error);
                return;
            }
            editor.reveal_nodes(document.graph(), &[id], REVEAL_MARGIN);
            app.pull_editor_view();
            app.editor.is_viewport_tweening()
        };
        self.after_panel_edit();
        self.refresh_canvas_ui();
        if gliding {
            self.schedule_viewport_tween();
        }
    }

    // -- Rename -------------------------------------------------------------------------------

    /// `openRenameSelection(store)` for several layers.
    pub(super) fn open_rename_dialog(&mut self) -> bool {
        let (Some(app), Some(window)) = (self.app(), self.window()) else {
            return false;
        };
        let layers: Vec<(&'static str, JsString)> = {
            let app = app.borrow();
            app.editor
                .selected_nodes(app.document.graph())
                .iter()
                .map(|node| (kind(node), node.name.value().cloned().unwrap_or_default()))
                .collect()
        };
        if layers.is_empty() {
            return false;
        }
        let ui = window.global::<UI5>();
        ui.set_rename_heading(
            text_or("rename", "layers", "Rename {count} layers")
                .replace("{count}", &layers.len().to_string())
                .into(),
        );
        ui.set_rename_match(SharedString::new());
        ui.set_rename_replacement(SharedString::new());
        ui.set_rename_start("1".into());
        self.ui5.borrow_mut().rename = Some(layers);
        self.rename_edited();
        ui.set_rename_open(true);
        true
    }

    /// A field changed: the names it gives, the number field and whether it can rename.
    fn rename_edited(&mut self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<UI5>();
        let state = self.ui5.borrow();
        let Some(layers) = &state.rename else { return };
        let (pattern, replacement) = (ui.get_rename_match(), ui.get_rename_replacement());
        let given = !pattern.is_empty() || !replacement.is_empty();
        let invalid = !pattern_is_valid(&pattern);
        let names = if given && !invalid {
            preview_names(
                layers,
                &pattern,
                &replacement,
                start_number(&ui.get_rename_start()),
            )
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        let shown: Vec<SharedString> = if names.is_empty() {
            layers
                .iter()
                .map(|(_, name)| name.spelled().into())
                .collect()
        } else {
            names.into_iter().map(SharedString::from).collect()
        };
        ui.set_rename_names(ModelRc::new(VecModel::from(shown)));
        ui.set_rename_descending(replacement.contains("$N"));
        ui.set_rename_numbered(replacement.contains("$n") || replacement.contains("$N"));
        ui.set_rename_invalid(invalid);
        ui.set_rename_can_submit(given && !invalid);
    }

    /// `insertToken(token)`: the token goes over the selection of the replacement.
    fn rename_insert(&mut self, token: &str, cursor: i32, anchor: i32) -> i32 {
        let Some(window) = self.window() else {
            return 0;
        };
        let ui = window.global::<UI5>();
        let text = ui.get_rename_replacement().to_string();
        let at = |offset: i32| {
            let offset = usize::try_from(offset).unwrap_or(0).min(text.len());
            if text.is_char_boundary(offset) {
                offset
            } else {
                text.len()
            }
        };
        let (from, to) = (at(cursor.min(anchor)), at(cursor.max(anchor)));
        ui.set_rename_replacement(format!("{}{token}{}", &text[..from], &text[to..]).into());
        self.rename_edited();
        (from + token.len()) as i32
    }

    fn rename_submit(&mut self) {
        let (Some(window), Some(app)) = (self.window(), self.app()) else {
            return;
        };
        let ui = window.global::<UI5>();
        if !ui.get_rename_open() || !ui.get_rename_can_submit() {
            return;
        }
        let result = {
            let mut app = app.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            editor.rename_selected(
                document.graph_mut(),
                &JsString::from(ui.get_rename_match().as_str()),
                &JsString::from(ui.get_rename_replacement().as_str()),
                start_number(&ui.get_rename_start()),
            )
        };
        self.rename_close();
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn rename_close(&mut self) {
        self.ui5.borrow_mut().rename = None;
        if let Some(window) = self.window() {
            window.global::<UI5>().set_rename_open(false);
        }
        self.focus_canvas();
    }

    // -- Text links ---------------------------------------------------------------------------

    /// `openTextLinkEditor(editor)`.
    pub(super) fn open_link_editor(&mut self) -> bool {
        let (Some(app), Some(window)) = (self.app(), self.window()) else {
            return false;
        };
        {
            let app = app.borrow();
            let node_ids = link_targets(&app);
            let Some(first) = node_ids.first().cloned() else {
                return false;
            };
            place_link_editor(&window, &app, &first);
            self.ui5.borrow_mut().link = Some(LinkEdit {
                node_ids,
                page: app.page_id.clone(),
                editing: app.input.text.as_ref().map(|text| text.node_id.clone()),
                selected: app.editor.state.selected_ids.clone(),
                url: String::new(),
            });
        }
        let ui = window.global::<UI5>();
        ui.set_link_draft(SharedString::new());
        ui.set_link_invalid(false);
        self.refresh_ui5();
        ui.set_link_open(true);
        true
    }

    /// The link editor and the Show UI pill follow the document: the editor closes with a new
    /// selection, another page or its texts going away, and shows the link an undo gives back.
    pub(super) fn refresh_ui5(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<UI5>();
        let name = {
            let workspace = self.workspace.borrow();
            workspace
                .registry
                .active_tab()
                .map(|tab| tab.name.clone())
                .unwrap_or_default()
        };
        ui.set_document_name(name.into());
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        ui.set_link_present(link_value(&app, &link_targets(&app)) != LinkValue::None);
        let mut state = self.ui5.borrow_mut();
        let Some(edit) = &mut state.link else { return };
        let graph = app.document.graph();
        let same = edit.page == app.page_id
            && edit.editing.as_ref() == app.input.text.as_ref().map(|text| &text.node_id)
            && edit.selected == app.editor.state.selected_ids
            && edit.node_ids.iter().all(|id| graph.node(id).is_some());
        if !same {
            state.link = None;
            ui.set_link_open(false);
            return;
        }
        let value = link_value(&app, &edit.node_ids);
        let (url, placeholder) = match &value {
            LinkValue::Mixed => (
                String::new(),
                text_or("editor", "textLinkMixed", "Several links"),
            ),
            LinkValue::Link(link) if link.type_ == HyperlinkTargetType::Url => {
                (link.value.spelled(), String::new())
            }
            LinkValue::Link(link) => (
                String::new(),
                text_or("editor", "textLinkToLayer", "Links to {name}").replace(
                    "{name}",
                    &graph.node(&link.value).map(name_of).unwrap_or_default(),
                ),
            ),
            LinkValue::None => (String::new(), String::new()),
        };
        ui.set_link_placeholder(if placeholder.is_empty() {
            text_or(
                "editor",
                "textLinkPlaceholder",
                "Paste a link or email address",
            )
            .into()
        } else {
            placeholder.into()
        });
        ui.set_link_linked(value != LinkValue::None);
        ui.set_link_followable(matches!(value, LinkValue::Link(_)));
        if edit.url != url {
            ui.set_link_draft(url.as_str().into());
            ui.set_link_invalid(false);
            edit.url = url;
        }
        if let Some(first) = edit.node_ids.first() {
            place_link_editor(&window, &app, first);
        }
    }

    fn link_close(&mut self) {
        self.ui5.borrow_mut().link = None;
        if let Some(window) = self.window() {
            window.global::<UI5>().set_link_open(false);
        }
        self.focus_canvas();
    }

    /// `apply(url)` and `remove()` of the form: the change, then the editor closes.
    fn link_set(&mut self, address: Option<JsString>) {
        if let Some(ids) = self.edited_link_texts() {
            self.set_links_of(&ids, address);
        }
    }

    fn edited_link_texts(&self) -> Option<Vec<JsString>> {
        let state = self.ui5.borrow();
        state.link.as_ref().map(|edit| edit.node_ids.clone())
    }

    fn set_links_of(&mut self, ids: &[JsString], address: Option<JsString>) {
        let Some(app) = self.app() else { return };
        let result = set_links(&mut app.borrow_mut(), ids, address.as_ref());
        self.link_close();
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn link_apply(&mut self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<UI5>();
        let typed: Vec<u16> = ui.get_link_draft().encode_utf16().collect();
        match normalize_link_url(&typed) {
            Some(address) => self.link_set(Some(JsString(address))),
            None => ui.set_link_invalid(true),
        }
    }

    /// `followHyperlink(link)`: an address opens outside the editor, a layer or page is shown.
    fn link_follow(&mut self, ids: &[JsString]) {
        let Some(app) = self.app() else { return };
        let target = {
            let app = app.borrow();
            match link_value(&app, ids) {
                LinkValue::Link(link) => link,
                _ => return,
            }
        };
        if target.type_ == HyperlinkTargetType::Url {
            open_document_link(&target.value);
            return;
        }
        let (page, is_page, current) = {
            let app = app.borrow();
            let graph = app.document.graph();
            let Some(page) = graph.page_of(&target.value) else {
                return;
            };
            let is_page = graph
                .node(&target.value)
                .is_some_and(|node| kind(node) == "CANVAS");
            let current = page == app.page_id;
            (page, is_page, current)
        };
        if !current {
            self.page_click(&page.spelled());
        }
        if !is_page {
            self.go_to_layer(&target.value.spelled());
        }
    }

    // -- The canvas menu's link entries --------------------------------------------------------

    /// `textLinkMenuEntries(editor, labels)`: which entries the selected texts get. `false` when
    /// no text is selected.
    pub(super) fn fill_link_menu(&self) -> bool {
        let (Some(app), Some(window)) = (self.app(), self.window()) else {
            return false;
        };
        let app = app.borrow();
        let ids = link_targets(&app);
        let link = link_value(&app, &ids);
        let ui = window.global::<UI5>();
        let label = match link {
            _ if ids.is_empty() => String::new(),
            LinkValue::None => text_or("editor", "addTextLink", "Add link"),
            _ => text_or("editor", "editTextLink", "Edit link"),
        };
        ui.set_menu_link_label(label.into());
        ui.set_menu_linked(link != LinkValue::None);
        ui.set_menu_followable(matches!(link, LinkValue::Link(_)));
        !ids.is_empty()
    }

    fn run_link_menu(&mut self, action: &str) {
        self.close_canvas_context_menu();
        let Some(app) = self.app() else { return };
        let ids = link_targets(&app.borrow());
        match action {
            "edit" => {
                self.open_link_editor();
            }
            "open" => self.link_follow(&ids),
            "remove" => self.set_links_of(&ids, None),
            _ => {}
        }
    }

    /// `selectAtContextPoint(event)`: a right click selects the layer under it, and leaves the
    /// selection alone when that layer is in it or its text is being edited.
    pub(super) fn select_at_context_point(&self, x: f64, y: f64, mods: Modifiers) {
        let Some(app) = self.app() else { return };
        let mut app = app.borrow_mut();
        let (at_x, at_y) = app.viewport.screen_to_canvas(x, y);
        let in_edited_text = app
            .input
            .text
            .as_ref()
            .and_then(|text| app.document.graph().node(&text.node_id))
            .is_some_and(|node| {
                let bounds = app.document.graph().axis_aligned_world_bounds(node);
                (bounds.x..=bounds.x + bounds.width).contains(&at_x)
                    && (bounds.y..=bounds.y + bounds.height).contains(&at_y)
            });
        if in_edited_text {
            return;
        }
        let before = app.editor.state.selected_ids.clone();
        let _ = app.pointer(PointerKind::Down, x, y, 0, mods);
        let _ = app.pointer(PointerKind::Up, x, y, 0, mods);
        if let [hit] = app.editor.state.selected_ids.as_slice()
            && before.contains(hit)
        {
            app.editor.set_selected_ids(before);
        }
    }

    // -- Credential access ----------------------------------------------------------------------

    /// `useCredentialSettings()`: Settings > General tells that access to saved credentials is
    /// paused, or that it could not be checked, and stays silent otherwise.
    pub(super) fn refresh_credential_access(&self) {
        let Some(window) = self.window() else { return };
        let store = self.workspace.borrow().credential_store.clone();
        let paused = store.lock().map(|store| store.access_paused());
        let text = |key: &str, fallback: &str| -> SharedString {
            text_or("credentials", key, fallback).into()
        };
        let (title, heading, action) = match paused {
            Ok(false) => Default::default(),
            Ok(true) => (
                text("settingsTitle", "Saved credentials"),
                text("accessPaused", "Access to saved credentials is paused."),
                text("retryAccess", "Retry access"),
            ),
            Err(_) => (
                text("settingsTitle", "Saved credentials"),
                text(
                    "checkFailed",
                    "Could not check access to saved credentials.",
                ),
                text("retryCheck", "Retry check"),
            ),
        };
        let ui = window.global::<UI5>();
        ui.set_credential_title(title);
        ui.set_credential_heading(heading);
        ui.set_credential_action(action);
    }

    /// `retry()` and `retryCheck()`: a lock another thread left broken is checked again, a paused
    /// store is asked again at the next use.
    fn retry_credential_access(&mut self) {
        let store = self.workspace.borrow().credential_store.clone();
        if store.is_poisoned() {
            store.clear_poison();
        } else if let Ok(mut store) = store.lock() {
            store.retry_access();
        }
        self.refresh_settings();
    }

    /// Escape closes the rename dialog, then the link editor.
    pub(super) fn escape_ui5_overlay(&mut self) -> bool {
        let (renaming, linking) = {
            let state = self.ui5.borrow();
            (state.rename.is_some(), state.link.is_some())
        };
        if renaming {
            self.rename_close();
        } else if linking {
            self.link_close();
        }
        renaming || linking
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<UI5>();
    let shortcut = ui_commands::app_menu_shortcut("toggle-ui", super::shortcut_platform())
        .ok()
        .and_then(|token| {
            ui_commands::format_shortcut(token.as_deref(), super::shortcut_platform())
        })
        .unwrap_or_default();
    ui.set_show_ui_label(
        text_or("editor", "showUI", "Show UI ({shortcut})")
            .replace("{shortcut}", &shortcut)
            .into(),
    );
    ui.on_show_ui({
        let with = with.clone();
        move || {
            with(&|s| {
                s.dispatch("toggle-ui");
            });
        }
    });
    ui.on_rename_edited({
        let with = with.clone();
        move || with(&|s| s.rename_edited())
    });
    ui.on_rename_insert({
        let with = with.clone();
        move |token, cursor, anchor| {
            let caret = std::cell::Cell::new(0);
            with(&|s| caret.set(s.rename_insert(&token, cursor, anchor)));
            caret.get()
        }
    });
    ui.on_rename_submit({
        let with = with.clone();
        move || with(&|s| s.rename_submit())
    });
    ui.on_rename_cancel({
        let with = with.clone();
        move || with(&|s| s.rename_close())
    });
    ui.on_link_edited({
        let weak = window.as_weak();
        move || {
            if let Some(window) = weak.upgrade() {
                window.global::<UI5>().set_link_invalid(false);
            }
        }
    });
    ui.on_link_open_editor({
        let with = with.clone();
        move || {
            with(&|s| {
                s.open_link_editor();
            });
        }
    });
    ui.on_link_apply({
        let with = with.clone();
        move || with(&|s| s.link_apply())
    });
    ui.on_link_remove({
        let with = with.clone();
        move || with(&|s| s.link_set(None))
    });
    ui.on_link_follow({
        let with = with.clone();
        move || {
            with(&|s| {
                if let Some(ids) = s.edited_link_texts() {
                    s.link_follow(&ids);
                }
            });
        }
    });
    ui.on_credential_retry({
        let with = with.clone();
        move || with(&|s| s.retry_credential_access())
    });
    ui.on_thumbnails_read({
        let with = with.clone();
        move || with(&|s| s.refresh_home())
    });
    ui.on_menu_link({
        let with = with.clone();
        move |action| with(&|s| s.run_link_menu(&action))
    });
    ui.set_menu_open_label(text_or("editor", "openTextLink", "Open link").into());
    ui.set_menu_remove_label(text_or("editor", "removeTextLink", "Remove link").into());
    ui.on_link_close(move || with(&|s| s.link_close()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(pattern: &str, replacement: &str) -> Vec<String> {
        let layers = [
            ("RECTANGLE", JsString::from("Card 1")),
            ("TEXT", JsString::from("Title")),
        ];
        preview_names(&layers, pattern, replacement, 1.0).expect("preview")
    }

    #[test]
    fn preview_names_follow_the_pattern() {
        assert_eq!(preview("", "Item $n"), ["Item 1", "Item 2"]);
        assert_eq!(preview("", "Item $N"), ["Item 2", "Item 1"]);
        assert_eq!(preview("Card", "Tile"), ["Tile 1", "Title"]);
        assert_eq!(preview("zzz", "y"), ["Card 1", "Title"]);
        assert_eq!(preview("a", "$&!"), ["Ca!rd 1", "Title"]);
    }

    #[test]
    fn a_bad_pattern_is_told_apart() {
        assert!(!pattern_is_valid("("));
        assert!(!pattern_is_valid(")("));
        assert!(pattern_is_valid("^a|(b)$"));
    }

    #[test]
    fn a_cleared_start_number_counts_from_zero() {
        assert_eq!(start_number(""), 0.0);
        assert_eq!(start_number("12"), 12.0);
    }
}
