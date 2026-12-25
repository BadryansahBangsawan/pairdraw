//! The Variables dialog driven as a person drives it, over the documents of the TS reference
//! shots: the `--shot u15-*` states, and the pointer and key steps `tests/variables.rs` shares.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementRoot as _};
use pairdraw_desktop::shell::{QueuedFilePicker, Shell};
use pairdraw_desktop::{App, MainWindow, Panels, U4, Vars};
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue};
use scene_graph::types::{Color, Field, JsString, NodeField, NodePatch, Slot};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition};

pub const TOKENS: &str = r##"{
  "color": { "$type": "color", "brand": { "$value": "#ff5b2e" }, "ink": { "$value": "#17171c" }, "link": { "$value": "{color.brand}" }, "gone": { "$value": "{color.missing}" } },
  "space": { "$type": "dimension", "small": { "$value": { "value": 4, "unit": "px" } }, "fluid": { "$value": { "value": 2, "unit": "em" } } },
  "motion": { "ease": { "$type": "cubicBezier", "$value": [0.2, 0, 0, 1] } },
  "card": { "$type": "shadow", "$value": { "color": "#00000040", "offsetX": "0px", "offsetY": "4px", "blur": "8px", "spread": "0px" } }
}"##;

pub const STYLESHEET: &str =
    ":root {\n  --brand: #ff5b2e;\n  --gap: 1rem;\n}\n.dark {\n  --brand: #ffffff;\n}\n";

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn rgb(r: f64, g: f64, b: f64) -> VarValue {
    VarValue::Color(Color { r, g, b, a: 1.0 })
}

/// The document of the reference shots: `Theme`, and with `several` two more collections.
pub fn seed(app: &mut App, modes: bool, several: bool) -> Result<(), String> {
    let App {
        document, editor, ..
    } = app;
    let graph = document.graph_mut();
    let mut collection = |graph: &mut _, id: &str, name: &str, modes: &[&str]| {
        editor.add_collection(
            graph,
            Collection {
                id: js(id),
                name: js(name),
                modes: modes
                    .iter()
                    .enumerate()
                    .map(|(at, name)| Mode {
                        mode_id: js(&format!("{id}-m{at}")),
                        name: js(name),
                        condition: Field::Absent,
                        sort_position: Field::Absent,
                    })
                    .collect(),
                default_mode_id: js(&format!("{id}-m0")),
                variable_ids: Vec::new(),
                deleted: Field::Absent,
                rest: Vec::new(),
            },
        )
    };
    let names: &[&str] = if modes {
        &["Light", "Dark"]
    } else {
        &["Mode 1"]
    };
    collection(graph, "col:theme", "Theme", names)?;
    if several {
        collection(graph, "col:brand", "Brand primitives", &["Mode 1"])?;
        collection(graph, "col:size", "Sizes", &["Mode 1"])?;
    }
    let mut variable = |col: &str, name: &str, type_, values: [VarValue; 2]| {
        let id = graph.create_variable(js(name), type_, js(col), Some(values[0].clone()))?;
        if modes && col == "col:theme" {
            editor.update_variable_value(
                graph,
                &id,
                &js("col:theme-m1"),
                values[1].clone(),
                None,
            )?;
        }
        Ok::<_, String>(id)
    };
    use VarType::{Boolean, Color as Paint, Float, String as Text};
    let theme = "col:theme";
    let brand = variable(
        theme,
        "color/brand",
        Paint,
        [rgb(1.0, 0.36, 0.18), rgb(1.0, 0.52, 0.41)],
    )?;
    variable(
        theme,
        "color/surface",
        Paint,
        [rgb(1.0, 1.0, 1.0), rgb(0.1, 0.1, 0.12)],
    )?;
    let alias = VarValue::Alias(brand);
    variable(theme, "color/link", Paint, [alias.clone(), alias])?;
    variable(
        theme,
        "space/gap",
        Float,
        [VarValue::Num(8.0), VarValue::Num(12.0)],
    )?;
    let double = variable(
        theme,
        "space/gap-double",
        Float,
        [VarValue::Num(0.0), VarValue::Num(0.0)],
    )?;
    let label = VarValue::Str(js("Sign in"));
    variable(theme, "label", Text, [label.clone(), label])?;
    variable(
        theme,
        "rounded",
        Boolean,
        [VarValue::Bool(true), VarValue::Bool(false)],
    )?;
    if several {
        let orange = rgb(1.0, 0.36, 0.18);
        variable("col:brand", "orange-500", Paint, [orange.clone(), orange])?;
        let width = VarValue::Num(240.0);
        variable("col:size", "card-width", Float, [width.clone(), width])?;
    }
    for at in 0..names.len() {
        let mode = js(&format!("col:theme-m{at}"));
        let source: Vec<u16> = "{space/gap} * 2".encode_utf16().collect();
        let (value, _) = graph.parse_variable_formula(&double, &mode, &source)?;
        editor.update_variable_value(graph, &double, &mode, value, None)?;
    }
    editor.undo.clear();
    Ok(())
}

