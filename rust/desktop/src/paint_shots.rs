//! `--shot` states of the paint pickers and shared styles (`u13-…`), over the scenes of the TS
//! reference shots.

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle};
use pairdraw_desktop::{MainWindow, Paint, Panels, Props, render, shell};
use scene_graph::types::{JsString, decode_node_patch};
use slint::platform::WindowEvent;
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

const ORANGE: &str = r#""fills":[{"type":"SOLID","color":{"r":1,"g":0.36,"b":0.18,"a":1},"opacity":1,"visible":true}]"#;
const BLUE: &str = r#""fills":[{"type":"SOLID","color":{"r":0.1,"g":0.45,"b":0.9,"a":1},"opacity":1,"visible":true}]"#;

fn add(kind: &str, name: &str, bounds: [f64; 4], rest: &str) -> Result<JsString, String> {
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    let mut app = app.borrow_mut();
    let [x, y, width, height] = bounds;
    let patch = decode_node_patch(&format!(
        r#"{{"name":"{name}","x":{x},"y":{y},"width":{width},"height":{height},{rest}}}"#
    ))?;
    let page = app.page_id.clone();
    app.dirty = true;
    app.document.graph_mut().create_node(kind, &page, &patch)
}

struct Stage {
    window: Rc<MainWindow>,
    shell: Rc<RefCell<shell::Shell>>,
}

impl Stage {
    fn part(&self, label: &str, role: Role, nth: usize) -> Result<ElementHandle, String> {
        let find = || {
            pairdraw_desktop::shot_labels::labelled(&self.window, label)
                .filter(|el| el.accessible_role() == Some(role))
                .nth(nth)
        };
        if let Some(element) = find() {
            return Ok(element);
        }
        // Only what is scrolled into view is found: look down the design panel, and centre the
        // control there as a browser does.
        let panels = self.window.global::<Panels>();
        for step in 0..20u8 {
            panels.set_design_scroll(-80.0 * f32::from(step));
            if let Some(element) = find() {
                self.center(&element);
                return Ok(find().unwrap_or(element));
            }
        }
        Err(format!("no {role:?} named {label}"))
    }

    fn click(&self, label: &str, role: Role, nth: usize) -> Result<(), String> {
        self.part(label, role, nth)?
            .invoke_accessible_default_action();
        Ok(())
    }

    fn button(&self, label: &str) -> Result<(), String> {
        self.click(label, Role::Button, 0)
    }

    /// Takes an entry of the properties' "..." menu.
    fn more(&self, entry: &str) -> Result<(), String> {
        self.button("More actions")?;
        self.click(entry, Role::ListItem, 0)
    }

    /// Opens a select and takes one of its options.
    fn choose(&self, menu: &str, option: &str) -> Result<(), String> {
        self.click(menu, Role::Combobox, 0)?;
        let panels = self.window.global::<Panels>();
        let said = pairdraw_desktop::shot_labels::said(&self.window, option);
        let index = panels
            .get_menu_items()
            .iter()
            .position(|item| said.contains(&item.to_string()))
            .and_then(|index| i32::try_from(index).ok())
            .ok_or_else(|| format!("no option {option}"))?;
        panels.invoke_menu_pick(index);
        Ok(())
    }

