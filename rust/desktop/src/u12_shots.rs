//! `--shot` states of slice U12, over the scenes of the TS reference shots: the shared controls
//! under a real pointer.

use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::{MainWindow, Panels, shell};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

fn at(x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new(x, y)
}

fn wait(ms: u64) {
    mock_elapsed_time(Duration::from_millis(ms));
}

struct Pointer<'a>(&'a MainWindow);

impl Pointer<'_> {
    fn to(&self, x: f32, y: f32) {
        self.0
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: at(x, y) });
        wait(10);
    }

    fn press(&self, x: f32, y: f32) {
        self.0.window().dispatch_event(WindowEvent::PointerPressed {
            position: at(x, y),
            button: PointerEventButton::Left,
        });
        wait(10);
    }

    fn release(&self, x: f32, y: f32) {
        self.0
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: at(x, y),
                button: PointerEventButton::Left,
            });
        wait(10);
    }

    /// The boxes of the controls with this label: left, top, width, height.
    fn boxes(&self, label: &str) -> Vec<(f32, f32, f32, f32)> {
        ElementHandle::find_by_accessible_label(self.0, label)
            .map(|found| {
                let (at, size) = (found.absolute_position(), found.size());
                (at.x, at.y, size.width, size.height)
            })
            .filter(|found| found.2 > 0.0)
            .collect()
    }

    fn one(&self, label: &str) -> Result<(f32, f32, f32, f32), String> {
        self.boxes(label)
            .first()
            .copied()
            .ok_or_else(|| format!("no control labelled {label:?}"))
    }

    /// Scrolls the Design panel until `count` controls with this label show.
    fn scroll_to(&self, label: &str, count: usize) -> Result<(), String> {
        let panels = self.0.global::<Panels>();
        for page in 0_u8..40 {
            panels.set_design_scroll(-60.0 * f32::from(page));
            wait(20);
            if self.boxes(label).len() == count {
                return Ok(());
            }
        }
        Err(format!("no {count} controls labelled {label:?}"))
    }

    fn rest_on(&self, label: &str) -> Result<(), String> {
        let (x, y, width, height) = self.one(label)?;
        self.to(x + width / 2.0, y + height / 2.0);
        wait(900);
        Ok(())
    }
}

type Bounds = (f64, f64, f64, f64);

pub fn show(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    panels.set_open(true);
    let layers: &[(&str, Bounds)] = match name {
        "tip-rail-shortcut" | "tip-right-edge" => &[],
        "field-mixed" => &[
            ("A", (220.0, 160.0, 120.0, 80.0)),
            ("B", (420.0, 320.0, 200.0, 140.0)),
        ],
        _ => &[("Card", (260.0, 160.0, 160.0, 100.0))],
    };
    if !layers.is_empty() {
        let mut ids = Vec::new();
        {
            let mut app = app.borrow_mut();
            let page = app.page_id.clone();
            for (name, (x, y, width, height)) in layers {
                ids.push(app.document.graph_mut().create_node(
                    "RECTANGLE",
                    &page,
                    &NodePatch(vec![
                        NodeField::Name(Slot::Value(JsString::from(*name))),
                        NodeField::X(Slot::Value(*x)),
                        NodeField::Y(Slot::Value(*y)),
                        NodeField::Width(Slot::Value(*width)),
                        NodeField::Height(Slot::Value(*height)),
                    ]),
                )?);
            }
            app.editor.set_selected_ids(ids);
            app.dirty = true;
        }
        panels.invoke_choose_view("design".into());
        shell.borrow_mut().refresh_panels(true);
        panels.invoke_action("fill-add".into());
        panels.invoke_field("fill-hex:0".into(), "D9D9D9".into());
        wait(50);
    }
    let pointer = Pointer(&window);
    match name {
        "tip-rail-shortcut" => pointer.rest_on("Rectangle")?,
        "tip-panel-plain" => pointer.rest_on("Flip horizontal")?,
        "tip-right-edge" => pointer.rest_on("Settings")?,
        "tip-bottom-edge" => {
            // `scrollIntoView({ block: 'end' })`.
            pointer.scroll_to("Add export", 1)?;
            let (_, y, _, height) = pointer.one("Add export")?;
            let bottom = window.window().size().height as f32 / window.window().scale_factor();
            panels.set_design_scroll(panels.get_design_scroll() + bottom - 10.0 - y - height);
            wait(50);
            pointer.rest_on("Add export")?;
        }
        "field-rest" | "field-mixed" => {}
        "field-hover" | "field-scrub" | "field-focus" => {
            let (x, y, _, height) = pointer.one("Width")?;
            let y = y + height / 2.0;
            pointer.to(x + 60.0, y);
            if name != "field-hover" {
                pointer.press(x + 60.0, y);
            }
            if name == "field-focus" {
                pointer.release(x + 60.0, y);
                pointer.to(700.0, 500.0);
            }
            if name == "field-scrub" {
                for step in 1_u8..=10 {
                    pointer.to(x + 60.0 + f32::from(step) * 4.0, y);
                }
            }
            // The hover's own tooltip is open in the reference.
            wait(900);
        }
        "row-drag" => {
            for (index, hex) in ["F24D33", "3399F2", "33CC66"].iter().enumerate() {
                if index > 0 {
                    panels.invoke_action("fill-add".into());
                }
                panels.invoke_field(
                    SharedString::from(format!("fill-hex:{index}")),
                    (*hex).into(),
                );
            }
            wait(50);
            pointer.scroll_to("Remove fill", 3)?;
            // The reference has the height field 22px under the tabs.
            panels.set_design_scroll(-444.0);
            wait(50);
            let rows = pointer.boxes("Remove fill");
            let (Some(from), Some(to)) = (rows.first(), rows.get(2)) else {
                return Err("no fill rows".to_owned());
            };
            let (x, y) = (from.0 - 60.0, from.1 + from.3 / 2.0);
            pointer.to(x, y);
            pointer.press(x, y);
            for step in 1_u8..=4 {
                pointer.to(x, y + f32::from(step) * 5.0);
            }
            pointer.to(x, to.1 + 48.0);
            pointer.to(x + 1.0, to.1 + 48.0);
            wait(50);
        }
        "sidebar-min" | "sidebar-max" => {
            let (x, _, width, _) = pointer.one("Resize sidebar")?;
            let x = x + width / 2.0;
            pointer.to(x, 400.0);
            pointer.press(x, 400.0);
            pointer.to(if name == "sidebar-min" { 190.0 } else { 700.0 }, 400.0);
            wait(400);
        }
        other => return Err(format!("unknown shot state u12-{other}")),
    }
    Ok(())
}
