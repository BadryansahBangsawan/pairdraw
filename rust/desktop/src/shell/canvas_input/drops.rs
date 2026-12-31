//! Files that come from outside the app: dropped on a canvas (`canvas/drop/use.ts`), dropped
//! elsewhere on the window (`src/app/shell/document-drop.ts`), and images pasted from the
//! clipboard. Images and SVG become layers; other files open or join the document.

use crate::shell::language::{fill as fill_slots, tr};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use app_editor_extras::fonts::document::{DocumentFontInput, is_document_font_file_name};
use app_editor_extras::place::files::{PLACE_IMAGE_EXTENSIONS, PlacedFile, place_image_file};
use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, to_patch};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};
use slint::ComponentHandle;

use super::super::home::fill;
use super::super::{Shell, ToastTone, text_or};
use crate::browser::image_fills_patch;
use crate::clipboard::resolve_paste_target;
use crate::media::{decode_raster_dimensions, node_stem};
use crate::{App, CanvasUi};

type Done<T> = Result<T, String>;

/// `ASSET_GAP`: between files placed side by side.
const ASSET_GAP: f64 = 20.0;

/// The dashes of a 2 px dashed border, as the browser spaces them.
const DASH: f64 = 6.0;
const DASH_GAP: f64 = 4.0;

fn extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// `filterCanvasFiles`: the files a canvas places.
fn is_canvas_file(path: &Path) -> bool {
    PLACE_IMAGE_EXTENSIONS.contains(&extension(path).as_str())
}

