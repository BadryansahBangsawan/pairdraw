//! The Prototype section, the canvas's connections and the preview in the states of the TS reference
//! shots (`ts-u16.mjs`), for `--shot` and for `tests/prototype.rs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::AccessibleRole;
use pairdraw_desktop::{App, MainWindow, Panels, Proto, shell};
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue, Variable};
use scene_graph::types::{Color, Field, JsString, NodePatch, Record, decode_node_patch};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

/// Two phone frames, a button in the first, and four variables in a collection with two modes.
pub struct Scene {
    pub home: JsString,
    pub detail: JsString,
    pub button: JsString,
}

pub fn fill(r: f64, g: f64, b: f64) -> Value {
    json!([{ "type": "SOLID", "color": { "r": r, "g": g, "b": b, "a": 1 }, "opacity": 1, "visible": true }])
}

pub fn create(
    app: &mut App,
    kind: &str,
    parent: Option<&JsString>,
    fields: &Value,
) -> Result<JsString, String> {
    let page = app.page_id.clone();
    let fields = decode_node_patch(&fields.to_string())?;
    app.document
        .graph_mut()
        .create_node(kind, parent.unwrap_or(&page), &fields)
}

pub fn update(app: &mut App, id: &JsString, fields: &Value) -> Result<(), String> {
    let fields = decode_node_patch(&fields.to_string())?;
    app.document.graph_mut().update_node(id, fields)
}

pub fn scene(app: &mut App) -> Result<Scene, String> {
    let frame = |app: &mut App, name: &str, x: f64| {
        create(
            app,
            "FRAME",
            None,
            &json!({ "name": name, "x": x, "y": 80, "width": 220, "height": 380, "clipsContent": true, "fills": fill(1.0, 1.0, 1.0) }),
        )
    };
    let home = frame(app, "Home", 400.0)?;
    let detail = frame(app, "Detail", 720.0)?;
    let button = create(
        app,
        "RECTANGLE",
        Some(&home),
        &json!({ "name": "Button", "x": 30, "y": 300, "width": 160, "height": 44, "cornerRadius": 10, "fills": fill(0.15, 0.4, 0.95) }),
    )?;
    let graph = app.document.graph_mut();
    let mode = |id: &str, name: &str| Mode {
        mode_id: id.into(),
        name: name.into(),
        condition: Field::Absent,
        sort_position: Field::Absent,
    };
    graph.add_collection(Collection {
        id: "col".into(),
        name: "State".into(),
        modes: vec![mode("a", "Light"), mode("b", "Dark")],
        default_mode_id: "a".into(),
        variable_ids: Vec::new(),
        deleted: Field::Absent,
        rest: Vec::new(),
    })?;
    let brand = Color {
        r: 0.1,
        g: 0.5,
        b: 0.9,
        a: 1.0,
    };
    for (id, type_, value) in [
        ("count", VarType::Float, VarValue::Num(0.0)),
        ("open", VarType::Boolean, VarValue::Bool(false)),
        ("title", VarType::String, VarValue::Str("Hello".into())),
        ("brand", VarType::Color, VarValue::Color(brand)),
    ] {
        graph.add_variable(Variable {
            id: id.into(),
            name: id.into(),
            type_,
            collection_id: "col".into(),
            values_by_mode: Record(vec![("a".into(), value.clone()), ("b".into(), value)]),
            description: "".into(),
            hidden_from_publishing: false,
            deleted: Field::Absent,
            rest: Vec::new(),
        })?;
    }
    Ok(Scene {
        home,
        detail,
        button,
    })
}

/// A node action, as `node()` of the TS script.
pub fn node(id: Option<&JsString>, navigation: &str, transition: Value) -> Value {
    json!({
        "type": "NODE", "nodeId": id.map(JsString::spelled), "navigation": navigation,
        "transition": transition, "overlayPosition": "CENTER"
    })
}

pub fn instant() -> Value {
    json!({ "type": "INSTANT", "duration": 0.3 })
}

