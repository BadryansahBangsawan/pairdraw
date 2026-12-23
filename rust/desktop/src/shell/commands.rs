//! Lane CMD (F25): every kept menu command without a new visual surface, the native menu's
//! recent-files and snapping/check state, and the visible-canvas viewport actions.

use crate::shell::language::{fill as fill_slots, tr};
use std::cell::{RefCell, RefMut};
use std::path::Path as FsPath;
use std::rc::Rc;

use core_editor::e5::{ArrangeOptions, Direction, Layout};
use core_editor::paths::{Installed, MadeNode, OutlinedLayer, PathBackend};
use core_editor::structure_ops::ZOrder;
use core_font_host::FontHost;
use core_skia_paths::{
    ShapeSource, boolean_result_bounds, can_make_boolean_source_node, can_outline_stroke,
    flatten_layer_to_vector_props, flatten_nodes_to_vector_props, layers_to_outline,
    outline_stroke_layer,
};
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::shapes::{get_fill_geometry, get_vector_paths, make_node_shape_path};
use pairdraw_renderer::text::outlines::{text_glyph_paths, text_outline_path};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::icons::{accepts_content, read_icon};
use scene_graph::types::{JsString, NodeField, NodePatch, SceneNode, Slot, TextDecoration};
use serde_json::Value;
use skia_safe::Path;
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};
use ui_commands::MenuInputState;

use super::{Shell, ToastTone};
use crate::clipboard::ClipboardAction;
use crate::export::{ExportRequestOptions, ExportTarget, export_base_name, export_file_name};
use crate::{App, MainWindow, MenuModel, Panels, UI5};

/// State the commands keep outside a document (`toggle-ui`, multiplayer cursors, path backend).
#[derive(Default)]
pub struct CommandsState {
    /// Whether the floating canvas chrome (tool rail and zoom pill) is hidden by Toggle UI or
    /// by a `no-chrome` boot; the sidebar's own state does not affect it.
    pub chrome_hidden: bool,
    pub panels_before_hide: bool,
    pub show_remote_cursors: bool,
    pub path_backend: Option<Installed>,
}

/// The desktop's `PathBackend`: the renderer's shape source over `core-skia-paths` and the
/// bundled fonts, as `rust/parity/path-ops` installs for the engine's path operations.
pub struct PathHost {
    state: RefCell<SkiaState>,
}

impl PathHost {
    pub fn new() -> Result<Self, String> {
        let mut fonts = FontHost::new()?;
        for face in core_font_host::bundled_faces() {
            fonts.load_bundled(face.family, face.style)?;
        }
        let mut state = SkiaState::new();
        state.font_host = Some(Rc::new(fonts));
        Ok(PathHost {
            state: RefCell::new(state),
        })
    }

    fn state(&self) -> RefMut<'_, SkiaState> {
        self.state.borrow_mut()
    }
}

impl ShapeSource for PathHost {
    fn node_shape(&self, node: &SceneNode) -> Option<Path> {
        make_node_shape_path(&mut self.state(), node, 0.0).ok()
    }

    fn vector_paths(&self, node: &SceneNode) -> Option<Vec<Path>> {
        get_vector_paths(&mut self.state(), node)
            .ok()
            .flatten()
            .map(|paths| (*paths).clone())
    }

    fn fill_geometry(&self, node: &SceneNode) -> Option<Vec<Path>> {
        get_fill_geometry(&mut self.state(), node).map(|paths| (*paths).clone())
    }

    fn text_outline_supported(&self, node: &SceneNode) -> bool {
        let host = self.state().font_host.clone();
        host.is_some_and(|host| core_font_host::text_outline_supported(host.faces(), node))
    }

    fn text_outline(&self, node: &SceneNode) -> Option<Path> {
        let host = self.state().font_host.clone()?;
        text_outline_path(&host, node)
    }

    fn text_glyph_paths(&self, node: &SceneNode) -> Option<Vec<Path>> {
        let host = self.state().font_host.clone()?;
        text_glyph_paths(&host, node)
    }
}

fn made(piece: core_skia_paths::OutlinePiece) -> MadeNode {
    MadeNode {
        kind: piece.kind.to_owned(),
        props: piece.props,
        children: piece.children,
    }
}

impl PathBackend for PathHost {
    fn text_outline_supported(&self, node: &SceneNode) -> bool {
        <Self as ShapeSource>::text_outline_supported(self, node)
    }

    fn can_make_boolean_source_node(
        &self,
        graph: &Graph,
        node: &SceneNode,
    ) -> Result<bool, String> {
        can_make_boolean_source_node(self, graph, node)
    }

    fn flatten_layer(&self, graph: &Graph, node: &SceneNode) -> Option<NodePatch> {
        flatten_layer_to_vector_props(self, graph, node)
    }

    fn flatten_nodes(&self, graph: &Graph, nodes: &[SceneNode]) -> Option<NodePatch> {
        flatten_nodes_to_vector_props(self, graph, nodes)
    }

    fn can_outline_stroke(&self, node: &SceneNode) -> bool {
        can_outline_stroke(self, node)
    }

    fn outline_stroke(&self, graph: &Graph, node: &SceneNode) -> Option<OutlinedLayer> {
        outline_stroke_layer(self, graph, node).map(|outlined| OutlinedLayer {
            fill: outlined.fill.map(made),
            stroke: made(outlined.stroke),
        })
    }

    fn layers_to_outline(&self, graph: &Graph, selected: &[SceneNode]) -> Vec<SceneNode> {
        layers_to_outline(self, graph, selected)
    }

    fn boolean_result_bounds(&self, graph: &Graph, node: &SceneNode) -> Option<Bounds> {
        boolean_result_bounds(self, graph, node)
    }
}

/// Kept ids this lane wires on top of [`super::SUPPORTED_COMMANDS`].
pub const SUPPORTED_EXTRA: &[&str] = &[
    "arrange.align-left",
    "arrange.align-center",
    "arrange.align-right",
    "arrange.align-top",
    "arrange.align-middle",
    "arrange.align-bottom",
    "selection.distributeHorizontal",
    "selection.distributeVertical",
    "selection.tidyUp",
    "selection.packHorizontal",
    "selection.packVertical",
    "selection.arrangeSpread",
    "selection.arrangeCompact",
    "selection.arrangePack",
    "selection.arrangeFlowDown",
    "selection.arrangeFlowRight",
    "selection.arrangeTreeDown",
    "selection.arrangeTreeRight",
    "selection.arrangeRadial",
    "selection.arrangeNetwork",
    "selection.booleanUnion",
    "selection.booleanSubtract",
    "selection.booleanIntersect",
    "selection.booleanExclude",
    "selection.flatten",
    "selection.outlineText",
    "selection.outlineStroke",
    "selection.flipHorizontal",
    "selection.flipVertical",
    "selection.toggleMask",
    "selection.createSlot",
    "selection.cropImage",
    "selection.detachIcon",
    "selection.bringForward",
    "selection.bringToFront",
    "selection.sendBackward",
    "selection.sendToBack",
    "selection.duplicate",
    "selection.delete",
    "selection.rename",
    "selection.moveToPage",
    "replace-in-instance",
    "text.bold",
    "text.italic",
    "text.underline",
    "text-add-link",
    "find-layers",
    "insert-icon",
    "open-tour",
    "export-png",
    "export-svg",
    "export-fig",
    "export-pdf",
    "new-window",
    "view-split-right",
    "view-split-down",
    "open-recent",
    "save-to",
    "diagnostics",
    "toggle-ui",
    "view-layers-panel",
    "view-properties-panel",
    "view-zoom-tool",
    "view-rulers",
    "view-annotations",
    "view-layout-grids",
    "view-pixel-grid",
    "view-multiplayer-cursors",
    "snap-geometry",
    "snap-objects",
    "snap-pixel-grid",
    "autosave",
    "keyboard-shortcuts",
    "about",
];

