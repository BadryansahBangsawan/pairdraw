//! Slice E3 of the Core engine (`MAP.md` row 2.1): delete and duplicate (`editor/clipboard.ts`,
//! `clipboard/history.ts`, `history/subtree.ts`), pages and their viewports (`editor/pages.ts`,
//! `page-viewports.ts`), the viewport actions (`editor/viewport.ts`, `bridges/frames.ts`), the
//! document's `.fig` compression (`editor/fig-compression.ts`), page snapshots
//! (`history/snapshot/page.ts`), copy and paste of Pairdraw snapshots in one document
//! (`clipboard/snapshot.ts`, `clipboard.ts` `pasteSnapshot`), and the parity driver's operations for them
//! (`rust/parity/core-engine/e3.ts`).
//!
//! A page switch prepares the page before it commits (reader pages, fonts, layout for a canvas);
//! a headless editor whose pages were made in the document has nothing to prepare, so a switch
//! here is its commit ([`Editor::show_page`]).

pub mod clipboard;
mod clipboard_dependencies;
mod clipboard_variables;
mod delete;
pub mod fig_paste;
pub(crate) mod pages;
pub mod pairdraw;
pub mod properties;
mod snapshot;
pub mod tween;
pub mod viewport;

use std::rc::Rc;

use indexmap::IndexMap;
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::encode::{UNDEFINED, enc_js, enc_num};
use sg_script::read::{field, invalid, num, optional_bool, optional_num, optional_text, text};
use sg_script::{Op, Script};

use crate::driver::{with_editor, with_editor_or_transient};
use crate::view::Place;
use crate::{Editor, R};

pub use clipboard::{ClipboardSnapshot, CreatedStep, PasteOptions, ReplaceStep};
pub use clipboard_dependencies::{
    ClipboardImportChoice, ClipboardImportPlan, CollectionDependency, StyleDependency,
    plan_clipboard_import,
};
pub use clipboard_variables::ClipboardVariables;

/// Whether the script pasted a clipboard record the canonical node check refuses.
pub fn take_canonical_unknown_key() -> bool {
    pairdraw::take_canonical_unknown_key()
}

/// Clears that flag before a script runs.
pub fn reset_canonical_unknown_key() {
    pairdraw::reset_canonical_unknown_key();
}
pub use delete::{DeleteStep, DuplicateStep};
pub(crate) use pages::set_default_page_background;
pub use pages::{
    InterfaceTheme, PAGE_DEFAULT_BACKGROUNDS, PageDefaultBackgrounds, PageStep,
    has_stored_background,
};
pub use snapshot::PageSnapshot;

/// The slice's state: page viewports, the page switch count, the driver's watched events and
/// named page snapshots.
#[derive(Debug, Default)]
pub struct State {
    /// `pageViewports` (page-viewports.ts:7).
    viewports: IndexMap<JsString, Place>,
    /// `pageSwitchGeneration` (pages.ts:110).
    generation: f64,
    /// Whether `e3Watch` subscribed to the page and clipboard events.
    watching: bool,
    /// Those events, encoded, not drained yet.
    log: Vec<String>,
    /// The driver's page snapshots by name.
    snapshots: IndexMap<String, Rc<PageSnapshot>>,
    /// The driver's clipboard snapshots by name.
    clipboard: IndexMap<String, Rc<ClipboardSnapshot>>,
    /// `state.pageColor` as last seen on the page on screen, for when that page is gone.
    pub(crate) page_color: Option<scene_graph::types::Color>,
    /// `crypto.randomUUID()` calls of this script, as the E3 driver's counted stub mints them.
    uuid: u64,
    /// The canvas pointer input of this script (`canvas_input`), driven by the `canvas*` ops.
    canvas: crate::canvas_input::CanvasInput,
    /// The viewport glide in progress (`e3/tween.rs`).
    viewport_tween: Option<tween::ViewportTween>,
    /// Whether viewport changes glide (`setViewportMotion`); off unless the host turns it on.
    viewport_motion: bool,
}

