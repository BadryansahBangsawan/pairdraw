//! Pages (`editor/pages.ts`), their saved viewports (`page-viewports.ts`), their background colour
//! (`figma-api/page-backgrounds.ts`) and the document's `.fig` compression
//! (`editor/fig-compression.ts`).

use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::plugin_data::{fields, read_plugin_data, with_plugin_data};
use scene_graph::scene::undo::Program;
use scene_graph::types::{Color, JsString, NodeField, NodePatch, Record, SceneNode, Slot};
use sg_script::encode::{enc_js, enc_num};

use super::Act as E3Act;
use super::delete::{DeletedEntry, restore_deleted_entries, snapshot_subtree};
use crate::view::Place;
use crate::{Act, Editor, R, child_ids, index_of, kind};

/// `CANVAS_BG_COLOR` (constants.ts:37), also the light theme's page background.
const CANVAS_BG_COLOR: Color = Color {
    r: 0.96,
    g: 0.96,
    b: 0.96,
    a: 1.0,
};

/// `InterfaceTheme` (constants.ts:235): the light or dark interface a new page takes its
/// background from, as in Figma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceTheme {
    Light,
    Dark,
}

/// `PAGE_DEFAULT_BACKGROUNDS` (constants.ts:241): a new page's background per interface theme.
#[derive(Clone, Debug)]
pub struct PageDefaultBackgrounds {
    pub light: Color,
    pub dark: Color,
}

impl PageDefaultBackgrounds {
    /// `PAGE_DEFAULT_BACKGROUNDS[theme]`.
    pub fn get(&self, theme: InterfaceTheme) -> Color {
        match theme {
            InterfaceTheme::Light => self.light.clone(),
            InterfaceTheme::Dark => self.dark.clone(),
        }
    }
}

/// `PAGE_DEFAULT_BACKGROUNDS`: light is `CANVAS_BG_COLOR`, dark #1E1E1E.
pub const PAGE_DEFAULT_BACKGROUNDS: PageDefaultBackgrounds = PageDefaultBackgrounds {
    light: CANVAS_BG_COLOR,
    dark: Color {
        r: 30.0 / 255.0,
        g: 30.0 / 255.0,
        b: 30.0 / 255.0,
        a: 1.0,
    },
};

/// `hasStoredBackground(page)` (page-backgrounds.ts:41): whether the page stores a background of
/// its own, as one opened from a file does.
pub fn has_stored_background(page: &SceneNode) -> bool {
    let Some(raw) = raw_fields(page) else {
        return false;
    };
    ["backgroundPaints", "backgroundColor"]
        .into_iter()
        .any(|key| !matches!(raw_field(raw, key), None | Some(JsValue::Undefined)))
}

/// `setDefaultPageBackground(graph, page, theme = 'light')` (page-backgrounds.ts:47).
pub(crate) fn set_default_page_background(
    g: &mut Graph,
    page: &JsString,
    theme: Option<InterfaceTheme>,
) -> R<()> {
    let color = PAGE_DEFAULT_BACKGROUNDS.get(theme.unwrap_or(InterfaceTheme::Light));
    set_page_background(g, page, &color)
}

/// An added or deleted page's undo step: the page as undo puts it back, and the page shown
/// before.
#[derive(Debug)]
pub struct PageStep {
    entry: DeletedEntry,
    previous_page: JsString,
    next_page: JsString,
}

pub(super) fn enc_color(color: &Color) -> String {
    format!(
        r#"{{"r":{},"g":{},"b":{},"a":{}}}"#,
        enc_num(color.r),
        enc_num(color.g),
        enc_num(color.b),
        enc_num(color.a)
    )
}

fn raw_fields(page: &SceneNode) -> Option<&Record<JsValue>> {
    page.source.value().map(|s| &s.fig.raw_node_fields)
}

fn raw_field<'a>(raw: &'a Record<JsValue>, key: &str) -> Option<&'a JsValue> {
    raw.0.iter().find(|(k, _)| *k == *key).map(|(_, v)| v)
}