/// The window under a person's hands.
pub struct Hands {
    pub window: Rc<MainWindow>,
    pub shell: Rc<RefCell<Shell>>,
}

impl Hands {
    pub fn vars(&self) -> Vars<'_> {
        self.window.global::<Vars>()
    }

    pub fn find(&self, role: AccessibleRole, label: &str) -> Option<ElementHandle> {
        pairdraw_desktop::shot_labels::labelled(&self.window, label)
            .filter(|el| el.accessible_role() == Some(role))
            .find(|el| el.size().width > 0.0 && el.size().height > 0.0)
    }

    /// Every shown label of a role that starts with `prefix`.
    pub fn labels(&self, role: AccessibleRole, prefix: &str) -> Vec<String> {
        self.window
            .root_element()
            .query_descendants()
            .match_accessible_role(role)
            .find_all()
            .iter()
            .filter_map(|el| el.accessible_label().map(|label| label.to_string()))
            .filter(|label| label.starts_with(prefix))
            .collect()
    }

    /// Turns the wheel over the dialog's inspector, or over the side panel while it is closed.
    fn wheel(&self, delta_y: f32) {
        let x = if self.vars().get_open() {
            1000.0
        } else {
            self.window.get_canvas_width() - 140.0
        };
        let position = LogicalPosition::new(x, 300.0);
        self.send(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
    }

    /// An element, scrolled to when it is out of view there.
    fn scrolled_to(&self, role: AccessibleRole, label: &str) -> Option<ElementHandle> {
        if let Some(el) = self.find(role, label) {
            return Some(el);
        }
        self.wheel(5000.0);
        for _ in 0..12 {
            if let Some(el) = self.find(role, label) {
                // Bring it off the edge, where only a part shows.
                self.wheel(-60.0);
                return self.find(role, label).or(Some(el));
            }
            self.wheel(-120.0);
        }
        None
    }

    pub fn at(&self, role: AccessibleRole, label: &str) -> Result<LogicalPosition, String> {
        let el = self
            .scrolled_to(role, label)
            .ok_or_else(|| format!("no {role:?} named {label:?} in {:?}", self.labels(role, "")))?;
        let (at, size) = (el.absolute_position(), el.size());
        Ok(LogicalPosition::new(
            at.x + size.width / 2.0,
            at.y + size.height / 2.0,
        ))
    }

    pub fn send(&self, event: WindowEvent) {
        self.window.window().dispatch_event(event);
    }

    pub fn move_to(&self, position: LogicalPosition) {
        self.send(WindowEvent::PointerMoved { position });
    }

    pub fn press_at(&self, position: LogicalPosition, button: PointerEventButton) {
        self.move_to(position);
        self.send(WindowEvent::PointerPressed { position, button });
    }

    pub fn release_at(&self, position: LogicalPosition, button: PointerEventButton) {
        self.send(WindowEvent::PointerReleased { position, button });
    }

    pub fn click_at(&self, position: LogicalPosition) {
        // Two clicks of a test are never one double click.
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
        self.press_at(position, PointerEventButton::Left);
        self.release_at(position, PointerEventButton::Left);
    }

    pub fn double_click_at(&self, position: LogicalPosition) {
        self.click_at(position);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
        self.press_at(position, PointerEventButton::Left);
        self.release_at(position, PointerEventButton::Left);
    }

    pub fn click(&self, role: AccessibleRole, label: &str) -> Result<(), String> {
        self.click_at(self.at(role, label)?);
        Ok(())
    }

    pub fn button(&self, label: &str) -> Result<(), String> {
        self.click(AccessibleRole::Button, label)
    }

    pub fn item(&self, label: &str) -> Result<(), String> {
        self.click(AccessibleRole::ListItem, label)
    }

    /// The middle of a shown token row.
    pub fn row(&self, name: &str) -> Result<LogicalPosition, String> {
        let label = self
            .labels(AccessibleRole::ListItem, &format!("{name} --"))
            .into_iter()
            .next()
            .ok_or_else(|| {
                format!(
                    "no row {name} in {:?}",
                    self.labels(AccessibleRole::ListItem, "")
                )
            })?;
        self.at(AccessibleRole::ListItem, &label)
    }

    pub fn with(&self, modifier: Key, act: impl FnOnce()) {
        let text: slint::SharedString = modifier.into();
        self.send(WindowEvent::KeyPressed { text: text.clone() });
        act();
        self.send(WindowEvent::KeyReleased { text });
    }

    /// The table with its details beside it: the inspector, the CSS names and the stylesheet.
    pub fn open_dialog(&self) {
        self.open_table();
        if !self.vars().get_details() {
            self.vars().invoke_action("details".into(), "".into());
        }
    }

    /// The table as it opens.
    pub fn open_table(&self) {
        self.window
            .global::<Panels>()
            .invoke_choose_view("design".into());
        self.window.global::<U4>().invoke_variables_open_dialog();
        self.vars()
            .invoke_action("collection".into(), "col:theme".into());
    }

    pub fn edit_app(&self, run: impl FnOnce(&mut App) -> Result<(), String>) -> Result<(), String> {
        let app = self
            .shell
            .borrow()
            .app()
            .ok_or_else(|| "no document".to_owned())?;
        run(&mut app.borrow_mut())?;
        self.shell.borrow_mut().refresh_panels(true);
        self.shell.borrow().refresh_u4();
        Ok(())
    }

    pub fn pick_files(&self, picker: QueuedFilePicker) {
        self.shell.borrow_mut().file_picker = Box::new(picker);
    }
}

