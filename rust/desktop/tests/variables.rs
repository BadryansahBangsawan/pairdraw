//! The Variables dialog (`src/components/variables`) and bindings in the properties panel
//! (`src/components/ui/binding`), worked with the pointer and the keyboard. Every edit is one
//! undo step.

#[path = "../src/variables_shots.rs"]
#[expect(
    dead_code,
    reason = "the module also holds the states only `--shot` shows"
)]
mod hands;

use std::cell::RefCell;
use std::rc::Rc;

use hands::{Hands, bind_card, change_both, import_tokens, link_css, scratch, seed};
use i_slint_backend_testing::AccessibleRole::{
    Button, Combobox, ListItem, Slider, Spinbox, TextInput,
};
use js_value::JsValue;
use pairdraw_desktop::panes::SplitDirection;
use pairdraw_desktop::shell::{QueuedFilePicker, windows};
use pairdraw_desktop::{
    App, Paint, Panels, Reorder, SideLayout, Tips, allow_headless_windows, headless_shell,
    headless_window,
};
use scene_graph::scene::variables::{VarValue, Variable};
use scene_graph::types::{Color, Field, JsString, NodeField, NodePatch, Slot};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

struct Desk {
    hands: Hands,
    app: Rc<RefCell<App>>,
}

impl std::ops::Deref for Desk {
    type Target = Hands;
    fn deref(&self) -> &Hands {
        &self.hands
    }
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

impl Desk {
    /// A new document with the variables of the reference shots.
    fn new(seeded: bool) -> Desk {
        let shell = headless_shell().expect("shell");
        shell.borrow_mut().dispatch("new");
        let window = headless_window().expect("window");
        window.global::<Panels>().set_open(true);
        let vars = window.global::<pairdraw_desktop::Vars>();
        for left_open in ["import-cancel", "review-cancel", "close"] {
            vars.invoke_action(left_open.into(), "".into());
        }
        vars.invoke_pick_close();
        let app = shell.borrow().app().expect("app");
        let hands = Hands { window, shell };
        if seeded {
            hands
                .edit_app(|app| seed(app, true, true))
                .expect("seeded document");
        }
        Desk { hands, app }
    }

    fn key(&self, text: impl Into<slint::SharedString>) {
        let text = text.into();
        // A frame passes between two keys, in which a closed menu hands the keyboard back.
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        self.send(WindowEvent::KeyPressed { text: text.clone() });
        self.send(WindowEvent::KeyReleased { text });
    }

    /// The command key of the platform, as Slint reports it.
    fn command(&self, letter: &str) {
        self.with(Key::Control, || self.key(letter));
    }

    fn type_text(&self, text: &str) {
        for letter in text.chars() {
            self.key(letter);
        }
    }

    /// Fills a field and confirms it with Enter.
    fn fill(&self, label: &str, text: &str) -> Result<(), String> {
        self.click(TextInput, label)?;
        self.command("a");
        self.type_text(text);
        self.key(Key::Return);
        Ok(())
    }

    fn opened() -> Desk {
        let desk = Desk::new(true);
        desk.open_dialog();
        desk
    }

    fn do_button(&self, label: &str) {
        self.button(label).expect(label);
    }

    fn do_item(&self, label: &str) {
        self.item(label).expect(label);
    }

    fn do_fill(&self, label: &str, text: &str) {
        self.fill(label, text).expect(label);
    }

    fn select(&self, name: &str) {
        self.click_at(self.row(name).expect(name));
    }

    fn variable(&self, name: &str) -> Variable {
        self.find_variable(name)
            .unwrap_or_else(|| panic!("no variable {name} in {:?}", self.names()))
    }

    fn find_variable(&self, name: &str) -> Option<Variable> {
        let app = self.app.borrow();
        app.document
            .graph()
            .vars()
            .variables()
            .values()
            .find(|variable| variable.name == js(name) && !variable.is_deleted())
            .cloned()
    }

    /// The names of the collection shown, in document order.
    fn names(&self) -> Vec<String> {
        let app = self.app.borrow();
        let graph = app.document.graph();
        graph
            .get_variables_for_collection(&js(&self.vars().get_collection_id()))
            .iter()
            .filter_map(|id| graph.vars().variables().get(id))
            .map(|variable| variable.name.spelled())
            .collect()
    }

    fn value(&self, name: &str, mode: usize) -> VarValue {
        self.variable(name)
            .values_by_mode
            .get(format!("col:theme-m{mode}").as_str())
            .cloned()
            .expect("value")
    }

    fn modes(&self) -> Vec<String> {
        self.vars()
            .get_mode_edits()
            .iter()
            .map(|mode| mode.name.to_string())
            .collect()
    }

    fn shown(&self) -> Vec<String> {
        self.vars()
            .get_rows()
            .iter()
            .filter(|row| !row.heading)
            .map(|row| row.label.to_string())
            .collect()
    }

    fn undo(&self) {
        self.command("z");
    }

    fn steps(&self) -> u64 {
        self.app.borrow().editor.undo.changes()
    }

