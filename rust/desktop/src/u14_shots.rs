//! `--shot` states of slice U14, the TS reference shots' names and scenes: the component
//! controls of the Design panel, opened by real pointer and key events.

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, mock_elapsed_time};
use pairdraw_desktop::{MainWindow, Panels, shell};
use scene_graph::types::JsString;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition};

use crate::u14_scene::Scene;

fn wait(ms: u64) {
    mock_elapsed_time(Duration::from_millis(ms));
}

struct Pointer<'a>(&'a MainWindow);

impl Pointer<'_> {
    fn to(&self, x: f32, y: f32) {
        self.0.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        wait(10);
    }

    fn click_at(&self, x: f32, y: f32) {
        self.to(x, y);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        self.0
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        wait(10);
        self.0
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        wait(60);
    }

    /// The first control with this label, or whose label starts with it: its left, top, width
    /// and height.
    fn find(&self, label: &str) -> Option<(f32, f32, f32, f32)> {
        let window = self.0;
        let mut found = pairdraw_desktop::shot_labels::labelled(window, label);
        found
            .find(|element| {
                element.size().width > 0.0
                    && !matches!(
                        element.accessible_role(),
                        None | Some(AccessibleRole::None | AccessibleRole::Text)
                    )
            })
            .map(|element| {
                let (at, size) = (element.absolute_position(), element.size());
                (at.x, at.y, size.width, size.height)
            })
    }

    /// Scrolls the Design panel until the control shows, near its top.
    fn reach(&self, label: &str) -> Result<(f32, f32, f32, f32), String> {
        let panels = self.0.global::<Panels>();
        for page in 0_u8..60 {
            if let Some(found) = self.find(label).filter(|found| found.1 < 600.0) {
                return Ok(found);
            }
            panels.set_design_scroll(-40.0 * f32::from(page));
            wait(20);
        }
        Err(format!("no control labelled {label:?}"))
    }

    fn click(&self, label: &str) -> Result<(), String> {
        let (x, y, width, height) = self.reach(label)?;
        self.click_at(x + width / 2.0, y + height / 2.0);
        Ok(())
    }

    fn type_text(&self, text: &str) {
        for letter in text.chars() {
            let text: slint::SharedString = letter.into();
            let window = self.0.window();
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(WindowEvent::KeyReleased { text });
        }
        wait(20);
    }

    /// Picks from what just opened, which is not in the panel.
    fn choose(&self, label: &str) -> Result<(), String> {
        let (x, y, width, height) = self
            .find(label)
            .ok_or_else(|| format!("no choice labelled {label:?}"))?;
        self.click_at(x + width / 2.0, y + height / 2.0);
        Ok(())
    }
}

/// The layer a state is about.
fn picked(name: &str) -> &'static str {
    match name {
        "instance-properties" | "instance-overridden" | "override-marker" | "swap-picker" => {
            "Button copy"
        }
        "variant-instance" | "variant-select-open" => "Chip copy",
        "exposed-nested" | "slot-rows" | "slot-add-popover" | "slot-menu" | "slot-limits" => {
            "Card copy"
        }
        "expose-popover" | "slot-authoring" | "slot-settings" => "Card",
        "set-rows" | "value-list" | "variant-conflict" => "Chip",
        "variant-component" => "Type=Primary, Size=Small",
        "link-menu" => "Spare",
        "bound-row" => "Label",
        name if name.starts_with("behaviour-button") => "Button",
        name if name.starts_with("behaviour-") => "Switch",
        _ => "Button",
    }
}