fn card(app: &mut App) -> Result<JsString, String> {
    let page = app.page_id.clone();
    let id = app.document.graph_mut().create_node(
        "RECTANGLE",
        &page,
        &NodePatch(vec![
            NodeField::Name(Slot::Value(js("Card"))),
            NodeField::X(Slot::Value(520.0)),
            NodeField::Y(Slot::Value(220.0)),
            NodeField::Width(Slot::Value(240.0)),
            NodeField::Height(Slot::Value(160.0)),
            NodeField::Fills(Slot::Value(vec![core_html_import::style::solid_fill(
                Color {
                    r: 1.0,
                    g: 0.36,
                    b: 0.18,
                    a: 1.0,
                },
            )])),
        ]),
    )?;
    app.editor.set_selected_ids(vec![id.clone()]);
    Ok(id)
}

/// The card of the binding states, bound to `card-width`, the doubled gap and the brand colour.
pub fn bind_card(app: &mut App) -> Result<(), String> {
    let id = card(app)?;
    let graph = app.document.graph_mut();
    let by_name = |graph: &scene_graph::scene::Graph, name: &str| {
        graph
            .vars()
            .variables()
            .iter()
            .find(|(_, variable)| variable.name == js(name))
            .map(|(id, _)| id.clone())
            .ok_or_else(|| format!("no variable {name}"))
    };
    for (path, name) in [
        ("width", "card-width"),
        ("height", "space/gap-double"),
        ("fills/0/color", "color/brand"),
    ] {
        let variable = by_name(graph, name)?;
        graph.bind_variable(&id, path, &variable)?;
    }
    app.editor.refresh_variables(
        app.document.graph_mut(),
        &core_editor::e7::Scope::Subtrees(vec![id]),
    )
}