/// What an undo step of this slice does.
#[derive(Clone, Debug)]
pub enum Act {
    /// A delete's redo (`true`) or undo (`false`) (clipboard.ts:597).
    Delete(Rc<DeleteStep>, bool),
    /// A duplicate's redo (`true`) or undo (`false`) (clipboard.ts:162).
    Duplicate(Rc<DuplicateStep>, bool),
    /// An added page's redo (`true`) or undo (`false`) (pages.ts:409).
    AddPage(Rc<PageStep>, bool),
    /// A deleted page's redo (`true`) or undo (`false`) (pages.ts:467).
    DeletePage(Rc<PageStep>, bool),
    /// `move(to)` of a page move (pages.ts:485).
    MovePage(JsString, f64),
    /// `rename(next)` of a page rename (pages.ts:498).
    RenamePage(JsString, JsString),
    /// `write(value)` of a compression change (fig-compression.ts:18).
    Compression(&'static str),
    /// Pasted layers' or imported dependencies' redo (`true`) or undo (`false`)
    /// (clipboard.ts:186, :446).
    Created(Rc<CreatedStep>, bool),
    /// A paste that replaced the selection: redo (`true`) or undo (`false`) (replace.ts:54).
    Replace(Rc<ReplaceStep>, bool),
}

/// A list of node ids as the driver encodes results.
fn ids_json(ids: &[JsString]) -> String {
    format!(
        "[{}]",
        ids.iter()
            .map(|id| sg_script::encode::enc_str(&String::from_utf16_lossy(&id.0)))
            .collect::<Vec<_>>()
            .join(",")
    )
}

impl Editor {
    pub(crate) fn run_e3_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Delete(step, redo) => self.run_delete_act(g, step, *redo),
            Act::Duplicate(step, redo) => self.run_duplicate_act(g, step, *redo),
            Act::AddPage(step, redo) => self.run_add_page_act(g, step, *redo),
            Act::DeletePage(step, redo) => self.run_delete_page_act(g, step, *redo),
            Act::MovePage(id, to) => self.move_page_to(g, id, *to),
            Act::RenamePage(id, name) => pages::rename(g, id, name),
            Act::Compression(value) => pages::write_compression(g, value),
            Act::Created(step, redo) => self.run_created_act(g, step, *redo),
            Act::Replace(step, redo) => self.run_replace_act(g, step, *redo),
        }
    }

    /// An event `e3Watch` reports, when it subscribed.
    pub(super) fn emit_e3(&mut self, event: &str, args: &[String]) {
        if self.e3.watching {
            let mut line = format!("[{}", sg_script::encode::enc_str(event));
            for arg in args {
                line.push(',');
                line.push_str(arg);
            }
            line.push(']');
            self.e3.log.push(line);
        }
    }
}

const OPS: &[&str] = &[
    "e3Watch",
    "e3Events",
    "deleteSelected",
    "duplicateSelected",
    "duplicateNode",
    "addPage",
    "deletePage",
    "movePage",
    "renamePage",
    "switchPage",
    "switchToNextPage",
    "switchToPreviousPage",
    "setPageColor",
    "clearPageViewports",
    "pan",
    "setZoomAroundPoint",
    "applyZoom",
    "zoomToBounds",
    "zoomToArea",
    "centerOn",
    "zoomToFit",
    "zoomTo100",
    "zoomToSelection",
    "zoomToNextFrame",
    "zoomToPreviousFrame",
    "zoomToLevel",
    "revealNodes",
    "screenToCanvas",
    "viewportCanvasCenter",
    "wheelPanDelta",
    "isWheelZoom",
    "wheelSteps",
    "wheelApply",
    "gestureZoom",
    "transformZoneAt",
    "pressesTinyLayer",
    "calculateResizeRect",
    "isPastDragThreshold",
    "canvasPress",
    "canvasMove",
    "canvasRelease",
    "canvasCancel",
    "canvasDrag",
    "canvasTextEditing",
    "easeViewport",
    "interpolateViewport",
    "figCompression",
    "setFigCompression",
    "snapshotPage",
    "restorePageFromSnapshot",
    "captureClipboardSnapshot",
    "pasteSnapshot",
    "pastePropertiesSnapshot",
    "pasteStyledHTML",
    "pasteFromHTML",
    "pastePropertiesFromHTML",
    "pastePlainText",
    "e3State",
];

const COMPRESSIONS: [&str; 3] = ["fast", "smaller", "smallest"];

/// The slice's driver operations, chained after E1's (`e3.ts`).
pub fn ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    if !OPS.contains(&name) {
        return None;
    }
    remember_page_color(script, g);
    let result = call(script, g, name, op);
    remember_page_color(script, g);
    Some(result)
}