/// A trigger, its delay in seconds and its actions.
pub type Reaction = (&'static str, f64, Vec<Value>);

/// Gives a layer the interactions `r0`, `r1`, …
pub fn react(app: &mut App, id: &JsString, reactions: &[Reaction]) -> Result<(), String> {
    let list: Vec<Value> = reactions
        .iter()
        .enumerate()
        .map(|(index, (trigger, delay, actions))| {
            json!({ "id": format!("r{index}"), "trigger": { "type": trigger, "delay": delay }, "actions": actions })
        })
        .collect();
    update(app, id, &json!({ "prototypeReactions": list }))
}

fn wait(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// The interactions of a state and the select whose list it opens.
fn reactions(name: &str, scene: &Scene) -> (Vec<Reaction>, Option<&'static str>) {
    let go =
        |navigation: &str, transition: Value| node(Some(&scene.detail), navigation, transition);
    let nav = || vec![("ON_CLICK", 0.0, vec![go("NAVIGATE", instant())])];
    let animated = |easing: &str, extra: Value| {
        let mut transition = json!({ "type": "SMART_ANIMATE", "duration": 0.3, "easing": easing });
        if let (Some(transition), Some(extra)) = (transition.as_object_mut(), extra.as_object()) {
            transition.extend(extra.clone());
        }
        vec![("ON_CLICK", 0.0, vec![go("NAVIGATE", transition)])]
    };
    let set = |id: Option<&str>, value: Value| {
        vec![(
            "ON_CLICK",
            0.0,
            vec![json!({ "type": "SET_VARIABLE", "variableId": id, "value": value })],
        )]
    };
    let count = json!({ "kind": "alias", "variableId": "count" });
    let number = |value: f64| json!({ "kind": "number", "value": value });
    match name {
        "navigate" | "noodles" | "preview-bar" => (nav(), None),
        "play-overlay" => (
            vec![("ON_CLICK", 0.0, vec![go("OVERLAY", instant())])],
            None,
        ),
        "play-refusal" => (
            set(
                Some("count"),
                json!({ "kind": "alias", "variableId": "gone" }),
            ),
            None,
        ),
        "trigger-list" => (nav(), Some("proto-trigger")),
        "action-list" => (nav(), Some("proto-action")),
        "destination-list" => (nav(), Some("proto-dest")),
        // The three animations are the switch itself; there is no list to open.
        "animation-list" => (nav(), None),
        "easing-list" => (animated("EASE_OUT", json!({})), Some("proto-easing")),
        "after-delay" => (
            vec![("AFTER_TIMEOUT", 1.0, vec![go("NAVIGATE", instant())])],
            None,
        ),
        "mouse-enter" => (
            vec![("MOUSE_ENTER", 0.5, vec![go("OVERLAY", instant())])],
            None,
        ),
        "back-close" => (
            vec![
                ("ON_CLICK", 0.0, vec![json!({ "type": "BACK" })]),
                ("ON_HOVER", 0.0, vec![json!({ "type": "CLOSE" })]),
            ],
            None,
        ),
        "change-scroll" => (
            vec![
                ("ON_CLICK", 0.0, vec![node(None, "CHANGE_TO", instant())]),
                ("ON_PRESS", 0.0, vec![node(None, "SCROLL_TO", instant())]),
            ],
            None,
        ),
        "easing-bezier" => (
            animated(
                "CUSTOM_CUBIC_BEZIER",
                json!({ "easingCurve": { "x1": 0.25, "y1": 0.1, "x2": 0.25, "y2": 1 } }),
            ),
            None,
        ),
        "easing-spring" => (
            animated(
                "CUSTOM_SPRING",
                json!({ "easingSpring": { "mass": 1, "stiffness": 100, "damping": 15, "initialVelocity": 0 } }),
            ),
            None,
        ),
        "set-variable-empty" => (set(None, number(0.0)), None),
        "set-variable-number" => (set(Some("count"), number(3.0)), None),
        "set-variable-boolean" => (
            set(Some("open"), json!({ "kind": "boolean", "value": true })),
            None,
        ),
        "set-variable-text" => (
            set(
                Some("title"),
                json!({ "kind": "string", "value": "Welcome back" }),
            ),
            None,
        ),
        "set-variable-color" => (
            set(
                Some("brand"),
                json!({ "kind": "color", "value": { "r": 0.9, "g": 0.3, "b": 0.2, "a": 1 } }),
            ),
            None,
        ),
        "set-variable-expression" => (
            set(
                Some("count"),
                json!({ "kind": "expression", "fn": "ADDITION", "args": [count, number(1.0)] }),
            ),
            None,
        ),
        "set-variable-mode" => (
            vec![(
                "ON_CLICK",
                0.0,
                vec![json!({ "type": "SET_VARIABLE_MODE", "collectionId": "col", "modeId": "b" })],
            )],
            None,
        ),
        "conditional" => (
            vec![(
                "ON_CLICK",
                0.0,
                vec![json!({ "type": "CONDITIONAL", "blocks": [
                    { "condition": { "kind": "expression", "fn": "GREATER_THAN", "args": [count, number(2.0)] },
                      "actions": [go("NAVIGATE", instant())] },
                    { "actions": [node(Some(&scene.home), "NAVIGATE", instant())] }
                ] })],
            )],
            None,
        ),
        _ => (Vec::new(), None),
    }
}

/// Draws the scene of a state and returns the layer it selects.
fn stage(app: &mut App, name: &str, scene: &Scene) -> Result<JsString, String> {
    let tall = |app: &mut App| {
        create(
            app,
            "RECTANGLE",
            Some(&scene.home),
            &json!({ "name": "Tall", "x": 0, "y": 360, "width": 220, "height": 200 }),
        )?;
        update(
            app,
            &scene.home,
            &json!({ "overflowDirection": "VERTICAL" }),
        )
    };
    match name {
        "scroll-settings" => {
            tall(app)?;
            Ok(scene.home.clone())
        }
        "scroll-position" => {
            tall(app)?;
            Ok(scene.button.clone())
        }
        "scroll-needs-clip" => {
            let list = create(
                app,
                "FRAME",
                Some(&scene.home),
                &json!({ "name": "List", "x": 20, "y": 20, "width": 180, "height": 200, "overflowDirection": "VERTICAL", "clipsContent": false }),
            )?;
            create(
                app,
                "RECTANGLE",
                Some(&list),
                &json!({ "name": "Row", "width": 180, "height": 300 }),
            )?;
            Ok(list)
        }
        "inherited" => {
            let main = create(
                app,
                "COMPONENT",
                None,
                &json!({ "name": "Link", "x": 400, "y": 500, "width": 100, "height": 40 }),
            )?;
            react(
                app,
                &main,
                &[("ON_CLICK", 0.0, vec![json!({ "type": "BACK" })])],
            )?;
            let page = app.page_id.clone();
            let place = decode_node_patch(r#"{"x":560,"y":500}"#)?;
            app.document
                .graph_mut()
                .create_instance(&main, &page, &NodePatch(place.0))?
                .ok_or_else(|| "no instance".to_owned())
        }
        _ => Ok(scene.button.clone()),
    }
}

fn click(window: &MainWindow, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window.window().dispatch_event(event);
    }
    wait(20);
}

/// Scrolls the panel so that a section longer than it ends at its bottom, as `scrollIntoView` does.
fn show_section(window: &MainWindow, panels: &Panels<'_>) -> Result<(), String> {
    panels.set_design_scroll(0.0);
    wait(500);
    let heading = pairdraw_desktop::shot_labels::labelled(window, "Add interaction")
        .next()
        .ok_or_else(|| "no Prototype section".to_owned())?;
    // The panel ends at 790, the section 12px under its rows, which start 26.5px under the
    // heading's button.
    let end = 790.0 - 12.0 - 26.5 - window.global::<Proto>().get_body_height();
    let by = end - heading.absolute_position().y;
    // A section shorter than the panel stays at its top.
    panels.set_design_scroll((panels.get_design_scroll() + by).min(0.0));
    wait(300);
    Ok(())
}

/// Shows a state in the document in front.
pub fn show(shell: &Rc<RefCell<shell::Shell>>, name: &str) -> Result<Scene, String> {
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let app = pairdraw_desktop::headless_app().ok_or_else(|| "no app".to_owned())?;
    window.set_show_actions(true);
    let panels = window.global::<Panels>();
    panels.set_open(true);
    let (scene, open) = {
        let mut app = app.borrow_mut();
        let scene = scene(&mut app)?;
        let selected = stage(&mut app, name, &scene)?;
        let (list, open) = reactions(name, &scene);
        if !list.is_empty() {
            react(&mut app, &selected, &list)?;
        }
        app.editor.set_selected_ids(vec![selected]);
        app.dirty = true;
        (scene, open)
    };
    shell.borrow_mut().refresh_panels(true);
    shell.borrow().refresh_u4();
    panels.invoke_choose_view("design".into());
    wait(50);
    if matches!(name, "preview-bar" | "play-overlay" | "play-refusal") {
        shell.borrow_mut().dispatch("toggle-preview");
        wait(50);
        if name != "preview-bar" {
            let (x, y) = app.borrow().viewport.canvas_to_screen(510.0, 402.0);
            let (left, top) = (window.get_canvas_x(), window.get_canvas_y());
            click(
                &window,
                LogicalPosition::new(left + x as f32, top + y as f32),
            );
        }
        return Ok(scene);
    }
    // The section stands in the dock's Prototype mode.
    pairdraw_desktop::shot_labels::labelled(&window, "Prototype")
        .find(|element| element.accessible_role() == Some(AccessibleRole::Tab))
        .ok_or_else(|| "no Prototype mode".to_owned())?
        .invoke_accessible_default_action();
    wait(50);
    show_section(&window, &panels)?;
    if let Some(kind) = open {
        let row = window
            .global::<Proto>()
            .get_rows()
            .iter()
            .find(|row| row.id.starts_with(kind))
            .ok_or_else(|| format!("no {kind}"))?;
        // The whole list of a switch stands behind the "..." of its heading.
        let (label, role) = if row.kind == "heading" {
            (row.value, AccessibleRole::Button)
        } else {
            (row.label, AccessibleRole::Combobox)
        };
        let select = pairdraw_desktop::shot_labels::labelled(&window, &label)
            .find(|element| element.accessible_role() == Some(role))
            .ok_or_else(|| format!("no select {label}"))?;
        let (at, size) = (select.absolute_position(), select.size());
        let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        click(&window, position);
        wait(100);
    }
    Ok(scene)
}