/// Kept schema ids deliberately not wired in this lane, with the missing piece's reason.
pub const UNSUPPORTED_KEPT: &[(&str, &str)] = &[
    (
        "dev-tools",
        "needs a native developer tools surface (no in-app webview/devtools API)",
    ),
    (
        "check-updates",
        "needs an updater service (TS checkForAppUpdate / Tauri updater plugin is not ported; rust/desktop has no updater)",
    ),
];

/// Schema ids dropped by ADR (not required to run in the native app).
pub const DROPPED_IDS: &[(&str, &str)] = &[
    ("save-version", "cloud (ADR-003)"),
    ("version-history", "cloud (ADR-003)"),
    ("export-pptx", "ADR-006"),
    ("export-drawio", "ADR-006"),
    ("export-video", "ADR-007"),
    ("insert-script", "ADR-004/ADR-007"),
    ("goodies", "ADR-006"),
    ("language", "browser-only, ADR-003"),
    ("profiler", "browser-only, ADR-003"),
    ("present", "ADR-007"),
    ("view-shader-mode", "ADR-007"),
];

pub fn is_supported(id: &str) -> bool {
    super::SUPPORTED_COMMANDS.contains(&id) || SUPPORTED_EXTRA.contains(&id)
}

pub fn unsupported_kept_reason(id: &str) -> Option<&'static str> {
    UNSUPPORTED_KEPT
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .map(|(_, reason)| *reason)
}

pub fn is_dropped(id: &str) -> bool {
    DROPPED_IDS.iter().any(|(candidate, _)| *candidate == id)
}

