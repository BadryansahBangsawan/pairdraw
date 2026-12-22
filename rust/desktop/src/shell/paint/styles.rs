//! Shared styles in the design panel (`shared-style/`): the searchable picker of a text or grid
//! style, the definition row that edits one, and the wide gamut notice above the window.

use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};
use slint::ComponentHandle as _;

use super::number_text;
use crate::shell::Shell;
use crate::shell::dp;
use crate::{App, Paint, PaintStyleRow};

/// Where a dismissed wide gamut notice is remembered (`ColorSpaceBanner.vue`).
const GAMUT_DISMISSED: &str = "wide-gamut-banner-dismissed";
const GAMUT_HELP: &str = "https://caniuse.com/mdn-api_webglrenderingcontext_drawingbufferstorage";

#[derive(Default)]
pub(super) struct StylesState {
    /// The kind whose picker is open, and what is typed in its search field.
    open: Option<String>,
    query: String,
    /// The kind and id of the style whose definition shows.
    editing: Option<(String, String)>,
}

/// The layer that holds a style's definition.
fn definition(app: &App, kind: &str, style_id: &str) -> Option<SceneNode> {
    let graph = app.document.graph();
    let (.., node_id) = dp::shared_styles_sorted(graph, kind)
        .into_iter()
        .find(|(id, ..)| id == style_id)?;
    graph.node(&node_id).cloned()
}

fn number_of(node: &SceneNode, kind: &str) -> String {
    match kind {
        "text" => node.font_size.value().copied().map(number_text),
        "grid" => node
            .layout_grids
            .value()
            .and_then(|grids| grids.first())
            .and_then(|grid| grid.count.value().copied().flatten())
            .map(number_text),
        _ => None,
    }
    .unwrap_or_default()
}

impl Shell {
    /// Opens or closes the style picker of `kind` under its field.
    pub(super) fn open_styles(&mut self, kind: &str, x: f32, y: f32) {
        let Some(window) = self.window() else { return };
        {
            let mut state = self.paint.borrow_mut();
            state.styles.open = Some(kind.to_owned());
            state.styles.query.clear();
        }
        let ui = window.global::<Paint>();
        ui.set_styles_title(
            if kind == "text" {
                "Text style"
            } else {
                "Grid style"
            }
            .into(),
        );
        ui.set_styles_x(x);
        ui.set_styles_y(y);
        self.refresh_style_rows();
        ui.set_styles_open(true);
    }

    pub(super) fn close_styles(&mut self) {
        self.paint.borrow_mut().styles.open = None;
        if let Some(window) = self.window() {
            window.global::<Paint>().set_styles_open(false);
        }
        self.focus_canvas();
    }

    pub(super) fn styles_query(&mut self, text: &str) {
        self.paint.borrow_mut().styles.query = text.to_owned();
        self.refresh_style_rows();
    }

    fn refresh_style_rows(&self) {
        let (Some(window), Some((kind, query))) = (self.window(), {
            let state = self.paint.borrow();
            state
                .styles
                .open
                .clone()
                .map(|kind| (kind, state.styles.query.trim().to_lowercase()))
        }) else {
            return;
        };
        let (options, chosen) = self
            .with_app(|app| dp::style_options(app, &kind))
            .unwrap_or_default();
        let rows: Vec<PaintStyleRow> = options
            .into_iter()
            .filter(|(_, name)| name.to_lowercase().contains(&query))
            .map(|(id, name)| PaintStyleRow {
                chosen: id == chosen,
                id: id.into(),
                name: name.into(),
            })
            .collect();
        let ui = window.global::<Paint>();
        super::sync_rows(ui.get_styles(), rows, |m| ui.set_styles(m));
    }

    pub(super) fn style_choose(&mut self, id: &str) {
        let Some(kind) = self.paint.borrow().styles.open.clone() else {
            return;
        };
        self.close_styles();
        self.with_app(|app| dp::apply_or_detach_style(app, &kind, id));
        self.after_panel_edit();
    }

    /// The pencil beside a style field: opens the bound style's definition, or closes it.
    pub(in crate::shell) fn toggle_style_definition(&mut self, kind: &str) {
        let bound = self
            .with_app(|app| dp::style_options(app, kind).1)
            .unwrap_or_default();
        {
            let mut state = self.paint.borrow_mut();
            let open = state
                .styles
                .editing
                .as_ref()
                .is_some_and(|(open, _)| open == kind);
            state.styles.editing = (!open).then(|| (kind.to_owned(), bound));
        }
        self.refresh_styles();
    }

