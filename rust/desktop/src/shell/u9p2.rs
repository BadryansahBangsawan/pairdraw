//! Milestone 4 slice U9, part 3: the layer type menu on the Design panel header
//! (`LayerTypeMenu.vue`) and the question before a main component turns back into a frame
//! (`ComponentToFrameDialog.vue`).

use crate::shell::language::{fill as fill_slots, tr};
use std::cell::RefCell;
use std::rc::Rc;

use core_editor::layer_type::{LayerType, layer_type_options};
use scene_graph::types::{JsString, SceneNode};
use slint::{ComponentHandle as _, ModelRc, VecModel};

use super::panels::icon;
use super::{Shell, ToastTone};
use crate::{App, LayerTypeItemData, MainWindow, U9P2};

#[derive(Default)]
pub struct U9P2State {
    layer_type_open: bool,
    /// The component the open question is about.
    to_frame: Option<JsString>,
}

/// A menu row: value, label, icon.
type TypeRow = (&'static str, &'static str, &'static str);

fn layer_types() -> [TypeRow; 3] {
    [
        ("SECTION", tr("tools", "section", "Section"), "layout-grid"),
        ("FRAME", tr("panels", "frame", "Frame"), "frame"),
        ("GROUP", tr("panels", "group", "Group"), "group"),
    ]
}

fn component_types() -> [TypeRow; 2] {
    [
        (
            "COMPONENT",
            tr("panels", "component", "Component"),
            "diamond",
        ),
        ("FRAME", tr("panels", "frame", "Frame"), "frame"),
    ]
}

fn type_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

/// The one selected layer.
fn single(app: &App) -> Option<&SceneNode> {
    match app.editor.state.selected_ids.as_slice() {
        [one] => app.document.graph().node(one),
        _ => None,
    }
}

/// Whether the header shows the menu for this layer (`DesignPanel.vue:225`).
fn has_menu(app: &App, node: &SceneNode) -> bool {
    match type_of(node) {
        "FRAME" | "GROUP" | "SECTION" => true,
        "COMPONENT" => node
            .id
            .value()
            .is_some_and(|id| app.editor.can_convert_to_frame(app.document.graph(), id)),
        _ => false,
    }
}

fn items(app: &App, node: &SceneNode) -> Vec<LayerTypeItemData> {
    let current = type_of(node);
    let graph = app.document.graph();
    let row = |(value, label, name): &TypeRow, enabled: bool| LayerTypeItemData {
        value: (*value).into(),
        label: (*label).into(),
        icon: icon(name),
        enabled,
        current: *value == current,
    };
    if current == "COMPONENT" {
        let convertible = has_menu(app, node);
        return component_types()
            .iter()
            .map(|item| row(item, item.0 != "FRAME" || convertible))
            .collect();
    }
    let options = layer_type_options(graph, node);
    layer_types()
        .iter()
        .map(|item| {
            let enabled = LayerType::parse(item.0).is_some_and(|ty| options.allows(ty));
            row(item, enabled)
        })
        .collect()
}

impl Shell {
    /// Fills the header's menu state from the selection.
    pub(super) fn refresh_u9p2(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<U9P2>();
        let mut state = self.u9p2.borrow_mut();
        let app = self.app();
        let rows = app.as_ref().and_then(|app| {
            let app = app.borrow();
            let node = single(&app)?;
            has_menu(&app, node).then(|| state.layer_type_open.then(|| items(&app, node)))
        });
        state.layer_type_open &= rows.is_some();
        ui.set_layer_type_shown(rows.is_some());
        if let Some(rows) = rows.flatten() {
            ui.set_layer_type_items(ModelRc::new(VecModel::from(rows)));
        }
        ui.set_layer_type_open(state.layer_type_open);
        ui.set_to_frame_open(state.to_frame.is_some());
    }

    fn layer_type_toggle(&mut self, x: f32, y: f32) {
        if let Some(window) = self.window() {
            let ui = window.global::<U9P2>();
            ui.set_layer_type_x(x);
            ui.set_layer_type_y(y);
        }
        let open = self.u9p2.borrow().layer_type_open;
        self.u9p2.borrow_mut().layer_type_open = !open;
        self.refresh_u9p2();
    }

    fn layer_type_close(&mut self) {
        self.u9p2.borrow_mut().layer_type_open = false;
        self.refresh_u9p2();
    }

    /// `choose(type)` (LayerTypeMenu.vue:51): the layer's own type only closes the menu, and a
    /// component asks first.
    fn layer_type_pick(&mut self, value: &str) {
        self.layer_type_close();
        let Some(app) = self.app() else { return };
        let picked = {
            let app = app.borrow();
            single(&app).map(|node| (type_of(node), node.id.value().cloned()))
        };
        let Some((current, Some(id))) = picked else {
            return;
        };
        if value == current {
            return;
        }
        if current == "COMPONENT" {
            self.request_component_to_frame();
            return;
        }
        let Some(ty) = LayerType::parse(value) else {
            return;
        };
        let result = {
            let mut app = app.borrow_mut();
            let _measurer = app.render.font_host().map(|host| host.install());
            let App {
                document, editor, ..
            } = &mut *app;
            editor.convert_layer_type(document.graph_mut(), &id, ty)
        };
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    /// `requestComponentToFrame` for the selected component: opens the question, or does nothing
    /// for a layer that cannot become a frame. Returns whether it asked.
    pub(super) fn request_component_to_frame(&mut self) -> bool {
        let Some(app) = self.app() else { return false };
        let asked = {
            let app = app.borrow();
            let graph = app.document.graph();
            match app.editor.state.selected_ids.first() {
                Some(id) if app.editor.can_convert_to_frame(graph, id) => {
                    Some((id.clone(), app.editor.component_instance_count(graph, id)))
                }
                _ => None,
            }
        };
        let Some((id, count)) = asked else {
            return false;
        };
        if let Some(window) = self.window() {
            window
                .global::<U9P2>()
                .set_to_frame_description(if count > 0 {
                    fill_slots(
                        tr(
                            "panels",
                            "convertToFrameInstancesDescription",
                            "The main component becomes a frame, and its instances are detached into frames that keep their look. Instances: {count}.",
                        ),
                        &[("count", &count.to_string())],
                    )
                    .into()
                } else {
                    tr("panels", "convertToFrameDescription", "The main component becomes a frame. It has no instances to detach.").into()
                });
        }
        self.u9p2.borrow_mut().to_frame = Some(id);
        self.refresh_u9p2();
        true
    }

    fn frame_dialog_cancel(&mut self) {
        self.u9p2.borrow_mut().to_frame = None;
        self.refresh_u9p2();
        self.focus_canvas();
    }

    fn frame_dialog_confirm(&mut self) {
        let target = self.u9p2.borrow_mut().to_frame.take();
        self.refresh_u9p2();
        self.focus_canvas();
        let (Some(id), Some(app)) = (target, self.app()) else {
            return;
        };
        let result = {
            let mut app = app.borrow_mut();
            let _measurer = app.render.font_host().map(|host| host.install());
            let App {
                document, editor, ..
            } = &mut *app;
            editor.convert_component_to_frame(document.graph_mut(), &id)
        };
        if let Err(error) = result {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    /// Escape closes the question, then the menu.
    pub(super) fn escape_u9p2_overlay(&mut self) -> bool {
        let (asking, open) = {
            let state = self.u9p2.borrow();
            (state.to_frame.is_some(), state.layer_type_open)
        };
        if asking {
            self.frame_dialog_cancel();
        } else if open {
            self.layer_type_close();
        }
        asking || open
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
    let ui = window.global::<U9P2>();
    ui.on_layer_type_toggle({
        let with = with.clone();
        move |x, y| with(&|s| s.layer_type_toggle(x, y))
    });
    ui.on_layer_type_close({
        let with = with.clone();
        move || with(&|s| s.layer_type_close())
    });
    ui.on_layer_type_pick({
        let with = with.clone();
        move |value| with(&|s| s.layer_type_pick(&value))
    });
    ui.on_to_frame_cancel({
        let with = with.clone();
        move || with(&|s| s.frame_dialog_cancel())
    });
    ui.on_to_frame_confirm(move || with(&|s| s.frame_dialog_confirm()));
}