fn kind(node: &scene_graph::types::SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn num(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

fn selected_ids(app: &App) -> Vec<JsString> {
    app.editor.state.selected_ids.clone()
}

pub(super) fn replaceable_instance_layers(app: &App) -> usize {
    app.editor
        .replaceable_instance_layers(app.document.graph(), &app.editor.state.selected_ids)
        .len()
}

/// `canEditStructure` (`selection-capabilities/use.ts`): the instance guard lets the selected
/// layers move, as a command that wraps, copies or replaces them needs.
fn can_edit_structure(app: &App) -> bool {
    let graph = app.document.graph();
    let nodes: Vec<&SceneNode> = app
        .editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();
    let parent_of = |node: &SceneNode| node.parent_id.value().cloned().flatten();
    let Some(parent) = nodes.first().and_then(|node| parent_of(node)) else {
        return true;
    };
    let ids: Vec<JsString> = nodes
        .iter()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    if nodes
        .iter()
        .all(|node| parent_of(node).as_ref() == Some(&parent))
    {
        graph
            .group_placement_refusal(&parent, &ids, "command")
            .is_none()
    } else {
        ids.iter()
            .all(|id| graph.node_movement_refusal(id, "command").is_none())
    }
}

/// `selectedNodesCanFlatten`: the path operations read every selected layer.
fn can_flatten(app: &App) -> bool {
    let Some(paths) = core_editor::paths::current() else {
        return false;
    };
    let graph = app.document.graph();
    let nodes = app.editor.selected_nodes(graph);
    !nodes.is_empty()
        && nodes.iter().all(|node| {
            paths
                .can_make_boolean_source_node(graph, node)
                .unwrap_or(false)
        })
}

/// `canAutoArrangeNodes(selectedIds)`: layers that can move and share a parent, but for those inside
/// another chosen layer (`arrangeProblem`, `core/layout/arrange/layers.ts`).
pub(super) fn can_auto_arrange(app: &App) -> bool {
    let graph = app.document.graph();
    let ids = &app.editor.state.selected_ids;
    if !app.editor.can_arrange_nodes(graph, ids) {
        return false;
    }
    let chosen: Vec<&JsString> = ids
        .iter()
        .filter(|id| {
            graph
                .node(id)
                .is_some_and(|node| !matches!(kind(node), "CONNECTOR" | "CANVAS"))
        })
        .collect();
    let parent_of = |id: &JsString| graph.node(id)?.parent_id.value().cloned().flatten();
    let mut parents = chosen
        .iter()
        .filter(|id| {
            std::iter::successors(parent_of(id), &parent_of).all(|up| !chosen.contains(&&up))
        })
        .map(|id| parent_of(id));
    let first = parents.next();
    parents.all(|parent| Some(parent) == first)
}

fn selection_is(app: &App, wanted: &str) -> bool {
    let graph = app.document.graph();
    matches!(app.editor.state.selected_ids.as_slice(), [id]
        if graph.node(id).is_some_and(|node| kind(node) == wanted))
}

/// `useSelectionCapabilities()` (`selection-capabilities/use.ts:55`) for the selection commands
/// the menus share; `None` for other ids.
pub(super) fn selection_enabled(app: &App, id: &str) -> Option<bool> {
    let graph = app.document.graph();
    let count = app.editor.state.selected_ids.len();
    Some(match id {
        "selection.delete"
        | "selection.toggleVisibility"
        | "selection.toggleLock"
        | "selection.flipHorizontal"
        | "selection.flipVertical"
        | "selection.bringForward"
        | "selection.bringToFront"
        | "selection.sendBackward"
        | "selection.sendToBack" => count > 0,
        "selection.duplicate"
        | "selection.frameSelection"
        | "selection.wrapInAutoLayout"
        | "selection.toggleMask"
        | "selection.createComponent" => count > 0 && can_edit_structure(app),
        "selection.group" => count >= 2 && can_edit_structure(app),
        "selection.ungroup" => selection_is(app, "GROUP") && can_edit_structure(app),
        "selection.booleanUnion"
        | "selection.booleanSubtract"
        | "selection.booleanIntersect"
        | "selection.booleanExclude" => {
            (selection_is(app, "BOOLEAN_OPERATION") || (count >= 2 && can_flatten(app)))
                && can_edit_structure(app)
        }
        "selection.flatten" => can_flatten(app) && can_edit_structure(app),
        "selection.outlineText" => {
            let nodes = app.editor.selected_nodes(graph);
            nodes.iter().all(|node| kind(node) == "TEXT")
                && can_flatten(app)
                && can_edit_structure(app)
        }
        "selection.outlineStroke" => {
            core_editor::paths::current().is_some_and(|paths| {
                !paths
                    .layers_to_outline(graph, &app.editor.selected_nodes(graph))
                    .is_empty()
            }) && can_edit_structure(app)
        }
        "selection.createSlot" => slot_can_create(app),
        "selection.cropImage" => match app.editor.state.selected_ids.as_slice() {
            [id] => app.editor.can_edit_image(graph, id, None),
            _ => false,
        },
        "selection.detachIcon" => app
            .editor
            .selected_nodes(graph)
            .iter()
            .any(|node| read_icon(node).is_some()),
        _ => return None,
    })
}

fn slot_can_create(app: &App) -> bool {
    let graph = app.document.graph();
    let nodes: Vec<&scene_graph::types::SceneNode> = app
        .editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();
    let Some(first) = nodes.first() else {
        return false;
    };
    if nodes.iter().any(|node| {
        node.parent_id.value() != first.parent_id.value()
            || scene_graph::scene::slots::slot_property_id(node).is_some()
    }) {
        return false;
    }
    (nodes.len() == 1 && graph.can_create_slot(first)) || graph.slot_owner(first).is_some()
}

fn text_selected_count(app: &App) -> usize {
    app.editor
        .selected_nodes(app.document.graph())
        .iter()
        .filter(|node| kind(node) == "TEXT")
        .count()
}

fn has_auto_layout_selected(app: &App) -> bool {
    let graph = app.document.graph();
    app.editor.state.selected_ids.iter().any(|id| {
        graph.node(id).is_none_or(|node| {
            node.layout_mode
                .value()
                .is_none_or(|mode| mode.as_str() != "NONE")
        })
    })
}

pub(super) fn other_pages(app: &App) -> Vec<JsString> {
    let graph = app.document.graph();
    let current = app.editor.state.current_page_id.clone();
    graph
        .get_pages(false)
        .into_iter()
        .filter(|id| *id != current)
        .collect()
}

/// `command_enabled` rules for the ids this module adds (`None` for other ids).
pub fn app_enabled(app: Option<&App>, id: &str) -> Option<bool> {
    let Some(app) = app else {
        return SUPPORTED_EXTRA.contains(&id).then_some(false);
    };
    let graph = app.document.graph();
    let ids = &app.editor.state.selected_ids;
    if let Some(enabled) = selection_enabled(app, id) {
        return Some(enabled);
    }
    let enabled = match id {
        "arrange.align-left"
        | "arrange.align-center"
        | "arrange.align-right"
        | "arrange.align-top"
        | "arrange.align-middle"
        | "arrange.align-bottom"
        | "selection.rename"
        | "selection.moveToPage" => !ids.is_empty(),
        "text.bold" | "text.italic" | "text.underline" => text_selected_count(app) > 0,
        "selection.distributeHorizontal" | "selection.distributeVertical" => {
            app.editor.can_distribute_nodes(graph, ids)
        }
        "selection.tidyUp" | "selection.packHorizontal" | "selection.packVertical" => {
            app.editor.can_arrange_nodes(graph, ids)
        }
        "selection.arrangeSpread"
        | "selection.arrangeCompact"
        | "selection.arrangePack"
        | "selection.arrangeFlowDown"
        | "selection.arrangeFlowRight"
        | "selection.arrangeTreeDown"
        | "selection.arrangeTreeRight"
        | "selection.arrangeRadial"
        | "selection.arrangeNetwork" => can_auto_arrange(app),
        _ => return None,
    };
    Some(enabled)
}

/// `can_run` rules for the shell-level and view ids this module adds.
pub fn shell_enabled(shell: &Shell, id: &str) -> Option<bool> {
    let has_app = shell.app().is_some();
    let enabled = match id {
        "new-window" => super::windows::available(),
        "view-split-right" | "view-split-down" => shell.app().is_some_and(|a| {
            a.borrow().visible_pane_count() < crate::panes::MAX_VISIBLE_CANVAS_PANES
        }),
        "new-tab" | "open-tour" | "about" | "keyboard-shortcuts" | "diagnostics" | "autosave"
        | "snap-geometry" | "snap-objects" | "snap-pixel-grid" => true,
        "save-to" => shell
            .workspace
            .borrow()
            .registry
            .active_tab()
            .is_some_and(|tab| tab.is_document()),
        "open-recent" => !shell.workspace.borrow().recent_documents().is_empty(),
        "view-comments"
        | "view-rulers"
        | "view-annotations"
        | "view-layout-grids"
        | "view-pixel-grid"
        | "view-multiplayer-cursors"
        | "view-layers-panel"
        | "view-properties-panel"
        | "toggle-ui"
        | "view-zoom-tool"
        | "find-layers"
        | "insert-icon"
        | "export-pdf" => has_app,
        "text-add-link" => shell
            .app()
            .is_some_and(|app| !super::ui5::link_targets(&app.borrow()).is_empty()),
        "export-png" | "export-svg" | "export-selection-png" | "export-fig" => {
            has_app
                && shell
                    .app()
                    .is_some_and(|a| !a.borrow().editor.state.selected_ids.is_empty())
        }
        "replace-in-instance" => {
            has_app
                && shell
                    .app()
                    .is_some_and(|a| replaceable_instance_layers(&a.borrow()) > 0)
        }
        "selection.rename" => {
            has_app
                && shell
                    .app()
                    .is_some_and(|a| !a.borrow().editor.state.selected_ids.is_empty())
        }
        "selection.moveToPage" => {
            has_app
                && shell.app().is_some_and(|a| {
                    let app = a.borrow();
                    !app.editor.state.selected_ids.is_empty() && !other_pages(&app).is_empty()
                })
        }
        _ => return None,
    };
    Some(enabled)
}

/// Fills the menu's check and enable state from the Rust editor and shell.
pub fn fill_menu_state(shell: &Shell, app: Option<&App>, state: &mut MenuInputState) {
    let (open, view) = shell
        .window()
        .map(|window| {
            let panels = window.global::<Panels>();
            (panels.get_open(), panels.get_view().to_string())
        })
        .unwrap_or((false, "file".to_owned()));
    let workspace = shell.workspace.borrow();
    let pref = |path: &[&str], default: bool| -> bool {
        workspace
            .preference(path)
            .and_then(Value::as_bool)
            .unwrap_or(default)
    };
    state.autosave_enabled = workspace.autosave_enabled();
    state.snapping_geometry = pref(&["editing", "snapping", "geometry"], true);
    state.snapping_objects = pref(&["editing", "snapping", "objects"], true);
    state.snapping_pixel_grid = pref(&["editing", "snapping", "pixelGrid"], true);
    state.comments_show_on_canvas = pref(&["comments", "showOnCanvas"], true);
    let pixel_grid_default = pref(&["view", "pixelGrid"], true);
    let layout_grids_default = pref(&["view", "layoutGrids"], true);
    drop(workspace);
    state.has_writable_source = true;
    state.selected_count = app.map_or(0, |a| a.editor.state.selected_ids.len());
    state.text_selected_count = app.map_or(0, text_selected_count);
    state.text_link_targets = app.map_or(0, |app| super::ui5::link_targets(app).len());
    state.selected_has_auto_layout = app.is_some_and(has_auto_layout_selected);
    state.replaceable_instance_layers = app.map_or(0, replaceable_instance_layers);
    state.can_auto_arrange_nodes = app.is_some_and(can_auto_arrange);
    state.show_rulers = app.is_some_and(|a| a.show_rulers);
    state.show_annotations = Some(app.is_some_and(|a| a.show_annotations));
    state.show_pixel_grid = Some(app.map_or(pixel_grid_default, |a| a.show_pixel_grid));
    state.show_layout_grids = Some(app.map_or(layout_grids_default, |a| a.show_layout_grids));
    state.show_remote_cursors = shell.commands.borrow().show_remote_cursors;
    state.layers_panel_open = open;
    state.design_panel_open = open && view == "design";
    state.visible_pane_count = app.map_or(1, App::visible_pane_count);
    state.max_visible_panes = crate::panes::MAX_VISIBLE_CANVAS_PANES;
}

/// Whether the floating chrome over the canvas (tool rail and zoom pill) is shown. TS reads
/// `data-canvas-inset` DOM elements (`src/app/editor/canvas/chrome-insets.ts`), which stay when
/// only the sidebar closes and disappear with `showUI: false` or a `no-chrome` boot.
pub fn chrome_shown(shell: &Shell) -> bool {
    !shell.commands.borrow().chrome_hidden
}

/// Sets whether the flow runner / window boots with floating canvas chrome.
pub fn set_chrome_shown(shell: &Shell, shown: bool) {
    shell.commands.borrow_mut().chrome_hidden = !shown;
}

/// The visible canvas insets shared by zoom/fit and `u6::viewport_canvas_center`:
/// `DesktopToolbar` left-3 + 42px dock = 54; `ZoomDropdown` right-3 + 59px pill = 71;
/// bottom-3 + 30px trigger = 42 (`chrome-insets.ts`, measured on the TS canvas). The chrome floats
/// over the whole canvas area; a split view keeps clear only of what reaches into its canvas.
pub fn visible_insets(shell: &Shell, app: &App) -> (f64, f64, f64) {
    if !chrome_shown(shell) {
        return (0.0, 0.0, 0.0);
    }
    let (left, right, bottom) = (54.0, 71.0, 42.0);
    if app.visible_pane_count() == 1 {
        return (left, right, bottom);
    }
    let canvas = app.active_canvas();
    let (width, height) = app.canvas_area();
    let reach = |chrome: f64, gap: f64| (chrome - gap).ceil().max(0.0);
    (
        reach(left, canvas.x),
        reach(right, width - canvas.x - canvas.width),
        reach(bottom, height - canvas.y - canvas.height),
    )
}

fn visible_area(shell: &Shell, app: &App) -> (f64, f64, f64, f64) {
    let (left, right, bottom) = visible_insets(shell, app);
    let width = (app.viewport.width - left - right).max(1.0);
    let height = (app.viewport.height - bottom).max(1.0);
    (left, 0.0, width, height)
}

fn visible_center(shell: &Shell, app: &App) -> (f64, f64) {
    let (left, top, width, height) = visible_area(shell, app);
    (left + width / 2.0, top + height / 2.0)
}

fn apply_zoom(app: &mut App, delta: f64, center_x: f64, center_y: f64) {
    app.viewport.apply_zoom(delta, center_x, center_y);
    app.sync_view();
    app.dirty = true;
}

pub(super) fn zoom_to_bounds(
    shell: &Shell,
    app: &mut App,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) {
    let padding = 80.0;
    let w = max_x - min_x + padding * 2.0;
    let h = max_y - min_y + padding * 2.0;
    let (left, top, area_w, area_h) = visible_area(shell, app);
    let zoom = 0.02_f64.max((area_w / w).min(area_h / h).min(1.0));
    app.viewport.zoom = zoom;
    app.viewport.pan_x = left + (area_w - w * zoom) / 2.0 - min_x * zoom + padding * zoom;
    app.viewport.pan_y = top + (area_h - h * zoom) / 2.0 - min_y * zoom + padding * zoom;
    app.sync_view();
    app.dirty = true;
}

fn zoom_to_selection(shell: &Shell, app: &mut App) {
    let (min, max) = {
        let graph = app.document.graph();
        let nodes: Vec<&scene_graph::types::SceneNode> = app
            .editor
            .state
            .selected_ids
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        if nodes.is_empty() {
            return;
        }
        let bounds = graph.compute_absolute_bounds(&nodes);
        (
            (bounds.x, bounds.y),
            (bounds.x + bounds.width, bounds.y + bounds.height),
        )
    };
    zoom_to_bounds(shell, app, min.0, min.1, max.0, max.1);
}

fn zoom_to_level(shell: &Shell, app: &mut App, level: f64) {
    let (left, top, width, height) = visible_area(shell, app);
    let center_x = (-app.viewport.pan_x + left + width / 2.0) / app.viewport.zoom;
    let center_y = (-app.viewport.pan_y + top + height / 2.0) / app.viewport.zoom;
    let zoom = level.clamp(0.02, 256.0);
    app.viewport.zoom = zoom;
    app.viewport.pan_x = left + width / 2.0 - center_x * zoom;
    app.viewport.pan_y = top + height / 2.0 - center_y * zoom;
    app.sync_view();
    app.dirty = true;
}

fn zoom_to_fit(shell: &Shell, app: &mut App) {
    let (bounds, empty) = {
        let graph = app.document.graph();
        let page_id = app.page_id.clone();
        let rects: Vec<Bounds> = graph
            .get_children(&page_id)
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|node| Bounds {
                x: num(&node.x),
                y: num(&node.y),
                width: num(&node.width),
                height: num(&node.height),
            })
            .collect();
        if rects.is_empty() {
            (
                Bounds {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                },
                true,
            )
        } else {
            (compute_bounds(&rects), false)
        }
    };
    if empty {
        return;
    }
    zoom_to_bounds(
        shell,
        app,
        bounds.x,
        bounds.y,
        bounds.x + bounds.width,
        bounds.y + bounds.height,
    );
}

fn zoom_to_adjacent_frame(shell: &Shell, app: &mut App, next: bool) -> bool {
    let App {
        document, editor, ..
    } = app;
    if editor
        .zoom_to_adjacent_frame(document.graph_mut(), next)
        .is_err()
    {
        return false;
    }
    app.follow_page();
    zoom_to_selection(shell, app);
    true
}

fn run_view(app: &mut App, shell: &Shell, id: &str) -> bool {
    match id {
        "zoom-in" => {
            let (cx, cy) = visible_center(shell, app);
            apply_zoom(app, -100.0, cx, cy);
        }
        "zoom-out" => {
            let (cx, cy) = visible_center(shell, app);
            apply_zoom(app, 100.0, cx, cy);
        }
        "view.zoom100" => zoom_to_level(shell, app, 1.0),
        "view.zoomFit" => zoom_to_fit(shell, app),
        "view.zoomSelection" => zoom_to_selection(shell, app),
        "view.zoomNextFrame" => return zoom_to_adjacent_frame(shell, app, true),
        "view.zoomPreviousFrame" => return zoom_to_adjacent_frame(shell, app, false),
        _ => return false,
    }
    true
}

fn update_text_nodes(app: &mut App, bold: bool, italic: bool, underline: bool) -> bool {
    let _measurer = app.render.font_host().map(|host| host.install());
    let App {
        document, editor, ..
    } = app;
    let graph = document.graph();
    let nodes = editor.selected_nodes(graph);
    let Some(first) = nodes.iter().find(|node| kind(node) == "TEXT").cloned() else {
        return false;
    };
    let weight = if first.font_weight.value().copied().unwrap_or(400.0) >= 700.0 {
        400.0
    } else {
        700.0
    };
    let italic_next = !first.italic.value().copied().unwrap_or(false);
    let decoration_next = if first.text_decoration.value() == Some(&TextDecoration::Underline) {
        TextDecoration::None
    } else {
        TextDecoration::Underline
    };
    let label = JsString::from("Format text");
    let ids: Vec<JsString> = nodes
        .iter()
        .filter(|node| kind(node) == "TEXT")
        .filter_map(|node| node.id.value().cloned())
        .collect();
    let g = document.graph_mut();
    for id in ids {
        let Some(node) = g.node(&id).cloned() else {
            continue;
        };
        let patch = if bold {
            let current = node.font_weight.value().copied().unwrap_or(400.0);
            if current == weight {
                continue;
            }
            NodePatch(vec![NodeField::Fontweight(Slot::Value(weight))])
        } else if italic {
            let current = node.italic.value().copied().unwrap_or(false);
            if current == italic_next {
                continue;
            }
            NodePatch(vec![NodeField::Italic(Slot::Value(italic_next))])
        } else if underline {
            if node.text_decoration.value() == Some(&decoration_next) {
                continue;
            }
            NodePatch(vec![NodeField::Textdecoration(Slot::Value(
                decoration_next,
            ))])
        } else {
            return false;
        };
        if editor
            .update_node_with_undo(g, &id, &patch, label.clone())
            .is_err()
        {
            return false;
        }
    }
    true
}

fn arrange_options(id: &str) -> Option<ArrangeOptions> {
    let (layout, direction) = match id {
        "selection.arrangeSpread" => (Layout::Spread, None),
        "selection.arrangeCompact" => (Layout::Compact, None),
        "selection.arrangePack" => (Layout::Pack, None),
        "selection.arrangeFlowDown" => (Layout::Flow, Some(Direction::Tb)),
        "selection.arrangeFlowRight" => (Layout::Flow, Some(Direction::Lr)),
        "selection.arrangeTreeDown" => (Layout::Tree, Some(Direction::Tb)),
        "selection.arrangeTreeRight" => (Layout::Tree, Some(Direction::Lr)),
        "selection.arrangeRadial" => (Layout::Radial, None),
        "selection.arrangeNetwork" => (Layout::Network, None),
        _ => return None,
    };
    Some(ArrangeOptions {
        layout,
        direction,
        spacing: None,
        columns: None,
        invalid_direction: false,
    })
}

fn run_editor(app: &mut App, id: &str) -> Result<bool, String> {
    let _measurer = app.render.font_host().map(|host| host.install());
    match id {
        "text.bold" => return Ok(update_text_nodes(app, true, false, false)),
        "text.italic" => return Ok(update_text_nodes(app, false, true, false)),
        "text.underline" => return Ok(update_text_nodes(app, false, false, true)),
        _ => {}
    }
    if let Some(options) = arrange_options(id) {
        let App {
            document, editor, ..
        } = app;
        let ids = editor.state.selected_ids.clone();
        return editor
            .arrange_layers(document.graph_mut(), &ids, &options)
            .map(|_| true);
    }
    let ids = selected_ids(app);
    let selected = app.editor.selected_nodes(app.document.graph());
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let result: Result<(), String> = match id {
        "arrange.align-left" => editor.align_nodes(g, &ids, true, "min"),
        "arrange.align-center" => editor.align_nodes(g, &ids, true, "center"),
        "arrange.align-right" => editor.align_nodes(g, &ids, true, "max"),
        "arrange.align-top" => editor.align_nodes(g, &ids, false, "min"),
        "arrange.align-middle" => editor.align_nodes(g, &ids, false, "center"),
        "arrange.align-bottom" => editor.align_nodes(g, &ids, false, "max"),
        "selection.distributeHorizontal" => editor.distribute_nodes(g, &ids, true),
        "selection.distributeVertical" => editor.distribute_nodes(g, &ids, false),
        "selection.tidyUp" => editor.tidy_nodes(g, &ids),
        "selection.packHorizontal" => editor.pack_nodes(g, &ids, true),
        "selection.packVertical" => editor.pack_nodes(g, &ids, false),
        "selection.flipHorizontal" => editor.flip_nodes(g, &ids, true),
        "selection.flipVertical" => editor.flip_nodes(g, &ids, false),
        "selection.booleanUnion" => editor
            .boolean_operation_selected(g, selected, "UNION")
            .map(|_| ()),
        "selection.booleanSubtract" => editor
            .boolean_operation_selected(g, selected, "SUBTRACT")
            .map(|_| ()),
        "selection.booleanIntersect" => editor
            .boolean_operation_selected(g, selected, "INTERSECT")
            .map(|_| ()),
        "selection.booleanExclude" => editor
            .boolean_operation_selected(g, selected, "EXCLUDE")
            .map(|_| ()),
        "selection.flatten" => editor.flatten_selected(g, selected).map(|_| ()),
        "selection.outlineText" => editor.outline_text_selected(g, selected).map(|_| ()),
        "selection.outlineStroke" => editor.outline_stroke_selected(g, selected).map(|_| ()),
        "selection.toggleMask" => editor.mask_selected(g).map(|_| ()),
        "selection.bringForward" => editor.move_in_z_order(g, ZOrder::BringForward),
        "selection.bringToFront" => editor.move_in_z_order(g, ZOrder::BringToFront),
        "selection.sendBackward" => editor.move_in_z_order(g, ZOrder::SendBackward),
        "selection.sendToBack" => editor.move_in_z_order(g, ZOrder::SendToBack),
        "selection.duplicate" => editor.duplicate_selected(g),
        "selection.delete" => editor.delete_nodes(g, &ids, None),
        "selection.createSlot" => editor.create_slot(g).map(|_| ()),
        "selection.cropImage" => editor.start_image_edit(g, None, None).map(|_| ()),
        "selection.detachIcon" => {
            let icons: Vec<JsString> = selected
                .iter()
                .filter(|node| read_icon(node).is_some())
                .filter_map(|node| node.id.value().cloned())
                .collect();
            editor.run_batch(g, &JsString::from("Detach icon"), |editor, g| {
                for id in &icons {
                    editor.detach_icon(g, id)?;
                }
                Ok(())
            })
        }
        "selection.moveToPage" => {
            let pages = g.get_pages(false);
            let current = editor.state.current_page_id.clone();
            let Some(target) = pages.into_iter().find(|p| *p != current) else {
                return Ok(false);
            };
            editor.move_to_page(g, &target)
        }
        _ => return Ok(false),
    };
    result.map(|()| true)
}

fn is_app_dispatch_id(id: &str) -> bool {
    matches!(
        id,
        "zoom-in"
            | "zoom-out"
            | "view.zoom100"
            | "view.zoomFit"
            | "view.zoomSelection"
            | "view.zoomNextFrame"
            | "view.zoomPreviousFrame"
            | "arrange.align-left"
            | "arrange.align-center"
            | "arrange.align-right"
            | "arrange.align-top"
            | "arrange.align-middle"
            | "arrange.align-bottom"
            | "selection.distributeHorizontal"
            | "selection.distributeVertical"
            | "selection.tidyUp"
            | "selection.packHorizontal"
            | "selection.packVertical"
            | "selection.arrangeSpread"
            | "selection.arrangeCompact"
            | "selection.arrangePack"
            | "selection.arrangeFlowDown"
            | "selection.arrangeFlowRight"
            | "selection.arrangeTreeDown"
            | "selection.arrangeTreeRight"
            | "selection.arrangeRadial"
            | "selection.arrangeNetwork"
            | "selection.booleanUnion"
            | "selection.booleanSubtract"
            | "selection.booleanIntersect"
            | "selection.booleanExclude"
            | "selection.flatten"
            | "selection.outlineText"
            | "selection.outlineStroke"
            | "selection.flipHorizontal"
            | "selection.flipVertical"
            | "selection.toggleMask"
            | "selection.createSlot"
            | "selection.cropImage"
            | "selection.detachIcon"
            | "selection.bringForward"
            | "selection.bringToFront"
            | "selection.sendBackward"
            | "selection.sendToBack"
            | "selection.duplicate"
            | "selection.delete"
            | "selection.moveToPage"
            | "text.bold"
            | "text.italic"
            | "text.underline"
    )
}

/// Dispatch for ids this module adds or overrides, before the shell's own match.
pub fn dispatch(shell: &mut Shell, id: &str) -> Option<bool> {
    match id {
        "new-tab" => {
            shell.leave_document();
            let opened = shell.workspace.borrow_mut().open_new_file_tab();
            match opened {
                Ok(_) => {
                    shell.after_tab_change();
                    Some(true)
                }
                Err(error) => {
                    shell.toast(&error, ToastTone::Error);
                    Some(false)
                }
            }
        }
        "view-split-right" => {
            Some(shell.split_pane(None, crate::panes::SplitDirection::Horizontal))
        }
        "view-split-down" => Some(shell.split_pane(None, crate::panes::SplitDirection::Vertical)),
        "new-window" => {
            if !super::windows::available() {
                return Some(false);
            }
            if let Err(error) = super::windows::open_window() {
                shell.toast(&error, ToastTone::Error);
                return Some(false);
            }
            Some(true)
        }
        "open-recent" => {
            let path = shell
                .workspace
                .borrow()
                .recent_documents()
                .first()
                .and_then(|doc| doc.path().map(str::to_owned));
            match path {
                Some(path) => {
                    shell.open_path(&path);
                    Some(true)
                }
                None => Some(false),
            }
        }
        "save-to" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            shell.open_settings();
            shell.settings_section_chosen("storage");
            Some(true)
        }
        "diagnostics" => {
            shell.open_settings();
            shell.settings_section_chosen("diagnostics");
            Some(true)
        }
        "keyboard-shortcuts" => {
            shell.sh_shortcuts_toggle();
            Some(true)
        }
        "about" => {
            shell.open_about();
            Some(true)
        }
        "autosave" => {
            let next = !shell.workspace.borrow().autosave_enabled();
            shell
                .workspace
                .borrow_mut()
                .set_preference(&["files", "autosave"], Value::Bool(next));
            shell.workspace.borrow_mut().sync_autosave_preference();
            shell.refresh_menu();
            if shell.settings_open {
                shell.refresh_settings();
            }
            Some(true)
        }
        "snap-geometry" | "snap-objects" | "snap-pixel-grid" => {
            let key = match id {
                "snap-geometry" => "geometry",
                "snap-objects" => "objects",
                _ => "pixelGrid",
            };
            let current = shell
                .workspace
                .borrow()
                .preference(&["editing", "snapping", key])
                .and_then(Value::as_bool)
                .unwrap_or(true);
            shell
                .workspace
                .borrow_mut()
                .set_preference(&["editing", "snapping", key], Value::Bool(!current));
            shell.refresh_menu();
            shell.refresh_sh_zoom();
            if shell.settings_open {
                shell.refresh_settings();
            }
            Some(true)
        }
        "view-layers-panel" => Some(toggle_layers_panel(shell)),
        "view-properties-panel" => Some(toggle_properties_panel(shell)),
        "toggle-ui" => Some(toggle_ui(shell)),
        "view-zoom-tool" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            shell.choose_tool("ZOOM");
            (shell.redraw)();
            Some(true)
        }
        "view-comments" => Some(toggle_comments(shell)),
        "view-rulers"
        | "view-annotations"
        | "view-layout-grids"
        | "view-pixel-grid"
        | "view-multiplayer-cursors" => Some(toggle_view(shell, id)),
        "export-fig" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            Some(export_fig_selection(shell))
        }
        "export-png" | "export-svg" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            let format = if id == "export-svg" { "svg" } else { "png" };
            Some(direct_export_selection(shell, format))
        }
        "export-selection-png" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            Some(direct_export_selection(shell, "png"))
        }
        "export-pdf" => {
            if !shell_enabled(shell, id).unwrap_or(false) {
                return Some(false);
            }
            Some(export_frames_pdf(shell))
        }
        "find-layers" => Some(shell.open_find_layers()),
        "insert-icon" => Some(shell.open_icon_picker()),
        "open-tour" => Some(shell.open_tour()),
        "text-add-link" => Some(shell.open_link_editor()),
        "selection.rename" => Some(rename_selection(shell)),
        "replace-in-instance" => Some(replace_in_instance(shell)),
        _ if is_app_dispatch_id(id) => {
            let app_rc = shell.app()?;
            let enabled = {
                let app = app_rc.borrow();
                super::command_enabled(Some(&app), id)
            };
            if !enabled {
                return Some(false);
            }
            let is_view = matches!(
                id,
                "zoom-in"
                    | "zoom-out"
                    | "view.zoom100"
                    | "view.zoomFit"
                    | "view.zoomSelection"
                    | "view.zoomNextFrame"
                    | "view.zoomPreviousFrame"
            );
            let ran = {
                let mut app = app_rc.borrow_mut();
                let ran = if is_view {
                    Ok(run_view(&mut app, shell, id))
                } else {
                    run_editor(&mut app, id)
                };
                if ran == Ok(true) {
                    app.follow_page();
                    app.follow_edit();
                    app.sync_view();
                    app.dirty = true;
                }
                ran
            };
            // `useCommandRefusalToast`: the instance guard can still refuse at run time.
            if let Err(error) = &ran
                && error.starts_with("InstanceGuardError")
                && let Some(message) = super::text("commands", "lockedInsideInstance")
            {
                shell.toast(&message, ToastTone::Default);
            }
            let ran = ran.unwrap_or(false);
            if ran {
                (shell.redraw)();
            }
            Some(ran)
        }
        _ => None,
    }
}