/// `isColor(value)` (page-backgrounds.ts:8): its `r`, `g`, `b`, `a` numbers.
fn as_color(value: Option<&JsValue>) -> Option<Color> {
    let Some(JsValue::Object(object)) = value else {
        return None;
    };
    let member = |key: &str| match object.get(key) {
        Some(JsValue::Number(n)) => Some(*n),
        _ => None,
    };
    Some(Color {
        r: member("r")?,
        g: member("g")?,
        b: member("b")?,
        a: member("a")?,
    })
}

/// A saved colour as the marker JSON `convertFills` and the fallback read.
fn marker(value: &JsValue) -> R<serde_json::Value> {
    serde_json::from_str(&js_value::to_marker_json(value))
        .map_err(|error| format!("Error: {error}"))
}

/// `getPageBackgrounds(page)` (page-backgrounds.ts:28): the page's paints through
/// `convertFills`, or one visible solid paint of its saved colour.
pub(super) fn page_backgrounds(page: Option<&SceneNode>) -> R<Vec<serde_json::Value>> {
    let Some(raw) = page.and_then(raw_fields) else {
        return Ok(fallback_background(None));
    };
    match raw_field(raw, "backgroundPaints") {
        Some(paints @ JsValue::Array(_)) => {
            fig_paint::convert_fills_with(marker(paints)?, serde_json::Value::Null)
                .map_err(|error| format!("TypeError: {error}"))
        }
        _ => Ok(fallback_background(raw_field(raw, "backgroundColor"))),
    }
}

/// `fallbackBackground(page)`: one visible solid paint of the saved colour.
fn fallback_background(raw_color: Option<&JsValue>) -> Vec<serde_json::Value> {
    let color = as_color(raw_color).unwrap_or(CANVAS_BG_COLOR);
    vec![serde_json::json!({
        "type": "SOLID",
        "color": { "r": color.r, "g": color.g, "b": color.b, "a": color.a },
        "opacity": 1,
        "visible": true,
        "blendMode": "NORMAL"
    })]
}

/// `getPageColor(page)` (page-backgrounds.ts:32): the first visible solid background, its alpha
/// times its opacity.
pub(crate) fn page_color(page: Option<&SceneNode>) -> R<Color> {
    let fills = page_backgrounds(page)?;
    let paint = fills.iter().find(|fill| {
        fill.get("visible").and_then(serde_json::Value::as_bool) == Some(true)
            && fill.get("type").and_then(serde_json::Value::as_str) == Some("SOLID")
    });
    let Some(paint) = paint else {
        return Ok(CANVAS_BG_COLOR);
    };
    let number = |key: &str, fallback: f64| {
        paint
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(fallback)
    };
    let color = paint.get("color").and_then(serde_json::Value::as_object);
    let channel = |key: &str, fallback: f64| {
        color
            .and_then(|color| color.get(key))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(fallback)
    };
    let opacity = number("opacity", 1.0);
    Ok(Color {
        r: channel("r", 0.0),
        g: channel("g", 0.0),
        b: channel("b", 0.0),
        a: channel("a", 1.0) * opacity,
    })
}

fn color_value(color: &Color) -> JsValue {
    let mut object = JsObject::new();
    object.insert("r", JsValue::Number(color.r));
    object.insert("g", JsValue::Number(color.g));
    object.insert("b", JsValue::Number(color.b));
    object.insert("a", JsValue::Number(color.a));
    JsValue::Object(object)
}

fn set_raw(raw: &mut Record<JsValue>, key: &str, value: JsValue) {
    match raw.0.iter_mut().find(|(k, _)| *k == *key) {
        Some(entry) => entry.1 = value,
        None => raw.0.push((JsString::from(key), value)),
    }
}