    /// `scrollIntoView({ block: 'center' })` in the design panel.
    fn center(&self, element: &ElementHandle) {
        let middle = element.absolute_position().y + element.size().height / 2.0;
        let size = self
            .window
            .window()
            .size()
            .to_logical(self.window.window().scale_factor());
        self.window
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(size.width - 40.0, 400.0),
                delta_x: 0.0,
                delta_y: size.height / 2.0 + 20.0 - middle,
            });
    }

    fn select(&self, ids: Vec<JsString>) -> Result<(), String> {
        let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
        app.borrow_mut().editor.set_selected_ids(ids);
        self.shell.borrow_mut().refresh_panels(true);
        // The panel's rows exist once they are laid out.
        pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;
        Ok(())
    }

    fn card(&self, rest: &str) -> Result<JsString, String> {
        let id = add("RECTANGLE", "Card", [520.0, 220.0, 280.0, 180.0], rest)?;
        self.select(vec![id.clone()])?;
        Ok(id)
    }

    fn gradient(&self, kind: &str, stops: usize) -> Result<(), String> {
        self.button("Linear")?;
        if kind != "Linear" {
            self.choose("Gradient type", kind)?;
        }
        for _ in 2..stops {
            self.button("Add stop")?;
        }
        self.click("Select gradient stop", Role::Button, 1)
    }

    fn image(&self, mode: Option<&str>) -> Result<(), String> {
        let id = self.card(ORANGE)?;
        if let Some(mode) = mode {
            let bytes = photo()?;
            let hash = sg_images::compute_image_hash(&bytes);
            let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
            {
                let mut app = app.borrow_mut();
                let graph = app.document.graph_mut();
                graph.set_image(JsString::from(hash.as_str()), bytes);
                graph.update_node(
                    &id,
                    decode_node_patch(&format!(
                        r#"{{"fills":[{{"type":"IMAGE","imageHash":"{hash}","imageScaleMode":"{mode}","color":{{"r":0,"g":0,"b":0,"a":0}},"opacity":1,"visible":true}}]}}"#
                    ))?,
                )?;
                app.dirty = true;
            }
            self.select(vec![id])?;
        }
        self.button("Fill")?;
        if mode.is_none() {
            self.button("Image")?;
        }
        Ok(())
    }

    fn effect(&self, kind: &str, noise: Option<&str>) -> Result<(), String> {
        self.card(ORANGE)?;
        self.button("Add effect")?;
        self.button("Expand effect settings")?;
        if kind != "Drop shadow" {
            self.choose("Effect type", kind)?;
        }
        if let Some(noise) = noise {
            self.button(noise)?;
        }
        pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;
        // The settings start under the row; their middle depends on the kind.
        let row = self.part("Collapse effect settings", Role::Button, 0)?;
        let last = match (kind, noise) {
            ("Drop shadow" | "Inner shadow", _) => self.part("Spread", Role::Spinbox, 0)?,
            ("Noise", Some("Multi")) => self.part("Density", Role::Spinbox, 0)?,
            ("Noise", _) => self.part("Noise size", Role::Spinbox, 1)?,
            ("Texture", _) => self.part("Size", Role::Spinbox, 1)?,
            _ => row,
        };
        self.center(&last);
        Ok(())
    }

    fn selection_colors(&self) -> Result<(), String> {
        let a = add("RECTANGLE", "A", [420.0, 180.0, 160.0, 100.0], ORANGE)?;
        let b = add("RECTANGLE", "B", [640.0, 320.0, 160.0, 100.0], BLUE)?;
        self.select(vec![a, b])?;
        // The part shows once it is ticked in the properties' "..." menu.
        if !self.window.global::<Props>().get_colours() {
            self.shell.borrow_mut().toggle_part("colours");
        }
        pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;
        self.center(&self.part("Selection colors", Role::Button, 0)?);
        Ok(())
    }

    fn text_style(&self) -> Result<(), String> {
        let title = add(
            "TEXT",
            "Title",
            [520.0, 220.0, 280.0, 40.0],
            r#""text":"Read the docs","fontSize":32"#,
        )?;
        self.select(vec![title.clone()])?;
        let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
        {
            let app = &mut *app.borrow_mut();
            app.editor.create_style_from_selection(
                app.document.graph_mut(),
                "text",
                &JsString::from("Heading"),
            )?;
        }
        self.select(vec![title])
    }
}

/// The reference shots' picture: a blue to green gradient with a yellow disc.
fn photo() -> Result<Vec<u8>, String> {
    let (width, height) = (400u32, 200u32);
    let (from, to) = ([34.0, 102.0, 238.0], [34.0, 204.0, 136.0]);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if (px - 100.0).hypot(py - 100.0) < 60.0 {
                pixels.extend([255, 221, 51, 255]);
                continue;
            }
            let t = (px * 400.0 + py * 200.0) / (400.0 * 400.0 + 200.0 * 200.0);
            for channel in 0..3 {
                let (a, b): (f64, f64) = (from[channel], to[channel]);
                pixels.push((a + (b - a) * t).round() as u8);
            }
            pixels.push(255);
        }
    }
    render::encode_rgba_png(&pixels, width, height)
}