pub(super) fn sync_canvas_size(shell: &mut Shell) {
    if let Some(window) = shell.window() {
        let (width, height) = (
            f64::from(window.get_canvas_width()),
            f64::from(window.get_canvas_height()),
        );
        if width > 0.0 && height > 0.0 {
            shell.workspace.borrow_mut().set_canvas_size(width, height);
        }
        if let Some(app) = shell.app() {
            app.borrow_mut().dirty = true;
        }
        shell.refresh_panes();
        (shell.redraw)();
    }
}

/// `onViewportMove`: when the canvas element moves by `delta_x` on screen (the sidebar opens or
/// closes), pan the view the other way so the drawing stays where it was.
pub(super) fn shift_active_canvas_origin(shell: &Shell, delta_x: f64) {
    if delta_x == 0.0 {
        return;
    }
    if let Some(app) = shell.app() {
        let mut app = app.borrow_mut();
        app.shift_panes(-delta_x, 0.0);
    }
}

/// The sidebar follows `workspace.layersOpen` when another window changed it, as
/// `layersPanelOpen` reads the stored preference.
pub(super) fn follow_layers_open(shell: &mut Shell, open: Option<bool>) {
    let (Some(window), Some(open)) = (shell.window(), open) else {
        return;
    };
    let panels = window.global::<Panels>();
    if panels.get_open() == open || shell.commands.borrow().chrome_hidden {
        return;
    }
    let width = shell.sidebar_width();
    panels.set_open(open);
    shift_active_canvas_origin(shell, if open { width } else { -width });
    sync_canvas_size(shell);
}