/// `state.pageColor` follows the page on screen (`syncPageColor`, pages.ts:100, and the page
/// switch); a layer delete that takes that page leaves the editor with the colour it last had.
fn remember_page_color(script: &mut Script, g: &Graph) {
    let _ = with_editor(script, |e| {
        if let Some(page) = g.node(&e.state.current_page_id)
            && let Ok(color) = pages::page_color(Some(page))
        {
            e.e3.page_color = Some(color);
        }
        Ok(())
    });
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

/// One pointer event for the canvas input ops (`canvasPress`, `canvasMove`).
fn canvas_pointer(op: Op<'_>) -> R<crate::canvas_input::Pointer> {
    Ok(crate::canvas_input::Pointer {
        cx: num(op, "cx")?,
        cy: num(op, "cy")?,
        sx: num(op, "sx")?,
        sy: num(op, "sy")?,
        button: optional_num(op, "button")?.unwrap_or(0.0) as u8,
        shift: optional_bool(op, "shift")?.unwrap_or(false),
        alt: optional_bool(op, "alt")?.unwrap_or(false),
        meta: optional_bool(op, "meta")?.unwrap_or(false),
        ctrl: optional_bool(op, "ctrl")?.unwrap_or(false),
    })
}

/// `textList(op, key)`, keeping every UTF-16 unit of each id.
fn id_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

/// The layer box the transform-zone ops test against (`rx`, `ry`, `rw`, `rh`).
fn zone_rect(op: Op<'_>) -> R<crate::canvas_input::Rect> {
    Ok(crate::canvas_input::Rect {
        x: num(op, "rx")?,
        y: num(op, "ry")?,
        width: num(op, "rw")?,
        height: num(op, "rh")?,
    })
}

fn point(x: f64, y: f64) -> String {
    format!(r#"{{"x":{},"y":{}}}"#, enc_num(x), enc_num(y))
}

/// A number in a nested JSON value with the `$num` markers (`decode`).
fn json_number(value: Option<&Json>) -> Option<f64> {
    match value? {
        Json::Num(n) => Some(*n),
        Json::Obj(entries) if entries.len() == 1 => {
            let (key, inner) = &entries[0];
            if !key.iter().copied().eq("$num".encode_utf16()) {
                return None;
            }
            let Json::Str(s) = inner else { return None };
            match String::from_utf16_lossy(s).as_str() {
                "NaN" => Some(f64::NAN),
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                "-0" => Some(-0.0),
                _ => None,
            }
        }
        _ => None,
    }
}

fn json_num(value: Option<&Json>, path: &str) -> R<f64> {
    json_number(value).ok_or_else(|| invalid(format!("\"{path}\" must be a number")))
}

fn json_opt_num(value: Option<&Json>, path: &str) -> R<Option<f64>> {
    match value {
        None => Ok(None),
        Some(_) => json_num(value, path).map(Some),
    }
}

fn json_bool(value: Option<&Json>, path: &str) -> R<bool> {
    match value {
        Some(Json::Bool(b)) => Ok(*b),
        _ => Err(invalid(format!("\"{path}\" must be a boolean"))),
    }
}

fn json_opt_bool(value: Option<&Json>, path: &str) -> R<Option<bool>> {
    match value {
        None => Ok(None),
        Some(_) => json_bool(value, path).map(Some),
    }
}

fn read_wheel_platform(op: Op<'_>) -> R<viewport::WheelPlatform> {
    let value = text(op, "platform")?;
    match String::from_utf16_lossy(&value.0).as_str() {
        "mac" => Ok(viewport::WheelPlatform::Mac),
        "windows" => Ok(viewport::WheelPlatform::Windows),
        "other" => Ok(viewport::WheelPlatform::Other),
        _ => Err(invalid("\"platform\" must be one of mac, windows, other")),
    }
}

/// One `WheelInput` from `wheelSteps`/`wheelApply`'s `events[i]`, with its pointer for
/// `wheelApply`.
fn read_wheel_event(
    value: &Json,
    path: &str,
    with_center: bool,
) -> R<(viewport::WheelInput, (f64, f64))> {
    let Json::Obj(entries) = value else {
        return Err(invalid(format!("\"{path}\" must be an object")));
    };
    let get = |key: &str| {
        entries
            .iter()
            .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
            .map(|(_, v)| v)
    };
    let num_at = |key: &str| json_num(get(key), &format!("{path}.{key}"));
    let opt_num_at = |key: &str| json_opt_num(get(key), &format!("{path}.{key}"));
    let bool_at =
        |key: &str| json_opt_bool(get(key), &format!("{path}.{key}")).map(|b| b.unwrap_or(false));
    let event = viewport::WheelInput {
        delta_x: num_at("deltaX")?,
        delta_y: num_at("deltaY")?,
        delta_mode: opt_num_at("deltaMode")?.unwrap_or(0.0),
        shift_key: bool_at("shiftKey")?,
        ctrl_key: bool_at("ctrlKey")?,
        meta_key: bool_at("metaKey")?,
        time_stamp: opt_num_at("timeStamp")?.unwrap_or(0.0),
        wheel_delta_x: opt_num_at("wheelDeltaX")?,
        wheel_delta_y: opt_num_at("wheelDeltaY")?,
    };
    let center = if with_center {
        (num_at("centerX")?, num_at("centerY")?)
    } else {
        (0.0, 0.0)
    };
    Ok((event, center))
}

fn read_wheel_events(op: Op<'_>, with_center: bool) -> R<Vec<(viewport::WheelInput, (f64, f64))>> {
    let Some(Json::Arr(items)) = field(op, "events") else {
        return Err(invalid("\"events\" must be a list"));
    };
    items
        .iter()
        .enumerate()
        .map(|(i, item)| read_wheel_event(item, &format!("events[{i}]"), with_center))
        .collect()
}

fn wheel_delta_json(delta: viewport::WheelDelta) -> String {
    format!(
        r#"{{"dx":{},"dy":{}}}"#,
        enc_num(delta.dx),
        enc_num(delta.dy)
    )
}

fn wheel_step_json(step: viewport::WheelStep) -> String {
    match step {
        viewport::WheelStep::Pan { dx, dy } => format!(
            r#"{{"kind":"pan","dx":{},"dy":{}}}"#,
            enc_num(dx),
            enc_num(dy)
        ),
        viewport::WheelStep::Zoom { scale } => {
            format!(r#"{{"kind":"zoom","scale":{}}}"#, enc_num(scale))
        }
    }
}

fn bool_text(value: bool) -> R<String> {
    Ok(if value { "true" } else { "false" }.to_owned())
}

#[expect(clippy::too_many_lines, reason = "one case per operation, as in e3.ts")]
fn call(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "e3Watch" => with_editor(script, |e| {
            e.e3.watching = true;
            undefined()
        }),
        "e3Events" => with_editor(script, |e| {
            let drained = std::mem::take(&mut e.e3.log);
            Ok(format!("[{}]", drained.join(",")))
        }),
        "deleteSelected" => with_editor(script, |e| {
            e.guard("deleteSelected")?;
            let ids = e.state.selected_ids.clone();
            e.delete_nodes(g, &ids, Some(Vec::new()))?;
            undefined()
        }),
        "duplicateSelected" => with_editor(script, |e| {
            e.guard("duplicateSelected")?;
            e.duplicate_selected(g)?;
            undefined()
        }),
        "duplicateNode" => {
            let id = text(op, "id")?;
            let parent = text(op, "parentId")?;
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                let Some(node) = g.node(&id).cloned() else {
                    return Err(invalid(format!("no node {}", id.spelled())));
                };
                e.guard("duplicateNode")?;
                Ok(match delete::duplicate_node(g, &node, &parent, x, y)? {
                    Some(copy) => enc_js(&copy),
                    None => "null".to_owned(),
                })
            })
        }
        "addPage" => {
            let page_name = optional_text(op, "name")?;
            with_editor(script, |e| {
                e.guard("addPage")?;
                let id = e.add_page(g, page_name)?;
                e.show_page(g, &id)?;
                Ok(enc_js(&id))
            })
        }
        "deletePage" => {
            let page = text(op, "pageId")?;
            with_editor(script, |e| {
                e.guard("deletePage")?;
                e.delete_page(g, &page)?;
                undefined()
            })
        }
        "movePage" => {
            let page = text(op, "pageId")?;
            let index = num(op, "index")?;
            with_editor(script, |e| {
                e.guard("movePage")?;
                e.move_page(g, &page, index)?;
                undefined()
            })
        }
        "renamePage" => {
            let page = text(op, "pageId")?;
            let page_name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("renamePage")?;
                e.rename_page(g, &page, &page_name)?;
                undefined()
            })
        }
        "switchPage" => {
            let page = text(op, "pageId")?;
            with_editor(script, |e| bool_text(e.show_page(g, &page)?))
        }
        "switchToNextPage" | "switchToPreviousPage" => with_editor(script, |e| {
            let pages = g.get_pages(false);
            let Some(index) = pages.iter().position(|p| *p == e.state.current_page_id) else {
                return bool_text(false);
            };
            let next = if name == "switchToNextPage" {
                index.checked_add(1)
            } else {
                index.checked_sub(1)
            };
            match next.and_then(|n| pages.get(n)) {
                Some(page) => {
                    let page = page.clone();
                    bool_text(e.show_page(g, &page)?)
                }
                None => bool_text(false),
            }
        }),
        "setPageColor" => {
            let color = scene_graph::types::Color {
                r: num(op, "r")?,
                g: num(op, "g")?,
                b: num(op, "b")?,
                a: num(op, "a")?,
            };
            with_editor(script, |e| {
                e.guard("setPageColor")?;
                e.set_page_color(g, &color)?;
                undefined()
            })
        }
        "clearPageViewports" => with_editor(script, |e| {
            e.clear_page_viewports();
            undefined()
        }),
        "pan" => {
            let (dx, dy) = (num(op, "dx")?, num(op, "dy")?);
            with_editor(script, |e| {
                e.pan(dx, dy);
                undefined()
            })
        }
        "setZoomAroundPoint" | "applyZoom" => {
            let zoom = name == "applyZoom";
            let amount = num(op, if zoom { "delta" } else { "level" })?;
            let (cx, cy) = (num(op, "centerX")?, num(op, "centerY")?);
            with_editor(script, |e| {
                if zoom {
                    e.apply_zoom(amount, cx, cy);
                } else {
                    e.set_zoom_around_point(amount, cx, cy);
                }
                undefined()
            })
        }
        "zoomToBounds" | "zoomToArea" => {
            let (min_x, min_y) = (num(op, "minX")?, num(op, "minY")?);
            let (max_x, max_y) = (num(op, "maxX")?, num(op, "maxY")?);
            with_editor(script, |e| {
                if name == "zoomToArea" {
                    e.zoom_to_area(min_x, min_y, max_x, max_y);
                } else {
                    e.zoom_to_bounds(min_x, min_y, max_x, max_y);
                }
                undefined()
            })
        }
        "centerOn" => {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let zoom = optional_num(op, "zoom")?;
            with_editor(script, |e| {
                let zoom = zoom.unwrap_or(e.view.place.zoom);
                e.center_on(x, y, zoom);
                undefined()
            })
        }
        "zoomToFit"
        | "zoomTo100"
        | "zoomToSelection"
        | "zoomToNextFrame"
        | "zoomToPreviousFrame" => with_editor(script, |e| {
            match name {
                "zoomToFit" => e.zoom_to_fit(g),
                "zoomTo100" => e.zoom_to_level(1.0),
                "zoomToSelection" => e.zoom_to_selection(g),
                "zoomToNextFrame" => e.zoom_to_adjacent_frame(g, true)?,
                _ => e.zoom_to_adjacent_frame(g, false)?,
            }
            undefined()
        }),
        "zoomToLevel" => {
            let level = num(op, "level")?;
            with_editor(script, |e| {
                e.zoom_to_level(level);
                undefined()
            })
        }
        "revealNodes" => {
            let ids = id_list(op, "ids")?;
            let margin = optional_num(op, "margin")?;
            with_editor(script, |e| {
                e.reveal_nodes(g, &ids, margin.unwrap_or(viewport::REVEAL_MARGIN));
                undefined()
            })
        }
        "screenToCanvas" => {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            with_editor(script, |e| {
                let (cx, cy) = e.screen_to_canvas(x, y);
                Ok(point(cx, cy))
            })
        }
        "viewportCanvasCenter" => with_editor(script, |e| {
            e.guard("viewportCanvasCenter")?;
            let (x, y) = viewport::canvas_center();
            Ok(point(x, y))
        }),
        "wheelPanDelta" => {
            let event = viewport::WheelInput {
                delta_x: num(op, "deltaX")?,
                delta_y: num(op, "deltaY")?,
                delta_mode: optional_num(op, "deltaMode")?.unwrap_or(0.0),
                ctrl_key: false,
                meta_key: false,
                shift_key: optional_bool(op, "shiftKey")?.unwrap_or(false),
                wheel_delta_x: None,
                wheel_delta_y: None,
                time_stamp: 0.0,
            };
            Ok(wheel_delta_json(viewport::wheel_pan_delta(&event)))
        }
        "isWheelZoom" => {
            let ctrl_key = optional_bool(op, "ctrlKey")?.unwrap_or(false);
            let meta_key = optional_bool(op, "metaKey")?.unwrap_or(false);
            let event = viewport::WheelInput {
                delta_x: 0.0,
                delta_y: 0.0,
                delta_mode: 0.0,
                ctrl_key,
                meta_key,
                shift_key: false,
                wheel_delta_x: None,
                wheel_delta_y: None,
                time_stamp: 0.0,
            };
            bool_text(viewport::is_wheel_zoom(&event))
        }
        "wheelSteps" | "wheelApply" => {
            let platform = read_wheel_platform(op)?;
            let zoom_speed = optional_num(op, "zoomSpeed")?.unwrap_or(1.0);
            let options = viewport::WheelZoomOptions {
                wheel_zooms: optional_bool(op, "wheelZooms")?.unwrap_or(false),
                invert: optional_bool(op, "invert")?.unwrap_or(false),
            };
            let events = read_wheel_events(op, name == "wheelApply")?;
            let mut stepper = viewport::WheelStepper::with_options(platform, zoom_speed, options);
            if name == "wheelSteps" {
                let steps: Vec<String> = events
                    .iter()
                    .map(|(event, _)| wheel_step_json(stepper.step(event)))
                    .collect();
                return Ok(format!("[{}]", steps.join(",")));
            }
            with_editor(script, |e| {
                for (event, (cx, cy)) in &events {
                    e.apply_wheel_event(&mut stepper, event, *cx, *cy);
                }
                undefined()
            })
        }
        "gestureZoom" => {
            let start_zoom = num(op, "startZoom")?;
            let scale = num(op, "scale")?;
            let zoom_speed = optional_num(op, "zoomSpeed")?.unwrap_or(1.0);
            let center_x = num(op, "centerX")?;
            let center_y = num(op, "centerY")?;
            with_editor(script, |e| {
                e.gesture_zoom(start_zoom, scale, zoom_speed, center_x, center_y);
                undefined()
            })
        }
        "transformZoneAt" => {
            use crate::canvas_input::{Zone, transform_zone_at};
            // Read in the TS order: the point, the box, then the zoom.
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let rect = zone_rect(op)?;
            Ok(match transform_zone_at((x, y), rect, num(op, "zoom")?) {
                None => "null".to_owned(),
                Some(Zone::Resize(handle)) => {
                    format!(r#"{{"kind":"resize","handle":"{}"}}"#, handle.name())
                }
                Some(Zone::Rotate(corner)) => {
                    format!(r#"{{"kind":"rotate","corner":"{corner}"}}"#)
                }
            })
        }
        "pressesTinyLayer" => {
            let (x, y) = (num(op, "x")?, num(op, "y")?);
            let rect = zone_rect(op)?;
            bool_text(crate::canvas_input::presses_tiny_layer(
                (x, y),
                rect,
                num(op, "zoom")?,
            ))
        }
        "calculateResizeRect" => {
            use crate::canvas_input::{Handle, Rect, calculate_resize_rect};
            let name = text(op, "handle")?;
            let Some(handle) = Handle::ALL
                .into_iter()
                .find(|h| name.0.iter().copied().eq(h.name().encode_utf16()))
            else {
                let names: Vec<&str> = Handle::ALL.iter().map(|h| h.name()).collect();
                return Err(invalid(format!(
                    "\"handle\" must be one of {}",
                    names.join(", ")
                )));
            };
            let orig = Rect {
                x: num(op, "x")?,
                y: num(op, "y")?,
                width: num(op, "width")?,
                height: num(op, "height")?,
            };
            let (dx, dy) = (num(op, "dx")?, num(op, "dy")?);
            let r = calculate_resize_rect(handle, orig, dx, dy, optional_num(op, "aspect")?);
            Ok(format!(
                r#"{{"x":{},"y":{},"width":{},"height":{}}}"#,
                enc_num(r.x),
                enc_num(r.y),
                enc_num(r.width),
                enc_num(r.height)
            ))
        }
        "isPastDragThreshold" => bool_text(crate::canvas_input::is_past_drag_threshold(
            num(op, "startX")?,
            num(op, "startY")?,
            num(op, "x")?,
            num(op, "y")?,
        )),
        "canvasPress" => {
            let p = canvas_pointer(op)?;
            with_editor(script, |e| {
                e.set_measurement_mode("off");
                e.stop_viewport_tween(false);
                if p.button == 1 {
                    return Err(invalid("\"button\" 1 (middle pan) is not driven"));
                }
                let tool = e.view.active_tool;
                if tool != "STICKY" && tool != "ZOOM" {
                    return Err(invalid(format!("\"tool\" {tool} is not driven")));
                }
                let mut canvas = std::mem::take(&mut e.e3.canvas);
                let started = canvas.press(e, g, p);
                e.e3.canvas = canvas;
                bool_text(started?)
            })
        }
        "canvasMove" => {
            let p = canvas_pointer(op)?;
            with_editor(script, |e| {
                let mut canvas = std::mem::take(&mut e.e3.canvas);
                let result = canvas.move_to(e, g, p);
                e.e3.canvas = canvas;
                result?;
                undefined()
            })
        }
        "canvasRelease" => with_editor_or_transient(script, g, |e, g| {
            let mut canvas = std::mem::take(&mut e.e3.canvas);
            let result = canvas.release(e, g);
            e.e3.canvas = canvas;
            result?;
            undefined()
        }),
        "canvasCancel" => with_editor_or_transient(script, g, |e, g| {
            let mut canvas = std::mem::take(&mut e.e3.canvas);
            let result = canvas.cancel(e, g);
            e.e3.canvas = canvas;
            result?;
            undefined()
        }),
        "canvasDrag" => with_editor_or_transient(script, g, |e, _| {
            Ok(match e.e3.canvas.drag.as_ref() {
                None => "null".to_owned(),
                Some(drag) => sg_script::encode::enc_str(drag.kind()),
            })
        }),
        "canvasTextEditing" => with_editor(script, |e| {
            Ok(match e.e6.editing_text_id.as_ref() {
                None => "null".to_owned(),
                Some(id) => sg_script::encode::enc_str(&String::from_utf16_lossy(&id.0)),
            })
        }),
        "easeViewport" => Ok(enc_num(tween::ease_viewport(num(op, "t")?))),
        "interpolateViewport" => {
            let from = Place {
                pan_x: num(op, "fromPanX")?,
                pan_y: num(op, "fromPanY")?,
                zoom: num(op, "fromZoom")?,
            };
            let to = Place {
                pan_x: num(op, "toPanX")?,
                pan_y: num(op, "toPanY")?,
                zoom: num(op, "toZoom")?,
            };
            let t = num(op, "t")?;
            Ok(tween::interpolate_viewport(&from, &to, t).encode())
        }
        "figCompression" => with_editor(script, |_| {
            Ok(sg_script::encode::enc_str(pages::fig_compression(g)))
        }),
        "setFigCompression" => {
            let value = text(op, "value")?;
            let Some(value) = COMPRESSIONS.iter().find(|c| value == ***c) else {
                return Err(invalid(format!(
                    "\"value\" must be one of {}",
                    COMPRESSIONS.join(", ")
                )));
            };
            with_editor(script, |e| {
                e.guard("setFigCompression")?;
                e.set_fig_compression(g, value)?;
                undefined()
            })
        }
        "snapshotPage" => {
            let key = text(op, "as")?;
            let page = optional_text(op, "pageId")?;
            with_editor(script, |e| {
                let page = page.unwrap_or_else(|| e.state.current_page_id.clone());
                let snapshot = snapshot::snapshot_page(g, &page);
                e.e3.snapshots.insert(key.spelled(), Rc::new(snapshot));
                undefined()
            })
        }
        "restorePageFromSnapshot" => {
            let key = text(op, "name")?;
            with_editor(script, |e| {
                let Some(snapshot) = e.e3.snapshots.get(&key.spelled()).cloned() else {
                    return Err(invalid(format!("no snapshot {}", key.spelled())));
                };
                e.guard("restorePageFromSnapshot")?;
                e.restore_page_from_snapshot(g, &snapshot)?;
                undefined()
            })
        }
        "captureClipboardSnapshot" => {
            let key = text(op, "as")?;
            let foreign = optional_bool(op, "foreign")?.unwrap_or(false);
            with_editor(script, |e| {
                let mut snapshot = clipboard::capture_snapshot(g, &e.selected_nodes(g))?;
                if foreign {
                    snapshot.source_root_id = JsString::from("foreign-document");
                }
                e.e3.clipboard.insert(key.spelled(), Rc::new(snapshot));
                undefined()
            })
        }
        "pasteSnapshot" => {
            let key = text(op, "name")?;
            let x = optional_num(op, "x")?;
            let y = optional_num(op, "y")?;
            let options = clipboard::PasteOptions {
                replace_selection: optional_bool(op, "replaceSelection")?.unwrap_or(false),
                replace_in_instance: optional_bool(op, "replaceInInstance")?.unwrap_or(false),
            };
            with_editor(script, |e| {
                let Some(snapshot) = e.e3.clipboard.get(&key.spelled()).cloned() else {
                    return Err(invalid(format!("no clipboard snapshot {}", key.spelled())));
                };
                e.guard("pasteSnapshot")?;
                let cursor = x.zip(y);
                // The paste's promise rejects after the script; the op reports no error.
                match e.paste_snapshot(g, &snapshot, cursor, options, None) {
                    Err(error) if !error.starts_with("Unported") => undefined(),
                    result => result.and_then(|()| undefined()),
                }
            })
        }
        "pastePropertiesSnapshot" => {
            let key = text(op, "name")?;
            let then = optional_text(op, "then")?.map(|text| text.spelled());
            if let Some(then) = &then
                && then != "undo"
                && then != "redo"
            {
                return Err(invalid("\"then\" must be \"undo\" or \"redo\""));
            }
            with_editor(script, |e| {
                let Some(snapshot) = e.e3.clipboard.get(&key.spelled()).cloned() else {
                    return Err(invalid(format!("no clipboard snapshot {}", key.spelled())));
                };
                // The TS method is async and the driver defers it; its rejection is reported as
                // an error object at its placeholder.
                match e.paste_properties_from_snapshot(g, &snapshot) {
                    Ok(count) => {
                        if let Some(then) = &then
                            && let Err(error) = e.undo_or_redo(g, then == "redo")
                        {
                            return Ok(format!(
                                r#"{{"error":{}}}"#,
                                sg_script::encode::enc_str(&error)
                            ));
                        }
                        Ok(count.to_string())
                    }
                    Err(error) => Ok(format!(
                        r#"{{"error":{}}}"#,
                        sg_script::encode::enc_str(&error)
                    )),
                }
            })
        }
        "pastePropertiesFromHTML" => {
            let html = text(op, "html")?;
            let then = optional_text(op, "then")?.map(|text| text.spelled());
            if let Some(then) = &then
                && then != "undo"
                && then != "redo"
            {
                return Err(invalid("\"then\" must be \"undo\" or \"redo\""));
            }
            with_editor(script, |e| match e.paste_properties_from_html(g, &html.0) {
                Ok(count) => {
                    if let Some(then) = &then
                        && let Err(error) = e.undo_or_redo(g, then == "redo")
                    {
                        return Ok(format!(
                            r#"{{"error":{}}}"#,
                            sg_script::encode::enc_str(&error)
                        ));
                    }
                    Ok(count.to_string())
                }
                Err(error) => Ok(format!(
                    r#"{{"error":{}}}"#,
                    sg_script::encode::enc_str(&error)
                )),
            })
        }
        "pasteStyledHTML" => {
            let Some(styled_json) = field(op, "styled") else {
                return Err(invalid("\"styled\" must be an object"));
            };
            if !matches!(styled_json, js_json::Json::Obj(_)) {
                return Err(invalid("\"styled\" must be an object"));
            }
            let styled = clipboard::design_document(styled_json)?;
            let name = optional_text(op, "name")?.map(|text| String::from_utf16_lossy(&text.0));
            let x = optional_num(op, "x")?;
            let y = optional_num(op, "y")?;
            with_editor(script, |e| {
                // The TS op starts the async paste and reports the layers that appeared; an error
                // before its first await rejects a promise the driver does not await, so a bad
                // document pastes nothing rather than failing the op.
                let before: std::collections::HashSet<JsString> = g
                    .nodes()
                    .map(|node| node.id.value().cloned().unwrap_or_default())
                    .collect();
                // A document the builder refuses throws inside the async paste, which the host
                // does not await: it pastes nothing rather than failing the op.
                let _ = e.paste_styled_document(g, &styled, name.as_deref(), x.zip(y));
                let added: Vec<JsString> = g
                    .nodes()
                    .map(|node| node.id.value().cloned().unwrap_or_default())
                    .filter(|id| !before.contains(id))
                    .collect();
                let fresh: std::collections::HashSet<JsString> = added.iter().cloned().collect();
                let roots: Vec<JsString> = added
                    .into_iter()
                    .filter(|id| {
                        let parent = g
                            .node(id)
                            .and_then(|node| node.parent_id.value().cloned().flatten());
                        parent.is_none_or(|parent| !fresh.contains(&parent))
                    })
                    .collect();
                Ok(ids_json(&roots))
            })
        }
        "pasteFromHTML" => {
            let html = text(op, "html")?;
            let x = optional_num(op, "x")?;
            let y = optional_num(op, "y")?;
            let options = clipboard::PasteOptions {
                replace_selection: optional_bool(op, "replaceSelection")?.unwrap_or(false),
                replace_in_instance: optional_bool(op, "replaceInInstance")?.unwrap_or(false),
            };
            let then = optional_text(op, "then")?.map(|text| text.spelled());
            if let Some(then) = &then
                && then != "undo"
                && then != "redo"
            {
                return Err(invalid("\"then\" must be \"undo\" or \"redo\""));
            }
            with_editor(script, |e| {
                // The driver's canonical node check (ADR-029) refuses a clipboard record key no
                // node field names; TS throws when its output encodes the created node.
                pairdraw::check_pairdraw_payload_keys(&html.0);
                let before: std::collections::HashSet<JsString> = g
                    .nodes()
                    .map(|node| node.id.value().cloned().unwrap_or_default())
                    .collect();
                // The TS op answers the pasted roots, or the error its promise rejected with.
                if let Err(error) = e.paste_from_html(g, &html.0, x.zip(y), options) {
                    return Ok(format!(
                        r#"{{"error":{}}}"#,
                        sg_script::encode::enc_str(&error)
                    ));
                }
                if let Some(then) = &then {
                    e.undo_or_redo(g, then == "redo")?;
                }
                let added: Vec<JsString> = g
                    .nodes()
                    .map(|node| node.id.value().cloned().unwrap_or_default())
                    .filter(|id| !before.contains(id))
                    .collect();
                let fresh: std::collections::HashSet<JsString> = added.iter().cloned().collect();
                let roots: Vec<JsString> = added
                    .into_iter()
                    .filter(|id| {
                        let parent = g
                            .node(id)
                            .and_then(|node| node.parent_id.value().cloned().flatten());
                        parent.is_none_or(|parent| !fresh.contains(&parent))
                    })
                    .collect();
                let events = std::mem::take(&mut e.e3.log);
                let selected: Vec<JsString> =
                    e.selected_nodes(g).iter().map(crate::node_id).collect();
                let children: Vec<JsString> = g
                    .node(&e.state.current_page_id)
                    .map(crate::child_ids)
                    .map(<[JsString]>::to_vec)
                    .unwrap_or_default();
                Ok(format!(
                    r#"{{"roots":{},"after":{{"selected":{},"children":{},"events":[{}]}}}}"#,
                    ids_json(&roots),
                    ids_json(&selected),
                    ids_json(&children),
                    events.join(",")
                ))
            })
        }
        "pastePlainText" => {
            let content = text(op, "text")?;
            let cx = optional_num(op, "cx")?;
            let cy = optional_num(op, "cy")?;
            with_editor(script, |e| {
                let ids = e.paste_plain_text(g, &String::from_utf16_lossy(&content.0), cx, cy)?;
                Ok(ids_json(&ids))
            })
        }
        "e3State" => with_editor(script, |e| {
            let color = match (g.node(&e.state.current_page_id), e.e3.page_color.clone()) {
                (None, Some(color)) => color,
                (page, _) => pages::page_color(page)?,
            };
            Ok(format!(
                r#"{{"pageColor":{},"pageSwitchCount":{},"figCompression":{}}}"#,
                pages::enc_color(&color),
                enc_num(e.e3.generation),
                sg_script::encode::enc_str(pages::fig_compression(g))
            ))
        }),
        _ => Err(invalid(format!("unknown op {name}"))),
    }
}