pub fn show(shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<(), String> {
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    panels.set_open(true);
    panels.invoke_choose_view("design".into());
    let paint = window.global::<Paint>();
    let stage = Stage {
        window: Rc::clone(&window),
        shell: Rc::clone(shell),
    };
    match name {
        "gradient-type-menu" => {
            stage.card(ORANGE)?;
            stage.button("Fill")?;
            stage.gradient("Linear", 2)?;
            stage.click("Gradient type", Role::Combobox, 0)?;
        }
        "stroke-gradient" => {
            stage.card(&format!(
                r#"{ORANGE},"strokes":[{{"type":"SOLID","color":{{"r":0,"g":0,"b":0,"a":1}},"weight":12,"opacity":1,"visible":true,"align":"CENTER"}}]"#
            ))?;
            stage.button("Stroke")?;
            stage.gradient("Linear", 2)?;
        }
        "image-upload" => stage.image(None)?,
        "image-set" => stage.image(Some("FILL"))?,
        "image-tile" => stage.image(Some("TILE"))?,
        "image-url" | "image-error" => {
            stage.image(None)?;
            let field = stage.part("Image URL", Role::TextInput, 0)?;
            if name == "image-url" {
                field.set_accessible_value("https://example.com/photo.png");
            } else {
                field.set_accessible_value("not an address");
                stage.shell.borrow_mut().set_media_sync(true);
                paint.invoke_image_load("not an address".into());
            }
        }
        "mesh" | "mesh-3x3" => {
            stage.card(ORANGE)?;
            stage.button("Fill")?;
            stage.button("Mesh")?;
            if name == "mesh-3x3" {
                panels.invoke_field("paint-mesh-columns".into(), "2".into());
                panels.invoke_field("paint-mesh-rows".into(), "2".into());
                stage.button("Mesh point 5")?;
            }
        }
        "effect-drop-shadow" => stage.effect("Drop shadow", None)?,
        "effect-inner-shadow" => stage.effect("Inner shadow", None)?,
        "effect-layer-blur" => stage.effect("Layer blur", None)?,
        "effect-background-blur" => stage.effect("Background blur", None)?,
        "effect-foreground-blur" => stage.effect("Foreground blur", None)?,
        "effect-noise-mono" => stage.effect("Noise", None)?,
        "effect-noise-duo" => stage.effect("Noise", Some("Duo"))?,
        "effect-noise-multi" => stage.effect("Noise", Some("Multi"))?,
        "effect-texture" => stage.effect("Texture", None)?,
        "selection-colors" => stage.selection_colors()?,
        "selection-colors-picker" => {
            stage.selection_colors()?;
            pairdraw_desktop::snapshot_headless_with_overlays(1.0)?;
            stage.button("Selection colors")?;
        }
        "style-fill-name" => {
            stage.card(ORANGE)?;
            stage.more("Save fill as a style")?;
            stage
                .part("Style name", Role::TextInput, 0)?
                .set_accessible_value("Brand orange");
        }
        "style-fill-list" => {
            stage.card(ORANGE)?;
            stage.more("Save fill as a style")?;
            panels.invoke_field("style-create-name".into(), "Brand orange".into());
            stage.click("Fill style", Role::Combobox, 0)?;
        }
        "style-text-list" => {
            stage.text_style()?;
            stage.click("Text style", Role::Combobox, 0)?;
        }
        "style-definition" => {
            stage.text_style()?;
            stage.button("Edit style")?;
        }
        "wide-gamut" => {
            stage.card(ORANGE)?;
            let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
            app.borrow_mut().document.graph_mut().document_color_space =
                JsString::from("display-p3");
            shell.borrow_mut().refresh_panels(true);
            stage.button("Fill")?;
            stage.choose("Color model", "OkHCL")?;
        }
        "color-hsl" | "color-hsb" => {
            stage.card(ORANGE)?;
            stage.button("Fill")?;
            stage.choose("Color model", &name[6..].to_uppercase())?;
        }
        "stroke-dash" => {
            stage.card(&format!(
                r#"{ORANGE},"strokes":[{{"type":"SOLID","color":{{"r":0,"g":0,"b":0,"a":1}},"weight":4,"opacity":1,"visible":true,"align":"CENTER"}}]"#
            ))?;
            stage.more("Stroke settings")?;
            stage.click("Dashed stroke", Role::Switch, 0)?;
        }
        other => {
            // `linear-2` … `diamond-4`.
            let (kind, stops) = other
                .split_once('-')
                .ok_or_else(|| format!("unknown shot state u13-{other}"))?;
            let kind = ["Linear", "Radial", "Angular", "Diamond"]
                .into_iter()
                .find(|known| known.eq_ignore_ascii_case(kind))
                .ok_or_else(|| format!("unknown shot state u13-{other}"))?;
            stage.card(ORANGE)?;
            stage.button("Fill")?;
            stage.gradient(kind, stops.parse().unwrap_or(2))?;
        }
    }
    Ok(())
}