fn toggle_layers_panel(shell: &mut Shell) -> bool {
    let Some(window) = shell.window() else {
        return false;
    };
    let current = window.global::<Panels>().get_open();
    let next = !current;
    let width = shell.sidebar_width();
    let delta_x = if next { width } else { -width };
    window.global::<Panels>().set_open(next);
    shell
        .workspace
        .borrow_mut()
        .set_preference(&["workspace", "layersOpen"], Value::Bool(next));
    shift_active_canvas_origin(shell, delta_x);
    sync_canvas_size(shell);
    shell.refresh_menu();
    shell.refresh_panels(false);
    true
}

fn toggle_properties_panel(shell: &mut Shell) -> bool {
    let Some(window) = shell.window() else {
        return false;
    };
    let panels = window.global::<Panels>();
    let open = panels.get_open();
    let design = panels.get_view() == "design";
    if open && design {
        panels.set_open(false);
        shell
            .workspace
            .borrow_mut()
            .set_preference(&["workspace", "layersOpen"], Value::Bool(false));
        shift_active_canvas_origin(shell, -shell.sidebar_width());
        sync_canvas_size(shell);
    } else {
        panels.set_open(true);
        shell
            .workspace
            .borrow_mut()
            .set_preference(&["workspace", "layersOpen"], Value::Bool(true));
        if !open {
            shift_active_canvas_origin(shell, shell.sidebar_width());
        }
        shell.choose_panel_view("design");
        sync_canvas_size(shell);
    }
    shell.refresh_menu();
    true
}