    /// Fills the definition row; it closes once the selection follows another style.
    pub(in crate::shell) fn refresh_styles(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Paint>();
        let editing = self.paint.borrow().styles.editing.clone();
        let shown = self
            .with_app(|app| {
                let graph = app.document.graph();
                let name = match app.editor.state.selected_ids.as_slice() {
                    [id] => graph
                        .node(id)
                        .and_then(|n| n.name.value().map(JsString::spelled)),
                    _ => None,
                };
                let node = editing.as_ref().and_then(|(kind, id)| {
                    (dp::style_options(app, kind).1 == *id)
                        .then(|| definition(app, kind, id))
                        .flatten()
                });
                (name.unwrap_or_default(), node)
            })
            .unwrap_or_default();
        let (default_name, node) = shown;
        ui.set_style_default_name(default_name.into());
        let (Some((kind, _)), Some(node)) = (editing, node) else {
            self.paint.borrow_mut().styles.editing = None;
            ui.set_editing_kind("".into());
            return;
        };
        let text =
            |field: &Field<JsString>| field.value().map(JsString::spelled).unwrap_or_default();
        ui.set_editing_name(text(&node.name).into());
        ui.set_editing_description(text(&node.symbol_description).into());
        ui.set_editing_number(number_of(&node, &kind).into());
        ui.set_editing_kind(kind.into());
    }

    /// `commitMeta()` and `commitNumber()`: an edited value of the definition.
    pub(super) fn style_definition_field(&mut self, field: &str, text: &str) {
        let Some((kind, id)) = self.paint.borrow().styles.editing.clone() else {
            return;
        };
        let changed = self.with_app(|app| {
            let node = definition(app, &kind, &id)?;
            let patch = match field {
                "style-number" => number_patch(&node, &kind, text)?,
                _ => {
                    let value = Slot::Value(JsString::from(text));
                    let name = node.name.value().cloned().unwrap_or_else(|| "".into());
                    let description = node
                        .symbol_description
                        .value()
                        .cloned()
                        .unwrap_or_else(|| "".into());
                    NodePatch(if field == "style-name" {
                        vec![
                            NodeField::Name(value),
                            NodeField::Symboldescription(Slot::Value(description)),
                        ]
                    } else {
                        vec![
                            NodeField::Name(Slot::Value(name)),
                            NodeField::Symboldescription(value),
                        ]
                    })
                }
            };
            let App {
                document, editor, ..
            } = app;
            let style = JsString::from(id.as_str());
            editor
                .update_shared_style(document.graph_mut(), &style, &kind, &patch)
                .ok()
        });
        if changed.flatten().is_some() {
            self.after_panel_edit();
        } else {
            self.refresh_styles();
        }
    }

    // -- the wide gamut notice -----------------------------------------------------------------------

    /// The canvas presents sRGB, so a Display P3 document always shows the notice until it is
    /// dismissed.
    pub(super) fn refresh_gamut_banner(&self) {
        let Some(window) = self.window() else { return };
        let wide = self.profile() == "display-p3";
        let shows = wide
            && self
                .workspace
                .borrow()
                .storage
                .get(GAMUT_DISMISSED)
                .as_deref()
                != Some("true");
        window.global::<Paint>().set_gamut_banner(shows);
    }

    pub(super) fn gamut_help(&self) {
        crate::shell::u9::open_external_url(GAMUT_HELP);
    }

    pub(super) fn gamut_dismiss(&mut self) {
        self.workspace
            .borrow_mut()
            .storage
            .set(GAMUT_DISMISSED, "true");
        self.refresh_gamut_banner();
    }
}

/// `commitNumber()`: the size of a text style, or the count of a grid style's first grid.
fn number_patch(node: &SceneNode, kind: &str, text: &str) -> Option<NodePatch> {
    let value = text.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
    let field = match kind {
        "text" => NodeField::Fontsize(Slot::Value(value)),
        "grid" => {
            let mut grids = node.layout_grids.value()?.clone();
            grids.first_mut()?.count = Field::Value(Some(value));
            NodeField::Layoutgrids(Slot::Value(grids))
        }
        _ => return None,
    };
    Some(NodePatch(vec![field]))
}