pub fn file(folder: &Path, name: &str, text: &str) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let path = folder.join(name);
    std::fs::write(&path, text).map_err(|error| error.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// A scratch folder of this process, for the files a state picks.
pub fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!("pairdraw-u15-{}", std::process::id()))
}

pub fn import_tokens(hands: &Hands) -> Result<(), String> {
    let mut picker = QueuedFilePicker::default();
    picker
        .token_files_queue
        .push_back(vec![file(&scratch(), "tokens.json", TOKENS)?]);
    hands.pick_files(picker);
    hands.button("Import design tokens")
}

/// Links `globals.css` and imports what it holds.
pub fn link_css(hands: &Hands) -> Result<String, String> {
    let path = file(&scratch(), "globals.css", STYLESHEET)?;
    let mut picker = QueuedFilePicker::default();
    picker.css_queue.push_back(path.clone());
    hands.pick_files(picker);
    hands.button("Sync with CSS")?;
    hands.item("Import CSS variables…")?;
    hands.button("Import")?;
    Ok(path)
}

/// `brand` changes on the canvas and in the file, each its own way.
pub fn change_both(hands: &Hands, path: &str) -> Result<(), String> {
    hands.edit_app(|app| {
        let App {
            document, editor, ..
        } = app;
        let graph = document.graph_mut();
        let (id, mode) = graph
            .vars()
            .variables()
            .iter()
            .find(|(_, variable)| variable.name == js("brand"))
            .and_then(|(id, variable)| {
                let collection = graph.vars().collections().get(&variable.collection_id)?;
                Some((id.clone(), collection.default_mode_id.clone()))
            })
            .ok_or_else(|| "no brand".to_owned())?;
        editor.update_variable_value(graph, &id, &mode, rgb(0.0, 0.0, 1.0), None)
    })?;
    std::fs::write(path, STYLESHEET.replace("#ff5b2e", "#00aa55"))
        .map_err(|error| error.to_string())
}