fn toggle_ui(shell: &mut Shell) -> bool {
    let Some(window) = shell.window() else {
        return false;
    };
    let panels = window.global::<Panels>();
    let current = panels.get_open();
    let mut state = shell.commands.borrow_mut();
    if state.chrome_hidden {
        state.chrome_hidden = false;
        window.global::<UI5>().set_ui_hidden(false);
        let restore = state.panels_before_hide;
        drop(state);
        panels.set_open(restore);
        // `EditorCanvas.vue` `onViewportMove`: the canvas moves right when the sidebar returns.
        if restore {
            shift_active_canvas_origin(shell, shell.sidebar_width());
        }
    } else {
        state.chrome_hidden = true;
        window.global::<UI5>().set_ui_hidden(true);
        state.panels_before_hide = current;
        drop(state);
        panels.set_open(false);
        // Closing the sidebar moves the canvas left; pan the other way so the drawing stays put.
        if current {
            shift_active_canvas_origin(shell, -shell.sidebar_width());
        }
    }
    sync_canvas_size(shell);
    shell.refresh_menu();
    shell.refresh_panels(false);
    true
}

fn toggle_comments(shell: &mut Shell) -> bool {
    let current = shell
        .workspace
        .borrow()
        .preference(&["comments", "showOnCanvas"])
        .and_then(Value::as_bool)
        .unwrap_or(true);
    shell
        .workspace
        .borrow_mut()
        .set_preference(&["comments", "showOnCanvas"], Value::Bool(!current));
    shell.refresh_comments();
    shell.refresh_menu();
    if shell.settings_open {
        shell.refresh_settings();
    }
    true
}