/// `setPageBackgrounds(graph, page, [one solid paint])` (page-backgrounds.ts:60).
fn set_page_background(g: &mut Graph, page: &JsString, color: &Color) -> R<()> {
    let Some(node) = g.node(page) else {
        return Err(crate::undefined_read("type"));
    };
    if kind(node) != "CANVAS" {
        return Err("Error: backgrounds is only supported on pages".to_owned());
    }
    let Some(mut source) = node.source.value().cloned() else {
        return Err(crate::undefined_read("fig"));
    };
    let mut paint = JsObject::new();
    paint.insert("type", JsValue::string("SOLID"));
    paint.insert("color", color_value(color));
    paint.insert("opacity", JsValue::Number(1.0));
    paint.insert("visible", JsValue::Bool(true));
    paint.insert("blendMode", JsValue::string("NORMAL"));
    let raw = &mut source.fig.raw_node_fields;
    set_raw(
        raw,
        "backgroundPaints",
        JsValue::Array(vec![JsValue::Object(paint)]),
    );
    set_raw(raw, "backgroundColor", color_value(color));
    g.update_node(
        page,
        NodePatch(vec![NodeField::Source(Slot::Value(source))]),
    )
}

/// `rename(next)` of a page rename (pages.ts:498).
pub(super) fn rename(g: &mut Graph, page: &JsString, name: &JsString) -> R<()> {
    g.update_node(
        page,
        NodePatch(vec![NodeField::Name(Slot::Value(name.clone()))]),
    )
}

/// `figCompressionOf(graph)` (io/formats/fig/compression.ts:16).
pub(super) fn fig_compression(g: &Graph) -> &'static str {
    let entries = g
        .node(g.root_id())
        .and_then(|root| root.plugin_data.value())
        .map(Vec::as_slice);
    match read_plugin_data(entries, &fields::FIG_COMPRESSION) {
        Some(JsValue::String(value)) => super::COMPRESSIONS
            .into_iter()
            .find(|c| js_value::units(c) == value)
            .unwrap_or("fast"),
        _ => "fast",
    }
}

/// `write(value)` of `setFigCompression` (fig-compression.ts:18).
pub(super) fn write_compression(g: &mut Graph, value: &'static str) -> R<()> {
    let root_id = g.root_id().clone();
    let Some(root) = g.node(&root_id) else {
        return Ok(());
    };
    let stored = (value != "fast").then(|| JsValue::string(value));
    let entries = with_plugin_data(
        root.plugin_data.value().map(Vec::as_slice),
        &fields::FIG_COMPRESSION,
        stored.as_ref(),
    )?;
    g.update_node(
        &root_id,
        NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
    )
}

impl Editor {
    fn root_index(g: &Graph, page: &JsString) -> f64 {
        g.node(g.root_id())
            .map_or(-1.0, |root| index_of(child_ids(root), page))
    }

    /// `pageEntry(pageId)` (pages.ts:436).
    fn page_entry(g: &Graph, page: &JsString) -> DeletedEntry {
        DeletedEntry {
            id: page.clone(),
            parent_id: g.root_id().clone(),
            index: Self::root_index(g, page),
            subtree: snapshot_subtree(g, page),
        }
    }

    /// `showPage(pageId)` (pages.ts:292): puts a page on screen with nothing selected, saving the
    /// viewport of the one it leaves.
    pub fn show_page(&mut self, g: &mut Graph, page: &JsString) -> R<bool> {
        if g.node(page).map(kind) != Some("CANVAS") {
            return Ok(false);
        }
        let previous = self.state.current_page_id.clone();
        if previous != *page {
            self.emit_e3("page:leaving", &[enc_js(&previous), enc_js(page)]);
            // `page:leaving` lands a viewport glide at its target before the view is saved.
            self.stop_viewport_tween(true);
        }
        self.e3.viewports.insert(previous.clone(), self.view.place);
        self.state.current_page_id = page.clone();
        self.state.entered_container_id = None;
        self.set_selected_ids(Vec::new());
        self.view.place = self.e3.viewports.get(page).copied().unwrap_or(Place {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        });
        if previous != *page {
            self.page_changed(g, page, &previous)?;
        }
        self.sync_page_color(g)?;
        self.request_render();
        Ok(true)
    }