fn build(name: &str) -> Result<(), String> {
    let app = pairdraw_desktop::headless_app().ok_or("no app")?;
    let mut app = app.borrow_mut();
    let mut scene = if name.starts_with("behaviour-") {
        Scene::behaviours(&mut app)?
    } else {
        Scene::components(&mut app)?
    };
    if name.starts_with("slot-") || name == "exposed-nested" {
        scene.slot(name == "exposed-nested")?;
    }
    if name == "variant-conflict" {
        scene.update(
            "Type=Primary, Size=Large",
            r#""name":"Type=Primary, Size=Small","componentPropertyValues":{"Type":"Primary","Size":"Small"}"#,
        )?;
    }
    let of = scene.id(picked(name))?;
    scene.app.editor.set_selected_ids(vec![of.clone()]);
    scene.app.dirty = true;
    let star = scene.id("Icon Star").ok();
    let pairdraw_desktop::App {
        document, editor, ..
    } = scene.app;
    let graph = document.graph_mut();
    if matches!(name, "instance-overridden" | "override-marker") {
        let text = |text: &str| JsString::from(text);
        editor.set_instance_component_property(graph, &of, &text("1:1"), &text("Save changes"))?;
        editor.set_instance_component_property(graph, &of, &text("1:2"), &text("false"))?;
        let patch = scene_graph::types::decode_node_patch(r#"{"opacity":0.8}"#)?;
        editor.update_node_with_undo(graph, &of, &patch, text("Opacity"))?;
    }
    if name == "slot-limits" {
        let instance = graph.node(&of).cloned().ok_or("no instance")?;
        let frame = graph
            .instance_slot_frames(&instance)
            .first()
            .cloned()
            .ok_or("no slot")?;
        for _ in 0..3 {
            editor.add_instance_to_slot(graph, &frame, star.as_ref().ok_or("no star")?)?;
        }
        editor.set_selected_ids(vec![of]);
    }
    Ok(())
}

pub fn show(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    let window = pairdraw_desktop::headless_window().ok_or("no window")?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    panels.set_open(true);
    build(name)?;
    panels.invoke_choose_view("design".into());
    shell.borrow_mut().refresh_panels(true);
    wait(50);
    let pointer = Pointer(&window);
    // Each state's section at the top of the panel, as `scrollIntoView({ block: 'start' })`.
    let section = match name {
        "instance-properties" | "instance-overridden" | "swap-picker" => "Component properties",
        "exposed-nested" | "slot-rows" | "slot-add-popover" | "slot-menu" | "slot-limits" => {
            "Component properties"
        }
        "variant-instance" | "variant-select-open" => "Variants",
        "slot-authoring" | "slot-settings" => "Slots",
        "override-marker" | "variant-component" | "link-menu" | "bound-row" => "",
        name if name.starts_with("behaviour-") => "Behaviour",
        _ => "Properties",
    };
    if !section.is_empty() {
        pointer.top(section)?;
    }
    match name {
        "override-marker" => {
            let (x, y, width, height) = pointer.reach("Reset override")?;
            pointer.to(x + width / 2.0, y + height / 2.0);
            wait(900);
        }
        "swap-picker" => pointer.click("Icon")?,
        "variant-select-open" => pointer.click("Type")?,
        "slot-add-popover" => pointer.click("Add instances")?,
        "slot-menu" => pointer.click("Content actions")?,
        "slot-limits" => pointer.click("2 limits")?,
        "component-add-menu" => pointer.click("Create property…")?,
        "component-text-popover" => pointer.click("Caption· Button")?,
        "component-swap-popover" => pointer.click("Icon· Icon Star")?,
        "expose-popover" => {
            pointer.click("Create property…")?;
            pointer.choose("Nested instances…")?;
        }
        "slot-settings" => pointer.click("Slot settings")?,
        "value-list" => pointer.click("Type· Primary, Secondary")?,
        "link-menu" => {
            pointer.click("More actions")?;
            pointer.choose("Apply variable/property")?;
        }
        "behaviour-add" => pointer.click("Add behaviour")?,
        "behaviour-switch"
        | "behaviour-slider"
        | "behaviour-tabs"
        | "behaviour-button-states"
        | "behaviour-switch-mapped"
        | "behaviour-button-mapped" => {
            let kind = match name {
                "behaviour-slider" => "Slider",
                "behaviour-tabs" => "Tabs",
                name if name.starts_with("behaviour-switch") => "Switch",
                _ => "Button",
            };
            pointer.click("Add behaviour")?;
            pointer.type_text(kind);
            pointer.choose(kind)?;
            if name == "behaviour-switch-mapped" {
                pointer.click("Checked")?;
                pointer.choose("State")?;
            }
            if name == "behaviour-button-mapped" {
                pointer.click("States")?;
                pointer.choose("Interaction")?;
            }
        }
        _ => {}
    }
    if !matches!(name, "override-marker") {
        pointer.to(900.0, 700.0);
    }
    wait(400);
    Ok(())
}

impl Pointer<'_> {
    /// Puts a section's heading at the top of the panel.
    fn top(&self, heading: &str) -> Result<(), String> {
        let panels = self.0.global::<Panels>();
        self.reach(heading)?;
        let window = self.0;
        let y = pairdraw_desktop::shot_labels::labelled(window, heading)
            .filter(|element| element.size().width > 0.0)
            .map(|element| element.absolute_position().y)
            .fold(0.0_f32, f32::max);
        // The panel's own top, under its tabs.
        panels.set_design_scroll((panels.get_design_scroll() - (y - 124.0)).min(0.0));
        wait(50);
        Ok(())
    }
}