fn toggle_view(shell: &mut Shell, id: &str) -> bool {
    if id == "view-multiplayer-cursors" {
        let mut state = shell.commands.borrow_mut();
        state.show_remote_cursors = !state.show_remote_cursors;
        drop(state);
        shell.refresh_menu();
        return true;
    }
    if !shell_enabled(shell, id).unwrap_or(false) {
        return false;
    }
    match id {
        "view-rulers" => {
            if let Some(app) = shell.app() {
                let mut app = app.borrow_mut();
                app.show_rulers = !app.show_rulers;
                app.dirty = true;
            }
        }
        "view-annotations" => {
            if let Some(app) = shell.app() {
                let mut app = app.borrow_mut();
                app.show_annotations = !app.show_annotations;
                app.dirty = true;
            }
        }
        "view-pixel-grid" | "view-layout-grids" => {
            let (key, current) = if id == "view-pixel-grid" {
                (
                    "pixelGrid",
                    shell.app().is_some_and(|a| a.borrow().show_pixel_grid),
                )
            } else {
                (
                    "layoutGrids",
                    shell.app().is_some_and(|a| a.borrow().show_layout_grids),
                )
            };
            let next = !current;
            shell
                .workspace
                .borrow_mut()
                .set_preference(&["view", key], Value::Bool(next));
            for (_, _, app) in shell.workspace.borrow().document_tabs() {
                let mut app = app.borrow_mut();
                if id == "view-pixel-grid" {
                    app.show_pixel_grid = next;
                } else {
                    app.show_layout_grids = next;
                }
                app.dirty = true;
            }
        }
        _ => return false,
    }
    (shell.redraw)();
    shell.refresh_sh_zoom();
    shell.refresh_menu();
    if shell.settings_open {
        shell.refresh_settings();
    }
    true
}

fn rename_selection(shell: &mut Shell) -> bool {
    if !shell_enabled(shell, "selection.rename").unwrap_or(false) {
        return false;
    }
    let Some(app) = shell.app() else {
        return false;
    };
    let ids = app.borrow().editor.state.selected_ids.clone();
    let [single] = ids.as_slice() else {
        return shell.open_rename_dialog();
    };
    if let Some(window) = shell.window() {
        let panels = window.global::<Panels>();
        panels.set_open(true);
        panels.set_view("file".into());
    }
    shell
        .workspace
        .borrow_mut()
        .set_preference(&["workspace", "layersOpen"], Value::Bool(true));
    shell.choose_panel_view("file");
    shell.layer_rename_start(&single.spelled());
    sync_canvas_size(shell);
    true
}

fn replace_in_instance(shell: &mut Shell) -> bool {
    if !shell_enabled(shell, "replace-in-instance").unwrap_or(false) {
        return false;
    }
    shell.run_clipboard_action(ClipboardAction::ReplaceInInstance)
}

/// `exportSelection` as `.fig`: the extracted scope written with its page thumbnail and the
/// selection's name (`core/io/formats/fig/export`).
pub fn fig_export_bytes(
    graph: &mut Graph,
    page_id: &JsString,
    selection: &[JsString],
    document_name: &str,
) -> Result<Vec<u8>, String> {
    let target = if selection.is_empty() {
        core_editor::e9::subgraph::Target::Page(page_id.clone())
    } else {
        core_editor::e9::subgraph::Target::Selection(selection.to_vec())
    };
    let extracted = core_editor::e9::subgraph::extract_export_graph(graph, &target)?;
    let mut extracted_graph = extracted.graph;
    let page = extracted
        .page_id
        .ok_or_else(|| "Could not locate the exported page.".to_owned())?;
    let thumbnail = core_export::fig_thumbnail(&mut extracted_graph, &page)
        .0
        .map(|thumb| core_editor::e9::HeadlessThumbnail {
            png: thumb.png,
            size: thumb.size,
            region: thumb.region,
        });
    let (shape_text, digests) =
        core_export::fig_write_runtime(Some(core_font_host::process_host()?));
    let digests = digests(&extracted_graph);
    let (bytes, _warnings) = core_editor::e9::write_document_bytes_with_preview(
        &mut extracted_graph,
        "fig",
        Some(document_name),
        thumbnail,
        Some(&*shape_text),
        None,
        Some(digests),
    )?;
    Ok(bytes)
}

/// The name a `.fig` selection export carries (`getExportBaseName`: the layer's name).
pub fn fig_export_name(graph: &Graph, page_id: &JsString, selection: &[JsString]) -> String {
    if let Some(name) = selection
        .first()
        .and_then(|id| graph.node(id))
        .and_then(|node| node.name.value())
    {
        let spelled = name.spelled();
        if !spelled.trim().is_empty() {
            return spelled;
        }
    }
    graph
        .node(page_id)
        .and_then(|page| page.name.value())
        .map(|name| name.spelled())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Untitled".to_owned())
}

fn export_fig_selection(shell: &mut Shell) -> bool {
    let Some(app_rc) = shell.app() else {
        return false;
    };
    let (selection, page_id, name) = {
        let app = app_rc.borrow();
        let graph = app.document.graph();
        let selection = app.editor.state.selected_ids.clone();
        let page_id = app.editor.state.current_page_id.clone();
        let name = fig_export_name(graph, &page_id, &selection);
        (selection, page_id, name)
    };
    let Some(path) = shell.file_picker.pick_save(&format!("{name}.fig")) else {
        return false;
    };
    let bytes = {
        let mut app = app_rc.borrow_mut();
        fig_export_bytes(app.document.graph_mut(), &page_id, &selection, &name)
    };
    match bytes.and_then(|bytes| std::fs::write(&path, bytes).map_err(|error| error.to_string())) {
        Ok(()) => {
            shell.toast(&format!("Exported {name}.fig"), ToastTone::Default);
            true
        }
        Err(error) => {
            shell.toast(&format!("Export failed: {error}"), ToastTone::Error);
            false
        }
    }
}