    /// The editor's `page:changed` handlers, in the order `createEditor` subscribes them:
    /// connector routing (connectors/routing.ts:265), then image edit (image-edit.ts:306).
    fn page_changed(&mut self, g: &mut Graph, page: &JsString, previous: &JsString) -> R<()> {
        g.apply_derived_layout_during(|g| {
            g.with_layout_mutations(|g| crate::e5::connectors::route_unrouted_connectors(g, page))
        })?;
        self.end_image_edit();
        self.emit_e3("page:changed", &[enc_js(page), enc_js(previous)]);
        // A page change stops a viewport glide where it is (`page:changed`).
        self.stop_viewport_tween(false);
        Ok(())
    }

    /// `addPage(name)` (pages.ts:399): the page, after the last one; one undo step. Its switch
    /// is left to the caller, as `switchPage` is async.
    pub fn add_page(&mut self, g: &mut Graph, name: Option<JsString>) -> R<JsString> {
        let count = g.get_pages(false).len();
        let name = name.unwrap_or_else(|| JsString::from(format!("Page {}", count + 1).as_str()));
        let page = g.add_page(&name)?;
        set_default_page_background(g, &page, self.state.theme)?;
        let previous_page = self.state.current_page_id.clone();
        let entry = Self::page_entry(g, &page);
        // `void switchPage(page.id)`: `preparePage` counts the switch before its first await.
        self.e3.generation += 1.0;
        let step = Rc::new(PageStep {
            entry,
            previous_page,
            next_page: page.clone(),
        });
        self.push(
            g,
            &JsString::from("Add page"),
            Program::Run(Act::E3(E3Act::AddPage(step.clone(), true))),
            Program::Run(Act::E3(E3Act::AddPage(step, false))),
        );
        Ok(page)
    }

    pub(crate) fn run_add_page_act(&mut self, g: &mut Graph, step: &PageStep, redo: bool) -> R<()> {
        let page = &step.entry.id;
        if redo {
            restore_deleted_entries(g, std::slice::from_ref(&step.entry))?;
            self.show_page(g, page)?;
        } else {
            g.delete_node(page)?;
            self.e3.viewports.shift_remove(page);
            let previous = step.previous_page.clone();
            self.show_page(g, &previous)?;
        }
        Ok(())
    }

    /// `deletePage(pageId)` (pages.ts:450), for a page the document has loaded.
    pub fn delete_page(&mut self, g: &mut Graph, page: &JsString) -> R<()> {
        let pages = g.get_pages(false);
        if pages.len() <= 1 {
            return Ok(());
        }
        let Some(index) = pages.iter().position(|p| p == page) else {
            return Ok(());
        };
        if g.node(page).map(kind) != Some("CANVAS") {
            return Ok(());
        }
        let entry = Self::page_entry(g, page);
        let previous_page = self.state.current_page_id.clone();
        let remaining: Vec<&JsString> = pages.iter().filter(|p| *p != page).collect();
        let next_page = remaining[index.min(remaining.len() - 1)].clone();
        let step = Rc::new(PageStep {
            entry,
            previous_page: previous_page.clone(),
            next_page,
        });
        self.run_delete_page_act(g, &step, true)?;
        self.push(
            g,
            &JsString::from("Delete page"),
            Program::Run(Act::E3(E3Act::DeletePage(step.clone(), true))),
            Program::Run(Act::E3(E3Act::DeletePage(step, false))),
        );
        if previous_page != *page {
            self.show_page(g, &previous_page)?;
        }
        Ok(())
    }

    pub(crate) fn run_delete_page_act(
        &mut self,
        g: &mut Graph,
        step: &PageStep,
        redo: bool,
    ) -> R<()> {
        let page = &step.entry.id;
        if redo {
            g.delete_node(page)?;
            self.e3.viewports.shift_remove(page);
            if self.state.current_page_id == *page {
                let next = step.next_page.clone();
                self.show_page(g, &next)?;
            }
        } else {
            restore_deleted_entries(g, std::slice::from_ref(&step.entry))?;
            self.show_page(g, page)?;
        }
        Ok(())
    }