    /// Runs one edit and checks that it is one undo step.
    fn one_step(&self, what: &str, run: impl FnOnce()) {
        let before = self.steps();
        run();
        assert_eq!(self.steps(), before + 1, "{what} is one undo step");
    }
}

/// Item 6: the names tooltips give, where the drawn text is short or missing.
fn tooltips() {
    let desk = Desk::new(true);
    desk.edit_app(bind_card).expect("a bound card");
    let vars = desk.vars();
    let window = &desk.window;
    let elapse = i_slint_backend_testing::mock_elapsed_time;
    // Away first, so every tip waits its own delay.
    let tip_at = |at: LogicalPosition| {
        desk.move_to(LogicalPosition::new(700.0, 790.0));
        elapse(std::time::Duration::from_secs(1));
        desk.move_to(at);
        elapse(std::time::Duration::from_millis(600));
        let tips = window.global::<Tips>();
        if tips.get_open() {
            tips.get_label().to_string()
        } else {
            String::new()
        }
    };
    window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let beside = |label: &str, from_right: f32| {
        let field = desk.find(Spinbox, label).expect(label);
        let (at, size) = (field.absolute_position(), field.size());
        LogicalPosition::new(at.x + size.width - from_right, at.y + size.height / 2.0)
    };
    // A bound number reads like any other; its button names the variable.
    assert_eq!(tip_at(beside("Width", 14.0)), "card-width");
    assert_eq!(tip_at(beside("Width", 60.0)), "Width");
    // A formula has no value a field can take: the pill says so.
    assert_eq!(tip_at(beside("Height", 60.0)), "Variable value unavailable");
    assert_eq!(tip_at(beside("Height", 14.0)), "Apply variable");
    // A field no variable can drive has no such button.
    assert_eq!(tip_at(beside("X Axis", 14.0)), "X Axis");

    // A deleted variable's mark says so too.
    let id = desk.variable("card-width").id;
    desk.edit_app(|app| {
        app.document
            .graph_mut()
            .update_variable(&id, |variable| {
                variable.deleted = Field::Value(true);
                Ok(())
            })
            .map(|_| ())
    })
    .expect("delete in the library");
    let image = i_slint_backend_testing::AccessibleRole::Image;
    let mark = desk
        .at(image, "card-width was deleted in the source file")
        .expect("mark");
    assert_eq!(tip_at(mark), "card-width was deleted in the source file");

    // The button of a shadow's colour names its variable as well.
    let panels = window.global::<Panels>();
    panels.invoke_action("effect-add".into());
    panels.invoke_action("effect-expand:0".into());
    vars.invoke_pick_open_for("effect-color:0".into(), 300.0);
    desk.do_item("shadow color color/brand");
    // The row shows the variable where the code stood, as a fill's row does; its button names it.
    let middle = |element: &i_slint_backend_testing::ElementHandle| {
        let (at, size) = (element.absolute_position(), element.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    // The effects stand under the fills, which follow the same variable.
    let lowest = |role, start: &str| {
        use i_slint_backend_testing::ElementRoot as _;
        window
            .root_element()
            .query_descendants()
            .match_accessible_role(role)
            .find_all()
            .iter()
            .filter(|el| {
                el.accessible_label()
                    .is_some_and(|label| label.starts_with(start))
            })
            .map(&middle)
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .expect("in the properties")
    };
    let text = i_slint_backend_testing::AccessibleRole::Text;
    let shadow = lowest(text, "color/brand · ");
    let button = lowest(Button, "Apply variable");
    assert!(
        (button.y - shadow.y).abs() < 2.0,
        "{button:?} beside {shadow:?}"
    );
    assert_eq!(tip_at(button), "color/brand");

    // In the dialog: icon buttons, the CSS name's hint, and the parts of a row.
    desk.open_dialog();
    let at = |role, label: &str| desk.at(role, label).expect(label);
    assert_eq!(
        tip_at(at(Button, "Filter by type")),
        vars.invoke_string_for("filterByType".into(), 0).as_str()
    );
    let formula = at(image, "Formula: space/gap * 2");
    assert_eq!(tip_at(formula), "space/gap * 2");
    desk.select("gap-double");
    let text = i_slint_backend_testing::AccessibleRole::Text;
    assert_eq!(tip_at(at(text, "gap")), "Theme · space/gap · 8px");
    desk.select("link");
    assert_eq!(tip_at(at(Button, "Light: Use a variable")), "color/brand");
    assert_eq!(
        tip_at(at(TextInput, "CSS name")),
        vars.invoke_string_for("cssNameHint".into(), 0).as_str()
    );
}

/// The lanes this one meets: a wider sidebar, a split canvas and a second window.
fn sidebar_views_and_windows() {
    let desk = Desk::new(true);
    desk.edit_app(bind_card).expect("a bound card");
    desk.window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    let card = desk.app.borrow().editor.state.selected_ids.clone();
    let side = desk.window.global::<SideLayout>();
    let before = side.get_sidebar_width();
    side.invoke_sidebar_drag(400.0);
    let wide = side.get_sidebar_width();
    assert!(wide > before, "{wide}");
    assert!(
        desk.shell
            .borrow_mut()
            .split_pane(None, SplitDirection::Horizontal)
    );
    // The new view starts with a selection of its own.
    desk.edit_app(|app| {
        app.editor.set_selected_ids(card);
        Ok(())
    })
    .expect("select the card");
    // The picker opens beside the button that asked for it, wherever the panel's edge is.
    let found = desk
        .find(Button, "Apply variable")
        .expect("the button of a bound side");
    let right = found.absolute_position().x + found.size().width;
    let button = desk.at(Button, "Apply variable").expect("button");
    desk.click_at(button);
    let vars = desk.vars();
    assert!(vars.get_pick_open());
    assert_eq!(vars.get_pick_beside(), right + 10.0);
    let row = desk.at(ListItem, "number card-width").expect("row");
    assert!(row.x > wide - 30.0, "{} beside {wide}", row.x);
    vars.invoke_pick_close();
    // The dialog lies over the whole window, not over one view.
    desk.open_dialog();
    let dialog = desk
        .find(
            i_slint_backend_testing::AccessibleRole::Groupbox,
            "Local variables",
        )
        .expect("dialog");
    assert_eq!(dialog.absolute_position().x, 0.0);
    vars.invoke_action("close".into(), "".into());
    side.invoke_sidebar_drag(before);

    // Each window's fields follow its own selection.
    let bound = |hands: &Hands| {
        let vars = hands.vars();
        vars.invoke_bound_of("num:width".into(), vars.get_bound_seq())
            .name
            .to_string()
    };
    assert_eq!(bound(&desk), "card-width");
    allow_headless_windows(true);
    let label = windows::open_window().expect("a window");
    let second = Desk::new(true);
    assert!(!Rc::ptr_eq(&second.window, &desk.window));
    second.shell.borrow_mut().refresh_panels(true);
    assert_eq!(bound(&second), "");
    assert_eq!(bound(&desk), "card-width", "the first window keeps its own");
    second.open_dialog();
    assert!(second.vars().get_open());
    assert!(!desk.vars().get_open(), "the dialog is one window's");
    second.vars().invoke_action("close".into(), "".into());
    windows::get(&label)
        .expect("second")
        .shell
        .borrow_mut()
        .request_close_window();
}

#[test]
fn variables_dialog_and_bindings() {
    let dir = scratch();
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");

    // Each part starts from a new document; one that fails does not hide the next.
    let parts: [(&str, fn()); 20] = [
        (
            "the table and what follows a variable",
            the_table_and_its_layers,
        ),
        ("collections and modes", collections_and_modes),
        ("groups, search and filter", groups_search_and_filter),
        ("table rows", table_rows),
        ("inspector values", inspector_values),
        ("formulas and expressions", formulas_and_expressions),
        ("references as one piece", references_as_one_piece),
        ("completion list", completion_list),
        ("percentages", percentages),
        ("mode menu headings", mode_menu_headings),
        ("names that fit", names_that_fit),
        ("library badge", library_badge),
        ("import and export", import_and_export),
        ("stylesheet folds", stylesheet_folds),
        ("stylesheet watch", stylesheet_watch),
        ("stylesheet sync", stylesheet_sync),
        ("bindings", bindings),
        ("tooltips", tooltips),
        ("empty and long", empty_and_long),
        ("sidebar, views and windows", sidebar_views_and_windows),
    ];
    let failed: Vec<&str> = parts
        .into_iter()
        .filter(|(_, part)| {
            let failed = std::panic::catch_unwind(part).is_err();
            headless_shell()
                .expect("shell")
                .borrow_mut()
                .set_language("en");
            failed
        })
        .map(|(name, _)| name)
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "failed: {failed:?}");
}

/// The table opens without its details; the pill counts the layers of the chosen variable and leads to them.
fn the_table_and_its_layers() {
    let desk = Desk::new(true);
    desk.edit_app(bind_card).expect("a bound card");
    let card = desk.app.borrow().editor.state.selected_ids.clone();
    desk.edit_app(|app| {
        app.editor.set_selected_ids(Vec::new());
        Ok(())
    })
    .expect("nothing selected");
    desk.open_table();
    let vars = desk.vars();
    assert!(!vars.get_details());
    assert!(
        desk.at(TextInput, "CSS name").is_err(),
        "the inspector is a detail"
    );
    let modes: Vec<_> = vars.get_modes().iter().map(|mode| mode.icon).collect();
    assert_eq!(modes, ["sun", "moon"]);

    desk.select("label");
    assert_eq!(vars.get_used_text(), "", "no layer follows it");
    desk.select("brand");
    assert_eq!(vars.get_used_text(), "Used by 1 layer");

    // The rest of the window's buttons stand behind one, and the details open from there.
    desk.do_button("More for variables");
    desk.do_item("Details");
    assert!(vars.get_details());
    desk.at(TextInput, "CSS name").expect("the inspector");
    desk.do_button("More for variables");
    desk.do_item("Filter by type");
    assert_eq!(vars.get_menu(), "types");
    desk.key(Key::Escape);

    desk.do_button("Show");
    assert!(!vars.get_open(), "the layers are in sight");
    assert_eq!(desk.app.borrow().editor.state.selected_ids, card);
}

/// Item 1: rename, delete, duplicate, default mode, condition and attribute.
fn collections_and_modes() {
    let desk = Desk::opened();
    desk.one_step("renaming a collection", || {
        desk.do_fill("Collection", "Brand")
    });
    assert_eq!(
        desk.vars().get_collections().row_data(0).expect("row").name,
        "Brand"
    );
    desk.undo();
    assert_eq!(desk.vars().get_collection_name(), "Theme");

    desk.one_step("adding a mode", || desk.do_button("Add mode"));
    assert_eq!(desk.modes(), ["Light", "Dark", "Mode 3"]);
    desk.do_button("Mode 3 actions");
    desk.one_step("deleting a mode", || desk.do_item("Delete mode"));
    assert_eq!(desk.modes(), ["Light", "Dark"]);

    desk.do_button("Dark actions");
    desk.one_step("duplicating a mode", || desk.do_item("Duplicate mode"));
    assert_eq!(desk.modes().len(), 3);
    desk.undo();
    assert_eq!(desk.modes().len(), 2, "the shortcut works after a menu");

    desk.do_button("Dark actions");
    desk.one_step("setting the default mode", || {
        desk.do_item("Set as default")
    });
    assert!(
        desk.vars()
            .get_mode_edits()
            .iter()
            .any(|mode| mode.name == "Dark" && mode.is_default)
    );
    desk.undo();

    // A mode's condition, by its select and then as CSS.
    let combo = i_slint_backend_testing::AccessibleRole::Combobox;
    desk.click(combo, "Dark: Applies when")
        .expect("condition select");
    desk.one_step("setting a condition", || {
        desk.do_item("System is in dark mode")
    });
    let dark = || {
        desk.vars()
            .get_mode_edits()
            .iter()
            .find(|mode| mode.name == "Dark")
            .expect("Dark")
    };
    assert_eq!(dark().kind, "dark");
    assert!(dark().written_as.contains("prefers-color-scheme: dark"));
    desk.undo();
    assert_eq!(dark().kind, "manual");

    desk.one_step("setting the attribute", || {
        desk.do_fill("Switch attribute", "data-look");
    });
    assert!(dark().written_as.contains("[data-look="));
    desk.undo();

    // Deleting a collection asks nothing; undo brings it back.
    desk.do_button("Collection actions");
    desk.one_step("deleting a collection", || {
        desk.do_item("Delete collection")
    });
    assert_eq!(desk.vars().get_collections().row_count(), 2);
    desk.undo();
    assert_eq!(desk.vars().get_collections().row_count(), 3);
    desk.do_button("Create collection");
    assert_eq!(desk.vars().get_collection_name(), "New collection");
}

/// Item 2: groups, search and the type filter.
fn groups_search_and_filter() {
    let desk = Desk::opened();
    let group = |path: &str| {
        let label = desk
            .labels(Button, path)
            .into_iter()
            .next()
            .expect("group button");
        desk.do_button(&label);
    };
    group("space");
    assert_eq!(desk.shown(), ["gap", "gap-double"]);
    group("All");
    assert_eq!(desk.shown().len(), 7);

    desk.click(TextInput, "Search variables").expect("search");
    desk.type_text("surf");
    assert_eq!(desk.shown(), ["surface"]);
    desk.command("a");
    desk.type_text("zzzz");
    assert!(
        desk.shown().is_empty(),
        "a search without a match shows none"
    );
    desk.command("a");
    desk.key(Key::Backspace);
    assert_eq!(desk.shown().len(), 7);

    desk.do_button("Filter by type");
    desk.do_item("Number");
    assert_eq!(desk.shown(), ["gap", "gap-double"]);
    desk.do_item("Boolean");
    assert_eq!(
        desk.shown().len(),
        3,
        "types add up while the menu stays open"
    );
    desk.key(Key::Escape);
    assert!(desk.vars().get_open(), "Escape closes the menu alone");
    desk.key(Key::Escape);
    assert!(!desk.vars().get_open());
    desk.open_dialog();
    assert_eq!(
        desk.shown().len(),
        7,
        "a filter lasts while the dialog is open"
    );
}

/// Item 3: selection, row menu, editing in the cell, keyboard and reorder.
fn table_rows() {
    let desk = Desk::opened();
    // A range, and its bulk inspector.
    desk.select("brand");
    assert_eq!(desk.vars().get_inspector(), "token");
    desk.with(Key::Shift, || desk.select("link"));
    assert_eq!(desk.vars().get_inspector(), "bulk");
    assert_eq!(desk.vars().get_selected_count(), "3 variables selected");
    desk.one_step("moving to a group", || {
        desk.do_fill("Move to group", "paint")
    });
    assert!(desk.names().contains(&"paint/brand".to_owned()));
    desk.undo();
    assert!(desk.names().contains(&"color/brand".to_owned()));

    // Right click: the row's own menu.
    let context = |name: &str| {
        let at = desk.row(name).expect(name);
        desk.press_at(at, PointerEventButton::Right);
        desk.release_at(at, PointerEventButton::Right);
    };
    context("gap");
    desk.one_step("duplicating", || desk.do_item("Duplicate"));
    assert_eq!(desk.names().len(), 8);
    desk.undo();
    context("label");
    desk.move_to(desk.at(ListItem, "Move to group").expect("submenu"));
    desk.one_step("moving from the menu", || desk.do_item("space"));
    assert!(desk.names().contains(&"space/label".to_owned()));
    desk.undo();

    // A variable made from the menu opens with its name ready to type over.
    desk.do_button("Create variable");
    desk.do_item("Color Paint values");
    desk.command("a");
    desk.type_text("brand-red");
    desk.one_step("naming a new variable", || desk.key(Key::Return));
    assert!(desk.names().contains(&"brand-red".to_owned()));
    desk.undo();
    desk.undo();
    assert_eq!(desk.names().len(), 7);

    // A name and a value are edited in the cell, with a double click.
    let name_at = |name: &str| LogicalPosition::new(380.0, desk.row(name).expect(name).y);
    desk.double_click_at(name_at("label"));
    desk.command("a");
    desk.type_text("caption");
    desk.one_step("renaming in the cell", || desk.key(Key::Return));
    assert!(desk.names().contains(&"caption".to_owned()));
    desk.undo();
    let value_at = LogicalPosition::new(780.0, desk.row("gap").expect("gap").y);
    desk.double_click_at(value_at);
    desk.command("a");
    desk.type_text("20");
    desk.one_step("a value in the cell", || desk.key(Key::Return));
    assert_eq!(desk.value("space/gap", 1), VarValue::Num(20.0));
    desk.undo();
    desk.double_click_at(value_at);
    desk.type_text("99");
    let before = desk.steps();
    desk.key(Key::Escape);
    assert_eq!(desk.steps(), before, "Escape leaves the value");

    // The keyboard walks the list, extends the selection and deletes.
    desk.select("brand");
    desk.key(Key::DownArrow);
    desk.key(Key::Return);
    let vars = desk.vars();
    let selected = || -> Vec<String> {
        vars.get_rows()
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.label.to_string())
            .collect()
    };
    assert_eq!(selected(), ["surface"]);
    desk.with(Key::Shift, || desk.key(Key::DownArrow));
    assert_eq!(selected(), ["surface", "link"]);
    desk.one_step("deleting", || desk.key(Key::Delete));
    assert_eq!(desk.names().len(), 5);
    desk.undo();
    assert_eq!(desk.names().len(), 7);
    desk.command("a");
    assert_eq!(selected().len(), 7);

    // A row dragged below another keeps its new place.
    let from = desk.row("brand").expect("brand");
    let to = desk.row("link").expect("link");
    desk.one_step("reordering", || {
        desk.press_at(from, PointerEventButton::Left);
        desk.move_to(LogicalPosition::new(from.x, from.y + 12.0));
        desk.move_to(LogicalPosition::new(to.x, to.y + 14.0));
        desk.release_at(
            LogicalPosition::new(to.x, to.y + 14.0),
            PointerEventButton::Left,
        );
    });
    assert_eq!(
        desk.names()[..3],
        ["color/surface", "color/link", "color/brand"]
    );
    desk.undo();
    assert_eq!(desk.names()[0], "color/brand");

    // By a value cell as well, and Escape ends the drag, not the dialog.
    let before = desk.steps();
    let from = LogicalPosition::new(value_at.x, from.y);
    desk.press_at(from, PointerEventButton::Left);
    desk.move_to(LogicalPosition::new(from.x, from.y + 12.0));
    desk.move_to(LogicalPosition::new(from.x, to.y + 14.0));
    let reorder = desk.window.global::<Reorder>();
    assert_eq!(reorder.get_list(), "variable");
    desk.key(Key::Escape);
    assert_eq!(reorder.get_list(), "");
    desk.release_at(
        LogicalPosition::new(from.x, to.y + 14.0),
        PointerEventButton::Left,
    );
    assert_eq!((desk.steps(), desk.vars().get_open()), (before, true));
}

/// Item 4: colour, alias, true or false, scopes, unit, description and publishing.
fn inspector_values() {
    let desk = Desk::opened();
    desk.select("surface");
    desk.one_step("a colour as text", || desk.do_fill("Light hex", "00FF00"));
    assert_eq!(
        desk.value("color/surface", 0),
        VarValue::Color(Color {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0
        })
    );
    desk.undo();

    // One choice in the colour picker is one step, however far it is dragged.
    desk.do_button("Light: Edit color");
    let panels = desk.window.global::<Panels>();
    assert!(panels.get_picker_open());
    let paint = desk.window.global::<Paint>();
    assert!(!paint.get_tabs(), "a colour alone has no paint kinds");
    let shown = || {
        let light = desk.vars().get_values().row_data(0).expect("Light");
        light.text.to_string()
    };
    let area = desk.at(Slider, "Saturation, Brightness").expect("area");
    let on = |dx: f32, dy: f32| LogicalPosition::new(area.x + dx, area.y + dy);
    let left = PointerEventButton::Left;
    desk.press_at(on(-60.0, -20.0), left);
    let first = shown();
    assert_ne!(first, "FFFFFF", "the value follows the press");
    desk.move_to(on(-20.0, -40.0));
    desk.move_to(on(60.0, -50.0));
    let dragged = shown();
    assert_ne!(dragged, first, "and the drag");
    desk.release_at(on(60.0, -50.0), left);
    // Escape in a drag puts back the colour from before it; picker and dialog stay open.
    desk.press_at(on(-60.0, 20.0), left);
    desk.move_to(on(-50.0, 30.0));
    assert_ne!(shown(), dragged);
    desk.key(Key::Escape);
    assert_eq!(shown(), dragged);
    desk.release_at(on(-50.0, 30.0), left);
    assert_eq!(
        (shown(), panels.get_picker_open(), desk.vars().get_open()),
        (dragged.clone(), true, true)
    );
    // The formats open over the dialog. A number typed changes the colour with each digit.
    desk.click(Combobox, "Color model").expect("formats");
    let formats: Vec<String> = panels.get_menu_items().iter().map(Into::into).collect();
    assert_eq!(formats, ["Hex", "RGB", "HSL", "HSB"]);
    desk.do_item("HSL");
    assert_eq!(paint.get_format(), "hsl");
    desk.click(Spinbox, "Hue").expect("hue");
    desk.type_text("120");
    let typed = shown();
    assert_ne!(typed, dragged);
    desk.key(Key::Return);
    assert_eq!(shown(), typed);
    // With no press held, Escape closes the picker alone. The whole session is one step.
    desk.key(Key::Escape);
    assert_eq!(
        (shown(), panels.get_picker_open(), desk.vars().get_open()),
        (typed.clone(), false, true)
    );
    // The keyboard is the dialog's again: a tool's letter does not reach the canvas behind it.
    let tool = || desk.app.borrow().editor.view.active_tool.to_string();
    let before = tool();
    desk.key("r");
    assert_eq!(tool(), before);
    desk.undo();
    assert_eq!(shown(), "FFFFFF");
    // Undo while the picker is open, and a click beside it.
    desk.do_button("Light: Edit color");
    let area = desk.at(Slider, "Saturation, Brightness").expect("area");
    desk.click_at(LogicalPosition::new(area.x + 30.0, area.y));
    assert_ne!(shown(), "FFFFFF");
    desk.undo();
    assert_eq!(
        (shown().as_str(), panels.get_picker_open()),
        ("FFFFFF", true)
    );
    desk.click_at(LogicalPosition::new(area.x - 200.0, area.y));
    assert!(!panels.get_picker_open() && desk.vars().get_open());

    // Use a variable, then detach it: the value stays what it came to.
    desk.do_button("Light: Use a variable");
    desk.type_text("brand");
    desk.one_step("an alias", || {
        desk.do_item("solid fill color/brand #FF5C2E")
    });
    assert_eq!(
        desk.value("color/surface", 0),
        VarValue::Alias(desk.variable("color/brand").id)
    );
    let detach = desk.labels(Button, "Detach").into_iter().next();
    match detach {
        Some(label) => desk.do_button(&label),
        None => {
            desk.do_button("Light: Use a variable");
            let label = desk.labels(Button, "Detach").into_iter().next();
            desk.do_button(&label.expect("detach"));
        }
    }
    assert_eq!(
        desk.value("color/surface", 0),
        desk.value("color/brand", 0),
        "detaching keeps the colour"
    );

    desk.select("rounded");
    let toggle = [
        i_slint_backend_testing::AccessibleRole::Switch,
        i_slint_backend_testing::AccessibleRole::Checkbox,
    ]
    .into_iter()
    .find(|role| desk.find(*role, "Light").is_some())
    .expect("true or false control");
    desk.one_step("true or false", || {
        desk.click(toggle, "Light").expect("toggle")
    });
    assert_eq!(desk.value("rounded", 0), VarValue::Bool(false));

    desk.select("gap");
    desk.one_step("hiding from publishing", || {
        desk.vars().invoke_action("hidden".into(), "".into());
    });
    assert!(desk.variable("space/gap").hidden_from_publishing);
    let combo = i_slint_backend_testing::AccessibleRole::Combobox;
    desk.click(combo, "Unit").expect("unit select");
    desk.one_step("a unit", || desk.do_item("rem"));
    assert_eq!(desk.vars().get_token_unit(), "rem");
    desk.one_step("a CSS name", || desk.do_fill("CSS name", "--space-gap"));
    assert_eq!(desk.vars().get_token_css_name(), "space-gap");
}

/// Item 4: formulas and CSS expressions, what they complete and what they refuse.
fn formulas_and_expressions() {
    let desk = Desk::opened();
    desk.select("gap-double");
    let light = || desk.vars().get_values().row_data(0).expect("Light");
    assert_eq!(light().suffix, "= 16px");
    assert!(
        light()
            .pieces
            .iter()
            .any(|line| line.pieces.iter().any(|p| p.pill))
    );

    desk.click(TextInput, "Light").expect("formula");
    desk.command("a");
    desk.type_text("{ga");
    assert!(
        desk.vars().get_completions().row_count() > 0,
        "completes in braces"
    );
    desk.key(Key::Return);
    assert_eq!(light().text, "{space/gap}");
    desk.type_text(" + 1");
    desk.one_step("a formula", || desk.key(Key::Return));
    assert_eq!(light().suffix, "= 9px");
    desk.undo();
    assert_eq!(light().suffix, "= 16px");

    // What does not read as a value says why, and changes nothing.
    desk.click(TextInput, "Light").expect("formula");
    desk.command("a");
    desk.type_text("4 +");
    // An operator offers what can follow; Escape closes that list alone.
    assert!(desk.vars().get_completions().row_count() > 0);
    desk.key(Key::Escape);
    let before = desk.steps();
    desk.key(Key::Return);
    assert_eq!(desk.steps(), before);
    assert_ne!(
        light().error,
        "",
        "a formula that fails says why: {:?}",
        light()
    );
    desk.key(Key::Escape);

    desk.select("gap");
    desk.vars()
        .invoke_action("toggle-expression".into(), "col:theme-m0".into());
    let field = desk
        .labels(TextInput, "")
        .into_iter()
        .find(|label| label.contains("CSS expression") || label.contains("expression"))
        .expect("expression field");
    desk.one_step("a CSS expression", || desk.do_fill(&field, "calc(4px * 3)"));
    assert_eq!(light().expression, "calc(4px * 3)");
    assert_eq!(light().expression_preview, "= 12px");
    desk.do_fill(&field, "calc(4px");
    assert_ne!(light().expression_error, "", "an open bracket is refused");
}

/// A variable a formula names goes, and is passed, as one piece: the pill it shows as.
fn references_as_one_piece() {
    let desk = Desk::opened();
    desk.select("gap-double");
    let text = || {
        let light = desk.vars().get_values().row_data(0).expect("Light");
        light.text.to_string()
    };
    let start = || {
        desk.click(TextInput, "Light").expect("formula");
        desk.command("a");
        desk.type_text("{space/gap} * 2");
        desk.key(Key::Escape);
        desk.click(TextInput, "Light").expect("formula");
        desk.command("a");
        desk.key(Key::LeftArrow);
    };
    start();
    assert_eq!(text(), "{space/gap} * 2");
    // Delete at its start and Backspace at its end take the whole reference.
    desk.key(Key::Delete);
    assert_eq!(text(), " * 2");
    desk.command("z");
    assert_eq!(text(), "{space/gap} * 2", "one step back");
    start();
    desk.key(Key::RightArrow);
    desk.key(Key::Backspace);
    assert_eq!(text(), " * 2");
    // The caret passes over it.
    start();
    desk.key(Key::RightArrow);
    desk.type_text(" + 1");
    assert_eq!(text(), "{space/gap} + 1 * 2");
    start();
    desk.key(Key::RightArrow);
    desk.key(Key::LeftArrow);
    desk.type_text("3 + ");
    assert_eq!(text(), "3 + {space/gap} * 2");
    // Shift takes it into the selection.
    start();
    desk.with(Key::Shift, || desk.key(Key::RightArrow));
    desk.type_text("5");
    assert_eq!(text(), "5 * 2");
    desk.key(Key::Escape);
    assert_eq!(text(), "{space/gap} * 2");

    // In CSS the name inside `var()` is the piece.
    desk.select("gap");
    desk.vars()
        .invoke_action("toggle-expression".into(), "col:theme-m0".into());
    let expression = || {
        let light = desk.vars().get_values().row_data(0).expect("Light");
        light.expression.to_string()
    };
    let field = desk
        .labels(TextInput, "")
        .into_iter()
        .find(|label| label.contains("expression"))
        .expect("expression field");
    desk.click(TextInput, &field).expect("expression");
    desk.type_text("var(--spacing-gap-double");
    desk.key(Key::Escape);
    desk.type_text(")");
    desk.key(Key::LeftArrow);
    desk.key(Key::Backspace);
    assert_eq!(expression(), "var()");
}

/// The list under a formula: the same rows in the same order as CodeMirror's, and the same keys.
fn completion_list() {
    let desk = Desk::opened();
    desk.select("gap-double");
    let offered = || -> Vec<String> {
        let rows = desk.vars().get_completions();
        rows.iter().map(|row| row.name.to_string()).collect()
    };
    let write = |text: &str| {
        desk.command("a");
        desk.type_text(text);
    };
    desk.click(TextInput, "Light").expect("formula");
    // Collections and the functions stand by name, and the variables in each do too.
    write("2 * ");
    let all = offered();
    let at = |name: &str| all.iter().position(|held| held == name).expect(name);
    assert!(at("truthy") < at("card-width"), "{all:?}");
    assert!(at("if") < at("text") && at("text") < at("truthy"));
    assert!(at("card-width") < at("rounded") && at("rounded") < at("space/gap"));
    // One letter matches only the start of a name.
    write("g");
    assert_eq!(offered(), [""; 0]);
    write("s");
    assert_eq!(offered(), ["space/gap"]);
    write("ga");
    assert_eq!(offered(), ["space/gap"]);

    // Up from the first row goes to the last; a page stops at the end.
    write("2 * ");
    let last = i32::try_from(all.len()).expect("few") - 1;
    let chosen = || desk.vars().get_complete_current();
    desk.key(Key::UpArrow);
    assert_eq!(chosen(), last);
    desk.key(Key::DownArrow);
    assert_eq!(chosen(), 0);
    desk.key(Key::PageDown);
    assert!(chosen() > 1);
    for _ in 0..4 {
        desk.key(Key::PageDown);
    }
    assert_eq!(chosen(), last);

    // Moving the caret away closes the list, and so does Escape, which leaves the rest open.
    desk.key(Key::LeftArrow);
    assert_eq!(offered(), [""; 0]);
    write("2 * ");
    desk.key(Key::Escape);
    assert_eq!(offered(), [""; 0]);
    assert!(desk.vars().get_open());
    // Deleting opens none, asking for it does.
    desk.key(Key::Backspace);
    assert_eq!(offered(), [""; 0]);
    desk.with(Key::Control, || desk.key(" "));
    assert_eq!(offered(), all);
    desk.key(Key::Escape);

    // Tab takes a row as Enter does.
    write("2 * ga");
    desk.key(Key::Tab);
    let light = desk.vars().get_values().row_data(0).expect("Light");
    assert_eq!(
        (light.text.as_str(), light.suffix.as_str()),
        ("2 * {space/gap}", "= 16px")
    );
    assert_eq!(offered(), [""; 0]);
}

/// What a percentage comes to, as `TokenValueEditor.vue` and `TokenCSSExpression.vue` say it: a
/// percentage token shows its result with the sign, and CSS that holds one has no preview, because
/// it depends on the box it is used in.
fn percentages() {
    let desk = Desk::opened();
    desk.select("gap-double");
    let light = || desk.vars().get_values().row_data(0).expect("Light");
    desk.do_fill("Light", "12.5 * 3");
    desk.click(Combobox, "Unit").expect("unit select");
    desk.do_item("%");
    assert_eq!(light().suffix, "= 37.5%");
    desk.do_fill("Light", "50");
    assert_eq!(
        (light().text.as_str(), light().suffix.as_str()),
        ("50", "%")
    );

    desk.select("gap");
    desk.vars()
        .invoke_action("toggle-expression".into(), "col:theme-m0".into());
    let field = desk
        .labels(TextInput, "")
        .into_iter()
        .find(|label| label.contains("expression"))
        .expect("expression field");
    desk.do_fill(&field, "calc(50% + 4px)");
    let shown = light();
    assert_eq!(shown.expression, "calc(50% + 4px)");
    assert_eq!(shown.expression_error, "");
    assert_eq!(shown.expression_preview, "");
    desk.do_fill(&field, "2em");
    assert_eq!(light().expression_preview, "≈ 32px");
}

/// The mode menu names whose collections it lists, each heading only over some.
fn mode_menu_headings() {
    let desk = Desk::new(true);
    let vars = desk.vars();
    let headings = || {
        let text = i_slint_backend_testing::AccessibleRole::Text;
        [
            desk.labels(text, "Created in this file").len(),
            desk.labels(text, "From libraries").len(),
        ]
    };
    let from_library = |id: &str| {
        desk.edit_app(|app| {
            app.document
                .graph_mut()
                .update_variable_collection(&js(id), |collection| {
                    let key = JsValue::String("abc123".encode_utf16().collect());
                    collection.rest.push((js("key"), key));
                    let mut mode = collection.modes[0].clone();
                    mode.mode_id = js("extra");
                    mode.name = js("Extra");
                    collection.modes.push(mode);
                    Ok(())
                })
                .map(|_| ())
        })
        .expect("library key");
    };
    vars.invoke_mode_menu_toggle(200.0);
    assert_eq!(headings(), [1, 0]);
    from_library("col:brand");
    assert_eq!(headings(), [1, 1]);
    from_library("col:theme");
    assert_eq!(headings(), [0, 1]);
    // Auto names the mode the page shows by itself.
    vars.invoke_mode_menu_pick_col("col:brand".into());
    let auto = vars.get_mode_menu_modes().row_data(0).expect("Auto");
    assert_eq!((auto.name.as_str(), auto.active), ("Auto (Mode 1)", true));
    vars.invoke_mode_menu_close();
}

/// Names that are longer in other languages: the gradient kinds fit their list, and the search
/// field of the assets says its whole name on hover.
fn names_that_fit() {
    let desk = Desk::new(true);
    let window = &desk.window;
    desk.shell.borrow_mut().set_language("ja");
    desk.edit_app(bind_card).expect("card");
    let panels = window.global::<Panels>();
    panels.invoke_choose_view("design".into());
    let card = desk.app.borrow().editor.state.selected_ids[0].clone();
    desk.edit_app(|app| {
        app.document
            .graph_mut()
            .unbind_variable(&card, "fills/0/color")
    })
    .expect("a plain fill");
    let combo = Combobox;
    desk.do_button("Fill");
    desk.do_button("Linear");
    let width = desk
        .find(combo, "Gradient type")
        .expect("kinds")
        .size()
        .width;
    // Ten letters of 12px, the check mark before them and the space after.
    assert!(width >= 120.0 + 32.0, "{width}");
    desk.shell.borrow_mut().set_language("en");
    let width = desk
        .find(combo, "Gradient type")
        .expect("kinds")
        .size()
        .width;
    assert_eq!(width, 288.0, "the whole width of the picker");
    desk.key(Key::Escape);

    // The field of the redesign holds the German name whole; the French one is still cut.
    desk.shell.borrow_mut().set_language("fr");
    panels.invoke_choose_view("assets".into());
    let field = desk
        .at(TextInput, "Search local components")
        .expect("search");
    desk.move_to(LogicalPosition::new(700.0, 790.0));
    let elapse = i_slint_backend_testing::mock_elapsed_time;
    elapse(std::time::Duration::from_secs(1));
    desk.move_to(field);
    elapse(std::time::Duration::from_millis(600));
    let tips = window.global::<Tips>();
    assert!(tips.get_open(), "a tip over the search field");
    assert_eq!(tips.get_label(), "Rechercher des composants locaux");
}

/// Item 5: files in, files out.
fn import_and_export() {
    let desk = Desk::new(false);
    desk.open_dialog();
    import_tokens(&desk).expect("import");
    let vars = desk.vars();
    assert!(vars.get_import_open());
    assert_eq!(
        vars.get_import_rows().row_count(),
        2,
        "a collection and its mode"
    );
    assert!(
        vars.get_import_skipped().row_count() >= 2,
        "what cannot come in is listed"
    );
    assert_eq!(
        vars.get_import_style_count(),
        1,
        "the shadow token is one style"
    );
    assert_eq!(
        vars.get_import_styles_label(),
        "Make text and effect styles (1)"
    );
    assert!(vars.get_import_styles());
    vars.invoke_action("import-styles".into(), "".into());
    assert!(!vars.get_import_styles());
    vars.invoke_action("import-styles".into(), "".into());
    assert!(vars.get_import_styles());
    assert!(vars.get_import_summary().contains("to add"));
    desk.one_step("importing", || desk.do_button("Import"));
    assert!(!vars.get_import_open());
    assert!(desk.find_variable("color/brand").is_some());
    let effect_styles = || {
        let app = desk.app.borrow();
        let graph = app.document.graph();
        let styles = graph.get_shared_styles("effect", &mut |_, _| std::cmp::Ordering::Equal);
        styles.len()
    };
    assert_eq!(effect_styles(), 1, "the shadow token became a style");
    desk.undo();
    assert_eq!(effect_styles(), 0, "and goes with the import");
    desk.with(Key::Shift, || desk.command("z"));
    assert_eq!(effect_styles(), 1, "redo brings both back");

    // The same file again adds nothing: it goes to the collection it made.
    import_tokens(&desk).expect("import again");
    assert!(
        vars.get_import_summary().starts_with("0 to add"),
        "{}",
        vars.get_import_summary()
    );
    desk.do_button("Cancel");

    let out = scratch().join("tokens.zip");
    let mut picker = QueuedFilePicker::default();
    picker
        .export_queue
        .push_back(out.to_string_lossy().into_owned());
    desk.pick_files(picker);
    desk.do_button("Copy stylesheet");
    desk.do_item("Export as design tokens");
    let bytes = std::fs::read(&out).expect("archive");
    assert_eq!(&bytes[..2], b"PK");
    desk.do_button("Copy stylesheet");
    desk.do_item("Copy all variables as CSS");
    let copied = desk.shell.borrow_mut().u6.os_clipboard.read_text();
    let copied = copied.ok().flatten().expect("copied CSS");
    assert!(copied.contains("--color-brand"), "{copied}");
    assert!(!copied.contains("@theme"), "{copied}");
    desk.do_button("Copy stylesheet");
    desk.do_item("Copy all variables as a Tailwind theme");
    let copied = desk.shell.borrow_mut().u6.os_clipboard.read_text();
    let copied = copied.ok().flatten().expect("copied Tailwind theme");
    assert!(copied.contains("@theme"), "{copied}");
    assert!(copied.contains("--color-brand"), "{copied}");
}

/// The stylesheet beside a collection folds a block and copies it whole.
fn stylesheet_folds() {
    let desk = Desk::opened();
    desk.vars()
        .invoke_action("detail".into(), "stylesheet".into());
    let lines = || -> Vec<i32> {
        desk.vars()
            .get_stylesheet_lines()
            .iter()
            .map(|line| line.fold)
            .collect()
    };
    let open = lines();
    assert_eq!(open[0], 1, "{open:?}");
    desk.do_button("Fold line");
    let folded = lines();
    assert!(folded.len() < open.len() && folded[0] == 2, "{folded:?}");
    desk.vars()
        .invoke_copy_stylesheet_part(0, 0, folded.len() as i32, 0);
    let copied = desk.shell.borrow_mut().u6.os_clipboard.read_text();
    let copied = copied.ok().flatten().expect("a copy");
    assert_eq!(copied.trim(), desk.vars().get_stylesheet().trim());
    desk.do_button("folded code");
    assert_eq!(lines(), open);
}

/// Item 4: a collection of a library says so, and marks what the library does not have.
fn library_badge() {
    let desk = Desk::opened();
    let badges = || {
        let text = i_slint_backend_testing::AccessibleRole::Text;
        desk.labels(text, "Library").len()
    };
    assert_eq!(badges(), 0);
    assert!(!desk.vars().get_collection_library());
    desk.edit_app(|app| {
        app.document
            .graph_mut()
            .update_variable_collection(&js("col:theme"), |collection| {
                let key = JsValue::String("abc123".encode_utf16().collect());
                collection.rest.push((js("key"), key));
                Ok(())
            })
            .map(|_| ())
    })
    .expect("library key");
    desk.vars()
        .invoke_action("collection".into(), "col:theme".into());
    assert!(desk.vars().get_collection_library());
    assert_eq!(
        badges(),
        2,
        "in the sidebar and in the collection's inspector"
    );
    assert!(
        desk.vars()
            .get_rows()
            .iter()
            .filter(|row| !row.heading)
            .all(|row| row.not_in_library)
    );
}

/// Item 5: a watched stylesheet comes in by itself when it changes on disk.
fn stylesheet_watch() {
    let desk = Desk::new(false);
    desk.open_dialog();
    let path = link_css(&desk).expect("link");
    let brand = || {
        let shown = desk.vars().get_rows().row_data(0).expect("brand");
        assert_eq!(shown.label, "brand");
        shown.cells.row_data(0).expect("value").text.to_lowercase()
    };
    let recolour = |from: &str, to: &str| {
        // A change within a second of the document's own write counts as that write.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let css = std::fs::read_to_string(&path).expect("stylesheet");
        assert!(css.contains(from), "{css}");
        std::fs::write(&path, css.replace(from, to)).expect("write");
    };
    let ticks = |until: &dyn Fn() -> bool, seconds: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        while !until() && std::time::Instant::now() < end {
            desk.shell.borrow_mut().tick_services(None);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        until()
    };
    assert!(brand().contains("ff5b2e"), "{}", brand());

    recolour("#ff5b2e", "#00aa55");
    assert!(
        !ticks(&|| brand().contains("00aa55"), 2),
        "a file that is not watched stays out"
    );
    desk.do_button("Sync with CSS");
    desk.do_item("Pull from globals.css");
    assert!(brand().contains("00aa55"), "{}", brand());

    desk.do_button("Sync with CSS");
    desk.do_item("Pull when the file changes");
    recolour("#00aa55", "#0000ff");
    assert!(
        ticks(&|| brand().contains("0000ff"), 15),
        "a watched file comes in: {}",
        brand()
    );
}

/// Item 5: a stylesheet linked, changed on both sides, reviewed and written back.
fn stylesheet_sync() {
    let desk = Desk::new(false);
    desk.open_dialog();
    let path = link_css(&desk).expect("link");
    let vars = desk.vars();
    assert!(vars.get_sync_linked());
    assert_eq!(vars.get_sync_text(), "In sync");
    change_both(&desk, &path).expect("change");
    desk.do_button("Sync with CSS");
    desk.do_item("Pull from globals.css");
    assert!(vars.get_review_open());
    let row = vars.get_review_rows().row_data(0).expect("conflict");
    assert_eq!(
        (row.kind.as_str(), row.choice.as_str()),
        ("conflict", "code")
    );
    vars.invoke_action("review-canvas".into(), row.key);
    vars.invoke_action("review-apply".into(), "".into());
    assert!(!vars.get_review_open());
    desk.do_button("Sync with CSS");
    desk.do_item("Push to globals.css");
    let css = std::fs::read_to_string(&path).expect("stylesheet");
    assert!(css.to_lowercase().contains("#0000ff"), "{css}");
    desk.do_button("Sync with CSS");
    desk.do_item("Unlink file");
    assert!(!vars.get_sync_linked());
}

/// Item 6: fields of the properties panel.
fn bindings() {
    let desk = Desk::new(true);
    let card = {
        let app = &mut *desk.app.borrow_mut();
        let page = app.page_id.clone();
        let id = app
            .document
            .graph_mut()
            .create_node(
                "FRAME",
                &page,
                &NodePatch(vec![
                    NodeField::Width(Slot::Value(100.0)),
                    NodeField::Height(Slot::Value(80.0)),
                ]),
            )
            .expect("frame");
        app.editor.set_selected_ids(vec![id.clone()]);
        id
    };
    desk.shell.borrow_mut().refresh_panels(true);
    let vars = desk.vars();
    let width = || {
        let app = desk.app.borrow();
        app.document
            .graph()
            .node(&card)
            .and_then(|node| node.width.value().copied())
            .expect("width")
    };
    let bound = |path: &str| vars.invoke_bound_of(path.into(), vars.get_bound_seq());
    // The button of the first field that takes a number opens the picker beside it.
    desk.window
        .global::<Panels>()
        .invoke_choose_view("design".into());
    // A side that follows nothing shows its button under the pointer.
    let side = desk.at(Spinbox, "Width").expect("width");
    desk.move_to(side);
    let found = desk
        .find(Button, "Apply variable")
        .expect("variable button");
    let right = found.absolute_position().x + found.size().width;
    desk.click(Button, "Apply variable")
        .expect("variable button");
    assert!(vars.get_pick_open());
    assert_eq!(vars.get_pick_beside(), right + 10.0);
    vars.invoke_pick_close();
    // The sizing list shows under the pointer the same way, and is reached there.
    desk.move_to(side);
    desk.click(Combobox, "Width").expect("sizing list");
    let panels = desk.window.global::<Panels>();
    assert!(panels.get_menu_open());
    panels.invoke_menu_close();
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    assert_eq!(vars.get_pick_items().row_count(), 3);
    desk.type_text("card");
    desk.one_step("binding", || desk.do_item("number card-width"));
    assert_eq!(width(), 240.0);
    let pill = bound("num:width");
    assert_eq!(
        (pill.state, pill.name.as_str(), pill.text.as_str()),
        (1, "card-width", "240px")
    );
    desk.shell.borrow_mut().dispatch("edit.undo");
    assert_eq!(width(), 100.0);
    assert_eq!(bound("num:width").state, 0);

    // A formula's variable drives the layer, but its field says it is unresolved, as TS does.
    vars.invoke_pick_open_for("num:height".into(), 300.0);
    desk.do_item("number space/gap-double");
    let pill = bound("num:height");
    assert_eq!((pill.state, pill.name.as_str()), (2, "space/gap-double"));

    // A new variable takes the field's value and binds it, in one step.
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    let create = vars.get_pick_create_label();
    assert!(create.contains("100"), "{create}");
    desk.do_button(&create);
    desk.type_text("card/size");
    desk.one_step("creating a variable", || desk.key(Key::Return));
    assert!(matches!(
        desk.variable("card/size").values_by_mode.0.first(),
        Some((_, VarValue::Num(n))) if *n == 100.0
    ));
    assert_eq!(bound("num:width").name, "card/size");
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    desk.one_step("detaching", || vars.invoke_pick_detach());
    assert_eq!(bound("num:width").state, 0);

    // A variable deleted in its library keeps its value and gets a mark that says so.
    let mark = || {
        let image = i_slint_backend_testing::AccessibleRole::Image;
        desk.labels(image, "card/size was deleted").len()
    };
    vars.invoke_pick_open_for("num:width".into(), 300.0);
    desk.do_item("number card/size");
    assert_eq!((bound("num:width").deleted.as_str(), mark()), ("", 0));
    let id = desk.variable("card/size").id;
    desk.edit_app(|app| {
        app.document
            .graph_mut()
            .update_variable(&id, |variable| {
                variable.deleted = Field::Value(true);
                Ok(())
            })
            .map(|_| ())
    })
    .expect("delete in the library");
    desk.shell.borrow_mut().refresh_panels(true);
    let pill = bound("num:width");
    assert_eq!((pill.state, pill.name.as_str()), (1, "card/size"));
    assert_eq!(pill.deleted, "card/size was deleted in the source file");
    assert_eq!(mark(), 1);

    // A layout guide's count follows a variable too.
    desk.window
        .global::<Panels>()
        .invoke_action("grid-add".into());
    vars.invoke_pick_open_for("num:layoutGrids/0/sectionSize".into(), 300.0);
    desk.do_item("number space/gap");
    assert_eq!(bound("num:layoutGrids/0/sectionSize").name, "space/gap");
}

/// Item 7: nothing yet, and more than fits.
fn empty_and_long() {
    let desk = Desk::new(false);
    desk.open_dialog();
    assert!(!desk.vars().get_has_collection());
    desk.do_button("Create collection");
    assert!(desk.vars().get_has_collection());
    assert!(desk.shown().is_empty());
    for _ in 0..30 {
        desk.vars().invoke_action("create".into(), "FLOAT".into());
    }
    let vars = desk.vars();
    assert_eq!(desk.shown().len(), 30);
    assert!(
        vars.get_scroll_y() < 0.0,
        "the new row is scrolled into view"
    );
    desk.key(Key::Escape);
    let long = "a-very-long-name-".repeat(12);
    vars.invoke_field_edited("token-name".into(), long.as_str().into());
    vars.invoke_field_accept("token-name".into(), long.as_str().into());
    assert!(desk.names().contains(&long));
}