/// `run_menu_path` fallback for the dynamic `Move to Page` submenu (`Object › Move to Page › <page>`).
pub fn menu_path_special(shell: &mut Shell, path: &[String]) -> Option<Result<(), String>> {
    let same = |a: &str, b: &str| {
        a.trim_end_matches('…')
            .eq_ignore_ascii_case(b.trim_end_matches('…'))
    };
    if path.len() == 3 && same(&path[0], "Object") && same(&path[1], "Move to Page") {
        let page_name = &path[2];
        let Some(app) = shell.app() else {
            return Some(Err("Move to Page: no document is open".to_owned()));
        };
        let target = {
            let app = app.borrow();
            let graph = app.document.graph();
            graph.get_pages(false).into_iter().find(|id| {
                graph
                    .node(id)
                    .and_then(|page| page.name.value())
                    .is_some_and(|name| name.spelled() == *page_name)
            })
        };
        let Some(target) = target else {
            return Some(Err(format!("Move to Page: no page {page_name:?}")));
        };
        return Some(move_selection_to_page(shell, &target));
    }
    None
}

/// `moveSelectionToPage(pageId)`: the selected layers go to another page, and this one stays in front.
pub(super) fn move_selection_to_page(shell: &mut Shell, page: &JsString) -> Result<(), String> {
    let Some(app) = shell.app() else {
        return Err("Move to Page: no document is open".to_owned());
    };
    {
        let mut app = app.borrow_mut();
        let App {
            document, editor, ..
        } = &mut *app;
        editor.move_to_page(document.graph_mut(), page)?;
        app.follow_page();
        app.dirty = true;
    }
    (shell.redraw)();
    shell.refresh_workspace();
    Ok(())
}

/// Writes the recent-files submenu of `MenuModel` (`Open Recent`).
pub fn sync_recent_menu(shell: &Shell, model: &MenuModel) {
    let workspace = shell.workspace.borrow();
    let docs = workspace.recent_documents();
    let files: Vec<SharedString> = docs
        .iter()
        .map(|doc| SharedString::from(doc.name()))
        .collect();
    model.set_recent_files(ModelRc::new(VecModel::from(files)));
    model.set_recent_enabled(!docs.is_empty());
}

/// Reopens the recent entry at `index` (the native submenu's callback).
fn open_recent_index(shell: &mut Shell, index: usize) {
    let path = shell
        .workspace
        .borrow()
        .recent_documents()
        .get(index)
        .and_then(|doc| doc.path().map(str::to_owned));
    if let Some(path) = path {
        shell.open_path(&path);
    }
}

/// Wires the native menu's recent-file callbacks and installs the desktop path backend.
pub fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    if let Ok(host) = PathHost::new() {
        let installed = core_editor::paths::install(Rc::new(host));
        shell.borrow_mut().commands.borrow_mut().path_backend = Some(installed);
    }
    let model = window.global::<MenuModel>();
    {
        let weak = Rc::downgrade(shell);
        model.on_recent_activated(move |index| {
            if let Some(shell) = weak.upgrade() {
                open_recent_index(&mut shell.borrow_mut(), index.max(0) as usize);
            }
        });
    }
    {
        let weak = Rc::downgrade(shell);
        model.on_clear_recent(move || {
            if let Some(shell) = weak.upgrade() {
                let mut shell = shell.borrow_mut();
                shell.workspace.borrow_mut().clear_recent();
                shell.refresh_workspace();
                shell.refresh_home();
            }
        });
    }
}

/// `exportSelection(1, format)`: save the selected layers straight to the system save dialog at
/// 1x (`src/app/shell/menu/app-menu.ts:192-224`, `document/export/create.ts:151`).
fn direct_export_selection(shell: &mut Shell, format: &str) -> bool {
    let Some(app_rc) = shell.app() else {
        return false;
    };
    let (target, suggested) = {
        let app = app_rc.borrow();
        let ids = app.editor.state.selected_ids.clone();
        if ids.is_empty() {
            return false;
        }
        let target = ExportTarget::Selection { ids };
        let base = export_base_name(app.document.graph(), &target);
        (target, export_file_name(&base, format, 1.0))
    };
    let Some(path) = shell.file_picker.pick_save(&suggested) else {
        return false;
    };
    let options = ExportRequestOptions {
        scale: 1.0,
        ..Default::default()
    };
    match shell.export_to_path(&target, format, &options, FsPath::new(&path)) {
        Ok(()) => true,
        Err(error) => {
            shell.toast(&format!("Export failed: {error}"), ToastTone::Error);
            false
        }
    }
}

/// `pageSlides` (`packages/core/src/editor/bridges/frames.ts:20`): visible top-level frames
/// (including frames in sections) in layer order; an icon frame is not a slide.
fn page_slide_ids(graph: &Graph, page_id: &JsString, out: &mut Vec<JsString>) {
    let Some(page) = graph.node(page_id) else {
        return;
    };
    let children = page.child_ids.value().cloned().unwrap_or_default();
    for id in children {
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if !node.visible.value().copied().unwrap_or(false) {
            continue;
        }
        if kind(node) == "SECTION" {
            page_slide_ids(graph, &id, out);
        } else if matches!(
            kind(node),
            "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
        ) && accepts_content(node)
        {
            out.push(id);
        }
    }
}

/// `pdfFrameIds` (`src/app/shell/menu/actions/pdf.ts:10-32`): selected layers in page order, or
/// every page slide when nothing is selected.
fn pdf_frame_ids(graph: &Graph, page_id: &JsString, selected: &[JsString]) -> Vec<JsString> {
    if selected.is_empty() {
        let mut ids = Vec::new();
        page_slide_ids(graph, page_id, &mut ids);
        return ids;
    }
    let top_children = graph
        .node(page_id)
        .and_then(|page| page.child_ids.value().cloned())
        .unwrap_or_default();
    let mut ranked: Vec<(usize, JsString)> = selected
        .iter()
        .filter_map(|id| {
            graph.node(id)?;
            let mut current = id.clone();
            let mut top = None;
            for _ in 0..100_000 {
                let parent = graph.node(&current)?.parent_id.value().cloned().flatten()?;
                if parent == *page_id {
                    top = Some(current);
                    break;
                }
                current = parent;
            }
            let top = top?;
            let rank = top_children.iter().position(|child| child == &top)?;
            Some((rank, id.clone()))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, id)| id).collect()
}

/// `exportFramesToPDF` (`src/app/shell/menu/actions/pdf.ts:39-57`): one PDF page per frame in
/// layer order, with TS's empty and failure messages.
fn export_frames_pdf(shell: &mut Shell) -> bool {
    let Some(app_rc) = shell.app() else {
        return false;
    };
    let ids = {
        let app = app_rc.borrow();
        let graph = app.document.graph();
        let page_id = app.editor.state.current_page_id.clone();
        let selected = app.editor.state.selected_ids.clone();
        pdf_frame_ids(graph, &page_id, &selected)
    };
    if ids.is_empty() {
        shell.toast(
            tr(
                "notifications",
                "exportPDFEmpty",
                "This page has no frames to export.",
            ),
            ToastTone::Default,
        );
        return true;
    }
    let suggested = {
        let app = app_rc.borrow();
        let target = ExportTarget::Selection { ids: ids.clone() };
        let base = export_base_name(app.document.graph(), &target);
        export_file_name(&base, "pdf", 1.0)
    };
    let Some(path) = shell.file_picker.pick_save(&suggested) else {
        return false;
    };
    let target = ExportTarget::Selection { ids };
    match shell.export_to_path(
        &target,
        "pdf",
        &ExportRequestOptions::default(),
        FsPath::new(&path),
    ) {
        Ok(()) => true,
        Err(error) => {
            shell.toast(
                &fill_slots(
                    tr(
                        "notifications",
                        "exportPDFFailed",
                        "Could not export the PDF: {error}",
                    ),
                    &[("error", &error)],
                ),
                ToastTone::Error,
            );
            false
        }
    }
}