/// `isDesignTokenFileName`.
fn is_token_file(path: &Path) -> bool {
    let name = file_name(path).to_lowercase();
    [".tokens", ".tokens.json", ".resolver.json"]
        .iter()
        .any(|ending| name.ends_with(ending))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn is_svg(file: &PlacedFile) -> bool {
    file.type_ == "image/svg+xml" || file.name.to_lowercase().ends_with(".svg")
}

fn number(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(0.0)
}

/// The layers of one placed file, parents first, to bring back on redo.
fn copies(graph: &Graph, id: &JsString, into: &mut Vec<SceneNode>) {
    let Some(node) = graph.node(id) else { return };
    into.push(node.clone());
    for child in node.child_ids.value().into_iter().flatten() {
        copies(graph, child, into);
    }
}

pub(crate) fn bring_back(graph: &mut Graph, layers: &[SceneNode]) -> Done<()> {
    for layer in layers {
        let (Some(kind), Some(Some(parent))) = (layer.type_.value(), layer.parent_id.value())
        else {
            continue;
        };
        let mut fields = to_patch(layer);
        fields.drop_key("parentId");
        fields.drop_key("childIds");
        graph.create_node(kind.as_str(), parent, &fields)?;
    }
    Ok(())
}

/// `parentLocalPoint(parentId, x, y)` (`clipboard/assets.ts`): a canvas point in the parent's own
/// coordinates.
pub(crate) fn parent_local_point(graph: &Graph, parent: &JsString, x: f64, y: f64) -> (f64, f64) {
    graph
        .node(parent)
        .and_then(|node| scene_graph::matrix::invert(&graph.world_matrix_of(node)))
        .map_or((x, y), |inverse| {
            scene_graph::matrix::map_point(&inverse, x, y)
        })
}

/// `placeFiles` / `placeImageFiles` (`clipboard/assets.ts`): images and SVG side by side around a
/// point of the canvas, as one undo step. Files that hold no image are left out; `false` when
/// none was placed.
pub(crate) fn place_files(app: &mut App, files: &[PlacedFile], cx: f64, cy: f64) -> Done<bool> {
    place_assets(app, files, cx, cy, "Place files")
}

/// `placeAssets(assets, cx, cy, label)` (`clipboard/assets.ts`).
pub(crate) fn place_assets(
    app: &mut App,
    files: &[PlacedFile],
    cx: f64,
    cy: f64,
    label: &str,
) -> Done<bool> {
    enum Asset<'a> {
        Svg(&'a PlacedFile, String),
        Raster(&'a PlacedFile, f64, f64),
    }
    let mut assets = Vec::new();
    for file in files {
        if is_svg(file) {
            let markup = String::from_utf8_lossy(&file.bytes).into_owned();
            assets.push(Asset::Svg(file, markup));
        } else if let Some((width, height)) = decode_raster_dimensions(&file.bytes) {
            assets.push(Asset::Raster(file, width, height));
        }
    }
    if assets.is_empty() {
        return Ok(false);
    }

    let parent = resolve_paste_target(app);
    let App {
        document, editor, ..
    } = app;
    let graph = document.graph_mut();
    let center = parent_local_point(graph, &parent, cx, cy);

    let mut created: Vec<JsString> = Vec::new();
    let made: Done<()> = assets.iter().try_for_each(|asset| {
        let id = match asset {
            Asset::Svg(file, markup) => {
                let options = core_editor::e9::svg::Options {
                    name: Some(node_stem(&file.name)).filter(|name| !name.is_empty()),
                    profile: Some(graph.document_color_space.spelled()),
                    x: Some(0.0),
                    y: Some(0.0),
                    ..Default::default()
                };
                core_editor::e9::svg::create_svg_nodes(graph, &parent, markup, &options)?
            }
            Asset::Raster(file, width, height) => {
                let hash = sg_images::compute_image_hash(&file.bytes);
                graph.set_image(JsString::from(hash.as_str()), file.bytes.clone());
                let mut fields = vec![
                    NodeField::Name(Slot::Value(JsString::from(node_stem(&file.name).as_str()))),
                    NodeField::Width(Slot::Value(*width)),
                    NodeField::Height(Slot::Value(*height)),
                ];
                fields.extend(image_fills_patch(&hash)?);
                Some(graph.create_node("RECTANGLE", &parent, &NodePatch(fields))?)
            }
        };
        created.extend(id);
        Ok(())
    });
    if let Err(error) = made {
        for id in created.iter().rev() {
            graph.delete_node(id)?;
        }
        return Err(error);
    }
    if created.is_empty() {
        return Ok(false);
    }

    let sizes: Vec<(f64, f64)> = created
        .iter()
        .filter_map(|id| graph.node(id))
        .map(|node| (number(&node.width), number(&node.height)))
        .collect();
    let total: f64 = sizes.iter().map(|(width, _)| width).sum::<f64>()
        + ASSET_GAP * (sizes.len().saturating_sub(1) as f64);
    let tallest = sizes.iter().map(|(_, height)| *height).fold(0.0, f64::max);
    let mut x = center.0 - total / 2.0;
    for (id, (width, _)) in created.iter().zip(&sizes) {
        graph.update_node(
            id,
            NodePatch(vec![
                NodeField::X(Slot::Value(x)),
                NodeField::Y(Slot::Value(center.1 - tallest / 2.0)),
            ]),
        )?;
        x += width + ASSET_GAP;
    }
    core_editor::e9::layout_authored_nodes(graph, &created)?;
    push_created(editor, graph, created, label)?;
    app.dirty = true;
    Ok(true)
}

/// `pushCreatedNodesUndo(created, previousSelection, label)`: lays out the page, selects the new
/// layers and makes them one undo step.
pub(crate) fn push_created(
    editor: &mut Editor,
    graph: &mut Graph,
    created: Vec<JsString>,
    label: &str,
) -> Done<()> {
    lay_out(editor, graph)?;
    let mut layers = Vec::new();
    for id in &created {
        copies(graph, id, &mut layers);
    }
    let before = editor.state.selected_ids.clone();
    editor.set_selected_ids(created.clone());
    let placed = created.clone();
    editor.push_undo_entry(
        graph,
        &JsString::from(label),
        move |editor, graph| {
            bring_back(graph, &layers)?;
            lay_out(editor, graph)?;
            editor.set_selected_ids(placed.clone());
            Ok(())
        },
        move |editor, graph| {
            for id in created.iter().rev() {
                graph.delete_node(id)?;
            }
            lay_out(editor, graph)?;
            editor.set_selected_ids(before.clone());
            Ok(())
        },
    );
    Ok(())
}

fn lay_out(editor: &mut Editor, graph: &mut Graph) -> Done<()> {
    let page = editor.state.current_page_id.clone();
    core_editor::layout::compute_all_layouts(&mut editor.layout, graph, Some(&page))
}

/// The dashed outline of a box, as path commands in its own pixels: every side starts and ends
/// with a dash, and the gaps stretch to fit.
pub(super) fn dashed_outline(width: f64, height: f64) -> String {
    let side = |length: f64| {
        let fewest = ((length + DASH_GAP) / (DASH + DASH_GAP)).floor().max(2.0);
        let gap = |count: f64| (length - count * DASH) / (count - 1.0);
        let (wide, tight) = (gap(fewest), gap(fewest + 1.0));
        if tight <= 0.0 || (wide - DASH_GAP).abs() < (tight - DASH_GAP).abs() {
            (fewest, DASH + wide)
        } else {
            (fewest + 1.0, DASH + tight)
        }
    };
    let mut commands = String::new();
    let mut dash = |x: f64, y: f64, across: bool| {
        let (dx, dy) = if across { (DASH, 0.0) } else { (0.0, DASH) };
        commands.push_str(&format!("M {x:.2} {y:.2} L {:.2} {:.2} ", x + dx, y + dy));
    };
    let (count, step) = side(width);
    for index in 0..count as usize {
        let x = index as f64 * step;
        dash(x, 1.0, true);
        dash(x, height - 1.0, true);
    }
    let (count, step) = side(height);
    for index in 0..count as usize {
        let y = index as f64 * step;
        dash(1.0, y, false);
        dash(width - 1.0, y, false);
    }
    commands
}

impl Shell {
    /// Where the pointer is on the canvas area, when it is on one of its canvases.
    fn canvas_under(&self, at: Option<(f32, f32)>) -> Option<(f64, f64)> {
        let window = self.window()?;
        if window.get_show_home() {
            return None;
        }
        let (x, y) = at?;
        let (x, y) = (
            f64::from(x - window.get_canvas_x()),
            f64::from(y - window.get_canvas_y()),
        );
        let app = self.app()?;
        let over = app.borrow().pane_at(x, y);
        over.is_some().then_some((x, y))
    }

    /// Files are dragged over the window with the pointer at `at`: the canvas under it shows that
    /// it takes them, and its pane comes to the front.
    pub fn canvas_files_dragged(&mut self, at: Option<(f32, f32)>) {
        let Some((x, y)) = self.canvas_under(at) else {
            self.canvas_files_drag_ended();
            return;
        };
        self.activate_pane_at(x, y);
        let canvas = self.active_canvas();
        if let Some(window) = self.window() {
            let ui = window.global::<CanvasUi>();
            let outline = dashed_outline(canvas.width, canvas.height);
            ui.set_drop_x(canvas.x as f32);
            ui.set_drop_y(canvas.y as f32);
            ui.set_drop_width(canvas.width as f32);
            ui.set_drop_height(canvas.height as f32);
            ui.set_drop_outline(outline.into());
            ui.set_drop_shown(true);
        }
    }

    /// The drag left the window or ended.
    pub fn canvas_files_drag_ended(&mut self) {
        if let Some(window) = self.window() {
            window.global::<CanvasUi>().set_drop_shown(false);
        }
    }

    /// Files were dropped on the window at `at`. A system that does not tell where the pointer is
    /// drops on the middle of the canvas in front.
    pub fn canvas_files_dropped(&mut self, files: &[PathBuf], at: Option<(f32, f32)>) {
        self.canvas_files_drag_ended();
        let (images, others): (Vec<&PathBuf>, Vec<&PathBuf>) =
            files.iter().partition(|file| is_canvas_file(file));
        if !images.is_empty() {
            let point = match self.canvas_under(at) {
                Some((x, y)) => {
                    let (x, y) = self.activate_pane_at(x, y);
                    self.app()
                        .map(|app| app.borrow().viewport.screen_to_canvas(x, y))
                }
                None if at.is_none() => self.canvas_middle(),
                None => None,
            };
            if let Some((x, y)) = point {
                let placed = self.read_files(&images);
                self.place_on_canvas(&placed, x, y);
            }
        }

        let has_document = self.app().is_some();
        let mut tokens = Vec::new();
        for file in others {
            if has_document && is_token_file(file) {
                tokens.push(file.clone());
            } else if has_document && is_document_font_file_name(&file_name(file)) {
                self.add_document_font(file);
            } else {
                self.open_file(file);
            }
        }
        if !tokens.is_empty() {
            self.import_token_files(&tokens);
        }
    }

    fn canvas_middle(&self) -> Option<(f64, f64)> {
        let app: Rc<RefCell<App>> = self.app()?;
        let middle = self.viewport_canvas_center(&app.borrow());
        Some(middle)
    }

    fn read_files(&mut self, files: &[&PathBuf]) -> Vec<PlacedFile> {
        let mut read = Vec::new();
        for file in files {
            match std::fs::read(file) {
                Ok(bytes) => read.push(place_image_file(&file.to_string_lossy(), bytes)),
                Err(error) => self.file_failed(file, &error.to_string()),
            }
        }
        read
    }

    fn place_on_canvas(&mut self, files: &[PlacedFile], x: f64, y: f64) {
        let Some(app) = self.app() else { return };
        let placed = place_files(&mut app.borrow_mut(), files, x, y);
        match placed {
            Ok(true) => self.after_panel_edit(),
            Ok(false) => {}
            Err(error) => eprintln!("Failed to place dropped files: {error}"),
        }
    }

    /// `placeFilesInView`: the images and SVG files chosen go to the middle of the view.
    pub(in crate::shell) fn place_images(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let read: Result<Vec<PlacedFile>, std::io::Error> = paths
            .iter()
            .filter(|path| is_canvas_file(Path::new(path)))
            .map(|path| Ok(place_image_file(path, std::fs::read(path)?)))
            .collect();
        let placed = read.map_err(|error| error.to_string()).and_then(|files| {
            let Some(app) = self.app() else {
                return Ok(true);
            };
            let (x, y) = self.viewport_canvas_center(&app.borrow());
            place_files(&mut app.borrow_mut(), &files, x, y)
        });
        match placed {
            Ok(true) => self.after_panel_edit(),
            Ok(false) => self.toast(
                &text_or(
                    "notifications",
                    "placeImageUnsupported",
                    "Choose a PNG, JPEG, WebP, GIF, AVIF, or SVG file to place.",
                ),
                ToastTone::Error,
            ),
            Err(error) => self.toast(
                &fill(
                    &text_or(
                        "notifications",
                        "placeImageFailed",
                        "Could not place the files: {error}",
                    ),
                    "error",
                    &error,
                ),
                ToastTone::Error,
            ),
        }
    }

    /// `openFileFailed`.
    pub(in crate::shell) fn file_failed(&mut self, file: &Path, error: &str) {
        let name = file_name(file);
        self.toast(
            &fill_slots(
                tr(
                    "notifications",
                    "openFileFailed",
                    "Could not open \u{201c}{name}\u{201d}: {error}",
                ),
                &[("name", &name), ("error", error)],
            ),
            ToastTone::Error,
        );
    }

    /// Opens a dropped document, or one the system hands over (`openFileFromPath`).
    pub fn open_file(&mut self, file: &Path) {
        if let Err(error) = self.try_open_path(&file.to_string_lossy(), None) {
            self.file_failed(file, &error);
        }
    }

    /// Every file a launch names, after the look at what was kept. The last one is in front, and is explained when it
    /// does not open: the next file would close that explanation.
    pub fn open_all_at_start(&mut self, files: &[String]) {
        self.open_at_start(None);
        let Some((last, others)) = files.split_last() else {
            return;
        };
        for file in others {
            self.open_file(Path::new(file));
        }
        self.open_path(last);
    }

    /// `importTokenFiles`: the variables dialog, where the import starts.
    fn import_token_files(&mut self, files: &[PathBuf]) {
        self.open_variables_dialog();
        self.preview_token_paths(files);
    }

    /// `importDroppedFonts`: the document's text draws in the font from here on.
    fn add_document_font(&mut self, file: &Path) {
        let data = match std::fs::read(file) {
            Ok(data) => data,
            Err(error) => return self.file_failed(file, &error.to_string()),
        };
        let Some(app) = self.app() else { return };
        let registered = {
            let mut app = app.borrow_mut();
            let App {
                document,
                render,
                editor,
                dirty,
                ..
            } = &mut *app;
            let input = DocumentFontInput {
                data,
                family: None,
                style: None,
            };
            document.register_fonts([input]).and_then(|skipped| {
                if skipped == 0.0 {
                    let page = editor.state.current_page_id.clone();
                    render.prepare(document.graph(), &page)?;
                    let _measurer = render.font_host().map(|host| host.install());
                    lay_out(editor, document.graph_mut())?;
                    *dirty = true;
                }
                Ok(skipped == 0.0)
            })
        };
        match registered {
            Ok(true) => self.after_panel_edit(),
            Ok(false) => self.file_failed(file, "not a font file"),
            Err(error) => self.file_failed(file, &error),
        }
    }

    /// Paste with images on the clipboard: they become layers where the pointer last was on the
    /// canvas, or in the middle of the view. `false` when the clipboard holds none.
    pub(in crate::shell) fn paste_images(&mut self) -> bool {
        let images = self.u6.os_clipboard.read_images();
        if images.is_empty() {
            return false;
        }
        let pointer = self
            .app()
            .and_then(|app| app.borrow().input.canvas_pointer());
        if let Some((x, y)) = pointer.or_else(|| self.canvas_middle()) {
            self.place_on_canvas(&images, x, y);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{dashed_outline, is_canvas_file, is_token_file};
    use std::path::Path;

    #[test]
    fn the_outline_starts_and_ends_every_side_with_a_dash() {
        let commands = dashed_outline(46.0, 26.0);
        // 46 px hold five dashes with 4 px between them, 26 px hold three.
        assert_eq!(commands.matches('M').count(), 2 * 5 + 2 * 3);
        assert!(commands.contains("M 40.00 1.00 L 46.00 1.00"), "{commands}");
        assert!(
            commands.contains("M 45.00 20.00 L 45.00 26.00"),
            "{commands}"
        );
    }

    #[test]
    fn files_are_told_apart_by_name() {
        assert!(is_canvas_file(Path::new("/a/Photo.JPG")));
        assert!(is_canvas_file(Path::new("/a/icon.svg")));
        assert!(!is_canvas_file(Path::new("/a/design.fig")));
        assert!(is_token_file(Path::new("/a/brand.tokens.json")));
        assert!(is_token_file(Path::new("/a/theme.Resolver.json")));
        assert!(!is_token_file(Path::new("/a/data.json")));
    }
}