/// Puts the window in one `--shot u15-<name>` state.
pub fn show(shell: &Rc<RefCell<Shell>>, name: &str) -> Result<(), String> {
    let hands = Hands {
        window: pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?,
        shell: shell.clone(),
    };
    hands.window.set_show_actions(true);
    hands.window.global::<Panels>().set_open(true);
    if name.starts_with("bound-") || name.starts_with("binding-") {
        hands.edit_app(|app| {
            seed(app, true, true)?;
            if name == "binding-picker" {
                card(app).map(|_| ())
            } else {
                bind_card(app)
            }
        })?;
        hands
            .window
            .global::<Panels>()
            .invoke_choose_view("design".into());
        let field = hands
            .find(AccessibleRole::Spinbox, "Width")
            .ok_or_else(|| "no width field".to_owned())?;
        let (at, size) = (field.absolute_position(), field.size());
        let button = LogicalPosition::new(at.x + size.width - 14.0, at.y + size.height / 2.0);
        match name {
            // The reference scrolls the field to the top of the panel.
            "bound-fields" => hands.wheel(125.0 - at.y),
            "bound-field-tooltip" => {
                hands.move_to(button);
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1000));
            }
            _ => hands.click_at(button),
        }
        return Ok(());
    }
    if name == "mode-menu" {
        hands.edit_app(|app| {
            seed(app, true, true)?;
            app.document
                .graph_mut()
                .update_variable_collection(&js("col:size"), |collection| {
                    let key = js_value::JsValue::String("acme".encode_utf16().collect());
                    collection.rest.push((js("key"), key));
                    let mut dense = collection.modes[0].clone();
                    dense.mode_id = js("dense");
                    dense.name = js("Dense");
                    collection.modes.push(dense);
                    Ok(())
                })
                .map(|_| ())
        })?;
        hands
            .window
            .global::<Panels>()
            .invoke_choose_view("design".into());
        hands.button("Apply variable mode")?;
        return hands.item("Theme");
    }
    let bare = ["dialog-empty", "import-skipped"].contains(&name)
        || name.starts_with("css-sync-") && name != "css-sync-menu";
    if !bare {
        let all = !["dialog-one", "import-mapping"].contains(&name);
        hands.edit_app(|app| seed(app, all || name == "import-mapping", all))?;
    }
    if name.starts_with("table") {
        hands.open_table();
    } else {
        hands.open_dialog();
    }
    let middle = |name: &str| hands.row(name);
    match name {
        "table-edit" => {
            hands.edit_app(bind_card)?;
            hands.click_at(middle("brand")?);
            hands.double_click_at(LogicalPosition::new(780.0, middle("brand")?.y));
        }
        "table-more" => hands.button("More for variables")?,
        "dialog-collection-menu" => hands.button("Collection actions")?,
        "dialog-mode-menu" => hands.button("Dark actions")?,
        "dialog-add-menu" => hands.button("Create variable")?,
        "dialog-group" => hands.button("space")?,
        "dialog-row-selected" => hands.click_at(middle("surface")?),
        "dialog-multi-select" => {
            hands.click_at(middle("brand")?);
            hands.with(Key::Shift, || {
                if let Ok(at) = middle("gap") {
                    hands.click_at(at);
                }
            });
        }
        "dialog-row-menu" | "dialog-row-menu-move" => {
            let at = LogicalPosition::new(416.0, middle("surface")?.y - 9.0);
            hands.press_at(at, PointerEventButton::Right);
            hands.release_at(at, PointerEventButton::Right);
            if name.ends_with("move") {
                hands.move_to(hands.at(AccessibleRole::ListItem, "Move to group")?);
            }
        }
        "dialog-cell-edit" => hands.double_click_at(LogicalPosition::new(780.0, middle("gap")?.y)),
        "dialog-name-edit" => {
            hands.double_click_at(LogicalPosition::new(380.0, middle("label")?.y - 7.0));
        }
        "dialog-colour-picker" => {
            hands.click_at(middle("surface")?);
            hands.button("Light: Edit color")?;
        }
        "dialog-alias" => hands.click_at(middle("link")?),
        "dialog-alias-picker" => {
            hands.click_at(middle("surface")?);
            hands.button("Light: Use a variable")?;
        }
        "dialog-formula" => hands.click_at(middle("gap-double")?),
        "dialog-complete" | "dialog-complete-query" => {
            hands.click_at(middle("gap-double")?);
            hands.click(AccessibleRole::TextInput, "Light")?;
            hands.with(Key::Control, || {
                hands.send(WindowEvent::KeyPressed { text: "a".into() });
                hands.send(WindowEvent::KeyReleased { text: "a".into() });
            });
            let query = if name.ends_with("query") { "ga" } else { "" };
            for letter in format!("{{space/gap}} * {query}").chars() {
                hands.send(WindowEvent::KeyPressed {
                    text: letter.into(),
                });
                hands.send(WindowEvent::KeyReleased {
                    text: letter.into(),
                });
            }
        }
        "import-mapping" => import_tokens(&hands)?,
        "import-skipped" => {
            import_tokens(&hands)?;
            let label = hands
                .labels(AccessibleRole::Button, "Skipped")
                .into_iter()
                .next()
                .ok_or_else(|| "no skipped list".to_owned())?;
            hands.button(&label)?;
        }
        "export-menu" => hands.button("Copy stylesheet")?,
        "css-sync-menu" => hands.button("Sync with CSS")?,
        "css-sync-menu-linked" => {
            link_css(&hands)?;
            hands.button("Sync with CSS")?;
        }
        "css-sync-drift" | "css-sync-review" => {
            let path = link_css(&hands)?;
            change_both(&hands, &path)?;
            hands.vars().invoke_action("close".into(), "".into());
            hands.open_dialog();
            if name.ends_with("review") {
                hands.button("Sync with CSS")?;
                hands.item("Pull from globals.css")?;
            }
        }
        _ => {}
    }
    if name.starts_with("dialog-") && !name.contains("menu") {
        hands.move_to(LogicalPosition::new(5.0, 795.0));
    }
    let _ = std::fs::remove_dir_all(scratch());
    Ok(())
}