    /// `movePage(pageId, index)` (pages.ts:476): one undo step back to its place.
    pub fn move_page(&mut self, g: &mut Graph, page: &JsString, index: f64) -> R<()> {
        let pages = g.get_pages(false);
        let Some(current) = pages.iter().position(|p| p == page) else {
            return Ok(());
        };
        let last = pages.len() as f64 - 1.0;
        let next = if index.is_nan() {
            f64::NAN
        } else {
            index.min(last).max(0.0)
        };
        if next == current as f64 {
            return Ok(());
        }
        let target = if next.fract() == 0.0 && next >= 0.0 {
            pages.get(next as usize)
        } else {
            None
        };
        let Some(target) = target else {
            return Err(crate::undefined_read("id"));
        };
        let from = Self::root_index(g, page);
        let to = Self::root_index(g, target);
        self.move_page_to(g, page, to)?;
        self.push(
            g,
            &JsString::from("Move page"),
            Program::Run(Act::E3(E3Act::MovePage(page.clone(), to))),
            Program::Run(Act::E3(E3Act::MovePage(page.clone(), from))),
        );
        Ok(())
    }

    /// `move(to)` (pages.ts:485).
    pub(crate) fn move_page_to(&mut self, g: &mut Graph, page: &JsString, to: f64) -> R<()> {
        let root = g.root_id().clone();
        g.insert_child_at(page, &root, to)?;
        self.request_render();
        Ok(())
    }

    /// `renamePage(pageId, name)` (pages.ts:494): one undo step back to its name.
    pub fn rename_page(&mut self, g: &mut Graph, page: &JsString, name: &JsString) -> R<()> {
        let Some(previous) = g.node(page).and_then(|n| n.name.value()).cloned() else {
            return Ok(());
        };
        if previous == *name {
            return Ok(());
        }
        rename(g, page, name)?;
        self.push(
            g,
            &JsString::from("Rename page"),
            Program::Run(Act::E3(E3Act::RenamePage(page.clone(), name.clone()))),
            Program::Run(Act::E3(E3Act::RenamePage(page.clone(), previous))),
        );
        Ok(())
    }

    /// `setPageColor(color)` (pages.ts:507).
    pub fn set_page_color(&mut self, g: &mut Graph, color: &Color) -> R<()> {
        let page = self.state.current_page_id.clone();
        if g.node(&page).is_none() {
            return Ok(());
        }
        set_page_background(g, &page, color)?;
        self.sync_page_color(g)?;
        self.request_render();
        Ok(())
    }

    /// `syncPageColor()`: the current page's colour, remembered for when the page is gone.
    pub fn sync_page_color(&mut self, g: &Graph) -> R<()> {
        if let Some(page) = g.node(&self.state.current_page_id) {
            self.e3.page_color = Some(page_color(Some(page))?);
        }
        Ok(())
    }

    /// `state.pageColor` following a page update whose `source` changed (`node:updated`).
    pub(crate) fn observe_page_color(
        &mut self,
        g: &Graph,
        events: &[sg_script::RecordedEvent],
    ) -> R<()> {
        for recorded in events {
            if let scene_graph::scene::NodeEvent::Updated(id, changes) = &recorded.event
                && *id == self.state.current_page_id
                && changes.0.iter().any(|f| f.name() == "source")
            {
                self.sync_page_color(g)?;
            }
        }
        Ok(())
    }

    /// `clearPageViewports()` (pages.ts:390).
    pub fn clear_page_viewports(&mut self) {
        self.e3.generation += 1.0;
        self.e3.viewports.clear();
    }

    /// `setFigCompression(next)` (fig-compression.ts:15): one undo step.
    pub fn set_fig_compression(&mut self, g: &mut Graph, next: &'static str) -> R<()> {
        let previous = fig_compression(g);
        if previous == next {
            return Ok(());
        }
        write_compression(g, next)?;
        self.push(
            g,
            &JsString::from("Change compression"),
            Program::Run(Act::E3(E3Act::Compression(next))),
            Program::Run(Act::E3(E3Act::Compression(previous))),
        );
        Ok(())
    }
}
